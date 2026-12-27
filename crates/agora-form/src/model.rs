//! Canonical form of a questionnaire. JSON field names follow the design document.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::diag::{Level, Span};
use crate::expr::Expr;

/// Text per language, for example `{"id": "Umur"}`.
pub type Text = BTreeMap<String, String>;

pub const BUILTIN_STATUSES: [(&str, &str); 3] = [
    ("tidak_tahu", "Tidak tahu"),
    ("menolak", "Menolak menjawab"),
    ("tidak_berlaku", "Tidak berlaku"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Questionnaire {
    pub code: String,
    pub version: u32,
    pub language: String,
    pub title: Text,
    pub code_lists: Vec<CodeList>,
    /// Special statuses besides the built-in ones.
    pub status: Vec<Status>,
    pub roster: Vec<Roster>,
    pub variables: Vec<Variable>,
    pub blocks: Vec<Block>,
    pub rules: Vec<Rule>,
    pub scenarios: Vec<Scenario>,
    #[serde(skip)]
    pub span: Span,
    #[serde(skip)]
    pub version_span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeList {
    pub code: String,
    pub options: Vec<CodeOption>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CodeOption {
    pub code: i64,
    pub label: Text,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub code: String,
    pub label: Text,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roster {
    pub id: String,
    pub code: String,
    pub label: Text,
    /// The variable that names each row.
    pub row_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<Text>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    /// Stable across versions, even when the code is renamed.
    pub id: String,
    pub code: String,
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    #[serde(flatten)]
    pub data_type: DataType,
    /// Characters for text, digits for numbers (decimals included).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Digits after the comma, for decimals with a width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u32>,
    /// Smallest and largest number accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_statuses: Vec<String>,
    pub confidentiality: Option<Confidentiality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<Expr>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "data_type", rename_all = "snake_case")]
pub enum DataType {
    #[serde(rename = "teks")]
    Text,
    #[serde(rename = "bulat")]
    Integer,
    #[serde(rename = "desimal")]
    Decimal,
    #[serde(rename = "tanggal")]
    Date,
    #[serde(rename = "pilihan")]
    Choice {
        code_list: String,
    },
    #[serde(rename = "pilihan_ganda")]
    MultipleChoice {
        code_list: String,
    },
    #[serde(rename = "rujukan")]
    Reference {
        to_roster: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Expr>,
        #[serde(default)]
        exclude_self: bool,
    },
    #[serde(rename = "lokasi")]
    Location,
    #[serde(rename = "foto")]
    Photo,
    Audio,
    #[serde(rename = "tanda_tangan")]
    Signature,
    #[serde(rename = "berkas")]
    File,
}

impl DataType {
    /// The name as written in the questionnaire text.
    pub fn name(&self) -> &'static str {
        match self {
            DataType::Text => "teks",
            DataType::Integer => "bulat",
            DataType::Decimal => "desimal",
            DataType::Date => "tanggal",
            DataType::Choice { .. } => "pilihan",
            DataType::MultipleChoice { .. } => "pilihan ganda",
            DataType::Reference { .. } => "rujukan",
            DataType::Location => "lokasi",
            DataType::Photo => "foto",
            DataType::Audio => "audio",
            DataType::Signature => "tanda tangan",
            DataType::File => "berkas",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidentiality {
    #[serde(rename = "umum")]
    Public,
    #[serde(rename = "terbatas")]
    Restricted,
    #[serde(rename = "rahasia")]
    Confidential,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockMode {
    /// Adds and removes roster rows.
    #[serde(rename = "daftar_baris")]
    ListRows,
    /// Asks again for every existing row.
    #[serde(rename = "tiap_baris")]
    EachRow,
}

/// The order in which a roster block is filled in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillOrder {
    /// Every question for one row, then the next row.
    #[default]
    #[serde(rename = "serial")]
    Serial,
    /// One question for every row, then the next question.
    #[serde(rename = "paralel")]
    Parallel,
}

impl FillOrder {
    fn is_serial(&self) -> bool {
        *self == FillOrder::Serial
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub code: String,
    pub title: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_mode: Option<BlockMode>,
    #[serde(default, skip_serializing_if = "FillOrder::is_serial")]
    pub fill_order: FillOrder,
    pub questions: Vec<Question>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub variable: String,
    pub text: QuestionText,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_if: Option<Expr>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionText {
    pub interview: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_completion: Option<Text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleTiming {
    #[serde(rename = "mengisi")]
    Filling,
    #[serde(rename = "kirim")]
    Submit,
    Server,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    pub level: Level,
    pub when: RuleTiming,
    /// The condition that is flagged as a problem.
    pub condition: Expr,
    pub anchor: String,
    #[serde(default)]
    pub ask_reason: bool,
    pub message: Text,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    pub fills: Vec<Fill>,
    pub expect: Vec<Expectation>,
    #[serde(skip)]
    pub span: Span,
}

/// Roster row in a test scenario, for example `art[0]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub roster: String,
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fill {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    pub values: Vec<(String, ScenarioValue)>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenarioValue {
    Number(f64),
    Text(String),
    Multi(Vec<i64>),
    Status(String),
    Row(Row),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expectation {
    #[serde(flatten)]
    pub expected: Expected,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expected {
    Rule {
        code: String,
        triggered: bool,
    },
    Question {
        variable: String,
        visible: bool,
    },
    /// No value means not known yet.
    Value {
        variable: String,
        equals: Option<ScenarioValue>,
    },
}
