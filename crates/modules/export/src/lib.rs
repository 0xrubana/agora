//! M15 Export: CSV, Parquet, Stata, SPSS, data dictionary, anonymisation.
//!
//! Other modules may only call this crate's public interface, never its tables.

mod build;
mod parquet;
mod spss;
mod stata;
mod table;

use agora_campaign::StageInfo;
use agora_iam::common::{Result, conflict, paragraph};
use agora_iam::{Actor, Cx, Error, text_enum};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

text_enum!(Format {
    Csv = "csv",
    Parquet = "parquet",
    Stata = "stata",
    Spss = "spss",
});
text_enum!(#[derive(PartialOrd)] Level {
    /// Public variables only, with regions down to the regency.
    Public = "umum",
    Restricted = "terbatas",
    Confidential = "rahasia",
});
text_enum!(JobStatus {
    AwaitingApproval = "menunggu_izin",
    Rejected = "ditolak",
    Queued = "antre",
    Processing = "diproses",
    Done = "selesai",
    Failed = "gagal",
});

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExportRequest {
    pub format: Format,
    pub level: Level,
    /// Codes of variables that could identify a person when combined, such as age and occupation.
    #[serde(default)]
    pub quasi: Vec<String>,
    /// Required for restricted and confidential data.
    #[serde(default)]
    pub purpose: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Job {
    pub id: Uuid,
    pub stage_id: Uuid,
    pub format: Format,
    pub level: Level,
    pub quasi: Vec<String>,
    pub purpose: String,
    pub status: JobStatus,
    pub requested_by: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    pub documents: Option<i32>,
    /// Documents with some values blanked because they were too easy to recognise.
    pub suppressed: Option<i32>,
    pub error: String,
    /// The file is still stored.
    pub ready: bool,
}

/// `approved` means the requester is entitled to grant approval themselves.
pub async fn request(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    request: ExportRequest,
    approved: bool,
) -> Result<Uuid> {
    let purpose = paragraph(&request.purpose, "Purpose", 1000)?;
    if request.level != Level::Public && purpose.is_empty() {
        return Err(Error::Invalid(
            "State the purpose for restricted or confidential data.".into(),
        ));
    }
    let (form, version) = stage.form()?;
    let form = agora_questionnaire::compiled(&cx.db, form, version).await?;
    for code in &request.quasi {
        let found = form
            .form
            .model
            .variables
            .iter()
            .any(|v| v.code == *code && v.roster.is_none());
        if !found {
            return Err(Error::Invalid(format!(
                "Variable {code} does not exist outside the member rosters."
            )));
        }
    }
    let status = if request.level == Level::Public || approved {
        JobStatus::Queued
    } else {
        JobStatus::AwaitingApproval
    };
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO export.job (id, org_id, campaign_id, stage_id, format, level, quasi, purpose, status, requested_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        id,
        stage.org_id,
        stage.campaign_id,
        stage.id,
        request.format.as_str(),
        request.level.as_str(),
        &request.quasi,
        purpose,
        status.as_str(),
        actor.user_id
    )
    .execute(&cx.db)
    .await?;
    Ok(id)
}

pub async fn jobs(cx: &Cx, campaign: Uuid) -> Result<Vec<Job>> {
    Ok(sqlx::query_as!(
        Job,
        r#"SELECT id, stage_id, format, level, quasi, purpose, status, requested_by, requested_at,
                  documents, suppressed, error, content IS NOT NULL AS "ready!"
           FROM export.job WHERE campaign_id = $1 ORDER BY requested_at DESC LIMIT 100"#,
        campaign
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn decide(cx: &Cx, actor: Actor, campaign: Uuid, id: Uuid, approve: bool) -> Result<()> {
    let done = sqlx::query!(
        "UPDATE export.job SET status = $3, decided_by = $4
         WHERE id = $1 AND campaign_id = $2 AND status = 'menunggu_izin' AND requested_by <> $4",
        id,
        campaign,
        if approve { "antre" } else { "ditolak" },
        actor.user_id
    )
    .execute(&cx.db)
    .await?;
    if done.rows_affected() == 0 {
        return conflict("This request has already been decided, or you submitted it yourself.");
    }
    Ok(())
}

/// (file name, zip contents)
pub async fn download(cx: &Cx, campaign: Uuid, id: Uuid) -> Result<(Job, Vec<u8>)> {
    let mut all = jobs(cx, campaign).await?;
    all.retain(|j| j.id == id && j.ready);
    let job = all.pop().ok_or(Error::NotFound("The export file"))?;
    let sealed = sqlx::query_scalar!(
        r#"SELECT content AS "c!" FROM export.job WHERE id = $1"#,
        id
    )
    .fetch_one(&cx.db)
    .await?;
    let bytes = cx.vault.open(id.as_bytes(), &sealed)?;
    Ok((job, bytes))
}

/// Processes one request from the queue. `false` when the queue is empty.
pub async fn work(cx: &Cx) -> Result<bool> {
    sqlx::query!("UPDATE export.job SET content = NULL WHERE content IS NOT NULL AND finished_at < now() - interval '7 days'")
        .execute(&cx.db)
        .await?;
    // Jobs whose worker died are picked up again after 15 minutes.
    let job = sqlx::query!(
        "UPDATE export.job SET status = 'diproses', started_at = now()
         WHERE id = (SELECT id FROM export.job
                     WHERE status = 'antre' OR (status = 'diproses' AND started_at < now() - interval '15 minutes')
                     ORDER BY requested_at LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING id, stage_id, format, level, quasi"
    )
    .fetch_optional(&cx.db)
    .await?;
    let Some(job) = job else { return Ok(false) };
    let made = build::build(
        cx,
        job.id,
        job.stage_id,
        job.format.into(),
        job.level.into(),
        &job.quasi,
    )
    .await;
    match made {
        Ok(file) => {
            sqlx::query!(
                "UPDATE export.job SET status = 'selesai', finished_at = now(), content = $2,
                        documents = $3, suppressed = $4 WHERE id = $1",
                job.id,
                cx.vault.seal(job.id.as_bytes(), &file.zip)?,
                file.documents as i32,
                file.suppressed.map(|n| n as i32)
            )
            .execute(&cx.db)
            .await?;
        }
        Err(e) => {
            // Internal details are for the log only.
            let shown = match &e {
                Error::Database(_) | Error::Internal(_) => {
                    eprintln!("agora-export: {e}");
                    "Something went wrong on the server.".to_owned()
                }
                other => other.to_string(),
            };
            sqlx::query!(
                "UPDATE export.job SET status = 'gagal', finished_at = now(), error = $2 WHERE id = $1",
                job.id,
                shown
            )
            .execute(&cx.db)
            .await?;
        }
    }
    Ok(true)
}
