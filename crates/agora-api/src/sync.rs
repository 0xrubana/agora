//! `/v1/sync`: work packages and delayed submissions for field devices.

use agora_iam::Role;
use agora_sync::{Package, Upload, UploadResult};
use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{AppState, auth::Member, error::ApiError};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(pull))
        .routes(routes!(push))
}

#[derive(Deserialize, IntoParams)]
pub struct Page {
    #[serde(default)]
    page: u32,
}

#[utoipa::path(get, path = "/v1/sync/pull", operation_id = "sync_pull", params(Page),
    responses((status = 200, body = Package)))]
async fn pull(
    State(state): State<AppState>,
    member: Member,
    Query(query): Query<Page>,
) -> Result<Json<Package>, ApiError> {
    let actor = member.need(&[Role::FieldWorker])?;
    Ok(Json(agora_sync::pull(&state.cx, actor, query.page).await?))
}

#[utoipa::path(post, path = "/v1/sync/push", operation_id = "sync_push", request_body = Vec<Upload>,
    responses((status = 200, body = Vec<UploadResult>)))]
async fn push(
    State(state): State<AppState>,
    member: Member,
    Json(body): Json<Vec<Upload>>,
) -> Result<Json<Vec<UploadResult>>, ApiError> {
    let actor = member.need(&[Role::FieldWorker])?;
    Ok(Json(agora_sync::push(&state.cx, actor, body).await?))
}
