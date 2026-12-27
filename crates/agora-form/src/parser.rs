//! Parser for the questionnaire text. Stops at the first syntax error.

use std::collections::BTreeMap;

use crate::diag::{Diag, Level, Span};
use crate::expr::{Expr, Func, Kind, Op};
use crate::lexer::{Token, lex};
use crate::model::*;

type Parse<T> = Result<T, Diag>;

/// Not allowed as the code of a variable, block, and so on.
pub const RESERVED: &[&str] = &[
    "alasan",
    "atau",
    "belum_diketahui",
    "blok",
    "boleh",
    "bukan",
    "daftar",
    "dan",
    "di",
    "diri",
    "galat",
    "ganda",
    "harap",
    "id",
    "info",
    "isi",
    "jika",
    "jumlah",
    "kecuali",
    "kode",
    "konsep",
    "kuesioner",
    "label",
    "mana",
    "mandiri",
    "memuat",
    "menolak",
    "minta",
    "pada",
    "panjang",
    "peringatan",
    "rahasia",
    "roster",
    "rule",
    "saat",
    "satuan",
    "sembunyi",
    "sendiri",
    "setiap",
    "status",
    "tampil",
    "tanpa",
    "terbatas",
    "terisi",
    "tidak_berlaku",
    "tidak_tahu",
    "uji",
    "umum",
    "untuk",
    "urutan",
    "variabel",
    "wajib",
];

/// Size limit for one formula, so that extreme formulas cannot exhaust the stack.
const MAX_NODES: usize = 400;
const MAX_DEPTH: usize = 40;

pub fn parse(source: &str) -> Parse<Questionnaire> {
    let mut parser = Parser::new(source)?;
    let form = parser.form()?;
    parser.expect_end()?;
    Ok(form)
}

pub fn parse_expr(source: &str) -> Parse<Expr> {
    let mut parser = Parser::new(source)?;
    let expr = parser.expr()?;
    parser.expect_end()?;
    Ok(expr)
}

struct Parser {
    tokens: Vec<(Token, Span)>,
    at: usize,
    language: String,
    nodes: usize,
    depth: usize,
    in_count: bool,
}

impl Parser {
    fn new(source: &str) -> Parse<Self> {
        Ok(Parser {
            tokens: lex(source)?,
            at: 0,
            language: "id".to_owned(),
            nodes: 0,
            depth: 0,
            in_count: false,
        })
    }

    // ---- token helpers

    fn peek(&self) -> &Token {
        &self.tokens[self.at].0
    }

    fn peek_next(&self) -> &Token {
        &self.tokens[(self.at + 1).min(self.tokens.len() - 1)].0
    }

    fn span(&self) -> Span {
        self.tokens[self.at].1
    }

    fn previous(&self) -> Span {
        self.tokens[self.at.saturating_sub(1)].1
    }

    fn advance(&mut self) {
        // Eof always remains at the end.
        if self.at + 1 < self.tokens.len() {
            self.at += 1;
        }
    }

    fn unexpected<T>(&self, wanted: &str) -> Parse<T> {
        let found = match self.peek() {
            Token::Ident(name) => format!("\"{name}\""),
            Token::Num(n) => format!("\"{n}\""),
            Token::Str(_) => "teks dalam tanda kutip".to_owned(),
            Token::Sym(symbol) => format!("\"{symbol}\""),
            Token::Eof => "akhir teks".to_owned(),
        };
        Err(Diag::error(
            self.span(),
            format!("Di sini seharusnya {wanted}, bukan {found}."),
        ))
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Ident(name) if name == word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let found = self.is_word(word);
        if found {
            self.advance();
        }
        found
    }

    fn word(&mut self, word: &str) -> Parse<()> {
        if self.eat_word(word) {
            Ok(())
        } else {
            self.unexpected(&format!("\"{word}\""))
        }
    }

