//! Pengurai teks kuesioner. Berhenti di kesalahan penulisan pertama.

use std::collections::BTreeMap;

use crate::diag::{Diag, Span, Tingkat};
use crate::expr::{Expr, Func, Kind, Op};
use crate::lexer::{Token, lex};
use crate::model::*;

type Parse<T> = Result<T, Diag>;

/// Tidak boleh dipakai sebagai kode variabel, blok, dan sejenisnya.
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

/// Batas ukuran satu rumus, supaya rumus ekstrem tidak menghabiskan tumpukan memori.
const MAX_NODES: usize = 400;
const MAX_DEPTH: usize = 40;

pub fn parse(source: &str) -> Parse<Kuesioner> {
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

    // ---- alat bantu token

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
        // Eof selalu tersisa di akhir.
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

    /// Kode baru yang dibuat penyusun; kata kunci ditolak.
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

    fn text(&mut self, what: &str) -> Parse<Teks> {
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

    // ---- kuesioner

    fn form(&mut self) -> Parse<Kuesioner> {
        self.word("kuesioner")?;
        let span = self.span();
        let kode = self.new_code("kode kuesioner")?;
        self.word("versi")?;
        let span_versi = self.span();
        let versi = self.integer("nomor versi")?;
        let versi = u32::try_from(versi)
            .ok()
            .filter(|v| (1..=100_000).contains(v))
            .ok_or_else(|| Diag::error(span_versi, "Nomor versi mulai dari 1."))?;
        self.sym("{")?;

        if self.eat_word("bahasa") {
            self.language = self.ident("kode bahasa")?;
        }
        let judul = if self.eat_word("judul") {
            self.text("judul kuesioner")?
        } else {
            Teks::new()
        };
        let mut form = Kuesioner {
            kode,
            versi,
            bahasa: self.language.clone(),
            judul,
            daftar_kode: vec![],
            status: vec![],
            roster: vec![],
            variabel: vec![],
            blok: vec![],
            rule: vec![],
            uji: vec![],
            span,
            span_versi,
        };
        while !self.eat_sym("}") {
            if self.eat_word("variabel") {
                self.variables(&mut form)?;
            } else if self.eat_word("blok") {
                let block = self.block()?;
                form.blok.push(block);
            } else if self.eat_word("rule") {
                self.rules(&mut form)?;
            } else if self.eat_word("uji") {
                let test = self.test()?;
                form.uji.push(test);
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

    // ---- variabel

    fn variables(&mut self, form: &mut Kuesioner) -> Parse<()> {
        self.sym("{")?;
        while !self.eat_sym("}") {
            if self.eat_word("kode") {
                let list = self.code_list()?;
                form.daftar_kode.push(list);
            } else if self.eat_word("status") {
                let span = self.span();
                form.status.push(Status {
                    kode: self.new_code("kode status")?,
                    label: self.text("label status")?,
                    span,
                });
            } else if self.eat_word("roster") {
                self.roster(form)?;
            } else {
                let variable = self.variable(None)?;
                form.variabel.push(variable);
            }
        }
        Ok(())
    }

    fn code_list(&mut self) -> Parse<DaftarKode> {
        let span = self.span();
        let kode = self.new_code("nama daftar kode")?;
        self.sym("{")?;
        let mut pilihan = vec![];
        while !self.eat_sym("}") {
            let span = self.span();
            pilihan.push(Pilihan {
                kode: self.integer("kode berupa bilangan bulat")?,
                label: self.text("label pilihan")?,
                span,
            });
        }
        Ok(DaftarKode {
            kode,
            pilihan,
            span,
        })
    }

    fn roster(&mut self, form: &mut Kuesioner) -> Parse<()> {
        let span = self.span();
        let kode = self.new_code("kode roster")?;
        let label = self.text("label roster")?;
        self.word("label")?;
        let label_baris = self.ident("variabel untuk nama baris")?;
        let id = self.fixed_id()?.unwrap_or_else(|| format!("r_{kode}"));
        self.sym("{")?;
        let konsep = if self.eat_word("konsep") {
            Some(self.text("konsep")?)
        } else {
            None
        };
        while !self.eat_sym("}") {
            let variable = self.variable(Some(&kode))?;
            form.variabel.push(variable);
        }
        form.roster.push(Roster {
            id,
            kode,
            label,
            label_baris,
            konsep,
            span,
        });
        Ok(())
    }

    /// `id v_umur`: menjaga hubungan dengan data lama saat kode berganti nama.
    fn fixed_id(&mut self) -> Parse<Option<String>> {
        if self.eat_word("id") {
            Ok(Some(self.new_code("ID tetap")?))
        } else {
            Ok(None)
        }
    }

    fn variable(&mut self, roster: Option<&str>) -> Parse<Variabel> {
        let span = self.span();
        let kode = self.new_code("kode variabel")?;
        let tipe = self.data_type()?;
        let mut variable = Variabel {
            id: format!("v_{kode}"),
            kode,
            label: Teks::new(),
            roster: roster.map(str::to_owned),
            tipe,
            satuan: None,
            status_khusus: vec![],
            kerahasiaan: None,
            konsep: None,
            rumus: None,
            span,
        };
        loop {
            if matches!(self.peek(), Token::Str(_)) && variable.label.is_empty() {
                variable.label = self.text("label variabel")?;
            } else if self.eat_word("satuan") {
                variable.satuan = Some(self.string("satuan")?);
            } else if self.eat_word("umum") {
                variable.kerahasiaan = Some(Kerahasiaan::Umum);
            } else if self.eat_word("terbatas") {
                variable.kerahasiaan = Some(Kerahasiaan::Terbatas);
            } else if self.eat_word("rahasia") {
                variable.kerahasiaan = Some(Kerahasiaan::Rahasia);
            } else if self.eat_word("boleh") {
                loop {
                    let status = self.ident("status khusus")?;
                    variable.status_khusus.push(status);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
            } else if self.eat_word("konsep") {
                variable.konsep = Some(self.text("konsep")?);
            } else if self.eat_sym("=") {
                variable.rumus = Some(self.expr()?);
            } else if let Some(id) = self.fixed_id()? {
                variable.id = id;
            } else {
                return Ok(variable);
            }
        }
    }

    fn data_type(&mut self) -> Parse<Tipe> {
        let span = self.span();
        let name = self.ident("tipe data")?;
        Ok(match name.as_str() {
            "teks" => Tipe::Teks,
            "bulat" => Tipe::Bulat,
            "desimal" => Tipe::Desimal,
            "tanggal" => Tipe::Tanggal,
            "lokasi" => Tipe::Lokasi,
            "foto" => Tipe::Foto,
            "audio" => Tipe::Audio,
            "berkas" => Tipe::Berkas,
            "tanda" => {
                self.word("tangan")?;
                Tipe::TandaTangan
            }
            "pilihan" if self.eat_word("ganda") => Tipe::PilihanGanda {
                daftar_kode: self.ident("nama daftar kode")?,
            },
            "pilihan" => Tipe::Pilihan {
                daftar_kode: self.ident("nama daftar kode")?,
            },
            "rujukan" => {
                self.word("ke")?;
                let ke = self.ident("kode roster")?;
                let saring = if self.eat_word("di") {
                    self.word("mana")?;
                    Some(self.expr()?)
                } else {
                    None
                };
                let kecuali_diri = self.eat_word("kecuali");
                if kecuali_diri {
                    self.word("diri")?;
                    self.word("sendiri")?;
                }
                Tipe::Rujukan {
                    ke,
                    saring,
                    kecuali_diri,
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

    // ---- blok

    fn block(&mut self) -> Parse<Blok> {
        let span = self.span();
        let kode = self.new_code("kode blok")?;
        let judul = self.text("judul blok")?;
        let (roster, cara) = if self.eat_word("daftar") {
            (Some(self.ident("kode roster")?), Some(Cara::DaftarBaris))
        } else if self.eat_word("untuk") {
            self.word("setiap")?;
            (Some(self.ident("kode roster")?), Some(Cara::TiapBaris))
        } else {
            (None, None)
        };
        self.sym("{")?;
        let mut pertanyaan = vec![];
        while !self.eat_sym("}") {
            pertanyaan.push(self.question()?);
        }
        Ok(Blok {
            id: format!("b_{kode}"),
            kode,
            judul,
            roster,
            cara,
            pertanyaan,
            span,
        })
    }

    fn question(&mut self) -> Parse<Pertanyaan> {
        let span = self.span();
        let variabel = self.ident("kode variabel atau \"}\"")?;
        let wawancara = self.text("teks pertanyaan")?;
        let mut question = Pertanyaan {
            variabel,
            teks: TeksTanya {
                wawancara,
                mandiri: None,
            },
            wajib: false,
            tampil_bila: None,
            span,
        };
        loop {
            if self.eat_word("wajib") {
                question.wajib = true;
            } else if self.eat_word("jika") {
                question.tampil_bila = Some(self.expr()?);
            } else if self.eat_word("mandiri") {
                question.teks.mandiri = Some(self.text("teks mandiri")?);
            } else {
                return Ok(question);
            }
        }
    }

    // ---- rule

    fn rules(&mut self, form: &mut Kuesioner) -> Parse<()> {
        let roster = if self.eat_word("untuk") {
            Some(self.ident("kode roster")?)
        } else {
            None
        };
        self.sym("{")?;
        while !self.eat_sym("}") {
            let rule = self.rule(roster.clone())?;
            form.rule.push(rule);
        }
        Ok(())
    }

    fn rule(&mut self, roster: Option<String>) -> Parse<Rule> {
        let span = self.span();
        let kode = self.new_code("nomor rule")?;
        let tingkat = if self.eat_word("galat") {
            Tingkat::Galat
        } else if self.eat_word("peringatan") {
            Tingkat::Peringatan
        } else if self.eat_word("info") {
            Tingkat::Info
        } else {
            return self.unexpected("\"galat\", \"peringatan\", atau \"info\"");
        };
        let bila = self.expr()?;
        self.word("pada")?;
        let pada = self.ident("variabel letak pesan")?;
        let waktu = if self.eat_word("di") {
            self.word("server")?;
            Waktu::Server
        } else if self.eat_word("saat") {
            if self.eat_word("mengisi") {
                Waktu::Mengisi
            } else if self.eat_word("kirim") {
                Waktu::Kirim
            } else {
                return self.unexpected("\"mengisi\" atau \"kirim\"");
            }
        } else {
            return self.unexpected("\"saat mengisi\", \"saat kirim\", atau \"di server\"");
        };
        let minta_alasan = self.eat_word("minta");
        if minta_alasan {
            self.word("alasan")?;
        }
        let pesan = self.text("pesan rule")?;
        // `nama` juga lazim dipakai sebagai kode, jadi baru dianggap kata kunci bila diikuti teks.
        let nama = if self.is_word("nama") && matches!(self.peek_next(), Token::Str(_)) {
            self.advance();
            Some(self.string("nama rule")?)
        } else {
            None
        };
        Ok(Rule {
            kode,
            nama,
            roster,
            tingkat,
            waktu,
            bila,
            pada,
            minta_alasan,
            pesan,
            span,
        })
    }

    // ---- uji

    fn test(&mut self) -> Parse<Uji> {
        let span = self.span();
        let nama = self.string("nama skenario")?;
        self.sym("{")?;
        let (mut isi, mut harap) = (vec![], vec![]);
        while !self.eat_sym("}") {
            let span = self.span();
            if self.eat_word("isi") {
                let baris = if self.is_sym("{") {
                    None
                } else {
                    Some(self.row()?)
                };
                self.sym("{")?;
                let mut nilai = vec![];
                while !self.eat_sym("}") {
                    let variable = self.ident("kode variabel atau \"}\"")?;
                    nilai.push((variable, self.value()?));
                    if !self.eat_sym(",") {
                        self.sym("}")?;
                        break;
                    }
                }
                isi.push(Isi { baris, nilai, span });
            } else if self.eat_word("harap") {
                harap.push(self.expectation(span)?);
            } else {
                return self.unexpected("\"isi\", \"harap\", atau \"}\"");
            }
        }
        Ok(Uji {
            nama,
            isi,
            harap,
            span,
        })
    }

    /// `art[0]`
    fn row(&mut self) -> Parse<Baris> {
        let roster = self.ident("kode roster")?;
        self.sym("[")?;
        let span = self.span();
        let urutan = usize::try_from(self.integer("nomor baris")?)
            .ok()
            .filter(|n| *n < 1000)
            .ok_or_else(|| Diag::error(span, "Nomor baris antara 0 dan 999."))?;
        self.sym("]")?;
        Ok(Baris { roster, urutan })
    }

    fn value(&mut self) -> Parse<NilaiUji> {
        match self.peek() {
            Token::Str(_) => Ok(NilaiUji::Teks(self.string("nilai")?)),
            Token::Num(n) => {
                let n = *n;
                self.advance();
                Ok(NilaiUji::Angka(n))
            }
            Token::Sym("-") => {
                self.advance();
                match *self.peek() {
                    Token::Num(n) => {
                        self.advance();
                        Ok(NilaiUji::Angka(-n))
                    }
                    _ => self.unexpected("bilangan"),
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
                Ok(NilaiUji::Ganda(codes))
            }
            Token::Ident(_) if *self.peek_next() == Token::Sym("[") => {
                Ok(NilaiUji::Baris(self.row()?))
            }
            Token::Ident(_) => Ok(NilaiUji::Status(self.ident("nilai")?)),
            _ => self.unexpected("nilai"),
        }
    }

    fn expectation(&mut self, start: Span) -> Parse<Harap> {
        let hal = if self.eat_word("tampil") {
            HalHarap::Pertanyaan {
                variabel: self.ident("kode variabel")?,
                tampil: true,
            }
        } else if self.eat_word("sembunyi") {
            HalHarap::Pertanyaan {
                variabel: self.ident("kode variabel")?,
                tampil: false,
            }
        } else if self.eat_word("tanpa") {
            HalHarap::Rule {
                kode: self.ident("nomor rule")?,
                muncul: false,
            }
        } else {
            let name = self.ident("nomor rule atau kode variabel")?;
            if self.eat_sym("=") {
                let sama = if self.eat_word("belum_diketahui") {
                    None
                } else {
                    Some(self.value()?)
                };
                HalHarap::Nilai {
                    variabel: name,
                    sama,
                }
            } else {
                HalHarap::Rule {
                    kode: name,
                    muncul: true,
                }
            }
        };
        let baris = if self.eat_word("pada") {
            Some(self.row()?)
        } else {
            None
        };
        Ok(Harap {
            hal,
            baris,
            span: start.to(self.previous()),
        })
    }

    // ---- rumus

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

    /// Setiap tingkat kurung, fungsi, dan operator tunggal melewati fungsi ini.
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
                    // Setiap tingkat mengalikan biaya hitung dengan banyaknya baris.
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
