//! Pembungkus agora-form untuk browser. Semua data lewat sebagai JSON; tipenya ada di
//! `packages/form-ui/src/types.ts`.

use agora_form::{Form, HasilUji, Kuesioner, Masalah};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Mesin {
    form: Option<Form>,
    laporan: String,
}

#[derive(Serialize)]
struct Laporan<'a> {
    masalah: &'a [Masalah],
    uji: &'a [HasilUji],
    siap_terbit: bool,
    /// Kosong bila masih ada galat.
    model: Option<&'a Kuesioner>,
}

#[wasm_bindgen]
impl Mesin {
    /// Memeriksa teks kuesioner. `sebelumnya` adalah versi terbit terakhir.
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, sebelumnya: Option<String>) -> Result<Mesin, JsError> {
        let result = agora_form::periksa(source, sebelumnya.as_deref());
        let laporan = serde_json::to_string(&Laporan {
            masalah: &result.masalah,
            uji: &result.uji,
            siap_terbit: result.siap_terbit(),
            model: result.form.as_ref().map(|f| &f.model),
        })?;
        Ok(Mesin {
            form: result.form,
            laporan,
        })
    }

    pub fn laporan(&self) -> String {
        self.laporan.clone()
    }

    /// Keadaan layar untuk satu isian.
    pub fn tampilkan(&self, isian: &str, posisi: &str) -> Result<String, JsError> {
        let form = self
            .form
            .as_ref()
            .ok_or_else(|| JsError::new("Kuesioner masih mengandung galat."))?;
        let isian = serde_json::from_str(isian)?;
        let posisi = serde_json::from_str(posisi)?;
        let view = agora_form::tampilkan(form, &isian, &posisi);
        Ok(serde_json::to_string(&view)?)
    }
}

/// Bentuk kanonik sebagai JSON; kosong bila penulisan teksnya masih salah.
#[wasm_bindgen]
pub fn urai(source: &str) -> Result<Option<String>, JsError> {
    let model = agora_form::urai(source);
    Ok(model.map(|m| serde_json::to_string(&m)).transpose()?)
}

/// Teks kuesioner dari JSON bentuk kanonik. Galat bila ada rumus yang salah tulis.
#[wasm_bindgen]
pub fn tulis(model: &str) -> Result<String, JsError> {
    let model: Kuesioner = serde_json::from_str(model)?;
    Ok(agora_form::tulis(&model))
}

#[wasm_bindgen]
pub fn kode_sah(kode: &str) -> bool {
    agora_form::kode_sah(kode)
}
