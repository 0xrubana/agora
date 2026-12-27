//! Memeriksa rujukan dan tipe, lalu menyusun bentuk siap hitung.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::date;
use crate::diag::{Diag, Span};
use crate::expr::{Expr, Func, Kind, Op};
use crate::model::*;

/// Kuesioner yang sudah lolos pemeriksaan.
#[derive(Debug)]
pub struct Form {
    pub model: Kuesioner,
    pub(crate) vars: Vec<Var>,
    /// Urutan hitung: setiap variabel setelah semua yang menjadi dasarnya.
    pub(crate) order: Vec<usize>,
    pub(crate) blocks: Vec<Block>,
    pub(crate) rules: Vec<CheckedRule>,
}

#[derive(Debug)]
pub(crate) struct Var {
    pub roster: Option<usize>,
    pub ty: Ty,
    pub formula: Option<CExpr>,
    pub question: Option<Question>,
    pub filter: Option<CExpr>,
}

#[derive(Debug)]
pub(crate) struct Question {
    pub required: bool,
    pub cond: Option<CExpr>,
    pub interview: Template,
    pub own: Template,
}

#[derive(Debug)]
pub(crate) struct Block {
    pub roster: Option<usize>,
    pub questions: Vec<usize>,
}

#[derive(Debug)]
pub(crate) struct CheckedRule {
    pub roster: Option<usize>,
    pub cond: CExpr,
    pub at: usize,
    pub message: Template,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    Num,
    Text,
    Date,
    Bool,
    Choice(usize),
    Multi(usize),
    Ref(usize),
    /// Lokasi, foto, dan berkas lain: hanya bisa diperiksa terisi atau tidak.
    Opaque,
}

#[derive(Debug)]
pub(crate) enum CExpr {
    Num(f64),
    Text(String),
    Date(i64),
    Var(usize),
    Field(usize, usize),
    Not(Box<CExpr>),
    Neg(Box<CExpr>),
    Bin(Op, Box<CExpr>, Box<CExpr>),
    Count(usize, Option<Box<CExpr>>),
    Length(Box<CExpr>),
    Duplicate(usize),
    Filled(Box<CExpr>),
}

pub(crate) type Template = Vec<Segment>;

#[derive(Debug)]
pub(crate) enum Segment {
    Text(String),
    /// `{urutan}`: nomor baris, mulai dari 1.
    Position,
    Var(usize),
    Field(usize, usize),
}

/// Semua masalah dikumpulkan. Bentuk siap hitung hanya ada bila tidak ada galat.
pub fn check(model: Kuesioner) -> (Option<Form>, Vec<Diag>) {
    let mut checker = Checker {
        diags: vec![],
        rosters: HashMap::new(),
        lists: HashMap::new(),
        vars: HashMap::new(),
        types: vec![],
        var_rosters: vec![],
        model: &model,
    };
    checker.names();
    let mut vars = checker.variables();
    let blocks = checker.blocks(&mut vars);
    let rules = checker.rules();
    checker.tests();
    let order = checker.order(&vars);
    let diags = checker.diags;
    let failed = diags.iter().any(|d| d.level == crate::diag::Tingkat::Galat);
    let form = (!failed).then_some(Form {
        vars,
        order,
        blocks,
        rules,
        model,
    });
    (form, diags)
}

struct Checker<'a> {
    model: &'a Kuesioner,
    diags: Vec<Diag>,
    rosters: HashMap<&'a str, usize>,
    lists: HashMap<&'a str, usize>,
    vars: HashMap<&'a str, usize>,
    types: Vec<Ty>,
    var_rosters: Vec<Option<usize>>,
}

/// Mendaftarkan nama; yang ganda dilaporkan.
fn register<'a>(
    diags: &mut Vec<Diag>,
    what: &str,
    items: impl Iterator<Item = (&'a str, Span)>,
) -> HashMap<&'a str, usize> {
    let mut names = HashMap::new();
    for (index, (name, span)) in items.enumerate() {
        if names.contains_key(name) {
            diags.push(Diag::error(
                span,
                format!("{what} \"{name}\" sudah dipakai."),
            ));
        } else {
            names.insert(name, index);
        }
    }
    names
}

