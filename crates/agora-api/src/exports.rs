//! `/v1/campaigns/{id}/exports`: data requests, approvals, and downloads.

use agora_export::{ExportRequest, Job};
use agora_iam::{Actor, Error, Role};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use axum::{
    http::header,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, error::ApiError};

const EXPORTERS: [Role; 3] = [Role::Analyst, Role::CampaignManager, Role::Methodologist];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, request))
        .routes(routes!(decide))
        .routes(routes!(download))
}

#[derive(Deserialize, ToSchema)]
pub struct NewExport {
    stage_id: Uuid,
    #[serde(flatten)]
    request: ExportRequest,
}

#[derive(Serialize, ToSchema)]
pub struct Created {
    id: Uuid,
}

#[derive(Serialize, ToSchema)]
pub struct JobRow {
    #[serde(flatten)]
    job: Job,
    requested_by_name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ExportDecision {
    approve: bool,
}

/// An export covers every region, so the caller's scope must too.
async fn check(
    state: &AppState,
    member: &Member,
    id: Uuid,
    roles: &[Role],
) -> Result<Actor, ApiError> {
    let reach = member.reach(state, id, roles).await?;
    if !agora_iam::covers(&reach, "") {
        return Err(Error::Conflict(
            "An export covers every region, while your access is limited to some.".into(),
        )
        .into());
    }
    Ok(Actor::from(&member.0))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/exports", operation_id = "list_exports",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<JobRow>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<JobRow>>, ApiError> {
    let actor = check(&state, &member, id, &EXPORTERS).await?;
    let jobs = agora_export::jobs(&state.cx, id).await?;
    let ids: Vec<Uuid> = jobs.iter().map(|j| j.requested_by).collect();
    let names = agora_iam::user_names(&state.cx.db, actor.org_id, &ids)
        .await
        .map_err(Error::from)?;
    let rows = jobs.into_iter().map(|job| JobRow {
        requested_by_name: names.get(&job.requested_by).cloned().unwrap_or_default(),
        job,
    });
    Ok(Json(rows.collect()))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/exports", operation_id = "request_export",
    params(("id" = Uuid, Path)), request_body = NewExport, responses((status = 200, body = Created)))]
async fn request(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<NewExport>,
) -> Result<Json<Created>, ApiError> {
    let actor = check(&state, &member, id, &EXPORTERS).await?;
    let stage = agora_campaign::stage_info(&state.cx, actor.org_id, body.stage_id).await?;
    if stage.campaign_id != id {
        return Err(Error::NotFound("The stage").into());
    }
    let approved = member.0.has_role(Role::CampaignManager);
    let id = agora_export::request(&state.cx, actor, &stage, body.request, approved).await?;
    Ok(Json(Created { id }))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/exports/{job}/decision", operation_id = "decide_export",
    params(("id" = Uuid, Path), ("job" = Uuid, Path)), request_body = ExportDecision, responses((status = 204)))]
async fn decide(
    State(state): State<AppState>,
    member: Member,
    Path((id, job)): Path<(Uuid, Uuid)>,
    Json(body): Json<ExportDecision>,
) -> Result<StatusCode, ApiError> {
    let actor = check(&state, &member, id, &[Role::CampaignManager]).await?;
    agora_export::decide(&state.cx, actor, id, job, body.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Restricted and confidential files are only for whoever requested them. Every download is
/// recorded.
#[utoipa::path(get, path = "/v1/campaigns/{id}/exports/{job}/file", operation_id = "download_export",
    params(("id" = Uuid, Path), ("job" = Uuid, Path)),
    responses((status = 200, body = Vec<u8>, content_type = "application/zip")))]
async fn download(
    State(state): State<AppState>,
    member: Member,
    Path((id, job)): Path<(Uuid, Uuid)>,
) -> Result<Response, ApiError> {
    let actor = check(&state, &member, id, &EXPORTERS).await?;
    let (job, bytes) = agora_export::download(&state.cx, id, job).await?;
    if job.level != agora_export::Level::Public && job.requested_by != actor.user_id {
        return Err(ApiError::Forbidden);
    }
    let detail = serde_json::json!({ "tingkat": job.level, "keperluan": job.purpose });
    agora_notify::audit(
        &state.cx,
        actor,
        "unduh ekspor",
        &job.id.to_string(),
        detail,
    )
    .await?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip"),
        (
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"agora.zip\"",
        ),
    ];
    Ok((headers, bytes).into_response())
}
