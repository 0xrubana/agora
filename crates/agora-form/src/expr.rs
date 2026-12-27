//! Formula tree and its text form. In JSON, formulas are stored as text.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

use crate::diag::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: Kind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Num(f64),
    Text(String),
    /// `tanggal("2026-12-31")`
    Date(String),
    Var(String),
    /// `ibu_kandung.umur`
    Field(String, String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    /// `jumlah(art di mana ...)`
    Count(String, Option<Box<Expr>>),
    Call(Func, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// A multiple choice contains one code.
    Has,
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn text(self) -> &'static str {
        match self {
            Op::Or => "atau",
            Op::And => "dan",
            Op::Eq => "=",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::Has => "memuat",
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
        }
    }

    /// Larger binds tighter.
    pub fn precedence(self) -> u8 {
        match self {
            Op::Or => 1,
            Op::And => 2,
            Op::Add | Op::Sub => 5,
            Op::Mul | Op::Div => 6,
            _ => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    /// Number of characters.
    Length,
    /// The same value exists in another document; only the server can compute this.
    Duplicate,
    /// Already answered, including with a special status.
    Filled,
}

impl Func {
    pub fn text(self) -> &'static str {
        match self {
            Func::Length => "panjang",
            Func::Duplicate => "ganda",
            Func::Filled => "terisi",
        }
    }
}

pub fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Expr {
    fn precedence(&self) -> u8 {
        match &self.kind {
            Kind::Bin(op, ..) => op.precedence(),
            Kind::Not(_) => 3,
            Kind::Neg(_) => 7,
            _ => 8,
        }
    }

    fn write(&self, f: &mut fmt::Formatter<'_>, min: u8) -> fmt::Result {
        if self.precedence() < min {
            return write!(f, "({self})");
        }
        write!(f, "{self}")
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Kind::Num(n) => write!(f, "{n}"),
            Kind::Text(text) => f.write_str(&quote(text)),
            Kind::Date(date) => write!(f, "tanggal(\"{date}\")"),
            Kind::Var(name) => f.write_str(name),
            Kind::Field(reference, name) => write!(f, "{reference}.{name}"),
            Kind::Not(inner) => {
                f.write_str("bukan ")?;
                inner.write(f, 3)
            }
            Kind::Neg(inner) => {
                f.write_str("-")?;
                inner.write(f, 7)
            }
            Kind::Bin(op, left, right) => {
                let level = op.precedence();
                // Comparisons cannot be chained, so both sides must bind tighter.
                left.write(f, if level == 4 { 5 } else { level })?;
                write!(f, " {} ", op.text())?;
                right.write(f, level + 1)
            }
            Kind::Count(roster, None) => write!(f, "jumlah({roster})"),
            Kind::Count(roster, Some(cond)) => write!(f, "jumlah({roster} di mana {cond})"),
            Kind::Call(func, arg) => write!(f, "{}({arg})", func.text()),
        }
    }
}

impl Serialize for Expr {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Expr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        crate::parser::parse_expr(&text)
            .map_err(|d| D::Error::custom(format!("formula \"{text}\": {}", d.message)))
    }
}
