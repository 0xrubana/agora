//! Alat bersama semua modul: konteks, galat, dan pembacaan CSV.

use std::collections::HashMap;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{User, vault::Vault};

/// Sambungan yang dibutuhkan setiap modul.
#[derive(Clone)]
pub struct Cx {
    pub db: PgPool,
    pub vault: Vault,
}

/// Pengguna yang bertindak, beserta organisasinya.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub user_id: Uuid,
    pub org_id: Uuid,
}

impl From<&User> for Actor {
    fn from(user: &User) -> Self {
        Actor {
            user_id: user.id,
            org_id: user.org_id,
        }
    }
}

/// Galat modul. Pesannya untuk ditampilkan ke pengguna, kecuali dua yang terakhir.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} tidak ditemukan.")]
    NotFound(&'static str),
    #[error("{0}")]
    Invalid(String),
    /// Permintaannya sah, tetapi tidak sesuai dengan keadaan data saat ini.
    #[error("{0}")]
    Conflict(String),
    #[error("Anda tidak memiliki akses ke data ini.")]
    Forbidden,
    #[error("Terlalu banyak percobaan. Coba lagi beberapa menit lagi.")]
    TooMany,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("kesalahan internal: {0}")]
    Internal(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}

pub fn conflict<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Conflict(message.into()))
}

pub fn internal(error: impl std::fmt::Display) -> Error {
    Error::Internal(error.to_string())
}

/// Pelanggaran keunikan menjadi pesan yang bisa dibaca.
pub fn unique(message: &'static str) -> impl Fn(sqlx::Error) -> Error {
    move |error| match error.as_database_error() {
        Some(e) if e.is_unique_violation() => Error::Conflict(message.to_owned()),
        _ => error.into(),
    }
}

/// Teks satu baris yang wajib diisi.
pub fn line(value: &str, what: &str, max: usize) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return invalid(format!("{what} wajib diisi."));
    }
    optional_line(value, what, max)
}

pub fn optional_line(value: &str, what: &str, max: usize) -> Result<String> {
    let value = value.trim();
    if value.chars().count() > max || value.contains(char::is_control) {
        return invalid(format!("{what} maksimal {max} karakter dalam satu baris."));
    }
    Ok(value.to_owned())
}

/// Teks panjang; baris baru diperbolehkan.
pub fn paragraph(value: &str, what: &str, max: usize) -> Result<String> {
    let value = value.trim();
    if value.chars().count() > max || value.contains('\0') {
        return invalid(format!("{what} maksimal {max} karakter."));
    }
    Ok(value.to_owned())
}

/// Satu baris CSV: nomor barisnya di berkas dan isi per nama kolom.
pub struct CsvRow {
    pub number: usize,
    cells: HashMap<String, String>,
}

impl CsvRow {
    /// Kosong bila kolomnya tidak ada.
    pub fn get(&self, column: &str) -> &str {
        self.cells.get(column).map_or("", String::as_str)
    }
}

/// Membaca CSV berpemisah koma atau titik koma (Excel berbahasa Indonesia).
pub fn read_csv(text: &str, required: &[&str], max_rows: usize) -> Result<Vec<CsvRow>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or_default();
    let delimiter = b";\t,"
        .iter()
        .copied()
        .max_by_key(|d| first.bytes().filter(|b| b == d).count())
        .unwrap_or(b',');
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let bad = |e: csv::Error| Error::Invalid(format!("CSV tidak bisa dibaca: {e}"));
    let headers: Vec<String> = reader
        .headers()
        .map_err(bad)?
        .iter()
        .map(|h| h.to_lowercase().replace(' ', "_"))
        .collect();
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|r| !headers.iter().any(|h| h == r))
        .collect();
    if !missing.is_empty() {
        return invalid(format!("Kolom ini belum ada: {}.", missing.join(", ")));
    }
    let mut rows = vec![];
    for record in reader.records() {
        let record = record.map_err(bad)?;
        if record.iter().all(str::is_empty) {
            continue;
        }
        if rows.len() == max_rows {
            return invalid(format!("Maksimal {max_rows} baris per unggahan."));
        }
        let number = record.position().map_or(0, |p| p.line() as usize);
        let cells = headers
            .iter()
            .cloned()
            .zip(record.iter().map(str::to_owned));
        rows.push(CsvRow {
            number,
            cells: cells.collect(),
        });
    }
    if rows.is_empty() {
        return invalid("Berkas belum berisi data.");
    }
    Ok(rows)
}

/// Mengumpulkan galat per baris, supaya semuanya bisa diperbaiki sekaligus.
#[derive(Default)]
pub struct RowErrors(Vec<String>);

impl RowErrors {
    pub fn push(&mut self, row: usize, message: impl std::fmt::Display) {
        self.0.push(format!("Baris {row}: {message}"));
    }

    pub fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let shown = 10;
        let mut text = self.0[..self.0.len().min(shown)].join("\n");
        if self.0.len() > shown {
            text += &format!("\ndan {} baris lain.", self.0.len() - shown);
        }
        invalid(format!("Tidak ada yang disimpan.\n{text}"))
    }
}

/// Enum yang disimpan sebagai teks di basis data dan JSON.
#[macro_export]
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:tt),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
        pub enum $name { $($(#[$vmeta])* #[serde(rename = $text)] $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some($name::$variant),)+ _ => None }
            }
        }

        /// Isi kolomnya dijaga oleh CHECK di basis data.
        impl From<String> for $name {
            fn from(text: String) -> Self {
                Self::parse(&text).unwrap_or_else(|| panic!("nilai tidak dikenal: {text}"))
            }
        }
    };
}
