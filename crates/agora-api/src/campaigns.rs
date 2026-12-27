//! `/v1/campaigns`, `/v1/stages`: campaigns, stages, targets, and unit lists.

use agora_campaign::{
    Campaign, CampaignStatus, CampaignSummary, NewCampaign, StageInput, Target, UpdateCampaign,
};
use agora_iam::Role;
use agora_listing::{ImportUnits, ImportedUnits, UnitPage};
use agora_questionnaire::FormSummary;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, error::ApiError};

/// Who may open the campaign pages.
pub const VIEWERS: [Role; 4] = [
    Role::CampaignManager,
    Role::Methodologist,
    Role::Supervisor,
    Role::Analyst,
];
const MANAGER: [Role; 1] = [Role::CampaignManager];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(detail, update))
        .routes(routes!(set_status))
        .routes(routes!(add_stage))
        .routes(routes!(update_stage, delete_stage))
        .routes(routes!(targets, set_targets))
        .routes(routes!(units, import_units))
        .routes(routes!(published_forms))
}

#[derive(Deserialize, ToSchema)]
pub struct SetStatus {
    status: CampaignStatus,
}

#[derive(Deserialize, ToSchema)]
pub struct CsvBody {
    csv: String,
}

#[derive(Deserialize, IntoParams)]
pub struct UnitQuery {
    /// Region code prefix.
    #[serde(default)]
    region: String,
    /// Part of a unit code.
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: u32,
}

#[utoipa::path(get, path = "/v1/campaigns", operation_id = "list_campaigns",
    responses((status = 200, body = Vec<CampaignSummary>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
) -> Result<Json<Vec<CampaignSummary>>, ApiError> {
    let actor = member.need(&[&VIEWERS[..], &[Role::SystemAdmin]].concat())?;
    let only = if member.0.has_role(Role::SystemAdmin) {
        None
    } else {
        agora_iam::visible_campaigns(&state.cx, &member.0, &VIEWERS).await?
    };
    Ok(Json(
        agora_campaign::list(&state.cx, actor.org_id, only.as_deref()).await?,
    ))
}

#[utoipa::path(post, path = "/v1/campaigns", operation_id = "create_campaign",
    request_body = NewCampaign, responses((status = 201, body = Campaign)))]
async fn create(
    State(state): State<AppState>,
    member: Member,
    Json(body): Json<NewCampaign>,
) -> Result<(StatusCode, Json<Campaign>), ApiError> {
    let actor = member.need(&MANAGER)?;
    if let Some(source) = body.copy_from {
        member.reach(&state, source, &MANAGER).await?;
    }
    let campaign = agora_campaign::create(&state.cx, actor, body).await?;
    Ok((StatusCode::CREATED, Json(campaign)))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}", operation_id = "get_campaign",
    params(("id" = Uuid, Path)), responses((status = 200, body = Campaign)))]
async fn detail(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Campaign>, ApiError> {
    member.reach(&state, id, &VIEWERS).await?;
    Ok(Json(
        agora_campaign::get(&state.cx, member.0.org_id, id).await?,
    ))
}

#[utoipa::path(put, path = "/v1/campaigns/{id}", operation_id = "update_campaign",
    params(("id" = Uuid, Path)), request_body = UpdateCampaign, responses((status = 200, body = Campaign)))]
async fn update(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateCampaign>,
) -> Result<Json<Campaign>, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_campaign::update(&state.cx, member.0.org_id, id, body).await?,
    ))
}

#[utoipa::path(put, path = "/v1/campaigns/{id}/status", operation_id = "set_campaign_status",
    params(("id" = Uuid, Path)), request_body = SetStatus, responses((status = 200, body = Campaign)))]
async fn set_status(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<SetStatus>,
) -> Result<Json<Campaign>, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    if body.status == CampaignStatus::Running {
        agora_response::prepare(&state.cx, id).await?;
    }
    Ok(Json(
        agora_campaign::set_status(&state.cx, member.0.org_id, id, body.status).await?,
    ))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/stages", operation_id = "add_stage",
    params(("id" = Uuid, Path)), request_body = StageInput, responses((status = 200, body = Campaign)))]
async fn add_stage(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<StageInput>,
) -> Result<Json<Campaign>, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_campaign::add_stage(&state.cx, member.0.org_id, id, body).await?,
    ))
}

#[utoipa::path(put, path = "/v1/stages/{id}", operation_id = "update_stage",
    params(("id" = Uuid, Path)), request_body = StageInput, responses((status = 200, body = Campaign)))]
async fn update_stage(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<StageInput>,
) -> Result<Json<Campaign>, ApiError> {
    member.stage(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_campaign::update_stage(&state.cx, member.0.org_id, id, body).await?,
    ))
}

#[utoipa::path(delete, path = "/v1/stages/{id}", operation_id = "delete_stage",
    params(("id" = Uuid, Path)), responses((status = 200, body = Campaign)))]
async fn delete_stage(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Campaign>, ApiError> {
    member.stage(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_campaign::delete_stage(&state.cx, member.0.org_id, id).await?,
    ))
}

#[utoipa::path(get, path = "/v1/stages/{id}/targets", operation_id = "list_targets",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Target>)))]
async fn targets(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Target>>, ApiError> {
    member.stage(&state, id, &VIEWERS).await?;
    Ok(Json(
        agora_campaign::targets(&state.cx, member.0.org_id, id).await?,
    ))
}

#[utoipa::path(put, path = "/v1/stages/{id}/targets", operation_id = "set_targets",
    params(("id" = Uuid, Path)), request_body = CsvBody, responses((status = 200, body = Vec<Target>)))]
async fn set_targets(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<CsvBody>,
) -> Result<Json<Vec<Target>>, ApiError> {
    member.stage(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_campaign::set_targets(&state.cx, member.0.org_id, id, &body.csv).await?,
    ))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/units", operation_id = "list_units",
    params(("id" = Uuid, Path), UnitQuery), responses((status = 200, body = UnitPage)))]
async fn units(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Query(query): Query<UnitQuery>,
) -> Result<Json<UnitPage>, ApiError> {
    // Contains identities, so analysts are excluded.
    let roles = [Role::CampaignManager, Role::Methodologist, Role::Supervisor];
    let reach = member.reach(&state, id, &roles).await?;
    Ok(Json(
        agora_listing::list_units(&state.cx, id, &reach, &query.region, &query.q, query.page)
            .await?,
    ))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/units", operation_id = "import_units",
    params(("id" = Uuid, Path)), request_body = ImportUnits, responses((status = 200, body = ImportedUnits)))]
async fn import_units(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<ImportUnits>,
) -> Result<Json<ImportedUnits>, ApiError> {
    let actor = member.need(&MANAGER)?;
    member.reach(&state, id, &MANAGER).await?;
    Ok(Json(
        agora_listing::import_units(&state.cx, actor, id, body).await?,
    ))
}

#[utoipa::path(get, path = "/v1/published-forms", operation_id = "list_published_forms",
    responses((status = 200, body = Vec<FormSummary>)))]
async fn published_forms(
    State(state): State<AppState>,
    member: Member,
) -> Result<Json<Vec<FormSummary>>, ApiError> {
    let actor = member.need(&MANAGER)?;
    let mut forms = agora_questionnaire::list(&state.cx.db, actor.org_id).await?;
    forms.retain(|f| f.published.is_some());
    Ok(Json(forms))
}
