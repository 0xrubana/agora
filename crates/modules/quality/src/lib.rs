//! M13 Review and quality: approval, returns, re-interviews, anomaly detection.
//!
//! Other modules may only call this crate's public interface, never its tables. Quality flags are
//! input for the supervisor's review, not grounds for automatic sanctions.

mod repeat;

pub use repeat::{
    Pattern, Reinterview, compare, patterns, reinterviews, sample_repeats, update_patterns,
};

use agora_campaign::Thresholds;
use agora_form::{Answers, CellValue, DataType, Message};
use agora_iam::common::{Result, invalid, paragraph};
use agora_iam::{Actor, Cx, Error, text_enum};
use agora_listing::distance_m;
use agora_response::{Author, AuthorKind, Document, Status};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// Share of "don't know" and similar answers considered too high.
const UNKNOWN_LIMIT: f64 = 0.3;

text_enum!(Decision { Approved = "disetujui", Returned = "dikembalikan" });
text_enum!(FlagKind {
    Rule = "rule",
    FarAway = "jarak",
    TooFast = "cepat",
    DontKnow = "tidak_tahu",
    RepeatDiffers = "ulang_berbeda",
});

#[derive(Debug, Deserialize, ToSchema)]
pub struct NoteInput {
    pub variable_id: String,
    pub row_key: Option<String>,
    pub text: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReviewInput {
    pub decision: Decision,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub notes: Vec<NoteInput>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReviewNote {
    pub id: Uuid,
    pub variable_id: String,
    pub row_key: Option<String>,
    pub text: String,
    pub author: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub resolved: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Flag {
    pub id: Uuid,
    pub response_id: Uuid,
    pub kind: FlagKind,
    pub detail: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub closed: bool,
}

async fn flag(cx: &Cx, doc: &Document, kind: FlagKind, detail: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO quality.quality_flag (id, response_id, stage_id, kind, detail)
         VALUES ($1, $2, $3, $4, $5)",
        Uuid::now_v7(),
        doc.id,
        doc.stage_id,
        kind.as_str(),
        detail
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

/// First location answer outside any roster.
fn location(form: &agora_form::Form, cells: &[Vec<CellValue>]) -> Option<(f64, f64)> {
    let variables = form.model.variables.iter().zip(cells);
    variables
        .filter(|(v, _)| v.data_type == DataType::Location && v.roster.is_none())
        .find_map(|(_, cells)| match cells.first()? {
            CellValue::Other(value) => {
                Some((value["latitude"].as_f64()?, value["longitude"].as_f64()?))
            }
            _ => None,
        })
}

/// Share of answers with a special status among all answers.
fn unknown_share(cells: &[Vec<CellValue>]) -> (usize, f64) {
    let count = |f: fn(&CellValue) -> bool| cells.iter().flatten().filter(|c| f(c)).count();
    let unknown = count(|c| matches!(c, CellValue::Status(_)));
    let answered = count(|c| !matches!(c, CellValue::Empty | CellValue::NotApplicable));
    (unknown, unknown as f64 / answered.max(1) as f64)
}

/// Runs after a document is accepted. `messages` are the triggered "di server" rules.
pub async fn inspect(
    cx: &Cx,
    id: Uuid,
    messages: &[Message],
    thresholds: &Thresholds,
) -> Result<()> {
    let doc = agora_response::get(cx, id).await?;
    // A resubmission after being returned is assessed from scratch.
    sqlx::query!(
        "UPDATE quality.quality_flag SET closed_at = now() WHERE response_id = $1 AND closed_at IS NULL",
        id
    )
    .execute(&cx.db)
    .await?;
    sqlx::query!(
        "UPDATE quality.review_note SET resolved_at = now() WHERE response_id = $1 AND resolved_at IS NULL",
        id
    )
    .execute(&cx.db)
    .await?;
    if doc.kind == "ulang" {
        return compare(cx, &doc).await;
    }
    let form = agora_questionnaire::compiled(&cx.db, doc.form_id, doc.form_version).await?;
    // Rule messages may contain the respondent's name, so only the number and position are stored.
    for message in messages {
        let place = form
            .form
            .model
            .variables
            .iter()
            .find(|v| v.id == message.anchor);
        let label = place.and_then(|v| v.label.get(&form.form.model.language));
        let detail = format!("{}: {}", message.rule, label.map_or("", String::as_str));
        flag(cx, &doc, FlagKind::Rule, &detail).await?;
    }
    let answers: Answers = agora_response::answers(cx, &doc).await?.answers;
    let cells = agora_form::cells(&form.form, &answers);
    if let (Some(unit), Some(here)) = (doc.unit_id, location(&form.form, &cells)) {
        let unit = agora_listing::get_unit(cx, unit).await?;
        let distance = unit.identity.point().map(|there| distance_m(here, there));
        if let Some(far) = distance.filter(|m| *m > thresholds.distance_m) {
            let detail = format!("{far:.0} m dari titik unit");
            flag(cx, &doc, FlagKind::FarAway, &detail).await?;
        }
    }
    let (count, share) = unknown_share(&cells);
    if count >= 3 && share > UNKNOWN_LIMIT {
        let detail = format!("{:.0}% jawaban berupa status khusus", share * 100.0);
        flag(cx, &doc, FlagKind::DontKnow, &detail).await?;
    }
    let limit = agora_response::fast_limit(cx, &doc, thresholds.fast_percentile / 100.0).await?;
    if limit.is_some_and(|l| f64::from(doc.active_seconds) < l) {
        let minutes = f64::from(doc.active_seconds) / 60.0;
        let detail =
            format!("Diisi dalam {minutes:.1} menit, lebih cepat dari hampir semua dokumen lain");
        flag(cx, &doc, FlagKind::TooFast, &detail).await?;
    }
    Ok(())
}

pub async fn flags(cx: &Cx, responses: &[Uuid]) -> Result<Vec<Flag>> {
    Ok(sqlx::query_as!(
        Flag,
        r#"SELECT id, response_id, kind, detail, created_at, closed_at IS NOT NULL AS "closed!"
           FROM quality.quality_flag WHERE response_id = ANY($1) AND closed_at IS NULL ORDER BY created_at"#,
        responses
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Documents in one stage that still have open flags.
pub async fn flagged(cx: &Cx, stage: Uuid) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT DISTINCT response_id FROM quality.quality_flag
         WHERE stage_id = $1 AND closed_at IS NULL LIMIT 10000",
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn notes(cx: &Cx, response: Uuid) -> Result<Vec<ReviewNote>> {
    let rows = sqlx::query!(
        "SELECT id, variable_id, row_key, body, author, at, resolved_at
         FROM quality.review_note WHERE response_id = $1 ORDER BY at",
        response
    )
    .fetch_all(&cx.db)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(ReviewNote {
                text: cx.vault.open_json(r.id.as_bytes(), &r.body)?,
                id: r.id,
                variable_id: r.variable_id,
                row_key: r.row_key,
                author: r.author,
                at: r.at,
                resolved: r.resolved_at.is_some(),
            })
        })
        .collect()
}

/// Approves or returns. The holder of a document must not review their own work.
pub async fn review(cx: &Cx, actor: Actor, doc: &Document, input: ReviewInput) -> Result<Document> {
    if doc.holder == Some(actor.user_id) {
        return Err(Error::Conflict(
            "A document must be reviewed by someone other than the person who filled it in.".into(),
        ));
    }
    let note = paragraph(&input.note, "Notes", 2000)?;
    let returned = input.decision == Decision::Returned;
    if returned && note.is_empty() && input.notes.is_empty() {
        return invalid("Write a note about what needs to be fixed.");
    }
    let form = agora_questionnaire::compiled(&cx.db, doc.form_id, doc.form_version).await?;
    let mut sealed = vec![];
    for n in &input.notes {
        if !form
            .form
            .model
            .variables
            .iter()
            .any(|v| v.id == n.variable_id)
        {
            return invalid("A note points to a question that does not exist.");
        }
        let text = paragraph(&n.text, "Notes", 1000)?;
        if text.is_empty() {
            continue;
        }
        let id = Uuid::now_v7();
        sealed.push((id, n, cx.vault.seal_json(id.as_bytes(), &text)?));
    }
    let author = Author {
        kind: AuthorKind::Supervisor,
        id: actor.user_id,
    };
    let to = if returned {
        Status::Returned
    } else {
        Status::Approved
    };
    let doc = agora_response::change_status(cx, doc.id, author, to, &note).await?;
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "INSERT INTO quality.review (id, response_id, decision, note, reviewer) VALUES ($1, $2, $3, $4, $5)",
        Uuid::now_v7(),
        doc.id,
        input.decision.as_str(),
        note,
        actor.user_id
    )
    .execute(&mut *tx)
    .await?;
    for (id, n, body) in sealed {
        sqlx::query!(
            "INSERT INTO quality.review_note (id, response_id, variable_id, row_key, body, author)
             VALUES ($1, $2, $3, $4, $5, $6)",
            id,
            doc.id,
            n.variable_id,
            n.row_key,
            body,
            actor.user_id
        )
        .execute(&mut *tx)
        .await?;
    }
    if !returned {
        sqlx::query!(
            "UPDATE quality.quality_flag SET closed_at = now(), closed_by = $2
             WHERE response_id = $1 AND closed_at IS NULL",
            doc.id,
            actor.user_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(doc)
}
