//! Organisasi yang sedang dilayani, diteruskan ke Row-Level Security PostgreSQL.
//!
//! Kebijakannya ada di migrasi 0010. Setiap koneksi dari [`pool`] memakai peran `agora_app` dan
//! menyetel `agora.org` setiap kali diambil, jadi kode modul tidak perlu menyetelnya sendiri.
//! Pekerjaan di luar [`system`] tidak melihat baris apa pun, termasuk isi `tokio::spawn`.

use std::cell::Cell;
use std::future::Future;

use sqlx::postgres::{PgConnectOptions, PgConnection, PgPoolOptions};
use uuid::Uuid;

#[derive(Clone, Copy)]
enum Reach {
    System,
    Org(Uuid),
}

tokio::task_local! {
    static CURRENT: Cell<Reach>;
}

/// Menjalankan pekerjaan yang boleh melihat semua organisasi: pekerjaan latar, perintah admin,
/// dan permintaan yang pemiliknya belum dikenali. Persempit dengan [`enter`].
pub async fn system<F: Future>(work: F) -> F::Output {
    CURRENT.scope(Cell::new(Reach::System), work).await
}

/// Membatasi sisa pekerjaan ini pada satu organisasi.
pub fn enter(org: Uuid) {
    let _ = CURRENT.try_with(|current| current.set(Reach::Org(org)));
}

async fn apply(db: &mut PgConnection) -> Result<(), sqlx::Error> {
    let org = match CURRENT.try_with(Cell::get) {
        Ok(Reach::System) => "*".to_owned(),
        Ok(Reach::Org(org)) => org.to_string(),
        Err(_) => String::new(),
    };
    sqlx::query("SELECT set_config('agora.org', $1, false)")
        .bind(org)
        .execute(db)
        .await?;
    Ok(())
}

/// Kumpulan koneksi aplikasi. Migrasi harus sudah dijalankan, karena perannya dibuat di sana.
pub fn pool(max: u32, options: PgConnectOptions) -> sqlx::PgPool {
    PgPoolOptions::new()
        .max_connections(max)
        // `before_acquire` sudah menguji koneksinya.
        .test_before_acquire(false)
        // Koneksi baru tidak melewati `before_acquire`.
        .after_connect(|db, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE agora_app").execute(&mut *db).await?;
                apply(db).await
            })
        })
        .before_acquire(|db, _| {
            Box::pin(async move {
                apply(db).await?;
                Ok(true)
            })
        })
        .connect_lazy_with(options)
}
