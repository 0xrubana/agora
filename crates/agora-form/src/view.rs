//! Keadaan layar. Komponen antarmuka hanya menggambar hasil ini.
//!
//! Pertanyaan hanya dirinci untuk satu blok dan satu baris yang sedang dibuka, sehingga
//! kuesioner besar dengan roster panjang tetap ringan dikirim ke browser.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::check::{Form, Ty};
use crate::diag::Tingkat;
use crate::eval::{Eval, Isian, Show, V, Val};
use crate::model::Waktu;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Wawancara,
    Mandiri,
}

/// Bagian yang sedang dibuka.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Posisi {
    pub mode: Mode,
    pub blok: usize,
    /// Kunci baris roster; bawaan baris pertama.
    pub baris: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Tampilan {
    pub blok: Vec<RingkasanBlok>,
    pub aktif: Option<BlokAktif>,
    pub pesan: Vec<Pesan>,
    pub hitungan: Vec<Hitungan>,
    pub terjawab: usize,
    /// Pertanyaan wajib yang belum dijawab.
    pub kurang: usize,
    pub bisa_kirim: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct RingkasanBlok {
    pub kurang: usize,
    pub terjawab: usize,
    pub galat: usize,
}

#[derive(Debug, Serialize)]
pub struct BlokAktif {
    pub blok: usize,
    pub baris: Vec<RingkasanBaris>,
    pub kunci: Option<String>,
    pub pertanyaan: Vec<PertanyaanTampil>,
}

#[derive(Debug, Serialize)]
pub struct RingkasanBaris {
    pub kunci: String,
    pub label: String,
    pub kurang: usize,
    pub galat: usize,
}

#[derive(Debug, Serialize)]
pub struct PertanyaanTampil {
    /// ID variabel.
    pub id: String,
    pub teks: String,
    pub wajib: bool,
    /// Baris yang boleh dipilih, khusus rujukan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opsi: Option<Vec<Opsi>>,
}

#[derive(Debug, Serialize)]
pub struct Opsi {
    pub kunci: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct Pesan {
    /// Tetap selama barisnya ada; dipakai juga untuk menyimpan alasan.
    pub kunci: String,
    /// Nomor rule; kosong untuk jawaban yang tidak bisa dibaca.
    pub rule: String,
    pub tingkat: Tingkat,
    pub waktu: Waktu,
    pub teks: String,
    /// ID variabel letak pesan.
    pub pada: String,
    pub baris: Option<String>,
    pub label_baris: Option<String>,
    pub blok: Option<usize>,
    pub minta_alasan: bool,
}

#[derive(Debug, Serialize)]
pub struct Hitungan {
    pub id: String,
    /// Kosong bila belum diketahui.
    pub nilai: Option<String>,
}

pub fn view(form: &Form, answers: &Isian, position: &Posisi) -> Tampilan {
    let eval = Eval::new(form, answers);
    let messages = messages(&eval, false);

    let mut errors: HashMap<(usize, Option<&str>), usize> = HashMap::new();
    // Rule saat kirim belum berlaku selama bloknya masih diisi.
    let early = |m: &&Pesan| m.tingkat == Tingkat::Galat && m.waktu == Waktu::Mengisi;
    for m in messages.iter().filter(early) {
        if let Some(block) = m.blok {
            *errors.entry((block, m.baris.as_deref())).or_default() += 1;
        }
    }

    let mut blocks = vec![];
    let mut active = None;
    for (index, block) in form.blocks.iter().enumerate() {
        let mut summary = RingkasanBlok::default();
        let mut rows = vec![];
        for row in 0..eval.row_count(block.roster) {
            let missing = missing(&eval, &block.questions, row);
            summary.kurang += missing;
            summary.terjawab += answered(&eval, &block.questions, row);
            if let Some(roster) = block.roster {
                let key = &eval.roster_rows(roster)[row].kunci;
                let errors = errors.get(&(index, Some(key.as_str()))).copied();
                summary.galat += errors.unwrap_or(0);
                if index == position.blok {
                    rows.push(RingkasanBaris {
                        kunci: key.clone(),
                        label: eval.row_label(roster, row),
                        kurang: missing,
                        galat: errors.unwrap_or(0),
                    });
                }
            }
        }
        // Pesan yang tidak terikat baris, misalnya "harus ada satu kepala keluarga".
        summary.galat += errors.get(&(index, None)).copied().unwrap_or(0);
        if index == position.blok {
            active = Some(open(&eval, position, rows));
        }
        blocks.push(summary);
    }

    let missing = blocks.iter().map(|b| b.kurang).sum();
    let blocking = messages.iter().any(|m| {
        let unexplained = m.minta_alasan
            && answers
                .alasan
                .get(&m.kunci)
                .is_none_or(|reason| reason.trim().is_empty());
        m.tingkat == Tingkat::Galat || unexplained
    });
    let computed = form
        .vars
        .iter()
        .enumerate()
        .filter(|(_, v)| v.formula.is_some());
    Tampilan {
        aktif: active,
        terjawab: blocks.iter().map(|b| b.terjawab).sum(),
        kurang: missing,
        bisa_kirim: missing == 0 && !blocking,
        blok: blocks,
        hitungan: computed
            .filter(|(_, v)| v.roster.is_none())
            .map(|(var, _)| Hitungan {
                id: form.model.variabel[var].id.clone(),
                nilai: matches!(eval.vals[var][0], Val::Known(_)).then(|| eval.display(var, 0)),
            })
            .collect(),
        pesan: messages,
    }
}

fn missing(eval: &Eval, questions: &[usize], row: usize) -> usize {
    let open = |v: &&usize| {
        eval.shown[**v][row] == Show::Required && eval.vals[**v][row] == Val::Unanswered
    };
    questions.iter().filter(open).count()
}

fn answered(eval: &Eval, questions: &[usize], row: usize) -> usize {
    let done =
        |v: &&usize| eval.shown[**v][row] != Show::Hidden && eval.vals[**v][row] != Val::Unanswered;
    questions.iter().filter(done).count()
}

fn open(eval: &Eval, position: &Posisi, rows: Vec<RingkasanBaris>) -> BlokAktif {
    let form = eval.form;
    let block = &form.blocks[position.blok];
    let row = match block.roster {
        None => Some(0),
        Some(_) => rows
            .iter()
            .position(|r| Some(&r.kunci) == position.baris.as_ref())
            .or(if rows.is_empty() { None } else { Some(0) }),
    };
    let mut questions = vec![];
    if let Some(row) = row {
        for &var in &block.questions {
            let show = eval.shown[var][row];
            let Some(q) = form.vars[var]
                .question
                .as_ref()
                .filter(|_| show != Show::Hidden)
            else {
                continue;
            };
            let options = match form.vars[var].ty {
                Ty::Ref(roster) => Some(
                    (0..eval.row_count(Some(roster)))
                        .filter(|target| eval.may_refer(var, row, *target))
                        .map(|target| Opsi {
                            kunci: eval.roster_rows(roster)[target].kunci.clone(),
                            label: eval.row_label(roster, target),
                        })
                        .collect(),
                ),
                _ => None,
            };
            let text = match position.mode {
                Mode::Wawancara => &q.interview,
                Mode::Mandiri => &q.own,
            };
            questions.push(PertanyaanTampil {
                id: form.model.variabel[var].id.clone(),
                teks: eval.text(text, row),
                wajib: show == Show::Required,
                opsi: options,
            });
        }
    }
    BlokAktif {
        blok: position.blok,
        kunci: block.roster.and(row).map(|r| rows[r].kunci.clone()),
        baris: rows,
        pertanyaan: questions,
    }
}

/// `server` ikut memuat hasil rule server, yang hanya boleh dilihat pengawas.
pub(crate) fn messages(eval: &Eval, server: bool) -> Vec<Pesan> {
    let form = eval.form;
    let mut block_of = HashMap::new();
    for (index, block) in form.blocks.iter().enumerate() {
        block_of.extend(block.questions.iter().map(|var| (*var, index)));
    }
    // (kunci baris, nama baris)
    let place = |roster: Option<usize>, row: usize| {
        roster.map(|r| {
            (
                eval.roster_rows(r)[row].kunci.clone(),
                eval.row_label(r, row),
            )
        })
    };
    let build = |rule: &str, var: usize, place: Option<(String, String)>, text: String| {
        let id = &form.model.variabel[var].id;
        let name = if rule.is_empty() { id } else { rule };
        let (key, label) = place.unzip();
        Pesan {
            kunci: match &key {
                Some(key) => format!("{name}:{key}"),
                None => name.to_owned(),
            },
            rule: rule.to_owned(),
            tingkat: Tingkat::Galat,
            waktu: Waktu::Mengisi,
            teks: text,
            pada: id.clone(),
            baris: key,
            label_baris: label,
            blok: block_of.get(&var).copied(),
            minta_alasan: false,
        }
    };

    let mut messages = vec![];
    for (var, row, text) in &eval.problems {
        // Jawaban tersembunyi tidak dibaca, jadi masalahnya selalu bisa diperbaiki pengisi.
        let place = place(form.vars[*var].roster, *row);
        messages.push(build("", *var, place, text.clone()));
    }
    for fired in &eval.fired {
        let checked = &form.rules[fired.rule];
        let rule = &form.model.rule[fired.rule];
        if rule.waktu == Waktu::Server && !server {
            continue;
        }
        let text = eval.text(&checked.message, fired.row);
        messages.push(Pesan {
            tingkat: rule.tingkat,
            waktu: rule.waktu,
            minta_alasan: rule.minta_alasan,
            ..build(
                &rule.kode,
                checked.at,
                place(checked.roster, fired.row),
                text,
            )
        });
    }
    messages
}

/// Untuk skenario uji: nilai variabel sama dengan yang diharapkan.
pub(crate) fn same(val: &Val, expected: Option<&V>) -> bool {
    match (val, expected) {
        (Val::Known(v), Some(expected)) => v == expected,
        (Val::Known(_), None) => false,
        (_, expected) => expected.is_none(),
    }
}
