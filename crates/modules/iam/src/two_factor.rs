//! Two-factor authentication with an authenticator app (TOTP, RFC 6238).

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha1::Sha1;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::{Cx, Error, Result, conflict, internal, invalid};
use crate::session::{clear_attempts, count_attempt, hash_token};
use crate::{User, random_token};

const PERIOD: i64 = 30;
const RECOVERY_CODES: usize = 8;

#[derive(Debug, Serialize, ToSchema)]
pub struct Enrollment {
    /// To be typed when the QR code cannot be scanned.
    pub secret: String,
    /// The `otpauth://` address for the QR code.
    pub uri: String,
}

fn code_at(secret: &[u8], step: i64) -> Result<String> {
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).map_err(internal)?;
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[19] & 15);
    let word: [u8; 4] = digest[offset..offset + 4].try_into().map_err(internal)?;
    let number = (u32::from_be_bytes(word) & 0x7fff_ffff) % 1_000_000;
    Ok(format!("{number:06}"))
}

/// The matching time step, tolerating one step of clock drift either way.
fn matching_step(secret: &[u8], code: &str, now: i64, last: i64) -> Result<Option<i64>> {
    for step in [now / PERIOD - 1, now / PERIOD, now / PERIOD + 1] {
        if step > last && code_at(secret, step)? == code {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

fn attempts_key(user: Uuid) -> String {
    format!("2fa:{user}")
}

/// Checks an authenticator or recovery code and marks it as used.
async fn use_code(cx: &Cx, user: Uuid, code: &str) -> Result<bool> {
    let code: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase();
    let row = sqlx::query!(
        "SELECT totp_secret, totp_last_step FROM iam.user_account WHERE id = $1",
        user
    )
    .fetch_one(&cx.db)
    .await?;
    let Some(sealed) = row.totp_secret else {
        return conflict("Start two-factor enrolment first.");
    };
    let secret = cx.vault.open(user.as_bytes(), &sealed)?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    if let Some(step) = matching_step(&secret, &code, now, row.totp_last_step)? {
        let used = sqlx::query!(
            "UPDATE iam.user_account SET totp_last_step = $2 WHERE id = $1 AND totp_last_step < $2",
            user,
            step
        )
        .execute(&cx.db)
        .await?;
        return Ok(used.rows_affected() == 1);
    }
    let used = sqlx::query!(
        "DELETE FROM iam.recovery_code WHERE user_id = $1 AND code_hash = $2",
        user,
        cx.vault.hash("pemulihan", &code)
    )
    .execute(&cx.db)
    .await?;
    Ok(used.rows_affected() == 1)
}

async fn require_code(cx: &Cx, user: Uuid, code: &str) -> Result<()> {
    let limited = |e| match e {
        crate::IamError::TooManyAttempts => Error::TooMany,
        other => internal(other),
    };
    count_attempt(&cx.db, &attempts_key(user))
        .await
        .map_err(limited)?;
    if !use_code(cx, user, code).await? {
        return invalid("The code is wrong or has expired. Try the latest code.");
    }
    clear_attempts(&cx.db, &attempts_key(user))
        .await
        .map_err(limited)
}

pub async fn begin_two_factor(cx: &Cx, user: &User) -> Result<Enrollment> {
    let secret = random_token()?;
    let bytes = BASE32_NOPAD.decode(secret.as_bytes()).map_err(internal)?;
    let done = sqlx::query!(
        "UPDATE iam.user_account SET totp_secret = $2 WHERE id = $1 AND NOT totp_enabled",
        user.id,
        cx.vault.seal(user.id.as_bytes(), &bytes)?
    )
    .execute(&cx.db)
    .await?;
    if done.rows_affected() == 0 {
        return conflict("Two-factor authentication is already active.");
    }
    let label: String = user
        .email
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    Ok(Enrollment {
        uri: format!("otpauth://totp/AGORA:{label}?secret={secret}&issuer=AGORA"),
        secret,
    })
}

/// Activates once the first code matches. Returns the recovery codes, which are shown only once.
/// Other sessions end.
pub async fn enable_two_factor(
    cx: &Cx,
    user: &User,
    token: &str,
    code: &str,
) -> Result<Vec<String>> {
    require_code(cx, user.id, code).await?;
    let codes = (0..RECOVERY_CODES)
        .map(|_| Ok(random_token()?[..10].to_owned()))
        .collect::<Result<Vec<_>>>()?;
    let hashes: Vec<Vec<u8>> = codes
        .iter()
        .map(|c| cx.vault.hash("pemulihan", c))
        .collect();
    let mut tx = cx.db.begin().await?;
    let done = sqlx::query!(
        "UPDATE iam.user_account SET totp_enabled = true, updated_at = now()
         WHERE id = $1 AND NOT totp_enabled",
        user.id
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return conflict("Two-factor authentication is already active.");
    }
    sqlx::query!("DELETE FROM iam.recovery_code WHERE user_id = $1", user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "INSERT INTO iam.recovery_code (user_id, code_hash) SELECT $1, unnest($2::bytea[])",
        user.id,
        &hashes
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM iam.session WHERE user_id = $1 AND token_hash <> $2",
        user.id,
        hash_token(token)
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(codes
        .iter()
        .map(|c| format!("{}-{}", &c[..5], &c[5..]))
        .collect())
}

/// The second step of signing in.
pub async fn verify_two_factor(cx: &Cx, user: &User, token: &str, code: &str) -> Result<()> {
    require_code(cx, user.id, code).await?;
    sqlx::query!(
        "UPDATE iam.session SET verified = true WHERE token_hash = $1",
        hash_token(token)
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

pub async fn disable_two_factor(cx: &Cx, user: &User, code: &str) -> Result<()> {
    require_code(cx, user.id, code).await?;
    let mut tx = cx.db.begin().await?;
    sqlx::query!(
        "UPDATE iam.user_account SET totp_enabled = false, totp_secret = NULL WHERE id = $1",
        user.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM iam.recovery_code WHERE user_id = $1", user.id)
        .execute(&mut *tx)
        .await?;
    Ok(tx.commit().await?)
}

#[derive(Clone, Debug, Serialize, serde::Deserialize, ToSchema)]
pub struct OrgSettings {
    /// Every internal account must use two-factor authentication.
    pub require_two_factor: bool,
}

pub async fn org_settings(cx: &Cx, org: Uuid) -> Result<OrgSettings> {
    Ok(sqlx::query_as!(
        OrgSettings,
        "SELECT require_two_factor FROM iam.org WHERE id = $1",
        org
    )
    .fetch_one(&cx.db)
    .await?)
}

pub async fn set_org_settings(cx: &Cx, org: Uuid, settings: &OrgSettings) -> Result<()> {
    sqlx::query!(
        "UPDATE iam.org SET require_two_factor = $2 WHERE id = $1",
        org,
        settings.require_two_factor
    )
    .execute(&cx.db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test values from RFC 6238, appendix B, last six digits.
    #[test]
    fn matches_rfc_6238() {
        let secret = b"12345678901234567890";
        for (time, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(code_at(secret, time / PERIOD).unwrap(), code);
            assert_eq!(
                matching_step(secret, code, time + 30, 0).unwrap(),
                Some(time / PERIOD)
            );
            assert_eq!(
                matching_step(secret, code, time, time / PERIOD).unwrap(),
                None
            );
            assert_eq!(matching_step(secret, code, time + 90, 0).unwrap(), None);
        }
    }
}