    fn is_sym(&self, symbol: &str) -> bool {
        matches!(self.peek(), Token::Sym(s) if *s == symbol)
    }

    fn eat_sym(&mut self, symbol: &str) -> bool {
        let found = self.is_sym(symbol);
        if found {
            self.advance();
        }
        found
    }

    fn sym(&mut self, symbol: &str) -> Parse<()> {
        if self.eat_sym(symbol) {
            Ok(())
        } else {
            self.unexpected(&format!("\"{symbol}\""))
        }
    }

    fn ident(&mut self, what: &str) -> Parse<String> {
        match self.peek() {
            Token::Ident(name) => {
                let name = name.clone();
                self.advance();
                Ok(name)
            }
            _ => self.unexpected(what),
        }
    }

    /// A new code chosen by the author; keywords are rejected.
    fn new_code(&mut self, what: &str) -> Parse<String> {
        let span = self.span();
        let name = self.ident(what)?;
        if RESERVED.contains(&name.as_str()) {
            return Err(Diag::error(
                span,
                format!("\"{name}\" adalah kata kunci, jadi tidak bisa dipakai sebagai {what}."),
            ));
        }
        if name.len() > 64 {
            return Err(Diag::error(span, "Kode maksimal 64 karakter."));
        }
        Ok(name)
    }

    fn string(&mut self, what: &str) -> Parse<String> {
        match self.peek() {
            Token::Str(text) => {
                let text = text.clone();
                self.advance();
                Ok(text)
            }
            _ => self.unexpected(&format!("{what} dalam tanda kutip")),
        }
    }

    fn text(&mut self, what: &str) -> Parse<Text> {
        let text = self.string(what)?;
        Ok(BTreeMap::from([(self.language.clone(), text)]))
    }

    fn integer(&mut self, what: &str) -> Parse<i64> {
        let negative = self.eat_sym("-");
        match *self.peek() {
            Token::Num(n) if n.fract() == 0.0 => {
                self.advance();
                Ok(if negative { -(n as i64) } else { n as i64 })
            }
            _ => self.unexpected(what),
        }
    }

    fn expect_end(&self) -> Parse<()> {
        match self.peek() {
            Token::Eof => Ok(()),
            _ => self.unexpected("akhir teks"),
        }
    }

    // ---- questionnaire

    fn form(&mut self) -> Parse<Questionnaire> {
        self.word("kuesioner")?;
        let span = self.span();
        let code = self.new_code("kode kuesioner")?;
        self.word("versi")?;
        let version_span = self.span();
        let version = self.integer("nomor versi")?;
        let version = u32::try_from(version)
            .ok()
            .filter(|v| (1..=100_000).contains(v))
            .ok_or_else(|| Diag::error(version_span, "Nomor versi mulai dari 1."))?;
        self.sym("{")?;

        if self.eat_word("bahasa") {
            self.language = self.ident("kode bahasa")?;
        }
        let title = if self.eat_word("judul") {
            self.text("judul kuesioner")?
        } else {
            Text::new()
        };
        let mut form = Questionnaire {
            code,
            version,
            language: self.language.clone(),
            title,
            code_lists: vec![],
            status: vec![],
            roster: vec![],
            variables: vec![],
            blocks: vec![],
            rules: vec![],
            scenarios: vec![],
            span,
            version_span,
        };
        while !self.eat_sym("}") {
            if self.eat_word("variabel") {
                self.variables(&mut form)?;
            } else if self.eat_word("blok") {
                let block = self.block()?;
                form.blocks.push(block);
            } else if self.eat_word("rule") {
                self.rules(&mut form)?;
            } else if self.eat_word("uji") {
                let test = self.test()?;
                form.scenarios.push(test);
            } else if self.is_word("bahasa") || self.is_word("judul") {
                return Err(Diag::error(
                    self.span(),
                    "Tulis bahasa lalu judul di awal kuesioner, sebelum bagian lain.",
                ));
            } else {
                return self.unexpected("\"variabel\", \"blok\", \"rule\", \"uji\", atau \"}\"");
            }
        }
        Ok(form)
    }

