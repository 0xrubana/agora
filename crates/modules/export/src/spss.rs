//! SPSS .sav without compression, UTF-8.

use crate::table::{Cell, Table, clip, short_names};

/// Text longer than this is truncated; the other files contain it in full.
const MAX_TEXT: usize = 255;

fn int(out: &mut Vec<u8>, value: usize) {
    out.extend((value as i32).to_le_bytes());
}

fn padded(text: &str, width: usize) -> Vec<u8> {
    let mut bytes = clip(text, width).as_bytes().to_vec();
    bytes.resize(width, b' ');
    bytes
}

fn extension(out: &mut Vec<u8>, subtype: usize, size: usize, data: &[u8]) {
    int(out, 7);
    int(out, subtype);
    int(out, size);
    int(out, data.len() / size);
    out.extend(data);
}

pub fn write(table: &Table) -> Vec<u8> {
    let names = short_names(table, 64);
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
                0
            } else {
                longest.max().unwrap_or(0).max(1)
            }
        })
        .collect();
    // Number of eight-byte units per variable.
    let slots = |width: usize| width.div_ceil(8).max(1);
    let case: usize = widths.iter().map(|w| slots(*w)).sum();

    let mut out = b"$FL2".to_vec();
    out.extend(padded("@(#) SPSS DATA FILE AGORA", 60));
    for value in [2, case, 0, 0, table.rows.len()] {
        int(&mut out, value);
    }
    out.extend(100f64.to_le_bytes());
    out.extend(b"01 Jan 2700:00:00");
    out.extend(padded(&table.name, 64));
    out.extend([0; 3]);

    let mut positions = vec![];
    let mut position = 1;
    for ((index, column), width) in table.columns.iter().enumerate().zip(&widths) {
        positions.push(position);
        position += slots(*width);
        int(&mut out, 2);
        int(&mut out, *width);
        int(&mut out, 1);
        int(&mut out, 0);
        // Format: type (F=5, A=1), width, decimals.
        let format = if column.numeric {
            (5 << 16) | (10 << 8)
        } else {
            (1 << 16) | (width << 8)
        };
        int(&mut out, format);
        int(&mut out, format);
        out.extend(padded(&format!("V{}", index + 1), 8));
        let label = clip(&column.label, 252);
        int(&mut out, label.len());
        out.extend(padded(label, label.len().next_multiple_of(4)));
        for _ in 1..slots(*width) {
            out.extend(2i32.to_le_bytes());
            out.extend((-1i32).to_le_bytes());
            out.extend([0; 16]);
            out.extend([b' '; 8]);
        }
    }
    for (column, position) in table.columns.iter().zip(&positions) {
        if column.codes.is_empty() {
            continue;
        }
        int(&mut out, 3);
        int(&mut out, column.codes.len());
        for (code, label) in &column.codes {
            out.extend((*code as f64).to_le_bytes());
            let label = clip(label, 120);
            out.push(label.len() as u8);
            out.extend(padded(label, (label.len() + 1).next_multiple_of(8) - 1));
        }
        int(&mut out, 4);
        int(&mut out, 1);
        int(&mut out, *position);
    }
    let machine: Vec<u8> = [27i32, 0, 0, -1, 1, 1, 2, 65001]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    extension(&mut out, 3, 4, &machine);
    // Missing, highest, and lowest markers.
    let lowest = f64::from_bits((-f64::MAX).to_bits() - 1);
    let floats: Vec<u8> = [-f64::MAX, f64::MAX, lowest]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    extension(&mut out, 4, 8, &floats);
    let long: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, n)| format!("V{}={n}", i + 1))
        .collect();
    extension(&mut out, 13, 1, long.join("\t").as_bytes());
    extension(&mut out, 20, 1, b"UTF-8");
    int(&mut out, 999);
    int(&mut out, 0);

    for row in &table.rows {
        for ((cell, column), width) in row.iter().zip(&table.columns).zip(&widths) {
            match (cell, column.numeric) {
                (Cell::Number(n), true) => out.extend(n.to_le_bytes()),
                (_, true) => out.extend((-f64::MAX).to_le_bytes()),
                (Cell::Text(text), false) => {
                    let mut bytes = padded(clip(text, *width), *width);
                    bytes.resize(slots(*width) * 8, b' ');
                    out.extend(bytes);
                }
                (_, false) => out.extend(vec![b' '; slots(*width) * 8]),
            }
        }
    }
    out
}
