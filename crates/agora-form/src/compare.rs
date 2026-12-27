//! Compares with the previously published version, so existing data stays connected.

use crate::diag::Diag;
use crate::limits::narrower;
use crate::model::{DataType, Questionnaire};

fn list<'a>(form: &'a Questionnaire, data_type: &DataType) -> Option<&'a crate::model::CodeList> {
    let (DataType::Choice { code_list } | DataType::MultipleChoice { code_list }) = data_type
    else {
        return None;
    };
    form.code_lists.iter().find(|l| l.code == *code_list)
}

pub fn compare(old: &Questionnaire, new: &Questionnaire) -> Vec<Diag> {
    let mut diags = vec![];
    for before in &old.variables {
        let Some(after) = new.variables.iter().find(|v| v.id == before.id) else {
            diags.push(Diag::warning(
                new.span,
                format!(
                    "Variabel \"{}\" dari versi {} tidak ada lagi. Bila hanya berganti nama, \
                     tambahkan \"id {}\" pada variabel barunya.",
                    before.code, old.version, before.id
                ),
            ));
            continue;
        };
        if before.data_type.name() != after.data_type.name() {
            diags.push(Diag::error(
                after.span,
                format!(
                    "Tipe \"{}\" berubah dari {} menjadi {}, sehingga data lama tidak cocok. \
                     Buat variabel baru dengan ID lain.",
                    after.code,
                    before.data_type.name(),
                    after.data_type.name()
                ),
            ));
            continue;
        }
        if narrower(before, after) {
            diags.push(Diag::warning(
                after.span,
                format!(
                    "Lebar atau rentang \"{}\" lebih ketat daripada versi {}, jadi data lama mungkin tidak lagi sesuai.",
                    after.code, old.version
                ),
            ));
        }
        let roster = |form: &Questionnaire, code: &Option<String>| {
            let found = form.roster.iter().find(|r| Some(&r.code) == code.as_ref());
            found.map(|r| r.id.clone())
        };
        if roster(old, &before.roster) != roster(new, &after.roster) {
            diags.push(Diag::error(
                after.span,
                format!(
                    "\"{}\" pindah roster, sehingga data lama tidak cocok. Buat variabel baru \
                     dengan ID lain.",
                    after.code
                ),
            ));
        }
        if let (Some(from), Some(to)) = (list(old, &before.data_type), list(new, &after.data_type))
        {
            for choice in &from.options {
                match to.options.iter().find(|p| p.code == choice.code) {
                    None => diags.push(Diag::warning(
                        after.span,
                        format!(
                            "Kode {} pada \"{}\" dihapus, padahal bisa sudah dipakai di data lama.",
                            choice.code, after.code
                        ),
                    )),
                    Some(p) if p.label != choice.label => diags.push(Diag::warning(
                        p.span,
                        format!(
                            "Label kode {} untuk \"{}\" berubah. Pastikan artinya tetap sama.",
                            choice.code, after.code
                        ),
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    diags
}
