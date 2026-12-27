//! Akun bawaan: satu untuk setiap peran, dibuat saat basis data masih kosong.

use agora_iam::{Cx, Error, NewUser, Role, User};
use agora_workforce::WorkerInput;

const ORG: &str = "Organisasi utama";

/// Email, nama, dan peran akun bawaan.
pub const ACCOUNTS: [(&str, &str, Role); 8] = [
    ("superadmin@agora.local", "Superadmin", Role::Superadmin),
    ("admin@agora.local", "Admin Sistem", Role::AdminSistem),
    (
        "manajer@agora.local",
        "Manajer Kegiatan",
        Role::ManajerKegiatan,
    ),
    (
        "perancang@agora.local",
        "Perancang Kuesioner",
        Role::PerancangKuesioner,
    ),
    ("metodolog@agora.local", "Metodolog", Role::Metodolog),
    ("pengawas@agora.local", "Pengawas", Role::Pengawas),
    ("petugas@agora.local", "Petugas", Role::Petugas),
    ("analis@agora.local", "Analis", Role::Analis),
];

/// Mengembalikan kata sandi awal bila akunnya baru dibuat; `None` bila sudah ada pengguna.
///
/// Tanpa `password`, kata sandinya acak dan wajib diganti saat pertama masuk.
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
    // Pengawas dan petugas perlu tercatat sebagai petugas supaya bisa ditempatkan di kegiatan.
    for (code, role) in [("PGW-01", Role::Pengawas), ("PTG-01", Role::Petugas)] {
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
