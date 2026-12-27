//! Photos, audio, signatures, and files. Stored encrypted.

use agora_iam::common::{Result, conflict, invalid};
use agora_iam::{Cx, Error};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::document::Document;

const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_FILES: i64 = 100;
const MIMES: [&str; 8] = [
    "image/jpeg",
    "image/png",
    "image/webp",
    "audio/webm",
    "audio/ogg",
    "audio/mpeg",
    "audio/mp4",
    "application/pdf",
];

#[derive(Debug, Serialize, ToSchema)]
pub struct Media {
    pub id: Uuid,
    pub mime: String,
    pub size: i32,
}

/// `id` comes from whoever fills in the form, so a repeated upload is not stored twice.
pub async fn save_media(
    cx: &Cx,
    doc: &Document,
    id: Uuid,
    mime: &str,
    bytes: &[u8],
) -> Result<Media> {
    let mime = mime.split(';').next().unwrap_or_default().trim();
    if !MIMES.contains(&mime) {
        return invalid("This file type is not supported. Use JPEG, PNG, WebP, audio, or PDF.");
    }
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return invalid("A file may be at most 10 MB.");
    }
    if !doc.status.editable() {
        return conflict("This document has been submitted.");
    }
    let count = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM response.media WHERE response_id = $1"#,
        doc.id
    )
    .fetch_one(&cx.db)
    .await?;
    if count >= MAX_FILES {
        return invalid(format!("At most {MAX_FILES} files per document."));
    }
    let digest = cx.vault.hash("media", &data_hex(bytes));
    let size = bytes.len() as i32;
    let saved = sqlx::query!(
        "INSERT INTO response.media AS m (id, response_id, mime, size, digest, content)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (id) DO UPDATE SET size = m.size WHERE m.response_id = $2 AND m.digest = $5",
        id,
        doc.id,
        mime,
        size,
        digest,
        cx.vault.seal(id.as_bytes(), bytes)?
    )
    .execute(&cx.db)
    .await?;
    if saved.rows_affected() == 0 {
        return conflict("This file ID is already in use.");
    }
    Ok(Media {
        id,
        mime: mime.to_owned(),
        size,
    })
}

fn data_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut text, b| {
        let _ = write!(text, "{b:02x}");
        text
    })
}

/// (type, contents)
pub async fn load_media(cx: &Cx, doc: Uuid, id: Uuid) -> Result<(String, Vec<u8>)> {
    let row = sqlx::query!(
        "SELECT mime, content FROM response.media WHERE id = $1 AND response_id = $2",
        id,
        doc
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The file"))?;
    Ok((row.mime, cx.vault.open(id.as_bytes(), &row.content)?))
}