    // ---- variables

    fn variables(&mut self, form: &mut Questionnaire) -> Parse<()> {
        self.sym("{")?;
        while !self.eat_sym("}") {
            if self.eat_word("kode") {
                let list = self.code_list()?;
                form.code_lists.push(list);
            } else if self.eat_word("status") {
                let span = self.span();
                form.status.push(Status {
                    code: self.new_code("kode status")?,
                    label: self.text("label status")?,
                    span,
                });
            } else if self.eat_word("roster") {
                self.roster(form)?;
            } else {
                let variable = self.variable(None)?;
                form.variables.push(variable);
            }
        }
        Ok(())
    }

    fn code_list(&mut self) -> Parse<CodeList> {
        let span = self.span();
        let code = self.new_code("nama daftar kode")?;
        self.sym("{")?;
        let mut options = vec![];
        while !self.eat_sym("}") {
            let span = self.span();
            options.push(CodeOption {
                code: self.integer("kode berupa bilangan bulat")?,
                label: self.text("label pilihan")?,
                span,
            });
        }
        Ok(CodeList {
            code,
            options,
            span,
        })
    }

    fn roster(&mut self, form: &mut Questionnaire) -> Parse<()> {
        let span = self.span();
        let code = self.new_code("kode roster")?;
        let label = self.text("label roster")?;
        self.word("label")?;
        let row_label = self.ident("variabel untuk nama baris")?;
        let id = self.fixed_id()?.unwrap_or_else(|| format!("r_{code}"));
        self.sym("{")?;
        let concept = if self.eat_word("konsep") {
            Some(self.text("concept")?)
        } else {
            None
        };
        while !self.eat_sym("}") {
            let variable = self.variable(Some(&code))?;
            form.variables.push(variable);
        }
        form.roster.push(Roster {
            id,
            code,
            label,
            row_label,
            concept,
            span,
        });
        Ok(())
    }

    /// `id v_umur`: keeps the link with existing data when the code is renamed.
    fn fixed_id(&mut self) -> Parse<Option<String>> {
        if self.eat_word("id") {
            Ok(Some(self.new_code("ID tetap")?))
        } else {
            Ok(None)
        }
    }

