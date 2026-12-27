//! Kerja lapangan: petugas, penugasan, pemeriksaan, wawancara ulang, dasbor, dan ekspor.

mod common;

use std::collections::BTreeSet;

use axum::http::StatusCode;
use common::{Survey, complete, merge};
use serde_json::{Value, json};
use sqlx::PgPool;

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn penugasan_sampai_ekspor(db: PgPool) {
    let s = Survey::new(db.clone()).await;
    let (ani, ani_token) = s.worker("P01", "Ani", "3171").await;
    let (beni, beni_token) = s.worker("P02", "Beni", "3172").await;
    let stage = format!("/v1/stages/{}", s.stage);

    // Pembagian otomatis mengikuti kedekatan wilayah.
    let body = json!({ "mode": "otomatis", "deadline": "2099-06-01" });
    let done = s
        .ok("POST", &format!("{stage}/assignments"), body.clone())
        .await;
    assert_eq!(done["assigned"], 3);
    let status = s.get(&format!("{stage}/assignments")).await;
    assert_eq!(
        (&status["unassigned"], &status["total"]),
        (&json!(0), &json!(3))
    );
    let mine =
        s.c.ok("GET", "/v1/me/responses", &ani_token, Value::Null)
            .await;
    assert_eq!(mine["total"], 2);
    assert_eq!(mine["items"][0]["deadline"], "2099-06-01");
    let docs: Vec<String> = list(&mine["items"]).iter().map(id).collect();
    let (status, _) =
        s.c.call(
            "GET",
            &format!("/v1/responses/{}", docs[0]),
            &beni_token,
            Value::Null,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "petugas lain tidak bisa membuka"
    );

    // Paket kerja dan kiriman tertunda untuk perangkat.
    let package =
        s.c.ok("GET", "/v1/sync/pull", &ani_token, Value::Null)
            .await;
    assert_eq!(
        (list(&package["items"]).len(), list(&package["forms"]).len()),
        (2, 1)
    );
    let mut first = complete("Siti", 30);
    merge(&mut first, &json!({ "response_id": docs[0] }));
    let mut other = complete("X", 1);
    let foreign =
        s.c.ok("GET", "/v1/me/responses", &beni_token, Value::Null)
            .await;
    merge(
        &mut other,
        &json!({ "response_id": foreign["items"][0]["id"] }),
    );
    let sent =
        s.c.ok("POST", "/v1/sync/push", &ani_token, json!([first, other]))
            .await;
    assert_eq!(sent[0]["seq"], 3);
    assert!(
        sent[1]["error"].as_str().unwrap().contains("dialihkan"),
        "{sent}"
    );

    let submit = format!("/v1/responses/{}/submit", docs[0]);
    s.c.ok("POST", &submit, &ani_token, Value::Null).await;
    s.fill(&ani_token, &docs[1], "Budi", 41).await;

    // Dikembalikan dengan catatan per pertanyaan, diperbaiki, lalu disetujui.
    let review = format!("/v1/responses/{}/review", docs[0]);
    let (status, _) =
        s.c.call(
            "POST",
            &review,
            &ani_token,
            json!({ "decision": "disetujui" }),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let back = json!({ "decision": "dikembalikan", "notes": [
        { "variable_id": "v_umur", "row_key": null, "text": "Umur Siti di KTP 31" }] });
    s.ok("POST", &review, back).await;
    let detail =
        s.c.ok(
            "GET",
            &format!("/v1/responses/{}", docs[0]),
            &ani_token,
            Value::Null,
        )
        .await;
    assert_eq!(detail["notes"][0]["text"], "Umur Siti di KTP 31");
    assert_eq!(
        (&detail["can_edit"], &detail["can_review"]),
        (&json!(true), &json!(false))
    );
    s.fill(&ani_token, &docs[0], "Siti", 31).await;
    for doc in &docs {
        let review = format!("/v1/responses/{doc}/review");
        s.ok("POST", &review, json!({ "decision": "disetujui" }))
            .await;
    }
    let detail = s.get(&format!("/v1/responses/{}", docs[0])).await;
    assert_eq!(detail["notes"][0]["resolved"], true);

    // Wawancara ulang oleh Beni; jawabannya berbeda pada satu dari dua pertanyaan pembanding.
    let body = json!({ "per_worker": 1, "to": beni });
    let made = s.ok("POST", &format!("{stage}/reinterviews"), body).await;
    assert_eq!(made["count"], 1);
    let tasks =
        s.c.ok("GET", "/v1/me/responses", &beni_token, Value::Null)
            .await;
    let repeat = list(&tasks["items"])
        .iter()
        .find(|d| d["kind"] == "ulang")
        .unwrap();
    s.fill(&beni_token, &id(repeat), "Siti", 99).await;
    let results = s.get(&format!("{stage}/reinterviews")).await;
    assert_eq!(
        (&results[0]["compared"], &results[0]["matched"]),
        (&json!(2), &json!(1))
    );
    assert_eq!(results[0]["differences"], json!(["v_umur"]));
    let flagged = s.get(&format!("{stage}/responses?flagged=true")).await;
    assert_eq!(flagged["total"], 1);
    assert_eq!(flagged["items"][0]["flags"][0]["kind"], "ulang_berbeda");

    // Beni tidak bisa menemui unitnya: kasus ditutup, lalu ditugaskan ulang oleh manajer.
    let open = list(&tasks["items"])
        .iter()
        .find(|d| d["kind"] == "utama")
        .unwrap();
    let open = format!("/v1/responses/{}", id(open));
    let visit = json!({ "outcome": "janji_ulang", "close": true });
    let (status, _) =
        s.c.call("POST", &format!("{open}/visits"), &beni_token, visit)
            .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let visit = json!({ "outcome": "tidak_ditemukan", "close": true });
    s.c.ok("POST", &format!("{open}/visits"), &beni_token, visit)
        .await;

    let board = s.get(&format!("{stage}/dashboard")).await;
    let counts = &board["counts"];
    let seen =
        ["target", "total", "approved", "nonresponse", "sent"].map(|k| counts[k].as_i64().unwrap());
    assert_eq!(seen, [3, 3, 2, 1, 2]);
    assert_eq!(list(&board["regions"]).len(), 1);
    let inner = s.get(&format!("{stage}/dashboard?region=31")).await;
    let targets: Vec<_> = list(&inner["regions"])
        .iter()
        .map(|r| r["counts"]["target"].clone())
        .collect();
    assert_eq!(targets, [2, 1]);

    let body = json!({ "reason": "Kunjungan malam" });
    s.ok("POST", &format!("{open}/reopen"), body).await;
    // Tugas Beni dialihkan seluruhnya ke Ani.
    let body = json!({ "from": beni, "to": ani, "reason": "Beni sakit" });
    let moved = s
        .ok("POST", &format!("{stage}/assignments/transfer"), body)
        .await;
    assert_eq!(moved["assigned"], 1);

    // Ekspor: data rahasia butuh keperluan, dan data umum menyamarkan ID.
    let exports = format!("/v1/campaigns/{}/exports", s.campaign);
    let ask = |format: &str, level: &str, purpose: &str| json!({ "stage_id": s.stage, "format": format, "level": level, "purpose": purpose });
    let (status, _) =
        s.c.call("POST", &exports, &s.token, ask("csv", "rahasia", ""))
            .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    s.ok("POST", &exports, ask("csv", "rahasia", "Uji")).await;
    s.ok("POST", &exports, ask("csv", "umum", "")).await;
    let cx = agora_iam::Cx {
        db: db.clone(),
        vault: agora_iam::Vault::new(&"0".repeat(64)).unwrap(),
    };
    while agora_export::work(&cx).await.unwrap() {}
    let jobs = s.get(&exports).await;
    for job in list(&jobs) {
        assert_eq!(
            (&job["status"], &job["documents"]),
            (&json!("selesai"), &json!(2)),
            "{job}"
        );
        let campaign = s.campaign.parse().unwrap();
        let (_, bytes) = agora_export::download(&cx, campaign, id(job).parse().unwrap())
            .await
            .unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let text = std::io::read_to_string(zip.by_name("dokumen.csv").unwrap()).unwrap();
        let secret = job["level"] == "rahasia";
        assert_eq!(text.contains("Siti"), secret, "{text}");
        assert_eq!(text.contains(&docs[0]), secret);
        assert_eq!(text.contains("3171010001"), secret);
        assert!(text.contains("3171"), "{text}");
        assert!(zip.by_name("kamus_data.csv").is_ok());
        s.ok("GET", &format!("{exports}/{}/file", id(job)), Value::Null)
            .await;
    }
    assert_eq!(
        s.ok("POST", &format!("{stage}/finalize"), Value::Null)
            .await["count"],
        2
    );

    let trail = s.get("/v1/audit").await;
    let actions: BTreeSet<&str> = list(&trail)
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    for expected in [
        "unduh ekspor",
        "buka isian",
        "POST /v1/responses/{id}/review",
    ] {
        assert!(actions.contains(expected), "{actions:?}");
    }
    agora_quality::update_patterns(&cx, s.stage.parse().unwrap())
        .await
        .unwrap();
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn listing_kerangka_dan_sampel(db: PgPool) {
    let s = Survey::new(db).await;
    let (ani, token) = s.worker("P01", "Ani", "3171").await;
    let campaign = format!("/v1/campaigns/{}", s.campaign);
    let body = json!({ "kind": "listing", "name": "Listing", "form_id": null, "form_version": null,
                       "completion_pct": 100, "starts_on": "2026-01-01", "ends_on": "2099-12-31" });
    let made = s.ok("POST", &format!("{campaign}/stages"), body).await;
    let listing = list(&made["stages"])
        .iter()
        .find(|x| x["kind"] == "listing")
        .unwrap();
    let stage = format!("/v1/stages/{}", id(listing));
    assert_eq!(list(&s.get(&format!("{stage}/blocks")).await).len(), 2);
    let body = json!({ "regions": ["3171010001"], "to": ani, "deadline": null });
    s.ok("POST", &format!("{stage}/blocks"), body).await;
    let mine = s.c.ok("GET", "/v1/me/blocks", &token, Value::Null).await;
    assert_eq!(
        (list(&mine).len(), &mine[0]["status"]),
        (1, &json!("belum"))
    );

    let unit = |name: &str, region: &str| {
        json!({ "id": uuid::Uuid::now_v7(), "region_code": region, "kind": "rumah_tangga",
                "parent_id": null, "size": 4, "identity": { "name": name, "address": "Jl. Kenanga 5" } })
    };
    let units = format!("{stage}/units");
    let (status, _) =
        s.c.call("POST", &units, &token, unit("Joko", "3172010001"))
            .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "blok orang lain");
    let joko = unit("Joko Susilo", "3171010001");
    let saved = s.c.ok("POST", &units, &token, joko.clone()).await;
    s.c.ok("POST", &units, &token, joko).await;
    s.c.ok("POST", &units, &token, unit("Joko Susillo", "3171010001"))
        .await;
    for n in 0..6 {
        let name = ["Wahyu", "Dewi", "Hasan", "Lestari", "Putra", "Ratna"][n];
        s.c.ok("POST", &units, &token, unit(name, "3171010001"))
            .await;
    }
    let block = format!("{stage}/blocks/3171010001");
    let detail = s.c.ok("GET", &block, &token, Value::Null).await;
    assert_eq!(
        list(&detail["units"]).len(),
        10,
        "dua unggahan dan delapan listing"
    );
    let twin = &list(&detail["duplicates"])[0];
    let body =
        json!({ "unit_a": twin["unit_a"], "unit_b": twin["unit_b"], "remove": twin["unit_b"] });
    s.c.ok("POST", &format!("{stage}/duplicates"), &token, body)
        .await;
    let edit = json!({ "revision": 1, "size": 5, "active": true,
                       "identity": { "name": "Joko Susilo", "address": "Jl. Kenanga 5A" } });
    let path = format!("{units}/{}", id(&saved["unit"]));
    s.c.ok("PUT", &path, &token, edit.clone()).await;
    let (status, _) = s.c.call("PUT", &path, &token, edit).await;
    assert_eq!(status, StatusCode::CONFLICT, "revisi lama ditolak");

    let set = |status: &str| json!({ "status": status, "note": "" });
    s.c.ok("PUT", &format!("{block}/status"), &token, set("diajukan"))
        .await;
    let (status, _) =
        s.c.call("POST", &units, &token, unit("Baru", "3171010001"))
            .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "listing yang diajukan terkunci"
    );
    let (status, _) =
        s.c.call("PUT", &format!("{block}/status"), &token, set("disahkan"))
            .await;
    assert_eq!(status, StatusCode::CONFLICT);
    s.ok("PUT", &format!("{block}/status"), set("disahkan"))
        .await;

    // Penarikan dengan benih yang sama menghasilkan sampel yang sama.
    let frame = s
        .ok("POST", &format!("{campaign}/frames"), Value::Null)
        .await;
    let draw = json!({ "name": "Utama", "target": "unit", "method": "sistematik", "frame_id": id(&frame),
                       "parent_id": null, "n": 3, "reserve": 2, "seed": "2027" });
    let samples = format!("{campaign}/samples");
    let first = s.ok("POST", &samples, draw.clone()).await;
    let second = s.ok("POST", &samples, draw).await;
    let picked = s.get(&format!("{samples}/{}/units", id(&first))).await;
    assert_eq!(
        picked,
        s.get(&format!("{samples}/{}/units", id(&second))).await
    );
    let of = |rows: &Value, status: &str| -> BTreeSet<String> {
        let rows = list(rows).iter().filter(|u| u["status"] == status);
        rows.map(|u| u["code"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        (of(&picked, "terpilih").len(), of(&picked, "cadangan").len()),
        (3, 2)
    );
    let survey = format!("/v1/stages/{}", s.stage);
    s.ok(
        "PUT",
        &format!("{survey}/sample"),
        json!({ "draw_id": id(&first) }),
    )
    .await;
    assert_eq!(s.get(&format!("{survey}/assignments")).await["total"], 3);
    s.ok(
        "POST",
        &format!("{survey}/assignments"),
        json!({ "mode": "otomatis" }),
    )
    .await;

    // Unit yang tidak ditemukan diganti cadangan setelah disetujui.
    let docs = s.c.ok("GET", "/v1/me/responses", &token, Value::Null).await;
    let gone = &docs["items"][0];
    let path = format!("/v1/responses/{}/replacement", id(gone));
    s.c.ok("POST", &path, &token, json!({ "reason": "Rumah kosong" }))
        .await;
    let asked = s.get(&format!("{campaign}/replacements")).await;
    let path = format!("{campaign}/replacements/{}", id(&asked[0]));
    s.ok("POST", &path, json!({ "approve": true })).await;
    let after = s.get(&format!("{samples}/{}/units", id(&first))).await;
    assert_eq!(
        (of(&after, "terpilih").len(), of(&after, "cadangan").len()),
        (3, 1)
    );
    assert!(!of(&after, "terpilih").contains(gone["unit_code"].as_str().unwrap()));
}

#[sqlx::test(migrator = "agora_api::MIGRATOR")]
async fn tim_surat_tugas_dan_pengawas(db: PgPool) {
    let s = Survey::new(db).await;
    s.worker("P01", "Ani", "3171").await;
    s.worker("P02", "Beni", "3172").await;
    let campaign = format!("/v1/campaigns/{}", s.campaign);
    let csv = json!({ "csv": "kode;nama;email;wilayah\nW1;Wati;wati@contoh.id;3171\n" });
    assert_eq!(s.ok("POST", "/v1/workers/import", csv).await["added"], 1);
    let workers = s.get("/v1/workers?q=wati").await;
    let wati = id(&workers[0]);
    let account = format!("/v1/workers/{wati}/account");
    let body = json!({ "role": "pengawas", "campaign_id": null });
    let (status, _) = s.c.call("POST", &account, &s.token, body).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "pengawas harus terikat kegiatan"
    );
    let body = json!({ "role": "pengawas", "campaign_id": s.campaign, "region_code": "3171" });
    let made = s.ok("POST", &account, body).await;
    let token =
        s.c.activate(
            "wati@contoh.id",
            made["temporary_password"].as_str().unwrap(),
        )
        .await;
    let body = json!({ "role": "pengawas", "status": "diterima", "letter_no": "ST-W1", "letter_until": "2099-01-01" });
    s.ok("PUT", &format!("{campaign}/staff/{wati}"), body).await;
    let csv = json!({ "csv": "kode,pelatihan,nilai,lulus\nW1,Dasar,\"87,5\",ya\n" });
    s.ok("POST", &format!("{campaign}/training"), csv).await;
    let staff = s.get(&format!("{campaign}/staff")).await;
    let own = list(&staff).iter().find(|x| x["code"] == "W1").unwrap();
    assert_eq!(own["trainings"][0]["score"], 87.5);

    let ani = list(&staff).iter().find(|x| x["code"] == "P01").unwrap()["worker_id"].clone();
    let team =
        json!({ "name": "Tim 1", "supervisor_id": wati, "max_members": 8, "members": [ani] });
    s.ok("POST", &format!("{campaign}/teams"), team).await;
    assert_eq!(s.get(&format!("{campaign}/teams")).await[0]["members"], 1);

    // Pengawas hanya melihat dan membagi di wilayahnya, serta tidak mengunduh ekspor.
    let path = format!("/v1/stages/{}/assignments", s.stage);
    let seen = s.c.ok("GET", &path, &token, Value::Null).await;
    assert_eq!(seen["total"], 2);
    let (status, _) =
        s.c.call("GET", &format!("{campaign}/exports"), &token, Value::Null)
            .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Responden memeriksa surat tugas; surat palsu tidak dikenali.
    let path = format!("{campaign}/staff/{wati}/letter?base_url=https://contoh.id/");
    let letter = s.get(&path).await;
    assert!(letter["qr_svg"].as_str().unwrap().contains("<svg"));
    let check = format!("/cawi/v1/staff/{}", letter["token"].as_str().unwrap());
    let found = s.c.ok("GET", &check, "", Value::Null).await;
    assert_eq!(
        (&found["worker_name"], &found["campaign"]),
        (&json!("Wati"), &json!("Survei uji"))
    );
    let (status, _) =
        s.c.call("GET", "/cawi/v1/staff/PALSU", "", Value::Null)
            .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
