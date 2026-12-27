//! Tests over HTTP against a real database. Needs DATABASE_URL.

mod common;

use axum::http::StatusCode;
use common::{Client, PASSWORD};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn healthz_and_openapi(db: PgPool) {
    let c = Client::new(db);
    let (status, body) = c.call("GET", "/healthz", "", Value::Null).await;
    assert_eq!((status, &body["status"]), (StatusCode::OK, &json!("ok")));
    let (_, body) = c.call("GET", "/openapi.json", "", Value::Null).await;
    assert!(body["paths"]["/v1/users/{id}"]["put"].is_object());
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn sign_in_and_out(db: PgPool) {
    let c = Client::new(db);
    c.admin("A", "admin@a.id").await;

    // Emails are case-insensitive; an unknown account and a wrong password are indistinguishable.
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
async fn expired_session_is_rejected(db: PgPool) {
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
async fn sign_in_attempts_are_limited(db: PgPool) {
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
async fn temporary_password_must_be_changed(db: PgPool) {
    let c = Client::new(db);
    let admin = agora_iam::create_admin(
        &c.db,
        "A",
        "admin@a.id",
        "Admin",
        agora_iam::Role::SystemAdmin,
    )
    .await;
    let temporary = admin.unwrap().temporary_password;
    let token = c.token("admin@a.id", &temporary).await;
    let other = c.token("admin@a.id", &temporary).await;

    let (status, body) = c.call("GET", "/v1/users", &token, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "must_change_password");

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
    // Other sessions end, and the temporary password stops working.
    let (status, _) = c.call("GET", "/v1/auth/me", &other, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = c.login("admin@a.id", &temporary).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn admin_manages_users(db: PgPool) {
    let c = Client::new(db);
    let admin = c.admin("A", "admin@a.id").await;
    let (id, temporary) = c.create(&admin, "budi@a.id", json!(["petugas"])).await;
    let budi = c.activate("budi@a.id", &temporary).await;

    // Only admins can open the user list.
    let (status, body) = c.call("GET", "/v1/users", &budi, Value::Null).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::FORBIDDEN, &json!("forbidden"))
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

    // A reset ends the sessions and issues a new temporary password.
    let path = format!("/v1/users/{id}");
    let reset = format!("{path}/password");
    let (status, body) = c.call("POST", &reset, &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = c.call("GET", "/v1/auth/me", &budi, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let temporary = body["temporary_password"].as_str().unwrap();
    let budi = c.token("budi@a.id", temporary).await;

    // Deactivating an account ends its sessions and blocks sign-in.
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
async fn last_admin_is_protected(db: PgPool) {
    let c = Client::new(db);
    let admin = c.admin("A", "admin@a.id").await;
    let (_, me) = c.call("GET", "/v1/auth/me", &admin, Value::Null).await;
    let path = format!("/v1/users/{}", me["id"].as_str().unwrap());

    for (active, roles) in [(false, json!(["admin_sistem"])), (true, json!([]))] {
        let body = json!({ "email": "admin@a.id", "name": "A", "active": active, "roles": roles });
        let (status, body) = c.call("PUT", &path, &admin, body).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::CONFLICT, &json!("last_admin"))
        );
    }
    // A rejected change must leave nothing behind.
    let (status, _) = c.call("GET", "/v1/users", &admin, Value::Null).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = c
        .call("POST", &format!("{path}/password"), &admin, Value::Null)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn other_organisations_are_invisible(db: PgPool) {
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

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn default_accounts_and_superadmin(db: PgPool) {
    use agora_api::seed::{ACCOUNTS, default_accounts};
    use agora_iam::tenant::system;

    let c = Client::new(db);
    let weak = system(default_accounts(&c.cx, Some("pendek"))).await;
    assert!(weak.is_err());
    let made = system(default_accounts(&c.cx, Some("sandi untuk uji"))).await;
    assert_eq!(made.unwrap().as_deref(), Some("sandi untuk uji"));
    let again = system(default_accounts(&c.cx, Some("sandi yang lain"))).await;
    assert_eq!(again.unwrap(), None, "tidak menimpa pengguna yang ada");

    // Every account is usable right away.
    let mut tokens = vec![];
    for (email, ..) in ACCOUNTS {
        let token = c.token(email, "sandi untuk uji").await;
        let me = c.ok("GET", "/v1/auth/me", &token, Value::Null).await;
        assert_eq!(me["needs"], Value::Null, "{me}");
        tokens.push((token, me["id"].as_str().unwrap().to_owned()));
    }
    let [(root, root_id), (admin, admin_id), ..] = &tokens[..] else {
        panic!()
    };

    // A superadmin passes every role check; a system admin does not.
    for path in [
        "/v1/forms",
        "/v1/workers",
        "/v1/campaigns",
        "/v1/me/responses",
        "/v1/users",
    ] {
        c.ok("GET", path, root, Value::Null).await;
    }
    let (status, _) = c.call("GET", "/v1/workers", admin, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let workers = c.ok("GET", "/v1/workers", root, Value::Null).await;
    assert_eq!(workers.as_array().unwrap().len(), 2, "{workers}");

    // A system admin cannot promote themselves or take over a superadmin.
    let body = json!({ "email": "admin@agora.local", "name": "A", "active": true, "roles": ["superadmin"] });
    for (method, path, body) in [
        ("PUT", format!("/v1/users/{admin_id}"), body.clone()),
        (
            "PUT",
            format!("/v1/users/{root_id}"),
            json!({ "email": "x@y.id", "name": "X", "active": false, "roles": [] }),
        ),
        ("POST", format!("/v1/users/{root_id}/password"), Value::Null),
        (
            "POST",
            "/v1/users".to_owned(),
            json!({ "email": "z@y.id", "name": "Z", "roles": ["superadmin"] }),
        ),
    ] {
        let (status, _) = c.call(method, &path, admin, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}");
    }
    c.ok("PUT", &format!("/v1/users/{admin_id}"), root, body)
        .await;
}
