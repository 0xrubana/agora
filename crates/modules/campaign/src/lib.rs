//! M03 Campaign: survey or census, stages, schedule, targets.
//!
//! Other modules may only call this crate's public interface, never its tables.

use agora_iam::common::{
    Result, RowErrors, conflict, internal, invalid, line, optional_line, paragraph, read_csv,
    unique,
};
use agora_iam::{Actor, Cx, Error, text_enum};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

text_enum!(CampaignKind { Survey = "survei", Census = "sensus" });
text_enum!(CampaignStatus {
    Preparation = "persiapan",
    Running = "berjalan",
    Closed = "ditutup",
});
text_enum!(StageKind {
    Listing = "listing",
    Sampling = "sampling",
    Enumeration = "pendataan",
});

/// Dashboard alert thresholds. The defaults follow the design document.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Thresholds {
    /// Behind schedule, in percent.
    pub behind_pct: f64,
    /// Time without submissions, in hours.
    pub silent_hours: f64,
    /// Distance from the interview location to the unit location, in metres.
    pub distance_m: f64,
    /// Non-response compared with the regency average.
    pub nonresponse_ratio: f64,
    /// Returned documents, as a percentage of those reviewed.
    pub returned_pct: f64,
    /// Time a document waits for review, in days.
    pub queue_days: f64,
    /// Duration percentile considered too fast.
    pub fast_percentile: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            behind_pct: 15.0,
            silent_hours: 48.0,
            distance_m: 100.0,
            nonresponse_ratio: 2.0,
            returned_pct: 20.0,
            queue_days: 3.0,
            fast_percentile: 5.0,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CampaignSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: CampaignKind,
    pub status: CampaignStatus,
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    #[schema(value_type = String, format = Date)]
    pub ends_on: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Stage {
    pub id: Uuid,
    pub kind: StageKind,
    pub name: String,
    pub form_id: Option<Uuid>,
    pub form_version: Option<i32>,
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    #[schema(value_type = String, format = Date)]
    pub ends_on: Date,
    pub completion_pct: i32,
    /// Sum of the targets of all regions.
    pub target: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Campaign {
    #[serde(flatten)]
    pub summary: CampaignSummary,
    pub notes: String,
    /// Region code prefixes of the work area; empty means all.
    pub regions: Vec<String>,
    pub thresholds: Thresholds,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewCampaign {
    pub code: String,
    pub name: String,
    pub kind: CampaignKind,
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    #[schema(value_type = String, format = Date)]
    pub ends_on: Date,
    /// Copies stages, targets, work area, and thresholds from this campaign.
    pub copy_from: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateCampaign {
    pub name: String,
    pub notes: String,
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    #[schema(value_type = String, format = Date)]
    pub ends_on: Date,
    pub regions: Vec<String>,
    pub thresholds: Thresholds,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StageInput {
    pub kind: StageKind,
    pub name: String,
    pub form_id: Option<Uuid>,
    pub form_version: Option<i32>,
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    #[schema(value_type = String, format = Date)]
    pub ends_on: Date,
    pub completion_pct: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Target {
    pub region_code: String,
    pub target: i32,
}

/// What other modules need to know about a stage.
#[derive(Clone, Debug)]
pub struct StageInfo {
    pub id: Uuid,
    pub org_id: Uuid,
    pub campaign_id: Uuid,
    pub campaign_code: String,
    pub campaign_name: String,
    pub status: CampaignStatus,
    pub kind: StageKind,
    pub name: String,
    pub form_id: Option<Uuid>,
    pub form_version: Option<i32>,
    pub starts_on: Date,
    pub ends_on: Date,
    pub regions: Vec<String>,
}

impl StageInfo {
    /// Data collection only runs while its campaign is running.
    pub fn require_running(&self) -> Result<()> {
        match self.status {
            CampaignStatus::Running => Ok(()),
            CampaignStatus::Preparation => conflict("This campaign has not started yet."),
            CampaignStatus::Closed => conflict("This campaign has been closed."),
        }
    }

    pub fn form(&self) -> Result<(Uuid, i32)> {
        match (self.form_id, self.form_version) {
            (Some(id), Some(version)) => Ok((id, version)),
            _ => conflict("This stage has no questionnaire yet."),
        }
    }
}

/// `only` limits the list to campaigns that may be viewed; `None` means all.
pub async fn list(cx: &Cx, org: Uuid, only: Option<&[Uuid]>) -> Result<Vec<CampaignSummary>> {
    Ok(sqlx::query_as!(
        CampaignSummary,
        "SELECT id, code, name, kind, status, starts_on, ends_on FROM campaign.campaign
         WHERE org_id = $1 AND ($2::uuid[] IS NULL OR id = ANY($2))
         ORDER BY status = 'ditutup', starts_on DESC, name",
        org,
        only as Option<&[Uuid]>
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn get(cx: &Cx, org: Uuid, id: Uuid) -> Result<Campaign> {
    let row = sqlx::query!(
        "SELECT id, code, name, kind, status, starts_on, ends_on, notes, regions, thresholds
         FROM campaign.campaign WHERE id = $1 AND org_id = $2",
        id,
        org
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The campaign"))?;
    let stages = sqlx::query_as!(
        Stage,
        r#"SELECT id, kind, name, form_id, form_version, starts_on, ends_on, completion_pct,
                  (SELECT coalesce(sum(target), 0) FROM campaign.stage_target t
                   WHERE t.stage_id = s.id) AS "target!"
           FROM campaign.stage s WHERE campaign_id = $1 ORDER BY position"#,
        id
    )
    .fetch_all(&cx.db)
    .await?;
    Ok(Campaign {
        summary: CampaignSummary {
            id: row.id,
            code: row.code,
            name: row.name,
            kind: row.kind.into(),
            status: row.status.into(),
            starts_on: row.starts_on,
            ends_on: row.ends_on,
        },
        notes: row.notes,
        regions: row.regions,
        thresholds: serde_json::from_value(row.thresholds).map_err(internal)?,
        stages,
    })
}

fn dates(starts: Date, ends: Date) -> Result<()> {
    if ends < starts {
        return invalid("The end date must be on or after the start date.");
    }
    Ok(())
}

pub async fn create(cx: &Cx, actor: Actor, new: NewCampaign) -> Result<Campaign> {
    let code = line(&new.code, "Code", 32)?;
    if !code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return invalid(
            "A campaign code may only contain letters, digits, dots, dashes, and underscores.",
        );
    }
    let name = line(&new.name, "Campaign name", 200)?;
    dates(new.starts_on, new.ends_on)?;
    let source = match new.copy_from {
        Some(id) => Some(get(cx, actor.org_id, id).await?),
        None => None,
    };
    let (regions, thresholds) = source.as_ref().map_or_else(
        || (vec![], Thresholds::default()),
        |s| (s.regions.clone(), s.thresholds.clone()),
    );
    let id = Uuid::now_v7();
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "INSERT INTO campaign.campaign
             (id, org_id, code, name, kind, starts_on, ends_on, regions, thresholds, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        id,
        actor.org_id,
        code,
        name,
        new.kind.as_str(),
        new.starts_on,
        new.ends_on,
        &regions,
        serde_json::to_value(thresholds).map_err(internal)?,
        actor.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(unique("The campaign code is already in use."))?;
    for (position, stage) in source.iter().flat_map(|s| &s.stages).enumerate() {
        let copy = Uuid::now_v7();
        // The new stages follow the new campaign's schedule; details are adjusted after copying.
        let input = StageInput {
            kind: stage.kind,
            name: stage.name.clone(),
            form_id: stage.form_id,
            form_version: stage.form_version,
            starts_on: new.starts_on,
            ends_on: new.ends_on,
            completion_pct: stage.completion_pct,
        };
        insert_stage(&mut tx, id, copy, position as i32, &input).await?;
        sqlx::query!(
            "INSERT INTO campaign.stage_target (stage_id, region_code, target)
             SELECT $1, region_code, target FROM campaign.stage_target WHERE stage_id = $2",
            copy,
            stage.id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    get(cx, actor.org_id, id).await
}

pub async fn update(cx: &Cx, org: Uuid, id: Uuid, change: UpdateCampaign) -> Result<Campaign> {
    let name = line(&change.name, "Campaign name", 200)?;
    let notes = paragraph(&change.notes, "Notes", 4000)?;
    dates(change.starts_on, change.ends_on)?;
    let mut regions: Vec<String> = vec![];
    for code in &change.regions {
        let code = optional_line(code, "Region code", 32)?;
        if !code.is_empty() && !regions.contains(&code) {
            regions.push(code);
        }
    }
    let unknown = agora_region::unknown_codes(cx, org, &regions).await?;
    if !unknown.is_empty() {
        return invalid(format!(
            "These region codes do not exist: {}.",
            unknown.join(", ")
        ));
    }
    let updated = sqlx::query!(
        "UPDATE campaign.campaign
         SET name = $3, notes = $4, starts_on = $5, ends_on = $6, regions = $7, thresholds = $8
         WHERE id = $1 AND org_id = $2",
        id,
        org,
        name,
        notes,
        change.starts_on,
        change.ends_on,
        &regions,
        serde_json::to_value(change.thresholds).map_err(internal)?
    )
    .execute(&cx.db)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(Error::NotFound("The campaign"));
    }
    get(cx, org, id).await
}

pub async fn set_status(cx: &Cx, org: Uuid, id: Uuid, status: CampaignStatus) -> Result<Campaign> {
    let campaign = get(cx, org, id).await?;
    if status == CampaignStatus::Running {
        if campaign.stages.is_empty() {
            return conflict("Add at least one stage before starting the campaign.");
        }
        let unready = campaign
            .stages
            .iter()
            .find(|s| s.kind == StageKind::Enumeration && s.form_id.is_none());
        if let Some(stage) = unready {
            return conflict(format!("Stage {} has no questionnaire yet.", stage.name));
        }
    } else if status == CampaignStatus::Preparation {
        return conflict("A campaign that has started cannot go back to preparation.");
    }
    sqlx::query!(
        "UPDATE campaign.campaign SET status = $3 WHERE id = $1 AND org_id = $2",
        id,
        org,
        status.as_str()
    )
    .execute(&cx.db)
    .await?;
    get(cx, org, id).await
}

async fn insert_stage(
    conn: &mut PgConnection,
    campaign: Uuid,
    id: Uuid,
    position: i32,
    stage: &StageInput,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO campaign.stage (id, campaign_id, position, kind, name, form_id, form_version,
                                     starts_on, ends_on, completion_pct)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        id,
        campaign,
        position,
        stage.kind.as_str(),
        stage.name,
        stage.form_id,
        stage.form_version,
        stage.starts_on,
        stage.ends_on,
        stage.completion_pct
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn check_stage(cx: &Cx, org: Uuid, mut stage: StageInput) -> Result<StageInput> {
    stage.name = line(&stage.name, "Stage name", 120)?;
    dates(stage.starts_on, stage.ends_on)?;
    if !(1..=100).contains(&stage.completion_pct) {
        return invalid("The completion requirement must be 1 to 100 percent.");
    }
    match (stage.kind, stage.form_id, stage.form_version) {
        (StageKind::Enumeration, Some(form), Some(version)) => {
            let found = agora_questionnaire::get_version(&cx.db, org, form, version).await?;
            if found.published_at.is_none() {
                return invalid("Choose a published questionnaire version.");
            }
        }
        (StageKind::Enumeration, ..) => {
            (stage.form_id, stage.form_version) = (None, None);
        }
        _ => (stage.form_id, stage.form_version) = (None, None),
    }
    Ok(stage)
}

pub async fn add_stage(cx: &Cx, org: Uuid, campaign: Uuid, stage: StageInput) -> Result<Campaign> {
    get(cx, org, campaign).await?;
    let stage = check_stage(cx, org, stage).await?;
    let mut tx = cx.db.begin().await?;
    let position = sqlx::query_scalar!(
        r#"SELECT coalesce(max(position) + 1, 0) AS "p!" FROM campaign.stage WHERE campaign_id = $1"#,
        campaign
    )
    .fetch_one(&mut *tx)
    .await?;
    insert_stage(&mut tx, campaign, Uuid::now_v7(), position, &stage).await?;
    tx.commit().await?;
    get(cx, org, campaign).await
}

/// The stage type cannot be changed; responses already received keep their questionnaire version.
pub async fn update_stage(cx: &Cx, org: Uuid, id: Uuid, stage: StageInput) -> Result<Campaign> {
    let info = stage_info(cx, org, id).await?;
    if info.kind != stage.kind {
        return invalid("The stage type cannot be changed.");
    }
    let stage = check_stage(cx, org, stage).await?;
    if info.status != CampaignStatus::Preparation && info.form_id != stage.form_id {
        return conflict(
            "The questionnaire cannot be replaced once the campaign has started, except for its version.",
        );
    }
    sqlx::query!(
        "UPDATE campaign.stage SET name = $2, form_id = $3, form_version = $4, starts_on = $5,
                                   ends_on = $6, completion_pct = $7 WHERE id = $1",
        id,
        stage.name,
        stage.form_id,
        stage.form_version,
        stage.starts_on,
        stage.ends_on,
        stage.completion_pct
    )
    .execute(&cx.db)
    .await?;
    get(cx, org, info.campaign_id).await
}

pub async fn delete_stage(cx: &Cx, org: Uuid, id: Uuid) -> Result<Campaign> {
    let info = stage_info(cx, org, id).await?;
    if info.status != CampaignStatus::Preparation {
        return conflict("A stage can only be deleted while the campaign is in preparation.");
    }
    sqlx::query!("DELETE FROM campaign.stage WHERE id = $1", id)
        .execute(&cx.db)
        .await?;
    get(cx, org, info.campaign_id).await
}

pub async fn stage_info(cx: &Cx, org: Uuid, id: Uuid) -> Result<StageInfo> {
    let info = find_stage(cx, id).await?;
    if info.org_id != org {
        return Err(Error::NotFound("The stage"));
    }
    Ok(info)
}

/// No organisation check; only for callers already known to be entitled, such as respondent
/// sessions and the worker.
pub async fn find_stage(cx: &Cx, id: Uuid) -> Result<StageInfo> {
    sqlx::query_as!(
        StageInfo,
        "SELECT s.id, c.org_id, s.campaign_id, c.code AS campaign_code, c.name AS campaign_name,
                c.status, s.kind, s.name, s.form_id, s.form_version, s.starts_on, s.ends_on, c.regions
         FROM campaign.stage s JOIN campaign.campaign c ON c.id = s.campaign_id WHERE s.id = $1",
        id
    )
    .fetch_optional(&cx.db)
    .await?
    .ok_or(Error::NotFound("The stage"))
}

/// Every stage of the running campaigns, for the worker.
pub async fn running_stages(cx: &Cx) -> Result<Vec<StageInfo>> {
    Ok(sqlx::query_as!(
        StageInfo,
        "SELECT s.id, c.org_id, s.campaign_id, c.code AS campaign_code, c.name AS campaign_name,
                c.status, s.kind, s.name, s.form_id, s.form_version, s.starts_on, s.ends_on, c.regions
         FROM campaign.stage s JOIN campaign.campaign c ON c.id = s.campaign_id
         WHERE c.status = 'berjalan' ORDER BY s.campaign_id, s.position"
    )
    .fetch_all(&cx.db)
    .await?)
}

pub async fn targets(cx: &Cx, org: Uuid, stage: Uuid) -> Result<Vec<Target>> {
    stage_info(cx, org, stage).await?;
    Ok(sqlx::query_as!(
        Target,
        "SELECT region_code, target FROM campaign.stage_target WHERE stage_id = $1 ORDER BY region_code",
        stage
    )
    .fetch_all(&cx.db)
    .await?)
}

/// CSV with columns kode and target. Replaces every target of this stage.
pub async fn set_targets(cx: &Cx, org: Uuid, stage: Uuid, csv: &str) -> Result<Vec<Target>> {
    stage_info(cx, org, stage).await?;
    let rows = read_csv(csv, &["kode", "target"], 100_000)?;
    let mut errors = RowErrors::default();
    let (mut codes, mut values) = (vec![], vec![]);
    for row in &rows {
        match row.get("target").parse::<i32>() {
            Ok(n) if n >= 0 && !row.get("kode").is_empty() => {
                if codes.iter().any(|c: &String| c == row.get("kode")) {
                    errors.push(row.number, "the code appears twice");
                }
                codes.push(row.get("kode").to_owned());
                values.push(n);
            }
            _ => errors.push(
                row.number,
                "kode is required and target must be a whole number",
            ),
        }
    }
    // Nested targets would be counted twice.
    for (index, code) in codes.iter().enumerate() {
        if codes
            .iter()
            .any(|c| c != code && code.starts_with(c.as_str()))
        {
            errors.push(
                rows[index].number,
                format!("{code} is already covered by the target of a region above it"),
            );
        }
    }
    errors.finish()?;
    let unknown = agora_region::unknown_codes(cx, org, &codes).await?;
    if !unknown.is_empty() {
        let shown = unknown
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        return invalid(format!("These region codes do not exist: {shown}."));
    }
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "DELETE FROM campaign.stage_target WHERE stage_id = $1",
        stage
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO campaign.stage_target (stage_id, region_code, target)
         SELECT $1, c, t FROM unnest($2::text[], $3::int[]) AS x (c, t)",
        stage,
        &codes,
        &values
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    targets(cx, org, stage).await
}
