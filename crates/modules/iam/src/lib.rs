//! M01 Access and organisation: accounts, roles, region scopes, sessions, devices.
//!
//! Other modules may only call this crate's public interface, never its tables.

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
    /// Holds every other role, without campaign or region limits.
    Superadmin,
    #[serde(rename = "admin_sistem")]
    SystemAdmin,
    #[serde(rename = "manajer_kegiatan")]
    CampaignManager,
    #[serde(rename = "perancang_kuesioner")]
    QuestionnaireDesigner,
    #[serde(rename = "metodolog")]
    Methodologist,
    #[serde(rename = "pengawas")]
    Supervisor,
    #[serde(rename = "petugas")]
    FieldWorker,
    #[serde(rename = "analis")]
    Analyst,
}

impl Role {
    const ALL: [Role; 8] = [
        Role::Superadmin,
        Role::SystemAdmin,
        Role::CampaignManager,
        Role::QuestionnaireDesigner,
        Role::Methodologist,
        Role::Supervisor,
        Role::FieldWorker,
        Role::Analyst,
    ];

    fn parse(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.as_str() == name)
    }

    /// Name in the database; same as the JSON form.
    fn as_str(self) -> &'static str {
        match self {
            Role::Superadmin => "superadmin",
            Role::SystemAdmin => "admin_sistem",
            Role::CampaignManager => "manajer_kegiatan",
            Role::QuestionnaireDesigner => "perancang_kuesioner",
            Role::Methodologist => "metodolog",
            Role::Supervisor => "pengawas",
            Role::FieldWorker => "petugas",
            Role::Analyst => "analis",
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

/// Query row before role names are translated.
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
    #[error("Wrong email or password.")]
    InvalidCredentials,
    #[error("Too many attempts. Try again in 15 minutes.")]
    TooManyAttempts,
    #[error("The current password is wrong.")]
    WrongPassword,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("The email is already used by another account.")]
    EmailTaken,
    #[error("There must be at least one active system admin.")]
    LastAdmin,
    #[error("For your own account, use the change password menu.")]
    OwnPassword,
    #[error("The user was not found.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("internal error: {0}")]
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
        Err(IamError::Invalid("The email address is not valid."))
    }
}
