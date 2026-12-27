//! `/v1/workers`, `/v1/campaigns/{id}/staff`: workers, teams, and assignment letters.

use agora_iam::{CreatedUser, Error, NewUser, Role, Scope};
use agora_workforce::{Letter, Staff, StaffInput, StaffRole, Team, TeamInput, Worker, WorkerInput};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, cawi::Visitor, error::ApiError};

const MANAGER: [Role; 1] = [Role::CampaignManager];
const READERS: [Role; 2] = [Role::CampaignManager, Role::Supervisor];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(import))
        .routes(routes!(update))
        .routes(routes!(account))
        .routes(routes!(staff))
        .routes(routes!(set_staff))
        .routes(routes!(training))
        .routes(routes!(teams, create_team))
        .routes(routes!(update_team, delete_team))
        .routes(routes!(letter))
        .routes(routes!(check_letter))
}

#[derive(Deserialize, IntoParams)]
pub struct Search {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CsvUpload {
    csv: String,
}

#[derive(Serialize, ToSchema)]
pub struct Added {
    added: usize,
}

#[derive(Deserialize, ToSchema)]
pub struct NewAccount {
    role: StaffRole,
    /// Required for supervisors, so their access is limited to one campaign.
    campaign_id: Option<Uuid>,
    /// Region code prefixes the supervisor may view; empty means all.
    #[serde(default)]
    region_code: String,
}

#[derive(Serialize, ToSchema)]
pub struct PrintedLetter {
    #[serde(flatten)]
    letter: Letter,
    /// Points to the assignment letter verification page.
    qr_svg: String,
}

#[derive(Deserialize, IntoParams)]
pub struct LetterQuery {
    /// Base address of the respondent pages.
    base_url: String,
}

#[utoipa::path(get, path = "/v1/workers", operation_id = "list_workers", params(Search),
    responses((status = 200, body = Vec<Worker>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Query(query): Query<Search>,
) -> Result<Json<Vec<Worker>>, ApiError> {
    let actor = member.need(&MANAGER)?;
    Ok(Json(
        agora_workforce::list_workers(&state.cx, actor.org_id, &query.q).await?,
    ))
}

#[utoipa::path(post, path = "/v1/workers", operation_id = "create_worker", request_body = WorkerInput,
    responses((status = 200, body = Worker)))]
async fn create(
    State(state): State<AppState>,
    member: Member,
    Json(body): Json<WorkerInput>,
) -> Result<Json<Worker>, ApiError> {
    let actor = member.need(&MANAGER)?;
    Ok(Json(
        agora_workforce::save_worker(&state.cx, actor.org_id, None, body).await?,
    ))
}

#[utoipa::path(put, path = "/v1/workers/{id}", operation_id = "update_worker",
    params(("id" = Uuid, Path)), request_body = WorkerInput, responses((status = 200, body = Worker)))]
async fn update(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkerInput>,
) -> Result<Json<Worker>, ApiError> {
    let actor = member.need(&MANAGER)?;
    Ok(Json(
        agora_workforce::save_worker(&state.cx, actor.org_id, Some(id), body).await?,
    ))
}

#[utoipa::path(post, path = "/v1/workers/import", operation_id = "import_workers", request_body = CsvUpload,
    responses((status = 200, body = Added)))]
async fn import(
    State(state): State<AppState>,
    member: Member,
    Json(body): Json<CsvUpload>,
) -> Result<Json<Added>, ApiError> {
    let actor = member.need(&MANAGER)?;
    let added = agora_workforce::import_workers(&state.cx, actor.org_id, &body.csv).await?;
    Ok(Json(Added { added }))
}

/// Creates a sign-in account for a field worker or supervisor.
#[utoipa::path(post, path = "/v1/workers/{id}/account", operation_id = "create_worker_account",
    params(("id" = Uuid, Path)), request_body = NewAccount, responses((status = 200, body = CreatedUser)))]
