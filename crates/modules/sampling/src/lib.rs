//! M07 Sampling: design storage, draws, reserves, and weights. The algorithms are in
//! `agora-sampling`.
//!
//! Other modules may only call this crate's public interface, never its tables.

use std::collections::{BTreeMap, HashMap};

use agora_campaign::{StageInfo, StageKind};
use agora_iam::common::{Result, conflict, internal, invalid, line};
use agora_iam::{Actor, Cx, Error, text_enum};
use agora_listing::UnitRef;
use agora_sampling::{ALGORITHM, Rng, Selection, pps_systematic, simple, systematic};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

text_enum!(SampleTarget { Block = "blok", Unit = "unit" });
text_enum!(Method {
    Random = "acak",
    Systematic = "sistematik",
    /// Simple random within each stratum.
    Stratified = "berstrata",
    /// Probability proportional to size, within each stratum.
    PpsSystematic = "pps_sistematik",
    /// Units inside the blocks of an earlier draw.
    TwoStage = "dua_tahap",
});
text_enum!(PickStatus {
    Selected = "terpilih",
    Reserve = "cadangan",
    Replaced = "diganti",
});

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DrawRequest {
    pub name: String,
    pub target: SampleTarget,
    pub method: Method,
    /// Frozen frame, required for drawing units.
    pub frame_id: Option<Uuid>,
    /// The block draw, for two-stage only.
    pub parent_id: Option<Uuid>,
    /// Sample size: overall, per stratum, or per block, depending on the method.
    pub n: u32,
    #[serde(default)]
    pub reserve: u32,
    /// Specific sizes per stratum; other strata use `n`.
    #[serde(default)]
    pub per_stratum: BTreeMap<String, u32>,
    /// For repeating a draw; empty means one is generated.
    #[serde(default)]
    pub seed: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Draw {
    pub id: Uuid,
    pub name: String,
    pub target: SampleTarget,
    pub method: Method,
    pub frame_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub seed: String,
    pub algorithm: String,
    #[serde(with = "time::serde::rfc3339")]
    pub drawn_at: OffsetDateTime,
    pub selected: i64,
    pub reserves: i64,
    pub waiting: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SampleUnit {
    pub position: i32,
    pub unit_id: Option<Uuid>,
    pub code: String,
    pub region_code: String,
    pub stratum: String,
    pub status: PickStatus,
    pub probability: f64,
    /// Base weight: one divided by the selection probability.
    pub weight: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Replacement {
    pub id: Uuid,
    pub draw_id: Uuid,
    pub code: String,
    pub region_code: String,
    pub reason: String,
    pub requested_by: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
}

/// A candidate before the draw.
struct Item {
    unit_id: Option<Uuid>,
    code: String,
    region: String,
    stratum: String,
    size: f64,
    /// Probability of the previous stage.
    prior: f64,
}

struct Picked {
    item: usize,
    status: PickStatus,
    probability: f64,
}

fn draw_groups(items: &[Item], request: &DrawRequest, seed: u64) -> Result<Vec<Picked>> {
    // Draw group: one for the whole frame, per stratum, or per block.
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, item) in items.iter().enumerate() {
        let key = match request.method {
            Method::Random | Method::Systematic => String::new(),
            Method::Stratified | Method::PpsSystematic => item.stratum.clone(),
            Method::TwoStage => item.region.clone(),
        };
        groups.entry(key).or_default().push(index);
    }
    if let Some(unknown) = request
        .per_stratum
        .keys()
        .find(|k| !groups.contains_key(*k))
    {
        return invalid(format!("Stratum {unknown} does not exist in the frame."));
    }
    let mut picked = vec![];
    for (key, members) in groups {
        let n = *request.per_stratum.get(&key).unwrap_or(&request.n) as usize;
        let reserve = request.reserve as usize;
        // The label includes the group, so one block can be redrawn on its own.
        let rng = &mut Rng::new(seed, &key);
        let selection: Selection = match request.method {
            Method::Random | Method::Stratified => simple(rng, members.len(), n, reserve),
            Method::Systematic | Method::TwoStage => systematic(rng, members.len(), n, reserve),
            Method::PpsSystematic => {
                let sizes: Vec<f64> = members.iter().map(|i| items[*i].size).collect();
                pps_systematic(rng, &sizes, n, reserve)
            }
        };
        let typical = selection.main.first().map_or(1.0, |p| p.probability);
        picked.extend(selection.main.iter().map(|p| Picked {
            item: members[p.index],
            status: PickStatus::Selected,
            probability: p.probability * items[members[p.index]].prior,
        }));
        picked.extend(selection.reserve.iter().map(|i| Picked {
            item: members[*i],
            status: PickStatus::Reserve,
            probability: typical * items[members[*i]].prior,
        }));
    }
    Ok(picked)
}

pub async fn draw(cx: &Cx, actor: Actor, campaign: Uuid, mut request: DrawRequest) -> Result<Draw> {
    let info = agora_campaign::get(cx, actor.org_id, campaign).await?;
    request.name = line(&request.name, "Draw name", 120)?;
    if request.n == 0 || request.n > 1_000_000 {
        return invalid("The sample size must be greater than zero.");
    }
    let items: Vec<Item> = match request.target {
        SampleTarget::Block => {
            if request.method == Method::TwoStage {
                return invalid("The two-stage method draws units, not blocks.");
            }
            request.frame_id = None;
            request.parent_id = None;
            let blocks = agora_region::blocks(cx, actor.org_id, &info.regions).await?;
            let missing = blocks.iter().filter(|b| b.size.is_none()).count();
            if request.method == Method::PpsSystematic && missing > 0 {
                return conflict(format!(
                    "{missing} census blocks have no size yet. Upload the regions again with the ukuran column."
                ));
            }
            let item = |b: agora_region::Block| Item {
                unit_id: None,
                region: b.code.clone(),
                code: b.code,
                stratum: b.stratum,
                size: f64::from(b.size.unwrap_or(0)),
                prior: 1.0,
            };
            blocks.into_iter().map(item).collect()
        }
        SampleTarget::Unit => {
            let Some(frame) = request.frame_id else {
                return invalid("Choose a frozen frame.");
            };
            let units = agora_listing::frame_units(cx, campaign, frame).await?;
            let blocks: Option<HashMap<String, f64>> = match (request.method, request.parent_id) {
                (Method::TwoStage, Some(parent)) => {
                    let parent = get(cx, campaign, parent).await?;
                    if parent.target != SampleTarget::Block {
                        return invalid("The first stage must be a block draw.");
                    }
                    let picks = units_of(cx, campaign, parent.id).await?;
                    let selected = picks
                        .into_iter()
                        .filter(|u| u.status == PickStatus::Selected);
                    Some(selected.map(|u| (u.code, u.probability)).collect())
                }
                (Method::TwoStage, None) => {
                    return invalid("Choose a block draw as the first stage.");
                }
                _ => {
                    request.parent_id = None;
                    None
                }
            };
            let item = |u: agora_listing::FrameUnit| {
                let prior = match &blocks {
                    Some(blocks) => *blocks.get(&u.region_code)?,
                    None => 1.0,
                };
                Some(Item {
                    unit_id: Some(u.unit_id),
                    code: u.code,
                    region: u.region_code,
                    stratum: u.stratum,
                    size: f64::from(u.size),
                    prior,
                })
            };
            units.into_iter().filter_map(item).collect()
        }
    };
    if items.is_empty() {
        return conflict("Nothing can be drawn: the frame is empty for this selection.");
    }
    let seed: u64 = match request
        .seed
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(text) => text
            .parse()
            .map_err(|_| Error::Invalid("The seed must be a positive whole number.".into()))?,
        None => {
            let mut bytes = [0u8; 8];
            getrandom::fill(&mut bytes).map_err(internal)?;
            u64::from_be_bytes(bytes)
        }
    };
    request.seed = Some(seed.to_string());
    let picked = draw_groups(&items, &request, seed)?;
    if picked.is_empty() {
        return conflict("Nothing was selected. Check the unit sizes in the frame.");
    }

    let id = Uuid::now_v7();
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "INSERT INTO sample.sample_draw
             (id, campaign_id, name, target, method, frame_id, parent_id, params, seed, algorithm, drawn_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        id,
        campaign,
        request.name,
        request.target.as_str(),
        request.method.as_str(),
        request.frame_id,
        request.parent_id,
        serde_json::to_value(&request).map_err(internal)?,
        seed.to_string(),
        ALGORITHM,
        actor.user_id
    )
    .execute(&mut *tx)
    .await?;
    let column = |f: fn(&Item) -> &String| -> Vec<String> {
        picked.iter().map(|p| f(&items[p.item]).clone()).collect()
    };
    let units: Vec<Option<Uuid>> = picked.iter().map(|p| items[p.item].unit_id).collect();
    let statuses: Vec<String> = picked
        .iter()
        .map(|p| p.status.as_str().to_owned())
        .collect();
    let probabilities: Vec<f64> = picked.iter().map(|p| p.probability.min(1.0)).collect();
    sqlx::query!(
        "INSERT INTO sample.sample_unit
             (draw_id, position, unit_id, code, region_code, stratum, status, probability)
         SELECT $1, u.n, u.unit, u.code, u.region, u.stratum, u.status, u.p
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[], $7::float8[])
              WITH ORDINALITY AS u (unit, code, region, stratum, status, p, n)",
        id,
        &units as &[Option<Uuid>],
        &column(|i| &i.code),
        &column(|i| &i.region),
        &column(|i| &i.stratum),
        &statuses,
        &probabilities
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(cx, campaign, id).await
}

pub async fn list(cx: &Cx, campaign: Uuid) -> Result<Vec<Draw>> {
    Ok(sqlx::query_as!(
        Draw,
        r#"SELECT id, name, target, method, frame_id, parent_id, seed, algorithm, drawn_at,
                  (SELECT count(*) FROM sample.sample_unit u WHERE u.draw_id = d.id AND u.status = 'terpilih') AS "selected!",
                  (SELECT count(*) FROM sample.sample_unit u WHERE u.draw_id = d.id AND u.status = 'cadangan') AS "reserves!",
                  (SELECT count(*) FROM sample.replacement r WHERE r.draw_id = d.id AND r.status = 'menunggu') AS "waiting!"
           FROM sample.sample_draw d WHERE campaign_id = $1 ORDER BY drawn_at DESC"#,
        campaign
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn get(cx: &Cx, campaign: Uuid, id: Uuid) -> Result<Draw> {
    let mut found = list(cx, campaign).await?;
    found.retain(|d| d.id == id);
    found.pop().ok_or(Error::NotFound("The sample draw"))
}

pub async fn units_of(cx: &Cx, campaign: Uuid, draw: Uuid) -> Result<Vec<SampleUnit>> {
    Ok(sqlx::query_as!(
        SampleUnit,
        r#"SELECT u.position, u.unit_id, u.code, u.region_code, u.stratum, u.status, u.probability,
                  1 / u.probability AS "weight!"
           FROM sample.sample_unit u JOIN sample.sample_draw d ON d.id = u.draw_id
           WHERE u.draw_id = $1 AND d.campaign_id = $2 ORDER BY u.position"#,
        draw,
        campaign
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Uses the result of a unit draw for one enumeration stage.
pub async fn use_for_stage(cx: &Cx, stage: &StageInfo, draw: Uuid) -> Result<()> {
    if stage.kind != StageKind::Enumeration {
        return invalid("Samples are only used in enumeration stages.");
    }
    if get(cx, stage.campaign_id, draw).await?.target != SampleTarget::Unit {
        return invalid("Choose a unit draw, not a block draw.");
    }
    sqlx::query!(
        "INSERT INTO sample.stage_draw (stage_id, draw_id) VALUES ($1, $2)
         ON CONFLICT (stage_id) DO UPDATE SET draw_id = excluded.draw_id",
        stage.id,
        draw
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

pub async fn stage_draw(cx: &Cx, stage: Uuid) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar!(
        "SELECT draw_id FROM sample.stage_draw WHERE stage_id = $1",
        stage
    )
    .fetch_optional(&cx.db)
    .await?)
}

/// Target units of the stage: the selected sample, or every unit when the stage uses no sample.
pub async fn stage_units(cx: &Cx, stage: &StageInfo, reach: &[String]) -> Result<Vec<UnitRef>> {
    if stage_draw(cx, stage.id).await?.is_none() {
        return agora_listing::stage_units(cx, stage, reach).await;
    }
    let rows = sqlx::query!(
        r#"SELECT u.unit_id AS "unit_id!", u.code, u.region_code
           FROM sample.sample_unit u JOIN sample.stage_draw s ON s.draw_id = u.draw_id
           WHERE s.stage_id = $1 AND u.status = 'terpilih' AND u.unit_id IS NOT NULL
             AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(u.region_code, p))
           ORDER BY u.region_code, u.code"#,
        stage.id,
        reach
    )
    .fetch_all(&cx.db)
    .await?;
    let units = rows.into_iter().map(|r| UnitRef {
        id: r.unit_id,
        code: r.code,
        region_code: r.region_code,
    });
    Ok(units.collect())
}

/// Selected blocks in this campaign, to distribute to listing workers. `None` when no blocks were
/// drawn, meaning every block is listed.
pub async fn selected_blocks(cx: &Cx, campaign: Uuid) -> Result<Option<Vec<String>>> {
    let draws = list(cx, campaign).await?;
    let Some(draw) = draws.iter().find(|d| d.target == SampleTarget::Block) else {
        return Ok(None);
    };
    let units = units_of(cx, campaign, draw.id).await?;
    let chosen = units
        .into_iter()
        .filter(|u| u.status == PickStatus::Selected);
    Ok(Some(chosen.map(|u| u.code).collect()))
}

/// Base weight per unit for one stage; empty without a sample.
pub async fn weights(cx: &Cx, stage: Uuid) -> Result<HashMap<Uuid, f64>> {
    let rows = sqlx::query!(
        r#"SELECT u.unit_id AS "unit_id!", u.probability
           FROM sample.sample_unit u JOIN sample.stage_draw s ON s.draw_id = u.draw_id
           WHERE s.stage_id = $1 AND u.unit_id IS NOT NULL AND u.status = 'terpilih'"#,
        stage
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.unit_id, 1.0 / r.probability))
        .collect())
}

pub async fn request_replacement(
    cx: &Cx,
    actor: Actor,
    draw: Uuid,
    unit: Uuid,
    reason: &str,
) -> Result<()> {
    let reason = line(reason, "Reason", 500)?;
    let position = sqlx::query_scalar!(
        "SELECT position FROM sample.sample_unit WHERE draw_id = $1 AND unit_id = $2 AND status = 'terpilih'",
        draw,
        unit
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The sample unit"))?;
    sqlx::query!(
        "INSERT INTO sample.replacement (id, draw_id, position, reason, requested_by)
         VALUES ($1, $2, $3, $4, $5)",
        Uuid::now_v7(),
        draw,
        position,
        reason,
        actor.user_id
    )
    .execute(&cx.db)
    .await
    .map_err(agora_iam::common::unique(
        "A replacement for this unit has already been requested.",
    ))?;
    Ok(())
}

pub async fn replacements(cx: &Cx, campaign: Uuid, reach: &[String]) -> Result<Vec<Replacement>> {
    Ok(sqlx::query_as!(
        Replacement,
        "SELECT r.id, r.draw_id, u.code, u.region_code, r.reason, r.requested_by, r.requested_at
         FROM sample.replacement r
         JOIN sample.sample_unit u ON u.draw_id = r.draw_id AND u.position = r.position
         JOIN sample.sample_draw d ON d.id = r.draw_id
         WHERE d.campaign_id = $1 AND r.status = 'menunggu'
           AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(u.region_code, p))
         ORDER BY r.requested_at",
        campaign,
        reach
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Approving takes the next reserve in the same block, or in the same stratum when the block has
/// run out of reserves. The replacement inherits the probability of the unit it replaces.
pub async fn decide_replacement(cx: &Cx, actor: Actor, id: Uuid, approve: bool) -> Result<()> {
    let mut tx = cx.db.begin().await?;
    let row = sqlx::query!(
        r#"SELECT r.draw_id, r.position, u.region_code, u.stratum, u.probability, d.method, r.requested_by
           FROM sample.replacement r
           JOIN sample.sample_unit u ON u.draw_id = r.draw_id AND u.position = r.position
           JOIN sample.sample_draw d ON d.id = r.draw_id
           WHERE r.id = $1 AND r.status = 'menunggu' FOR UPDATE OF r, d"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound("The replacement request"))?;
    if row.requested_by == actor.user_id {
        return conflict("A replacement must be approved by someone other than the requester.");
    }
    let mut new_position = None;
    if approve {
        let found = sqlx::query_scalar!(
            "SELECT position FROM sample.sample_unit
             WHERE draw_id = $1 AND status = 'cadangan'
               AND (region_code = $2 OR ($3 <> 'dua_tahap' AND ($3 IN ('acak', 'sistematik') OR stratum = $4)))
             ORDER BY region_code <> $2, position LIMIT 1",
            row.draw_id,
            row.region_code,
            row.method,
            row.stratum
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(reserve) = found else {
            return conflict("There are no reserves left for this unit.");
        };
        sqlx::query!(
            "UPDATE sample.sample_unit SET status = 'diganti' WHERE draw_id = $1 AND position = $2",
            row.draw_id,
            row.position
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE sample.sample_unit SET status = 'terpilih', probability = $3
             WHERE draw_id = $1 AND position = $2",
            row.draw_id,
            reserve,
            row.probability
        )
        .execute(&mut *tx)
        .await?;
        new_position = Some(reserve);
    }
    sqlx::query!(
        "UPDATE sample.replacement SET status = $2, new_position = $3, decided_by = $4, decided_at = now()
         WHERE id = $1",
        id,
        if approve { "disetujui" } else { "ditolak" },
        new_position,
        actor.user_id
    )
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}
