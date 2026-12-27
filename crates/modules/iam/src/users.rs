use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{IamError, Role, User, UserRow, normalize_email, password};

const PAGE_SIZE: i64 = 50;

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUser {
    pub email: String,
    pub name: String,
    pub roles: Vec<Role>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateUser {
    pub email: String,
    pub name: String,
    pub active: bool,
    pub roles: Vec<Role>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedUser {
    pub user: User,
    /// Hanya ditampilkan sekali; wajib diganti saat pertama masuk.
    pub temporary_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserPage {
    pub items: Vec<User>,
    pub total: i64,
    pub page_size: i64,
}

fn clean_name(name: &str) -> Result<String, IamError> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err(IamError::Invalid("Nama wajib diisi.")),
        1..=120 => Ok(name.to_owned()),
        _ => Err(IamError::Invalid("Nama maksimal 120 karakter.")),
    }
}

fn email_taken(error: sqlx::Error) -> IamError {
    match error.as_database_error() {
        Some(e) if e.is_unique_violation() => IamError::EmailTaken,
        _ => error.into(),
    }
}

/// `page` mulai dari 1. `search` mencari potongan nama atau email.
pub async fn list_users(
    db: &PgPool,
    org_id: Uuid,
    search: &str,
    page: u32,
) -> Result<UserPage, IamError> {
    let search = search.trim().to_lowercase();
    let total = sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM iam.user_account
           WHERE org_id = $1 AND (strpos(lower(name), $2) > 0 OR strpos(email, $2) > 0)"#,
        org_id,
        search
    )
    .fetch_one(db)
    .await?;
    let rows = sqlx::query_as!(
        UserRow,
        r#"SELECT u.id, u.org_id, u.email, u.name, u.active, u.must_change_password,
                  ARRAY(SELECT role FROM iam.role_grant WHERE user_id = u.id) AS "roles!"
           FROM iam.user_account u
           WHERE u.org_id = $1 AND (strpos(lower(u.name), $2) > 0 OR strpos(u.email, $2) > 0)
           ORDER BY u.name, u.id
           LIMIT $3 OFFSET $4"#,
        org_id,
        search,
        PAGE_SIZE,
        i64::from(page.max(1) - 1) * PAGE_SIZE
    )
    .fetch_all(db)
    .await?;
    Ok(UserPage {
        items: rows.into_iter().map(User::from).collect(),
        total,
        page_size: PAGE_SIZE,
    })
}

pub async fn get_user(db: &PgPool, org_id: Uuid, id: Uuid) -> Result<User, IamError> {
    let mut conn = db.acquire().await?;
    fetch(&mut conn, org_id, id).await
}

async fn fetch(conn: &mut PgConnection, org_id: Uuid, id: Uuid) -> Result<User, IamError> {
    sqlx::query_as!(
        UserRow,
        r#"SELECT u.id, u.org_id, u.email, u.name, u.active, u.must_change_password,
                  ARRAY(SELECT role FROM iam.role_grant WHERE user_id = u.id) AS "roles!"
           FROM iam.user_account u WHERE u.id = $1 AND u.org_id = $2"#,
        id,
        org_id
    )
    .fetch_optional(conn)
    .await?
    .map(User::from)
    .ok_or(IamError::NotFound)
}

async fn set_roles(conn: &mut PgConnection, user_id: Uuid, roles: &[Role]) -> Result<(), IamError> {
    let roles: Vec<String> = roles.iter().map(|r| r.as_str().to_owned()).collect();
    sqlx::query!("DELETE FROM iam.role_grant WHERE user_id = $1", user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query!(
        "INSERT INTO iam.role_grant (user_id, role) SELECT DISTINCT $1::uuid, unnest($2::text[])",
        user_id,
        &roles
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn create_user(db: &PgPool, org_id: Uuid, new: NewUser) -> Result<CreatedUser, IamError> {
    let temporary_password = password::temporary()?;
    let hash = password::hash(temporary_password.clone()).await?;
    let mut tx = db.begin().await?;
    let user = insert(&mut tx, org_id, &new, &hash, true).await?;
    tx.commit().await?;
    Ok(CreatedUser {
        user,
        temporary_password,
    })
}

async fn insert(
    conn: &mut PgConnection,
    org_id: Uuid,
    new: &NewUser,
    hash: &str,
    must_change_password: bool,
) -> Result<User, IamError> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO iam.user_account (id, org_id, email, name, password_hash, must_change_password)
         VALUES ($1, $2, $3, $4, $5, $6)",
        id,
        org_id,
        normalize_email(&new.email)?,
        clean_name(&new.name)?,
        hash,
        must_change_password
    )
    .execute(&mut *conn)
    .await
    .map_err(email_taken)?;
    set_roles(&mut *conn, id, &new.roles).await?;
    fetch(conn, org_id, id).await
}

pub async fn update_user(
    db: &PgPool,
    org_id: Uuid,
    id: Uuid,
    change: UpdateUser,
) -> Result<User, IamError> {
    let email = normalize_email(&change.email)?;
    let name = clean_name(&change.name)?;

    let mut tx = db.begin().await?;
    // Kunci per organisasi: dua admin tidak bisa saling mencabut peran pada saat yang sama.
    sqlx::query!("SELECT id FROM iam.org WHERE id = $1 FOR UPDATE", org_id)
        .fetch_optional(&mut *tx)
        .await?;
    let updated = sqlx::query!(
        "UPDATE iam.user_account SET email = $1, name = $2, active = $3, updated_at = now()
         WHERE id = $4 AND org_id = $5",
        email,
        name,
        change.active,
        id,
        org_id
    )
    .execute(&mut *tx)
    .await
    .map_err(email_taken)?
    .rows_affected();
    if updated == 0 {
        return Err(IamError::NotFound);
    }
    set_roles(&mut tx, id, &change.roles).await?;
    if !change.active {
        sqlx::query!("DELETE FROM iam.session WHERE user_id = $1", id)
            .execute(&mut *tx)
            .await?;
    }
    let has_admin = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM iam.user_account u JOIN iam.role_grant g ON g.user_id = u.id
               WHERE u.org_id = $1 AND u.active AND g.role IN ('superadmin', 'admin_sistem')
           ) AS "exists!""#,
        org_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if !has_admin {
        return Err(IamError::LastAdmin);
    }
    let user = fetch(&mut tx, org_id, id).await?;
    tx.commit().await?;
    Ok(user)
}

