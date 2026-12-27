//! `/v1/audit`: catatan perubahan dan keadaan antrean surel.

use agora_iam::{Error, Role};
use agora_notify::{AuditEntry, QueueStatus};
use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{Admin, Member},
    error::ApiError,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(queue))
}

#[derive(Deserialize, IntoParams)]
pub struct AuditQuery {
    user: Option<Uuid>,
    /// Hanya catatan sebelum nomor ini, untuk halaman berikutnya.
    before: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct AuditRow {
    #[serde(flatten)]
    entry: AuditEntry,
    user_name: String,
}

#[utoipa::path(get, path = "/v1/audit", operation_id = "list_audit", params(AuditQuery),
    responses((status = 200, body = Vec<AuditRow>)))]
async fn list(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<AuditRow>>, ApiError> {
    let entries =
        agora_notify::list_audit(&state.cx, admin.org_id, query.user, query.before).await?;
    let ids: Vec<Uuid> = entries.iter().map(|e| e.user_id).collect();
    let names = agora_iam::user_names(&state.cx.db, admin.org_id, &ids)
        .await
        .map_err(Error::from)?;
    let rows = entries.into_iter().map(|entry| AuditRow {
        user_name: names.get(&entry.user_id).cloned().unwrap_or_default(),
        entry,
    });
    Ok(Json(rows.collect()))
}

#[derive(Serialize, ToSchema)]
pub struct MailStatus {
    /// Tanpa server surel, pesan hanya menunggu di antrean.
    configured: bool,
    #[serde(flatten)]
    queue: QueueStatus,
}

#[utoipa::path(get, path = "/v1/notifications", operation_id = "notification_queue",
    responses((status = 200, body = MailStatus)))]
async fn queue(
    State(state): State<AppState>,
    member: Member,
) -> Result<Json<MailStatus>, ApiError> {
    let actor = member.need(&[Role::AdminSistem, Role::ManajerKegiatan])?;
    Ok(Json(MailStatus {
        configured: agora_worker::mail_configured(),
        queue: agora_notify::queue_status(&state.cx, actor.org_id).await?,
    }))
}
