//! Axum routes and module assembly.

mod assignments;
mod audit;
mod auth;
mod campaigns;
mod cawi;
mod error;
mod exports;
mod fieldwork;
mod forms;
mod links;
mod quality;
mod regions;
mod responses;
mod samples;
pub mod seed;
mod sync;
mod users;
mod workforce;

use agora_iam::{Cx, Vault, tenant};
use auth::Who;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, MatchedPath, Request, State},
    http::Method,
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::get,
};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::{
    OpenApi, ToSchema,
    openapi::{
        Content, Ref, RefOr, ResponseBuilder,
        security::{HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme},
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Enough for a CSV upload of 100,000 rows.
const MAX_BODY: usize = 32 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pub cx: Cx,
}

impl AppState {
    pub fn new(db: PgPool, vault: Vault) -> Self {
        AppState {
            cx: Cx { db, vault },
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Health {
    status: &'static str,
    version: &'static str,
}

#[derive(OpenApi)]
#[openapi(info(title = "AGORA API"), components(schemas(error::ErrorBody)))]
struct Base;

fn assemble() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    let (router, mut doc) = OpenApiRouter::with_openapi(Base::openapi())
        .routes(routes!(health))
        .merge(auth::router())
        .merge(users::router())
        .merge(forms::router())
        .merge(regions::router())
        .merge(campaigns::router())
        .merge(links::router())
        .merge(responses::router())
        .merge(cawi::router())
        .merge(workforce::router())
        .merge(fieldwork::router())
        .merge(samples::router())
        .merge(assignments::router())
        .merge(quality::router())
        .merge(exports::router())
        .merge(audit::router())
        .merge(sync::router())
        .split_for_parts();
    let scheme = HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build();
    doc.components
        .get_or_insert_default()
        .add_security_scheme("sesi", SecurityScheme::Http(scheme));
    doc.security = Some(vec![SecurityRequirement::new("sesi", [""; 0])]);
    // All errors share one shape, so it is declared once here.
    for item in doc.paths.paths.values_mut() {
        let operations = [
            &mut item.get,
            &mut item.post,
            &mut item.put,
            &mut item.delete,
        ];
        for operation in operations.into_iter().flatten() {
            let body = RefOr::Ref(Ref::from_schema_name("ErrorBody"));
            let response = ResponseBuilder::new()
                .description("Galat")
                .content("application/json", Content::new(Some(body)));
            operation
                .responses
                .responses
                .insert("default".to_owned(), RefOr::T(response.build()));
        }
    }
    (router, doc)
}

pub fn openapi() -> utoipa::openapi::OpenApi {
    assemble().1
}

/// Assembles every route.
pub fn app(state: AppState) -> Router {
    let (router, doc) = assemble();
    router
        .route("/openapi.json", get(async move || Json(doc)))
        .layer(from_fn_with_state(state.clone(), record))
        .layer(from_fn(isolate))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(state)
}

/// The owner of a request is only known once its session has been checked; `auth` and `cawi` then
/// narrow it to one organisation.
async fn isolate(request: Request, next: Next) -> Response {
    tenant::system(next.run(request)).await
}

/// Records every successful change by an internal user. The request body is left out because it may
/// contain identities.
async fn record(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    // Responses and drafts are saved continuously and have their own history.
    const SKIPPED: [&str; 4] = [
        "/v1/sync/push",
        "/v1/responses/{id}/events",
        "/v1/forms/{id}/versions/{number}",
        "/v1/auth/login",
    ];
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_default();
    if request.method() == Method::GET || SKIPPED.contains(&route.as_str()) {
        return next.run(request).await;
    }
    let who = Who::default();
    request.extensions_mut().insert(who.clone());
    let action = format!("{} {route}", request.method());
    let target = request.uri().path().to_owned();
    let response = next.run(request).await;
    if let Some(actor) = who.0.get().filter(|_| response.status().is_success()) {
        let detail = serde_json::json!({});
        if let Err(e) = agora_notify::audit(&state.cx, *actor, &action, &target, detail).await {
            eprintln!("agora-api: audit log failed: {e}");
        }
    }
    response
}

#[utoipa::path(get, path = "/healthz", responses((status = 200, body = Health)))]
async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// Target units of one stage that are within scope.
async fn stage_units(
    state: &AppState,
    stage: &agora_campaign::StageInfo,
    reach: &[String],
) -> Result<Vec<agora_listing::UnitRef>, error::ApiError> {
    Ok(agora_sample::stage_units(&state.cx, stage, reach).await?)
}

/// Submits a document, then runs the quality checks.
async fn submit(
    state: &AppState,
    id: uuid::Uuid,
    author: agora_response::Author,
) -> Result<(), error::ApiError> {
    let messages = agora_response::submit(&state.cx, id, author).await?;
    // The document has already been accepted. A failed check is logged rather than failing the
    // submission.
    let check = async {
        let doc = agora_response::get(&state.cx, id).await?;
        let campaign = agora_campaign::get(&state.cx, doc.org_id, doc.campaign_id).await?;
        agora_quality::inspect(&state.cx, id, &messages, &campaign.thresholds).await
    };
    if let Err(e) = check.await {
        eprintln!("agora-api: quality check {id}: {e}");
    }
    Ok(())
}
