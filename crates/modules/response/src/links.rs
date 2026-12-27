//! Respondent links from the manager's side: invitations, generic links, and the matching queue.

use agora_campaign::StageInfo;
use agora_iam::common::{Result, conflict, invalid, line, optional_line};
use agora_iam::{Actor, Cx, Error, text_enum};
use agora_listing::{Identity, UnitRef};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::document::{Channel, Status, ensure};

text_enum!(LinkKind { Unique = "unik", Generic = "generik" });
text_enum!(Verification {
    Without = "tanpa",
    /// The code is sent to the respondent's email.
    Email = "email",
    /// The respondent types the region code from the notification letter.
    RegionCode = "kode_wilayah",
});

#[derive(Debug, Serialize, ToSchema)]
pub struct AccessLink {
    pub id: Uuid,
    pub kind: LinkKind,
    pub label: String,
    pub unit_id: Option<Uuid>,
    pub region_code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    pub quota: Option<i32>,
    pub used: i32,
    pub verification: Verification,
    #[serde(with = "time::serde::rfc3339::option")]
    pub revoked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub opened_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub reminded_at: Option<OffsetDateTime>,
    /// Document status, for unique links only.
    pub status: Option<Status>,
    /// Documents submitted through this link.
    pub submitted: i64,
    /// Last part of the link address. Secret for unique links.
    pub token: String,
}

