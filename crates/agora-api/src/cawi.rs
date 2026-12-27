//! `/cawi/v1/*`: the respondent entrance, separate from the internal API. Called by the apps/cawi
//! server.

use agora_iam::{Error, tenant};
use agora_notify::Email;
use agora_response::{
    Author, AuthorKind, DocumentAnswers, Media, Opened, RespondentSession, StartRequest, Status,
    Verification, rate,
};
use agora_sync_proto::{Accepted, Submission};
use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequestParts, Path, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION, request::Parts},
    response::Response,
};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    error::ApiError,
    responses::{media_response, mime},
};

const MINUTES_15: Duration = Duration::minutes(15);

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(enter))
        .routes(routes!(email_code))
        .routes(routes!(start))
        .routes(routes!(resume))
        .routes(routes!(document))
        .routes(routes!(push))
        .routes(routes!(submit))
        .routes(routes!(upload, media))
        .layer(DefaultBodyLimit::max(11 * 1024 * 1024))
}

/// Visitor address, forwarded by the apps/cawi server. This API is not exposed directly to the
/// internet, so the header can be trusted.
pub struct Visitor(pub String);

impl FromRequestParts<AppState> for Visitor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, ApiError> {
        let ip = parts.headers.get("x-agora-visitor");
        let ip = ip.and_then(|v| v.to_str().ok()).unwrap_or("unknown");
        Ok(Visitor(ip.chars().take(64).collect()))
    }
}

struct Respondent(RespondentSession);

impl FromRequestParts<AppState> for Respondent {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthenticated)?;
        let session = agora_response::session(&state.cx, token).await?;
        let session = session.ok_or(ApiError::Unauthenticated)?;
        tenant::enter(session.document.org_id);
        Ok(Respondent(session))
    }
}

impl Respondent {
    fn author(&self) -> Result<Author, ApiError> {
        self.0.stage.require_running()?;
        if self.0.document.holder.is_some() {
            return Err(Error::Conflict(
                "This response is being continued by a field worker.".into(),
            )
            .into());
        }
        Ok(Author {
            kind: AuthorKind::Respondent,
            id: self.0.id,
        })
    }
}

#[derive(Deserialize, ToSchema)]
pub struct EnterRequest {
    /// Last part of the link address, or empty when using an access code.
    #[serde(default)]
    token: String,
    #[serde(default)]
    code: String,
    /// Personal code, if asked for.
    #[serde(default)]
    resume_code: String,
}

#[derive(Serialize, ToSchema)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Entered {
    /// Fill in personal details first.
    #[serde(rename = "data_diri")]
    PersonalDetails {
        campaign: String,
        verification: Verification,
    },
    #[serde(rename = "kode_pribadi")]
    PersonalCode,
    #[serde(rename = "sesi")]
    Session {
        token: String,
        #[serde(with = "time::serde::rfc3339")]
        expires_at: OffsetDateTime,
        /// Only present the first time; the respondent needs to write it down.
        personal_code: Option<String>,
    },
}

#[derive(Deserialize, ToSchema)]
pub struct EmailCodeRequest {
    token: String,
    email: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ResumeRequest {
    code: String,
}

#[derive(Serialize, ToSchema)]
pub struct RespondentDocument {
    campaign: String,
    status: Status,
    can_edit: bool,
    /// Reviewer notes when the response was returned.
    notes: Vec<agora_quality::ReviewNote>,
    answers: DocumentAnswers,
}

async fn entered(state: &AppState, opened: Opened) -> Result<Json<Entered>, ApiError> {
    Ok(Json(match opened {
        Opened::Generic(link) => Entered::PersonalDetails {
            campaign: agora_response::link_running(&state.cx, &link)
                .await?
                .campaign_name,
            verification: link.verification,
        },
        Opened::NeedsResume => Entered::PersonalCode,
        Opened::Session {
            token,
            expires_at,
            resume_code,
        } => Entered::Session {
            token,
            expires_at,
            personal_code: resume_code,
        },
    }))
}

#[utoipa::path(post, path = "/cawi/v1/enter", operation_id = "cawi_enter",
    request_body = EnterRequest, responses((status = 200, body = Entered)))]
async fn enter(
    State(state): State<AppState>,
    Visitor(ip): Visitor,
    Json(body): Json<EnterRequest>,
) -> Result<Json<Entered>, ApiError> {
    // A typed code is shorter than a link, so its limit is stricter.
    let max = if body.token.is_empty() { 20 } else { 120 };
    rate(&state.cx, "masuk", &ip, max, MINUTES_15).await?;
    let link = agora_response::find_link(&state.cx, &body.token, &body.code).await?;
    tenant::enter(link.org_id);
    if !body.resume_code.is_empty() {
        rate(
            &state.cx,
            "personal code",
            &link.id.to_string(),
            10,
            MINUTES_15,
        )
        .await?;
    }
    let opened = agora_response::open_link(&state.cx, link, &body.resume_code).await?;
    entered(&state, opened).await
}

#[utoipa::path(post, path = "/cawi/v1/email-code", operation_id = "cawi_email_code",
    request_body = EmailCodeRequest, responses((status = 204)))]
