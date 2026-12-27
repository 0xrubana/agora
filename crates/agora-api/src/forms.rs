//! `/v1/forms`: drafts, versions, and publishing of questionnaires by designers.

use agora_iam::User;
use agora_questionnaire::{
    Actor, FormDetail, FormSummary, FormVersion, NewForm, PublishDraft, SaveDraft, Saved,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::Designer,
    error::{ApiError, ErrorBody},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(detail))
        .routes(routes!(new_version))
        .routes(routes!(version, save))
        .routes(routes!(publish))
}

fn actor(user: &User) -> Actor {
    Actor {
        user_id: user.id,
        org_id: user.org_id,
    }
}

#[utoipa::path(get, path = "/v1/forms", operation_id = "list_forms", security(("sesi" = [])), responses(
    (status = 200, body = Vec<FormSummary>),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
))]
pub async fn list(
    State(state): State<AppState>,
    Designer(user): Designer,
) -> Result<Json<Vec<FormSummary>>, ApiError> {
    Ok(Json(
        agora_questionnaire::list(&state.cx.db, user.org_id).await?,
    ))
}

#[utoipa::path(post, path = "/v1/forms", operation_id = "create_form", security(("sesi" = [])),
    request_body = NewForm, responses(
    (status = 201, body = FormDetail),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn create(
    State(state): State<AppState>,
    Designer(user): Designer,
    Json(body): Json<NewForm>,
) -> Result<(StatusCode, Json<FormDetail>), ApiError> {
    let form = agora_questionnaire::create(&state.cx.db, actor(&user), body).await?;
    Ok((StatusCode::CREATED, Json(form)))
}

#[utoipa::path(get, path = "/v1/forms/{id}", operation_id = "get_form", security(("sesi" = [])),
    params(("id" = Uuid, Path)), responses(
    (status = 200, body = FormDetail),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
))]
pub async fn detail(
    State(state): State<AppState>,
    Designer(user): Designer,
    Path(id): Path<Uuid>,
) -> Result<Json<FormDetail>, ApiError> {
    Ok(Json(
        agora_questionnaire::get(&state.cx.db, user.org_id, id).await?,
    ))
}

#[utoipa::path(post, path = "/v1/forms/{id}/versions", operation_id = "new_form_version",
    security(("sesi" = [])), params(("id" = Uuid, Path)), responses(
    (status = 201, body = FormDetail),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 409, body = ErrorBody),
))]
pub async fn new_version(
    State(state): State<AppState>,
    Designer(user): Designer,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<FormDetail>), ApiError> {
    let form = agora_questionnaire::new_version(&state.cx.db, actor(&user), id).await?;
    Ok((StatusCode::CREATED, Json(form)))
}

#[utoipa::path(get, path = "/v1/forms/{id}/versions/{number}", operation_id = "get_form_version",
    security(("sesi" = [])), params(("id" = Uuid, Path), ("number" = i32, Path)), responses(
    (status = 200, body = FormVersion),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
))]
pub async fn version(
    State(state): State<AppState>,
    Designer(user): Designer,
    Path((id, number)): Path<(Uuid, i32)>,
) -> Result<Json<FormVersion>, ApiError> {
    Ok(Json(
        agora_questionnaire::get_version(&state.cx.db, user.org_id, id, number).await?,
    ))
}

#[utoipa::path(put, path = "/v1/forms/{id}/versions/{number}", operation_id = "save_form_draft",
    security(("sesi" = [])), params(("id" = Uuid, Path), ("number" = i32, Path)),
    request_body = SaveDraft, responses(
    (status = 200, body = Saved),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn save(
    State(state): State<AppState>,
    Designer(user): Designer,
    Path((id, number)): Path<(Uuid, i32)>,
    Json(body): Json<SaveDraft>,
) -> Result<Json<Saved>, ApiError> {
    Ok(Json(
        agora_questionnaire::save_draft(&state.cx.db, actor(&user), id, number, body).await?,
    ))
}

#[utoipa::path(post, path = "/v1/forms/{id}/versions/{number}/publish",
    operation_id = "publish_form_version", security(("sesi" = [])),
    params(("id" = Uuid, Path), ("number" = i32, Path)), request_body = PublishDraft, responses(
    (status = 200, body = FormDetail),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn publish(
    State(state): State<AppState>,
    Designer(user): Designer,
    Path((id, number)): Path<(Uuid, i32)>,
    Json(body): Json<PublishDraft>,
) -> Result<Json<FormDetail>, ApiError> {
    Ok(Json(
        agora_questionnaire::publish(&state.cx.db, actor(&user), id, number, body.revision).await?,
    ))
}
