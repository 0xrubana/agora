//! M04 Questionnaire: storage, versions, and publishing. The rules themselves live in `agora-form`.
//!
//! Other modules may only call this crate's public interface, never its tables.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use agora_form::{Checked, Level};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// The largest questionnaire in the design document (1,000 questions) is about 200 KB.
const MAX_SOURCE: usize = 1024 * 1024;

pub use agora_iam::Actor;

#[derive(Debug, Serialize, ToSchema)]
pub struct FormSummary {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    /// Number of the version that is still a draft.
    pub draft: Option<i32>,
    /// Number of the last published version.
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
    /// Newest first.
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormVersion {
    pub number: i32,
    pub source: String,
    pub revision: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub published_at: Option<OffsetDateTime>,
    /// Text of the previously published version, for checking compatibility with existing data.
    pub previous_source: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    #[serde(rename = "kosong")]
    Empty,
    /// A short starter that can already be previewed.
    #[serde(rename = "kerangka")]
    Starter,
    /// The family enumeration example from the design document.
    #[serde(rename = "pendataan_keluarga")]
    FamilyEnumeration,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewForm {
    /// Letters, digits, and underscores; cannot be changed once created.
    pub code: String,
    pub title: String,
    pub template: Template,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaveDraft {
    pub source: String,
    /// The revision being changed; rejected if there is a newer one.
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
    #[error("The questionnaire was not found.")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("The questionnaire code is already in use.")]
    CodeTaken,
    #[error("This questionnaire was changed elsewhere. Reload before continuing.")]
    Stale,
    #[error("A published version cannot be changed.")]
    Published,
    #[error("There is still an unpublished draft.")]
    DraftExists,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
}

impl From<FormError> for agora_iam::Error {
    fn from(error: FormError) -> Self {
        use agora_iam::Error;
        match error {
            FormError::NotFound => Error::NotFound("The questionnaire"),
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
    if !agora_form::is_valid_code(code) {
        return Err(FormError::Invalid(
            "A code may only contain letters, digits, and underscores, must start with a letter, and must not be \
                 a keyword."
                .to_owned(),
        ));
    }
    if title.is_empty() || title.chars().count() > 200 || title.contains(char::is_control) {
        return Err(FormError::Invalid(
            "A title is required, with at most 200 characters.".to_owned(),
        ));
    }
    let source = match new.template {
        Template::Empty => agora_form::empty_form(code, title),
        Template::Starter => agora_form::starter(code, title),
        Template::FamilyEnumeration => agora_form::example(code, title),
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

/// Locks the questionnaire for the transaction, so saving, publishing, and new versions run one
/// after another.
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

/// Makes sure this version is a draft and its revision is still the latest.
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

/// Checking a large questionnaire can take a while, so it does not run on an async thread.
async fn inspect(source: String, previous: Option<String>) -> Result<Checked, FormError> {
    tokio::task::spawn_blocking(move || agora_form::check(&source, previous.as_deref()))
        .await
        .map_err(|e| FormError::Internal(e.to_string()))
}

/// A draft may be saved even while it still has errors.
pub async fn save_draft(
    db: &PgPool,
    actor: Actor,
    id: Uuid,
    number: i32,
    draft: SaveDraft,
) -> Result<Saved, FormError> {
    if draft.source.len() > MAX_SOURCE || draft.source.contains('\0') {
        return Err(FormError::Invalid(
            "The questionnaire text is too large or contains invalid characters.".to_owned(),
        ));
    }
    let head = inspect(draft.source.clone(), None).await?.header;
    let title = head.map(|h| h.title.chars().take(200).collect::<String>());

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

/// The server checks everything again; the browser's check is only a convenience.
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
    // The same revision means the text checked above is the text being published.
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

fn not_ready(result: &Checked, code: &str, number: i32) -> Option<String> {
    let empty = |f: &agora_form::Form| f.model.blocks.iter().all(|b| b.questions.is_empty());
    if result.form.as_ref().is_some_and(empty) {
        return Some("The questionnaire has no questions yet.".to_owned());
    }
    let mut errors = result.problems.iter().filter(|m| m.level == Level::Error);
    if let Some(first) = errors.next() {
        return Some(format!(
            "Cannot publish yet: {} errors remain. Line {}: {}",
            errors.count() + 1,
            first.line,
            first.message
        ));
    }
    if let Some(test) = result.scenarios.iter().find(|u| !u.passed) {
        return Some(format!(
            "Cannot publish yet: scenario \"{}\" does not pass.",
            test.name
        ));
    }
    let head = result.header.as_ref()?;
    if head.code != code {
        return Some(format!("The questionnaire code must stay \"{code}\"."));
    }
    if i64::from(head.version) != i64::from(number) {
        return Some(format!("The version number in the text must be {number}."));
    }
    None
}

/// A new draft from the last published version.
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
    let source = agora_form::with_version(&latest.source, number.unsigned_abs())
        .ok_or_else(|| FormError::Internal("a published version cannot be read".to_owned()))?;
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

/// A published version, ready to evaluate.
pub struct Compiled {
    pub source: String,
    pub form: agora_form::Form,
}

type Cache = Mutex<HashMap<(Uuid, i32), Arc<Compiled>>>;

/// Published versions never change, so their checked form is safe to keep in memory.
///
/// Inside a transaction, pass the transaction's connection. Asking for a second connection can make
/// every request wait on the others once the pool runs out.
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
        .ok_or_else(|| FormError::Internal("a published version cannot be read".to_owned()))?;
    let compiled = Arc::new(Compiled { source, form });
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert((id, number), compiled.clone());
    Ok(compiled)
}
