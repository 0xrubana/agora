//! M01 Akses dan organisasi: akun, peran, cakupan wilayah, sesi, perangkat.
//!
//! Modul lain hanya boleh memanggil antarmuka publik crate ini, bukan tabelnya.

pub mod common;
mod password;
mod scope;
mod session;
pub mod tenant;
mod two_factor;
mod users;
mod vault;

pub use common::{Actor, Cx, Error};
pub use scope::{Scope, covers, list_scopes, reach, set_scopes, visible_campaigns};
pub use session::{Identified, Session, authenticate, change_password, login, logout};
pub use two_factor::{
    Enrollment, OrgSettings, begin_two_factor, disable_two_factor, enable_two_factor, org_settings,
    set_org_settings, verify_two_factor,
};
pub use users::{
    CreatedUser, NewUser, UpdateUser, UserPage, create_admin, create_defaults, create_user,
    get_user, list_users, reset_password, update_user, user_names,
};
pub use vault::{Vault, random_digits, random_token};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Memiliki semua peran lain, tanpa batasan kegiatan atau wilayah.
    Superadmin,
    AdminSistem,
    ManajerKegiatan,
    PerancangKuesioner,
    Metodolog,
    Pengawas,
    Petugas,
    Analis,
}

impl Role {
    const ALL: [Role; 8] = [
        Role::Superadmin,
        Role::AdminSistem,
        Role::ManajerKegiatan,
        Role::PerancangKuesioner,
        Role::Metodolog,
        Role::Pengawas,
        Role::Petugas,
        Role::Analis,
    ];

    fn parse(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == name)
    }

    /// Nama di basis data; sama dengan bentuk JSON.
    fn as_str(self) -> &'static str {
        match self {
            Role::Superadmin => "superadmin",
            Role::AdminSistem => "admin_sistem",
            Role::ManajerKegiatan => "manajer_kegiatan",
            Role::PerancangKuesioner => "perancang_kuesioner",
            Role::Metodolog => "metodolog",
            Role::Pengawas => "pengawas",
            Role::Petugas => "petugas",
            Role::Analis => "analis",
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct User {
    pub id: Uuid,
    pub org_id: Uuid,
    pub email: String,
    pub name: String,
    pub active: bool,
    pub must_change_password: bool,
    pub roles: Vec<Role>,
}

impl User {
    pub fn has_role(&self, role: Role) -> bool {
        self.is_superadmin() || self.roles.contains(&role)
    }

    pub fn is_superadmin(&self) -> bool {
        self.roles.contains(&Role::Superadmin)
    }
}

/// Baris kueri sebelum nama peran diterjemahkan.
struct UserRow {
    id: Uuid,
    org_id: Uuid,
    email: String,
    name: String,
    active: bool,
    must_change_password: bool,
    roles: Vec<String>,
}

impl From<UserRow> for User {
    fn from(row: UserRow) -> Self {
        User {
            id: row.id,
            org_id: row.org_id,
            email: row.email,
            name: row.name,
            active: row.active,
            must_change_password: row.must_change_password,
            roles: Role::ALL
                .into_iter()
                .filter(|role| row.roles.iter().any(|name| name == role.as_str()))
                .collect(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IamError {
    #[error("Email atau kata sandi salah.")]
    InvalidCredentials,
    #[error("Terlalu banyak percobaan. Coba lagi dalam 15 menit.")]
    TooManyAttempts,
    #[error("Kata sandi saat ini salah.")]
    WrongPassword,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Email sudah dipakai akun lain.")]
    EmailTaken,
    #[error("Harus ada paling sedikit satu admin sistem yang aktif.")]
    LastAdmin,
    #[error("Untuk akun sendiri, gunakan menu ganti kata sandi.")]
    OwnPassword,
    #[error("Pengguna tidak ditemukan.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("kesalahan internal: {0}")]
    Internal(String),
}

fn normalize_email(email: &str) -> Result<String, IamError> {
    let email = email.trim().to_lowercase();
    let valid = email.len() <= 254
        && !email.contains(|c: char| c.is_whitespace() || c.is_control())
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty());
    if valid {
        Ok(email)
    } else {
        Err(IamError::Invalid("Alamat email tidak valid."))
    }
}
