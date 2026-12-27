//! The respondent entrance. Its replies never reveal whether a unit is registered.

use agora_campaign::StageInfo;
use agora_iam::common::{Result, conflict, invalid, line};
use agora_iam::{Cx, Error, random_digits, random_token};
use agora_listing::Identity;
use serde::Deserialize;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::document::{Document, Status, get};
use crate::links::{LinkKind, Verification, code_hash, token_hash};

const SESSION: Duration = Duration::hours(12);

/// A link that is still valid.
#[derive(Clone, Debug)]
pub struct Link {
    pub id: Uuid,
    pub org_id: Uuid,
    pub stage_id: Uuid,
    pub kind: LinkKind,
    pub unit_id: Option<Uuid>,
    pub region_code: String,
    pub quota: Option<i32>,
    pub used: i32,
    pub verification: Verification,
}

pub struct RespondentSession {
    pub id: Uuid,
    pub document: Document,
    pub stage: StageInfo,
}

#[derive(Debug)]
pub enum Opened {
    /// Generic link: the respondent fills in personal details first.
    Generic(Box<Link>),
    /// The response already contains confidential data, so the personal code is required.
    NeedsResume,
    Session {
        token: String,
        expires_at: OffsetDateTime,
        /// Shown once, to continue at another time.
        resume_code: Option<String>,
    },
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartRequest {
    /// Last part of the generic link address.
    pub token: String,
    pub name: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub region_code: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub email_code: String,
}

/// Limits the rate per key. Keys are hashed, so IP addresses are not stored.
pub async fn rate(cx: &Cx, action: &str, who: &str, max: i32, window: Duration) -> Result<()> {
    let hits = sqlx::query_scalar!(
        "INSERT INTO response.rate AS r (key, hits, window_start) VALUES ($1, 1, now())
         ON CONFLICT (key) DO UPDATE SET
             hits = CASE WHEN r.window_start < now() - make_interval(secs => $2)
                         THEN 1 ELSE least(r.hits + 1, 1000000) END,
             window_start = CASE WHEN r.window_start < now() - make_interval(secs => $2)
                                 THEN now() ELSE r.window_start END
         RETURNING hits",
        cx.vault.hash("laju", &format!("{action}\n{who}")),
        window.as_seconds_f64()
    )
    .fetch_one(&cx.db)
    .await?;
    if hits > max {
        return Err(Error::TooMany);
    }
    Ok(())
}

/// Finds a link by its address or by access code.
pub async fn find_link(cx: &Cx, token: &str, code: &str) -> Result<Link> {
    let row = sqlx::query!(
        "SELECT id, org_id, stage_id, kind, unit_id, region_code, quota, used, verification,
                revoked_at, expires_at
         FROM response.access_link WHERE token_hash = $1 OR code_hash = $2",
        token_hash(cx, token),
        code_hash(cx, "kode-akses", code)
    )
    .fetch_optional(&cx.db)
    .await?;
    let Some(row) = row.filter(|r| r.revoked_at.is_none()) else {
        return invalid("This link or access code is not valid. Check your invitation again.");
    };
    if row.expires_at <= OffsetDateTime::now_utc() {
        return conflict("The period for answering through this link has ended.");
    }
    Ok(Link {
        id: row.id,
        org_id: row.org_id,
        stage_id: row.stage_id,
        kind: row.kind.into(),
        unit_id: row.unit_id,
        region_code: row.region_code,
        quota: row.quota,
        used: row.used,
        verification: row.verification.into(),
    })
}

pub async fn link_running(cx: &Cx, link: &Link) -> Result<StageInfo> {
    let stage = agora_campaign::find_stage(cx, link.stage_id).await?;
    match stage.require_running() {
        Ok(()) => Ok(stage),
        Err(_) => conflict("This survey is not accepting responses right now."),
    }
}

pub async fn open_link(cx: &Cx, link: Link, resume_code: &str) -> Result<Opened> {
    link_running(cx, &link).await?;
    let Some(unit) = link.unit_id else {
        return Ok(Opened::Generic(Box::new(link)));
    };
    let doc = sqlx::query!(
        "SELECT id, holder, status, sensitive, resume_hash FROM response.response
         WHERE stage_id = $1 AND unit_id = $2 AND kind = 'utama'",
        link.stage_id,
        unit
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The document"))?;
    if doc.holder.is_some() || doc.status == Status::NonResponse.as_str() {
        return conflict(
            "A field worker is handling this response. Contact them or the survey organiser.",
        );
    }
    let known = doc.resume_hash.is_some();
    if known && doc.sensitive && doc.resume_hash != Some(code_hash(cx, "lanjut", resume_code)) {
        if resume_code.trim().is_empty() {
            return Ok(Opened::NeedsResume);
        }
        return invalid("The personal code is wrong.");
    }
    sqlx::query!(
        "UPDATE response.access_link SET opened_at = coalesce(opened_at, now()) WHERE id = $1",
        link.id
    )
    .execute(&cx.db)
    .await?;
    sqlx::query!(
        "UPDATE response.response SET link_id = $2, channel = 'tautan_unik' WHERE id = $1",
        doc.id,
        link.id
    )
    .execute(&cx.db)
    .await?;
    new_session(cx, doc.id, link.id, !known).await
}

async fn new_session(cx: &Cx, response: Uuid, link: Uuid, issue_code: bool) -> Result<Opened> {
    let token = random_token()?;
    let expires_at = OffsetDateTime::now_utc() + SESSION;
    let mut tx = cx.db.begin().await?;
    let resume_code = match issue_code {
        true => {
            let code = random_token()?[..10].to_owned();
            sqlx::query!(
                "UPDATE response.response SET resume_hash = $2 WHERE id = $1",
                response,
                code_hash(cx, "lanjut", &code)
            )
            .execute(&mut *tx)
            .await?;
            Some(format!("{}-{}", &code[..5], &code[5..]))
        }
        false => None,
    };
    sqlx::query!("DELETE FROM response.respondent_session WHERE expires_at < now()")
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "INSERT INTO response.respondent_session (id, token_hash, response_id, link_id, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
        Uuid::now_v7(),
        cx.vault.hash("sesi-responden", &token),
        response,
        link,
        expires_at
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Opened::Session {
        token,
        expires_at,
        resume_code,
    })
}

/// Continues a generic link response with the personal code.
pub async fn resume(cx: &Cx, code: &str) -> Result<Opened> {
    let doc = sqlx::query!(
        r#"SELECT r.id, r.link_id AS "link_id!", r.holder, l.revoked_at, l.stage_id
           FROM response.response r JOIN response.access_link l ON l.id = r.link_id
           WHERE r.resume_hash = $1"#,
        code_hash(cx, "lanjut", code)
    )
    .fetch_optional(&cx.db)
    .await?;
    let Some(doc) = doc.filter(|d| d.holder.is_none() && d.revoked_at.is_none()) else {
        return invalid("This personal code is not valid. Check your notes again.");
    };
    new_session(cx, doc.id, doc.link_id, false).await
}

/// Creates an email verification code. It is returned for the notification module to send.
pub async fn request_email_code(cx: &Cx, link: &Link, email: &str) -> Result<String> {
    if link.verification != Verification::Email {
        return invalid("This link does not use email verification.");
    }
    let code = random_digits()?;
    sqlx::query!(
        "INSERT INTO response.email_check (id, link_id, email_hash, code_hash, expires_at)
         VALUES ($1, $2, $3, $4, now() + interval '15 minutes')",
        Uuid::now_v7(),
        link.id,
        email_hash(cx, email),
        code_hash(cx, "email", &code)
    )
    .execute(&cx.db)
    .await?;
    Ok(code)
}

fn email_hash(cx: &Cx, email: &str) -> Vec<u8> {
    cx.vault.hash("alamat-email", &email.trim().to_lowercase())
}

/// `eligible` holds the target units of this stage when it uses a sample; other units are not
/// counted.
pub async fn start(
    cx: &Cx,
    link: &Link,
    stage: &StageInfo,
    request: StartRequest,
    eligible: Option<&[Uuid]>,
) -> Result<Opened> {
    let (form, version) = stage.form()?;
    let name = line(&request.name, "Name", 200)?;
    let address = line(&request.address, "Address", 400)?;
    let mut region = link.region_code.clone();
    match link.verification {
        Verification::Without => {}
        Verification::RegionCode => {
            region = request.region_code.trim().to_owned();
            let known = !region.is_empty()
                && region.starts_with(&link.region_code)
                && agora_region::unknown_codes(cx, link.org_id, std::slice::from_ref(&region))
                    .await?
                    .is_empty();
            if !known {
                return invalid("The region code does not match. Check your notification letter.");
            }
        }
        Verification::Email => {
            // Attempts are counted first, so concurrent guesses stay limited.
            let checked = sqlx::query_scalar!(
                r#"UPDATE response.email_check SET attempts = attempts + 1
                   WHERE id = (SELECT id FROM response.email_check
                               WHERE link_id = $1 AND email_hash = $2 AND expires_at > now()
                               ORDER BY expires_at DESC LIMIT 1) AND attempts < 5
                   RETURNING code_hash = $3 AS "ok!""#,
                link.id,
                email_hash(cx, &request.email),
                code_hash(cx, "email", &request.email_code)
            )
            .fetch_optional(&cx.db)
            .await?;
            if checked != Some(true) {
                return invalid("The code from the email is wrong or has expired.");
            }
        }
    }
    let identity = Identity {
        name,
        address,
        email: request.email.trim().to_lowercase(),
        ..Default::default()
    };
    let matched = agora_listing::match_unit(cx, stage.campaign_id, &region, &identity.name)
        .await?
        .filter(|unit| eligible.is_none_or(|e| e.contains(unit)));

    let id = Uuid::now_v7();
    let mut tx = cx.db.begin().await?;
    let slot = sqlx::query!(
        "UPDATE response.access_link SET used = used + 1, opened_at = coalesce(opened_at, now())
         WHERE id = $1 AND (quota IS NULL OR used < quota)",
        link.id
    )
    .execute(&mut *tx)
    .await?;
    if slot.rows_affected() == 0 {
        return conflict("The quota for this link has been reached.");
    }
    // A unit that already has a document is not overwritten; this response joins the review queue.
    let taken = match matched {
        Some(unit) => {
            sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM response.response
                       WHERE stage_id = $1 AND unit_id = $2 AND kind = 'utama') AS "e!""#,
                stage.id,
                unit
            )
            .fetch_one(&mut *tx)
            .await?
        }
        None => false,
    };
    let unit = matched.filter(|_| !taken);
    sqlx::query!(
        "INSERT INTO response.response
             (id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, region_code,
              channel, counted, link_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'tautan_generik', $9, $10)",
        id,
        stage.org_id,
        stage.campaign_id,
        stage.id,
        form,
        version,
        unit,
        region,
        unit.is_some(),
        link.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO response.match_candidate (response_id, stage_id, region_code, identity, match_key, status)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        stage.id,
        region,
        cx.vault.seal_json(id.as_bytes(), &identity)?,
        cx.vault.hash("calon", &agora_listing::normalize(&identity.name)),
        if unit.is_some() { "dicocokkan" } else { "menunggu" }
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    new_session(cx, id, link.id, true).await
}

pub async fn session(cx: &Cx, token: &str) -> Result<Option<RespondentSession>> {
    let row = sqlx::query!(
        "SELECT id, response_id FROM response.respondent_session
         WHERE token_hash = $1 AND expires_at > now()",
        cx.vault.hash("sesi-responden", token)
    )
    .fetch_optional(&cx.db)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let document = get(cx, row.response_id).await?;
    let stage = agora_campaign::find_stage(cx, document.stage_id).await?;
    Ok(Some(RespondentSession {
        id: row.id,
        document,
        stage,
    }))
}
