//! M02 Regions and references: region hierarchy, census blocks, polygons, classifications.
//!
//! Other modules may only call this crate's public interface, never its tables. A child's code
//! always starts with its parent's code, so checking the prefix is enough to check scope.

mod reference;

pub use reference::{
    ReferenceItem, ReferenceList, import_reference, list_references, search_reference,
};

use std::collections::{HashMap, HashSet};

use agora_iam::common::{Result, RowErrors, invalid, read_csv};
use agora_iam::{Cx, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, macros::format_description};
use utoipa::ToSchema;
use uuid::Uuid;

/// From the widest.
pub const LEVELS: [&str; 6] = [
    "provinsi",
    "kabupaten",
    "kecamatan",
    "desa",
    "sls",
    "blok_sensus",
];

#[derive(Debug, Serialize, ToSchema)]
pub struct Region {
    pub code: String,
    pub name: String,
    pub level: String,
    pub parent_code: Option<String>,
    pub stratum: String,
    pub size: Option<i32>,
    #[schema(value_type = String, format = Date)]
    pub valid_from: Date,
    pub has_area: bool,
    pub children: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RegionList {
    /// From the province down to the opened region.
    pub path: Vec<Region>,
    pub items: Vec<Region>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RegionVersion {
    pub name: String,
    pub level: String,
    #[schema(value_type = String, format = Date)]
    pub valid_from: Date,
    #[schema(value_type = Option<String>, format = Date)]
    pub valid_to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportRegions {
    /// Columns: kode, nama, tingkat; optional: strata, ukuran.
    pub csv: String,
    /// Valid from this date.
    #[schema(value_type = String, format = Date)]
    pub valid_from: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportResult {
    pub added: usize,
    pub changed: usize,
    pub unchanged: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AreaResult {
    pub matched: usize,
    /// Codes in the file that do not exist in the region master data.
    pub unknown: Vec<String>,
}

/// Direct children of `parent`, or search results when `search` is set.
pub async fn list(cx: &Cx, org: Uuid, parent: &str, search: &str) -> Result<RegionList> {
    let search = search.trim().to_lowercase();
    let items = sqlx::query_as!(
        Region,
        r#"SELECT code, name, level, parent_code, stratum, size, valid_from,
                  area IS NOT NULL AS "has_area!",
                  (SELECT count(*) FROM region.region c
                   WHERE c.org_id = r.org_id AND c.parent_code = r.code AND c.valid_to IS NULL) AS "children!"
           FROM region.region r
           WHERE org_id = $1 AND valid_to IS NULL AND CASE WHEN $3 = ''
               THEN coalesce(parent_code, '') = $2
               ELSE starts_with(lower(code), $3) OR strpos(lower(name), $3) > 0 END
           ORDER BY code LIMIT 500"#,
        org,
        parent,
        search
    )
    .fetch_all(&cx.db)
    .await?;
    let path = sqlx::query_as!(
        Region,
        r#"SELECT code, name, level, parent_code, stratum, size, valid_from,
                  area IS NOT NULL AS "has_area!", 0::bigint AS "children!"
           FROM region.region
           WHERE org_id = $1 AND valid_to IS NULL AND starts_with($2, code) ORDER BY length(code)"#,
        org,
        parent
    )
    .fetch_all(&cx.db)
    .await?;
    if !parent.is_empty() && path.last().is_none_or(|r| r.code != parent) {
        return Err(Error::NotFound("Wilayah"));
    }
    Ok(RegionList { path, items })
}

pub async fn history(cx: &Cx, org: Uuid, code: &str) -> Result<Vec<RegionVersion>> {
    Ok(sqlx::query_as!(
        RegionVersion,
        "SELECT name, level, valid_from, valid_to FROM region.region
         WHERE org_id = $1 AND code = $2 ORDER BY valid_from DESC",
        org,
        code
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Adds and updates. A changed name or level becomes a new version; the old version is kept with
/// its end date.
pub async fn import(cx: &Cx, org: Uuid, body: ImportRegions) -> Result<ImportResult> {
    struct Row {
        code: String,
        name: String,
        level: String,
        parent: Option<String>,
        stratum: String,
        size: Option<i32>,
    }
    let csv = read_csv(&body.csv, &["kode", "nama", "tingkat"], 100_000)?;
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 2))",
        org.to_string()
    )
    .execute(&mut *tx)
    .await?;
    let current: HashMap<String, (String, String, String, Option<i32>, Date)> = sqlx::query!(
        "SELECT code, name, level, stratum, size, valid_from FROM region.region
         WHERE org_id = $1 AND valid_to IS NULL",
        org
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|r| (r.code, (r.name, r.level, r.stratum, r.size, r.valid_from)))
    .collect();

    let mut errors = RowErrors::default();
    let mut levels: HashMap<String, usize> = current
        .iter()
        .filter_map(|(code, r)| Some((code.clone(), LEVELS.iter().position(|l| *l == r.1)?)))
        .collect();
    let mut seen = HashSet::new();
    let mut rows = vec![];
    for row in &csv {
        let code = row.get("kode").to_owned();
        let level = row.get("tingkat").to_lowercase().replace(' ', "_");
        let valid = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        if code.is_empty() || code.len() > 32 || !code.chars().all(valid) {
            errors.push(row.number, "kode wilayah tidak sah");
            continue;
        }
        if !seen.insert(code.clone()) {
            errors.push(row.number, format!("kode {code} muncul dua kali"));
        }
        if row.get("nama").is_empty() {
            errors.push(row.number, "nama kosong");
        }
        let Some(position) = LEVELS.iter().position(|l| *l == level) else {
            errors.push(
                row.number,
                format!("tingkat harus salah satu dari {}", LEVELS.join(", ")),
            );
            continue;
        };
        let size = row.get("ukuran");
        let size = match size.parse::<i32>() {
            _ if size.is_empty() => None,
            Ok(n) if n >= 0 => Some(n),
            _ => {
                errors.push(row.number, "ukuran harus bilangan bulat");
                None
            }
        };
        levels.insert(code.clone(), position);
        rows.push(Row {
            code,
            name: row.get("nama").to_owned(),
            level,
            parent: None,
            stratum: row.get("strata").to_owned(),
            size,
        });
    }
    // The parent is the longest code that is a prefix of this one.
    for (row, source) in rows.iter_mut().zip(&csv) {
        let parent = (1..row.code.len()).rev().find_map(|n| {
            let prefix = row.code.get(..n)?;
            levels.get(prefix).map(|level| (prefix.to_owned(), *level))
        });
        match parent {
            Some((code, level)) if level >= levels[&row.code] => {
                errors.push(
                    source.number,
                    format!("tingkatnya harus di bawah induknya, {code}"),
                );
            }
            Some((code, _)) => row.parent = Some(code),
            None if row.level != "provinsi" => {
                errors.push(
                    source.number,
                    format!("induk untuk kode {} belum ada", row.code),
                );
            }
            None => {}
        }
    }
    errors.finish()?;

    let mut result = ImportResult {
        added: 0,
        changed: 0,
        unchanged: 0,
    };
    let mut fresh = vec![];
    for row in rows {
        match current.get(&row.code) {
            None => result.added += 1,
            Some((name, level, stratum, size, from)) => {
                if (name, level, stratum, size) == (&row.name, &row.level, &row.stratum, &row.size)
                {
                    result.unchanged += 1;
                    continue;
                }
                result.changed += 1;
                // Only the stratum or size changed, or it is a correction on the same day.
                if (name, level) == (&row.name, &row.level) || *from == body.valid_from {
                    sqlx::query!(
                        "UPDATE region.region SET name = $3, level = $4, stratum = $5, size = $6
                         WHERE org_id = $1 AND code = $2 AND valid_to IS NULL",
                        org,
                        row.code,
                        row.name,
                        row.level,
                        row.stratum,
                        row.size
                    )
                    .execute(&mut *tx)
                    .await?;
                    continue;
                }
                if *from > body.valid_from {
                    return invalid(format!(
                        "Wilayah {} sudah punya versi yang berlaku mulai {from}. Pakai tanggal sesudahnya.",
                        row.code
                    ));
                }
                sqlx::query!(
                    "UPDATE region.region SET valid_to = $3
                     WHERE org_id = $1 AND code = $2 AND valid_to IS NULL",
                    org,
                    row.code,
                    body.valid_from
                )
                .execute(&mut *tx)
                .await?;
            }
        }
        fresh.push(row);
    }
    let ids: Vec<Uuid> = fresh.iter().map(|_| Uuid::now_v7()).collect();
    let column = |f: fn(&Row) -> String| fresh.iter().map(f).collect::<Vec<_>>();
    let parents: Vec<Option<String>> = fresh.iter().map(|r| r.parent.clone()).collect();
    let sizes: Vec<Option<i32>> = fresh.iter().map(|r| r.size).collect();
    sqlx::query!(
        "INSERT INTO region.region (id, org_id, code, name, level, parent_code, stratum, size, valid_from, area)
         SELECT n.id, $1, n.code, n.name, n.level, n.parent, n.stratum, n.size, $2,
                -- The polygon of the previous version is used until there is a new one.
                (SELECT o.area FROM region.region o WHERE o.org_id = $1 AND o.code = n.code
                 ORDER BY o.valid_from DESC LIMIT 1)
         FROM unnest($3::uuid[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[], $9::int[])
              AS n (id, code, name, level, parent, stratum, size)",
        org,
        body.valid_from,
        &ids,
        &column(|r| r.code.clone()),
        &column(|r| r.name.clone()),
        &column(|r| r.level.clone()),
        &parents as &[Option<String>],
        &column(|r| r.stratum.clone()),
        &sizes as &[Option<i32>],
    )
    .execute(&mut *tx)
    .await?;
    // Existing regions may get a closer parent, for example after SLS are added.
    sqlx::query!(
        "UPDATE region.region r SET parent_code = p.code
         FROM (SELECT c.id, (SELECT x.code FROM region.region x
                             WHERE x.org_id = $1 AND x.valid_to IS NULL AND x.code = ANY($2)
                               AND starts_with(c.code, x.code) AND x.code <> c.code
                             ORDER BY length(x.code) DESC LIMIT 1) AS code
               FROM region.region c WHERE c.org_id = $1 AND c.valid_to IS NULL) p
         WHERE p.id = r.id AND p.code IS NOT NULL
           AND length(p.code) > length(coalesce(r.parent_code, ''))",
        org,
        &column(|r| r.code.clone())
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result)
}

/// Ends the validity, for example of a region removed by a merger.
pub async fn close(cx: &Cx, org: Uuid, code: &str, until: Date) -> Result<()> {
    let children = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM region.region
           WHERE org_id = $1 AND parent_code = $2 AND valid_to IS NULL"#,
        org,
        code
    )
    .fetch_one(&cx.db)
    .await?;
    if children > 0 {
        return invalid("Wilayah ini masih punya wilayah di bawahnya.");
    }
    let done = sqlx::query!(
        "UPDATE region.region SET valid_to = $3
         WHERE org_id = $1 AND code = $2 AND valid_to IS NULL AND valid_from < $3",
        org,
        code,
        until
    )
    .execute(&cx.db)
    .await?;
    if done.rows_affected() == 0 {
        return invalid("Tanggal berakhir harus setelah tanggal mulai berlaku.");
    }
    Ok(())
}

/// GeoJSON with `properties.kode`.
pub async fn import_areas(cx: &Cx, org: Uuid, geojson: &str) -> Result<AreaResult> {
    let bad = || Error::Invalid("Berkas harus berupa GeoJSON FeatureCollection.".to_owned());
    let value: Value = serde_json::from_str(geojson).map_err(|_| bad())?;
    let features = value["features"].as_array().ok_or_else(bad)?;
    if features.len() > 20_000 {
        return invalid("Maksimal 20.000 poligon per unggahan.");
    }
    let mut unknown = vec![];
    let mut matched = 0;
    let mut tx = cx.db.begin().await?;
    for (index, feature) in features.iter().enumerate() {
        let code = match &feature["properties"]["kode"] {
            Value::String(code) => code.clone(),
            Value::Number(code) => code.to_string(),
            _ => {
                return invalid(format!(
                    "Poligon ke-{} belum punya properties.kode.",
                    index + 1
                ));
            }
        };
        let updated = sqlx::query!(
            "UPDATE region.region
             SET area = ST_Multi(ST_CollectionExtract(ST_MakeValid(ST_SetSRID(ST_GeomFromGeoJSON($3), 4326)), 3))
             WHERE org_id = $1 AND code = $2 AND valid_to IS NULL",
            org,
            code,
            feature["geometry"].to_string()
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(_) => Error::Invalid(format!("Poligon untuk kode {code} tidak bisa dibaca.")),
            None => e.into(),
        })?;
        if updated.rows_affected() == 0 {
            unknown.push(code);
        } else {
            matched += 1;
        }
    }
    tx.commit().await?;
    Ok(AreaResult { matched, unknown })
}

/// Polygons of the direct children of `parent`, simplified for display on a map.
pub async fn areas(cx: &Cx, org: Uuid, parent: &str) -> Result<Value> {
    let value = sqlx::query_scalar!(
        r#"SELECT jsonb_build_object('type', 'FeatureCollection', 'features', coalesce(jsonb_agg(
               jsonb_build_object('type', 'Feature',
                   'properties', jsonb_build_object('kode', code, 'nama', name),
                   'geometry', ST_AsGeoJSON(ST_SimplifyPreserveTopology(area,
                       greatest(ST_XMax(area) - ST_XMin(area), 0.0001) / 500), 6)::jsonb)
               ORDER BY code), '[]')) AS "json!"
           FROM region.region
           WHERE org_id = $1 AND valid_to IS NULL AND area IS NOT NULL
             AND (coalesce(parent_code, '') = $2 OR code = $2)"#,
        org,
        parent
    )
    .fetch_one(&cx.db)
    .await?;
    Ok(value)
}

/// Whether a point lies inside the region's polygon; `None` when there is no polygon yet.
pub async fn contains(cx: &Cx, org: Uuid, code: &str, lat: f64, lon: f64) -> Result<Option<bool>> {
    let found = sqlx::query_scalar!(
        "SELECT ST_Covers(area, ST_SetSRID(ST_MakePoint($4, $3), 4326)) FROM region.region
         WHERE org_id = $1 AND code = $2 AND valid_to IS NULL",
        org,
        code,
        lat,
        lon
    )
    .fetch_optional(&cx.db)
    .await?;
    Ok(found.flatten())
}

/// Codes from `codes` that do not exist in the region master data.
pub async fn unknown_codes(cx: &Cx, org: Uuid, codes: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT c AS "c!" FROM unnest($2::text[]) c
           WHERE NOT EXISTS (SELECT 1 FROM region.region r
                             WHERE r.org_id = $1 AND r.code = c AND r.valid_to IS NULL)
           ORDER BY 1"#,
        org,
        codes
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Region names per code. Unknown codes are left out.
pub async fn names(cx: &Cx, org: Uuid, codes: &[String]) -> Result<HashMap<String, String>> {
    let rows = sqlx::query!(
        "SELECT code, name FROM region.region
         WHERE org_id = $1 AND valid_to IS NULL AND code = ANY($2)",
        org,
        codes
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.code, r.name)).collect())
}

/// One census block as a first-stage sample candidate.
#[derive(Clone, Debug)]
pub struct Block {
    pub code: String,
    pub stratum: String,
    pub size: Option<i32>,
}

/// Census blocks in the work area, ordered by code.
pub async fn blocks(cx: &Cx, org: Uuid, prefixes: &[String]) -> Result<Vec<Block>> {
    Ok(sqlx::query_as!(
        Block,
        "SELECT code, stratum, size FROM region.region
         WHERE org_id = $1 AND valid_to IS NULL AND level = 'blok_sensus'
           AND (cardinality($2::text[]) = 0
                OR EXISTS (SELECT 1 FROM unnest($2::text[]) p WHERE starts_with(code, p)))
         ORDER BY code",
        org,
        prefixes
    )
    .fetch_all(&cx.db)
    .await?)
}

/// A `2026-12-31` date.
pub fn parse_date(text: &str) -> Option<Date> {
    Date::parse(text, format_description!("[year]-[month]-[day]")).ok()
}
