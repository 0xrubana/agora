//! Tabel netral yang ditulis ke semua format.

use agora_iam::common::{Result, internal};

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Missing,
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub label: String,
    pub numeric: bool,
    /// Label per kode, untuk variabel pilihan.
    pub codes: Vec<(i64, String)>,
}

impl Column {
    pub fn text(name: &str, label: &str) -> Self {
        Column {
            name: name.to_owned(),
            label: label.to_owned(),
            numeric: false,
            codes: vec![],
        }
    }

    pub fn number(name: &str, label: &str) -> Self {
        Column {
            numeric: true,
            ..Column::text(name, label)
        }
    }
}

pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
}

/// Memotong teks UTF-8 tanpa membelah karakter.
pub fn clip(text: &str, bytes: usize) -> &str {
    let mut end = text.len().min(bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Nama yang unik (tanpa membedakan huruf besar) dan tidak lebih panjang dari `max`.
pub fn short_names(table: &Table, max: usize) -> Vec<String> {
    let mut used = std::collections::HashSet::new();
    table
        .columns
        .iter()
        .map(|column| {
            let mut name = clip(&column.name, max).to_owned();
            let mut number = 1;
            while !used.insert(name.to_lowercase()) {
                number += 1;
                let suffix = format!("_{number}");
                name = format!("{}{suffix}", clip(&column.name, max - suffix.len()));
            }
            name
        })
        .collect()
}

pub fn csv(table: &Table) -> Result<Vec<u8>> {
    // BOM supaya Excel membaca UTF-8.
    let mut writer = csv::Writer::from_writer("\u{feff}".as_bytes().to_vec());
    writer
        .write_record(table.columns.iter().map(|c| &c.name))
        .map_err(internal)?;
    for row in &table.rows {
        let cells = row.iter().map(|cell| match cell {
            Cell::Missing => String::new(),
            Cell::Number(n) => n.to_string(),
            // Lembar kerja menjalankan sel yang diawali tanda ini sebagai rumus.
            Cell::Text(text) if text.starts_with(['=', '+', '-', '@', '\t', '\r']) => {
                format!("'{text}")
            }
            Cell::Text(text) => text.clone(),
        });
        writer.write_record(cells).map_err(internal)?;
    }
    writer.into_inner().map_err(internal)
}
