//! Screen state. UI components only draw this result.
//!
//! Questions are detailed only for the block and row currently open, so large questionnaires with
//! long rosters stay light to send to the browser.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::check::{Form, Ty};
use crate::diag::Level;
use crate::eval::{Answers, Eval, Show, V, Val};
use crate::model::{FillOrder, RuleTiming};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    #[serde(rename = "wawancara")]
    Interview,
    #[serde(rename = "mandiri")]
    SelfCompletion,
}

/// The part that is currently open.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Position {
    pub mode: Mode,
    pub block: usize,
    /// Roster row key; defaults to the first row.
    pub row: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub blocks: Vec<BlockSummary>,
    pub active: Option<ActiveBlock>,
    pub messages: Vec<Message>,
    pub computed: Vec<ComputedValue>,
    pub answered: usize,
    /// Required questions that have not been answered.
    pub missing: usize,
    pub can_submit: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct BlockSummary {
    pub missing: usize,
    pub answered: usize,
    pub errors: usize,
}

#[derive(Debug, Serialize)]
pub struct ActiveBlock {
    pub block: usize,
    pub rows: Vec<RowSummary>,
    pub key: Option<String>,
    pub questions: Vec<VisibleQuestion>,
    /// Questions of every row, only for blocks that are filled in question by question.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grid: Vec<GridRow>,
}

#[derive(Debug, Serialize)]
pub struct GridRow {
    pub key: String,
    pub questions: Vec<VisibleQuestion>,
}

#[derive(Debug, Serialize)]
pub struct RowSummary {
    pub key: String,
    pub label: String,
    pub missing: usize,
    pub errors: usize,
}

#[derive(Debug, Serialize)]
pub struct VisibleQuestion {
    /// Variable ID.
    pub id: String,
    pub text: String,
    pub required: bool,
    /// Rows that may be picked, for references only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<RowOption>>,
}

