//! `/v1/regions` and `/v1/references`: region master data and classifications.

use agora_iam::Role;
use agora_region::{
    AreaResult, ImportRegions, ImportResult, ReferenceItem, ReferenceList, RegionList,
    RegionVersion,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use time::Date;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    AppState,
    auth::{Admin, Member},
    error::ApiError,
};

const EDITORS: [Role; 2] = [Role::SystemAdmin, Role::QuestionnaireDesigner];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(import))
        .routes(routes!(areas, import_areas))
        .routes(routes!(history))
        .routes(routes!(close))
        .routes(routes!(references))
        .routes(routes!(search, import_reference))
}

#[derive(Deserialize, IntoParams)]
pub struct RegionQuery {
    /// Code of the opened region; empty for the top level.
    #[serde(default)]
    parent: String,
    #[serde(default)]
    q: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ImportAreas {
    /// FeatureCollection with `properties.kode`.
    geojson: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CloseRegion {
    /// First day on which this region is no longer valid.
    #[schema(value_type = String, format = Date)]
    valid_to: Date,
}

#[derive(Deserialize, ToSchema)]
pub struct ImportReference {
    title: String,
    /// Columns: kode, label.
    csv: String,
}

#[derive(Deserialize, IntoParams)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
}

#[utoipa::path(get, path = "/v1/regions", operation_id = "list_regions", params(RegionQuery),
    responses((status = 200, body = RegionList)))]
async fn list(
    State(state): State<AppState>,
    Member(user): Member,
    Query(query): Query<RegionQuery>,
) -> Result<Json<RegionList>, ApiError> {
    Ok(Json(
        agora_region::list(&state.cx, user.org_id, &query.parent, &query.q).await?,
    ))
}

#[utoipa::path(post, path = "/v1/regions/import", operation_id = "import_regions",
    request_body = ImportRegions, responses((status = 200, body = ImportResult)))]
async fn import(
    State(state): State<AppState>,
    Admin(user): Admin,
    Json(body): Json<ImportRegions>,
) -> Result<Json<ImportResult>, ApiError> {
    Ok(Json(
        agora_region::import(&state.cx, user.org_id, body).await?,
    ))
}

#[utoipa::path(get, path = "/v1/regions/areas", operation_id = "get_areas", params(RegionQuery),
    responses((status = 200, body = Object)))]
async fn areas(
    State(state): State<AppState>,
    Member(user): Member,
    Query(query): Query<RegionQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(
        agora_region::areas(&state.cx, user.org_id, &query.parent).await?,
    ))
}

#[utoipa::path(post, path = "/v1/regions/areas", operation_id = "import_areas",
    request_body = ImportAreas, responses((status = 200, body = AreaResult)))]
async fn import_areas(
    State(state): State<AppState>,
    Admin(user): Admin,
    Json(body): Json<ImportAreas>,
) -> Result<Json<AreaResult>, ApiError> {
    Ok(Json(
        agora_region::import_areas(&state.cx, user.org_id, &body.geojson).await?,
    ))
}

#[utoipa::path(get, path = "/v1/regions/{code}/history", operation_id = "region_history",
    params(("code" = String, Path)), responses((status = 200, body = Vec<RegionVersion>)))]
async fn history(
    State(state): State<AppState>,
    Member(user): Member,
    Path(code): Path<String>,
) -> Result<Json<Vec<RegionVersion>>, ApiError> {
    Ok(Json(
        agora_region::history(&state.cx, user.org_id, &code).await?,
    ))
}

#[utoipa::path(post, path = "/v1/regions/{code}/close", operation_id = "close_region",
    params(("code" = String, Path)), request_body = CloseRegion, responses((status = 204)))]
async fn close(
    State(state): State<AppState>,
    Admin(user): Admin,
    Path(code): Path<String>,
    Json(body): Json<CloseRegion>,
) -> Result<StatusCode, ApiError> {
    agora_region::close(&state.cx, user.org_id, &code, body.valid_to).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/references", operation_id = "list_references",
    responses((status = 200, body = Vec<ReferenceList>)))]
async fn references(
    State(state): State<AppState>,
    Member(user): Member,
) -> Result<Json<Vec<ReferenceList>>, ApiError> {
    Ok(Json(
        agora_region::list_references(&state.cx, user.org_id).await?,
    ))
}

#[utoipa::path(get, path = "/v1/references/{code}", operation_id = "search_reference",
    params(("code" = String, Path), SearchQuery), responses((status = 200, body = Vec<ReferenceItem>)))]
async fn search(
    State(state): State<AppState>,
    Member(user): Member,
    Path(code): Path<String>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<ReferenceItem>>, ApiError> {
    Ok(Json(
        agora_region::search_reference(&state.cx, user.org_id, &code, &query.q).await?,
    ))
}

#[utoipa::path(put, path = "/v1/references/{code}", operation_id = "import_reference",
    params(("code" = String, Path)), request_body = ImportReference,
    responses((status = 200, body = ReferenceList)))]
async fn import_reference(
    State(state): State<AppState>,
    member: Member,
    Path(code): Path<String>,
    Json(body): Json<ImportReference>,
) -> Result<Json<ReferenceList>, ApiError> {
    let actor = member.need(&EDITORS)?;
    Ok(Json(
        agora_region::import_reference(&state.cx, actor.org_id, &code, &body.title, &body.csv)
            .await?,
    ))
}
