//! M04 Kuesioner: penyimpanan, versi, dan penerbitan. Aturannya sendiri ada di `agora-form`.
//!
//! Modul lain hanya boleh memanggil antarmuka publik crate ini, bukan tabelnya.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use agora_form::{Periksa, Tingkat};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// Kuesioner terbesar di dokumen (1.000 pertanyaan) sekitar 200 KB.
const MAX_SOURCE: usize = 1024 * 1024;

pub use agora_iam::Actor;

#[derive(Debug, Serialize, ToSchema)]
pub struct FormSummary {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    /// Nomor versi yang masih draf.
    pub draft: Option<i32>,
    /// Nomor versi terbit terakhir.
    pub published: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionSummary {
    pub number: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub published_at: Option<OffsetDateTime>,
    pub digest: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormDetail {
    pub form: FormSummary,
    /// Terbaru di depan.
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormVersion {
    pub number: i32,
    pub source: String,
    pub revision: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub published_at: Option<OffsetDateTime>,
    /// Teks versi terbit sebelumnya, untuk memeriksa kecocokan data lama.
    pub previous_source: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// Kerangka singkat yang sudah bisa dipratinjau.
    Kerangka,
    /// Contoh pendataan keluarga dari dokumen rancangan.
    PendataanKeluarga,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewForm {
    /// Huruf, angka, dan garis bawah; tidak bisa diubah setelah dibuat.
    pub code: String,
    pub title: String,
    pub template: Template,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaveDraft {
    pub source: String,
    /// Revisi yang diubah; ditolak bila sudah ada yang lebih baru.
    pub revision: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PublishDraft {
    pub revision: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Saved {
    pub revision: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum FormError {
    #[error("Kuesioner tidak ditemukan.")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("Kode kuesioner sudah dipakai.")]
    CodeTaken,
    #[error("Kuesioner ini sudah diubah di tempat lain. Muat ulang sebelum melanjutkan.")]
    Stale,
    #[error("Versi yang sudah terbit tidak bisa diubah.")]
    Published,
    #[error("Masih ada draf yang belum terbit.")]
    DraftExists,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("kesalahan internal: {0}")]
    Internal(String),
}

impl From<FormError> for agora_iam::Error {
    fn from(error: FormError) -> Self {
        use agora_iam::Error;
        match error {
            FormError::NotFound => Error::NotFound("Kuesioner"),
            FormError::Invalid(message) => Error::Invalid(message),
            FormError::Database(e) => Error::Database(e),
            FormError::Internal(message) => Error::Internal(message),
            other => Error::Conflict(other.to_string()),
        }
    }
}

pub async fn list(db: &PgPool, org_id: Uuid) -> Result<Vec<FormSummary>, FormError> {
    Ok(sqlx::query_as!(
        FormSummary,
        r#"SELECT f.id, f.code, f.title, f.updated_at,
                  max(v.number) FILTER (WHERE v.published_at IS NULL) AS draft,
                  max(v.number) FILTER (WHERE v.published_at IS NOT NULL) AS published
           FROM questionnaire.form f JOIN questionnaire.form_version v ON v.form_id = f.id
           WHERE f.org_id = $1
           GROUP BY f.id ORDER BY f.updated_at DESC, f.id"#,
        org_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, org_id: Uuid, id: Uuid) -> Result<FormDetail, FormError> {
    let form = sqlx::query!(
        "SELECT code, title, updated_at FROM questionnaire.form WHERE id = $1 AND org_id = $2",
        id,
        org_id
    )
    .fetch_optional(db)
    .await?
    .ok_or(FormError::NotFound)?;
    let versions = sqlx::query_as!(
        VersionSummary,
        "SELECT number, published_at, digest FROM questionnaire.form_version
         WHERE form_id = $1 ORDER BY number DESC",
        id
    )
    .fetch_all(db)
    .await?;
    let latest = |published: bool| {
        let found = versions
            .iter()
            .find(|v| v.published_at.is_some() == published);
        found.map(|v| v.number)
    };
    Ok(FormDetail {
        form: FormSummary {
            id,
            code: form.code,
            title: form.title,
            draft: latest(false),
            published: latest(true),
            updated_at: form.updated_at,
        },
        versions,
    })
}

pub async fn get_version(
    db: &PgPool,
    org_id: Uuid,
    id: Uuid,
    number: i32,
) -> Result<FormVersion, FormError> {
    sqlx::query_as!(
        FormVersion,
        r#"SELECT v.number, v.source, v.revision, v.published_at,
                  (SELECT p.source FROM questionnaire.form_version p
                   WHERE p.form_id = v.form_id AND p.number < v.number
                     AND p.published_at IS NOT NULL
                   ORDER BY p.number DESC LIMIT 1) AS previous_source
           FROM questionnaire.form_version v JOIN questionnaire.form f ON f.id = v.form_id
           WHERE f.id = $1 AND f.org_id = $2 AND v.number = $3"#,
        id,
        org_id,
        number
    )
    .fetch_optional(db)
    .await?
    .ok_or(FormError::NotFound)
}

pub async fn create(db: &PgPool, actor: Actor, new: NewForm) -> Result<FormDetail, FormError> {
    let code = new.code.trim();
    let title = new.title.trim();
    if !agora_form::kode_sah(code) {
        return Err(FormError::Invalid(
            "Kode hanya boleh berisi huruf, angka, dan garis bawah, diawali huruf, dan bukan \
             kata kunci."
                .to_owned(),
        ));
    }
    if title.is_empty() || title.chars().count() > 200 || title.contains(char::is_control) {
        return Err(FormError::Invalid(
            "Judul wajib diisi, maksimal 200 karakter.".to_owned(),
        ));
    }
    let source = match new.template {
        Template::Kerangka => agora_form::kerangka(code, title),
        Template::PendataanKeluarga => agora_form::contoh(code, title),
    };

    let id = Uuid::now_v7();
    let mut tx = db.begin().await?;
    sqlx::query!(
        "INSERT INTO questionnaire.form (id, org_id, code, title, created_by)
         VALUES ($1, $2, $3, $4, $5)",
        id,
        actor.org_id,
        code,
        title,
        actor.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| match e.as_database_error() {
        Some(e) if e.is_unique_violation() => FormError::CodeTaken,
        _ => e.into(),
    })?;
    insert_draft(&mut tx, actor, id, 1, &source).await?;
    tx.commit().await?;
    get(db, actor.org_id, id).await
}

async fn insert_draft(
    conn: &mut PgConnection,
    actor: Actor,
    id: Uuid,
    number: i32,
    source: &str,
) -> Result<(), FormError> {
    sqlx::query!(
        "INSERT INTO questionnaire.form_version (form_id, number, source, updated_by)
         VALUES ($1, $2, $3, $4)",
        id,
        number,
        source,
        actor.user_id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Kunci kuesioner selama transaksi, sehingga simpan, terbit, dan versi baru berurutan.
async fn lock(conn: &mut PgConnection, org_id: Uuid, id: Uuid) -> Result<String, FormError> {
    sqlx::query_scalar!(
        "SELECT code FROM questionnaire.form WHERE id = $1 AND org_id = $2 FOR UPDATE",
        id,
        org_id
    )
    .fetch_optional(conn)
    .await?
    .ok_or(FormError::NotFound)
}

/// Memastikan versi ini draf dan revisinya masih yang terbaru.
async fn editable(
    conn: &mut PgConnection,
    id: Uuid,
    number: i32,
    revision: i32,
) -> Result<(), FormError> {
    let version = sqlx::query!(
        "SELECT revision, published_at FROM questionnaire.form_version
         WHERE form_id = $1 AND number = $2",
        id,
        number
    )
    .fetch_optional(conn)
    .await?
    .ok_or(FormError::NotFound)?;
    if version.published_at.is_some() {
        return Err(FormError::Published);
    }
    if version.revision != revision {
        return Err(FormError::Stale);
    }
    Ok(())
}

/// Memeriksa bisa memakan waktu untuk kuesioner besar, jadi tidak di thread async.
async fn inspect(source: String, previous: Option<String>) -> Result<Periksa, FormError> {
    tokio::task::spawn_blocking(move || agora_form::periksa(&source, previous.as_deref()))
        .await
        .map_err(|e| FormError::Internal(e.to_string()))
}

/// Draf boleh disimpan walaupun masih mengandung galat.
pub async fn save_draft(
    db: &PgPool,
    actor: Actor,
    id: Uuid,
    number: i32,
    draft: SaveDraft,
) -> Result<Saved, FormError> {
    if draft.source.len() > MAX_SOURCE || draft.source.contains('\0') {
        return Err(FormError::Invalid(
            "Teks kuesioner terlalu besar atau berisi karakter yang tidak sah.".to_owned(),
        ));
    }
    let head = inspect(draft.source.clone(), None).await?.kepala;
    let title = head.map(|h| h.judul.chars().take(200).collect::<String>());

    let mut tx = db.begin().await?;
    lock(&mut tx, actor.org_id, id).await?;
    editable(&mut tx, id, number, draft.revision).await?;
    let revision = sqlx::query_scalar!(
        "UPDATE questionnaire.form_version
         SET source = $1, revision = revision + 1, updated_by = $2, updated_at = now()
         WHERE form_id = $3 AND number = $4
         RETURNING revision",
        draft.source,
        actor.user_id,
        id,
        number
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE questionnaire.form SET title = coalesce($1, title), updated_at = now()
         WHERE id = $2",
        title,
        id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Saved { revision })
}

/// Server memeriksa ulang semuanya; pemeriksaan di browser hanya untuk kenyamanan.
pub async fn publish(
    db: &PgPool,
    actor: Actor,
    id: Uuid,
    number: i32,
    revision: i32,
) -> Result<FormDetail, FormError> {
    let version = get_version(db, actor.org_id, id, number).await?;
    let result = inspect(version.source, version.previous_source).await?;

    let mut tx = db.begin().await?;
    let code = lock(&mut tx, actor.org_id, id).await?;
    // Revisi yang sama berarti teks yang diperiksa di atas adalah teks yang diterbitkan.
    editable(&mut tx, id, number, revision).await?;
    if version.revision != revision {
        return Err(FormError::Stale);
    }
    if let Some(reason) = not_ready(&result, &code, number) {
        return Err(FormError::Invalid(reason));
    }
    let content = result
        .form
        .map(|form| serde_json::to_string(&form.model))
        .transpose()
        .map_err(|e| FormError::Internal(e.to_string()))?;
    let digest = content.as_ref().map(|content| {
        let hash = Sha256::digest(content.as_bytes());
        hash.iter().map(|b| format!("{b:02x}")).collect::<String>()
    });
    sqlx::query!(
        "UPDATE questionnaire.form_version
         SET content = $1, digest = $2, published_by = $3, published_at = now()
         WHERE form_id = $4 AND number = $5",
        content,
        digest,
        actor.user_id,
        id,
        number
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE questionnaire.form SET updated_at = now() WHERE id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, actor.org_id, id).await
}

fn not_ready(result: &Periksa, code: &str, number: i32) -> Option<String> {
    let mut errors = result
        .masalah
        .iter()
        .filter(|m| m.tingkat == Tingkat::Galat);
    if let Some(first) = errors.next() {
        return Some(format!(
            "Belum bisa terbit: masih ada {} galat. Baris {}: {}",
            errors.count() + 1,
            first.baris,
            first.pesan
        ));
    }
    if let Some(test) = result.uji.iter().find(|u| !u.lulus) {
        return Some(format!(
            "Belum bisa terbit: skenario \"{}\" tidak lulus.",
            test.nama
        ));
    }
    let head = result.kepala.as_ref()?;
    if head.kode != code {
        return Some(format!("Kode kuesioner harus tetap \"{code}\"."));
    }
    if i64::from(head.versi) != i64::from(number) {
        return Some(format!("Nomor versi di teks harus {number}."));
    }
    None
}

/// Draf baru dari versi terbit terakhir.
pub async fn new_version(db: &PgPool, actor: Actor, id: Uuid) -> Result<FormDetail, FormError> {
    let mut tx = db.begin().await?;
    lock(&mut tx, actor.org_id, id).await?;
    let latest = sqlx::query!(
        "SELECT number, source, published_at FROM questionnaire.form_version
         WHERE form_id = $1 ORDER BY number DESC LIMIT 1",
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    if latest.published_at.is_none() {
        return Err(FormError::DraftExists);
    }
    let number = latest.number + 1;
    let source = agora_form::ganti_versi(&latest.source, number.unsigned_abs())
        .ok_or_else(|| FormError::Internal("versi terbit tidak bisa dibaca".to_owned()))?;
    insert_draft(&mut tx, actor, id, number, &source).await?;
    sqlx::query!(
        "UPDATE questionnaire.form SET updated_at = now() WHERE id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, actor.org_id, id).await
}

/// Versi terbit yang siap dihitung.
pub struct Compiled {
    pub source: String,
    pub form: agora_form::Form,
}

type Cache = Mutex<HashMap<(Uuid, i32), Arc<Compiled>>>;

/// Versi terbit tidak pernah berubah, jadi hasil pemeriksaannya aman disimpan di memori.
///
/// Di dalam transaksi, berikan koneksi transaksinya. Meminta koneksi kedua bisa membuat semua
/// permintaan saling menunggu saat koneksi habis.
pub async fn compiled(
    db: impl PgExecutor<'_>,
    id: Uuid,
    number: i32,
) -> Result<Arc<Compiled>, FormError> {
    static CACHE: LazyLock<Cache> = LazyLock::new(Default::default);
    if let Some(found) = CACHE.lock().unwrap().get(&(id, number)) {
        return Ok(found.clone());
    }
    let source = sqlx::query_scalar!(
        "SELECT source FROM questionnaire.form_version
         WHERE form_id = $1 AND number = $2 AND published_at IS NOT NULL",
        id,
        number
    )
    .fetch_optional(db)
    .await?
    .ok_or(FormError::NotFound)?;
    let form = inspect(source.clone(), None)
        .await?
        .form
        .ok_or_else(|| FormError::Internal("versi terbit tidak bisa dibaca".to_owned()))?;
    let compiled = Arc::new(Compiled { source, form });
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert((id, number), compiled.clone());
    Ok(compiled)
}
