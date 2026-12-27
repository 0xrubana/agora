//! Respondent links from the manager's side: invitations, generic links, and the matching queue.

use std::collections::HashMap;

use agora_campaign::StageInfo;
use agora_iam::{Error, Role};
use agora_listing::Unit;
use agora_notify::Email;
use agora_response::{AccessLink, Candidate, Invitation, LinkKind, NewGenericLink};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, error::ApiError};

const MANAGER: [Role; 1] = [Role::CampaignManager];
const HANDLERS: [Role; 2] = [Role::CampaignManager, Role::Supervisor];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create_generic))
        .routes(routes!(invite))
        .routes(routes!(invitation_list))
        .routes(routes!(email))
        .routes(routes!(revoke))
        .routes(routes!(reissue))
        .routes(routes!(candidates))
        .routes(routes!(decide))
}

#[derive(Deserialize, IntoParams)]
pub struct LinkQuery {
    kind: LinkKind,
    #[serde(default)]
    page: u32,
}

#[derive(Deserialize, ToSchema)]
pub struct Invite {
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
pub struct Invited {
    created: u64,
}

/// One row of the invitation file, to be printed as a letter.
#[derive(Serialize, ToSchema)]
pub struct InvitationRow {
    #[serde(flatten)]
    invitation: Invitation,
    unit_code: String,
    region_code: String,
    name: String,
    address: String,
    email: String,
}

#[derive(Deserialize, ToSchema)]
pub struct SendEmail {
    /// Base address of the respondent pages, for example `https://isi.contoh.id`.
    base_url: String,
    subject: String,
    /// May contain {nama}, {tautan}, {kode}, and {batas}.
    body: String,
}

#[derive(Serialize, ToSchema)]
pub struct SentEmail {
    queued: usize,
    /// Unfinished invitations whose unit has no email.
    without_email: usize,
}

#[derive(Deserialize, ToSchema)]
pub struct Decide {
    /// Code of the matching unit; empty to keep the response separate.
    unit_code: Option<String>,
}

#[utoipa::path(get, path = "/v1/stages/{id}/links", operation_id = "list_links",
    params(("id" = Uuid, Path), LinkQuery), responses((status = 200, body = Vec<AccessLink>)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Query(query): Query<LinkQuery>,
) -> Result<Json<Vec<AccessLink>>, ApiError> {
    let (_, reach) = member.stage(&state, id, &MANAGER).await?;
    let mut links =
        agora_response::list_links(&state.cx, id, query.kind, &reach, query.page).await?;
    // An invitation is identified by its unit.
    let ids: Vec<Uuid> = links.iter().filter_map(|l| l.unit_id).collect();
    let units = agora_listing::open_units(&state.cx, &ids).await?;
    for link in &mut links {
        if let Some(unit) = link.unit_id.and_then(|id| units.get(&id)) {
            link.label = format!("{}, {}", unit.code, unit.identity.name);
        }
    }
    Ok(Json(links))
}

#[utoipa::path(post, path = "/v1/stages/{id}/links", operation_id = "create_generic_link",
    params(("id" = Uuid, Path)), request_body = NewGenericLink, responses((status = 201)))]
async fn create_generic(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<NewGenericLink>,
) -> Result<StatusCode, ApiError> {
    let (stage, _) = member.stage(&state, id, &MANAGER).await?;
    let actor = member.need(&MANAGER)?;
    agora_response::create_generic(&state.cx, actor, &stage, body).await?;
    Ok(StatusCode::CREATED)
}

#[utoipa::path(post, path = "/v1/stages/{id}/invitations", operation_id = "create_invitations",
    params(("id" = Uuid, Path)), request_body = Invite, responses((status = 200, body = Invited)))]
async fn invite(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Invite>,
) -> Result<Json<Invited>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &MANAGER).await?;
    let actor = member.need(&MANAGER)?;
    let units = crate::stage_units(&state, &stage, &reach).await?;
    if units.is_empty() {
        return Err(Error::Conflict(
            "There are no units to invite yet. Upload the unit list first.".into(),
        )
        .into());
    }
    let created =
        agora_response::create_unique(&state.cx, actor, &stage, &units, body.expires_at).await?;
    Ok(Json(Invited { created }))
}

async fn rows(
    state: &AppState,
    stage: &StageInfo,
    reach: &[String],
    reminder: bool,
) -> Result<Vec<InvitationRow>, ApiError> {
    let items = agora_response::invitations(&state.cx, stage.id, reach, reminder).await?;
    let ids: Vec<Uuid> = items.iter().map(|i| i.unit_id).collect();
    let mut units: HashMap<Uuid, Unit> = agora_listing::open_units(&state.cx, &ids).await?;
    Ok(items
        .into_iter()
        .filter_map(|invitation| {
            let unit = units.remove(&invitation.unit_id)?;
            Some(InvitationRow {
                invitation,
                unit_code: unit.code,
                region_code: unit.region_code,
                name: unit.identity.name,
                address: unit.identity.address,
                email: unit.identity.email,
            })
        })
        .collect())
}

