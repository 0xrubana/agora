//! `/v1/stages/{id}/dashboard`, `/reinterviews`: monitoring and quality.

use std::{convert::Infallible, time::Duration};

use agora_iam::{Error, Role};
use agora_monitor::Dashboard;
use agora_quality::{Pattern, Reinterview};
use agora_response::{Author, AuthorKind};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, campaigns::VIEWERS, error::ApiError};

const REVIEWERS: [Role; 2] = [Role::CampaignManager, Role::Supervisor];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(dashboard))
        .routes(routes!(stream))
        .routes(routes!(reinterviews, choose))
        .routes(routes!(patterns))
        .routes(routes!(finalize))
}

#[derive(Deserialize, IntoParams)]
pub struct DashboardQuery {
    /// Region code prefix.
    #[serde(default)]
    region: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ChooseRepeats {
    per_worker: u32,
    /// The re-interviewer; their own documents are never picked.
    to: Uuid,
}

#[derive(Serialize, ToSchema)]
pub struct Count {
    count: usize,
}

#[utoipa::path(get, path = "/v1/stages/{id}/dashboard", operation_id = "get_dashboard",
    params(("id" = Uuid, Path), DashboardQuery), responses((status = 200, body = Dashboard)))]
async fn dashboard(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Query(query): Query<DashboardQuery>,
) -> Result<Json<Dashboard>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &VIEWERS).await?;
    let campaign = agora_campaign::get(&state.cx, stage.org_id, stage.campaign_id).await?;
    let units = crate::stage_units(&state, &stage, &reach).await?;
    let limits = &campaign.thresholds;
    Ok(Json(
        agora_monitor::dashboard(&state.cx, &stage, limits, &reach, &query.region, &units).await?,
    ))
}

/// Notifies the dashboard every time its summary is recalculated.
#[utoipa::path(get, path = "/v1/stages/{id}/dashboard/stream", operation_id = "stream_dashboard",
    params(("id" = Uuid, Path)), responses((status = 200, body = String, content_type = "text/event-stream")))]
async fn stream(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>>, ApiError> {
    member.stage(&state, id, &VIEWERS).await?;
    let start = agora_monitor::computed_at(&state.cx, id).await?;
    // Closed after 30 minutes; the browser reconnects and its session is checked again.
    let updates = futures_util::stream::unfold(
        (state, start, 0),
        move |(state, mut last, mut turn)| async move {
            while turn < 180 {
                tokio::time::sleep(Duration::from_secs(10)).await;
                turn += 1;
                let now = agora_monitor::computed_at(&state.cx, id).await.ok()?;
                if now != last {
                    last = now;
                    return Some((Ok(Event::default().data("baru")), (state, last, turn)));
                }
            }
            None
        },
    );
    Ok(Sse::new(updates).keep_alive(KeepAlive::default()))
}

#[utoipa::path(get, path = "/v1/stages/{id}/reinterviews", operation_id = "list_reinterviews",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Reinterview>)))]
async fn reinterviews(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Reinterview>>, ApiError> {
    let (_, reach) = member.stage(&state, id, &REVIEWERS).await?;
    let mut visible = vec![];
    for item in agora_quality::reinterviews(&state.cx, id).await? {
        let doc = agora_response::get(&state.cx, item.origin_id).await?;
        if agora_iam::covers(&reach, &doc.region_code) {
            visible.push(item);
        }
    }
    Ok(Json(visible))
}

/// Randomly picks documents of every worker for re-interview.
#[utoipa::path(post, path = "/v1/stages/{id}/reinterviews", operation_id = "choose_reinterviews",
    params(("id" = Uuid, Path)), request_body = ChooseRepeats, responses((status = 200, body = Count)))]
async fn choose(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<ChooseRepeats>,
) -> Result<Json<Count>, ApiError> {
    let actor = member.need(&REVIEWERS)?;
    let (stage, reach) = member.stage(&state, id, &REVIEWERS).await?;
    stage.require_running()?;
    if !(1..=20).contains(&body.per_worker) {
        return Err(Error::Invalid("Choose 1 to 20 documents per worker.".into()).into());
    }
    let user = agora_iam::get_user(&state.cx.db, actor.org_id, body.to).await?;
    if !user.active || !user.has_role(Role::FieldWorker) {
        return Err(Error::Invalid(
            "The re-interviewer must be an active field worker account.".into(),
        )
        .into());
    }
    let per_worker = body.per_worker as usize;
    let count =
        agora_quality::sample_repeats(&state.cx, actor, id, &reach, per_worker, body.to).await?;
    Ok(Json(Count { count }))
}

#[utoipa::path(get, path = "/v1/stages/{id}/patterns", operation_id = "list_patterns",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Pattern>)))]
async fn patterns(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Pattern>>, ApiError> {
    member.stage(&state, id, &REVIEWERS).await?;
    Ok(Json(agora_quality::patterns(&state.cx, id).await?))
}

/// Marks every approved document as final.
#[utoipa::path(post, path = "/v1/stages/{id}/finalize", operation_id = "finalize_stage",
    params(("id" = Uuid, Path)), responses((status = 200, body = Count)))]
async fn finalize(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Count>, ApiError> {
    let (_, reach) = member.stage(&state, id, &[Role::CampaignManager]).await?;
    if !agora_iam::covers(&reach, "") {
        return Err(ApiError::Forbidden);
    }
    let author = Author {
        kind: AuthorKind::Supervisor,
        id: member.0.id,
    };
    let count = agora_response::finalize(&state.cx, id, author).await?;
    Ok(Json(Count { count }))
}
