//! Parts used only by the server: cross-document rules and export-ready values.

use std::collections::HashSet;

use serde_json::Value;

use crate::check::{CExpr, Form, Ty};
use crate::eval::{Answer, Answers, Eval, V, Val};
use crate::model::RuleTiming;
use crate::view::{Message, messages};

/// Position of one answer: (variable ID, row key).
pub type AnswerPlace = (String, Option<String>);

/// IDs of variables checked with `ganda(...)`.
pub fn duplicate_variables(form: &Form) -> Vec<String> {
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
    let id = |var: usize| form.model.variables[var].id.clone();
    found.into_iter().map(id).collect()
}

/// Triggered "di server" rules. `duplicates` holds answers that also exist in other documents.
pub fn server_messages(
    form: &Form,
    answers: &Answers,
    multi: &HashSet<AnswerPlace>,
) -> Vec<Message> {
    let eval = Eval::with_duplicates(form, answers, Some(multi));
    let mut found = messages(&eval, true);
    found.retain(|m| m.when == RuleTiming::Server);
    found
}

/// Value of one variable in one row, after visibility conditions are applied.
#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    Empty,
    NotApplicable,
    /// Special status, for example `tidak_tahu`.
    Status(String),
    Number(f64),
    /// Text, and dates in the form `2026-12-31`.
    Text(String),
    Multi(Vec<i64>),
    /// Number of the referenced roster row, starting at 1.
    Row(usize),
    /// Locations and files, as sent by whoever filled them in.
    Other(Value),
}

/// Every value, in the order of `form.model.variables`, then per roster row.
pub fn cells(form: &Form, answers: &Answers) -> Vec<Vec<CellValue>> {
    let eval = Eval::new(form, answers);
    let cell = |var: usize, row: usize| {
        let raw = eval.answer(var, row);
        match &eval.vals[var][row] {
            Val::Unanswered => CellValue::Empty,
            Val::NotApplicable => CellValue::NotApplicable,
            Val::Unknown => match raw {
                Some(Answer::Status(status)) => CellValue::Status(status.clone()),
                _ => CellValue::Empty,
            },
            Val::Known(v) => match (v, raw) {
                (V::Num(n), _) => CellValue::Number(*n),
                (V::Bool(b), _) => CellValue::Number(f64::from(u8::from(*b))),
                (V::Text(text), _) => CellValue::Text(text.to_string()),
                (V::Multi(codes), _) => CellValue::Multi(codes.clone()),
                (V::Row(row), _) => CellValue::Row(row + 1),
                (_, Some(Answer::Value(Value::String(text)))) => CellValue::Text(text.clone()),
                (_, Some(Answer::Value(value))) => CellValue::Other(value.clone()),
                _ => CellValue::Empty,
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

/// Whether this variable is a choice with a code list; returns the position of that list.
pub fn code_list(form: &Form, var: usize) -> Option<usize> {
    match form.vars[var].ty {
        Ty::Choice(list) | Ty::Multi(list) => Some(list),
        _ => None,
    }
}
