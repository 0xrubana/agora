//! A small survey end to end: invitations, web answers, generic links, and matching.

mod common;

use axum::http::StatusCode;
use common::{Client, Survey, answer, complete};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn invitation_to_submission(db: PgPool) {
    let s = Survey::new(db).await;
    let invitations = s.invite().await;
    assert_eq!(invitations.len(), 3);
    assert_eq!(
        s.invite().await.len(),
        3,
        "mengundang ulang tidak menggandakan"
    );
    let siti = invitations
        .iter()
        .find(|i| i["unit_code"] == "RT-1")
        .unwrap();
    assert_eq!(siti["name"], "Siti Aminah");

    let entered = s.enter(siti).await;
    assert_eq!(entered["step"], "sesi");
    let session = entered["token"].as_str().unwrap();
    let code = entered["personal_code"].as_str().unwrap();

    // The same submission is safe to repeat.
    let first = answer("v_nama", json!("Siti"));
    let body = json!({ "events": [first] });
    let got =
        s.c.ok("POST", "/cawi/v1/events", session, body.clone())
            .await;
    assert_eq!(
        (got["accepted"].as_i64(), got["last_seq"].as_i64()),
        (Some(1), Some(1))
    );
    let again = s.c.ok("POST", "/cawi/v1/events", session, body).await;
    assert_eq!(
        (again["accepted"].as_i64(), again["last_seq"].as_i64()),
        (Some(0), Some(1))
    );

    let (status, body) =
        s.c.call("POST", "/cawi/v1/submit", session, Value::Null)
            .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    // The name is confidential, so reopening needs the personal code.
    assert_eq!(s.enter(siti).await["step"], "kode_pribadi");
    let wrong = json!({ "token": siti["token"], "resume_code": "AAAAA-AAAAA" });
    let (status, _) = s.c.call("POST", "/cawi/v1/enter", "", wrong).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let right = json!({ "code": siti["code"], "resume_code": code.to_lowercase() });
    let entered = s.c.ok("POST", "/cawi/v1/enter", "", right).await;
    let session = entered["token"].as_str().unwrap();

    let doc =
        s.c.ok("GET", "/cawi/v1/document", session, Value::Null)
            .await;
    assert_eq!(
        doc["answers"]["answers"]["values"]["v_nama"]["value"],
        "Siti"
    );
    s.c.ok(
        "POST",
        "/cawi/v1/events",
        session,
        complete("Siti Aminah", 30),
    )
    .await;
    s.c.ok("POST", "/cawi/v1/submit", session, Value::Null)
        .await;
    s.c.ok("POST", "/cawi/v1/submit", session, Value::Null)
        .await;
    let (status, _) =
        s.c.call("POST", "/cawi/v1/events", session, complete("X", 1))
            .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "isian terkirim tidak bisa diubah"
    );

    let path = format!("/v1/stages/{}/responses?status=terkirim", s.stage);
    let docs = s.ok("GET", &path, Value::Null).await;
    assert_eq!(docs["total"], 1);
    assert_eq!(docs["items"][0]["unit_name"], "Siti Aminah");
    let path = format!("/v1/responses/{}", docs["items"][0]["id"].as_str().unwrap());
    let detail = s.ok("GET", &path, Value::Null).await;
    assert_eq!(
        detail["answers"]["answers"]["values"]["v_umur"]["value"],
        30
    );
    assert_eq!(detail["changes"].as_array().unwrap().len(), 2);
    let history = s.ok("GET", &format!("{path}/events"), Value::Null).await;
    assert_eq!(history.as_array().unwrap().len(), 4);

    // Identities are never stored as plain text.
    let leaked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM listing.unit WHERE strpos(encode(identity, 'escape'), 'Siti') > 0)
             OR EXISTS (SELECT 1 FROM response.response_event WHERE strpos(encode(payload, 'escape'), 'Siti') > 0)
             OR EXISTS (SELECT 1 FROM response.response_snapshot WHERE strpos(encode(content, 'escape'), 'Siti') > 0)",
    )
    .fetch_one(&s.c.db)
    .await
    .unwrap();
    assert!(!leaked);
    let changed = sqlx::query("UPDATE notify.audit_log SET action = 'x'")
        .execute(&s.c.db)
        .await;
    assert!(changed.is_err(), "catatan audit tidak bisa diubah");
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn revoke_and_reissue(db: PgPool) {
    let s = Survey::new(db).await;
    let link = s.invite().await.remove(0);
    let entered = s.enter(&link).await;
    let session = entered["token"].as_str().unwrap().to_owned();
    let path = format!(
        "/v1/stages/{}/links/{}",
        s.stage,
        link["link_id"].as_str().unwrap()
    );
    s.ok("DELETE", &path, Value::Null).await;
    let (status, _) =
        s.c.call("GET", "/cawi/v1/document", &session, Value::Null)
            .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let old = json!({ "token": link["token"] });
    let (status, _) = s.c.call("POST", "/cawi/v1/enter", "", old.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json!({ "expires_at": "2099-01-01T00:00:00Z" });
    s.ok("POST", &format!("{path}/reissue"), body).await;
    let (status, _) = s.c.call("POST", "/cawi/v1/enter", "", old).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "tautan lama tetap mati"
    );
    let fresh = s.invite().await;
    let fresh = fresh
        .iter()
        .find(|i| i["link_id"] == link["link_id"])
        .unwrap();
    assert_eq!(s.enter(fresh).await["step"], "sesi");
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn generic_link(db: PgPool) {
    let s = Survey::new(db).await;
    let links = format!("/v1/stages/{}/links", s.stage);
    let body = json!({ "label": "Poster", "region_code": "", "quota": 3,
                       "expires_at": "2099-01-01T00:00:00Z", "verification": "kode_wilayah" });
    s.ok("POST", &links, body).await;
    let list = s
        .ok("GET", &format!("{links}?kind=generik"), Value::Null)
        .await;
    let token = list[0]["token"].clone();
    let entered =
        s.c.ok("POST", "/cawi/v1/enter", "", json!({ "token": token }))
            .await;
    assert_eq!(entered["step"], "data_diri");

    let start = async |name: &str, region: &str| {
        let body =
            json!({ "token": token, "name": name, "address": "Jl. Mawar", "region_code": region });
        s.c.call("POST", "/cawi/v1/start", "", body).await
    };
    let (status, _) = start("Siti Aminah", "9999").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Replies for registered, duplicate, and unknown units must have the same shape.
    let mut shapes = vec![];
    let mut codes = vec![];
    for name in ["siti  aminah", "Siti Aminah", "Orang Baru"] {
        let (status, body) = start(name, "3171010001").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        shapes.push(
            body.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
        );
        codes.push(body["personal_code"].clone());
    }
    assert!(shapes.iter().all(|s| *s == shapes[0]));
    let (status, body) = start("Orang Keempat", "3171010001").await;
    assert_eq!(status, StatusCode::CONFLICT, "kuota: {body}");

    let resumed =
        s.c.ok("POST", "/cawi/v1/resume", "", json!({ "code": codes[2] }))
            .await;
    assert_eq!(resumed["step"], "sesi");

    // The first one matches directly; the other two wait for a decision.
    let path = format!("/v1/stages/{}/candidates", s.stage);
    let queue = s.ok("GET", &path, Value::Null).await;
    assert_eq!(queue.as_array().unwrap().len(), 2);
    assert_eq!(queue[0]["suggested_unit"]["code"], "RT-1");
    let id = |i: usize| queue[i]["response_id"].as_str().unwrap().to_owned();
    let decide = async |i: usize, unit: Value| {
        let path = format!("/v1/responses/{}/match", id(i));
        s.c.call("POST", &path, &s.token, json!({ "unit_code": unit }))
            .await
            .0
    };
    assert_eq!(
        decide(0, json!("RT-1")).await,
        StatusCode::CONFLICT,
        "unit sudah punya dokumen"
    );
    assert_eq!(decide(0, Value::Null).await, StatusCode::NO_CONTENT);
    assert_eq!(decide(1, json!("RT-2")).await, StatusCode::NO_CONTENT);
    assert_eq!(decide(1, Value::Null).await, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn region_and_organisation_scope(db: PgPool) {
    let s = Survey::new(db).await;
    s.invite().await;
    let (id, temporary) =
        s.c.create(&s.token, "pengawas@contoh.id", json!(["pengawas"]))
            .await;
    let token = s.c.activate("pengawas@contoh.id", &temporary).await;
    let path = format!("/v1/stages/{}/responses", s.stage);
    assert_eq!(s.c.ok("GET", &path, &token, Value::Null).await["total"], 3);

    let scope = json!([{ "role": "pengawas", "campaign_id": s.campaign, "region_code": "3172" }]);
    s.ok("PUT", &format!("/v1/users/{id}/scopes"), scope).await;
    let seen = s.c.ok("GET", &path, &token, Value::Null).await;
    assert_eq!(seen["total"], 1);
    assert_eq!(seen["items"][0]["unit_code"], "RT-3");
    let all = s.ok("GET", &path, Value::Null).await;
    let other = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["unit_code"] == "RT-1")
        .unwrap();
    let doc = format!("/v1/responses/{}", other["id"].as_str().unwrap());
    let (status, _) = s.c.call("GET", &doc, &token, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) =
        s.c.call("GET", &format!("{doc}/events"), &token, Value::Null)
            .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Another organisation sees nothing, even with every role.
    let c = Client::new(s.c.db.clone());
    let other = c.admin("Lain", "lain@contoh.id").await;
    let me = c.ok("GET", "/v1/auth/me", &other, Value::Null).await["id"].clone();
    let body = json!({ "email": "lain@contoh.id", "name": "L", "active": true, "roles": common::ALL_ROLES });
    c.ok(
        "PUT",
        &format!("/v1/users/{}", me.as_str().unwrap()),
        &other,
        body,
    )
    .await;
    for path in [
        path,
        doc,
        format!("/v1/campaigns/{}", s.campaign),
        format!("/v1/campaigns/{}/units", s.campaign),
    ] {
        let (status, _) = c.call("GET", &path, &other, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn versioned_regions_and_polygons(db: PgPool) {
    let s = Survey::new(db).await;
    let csv =
        "kode,nama,tingkat\n3171,Jakarta Selatan Baru,kabupaten\n3171010002,Blok C,blok_sensus\n";
    let body = json!({ "csv": csv, "valid_from": "2027-01-01" });
    let result = s.ok("POST", "/v1/regions/import", body).await;
    assert_eq!(
        (result["added"].as_i64(), result["changed"].as_i64()),
        (Some(1), Some(1))
    );
    let history = s.ok("GET", "/v1/regions/3171/history", Value::Null).await;
    assert_eq!(history[1]["valid_to"], "2027-01-01");
    let list = s.ok("GET", "/v1/regions?parent=3171", Value::Null).await;
    assert_eq!(list["path"].as_array().unwrap().len(), 2);
    assert_eq!(list["items"].as_array().unwrap().len(), 2);

    let bad = json!({ "csv": "kode,nama,tingkat\n9901,Tanpa induk,kabupaten\n31,,provinsi\n", "valid_from": "2027-01-01" });
    let (status, body) = s.c.call("POST", "/v1/regions/import", &s.token, bad).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["message"].as_str().unwrap().contains("Baris 3"),
        "{body}"
    );

    let area = json!({ "type": "FeatureCollection", "features": [{ "type": "Feature",
        "properties": { "kode": "3171010001" },
        "geometry": { "type": "Polygon", "coordinates": [[[106.7,-6.3],[106.9,-6.3],[106.9,-6.1],[106.7,-6.1],[106.7,-6.3]]] } }] });
    let body = json!({ "geojson": area.to_string() });
    assert_eq!(s.ok("POST", "/v1/regions/areas", body).await["matched"], 1);
    let areas = s
        .ok("GET", "/v1/regions/areas?parent=3171", Value::Null)
        .await;
    assert_eq!(areas["features"].as_array().unwrap().len(), 1);
}

/// The questionnaire is not cached yet and there are more submissions than connections. These used
/// to wait on each other until they timed out.
#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn concurrent_submissions_do_not_deadlock(db: PgPool) {
    let s = Survey::new(db).await;
    let session = s.enter(&s.invite().await[0]).await;
    let token = session["token"].as_str().unwrap();
    let c = &s.c;
    let push = |n| async move {
        c.ok(
            "POST",
            "/cawi/v1/events",
            token,
            common::complete("Siti", n),
        )
        .await;
    };
    let all = async {
        tokio::join!(
            push(1),
            push(2),
            push(3),
            push(4),
            push(5),
            push(6),
            push(7),
            push(8),
            push(9),
            push(10)
        )
    };
    let done = tokio::time::timeout(std::time::Duration::from_secs(20), all).await;
    assert!(done.is_ok(), "kiriman saling mengunci");
}