/// Memberi kata sandi sementara baru dan mengakhiri semua sesi pengguna itu.
pub async fn reset_password(db: &PgPool, actor: &User, id: Uuid) -> Result<CreatedUser, IamError> {
    if actor.id == id {
        return Err(IamError::OwnPassword);
    }
    let temporary_password = password::temporary()?;
    let hash = password::hash(temporary_password.clone()).await?;

    let mut tx = db.begin().await?;
    sqlx::query!(
        // Dua faktornya ikut dilepas, supaya pemilik yang kehilangan ponsel bisa masuk lagi.
        "UPDATE iam.user_account
         SET password_hash = $1, must_change_password = true, totp_enabled = false,
             totp_secret = NULL, updated_at = now()
         WHERE id = $2 AND org_id = $3",
        hash,
        id,
        actor.org_id
    )
    .execute(&mut *tx)
    .await?;
    let user = fetch(&mut tx, actor.org_id, id).await?;
    sqlx::query!("DELETE FROM iam.session WHERE user_id = $1", id)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM iam.login_attempt WHERE email = $1", user.email)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(CreatedUser {
        user,
        temporary_password,
    })
}

async fn ensure_org(db: impl PgExecutor<'_>, name: &str) -> Result<Uuid, IamError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO iam.org (id, name) VALUES ($1, $2)
         ON CONFLICT (name) DO UPDATE SET name = excluded.name
         RETURNING id",
        Uuid::now_v7(),
        clean_name(name)?
    )
    .fetch_one(db)
    .await?)
}

/// Mengisi basis data yang belum punya pengguna sama sekali; `None` bila sudah ada.
/// Semua akun memakai kata sandi yang sama, yang dikembalikan bersama akunnya.
///
/// Tanpa `password`, kata sandinya acak dan wajib diganti saat pertama masuk.
pub async fn create_defaults(
    db: &PgPool,
    org_name: &str,
    accounts: Vec<NewUser>,
    password: Option<&str>,
) -> Result<Option<(Vec<User>, String)>, IamError> {
    let mut tx = db.begin().await?;
    // Dua server yang mulai bersamaan tidak boleh mengisi dua kali.
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtextextended('akun bawaan', 0))")
        .execute(&mut *tx)
        .await?;
    let filled =
        sqlx::query_scalar!(r#"SELECT EXISTS (SELECT 1 FROM iam.user_account) AS "exists!""#)
            .fetch_one(&mut *tx)
            .await?;
    if filled {
        return Ok(None);
    }
    let chosen = match password {
        Some(password) => {
            password::check_strength(password)?;
            password.to_owned()
        }
        None => password::temporary()?,
    };
    let org_id = ensure_org(&mut *tx, org_name).await?;
    let mut users = vec![];
    for new in &accounts {
        let hash = password::hash(chosen.clone()).await?;
        users.push(insert(&mut tx, org_id, new, &hash, password.is_none()).await?);
    }
    tx.commit().await?;
    Ok(Some((users, chosen)))
}

/// Membuat pengelola pertama dari baris perintah, beserta organisasinya bila belum ada.
pub async fn create_admin(
    db: &PgPool,
    org_name: &str,
    email: &str,
    name: &str,
    role: Role,
) -> Result<CreatedUser, IamError> {
    let org_id = ensure_org(db, org_name).await?;
    let new = NewUser {
        email: email.to_owned(),
        name: name.to_owned(),
        roles: vec![role],
    };
    create_user(db, org_id, new).await
}

/// Nama untuk ditampilkan, per ID akun.
pub async fn user_names(
    db: &PgPool,
    org_id: Uuid,
    ids: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, String>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT id, name FROM iam.user_account WHERE org_id = $1 AND id = ANY($2)",
        org_id,
        ids
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
}