#[derive(Debug, Serialize)]
pub struct RowOption {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct Message {
    /// Stable while its row exists; also used to store the reason.
    pub key: String,
    /// Rule number; empty for answers that cannot be read.
    pub rule: String,
    pub level: Level,
    pub when: RuleTiming,
    pub text: String,
    /// ID of the variable the message belongs to.
    pub anchor: String,
    pub row: Option<String>,
    pub row_label: Option<String>,
    pub block: Option<usize>,
    pub ask_reason: bool,
}

#[derive(Debug, Serialize)]
pub struct ComputedValue {
    pub id: String,
    /// Empty when not known yet.
    pub value: Option<String>,
}

pub fn view(form: &Form, answers: &Answers, position: &Position) -> View {
    let eval = Eval::new(form, answers);
    let messages = messages(&eval, false);

    let mut errors: HashMap<(usize, Option<&str>), usize> = HashMap::new();
    // Submit-time rules do not apply while their block is still being filled in.
    let early = |m: &&Message| m.level == Level::Error && m.when == RuleTiming::Filling;
    for m in messages.iter().filter(early) {
        if let Some(block) = m.block {
            *errors.entry((block, m.row.as_deref())).or_default() += 1;
        }
    }

    let mut blocks = vec![];
    let mut active = None;
    for (index, block) in form.blocks.iter().enumerate() {
        let mut summary = BlockSummary::default();
        let mut rows = vec![];
        for row in 0..eval.row_count(block.roster) {
            let missing = missing(&eval, &block.questions, row);
            summary.missing += missing;
            summary.answered += answered(&eval, &block.questions, row);
            if let Some(roster) = block.roster {
                let key = &eval.roster_rows(roster)[row].key;
                let errors = errors.get(&(index, Some(key.as_str()))).copied();
                summary.errors += errors.unwrap_or(0);
                if index == position.block {
                    rows.push(RowSummary {
                        key: key.clone(),
                        label: eval.row_label(roster, row),
                        missing,
                        errors: errors.unwrap_or(0),
                    });
                }
            }
        }
        // Messages not tied to a row, for example "there must be one head of household".
        summary.errors += errors.get(&(index, None)).copied().unwrap_or(0);
        if index == position.block {
            active = Some(open(&eval, position, rows));
        }
        blocks.push(summary);
    }

    let missing = blocks.iter().map(|b| b.missing).sum();
    let blocking = messages.iter().any(|m| {
        let unexplained = m.ask_reason
            && answers
                .reasons
                .get(&m.key)
                .is_none_or(|reason| reason.trim().is_empty());
        m.level == Level::Error || unexplained
    });
    let computed = form
        .vars
        .iter()
        .enumerate()
        .filter(|(_, v)| v.formula.is_some());
    View {
        active,
        answered: blocks.iter().map(|b| b.answered).sum(),
        missing,
        can_submit: missing == 0 && !blocking,
        blocks,
        computed: computed
            .filter(|(_, v)| v.roster.is_none())
            .map(|(var, _)| ComputedValue {
                id: form.model.variables[var].id.clone(),
                value: matches!(eval.vals[var][0], Val::Known(_)).then(|| eval.display(var, 0)),
            })
            .collect(),
        messages,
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

fn open(eval: &Eval, position: &Position, rows: Vec<RowSummary>) -> ActiveBlock {
    let form = eval.form;
    let block = &form.blocks[position.block];
    let row = match block.roster {
        None => Some(0),
        Some(_) => rows
            .iter()
            .position(|r| Some(&r.key) == position.row.as_ref())
            .or(if rows.is_empty() { None } else { Some(0) }),
    };
    let parallel = form.model.blocks[position.block].fill_order == FillOrder::Parallel;
    let grid = match block.roster {
        Some(roster) if parallel => {
            let keys = eval.roster_rows(roster).iter().enumerate();
            keys.map(|(index, r)| GridRow {
                key: r.key.clone(),
                questions: questions(eval, &block.questions, index, position.mode),
            })
            .collect()
        }
        _ => vec![],
    };
    ActiveBlock {
        block: position.block,
        key: block.roster.and(row).map(|r| rows[r].key.clone()),
        rows,
        questions: row.map_or(vec![], |row| {
            questions(eval, &block.questions, row, position.mode)
        }),
        grid,
    }
}

/// The questions visible in one row.
fn questions(eval: &Eval, vars: &[usize], row: usize, mode: Mode) -> Vec<VisibleQuestion> {
    let form = eval.form;
    let question = |&var: &usize| {
        let show = eval.shown[var][row];
        let q = form.vars[var]
            .question
            .as_ref()
            .filter(|_| show != Show::Hidden)?;
        let options = match form.vars[var].ty {
            Ty::Ref(roster) => Some(
                (0..eval.row_count(Some(roster)))
                    .filter(|target| eval.may_refer(var, row, *target))
                    .map(|target| RowOption {
                        key: eval.roster_rows(roster)[target].key.clone(),
                        label: eval.row_label(roster, target),
                    })
                    .collect(),
            ),
            _ => None,
        };
        let text = match mode {
            Mode::Interview => &q.interview,
            Mode::SelfCompletion => &q.own,
        };
        Some(VisibleQuestion {
            id: form.model.variables[var].id.clone(),
            text: eval.text(text, row),
            required: show == Show::Required,
            options,
        })
    };
    vars.iter().filter_map(question).collect()
}

/// `server` also includes server rule results, which only supervisors may see.
pub(crate) fn messages(eval: &Eval, server: bool) -> Vec<Message> {
    let form = eval.form;
    let mut block_of = HashMap::new();
    for (index, block) in form.blocks.iter().enumerate() {
        block_of.extend(block.questions.iter().map(|var| (*var, index)));
    }
    // (row key, row name)
    let place = |roster: Option<usize>, row: usize| {
        roster.map(|r| (eval.roster_rows(r)[row].key.clone(), eval.row_label(r, row)))
    };
    let build = |rule: &str, var: usize, place: Option<(String, String)>, text: String| {
        let id = &form.model.variables[var].id;
        let name = if rule.is_empty() { id } else { rule };
        let (key, label) = place.unzip();
        Message {
            key: match &key {
                Some(key) => format!("{name}:{key}"),
                None => name.to_owned(),
            },
            rule: rule.to_owned(),
            level: Level::Error,
            when: RuleTiming::Filling,
            text,
            anchor: id.clone(),
            row: key,
            row_label: label,
            block: block_of.get(&var).copied(),
            ask_reason: false,
        }
    };

    let mut messages = vec![];
    for (var, row, text) in &eval.problems {
        // Hidden answers are not read, so whoever fills in the form can always fix the problem.
        let place = place(form.vars[*var].roster, *row);
        messages.push(build("", *var, place, text.clone()));
    }
    for fired in &eval.fired {
        let checked = &form.rules[fired.rule];
        let rule = &form.model.rules[fired.rule];
        if rule.when == RuleTiming::Server && !server {
            continue;
        }
        let text = eval.text(&checked.message, fired.row);
        messages.push(Message {
            level: rule.level,
            when: rule.when,
            ask_reason: rule.ask_reason,
            ..build(
                &rule.code,
                checked.at,
                place(checked.roster, fired.row),
                text,
            )
        });
    }
    messages
}

/// For test scenarios: the variable's value equals the expected one.
pub(crate) fn same(val: &Val, expected: Option<&V>) -> bool {
    match (val, expected) {
        (Val::Known(v), Some(expected)) => v == expected,
        (Val::Known(_), None) => false,
        (_, expected) => expected.is_none(),
    }
}
