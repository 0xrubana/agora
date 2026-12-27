//! M16 Notifikasi dan audit: surel dan catatan audit yang hanya bisa ditambah.
//!
//! Modul lain hanya boleh memanggil antarmuka publik crate ini, bukan tabelnya.

use agora_iam::common::{Result, internal};
use agora_iam::{Actor, Cx};
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::Serialize;
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

const PAGE_SIZE: i64 = 100;
const MAX_ATTEMPTS: i32 = 6;

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditEntry {
    pub id: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub user_id: Uuid,
    pub action: String,
    pub target: String,
    #[schema(value_type = Object)]
    pub detail: Value,
}

/// `detail` tidak boleh memuat identitas responden.
pub async fn audit(cx: &Cx, actor: Actor, action: &str, target: &str, detail: Value) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notify.audit_log (org_id, user_id, action, target, detail)
         VALUES ($1, $2, $3, $4, $5)",
        actor.org_id,
        actor.user_id,
        action,
        target,
        detail
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

/// Terbaru di depan. `before` adalah ID terakhir dari halaman sebelumnya.
pub async fn list_audit(
    cx: &Cx,
    org: Uuid,
    user: Option<Uuid>,
    before: Option<i64>,
) -> Result<Vec<AuditEntry>> {
    Ok(sqlx::query_as!(
        AuditEntry,
        "SELECT id, at, user_id, action, target, detail FROM notify.audit_log
         WHERE org_id = $1 AND ($2::uuid IS NULL OR user_id = $2) AND ($3::bigint IS NULL OR id < $3)
         ORDER BY id DESC LIMIT $4",
        org,
        user,
        before,
        PAGE_SIZE
    )
    .fetch_all(&cx.db)
    .await?)
}

pub struct Email {
    pub to: String,
    pub subject: String,
    pub body: String,
}

/// Menaruh surel di antrean. Alamat yang tidak sah dilewati.
pub async fn enqueue(cx: &Cx, org: Uuid, emails: Vec<Email>) -> Result<usize> {
    let (mut ids, mut subjects, mut recipients, mut bodies) = (vec![], vec![], vec![], vec![]);
    for email in emails {
        if email.to.parse::<Mailbox>().is_err() {
            continue;
        }
        let id = Uuid::now_v7();
        recipients.push(cx.vault.seal(id.as_bytes(), email.to.as_bytes())?);
        bodies.push(cx.vault.seal(id.as_bytes(), email.body.as_bytes())?);
        subjects.push(email.subject);
        ids.push(id);
    }
    sqlx::query!(
        "INSERT INTO notify.notification (id, org_id, subject, recipient, body)
         SELECT n.id, $1, n.subject, n.recipient, n.body
         FROM unnest($2::uuid[], $3::text[], $4::bytea[], $5::bytea[]) AS n (id, subject, recipient, body)",
        org,
        &ids,
        &subjects,
        &recipients,
        &bodies
    )
    .execute(&cx.db)
    .await?;
    Ok(ids.len())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QueueStatus {
    pub waiting: i64,
    pub sent: i64,
    pub failed: i64,
}

pub async fn queue_status(cx: &Cx, org: Uuid) -> Result<QueueStatus> {
    Ok(sqlx::query_as!(
        QueueStatus,
        r#"SELECT count(*) FILTER (WHERE status = 'menunggu') AS "waiting!",
                  count(*) FILTER (WHERE status = 'terkirim') AS "sent!",
                  count(*) FILTER (WHERE status = 'gagal') AS "failed!"
           FROM notify.notification WHERE org_id = $1"#,
        org
    )
    .fetch_one(&cx.db)
    .await?)
}

pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    /// `url` seperti `smtps://pengguna:sandi@smtp.contoh.id`.
    pub fn new(url: &str, from: &str) -> Result<Self> {
        Ok(Mailer {
            transport: AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
                .map_err(internal)?
                .build(),
            from: from.parse().map_err(internal)?,
        })
    }
}

/// Mengirim sekelompok surel dari antrean. Mengembalikan jumlah yang diproses.
pub async fn deliver(cx: &Cx, mailer: &Mailer) -> Result<usize> {
    // Diambil dengan menunda percobaan berikutnya, sehingga dua worker tidak mengirim surel
    // yang sama, dan surel tetap dicoba lagi bila worker berhenti di tengah jalan.
    let batch = sqlx::query!(
        "UPDATE notify.notification SET attempts = attempts + 1,
                next_try_at = now() + interval '1 minute' * power(4, attempts)
         WHERE id IN (SELECT id FROM notify.notification
                      WHERE status = 'menunggu' AND next_try_at <= now()
                      ORDER BY next_try_at LIMIT 20 FOR UPDATE SKIP LOCKED)
         RETURNING id, subject, recipient, body, attempts"
    )
    .fetch_all(&cx.db)
    .await?;
    let count = batch.len();
    for row in batch {
        let text = |sealed: &[u8]| {
            let plain = cx.vault.open(row.id.as_bytes(), sealed)?;
            String::from_utf8(plain).map_err(internal)
        };
        let message = Message::builder()
            .from(mailer.from.clone())
            .to(text(&row.recipient)?.parse().map_err(internal)?)
            .subject(row.subject.clone())
            .body(text(&row.body)?)
            .map_err(internal)?;
        let error = match mailer.transport.send(message).await {
            Ok(_) => None,
            Err(e) => Some(e.to_string()),
        };
        let status = match &error {
            None => "terkirim",
            Some(_) if row.attempts >= MAX_ATTEMPTS => "gagal",
            Some(_) => "menunggu",
        };
        sqlx::query!(
            "UPDATE notify.notification SET status = $2, error = $3,
                    sent_at = CASE WHEN $2 = 'terkirim' THEN now() END WHERE id = $1",
            row.id,
            status,
            error.unwrap_or_default()
        )
        .execute(&cx.db)
        .await?;
    }
    Ok(count)
}
