//! Dokumen isian: menerima peristiwa, mengirim, dan berpindah status.

use std::collections::HashSet;

use agora_campaign::StageInfo;
use agora_form::{Isian, Jawaban, Kerahasiaan, Posisi, Tampilan};
use agora_iam::common::{Result, conflict, invalid, paragraph};
use agora_iam::{Cx, Error, text_enum};
use agora_listing::UnitRef;
use agora_sync_proto::{Diterima, Peristiwa, Perubahan, terapkan};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

const PAGE_SIZE: i64 = 50;
const MAX_EVENTS: usize = 500;
const MAX_EVENT_BYTES: usize = 16 * 1024;
const MAX_ANSWERS_BYTES: usize = 2 * 1024 * 1024;
const MAX_ROWS: usize = 500;
/// Jeda lebih lama dari ini tidak dihitung sebagai waktu aktif.
const IDLE: Duration = Duration::minutes(5);

text_enum!(Status {
    Ditugaskan = "ditugaskan",
    Dikerjakan = "dikerjakan",
    Terkirim = "terkirim",
    Dikembalikan = "dikembalikan",
    Disetujui = "disetujui",
    Final = "final",
    TanpaRespons = "tanpa_respons",
});

impl Status {
    pub fn editable(self) -> bool {
        matches!(
            self,
            Status::Ditugaskan | Status::Dikerjakan | Status::Dikembalikan
        )
    }
}

text_enum!(Channel {
    Petugas = "petugas",
    TautanUnik = "tautan_unik",
    TautanGenerik = "tautan_generik",
});
text_enum!(AuthorKind {
    Petugas = "petugas",
    Responden = "responden",
    Pengawas = "pengawas",
});
text_enum!(Outcome {
    JanjiUlang = "janji_ulang",
    TidakDitemukan = "tidak_ditemukan",
    Menolak = "menolak",
    Pindah = "pindah",
    Lainnya = "lainnya",
});

