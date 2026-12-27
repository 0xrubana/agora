//! Designing and publishing questionnaires over HTTP. Needs DATABASE_URL.

mod common;

use axum::http::StatusCode;
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn designer(c: &Client, org: &str, domain: &str) -> String {
    let admin = c.admin(org, &format!("admin@{domain}")).await;
    let email = format!("perancang@{domain}");
    let (_, temporary) = c
        .create(&admin, &email, json!(["perancang_kuesioner"]))
        .await;
    c.activate(&email, &temporary).await
}

async fn new_form(c: &Client, token: &str, code: &str) -> String {
    let body = json!({ "code": code, "title": "Survei", "template": "pendataan_keluarga" });
    let (status, body) = c.call("POST", "/v1/forms", token, body).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["form"]["draft"], 1);
    format!("/v1/forms/{}", body["form"]["id"].as_str().unwrap())
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn from_draft_to_second_version(db: PgPool) {
    let c = Client::new(db);
    let token = designer(&c, "A", "a.id").await;
    let form = new_form(&c, &token, "keluarga").await;
    let v1 = format!("{form}/versions/1");
    let publish = format!("{v1}/publish");

    let (_, version) = c.call("GET", &v1, &token, Value::Null).await;
    let good = version["source"].as_str().unwrap().to_owned();

    // A draft with errors can still be saved, but not published.
    let bad = good.replace("jika umur >= 10", "jika umurr >= 10");
    let (status, saved) = c
        .call("PUT", &v1, &token, json!({ "source": bad, "revision": 1 }))
        .await;
    assert_eq!((status, &saved["revision"]), (StatusCode::OK, &json!(2)));
    let (status, body) = c
        .call("POST", &publish, &token, json!({ "revision": 2 }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["message"].as_str().unwrap().contains("umurr"),
        "{body}"
    );

    // An old revision does not overwrite a newer one.
    let (status, body) = c
        .call("PUT", &v1, &token, json!({ "source": good, "revision": 1 }))
        .await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::CONFLICT, &json!("stale_revision"))
    );

    // A failing scenario, a different code, and a different version number all block publishing.
    let mut revision = 2;
    for (source, reason) in [
        (
            good.replace("harap jumlah_bekerja = 1", "harap jumlah_bekerja = 2"),
            "does not pass",
        ),
        (
            good.replace("kuesioner keluarga", "kuesioner lain"),
            "must stay",
        ),
        (good.replace("versi 1 {", "versi 9 {"), "must be 1"),
        (good.replace("\"Survei\"", "\"Survei keluarga\""), ""),
    ] {
        c.call(
            "PUT",
            &v1,
            &token,
            json!({ "source": source, "revision": revision }),
        )
        .await;
        revision += 1;
        let (status, body) = c
            .call("POST", &publish, &token, json!({ "revision": revision }))
            .await;
        if reason.is_empty() {
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(body["form"]["title"], "Survei keluarga");
            assert_eq!(body["versions"][0]["digest"].as_str().unwrap().len(), 64);
        } else {
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert!(body["message"].as_str().unwrap().contains(reason), "{body}");
        }
    }

    // A published version is locked, in the database too.
    let change = json!({ "source": good, "revision": revision });
    let (status, body) = c.call("PUT", &v1, &token, change).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::CONFLICT, &json!("published"))
    );
    let direct = sqlx::query("UPDATE questionnaire.form_version SET source = ''")
        .execute(&c.db)
        .await;
    assert!(direct.is_err());

    let versions = format!("{form}/versions");
    let (status, body) = c.call("POST", &versions, &token, Value::Null).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        (&body["form"]["draft"], &body["form"]["published"]),
        (&json!(2), &json!(1))
    );
    let (status, _) = c.call("POST", &versions, &token, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT);

    // The type change is rejected because version 1 data would no longer fit.
    let v2 = format!("{form}/versions/2");
    let (_, version) = c.call("GET", &v2, &token, Value::Null).await;
    assert!(
        version["previous_source"]
            .as_str()
            .unwrap()
            .contains("versi 1 {")
    );
    let source = version["source"].as_str().unwrap();
    let changed = source.replace("status_lain   teks ", "status_lain   tanggal ");
    c.call(
        "PUT",
        &v2,
        &token,
        json!({ "source": changed, "revision": 1 }),
    )
    .await;
    let (status, body) = c
        .call(
            "POST",
            &format!("{v2}/publish"),
            &token,
            json!({ "revision": 2 }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("changed from teks"),
        "{body}"
    );
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn permissions_and_organisation(db: PgPool) {
    let c = Client::new(db);
    let a = designer(&c, "A", "a.id").await;
    let b = designer(&c, "B", "b.id").await;
    let form = new_form(&c, &a, "keluarga").await;

    // An admin without the designer role cannot open questionnaires.
    let admin = c.token("admin@a.id", common::PASSWORD).await;
    let (status, _) = c.call("GET", "/v1/forms", &admin, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (_, list) = c.call("GET", "/v1/forms", &b, Value::Null).await;
    assert_eq!(list, json!([]));
    let version = format!("{form}/versions/1");
    for (method, path, body) in [
        ("GET", form.clone(), Value::Null),
        ("GET", version.clone(), Value::Null),
        (
            "PUT",
            version.clone(),
            json!({ "source": "x", "revision": 1 }),
        ),
        (
            "POST",
            format!("{version}/publish"),
            json!({ "revision": 1 }),
        ),
        ("POST", format!("{form}/versions"), Value::Null),
    ] {
        let (status, _) = c.call(method, &path, &b, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }

    // Codes are unique per organisation, not across the whole system.
    new_form(&c, &b, "keluarga").await;
    for (code, status) in [
        ("keluarga", StatusCode::CONFLICT),
        ("umum", StatusCode::UNPROCESSABLE_ENTITY),
        ("dua kata", StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let body = json!({ "code": code, "title": "X", "template": "kerangka" });
        assert_eq!(
            c.call("POST", "/v1/forms", &a, body).await.0,
            status,
            "{code}"
        );
    }
}
