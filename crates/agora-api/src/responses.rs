//! `/v1/responses`: response documents for field workers and supervisors.

use std::collections::HashMap;

use agora_iam::{Actor, Error, Role};
use agora_listing::Unit;
use agora_quality::{Flag, ReviewInput, ReviewNote};
use agora_response::{
    Author, AuthorKind, Document, DocumentAnswers, DocumentFilter, HistoryItem, Media, NewVisit,
    Status, StatusChange, Visit,
};
use agora_sync_proto::{Accepted, Submission};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{AppState, auth::Member, error::ApiError};

/// Who may open responses including identities, within their regions.
const READERS: [Role; 2] = [Role::CampaignManager, Role::Supervisor];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(mine))
        .routes(routes!(detail))
        .routes(routes!(history, push))
        .routes(routes!(submit))
        .routes(routes!(visit))
        .routes(routes!(review))
        .routes(routes!(reopen))
        .routes(routes!(replace))
        .routes(routes!(upload, media))
}

#[derive(Deserialize, IntoParams)]
pub struct ListQuery {
    status: Option<Status>,
    /// Region code prefix.
    #[serde(default)]
    region: String,
    /// Only documents with open quality flags.
    #[serde(default)]
    flagged: bool,
    #[serde(default)]
    page: u32,
}

#[derive(Serialize, ToSchema)]
pub struct DocumentRow {
    #[serde(flatten)]
    document: Document,
    unit_code: Option<String>,
    unit_name: Option<String>,
    unit_address: Option<String>,
    holder_name: Option<String>,
    #[schema(value_type = Option<String>, format = Date)]
    deadline: Option<Date>,
    /// For reviewers only.
    flags: Vec<Flag>,
}

#[derive(Serialize, ToSchema)]
pub struct DocumentRows {
    items: Vec<DocumentRow>,
    total: i64,
    page_size: i64,
}

#[derive(Serialize, ToSchema)]
pub struct DocumentDetail {
    document: Document,
    unit: Option<Unit>,
    holder_name: Option<String>,
    answers: DocumentAnswers,
    changes: Vec<StatusChange>,
    visits: Vec<Visit>,
    /// May fill in right now.
    can_edit: bool,
    /// May review, given role and region.
    can_review: bool,
    /// May reopen a final document.
    can_reopen: bool,
    notes: Vec<ReviewNote>,
    /// For reviewers only.
    flags: Vec<Flag>,
}

#[derive(Deserialize, ToSchema)]
pub struct Reason {
    reason: String,
}

pub async fn to_rows(
    state: &AppState,
    actor: Actor,
    page: agora_response::DocumentPage,
    reviewer: bool,
) -> Result<DocumentRows, ApiError> {
    let ids: Vec<Uuid> = page.items.iter().map(|d| d.id).collect();
    let deadlines = agora_assignment::deadlines(&state.cx, &ids).await?;
    let mut flags: HashMap<Uuid, Vec<Flag>> = HashMap::new();
    if reviewer {
        for flag in agora_quality::flags(&state.cx, &ids).await? {
            flags.entry(flag.response_id).or_default().push(flag);
        }
    }
    let units: Vec<Uuid> = page.items.iter().filter_map(|d| d.unit_id).collect();
    let units = agora_listing::open_units(&state.cx, &units).await?;
    let holders: Vec<Uuid> = page.items.iter().filter_map(|d| d.holder).collect();
    let names = agora_iam::user_names(&state.cx.db, actor.org_id, &holders)
        .await
        .map_err(Error::from)?;
    let items = page.items.into_iter().map(|document| {
        let unit = document.unit_id.and_then(|id| units.get(&id));
        DocumentRow {
            unit_code: unit.map(|u| u.code.clone()),
            unit_name: unit.map(|u| u.identity.name.clone()),
            unit_address: unit.map(|u| u.identity.address.clone()),
            holder_name: document.holder.and_then(|id| names.get(&id).cloned()),
            deadline: deadlines.get(&document.id).copied(),
            flags: flags.remove(&document.id).unwrap_or_default(),
            document,
        }
    });
    Ok(DocumentRows {
        items: items.collect(),
        total: page.total,
        page_size: page.page_size,
    })
}

/// A person's rights on one document.
pub struct Access {
    pub document: Document,
    pub holder: bool,
    pub reviewer: bool,
}

pub async fn open(state: &AppState, member: &Member, id: Uuid) -> Result<Access, ApiError> {
    let document = agora_response::get(&state.cx, id).await?;
    if document.org_id != member.0.org_id {
        return Err(Error::NotFound("The document").into());
    }
    let holder = document.holder == Some(member.0.id) && member.0.has_role(Role::FieldWorker);
    let reach = agora_iam::reach(&state.cx, &member.0, &READERS, document.campaign_id).await;
    let reviewer = match reach {
        Ok(reach) => agora_iam::covers(&reach, &document.region_code),
        Err(Error::Forbidden) => false,
        Err(e) => return Err(e.into()),
    };
    if !holder && !reviewer {
        return Err(ApiError::Forbidden);
    }
    Ok(Access {
        document,
        holder,
        reviewer,
    })
}

