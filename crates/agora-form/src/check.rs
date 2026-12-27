//! Checks references and types, then builds the ready-to-evaluate form.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::date;
use crate::diag::{Diag, Span};
use crate::expr::{Expr, Func, Kind, Op};
use crate::model::*;

/// A questionnaire that passed every check.
#[derive(Debug)]
pub struct Form {
    pub model: Questionnaire,
    pub(crate) vars: Vec<Var>,
    /// Evaluation order: every variable comes after everything it depends on.
    pub(crate) order: Vec<usize>,
    pub(crate) blocks: Vec<CheckedBlock>,
    pub(crate) rules: Vec<CheckedRule>,
}

#[derive(Debug)]
pub(crate) struct Var {
    pub roster: Option<usize>,
    pub ty: Ty,
    pub formula: Option<CExpr>,
    pub question: Option<CheckedQuestion>,
    pub filter: Option<CExpr>,
}

#[derive(Debug)]
pub(crate) struct CheckedQuestion {
    pub required: bool,
    pub cond: Option<CExpr>,
    pub interview: Template,
    pub own: Template,
}

#[derive(Debug)]
pub(crate) struct CheckedBlock {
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
    /// Location, photo, and other files: can only be checked for being answered or not.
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
    /// `{urutan}`: row number, starting at 1.
    Position,
    Var(usize),
    Field(usize, usize),
}

/// Collects every problem. The ready-to-evaluate form only exists when there are no errors.
pub fn check(model: Questionnaire) -> (Option<Form>, Vec<Diag>) {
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
    let failed = diags.iter().any(|d| d.level == crate::diag::Level::Error);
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
    model: &'a Questionnaire,
    diags: Vec<Diag>,
    rosters: HashMap<&'a str, usize>,
    lists: HashMap<&'a str, usize>,
    vars: HashMap<&'a str, usize>,
    types: Vec<Ty>,
    var_rosters: Vec<Option<usize>>,
}

