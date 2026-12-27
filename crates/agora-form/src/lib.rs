//! Mesin kuesioner AGORA (M04), tanpa I/O, untuk native dan WASM.
//!
//! Alurnya: teks → [`Kuesioner`] (bentuk kanonik, sama dengan JSON) → [`Form`] (sudah
//! diperiksa) → [`Tampilan`] untuk satu [`Isian`]. Mesin tidak mengakses jaringan, jam, atau
//! berkas, sehingga hasilnya sama di server, browser, dan ponsel.

mod check;
mod compare;
mod date;
mod diag;
mod eval;
mod expr;
mod lexer;
mod model;
mod parser;
mod printer;
mod scenario;
mod server;
mod view;

pub use check::Form;
pub use diag::{Masalah, Tingkat};
pub use eval::{BarisIsian, Isian, Jawaban};
pub use model::*;
pub use scenario::HasilUji;
pub use server::{Letak, Sel, daftar_kode, periksa_server, sel, variabel_ganda};
pub use view::{Mode, Pesan, Posisi, Tampilan, view as tampilkan};

/// Contoh dari dokumen rancangan.
pub const CONTOH: &str = include_str!("../contoh/pendataan_keluarga.txt");

/// Hasil pemeriksaan satu teks kuesioner.
#[derive(Debug)]
pub struct Periksa {
    pub masalah: Vec<Masalah>,
    pub uji: Vec<HasilUji>,
    /// Ada selama penulisannya benar, walaupun isinya masih bermasalah.
    pub kepala: Option<Kepala>,
    /// Hanya ada bila tidak ada galat.
    pub form: Option<Form>,
}

#[derive(Clone, Debug)]
pub struct Kepala {
    pub kode: String,
    pub judul: String,
    pub versi: u32,
}

impl Periksa {
    /// Tanpa galat dan semua skenario lulus.
    pub fn siap_terbit(&self) -> bool {
        self.form.is_some()
            && self.masalah.iter().all(|m| m.tingkat != Tingkat::Galat)
            && self.uji.iter().all(|u| u.lulus)
    }
}

/// Memeriksa teks. `sebelumnya` adalah versi terbit terakhir, bila ada.
pub fn periksa(source: &str, sebelumnya: Option<&str>) -> Periksa {
    let model = match parser::parse(source) {
        Ok(model) => model,
        Err(diag) => {
            return Periksa {
                masalah: diag::locate(source, vec![diag]),
                uji: vec![],
                kepala: None,
                form: None,
            };
        }
    };
    let title = model
        .judul
        .get(&model.bahasa)
        .filter(|t| !t.trim().is_empty());
    let kepala = Kepala {
        kode: model.kode.clone(),
        judul: title.unwrap_or(&model.kode).clone(),
        versi: model.versi,
    };
    let mut changes = vec![];
    if let Some(old) = sebelumnya.and_then(|s| parser::parse(s).ok()) {
        changes = compare::compare(&old, &model);
    }
    let (form, mut diags) = check::check(model);
    diags.extend(changes);
    Periksa {
        masalah: diag::locate(source, diags),
        uji: form.as_ref().map(scenario::run).unwrap_or_default(),
        kepala: Some(kepala),
        form,
    }
}

/// Bentuk kanonik dari teks yang penulisannya benar, walaupun isinya masih bermasalah.
pub fn urai(source: &str) -> Option<Kuesioner> {
    parser::parse(source).ok()
}

/// Bentuk teks dari bentuk kanonik. Komentar di teks asal tidak ikut.
pub fn tulis(model: &Kuesioner) -> String {
    printer::print(model)
}

/// Teks yang sama dengan nomor versi baru; komentar dan tata letak tetap.
pub fn ganti_versi(source: &str, versi: u32) -> Option<String> {
    let span = parser::parse(source).ok()?.span_versi;
    let mut text = source.to_owned();
    text.replace_range(span.start..span.end, &versi.to_string());
    Some(text)
}

/// Apakah teks boleh dipakai sebagai kode kuesioner atau variabel.
pub fn kode_sah(kode: &str) -> bool {
    let mut chars = kode.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && kode.len() <= 64
        && !parser::RESERVED.contains(&kode)
}

/// Contoh pendataan keluarga dengan kode dan judul sendiri.
pub fn contoh(kode: &str, judul: &str) -> String {
    CONTOH.replacen("pendataan_keluarga", kode, 1).replacen(
        "\"Pendataan keluarga\"",
        &expr::quote(judul),
        1,
    )
}

/// Kuesioner awal yang sudah bisa diperiksa dan dipratinjau.
pub fn kerangka(kode: &str, judul: &str) -> String {
    let judul = expr::quote(judul);
    format!(
        r#"kuesioner {kode} versi 1 {{
  bahasa id
  judul {judul}

  # Apa yang disimpan
  variabel {{
    kode ya_tidak {{ 1 "Ya" 2 "Tidak" }}

    nama     teks               "Nama responden"  rahasia
    umur     bulat satuan "tahun"  "Umur"  umum  boleh tidak_tahu
    bekerja  pilihan ya_tidak   "Bekerja seminggu terakhir"  umum
  }}

  # Apa yang ditanyakan, dan kapan
  blok utama "I. Keterangan responden" {{
    nama     "Siapa nama Anda?"  wajib
    umur     "Berapa umur {{nama}}?"  wajib
    bekerja  "Apakah {{nama}} bekerja seminggu terakhir?"  wajib  jika umur >= 15
  }}

  # Apa yang harus diperiksa. Tulis kondisi yang salah.
  rule {{
    R01 galat umur < 0 atau umur > 120
        pada umur  saat mengisi
        "Umur harus 0 sampai 120"
  }}

  uji "umur 121 ditolak" {{
    isi {{ umur 121 }}
    harap R01
  }}
}}
"#
    )
}