#[utoipa::path(get, path = "/v1/stages/{id}/responses", operation_id = "list_responses",
    params(("id" = Uuid, Path), ListQuery), responses((status = 200, body = DocumentRows)))]
async fn list(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Query(query): Query<ListQuery>,
) -> Result<Json<DocumentRows>, ApiError> {
    let actor = member.need(&READERS)?;
    let (_, reach) = member.stage(&state, id, &READERS).await?;
    let filter = DocumentFilter {
        stage: Some(id),
        statuses: query.status.iter().map(|s| s.as_str()).collect(),
        region: &query.region,
        only: match query.flagged {
            true => Some(agora_quality::flagged(&state.cx, id).await?),
            false => None,
        },
        page: query.page,
        ..Default::default()
    };
    let page = agora_response::list(&state.cx, actor.org_id, &reach, filter).await?;
    Ok(Json(to_rows(&state, actor, page, true).await?))
}

#[utoipa::path(get, path = "/v1/me/responses", operation_id = "list_my_responses",
    params(ListQuery), responses((status = 200, body = DocumentRows)))]
async fn mine(
    State(state): State<AppState>,
    member: Member,
    Query(query): Query<ListQuery>,
) -> Result<Json<DocumentRows>, ApiError> {
    let actor = member.need(&[Role::FieldWorker])?;
    let filter = DocumentFilter {
        holder: Some(actor.user_id),
        statuses: query.status.iter().map(|s| s.as_str()).collect(),
        region: &query.region,
        page: query.page,
        ..Default::default()
    };
    let everywhere = [String::new()];
    let page = agora_response::list(&state.cx, actor.org_id, &everywhere, filter).await?;
    Ok(Json(to_rows(&state, actor, page, false).await?))
}

#[utoipa::path(get, path = "/v1/responses/{id}", operation_id = "get_response",
    params(("id" = Uuid, Path)), responses((status = 200, body = DocumentDetail)))]
async fn detail(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentDetail>, ApiError> {
    let access = open(&state, &member, id).await?;
    let document = access.document;
    // A reviewer reveals someone else's identity, so opening it is recorded.
    if !access.holder {
        let actor = Actor::from(&member.0);
        let detail = serde_json::json!({});
        agora_notify::audit(&state.cx, actor, "buka isian", &id.to_string(), detail).await?;
    }
    let unit = match document.unit_id {
        Some(unit) => Some(agora_listing::get_unit(&state.cx, unit).await?),
        None => None,
    };
    let holders: Vec<Uuid> = document.holder.into_iter().collect();
    let names = agora_iam::user_names(&state.cx.db, member.0.org_id, &holders)
        .await
        .map_err(Error::from)?;
    Ok(Json(DocumentDetail {
        unit,
        holder_name: names.into_values().next(),
        answers: agora_response::answers(&state.cx, &document).await?,
        changes: agora_response::status_history(&state.cx, id).await?,
        visits: agora_response::visits(&state.cx, id).await?,
        can_edit: access.holder && document.status.editable(),
        can_review: access.reviewer && !access.holder,
        can_reopen: access.reviewer && member.0.has_role(Role::CampaignManager),
        notes: agora_quality::notes(&state.cx, id).await?,
        flags: match access.reviewer {
            true => agora_quality::flags(&state.cx, &[id]).await?,
            false => vec![],
        },
        document,
    }))
}

#[utoipa::path(get, path = "/v1/responses/{id}/events", operation_id = "response_history",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<HistoryItem>)))]
async fn history(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<HistoryItem>>, ApiError> {
    let access = open(&state, &member, id).await?;
    if !access.reviewer {
        return Err(ApiError::Forbidden);
    }
    let actor = Actor::from(&member.0);
    let detail = serde_json::json!({});
    agora_notify::audit(
        &state.cx,
        actor,
        "buka riwayat isian",
        &id.to_string(),
        detail,
    )
    .await?;
    Ok(Json(
        agora_response::events(&state.cx, &access.document).await?,
    ))
}

/// Only the holder of a document may change its answers.
async fn holder(
    state: &AppState,
    member: &Member,
    id: Uuid,
) -> Result<(Document, Author), ApiError> {
    let access = open(state, member, id).await?;
    if !access.holder {
        return Err(Error::Conflict("This document is held by someone else.".into()).into());
    }
    let stage = agora_campaign::find_stage(&state.cx, access.document.stage_id).await?;
    stage.require_running()?;
    let author = Author {
        kind: AuthorKind::FieldWorker,
        id: member.0.id,
    };
    Ok((access.document, author))
}

#[utoipa::path(post, path = "/v1/responses/{id}/events", operation_id = "push_events",
    params(("id" = Uuid, Path)), request_body = Submission, responses((status = 200, body = Accepted)))]
