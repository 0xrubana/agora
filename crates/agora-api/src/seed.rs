//! Default accounts: one per role, created while the database is still empty.

use agora_iam::{Cx, Error, NewUser, Role, User};
use agora_workforce::WorkerInput;

const ORG: &str = "Organisasi utama";

/// Email, name, and role of the default accounts.
pub const ACCOUNTS: [(&str, &str, Role); 8] = [
    ("superadmin@agora.local", "Superadmin", Role::Superadmin),
    ("admin@agora.local", "Admin Sistem", Role::SystemAdmin),
    (
        "manajer@agora.local",
        "Manajer Kegiatan",
        Role::CampaignManager,
    ),
    (
        "perancang@agora.local",
        "Perancang Kuesioner",
        Role::QuestionnaireDesigner,
    ),
    ("metodolog@agora.local", "Metodolog", Role::Methodologist),
    ("pengawas@agora.local", "Pengawas", Role::Supervisor),
    ("petugas@agora.local", "Petugas", Role::FieldWorker),
    ("analis@agora.local", "Analis", Role::Analyst),
];

/// Returns the initial password if the accounts were just created; `None` if users already exist.
///
/// Without `password`, it is random and must be changed at first sign-in.
pub async fn default_accounts(cx: &Cx, password: Option<&str>) -> Result<Option<String>, Error> {
    let accounts = ACCOUNTS.map(|(email, name, role)| NewUser {
        email: email.to_owned(),
        name: name.to_owned(),
        roles: vec![role],
    });
    let Some((users, password)) =
        agora_iam::create_defaults(&cx.db, ORG, accounts.into(), password)
            .await
            .map_err(|e| Error::Internal(e.to_string()))?
    else {
        return Ok(None);
    };
    // Supervisors and field workers must be registered as workers before they can join a campaign.
    for (code, role) in [("PGW-01", Role::Supervisor), ("PTG-01", Role::FieldWorker)] {
        if let Some(user) = users.iter().find(|u| u.roles == [role]) {
            add_worker(cx, code, user).await?;
        }
    }
    Ok(Some(password))
}

async fn add_worker(cx: &Cx, code: &str, user: &User) -> Result<(), Error> {
    let input = WorkerInput {
        code: code.to_owned(),
        name: user.name.clone(),
        phone: String::new(),
        email: user.email.clone(),
        region_code: String::new(),
        active: true,
        notes: String::new(),
    };
    let worker = agora_workforce::save_worker(cx, user.org_id, None, input).await?;
    agora_workforce::link_account(cx, user.org_id, worker.id, user.id).await
}