impl<'a> Checker<'a> {
    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diags.push(Diag::error(span, message));
    }

    fn warning(&mut self, span: Span, message: impl Into<String>) {
        self.diags.push(Diag::warning(span, message));
    }

    fn names(&mut self) {
        let m = self.model;
        let d = &mut self.diags;
        self.lists = register(
            d,
            "Daftar kode",
            m.daftar_kode.iter().map(|l| (l.kode.as_str(), l.span)),
        );
        self.rosters = register(
            d,
            "Kode roster",
            m.roster.iter().map(|r| (r.kode.as_str(), r.span)),
        );
        self.vars = register(
            d,
            "Kode variabel",
            m.variabel.iter().map(|v| (v.kode.as_str(), v.span)),
        );
        register(
            d,
            "Kode blok",
            m.blok.iter().map(|b| (b.kode.as_str(), b.span)),
        );
        register(
            d,
            "Nomor rule",
            m.rule.iter().map(|r| (r.kode.as_str(), r.span)),
        );
        register(
            d,
            "Nama skenario",
            m.uji.iter().map(|u| (u.nama.as_str(), u.span)),
        );
        let ids = m.variabel.iter().map(|v| (v.id.as_str(), v.span));
        register(
            d,
            "ID",
            ids.chain(m.roster.iter().map(|r| (r.id.as_str(), r.span))),
        );
        let builtin = STATUS_BAWAAN
            .iter()
            .map(|(name, _)| (*name, Span::default()));
        let custom = m.status.iter().map(|s| (s.kode.as_str(), s.span));
        register(d, "Status", builtin.chain(custom));

        for list in &m.daftar_kode {
            let mut seen = HashSet::new();
            for choice in &list.pilihan {
                if !seen.insert(choice.kode) {
                    self.error(
                        choice.span,
                        format!("Kode {} muncul dua kali di daftar ini.", choice.kode),
                    );
                }
            }
            if list.pilihan.is_empty() {
                self.error(list.span, "Daftar kode ini belum berisi pilihan.");
            }
        }
    }

    fn roster(&mut self, name: &str, span: Span) -> Option<usize> {
        let found = self.rosters.get(name).copied();
        if found.is_none() {
            self.error(span, format!("Roster \"{name}\" belum ada."));
        }
        found
    }

    fn variables(&mut self) -> Vec<Var> {
        let m = self.model;
        // Tipe semua variabel dulu, karena rumus boleh merujuk variabel yang ditulis belakangan.
        for v in &m.variabel {
            let list = |c: &mut Self, name: &str| {
                let found = c.lists.get(name).copied();
                if found.is_none() {
                    c.error(v.span, format!("Daftar kode \"{name}\" belum ada."));
                }
                found.unwrap_or(usize::MAX)
            };
            let ty = match &v.tipe {
                Tipe::Teks => Ty::Text,
                Tipe::Bulat | Tipe::Desimal => Ty::Num,
                Tipe::Tanggal => Ty::Date,
                Tipe::Pilihan { daftar_kode } => Ty::Choice(list(self, daftar_kode)),
                Tipe::PilihanGanda { daftar_kode } => Ty::Multi(list(self, daftar_kode)),
                Tipe::Rujukan { ke, .. } => Ty::Ref(self.roster(ke, v.span).unwrap_or(usize::MAX)),
                _ => Ty::Opaque,
            };
            self.types.push(ty);
            let roster = v.roster.as_deref().and_then(|r| self.rosters.get(r));
            self.var_rosters.push(roster.copied());
        }
        for r in &m.roster {
            let valid = self
                .vars
                .get(r.label_baris.as_str())
                .is_some_and(|v| m.variabel[*v].roster.as_deref() == Some(&r.kode));
            if !valid {
                self.error(
                    r.span,
                    format!(
                        "Nama baris \"{}\" harus salah satu variabel di roster ini.",
                        r.label_baris
                    ),
                );
            }
        }
        (0..m.variabel.len()).map(|i| self.variable(i)).collect()
    }

    fn variable(&mut self, index: usize) -> Var {
        let v = &self.model.variabel[index];
        let (ty, roster) = (self.types[index], self.var_rosters[index]);
        if v.label.values().all(|l| l.trim().is_empty()) {
            self.error(
                v.span,
                format!("Variabel \"{}\" belum punya label.", v.kode),
            );
        }
        if v.kerahasiaan.is_none() {
            self.error(
                v.span,
                format!(
                    "Tingkat kerahasiaan \"{}\" belum diisi: umum, terbatas, atau rahasia.",
                    v.kode
                ),
            );
        }
        for status in &v.status_khusus {
            if status_label(self.model, status).is_none() {
                self.error(
                    v.span,
                    format!(
                        "Status \"{status}\" belum ada. Tambahkan di bagian variabel: \
                         status {status} \"...\"."
                    ),
                );
            }
        }
        if v.satuan.is_some() && ty != Ty::Num {
            self.error(v.span, "Satuan hanya untuk tipe bulat dan desimal.");
        }
        let filter = match (&v.tipe, ty) {
            (
                Tipe::Rujukan {
                    saring,
                    kecuali_diri,
                    ..
                },
                Ty::Ref(target),
            ) => {
                if *kecuali_diri && roster != Some(target) {
                    self.error(
                        v.span,
                        "\"kecuali diri sendiri\" hanya untuk rujukan ke roster yang sama.",
                    );
                }
                saring
                    .as_ref()
                    .and_then(|e| self.condition(e, Some(target)))
            }
            _ => None,
        };
        let formula = v.rumus.as_ref().and_then(|e| {
            let (formula, found) = self.expr(e, roster)?;
            if found != ty || matches!(ty, Ty::Ref(_) | Ty::Opaque) {
                self.error(
                    e.span,
                    format!(
                        "Rumus ini menghasilkan {}, sedangkan variabelnya bertipe {}.",
                        ty_name(found),
                        v.tipe.nama()
                    ),
                );
            }
            if v.tipe == Tipe::Bulat && has_fraction(e, self) {
                self.error(
                    e.span,
                    "Hasil rumus ini bisa berupa pecahan. Pakai tipe desimal.",
                );
            }
            if uses_duplicate(e) {
                self.error(
                    e.span,
                    "ganda(...) hanya bisa dipakai di rule \"di server\".",
                );
            }
            Some(formula)
        });
        Var {
            roster,
            ty,
            formula,
            question: None,
            filter,
        }
    }

    fn blocks(&mut self, vars: &mut [Var]) -> Vec<Block> {
        let m = self.model;
        let mut listed = HashSet::new();
        let mut blocks = vec![];
        for block in &m.blok {
            let roster = block
                .roster
                .as_deref()
                .and_then(|r| self.roster(r, block.span));
            match (roster, block.cara) {
                (Some(r), Some(Cara::DaftarBaris)) if !listed.insert(r) => self.error(
                    block.span,
                    "Baris roster ini sudah didaftar di blok lain. Pakai \"untuk setiap\".",
                ),
                (Some(r), Some(Cara::TiapBaris)) if !listed.contains(&r) => self.error(
                    block.span,
                    format!(
                        "Blok \"untuk setiap\" harus ditulis setelah blok \"daftar {}\".",
                        m.roster[r].kode
                    ),
                ),
                _ => {}
            }
            if block.pertanyaan.is_empty() {
                self.warning(block.span, "Blok ini belum berisi pertanyaan.");
            }
            let mut questions = vec![];
            for q in &block.pertanyaan {
                if let Some(index) = self.question(q, block, roster, vars) {
                    questions.push(index);
                }
            }
            blocks.push(Block { roster, questions });
        }
        for (index, r) in m.roster.iter().enumerate() {
            if !listed.contains(&index) {
                self.error(
                    r.span,
                    format!("Roster ini perlu satu blok \"daftar {}\".", r.kode),
                );
            }
        }
        for (v, checked) in m.variabel.iter().zip(vars.iter()) {
            if v.rumus.is_none() && checked.question.is_none() {
                self.warning(
                    v.span,
                    format!("Variabel \"{}\" tidak ditanyakan di blok mana pun.", v.kode),
                );
            }
        }
        blocks
    }

    fn question(
        &mut self,
        q: &Pertanyaan,
        block: &Blok,
        roster: Option<usize>,
        vars: &mut [Var],
    ) -> Option<usize> {
        let Some(&index) = self.vars.get(q.variabel.as_str()) else {
            self.error(q.span, format!("Variabel \"{}\" belum ada.", q.variabel));
            return None;
        };
        if vars[index].question.is_some() {
            self.error(
                q.span,
                format!(
                    "Variabel \"{}\" sudah ditanyakan di tempat lain.",
                    q.variabel
                ),
            );
        }
        let v = &self.model.variabel[index];
        if v.rumus.is_some() {
            self.error(q.span, "Variabel hitungan tidak bisa ditanyakan.");
        }
        if v.roster != block.roster {
            let place = match &v.roster {
                Some(r) => format!("blok roster \"{r}\""),
                None => "blok tanpa roster".to_owned(),
            };
            self.error(
                q.span,
                format!("Variabel \"{}\" harus ditanyakan di {place}.", q.variabel),
            );
            return None;
        }
        let cond = q
            .tampil_bila
            .as_ref()
            .and_then(|e| self.condition(e, roster));
        let interview = self.template(&q.teks.wawancara, roster, q.span);
        let own = self.template(
            q.teks.mandiri.as_ref().unwrap_or(&q.teks.wawancara),
            roster,
            q.span,
        );
        vars[index].question = Some(Question {
            required: q.wajib,
            cond,
            interview,
            own,
        });
        Some(index)
    }

    fn rules(&mut self) -> Vec<CheckedRule> {
        let mut rules = vec![];
        for rule in &self.model.rule {
            let roster = match rule.roster.as_deref() {
                Some(name) => match self.roster(name, rule.span) {
                    None => continue,
                    found => found,
                },
                None => None,
            };
            if uses_duplicate(&rule.bila) && rule.waktu != Waktu::Server {
                self.error(
                    rule.bila.span,
                    "ganda(...) membandingkan antardokumen, jadi rule ini harus \"di server\".",
                );
            }
            let cond = self.condition(&rule.bila, roster);
            let message = self.template(&rule.pesan, roster, rule.span);
            let at = self.vars.get(rule.pada.as_str()).copied();
            if at.is_none() {
                self.error(rule.span, format!("Variabel \"{}\" belum ada.", rule.pada));
            }
            if let (Some(cond), Some(at)) = (cond, at) {
                if roster.is_some() && self.var_rosters[at].is_some_and(|r| Some(r) != roster) {
                    self.error(
                        rule.span,
                        "Letak pesan harus di roster yang sama atau di luar roster.",
                    );
                }
                rules.push(CheckedRule {
                    roster,
                    cond,
                    at,
                    message,
                });
            }
        }
        rules
    }

    // ---- skenario uji

    fn tests(&mut self) {
        for test in &self.model.uji {
            for fill in &test.isi {
                self.test_row(fill.baris.as_ref(), fill.span);
                let roster = fill.baris.as_ref().map(|b| b.roster.as_str());
                for (name, value) in &fill.nilai {
                    let Some(index) = self.test_var(name, fill.span) else {
                        continue;
                    };
                    let v = &self.model.variabel[index];
                    if v.roster.as_deref() != roster {
                        self.error(
                            fill.span,
                            format!("Variabel \"{name}\" bukan bagian dari baris ini."),
                        );
                    }
                    if v.rumus.is_some() {
                        self.error(fill.span, format!("\"{name}\" dihitung, tidak bisa diisi."));
                    }
                    self.test_value(index, value, fill.span);
                }
            }
            for expected in &test.harap {
                self.test_row(expected.baris.as_ref(), expected.span);
                let row = expected.baris.as_ref().map(|b| b.roster.as_str());
                match &expected.hal {
                    HalHarap::Rule { kode, .. } => {
                        match self.model.rule.iter().find(|r| r.kode == *kode) {
                            None => {
                                self.error(expected.span, format!("Rule \"{kode}\" belum ada."));
                            }
                            Some(rule) if uses_duplicate(&rule.bila) => self.error(
                                expected.span,
                                "Rule antardokumen hanya berjalan di server, jadi belum bisa diuji di sini.",
                            ),
                            Some(rule) if row.is_some() && rule.roster.as_deref() != row => {
                                self.error(expected.span, format!("Rule {kode} tidak berlaku per baris ini."));
                            }
                            Some(_) => {}
                        }
                    }
                    HalHarap::Pertanyaan { variabel, .. } | HalHarap::Nilai { variabel, .. } => {
                        let Some(index) = self.test_var(variabel, expected.span) else {
                            continue;
                        };
                        if self.model.variabel[index].roster.as_deref() != row {
                            self.error(
                                expected.span,
                                format!("Tulis baris roster yang tepat untuk \"{variabel}\", misalnya: pada art[0]."),
                            );
                        }
                        if let HalHarap::Nilai {
                            sama: Some(value), ..
                        } = &expected.hal
                        {
                            self.test_value(index, value, expected.span);
                        }
                    }
                }
            }
        }
    }

    fn test_row(&mut self, row: Option<&Baris>, span: Span) {
        if let Some(row) = row {
            self.roster(&row.roster, span);
        }
    }

    fn test_var(&mut self, name: &str, span: Span) -> Option<usize> {
        let found = self.vars.get(name).copied();
        if found.is_none() {
            self.error(span, format!("Variabel \"{name}\" belum ada."));
        }
        found
    }

    fn test_value(&mut self, index: usize, value: &NilaiUji, span: Span) {
        let v = &self.model.variabel[index];
        let list = |i: usize| self.model.daftar_kode.get(i);
        let known = |i: usize, code: f64| {
            list(i).is_none_or(|l| l.pilihan.iter().any(|p| p.kode as f64 == code))
        };
        let valid = match (self.types[index], value) {
            (_, NilaiUji::Status(status)) => v.status_khusus.contains(status),
            (Ty::Num, NilaiUji::Angka(n)) => v.tipe != Tipe::Bulat || n.fract() == 0.0,
            (Ty::Choice(i), NilaiUji::Angka(n)) => known(i, *n),
            (Ty::Multi(i), NilaiUji::Ganda(codes)) => codes.iter().all(|c| known(i, *c as f64)),
            (Ty::Text | Ty::Opaque, NilaiUji::Teks(_)) => true,
            (Ty::Date, NilaiUji::Teks(text)) => date::parse(text).is_some(),
            (Ty::Ref(r), NilaiUji::Baris(row)) => self.rosters.get(row.roster.as_str()) == Some(&r),
            _ => false,
        };
        if !valid {
            self.error(
                span,
                format!(
                    "Nilai {} tidak cocok untuk \"{}\" yang bertipe {}.",
                    crate::printer::value_text(value),
                    v.kode,
                    v.tipe.nama()
                ),
            );
        }
    }

    // ---- rumus

    fn condition(&mut self, e: &Expr, scope: Option<usize>) -> Option<CExpr> {
        let (cond, ty) = self.expr(e, scope)?;
        if ty != Ty::Bool {
            self.error(
                e.span,
                format!(
                    "Di sini perlu kondisi ya atau tidak, misalnya umur >= 15, bukan {}.",
                    ty_name(ty)
                ),
            );
            return None;
        }
        Some(cond)
    }

    fn lookup(&mut self, name: &str, scope: Option<usize>, span: Span) -> Option<usize> {
        let Some(&index) = self.vars.get(name) else {
            let hint = closest(name, self.vars.keys().copied())
                .map_or(String::new(), |near| format!(" Maksudnya \"{near}\"?"));
            self.error(span, format!("Variabel \"{name}\" belum ada.{hint}"));
            return None;
        };
        if let Some(roster) = self.var_rosters[index].filter(|r| Some(*r) != scope) {
            let roster = &self.model.roster[roster].kode;
            self.error(
                span,
                format!(
                    "\"{name}\" berbeda di setiap baris {roster}. Di sini pakai \
                     jumlah({roster} di mana ...)."
                ),
            );
            return None;
        }
        Some(index)
    }

    fn field(
        &mut self,
        reference: &str,
        name: &str,
        scope: Option<usize>,
        span: Span,
    ) -> Option<(usize, usize)> {
        let from = self.lookup(reference, scope, span)?;
        let Ty::Ref(target) = self.types[from] else {
            self.error(
                span,
                format!("Tanda titik hanya untuk variabel rujukan; \"{reference}\" bukan rujukan."),
            );
            return None;
        };
        let field = self.vars.get(name).copied();
        match field {
            Some(field) if self.var_rosters[field] == Some(target) => Some((from, field)),
            _ => {
                self.error(
                    span,
                    format!("\"{name}\" bukan variabel di roster yang dirujuk \"{reference}\"."),
                );
                None
            }
        }
    }

    fn expr(&mut self, e: &Expr, scope: Option<usize>) -> Option<(CExpr, Ty)> {
        Some(match &e.kind {
            Kind::Num(n) => (CExpr::Num(*n), Ty::Num),
            Kind::Text(text) => (CExpr::Text(text.clone()), Ty::Text),
            Kind::Date(text) => match date::parse(text) {
                Some(day) => (CExpr::Date(day), Ty::Date),
                None => {
                    self.error(
                        e.span,
                        format!("\"{text}\" bukan tanggal. Tulis seperti \"2026-12-31\"."),
                    );
                    return None;
                }
            },
            Kind::Var(name) => {
                let index = self.lookup(name, scope, e.span)?;
                (CExpr::Var(index), self.types[index])
            }
            Kind::Field(reference, name) => {
                let (from, field) = self.field(reference, name, scope, e.span)?;
                (CExpr::Field(from, field), self.types[field])
            }
            Kind::Not(inner) => (
                CExpr::Not(Box::new(self.condition(inner, scope)?)),
                Ty::Bool,
            ),
            Kind::Neg(inner) => {
                let (value, ty) = self.expr(inner, scope)?;
                self.expect(ty, Ty::Num, inner.span)?;
                (CExpr::Neg(Box::new(value)), Ty::Num)
            }
            Kind::Bin(op, left, right) => return self.binary(e, *op, left, right, scope),
            Kind::Count(name, cond) => {
                let roster = self.roster(name, e.span)?;
                let cond = match cond {
                    Some(cond) => Some(Box::new(self.condition(cond, Some(roster))?)),
                    None => None,
                };
                (CExpr::Count(roster, cond), Ty::Num)
            }
            Kind::Call(func, arg) => {
                let (value, ty) = self.expr(arg, scope)?;
                match func {
                    Func::Length => {
                        self.expect(ty, Ty::Text, arg.span)?;
                        (CExpr::Length(Box::new(value)), Ty::Num)
                    }
                    Func::Duplicate | Func::Filled if !matches!(value, CExpr::Var(_)) => {
                        self.error(
                            arg.span,
                            format!("{}(...) perlu satu variabel.", func.text()),
                        );
                        return None;
                    }
                    Func::Duplicate => {
                        let CExpr::Var(var) = value else { return None };
                        (CExpr::Duplicate(var), Ty::Bool)
                    }
                    Func::Filled => (CExpr::Filled(Box::new(value)), Ty::Bool),
                }
            }
        })
    }

    fn expect(&mut self, found: Ty, wanted: Ty, span: Span) -> Option<()> {
        if found == wanted {
            return Some(());
        }
        self.error(
            span,
            format!(
                "Di sini perlu {}, bukan {}.",
                ty_name(wanted),
                ty_name(found)
            ),
        );
        None
    }

    fn binary(
        &mut self,
        e: &Expr,
        op: Op,
        left: &Expr,
        right: &Expr,
        scope: Option<usize>,
    ) -> Option<(CExpr, Ty)> {
        if matches!(op, Op::And | Op::Or) {
            // Keduanya diperiksa supaya semua masalah terlihat sekaligus.
            let (l, r) = (self.condition(left, scope), self.condition(right, scope));
            return Some((CExpr::Bin(op, Box::new(l?), Box::new(r?)), Ty::Bool));
        }
        let (l, r) = (self.expr(left, scope), self.expr(right, scope));
        let ((l, lt), (r, rt)) = (l?, r?);
        let ty = match (op, lt, rt) {
            (Op::Add | Op::Sub | Op::Mul | Op::Div, Ty::Num, Ty::Num) => Ty::Num,
            // Selisih hari.
            (Op::Sub, Ty::Date, Ty::Date) => Ty::Num,
            (Op::Has, Ty::Multi(list), Ty::Num) => {
                self.known_code(list, right)?;
                Ty::Bool
            }
            (Op::Eq | Op::Ne, Ty::Text, Ty::Text) => Ty::Bool,
            (Op::Eq | Op::Ne, Ty::Ref(a), Ty::Ref(b)) if a == b => Ty::Bool,
            (Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge, _, _) => match (lt, rt) {
                (Ty::Num, Ty::Num) | (Ty::Date, Ty::Date) => Ty::Bool,
                (Ty::Choice(a), Ty::Choice(b)) if a == b => Ty::Bool,
                (Ty::Choice(list), Ty::Num) => {
                    self.known_code(list, right)?;
                    Ty::Bool
                }
                (Ty::Num, Ty::Choice(list)) => {
                    self.known_code(list, left)?;
                    Ty::Bool
                }
                _ => return self.mismatch(e, op, lt, rt),
            },
            _ => return self.mismatch(e, op, lt, rt),
        };
        Some((CExpr::Bin(op, Box::new(l), Box::new(r)), ty))
    }

    fn mismatch<T>(&mut self, e: &Expr, op: Op, left: Ty, right: Ty) -> Option<T> {
        self.error(
            e.span,
            format!(
                "\"{}\" tidak bisa dipakai antara {} dan {}.",
                op.text(),
                ty_name(left),
                ty_name(right)
            ),
        );
        None
    }

    /// Pilihan hanya boleh dibandingkan dengan kode yang ada di daftarnya.
    fn known_code(&mut self, list: usize, e: &Expr) -> Option<()> {
        let list = self.model.daftar_kode.get(list)?;
        let code = match &e.kind {
            Kind::Num(n) => *n,
            Kind::Neg(inner) => match inner.kind {
                Kind::Num(n) => -n,
                _ => f64::NAN,
            },
            _ => f64::NAN,
        };
        if list.pilihan.iter().any(|p| p.kode as f64 == code) {
            return Some(());
        }
        self.error(
            e.span,
            format!("Bukan kode yang ada di daftar \"{}\".", list.kode),
        );
        None
    }

    // ---- teks berisi {variabel}

    fn template(&mut self, text: &Teks, scope: Option<usize>, span: Span) -> Template {
        let text = text.get(&self.model.bahasa).map_or("", String::as_str);
        let mut segments = vec![];
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                segments.push(Segment::Text(rest[..open].to_owned()));
            }
            let Some(length) = rest[open..].find('}') else {
                self.error(span, "Tanda { di teks ini belum ditutup dengan }.");
                return segments;
            };
            let name = rest[open + 1..open + length].trim();
            rest = &rest[open + length + 1..];
            if name == "urutan" {
                if scope.is_none() {
                    self.error(span, "{urutan} hanya berlaku di dalam roster.");
                }
                segments.push(Segment::Position);
            } else if let Some((reference, field)) = name.split_once('.') {
                if let Some((from, field)) = self.field(reference, field, scope, span) {
                    segments.push(Segment::Field(from, field));
                }
            } else if let Some(index) = self.lookup(name, scope, span) {
                segments.push(Segment::Var(index));
            }
        }
        if !rest.is_empty() {
            segments.push(Segment::Text(rest.to_owned()));
        }
        segments
    }

    // ---- urutan hitung

    fn order(&mut self, vars: &[Var]) -> Vec<usize> {
        let deps: Vec<BTreeSet<usize>> = vars
            .iter()
            .map(|v| {
                let mut deps = BTreeSet::new();
                let cond = v.question.as_ref().and_then(|q| q.cond.as_ref());
                for e in [v.formula.as_ref(), v.filter.as_ref(), cond]
                    .into_iter()
                    .flatten()
                {
                    collect(e, &mut deps);
                }
                deps
            })
            .collect();
        let mut waiting: Vec<usize> = deps.iter().map(BTreeSet::len).collect();
        let mut users: Vec<Vec<usize>> = vec![vec![]; vars.len()];
        for (index, deps) in deps.iter().enumerate() {
            for dep in deps {
                users[*dep].push(index);
            }
        }
        let mut order: Vec<usize> = (0..vars.len()).filter(|i| waiting[*i] == 0).collect();
        let mut next = 0;
        while next < order.len() {
            for &user in &users[order[next]] {
                waiting[user] -= 1;
                if waiting[user] == 0 {
                    order.push(user);
                }
            }
            next += 1;
        }
        if let Some(start) = (0..vars.len()).find(|i| waiting[*i] > 0) {
            // Setiap yang tersisa punya dasar yang juga tersisa, jadi telusuran pasti berputar.
            let mut path = vec![start];
            let cycle = loop {
                let last = path[path.len() - 1];
                let Some(&dep) = deps[last].iter().find(|d| waiting[**d] > 0) else {
                    break path;
                };
                if let Some(at) = path.iter().position(|p| *p == dep) {
                    path.push(dep);
                    break path.split_off(at);
                }
                path.push(dep);
            };
            let names: Vec<&str> = cycle
                .iter()
                .map(|i| self.model.variabel[*i].kode.as_str())
                .collect();
            self.error(
                self.model.variabel[cycle[0]].span,
                format!("Rujukan melingkar: {}.", names.join(" → ")),
            );
        }
        order
    }
}

