//! Uji lewat HTTP dengan basis data sungguhan. Perlu DATABASE_URL.

mod common;

use axum::http::StatusCode;
use common::{Client, PASSWORD};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn healthz_dan_openapi(db: PgPool) {
    let c = Client::new(db);
    let (status, body) = c.call("GET", "/healthz", "", Value::Null).await;
    assert_eq!((status, &body["status"]), (StatusCode::OK, &json!("ok")));
    let (_, body) = c.call("GET", "/openapi.json", "", Value::Null).await;
    assert!(body["paths"]["/v1/users/{id}"]["put"].is_object());
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn masuk_dan_keluar(db: PgPool) {
    let c = Client::new(db);
    c.admin("A", "admin@a.id").await;

    // Email tidak peka huruf besar; akun tak dikenal dan sandi salah tidak bisa dibedakan.
    let token = c.token(" Admin@A.id ", PASSWORD).await;
    let wrong = c.login("admin@a.id", "salah").await;
    assert_eq!(wrong.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, c.login("tidak-ada@a.id", "salah").await);

    let (status, me) = c.call("GET", "/v1/auth/me", &token, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["roles"], json!(["admin_sistem"]));
    assert!(me.get("password_hash").is_none());

    c.call("POST", "/v1/auth/logout", &token, Value::Null).await;
    let (status, _) = c.call("GET", "/v1/auth/me", &token, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = c.call("GET", "/v1/users", "", Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn sesi_kedaluwarsa_ditolak(db: PgPool) {
    let c = Client::new(db);
    let token = c.admin("A", "admin@a.id").await;
    sqlx::query("UPDATE iam.session SET expires_at = now() - interval '1 second'")
        .execute(&c.db)
        .await
        .unwrap();
    let (status, _) = c.call("GET", "/v1/auth/me", &token, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn percobaan_masuk_dibatasi(db: PgPool) {
    let c = Client::new(db);
    c.admin("A", "admin@a.id").await;
    for email in ["admin@a.id", "tidak-ada@a.id"] {
        for _ in 0..5 {
            assert_eq!(c.login(email, "salah").await.0, StatusCode::UNAUTHORIZED);
        }
        let (status, _) = c.login(email, PASSWORD).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    }
    sqlx::query("UPDATE iam.login_attempt SET window_start = now() - interval '16 minutes'")
        .execute(&c.db)
        .await
        .unwrap();
    c.token("admin@a.id", PASSWORD).await;
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn sandi_sementara_wajib_diganti(db: PgPool) {
    let c = Client::new(db);
    let admin = agora_iam::create_admin(&c.db, "A", "admin@a.id", "Admin").await;
    let temporary = admin.unwrap().temporary_password;
    let token = c.token("admin@a.id", &temporary).await;
    let other = c.token("admin@a.id", &temporary).await;

    let (status, body) = c.call("GET", "/v1/users", &token, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "wajib_ganti_sandi");

    for (current, new) in [
        ("salah", PASSWORD),
        (&temporary, "pendek"),
        (&temporary, &temporary),
    ] {
        let body = json!({ "current": current, "new": new });
        let (status, _) = c.call("POST", "/v1/auth/password", &token, body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let body = json!({ "current": temporary, "new": PASSWORD });
    let (status, _) = c.call("POST", "/v1/auth/password", &token, body).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = c.call("GET", "/v1/users", &token, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    // Sesi lain berakhir, dan sandi sementara tidak berlaku lagi.
    let (status, _) = c.call("GET", "/v1/auth/me", &other, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = c.login("admin@a.id", &temporary).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn admin_mengelola_pengguna(db: PgPool) {
    let c = Client::new(db);
    let admin = c.admin("A", "admin@a.id").await;
    let (id, temporary) = c.create(&admin, "budi@a.id", json!(["petugas"])).await;
    let budi = c.activate("budi@a.id", &temporary).await;

    // Selain admin tidak bisa membuka daftar pengguna.
    let (status, body) = c.call("GET", "/v1/users", &budi, Value::Null).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::FORBIDDEN, &json!("tidak_berhak"))
    );

    let (_, page) = c.call("GET", "/v1/users?q=BUDI", &admin, Value::Null).await;
    assert_eq!(
        (&page["total"], &page["items"][0]["id"]),
        (&json!(1), &json!(id))
    );

    let body = json!({ "email": "ADMIN@a.id", "name": "X", "roles": [] });
    let (status, _) = c.call("POST", "/v1/users", &admin, body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let body = json!({ "email": "x@a.id", "name": " ", "roles": [] });
    let (status, _) = c.call("POST", "/v1/users", &admin, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Reset mengakhiri sesi dan memberi sandi sementara baru.
    let path = format!("/v1/users/{id}");
    let reset = format!("{path}/password");
    let (status, body) = c.call("POST", &reset, &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = c.call("GET", "/v1/auth/me", &budi, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let temporary = body["temporary_password"].as_str().unwrap();
    let budi = c.token("budi@a.id", temporary).await;

    // Menonaktifkan akun mengakhiri sesi dan menolak masuk.
    let body = json!({ "email": "budi@a.id", "name": "Budi S", "active": false,
                       "roles": ["pengawas", "analis", "analis"] });
    let (status, user) = c.call("PUT", &path, &admin, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(user["roles"], json!(["pengawas", "analis"]));
    let (status, _) = c.call("GET", "/v1/auth/me", &budi, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = c.login("budi@a.id", temporary).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn admin_terakhir_dilindungi(db: PgPool) {
    let c = Client::new(db);
    let admin = c.admin("A", "admin@a.id").await;
    let (_, me) = c.call("GET", "/v1/auth/me", &admin, Value::Null).await;
    let path = format!("/v1/users/{}", me["id"].as_str().unwrap());

    for (active, roles) in [(false, json!(["admin_sistem"])), (true, json!([]))] {
        let body = json!({ "email": "admin@a.id", "name": "A", "active": active, "roles": roles });
        let (status, body) = c.call("PUT", &path, &admin, body).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::CONFLICT, &json!("admin_terakhir"))
        );
    }
    // Perubahan yang ditolak tidak boleh tersisa.
    let (status, _) = c.call("GET", "/v1/users", &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = c
        .call("POST", &format!("{path}/password"), &admin, Value::Null)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn organisasi_lain_tidak_terlihat(db: PgPool) {
    let c = Client::new(db);
    let a = c.admin("A", "admin@a.id").await;
    let b = c.admin("B", "admin@b.id").await;
    let (id, _) = c.create(&b, "budi@b.id", json!(["petugas"])).await;

    let (_, page) = c.call("GET", "/v1/users", &a, Value::Null).await;
    assert_eq!(page["total"], 1);
    let path = format!("/v1/users/{id}");
    let update = json!({ "email": "z@z.id", "name": "Z", "active": true, "roles": [] });
    for (method, path, body) in [
        ("GET", path.clone(), Value::Null),
        ("PUT", path.clone(), update),
        ("POST", format!("{path}/password"), Value::Null),
    ] {
        let (status, _) = c.call(method, &path, &a, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
    }
}
