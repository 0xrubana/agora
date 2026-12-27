//! Menghitung nilai, pertanyaan yang tampil, dan rule yang berbunyi untuk satu isian.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::check::{CExpr, Form, Segment, Ty, status_label};
use crate::date;
use crate::expr::Op;
use crate::model::*;

/// Jawaban satu dokumen. Kuncinya ID tetap, sehingga kode boleh berganti nama antarversi.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Isian {
    pub nilai: BTreeMap<String, Jawaban>,
    /// Baris per ID roster.
    pub baris: BTreeMap<String, Vec<BarisIsian>>,
    /// Alasan per kunci pesan.
    pub alasan: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BarisIsian {
    /// Tetap selama baris ada; tidak berubah saat baris lain dihapus.
    pub kunci: String,
    #[serde(default)]
    pub nilai: BTreeMap<String, Jawaban>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Jawaban {
    /// Bilangan, teks, daftar kode, atau kunci baris yang dirujuk, sesuai tipe variabel.
    Isi(Value),
    /// Status khusus, misalnya `tidak_tahu`.
    Status(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Val {
    Known(V),
    /// Belum dijawab.
    Unanswered,
    /// Dijawab dengan status khusus, atau tidak bisa dihitung.
    Unknown,
    /// Pertanyaannya tidak berlaku; tidak ikut dihitung.
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum V {
    Num(f64),
    Text(Arc<str>),
    Date(i64),
    Bool(bool),
    Multi(Vec<i64>),
    Row(usize),
    Opaque,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Show {
    Hidden,
    Optional,
    Required,
}

pub(crate) struct Fired {
    pub rule: usize,
    pub row: usize,
}

pub(crate) struct Eval<'a> {
    pub form: &'a Form,
    pub answers: &'a Isian,
    /// Nilai per variabel, lalu per baris.
    pub vals: Vec<Vec<Val>>,
    pub shown: Vec<Vec<Show>>,
    /// (variabel, baris, pesan) untuk jawaban yang tidak bisa dibaca.
    pub problems: Vec<(usize, usize, String)>,
    pub fired: Vec<Fired>,
    rows: Vec<HashMap<&'a str, usize>>,
    /// Jawaban yang juga ada di dokumen lain; `None` di luar server.
    duplicates: Option<&'a HashSet<(String, Option<String>)>>,
}

impl<'a> Eval<'a> {
    pub fn new(form: &'a Form, answers: &'a Isian) -> Self {
        Self::with_duplicates(form, answers, None)
    }

    pub fn with_duplicates(
        form: &'a Form,
        answers: &'a Isian,
        duplicates: Option<&'a HashSet<(String, Option<String>)>>,
    ) -> Self {
        let rows = form.model.roster.iter().map(|roster| {
            let rows = answers.baris.get(&roster.id).map_or(&[][..], Vec::as_slice);
            let keys = rows.iter().enumerate();
            keys.map(|(index, row)| (row.kunci.as_str(), index))
                .collect()
        });
        let mut eval = Eval {
            form,
            answers,
            vals: vec![vec![]; form.vars.len()],
            shown: vec![vec![]; form.vars.len()],
            problems: vec![],
            fired: vec![],
            rows: rows.collect(),
            duplicates,
        };
        for &var in &form.order {
            eval.variable(var);
        }
        for (rule, checked) in form.rules.iter().enumerate() {
            for row in 0..eval.row_count(checked.roster) {
                if eval.is_true(&checked.cond, row) {
                    eval.fired.push(Fired { rule, row });
                }
            }
        }
        eval
    }

    pub fn roster_rows(&self, roster: usize) -> &'a [BarisIsian] {
        let id = &self.form.model.roster[roster].id;
        self.answers.baris.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn row_count(&self, roster: Option<usize>) -> usize {
        roster.map_or(1, |r| self.roster_rows(r).len())
    }

    pub fn answer(&self, var: usize, row: usize) -> Option<&'a Jawaban> {
        let id = &self.form.model.variabel[var].id;
        match self.form.vars[var].roster {
            Some(roster) => self.roster_rows(roster)[row].nilai.get(id),
            None => self.answers.nilai.get(id),
        }
    }

    fn variable(&mut self, var: usize) {
        let form = self.form;
        let checked = &form.vars[var];
        for row in 0..self.row_count(checked.roster) {
            let show = match &checked.question {
                None => Show::Hidden,
                Some(q) => {
                    let shown = if q.required {
                        Show::Required
                    } else {
                        Show::Optional
                    };
                    match q.cond.as_ref().map(|cond| self.expr(cond, row)) {
                        None | Some(Val::Known(V::Bool(true))) => shown,
                        // Dasarnya dijawab "tidak tahu": tetap ditanyakan, tetapi tidak wajib.
                        Some(Val::Unknown) => Show::Optional,
                        Some(Val::Unanswered) => {
                            self.push(var, Show::Hidden, Val::Unanswered);
                            continue;
                        }
                        Some(_) => {
                            self.push(var, Show::Hidden, Val::NotApplicable);
                            continue;
                        }
                    }
                }
            };
            let val = match &checked.formula {
                Some(formula) => self.expr(formula, row),
                None => match self.read(var, row) {
                    Ok(val) => val,
                    Err(problem) => {
                        self.problems.push((var, row, problem));
                        Val::Unanswered
                    }
                },
            };
            self.push(var, show, val);
        }
    }

    fn push(&mut self, var: usize, show: Show, val: Val) {
        self.shown[var].push(show);
        self.vals[var].push(val);
    }

    /// Jawaban dari luar tidak dipercaya: tipe dan isinya diperiksa di sini.
    fn read(&self, var: usize, row: usize) -> Result<Val, String> {
        let v = &self.form.model.variabel[var];
        let value = match self.answer(var, row) {
            None | Some(Jawaban::Isi(Value::Null)) => return Ok(Val::Unanswered),
            Some(Jawaban::Status(status)) => {
                if !v.status_khusus.contains(status) {
                    return Err("Status ini tidak tersedia untuk pertanyaan ini.".into());
                }
                return Ok(match status.as_str() {
                    "tidak_berlaku" => Val::NotApplicable,
                    _ => Val::Unknown,
                });
            }
            Some(Jawaban::Isi(value)) => value,
        };
        let has_code = |list: usize, code: i64| {
            let choices = &self.form.model.daftar_kode[list].pilihan;
            choices.iter().any(|p| p.kode == code)
        };
        let known = match (self.form.vars[var].ty, value) {
            (_, Value::String(text)) if text.trim().is_empty() => return Ok(Val::Unanswered),
            (_, Value::Array(items)) if items.is_empty() => return Ok(Val::Unanswered),
            (Ty::Num, value) => {
                let Some(n) = value.as_f64().filter(|n| n.is_finite()) else {
                    return Err("Isi dengan bilangan.".into());
                };
                if v.tipe == Tipe::Bulat && n.fract() != 0.0 {
                    return Err("Isi dengan bilangan bulat.".into());
                }
                V::Num(n)
            }
            (Ty::Text, Value::String(text)) => V::Text(text.trim().into()),
            (Ty::Date, Value::String(text)) => match date::parse(text) {
                Some(day) => V::Date(day),
                None => return Err("Tanggal tidak valid.".into()),
            },
            (Ty::Choice(list), value) => match value.as_i64().filter(|c| has_code(list, *c)) {
                Some(code) => V::Num(code as f64),
                None => return Err("Pilihan ini tidak ada di daftar.".into()),
            },
            (Ty::Multi(list), Value::Array(items)) => {
                let codes: Option<Vec<i64>> = items
                    .iter()
                    .map(|i| i.as_i64().filter(|c| has_code(list, *c)))
                    .collect();
                V::Multi(codes.ok_or("Ada pilihan yang tidak ada di daftar.")?)
            }
            (Ty::Ref(roster), Value::String(key)) => {
                let target = self.rows[roster].get(key.as_str()).copied();
                match target.filter(|t| self.may_refer(var, row, *t)) {
                    Some(target) => V::Row(target),
                    None => {
                        return Err(
                            "Yang dipilih sebelumnya tidak sesuai lagi. Pilih ulang.".into()
                        );
                    }
                }
            }
            (Ty::Opaque, Value::Object(_) | Value::String(_)) => V::Opaque,
            _ => return Err("Bentuk jawaban tidak sesuai.".into()),
        };
        Ok(Val::Known(known))
    }

    /// Apakah baris `target` boleh dipilih oleh variabel rujukan di `row`.
    pub fn may_refer(&self, var: usize, row: usize, target: usize) -> bool {
        let checked = &self.form.vars[var];
        let not_self = matches!(
            self.form.model.variabel[var].tipe,
            Tipe::Rujukan {
                kecuali_diri: true,
                ..
            }
        );
        !(not_self && row == target)
            && checked
                .filter
                .as_ref()
                .is_none_or(|filter| self.is_true(filter, target))
    }

    fn is_true(&self, e: &CExpr, row: usize) -> bool {
        self.expr(e, row) == Val::Known(V::Bool(true))
    }

    fn value(&self, var: usize, row: usize) -> &Val {
        let row = if self.form.vars[var].roster.is_some() {
            row
        } else {
            0
        };
        &self.vals[var][row]
    }

    fn field(&self, from: usize, field: usize, row: usize) -> &Val {
        match self.value(from, row) {
            Val::Known(V::Row(target)) => &self.vals[field][*target],
            other => other,
        }
    }

    fn expr(&self, e: &CExpr, row: usize) -> Val {
        match e {
            CExpr::Num(n) => Val::Known(V::Num(*n)),
            CExpr::Text(text) => Val::Known(V::Text(text.as_str().into())),
            CExpr::Date(day) => Val::Known(V::Date(*day)),
            CExpr::Var(var) => self.value(*var, row).clone(),
            CExpr::Field(from, field) => self.field(*from, *field, row).clone(),
            CExpr::Not(inner) => match self.expr(inner, row) {
                Val::Known(V::Bool(b)) => Val::Known(V::Bool(!b)),
                other => other,
            },
            CExpr::Neg(inner) => match self.expr(inner, row) {
                Val::Known(V::Num(n)) => Val::Known(V::Num(-n)),
                other => other,
            },
            CExpr::Length(inner) => match self.expr(inner, row) {
                Val::Known(V::Text(text)) => Val::Known(V::Num(text.chars().count() as f64)),
                other => other,
            },
            CExpr::Filled(inner) => Val::Known(V::Bool(matches!(
                self.expr(inner, row),
                Val::Known(_) | Val::Unknown
            ))),
            CExpr::Duplicate(var) => self.duplicate(*var, row),
            CExpr::Count(roster, cond) => self.count(*roster, cond.as_deref()),
            CExpr::Bin(op @ (Op::And | Op::Or), left, right) => {
                let decisive = Val::Known(V::Bool(*op == Op::Or));
                let left = self.expr(left, row);
                if left == decisive {
                    return left;
                }
                let right = self.expr(right, row);
                if right == decisive {
                    return right;
                }
                // Belum pasti. "Dan" dengan yang tidak berlaku tidak akan pernah terpenuhi;
                // "atau" masih bergantung pada sisi yang belum diketahui.
                let rank = |v: &Val| match (op, v) {
                    (_, Val::Known(_)) => 0,
                    (Op::And, Val::NotApplicable) => 4,
                    (_, Val::NotApplicable) => 1,
                    (_, Val::Unknown) => 2,
                    (_, Val::Unanswered) => 3,
                };
                if rank(&right) > rank(&left) {
                    right
                } else {
                    left
                }
            }
            CExpr::Bin(op, left, right) => match (self.expr(left, row), self.expr(right, row)) {
                (Val::Known(l), Val::Known(r)) => apply(*op, &l, &r),
                (Val::NotApplicable, _) | (_, Val::NotApplicable) => Val::NotApplicable,
                (Val::Unanswered, _) | (_, Val::Unanswered) => Val::Unanswered,
                _ => Val::Unknown,
            },
        }
    }

    fn duplicate(&self, var: usize, row: usize) -> Val {
        let Some(duplicates) = self.duplicates else {
            return Val::Unknown; // hanya server yang bisa membandingkan antardokumen
        };
        let key = self.form.vars[var]
            .roster
            .map(|r| self.roster_rows(r)[row].kunci.clone());
        let id = self.form.model.variabel[var].id.clone();
        Val::Known(V::Bool(duplicates.contains(&(id, key))))
    }

    fn count(&self, roster: usize, cond: Option<&CExpr>) -> Val {
        let rows = self.row_count(Some(roster));
        let Some(cond) = cond else {
            return Val::Known(V::Num(rows as f64));
        };
        let (mut count, mut unanswered, mut unknown) = (0, false, false);
        for row in 0..rows {
            match self.expr(cond, row) {
                Val::Known(V::Bool(true)) => count += 1,
                Val::Unanswered => unanswered = true,
                Val::Unknown => unknown = true,
                _ => {}
            }
        }
        if unanswered {
            Val::Unanswered
        } else if unknown {
            Val::Unknown
        } else {
            Val::Known(V::Num(f64::from(count)))
        }
    }

    // ---- teks

    pub fn text(&self, segments: &[Segment], row: usize) -> String {
        segments
            .iter()
            .map(|segment| match segment {
                Segment::Text(text) => text.clone(),
                Segment::Position => (row + 1).to_string(),
                Segment::Var(var) => {
                    let row = if self.form.vars[*var].roster.is_some() {
                        row
                    } else {
                        0
                    };
                    self.display(*var, row)
                }
                Segment::Field(from, field) => match self.value(*from, row) {
                    Val::Known(V::Row(target)) => self.display(*field, *target),
                    _ => "…".to_owned(),
                },
            })
            .collect()
    }

    /// Nilai untuk dibaca orang.
    pub fn display(&self, var: usize, row: usize) -> String {
        let model = &self.form.model;
        let label = |list: usize, code: i64| {
            let choice = model.daftar_kode[list]
                .pilihan
                .iter()
                .find(|p| p.kode == code);
            choice
                .and_then(|p| p.label.get(&model.bahasa))
                .cloned()
                .unwrap_or_default()
        };
        match (&self.vals[var][row], self.form.vars[var].ty) {
            (Val::Known(V::Num(code)), Ty::Choice(list)) => label(list, *code as i64),
            (Val::Known(V::Num(n)), _) => n.to_string(),
            (Val::Known(V::Text(text)), _) => text.to_string(),
            (Val::Known(V::Multi(codes)), Ty::Multi(list)) => {
                let labels: Vec<String> = codes.iter().map(|c| label(list, *c)).collect();
                labels.join(", ")
            }
            (Val::Known(V::Row(target)), Ty::Ref(roster)) => self.row_label(roster, *target),
            (Val::Known(V::Date(_)), _) => match self.answer(var, row) {
                Some(Jawaban::Isi(Value::String(text))) => text.clone(),
                _ => String::new(),
            },
            (Val::Unknown, _) => match self.answer(var, row) {
                Some(Jawaban::Status(status)) => status_label(model, status).unwrap_or_default(),
                _ => "…".to_owned(),
            },
            // Nama baris yang belum diisi tetap bisa dibedakan.
            _ => match self.form.vars[var].roster {
                Some(roster) if model.roster[roster].label_baris == model.variabel[var].kode => {
                    self.row_label(roster, row)
                }
                _ => "…".to_owned(),
            },
        }
    }

    pub fn row_label(&self, roster: usize, row: usize) -> String {
        let model = &self.form.model;
        let r = &model.roster[roster];
        let named = model
            .variabel
            .iter()
            .position(|v| v.kode == r.label_baris)
            .filter(|var| matches!(self.vals[*var][row], Val::Known(_)));
        match named {
            // Nama baris berupa rujukan bisa saling menunjuk, jadi tidak ditelusuri.
            Some(var) if !matches!(self.form.vars[var].ty, Ty::Ref(_)) => self.display(var, row),
            _ => {
                let label = r.label.get(&model.bahasa).map_or("", String::as_str);
                format!("{label} ke-{}", row + 1)
            }
        }
    }
}

fn apply(op: Op, left: &V, right: &V) -> Val {
    let bool = |b| Val::Known(V::Bool(b));
    let number = |n: f64| {
        if n.is_finite() {
            Val::Known(V::Num(n))
        } else {
            Val::Unknown // misalnya pembagian dengan nol
        }
    };
    match (op, left, right) {
        (Op::Add, V::Num(a), V::Num(b)) => number(a + b),
        (Op::Sub, V::Num(a), V::Num(b)) => number(a - b),
        (Op::Mul, V::Num(a), V::Num(b)) => number(a * b),
        (Op::Div, V::Num(a), V::Num(b)) => number(a / b),
        (Op::Sub, V::Date(a), V::Date(b)) => number((a - b) as f64),
        (Op::Has, V::Multi(codes), V::Num(code)) => bool(codes.iter().any(|c| *c as f64 == *code)),
        (Op::Eq, a, b) => bool(a == b),
        (Op::Ne, a, b) => bool(a != b),
        _ => {
            let order = match (left, right) {
                (V::Num(a), V::Num(b)) => a.partial_cmp(b),
                (V::Date(a), V::Date(b)) => a.partial_cmp(b),
                _ => None,
            };
            order.map_or(Val::Unknown, |o| {
                bool(match op {
                    Op::Lt => o.is_lt(),
                    Op::Le => o.is_le(),
                    Op::Gt => o.is_gt(),
                    _ => o.is_ge(),
                })
            })
        }
    }
}