async fn account(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<NewAccount>,
) -> Result<Json<CreatedUser>, ApiError> {
    let actor = member.need(&MANAGER)?;
    let worker = agora_workforce::get_worker(&state.cx, actor.org_id, id).await?;
    if worker.user_id.is_some() {
        return Err(Error::Conflict("This worker already has an account.".into()).into());
    }
    if worker.email.is_empty() {
        return Err(Error::Conflict("Enter an email address for this worker first.".into()).into());
    }
    let mut scopes = vec![];
    let mut roles = vec![Role::FieldWorker];
    if body.role == StaffRole::Supervisor {
        let campaign = body
            .campaign_id
            .ok_or(Error::Invalid("Choose the campaign to supervise.".into()))?;
        let reach = member.reach(&state, campaign, &MANAGER).await?;
        if !agora_iam::covers(&reach, &body.region_code) {
            return Err(Error::Invalid("This region is outside your scope.".into()).into());
        }
        roles.push(Role::Supervisor);
        scopes.push(Scope {
            role: Role::Supervisor,
            campaign_id: Some(campaign),
            region_code: body.region_code,
        });
    }
    let new = NewUser {
        email: worker.email,
        name: worker.name,
        roles,
    };
    let created = agora_iam::create_user(&state.cx.db, actor.org_id, new).await?;
    agora_iam::set_scopes(&state.cx, actor.org_id, created.user.id, scopes).await?;
    agora_workforce::link_account(&state.cx, actor.org_id, id, created.user.id).await?;
    Ok(Json(created))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/staff", operation_id = "list_staff",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Staff>)))]
async fn staff(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Staff>>, ApiError> {
    member.reach(&state, id, &READERS).await?;
    Ok(Json(agora_workforce::staff(&state.cx, id).await?))
}

#[utoipa::path(put, path = "/v1/campaigns/{id}/staff/{worker}", operation_id = "set_staff",
    params(("id" = Uuid, Path), ("worker" = Uuid, Path)), request_body = StaffInput,
    responses((status = 204)))]
async fn set_staff(
    State(state): State<AppState>,
    member: Member,
    Path((id, worker)): Path<(Uuid, Uuid)>,
    Json(body): Json<StaffInput>,
) -> Result<StatusCode, ApiError> {
    let actor = member.need(&MANAGER)?;
    member.reach(&state, id, &MANAGER).await?;
    agora_workforce::set_staff(&state.cx, actor, id, worker, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/training", operation_id = "import_training",
    params(("id" = Uuid, Path)), request_body = CsvUpload, responses((status = 200, body = Added)))]
async fn training(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<CsvUpload>,
) -> Result<Json<Added>, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    let added = agora_workforce::import_training(&state.cx, id, &body.csv).await?;
    Ok(Json(Added { added }))
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/teams", operation_id = "list_teams",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Team>)))]
async fn teams(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Team>>, ApiError> {
    member.reach(&state, id, &READERS).await?;
    Ok(Json(agora_workforce::teams(&state.cx, id).await?))
}

#[utoipa::path(post, path = "/v1/campaigns/{id}/teams", operation_id = "create_team",
    params(("id" = Uuid, Path)), request_body = TeamInput, responses((status = 204)))]
async fn create_team(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<TeamInput>,
) -> Result<StatusCode, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    agora_workforce::save_team(&state.cx, id, None, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/v1/campaigns/{id}/teams/{team}", operation_id = "update_team",
    params(("id" = Uuid, Path), ("team" = Uuid, Path)), request_body = TeamInput, responses((status = 204)))]
async fn update_team(
    State(state): State<AppState>,
    member: Member,
    Path((id, team)): Path<(Uuid, Uuid)>,
    Json(body): Json<TeamInput>,
) -> Result<StatusCode, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    agora_workforce::save_team(&state.cx, id, Some(team), body).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/v1/campaigns/{id}/teams/{team}", operation_id = "delete_team",
    params(("id" = Uuid, Path), ("team" = Uuid, Path)), responses((status = 204)))]
async fn delete_team(
    State(state): State<AppState>,
    member: Member,
    Path((id, team)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    member.reach(&state, id, &MANAGER).await?;
    agora_workforce::delete_team(&state.cx, id, team).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/campaigns/{id}/staff/{worker}/letter", operation_id = "get_letter",
    params(("id" = Uuid, Path), ("worker" = Uuid, Path), LetterQuery),
    responses((status = 200, body = PrintedLetter)))]
async fn letter(
    State(state): State<AppState>,
    member: Member,
    Path((id, worker)): Path<(Uuid, Uuid)>,
    Query(query): Query<LetterQuery>,
) -> Result<Json<PrintedLetter>, ApiError> {
    let actor = member.need(&MANAGER)?;
    member.reach(&state, id, &MANAGER).await?;
    let letter = agora_workforce::letter(&state.cx, actor.org_id, id, worker).await?;
    let base = query.base_url.trim_end_matches('/');
    let qr_svg = agora_workforce::qr_svg(&format!("{base}/petugas/{}", letter.token))?;
    Ok(Json(PrintedLetter { letter, qr_svg }))
}

/// For respondents who want to make sure the worker in front of them is official.
#[utoipa::path(get, path = "/cawi/v1/staff/{token}", operation_id = "cawi_check_letter",
    params(("token" = String, Path)), responses((status = 200, body = Letter)))]
async fn check_letter(
    State(state): State<AppState>,
    Visitor(ip): Visitor,
    Path(token): Path<String>,
) -> Result<Json<Letter>, ApiError> {
    agora_response::rate(
        &state.cx,
        "surat tugas",
        &ip,
        60,
        time::Duration::minutes(15),
    )
    .await?;
    let found = agora_workforce::check_letter(&state.cx, &token).await?;
    Ok(Json(found.ok_or(Error::NotFound("The assignment letter"))?))
}