fn collect(e: &CExpr, deps: &mut BTreeSet<usize>) {
    match e {
        CExpr::Var(index) => {
            deps.insert(*index);
        }
        CExpr::Field(from, field) => {
            deps.extend([*from, *field]);
        }
        CExpr::Not(inner) | CExpr::Neg(inner) | CExpr::Length(inner) | CExpr::Filled(inner) => {
            collect(inner, deps);
        }
        CExpr::Bin(_, left, right) => {
            collect(left, deps);
            collect(right, deps);
        }
        CExpr::Count(_, Some(cond)) => collect(cond, deps),
        CExpr::Count(_, None)
        | CExpr::Num(_)
        | CExpr::Text(_)
        | CExpr::Date(_)
        | CExpr::Duplicate(_) => {}
    }
}

fn any(e: &Expr, test: &mut impl FnMut(&Expr) -> bool) -> bool {
    test(e)
        || match &e.kind {
            Kind::Not(inner) | Kind::Neg(inner) | Kind::Call(_, inner) => any(inner, test),
            Kind::Count(_, Some(inner)) => any(inner, test),
            Kind::Bin(_, left, right) => any(left, test) || any(right, test),
            _ => false,
        }
}

fn uses_duplicate(e: &Expr) -> bool {
    any(e, &mut |e| matches!(e.kind, Kind::Call(Func::Duplicate, _)))
}