async fn email_code(
    State(state): State<AppState>,
    Visitor(ip): Visitor,
    Json(body): Json<EmailCodeRequest>,
) -> Result<StatusCode, ApiError> {
    let email = body.email.trim().to_lowercase();
    if !email.contains('@') || email.len() > 254 {
        return Err(Error::Invalid("The email address is not valid.".into()).into());
    }
    rate(&state.cx, "emails per address", &email, 3, MINUTES_15).await?;
    rate(&state.cx, "emails per visitor", &ip, 20, MINUTES_15).await?;
    let link = agora_response::find_link(&state.cx, &body.token, "").await?;
    tenant::enter(link.org_id);
    let stage = agora_response::link_running(&state.cx, &link).await?;
    let code = agora_response::request_email_code(&state.cx, &link, &email).await?;
    let message = Email {
        to: email,
        subject: format!("Kode verifikasi {}", stage.campaign_name),
        body: format!(
            "Kode verifikasi Anda untuk {}: {code}\n\nKode berlaku 15 menit. Abaikan pesan ini \
             bila Anda tidak memintanya.",
            stage.campaign_name
        ),
    };
    agora_notify::enqueue(&state.cx, link.org_id, vec![message]).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/cawi/v1/start", operation_id = "cawi_start",
    request_body = StartRequest, responses((status = 200, body = Entered)))]
async fn start(
    State(state): State<AppState>,
    Visitor(ip): Visitor,
    Json(body): Json<StartRequest>,
) -> Result<Json<Entered>, ApiError> {
    rate(&state.cx, "mulai", &ip, 30, Duration::hours(1)).await?;
    let link = agora_response::find_link(&state.cx, &body.token, "").await?;
    tenant::enter(link.org_id);
    if link.unit_id.is_some() {
        return Err(Error::Invalid("This link is not a public link.".into()).into());
    }
    let stage = agora_response::link_running(&state.cx, &link).await?;
    let everywhere = [String::new()];
    let units = crate::stage_units(&state, &stage, &everywhere).await?;
    let ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    let opened = agora_response::start(&state.cx, &link, &stage, body, Some(&ids)).await?;
    entered(&state, opened).await
}

#[utoipa::path(post, path = "/cawi/v1/resume", operation_id = "cawi_resume",
    request_body = ResumeRequest, responses((status = 200, body = Entered)))]
async fn resume(
    State(state): State<AppState>,
    Visitor(ip): Visitor,
    Json(body): Json<ResumeRequest>,
) -> Result<Json<Entered>, ApiError> {
    rate(&state.cx, "lanjut", &ip, 20, MINUTES_15).await?;
    let opened = agora_response::resume(&state.cx, &body.code).await?;
    entered(&state, opened).await
}

#[utoipa::path(get, path = "/cawi/v1/document", operation_id = "cawi_document",
    responses((status = 200, body = RespondentDocument)))]
async fn document(
    State(state): State<AppState>,
    session: Respondent,
) -> Result<Json<RespondentDocument>, ApiError> {
    let can_edit = session.author().is_ok() && session.0.document.status.editable();
    let document = &session.0.document;
    Ok(Json(RespondentDocument {
        campaign: session.0.stage.campaign_name.clone(),
        status: document.status,
        notes: agora_quality::notes(&state.cx, document.id).await?,
        can_edit,
        answers: agora_response::answers(&state.cx, document).await?,
    }))
}

#[utoipa::path(post, path = "/cawi/v1/events", operation_id = "cawi_push",
    request_body = Submission, responses((status = 200, body = Accepted)))]
async fn push(
    State(state): State<AppState>,
    session: Respondent,
    Json(body): Json<Submission>,
) -> Result<Json<Accepted>, ApiError> {
    let author = session.author()?;
    let id = session.0.document.id;
    Ok(Json(
        agora_response::push(&state.cx, id, author, &body.events).await?,
    ))
}

#[utoipa::path(post, path = "/cawi/v1/submit", operation_id = "cawi_submit", responses((status = 204)))]
async fn submit(
    State(state): State<AppState>,
    session: Respondent,
) -> Result<StatusCode, ApiError> {
    let author = session.author()?;
    // Results of cross-document rules are not disclosed to respondents.
    crate::submit(&state, session.0.document.id, author).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/cawi/v1/media/{media}", operation_id = "cawi_upload_media",
    params(("media" = Uuid, Path)),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 200, body = Media)))]
async fn upload(
    State(state): State<AppState>,
    session: Respondent,
    Path(media): Path<Uuid>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Json<Media>, ApiError> {
    session.author()?;
    let document = &session.0.document;
    Ok(Json(
        agora_response::save_media(&state.cx, document, media, mime(&headers), &bytes).await?,
    ))
}

#[utoipa::path(get, path = "/cawi/v1/media/{media}", operation_id = "cawi_get_media",
    params(("media" = Uuid, Path)),
    responses((status = 200, body = Vec<u8>, content_type = "application/octet-stream")))]
async fn media(
    State(state): State<AppState>,
    session: Respondent,
    Path(media): Path<Uuid>,
) -> Result<Response, ApiError> {
    Ok(media_response(
        agora_response::load_media(&state.cx, session.0.document.id, media).await?,
    ))
}
