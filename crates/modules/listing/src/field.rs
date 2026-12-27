//! Listing in the field, block approval, duplicate candidates, and frame freezing.

use agora_campaign::StageInfo;
use agora_iam::common::{Result, conflict, invalid, paragraph, unique};
use agora_iam::{Actor, Cx, Error, text_enum};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::unit::{Identity, NewUnit, Row, Unit, UnitKind, distance_m, match_key, normalize};

const MAX_BLOCK_UNITS: usize = 5000;

text_enum!(BlockStatus {
    /// No units listed yet.
    NotStarted = "belum",
    InProgress = "dikerjakan",
    Submitted = "diajukan",
    Approved = "disahkan",
    Returned = "dikembalikan",
});

#[derive(Debug, Serialize, ToSchema)]
pub struct Block {
    pub region_code: String,
    pub status: BlockStatus,
    pub note: String,
    pub units: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BlockDetail {
    pub block: Block,
    pub units: Vec<Unit>,
    pub duplicates: Vec<Duplicate>,
}

/// Two units that may be the same. The supervisor decides.
#[derive(Debug, Serialize, ToSchema)]
pub struct Duplicate {
    pub unit_a: Uuid,
    pub unit_b: Uuid,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SavedUnit {
    pub unit: Unit,
    /// The point is outside the census block polygon.
    pub outside: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditUnit {
    pub revision: i32,
    pub size: i32,
    pub identity: Identity,
    pub active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Frame {
    pub id: Uuid,
    pub version: i32,
    pub units: i32,
    pub digest: String,
    #[serde(with = "time::serde::rfc3339")]
    pub frozen_at: OffsetDateTime,
}

#[derive(Clone, Debug)]
pub struct FrameUnit {
    pub unit_id: Uuid,
    pub code: String,
    pub region_code: String,
    pub stratum: String,
    pub size: i32,
}

/// A block may be changed as long as it has not been submitted or approved.
async fn open_block(conn: &mut PgConnection, stage: &StageInfo, region: &str) -> Result<()> {
    let status = sqlx::query_scalar!(
        "INSERT INTO listing.block AS b (stage_id, region_code, campaign_id, status)
         VALUES ($1, $2, $3, 'dikerjakan')
         ON CONFLICT (stage_id, region_code) DO UPDATE
             SET status = CASE WHEN b.status = 'dikembalikan' THEN 'dikerjakan' ELSE b.status END,
                 updated_at = now()
         RETURNING status",
        stage.id,
        region,
        stage.campaign_id
    )
    .fetch_one(conn)
    .await?;
    if BlockStatus::from(status) != BlockStatus::InProgress {
        return conflict("The listing of this block has been submitted, so it cannot be changed.");
    }
    Ok(())
}

async fn outside(cx: &Cx, org: Uuid, region: &str, identity: &Identity) -> Result<bool> {
    match identity.point() {
        Some((lat, lon)) => {
            Ok(agora_region::contains(cx, org, region, lat, lon).await? == Some(false))
        }
        None => Ok(false),
    }
}

pub async fn add_unit(cx: &Cx, actor: Actor, stage: &StageInfo, new: NewUnit) -> Result<SavedUnit> {
    let identity = new.identity.check()?;
    if identity.name.is_empty() && new.kind != UnitKind::Building {
        return invalid("A name is required.");
    }
    if identity.address.is_empty() && new.parent_id.is_none() {
        return invalid("An address is required.");
    }
    let stratum = agora_region::blocks(cx, actor.org_id, std::slice::from_ref(&new.region_code))
        .await?
        .into_iter()
        .find(|b| b.code == new.region_code)
        .map_or(String::new(), |b| b.stratum);
    let mut tx = cx.db.begin().await?;
    let exists = sqlx::query_scalar!(
        "SELECT id FROM listing.unit WHERE id = $1 AND campaign_id = $2 AND created_by = $3",
        new.id,
        stage.campaign_id,
        actor.user_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if exists.is_none() {
        open_block(&mut tx, stage, &new.region_code).await?;
        if let Some(parent) = new.parent_id {
            let ok = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM listing.unit
                       WHERE id = $1 AND campaign_id = $2 AND region_code = $3 AND kind = 'bangunan') AS "e!""#,
                parent,
                stage.campaign_id,
                new.region_code
            )
            .fetch_one(&mut *tx)
            .await?;
            if !ok {
                return invalid("The building is not in this block.");
            }
        }
        // The block lock above keeps the sequence numbers from clashing.
        let count = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM listing.unit WHERE campaign_id = $1 AND region_code = $2"#,
            stage.campaign_id,
            new.region_code
        )
        .fetch_one(&mut *tx)
        .await?;
        if count >= MAX_BLOCK_UNITS as i64 {
            return conflict("This block has become too large. Check its region boundary again.");
        }
        let prefix = if new.kind == UnitKind::Building {
            "B"
        } else {
            "U"
        };
        sqlx::query!(
            "INSERT INTO listing.unit (id, org_id, campaign_id, region_code, code, kind, parent_id,
                                       stratum, size, identity, match_key, source, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'listing', $12)",
            new.id,
            actor.org_id,
            stage.campaign_id,
            new.region_code,
            format!("{}-{prefix}{:04}", new.region_code, count + 1),
            new.kind.as_str(),
            new.parent_id,
            stratum,
            new.size.unwrap_or(1).max(0),
            cx.vault.seal_json(new.id.as_bytes(), &identity)?,
            match_key(cx, &new.region_code, &identity.name),
            actor.user_id
        )
        .execute(&mut *tx)
        .await
        .map_err(unique("This unit was already listed."))?;
    }
    tx.commit().await?;
    Ok(SavedUnit {
        unit: crate::get_unit(cx, new.id).await?,
        outside: outside(cx, actor.org_id, &new.region_code, &identity).await?,
    })
}

/// Saves the old version to the history before changing it.
async fn revise(
    cx: &Cx,
    conn: &mut PgConnection,
    actor: Actor,
    unit: &Unit,
    size: i32,
    identity: &Identity,
    active: bool,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO listing.unit_version (unit_id, revision, size, active, identity, changed_by)
         SELECT id, revision, size, active, identity, $2 FROM listing.unit WHERE id = $1",
        unit.id,
        actor.user_id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE listing.unit SET size = $2, identity = $3, match_key = $4, active = $5,
                revision = revision + 1, updated_at = now() WHERE id = $1",
        unit.id,
        size,
        cx.vault.seal_json(unit.id.as_bytes(), identity)?,
        match_key(cx, &unit.region_code, &identity.name),
        active
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn edit_unit(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    id: Uuid,
    edit: EditUnit,
) -> Result<SavedUnit> {
    let identity = edit.identity.check()?;
    if edit.size < 0 {
        return invalid("The size cannot be negative.");
    }
    let unit = crate::get_unit(cx, id).await?;
    let mut tx = cx.db.begin().await?;
    open_block(&mut tx, stage, &unit.region_code).await?;
    let revision = sqlx::query_scalar!(
        "SELECT revision FROM listing.unit WHERE id = $1 AND campaign_id = $2 FOR UPDATE",
        id,
        stage.campaign_id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound("The unit"))?;
    if revision != edit.revision {
        return conflict("This unit was changed elsewhere. Reload the page.");
    }
    revise(cx, &mut tx, actor, &unit, edit.size, &identity, edit.active).await?;
    tx.commit().await?;
    Ok(SavedUnit {
        outside: outside(cx, actor.org_id, &unit.region_code, &identity).await?,
        unit: crate::get_unit(cx, id).await?,
    })
}

/// Progress of the given blocks, including those not started yet.
pub async fn blocks(cx: &Cx, stage: &StageInfo, codes: &[String]) -> Result<Vec<Block>> {
    Ok(sqlx::query_as!(
        Block,
        r#"SELECT c AS "region_code!", coalesce(b.status, 'belum') AS "status!", coalesce(b.note, '') AS "note!",
                  (SELECT count(*) FROM listing.unit u
                   WHERE u.campaign_id = $2 AND u.region_code = c AND u.active AND u.kind <> 'bangunan') AS "units!"
           FROM unnest($3::text[]) c
           LEFT JOIN listing.block b ON b.stage_id = $1 AND b.region_code = c ORDER BY c"#,
        stage.id,
        stage.campaign_id,
        codes
    )
    .fetch_all(&cx.db)
    .await?)
}

async fn block_units(cx: &Cx, campaign: Uuid, region: &str) -> Result<Vec<Unit>> {
    let rows = sqlx::query_as!(
        Row,
        "SELECT id, code, region_code, kind, parent_id, stratum, size, identity, revision
         FROM listing.unit WHERE campaign_id = $1 AND region_code = $2 AND active ORDER BY code",
        campaign,
        region
    )
    .fetch_all(&cx.db)
    .await?;
    rows.into_iter().map(|r| r.open(cx)).collect()
}

pub async fn block_detail(cx: &Cx, stage: &StageInfo, region: &str) -> Result<BlockDetail> {
    let codes = [region.to_owned()];
    let block = blocks(cx, stage, &codes).await?.pop();
    let units = block_units(cx, stage.campaign_id, region).await?;
    let ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    let settled: Vec<(Uuid, Uuid)> = sqlx::query!(
        "SELECT unit_a, unit_b FROM listing.distinct_pair WHERE unit_a = ANY($1)",
        &ids
    )
    .fetch_all(&cx.db)
    .await?
    .into_iter()
    .map(|r| (r.unit_a, r.unit_b))
    .collect();
    let mut duplicates = find_duplicates(&units);
    duplicates.retain(|d| !settled.contains(&(d.unit_a, d.unit_b)));
    Ok(BlockDetail {
        block: block.ok_or(Error::NotFound("The block"))?,
        units,
        duplicates,
    })
}

/// Similar names, plus similar addresses or nearby points.
fn find_duplicates(units: &[Unit]) -> Vec<Duplicate> {
    let clean: Vec<_> = units
        .iter()
        .filter(|u| u.kind != UnitKind::Building && !u.identity.name.is_empty())
        .map(|u| {
            (
                u,
                normalize(&u.identity.name),
                normalize(&u.identity.address),
            )
        })
        .collect();
    let mut found = vec![];
    for (index, (a, name_a, address_a)) in clean.iter().enumerate() {
        for (b, name_b, address_b) in &clean[index + 1..] {
            if a.kind != b.kind || strsim::jaro_winkler(name_a, name_b) < 0.92 {
                continue;
            }
            let near = a
                .identity
                .point()
                .zip(b.identity.point())
                .map(|(p, q)| distance_m(p, q))
                .filter(|m| *m <= 30.0);
            let address = !address_a.is_empty()
                && !address_b.is_empty()
                && strsim::normalized_levenshtein(address_a, address_b) >= 0.8;
            let reason = match (near, address) {
                (Some(m), _) => format!("Nama mirip dan jaraknya {m:.0} m"),
                (None, true) => "Nama dan alamat mirip".to_owned(),
                _ => continue,
            };
            found.push(Duplicate {
                unit_a: a.id.min(b.id),
                unit_b: a.id.max(b.id),
                reason,
            });
            if found.len() >= 200 {
                return found;
            }
        }
    }
    found
}

/// `remove` is the unit considered a duplicate and deactivated; empty means the two really are
/// different.
pub async fn settle_duplicate(
    cx: &Cx,
    actor: Actor,
    campaign: Uuid,
    pair: (Uuid, Uuid),
    remove: Option<Uuid>,
) -> Result<()> {
    let (a, b) = (pair.0.min(pair.1), pair.0.max(pair.1));
    let mut units = crate::open_units(cx, &[a, b]).await?;
    let count = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM listing.unit WHERE id = ANY($1) AND campaign_id = $2 AND active"#,
        &[a, b],
        campaign
    )
    .fetch_one(&cx.db)
    .await?;
    if a == b || count != 2 {
        return Err(Error::NotFound("The unit"));
    }
    let mut tx = cx.db.begin().await?;
    match remove.map(|id| units.remove(&id)) {
        Some(Some(unit)) => {
            let identity = unit.identity.clone();
            revise(cx, &mut tx, actor, &unit, unit.size, &identity, false).await?;
        }
        Some(None) => return Err(Error::NotFound("The unit")),
        None => {
            sqlx::query!(
                "INSERT INTO listing.distinct_pair (unit_a, unit_b, decided_by) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
                a,
                b,
                actor.user_id
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    Ok(tx.commit().await?)
}

/// Workers submit; supervisors approve or return.
pub async fn set_block_status(
    cx: &Cx,
    actor: Actor,
    stage: &StageInfo,
    region: &str,
    to: BlockStatus,
    note: &str,
) -> Result<()> {
    let note = paragraph(note, "Notes", 1000)?;
    let from: &[&str] = match to {
        BlockStatus::Submitted => &["dikerjakan"],
        BlockStatus::Approved => &["diajukan"],
        BlockStatus::Returned => &["diajukan", "disahkan"],
        BlockStatus::NotStarted | BlockStatus::InProgress => {
            return invalid("This status is set automatically.");
        }
    };
    if to == BlockStatus::Returned && note.is_empty() {
        return invalid("Write down what needs to be fixed.");
    }
    let from: Vec<String> = from.iter().map(|s| (*s).to_owned()).collect();
    let done = sqlx::query!(
        "UPDATE listing.block SET status = $3, note = $4, decided_by = $5, updated_at = now()
         WHERE stage_id = $1 AND region_code = $2 AND status = ANY($6)",
        stage.id,
        region,
        to.as_str(),
        note,
        actor.user_id,
        &from
    )
    .execute(&cx.db)
    .await?;
    if done.rows_affected() == 0 {
        return conflict(
            "The status of this block has changed or no units are listed yet. Reload the page.",
        );
    }
    Ok(())
}

pub async fn frames(cx: &Cx, campaign: Uuid) -> Result<Vec<Frame>> {
    Ok(sqlx::query_as!(
        Frame,
        "SELECT id, version, units, digest, frozen_at FROM listing.frame
         WHERE campaign_id = $1 ORDER BY version DESC",
        campaign
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Freezes all active units into a new frame version.
pub async fn freeze(cx: &Cx, actor: Actor, campaign: Uuid) -> Result<Frame> {
    let mut tx = cx.db.begin().await?;
    // Holds back block changes until the frame is stored.
    let open = sqlx::query_scalar!(
        "SELECT region_code FROM listing.block WHERE campaign_id = $1 AND status <> 'disahkan'
         ORDER BY region_code LIMIT 5 FOR SHARE",
        campaign
    )
    .fetch_all(&mut *tx)
    .await?;
    if !open.is_empty() {
        return conflict(format!(
            "The listing of these blocks has not been approved yet: {}.",
            open.join(", ")
        ));
    }
    let units = sqlx::query!(
        "SELECT id, revision, code, region_code, stratum, size FROM listing.unit
         WHERE campaign_id = $1 AND active AND kind <> 'bangunan' ORDER BY region_code, code",
        campaign
    )
    .fetch_all(&mut *tx)
    .await?;
    if units.is_empty() {
        return conflict("There are no units to freeze yet.");
    }
    let mut hash = Sha256::new();
    for u in &units {
        hash.update(format!(
            "{}\t{}\t{}\t{}\n",
            u.id, u.revision, u.region_code, u.size
        ));
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO listing.frame (id, campaign_id, version, units, digest, frozen_by)
         SELECT $1, $2, coalesce(max(version), 0) + 1, $3, $4, $5 FROM listing.frame WHERE campaign_id = $2",
        id,
        campaign,
        units.len() as i32,
        digest,
        actor.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(unique("Someone else is freezing the frame. Reload the page."))?;
    let ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    sqlx::query!(
        "INSERT INTO listing.frame_unit (frame_id, position, unit_id, revision, code, region_code, stratum, size)
         SELECT $1, row_number() OVER (ORDER BY region_code, code), id, revision, code, region_code, stratum, size
         FROM listing.unit WHERE id = ANY($2)",
        id,
        &ids
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut all = frames(cx, campaign).await?;
    all.retain(|f| f.id == id);
    all.pop().ok_or(Error::NotFound("The frame"))
}

pub async fn frame_units(cx: &Cx, campaign: Uuid, frame: Uuid) -> Result<Vec<FrameUnit>> {
    if !frames(cx, campaign).await?.iter().any(|f| f.id == frame) {
        return Err(Error::NotFound("The frame"));
    }
    Ok(sqlx::query_as!(
        FrameUnit,
        "SELECT unit_id, code, region_code, stratum, size FROM listing.frame_unit
         WHERE frame_id = $1 ORDER BY position",
        frame
    )
    .fetch_all(&cx.db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_candidates() {
        let unit = |name: &str, address: &str, lat: Option<f64>| Unit {
            id: Uuid::now_v7(),
            code: String::new(),
            region_code: "1".into(),
            kind: UnitKind::Household,
            parent_id: None,
            stratum: String::new(),
            size: 1,
            identity: Identity {
                name: name.into(),
                address: address.into(),
                lat,
                lon: lat.map(|_| 106.8),
                ..Default::default()
            },
            revision: 1,
        };
        let units = [
            unit("Siti Aminah", "Jl. Mawar No. 1", None),
            unit("Siti Aminnah", "jl mawar no 1", None),
            unit("Siti Aminah", "Gang Buntu 77", None),
            unit("Budi", "Jl. Mawar No. 1", Some(-6.2)),
            unit("Budi", "Lain sekali", Some(-6.2001)),
        ];
        let found = find_duplicates(&units);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[1].reason.contains("11 m"), "{found:?}");
    }
}