/// Hanya bagian yang membentuk nilai; kondisi di dalam jumlah(...) selalu menghasilkan bulat.
fn has_fraction(e: &Expr, c: &Checker) -> bool {
    let decimal = |name: &str| {
        c.vars
            .get(name)
            .is_some_and(|v| c.model.variabel[*v].tipe == Tipe::Desimal)
    };
    match &e.kind {
        Kind::Num(n) => n.fract() != 0.0,
        Kind::Var(name) | Kind::Field(_, name) => decimal(name),
        Kind::Neg(inner) => has_fraction(inner, c),
        Kind::Bin(Op::Div, ..) => true,
        Kind::Bin(_, left, right) => has_fraction(left, c) || has_fraction(right, c),
        _ => false,
    }
}

fn ty_name(ty: Ty) -> &'static str {
    match ty {
        Ty::Num => "bilangan",
        Ty::Text => "teks",
        Ty::Date => "tanggal",
        Ty::Bool => "kondisi ya atau tidak",
        Ty::Choice(_) => "pilihan",
        Ty::Multi(_) => "pilihan ganda",
        Ty::Ref(_) => "rujukan",
        Ty::Opaque => "berkas atau lokasi",
    }
}

pub(crate) fn status_label(model: &Kuesioner, status: &str) -> Option<String> {
    let builtin = STATUS_BAWAAN.iter().find(|(name, _)| *name == status);
    builtin.map(|(_, label)| (*label).to_owned()).or_else(|| {
        let custom = model.status.iter().find(|s| s.kode == status)?;
        Some(custom.label.get(&model.bahasa).cloned().unwrap_or_default())
    })
}

/// Nama yang paling mirip, untuk saran salah ketik.
fn closest<'n>(name: &str, names: impl Iterator<Item = &'n str>) -> Option<&'n str> {
    names
        .map(|n| (distance(name, n), n))
        .filter(|(d, _)| *d <= 2 && *d < name.len())
        .min()
        .map(|(_, n)| n)
}

fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let cost = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}
