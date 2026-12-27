//! M05 Workers and supervisors: recruitment, teams, training, workload, assignment letters.
//!
//! Other modules may only call this crate's public interface, never its tables.

use std::collections::HashMap;

use agora_iam::common::{
    Result, RowErrors, conflict, internal, invalid, line, optional_line, paragraph, read_csv,
    unique,
};
use agora_iam::{Actor, Cx, Error, text_enum};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

text_enum!(StaffRole { FieldWorker = "petugas", Supervisor = "pengawas" });
text_enum!(EngagementStatus {
    Prospect = "calon",
    Accepted = "diterima",
    Rejected = "ditolak",
    Quit = "berhenti",
});

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Worker {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub region_code: String,
    pub active: bool,
    pub notes: String,
    /// Number of campaigns joined as an accepted worker.
    pub campaigns: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub region_code: String,
    pub active: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Training {
    pub title: String,
    pub score: f64,
    pub passed: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Staff {
    pub worker_id: Uuid,
    pub user_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub region_code: String,
    pub role: StaffRole,
    pub status: EngagementStatus,
    pub contract_no: String,
    pub letter_no: String,
    #[schema(value_type = Option<String>, format = Date)]
    pub letter_until: Option<Date>,
    pub team_id: Option<Uuid>,
    pub team: Option<String>,
    pub trainings: Vec<Training>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StaffInput {
    pub role: StaffRole,
    pub status: EngagementStatus,
    #[serde(default)]
    pub contract_no: String,
    #[serde(default)]
    pub letter_no: String,
    #[schema(value_type = Option<String>, format = Date)]
    pub letter_until: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Team {
    pub id: Uuid,
    pub name: String,
    pub supervisor_id: Uuid,
    pub supervisor: String,
    pub max_members: i32,
    pub members: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TeamInput {
    pub name: String,
    pub supervisor_id: Uuid,
    pub max_members: i32,
    /// Worker IDs; replaces the previous members.
    pub members: Vec<Uuid>,
}

/// Assignment letter with a QR code for verifying its authenticity.
#[derive(Debug, Serialize, ToSchema)]
pub struct Letter {
    pub letter_no: String,
    pub worker_code: String,
    pub worker_name: String,
    pub role: StaffRole,
    pub campaign: String,
    #[schema(value_type = String, format = Date)]
    pub valid_until: Date,
    /// Last part of the verification page address.
    pub token: String,
}

pub async fn list_workers(cx: &Cx, org: Uuid, search: &str) -> Result<Vec<Worker>> {
    Ok(sqlx::query_as!(
        Worker,
        r#"SELECT id, user_id, code, name, phone, email, region_code, active, notes,
                  (SELECT count(*) FROM workforce.engagement e
                   WHERE e.worker_id = w.id AND e.status = 'diterima') AS "campaigns!"
           FROM workforce.worker w
           WHERE org_id = $1 AND (strpos(lower(name), $2) > 0 OR strpos(lower(code), $2) > 0)
           ORDER BY active DESC, name LIMIT 1000"#,
        org,
        search.trim().to_lowercase()
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn get_worker(cx: &Cx, org: Uuid, id: Uuid) -> Result<Worker> {
    sqlx::query_as!(
        Worker,
        r#"SELECT id, user_id, code, name, phone, email, region_code, active, notes,
                  (SELECT count(*) FROM workforce.engagement e
                   WHERE e.worker_id = w.id AND e.status = 'diterima') AS "campaigns!"
           FROM workforce.worker w WHERE id = $1 AND org_id = $2"#,
        id,
        org
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The worker"))
}

pub async fn save_worker(
    cx: &Cx,
    org: Uuid,
    id: Option<Uuid>,
    input: WorkerInput,
) -> Result<Worker> {
    let code = line(&input.code, "Worker code", 32)?;
    let name = line(&input.name, "Name", 120)?;
    let phone = optional_line(&input.phone, "Phone", 40)?;
    let email = optional_line(&input.email, "Email", 254)?.to_lowercase();
    let region = optional_line(&input.region_code, "Region code", 32)?;
    let notes = paragraph(&input.notes, "Notes", 2000)?;
    if let Some(id) = id {
        get_worker(cx, org, id).await?;
    }
    let id = id.unwrap_or_else(Uuid::now_v7);
    sqlx::query!(
        "INSERT INTO workforce.worker (id, org_id, code, name, phone, email, region_code, active, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (id) DO UPDATE SET code = $3, name = $4, phone = $5, email = $6,
             region_code = $7, active = $8, notes = $9",
        id,
        org,
        code,
        name,
        phone,
        email,
        region,
        input.active,
        notes
    )
    .execute(&cx.db)
    .await
    .map_err(unique("The worker code is already in use."))?;
    get_worker(cx, org, id).await
}

/// CSV: kode, nama; optional telepon, email, wilayah. Existing codes are updated.
pub async fn import_workers(cx: &Cx, org: Uuid, csv: &str) -> Result<usize> {
    let rows = read_csv(csv, &["kode", "nama"], 20_000)?;
    let mut errors = RowErrors::default();
    let mut seen = std::collections::HashSet::new();
    let mut columns: [Vec<String>; 5] = Default::default();
    for row in &rows {
        for (column, (name, max)) in columns.iter_mut().zip([
            ("kode", 32),
            ("nama", 120),
            ("telepon", 40),
            ("email", 254),
            ("wilayah", 32),
        ]) {
            match optional_line(row.get(name), name, max) {
                Ok(value) if value.is_empty() && (name == "kode" || name == "nama") => {
                    errors.push(row.number, format!("{name} is required"));
                }
                Ok(value) => column.push(value),
                Err(e) => errors.push(row.number, e),
            }
        }
        if !seen.insert(row.get("kode")) {
            errors.push(
                row.number,
                format!("code {} appears twice", row.get("kode")),
            );
        }
    }
    errors.finish()?;
    let ids: Vec<Uuid> = rows.iter().map(|_| Uuid::now_v7()).collect();
    let [codes, names, phones, emails, regions] = &columns;
    sqlx::query!(
        "INSERT INTO workforce.worker (id, org_id, code, name, phone, email, region_code)
         SELECT w.id, $1, w.code, w.name, w.phone, lower(w.email), w.region
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[])
              AS w (id, code, name, phone, email, region)
         ON CONFLICT (org_id, code) DO UPDATE SET name = excluded.name, phone = excluded.phone,
             email = excluded.email, region_code = excluded.region_code",
        org,
        &ids,
        codes,
        names,
        phones,
        emails,
        regions
    )
    .execute(&cx.db)
    .await?;
    Ok(rows.len())
}

pub async fn link_account(cx: &Cx, org: Uuid, worker: Uuid, user: Uuid) -> Result<()> {
    let done = sqlx::query!(
        "UPDATE workforce.worker SET user_id = $3 WHERE id = $1 AND org_id = $2 AND user_id IS NULL",
        worker,
        org,
        user
    )
    .execute(&cx.db)
    .await
    .map_err(unique("This account is already used by another worker."))?;
    if done.rows_affected() == 0 {
        return conflict("This worker already has an account.");
    }
    Ok(())
}

/// The caller has already verified the right to this campaign.
pub async fn staff(cx: &Cx, campaign: Uuid) -> Result<Vec<Staff>> {
    let mut trainings: HashMap<Uuid, Vec<Training>> = HashMap::new();
    let results = sqlx::query!(
        "SELECT worker_id, title, score, passed FROM workforce.training_result
         WHERE campaign_id = $1 ORDER BY title",
        campaign
    )
    .fetch_all(&cx.db)
    .await?;
    for r in results {
        trainings.entry(r.worker_id).or_default().push(Training {
            title: r.title,
            score: r.score,
            passed: r.passed,
        });
    }
    let rows = sqlx::query!(
        r#"SELECT w.id, w.user_id, w.code, w.name, w.region_code, e.role, e.status, e.contract_no,
                  e.letter_no, e.letter_until, t.id AS "team_id?", t.name AS "team?"
           FROM workforce.engagement e
           JOIN workforce.worker w ON w.id = e.worker_id
           LEFT JOIN workforce.team_member m ON m.campaign_id = e.campaign_id AND m.worker_id = w.id
           LEFT JOIN workforce.team t ON t.id = m.team_id
               OR (t.campaign_id = e.campaign_id AND t.supervisor_id = w.id)
           WHERE e.campaign_id = $1 ORDER BY e.role DESC, w.name, w.id"#,
        campaign
    )
    .fetch_all(&cx.db)
    .await?;
    let mut list: Vec<Staff> = vec![];
    for r in rows {
        // A supervisor can hold several teams.
        if let Some(last) = list.last_mut().filter(|s| s.worker_id == r.id) {
            if let (Some(all), Some(team)) = (&mut last.team, r.team) {
                *all += &format!(", {team}");
            }
            continue;
        }
        list.push(Staff {
            trainings: trainings.remove(&r.id).unwrap_or_default(),
            worker_id: r.id,
            user_id: r.user_id,
            code: r.code,
            name: r.name,
            region_code: r.region_code,
            role: r.role.into(),
            status: r.status.into(),
            contract_no: r.contract_no,
            letter_no: r.letter_no,
            letter_until: r.letter_until,
            team_id: r.team_id,
            team: r.team,
        });
    }
    Ok(list)
}

pub async fn set_staff(
    cx: &Cx,
    actor: Actor,
    campaign: Uuid,
    worker: Uuid,
    input: StaffInput,
) -> Result<()> {
    let found = get_worker(cx, actor.org_id, worker).await?;
    if !found.active && input.status == EngagementStatus::Accepted {
        return conflict("This worker is no longer active.");
    }
    let contract = optional_line(&input.contract_no, "Contract number", 80)?;
    let letter = optional_line(&input.letter_no, "Assignment letter number", 80)?;
    sqlx::query!(
        "INSERT INTO workforce.engagement
             (campaign_id, worker_id, role, status, contract_no, letter_no, letter_until)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (campaign_id, worker_id) DO UPDATE SET role = $3, status = $4,
             contract_no = $5, letter_no = $6, letter_until = $7, updated_at = now()",
        campaign,
        worker,
        input.role.as_str(),
        input.status.as_str(),
        contract,
        letter,
        input.letter_until
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

/// CSV: kode, pelatihan, nilai, lulus (ya/tidak). Workers must already be registered in the
/// campaign.
pub async fn import_training(cx: &Cx, campaign: Uuid, csv: &str) -> Result<usize> {
    let rows = read_csv(csv, &["kode", "pelatihan", "nilai", "lulus"], 20_000)?;
    let staff = staff(cx, campaign).await?;
    let ids: HashMap<&str, Uuid> = staff
        .iter()
        .map(|s| (s.code.as_str(), s.worker_id))
        .collect();
    let mut errors = RowErrors::default();
    let (mut workers, mut titles, mut scores, mut passed) = (vec![], vec![], vec![], vec![]);
    for row in &rows {
        let score = row.get("nilai").replace(',', ".").parse::<f64>();
        let pass = match row.get("lulus").to_lowercase().as_str() {
            "ya" | "1" | "lulus" => Some(true),
            "tidak" | "0" | "tidak lulus" => Some(false),
            _ => None,
        };
        match (ids.get(row.get("kode")), score, pass) {
            (None, ..) => errors.push(
                row.number,
                format!(
                    "worker {} is not registered in this campaign",
                    row.get("kode")
                ),
            ),
            (_, Ok(score), Some(pass)) if score.is_finite() && !row.get("pelatihan").is_empty() => {
                workers.push(ids[row.get("kode")]);
                titles.push(row.get("pelatihan").to_owned());
                scores.push(score);
                passed.push(pass);
            }
            _ => errors.push(
                row.number,
                "enter pelatihan, a numeric nilai, and lulus as ya or tidak",
            ),
        }
    }
    errors.finish()?;
    for index in 0..workers.len() {
        sqlx::query!(
            "INSERT INTO workforce.training_result (campaign_id, worker_id, title, score, passed)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (campaign_id, worker_id, title) DO UPDATE SET score = $4, passed = $5",
            campaign,
            workers[index],
            titles[index],
            scores[index],
            passed[index]
        )
        .execute(&cx.db)
        .await?;
    }
    Ok(workers.len())
}

pub async fn teams(cx: &Cx, campaign: Uuid) -> Result<Vec<Team>> {
    Ok(sqlx::query_as!(
        Team,
        r#"SELECT t.id, t.name, t.supervisor_id, w.name AS supervisor, t.max_members,
                  (SELECT count(*) FROM workforce.team_member m WHERE m.team_id = t.id) AS "members!"
           FROM workforce.team t JOIN workforce.worker w ON w.id = t.supervisor_id
           WHERE t.campaign_id = $1 ORDER BY t.name"#,
        campaign
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn save_team(cx: &Cx, campaign: Uuid, id: Option<Uuid>, input: TeamInput) -> Result<()> {
    let name = line(&input.name, "Team name", 80)?;
    if !(1..=100).contains(&input.max_members) {
        return invalid("The member limit must be 1 to 100.");
    }
    if input.members.len() > input.max_members as usize {
        return invalid(format!(
            "This team has {} workers, above the limit of {}.",
            input.members.len(),
            input.max_members
        ));
    }
    let staff = staff(cx, campaign).await?;
    let is = |id: Uuid, role: StaffRole| {
        staff
            .iter()
            .any(|s| s.worker_id == id && s.role == role && s.status == EngagementStatus::Accepted)
    };
    if !is(input.supervisor_id, StaffRole::Supervisor) {
        return invalid("The team supervisor must be accepted as a supervisor.");
    }
    if !input.members.iter().all(|m| is(*m, StaffRole::FieldWorker)) {
        return invalid("Every team member must be accepted as a field worker.");
    }
    if let Some(id) = id
        && !teams(cx, campaign).await?.iter().any(|t| t.id == id)
    {
        return Err(Error::NotFound("The team"));
    }
    let id = id.unwrap_or_else(Uuid::now_v7);
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "INSERT INTO workforce.team (id, campaign_id, name, supervisor_id, max_members)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET name = $3, supervisor_id = $4, max_members = $5",
        id,
        campaign,
        name,
        input.supervisor_id,
        input.max_members
    )
    .execute(&mut *tx)
    .await
    .map_err(unique("The team name is already in use."))?;
    sqlx::query!("DELETE FROM workforce.team_member WHERE team_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "INSERT INTO workforce.team_member (campaign_id, worker_id, team_id)
         SELECT DISTINCT $1::uuid, m, $2::uuid FROM unnest($3::uuid[]) m",
        campaign,
        id,
        &input.members
    )
    .execute(&mut *tx)
    .await
    .map_err(unique("Some workers are already members of another team."))?;
    Ok(tx.commit().await?)
}

pub async fn delete_team(cx: &Cx, campaign: Uuid, id: Uuid) -> Result<()> {
    let done = sqlx::query!(
        "DELETE FROM workforce.team WHERE id = $1 AND campaign_id = $2",
        id,
        campaign
    )
    .execute(&cx.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound("The team"));
    }
    Ok(())
}

fn letter_token(cx: &Cx, campaign: Uuid, worker: Uuid, number: &str) -> String {
    let id = format!("{campaign}:{worker}:{number}");
    // Putting the ID first lets the verification page find the letter without an extra table.
    format!(
        "{}{}{}",
        campaign.simple(),
        worker.simple(),
        cx.vault.derive("surat-tugas", &id, 16)
    )
}

pub async fn letter(cx: &Cx, org: Uuid, campaign: Uuid, worker: Uuid) -> Result<Letter> {
    let info = agora_campaign::get(cx, org, campaign).await?;
    let staff = staff(cx, campaign).await?;
    let found = staff
        .into_iter()
        .find(|s| s.worker_id == worker)
        .ok_or(Error::NotFound("The worker"))?;
    if found.status != EngagementStatus::Accepted {
        return conflict("Assignment letters are only for accepted workers.");
    }
    let (Some(valid_until), false) = (found.letter_until, found.letter_no.is_empty()) else {
        return conflict("Enter the number and validity period of the assignment letter first.");
    };
    Ok(Letter {
        token: letter_token(cx, campaign, worker, &found.letter_no),
        letter_no: found.letter_no,
        worker_code: found.code,
        worker_name: found.name,
        role: found.role,
        campaign: info.summary.name,
        valid_until,
    })
}

/// Authenticity check by the public; `None` when the letter has expired or is forged.
pub async fn check_letter(cx: &Cx, token: &str) -> Result<Option<Letter>> {
    let ids = token
        .get(..32)
        .zip(token.get(32..64))
        .and_then(|(c, w)| Some((Uuid::parse_str(c).ok()?, Uuid::parse_str(w).ok()?)));
    let Some((campaign, worker)) = ids else {
        return Ok(None);
    };
    let org = sqlx::query_scalar!("SELECT org_id FROM workforce.worker WHERE id = $1", worker)
        .fetch_optional(&cx.db)
        .await?;
    let Some(org) = org else { return Ok(None) };
    let found = match letter(cx, org, campaign, worker).await {
        Ok(letter) => letter,
        Err(e @ (Error::Database(_) | Error::Internal(_))) => return Err(e),
        Err(_) => return Ok(None),
    };
    let current = found.valid_until >= time::OffsetDateTime::now_utc().date();
    Ok(Some(found).filter(|l| current && l.token.eq_ignore_ascii_case(token)))
}

pub fn qr_svg(text: &str) -> Result<String> {
    let code = qrcode::QrCode::new(text).map_err(internal)?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(180, 180)
        .build())
}
