//! Position and message of problems in the questionnaire text.

use serde::{Deserialize, Serialize};

/// Byte range in the source text. Ignored in comparisons, so two questionnaires with the same
/// content stay equal even when their positions differ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    pub fn to(self, other: Span) -> Self {
        Span::new(self.start, other.end)
    }
}

impl PartialEq for Span {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    #[serde(rename = "galat")]
    Error,
    #[serde(rename = "peringatan")]
    Warning,
    Info,
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub level: Level,
    pub span: Span,
    pub message: String,
}

impl Diag {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Diag {
            level: Level::Error,
            span,
            message: message.into(),
        }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Diag {
            level: Level::Warning,
            ..Diag::error(span, message)
        }
    }
}

/// A problem with positions ready for the editor.
#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub level: Level,
    pub message: String,
    /// Starts at 1.
    pub line: usize,
    /// Range in UTF-16 units, as used by browsers.
    pub from: usize,
    pub to: usize,
}

pub fn locate(source: &str, mut diags: Vec<Diag>) -> Vec<Problem> {
    diags.sort_by_key(|d| (d.span.start, d.span.end));
    // Walks the text only once.
    let (mut byte, mut utf16, mut line) = (0, 0, 1);
    diags
        .into_iter()
        .map(|d| {
            for c in source[byte..d.span.start].chars() {
                utf16 += c.len_utf16();
                line += usize::from(c == '\n');
            }
            byte = d.span.start;
            let length: usize = source[d.span.start..d.span.end]
                .chars()
                .map(char::len_utf16)
                .sum();
            Problem {
                level: d.level,
                message: d.message,
                line,
                from: utf16,
                to: utf16 + length,
            }
        })
        .collect()
}
