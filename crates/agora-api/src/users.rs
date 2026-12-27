//! `/v1/users`: pengelolaan pengguna oleh admin sistem, terbatas pada organisasinya.

use agora_iam::{CreatedUser, NewUser, Role, Scope, UpdateUser, User, UserPage};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::Admin,
    error::{ApiError, ErrorBody},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(detail, update))
        .routes(routes!(reset_password))
        .routes(routes!(scopes, set_scopes))
}

/// Peran superadmin hanya bisa diberikan oleh superadmin.
fn protect(admin: &User, roles: &[Role]) -> Result<(), ApiError> {
    if roles.contains(&Role::Superadmin) && !admin.is_superadmin() {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

/// Akun superadmin hanya bisa diubah oleh superadmin.
async fn protect_account(state: &AppState, admin: &User, id: Uuid) -> Result<(), ApiError> {
    let user = agora_iam::get_user(&state.cx.db, admin.org_id, id).await?;
    protect(admin, &user.roles)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    /// Potongan nama atau email.
    #[serde(default)]
    #[param(required = false)]
    q: String,
    /// Mulai dari 1.
    #[serde(default)]
    #[param(required = false)]
    page: u32,
}

#[utoipa::path(get, path = "/v1/users", security(("sesi" = [])), params(ListQuery), responses(
    (status = 200, body = UserPage),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
))]
pub async fn list(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Query(query): Query<ListQuery>,
) -> Result<Json<UserPage>, ApiError> {
    Ok(Json(
        agora_iam::list_users(&state.cx.db, admin.org_id, &query.q, query.page).await?,
    ))
}

#[utoipa::path(post, path = "/v1/users", security(("sesi" = [])), request_body = NewUser, responses(
    (status = 201, body = CreatedUser),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn create(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Json(body): Json<NewUser>,
) -> Result<(StatusCode, Json<CreatedUser>), ApiError> {
    protect(&admin, &body.roles)?;
    let created = agora_iam::create_user(&state.cx.db, admin.org_id, body).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(get, path = "/v1/users/{id}", security(("sesi" = [])),
    params(("id" = Uuid, Path)), responses(
    (status = 200, body = User),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
))]
pub async fn detail(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(id): Path<Uuid>,
) -> Result<Json<User>, ApiError> {
    Ok(Json(
        agora_iam::get_user(&state.cx.db, admin.org_id, id).await?,
    ))
}

#[utoipa::path(put, path = "/v1/users/{id}", security(("sesi" = [])),
    params(("id" = Uuid, Path)), request_body = UpdateUser, responses(
    (status = 200, body = User),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 409, body = ErrorBody),
    (status = 422, body = ErrorBody),
))]
pub async fn update(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUser>,
) -> Result<Json<User>, ApiError> {
    protect(&admin, &body.roles)?;
    protect_account(&state, &admin, id).await?;
    Ok(Json(
        agora_iam::update_user(&state.cx.db, admin.org_id, id, body).await?,
    ))
}

#[utoipa::path(post, path = "/v1/users/{id}/password", security(("sesi" = [])),
    params(("id" = Uuid, Path)), responses(
    (status = 200, body = CreatedUser),
    (status = 401, body = ErrorBody),
    (status = 403, body = ErrorBody),
    (status = 404, body = ErrorBody),
    (status = 409, body = ErrorBody),
))]
pub async fn reset_password(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(id): Path<Uuid>,
) -> Result<Json<CreatedUser>, ApiError> {
    protect_account(&state, &admin, id).await?;
    Ok(Json(
        agora_iam::reset_password(&state.cx.db, &admin, id).await?,
    ))
}

#[utoipa::path(get, path = "/v1/users/{id}/scopes", operation_id = "list_scopes",
    params(("id" = Uuid, Path)), responses((status = 200, body = Vec<Scope>)))]
pub async fn scopes(
    State(state): State<AppState>,
    Admin(user): Admin,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Scope>>, ApiError> {
    Ok(Json(
        agora_iam::list_scopes(&state.cx, user.org_id, id).await?,
    ))
}

/// Mengganti semua cakupan. Peran tanpa cakupan berlaku untuk semua kegiatan dan wilayah.
#[utoipa::path(put, path = "/v1/users/{id}/scopes", operation_id = "set_scopes",
    params(("id" = Uuid, Path)), request_body = Vec<Scope>, responses((status = 204)))]
pub async fn set_scopes(
    State(state): State<AppState>,
    Admin(user): Admin,
    Path(id): Path<Uuid>,
    Json(body): Json<Vec<Scope>>,
) -> Result<StatusCode, ApiError> {
    for campaign in body.iter().filter_map(|s| s.campaign_id) {
        agora_campaign::get(&state.cx, user.org_id, campaign).await?;
    }
    agora_iam::set_scopes(&state.cx, user.org_id, id, body).await?;
    Ok(StatusCode::NO_CONTENT)
}
