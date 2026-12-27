//! Compares with the previously published version, so existing data stays connected.

use crate::diag::Diag;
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
                    "Variable \"{}\" from version {} no longer exists. If it was only renamed, \
                 add \"id {}\" to its new variable.",
                    before.code, old.version, before.id
                ),
            ));
            continue;
        };
        if before.data_type.name() != after.data_type.name() {
            diags.push(Diag::error(
                after.span,
                format!(
                    "The type of \"{}\" changed from {} to {}, so existing data no longer fits. \
                 Create a new variable with a different ID.",
                    after.code,
                    before.data_type.name(),
                    after.data_type.name()
                ),
            ));
            continue;
        }
        let roster = |form: &Questionnaire, code: &Option<String>| {
            let found = form.roster.iter().find(|r| Some(&r.code) == code.as_ref());
            found.map(|r| r.id.clone())
        };
        if roster(old, &before.roster) != roster(new, &after.roster) {
            diags.push(Diag::error(
                after.span,
                format!(
                    "\"{}\" moved to another roster, so existing data no longer fits. Create a new variable \
                 with a different ID.",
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
                            "Code {} of \"{}\" was removed, although existing data may already use it.",
                            choice.code, after.code
                        ),
                    )),
                    Some(p) if p.label != choice.label => diags.push(Diag::warning(
                        p.span,
                        format!(
                            "The label of code {} for \"{}\" changed. Make sure its meaning is still the same.",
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
