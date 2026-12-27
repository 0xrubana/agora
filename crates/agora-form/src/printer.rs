//! Writes a questionnaire back to its text form. Comments are lost because JSON does not store
//! them.

use std::fmt::Write;

use crate::diag::Level;
use crate::expr::quote;
use crate::model::*;

pub fn print(form: &Questionnaire) -> String {
    let mut out = String::new();
    let p = Printer {
        language: &form.language,
    };
    // Writing to a String never fails.
    let _ = p.form(&mut out, form);
    out
}

struct Printer<'a> {
    language: &'a str,
}

impl Printer<'_> {
    fn text(&self, text: &Text) -> String {
        quote(text.get(self.language).map_or("", String::as_str))
    }

    fn form(&self, out: &mut String, form: &Questionnaire) -> std::fmt::Result {
        writeln!(out, "kuesioner {} versi {} {{", form.code, form.version)?;
        writeln!(out, "  bahasa {}", form.language)?;
        if !form.title.is_empty() {
            writeln!(out, "  judul {}", self.text(&form.title))?;
        }
        writeln!(out, "\n  variabel {{")?;
        for list in &form.code_lists {
            write!(out, "    kode {} {{", list.code)?;
            for choice in &list.options {
                write!(out, " {} {}", choice.code, self.text(&choice.label))?;
            }
            writeln!(out, " }}")?;
        }
        for status in &form.status {
            writeln!(
                out,
                "    status {} {}",
                status.code,
                self.text(&status.label)
            )?;
        }
        let mut open: Option<&str> = None;
        for variable in &form.variables {
            let roster = variable.roster.as_deref();
            if roster != open {
                if open.is_some() {
                    writeln!(out, "    }}")?;
                }
                if let Some(roster) = form.roster.iter().find(|r| Some(r.code.as_str()) == roster) {
                    let label = self.text(&roster.label);
                    write!(
                        out,
                        "    roster {} {label} label {}",
                        roster.code, roster.row_label
                    )?;
                    if roster.id != format!("r_{}", roster.code) {
                        write!(out, " id {}", roster.id)?;
                    }
                    writeln!(out, " {{")?;
                    if let Some(concept) = &roster.concept {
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
        for block in &form.blocks {
            self.block(out, block)?;
        }
        let mut rules = form.rules.iter().peekable();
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
        for test in &form.scenarios {
            self.test(out, test)?;
        }
        writeln!(out, "}}")
    }

    fn variable(&self, out: &mut String, indent: &str, v: &Variable) -> std::fmt::Result {
        write!(out, "{indent}{} {}", v.code, v.data_type.name())?;
        match &v.data_type {
            DataType::Choice { code_list } | DataType::MultipleChoice { code_list } => {
                write!(out, " {code_list}")?;
            }
            DataType::Reference {
                to_roster,
                filter,
                exclude_self,
            } => {
                write!(out, " ke {to_roster}")?;
                if let Some(filter) = filter {
                    write!(out, " di mana {filter}")?;
                }
                if *exclude_self {
                    write!(out, " kecuali diri sendiri")?;
                }
            }
            _ => {}
        }
        if let Some(width) = v.width {
            write!(out, " lebar {width}")?;
            if let Some(decimals) = v.decimals {
                write!(out, ",{decimals}")?;
            }
        }
        if let Some(min) = v.min {
            write!(out, " min {min}")?;
        }
        if let Some(max) = v.max {
            write!(out, " maks {max}")?;
        }
        if let Some(unit) = &v.unit {
            write!(out, " satuan {}", quote(unit))?;
        }
        if !v.label.is_empty() {
            write!(out, " {}", self.text(&v.label))?;
        }
        match v.confidentiality {
            Some(Confidentiality::Public) => write!(out, " umum")?,
            Some(Confidentiality::Restricted) => write!(out, " terbatas")?,
            Some(Confidentiality::Confidential) => write!(out, " rahasia")?,
            None => {}
        }
        if !v.special_statuses.is_empty() {
            write!(out, " boleh {}", v.special_statuses.join(", "))?;
        }
        if v.id != format!("v_{}", v.code) {
            write!(out, " id {}", v.id)?;
        }
        if let Some(concept) = &v.concept {
            write!(out, "\n{indent}  konsep {}", self.text(concept))?;
        }
        if let Some(formula) = &v.formula {
            write!(out, "\n{indent}  = {formula}")?;
        }
        writeln!(out)
    }

    fn block(&self, out: &mut String, block: &Block) -> std::fmt::Result {
        write!(out, "\n  blok {} {}", block.code, self.text(&block.title))?;
        match (&block.roster, block.block_mode) {
            (Some(roster), Some(BlockMode::ListRows)) => write!(out, " daftar {roster}")?,
            (Some(roster), _) => write!(out, " untuk setiap {roster}")?,
            _ => {}
        }
        if block.roster.is_some() && block.fill_order == FillOrder::Parallel {
            write!(out, " paralel")?;
        }
        writeln!(out, " {{")?;
        for q in &block.questions {
            write!(out, "    {} {}", q.variable, self.text(&q.text.interview))?;
            if q.required {
                write!(out, " wajib")?;
            }
            if let Some(cond) = &q.visible_if {
                write!(out, " jika {cond}")?;
            }
            if let Some(own) = &q.text.self_completion {
                write!(out, "\n      mandiri {}", self.text(own))?;
            }
            writeln!(out)?;
        }
        writeln!(out, "  }}")
    }

    fn rule(&self, out: &mut String, rule: &Rule) -> std::fmt::Result {
        let level = match rule.level {
            Level::Error => "galat",
            Level::Warning => "peringatan",
            Level::Info => "info",
        };
        let time = match rule.when {
            RuleTiming::Filling => "saat mengisi",
            RuleTiming::Submit => "saat kirim",
            RuleTiming::Server => "di server",
        };
        write!(
            out,
            "    {} {level} {}\n      pada {} {time}",
            rule.code, rule.condition, rule.anchor
        )?;
        if rule.ask_reason {
            write!(out, " minta alasan")?;
        }
        write!(out, "\n      {}", self.text(&rule.message))?;
        if let Some(name) = &rule.name {
            write!(out, "\n      nama {}", quote(name))?;
        }
        writeln!(out)
    }

    fn test(&self, out: &mut String, test: &Scenario) -> std::fmt::Result {
        writeln!(out, "\n  uji {} {{", quote(&test.name))?;
        for fill in &test.fills {
            write!(out, "    isi ")?;
            if let Some(row) = &fill.row {
                write!(out, "{} ", row_text(row))?;
            }
            let values: Vec<String> = fill
                .values
                .iter()
                .map(|(name, value)| format!("{name} {}", value_text(value)))
                .collect();
            writeln!(out, "{{ {} }}", values.join(", "))?;
        }
        for expected in &test.expect {
            write!(out, "    harap {}", expectation_text(&expected.expected))?;
            if let Some(row) = &expected.row {
                write!(out, " pada {}", row_text(row))?;
            }
            writeln!(out)?;
        }
        writeln!(out, "  }}")
    }
}

pub fn row_text(row: &Row) -> String {
    format!("{}[{}]", row.roster, row.index)
}

pub fn value_text(value: &ScenarioValue) -> String {
    match value {
        ScenarioValue::Number(n) => n.to_string(),
        ScenarioValue::Text(text) => quote(text),
        ScenarioValue::Multi(codes) => {
            let codes: Vec<String> = codes.iter().map(i64::to_string).collect();
            format!("[{}]", codes.join(", "))
        }
        ScenarioValue::Status(status) => status.clone(),
        ScenarioValue::Row(row) => row_text(row),
    }
}

fn expectation_text(expected: &Expected) -> String {
    match expected {
        Expected::Rule {
            code,
            triggered: true,
        } => code.clone(),
        Expected::Rule { code, .. } => format!("tanpa {code}"),
        Expected::Question {
            variable,
            visible: true,
        } => format!("tampil {variable}"),
        Expected::Question { variable, .. } => format!("sembunyi {variable}"),
        Expected::Value { variable, equals } => format!(
            "{variable} = {}",
            equals
                .as_ref()
                .map_or("belum_diketahui".to_owned(), value_text)
        ),
    }
}
