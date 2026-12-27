//! The organisation being served, passed on to PostgreSQL Row-Level Security.
//!
//! The policies are in migration 0010. Every connection from [`pool`] uses the `agora_app` role and
//! sets `agora.org` each time it is acquired, so module code never has to. Work outside [`system`]
//! sees no rows at all, including anything inside `tokio::spawn`.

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

/// Runs work that may see every organisation: background jobs, admin commands, and requests whose
/// owner is not known yet. Narrow it with [`enter`].
pub async fn system<F: Future>(work: F) -> F::Output {
    CURRENT.scope(Cell::new(Reach::System), work).await
}

/// Limits the rest of this work to one organisation.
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

/// The application's connection pool. Migrations must have run first, because they create its role.
pub fn pool(max: u32, options: PgConnectOptions) -> sqlx::PgPool {
    PgPoolOptions::new()
        .max_connections(max)
        // `before_acquire` already tests the connection.
        .test_before_acquire(false)
        // New connections do not go through `before_acquire`.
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
