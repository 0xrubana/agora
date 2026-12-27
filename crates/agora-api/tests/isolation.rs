//! Row-Level Security: other organisations stay invisible even when a query forgets to filter.

mod common;

use agora_iam::tenant;
use common::Survey;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn database_blocks_other_organisations(db: PgPool) {
    let s = Survey::new(db.clone()).await;
    let session = s.enter(&s.invite().await[0]).await;
    let token = session["token"].as_str().unwrap();
    s.c.ok(
        "POST",
        "/cawi/v1/events",
        token,
        common::complete("Siti", 40),
    )
    .await;
    let other = s.c.admin("Dinas lain", "lain@contoh.id").await;
    let me = s.c.ok("GET", "/v1/auth/me", &other, Value::Null).await;
    let other: Uuid = me["org_id"].as_str().unwrap().parse().unwrap();

    let app = tenant::pool(2, (*db.connect_options()).clone());
    let tables = [
        "listing.unit",
        "response.response",
        "response.response_event",
        "response.response_snapshot",
        "response.access_link",
        "campaign.stage",
        "questionnaire.form_version",
        "region.region",
    ];
    for table in tables {
        let count = async || -> i64 {
            let sql = sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
            sqlx::query_scalar(sql).fetch_one(&app).await.unwrap()
        };
        assert_eq!(count().await, 0, "{table} tanpa pemilik");
        assert!(tenant::system(count()).await > 0, "{table} untuk sistem");
        let seen = tenant::system(async {
            tenant::enter(other);
            count().await
        });
        assert_eq!(seen.await, 0, "{table} untuk organisasi lain");
    }

    // Writing on behalf of another organisation is rejected too.
    let write = tenant::system(async {
        tenant::enter(other);
        sqlx::query(
            "INSERT INTO region.reference_list (id, org_id, code, title) VALUES ($1, $2, 'x', 'x')",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .execute(&app)
        .await
    });
    let error = write.await.unwrap_err().to_string();
    assert!(error.contains("row-level security"), "{error}");
    app.close().await;
}

/// New tables must have a policy, except those that hold no organisation data.
#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn every_table_has_a_policy(db: PgPool) {
    let open: Vec<String> = sqlx::query_scalar(
        "SELECT c.oid::regclass::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE c.relkind IN ('r', 'p') AND NOT c.relispartition AND NOT c.relrowsecurity
           AND n.nspname NOT IN ('pg_catalog', 'information_schema', 'public') ORDER BY 1",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(json!(open), json!(["iam.login_attempt", "response.rate"]));
}
