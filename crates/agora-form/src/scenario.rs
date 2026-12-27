//! Menjalankan skenario `uji` yang tersimpan bersama kuesioner.

use serde::Serialize;
use serde_json::json;

use crate::check::{Form, Ty};
use crate::date;
use crate::eval::{BarisIsian, Eval, Isian, Jawaban, Show, V};
use crate::model::{Baris, HalHarap, NilaiUji, Uji};
use crate::printer::{row_text, value_text};
use crate::view::same;

#[derive(Clone, Debug, Serialize)]
pub struct HasilUji {
    pub nama: String,
    pub lulus: bool,
    pub masalah: Vec<String>,
}

pub fn run(form: &Form) -> Vec<HasilUji> {
    form.model
        .uji
        .iter()
        .map(|test| {
            let problems = run_one(form, test);
            HasilUji {
                nama: test.nama.clone(),
                lulus: problems.is_empty(),
                masalah: problems,
            }
        })
        .collect()
}

fn var(form: &Form, code: &str) -> usize {
    let vars = &form.model.variabel;
    vars.iter()
        .position(|v| v.kode == code)
        .expect("kode skenario sudah diperiksa")
}

fn answers(form: &Form, test: &Uji) -> Isian {
    let mut answers = Isian::default();
    for fill in &test.isi {
        let values = match &fill.baris {
            None => &mut answers.nilai,
            Some(at) => {
                let roster = form.model.roster.iter().find(|r| r.kode == at.roster);
                let id = roster.expect("roster skenario sudah diperiksa").id.clone();
                let rows = answers.baris.entry(id).or_default();
                // Baris yang dilewati tetap ada, tetapi kosong.
                for index in rows.len()..=at.urutan {
                    rows.push(BarisIsian {
                        kunci: index.to_string(),
                        ..Default::default()
                    });
                }
                &mut rows[at.urutan].nilai
            }
        };
        for (code, value) in &fill.nilai {
            let id = form.model.variabel[var(form, code)].id.clone();
            values.insert(
                id,
                match value {
                    // Pilihan dan bilangan bulat ditulis tanpa koma.
                    NilaiUji::Angka(n) if n.fract() == 0.0 => Jawaban::Isi(json!(*n as i64)),
                    NilaiUji::Angka(n) => Jawaban::Isi(json!(n)),
                    NilaiUji::Teks(text) => Jawaban::Isi(json!(text)),
                    NilaiUji::Ganda(codes) => Jawaban::Isi(json!(codes)),
                    NilaiUji::Baris(row) => Jawaban::Isi(json!(row.urutan.to_string())),
                    NilaiUji::Status(status) => Jawaban::Status(status.clone()),
                },
            );
        }
    }
    answers
}

fn run_one(form: &Form, test: &Uji) -> Vec<String> {
    let answers = answers(form, test);
    let eval = Eval::new(form, &answers);
    let mut problems = vec![];
    // Isian yang tidak bisa dibaca berarti skenarionya sendiri keliru.
    for (var, row, text) in &eval.problems {
        let v = &form.model.variabel[*var];
        let at = v.roster.as_ref().map(|r| format!(" pada {r}[{row}]"));
        problems.push(format!("Isi {}{}: {text}", v.kode, at.unwrap_or_default()));
    }
    for expected in &test.harap {
        let row = expected.baris.as_ref().map(|b| b.urutan);
        let at = |row: &Option<Baris>| {
            row.as_ref()
                .map_or(String::new(), |r| format!(" pada {}", row_text(r)))
        };
        let at = at(&expected.baris);
        match &expected.hal {
            HalHarap::Rule { kode, muncul } => {
                let fired = eval.fired.iter().any(|f| {
                    form.model.rule[f.rule].kode == *kode && row.is_none_or(|row| row == f.row)
                });
                if fired != *muncul {
                    let found = if fired { "berbunyi" } else { "tidak berbunyi" };
                    problems.push(format!("{kode} {found}{at}."));
                }
            }
            HalHarap::Pertanyaan { variabel, tampil } => {
                let index = var(form, variabel);
                let shown = eval.shown[index].get(row.unwrap_or(0));
                let shown = shown.is_some_and(|s| *s != Show::Hidden);
                if shown != *tampil {
                    let found = if shown { "tampil" } else { "tidak tampil" };
                    problems.push(format!("{variabel} {found}{at}."));
                }
            }
            HalHarap::Nilai { variabel, sama } => {
                let index = var(form, variabel);
                let row = row.unwrap_or(0);
                let Some(found) = eval.vals[index].get(row) else {
                    problems.push(format!("Baris{at} tidak ada."));
                    continue;
                };
                let wanted = match sama {
                    // Status khusus: cukup dibandingkan dengan jawabannya.
                    Some(NilaiUji::Status(status)) => {
                        if eval.answer(index, row) != Some(&Jawaban::Status(status.clone())) {
                            problems.push(format!("{variabel} bukan {status}{at}."));
                        }
                        continue;
                    }
                    Some(value) => expected_value(form, index, value),
                    None => None,
                };
                if !same(found, wanted.as_ref()) {
                    let wanted = sama
                        .as_ref()
                        .map_or("belum diketahui".to_owned(), value_text);
                    let found = match found {
                        crate::eval::Val::Known(_) => eval.display(index, row),
                        _ => "belum diketahui".to_owned(),
                    };
                    problems.push(format!(
                        "{variabel}{at} seharusnya {wanted}, hasilnya {found}."
                    ));
                }
            }
        }
    }
    problems
}

fn expected_value(form: &Form, var: usize, value: &NilaiUji) -> Option<V> {
    Some(match value {
        NilaiUji::Angka(n) => V::Num(*n),
        NilaiUji::Teks(text) => match form.vars[var].ty {
            Ty::Date => V::Date(date::parse(text)?),
            Ty::Opaque => V::Opaque,
            _ => V::Text(text.trim().into()),
        },
        NilaiUji::Ganda(codes) => V::Multi(codes.clone()),
        NilaiUji::Baris(row) => V::Row(row.urutan),
        NilaiUji::Status(_) => return None,
    })
}
