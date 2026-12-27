//! Tipe pesan bersama server dan pengisi (web sekarang, perangkat Android nanti).
//!
//! Isian dikirim sebagai peristiwa ber-ID unik, sehingga kiriman yang sama aman diulang.

use agora_form::{BarisIsian, Isian, Jawaban};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// Satu perubahan pada isian. Semua rujukan memakai ID tetap, bukan kode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "jenis", rename_all = "snake_case")]
pub enum Perubahan {
    Jawab {
        roster: Option<String>,
        baris: Option<String>,
        variabel: String,
        /// Kosong berarti jawabannya dihapus.
        #[schema(value_type = Option<Object>)]
        jawaban: Option<Jawaban>,
    },
    TambahBaris {
        roster: String,
        baris: String,
    },
    HapusBaris {
        roster: String,
        baris: String,
    },
    Alasan {
        kunci: String,
        teks: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Peristiwa {
    pub id: Uuid,
    /// Jam di perangkat pengisi.
    #[serde(with = "time::serde::rfc3339")]
    pub waktu: OffsetDateTime,
    pub perubahan: Perubahan,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Kiriman {
    pub peristiwa: Vec<Peristiwa>,
}

/// Balasan server. Pengirim boleh menghapus salinannya setelah menerima ini.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Diterima {
    /// Jumlah peristiwa yang belum pernah diterima sebelumnya.
    pub baru: usize,
    /// Nomor urut peristiwa terakhir di dokumen ini.
    pub urutan: i64,
}

/// Menerapkan satu perubahan. Perubahan pada baris yang sudah dihapus diabaikan.
pub fn terapkan(isian: &mut Isian, perubahan: &Perubahan) {
    match perubahan {
        Perubahan::Jawab {
            roster,
            baris,
            variabel,
            jawaban,
        } => {
            let values = match (roster, baris) {
                (Some(roster), Some(key)) => {
                    let rows = isian.baris.get_mut(roster).into_iter().flatten();
                    let Some(row) = rows.into_iter().find(|r| r.kunci == *key) else {
                        return;
                    };
                    &mut row.nilai
                }
                _ => &mut isian.nilai,
            };
            match jawaban {
                Some(answer) => {
                    values.insert(variabel.clone(), answer.clone());
                }
                None => {
                    values.remove(variabel);
                }
            }
        }
        Perubahan::TambahBaris { roster, baris } => {
            let rows = isian.baris.entry(roster.clone()).or_default();
            if rows.iter().all(|r| r.kunci != *baris) {
                rows.push(BarisIsian {
                    kunci: baris.clone(),
                    ..Default::default()
                });
            }
        }
        Perubahan::HapusBaris { roster, baris } => {
            if let Some(rows) = isian.baris.get_mut(roster) {
                rows.retain(|r| r.kunci != *baris);
            }
        }
        Perubahan::Alasan { kunci, teks } => {
            isian.alasan.insert(kunci.clone(), teks.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baris_terhapus_tidak_hidup_lagi() {
        let mut isian = Isian::default();
        let row = |hapus: bool| {
            let (roster, baris) = ("r_art".to_owned(), "a".to_owned());
            if hapus {
                Perubahan::HapusBaris { roster, baris }
            } else {
                Perubahan::TambahBaris { roster, baris }
            }
        };
        let answer = Perubahan::Jawab {
            roster: Some("r_art".into()),
            baris: Some("a".into()),
            variabel: "v_umur".into(),
            jawaban: Some(Jawaban::Status("tidak_tahu".into())),
        };
        terapkan(&mut isian, &row(false));
        terapkan(&mut isian, &row(false));
        terapkan(&mut isian, &answer);
        assert_eq!(isian.baris["r_art"].len(), 1);
        assert_eq!(isian.baris["r_art"][0].nilai.len(), 1);
        terapkan(&mut isian, &row(true));
        terapkan(&mut isian, &answer);
        assert!(isian.baris["r_art"].is_empty());
    }
}