/// Contents of the invitation for one unit.
#[derive(Debug, Serialize, ToSchema)]
pub struct Invitation {
    pub link_id: Uuid,
    pub unit_id: Uuid,
    pub token: String,
    /// Access code to type from the letter.
    pub code: String,
    pub done: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewGenericLink {
    pub label: String,
    #[serde(default)]
    pub region_code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    pub quota: Option<i32>,
    pub verification: Verification,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Candidate {
    pub response_id: Uuid,
    pub region_code: String,
    pub identity: Identity,
    /// The unit with the same name in the same region, if there is exactly one.
    pub suggestion: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

pub(crate) fn token(cx: &Cx, id: Uuid, generation: i32) -> String {
    cx.vault.derive("tautan", &format!("{id}:{generation}"), 24)
}

fn code(cx: &Cx, id: Uuid, generation: i32) -> String {
    cx.vault
        .derive("kode-akses", &format!("{id}:{generation}"), 10)
}

pub(crate) fn token_hash(cx: &Cx, token: &str) -> Vec<u8> {
    cx.vault.hash("tautan", &token.trim().to_uppercase())
}

/// Codes may be typed with spaces, dashes, and lower-case letters.
pub(crate) fn code_hash(cx: &Cx, purpose: &str, code: &str) -> Vec<u8> {
    let clean: String = code.chars().filter(char::is_ascii_alphanumeric).collect();
    cx.vault.hash(purpose, &clean.to_uppercase())
}

fn future(at: OffsetDateTime) -> Result<()> {
    if at <= OffsetDateTime::now_utc() {
        return invalid("The link deadline must be in the future.");
    }
    Ok(())
}

/// Invitations for units that have none. Documents held by a worker are skipped. Returns the number
/// of new invitations.
pub async fn create_unique(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    units: &[UnitRef],
    expires_at: OffsetDateTime,
) -> Result<u64> {
    future(expires_at)?;
    ensure(cx, stage, units, Channel::UniqueLink).await?;
    let ids: Vec<Uuid> = units.iter().map(|_| Uuid::now_v7()).collect();
    let unit_ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    let tokens: Vec<Vec<u8>> = ids
        .iter()
        .map(|id| token_hash(cx, &token(cx, *id, 1)))
        .collect();
    let codes: Vec<Vec<u8>> = ids
        .iter()
        .map(|id| code_hash(cx, "kode-akses", &code(cx, *id, 1)))
        .collect();
    let done = sqlx::query!(
        "INSERT INTO response.access_link
             (id, org_id, campaign_id, stage_id, kind, unit_id, region_code, token_hash, code_hash,
              expires_at, created_by)
         SELECT l.id, $1, $2, $3, 'unik', l.unit, r.region_code, l.token, l.code, $4, $5
         FROM unnest($6::uuid[], $7::uuid[], $8::bytea[], $9::bytea[]) AS l (id, unit, token, code)
         JOIN response.response r ON r.stage_id = $3 AND r.unit_id = l.unit AND r.kind = 'utama'
         WHERE r.holder IS NULL AND r.status IN ('ditugaskan', 'dikerjakan', 'dikembalikan')
         ON CONFLICT DO NOTHING",
        actor.org_id,
        stage.campaign_id,
        stage.id,
        expires_at,
        actor.user_id,
        &ids,
        &unit_ids,
        &tokens,
        &codes
    )
    .execute(&cx.db)
    .await?;
    Ok(done.rows_affected())
}

pub async fn create_generic(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    new: NewGenericLink,
) -> Result<Uuid> {
    stage.form()?;
    let label = line(&new.label, "Link name", 120)?;
    let region = optional_line(&new.region_code, "Region code", 32)?;
    future(new.expires_at)?;
    if new.quota.is_some_and(|q| q < 1) {
        return invalid("The quota must be greater than zero.");
    }
    if !region.is_empty() {
        let codes = [region.clone()];
        if !agora_region::unknown_codes(cx, actor.org_id, &codes)
            .await?
            .is_empty()
        {
            return invalid(format!("Region code {region} does not exist."));
        }
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO response.access_link
             (id, org_id, campaign_id, stage_id, kind, label, region_code, token_hash, expires_at,
              quota, verification, created_by)
         VALUES ($1, $2, $3, $4, 'generik', $5, $6, $7, $8, $9, $10, $11)",
        id,
        actor.org_id,
        stage.campaign_id,
        stage.id,
        label,
        region,
        token_hash(cx, &token(cx, id, 1)),
        new.expires_at,
        new.quota,
        new.verification.as_str(),
        actor.user_id
    )
    .execute(&cx.db)
    .await?;
    Ok(id)
}

pub async fn list_links(
    cx: &Cx,
    stage: Uuid,
    kind: LinkKind,
    reach: &[String],
    page: u32,
) -> Result<Vec<AccessLink>> {
    let rows = sqlx::query!(
        r#"SELECT l.id, l.kind, l.label, l.unit_id, l.region_code, l.expires_at, l.quota, l.used,
                  l.verification, l.revoked_at, l.opened_at, l.reminded_at, l.generation,
                  (SELECT r.status FROM response.response r
                   WHERE r.stage_id = l.stage_id AND r.unit_id = l.unit_id AND r.kind = 'utama') AS status,
                  (SELECT count(*) FROM response.response r
                   WHERE r.link_id = l.id AND r.submitted_at IS NOT NULL) AS "submitted!"
           FROM response.access_link l
           WHERE l.stage_id = $1 AND l.kind = $2
             AND EXISTS (SELECT 1 FROM unnest($3::text[]) p WHERE starts_with(l.region_code, p))
           ORDER BY l.region_code, l.created_at, l.id LIMIT 100 OFFSET $4"#,
        stage,
        kind.as_str(),
        reach,
        i64::from(page.max(1) - 1) * 100
    )
    .fetch_all(&cx.db)
    .await?;
    let links = rows.into_iter().map(|r| AccessLink {
        token: token(cx, r.id, r.generation),
        id: r.id,
        kind: r.kind.into(),
        label: r.label,
        unit_id: r.unit_id,
        region_code: r.region_code,
        expires_at: r.expires_at,
        quota: r.quota,
        used: r.used,
        verification: r.verification.into(),
        revoked_at: r.revoked_at,
        opened_at: r.opened_at,
        reminded_at: r.reminded_at,
        status: r.status.map(Status::from),
        submitted: r.submitted,
    });
    Ok(links.collect())
}

/// Invitations that are still valid. `reminder` includes only the unfinished ones and records when
/// they were reminded.
pub async fn invitations(
    cx: &Cx,
    stage: Uuid,
    reach: &[String],
    reminder: bool,
) -> Result<Vec<Invitation>> {
    let rows = sqlx::query!(
        r#"SELECT l.id, l.unit_id AS "unit_id!", l.generation, l.expires_at,
                  r.status NOT IN ('ditugaskan', 'dikerjakan', 'dikembalikan') AS "done!"
           FROM response.access_link l
           JOIN response.response r ON r.stage_id = l.stage_id AND r.unit_id = l.unit_id AND r.kind = 'utama'
           WHERE l.stage_id = $1 AND l.kind = 'unik' AND l.revoked_at IS NULL AND l.expires_at > now()
             AND r.holder IS NULL
             AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(l.region_code, p))
           ORDER BY l.region_code, l.id"#,
        stage,
        reach
    )
    .fetch_all(&cx.db)
    .await?;
    let items: Vec<Invitation> = rows
        .into_iter()
        .filter(|r| !(reminder && r.done))
        .map(|r| Invitation {
            token: token(cx, r.id, r.generation),
            code: code(cx, r.id, r.generation),
            link_id: r.id,
            unit_id: r.unit_id,
            done: r.done,
            expires_at: r.expires_at,
        })
        .collect();
    if reminder {
        let ids: Vec<Uuid> = items.iter().map(|i| i.link_id).collect();
        sqlx::query!(
            "UPDATE response.access_link SET reminded_at = now() WHERE id = ANY($1)",
            &ids
        )
        .execute(&cx.db)
        .await?;
    }
    Ok(items)
}

pub async fn revoke(cx: &Cx, stage: Uuid, id: Uuid) -> Result<()> {
    let mut tx = cx.db.begin().await?;
    let done = sqlx::query!(
        "UPDATE response.access_link SET revoked_at = now()
         WHERE id = $1 AND stage_id = $2 AND revoked_at IS NULL",
        id,
        stage
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound("The link"));
    }
    sqlx::query!(
        "DELETE FROM response.respondent_session WHERE link_id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// The old link and code stop working immediately. The personal code is replaced too, for
/// respondents who lost it.
pub async fn reissue(cx: &Cx, stage: Uuid, id: Uuid, expires_at: OffsetDateTime) -> Result<()> {
    future(expires_at)?;
    let mut tx = cx.db.begin().await?;
    let link = sqlx::query!(
        "SELECT generation, unit_id FROM response.access_link
         WHERE id = $1 AND stage_id = $2 AND kind = 'unik' FOR UPDATE",
        id,
        stage
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound("The link"))?;
    let generation = link.generation + 1;
    sqlx::query!(
        "UPDATE response.access_link
         SET generation = $2, token_hash = $3, code_hash = $4, expires_at = $5, revoked_at = NULL,
             opened_at = NULL
         WHERE id = $1",
        id,
        generation,
        token_hash(cx, &token(cx, id, generation)),
        code_hash(cx, "kode-akses", &code(cx, id, generation)),
        expires_at
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM response.respondent_session WHERE link_id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE response.response SET resume_hash = NULL
         WHERE stage_id = $1 AND unit_id = $2 AND kind = 'utama'",
        stage,
        link.unit_id
    )
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

pub async fn candidates(cx: &Cx, stage: &StageInfo, reach: &[String]) -> Result<Vec<Candidate>> {
    let rows = sqlx::query!(
        "SELECT response_id, region_code, identity, created_at FROM response.match_candidate
         WHERE stage_id = $1 AND status = 'menunggu'
           AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(region_code, p))
         ORDER BY created_at LIMIT 200",
        stage.id,
        reach
    )
    .fetch_all(&cx.db)
    .await?;
    let mut items = vec![];
    for r in rows {
        let identity: Identity = cx.vault.open_json(r.response_id.as_bytes(), &r.identity)?;
        let suggestion =
            agora_listing::match_unit(cx, stage.campaign_id, &r.region_code, &identity.name)
                .await?;
        items.push(Candidate {
            response_id: r.response_id,
            region_code: r.region_code,
            identity,
            suggestion,
            created_at: r.created_at,
        });
    }
    Ok(items)
}

/// Matches a generic response with a unit, or keeps it separate from the estimates.
pub async fn decide_candidate(
    cx: &Cx,
    actor: Actor,
    response: Uuid,
    unit: Option<(Uuid, String)>,
) -> Result<()> {
    let mut tx = cx.db.begin().await?;
    if let Some((unit, region)) = &unit {
        sqlx::query!(
            "UPDATE response.response SET unit_id = $2, region_code = $3, counted = true WHERE id = $1",
            response,
            unit,
            region
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => Error::Conflict(
                "This unit already has a document. Keep this response separate, or choose another unit.".into(),
            ),
            _ => e.into(),
        })?;
    }
    let done = sqlx::query!(
        "UPDATE response.match_candidate SET status = $2, decided_by = $3, decided_at = now()
         WHERE response_id = $1 AND status = 'menunggu'",
        response,
        if unit.is_some() {
            "dicocokkan"
        } else {
            "terpisah"
        },
        actor.user_id
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return conflict("This response has already been decided.");
    }
    Ok(tx.commit().await?)
}
