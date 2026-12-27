//! Stata .dta version 118 (Stata 14 and later), UTF-8.

use crate::table::{Cell, Table, clip, short_names};

const DOUBLE: u16 = 65526;
const MISSING: u64 = 0x7FE0_0000_0000_0000;
const MAX_TEXT: usize = 2045;

fn padded(text: &str, width: usize) -> Vec<u8> {
    let mut bytes = clip(text, width - 1).as_bytes().to_vec();
    bytes.resize(width, 0);
    bytes
}

pub fn write(table: &Table) -> Vec<u8> {
    let names = short_names(table, 32);
    let widths: Vec<usize> = table
        .columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let longest = table.rows.iter().map(|row| match &row[i] {
                Cell::Text(text) => clip(text, MAX_TEXT).len(),
                _ => 0,
            });
            if column.numeric {
                8
            } else {
                longest.max().unwrap_or(0).max(1)
            }
        })
        .collect();
    let mut out =
        b"<stata_dta><header><release>118</release><byteorder>LSF</byteorder><K>".to_vec();
    out.extend((table.columns.len() as u16).to_le_bytes());
    out.extend(b"</K><N>");
    out.extend((table.rows.len() as u64).to_le_bytes());
    out.extend(b"</N><label>");
    let label = clip(&table.name, 80);
    out.extend((label.len() as u16).to_le_bytes());
    out.extend(label.as_bytes());
    out.extend(b"</label><timestamp>\0</timestamp></header>");

    let map_at = out.len();
    let mut map = vec![0, map_at as u64];
    out.extend(b"<map>");
    out.extend([0u8; 14 * 8]);
    out.extend(b"</map>");
    let mut section = |out: &mut Vec<u8>, tag: &str, body: Vec<u8>| {
        map.push(out.len() as u64);
        out.extend(format!("<{tag}>").bytes());
        out.extend(body);
        out.extend(format!("</{tag}>").bytes());
    };
    let columns = || table.columns.iter().zip(&widths);
    let types =
        columns().flat_map(|(c, w)| if c.numeric { DOUBLE } else { *w as u16 }.to_le_bytes());
    section(&mut out, "variable_types", types.collect());
    section(
        &mut out,
        "varnames",
        names.iter().flat_map(|n| padded(n, 129)).collect(),
    );
    section(&mut out, "sortlist", vec![0; 2 * (table.columns.len() + 1)]);
    let formats = columns().flat_map(|(c, w)| {
        let format = if c.numeric {
            "%10.0g".to_owned()
        } else {
            format!("%{w}s")
        };
        padded(&format, 57)
    });
    section(&mut out, "formats", formats.collect());
    // Label lists use the name of their own variable.
    let labelled = || table.columns.iter().zip(&names);
    let used = labelled().flat_map(|(c, n)| padded(if c.codes.is_empty() { "" } else { n }, 129));
    section(&mut out, "value_label_names", used.collect());
    let labels = table.columns.iter().flat_map(|c| {
        let text: String = c.label.chars().take(80).collect();
        padded(&text, 321)
    });
    section(&mut out, "variable_labels", labels.collect());
    section(&mut out, "characteristics", vec![]);

    let mut data = Vec::with_capacity(table.rows.len() * widths.iter().sum::<usize>());
    for row in &table.rows {
        for ((cell, column), width) in row.iter().zip(&table.columns).zip(&widths) {
            match (cell, column.numeric) {
                (Cell::Number(n), true) => data.extend(n.to_le_bytes()),
                (_, true) => data.extend(MISSING.to_le_bytes()),
                (Cell::Text(text), false) => {
                    let start = data.len();
                    data.extend(clip(text, *width).as_bytes());
                    data.resize(start + width, 0);
                }
                (_, false) => data.resize(data.len() + width, 0),
            }
        }
    }
    section(&mut out, "data", data);
    section(&mut out, "strls", vec![]);
    let mut lists = vec![];
    for (column, name) in labelled().filter(|(c, _)| !c.codes.is_empty()) {
        let mut text = vec![];
        let mut offsets = vec![];
        for (_, label) in &column.codes {
            offsets.push(text.len() as i32);
            text.extend(clip(label, 32_000).as_bytes());
            text.push(0);
        }
        lists.extend(b"<lbl>");
        lists.extend(((8 + 8 * column.codes.len() + text.len()) as i32).to_le_bytes());
        lists.extend(padded(name, 129));
        lists.extend([0; 3]);
        lists.extend((column.codes.len() as i32).to_le_bytes());
        lists.extend((text.len() as i32).to_le_bytes());
        lists.extend(offsets.iter().flat_map(|o| o.to_le_bytes()));
        lists.extend(
            column
                .codes
                .iter()
                .flat_map(|(code, _)| (*code as i32).to_le_bytes()),
        );
        lists.extend(text);
        lists.extend(b"</lbl>");
    }
    section(&mut out, "value_labels", lists);
    map.push(out.len() as u64);
    out.extend(b"</stata_dta>");
    map.push(out.len() as u64);
    for (index, offset) in map.iter().enumerate() {
        let at = map_at + 5 + index * 8;
        out[at..at + 8].copy_from_slice(&offset.to_le_bytes());
    }
    out
}
