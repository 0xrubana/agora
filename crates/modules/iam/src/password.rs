use std::sync::LazyLock;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use tokio::sync::Semaphore;

use crate::IamError;

/// Each Argon2 hash uses about 19 MB, so the number running at once is limited.
static SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(std::thread::available_parallelism().map_or(2, |n| n.get())));

async fn run<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, IamError> + Send + 'static,
) -> Result<T, IamError> {
    let _slot = SLOTS.acquire().await.map_err(internal)?;
    tokio::task::spawn_blocking(work).await.map_err(internal)?
}

fn internal(error: impl std::fmt::Display) -> IamError {
    IamError::Internal(error.to_string())
}

fn hash_now(password: &str) -> Result<String, IamError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(internal)
}

pub async fn hash(password: String) -> Result<String, IamError> {
    run(move || hash_now(&password)).await
}

/// Without a hash (no such account) it still computes one, so response times do not reveal
/// registered emails.
pub async fn verify(password: String, hash: Option<String>) -> Result<bool, IamError> {
    static DUMMY: LazyLock<Option<String>> = LazyLock::new(|| hash_now("unused").ok());
    run(move || {
        let known = hash.is_some();
        let Some(hash) = hash.or_else(|| DUMMY.clone()) else {
            return Ok(false);
        };
        let parsed = PasswordHash::new(&hash).map_err(internal)?;
        let matches = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        Ok(known && matches)
    })
    .await
}

pub fn check_strength(password: &str) -> Result<(), IamError> {
    match password.chars().count() {
        0..10 => Err(IamError::Invalid(
            "The new password must have at least 10 characters.",
        )),
        10..=128 => Ok(()),
        _ => Err(IamError::Invalid(
            "The new password may have at most 128 characters.",
        )),
    }
}

/// An 80-bit temporary password without easily confused letters.
pub fn temporary() -> Result<String, IamError> {
    const ALPHABET: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(internal)?;
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| ALPHABET[usize::from(b & 31)] as char)
        .collect();
    Ok(chars
        .chunks(4)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}
