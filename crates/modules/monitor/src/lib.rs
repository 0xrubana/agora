//! M14 Monitoring: progress summaries, worker performance, alerts.
//!
//! Other modules may only call this crate's public interface, never its tables.

use std::collections::BTreeMap;

use agora_campaign::{StageInfo, StageKind, Thresholds};
use agora_iam::common::{Result, internal};
use agora_iam::{Cx, covers};
use agora_listing::UnitRef;
use agora_response::Aggregate;
use serde::Serialize;
use time::{Date, Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

/// Summaries older than this are recalculated when the dashboard is opened.
const FRESH: Duration = Duration::seconds(60);

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
pub struct Counts {
    pub target: i64,
    pub total: i64,
    pub in_progress: i64,
    pub waiting: i64,
    pub returned: i64,
    pub approved: i64,
    pub nonresponse: i64,
    /// Submitted, including those under review and already reviewed.
    pub sent: i64,
}

impl Counts {
    fn add(&mut self, a: &Aggregate) {
        self.total += a.total;
        self.in_progress += a.in_progress;
        self.waiting += a.waiting;
        self.returned += a.returned;
        self.approved += a.approved;
        self.nonresponse += a.nonresponse;
        self.sent += a.waiting + a.returned + a.approved;
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RegionProgress {
    pub code: String,
    pub name: String,
    pub counts: Counts,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WorkerProgress {
    pub user_id: Uuid,
    pub name: String,
    pub counts: Counts,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_event: Option<OffsetDateTime>,
    /// Average active time per submitted document, in minutes.
    pub minutes: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    #[serde(rename = "tertinggal")]
    BehindSchedule,
    #[serde(rename = "belum_sinkron")]
    NotSynced,
    #[serde(rename = "tanpa_respons")]
    NonResponse,
    #[serde(rename = "banyak_dikembalikan")]
    ManyReturned,
    #[serde(rename = "antrean_lama")]
    LongQueue,
    #[serde(rename = "pola_isian")]
    AnswerPattern,
}

/// Every alert comes with its next step.
#[derive(Debug, Serialize, ToSchema)]
pub struct Alert {
    pub kind: AlertKind,
    pub text: String,
    pub next_step: String,
    pub region_code: Option<String>,
    pub user_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Dashboard {
    #[serde(with = "time::serde::rfc3339")]
    pub computed_at: OffsetDateTime,
    pub counts: Counts,
    /// Percentage that should have been reached according to the schedule.
    pub expected_pct: f64,
    pub regions: Vec<RegionProgress>,
    pub workers: Vec<WorkerProgress>,
    pub alerts: Vec<Alert>,
}

/// Recalculates the summary of one stage.
pub async fn refresh(cx: &Cx, stage: Uuid) -> Result<()> {
    let now = OffsetDateTime::now_utc();
    let rows = agora_response::aggregate(cx, stage).await?;
    sqlx::query!(
        "INSERT INTO monitor.stage_summary (stage_id, computed_at, rows) VALUES ($1, $2, $3)
         ON CONFLICT (stage_id) DO UPDATE SET computed_at = excluded.computed_at, rows = excluded.rows
         WHERE monitor.stage_summary.computed_at < excluded.computed_at",
        stage,
        now,
        serde_json::to_value(rows).map_err(internal)?
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

pub async fn computed_at(cx: &Cx, stage: Uuid) -> Result<Option<OffsetDateTime>> {
    Ok(sqlx::query_scalar!(
        "SELECT computed_at FROM monitor.stage_summary WHERE stage_id = $1",
        stage
    )
    .fetch_optional(&cx.db)
    .await?)
}

async fn summary(cx: &Cx, stage: Uuid) -> Result<(OffsetDateTime, Vec<Aggregate>)> {
    let now = OffsetDateTime::now_utc();
    if computed_at(cx, stage)
        .await?
        .is_none_or(|at| now - at > FRESH)
    {
        refresh(cx, stage).await?;
    }
    let row = sqlx::query!(
        "SELECT computed_at, rows FROM monitor.stage_summary WHERE stage_id = $1",
        stage
    )
    .fetch_one(&cx.db)
    .await?;
    Ok((
        row.computed_at,
        serde_json::from_value(row.rows).map_err(internal)?,
    ))
}

/// Share of the schedule that has passed, 0 to 100.
fn schedule_pct(starts: Date, ends: Date, today: Date) -> f64 {
    let whole = (ends - starts).whole_days() + 1;
    let passed = (today - starts).whole_days().clamp(0, whole);
    passed as f64 / whole as f64 * 100.0
}

fn pct(part: i64, whole: i64) -> f64 {
    part as f64 / whole.max(1) as f64 * 100.0
}

/// `units` are the stage's targets, used as the target when region targets are not set.
pub async fn dashboard(
    cx: &Cx,
    stage: &StageInfo,
    thresholds: &Thresholds,
    reach: &[String],
    region: &str,
    units: &[UnitRef],
) -> Result<Dashboard> {
    let (computed_at, mut rows) = summary(cx, stage.id).await?;
    let visible = |code: &str| code.starts_with(region) && covers(reach, code);
    rows.retain(|r| visible(&r.region_code));

    // Target per smallest known region.
    let given = agora_campaign::targets(cx, stage.org_id, stage.id).await?;
    let targets: Vec<(String, i64)> = if given.is_empty() {
        units
            .iter()
            .filter(|u| visible(&u.region_code))
            .map(|u| (u.region_code.clone(), 1))
            .collect()
    } else {
        let overlaps = |code: &str| {
            visible(code) || (region.starts_with(code) || reach.iter().any(|r| r.starts_with(code)))
        };
        given
            .into_iter()
            .filter(|t| overlaps(&t.region_code))
            .map(|t| (t.region_code, i64::from(t.target)))
            .collect()
    };
    let tally = |prefix: &str| {
        let mut counts = Counts {
            target: targets
                .iter()
                .filter(|(c, _)| c.starts_with(prefix))
                .map(|(_, n)| n)
                .sum(),
            ..Default::default()
        };
        rows.iter()
            .filter(|r| r.region_code.starts_with(prefix))
            .for_each(|r| counts.add(r));
        counts
    };
    let mut counts = Counts {
        target: targets.iter().map(|(_, n)| n).sum(),
        ..Default::default()
    };
    rows.iter().for_each(|r| counts.add(r));

    let children = agora_region::list(cx, stage.org_id, region, "")
        .await?
        .items;
    let regions: Vec<RegionProgress> = children
        .into_iter()
        .filter(|c| {
            reach
                .iter()
                .any(|r| c.code.starts_with(r.as_str()) || r.starts_with(&c.code))
        })
        .map(|c| RegionProgress {
            counts: tally(&c.code),
            code: c.code,
            name: c.name,
        })
        .filter(|c| c.counts.target + c.counts.total > 0)
        .collect();

    let mut by_worker: BTreeMap<Uuid, Vec<&Aggregate>> = BTreeMap::new();
    for row in &rows {
        if let Some(holder) = row.holder {
            by_worker.entry(holder).or_default().push(row);
        }
    }
    let ids: Vec<Uuid> = by_worker.keys().copied().collect();
    let names = agora_iam::user_names(&cx.db, stage.org_id, &ids).await?;
    let now = OffsetDateTime::now_utc();
    // Day boundaries follow Western Indonesia Time.
    let today = now.to_offset(time::macros::offset!(+7)).date();
    let expected_pct = schedule_pct(stage.starts_on, stage.ends_on, today);
    let mut alerts = vec![];
    let mut workers = vec![];
    for (user_id, own) in &by_worker {
        let name = names.get(user_id).cloned().unwrap_or_default();
        let mut counts = Counts::default();
        own.iter().for_each(|r| counts.add(r));
        counts.target = counts.total;
        let last_event = own.iter().filter_map(|r| r.last_event).max();
        let sent: i64 = own.iter().map(|r| r.sent).sum();
        let seconds: i64 = own.iter().map(|r| r.active_seconds).sum();
        let mut alert = |kind, text: String, next: &str| {
            alerts.push(Alert {
                kind,
                text,
                next_step: next.to_owned(),
                region_code: None,
                user_id: Some(*user_id),
            });
        };
        let open = counts.total - counts.sent - counts.nonresponse;
        let hours = last_event.map(|at| (now - at).as_seconds_f64() / 3600.0);
        if let Some(hours) = hours.filter(|h| open > 0 && *h > thresholds.silent_hours) {
            alert(
                AlertKind::NotSynced,
                format!(
                    "{name} belum mengirim apa pun selama {:.0} jam, dan masih punya {open} tugas.",
                    hours
                ),
                "Hubungi petugas, atau alihkan tugasnya.",
            );
        }
        let reviewed: i64 = own.iter().map(|r| r.ever_reviewed).sum();
        let returned: i64 = own.iter().map(|r| r.ever_returned).sum();
        if reviewed >= 5 && pct(returned, reviewed) > thresholds.returned_pct {
            alert(
                AlertKind::ManyReturned,
                format!(
                    "{name}: {returned} dari {reviewed} dokumen yang diperiksa pernah dikembalikan."
                ),
                "Bahas kesalahan yang berulang bersama petugas.",
            );
        }
        workers.push(WorkerProgress {
            user_id: *user_id,
            name,
            counts,
            last_event,
            minutes: (sent > 0).then_some(seconds as f64 / 60.0 / sent.max(1) as f64),
        });
    }

    for pattern in agora_quality::patterns(cx, stage.id).await? {
        if let Some(name) = names.get(&pattern.user_id).filter(|_| pattern.unusual) {
            alerts.push(Alert {
                kind: AlertKind::AnswerPattern,
                text: format!("Pola isian {name} menyimpang jauh dari rekannya."),
                next_step: "Periksa beberapa dokumennya, atau adakan wawancara ulang.".into(),
                region_code: None,
                user_id: Some(pattern.user_id),
            });
        }
    }
    if stage.kind == StageKind::Enumeration {
        let places = regions
            .iter()
            .map(|r| (Some(&r.code), r.name.as_str(), &r.counts));
        let overall = [(None, "Tahap ini", &counts)];
        let all: Vec<_> = if regions.is_empty() {
            overall.into_iter().collect()
        } else {
            places.collect()
        };
        for (code, name, c) in all {
            let gap = expected_pct - pct(c.sent + c.nonresponse, c.target);
            if c.target > 0 && gap > thresholds.behind_pct {
                alerts.push(Alert {
                    kind: AlertKind::BehindSchedule,
                    text: format!("{name} tertinggal {gap:.0} poin persen dari jadwal."),
                    next_step: "Buka wilayahnya untuk melihat petugas yang tersendat.".into(),
                    region_code: code.cloned(),
                    user_id: None,
                });
            }
        }
        nonresponse_alerts(&rows, thresholds, &mut alerts);
    }
    let oldest = rows.iter().filter_map(|r| r.oldest_waiting).min();
    let days = oldest.map(|at| (now - at).as_seconds_f64() / 86_400.0);
    if let Some(days) = days.filter(|d| *d > thresholds.queue_days) {
        alerts.push(Alert {
            kind: AlertKind::LongQueue,
            text: format!(
                "{} dokumen menunggu diperiksa, yang terlama sejak {days:.0} hari lalu.",
                counts.waiting
            ),
            next_step: "Periksa dokumen yang paling lama menunggu.".into(),
            region_code: None,
            user_id: None,
        });
    }
    Ok(Dashboard {
        computed_at,
        counts,
        expected_pct,
        regions,
        workers,
        alerts,
    })
}

/// Blocks are compared with their regency average, the regency being the first four digits of the
/// region code.
fn nonresponse_alerts(rows: &[Aggregate], thresholds: &Thresholds, alerts: &mut Vec<Alert>) {
    let mut blocks: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    let mut districts: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for r in rows {
        let district = r.region_code.get(..4).unwrap_or(&r.region_code);
        for entry in [
            blocks.entry(&r.region_code).or_default(),
            districts.entry(district).or_default(),
        ] {
            entry.0 += r.nonresponse;
            entry.1 += r.nonresponse + r.sent;
        }
    }
    for (code, (missing, visited)) in blocks {
        let (all, total) = districts[code.get(..4).unwrap_or(code)];
        let ratio = pct(missing, visited) / pct(all, total).max(f64::MIN_POSITIVE);
        if missing >= 3 && ratio > thresholds.nonresponse_ratio {
            alerts.push(Alert {
                kind: AlertKind::NonResponse,
                text: format!("Wilayah {code}: {missing} dari {visited} kasus tanpa respons."),
                next_step: "Tinjau kode kunjungan, lalu jadwalkan kunjungan ulang.".into(),
                region_code: Some(code.to_owned()),
                user_id: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn schedule() {
        let (start, end) = (date!(2027 - 01 - 01), date!(2027 - 01 - 10));
        assert_eq!(schedule_pct(start, end, date!(2026 - 12 - 01)), 0.0);
        assert_eq!(schedule_pct(start, end, date!(2027 - 01 - 06)), 50.0);
        assert_eq!(schedule_pct(start, end, date!(2027 - 03 - 01)), 100.0);
    }
}
