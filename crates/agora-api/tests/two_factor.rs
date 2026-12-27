//! Autentikasi dua faktor dari pendaftaran sampai pemulihan.

mod common;

use axum::http::StatusCode;
use common::{Client, PASSWORD};
use serde_json::{Value, json};
use sqlx::PgPool;

const ME: &str = "/v1/auth/me";

/// Kode untuk `offset` langkah dari sekarang, dihitung di PostgreSQL supaya tidak memakai
/// kode yang sedang diuji.
async fn code(db: &PgPool, secret: &str, offset: i64) -> String {
    let key = data_encoding::BASE32_NOPAD
        .decode(secret.as_bytes())
        .unwrap();
    sqlx::query_scalar::<_, String>(
        "WITH mac AS (SELECT hmac(int8send(floor(extract(epoch FROM now()) / 30)::bigint + $2), $1, 'sha1') h),
              cut AS (SELECT h, get_byte(h, 19) & 15 AS o FROM mac)
         SELECT lpad((((get_byte(h, o) & 127) * 16777216::bigint + get_byte(h, o + 1) * 65536
                       + get_byte(h, o + 2) * 256 + get_byte(h, o + 3)) % 1000000)::text, 6, '0') FROM cut",
    )
    .bind(key)
    .bind(offset)
    .fetch_one(db)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn daftar_masuk_dan_pulihkan(db: PgPool) {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pgcrypto")
        .execute(&db)
        .await
        .unwrap();
    let c = Client::new(db.clone());
    let admin = c.admin("BPS", "admin@contoh.id").await;
    let (id, temporary) = c.create(&admin, "budi@contoh.id", json!(["petugas"])).await;
    let budi = c.activate("budi@contoh.id", &temporary).await;

    // Kewajiban organisasi menutup semua hal lain sampai dua faktor aktif.
    let rule = json!({ "require_two_factor": true });
    c.ok("PUT", "/v1/organization", &admin, rule).await;
    let me = c.ok("GET", ME, &budi, Value::Null).await;
    assert_eq!(
        (&me["needs"], &me["two_factor"]),
        (&json!("aktifkan_dua_faktor"), &json!(false))
    );
    let (status, body) = c.call("GET", "/v1/me/responses", &budi, Value::Null).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::FORBIDDEN, &json!("wajib_dua_faktor"))
    );

    let setup = c
        .ok("POST", "/v1/auth/two-factor/setup", &budi, Value::Null)
        .await;
    assert!(setup["qr_svg"].as_str().unwrap().contains("<svg"));
    let secret = setup["secret"].as_str().unwrap();
    let wrong = json!({ "code": "000000" });
    let (status, _) = c
        .call("POST", "/v1/auth/two-factor/enable", &budi, wrong)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json!({ "code": code(&db, secret, 0).await });
    let codes = c
        .ok("POST", "/v1/auth/two-factor/enable", &budi, body)
        .await["codes"]
        .clone();
    assert_eq!(codes.as_array().unwrap().len(), 8);
    assert_eq!(
        c.ok("GET", ME, &budi, Value::Null).await["needs"],
        Value::Null
    );

    // Kata sandi saja tidak lagi cukup, termasuk untuk mengganti kata sandi.
    let half = c.token("budi@contoh.id", PASSWORD).await;
    assert_eq!(c.ok("GET", ME, &half, Value::Null).await["needs"], "kode");
    for (method, path, body) in [
        ("GET", "/v1/me/responses", Value::Null),
        ("POST", "/v1/auth/two-factor/setup", Value::Null),
        (
            "POST",
            "/v1/auth/password",
            json!({ "current": PASSWORD, "new": "sandi lain yang panjang" }),
        ),
    ] {
        let (status, body) = c.call(method, path, &half, body).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::FORBIDDEN, &json!("perlu_kode")),
            "{path}"
        );
    }
    let used = json!({ "code": code(&db, secret, 0).await });
    let next = json!({ "code": code(&db, secret, 1).await });
    let verify = "/v1/auth/two-factor/verify";
    c.ok("POST", verify, &half, next.clone()).await;
    c.ok("GET", "/v1/me/responses", &half, Value::Null).await;
    let again = c.token("budi@contoh.id", PASSWORD).await;
    for replayed in [used, next] {
        let (status, _) = c.call("POST", verify, &again, replayed).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "kode hanya berlaku sekali"
        );
    }
    // Kode pemulihan sekali pakai.
    let recovery = json!({ "code": codes[0].as_str().unwrap().to_lowercase() });
    c.ok("POST", verify, &again, recovery.clone()).await;
    let third = c.token("budi@contoh.id", PASSWORD).await;
    let (status, _) = c.call("POST", verify, &third, recovery).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Menebak dibatasi.
    let mut last = status;
    for _ in 0..6 {
        last = c
            .call("POST", verify, &third, json!({ "code": "111111" }))
            .await
            .0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);

    // Admin mengatur ulang akun yang ponselnya hilang.
    let reset = format!("/v1/users/{id}/password");
    let (status, body) = c.call("POST", &reset, &admin, Value::Null).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::FORBIDDEN, &json!("wajib_dua_faktor"))
    );
    sqlx::query("UPDATE iam.org SET require_two_factor = false")
        .execute(&db)
        .await
        .unwrap();
    let made = c.ok("POST", &reset, &admin, Value::Null).await;
    let fresh = c
        .token(
            "budi@contoh.id",
            made["temporary_password"].as_str().unwrap(),
        )
        .await;
    let me = c.ok("GET", ME, &fresh, Value::Null).await;
    assert_eq!(
        (&me["needs"], &me["two_factor"]),
        (&json!("ganti_sandi"), &json!(false))
    );
}
