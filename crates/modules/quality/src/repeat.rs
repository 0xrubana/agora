//! Re-interviews and answer patterns per worker.

use std::collections::{BTreeMap, HashMap};

use agora_form::{CellValue, DataType};
use agora_iam::common::{Result, conflict, internal};
use agora_iam::{Actor, Cx, random_digits};
use agora_response::{Document, Status};
use agora_sampling::{Rng, simple};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{FlagKind, flag, unknown_share};

/// Patterns are only compared when there are enough documents.
const MIN_DOCUMENTS: usize = 5;
const MIN_WORKERS: usize = 3;

#[derive(Debug, Serialize, ToSchema)]
pub struct Reinterview {
    pub origin_id: Uuid,
    pub repeat_id: Uuid,
    pub compared: Option<i32>,
    pub matched: Option<i32>,
    /// IDs of the variables that differ.
    pub differences: Option<Vec<String>>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Pattern {
    pub user_id: Uuid,
    pub documents: i32,
    /// Average share of the most frequent answer; one means every respondent answered the same.
    pub uniformity: f64,
    pub unknown_share: f64,
    pub unusual: bool,
}

/// Randomly picks `per_worker` documents of every worker, then gives them to `to`.
pub async fn sample_repeats(
    cx: &Cx,
    actor: Actor,
    stage: Uuid,
    reach: &[String],
    per_worker: usize,
    to: Uuid,
) -> Result<usize> {
    let mut by_holder: BTreeMap<Uuid, Vec<Document>> = BTreeMap::new();
    for doc in agora_response::submitted(cx, stage).await? {
        let fits = doc.unit_id.is_some() && agora_iam::covers(reach, &doc.region_code);
        if let Some(holder) = doc.holder.filter(|h| *h != to && fits) {
            by_holder.entry(holder).or_default().push(doc);
        }
    }
    let known: Vec<Uuid> = reinterviews(cx, stage)
        .await?
        .into_iter()
        .map(|r| r.origin_id)
        .collect();
    let seed: u64 = random_digits()?.parse().map_err(internal)?;
    let mut created = 0;
    for (holder, mut docs) in by_holder {
        let already = docs.iter().filter(|d| known.contains(&d.id)).count();
        docs.retain(|d| !known.contains(&d.id));
        docs.sort_by_key(|d| d.id);
        let rng = &mut Rng::new(seed, &holder.to_string());
        let wanted = per_worker.saturating_sub(already);
        for pick in simple(rng, docs.len(), wanted, 0).main {
            let origin = &docs[pick.index];
            let repeat = agora_response::create_repeat(cx, origin, to).await?;
            sqlx::query!(
                "INSERT INTO quality.reinterview (origin_id, repeat_id, stage_id, seed, requested_by)
                 VALUES ($1, $2, $3, $4, $5)",
                origin.id,
                repeat,
                stage,
                seed.to_string(),
                actor.user_id
            )
            .execute(&cx.db)
            .await?;
            created += 1;
        }
    }
    if created == 0 {
        return conflict("Tidak ada dokumen petugas lain yang bisa dipilih untuk wawancara ulang.");
    }
    Ok(created)
}

pub async fn reinterviews(cx: &Cx, stage: Uuid) -> Result<Vec<Reinterview>> {
    Ok(sqlx::query_as!(
        Reinterview,
        "SELECT origin_id, repeat_id, compared, matched, differences, created_at
         FROM quality.reinterview WHERE stage_id = $1 ORDER BY created_at DESC",
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Compares a re-interview with the first response. Roster rows are paired by order, and text
/// answers are not compared because spelling naturally varies.
pub async fn compare(cx: &Cx, repeat: &Document) -> Result<()> {
    let origin = sqlx::query_scalar!(
        "SELECT origin_id FROM quality.reinterview WHERE repeat_id = $1",
        repeat.id
    )
    .fetch_optional(&cx.db)
    .await?;
    let Some(origin) = origin else { return Ok(()) };
    let origin = agora_response::get(cx, origin).await?;
    let form = agora_questionnaire::compiled(&cx.db, repeat.form_id, repeat.form_version).await?;
    let cells = async |doc: &Document| -> Result<Vec<Vec<CellValue>>> {
        let answers = agora_response::answers(cx, doc).await?.answers;
        Ok(agora_form::cells(&form.form, &answers))
    };
    let (first, second) = (cells(&origin).await?, cells(repeat).await?);
    let (mut compared, mut matched) = (0, 0);
    let mut differences = vec![];
    for (index, variable) in form.form.model.variables.iter().enumerate() {
        let comparable = matches!(
            variable.data_type,
            DataType::Choice { .. }
                | DataType::MultipleChoice { .. }
                | DataType::Integer
                | DataType::Decimal
                | DataType::Date
        );
        if !comparable || variable.formula.is_some() {
            continue;
        }
        let rows = first[index].len().max(second[index].len());
        let mut same = true;
        for row in 0..rows {
            let equal = first[index].get(row) == second[index].get(row);
            compared += 1;
            matched += i32::from(equal);
            same &= equal;
        }
        if !same {
            differences.push(variable.id.clone());
        }
    }
    sqlx::query!(
        "UPDATE quality.reinterview SET compared = $2, matched = $3, differences = $4, compared_at = now()
         WHERE repeat_id = $1",
        repeat.id,
        compared,
        matched,
        &differences
    )
    .execute(&cx.db)
    .await?;
    if compared > 0 && f64::from(matched) / f64::from(compared) < 0.8 {
        let detail = format!(
            "{} dari {compared} jawaban berbeda saat wawancara ulang",
            compared - matched
        );
        flag(cx, &origin, FlagKind::RepeatDiffers, &detail).await?;
    }
    Ok(())
}

pub async fn patterns(cx: &Cx, stage: Uuid) -> Result<Vec<Pattern>> {
    Ok(sqlx::query_as!(
        Pattern,
        "SELECT user_id, documents, uniformity, unknown_share, unusual FROM quality.pattern WHERE stage_id = $1",
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Recalculates the answer patterns of every worker in one stage.
pub async fn update_patterns(cx: &Cx, stage: Uuid) -> Result<()> {
    struct Tally {
        documents: usize,
        unknown: f64,
        /// Per choice variable: count per code.
        answers: HashMap<usize, HashMap<i64, usize>>,
    }
    let mut tallies: BTreeMap<Uuid, Tally> = BTreeMap::new();
    for doc in agora_response::submitted(cx, stage).await? {
        let Some(holder) = doc.holder.filter(|_| doc.status != Status::Returned) else {
            continue;
        };
        let form = agora_questionnaire::compiled(&cx.db, doc.form_id, doc.form_version).await?;
        let answers = agora_response::answers(cx, &doc).await?.answers;
        let cells = agora_form::cells(&form.form, &answers);
        let tally = tallies.entry(holder).or_insert_with(|| Tally {
            documents: 0,
            unknown: 0.0,
            answers: HashMap::new(),
        });
        tally.documents += 1;
        tally.unknown += unknown_share(&cells).1;
        for (index, variable) in form.form.model.variables.iter().enumerate() {
            let choice =
                matches!(variable.data_type, DataType::Choice { .. }) && variable.roster.is_none();
            if let (true, Some(CellValue::Number(code))) = (choice, cells[index].first()) {
                let counts = tally.answers.entry(index).or_default();
                *counts.entry(*code as i64).or_default() += 1;
            }
        }
    }
    let mut found: Vec<Pattern> = tallies
        .into_iter()
        .filter(|(_, t)| t.documents >= MIN_DOCUMENTS)
        .map(|(user_id, t)| {
            let shares: Vec<f64> = t
                .answers
                .values()
                .map(|counts| {
                    let total: usize = counts.values().sum();
                    let top = counts.values().max().copied().unwrap_or(0);
                    top as f64 / total.max(1) as f64
                })
                .collect();
            Pattern {
                user_id,
                documents: t.documents as i32,
                uniformity: shares.iter().sum::<f64>() / shares.len().max(1) as f64,
                unknown_share: t.unknown / t.documents as f64,
                unusual: false,
            }
        })
        .collect();
    mark_unusual(&mut found);
    let mut tx = cx.db.begin().await?;
    sqlx::query!("DELETE FROM quality.pattern WHERE stage_id = $1", stage)
        .execute(&mut *tx)
        .await?;
    for p in found {
        sqlx::query!(
            "INSERT INTO quality.pattern (stage_id, user_id, documents, uniformity, unknown_share, unusual)
             VALUES ($1, $2, $3, $4, $5, $6)",
            stage,
            p.user_id,
            p.documents,
            p.uniformity,
            p.unknown_share,
            p.unusual
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(tx.commit().await?)
}

/// Each worker is compared with their peers, excluding themselves, so a single deviating worker
/// cannot mask their own deviation.
fn mark_unusual(patterns: &mut [Pattern]) {
    if patterns.len() < MIN_WORKERS {
        return;
    }
    let outlier = |values: &[f64], index: usize| {
        let peers: Vec<f64> = values
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, v)| *v)
            .collect();
        let mean = peers.iter().sum::<f64>() / peers.len() as f64;
        let variance = peers.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / peers.len() as f64;
        values[index] - mean > (3.0 * variance.sqrt()).max(0.15)
    };
    let uniform: Vec<f64> = patterns.iter().map(|p| p.uniformity).collect();
    let unknown: Vec<f64> = patterns.iter().map(|p| p.unknown_share).collect();
    for (index, pattern) in patterns.iter_mut().enumerate() {
        pattern.unusual = outlier(&uniform, index) || outlier(&unknown, index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_deviations_are_flagged() {
        let worker = |uniformity: f64, unknown_share: f64| Pattern {
            user_id: Uuid::now_v7(),
            documents: 10,
            uniformity,
            unknown_share,
            unusual: false,
        };
        let mut all = [
            worker(0.6, 0.0),
            worker(0.65, 0.02),
            worker(1.0, 0.0),
            worker(0.62, 0.4),
        ];
        mark_unusual(&mut all);
        assert_eq!(all.map(|p| p.unusual), [false, false, true, true]);
    }
}
