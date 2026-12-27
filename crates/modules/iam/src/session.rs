use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use crate::{IamError, User, UserRow, normalize_email, password};

const LIFETIME: Duration = Duration::hours(12);
/// Attempts per email within a 15-minute window (see the query below).
const MAX_ATTEMPTS: i32 = 5;

#[derive(Debug, Serialize, ToSchema)]
pub struct Session {
    /// Secret token; the server only stores its hash.
    pub token: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

pub(crate) fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Counted before the password is checked, so concurrent attempts stay limited too.
pub(crate) async fn count_attempt(db: &PgPool, email: &str) -> Result<(), IamError> {
    let attempts = sqlx::query_scalar!(
        "INSERT INTO iam.login_attempt AS a (email, attempts, window_start)
         VALUES ($1, 1, now())
         ON CONFLICT (email) DO UPDATE SET
             attempts = CASE WHEN a.window_start < now() - interval '15 minutes'
                             THEN 1 ELSE least(a.attempts + 1, 1000) END,
             window_start = CASE WHEN a.window_start < now() - interval '15 minutes'
                                 THEN now() ELSE a.window_start END
         RETURNING attempts",
        email
    )
    .fetch_one(db)
    .await?;
    if attempts > MAX_ATTEMPTS {
        return Err(IamError::TooManyAttempts);
    }
    Ok(())
}

pub(crate) async fn clear_attempts(db: &PgPool, email: &str) -> Result<(), IamError> {
    sqlx::query!(
        "DELETE FROM iam.login_attempt
         WHERE email = $1 OR window_start < now() - interval '1 day'",
        email
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn login(db: &PgPool, email: &str, password: String) -> Result<Session, IamError> {
    let email = normalize_email(email).map_err(|_| IamError::InvalidCredentials)?;
    count_attempt(db, &email).await?;

    let account = sqlx::query!(
        "SELECT id, password_hash FROM iam.user_account WHERE email = $1 AND active",
        email
    )
    .fetch_optional(db)
    .await?;
    let stored = account.as_ref().map(|a| a.password_hash.clone());
    let matches = password::verify(password, stored).await?;
    let Some(account) = account.filter(|_| matches) else {
        return Err(IamError::InvalidCredentials);
    };

    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| IamError::Internal(e.to_string()))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let expires_at = OffsetDateTime::now_utc() + LIFETIME;

    // The conditions are repeated here: the password or status may change while the hash is
    // computed.
    let created = sqlx::query!(
        "INSERT INTO iam.session (token_hash, user_id, expires_at, verified)
         SELECT $1, id, $2, NOT totp_enabled FROM iam.user_account
         WHERE id = $3 AND password_hash = $4 AND active
         FOR SHARE",
        hash_token(&token),
        expires_at,
        account.id,
        account.password_hash
    )
    .execute(db)
    .await?
    .rows_affected();
    if created == 0 {
        return Err(IamError::InvalidCredentials);
    }

    clear_attempts(db, &email).await?;
    sqlx::query!("DELETE FROM iam.session WHERE expires_at < now()")
        .execute(db)
        .await?;
    Ok(Session { token, expires_at })
}

/// Owner of a session and its authentication state.
pub struct Identified {
    pub user: User,
    pub two_factor: bool,
    /// The two-factor code has been checked, or the account does not use one.
    pub verified: bool,
    /// The organisation requires two-factor, but this account has not enrolled yet.
    pub must_enroll: bool,
}

/// Owner of a session that is still valid, or `None`.
pub async fn authenticate(db: &PgPool, token: &str) -> Result<Option<Identified>, IamError> {
    let row = sqlx::query!(
        r#"SELECT u.id, u.org_id, u.email, u.name, u.active, u.must_change_password, u.totp_enabled,
                  s.verified, o.require_two_factor,
                  ARRAY(SELECT role FROM iam.role_grant WHERE user_id = u.id) AS "roles!"
           FROM iam.session s JOIN iam.user_account u ON u.id = s.user_id JOIN iam.org o ON o.id = u.org_id
           WHERE s.token_hash = $1 AND s.expires_at > now() AND u.active"#,
        hash_token(token)
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| Identified {
        two_factor: r.totp_enabled,
        verified: r.verified,
        must_enroll: r.require_two_factor && !r.totp_enabled,
        user: User::from(UserRow {
            id: r.id,
            org_id: r.org_id,
            email: r.email,
            name: r.name,
            active: r.active,
            must_change_password: r.must_change_password,
            roles: r.roles,
        }),
    }))
}

pub async fn logout(db: &PgPool, token: &str) -> Result<(), IamError> {
    sqlx::query!(
        "DELETE FROM iam.session WHERE token_hash = $1",
        hash_token(token)
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Changes one's own password. Other sessions end; the current one stays valid.
pub async fn change_password(
    db: &PgPool,
    user: &User,
    token: &str,
    current: String,
    new: String,
) -> Result<(), IamError> {
    password::check_strength(&new)?;
    if new == current {
        return Err(IamError::Invalid(
            "The new password must differ from the old one.",
        ));
    }
    count_attempt(db, &user.email).await?;
    let stored = sqlx::query_scalar!(
        "SELECT password_hash FROM iam.user_account WHERE id = $1",
        user.id
    )
    .fetch_one(db)
    .await?;
    if !password::verify(current, Some(stored.clone())).await? {
        return Err(IamError::WrongPassword);
    }
    let hash = password::hash(new).await?;

    let mut tx = db.begin().await?;
    let updated = sqlx::query!(
        "UPDATE iam.user_account
         SET password_hash = $1, must_change_password = false, updated_at = now()
         WHERE id = $2 AND password_hash = $3",
        hash,
        user.id,
        stored
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(IamError::WrongPassword);
    }
    sqlx::query!(
        "DELETE FROM iam.session WHERE user_id = $1 AND token_hash <> $2",
        user.id,
        hash_token(token)
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    clear_attempts(db, &user.email).await
}
