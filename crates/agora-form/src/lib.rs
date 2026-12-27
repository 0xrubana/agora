//! The AGORA questionnaire engine (M04), free of I/O, for native and WASM.
//!
//! The flow: text → [`Questionnaire`] (canonical form, same as the JSON) → [`Form`] (checked) →
//! [`View`] for one [`Answers`]. The engine never touches the network, clock, or files, so the
//! result is the same on the server, in browsers, and on phones.

mod check;
mod compare;
mod date;
mod diag;
mod eval;
mod expr;
mod lexer;
mod limits;
mod model;
mod parser;
mod printer;
mod scenario;
mod server;
mod view;

pub use check::Form;
pub use diag::{Level, Problem};
pub use eval::{Answer, AnswerRow, Answers};
pub use model::*;
pub use scenario::ScenarioResult;
pub use server::{AnswerPlace, CellValue, cells, code_list, duplicate_variables, server_messages};
pub use view::{Message, Mode, Position, View, view};

/// The example from the design document.
pub const EXAMPLE: &str = include_str!("../samples/pendataan_keluarga.txt");

/// Result of checking one questionnaire text.
#[derive(Debug)]
pub struct Checked {
    pub problems: Vec<Problem>,
    pub scenarios: Vec<ScenarioResult>,
    /// Present as long as the syntax is valid, even if the content still has problems.
    pub header: Option<Header>,
    /// Only present when there are no errors.
    pub form: Option<Form>,
}

#[derive(Clone, Debug)]
pub struct Header {
    pub code: String,
    pub title: String,
    pub version: u32,
}

impl Checked {
    /// No errors, and every scenario passes.
    pub fn publishable(&self) -> bool {
        self.form
            .as_ref()
            .is_some_and(|f| f.model.blocks.iter().any(|b| !b.questions.is_empty()))
            && self.problems.iter().all(|m| m.level != Level::Error)
            && self.scenarios.iter().all(|u| u.passed)
    }
}

/// Checks the text. `previous` is the last published version, if any.
pub fn check(source: &str, previous: Option<&str>) -> Checked {
    let model = match parser::parse(source) {
        Ok(model) => model,
        Err(diag) => {
            return Checked {
                problems: diag::locate(source, vec![diag]),
                scenarios: vec![],
                header: None,
                form: None,
            };
        }
    };
    let title = model
        .title
        .get(&model.language)
        .filter(|t| !t.trim().is_empty());
    let header = Header {
        code: model.code.clone(),
        title: title.unwrap_or(&model.code).clone(),
        version: model.version,
    };
    let mut changes = vec![];
    if let Some(old) = previous.and_then(|s| parser::parse(s).ok()) {
        changes = compare::compare(&old, &model);
    }
    let (form, mut diags) = check::check(model);
    diags.extend(changes);
    Checked {
        problems: diag::locate(source, diags),
        scenarios: form.as_ref().map(scenario::run).unwrap_or_default(),
        header: Some(header),
        form,
    }
}

/// Canonical form of syntactically valid text, even if its content still has problems.
pub fn parse(source: &str) -> Option<Questionnaire> {
    parser::parse(source).ok()
}

/// Text form of the canonical form. Comments in the original text are lost.
pub fn print(model: &Questionnaire) -> String {
    printer::print(model)
}

/// The same text with a new version number; comments and layout are kept.
pub fn with_version(source: &str, version: u32) -> Option<String> {
    let span = parser::parse(source).ok()?.version_span;
    let mut text = source.to_owned();
    text.replace_range(span.start..span.end, &version.to_string());
    Some(text)
}

/// Whether the text may be used as a questionnaire or variable code.
pub fn is_valid_code(code: &str) -> bool {
    let mut chars = code.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && code.len() <= 64
        && !parser::RESERVED.contains(&code)
}

/// The family enumeration example with its own code and title.
pub fn example(code: &str, title: &str) -> String {
    EXAMPLE.replacen("pendataan_keluarga", code, 1).replacen(
        "\"Pendataan keluarga\"",
        &expr::quote(title),
        1,
    )
}

/// A questionnaire without blocks.
pub fn empty_form(code: &str, title: &str) -> String {
    let title = expr::quote(title);
    format!("kuesioner {code} versi 1 {{\n  bahasa id\n  judul {title}\n}}\n")
}

/// A starter questionnaire that can already be checked and previewed.
pub fn starter(code: &str, title: &str) -> String {
    let title = expr::quote(title);
    format!(
        r#"kuesioner {code} versi 1 {{
  bahasa id
  judul {title}

  # Apa yang disimpan
  variabel {{
    kode ya_tidak {{ 1 "Ya" 2 "Tidak" }}

    nama     teks               "Nama responden"  rahasia
    umur     bulat satuan "tahun"  "Umur"  umum  boleh tidak_tahu
    bekerja  pilihan ya_tidak   "Bekerja seminggu terakhir"  umum
  }}

  # Apa yang ditanyakan, dan kapan
  blok utama "I. Keterangan responden" {{
    nama     "Siapa nama Anda?"  wajib
    umur     "Berapa umur {{nama}}?"  wajib
    bekerja  "Apakah {{nama}} bekerja seminggu terakhir?"  wajib  jika umur >= 15
  }}

  # Apa yang harus diperiksa. Tulis kondisi yang salah.
  rule {{
    R01 galat umur < 0 atau umur > 120
        pada umur  saat mengisi
        "Umur harus 0 sampai 120"
  }}

  uji "umur 121 ditolak" {{
    isi {{ umur 121 }}
    harap R01
  }}
}}
"#
    )
}