/// Siapa yang mengisi atau mengubah status.
#[derive(Clone, Copy, Debug)]
pub struct Author {
    pub kind: AuthorKind,
    pub id: Uuid,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Document {
    pub id: Uuid,
    #[serde(skip)]
    pub org_id: Uuid,
    pub campaign_id: Uuid,
    pub stage_id: Uuid,
    pub form_id: Uuid,
    pub form_version: i32,
    pub unit_id: Option<Uuid>,
    /// `utama` atau `ulang`.
    pub kind: String,
    pub region_code: String,
    pub status: Status,
    pub channel: Channel,
    pub holder: Option<Uuid>,
    pub counted: bool,
    pub outcome: Option<String>,
    pub active_seconds: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentPage {
    pub items: Vec<Document>,
    pub total: i64,
    pub page_size: i64,
}

#[derive(Debug, Default)]
pub struct DocumentFilter<'a> {
    pub stage: Option<Uuid>,
    pub holder: Option<Uuid>,
    pub statuses: Vec<&'static str>,
    pub region: &'a str,
    pub kind: Option<&'static str>,
    /// Hanya dokumen ini.
    pub only: Option<Vec<Uuid>>,
    pub page: u32,
}

/// Isian terkini beserta kuesionernya.
#[derive(Debug, Serialize, ToSchema)]
pub struct Answers {
    /// Teks kuesioner versi yang dipakai dokumen ini.
    pub source: String,
    #[schema(value_type = Object)]
    pub isian: Isian,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HistoryItem {
    pub seq: i64,
    pub author_kind: AuthorKind,
    pub author_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub change: Perubahan,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusChange {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub from_status: Status,
    pub to_status: Status,
    pub author_kind: AuthorKind,
    pub author_id: Option<Uuid>,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Visit {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub outcome: Outcome,
    pub note: String,
    pub user_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewVisit {
    pub outcome: Outcome,
    #[serde(default)]
    pub note: String,
    /// Kasus ditutup sebagai tanpa respons.
    #[serde(default)]
    pub close: bool,
}

/// Menyiapkan partisi riwayat untuk satu kegiatan. Aman dipanggil berulang.
pub async fn prepare(cx: &Cx, campaign: Uuid) -> Result<()> {
    sqlx::query("SELECT response.ensure_partition($1)")
        .bind(campaign)
        .execute(&cx.db)
        .await?;
    Ok(())
}

/// Membuat dokumen untuk unit yang belum punya. Yang sudah ada tidak diubah. Mengembalikan
/// ID dokumen semua unit, urut seperti `units`.
pub async fn ensure(
    cx: &Cx,
    stage: &StageInfo,
    units: &[UnitRef],
    channel: Channel,
) -> Result<Vec<Uuid>> {
    let (form, version) = stage.form()?;
    let ids: Vec<Uuid> = units.iter().map(|_| Uuid::now_v7()).collect();
    let unit_ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    let regions: Vec<String> = units.iter().map(|u| u.region_code.clone()).collect();
    sqlx::query!(
        "INSERT INTO response.response
             (id, org_id, campaign_id, stage_id, form_id, form_version, channel, unit_id, region_code)
         SELECT u.id, $1, $2, $3, $4, $5, $6, u.unit, u.region
         FROM unnest($7::uuid[], $8::uuid[], $9::text[]) AS u (id, unit, region)
         ON CONFLICT DO NOTHING",
        stage.org_id,
        stage.campaign_id,
        stage.id,
        form,
        version,
        channel.as_str(),
        &ids,
        &unit_ids,
        &regions
    )
    .execute(&cx.db)
    .await?;
    let found = sqlx::query!(
        r#"SELECT u.unit AS "unit!", r.id FROM unnest($2::uuid[]) WITH ORDINALITY AS u (unit, n)
           JOIN response.response r ON r.stage_id = $1 AND r.unit_id = u.unit AND r.kind = 'utama'
           ORDER BY u.n"#,
        stage.id,
        &unit_ids
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(found.into_iter().map(|r| r.id).collect())
}

/// Menyerahkan dokumen yang belum terkirim ke satu petugas. Isian yang sudah ada tetap.
/// Mengembalikan ID yang sekarang dipegangnya; dokumen yang sudah terkirim tidak ikut.
pub async fn hand_over(cx: &Cx, ids: &[Uuid], holder: Uuid) -> Result<Vec<Uuid>> {
    let mut tx = cx.db.begin().await?;
    let moved = sqlx::query_scalar!(
        "UPDATE response.response SET holder = $2, channel = 'petugas', updated_at = now()
         WHERE id = ANY($1) AND status IN ('ditugaskan', 'dikerjakan', 'dikembalikan')
         RETURNING id",
        ids,
        holder
    )
    .fetch_all(&mut *tx)
    .await?;
    // Hanya satu pengisi pada satu waktu.
    sqlx::query!(
        "DELETE FROM response.respondent_session WHERE response_id = ANY($1)",
        &moved
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(moved)
}

pub async fn get(cx: &Cx, id: Uuid) -> Result<Document> {
    fetch(&mut *cx.db.acquire().await?, id, false).await
}

async fn fetch(conn: &mut PgConnection, id: Uuid, lock: bool) -> Result<Document> {
    if lock {
        sqlx::query!(
            "SELECT id FROM response.response WHERE id = $1 FOR UPDATE",
            id
        )
        .fetch_optional(&mut *conn)
        .await?;
    }
    sqlx::query_as!(
        Document,
        "SELECT id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, kind, region_code,
                status, channel, holder, counted, outcome, active_seconds, started_at, submitted_at,
                updated_at
         FROM response.response WHERE id = $1",
        id
    )
    .fetch_optional(conn)
    .await?
    .ok_or(Error::NotFound("Dokumen"))
}

pub async fn list(
    cx: &Cx,
    org: Uuid,
    reach: &[String],
    filter: DocumentFilter<'_>,
) -> Result<DocumentPage> {
    let statuses: Vec<String> = filter.statuses.iter().map(|s| (*s).to_owned()).collect();
    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM response.response
           WHERE org_id = $1 AND ($2::uuid IS NULL OR stage_id = $2)
             AND ($3::uuid IS NULL OR holder = $3)
             AND (cardinality($4::text[]) = 0 OR status = ANY($4))
             AND starts_with(region_code, $5) AND ($6::text IS NULL OR kind = $6)
             AND EXISTS (SELECT 1 FROM unnest($7::text[]) p WHERE starts_with(region_code, p))
             AND ($8::uuid[] IS NULL OR id = ANY($8))"#,
        org,
        filter.stage,
        filter.holder,
        &statuses,
        filter.region,
        filter.kind,
        reach,
        filter.only.as_deref()
    )
    .fetch_one(&cx.db)
    .await?;
    let items = sqlx::query_as!(
        Document,
        "SELECT id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, kind, region_code,
                status, channel, holder, counted, outcome, active_seconds, started_at, submitted_at,
                updated_at
         FROM response.response
         WHERE org_id = $1 AND ($2::uuid IS NULL OR stage_id = $2)
           AND ($3::uuid IS NULL OR holder = $3)
           AND (cardinality($4::text[]) = 0 OR status = ANY($4))
           AND starts_with(region_code, $5) AND ($6::text IS NULL OR kind = $6)
           AND EXISTS (SELECT 1 FROM unnest($7::text[]) p WHERE starts_with(region_code, p))
           AND ($10::uuid[] IS NULL OR id = ANY($10))
         -- Yang paling lama menunggu di depan.
         ORDER BY submitted_at NULLS LAST, region_code, id LIMIT $8 OFFSET $9",
        org,
        filter.stage,
        filter.holder,
        &statuses,
        filter.region,
        filter.kind,
        reach,
        PAGE_SIZE,
        i64::from(filter.page.max(1) - 1) * PAGE_SIZE,
        filter.only.as_deref()
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(DocumentPage {
        items,
        total,
        page_size: PAGE_SIZE,
    })
}

async fn snapshot(cx: &Cx, conn: &mut PgConnection, id: Uuid) -> Result<Isian> {
    let sealed = sqlx::query_scalar!(
        "SELECT content FROM response.response_snapshot WHERE response_id = $1",
        id
    )
    .fetch_optional(conn)
    .await?;
    match sealed {
        Some(sealed) => cx.vault.open_json(id.as_bytes(), &sealed),
        None => Ok(Isian::default()),
    }
}

pub async fn answers(cx: &Cx, doc: &Document) -> Result<Answers> {
    let form = agora_questionnaire::compiled(&cx.db, doc.form_id, doc.form_version).await?;
    Ok(Answers {
        source: form.source.clone(),
        isian: snapshot(cx, &mut *cx.db.acquire().await?, doc.id).await?,
    })
}

/// Keadaan layar menurut server.
pub async fn view(cx: &Cx, doc: &Document) -> Result<Tampilan> {
    let form = agora_questionnaire::compiled(&cx.db, doc.form_id, doc.form_version).await?;
    let isian = snapshot(cx, &mut *cx.db.acquire().await?, doc.id).await?;
    Ok(agora_form::tampilkan(
        &form.form,
        &isian,
        &Posisi::default(),
    ))
}

/// Menerima peristiwa. Yang sudah pernah diterima dilewati, jadi kiriman aman diulang.
pub async fn push(cx: &Cx, id: Uuid, author: Author, events: &[Peristiwa]) -> Result<Diterima> {
    if events.len() > MAX_EVENTS {
        return invalid(format!("Maksimal {MAX_EVENTS} peristiwa per kiriman."));
    }
    let mut tx = cx.db.begin().await?;
    let doc = fetch(&mut tx, id, true).await?;
    let row = sqlx::query!(
        "SELECT seq, last_event_at, sensitive FROM response.response WHERE id = $1",
        id
    )
    .fetch_one(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = events.iter().map(|e| e.id).collect();
    let mut seen: HashSet<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM response.response_event
         WHERE campaign_id = $1 AND response_id = $2 AND id = ANY($3)",
        doc.campaign_id,
        id,
        &ids
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let fresh: Vec<&Peristiwa> = events.iter().filter(|e| seen.insert(e.id)).collect();
    if fresh.is_empty() {
        return Ok(Diterima {
            baru: 0,
            urutan: row.seq,
        });
    }
    if !doc.status.editable() {
        return conflict("Dokumen ini sudah terkirim, jadi isiannya tidak bisa diubah.");
    }

    let compiled = agora_questionnaire::compiled(&mut *tx, doc.form_id, doc.form_version).await?;
    let variables = &compiled.form.model.variabel;
    let mut isian = snapshot(cx, &mut tx, id).await?;
    let now = OffsetDateTime::now_utc();
    let mut seq = row.seq;
    let mut last = row.last_event_at;
    let mut active = Duration::ZERO;
    let mut sensitive = row.sensitive;
    let (mut seqs, mut times, mut payloads) = (vec![], vec![], vec![]);
    for event in &fresh {
        let bytes = serde_json::to_vec(&event.perubahan).map_err(agora_iam::common::internal)?;
        if bytes.len() > MAX_EVENT_BYTES {
            return invalid("Satu jawaban terlalu panjang.");
        }
        if let Perubahan::Jawab {
            variabel, jawaban, ..
        } = &event.perubahan
        {
            let Some(variable) = variables.iter().find(|v| v.id == *variabel) else {
                return invalid(format!("Variabel {variabel} tidak ada di kuesioner ini."));
            };
            sensitive |= variable.kerahasiaan == Some(Kerahasiaan::Rahasia)
                && matches!(jawaban, Some(Jawaban::Isi(_)));
        }
        terapkan(&mut isian, &event.perubahan);
        // Jam perangkat bisa salah; yang di masa depan dianggap sekarang.
        let at = event.waktu.min(now);
        if let Some(gap) = last
            .map(|l| at - l)
            .filter(|g| g.is_positive() && *g <= IDLE)
        {
            active += gap;
        }
        last = Some(last.map_or(at, |l| l.max(at)));
        seq += 1;
        seqs.push(seq);
        times.push(at);
        payloads.push(cx.vault.seal(event.id.as_bytes(), &bytes)?);
    }
    if isian.baris.values().any(|rows| rows.len() > MAX_ROWS) {
        return invalid(format!("Maksimal {MAX_ROWS} baris per daftar."));
    }
    let content = serde_json::to_vec(&isian).map_err(agora_iam::common::internal)?;
    if content.len() > MAX_ANSWERS_BYTES {
        return invalid("Isian dokumen ini terlalu besar.");
    }

    let fresh_ids: Vec<Uuid> = fresh.iter().map(|e| e.id).collect();
    sqlx::query!(
        "INSERT INTO response.response_event
             (campaign_id, response_id, id, seq, author_kind, author_id, client_at, payload)
         SELECT $1, $2, e.id, e.seq, $3, $4, e.at, e.payload
         FROM unnest($5::uuid[], $6::bigint[], $7::timestamptz[], $8::bytea[]) AS e (id, seq, at, payload)",
        doc.campaign_id,
        id,
        author.kind.as_str(),
        author.id,
        &fresh_ids,
        &seqs,
        &times,
        &payloads
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO response.response_snapshot (response_id, seq, content) VALUES ($1, $2, $3)
         ON CONFLICT (response_id) DO UPDATE SET seq = excluded.seq, content = excluded.content",
        id,
        seq,
        cx.vault.seal(id.as_bytes(), &content)?
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE response.response
         SET seq = $2, last_event_at = $3, active_seconds = active_seconds + $4, sensitive = $5,
             started_at = coalesce(started_at, now()), updated_at = now()
         WHERE id = $1",
        id,
        seq,
        last,
        active.whole_seconds() as i32,
        sensitive
    )
    .execute(&mut *tx)
    .await?;
    if doc.status == Status::Ditugaskan {
        set_status(&mut tx, &doc, Status::Dikerjakan, author, "").await?;
    }
    tx.commit().await?;
    Ok(Diterima {
        baru: fresh.len(),
        urutan: seq,
    })
}

async fn set_status(
    conn: &mut PgConnection,
    doc: &Document,
    to: Status,
    author: Author,
    reason: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE response.response
         SET status = $2, updated_at = now(),
             submitted_at = CASE WHEN $2 = 'terkirim' THEN now() ELSE submitted_at END,
             decided_at = CASE WHEN $2 IN ('disetujui', 'dikembalikan', 'final') THEN now() ELSE decided_at END,
             outcome = CASE WHEN $2 IN ('dikerjakan', 'terkirim') THEN NULL ELSE outcome END
         WHERE id = $1",
        doc.id,
        to.as_str()
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "INSERT INTO response.status_change
             (response_id, from_status, to_status, author_kind, author_id, reason)
         VALUES ($1, $2, $3, $4, $5, $6)",
        doc.id,
        doc.status.as_str(),
        to.as_str(),
        author.kind.as_str(),
        author.id,
        reason
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Mengirim dokumen setelah server memeriksa ulang semuanya. Mengembalikan pesan rule
/// "di server", yang hanya untuk pengawas.
pub async fn submit(cx: &Cx, id: Uuid, author: Author) -> Result<Vec<agora_form::Pesan>> {
    let mut tx = cx.db.begin().await?;
    let doc = fetch(&mut tx, id, true).await?;
    if doc.status == Status::Terkirim {
        return Ok(vec![]); // kiriman ulang karena balasan pertama tidak sampai
    }
    if !doc.status.editable() {
        return conflict("Dokumen ini tidak bisa dikirim lagi.");
    }
    let compiled = agora_questionnaire::compiled(&mut *tx, doc.form_id, doc.form_version).await?;
    let form = &compiled.form;
    let isian = snapshot(cx, &mut tx, id).await?;
    let view = agora_form::tampilkan(form, &isian, &Posisi::default());
    if !view.bisa_kirim {
        let blocking = view
            .pesan
            .iter()
            .find(|m| m.tingkat == agora_form::Tingkat::Galat);
        return invalid(match blocking {
            Some(m) => format!("Belum bisa dikirim. {}", m.teks),
            None if view.kurang > 0 => format!(
                "Belum bisa dikirim: {} pertanyaan wajib belum dijawab.",
                view.kurang
            ),
            None => "Belum bisa dikirim: ada peringatan yang perlu diberi alasan.".to_owned(),
        });
    }

    let mut duplicates = HashSet::new();
    sqlx::query!(
        "DELETE FROM response.blind_index WHERE response_id = $1",
        id
    )
    .execute(&mut *tx)
    .await?;
    // Wawancara ulang memang mengulang identitas yang sama.
    let compared = if doc.kind == "utama" {
        agora_form::variabel_ganda(form)
    } else {
        vec![]
    };
    for variable in compared {
        for (row, text) in texts(&isian, &variable) {
            let hash = cx.vault.hash("ganda", &agora_listing::normalize(&text));
            let elsewhere = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM response.blind_index
                       WHERE stage_id = $1 AND variable_id = $2 AND hash = $3) AS "e!""#,
                doc.stage_id,
                variable,
                hash
            )
            .fetch_one(&mut *tx)
            .await?;
            if elsewhere {
                duplicates.insert((variable.clone(), row.clone()));
            }
            sqlx::query!(
                "INSERT INTO response.blind_index (stage_id, variable_id, hash, response_id, row_key)
                 VALUES ($1, $2, $3, $4, $5)",
                doc.stage_id,
                variable,
                hash,
                id,
                row.unwrap_or_default()
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    let messages = agora_form::periksa_server(form, &isian, &duplicates);
    set_status(&mut tx, &doc, Status::Terkirim, author, "").await?;
    tx.commit().await?;
    Ok(messages)
}

/// Jawaban terisi satu variabel di semua barisnya, sebagai teks.
fn texts(isian: &Isian, variable: &str) -> Vec<(Option<String>, String)> {
    let text = |answer: Option<&Jawaban>| match answer {
        Some(Jawaban::Isi(serde_json::Value::String(text))) if !text.trim().is_empty() => {
            Some(text.clone())
        }
        Some(Jawaban::Isi(value @ serde_json::Value::Number(_))) => Some(value.to_string()),
        _ => None,
    };
    let own = text(isian.nilai.get(variable)).map(|t| (None, t));
    let rows = isian.baris.values().flatten();
    let rows = rows.filter_map(|r| Some((Some(r.kunci.clone()), text(r.nilai.get(variable))?)));
    own.into_iter().chain(rows).collect()
}

/// Keputusan pengawas atau manajer. Perpindahan yang tidak dikenal ditolak.
pub async fn change_status(
    cx: &Cx,
    id: Uuid,
    author: Author,
    to: Status,
    reason: &str,
) -> Result<Document> {
    let reason = paragraph(reason, "Alasan", 2000)?;
    let mut tx = cx.db.begin().await?;
    let doc = fetch(&mut tx, id, true).await?;
    let allowed = matches!(
        (doc.status, to),
        (Status::Terkirim, Status::Disetujui | Status::Dikembalikan)
            | (Status::Disetujui, Status::Final | Status::Dikembalikan)
            | (Status::Final, Status::Dikembalikan)
            | (Status::TanpaRespons, Status::Ditugaskan)
    );
    if !allowed {
        return conflict(format!(
            "Dokumen berstatus {} tidak bisa menjadi {}. Muat ulang halaman ini.",
            doc.status.as_str().replace('_', " "),
            to.as_str().replace('_', " ")
        ));
    }
    if doc.status == Status::Final && reason.is_empty() {
        return invalid("Tulis alasan membuka kembali dokumen final.");
    }
    set_status(&mut tx, &doc, to, author, &reason).await?;
    tx.commit().await?;
    get(cx, id).await
}

pub async fn visit(cx: &Cx, id: Uuid, author: Author, new: NewVisit) -> Result<Document> {
    let note = paragraph(&new.note, "Catatan", 1000)?;
    if new.close && new.outcome == Outcome::JanjiUlang {
        return invalid("Kasus dengan janji ulang belum bisa ditutup.");
    }
    let mut tx = cx.db.begin().await?;
    let doc = fetch(&mut tx, id, true).await?;
    if !doc.status.editable() {
        return conflict("Dokumen ini sudah terkirim atau ditutup.");
    }
    sqlx::query!(
        "INSERT INTO response.visit (id, response_id, outcome, note, user_id)
         VALUES ($1, $2, $3, $4, $5)",
        Uuid::now_v7(),
        id,
        new.outcome.as_str(),
        note,
        author.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE response.response SET outcome = $2, updated_at = now() WHERE id = $1",
        id,
        new.outcome.as_str()
    )
    .execute(&mut *tx)
    .await?;
    if new.close {
        set_status(&mut tx, &doc, Status::TanpaRespons, author, &note).await?;
    }
    tx.commit().await?;
    get(cx, id).await
}

pub async fn visits(cx: &Cx, id: Uuid) -> Result<Vec<Visit>> {
    Ok(sqlx::query_as!(
        Visit,
        "SELECT at, outcome, note, user_id FROM response.visit WHERE response_id = $1 ORDER BY at",
        id
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn status_history(cx: &Cx, id: Uuid) -> Result<Vec<StatusChange>> {
    Ok(sqlx::query_as!(
        StatusChange,
        "SELECT at, from_status, to_status, author_kind, author_id, reason
         FROM response.status_change WHERE response_id = $1 ORDER BY at",
        id
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Seluruh riwayat perubahan jawaban, terbaru di depan.
pub async fn events(cx: &Cx, doc: &Document) -> Result<Vec<HistoryItem>> {
    let rows = sqlx::query!(
        "SELECT id, seq, author_kind, author_id, client_at, payload FROM response.response_event
         WHERE campaign_id = $1 AND response_id = $2 ORDER BY seq DESC LIMIT 1000",
        doc.campaign_id,
        doc.id
    )
    .fetch_all(&cx.db)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(HistoryItem {
                seq: r.seq,
                author_kind: r.author_kind.into(),
                author_id: r.author_id,
                at: r.client_at,
                change: cx.vault.open_json(r.id.as_bytes(), &r.payload)?,
            })
        })
        .collect()
}

/// Dokumen kosong untuk wawancara ulang atas unit yang sama.
pub async fn create_repeat(cx: &Cx, origin: &Document, holder: Uuid) -> Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO response.response
             (id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, kind, region_code,
              channel, holder, counted)
         SELECT $1, org_id, campaign_id, stage_id, form_id, form_version, unit_id, 'ulang',
                region_code, 'petugas', $3, false
         FROM response.response WHERE id = $2",
        id,
        origin.id,
        holder
    )
    .execute(&cx.db)
    .await
    .map_err(agora_iam::common::unique(
        "Unit ini sudah punya wawancara ulang.",
    ))?;
    Ok(id)
}

/// Dokumen yang disetujui atau final beserta isiannya, untuk ekspor.
pub async fn final_documents(cx: &Cx, stage: Uuid) -> Result<Vec<(Document, Isian)>> {
    let docs = sqlx::query_as!(
        Document,
        "SELECT id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, kind, region_code,
                status, channel, holder, counted, outcome, active_seconds, started_at, submitted_at,
                updated_at
         FROM response.response
         WHERE stage_id = $1 AND kind = 'utama' AND status IN ('disetujui', 'final')
         ORDER BY region_code, id",
        stage
    )
    .fetch_all(&cx.db)
    .await?;
    let ids: Vec<Uuid> = docs.iter().map(|d| d.id).collect();
    let mut contents: std::collections::HashMap<Uuid, Vec<u8>> = sqlx::query!(
        "SELECT response_id, content FROM response.response_snapshot WHERE response_id = ANY($1)",
        &ids
    )
    .fetch_all(&cx.db)
    .await?
    .into_iter()
    .map(|r| (r.response_id, r.content))
    .collect();
    docs.into_iter()
        .map(|doc| {
            let isian = match contents.remove(&doc.id) {
                Some(sealed) => cx.vault.open_json(doc.id.as_bytes(), &sealed)?,
                None => Isian::default(),
            };
            Ok((doc, isian))
        })
        .collect()
}

/// Unit yang tidak perlu ditugaskan lagi: sudah dipegang petugas (nilainya ID petugas),
/// sudah selesai, atau undangannya masih berlaku.
pub async fn holders(
    cx: &Cx,
    stage: Uuid,
    units: &[UnitRef],
) -> Result<std::collections::HashMap<Uuid, Option<Uuid>>> {
    let ids: Vec<Uuid> = units.iter().map(|u| u.id).collect();
    let rows = sqlx::query!(
        r#"SELECT r.unit_id AS "unit!", r.holder FROM response.response r
           WHERE r.stage_id = $1 AND r.unit_id = ANY($2) AND r.kind = 'utama'
             AND (r.holder IS NOT NULL
                  OR r.status NOT IN ('ditugaskan', 'dikerjakan', 'dikembalikan')
                  OR EXISTS (SELECT 1 FROM response.access_link l
                             WHERE l.stage_id = r.stage_id AND l.unit_id = r.unit_id
                               AND l.revoked_at IS NULL AND l.expires_at > now()))"#,
        stage,
        &ids
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.unit, r.holder)).collect())
}

/// Dokumen terbuka milik satu petugas: (ID, kode wilayah).
pub async fn open_held(cx: &Cx, stage: Uuid, holder: Uuid) -> Result<Vec<(Uuid, String)>> {
    let rows = sqlx::query!(
        "SELECT id, region_code FROM response.response
         WHERE stage_id = $1 AND holder = $2 AND status IN ('ditugaskan', 'dikerjakan', 'dikembalikan')",
        stage,
        holder
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.region_code)).collect())
}

/// Dokumen utama yang pernah terkirim di satu tahap.
pub async fn submitted(cx: &Cx, stage: Uuid) -> Result<Vec<Document>> {
    Ok(sqlx::query_as!(
        Document,
        "SELECT id, org_id, campaign_id, stage_id, form_id, form_version, unit_id, kind, region_code,
                status, channel, holder, counted, outcome, active_seconds, started_at, submitted_at,
                updated_at
         FROM response.response
         WHERE stage_id = $1 AND kind = 'utama' AND submitted_at IS NOT NULL ORDER BY id",
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Batas durasi yang dianggap terlalu cepat; `None` bila pembandingnya belum cukup.
pub async fn fast_limit(cx: &Cx, doc: &Document, percentile: f64) -> Result<Option<f64>> {
    let row = sqlx::query!(
        r#"SELECT count(*) AS "n!", percentile_cont($3) WITHIN GROUP (ORDER BY active_seconds) AS limit_seconds
           FROM response.response
           WHERE stage_id = $1 AND id <> $2 AND kind = 'utama' AND submitted_at IS NOT NULL"#,
        doc.stage_id,
        doc.id,
        percentile.clamp(0.0, 1.0)
    )
    .fetch_one(&cx.db)
    .await?;
    Ok(row.limit_seconds.filter(|_| row.n >= 20))
}

/// Rekap satu tahap per wilayah dan petugas, bahan dasbor.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Aggregate {
    pub region_code: String,
    pub holder: Option<Uuid>,
    pub total: i64,
    pub in_progress: i64,
    pub waiting: i64,
    pub returned: i64,
    pub approved: i64,
    pub nonresponse: i64,
    /// Pernah terkirim.
    pub sent: i64,
    pub ever_reviewed: i64,
    pub ever_returned: i64,
    pub active_seconds: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_event: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub oldest_waiting: Option<OffsetDateTime>,
}

pub async fn aggregate(cx: &Cx, stage: Uuid) -> Result<Vec<Aggregate>> {
    Ok(sqlx::query_as!(
        Aggregate,
        r#"SELECT r.region_code, r.holder, count(*) AS "total!",
                  count(*) FILTER (WHERE r.status = 'dikerjakan') AS "in_progress!",
                  count(*) FILTER (WHERE r.status = 'terkirim') AS "waiting!",
                  count(*) FILTER (WHERE r.status = 'dikembalikan') AS "returned!",
                  count(*) FILTER (WHERE r.status IN ('disetujui', 'final')) AS "approved!",
                  count(*) FILTER (WHERE r.status = 'tanpa_respons') AS "nonresponse!",
                  count(*) FILTER (WHERE r.submitted_at IS NOT NULL) AS "sent!",
                  count(*) FILTER (WHERE r.decided_at IS NOT NULL) AS "ever_reviewed!",
                  count(*) FILTER (WHERE EXISTS (
                      SELECT 1 FROM response.status_change c
                      WHERE c.response_id = r.id AND c.to_status = 'dikembalikan')) AS "ever_returned!",
                  coalesce(sum(r.active_seconds) FILTER (WHERE r.submitted_at IS NOT NULL), 0) AS "active_seconds!",
                  max(r.last_event_at) AS last_event,
                  min(r.submitted_at) FILTER (WHERE r.status = 'terkirim') AS oldest_waiting
           FROM response.response r
           WHERE r.stage_id = $1 AND r.kind = 'utama' AND r.counted
           GROUP BY r.region_code, r.holder"#,
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

/// Menutup pemeriksaan: semua dokumen yang disetujui menjadi final.
pub async fn finalize(cx: &Cx, stage: Uuid, author: Author) -> Result<usize> {
    let ids = sqlx::query_scalar!(
        "SELECT id FROM response.response WHERE stage_id = $1 AND status = 'disetujui' ORDER BY id",
        stage
    )
    .fetch_all(&cx.db)
    .await?;
    let mut tx = cx.db.begin().await?;
    let mut count = 0;
    for id in ids {
        let doc = fetch(&mut tx, id, true).await?;
        if doc.status == Status::Disetujui {
            set_status(&mut tx, &doc, Status::Final, author, "").await?;
            count += 1;
        }
    }
    tx.commit().await?;
    Ok(count)
}
