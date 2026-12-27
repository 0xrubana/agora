//! M08 Assignment: distributing blocks and units to workers, and transfers.
//!
//! Other modules may only call this crate's public interface, never its tables.

use std::collections::{BTreeMap, HashMap};

use agora_campaign::StageInfo;
use agora_iam::common::{Result, RowErrors, conflict, line, read_csv};
use agora_iam::{Actor, Cx};
use agora_listing::{UnitRef, distance_m};
use agora_response::Channel;
use agora_workforce::{EngagementStatus, Staff, StaffRole};
use serde::Serialize;
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Load {
    pub user_id: Uuid,
    pub code: String,
    pub name: String,
    pub team: Option<String>,
    pub assigned: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssignmentStatus {
    pub workers: Vec<Load>,
    /// Targets nobody holds yet.
    pub unassigned: usize,
    pub total: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BlockAssignment {
    pub region_code: String,
    pub user_id: Uuid,
    #[schema(value_type = Option<String>, format = Date)]
    pub deadline: Option<Date>,
}

/// Accepted workers who already have an account.
async fn crew(cx: &Cx, campaign: Uuid) -> Result<Vec<(Uuid, Staff)>> {
    let staff = agora_workforce::staff(cx, campaign).await?;
    let ready = staff
        .into_iter()
        .filter(|s| s.role == StaffRole::FieldWorker && s.status == EngagementStatus::Accepted);
    Ok(ready.filter_map(|s| Some((s.user_id?, s))).collect())
}

/// Units that already have someone filling them in.
async fn holders(
    cx: &Cx,
    stage: &StageInfo,
    units: &[UnitRef],
) -> Result<HashMap<Uuid, Option<Uuid>>> {
    agora_response::holders(cx, stage.id, units).await
}

pub async fn status(cx: &Cx, stage: &StageInfo, units: &[UnitRef]) -> Result<AssignmentStatus> {
    let held = holders(cx, stage, units).await?;
    let mut counts: HashMap<Uuid, i64> = HashMap::new();
    held.values()
        .flatten()
        .for_each(|user| *counts.entry(*user).or_default() += 1);
    let crew = crew(cx, stage.campaign_id).await?;
    Ok(AssignmentStatus {
        workers: crew
            .into_iter()
            .map(|(user_id, s)| Load {
                assigned: counts.get(&user_id).copied().unwrap_or(0),
                user_id,
                code: s.code,
                name: s.name,
                team: s.team,
            })
            .collect(),
        unassigned: units.len() - held.len(),
        total: units.len(),
    })
}

async fn record(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    items: &[(Option<Uuid>, String)],
    to: Uuid,
    deadline: Option<Date>,
    reason: &str,
) -> Result<()> {
    let mut tx = cx.db.begin().await?;
    for (response, region) in items {
        let old = sqlx::query!(
            "SELECT id, user_id FROM assignment.assignment
             WHERE stage_id = $1 AND CASE WHEN $2::uuid IS NULL
                 THEN response_id IS NULL AND region_code = $3 ELSE response_id = $2 END FOR UPDATE",
            stage.id,
            *response,
            region
        )
        .fetch_optional(&mut *tx)
        .await?;
        let id = old.as_ref().map_or_else(Uuid::now_v7, |o| o.id);
        sqlx::query!(
            "INSERT INTO assignment.assignment
                 (id, campaign_id, stage_id, response_id, region_code, user_id, deadline, assigned_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET user_id = $6, deadline = coalesce($7, assignment.deadline),
                 assigned_by = $8, updated_at = now()",
            id,
            stage.campaign_id,
            stage.id,
            *response,
            region,
            to,
            deadline,
            actor.user_id
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO assignment.assignment_history (assignment_id, from_user, to_user, by_user, reason)
             VALUES ($1, $2, $3, $4, $5)",
            id,
            old.map(|o| o.user_id),
            to,
            actor.user_id,
            reason
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(tx.commit().await?)
}

/// Gives units to one worker. Documents already submitted do not move.
pub async fn assign_units(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    units: &[UnitRef],
    to: Uuid,
    deadline: Option<Date>,
) -> Result<u64> {
    if !crew(cx, stage.campaign_id)
        .await?
        .iter()
        .any(|(user, _)| *user == to)
    {
        return conflict(
            "This worker has not been accepted in this campaign or has no account yet.",
        );
    }
    let docs = agora_response::ensure(cx, stage, units, Channel::FieldWorker).await?;
    let moved = agora_response::hand_over(cx, &docs, to).await?;
    let items: Vec<_> = docs
        .into_iter()
        .zip(units)
        .filter(|(doc, _)| moved.contains(doc))
        .map(|(doc, unit)| (Some(doc), unit.region_code.clone()))
        .collect();
    record(cx, actor, stage, &items, to, deadline, "").await?;
    Ok(moved.len() as u64)
}

/// CSV: unit, petugas (both are codes).
pub async fn assign_csv(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    units: &[UnitRef],
    csv: &str,
    deadline: Option<Date>,
) -> Result<u64> {
    let rows = read_csv(csv, &["unit", "petugas"], 100_000)?;
    let crew = crew(cx, stage.campaign_id).await?;
    let by_code: HashMap<&str, Uuid> = crew.iter().map(|(u, s)| (s.code.as_str(), *u)).collect();
    let by_unit: HashMap<&str, &UnitRef> = units.iter().map(|u| (u.code.as_str(), u)).collect();
    let mut errors = RowErrors::default();
    let mut plan: BTreeMap<Uuid, Vec<UnitRef>> = BTreeMap::new();
    for row in &rows {
        match (
            by_unit.get(row.get("unit")),
            by_code.get(row.get("petugas")),
        ) {
            (Some(unit), Some(user)) => plan.entry(*user).or_default().push((*unit).clone()),
            (None, _) => errors.push(
                row.number,
                format!("unit {} is not a target of this stage", row.get("unit")),
            ),
            (_, None) => errors.push(
                row.number,
                format!(
                    "worker {} has not been accepted or has no account yet",
                    row.get("petugas")
                ),
            ),
        }
    }
    errors.finish()?;
    let mut moved = 0;
    for (user, units) in plan {
        moved += assign_units(cx, actor, stage, &units, user, deadline).await?;
    }
    Ok(moved)
}

/// One block with its workload and centre point.
struct Lot {
    load: f64,
    center: Option<(f64, f64)>,
}

/// Distributes whole blocks by workload and distance. Returns the worker index per block.
///
/// Each block, ordered by code, goes to the worker with the lowest cost: workload relative to the
/// average, plus the distance to the blocks they already hold.
fn share(lots: &[Lot], start: &[f64]) -> Vec<usize> {
    let total: f64 = lots.iter().map(|l| l.load).sum::<f64>() + start.iter().sum::<f64>();
    let fair = (total / start.len() as f64).max(1.0);
    let centers: Vec<(f64, f64)> = lots.iter().filter_map(|l| l.center).collect();
    // Distances are normalised by the extent of the area, so they are comparable to workload.
    let span = centers
        .first()
        .map(|first| {
            centers
                .iter()
                .map(|c| distance_m(*first, *c))
                .fold(0.0, f64::max)
        })
        .unwrap_or(0.0)
        .max(1.0);
    let mut loads = start.to_vec();
    let mut held: Vec<Vec<(f64, f64)>> = vec![vec![]; start.len()];
    let mut order: Vec<usize> = (0..lots.len()).collect();
    order.sort_by(|a, b| lots[*b].load.total_cmp(&lots[*a].load).then(a.cmp(b)));
    let mut result = vec![0; lots.len()];
    for index in order {
        let lot = &lots[index];
        let cost = |w: usize| {
            let near = lot.center.map_or(0.0, |c| {
                let distances = held[w].iter().map(|h| distance_m(c, *h) / span);
                distances.fold(f64::INFINITY, f64::min)
            });
            let near = if near.is_finite() { near } else { 0.0 };
            // Workload above the average is penalised harder than distance.
            let load = (loads[w] + lot.load) / fair;
            load + (load - 1.0).max(0.0) * 4.0 + near * 0.5
        };
        let best = (0..start.len())
            .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
            .unwrap_or(0);
        loads[best] += lot.load;
        held[best].extend(lot.center);
        result[index] = best;
    }
    result
}

/// Distributes every unit nobody holds. A block always goes to a single worker.
pub async fn assign_auto(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    units: &[UnitRef],
    deadline: Option<Date>,
) -> Result<u64> {
    let crew = crew(cx, stage.campaign_id).await?;
    if crew.is_empty() {
        return conflict("No accepted worker has an account yet.");
    }
    let held = holders(cx, stage, units).await?;
    let mut blocks: BTreeMap<&str, Vec<UnitRef>> = BTreeMap::new();
    for unit in units.iter().filter(|u| !held.contains_key(&u.id)) {
        blocks
            .entry(&unit.region_code)
            .or_default()
            .push(unit.clone());
    }
    let ids: Vec<Uuid> = blocks.values().flatten().map(|u| u.id).collect();
    let opened = agora_listing::open_units(cx, &ids).await?;
    let lots: Vec<Lot> = blocks
        .values()
        .map(|members| {
            let points: Vec<_> = members
                .iter()
                .filter_map(|u| opened.get(&u.id)?.identity.point())
                .collect();
            let count = points.len() as f64;
            let sum = points
                .iter()
                .fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
            Lot {
                load: members.len() as f64,
                center: (!points.is_empty()).then_some((sum.0 / count, sum.1 / count)),
            }
        })
        .collect();
    let start: Vec<f64> = crew
        .iter()
        .map(|(user, _)| held.values().filter(|h| **h == Some(*user)).count() as f64)
        .collect();
    let shares = share(&lots, &start);
    let mut plan: Vec<Vec<UnitRef>> = vec![vec![]; crew.len()];
    for (members, worker) in blocks.into_values().zip(shares) {
        plan[worker].extend(members);
    }
    let mut moved = 0;
    for ((user, _), units) in crew.iter().zip(plan) {
        if !units.is_empty() {
            moved += assign_units(cx, actor, stage, &units, *user, deadline).await?;
        }
    }
    Ok(moved)
}

/// Transfers all open tasks, for example because a worker quit.
pub async fn transfer(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    from: Uuid,
    to: Uuid,
    reason: &str,
) -> Result<u64> {
    let reason = line(reason, "Transfer reason", 500)?;
    if from == to
        || !crew(cx, stage.campaign_id)
            .await?
            .iter()
            .any(|(user, _)| *user == to)
    {
        return conflict("Choose another worker who has been accepted and has an account.");
    }
    let docs = agora_response::open_held(cx, stage.id, from).await?;
    let ids: Vec<Uuid> = docs.iter().map(|d| d.0).collect();
    let moved = agora_response::hand_over(cx, &ids, to).await?.len() as u64;
    let mut items: Vec<_> = docs
        .into_iter()
        .map(|(id, region)| (Some(id), region))
        .collect();
    let blocks = blocks_of(cx, stage.id, Some(from)).await?;
    let blocks_moved = blocks.len() as u64;
    items.extend(blocks.into_iter().map(|b| (None, b.region_code)));
    record(cx, actor, stage, &items, to, None, &reason).await?;
    Ok(moved + blocks_moved)
}

pub async fn assign_blocks(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    codes: &[String],
    to: Uuid,
    deadline: Option<Date>,
) -> Result<()> {
    if !crew(cx, stage.campaign_id)
        .await?
        .iter()
        .any(|(user, _)| *user == to)
    {
        return conflict(
            "This worker has not been accepted in this campaign or has no account yet.",
        );
    }
    let items: Vec<_> = codes.iter().map(|c| (None, c.clone())).collect();
    record(cx, actor, stage, &items, to, deadline, "").await
}

pub async fn blocks_of(cx: &Cx, stage: Uuid, user: Option<Uuid>) -> Result<Vec<BlockAssignment>> {
    Ok(sqlx::query_as!(
        BlockAssignment,
        "SELECT region_code, user_id, deadline FROM assignment.assignment
         WHERE stage_id = $1 AND response_id IS NULL AND ($2::uuid IS NULL OR user_id = $2)
         ORDER BY region_code",
        stage,
        user
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Listing stages whose blocks are assigned to this user.
pub async fn block_stages(cx: &Cx, user: Uuid) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT DISTINCT stage_id FROM assignment.assignment WHERE user_id = $1 AND response_id IS NULL",
        user
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn deadlines(cx: &Cx, responses: &[Uuid]) -> Result<HashMap<Uuid, Date>> {
    let rows = sqlx::query!(
        r#"SELECT response_id AS "id!", deadline AS "deadline!" FROM assignment.assignment
           WHERE response_id = ANY($1) AND deadline IS NOT NULL"#,
        responses
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.deadline)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workload_is_even_and_nearby() {
        // Two distant clusters of blocks, two workers.
        let lot = |lat: f64| Lot {
            load: 10.0,
            center: Some((lat, 106.8)),
        };
        let lots = [
            lot(-6.10),
            lot(-6.90),
            lot(-6.11),
            lot(-6.91),
            lot(-6.12),
            lot(-6.92),
        ];
        let shares = share(&lots, &[0.0, 0.0]);
        assert_eq!(shares[0], shares[2]);
        assert_eq!(shares[0], shares[4]);
        assert_eq!(shares[1], shares[3]);
        assert_ne!(shares[0], shares[1]);
        // Workers who are already full get nothing more.
        assert!(share(&lots, &[60.0, 0.0]).iter().all(|w| *w == 1));
    }
}
