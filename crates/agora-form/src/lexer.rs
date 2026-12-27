//! Memecah teks kuesioner menjadi token.

use crate::diag::{Diag, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Ident(String),
    Num(f64),
    Str(String),
    Sym(&'static str),
    Eof,
}

const SYMBOLS: [&str; 18] = [
    "!=", "<=", ">=", "{", "}", "(", ")", "[", "]", ",", ".", "=", "<", ">", "+", "-", "*", "/",
];

pub fn lex(source: &str) -> Result<Vec<(Token, Span)>, Diag> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let byte = bytes[at];
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        if byte == b'#' {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            continue;
        }
        let token = if byte.is_ascii_alphabetic() || byte == b'_' {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            Token::Ident(source[start..at].to_owned())
        } else if byte.is_ascii_digit() {
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
            if at + 1 < bytes.len() && bytes[at] == b'.' && bytes[at + 1].is_ascii_digit() {
                at += 1;
                while at < bytes.len() && bytes[at].is_ascii_digit() {
                    at += 1;
                }
            }
            let number = source[start..at].parse().ok().filter(|n: &f64| *n < 1e15);
            Token::Num(
                number
                    .ok_or_else(|| Diag::error(Span::new(start, at), "Bilangan terlalu besar."))?,
            )
        } else if byte == b'"' {
            let (text, end) = string(source, start)?;
            at = end;
            Token::Str(text)
        } else if let Some(symbol) = SYMBOLS.iter().find(|s| source[at..].starts_with(**s)) {
            at += symbol.len();
            Token::Sym(symbol)
        } else {
            let c = source[at..].chars().next().unwrap_or(' ');
            return Err(Diag::error(
                Span::new(at, at + c.len_utf8()),
                format!("Tanda \"{c}\" tidak dikenal."),
            ));
        };
        tokens.push((token, Span::new(start, at)));
    }
    tokens.push((Token::Eof, Span::new(source.len(), source.len())));
    Ok(tokens)
}

/// Teks boleh berganti baris; ganti baris beserta spasi di sekitarnya menjadi satu spasi.
fn string(source: &str, start: usize) -> Result<(String, usize), Diag> {
    let mut text = String::new();
    let mut chars = source[start + 1..].char_indices().peekable();
    while let Some((offset, c)) = chars.next() {
        match c {
            '"' => return Ok((text, start + 1 + offset + 1)),
            '\\' => match chars.next() {
                Some((_, escaped @ ('"' | '\\'))) => text.push(escaped),
                _ => {
                    let at = start + 1 + offset;
                    return Err(Diag::error(
                        Span::new(at, at + 1),
                        "Setelah \\ hanya boleh ada \" atau \\.",
                    ));
                }
            },
            '\n' | '\r' => {
                text.truncate(text.trim_end().len());
                while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
                if !text.is_empty() && chars.peek().is_some_and(|(_, c)| *c != '"') {
                    text.push(' ');
                }
            }
            _ => text.push(c),
        }
    }
    Err(Diag::error(
        Span::new(start, start + 1),
        "Teks ini belum ditutup dengan tanda kutip.",
    ))
}
