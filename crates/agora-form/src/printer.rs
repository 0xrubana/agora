//! Menulis kuesioner kembali ke bentuk teks. Komentar tidak ikut, karena tidak disimpan di JSON.

use std::fmt::Write;

use crate::diag::Tingkat;
use crate::expr::quote;
use crate::model::*;

pub fn print(form: &Kuesioner) -> String {
    let mut out = String::new();
    let p = Printer {
        language: &form.bahasa,
    };
    // Menulis ke String tidak pernah gagal.
    let _ = p.form(&mut out, form);
    out
}

struct Printer<'a> {
    language: &'a str,
}

impl Printer<'_> {
    fn text(&self, text: &Teks) -> String {
        quote(text.get(self.language).map_or("", String::as_str))
    }

    fn form(&self, out: &mut String, form: &Kuesioner) -> std::fmt::Result {
        writeln!(out, "kuesioner {} versi {} {{", form.kode, form.versi)?;
        writeln!(out, "  bahasa {}", form.bahasa)?;
        if !form.judul.is_empty() {
            writeln!(out, "  judul {}", self.text(&form.judul))?;
        }
        writeln!(out, "\n  variabel {{")?;
        for list in &form.daftar_kode {
            write!(out, "    kode {} {{", list.kode)?;
            for choice in &list.pilihan {
                write!(out, " {} {}", choice.kode, self.text(&choice.label))?;
            }
            writeln!(out, " }}")?;
        }
        for status in &form.status {
            writeln!(
                out,
                "    status {} {}",
                status.kode,
                self.text(&status.label)
            )?;
        }
        let mut open: Option<&str> = None;
        for variable in &form.variabel {
            let roster = variable.roster.as_deref();
            if roster != open {
                if open.is_some() {
                    writeln!(out, "    }}")?;
                }
                if let Some(roster) = form.roster.iter().find(|r| Some(r.kode.as_str()) == roster) {
                    let label = self.text(&roster.label);
                    write!(
                        out,
                        "    roster {} {label} label {}",
                        roster.kode, roster.label_baris
                    )?;
                    if roster.id != format!("r_{}", roster.kode) {
                        write!(out, " id {}", roster.id)?;
                    }
                    writeln!(out, " {{")?;
                    if let Some(concept) = &roster.konsep {
                        writeln!(out, "      konsep {}", self.text(concept))?;
                    }
                }
                open = roster;
            }
            let indent = if open.is_some() { "      " } else { "    " };
            self.variable(out, indent, variable)?;
        }
        if open.is_some() {
            writeln!(out, "    }}")?;
        }
        writeln!(out, "  }}")?;
        for block in &form.blok {
            self.block(out, block)?;
        }
        let mut rules = form.rule.iter().peekable();
        while let Some(first) = rules.next() {
            match &first.roster {
                Some(roster) => writeln!(out, "\n  rule untuk {roster} {{")?,
                None => writeln!(out, "\n  rule {{")?,
            }
            self.rule(out, first)?;
            while let Some(rule) = rules.next_if(|r| r.roster == first.roster) {
                self.rule(out, rule)?;
            }
            writeln!(out, "  }}")?;
        }
        for test in &form.uji {
            self.test(out, test)?;
        }
        writeln!(out, "}}")
    }

    fn variable(&self, out: &mut String, indent: &str, v: &Variabel) -> std::fmt::Result {
        write!(out, "{indent}{} {}", v.kode, v.tipe.nama())?;
        match &v.tipe {
            Tipe::Pilihan { daftar_kode } | Tipe::PilihanGanda { daftar_kode } => {
                write!(out, " {daftar_kode}")?;
            }
            Tipe::Rujukan {
                ke,
                saring,
                kecuali_diri,
            } => {
                write!(out, " ke {ke}")?;
                if let Some(filter) = saring {
                    write!(out, " di mana {filter}")?;
                }
                if *kecuali_diri {
                    write!(out, " kecuali diri sendiri")?;
                }
            }
            _ => {}
        }
        if let Some(unit) = &v.satuan {
            write!(out, " satuan {}", quote(unit))?;
        }
        if !v.label.is_empty() {
            write!(out, " {}", self.text(&v.label))?;
        }
        match v.kerahasiaan {
            Some(Kerahasiaan::Umum) => write!(out, " umum")?,
            Some(Kerahasiaan::Terbatas) => write!(out, " terbatas")?,
            Some(Kerahasiaan::Rahasia) => write!(out, " rahasia")?,
            None => {}
        }
        if !v.status_khusus.is_empty() {
            write!(out, " boleh {}", v.status_khusus.join(", "))?;
        }
        if v.id != format!("v_{}", v.kode) {
            write!(out, " id {}", v.id)?;
        }
        if let Some(concept) = &v.konsep {
            write!(out, "\n{indent}  konsep {}", self.text(concept))?;
        }
        if let Some(formula) = &v.rumus {
            write!(out, "\n{indent}  = {formula}")?;
        }
        writeln!(out)
    }

    fn block(&self, out: &mut String, block: &Blok) -> std::fmt::Result {
        write!(out, "\n  blok {} {}", block.kode, self.text(&block.judul))?;
        match (&block.roster, block.cara) {
            (Some(roster), Some(Cara::DaftarBaris)) => write!(out, " daftar {roster}")?,
            (Some(roster), _) => write!(out, " untuk setiap {roster}")?,
            _ => {}
        }
        writeln!(out, " {{")?;
        for q in &block.pertanyaan {
            write!(out, "    {} {}", q.variabel, self.text(&q.teks.wawancara))?;
            if q.wajib {
                write!(out, " wajib")?;
            }
            if let Some(cond) = &q.tampil_bila {
                write!(out, " jika {cond}")?;
            }
            if let Some(own) = &q.teks.mandiri {
                write!(out, "\n      mandiri {}", self.text(own))?;
            }
            writeln!(out)?;
        }
        writeln!(out, "  }}")
    }

    fn rule(&self, out: &mut String, rule: &Rule) -> std::fmt::Result {
        let level = match rule.tingkat {
            Tingkat::Galat => "galat",
            Tingkat::Peringatan => "peringatan",
            Tingkat::Info => "info",
        };
        let time = match rule.waktu {
            Waktu::Mengisi => "saat mengisi",
            Waktu::Kirim => "saat kirim",
            Waktu::Server => "di server",
        };
        write!(
            out,
            "    {} {level} {}\n      pada {} {time}",
            rule.kode, rule.bila, rule.pada
        )?;
        if rule.minta_alasan {
            write!(out, " minta alasan")?;
        }
        write!(out, "\n      {}", self.text(&rule.pesan))?;
        if let Some(name) = &rule.nama {
            write!(out, "\n      nama {}", quote(name))?;
        }
        writeln!(out)
    }

    fn test(&self, out: &mut String, test: &Uji) -> std::fmt::Result {
        writeln!(out, "\n  uji {} {{", quote(&test.nama))?;
        for fill in &test.isi {
            write!(out, "    isi ")?;
            if let Some(row) = &fill.baris {
                write!(out, "{} ", row_text(row))?;
            }
            let values: Vec<String> = fill
                .nilai
                .iter()
                .map(|(name, value)| format!("{name} {}", value_text(value)))
                .collect();
            writeln!(out, "{{ {} }}", values.join(", "))?;
        }
        for expected in &test.harap {
            write!(out, "    harap {}", expectation_text(&expected.hal))?;
            if let Some(row) = &expected.baris {
                write!(out, " pada {}", row_text(row))?;
            }
            writeln!(out)?;
        }
        writeln!(out, "  }}")
    }
}

pub fn row_text(row: &Baris) -> String {
    format!("{}[{}]", row.roster, row.urutan)
}

pub fn value_text(value: &NilaiUji) -> String {
    match value {
        NilaiUji::Angka(n) => n.to_string(),
        NilaiUji::Teks(text) => quote(text),
        NilaiUji::Ganda(codes) => {
            let codes: Vec<String> = codes.iter().map(i64::to_string).collect();
            format!("[{}]", codes.join(", "))
        }
        NilaiUji::Status(status) => status.clone(),
        NilaiUji::Baris(row) => row_text(row),
    }
}

fn expectation_text(expected: &HalHarap) -> String {
    match expected {
        HalHarap::Rule { kode, muncul: true } => kode.clone(),
        HalHarap::Rule { kode, .. } => format!("tanpa {kode}"),
        HalHarap::Pertanyaan {
            variabel,
            tampil: true,
        } => format!("tampil {variabel}"),
        HalHarap::Pertanyaan { variabel, .. } => format!("sembunyi {variabel}"),
        HalHarap::Nilai { variabel, sama } => format!(
            "{variabel} = {}",
            sama.as_ref()
                .map_or("belum_diketahui".to_owned(), value_text)
        ),
    }
}
