//! Bagian yang hanya dipakai server: rule antardokumen dan nilai siap ekspor.

use std::collections::HashSet;

use serde_json::Value;

use crate::check::{CExpr, Form, Ty};
use crate::eval::{Eval, Isian, Jawaban, V, Val};
use crate::model::Waktu;
use crate::view::{Pesan, messages};

/// Letak satu jawaban: (ID variabel, kunci baris).
pub type Letak = (String, Option<String>);

/// ID variabel yang diperiksa dengan `ganda(...)`.
pub fn variabel_ganda(form: &Form) -> Vec<String> {
    fn walk(e: &CExpr, found: &mut Vec<usize>) {
        match e {
            CExpr::Duplicate(var) => found.push(*var),
            CExpr::Not(a) | CExpr::Neg(a) | CExpr::Length(a) | CExpr::Filled(a) => walk(a, found),
            CExpr::Bin(_, a, b) => {
                walk(a, found);
                walk(b, found);
            }
            CExpr::Count(_, Some(a)) => walk(a, found),
            _ => {}
        }
    }
    let mut found = vec![];
    for rule in &form.rules {
        walk(&rule.cond, &mut found);
    }
    found.sort_unstable();
    found.dedup();
    let id = |var: usize| form.model.variabel[var].id.clone();
    found.into_iter().map(id).collect()
}

/// Rule "di server" yang berbunyi. `ganda` memuat jawaban yang juga ada di dokumen lain.
pub fn periksa_server(form: &Form, isian: &Isian, ganda: &HashSet<Letak>) -> Vec<Pesan> {
    let eval = Eval::with_duplicates(form, isian, Some(ganda));
    let mut found = messages(&eval, true);
    found.retain(|m| m.waktu == Waktu::Server);
    found
}

/// Nilai satu variabel di satu baris, setelah syarat tampil diterapkan.
#[derive(Clone, Debug, PartialEq)]
pub enum Sel {
    Kosong,
    TidakBerlaku,
    /// Status khusus, misalnya `tidak_tahu`.
    Status(String),
    Angka(f64),
    /// Teks, dan tanggal dalam bentuk `2026-12-31`.
    Teks(String),
    Ganda(Vec<i64>),
    /// Nomor baris roster yang dirujuk, mulai dari 1.
    Baris(usize),
    /// Lokasi dan berkas, seperti yang dikirim pengisi.
    Lain(Value),
}

/// Semua nilai, urut seperti `form.model.variabel`, lalu per baris roster.
pub fn sel(form: &Form, isian: &Isian) -> Vec<Vec<Sel>> {
    let eval = Eval::new(form, isian);
    let cell = |var: usize, row: usize| {
        let raw = eval.answer(var, row);
        match &eval.vals[var][row] {
            Val::Unanswered => Sel::Kosong,
            Val::NotApplicable => Sel::TidakBerlaku,
            Val::Unknown => match raw {
                Some(Jawaban::Status(status)) => Sel::Status(status.clone()),
                _ => Sel::Kosong,
            },
            Val::Known(v) => match (v, raw) {
                (V::Num(n), _) => Sel::Angka(*n),
                (V::Bool(b), _) => Sel::Angka(f64::from(u8::from(*b))),
                (V::Text(text), _) => Sel::Teks(text.to_string()),
                (V::Multi(codes), _) => Sel::Ganda(codes.clone()),
                (V::Row(row), _) => Sel::Baris(row + 1),
                (_, Some(Jawaban::Isi(Value::String(text)))) => Sel::Teks(text.clone()),
                (_, Some(Jawaban::Isi(value))) => Sel::Lain(value.clone()),
                _ => Sel::Kosong,
            },
        }
    };
    (0..form.vars.len())
        .map(|var| {
            let rows = 0..eval.vals[var].len();
            rows.map(|row| cell(var, row)).collect()
        })
        .collect()
}

/// Apakah variabel ini berupa pilihan dengan daftar kode; mengembalikan posisi daftarnya.
pub fn daftar_kode(form: &Form, var: usize) -> Option<usize> {
    match form.vars[var].ty {
        Ty::Choice(list) | Ty::Multi(list) => Some(list),
        _ => None,
    }
}
