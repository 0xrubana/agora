//! M10 Synchronisation: work packages, resending, conflicts.
//!
//! Other modules may only call this crate's public interface, never its tables.
//!
//! The response history is append-only and every event has a unique ID. Because a document has only
//! one holder, delayed or repeated submissions simply need to be applied in order.

use std::collections::BTreeSet;

use agora_iam::{Actor, Cx, Error, common::Result};
use agora_listing::Unit;
use agora_response::{Author, AuthorKind, Document, DocumentAnswers, DocumentFilter};
use agora_sync_proto::Submission;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

/// One questionnaire version, sent once for all documents that use it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PackageForm {
    pub form_id: Uuid,
    pub version: i32,
    pub source: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PackageItem {
    pub document: Document,
    pub unit: Option<Unit>,
    #[schema(value_type = Object)]
    pub answers: agora_form::Answers,
    #[schema(value_type = Option<String>, format = Date)]
    pub deadline: Option<Date>,
}

/// Everything a worker needs to work without a network.
#[derive(Debug, Serialize, ToSchema)]
pub struct Package {
    pub forms: Vec<PackageForm>,
    pub items: Vec<PackageItem>,
    /// The next page, if there is more.
    pub next_page: Option<u32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Upload {
    pub response_id: Uuid,
    #[serde(flatten)]
    pub batch: Submission,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UploadResult {
    pub response_id: Uuid,
    /// Sequence number of the last event on the server; empty when rejected.
    pub seq: Option<i64>,
    /// Reason for the rejection. The device must keep its copy.
    pub error: Option<String>,
}

pub async fn pull(cx: &Cx, actor: Actor, page: u32) -> Result<Package> {
    let filter = DocumentFilter {
        holder: Some(actor.user_id),
        statuses: vec!["ditugaskan", "dikerjakan", "dikembalikan"],
        page,
        ..Default::default()
    };
    let everywhere = [String::new()];
    let found = agora_response::list(cx, actor.org_id, &everywhere, filter).await?;
    let ids: Vec<Uuid> = found.items.iter().map(|d| d.id).collect();
    let units: Vec<Uuid> = found.items.iter().filter_map(|d| d.unit_id).collect();
    let mut units = agora_listing::open_units(cx, &units).await?;
    let deadlines = agora_assignment::deadlines(cx, &ids).await?;
    let mut versions = BTreeSet::new();
    let mut items = vec![];
    for document in found.items {
        versions.insert((document.form_id, document.form_version));
        let DocumentAnswers { answers, .. } = agora_response::answers(cx, &document).await?;
        items.push(PackageItem {
            unit: document.unit_id.and_then(|u| units.remove(&u)),
            deadline: deadlines.get(&document.id).copied(),
            answers,
            document,
        });
    }
    let mut forms = vec![];
    for (form_id, version) in versions {
        let compiled = agora_questionnaire::compiled(&cx.db, form_id, version).await?;
        forms.push(PackageForm {
            form_id,
            version,
            source: compiled.source.clone(),
        });
    }
    let page = page.max(1);
    let more = i64::from(page) * found.page_size < found.total;
    Ok(Package {
        forms,
        items,
        next_page: more.then_some(page + 1),
    })
}

/// Each document is processed on its own, so a rejected one does not hold back the others.
pub async fn push(cx: &Cx, actor: Actor, uploads: Vec<Upload>) -> Result<Vec<UploadResult>> {
    if uploads.len() > 200 {
        return Err(Error::Invalid(
            "At most 200 documents per submission.".into(),
        ));
    }
    let author = Author {
        kind: AuthorKind::FieldWorker,
        id: actor.user_id,
    };
    let mut results = vec![];
    for upload in uploads {
        let one = async {
            let doc = agora_response::get(cx, upload.response_id).await?;
            if doc.org_id != actor.org_id || doc.holder != Some(actor.user_id) {
                return Err(Error::Conflict(
                    "This document was transferred to another worker.".into(),
                ));
            }
            let stage = agora_campaign::find_stage(cx, doc.stage_id).await?;
            stage.require_running()?;
            agora_response::push(cx, doc.id, author, &upload.batch.events).await
        };
        let (seq, error) = match one.await {
            Ok(done) => (Some(done.last_seq), None),
            Err(e @ (Error::Database(_) | Error::Internal(_))) => return Err(e),
            Err(e) => (None, Some(e.to_string())),
        };
        results.push(UploadResult {
            response_id: upload.response_id,
            seq,
            error,
        });
    }
    Ok(results)
}
