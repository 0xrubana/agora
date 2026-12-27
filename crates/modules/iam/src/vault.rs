//! Enkripsi data identitas dan hash berkunci. Kuncinya hanya ada di lingkungan server.

use std::sync::Arc;

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use data_encoding::{BASE32_NOPAD, HEXLOWER_PERMISSIVE};
use hmac::{Hmac, Mac};
use serde::{Serialize, de::DeserializeOwned};
use sha2::Sha256;

use crate::common::{Error, internal};

type HmacSha256 = Hmac<Sha256>;
const NONCE: usize = 12;

#[derive(Clone)]
pub struct Vault(Arc<Keys>);

struct Keys {
    cipher: Aes256Gcm,
    mac: [u8; 32],
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac =
        <HmacSha256 as KeyInit>::new_from_slice(key).expect("HMAC menerima semua panjang kunci");
    for part in parts {
        // Panjang ikut dihitung, sehingga ("a", "bc") berbeda dari ("ab", "c").
        mac.update(&(part.len() as u64).to_be_bytes());
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

impl Vault {
    /// `key` berupa 64 digit heksadesimal.
    pub fn new(key: &str) -> Result<Self, String> {
        let key = HEXLOWER_PERMISSIVE
            .decode(key.trim().as_bytes())
            .ok()
            .filter(|k| k.len() == 32)
            .ok_or("AGORA_KEY harus berisi 64 digit heksadesimal.")?;
        let cipher = Aes256Gcm::new_from_slice(&hmac(&key, &[b"agora/enkripsi"]));
        Ok(Vault(Arc::new(Keys {
            cipher: cipher.map_err(|e| e.to_string())?,
            mac: hmac(&key, &[b"agora/hash"]),
        })))
    }

    /// `place` mengikat isi ke tempatnya, sehingga tidak bisa dipindah ke baris lain.
    pub fn seal(&self, place: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error> {
        let mut sealed = vec![0u8; NONCE];
        getrandom::fill(&mut sealed).map_err(internal)?;
        let nonce = Nonce::try_from(&sealed[..]).map_err(internal)?;
        let payload = Payload {
            msg: plain,
            aad: place,
        };
        sealed.extend(self.0.cipher.encrypt(&nonce, payload).map_err(internal)?);
        Ok(sealed)
    }

    pub fn open(&self, place: &[u8], sealed: &[u8]) -> Result<Vec<u8>, Error> {
        let broken =
            || Error::Internal("data terenkripsi tidak bisa dibuka; periksa AGORA_KEY".into());
        let (nonce, body) = sealed.split_at_checked(NONCE).ok_or_else(broken)?;
        let nonce = Nonce::try_from(nonce).map_err(internal)?;
        let payload = Payload {
            msg: body,
            aad: place,
        };
        self.0.cipher.decrypt(&nonce, payload).map_err(|_| broken())
    }

    pub fn seal_json<T: Serialize>(&self, place: &[u8], value: &T) -> Result<Vec<u8>, Error> {
        self.seal(place, &serde_json::to_vec(value).map_err(internal)?)
    }

    pub fn open_json<T: DeserializeOwned>(&self, place: &[u8], sealed: &[u8]) -> Result<T, Error> {
        serde_json::from_slice(&self.open(place, sealed)?).map_err(internal)
    }

    /// Hash berkunci: bisa dibandingkan, tetapi tidak bisa ditebak tanpa kunci server.
    pub fn hash(&self, purpose: &str, value: &str) -> Vec<u8> {
        hmac(&self.0.mac, &[purpose.as_bytes(), value.as_bytes()]).to_vec()
    }

    /// Teks rahasia yang bisa dihitung ulang, misalnya untuk tautan undangan. Empat puluh
    /// bit per delapan karakter; hanya huruf dan angka yang mudah dibaca.
    pub fn derive(&self, purpose: &str, value: &str, length: usize) -> String {
        let text = BASE32_NOPAD.encode(&hmac(&self.0.mac, &[purpose.as_bytes(), value.as_bytes()]));
        text[..length].to_owned()
    }
}

/// Token acak 160 bit.
pub fn random_token() -> Result<String, Error> {
    let mut bytes = [0u8; 20];
    getrandom::fill(&mut bytes).map_err(internal)?;
    Ok(BASE32_NOPAD.encode(&bytes))
}

/// Enam angka acak, untuk kode sekali pakai.
pub fn random_digits() -> Result<String, Error> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(internal)?;
    Ok(format!("{:06}", u64::from_be_bytes(bytes) % 1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terikat_kunci_dan_tempat() {
        let a = Vault::new(&"0".repeat(64)).unwrap();
        let b = Vault::new(&"1".repeat(64)).unwrap();
        let sealed = a.seal(b"unit 1", b"Siti").unwrap();
        assert_eq!(a.open(b"unit 1", &sealed).unwrap(), b"Siti");
        assert!(a.open(b"unit 2", &sealed).is_err());
        assert!(b.open(b"unit 1", &sealed).is_err());
        assert_ne!(sealed, a.seal(b"unit 1", b"Siti").unwrap());
        assert_ne!(a.hash("nik", "1"), b.hash("nik", "1"));
        assert_ne!(a.hash("nik", "1"), a.hash("nama", "1"));
        assert!(Vault::new("pendek").is_err());
    }
}
