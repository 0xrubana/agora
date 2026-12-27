//! `/v1/stages/{id}/blocks`: listing per census block, block assignment, and approval.

use std::collections::HashMap;

use agora_campaign::{StageInfo, StageKind};
use agora_iam::{Actor, Error, Role};
use agora_listing::{Block, BlockDetail, BlockStatus, EditUnit, NewUnit, SavedUnit};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use time::Date;

use crate::{AppState, auth::Member, error::ApiError};

const REVIEWERS: [Role; 2] = [Role::CampaignManager, Role::Supervisor];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(mine))
        .routes(routes!(assign))
        .routes(routes!(detail))
        .routes(routes!(set_status))
        .routes(routes!(add_unit))
        .routes(routes!(edit_unit))
        .routes(routes!(settle))
}

#[derive(Serialize, ToSchema)]
pub struct BlockRow {
    stage_id: Uuid,
    stage_name: String,
    #[serde(flatten)]
    block: Block,
    name: String,
    holder: Option<Uuid>,
    holder_name: Option<String>,
    #[schema(value_type = Option<String>, format = Date)]
    deadline: Option<Date>,
}

#[derive(Serialize, ToSchema)]
pub struct BlockPage {
    #[serde(flatten)]
    detail: BlockDetail,
    name: String,
    can_edit: bool,
    can_review: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct AssignBlocks {
    regions: Vec<String>,
    to: Uuid,
    #[schema(value_type = Option<String>, format = Date)]
    deadline: Option<Date>,
}

#[derive(Deserialize, ToSchema)]
pub struct SetBlockStatus {
    status: BlockStatus,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize, ToSchema)]
pub struct Settle {
    unit_a: Uuid,
    unit_b: Uuid,
    /// The duplicate unit; empty means the two really are different.
    remove: Option<Uuid>,
}

/// Blocks listed in this stage: the selected blocks, or every block in its work area.
async fn codes(state: &AppState, stage: &StageInfo) -> Result<Vec<String>, ApiError> {
    if stage.kind != StageKind::Listing {
        return Err(Error::Conflict("This stage is not a listing stage.".into()).into());
    }
    if let Some(chosen) = agora_sample::selected_blocks(&state.cx, stage.campaign_id).await? {
        return Ok(chosen);
    }
    let all = agora_region::blocks(&state.cx, stage.org_id, &stage.regions).await?;
    Ok(all.into_iter().map(|b| b.code).collect())
}

async fn rows(
    state: &AppState,
    stage: &StageInfo,
    codes: &[String],
) -> Result<Vec<BlockRow>, ApiError> {
    let blocks = agora_listing::blocks(&state.cx, stage, codes).await?;
    let names = agora_region::names(&state.cx, stage.org_id, codes).await?;
    let held: HashMap<String, _> = agora_assignment::blocks_of(&state.cx, stage.id, None)
        .await?
        .into_iter()
        .map(|b| (b.region_code.clone(), b))
        .collect();
    let ids: Vec<Uuid> = held.values().map(|b| b.user_id).collect();
    let people = agora_iam::user_names(&state.cx.db, stage.org_id, &ids)
        .await
        .map_err(Error::from)?;
    let rows = blocks.into_iter().map(|block| {
        let own = held.get(&block.region_code);
        BlockRow {
            stage_id: stage.id,
            stage_name: format!("{}, {}", stage.campaign_name, stage.name),
            name: names.get(&block.region_code).cloned().unwrap_or_default(),
            holder: own.map(|o| o.user_id),
            holder_name: own.and_then(|o| people.get(&o.user_id).cloned()),
            deadline: own.and_then(|o| o.deadline),
            block,
        }
    });
    Ok(rows.collect())
}

struct Access {
    stage: StageInfo,
    actor: Actor,
    holder: bool,
    reviewer: bool,
}

async fn open(
    state: &AppState,
    member: &Member,
    id: Uuid,
    region: &str,
) -> Result<Access, ApiError> {
    let stage = agora_campaign::stage_info(&state.cx, member.0.org_id, id).await?;
    if !codes(state, &stage).await?.iter().any(|c| c == region) {
        return Err(Error::NotFound("The block").into());
    }
    let own = agora_assignment::blocks_of(&state.cx, id, Some(member.0.id)).await?;
    let holder =
        member.0.has_role(Role::FieldWorker) && own.iter().any(|b| b.region_code == region);
    let reach = agora_iam::reach(&state.cx, &member.0, &REVIEWERS, stage.campaign_id).await;
    let reviewer = match reach {
        Ok(reach) => agora_iam::covers(&reach, region),
        Err(Error::Forbidden) => false,
        Err(e) => return Err(e.into()),
    };
    if !holder && !reviewer {
        return Err(ApiError::Forbidden);
    }
    Ok(Access {
        actor: Actor::from(&member.0),
        stage,
        holder,
        reviewer,
    })
}

#[utoipa::path(get, path = "/v1/stages/{id}/blocks", operation_id = "list_blocks",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<BlockRow>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<BlockRow>>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &REVIEWERS).await?;
    let mut codes = codes(&state, &stage).await?;
    codes.retain(|c| agora_iam::covers(&reach, c));
    Ok(Json(rows(&state, &stage, &codes).await?))
}

#[utoipa::path(get, path = "/v1/me/blocks", operation_id = "list_my_blocks",
    responses((status = 200, body = Vec<BlockRow>)))]
