//! Klien HTTP untuk uji.
#![allow(dead_code)] // setiap berkas uji memakai sebagian saja

use agora_api::{AppState, app};
use agora_iam::{Cx, Role, Vault, tenant};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub const PASSWORD: &str = "sandi baru yang panjang";

pub struct Client {
    app: Router,
    pub cx: Cx,
    /// Koneksi pemilik basis data, tidak dibatasi per organisasi.
    pub db: PgPool,
}

impl Client {
    pub fn new(db: PgPool) -> Self {
        let state = AppState::new(
            tenant::pool(5, (*db.connect_options()).clone()),
            Vault::new(&"0".repeat(64)).unwrap(),
        );
        Client {
            cx: state.cx.clone(),
            app: app(state),
            db,
        }
    }

    pub async fn call(
        &self,
        method: &str,
        path: &str,
        token: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if !token.is_empty() {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Memastikan berhasil, lalu mengembalikan isinya.
    pub async fn ok(&self, method: &str, path: &str, token: &str, body: Value) -> Value {
        let (status, body) = self.call(method, path, token, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {body}");
        body
    }

    pub async fn login(&self, email: &str, password: &str) -> (StatusCode, Value) {
        let body = json!({ "email": email, "password": password });
        self.call("POST", "/v1/auth/login", "", body).await
    }

    pub async fn token(&self, email: &str, password: &str) -> String {
        let (status, body) = self.login(email, password).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["token"].as_str().unwrap().to_owned()
    }

    /// Mengganti kata sandi sementara, lalu mengembalikan token yang siap dipakai.
    pub async fn activate(&self, email: &str, temporary: &str) -> String {
        let token = self.token(email, temporary).await;
        let body = json!({ "current": temporary, "new": PASSWORD });
        let (status, body) = self.call("POST", "/v1/auth/password", &token, body).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        token
    }

    pub async fn admin(&self, org: &str, email: &str) -> String {
        let admin = agora_iam::create_admin(&self.db, org, email, "Admin", Role::AdminSistem).await;
        self.activate(email, &admin.unwrap().temporary_password)
            .await
    }

    /// Mengembalikan (id, kata sandi sementara).
    pub async fn create(&self, admin: &str, email: &str, roles: Value) -> (String, String) {
        let body = json!({ "email": email, "name": "Budi", "roles": roles });
        let (status, body) = self.call("POST", "/v1/users", admin, body).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        (
            body["user"]["id"].as_str().unwrap().to_owned(),
            body["temporary_password"].as_str().unwrap().to_owned(),
        )
    }
}

/// Semua peran, supaya uji alur cukup memakai satu akun.
pub const ALL_ROLES: [&str; 7] = [
    "admin_sistem",
    "manajer_kegiatan",
    "perancang_kuesioner",
    "metodolog",
    "pengawas",
    "petugas",
    "analis",
];

pub const REGIONS: &str = "kode,nama,tingkat,strata,ukuran\n\
    31,DKI Jakarta,provinsi,,\n\
    3171,Jakarta Selatan,kabupaten,,\n\
    3172,Jakarta Timur,kabupaten,,\n\
    3171010001,Blok A,blok_sensus,kota,40\n\
    3172010001,Blok B,blok_sensus,kota,60\n";

pub const UNITS: &str = "kode;wilayah;nama;alamat;email;lintang;bujur\n\
    RT-1;3171010001;Siti Aminah;Jl. Mawar 1;siti@contoh.test;-6,2;106,8\n\
    RT-2;3171010001;Budi Santoso;Jl. Mawar 2;;;\n\
    RT-3;3172010001;Rudi Hartono;Jl. Melati 3;;;\n";

/// Survei kecil yang sudah berjalan: satu tahap pendataan dan tiga unit.
pub struct Survey {
    pub c: Client,
    pub token: String,
    pub user: String,
    pub campaign: String,
    pub stage: String,
}

impl Survey {
    pub async fn new(db: PgPool) -> Self {
        Self::with_form(db, "kerangka").await
    }

    pub async fn with_form(db: PgPool, template: &str) -> Self {
        let c = Client::new(db);
        let token = c.admin("BPS", "admin@contoh.id").await;
        let user = c.ok("GET", "/v1/auth/me", &token, Value::Null).await["id"].clone();
        let user = user.as_str().unwrap().to_owned();
        let body = json!({ "email": "admin@contoh.id", "name": "Admin", "active": true, "roles": ALL_ROLES });
        c.ok("PUT", &format!("/v1/users/{user}"), &token, body)
            .await;
        let body = json!({ "csv": REGIONS, "valid_from": "2026-01-01" });
        c.ok("POST", "/v1/regions/import", &token, body).await;
        let body = json!({ "code": "survei_uji", "title": "Uji", "template": template });
        let form = c.ok("POST", "/v1/forms", &token, body).await["form"]["id"].clone();
        let form = form.as_str().unwrap();
        let path = format!("/v1/forms/{form}/versions/1/publish");
        c.ok("POST", &path, &token, json!({ "revision": 1 })).await;
        let dates = json!({ "starts_on": "2026-01-01", "ends_on": "2099-12-31" });
        let mut body =
            json!({ "code": "S1", "name": "Survei uji", "kind": "survei", "copy_from": null });
        merge(&mut body, &dates);
        let campaign = c.ok("POST", "/v1/campaigns", &token, body).await["id"].clone();
        let campaign = campaign.as_str().unwrap().to_owned();
        let mut body = json!({ "kind": "pendataan", "name": "Pendataan", "form_id": form,
                               "form_version": 1, "completion_pct": 100 });
        merge(&mut body, &dates);
        let path = format!("/v1/campaigns/{campaign}");
        let made = c.ok("POST", &format!("{path}/stages"), &token, body).await;
        let stage = made["stages"][0]["id"].as_str().unwrap().to_owned();
        c.ok(
            "POST",
            &format!("{path}/units"),
            &token,
            json!({ "csv": UNITS }),
        )
        .await;
        c.ok(
            "PUT",
            &format!("{path}/status"),
            &token,
            json!({ "status": "berjalan" }),
        )
        .await;
        Survey {
            c,
            token,
            user,
            campaign,
            stage,
        }
    }

    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        self.c.ok(method, path, &self.token, body).await
    }

    pub async fn get(&self, path: &str) -> Value {
        self.ok("GET", path, Value::Null).await
    }

    /// Petugas yang diterima di kegiatan ini, sudah punya akun. Mengembalikan (id akun, token).
    pub async fn worker(&self, code: &str, name: &str, region: &str) -> (String, String) {
        let email = format!("{}@contoh.id", code.to_lowercase());
        let body = json!({ "code": code, "name": name, "email": email, "region_code": region, "active": true });
        let worker = self.ok("POST", "/v1/workers", body).await["id"].clone();
        let worker = worker.as_str().unwrap();
        let body = json!({ "role": "petugas", "campaign_id": null });
        let account = self
            .ok("POST", &format!("/v1/workers/{worker}/account"), body)
            .await;
        let path = format!("/v1/campaigns/{}/staff/{worker}", self.campaign);
        let body = json!({ "role": "petugas", "status": "diterima", "letter_no": format!("ST-{code}"),
                           "letter_until": "2099-12-31" });
        self.ok("PUT", &path, body).await;
        let temporary = account["temporary_password"].as_str().unwrap();
        let token = self.c.activate(&email, temporary).await;
        (account["user"]["id"].as_str().unwrap().to_owned(), token)
    }

    /// Mengisi lengkap lalu mengirim.
    pub async fn fill(&self, token: &str, doc: &str, name: &str, age: i64) {
        let path = format!("/v1/responses/{doc}");
        self.c
            .ok(
                "POST",
                &format!("{path}/events"),
                token,
                complete(name, age),
            )
            .await;
        self.c
            .ok("POST", &format!("{path}/submit"), token, Value::Null)
            .await;
    }

    /// Undangan per kode unit.
    pub async fn invite(&self) -> Vec<Value> {
        let path = format!("/v1/stages/{}/invitations", self.stage);
        self.ok(
            "POST",
            &path,
            json!({ "expires_at": "2099-01-01T00:00:00Z" }),
        )
        .await;
        self.ok("GET", &path, Value::Null)
            .await
            .as_array()
            .unwrap()
            .clone()
    }

    /// Token sesi responden dari satu undangan.
    pub async fn enter(&self, invitation: &Value) -> Value {
        let body = json!({ "token": invitation["token"] });
        self.c.ok("POST", "/cawi/v1/enter", "", body).await
    }
}

pub fn merge(into: &mut Value, other: &Value) {
    let into = into.as_object_mut().unwrap();
    into.extend(other.as_object().unwrap().clone());
}

/// Peristiwa jawaban untuk variabel di luar roster.
pub fn answer(variable: &str, value: Value) -> Value {
    json!({
        "id": uuid::Uuid::now_v7(),
        "waktu": "2026-12-27T08:00:00Z",
        "perubahan": { "jenis": "jawab", "roster": null, "baris": null, "variabel": variable,
                       "jawaban": { "isi": value } }
    })
}

/// Isian lengkap untuk kuesioner kerangka.
pub fn complete(name: &str, age: i64) -> Value {
    json!({ "peristiwa": [
        answer("v_nama", json!(name)), answer("v_umur", json!(age)), answer("v_bekerja", json!(1))
    ] })
}