/// Registers a name; duplicates are reported.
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
                format!("{what} \"{name}\" is already in use."),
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
            "Code list",
            m.code_lists.iter().map(|l| (l.code.as_str(), l.span)),
        );
        self.rosters = register(
            d,
            "Roster code",
            m.roster.iter().map(|r| (r.code.as_str(), r.span)),
        );
        self.vars = register(
            d,
            "Variable code",
            m.variables.iter().map(|v| (v.code.as_str(), v.span)),
        );
        register(
            d,
            "CheckedBlock code",
            m.blocks.iter().map(|b| (b.code.as_str(), b.span)),
        );
        register(
            d,
            "Rule number",
            m.rules.iter().map(|r| (r.code.as_str(), r.span)),
        );
        register(
            d,
            "Scenario name",
            m.scenarios.iter().map(|u| (u.name.as_str(), u.span)),
        );
        let ids = m.variables.iter().map(|v| (v.id.as_str(), v.span));
        register(
            d,
            "ID",
            ids.chain(m.roster.iter().map(|r| (r.id.as_str(), r.span))),
        );
        let builtin = BUILTIN_STATUSES
            .iter()
            .map(|(name, _)| (*name, Span::default()));
        let custom = m.status.iter().map(|s| (s.code.as_str(), s.span));
        register(d, "Status", builtin.chain(custom));

        for list in &m.code_lists {
            let mut seen = HashSet::new();
            for choice in &list.options {
                if !seen.insert(choice.code) {
                    self.error(
                        choice.span,
                        format!("Code {} appears twice in this list.", choice.code),
                    );
                }
            }
            if list.options.is_empty() {
                self.error(list.span, "This code list has no options yet.");
            }
        }
    }

    fn roster(&mut self, name: &str, span: Span) -> Option<usize> {
        let found = self.rosters.get(name).copied();
        if found.is_none() {
            self.error(span, format!("Roster \"{name}\" does not exist."));
        }
        found
    }

    fn variables(&mut self) -> Vec<Var> {
        let m = self.model;
        // Types of all variables first, because formulas may refer to variables declared later.
        for v in &m.variables {
            let list = |c: &mut Self, name: &str| {
                let found = c.lists.get(name).copied();
                if found.is_none() {
                    c.error(v.span, format!("Code list \"{name}\" does not exist."));
                }
                found.unwrap_or(usize::MAX)
            };
            let ty = match &v.data_type {
                DataType::Text => Ty::Text,
                DataType::Integer | DataType::Decimal => Ty::Num,
                DataType::Date => Ty::Date,
                DataType::Choice { code_list } => Ty::Choice(list(self, code_list)),
                DataType::MultipleChoice { code_list } => Ty::Multi(list(self, code_list)),
                DataType::Reference { to_roster, .. } => {
                    Ty::Ref(self.roster(to_roster, v.span).unwrap_or(usize::MAX))
                }
                _ => Ty::Opaque,
            };
            self.types.push(ty);
            let roster = v.roster.as_deref().and_then(|r| self.rosters.get(r));
            self.var_rosters.push(roster.copied());
        }
        for r in &m.roster {
            let valid = self
                .vars
                .get(r.row_label.as_str())
                .is_some_and(|v| m.variables[*v].roster.as_deref() == Some(&r.code));
            if !valid {
                self.error(
                    r.span,
                    format!(
                        "The row name \"{}\" must be one of the variables in this roster.",
                        r.row_label
                    ),
                );
            }
        }
        (0..m.variables.len()).map(|i| self.variable(i)).collect()
    }

    fn variable(&mut self, index: usize) -> Var {
        let v = &self.model.variables[index];
        let (ty, roster) = (self.types[index], self.var_rosters[index]);
        if v.label.values().all(|l| l.trim().is_empty()) {
            self.error(v.span, format!("Variable \"{}\" has no label yet.", v.code));
        }
        if v.confidentiality.is_none() {
            self.error(
                v.span,
                format!(
                    "The confidentiality level of \"{}\" is not set: umum, terbatas, or rahasia.",
                    v.code
                ),
            );
        }
        for status in &v.special_statuses {
            if status_label(self.model, status).is_none() {
                self.error(
                    v.span,
                    format!(
                        "Status \"{status}\" does not exist. Add it in the variables section: \
                 status {status} \"...\"."
                    ),
                );
            }
        }
        if v.unit.is_some() && ty != Ty::Num {
            self.error(v.span, "Units are only for the types bulat and desimal.");
        }
        let filter = match (&v.data_type, ty) {
            (
                DataType::Reference {
                    filter,
                    exclude_self,
                    ..
                },
                Ty::Ref(target),
            ) => {
                if *exclude_self && roster != Some(target) {
                    self.error(
                        v.span,
                        "\"kecuali diri sendiri\" is only for references to the same roster.",
                    );
                }
                filter
                    .as_ref()
                    .and_then(|e| self.condition(e, Some(target)))
            }
            _ => None,
        };
        let formula = v.formula.as_ref().and_then(|e| {
            let (formula, found) = self.expr(e, roster)?;
            if found != ty || matches!(ty, Ty::Ref(_) | Ty::Opaque) {
                self.error(
                    e.span,
                    format!(
                        "This formula yields {}, but its variable has type {}.",
                        ty_name(found),
                        v.data_type.name()
                    ),
                );
            }
            if v.data_type == DataType::Integer && has_fraction(e, self) {
                self.error(
                    e.span,
                    "This formula can yield a fraction. Use the type desimal.",
                );
            }
            if uses_duplicate(e) {
                self.error(
                    e.span,
                    "ganda(...) can only be used in \"di server\" rules.",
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

    fn blocks(&mut self, vars: &mut [Var]) -> Vec<CheckedBlock> {
        let m = self.model;
        let mut listed = HashSet::new();
        let mut blocks = vec![];
        for block in &m.blocks {
            let roster = block
                .roster
                .as_deref()
                .and_then(|r| self.roster(r, block.span));
            match (roster, block.block_mode) {
                (Some(r), Some(BlockMode::ListRows)) if !listed.insert(r) => self.error(
                    block.span,
                    "The rows of this roster are already listed in another block. Use \"untuk setiap\".",
                ),
                (Some(r), Some(BlockMode::EachRow)) if !listed.contains(&r) => self.error(
                    block.span,
                    format!(
                        "A \"untuk setiap\" block must come after the \"daftar {}\" block.",
                        m.roster[r].code
                    ),
                ),
                _ => {}
            }
            if block.questions.is_empty() {
                self.warning(block.span, "This block has no questions yet.");
            }
            let mut questions = vec![];
            for q in &block.questions {
                if let Some(index) = self.question(q, block, roster, vars) {
                    questions.push(index);
                }
            }
            blocks.push(CheckedBlock { roster, questions });
        }
        for (index, r) in m.roster.iter().enumerate() {
            if !listed.contains(&index) {
                self.error(
                    r.span,
                    format!("This roster needs one \"daftar {}\" block.", r.code),
                );
            }
        }
        for (v, checked) in m.variables.iter().zip(vars.iter()) {
            if v.formula.is_none() && checked.question.is_none() {
                self.warning(
                    v.span,
                    format!("Variable \"{}\" is not asked in any block.", v.code),
                );
            }
        }
        blocks
    }

    fn question(
        &mut self,
        q: &Question,
        block: &Block,
        roster: Option<usize>,
        vars: &mut [Var],
    ) -> Option<usize> {
        let Some(&index) = self.vars.get(q.variable.as_str()) else {
            self.error(
                q.span,
                format!("Variable \"{}\" does not exist.", q.variable),
            );
            return None;
        };
        if vars[index].question.is_some() {
            self.error(
                q.span,
                format!("Variable \"{}\" is already asked elsewhere.", q.variable),
            );
        }
        let v = &self.model.variables[index];
        if v.formula.is_some() {
            self.error(q.span, "A computed variable cannot be asked.");
        }
        if v.roster != block.roster {
            let place = match &v.roster {
                Some(r) => format!("a block of roster \"{r}\""),
                None => "a block without a roster".to_owned(),
            };
            self.error(
                q.span,
                format!("Variable \"{}\" must be asked in {place}.", q.variable),
            );
            return None;
        }
        let cond = q
            .visible_if
            .as_ref()
            .and_then(|e| self.condition(e, roster));
        let interview = self.template(&q.text.interview, roster, q.span);
        let own = self.template(
            q.text.self_completion.as_ref().unwrap_or(&q.text.interview),
            roster,
            q.span,
        );
        vars[index].question = Some(CheckedQuestion {
            required: q.required,
            cond,
            interview,
            own,
        });
        Some(index)
    }

    fn rules(&mut self) -> Vec<CheckedRule> {
        let mut rules = vec![];
        for rule in &self.model.rules {
            let roster = match rule.roster.as_deref() {
                Some(name) => match self.roster(name, rule.span) {
                    None => continue,
                    found => found,
                },
                None => None,
            };
            if uses_duplicate(&rule.condition) && rule.when != RuleTiming::Server {
                self.error(
                    rule.condition.span,
                    "ganda(...) compares across documents, so this rule must be \"di server\".",
                );
            }
            let cond = self.condition(&rule.condition, roster);
            let message = self.template(&rule.message, roster, rule.span);
            let at = self.vars.get(rule.anchor.as_str()).copied();
            if at.is_none() {
                self.error(
                    rule.span,
                    format!("Variable \"{}\" does not exist.", rule.anchor),
                );
            }
            if let (Some(cond), Some(at)) = (cond, at) {
                if roster.is_some() && self.var_rosters[at].is_some_and(|r| Some(r) != roster) {
                    self.error(
                        rule.span,
                        "The message must be placed in the same roster or outside any roster.",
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

    // ---- test scenarios

    fn tests(&mut self) {
        for test in &self.model.scenarios {
            for fill in &test.fills {
                self.test_row(fill.row.as_ref(), fill.span);
                let roster = fill.row.as_ref().map(|b| b.roster.as_str());
                for (name, value) in &fill.values {
                    let Some(index) = self.test_var(name, fill.span) else {
                        continue;
                    };
                    let v = &self.model.variables[index];
                    if v.roster.as_deref() != roster {
                        self.error(
                            fill.span,
                            format!("Variable \"{name}\" is not part of this row."),
                        );
                    }
                    if v.formula.is_some() {
                        self.error(
                            fill.span,
                            format!("\"{name}\" is computed and cannot be filled in."),
                        );
                    }
                    self.test_value(index, value, fill.span);
                }
            }
            for expected in &test.expect {
                self.test_row(expected.row.as_ref(), expected.span);
                let row = expected.row.as_ref().map(|b| b.roster.as_str());
                match &expected.expected {
                    Expected::Rule { code, .. } => {
                        match self.model.rules.iter().find(|r| r.code == *code) {
                            None => {
                                self.error(expected.span, format!("Rule \"{code}\" does not exist."));
                            }
                            Some(rule) if uses_duplicate(&rule.condition) => self.error(
                                expected.span,
                                "Cross-document rules only run on the server, so they cannot be tested here.",
                            ),
                            Some(rule) if row.is_some() && rule.roster.as_deref() != row => {
                                self.error(expected.span, format!("Rule {code} does not apply per row like this."));
                            }
                            Some(_) => {}
                        }
                    }
                    Expected::Question { variable, .. } | Expected::Value { variable, .. } => {
                        let Some(index) = self.test_var(variable, expected.span) else {
                            continue;
                        };
                        if self.model.variables[index].roster.as_deref() != row {
                            self.error(
                                expected.span,
                                format!("Name the exact roster row for \"{variable}\", for example: pada art[0]."),
                            );
                        }
                        if let Expected::Value {
                            equals: Some(value),
                            ..
                        } = &expected.expected
                        {
                            self.test_value(index, value, expected.span);
                        }
                    }
                }
            }
        }
    }

    fn test_row(&mut self, row: Option<&Row>, span: Span) {
        if let Some(row) = row {
            self.roster(&row.roster, span);
        }
    }

    fn test_var(&mut self, name: &str, span: Span) -> Option<usize> {
        let found = self.vars.get(name).copied();
        if found.is_none() {
            self.error(span, format!("Variable \"{name}\" does not exist."));
        }
        found
    }

    fn test_value(&mut self, index: usize, value: &ScenarioValue, span: Span) {
        let v = &self.model.variables[index];
        let list = |i: usize| self.model.code_lists.get(i);
        let known = |i: usize, code: f64| {
            list(i).is_none_or(|l| l.options.iter().any(|p| p.code as f64 == code))
        };
        let valid = match (self.types[index], value) {
            (_, ScenarioValue::Status(status)) => v.special_statuses.contains(status),
            (Ty::Num, ScenarioValue::Number(n)) => {
                v.data_type != DataType::Integer || n.fract() == 0.0
            }
            (Ty::Choice(i), ScenarioValue::Number(n)) => known(i, *n),
            (Ty::Multi(i), ScenarioValue::Multi(codes)) => {
                codes.iter().all(|c| known(i, *c as f64))
            }
            (Ty::Text | Ty::Opaque, ScenarioValue::Text(_)) => true,
            (Ty::Date, ScenarioValue::Text(text)) => date::parse(text).is_some(),
            (Ty::Ref(r), ScenarioValue::Row(row)) => {
                self.rosters.get(row.roster.as_str()) == Some(&r)
            }
            _ => false,
        };
        if !valid {
            self.error(
                span,
                format!(
                    "The value {} does not fit \"{}\", which has type {}.",
                    crate::printer::value_text(value),
                    v.code,
                    v.data_type.name()
                ),
            );
        }
    }

    // ---- formulas

    fn condition(&mut self, e: &Expr, scope: Option<usize>) -> Option<CExpr> {
        let (cond, ty) = self.expr(e, scope)?;
        if ty != Ty::Bool {
            self.error(
                e.span,
                format!(
                    "A yes/no condition is needed here, for example umur >= 15, not {}.",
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
                .map_or(String::new(), |near| format!(" Did you mean \"{near}\"?"));
            self.error(span, format!("Variable \"{name}\" does not exist.{hint}"));
            return None;
        };
        if let Some(roster) = self.var_rosters[index].filter(|r| Some(*r) != scope) {
            let roster = &self.model.roster[roster].code;
            self.error(
                span,
                format!(
                    "\"{name}\" differs in every {roster} row. Use \
                 jumlah({roster} di mana ...) here."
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
                format!(
                    "A dot is only for reference variables; \"{reference}\" is not a reference."
                ),
            );
            return None;
        };
        let field = self.vars.get(name).copied();
        match field {
            Some(field) if self.var_rosters[field] == Some(target) => Some((from, field)),
            _ => {
                self.error(
                    span,
                    format!(
                        "\"{name}\" is not a variable of the roster referenced by \"{reference}\"."
                    ),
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
                        format!("\"{text}\" is not a date. Write it like \"2026-12-31\"."),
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
                            format!("{}(...) needs one variable.", func.text()),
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
                "{} is needed here, not {}.",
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
            // Both sides are checked so that every problem shows at once.
            let (l, r) = (self.condition(left, scope), self.condition(right, scope));
            return Some((CExpr::Bin(op, Box::new(l?), Box::new(r?)), Ty::Bool));
        }
        let (l, r) = (self.expr(left, scope), self.expr(right, scope));
        let ((l, lt), (r, rt)) = (l?, r?);
        let ty = match (op, lt, rt) {
            (Op::Add | Op::Sub | Op::Mul | Op::Div, Ty::Num, Ty::Num) => Ty::Num,
            // Difference in days.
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
                "\"{}\" cannot be used between {} and {}.",
                op.text(),
                ty_name(left),
                ty_name(right)
            ),
        );
        None
    }

    /// A choice may only be compared with codes that exist in its list.
    fn known_code(&mut self, list: usize, e: &Expr) -> Option<()> {
        let list = self.model.code_lists.get(list)?;
        let code = match &e.kind {
            Kind::Num(n) => *n,
            Kind::Neg(inner) => match inner.kind {
                Kind::Num(n) => -n,
                _ => f64::NAN,
            },
            _ => f64::NAN,
        };
        if list.options.iter().any(|p| p.code as f64 == code) {
            return Some(());
        }
        self.error(
            e.span,
            format!("This code is not in the list \"{}\".", list.code),
        );
        None
    }

    // ---- text containing {variable}

    fn template(&mut self, text: &Text, scope: Option<usize>, span: Span) -> Template {
        let text = text.get(&self.model.language).map_or("", String::as_str);
        let mut segments = vec![];
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                segments.push(Segment::Text(rest[..open].to_owned()));
            }
            let Some(length) = rest[open..].find('}') else {
                self.error(span, "A { in this text is not closed with }.");
                return segments;
            };
            let name = rest[open + 1..open + length].trim();
            rest = &rest[open + length + 1..];
            if name == "urutan" {
                if scope.is_none() {
                    self.error(span, "{urutan} only works inside a roster.");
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

    // ---- evaluation order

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
            // Everything left depends on something that is also left, so the walk is bound to loop.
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
                .map(|i| self.model.variables[*i].code.as_str())
                .collect();
            self.error(
                self.model.variables[cycle[0]].span,
                format!("Circular reference: {}.", names.join(" → ")),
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

/// Only the parts that make up the value; conditions inside jumlah(...) always yield an integer.
fn has_fraction(e: &Expr, c: &Checker) -> bool {
    let decimal = |name: &str| {
        c.vars
            .get(name)
            .is_some_and(|v| c.model.variables[*v].data_type == DataType::Decimal)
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
        Ty::Num => "a number",
        Ty::Text => "text",
        Ty::Date => "a date",
        Ty::Bool => "a yes/no condition",
        Ty::Choice(_) => "a choice",
        Ty::Multi(_) => "a multiple choice",
        Ty::Ref(_) => "a reference",
        Ty::Opaque => "a file or location",
    }
}

pub(crate) fn status_label(model: &Questionnaire, status: &str) -> Option<String> {
    let builtin = BUILTIN_STATUSES.iter().find(|(name, _)| *name == status);
    builtin.map(|(_, label)| (*label).to_owned()).or_else(|| {
        let custom = model.status.iter().find(|s| s.code == status)?;
        Some(
            custom
                .label
                .get(&model.language)
                .cloned()
                .unwrap_or_default(),
        )
    })
}

/// The closest name, for typo suggestions.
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
