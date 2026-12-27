//! Enumeration units. Their identity is always encrypted in the database.

use std::collections::{HashMap, HashSet};

use agora_campaign::StageInfo;
use agora_iam::common::{Result, RowErrors, invalid, optional_line, read_csv, unique};
use agora_iam::{Actor, Cx, Error, text_enum};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

const PAGE_SIZE: i64 = 50;

text_enum!(UnitKind {
    Building = "bangunan",
    Household = "rumah_tangga",
    Business = "usaha",
    Person = "orang",
});

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Identity {
    pub name: String,
    pub address: String,
    pub email: String,
    pub phone: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

impl Identity {
    pub(crate) fn check(mut self) -> Result<Self> {
        self.name = optional_line(&self.name, "Name", 200)?;
        self.address = optional_line(&self.address, "Address", 400)?;
        self.email = optional_line(&self.email, "Email", 254)?.to_lowercase();
        self.phone = optional_line(&self.phone, "Phone", 40)?;
        if !self.email.is_empty() && !self.email.contains('@') {
            return invalid("The email address is not valid.");
        }
        match (self.lat, self.lon) {
            (None, None) => {}
            (Some(lat), Some(lon)) if lat.abs() <= 90.0 && lon.abs() <= 180.0 => {}
            _ => {
                return invalid(
                    "Latitude and longitude must both be set and within the valid range.",
                );
            }
        }
        Ok(self)
    }

    pub fn point(&self) -> Option<(f64, f64)> {
        self.lat.zip(self.lon)
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Unit {
    pub id: Uuid,
    pub code: String,
    pub region_code: String,
    pub kind: UnitKind,
    pub parent_id: Option<Uuid>,
    pub stratum: String,
    pub size: i32,
    pub identity: Identity,
    pub revision: i32,
}

/// A unit without its identity, for bulk work.
#[derive(Clone, Debug)]
pub struct UnitRef {
    pub id: Uuid,
    pub code: String,
    pub region_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnitPage {
    pub items: Vec<Unit>,
    pub total: i64,
    pub page_size: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportUnits {
    /// Columns: kode, wilayah, nama; optional: jenis, alamat, email, telepon, strata, ukuran,
    /// lintang, bujur.
    pub csv: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportedUnits {
    pub added: usize,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUnit {
    /// Set by the device, so resending does not create duplicate units.
    pub id: Uuid,
    pub region_code: String,
    pub kind: UnitKind,
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub size: Option<i32>,
    pub identity: Identity,
}

pub(crate) struct Row {
    pub id: Uuid,
    pub code: String,
    pub region_code: String,
    pub kind: String,
    pub parent_id: Option<Uuid>,
    pub stratum: String,
    pub size: i32,
    pub identity: Vec<u8>,
    pub revision: i32,
}

impl Row {
    pub fn open(self, cx: &Cx) -> Result<Unit> {
        Ok(Unit {
            identity: cx.vault.open_json(self.id.as_bytes(), &self.identity)?,
            id: self.id,
            code: self.code,
            region_code: self.region_code,
            kind: self.kind.into(),
            parent_id: self.parent_id,
            stratum: self.stratum,
            size: self.size,
            revision: self.revision,
        })
    }
}

/// Lower case without punctuation or double spaces, for comparing names and addresses.
pub fn normalize(text: &str) -> String {
    let clean: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn match_key(cx: &Cx, region: &str, name: &str) -> Vec<u8> {
    cx.vault
        .hash("unit", &format!("{region}\n{}", normalize(name)))
}

/// Distance along the earth's surface between two points (latitude, longitude).
pub fn distance_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat_a, lat_b) = (a.0.to_radians(), b.0.to_radians());
    let (dlat, dlon) = (lat_b - lat_a, (b.1 - a.1).to_radians());
    let h = (dlat / 2.0).sin().powi(2) + lat_a.cos() * lat_b.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * 6_371_008.8 * h.sqrt().min(1.0).asin()
}

pub async fn import_units(
    cx: &Cx,
    actor: Actor,
    campaign: Uuid,
    body: ImportUnits,
) -> Result<ImportedUnits> {
    let info = agora_campaign::get(cx, actor.org_id, campaign).await?;
    let rows = read_csv(&body.csv, &["kode", "wilayah", "nama"], 100_000)?;
    let mut errors = RowErrors::default();
    let mut seen = HashSet::new();
    let regions: Vec<String> = rows.iter().map(|r| r.get("wilayah").to_owned()).collect();
    let unknown: HashSet<String> = agora_region::unknown_codes(cx, actor.org_id, &regions)
        .await?
        .into_iter()
        .collect();
    let (mut ids, mut codes, mut kinds, mut strata, mut sizes) =
        (vec![], vec![], vec![], vec![], vec![]);
    let (mut identities, mut keys) = (vec![], vec![]);
    for (row, region) in rows.iter().zip(&regions) {
        let code = row.get("kode");
        if code.is_empty() || code.chars().count() > 64 {
            errors.push(row.number, "kode is required, at most 64 characters");
        } else if !seen.insert(code) {
            errors.push(row.number, format!("code {code} appears twice"));
        }
        if unknown.contains(region) {
            errors.push(
                row.number,
                format!("region {region} does not exist in the region master data"),
            );
        } else if !info.regions.is_empty() && !agora_iam::covers(&info.regions, region) {
            errors.push(
                row.number,
                format!("region {region} is outside the campaign's work area"),
            );
        }
        let kind = match row.get("jenis").to_lowercase().replace(' ', "_") {
            k if k.is_empty() => Some(UnitKind::Household),
            k => UnitKind::parse(&k),
        };
        let size = match row.get("ukuran") {
            "" => Some(1),
            text => text.parse::<i32>().ok().filter(|n| *n >= 0),
        };
        let number = |column: &str| match row.get(column).replace(',', ".") {
            text if text.is_empty() => Some(None),
            text => text.parse::<f64>().ok().map(Some),
        };
        let (Some(kind), Some(size), Some(lat), Some(lon)) =
            (kind, size, number("lintang"), number("bujur"))
        else {
            errors.push(row.number, "jenis, ukuran, lintang, or bujur is not valid");
            continue;
        };
        let identity = Identity {
            name: row.get("nama").to_owned(),
            address: row.get("alamat").to_owned(),
            email: row.get("email").to_owned(),
            phone: row.get("telepon").to_owned(),
            lat,
            lon,
        };
        let identity = match identity.check() {
            Ok(identity) if identity.name.is_empty() => {
                errors.push(row.number, "nama is required");
                continue;
            }
            Ok(identity) => identity,
            Err(e) => {
                errors.push(row.number, e);
                continue;
            }
        };
        let id = Uuid::now_v7();
        identities.push(cx.vault.seal_json(id.as_bytes(), &identity)?);
        keys.push(match_key(cx, region, &identity.name));
        ids.push(id);
        codes.push(code.to_owned());
        kinds.push(kind.as_str().to_owned());
        strata.push(row.get("strata").to_owned());
        sizes.push(size);
    }
    errors.finish()?;
    sqlx::query!(
        "INSERT INTO listing.unit (id, org_id, campaign_id, region_code, code, kind, stratum, size,
                                   identity, match_key, source, created_by)
         SELECT id, $1, $2, region, code, kind, stratum, size, identity, key, 'unggahan', $3
         FROM unnest($4::uuid[], $5::text[], $6::text[], $7::text[], $8::text[], $9::int[],
                     $10::bytea[], $11::bytea[])
              AS u (id, region, code, kind, stratum, size, identity, key)",
        actor.org_id,
        campaign,
        actor.user_id,
        &ids,
        &regions,
        &codes,
        &kinds,
        &strata,
        &sizes,
        &identities,
        &keys
    )
    .execute(&cx.db)
    .await
    .map_err(unique("Some unit codes are already used in this campaign."))?;
    Ok(ImportedUnits { added: ids.len() })
}

pub async fn list_units(
    cx: &Cx,
    campaign: Uuid,
    reach: &[String],
    region: &str,
    search: &str,
    page: u32,
) -> Result<UnitPage> {
    let search = search.trim().to_lowercase();
    let rows = sqlx::query!(
        r#"SELECT id, code, region_code, kind, parent_id, stratum, size, identity, revision,
                  count(*) OVER () AS "total!"
           FROM listing.unit
           WHERE campaign_id = $1 AND active AND starts_with(region_code, $3)
             AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(region_code, p))
             AND strpos(lower(code), $4) > 0
           ORDER BY region_code, code LIMIT $5 OFFSET $6"#,
        campaign,
        reach,
        region,
        search,
        PAGE_SIZE,
        i64::from(page.max(1) - 1) * PAGE_SIZE
    )
    .fetch_all(&cx.db)
    .await?;
    let total = rows.first().map_or(0, |r| r.total);
    let items = rows.into_iter().map(|r| {
        Row {
            id: r.id,
            code: r.code,
            region_code: r.region_code,
            kind: r.kind,
            parent_id: r.parent_id,
            stratum: r.stratum,
            size: r.size,
            identity: r.identity,
            revision: r.revision,
        }
        .open(cx)
    });
    Ok(UnitPage {
        items: items.collect::<Result<_>>()?,
        total,
        page_size: PAGE_SIZE,
    })
}

pub async fn get_unit(cx: &Cx, id: Uuid) -> Result<Unit> {
    let mut found = open_units(cx, &[id]).await?;
    found.remove(&id).ok_or(Error::NotFound("The unit"))
}

pub async fn open_units(cx: &Cx, ids: &[Uuid]) -> Result<HashMap<Uuid, Unit>> {
    let rows = sqlx::query_as!(
        Row,
        "SELECT id, code, region_code, kind, parent_id, stratum, size, identity, revision
         FROM listing.unit WHERE id = ANY($1)",
        ids
    )
    .fetch_all(&cx.db)
    .await?;
    rows.into_iter()
        .map(|row| Ok((row.id, row.open(cx)?)))
        .collect()
}

/// Units targeted by one enumeration stage, ordered by region and code.
pub async fn stage_units(cx: &Cx, stage: &StageInfo, reach: &[String]) -> Result<Vec<UnitRef>> {
    Ok(sqlx::query_as!(
        UnitRef,
        "SELECT id, code, region_code FROM listing.unit
         WHERE campaign_id = $1 AND active AND kind <> 'bangunan'
           AND EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(region_code, p))
         ORDER BY region_code, code",
        stage.campaign_id,
        reach
    )
    .fetch_all(&cx.db)
    .await?)
}

/// The unit whose name and region match exactly; `None` if there is none or more than one.
pub async fn match_unit(cx: &Cx, campaign: Uuid, region: &str, name: &str) -> Result<Option<Uuid>> {
    let found = sqlx::query_scalar!(
        "SELECT id FROM listing.unit
         WHERE campaign_id = $1 AND match_key = $2 AND active LIMIT 2",
        campaign,
        match_key(cx, region, name)
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(match found[..] {
        [id] => Some(id),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_and_normalisation() {
        // Monas to Gedung Sate, about 119 km in a straight line.
        let km = distance_m((-6.1754, 106.8272), (-6.9025, 107.6188)) / 1000.0;
        assert!((118.0..121.0).contains(&km), "{km}");
        assert_eq!(normalize("  Jl. Mawar,No.5 "), "jl mawar no 5");
    }
}
