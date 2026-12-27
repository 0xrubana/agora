//! Bentuk kanonik kuesioner. Nama kolom JSON mengikuti dokumen rancangan.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::diag::{Span, Tingkat};
use crate::expr::Expr;

/// Teks per bahasa, misalnya `{"id": "Umur"}`.
pub type Teks = BTreeMap<String, String>;

pub const STATUS_BAWAAN: [(&str, &str); 3] = [
    ("tidak_tahu", "Tidak tahu"),
    ("menolak", "Menolak menjawab"),
    ("tidak_berlaku", "Tidak berlaku"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kuesioner {
    pub kode: String,
    pub versi: u32,
    pub bahasa: String,
    pub judul: Teks,
    pub daftar_kode: Vec<DaftarKode>,
    /// Status khusus selain bawaan.
    pub status: Vec<Status>,
    pub roster: Vec<Roster>,
    pub variabel: Vec<Variabel>,
    pub blok: Vec<Blok>,
    pub rule: Vec<Rule>,
    pub uji: Vec<Uji>,
    #[serde(skip)]
    pub span: Span,
    #[serde(skip)]
    pub span_versi: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DaftarKode {
    pub kode: String,
    pub pilihan: Vec<Pilihan>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pilihan {
    pub kode: i64,
    pub label: Teks,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub kode: String,
    pub label: Teks,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roster {
    pub id: String,
    pub kode: String,
    pub label: Teks,
    /// Variabel yang menjadi nama baris.
    pub label_baris: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub konsep: Option<Teks>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variabel {
    /// Tetap antarversi, walaupun kodenya berganti.
    pub id: String,
    pub kode: String,
    pub label: Teks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    #[serde(flatten)]
    pub tipe: Tipe,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub satuan: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub status_khusus: Vec<String>,
    pub kerahasiaan: Option<Kerahasiaan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub konsep: Option<Teks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rumus: Option<Expr>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipe", rename_all = "snake_case")]
pub enum Tipe {
    Teks,
    Bulat,
    Desimal,
    Tanggal,
    Pilihan {
        daftar_kode: String,
    },
    PilihanGanda {
        daftar_kode: String,
    },
    Rujukan {
        ke: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        saring: Option<Expr>,
        #[serde(default)]
        kecuali_diri: bool,
    },
    Lokasi,
    Foto,
    Audio,
    TandaTangan,
    Berkas,
}

impl Tipe {
    /// Nama seperti ditulis di teks kuesioner.
    pub fn nama(&self) -> &'static str {
        match self {
            Tipe::Teks => "teks",
            Tipe::Bulat => "bulat",
            Tipe::Desimal => "desimal",
            Tipe::Tanggal => "tanggal",
            Tipe::Pilihan { .. } => "pilihan",
            Tipe::PilihanGanda { .. } => "pilihan ganda",
            Tipe::Rujukan { .. } => "rujukan",
            Tipe::Lokasi => "lokasi",
            Tipe::Foto => "foto",
            Tipe::Audio => "audio",
            Tipe::TandaTangan => "tanda tangan",
            Tipe::Berkas => "berkas",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kerahasiaan {
    Umum,
    Terbatas,
    Rahasia,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cara {
    /// Menambah dan menghapus baris roster.
    DaftarBaris,
    /// Bertanya ulang untuk setiap baris yang sudah ada.
    TiapBaris,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blok {
    pub id: String,
    pub kode: String,
    pub judul: Teks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cara: Option<Cara>,
    pub pertanyaan: Vec<Pertanyaan>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pertanyaan {
    pub variabel: String,
    pub teks: TeksTanya,
    pub wajib: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tampil_bila: Option<Expr>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeksTanya {
    pub wawancara: Teks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mandiri: Option<Teks>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waktu {
    Mengisi,
    Kirim,
    Server,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub kode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nama: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<String>,
    pub tingkat: Tingkat,
    pub waktu: Waktu,
    /// Kondisi yang ditandai sebagai masalah.
    pub bila: Expr,
    pub pada: String,
    #[serde(default)]
    pub minta_alasan: bool,
    pub pesan: Teks,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Uji {
    pub nama: String,
    pub isi: Vec<Isi>,
    pub harap: Vec<Harap>,
    #[serde(skip)]
    pub span: Span,
}

/// Baris roster pada skenario uji, misalnya `art[0]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Baris {
    pub roster: String,
    pub urutan: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Isi {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baris: Option<Baris>,
    pub nilai: Vec<(String, NilaiUji)>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NilaiUji {
    Angka(f64),
    Teks(String),
    Ganda(Vec<i64>),
    Status(String),
    Baris(Baris),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Harap {
    #[serde(flatten)]
    pub hal: HalHarap,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baris: Option<Baris>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HalHarap {
    Rule {
        kode: String,
        muncul: bool,
    },
    Pertanyaan {
        variabel: String,
        tampil: bool,
    },
    /// Tanpa nilai berarti belum diketahui.
    Nilai {
        variabel: String,
        sama: Option<NilaiUji>,
    },
}
