//! `/v1/stages/{id}/assignments`: pembagian unit ke petugas.

use agora_assignment::AssignmentStatus;
use agora_iam::{Error, Role};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use time::Date;

use crate::{AppState, auth::Member, error::ApiError};

const ASSIGNERS: [Role; 2] = [Role::ManajerKegiatan, Role::Pengawas];

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(status, assign))
        .routes(routes!(transfer))
}

#[derive(Deserialize, IntoParams)]
pub struct RegionQuery {
    /// Awalan kode wilayah.
    #[serde(default)]
    region: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AssignMode {
    /// Dibagi rata menurut beban dan kedekatan wilayah.
    Otomatis,
    /// Kolom `unit` dan `petugas`.
    Csv { csv: String },
    /// Semua unit yang belum dibagi di satu wilayah.
    Wilayah { region: String, to: Uuid },
}

#[derive(Deserialize, ToSchema)]
pub struct Assign {
    #[serde(flatten)]
    mode: AssignMode,
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default)]
    deadline: Option<Date>,
}

#[derive(Deserialize, ToSchema)]
pub struct Transfer {
    from: Uuid,
    to: Uuid,
    reason: String,
}

#[derive(Serialize, ToSchema)]
pub struct Assigned {
    assigned: u64,
}

#[utoipa::path(get, path = "/v1/stages/{id}/assignments", operation_id = "get_assignments",
    params(("id" = Uuid, Path), RegionQuery), responses((status = 200, body = AssignmentStatus)))]
async fn status(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Query(query): Query<RegionQuery>,
) -> Result<Json<AssignmentStatus>, ApiError> {
    let (stage, reach) = member.stage(&state, id, &ASSIGNERS).await?;
    let mut units = crate::stage_units(&state, &stage, &reach).await?;
    units.retain(|u| u.region_code.starts_with(&query.region));
    Ok(Json(
        agora_assignment::status(&state.cx, &stage, &units).await?,
    ))
}

#[utoipa::path(post, path = "/v1/stages/{id}/assignments", operation_id = "assign_units",
    params(("id" = Uuid, Path)), request_body = Assign, responses((status = 200, body = Assigned)))]
async fn assign(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Assign>,
) -> Result<Json<Assigned>, ApiError> {
    let actor = member.need(&ASSIGNERS)?;
    let (stage, reach) = member.stage(&state, id, &ASSIGNERS).await?;
    let mut units = crate::stage_units(&state, &stage, &reach).await?;
    let cx = &state.cx;
    let assigned = match body.mode {
        AssignMode::Otomatis => {
            agora_assignment::assign_auto(cx, actor, &stage, &units, body.deadline).await?
        }
        AssignMode::Csv { csv } => {
            agora_assignment::assign_csv(cx, actor, &stage, &units, &csv, body.deadline).await?
        }
        AssignMode::Wilayah { region, to } => {
            let held = agora_response::holders(cx, id, &units).await?;
            units.retain(|u| u.region_code.starts_with(&region) && !held.contains_key(&u.id));
            if units.is_empty() {
                return Err(Error::Conflict(
                    "Tidak ada unit yang belum dibagi di wilayah ini.".into(),
                )
                .into());
            }
            agora_assignment::assign_units(cx, actor, &stage, &units, to, body.deadline).await?
        }
    };
    Ok(Json(Assigned { assigned }))
}

/// Memindahkan semua tugas yang belum selesai ke petugas lain.
#[utoipa::path(post, path = "/v1/stages/{id}/assignments/transfer", operation_id = "transfer_assignments",
    params(("id" = Uuid, Path)), request_body = Transfer, responses((status = 200, body = Assigned)))]
async fn transfer(
    State(state): State<AppState>,
    member: Member,
    Path(id): Path<Uuid>,
    Json(body): Json<Transfer>,
) -> Result<Json<Assigned>, ApiError> {
    let actor = member.need(&ASSIGNERS)?;
    let (stage, reach) = member.stage(&state, id, &ASSIGNERS).await?;
    let open = agora_response::open_held(&state.cx, id, body.from).await?;
    if open
        .iter()
        .any(|(_, region)| !agora_iam::covers(&reach, region))
    {
        return Err(Error::Conflict(
            "Sebagian tugas petugas ini di luar wilayah Anda. Minta manajer kegiatan memindahkannya.".into(),
        )
        .into());
    }
    let assigned =
        agora_assignment::transfer(&state.cx, actor, &stage, body.from, body.to, &body.reason)
            .await?;
    Ok(Json(Assigned { assigned }))
}
