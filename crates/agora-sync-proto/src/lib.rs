//! Message types shared by the server and data entry clients (web now, Android devices later).
//!
//! Responses are sent as events with unique IDs, so repeating the same submission is safe.

use agora_form::{Answer, AnswerRow, Answers};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// One change to a response. All references use stable IDs, not codes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    #[serde(rename = "jawab")]
    Answer {
        roster: Option<String>,
        row: Option<String>,
        variable: String,
        /// Empty means the answer is removed.
        #[schema(value_type = Option<Object>)]
        answer: Option<Answer>,
    },
    #[serde(rename = "tambah_baris")]
    AddRow { roster: String, row: String },
    #[serde(rename = "hapus_baris")]
    RemoveRow { roster: String, row: String },
    #[serde(rename = "alasan")]
    Reason { key: String, text: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AnswerEvent {
    pub id: Uuid,
    /// Clock of the device used to fill in the form.
    #[serde(with = "time::serde::rfc3339")]
    pub when: OffsetDateTime,
    pub change: Change,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Submission {
    pub events: Vec<AnswerEvent>,
}

/// Server reply. The sender may delete its copy after receiving this.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Accepted {
    /// Number of events that had not been received before.
    pub accepted: usize,
    /// Sequence number of the last event in this document.
    pub last_seq: i64,
}

/// Applies one change. Changes to a row that was already removed are ignored.
pub fn apply(answers: &mut Answers, change: &Change) {
    match change {
        Change::Answer {
            roster,
            row,
            variable,
            answer,
        } => {
            let values = match (roster, row) {
                (Some(roster), Some(key)) => {
                    let rows = answers.rows.get_mut(roster).into_iter().flatten();
                    let Some(row) = rows.into_iter().find(|r| r.key == *key) else {
                        return;
                    };
                    &mut row.values
                }
                _ => &mut answers.values,
            };
            match answer {
                Some(answer) => {
                    values.insert(variable.clone(), answer.clone());
                }
                None => {
                    values.remove(variable);
                }
            }
        }
        Change::AddRow { roster, row } => {
            let rows = answers.rows.entry(roster.clone()).or_default();
            if rows.iter().all(|r| r.key != *row) {
                rows.push(AnswerRow {
                    key: row.clone(),
                    ..Default::default()
                });
            }
        }
        Change::RemoveRow { roster, row } => {
            if let Some(rows) = answers.rows.get_mut(roster) {
                rows.retain(|r| r.key != *row);
            }
        }
        Change::Reason { key, text } => {
            answers.reasons.insert(key.clone(), text.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_rows_do_not_come_back() {
        let mut answers = Answers::default();
        let row = |remove: bool| {
            let (roster, row) = ("r_art".to_owned(), "a".to_owned());
            if remove {
                Change::RemoveRow { roster, row }
            } else {
                Change::AddRow { roster, row }
            }
        };
        let answer = Change::Answer {
            roster: Some("r_art".into()),
            row: Some("a".into()),
            variable: "v_umur".into(),
            answer: Some(Answer::Status("tidak_tahu".into())),
        };
        apply(&mut answers, &row(false));
        apply(&mut answers, &row(false));
        apply(&mut answers, &answer);
        assert_eq!(answers.rows["r_art"].len(), 1);
        assert_eq!(answers.rows["r_art"][0].values.len(), 1);
        apply(&mut answers, &row(true));
        apply(&mut answers, &answer);
        assert!(answers.rows["r_art"].is_empty());
    }
}