    fn variable(&mut self, roster: Option<&str>) -> Parse<Variable> {
        let span = self.span();
        let code = self.new_code("kode variabel")?;
        let data_type = self.data_type()?;
        let mut variable = Variable {
            id: format!("v_{code}"),
            code,
            label: Text::new(),
            roster: roster.map(str::to_owned),
            data_type,
            width: None,
            decimals: None,
            min: None,
            max: None,
            unit: None,
            special_statuses: vec![],
            confidentiality: None,
            concept: None,
            formula: None,
            span,
        };
        loop {
            if matches!(self.peek(), Token::Str(_)) && variable.label.is_empty() {
                variable.label = self.text("label variabel")?;
            } else if self.eat_limit("lebar") {
                variable.width = Some(self.width_part()?);
                if self.eat_sym(",") {
                    variable.decimals = Some(self.width_part()?);
                }
            } else if self.eat_limit("min") {
                variable.min = Some(self.signed_number()?);
            } else if self.eat_limit("maks") {
                variable.max = Some(self.signed_number()?);
            } else if self.eat_word("satuan") {
                variable.unit = Some(self.string("unit")?);
            } else if self.eat_word("umum") {
                variable.confidentiality = Some(Confidentiality::Public);
            } else if self.eat_word("terbatas") {
                variable.confidentiality = Some(Confidentiality::Restricted);
            } else if self.eat_word("rahasia") {
                variable.confidentiality = Some(Confidentiality::Confidential);
            } else if self.eat_word("boleh") {
                loop {
                    let status = self.ident("status khusus")?;
                    variable.special_statuses.push(status);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
            } else if self.eat_word("konsep") {
                variable.concept = Some(self.text("concept")?);
            } else if self.eat_sym("=") {
                variable.formula = Some(self.expr()?);
            } else if let Some(id) = self.fixed_id()? {
                variable.id = id;
            } else {
                return Ok(variable);
            }
        }
    }

    /// Not reserved words: a variable may be called `lebar`, so a number must follow.
    fn eat_limit(&mut self, word: &str) -> bool {
        matches!(self.peek_next(), Token::Num(_) | Token::Sym("-")) && self.eat_word(word)
    }

    fn width_part(&mut self) -> Parse<u32> {
        let span = self.span();
        let n = self.signed_number()?;
        if n.fract() != 0.0 || !(0.0..=1e6).contains(&n) {
            return Err(Diag::error(span, "Lebar harus berupa bilangan bulat."));
        }
        Ok(n as u32)
    }

    fn signed_number(&mut self) -> Parse<f64> {
        let negative = self.eat_sym("-");
        let Token::Num(n) = *self.peek() else {
            return self.unexpected("sebuah angka");
        };
        self.advance();
        Ok(if negative { -n } else { n })
    }

    fn data_type(&mut self) -> Parse<DataType> {
        let span = self.span();
        let name = self.ident("tipe data")?;
        Ok(match name.as_str() {
            "teks" => DataType::Text,
            "bulat" => DataType::Integer,
            "desimal" => DataType::Decimal,
            "tanggal" => DataType::Date,
            "lokasi" => DataType::Location,
            "foto" => DataType::Photo,
            "audio" => DataType::Audio,
            "berkas" => DataType::File,
            "tanda" => {
                self.word("tangan")?;
                DataType::Signature
            }
            "pilihan" if self.eat_word("ganda") => DataType::MultipleChoice {
                code_list: self.ident("nama daftar kode")?,
            },
            "pilihan" => DataType::Choice {
                code_list: self.ident("nama daftar kode")?,
            },
            "rujukan" => {
                self.word("ke")?;
                let to_roster = self.ident("kode roster")?;
                let filter = if self.eat_word("di") {
                    self.word("mana")?;
                    Some(self.expr()?)
                } else {
                    None
                };
                let exclude_self = self.eat_word("kecuali");
                if exclude_self {
                    self.word("diri")?;
                    self.word("sendiri")?;
                }
                DataType::Reference {
                    to_roster,
                    filter,
                    exclude_self,
                }
            }
            _ => {
                return Err(Diag::error(
                    span,
                    format!(
                        "Tipe data \"{name}\" tidak dikenal. Pilihannya: teks, bulat, desimal, \
                         tanggal, pilihan, pilihan ganda, rujukan ke, lokasi, foto, audio, \
                         tanda tangan, berkas."
                    ),
                ));
            }
        })
    }

    // ---- blocks

    fn block(&mut self) -> Parse<Block> {
        let span = self.span();
        let code = self.new_code("kode blok")?;
        let title = self.text("judul blok")?;
        let (roster, block_mode) = if self.eat_word("daftar") {
            (Some(self.ident("kode roster")?), Some(BlockMode::ListRows))
        } else if self.eat_word("untuk") {
            self.word("setiap")?;
            (Some(self.ident("kode roster")?), Some(BlockMode::EachRow))
        } else {
            (None, None)
        };
        let fill_order = if roster.is_some() && self.eat_word("paralel") {
            FillOrder::Parallel
        } else {
            if roster.is_some() {
                self.eat_word("serial");
            }
            FillOrder::Serial
        };
        self.sym("{")?;
        let mut questions = vec![];
        while !self.eat_sym("}") {
            questions.push(self.question()?);
        }
        Ok(Block {
            id: format!("b_{code}"),
            code,
            title,
            roster,
            block_mode,
            fill_order,
            questions,
            span,
        })
    }

    fn question(&mut self) -> Parse<Question> {
        let span = self.span();
        let variable = self.ident("kode variabel atau \"}\"")?;
        let interview = self.text("teks pertanyaan")?;
        let mut question = Question {
            variable,
            text: QuestionText {
                interview,
                self_completion: None,
            },
            required: false,
            visible_if: None,
            span,
        };
        loop {
            if self.eat_word("wajib") {
                question.required = true;
            } else if self.eat_word("jika") {
                question.visible_if = Some(self.expr()?);
            } else if self.eat_word("mandiri") {
                question.text.self_completion = Some(self.text("teks mandiri")?);
            } else {
                return Ok(question);
            }
        }
    }

    // ---- rules

    fn rules(&mut self, form: &mut Questionnaire) -> Parse<()> {
        let roster = if self.eat_word("untuk") {
            Some(self.ident("kode roster")?)
        } else {
            None
        };
        self.sym("{")?;
        while !self.eat_sym("}") {
            let rule = self.rule(roster.clone())?;
            form.rules.push(rule);
        }
        Ok(())
    }

    fn rule(&mut self, roster: Option<String>) -> Parse<Rule> {
        let span = self.span();
        let code = self.new_code("nomor rule")?;
        let level = if self.eat_word("galat") {
            Level::Error
        } else if self.eat_word("peringatan") {
            Level::Warning
        } else if self.eat_word("info") {
            Level::Info
        } else {
            return self.unexpected("\"galat\", \"peringatan\", atau \"info\"");
        };
        let condition = self.expr()?;
        self.word("pada")?;
        let anchor = self.ident("variabel letak pesan")?;
        let when = if self.eat_word("di") {
            self.word("server")?;
            RuleTiming::Server
        } else if self.eat_word("saat") {
            if self.eat_word("mengisi") {
                RuleTiming::Filling
            } else if self.eat_word("kirim") {
                RuleTiming::Submit
            } else {
                return self.unexpected("\"mengisi\" atau \"kirim\"");
            }
        } else {
            return self.unexpected("\"saat mengisi\", \"saat kirim\", atau \"di server\"");
        };
        let ask_reason = self.eat_word("minta");
        if ask_reason {
            self.word("alasan")?;
        }
        let message = self.text("pesan rule")?;
        // `nama` is also common as a code, so it only counts as a keyword when followed by text.
        let name = if self.is_word("nama") && matches!(self.peek_next(), Token::Str(_)) {
            self.advance();
            Some(self.string("nama rule")?)
        } else {
            None
        };
        Ok(Rule {
            code,
            name,
            roster,
            level,
            when,
            condition,
            anchor,
            ask_reason,
            message,
            span,
        })
    }

    // ---- tests

    fn test(&mut self) -> Parse<Scenario> {
        let span = self.span();
        let name = self.string("nama skenario")?;
        self.sym("{")?;
        let (mut fills, mut expect) = (vec![], vec![]);
        while !self.eat_sym("}") {
            let span = self.span();
            if self.eat_word("isi") {
                let row = if self.is_sym("{") {
                    None
                } else {
                    Some(self.row()?)
                };
                self.sym("{")?;
                let mut values = vec![];
                while !self.eat_sym("}") {
                    let variable = self.ident("kode variabel atau \"}\"")?;
                    values.push((variable, self.value()?));
                    if !self.eat_sym(",") {
                        self.sym("}")?;
                        break;
                    }
                }
                fills.push(Fill { row, values, span });
            } else if self.eat_word("harap") {
                expect.push(self.expectation(span)?);
            } else {
                return self.unexpected("\"isi\", \"harap\", atau \"}\"");
            }
        }
        Ok(Scenario {
            name,
            fills,
            expect,
            span,
        })
    }

    /// `art[0]`
    fn row(&mut self) -> Parse<Row> {
        let roster = self.ident("kode roster")?;
        self.sym("[")?;
        let span = self.span();
        let index = usize::try_from(self.integer("nomor baris")?)
            .ok()
            .filter(|n| *n < 1000)
            .ok_or_else(|| Diag::error(span, "Nomor baris antara 0 dan 999."))?;
        self.sym("]")?;
        Ok(Row { roster, index })
    }

    fn value(&mut self) -> Parse<ScenarioValue> {
        match self.peek() {
            Token::Str(_) => Ok(ScenarioValue::Text(self.string("sebuah nilai")?)),
            Token::Num(n) => {
                let n = *n;
                self.advance();
                Ok(ScenarioValue::Number(n))
            }
            Token::Sym("-") => {
                self.advance();
                match *self.peek() {
                    Token::Num(n) => {
                        self.advance();
                        Ok(ScenarioValue::Number(-n))
                    }
                    _ => self.unexpected("sebuah angka"),
                }
            }
            Token::Sym("[") => {
                self.advance();
                let mut codes = vec![];
                while !self.eat_sym("]") {
                    codes.push(self.integer("kode pilihan")?);
                    if !self.eat_sym(",") {
                        self.sym("]")?;
                        break;
                    }
                }
                Ok(ScenarioValue::Multi(codes))
            }
            Token::Ident(_) if *self.peek_next() == Token::Sym("[") => {
                Ok(ScenarioValue::Row(self.row()?))
            }
            Token::Ident(_) => Ok(ScenarioValue::Status(self.ident("sebuah nilai")?)),
            _ => self.unexpected("sebuah nilai"),
        }
    }

    fn expectation(&mut self, start: Span) -> Parse<Expectation> {
        let expected = if self.eat_word("tampil") {
            Expected::Question {
                variable: self.ident("kode variabel")?,
                visible: true,
            }
        } else if self.eat_word("sembunyi") {
            Expected::Question {
                variable: self.ident("kode variabel")?,
                visible: false,
            }
        } else if self.eat_word("tanpa") {
            Expected::Rule {
                code: self.ident("nomor rule")?,
                triggered: false,
            }
        } else {
            let name = self.ident("nomor rule atau kode variabel")?;
            if self.eat_sym("=") {
                let equals = if self.eat_word("belum_diketahui") {
                    None
                } else {
                    Some(self.value()?)
                };
                Expected::Value {
                    variable: name,
                    equals,
                }
            } else {
                Expected::Rule {
                    code: name,
                    triggered: true,
                }
            }
        };
        let row = if self.eat_word("pada") {
            Some(self.row()?)
        } else {
            None
        };
        Ok(Expectation {
            expected,
            row,
            span: start.to(self.previous()),
        })
    }

    // ---- formulas

    fn expr(&mut self) -> Parse<Expr> {
        self.nodes = 0;
        self.binary(1)
    }

    fn node(&mut self, kind: Kind, start: Span) -> Parse<Expr> {
        let span = start.to(self.previous());
        self.count_node(span)?;
        Ok(Expr { kind, span })
    }

    fn count_node(&mut self, span: Span) -> Parse<()> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(Diag::error(
                span,
                "Rumus terlalu panjang. Pecah menjadi beberapa variabel hitungan.",
            ));
        }
        Ok(())
    }

    fn operator(&self) -> Option<Op> {
        Some(match self.peek() {
            Token::Ident(word) => match word.as_str() {
                "atau" => Op::Or,
                "dan" => Op::And,
                "memuat" => Op::Has,
                _ => return None,
            },
            Token::Sym(symbol) => match *symbol {
                "=" => Op::Eq,
                "!=" => Op::Ne,
                "<" => Op::Lt,
                "<=" => Op::Le,
                ">" => Op::Gt,
                ">=" => Op::Ge,
                "+" => Op::Add,
                "-" => Op::Sub,
                "*" => Op::Mul,
                "/" => Op::Div,
                _ => return None,
            },
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> Parse<Expr> {
        let start = self.span();
        let mut left = self.unary(min)?;
        while let Some(op) = self.operator().filter(|op| op.precedence() >= min) {
            let level = op.precedence();
            self.advance();
            let right = self.binary(level + 1)?;
            left = self.node(Kind::Bin(op, Box::new(left), Box::new(right)), start)?;
            if level == 4 && self.operator().is_some_and(|op| op.precedence() == 4) {
                return Err(Diag::error(
                    self.span(),
                    "Perbandingan tidak bisa dirangkai. Sambungkan dengan \"dan\".",
                ));
            }
        }
        Ok(left)
    }

    /// Every level of parentheses, functions, and unary operators goes through this function.
    fn unary(&mut self, min: u8) -> Parse<Expr> {
        if self.depth == MAX_DEPTH {
            return Err(Diag::error(
                self.span(),
                "Rumus terlalu bertumpuk. Pecah menjadi beberapa variabel hitungan.",
            ));
        }
        self.depth += 1;
        let result = self.unary_inner(min);
        self.depth -= 1;
        result
    }

    fn unary_inner(&mut self, min: u8) -> Parse<Expr> {
        let start = self.span();
        if self.is_word("bukan") && min <= 3 {
            self.advance();
            let inner = self.binary(3)?;
            return self.node(Kind::Not(Box::new(inner)), start);
        }
        if self.eat_sym("-") {
            let inner = self.unary(7)?;
            return self.node(Kind::Neg(Box::new(inner)), start);
        }
        self.primary()
    }

    fn primary(&mut self) -> Parse<Expr> {
        let start = self.span();
        let name = match self.peek().clone() {
            Token::Num(n) => {
                self.advance();
                return self.node(Kind::Num(n), start);
            }
            Token::Str(text) => {
                self.advance();
                return self.node(Kind::Text(text), start);
            }
            Token::Sym("(") => {
                self.advance();
                let inner = self.binary(1)?;
                self.sym(")")?;
                return Ok(inner);
            }
            Token::Ident(name) => name,
            _ => return self.unexpected("nilai atau variabel"),
        };
        if *self.peek_next() == Token::Sym("(") {
            self.advance();
            self.advance();
            let kind = match name.as_str() {
                "jumlah" => {
                    // Every level multiplies the cost by the number of rows.
                    if self.in_count {
                        return Err(Diag::error(
                            start,
                            "jumlah(...) tidak bisa dipakai di dalam jumlah(...) lain. \
                             Simpan dulu di variabel hitungan.",
                        ));
                    }
                    let roster = self.ident("kode roster")?;
                    let cond = if self.eat_word("di") {
                        self.word("mana")?;
                        self.in_count = true;
                        let cond = self.binary(1)?;
                        self.in_count = false;
                        Some(Box::new(cond))
                    } else {
                        None
                    };
                    Kind::Count(roster, cond)
                }
                "tanggal" => Kind::Date(self.string("tanggal seperti \"2026-12-31\"")?),
                "panjang" => Kind::Call(Func::Length, Box::new(self.binary(1)?)),
                "ganda" => Kind::Call(Func::Duplicate, Box::new(self.binary(1)?)),
                "terisi" => Kind::Call(Func::Filled, Box::new(self.binary(1)?)),
                _ => {
                    return Err(Diag::error(
                        start,
                        format!(
                            "Fungsi \"{name}\" tidak dikenal. Pilihannya: jumlah, panjang, \
                             terisi, tanggal, ganda."
                        ),
                    ));
                }
            };
            self.sym(")")?;
            return self.node(kind, start);
        }
        if RESERVED.contains(&name.as_str()) {
            return self.unexpected("nilai atau variabel");
        }
        self.advance();
        if self.eat_sym(".") {
            let field = self.ident("kode variabel anggota yang dirujuk")?;
            return self.node(Kind::Field(name, field), start);
        }
        self.node(Kind::Var(name), start)
    }
}