async fn mine(
    State(state): State<AppState>,
    member: Member,
) -> Result<Json<Vec<BlockRow>>, ApiError> {
    let actor = member.need(&[Role::FieldWorker])?;
    let mut all = vec![];
    for id in agora_assignment::block_stages(&state.cx, actor.user_id).await? {
        let stage = agora_campaign::stage_info(&state.cx, actor.org_id, id).await?;
        let own = agora_assignment::blocks_of(&state.cx, id, Some(actor.user_id)).await?;
        let codes: Vec<String> = own.into_iter().map(|b| b.region_code).collect();
        all.extend(rows(&state, &stage, &codes).await?);
    }
    Ok(Json(all))
}

#[utoipa::path(post, path = "/v1/stages/{id}/blocks", operation_id = "assign_blocks",
    params(("id" = Uuid, Path)), request_body = AssignBlocks, responses((status = 204)))]
async fn assign(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<AssignBlocks>,
) -> Result<StatusCode, ApiError> {
    let actor = member.need(&REVIEWERS)?;
    let (stage, reach) = member.stage(&state, id, &REVIEWERS).await?;
    let allowed = codes(&state, &stage).await?;
    if body
        .regions
        .iter()
        .any(|r| !allowed.contains(r) || !agora_iam::covers(&reach, r))
    {
        return Err(
            Error::Invalid("Some blocks are outside this stage or your scope.".into()).into(),
        );
    }
    let (regions, to) = (&body.regions, body.to);
    agora_assignment::assign_blocks(&state.cx, actor, &stage, regions, to, body.deadline).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/stages/{id}/blocks/{region}", operation_id = "get_block",
    params(("id" = Uuid, Path), ("region" = String, Path)), responses((status = 200, body = BlockPage)))]
async fn detail(
    State(state): State<AppState>,
    member: Member,
    Path((id, region)): Path<(Uuid, String)>,
) -> Result<Json<BlockPage>, ApiError> {
    let access = open(&state, &member, id, &region).await?;
    let detail = agora_listing::block_detail(&state.cx, &access.stage, &region).await?;
    let names =
        agora_region::names(&state.cx, member.0.org_id, std::slice::from_ref(&region)).await?;
    let open = !matches!(
        detail.block.status,
        BlockStatus::Submitted | BlockStatus::Approved
    );
    Ok(Json(BlockPage {
        name: names.into_values().next().unwrap_or_default(),
        can_edit: access.holder && open && access.stage.require_running().is_ok(),
        can_review: access.reviewer,
        detail,
    }))
}

/// Only the holder of a block may change its contents.
async fn holder(
    state: &AppState,
    member: &Member,
    id: Uuid,
    region: &str,
) -> Result<Access, ApiError> {
    let access = open(state, member, id, region).await?;
    if !access.holder {
        return Err(Error::Conflict("This block is not assigned to you.".into()).into());
    }
    access.stage.require_running()?;
    Ok(access)
}

#[utoipa::path(put, path = "/v1/stages/{id}/blocks/{region}/status", operation_id = "set_block_status",
    params(("id" = Uuid, Path), ("region" = String, Path)), request_body = SetBlockStatus,
    responses((status = 204)))]
async fn set_status(
    State(state): State<AppState>,
    member: Member,
    Path((id, region)): Path<(Uuid, String)>,
    Json(body): Json<SetBlockStatus>,
) -> Result<StatusCode, ApiError> {
    let access = if body.status == BlockStatus::Submitted {
        holder(&state, &member, id, &region).await?
    } else {
        let access = open(&state, &member, id, &region).await?;
        if !access.reviewer || access.holder {
            return Err(Error::Conflict(
                "A listing must be approved by someone other than the person who filled it in."
                    .into(),
            )
            .into());
        }
        access
    };
    let Access { actor, stage, .. } = access;
    agora_listing::set_block_status(&state.cx, actor, &stage, &region, body.status, &body.note)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/stages/{id}/units", operation_id = "add_listing_unit",
    params(("id" = Uuid, Path)), request_body = NewUnit, responses((status = 200, body = SavedUnit)))]
async fn add_unit(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<NewUnit>,
) -> Result<Json<SavedUnit>, ApiError> {
    let access = holder(&state, &member, id, &body.region_code).await?;
    Ok(Json(
        agora_listing::add_unit(&state.cx, access.actor, &access.stage, body).await?,
    ))
}

#[utoipa::path(put, path = "/v1/stages/{id}/units/{unit}", operation_id = "edit_listing_unit",
    params(("id" = Uuid, Path), ("unit" = Uuid, Path)), request_body = EditUnit,
    responses((status = 200, body = SavedUnit)))]
async fn edit_unit(
    State(state): State<AppState>,
    member: Member,
    Path((id, unit)): Path<(Uuid, Uuid)>,
    Json(body): Json<EditUnit>,
) -> Result<Json<SavedUnit>, ApiError> {
    let region = agora_listing::get_unit(&state.cx, unit).await?.region_code;
    let access = holder(&state, &member, id, &region).await?;
    Ok(Json(
        agora_listing::edit_unit(&state.cx, access.actor, &access.stage, unit, body).await?,
    ))
}

#[utoipa::path(post, path = "/v1/stages/{id}/duplicates", operation_id = "settle_duplicate",
    params(("id" = Uuid, Path)), request_body = Settle, responses((status = 204)))]
async fn settle(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Settle>,
) -> Result<StatusCode, ApiError> {
    let region = agora_listing::get_unit(&state.cx, body.unit_a)
        .await?
        .region_code;
    let access = open(&state, &member, id, &region).await?;
    let pair = (body.unit_a, body.unit_b);
    let campaign = access.stage.campaign_id;
    agora_listing::settle_duplicate(&state.cx, access.actor, campaign, pair, body.remove).await?;
    Ok(StatusCode::NO_CONTENT)
}
