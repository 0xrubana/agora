//! Browser wrapper around agora-form. All data crosses as JSON; its types are in
//! `packages/form-ui/src/types.ts`.

use agora_form::{Form, Problem, Questionnaire, ScenarioResult};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    form: Option<Form>,
    report: String,
}

#[derive(Serialize)]
struct Report<'a> {
    problems: &'a [Problem],
    scenarios: &'a [ScenarioResult],
    publishable: bool,
    /// Empty while there are still errors.
    model: Option<&'a Questionnaire>,
}

#[wasm_bindgen]
impl Engine {
    /// Checks the questionnaire text. `previous` is the last published version.
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, previous: Option<String>) -> Result<Engine, JsError> {
        let result = agora_form::check(source, previous.as_deref());
        let report = serde_json::to_string(&Report {
            problems: &result.problems,
            scenarios: &result.scenarios,
            publishable: result.publishable(),
            model: result.form.as_ref().map(|f| &f.model),
        })?;
        Ok(Engine {
            form: result.form,
            report,
        })
    }

    pub fn report(&self) -> String {
        self.report.clone()
    }

    /// Screen state for one response.
    pub fn view(&self, answers: &str, position: &str) -> Result<String, JsError> {
        let form = self
            .form
            .as_ref()
            .ok_or_else(|| JsError::new("The questionnaire still has errors."))?;
        let answers = serde_json::from_str(answers)?;
        let position = serde_json::from_str(position)?;
        let view = agora_form::view(form, &answers, &position);
        Ok(serde_json::to_string(&view)?)
    }
}

/// Canonical form as JSON; empty while the text still has syntax errors.
#[wasm_bindgen]
pub fn parse(source: &str) -> Result<Option<String>, JsError> {
    let model = agora_form::parse(source);
    Ok(model.map(|m| serde_json::to_string(&m)).transpose()?)
}

/// Questionnaire text from canonical JSON. Fails if a formula has a syntax error.
#[wasm_bindgen]
pub fn print(model: &str) -> Result<String, JsError> {
    let model: Questionnaire = serde_json::from_str(model)?;
    Ok(agora_form::print(&model))
}

#[wasm_bindgen]
pub fn is_valid_code(code: &str) -> bool {
    agora_form::is_valid_code(code)
}