#[utoipa::path(get, path = "/v1/stages/{id}/invitations", operation_id = "list_invitations",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<InvitationRow>)))]
async fn invitation_list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<InvitationRow>>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &MANAGER).await?;
    let actor = member.need(&MANAGER)?;
    let rows = rows(&state, &stage, &reach, false).await?;
    let detail = serde_json::json!({ "jumlah": rows.len() });
    agora_notify::audit(&state.cx, actor, "unduh undangan", &id.to_string(), detail).await?;
    Ok(Json(rows))
}

#[utoipa::path(post, path = "/v1/stages/{id}/invitations/email", operation_id = "email_invitations",
    params(("id" = Uuid, Path)), request_body = SendEmail, responses((status = 200, body = SentEmail)))]
async fn email(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<SendEmail>,
) -> Result<Json<SentEmail>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &MANAGER).await?;
    stage.require_running()?;
    let subject = agora_iam::common::line(&body.subject, "Email subject", 200)?;
    let text = agora_iam::common::paragraph(&body.body, "Email body", 5000)?;
    if !text.contains("{tautan}") {
        return Err(Error::Invalid("The email body must contain {tautan}.".into()).into());
    }
    let base = body.base_url.trim_end_matches('/');
    let items = rows(&state, &stage, &reach, true).await?;
    let (with, without): (Vec<_>, Vec<_>) = items.into_iter().partition(|r| !r.email.is_empty());
    let emails = with.into_iter().map(|r| {
        let until = r.invitation.expires_at.date();
        Email {
            to: r.email,
            subject: subject.clone(),
            body: text
                .replace("{tautan}", &format!("{base}/u/{}", r.invitation.token))
                .replace("{code}", &r.invitation.code)
                .replace("{batas}", &until.to_string())
                .replace("{nama}", &r.name),
        }
    });
    let queued = agora_notify::enqueue(&state.cx, stage.org_id, emails.collect()).await?;
    Ok(Json(SentEmail {
        queued,
        without_email: without.len(),
    }))
}

#[utoipa::path(delete, path = "/v1/stages/{id}/links/{link}", operation_id = "revoke_link",
    params(("id" = Uuid, Path), ("link" = Uuid, Path)), responses((status = 204)))]
async fn revoke(
    State(state): State<AppState>,
    member: Member,
    Path((id, link)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    member.stage(&state, id, &MANAGER).await?;
    agora_response::revoke(&state.cx, id, link).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/stages/{id}/links/{link}/reissue", operation_id = "reissue_link",
    params(("id" = Uuid, Path), ("link" = Uuid, Path)), request_body = Invite, responses((status = 204)))]
async fn reissue(
    State(state): State<AppState>,
    member: Member,
    Path((id, link)): Path<(Uuid, Uuid)>,
    Json(body): Json<Invite>,
) -> Result<StatusCode, ApiError> {
    member.stage(&state, id, &MANAGER).await?;
    agora_response::reissue(&state.cx, id, link, body.expires_at).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/stages/{id}/candidates", operation_id = "list_candidates",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<CandidateRow>)))]
async fn candidates(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CandidateRow>>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &HANDLERS).await?;
    let items = agora_response::candidates(&state.cx, &stage, &reach).await?;
    let ids: Vec<Uuid> = items.iter().filter_map(|c| c.suggestion).collect();
    let units = agora_listing::open_units(&state.cx, &ids).await?;
    let rows = items.into_iter().map(|candidate| CandidateRow {
        suggested_unit: candidate.suggestion.and_then(|id| units.get(&id).cloned()),
        candidate,
    });
    Ok(Json(rows.collect()))
}

#[derive(Serialize, ToSchema)]
pub struct CandidateRow {
    #[serde(flatten)]
    candidate: Candidate,
    suggested_unit: Option<Unit>,
}

#[utoipa::path(post, path = "/v1/responses/{id}/match", operation_id = "decide_candidate",
    params(("id" = Uuid, Path)), request_body = Decide, responses((status = 204)))]
async fn decide(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Decide>,
) -> Result<StatusCode, ApiError> {
    let actor = member.need(&HANDLERS)?;
    let doc = agora_response::get(&state.cx, id).await?;
    let (stage, reach) = member.stage(&state, doc.stage_id, &HANDLERS).await?;
    if !agora_iam::covers(&reach, &doc.region_code) {
        return Err(ApiError::Forbidden);
    }
    let unit = match body
        .unit_code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        None => None,
        Some(code) => {
            let units = crate::stage_units(&state, &stage, &reach).await?;
            let unit = units
                .into_iter()
                .find(|u| u.code.eq_ignore_ascii_case(code));
            let unit = unit.ok_or_else(|| {
                Error::Invalid(format!("Unit code {code} is not a target of this stage."))
            })?;
            Some((unit.id, unit.region_code))
        }
    };
    agora_response::decide_candidate(&state.cx, actor, id, unit).await?;
    Ok(StatusCode::NO_CONTENT)
}
