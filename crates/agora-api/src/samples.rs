//! `/v1/campaigns/{id}/frames`, `/samples`: frozen frames, sample draws, replacements.

use agora_iam::Role;
use agora_listing::Frame;
use agora_sample::{Draw, DrawRequest, Replacement, SampleUnit};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, error::ApiError};

const METHOD: [Role; 2] = [Role::Methodologist, Role::CampaignManager];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(frames, freeze))
        .routes(routes!(list, draw))
        .routes(routes!(units))
        .routes(routes!(current, choose))
        .routes(routes!(replacements))
        .routes(routes!(decide))
}

#[derive(Deserialize, ToSchema)]
pub struct ChooseSample {
    draw_id: Uuid,
}

#[derive(Serialize, ToSchema)]
pub struct StageSample {
    draw_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct ReplacementDecision {
    approve: bool,
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/frames", operation_id = "list_frames",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Frame>)))]
async fn frames(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Frame>>, ApiError> {
    member.reach(&state, id, &METHOD).await?;
    Ok(Json(agora_listing::frames(&state.cx, id).await?))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/frames", operation_id = "freeze_frame",
    params(("id" = Uuid, Path)), responses((status = 200, body = Frame)))]
async fn freeze(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Frame>, ApiError> {
    let actor = member.need(&METHOD)?;
    member.reach(&state, id, &METHOD).await?;
    Ok(Json(agora_listing::freeze(&state.cx, actor, id).await?))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/samples", operation_id = "list_samples",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Draw>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Draw>>, ApiError> {
    member.reach(&state, id, &METHOD).await?;
    Ok(Json(agora_sample::list(&state.cx, id).await?))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/samples", operation_id = "draw_sample",
    params(("id" = Uuid, Path)), request_body = DrawRequest, responses((status = 200, body = Draw)))]
async fn draw(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<DrawRequest>,
) -> Result<Json<Draw>, ApiError> {
    let actor = member.need(&[Role::Methodologist])?;
    member.reach(&state, id, &[Role::Methodologist]).await?;
    Ok(Json(agora_sample::draw(&state.cx, actor, id, body).await?))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/samples/{draw}/units", operation_id = "list_sample_units",
    params(("id" = Uuid, Path), ("draw" = Uuid, Path)), responses((status = 200, body = Vec<SampleUnit>)))]
async fn units(
    State(state): State<AppState>,
    member: Member,
    Path((id, draw)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<SampleUnit>>, ApiError> {
    member.reach(&state, id, &METHOD).await?;
    Ok(Json(agora_sample::units_of(&state.cx, id, draw).await?))
}

#[utoipa::path(get, path = "/v1/stages/{id}/sample", operation_id = "get_stage_sample",
    params(("id" = Uuid, Path)), responses((status = 200, body = StageSample)))]
async fn current(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<StageSample>, ApiError> {
    member.stage(&state, id, &METHOD).await?;
    let draw_id = agora_sample::stage_draw(&state.cx, id).await?;
    Ok(Json(StageSample { draw_id }))
}

/// Makes the result of a draw the target of one enumeration stage.
#[utoipa::path(put, path = "/v1/stages/{id}/sample", operation_id = "set_stage_sample",
    params(("id" = Uuid, Path)), request_body = ChooseSample, responses((status = 204)))]
async fn choose(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<ChooseSample>,
) -> Result<StatusCode, ApiError> {
    let (stage, _) = member.stage(&state, id, &METHOD).await?;
    agora_sample::use_for_stage(&state.cx, &stage, body.draw_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

const DECIDERS: [Role; 2] = [Role::Supervisor, Role::CampaignManager];

#[utoipa::path(get, path = "/v1/campaigns/{id}/replacements", operation_id = "list_replacements",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Replacement>)))]
async fn replacements(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Replacement>>, ApiError> {
    let reach = member.reach(&state, id, &DECIDERS).await?;
    Ok(Json(
        agora_sample::replacements(&state.cx, id, &reach).await?,
    ))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/replacements/{replacement}", operation_id = "decide_replacement",
    params(("id" = Uuid, Path), ("replacement" = Uuid, Path)), request_body = ReplacementDecision, responses((status = 204)))]
async fn decide(
    State(state): State<AppState>,
    member: Member,
    Path((id, replacement)): Path<(Uuid, Uuid)>,
    Json(body): Json<ReplacementDecision>,
) -> Result<StatusCode, ApiError> {
    let actor = member.need(&DECIDERS)?;
    let reach = member.reach(&state, id, &DECIDERS).await?;
    // This list is already filtered by campaign and region.
    let waiting = agora_sample::replacements(&state.cx, id, &reach).await?;
    if !waiting.iter().any(|r| r.id == replacement) {
        return Err(agora_iam::Error::NotFound("The replacement request").into());
    }
    agora_sample::decide_replacement(&state.cx, actor, replacement, body.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}
