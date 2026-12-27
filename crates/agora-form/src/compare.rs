//! Membandingkan dengan versi terbit sebelumnya, supaya data lama tetap terhubung.

use crate::diag::Diag;
use crate::model::{Kuesioner, Tipe};

fn list<'a>(form: &'a Kuesioner, tipe: &Tipe) -> Option<&'a crate::model::DaftarKode> {
    let (Tipe::Pilihan { daftar_kode } | Tipe::PilihanGanda { daftar_kode }) = tipe else {
        return None;
    };
    form.daftar_kode.iter().find(|l| l.kode == *daftar_kode)
}

pub fn compare(old: &Kuesioner, new: &Kuesioner) -> Vec<Diag> {
    let mut diags = vec![];
    for before in &old.variabel {
        let Some(after) = new.variabel.iter().find(|v| v.id == before.id) else {
            diags.push(Diag::warning(
                new.span,
                format!(
                    "Variabel \"{}\" dari versi {} tidak ada lagi. Bila hanya berganti nama, \
                     tambahkan \"id {}\" pada variabel barunya.",
                    before.kode, old.versi, before.id
                ),
            ));
            continue;
        };
        if before.tipe.nama() != after.tipe.nama() {
            diags.push(Diag::error(
                after.span,
                format!(
                    "Tipe \"{}\" berubah dari {} menjadi {}, sehingga data lama tidak cocok. \
                     Buat variabel baru dengan ID lain.",
                    after.kode,
                    before.tipe.nama(),
                    after.tipe.nama()
                ),
            ));
            continue;
        }
        let roster = |form: &Kuesioner, code: &Option<String>| {
            let found = form.roster.iter().find(|r| Some(&r.kode) == code.as_ref());
            found.map(|r| r.id.clone())
        };
        if roster(old, &before.roster) != roster(new, &after.roster) {
            diags.push(Diag::error(
                after.span,
                format!(
                    "\"{}\" pindah roster, sehingga data lama tidak cocok. Buat variabel baru \
                     dengan ID lain.",
                    after.kode
                ),
            ));
        }
        if let (Some(from), Some(to)) = (list(old, &before.tipe), list(new, &after.tipe)) {
            for choice in &from.pilihan {
                match to.pilihan.iter().find(|p| p.kode == choice.kode) {
                    None => diags.push(Diag::warning(
                        after.span,
                        format!(
                            "Kode {} pada \"{}\" dihapus, padahal bisa sudah dipakai di data lama.",
                            choice.kode, after.kode
                        ),
                    )),
                    Some(p) if p.label != choice.label => diags.push(Diag::warning(
                        p.span,
                        format!(
                            "Label kode {} untuk \"{}\" berubah. Pastikan artinya tetap sama.",
                            choice.kode, after.kode
                        ),
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    diags
}
