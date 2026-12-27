//! Letak dan pesan masalah pada teks kuesioner.

use serde::{Deserialize, Serialize};

/// Rentang byte di teks sumber. Tidak ikut dibandingkan, sehingga dua kuesioner yang isinya
/// sama tetap sama walau letaknya berbeda.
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
pub enum Tingkat {
    Galat,
    Peringatan,
    Info,
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub level: Tingkat,
    pub span: Span,
    pub message: String,
}

impl Diag {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Diag {
            level: Tingkat::Galat,
            span,
            message: message.into(),
        }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Diag {
            level: Tingkat::Peringatan,
            ..Diag::error(span, message)
        }
    }
}

/// Masalah dengan letak yang siap dipakai editor.
#[derive(Clone, Debug, Serialize)]
pub struct Masalah {
    pub tingkat: Tingkat,
    pub pesan: String,
    /// Mulai dari 1.
    pub baris: usize,
    /// Rentang dalam satuan UTF-16, seperti yang dipakai browser.
    pub dari: usize,
    pub sampai: usize,
}

pub fn locate(source: &str, mut diags: Vec<Diag>) -> Vec<Masalah> {
    diags.sort_by_key(|d| (d.span.start, d.span.end));
    // Berjalan sekali saja sepanjang teks.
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
            Masalah {
                tingkat: d.level,
                pesan: d.message,
                baris: line,
                dari: utf16,
                sampai: utf16 + length,
            }
        })
        .collect()
}
