//! Large classifications, such as KBLI and KBJI.

use std::collections::HashSet;

use agora_iam::common::{Result, RowErrors, line, read_csv};
use agora_iam::{Cx, Error};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct ReferenceList {
    pub code: String,
    pub title: String,
    pub items: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReferenceItem {
    pub code: String,
    pub label: String,
}

pub async fn list_references(cx: &Cx, org: Uuid) -> Result<Vec<ReferenceList>> {
    Ok(sqlx::query_as!(
        ReferenceList,
        r#"SELECT code, title, updated_at,
                  (SELECT count(*) FROM region.reference_item i WHERE i.list_id = l.id) AS "items!"
           FROM region.reference_list l WHERE org_id = $1 ORDER BY title"#,
        org
    )
    .fetch_all(&cx.db)
    .await?)
}

/// CSV with columns kode and label. Replaces the whole list with the same code.
pub async fn import_reference(
    cx: &Cx,
    org: Uuid,
    code: &str,
    title: &str,
    csv: &str,
) -> Result<ReferenceList> {
    let code = line(code, "Code", 32)?.to_lowercase();
    let title = line(title, "Title", 200)?;
    let rows = read_csv(csv, &["kode", "label"], 50_000)?;
    let mut errors = RowErrors::default();
    let mut seen = HashSet::new();
    for row in &rows {
        if row.get("kode").is_empty() || row.get("label").is_empty() {
            errors.push(row.number, "kode and label are required");
        } else if !seen.insert(row.get("kode")) {
            errors.push(
                row.number,
                format!("code {} appears twice", row.get("kode")),
            );
        }
    }
    errors.finish()?;
    let codes: Vec<String> = rows.iter().map(|r| r.get("kode").to_owned()).collect();
    let labels: Vec<String> = rows.iter().map(|r| r.get("label").to_owned()).collect();

    let mut tx = cx.db.begin().await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO region.reference_list (id, org_id, code, title) VALUES ($1, $2, $3, $4)
         ON CONFLICT (org_id, code) DO UPDATE SET title = excluded.title, updated_at = now()
         RETURNING id",
        Uuid::now_v7(),
        org,
        code,
        title
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM region.reference_item WHERE list_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "INSERT INTO region.reference_item (list_id, code, label, position)
         SELECT $1, c, l, n FROM unnest($2::text[], $3::text[]) WITH ORDINALITY AS t (c, l, n)",
        id,
        &codes,
        &labels
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let lists = list_references(cx, org).await?;
    lists
        .into_iter()
        .find(|l| l.code == code)
        .ok_or(Error::NotFound("The classification"))
}

pub async fn search_reference(
    cx: &Cx,
    org: Uuid,
    list: &str,
    search: &str,
) -> Result<Vec<ReferenceItem>> {
    Ok(sqlx::query_as!(
        ReferenceItem,
        "SELECT i.code, i.label FROM region.reference_item i
         JOIN region.reference_list l ON l.id = i.list_id
         WHERE l.org_id = $1 AND l.code = $2
           AND (starts_with(lower(i.code), $3) OR strpos(lower(i.label), $3) > 0)
         ORDER BY i.position LIMIT 200",
        org,
        list,
        search.trim().to_lowercase()
    )
    .fetch_all(&cx.db)
    .await?)
}