async fn push(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Submission>,
) -> Result<Json<Accepted>, ApiError> {
    let (_, author) = holder(&state, &member, id).await?;
    Ok(Json(
        agora_response::push(&state.cx, id, author, &body.events).await?,
    ))
}

#[utoipa::path(post, path = "/v1/responses/{id}/submit", operation_id = "submit_response",
    params(("id" = Uuid, Path)), responses((status = 204)))]
async fn submit(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let (_, author) = holder(&state, &member, id).await?;
    crate::submit(&state, id, author).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/responses/{id}/visits", operation_id = "add_visit",
    params(("id" = Uuid, Path)), request_body = NewVisit, responses((status = 204)))]
async fn visit(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<NewVisit>,
) -> Result<StatusCode, ApiError> {
    let (_, author) = holder(&state, &member, id).await?;
    agora_response::visit(&state.cx, id, author, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn mime(headers: &HeaderMap) -> &str {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

pub fn media_response((mime, bytes): (String, Vec<u8>)) -> Response {
    let headers = [
        (header::CONTENT_TYPE, mime),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    (headers, bytes).into_response()
}

#[utoipa::path(put, path = "/v1/responses/{id}/media/{media}", operation_id = "upload_media",
    params(("id" = Uuid, Path), ("media" = Uuid, Path)),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 200, body = Media)))]
async fn upload(
    State(state): State<AppState>,
    member: Member,
    Path((id, media)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Json<Media>, ApiError> {
    let (document, _) = holder(&state, &member, id).await?;
    Ok(Json(
        agora_response::save_media(&state.cx, &document, media, mime(&headers), &bytes).await?,
    ))
}

#[utoipa::path(get, path = "/v1/responses/{id}/media/{media}", operation_id = "get_media",
    params(("id" = Uuid, Path), ("media" = Uuid, Path)),
    responses((status = 200, body = Vec<u8>, content_type = "application/octet-stream")))]
async fn media(
    State(state): State<AppState>,
    member: Member,
    Path((id, media)): Path<(Uuid, Uuid)>,
) -> Result<Response, ApiError> {
    open(&state, &member, id).await?;
    Ok(media_response(
        agora_response::load_media(&state.cx, id, media).await?,
    ))
}

#[utoipa::path(post, path = "/v1/responses/{id}/review", operation_id = "review_response",
    params(("id" = Uuid, Path)), request_body = ReviewInput, responses((status = 204)))]
async fn review(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<ReviewInput>,
) -> Result<StatusCode, ApiError> {
    let access = open(&state, &member, id).await?;
    if !access.reviewer {
        return Err(ApiError::Forbidden);
    }
    if access.document.status == Status::Final && !member.0.has_role(Role::CampaignManager) {
        return Err(Error::Conflict(
            "A final document can only be reopened by a campaign manager.".into(),
        )
        .into());
    }
    let actor = Actor::from(&member.0);
    agora_quality::review(&state.cx, actor, &access.document, body).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reassigns a non-response case.
#[utoipa::path(post, path = "/v1/responses/{id}/reopen", operation_id = "reopen_response",
    params(("id" = Uuid, Path)), request_body = Reason, responses((status = 204)))]
async fn reopen(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Reason>,
) -> Result<StatusCode, ApiError> {
    if !open(&state, &member, id).await?.reviewer {
        return Err(ApiError::Forbidden);
    }
    let author = Author {
        kind: AuthorKind::Supervisor,
        id: member.0.id,
    };
    agora_response::change_status(&state.cx, id, author, Status::Assigned, &body.reason).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Requests a replacement for a sample unit that cannot be enumerated.
#[utoipa::path(post, path = "/v1/responses/{id}/replacement", operation_id = "request_replacement",
    params(("id" = Uuid, Path)), request_body = Reason, responses((status = 204)))]
async fn replace(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Reason>,
) -> Result<StatusCode, ApiError> {
    let document = open(&state, &member, id).await?.document;
    let draw = agora_sample::stage_draw(&state.cx, document.stage_id).await?;
    let (Some(draw), Some(unit)) = (draw, document.unit_id) else {
        return Err(Error::Conflict("This document is not part of the sample.".into()).into());
    };
    let actor = Actor::from(&member.0);
    agora_sample::request_replacement(&state.cx, actor, draw, unit, &body.reason).await?;
    Ok(StatusCode::NO_CONTENT)
}
