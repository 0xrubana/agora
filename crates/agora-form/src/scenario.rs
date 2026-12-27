//! Runs the `uji` scenarios stored with the questionnaire.

use serde::Serialize;
use serde_json::json;

use crate::check::{Form, Ty};
use crate::date;
use crate::eval::{Answer, AnswerRow, Answers, Eval, Show, V};
use crate::model::{Expected, Row, Scenario, ScenarioValue};
use crate::printer::{row_text, value_text};
use crate::view::same;

#[derive(Clone, Debug, Serialize)]
pub struct ScenarioResult {
    pub name: String,
    pub passed: bool,
    pub problems: Vec<String>,
}

pub fn run(form: &Form) -> Vec<ScenarioResult> {
    form.model
        .scenarios
        .iter()
        .map(|test| {
            let problems = run_one(form, test);
            ScenarioResult {
                name: test.name.clone(),
                passed: problems.is_empty(),
                problems,
            }
        })
        .collect()
}

fn var(form: &Form, code: &str) -> usize {
    let vars = &form.model.variables;
    vars.iter()
        .position(|v| v.code == code)
        .expect("scenario codes were checked")
}

fn answers(form: &Form, test: &Scenario) -> Answers {
    let mut answers = Answers::default();
    for fill in &test.fills {
        let values = match &fill.row {
            None => &mut answers.values,
            Some(at) => {
                let roster = form.model.roster.iter().find(|r| r.code == at.roster);
                let id = roster.expect("scenario rosters were checked").id.clone();
                let rows = answers.rows.entry(id).or_default();
                // Skipped rows still exist, but are empty.
                for index in rows.len()..=at.index {
                    rows.push(AnswerRow {
                        key: index.to_string(),
                        ..Default::default()
                    });
                }
                &mut rows[at.index].values
            }
        };
        for (code, value) in &fill.values {
            let id = form.model.variables[var(form, code)].id.clone();
            values.insert(
                id,
                match value {
                    // Choices and integers are written without decimals.
                    ScenarioValue::Number(n) if n.fract() == 0.0 => Answer::Value(json!(*n as i64)),
                    ScenarioValue::Number(n) => Answer::Value(json!(n)),
                    ScenarioValue::Text(text) => Answer::Value(json!(text)),
                    ScenarioValue::Multi(codes) => Answer::Value(json!(codes)),
                    ScenarioValue::Row(row) => Answer::Value(json!(row.index.to_string())),
                    ScenarioValue::Status(status) => Answer::Status(status.clone()),
                },
            );
        }
    }
    answers
}

fn run_one(form: &Form, test: &Scenario) -> Vec<String> {
    let answers = answers(form, test);
    let eval = Eval::new(form, &answers);
    let mut problems = vec![];
    // An answer that cannot be read means the scenario itself is wrong.
    for (var, row, text) in &eval.problems {
        let v = &form.model.variables[*var];
        let at = v.roster.as_ref().map(|r| format!(" at {r}[{row}]"));
        problems.push(format!(
            "Setting {}{}: {text}",
            v.code,
            at.unwrap_or_default()
        ));
    }
    for expected in &test.expect {
        let row = expected.row.as_ref().map(|b| b.index);
        let at = |row: &Option<Row>| {
            row.as_ref()
                .map_or(String::new(), |r| format!(" at {}", row_text(r)))
        };
        let at = at(&expected.row);
        match &expected.expected {
            Expected::Rule { code, triggered } => {
                let fired = eval.fired.iter().any(|f| {
                    form.model.rules[f.rule].code == *code && row.is_none_or(|row| row == f.row)
                });
                if fired != *triggered {
                    let found = if fired {
                        "triggered"
                    } else {
                        "did not trigger"
                    };
                    problems.push(format!("{code} {found}{at}."));
                }
            }
            Expected::Question { variable, visible } => {
                let index = var(form, variable);
                let shown = eval.shown[index].get(row.unwrap_or(0));
                let shown = shown.is_some_and(|s| *s != Show::Hidden);
                if shown != *visible {
                    let found = if shown { "is shown" } else { "is not shown" };
                    problems.push(format!("{variable} {found}{at}."));
                }
            }
            Expected::Value { variable, equals } => {
                let index = var(form, variable);
                let row = row.unwrap_or(0);
                let Some(found) = eval.vals[index].get(row) else {
                    problems.push(format!("Row{at} does not exist."));
                    continue;
                };
                let wanted = match equals {
                    // Special status: comparing with the answer is enough.
                    Some(ScenarioValue::Status(status)) => {
                        if eval.answer(index, row) != Some(&Answer::Status(status.clone())) {
                            problems.push(format!("{variable} is not {status}{at}."));
                        }
                        continue;
                    }
                    Some(value) => expected_value(form, index, value),
                    None => None,
                };
                if !same(found, wanted.as_ref()) {
                    let wanted = equals
                        .as_ref()
                        .map_or("not known yet".to_owned(), value_text);
                    let found = match found {
                        crate::eval::Val::Known(_) => eval.display(index, row),
                        _ => "not known yet".to_owned(),
                    };
                    problems.push(format!(
                        "{variable}{at} should be {wanted}, but is {found}."
                    ));
                }
            }
        }
    }
    problems
}

fn expected_value(form: &Form, var: usize, value: &ScenarioValue) -> Option<V> {
    Some(match value {
        ScenarioValue::Number(n) => V::Num(*n),
        ScenarioValue::Text(text) => match form.vars[var].ty {
            Ty::Date => V::Date(date::parse(text)?),
            Ty::Opaque => V::Opaque,
            _ => V::Text(text.trim().into()),
        },
        ScenarioValue::Multi(codes) => V::Multi(codes.clone()),
        ScenarioValue::Row(row) => V::Row(row.index),
        ScenarioValue::Status(_) => return None,
    })
}
