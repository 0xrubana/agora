use agora_form::{
    BarisIsian, CONTOH, Form, Isian, Jawaban, Kuesioner, Mode, Posisi, Tampilan, Tingkat, periksa,
    tampilkan, tulis,
};
use serde_json::{Value, json};

fn form(source: &str) -> Form {
    let result = periksa(source, None);
    result
        .form
        .unwrap_or_else(|| panic!("{:#?}", result.masalah))
}

fn errors(source: &str) -> Vec<String> {
    let found = periksa(source, None).masalah.into_iter();
    found
        .filter(|m| m.tingkat == Tingkat::Galat)
        .map(|m| format!("{}: {}", m.baris, m.pesan))
        .collect()
}

/// Kuesioner kecil: variabel, pertanyaan, lalu sisanya (rule dan uji).
fn small(vars: &str, questions: &str, rest: &str) -> String {
    format!(
        "kuesioner x versi 1 {{ variabel {{ kode yt {{ 1 \"Ya\" 2 \"Tidak\" }} {vars} }}
         blok b \"B\" {{ {questions} }} {rest} }}"
    )
}

fn view(form: &Form, answers: &Value, position: Value) -> Tampilan {
    let answers: Isian = serde_json::from_value(answers.clone()).unwrap();
    let position: Posisi = serde_json::from_value(position).unwrap();
    tampilkan(form, &answers, &position)
}

fn ids(view: &Tampilan) -> Vec<&str> {
    let active = view.aktif.as_ref().unwrap();
    active.pertanyaan.iter().map(|q| q.id.as_str()).collect()
}

#[test]
fn contoh_bersih_dan_semua_skenario_lulus() {
    let result = periksa(CONTOH, None);
    assert!(result.masalah.is_empty(), "{:#?}", result.masalah);
    assert_eq!(result.uji.len(), 14);
    for test in &result.uji {
        assert!(test.lulus, "{}: {:?}", test.nama, test.masalah);
    }
    let model = &result.form.unwrap().model;
    let questions: usize = model.blok.iter().map(|b| b.pertanyaan.len()).sum();
    let size = (
        model.variabel.len(),
        questions,
        model.blok.len(),
        model.rule.len(),
    );
    assert_eq!(size, (18, 16, 4, 8));
}

#[test]
fn kerangka_siap_terbit() {
    let source = agora_form::kerangka("survei_a", "Survei \"A\"");
    let result = periksa(&source, None);
    assert!(result.siap_terbit(), "{:#?}", result.masalah);
    assert_eq!(result.kepala.unwrap().judul, "Survei \"A\"");

    let result = periksa(&agora_form::contoh("survei_b", "Survei B"), None);
    assert!(result.siap_terbit());
    let head = result.kepala.unwrap();
    assert_eq!(
        (head.kode.as_str(), head.judul.as_str()),
        ("survei_b", "Survei B")
    );
}

#[test]
fn teks_dan_json_setara() {
    let extra = small(
        "a desimal \"A\" umum id v_lama b pilihan ganda yt \"B\" terbatas t tanggal \"T\" umum
         p foto \"P\" umum s tanda tangan \"S\" umum
         h desimal \"H\" umum = -(a + 1) * 2 / (a - (3 - a))",
        "a \"A\" b \"B\" jika bukan (a > 1 dan a < 5 atau terisi(a))
         t \"T\" jika b memuat 1 p \"P\" s \"\\\"S\\\" \\\\\"",
        "rule { R1 info t - tanggal(\"2026-01-01\") > 3 pada t saat kirim \"x\" }
         uji \"u\" { isi { a -1.5, b [1, 2], t \"2026-02-28\" } harap h = belum_diketahui }",
    );
    for source in [CONTOH, &extra] {
        let model = form(source).model;
        let json = serde_json::to_string(&model).unwrap();
        let from_json: Kuesioner = serde_json::from_str(&json).unwrap();
        assert_eq!(from_json, model);
        let text = tulis(&from_json);
        assert_eq!(form(&text).model, model, "{text}");
    }
}

#[test]
fn json_mengikuti_dokumen() {
    let model = serde_json::to_value(form(CONTOH).model).unwrap();
    let age = model["variabel"].as_array().unwrap().iter();
    let age = age.clone().find(|v| v["kode"] == "umur").unwrap();
    assert_eq!(
        *age,
        json!({
            "id": "v_umur", "kode": "umur", "label": { "id": "Umur" }, "roster": "art",
            "tipe": "bulat", "satuan": "tahun", "status_khusus": ["tidak_tahu"],
            "kerahasiaan": "umum",
            "konsep": { "id": "Umur dalam tahun penuh pada ulang tahun terakhir." }
        })
    );
    assert_eq!(model["rule"][1]["bila"], "umur > 98 dan umur <= 120");
    assert_eq!(model["blok"][1]["cara"], "daftar_baris");
}

#[test]
fn kesalahan_dilaporkan_di_tempatnya() {
    let q = "a \"A\"";
    for (source, message) in [
        (
            "kuesioner x versi 1 {\n  blok b \"B\n}".to_owned(),
            "2: Teks ini belum ditutup",
        ),
        (
            "kuesioner umum versi 1 {}".to_owned(),
            "1: \"umum\" adalah kata kunci",
        ),
        (
            small("a teks \"A\"", q, ""),
            "Tingkat kerahasiaan \"a\" belum diisi",
        ),
        (
            small("a teks \"A\" umum", "a \"A\" jika a > 3", ""),
            "antara teks dan bilangan",
        ),
        (
            small("a teks \"A\" umum", "a \"A\" jika aa = \"x\"", ""),
            "Maksudnya \"a\"?",
        ),
        (
            small(
                "a pilihan yt \"A\" umum c teks \"C\" umum",
                "a \"A\" c \"C\" jika a = 3",
                "",
            ),
            "Bukan kode yang ada di daftar \"yt\"",
        ),
        (
            small("a bulat \"A\" umum", "a \"A\" jika a", ""),
            "perlu kondisi ya atau tidak",
        ),
        (
            small("a teks \"A\" umum boleh entah", q, ""),
            "Status \"entah\" belum ada",
        ),
        (
            small("a teks \"A\" umum", "a \"A\" a \"A\"", ""),
            "sudah ditanyakan di tempat lain",
        ),
        (
            small("a teks \"A\" umum a teks \"A\" umum", q, ""),
            "Kode variabel \"a\" sudah dipakai",
        ),
        (
            small("a bulat \"A\" umum b bulat \"B\" umum = a / 2", q, ""),
            "Pakai tipe desimal",
        ),
        (
            small("a teks \"A\" umum", "a \"A {zz}\"", ""),
            "Variabel \"zz\" belum ada",
        ),
        (
            small(
                "a teks \"A\" umum",
                q,
                "rule { R1 galat ganda(a) pada a saat kirim \"x\" }",
            ),
            "harus \"di server\"",
        ),
        (
            small("a bulat \"A\" umum", q, "uji \"u\" { isi { a \"x\" } }"),
            "tidak cocok untuk \"a\"",
        ),
        (
            small(
                "a bulat \"A\" umum roster r \"R\" label n { n teks \"N\" umum }",
                q,
                "",
            ),
            "perlu satu blok \"daftar r\"",
        ),
        (
            small("a bulat \"A\" umum = b b bulat \"B\" umum = a", "", ""),
            "melingkar: a → b → a",
        ),
        (
            small("a bulat \"A\" umum", "a \"A\" jika 1 < a < 3", ""),
            "tidak bisa dirangkai",
        ),
    ] {
        let found = errors(&source);
        assert!(
            found.iter().any(|e| e.contains(message)),
            "{message}: {found:?}"
        );
    }
    assert!(
        errors(&CONTOH.replace("jika umur >= 10", "jika jumlah_anggota + umur >= 10")).is_empty()
    );
    assert!(errors(&CONTOH.replace("= jumlah(art)", "= umur"))[0].contains("jumlah(art di mana"));
}

#[test]
fn letak_masalah_memakai_utf16() {
    let source = "# é😀\nkuesioner x versi 1 { ? }";
    let problem = &periksa(source, None).masalah[0];
    let units: Vec<u16> = source.encode_utf16().collect();
    assert_eq!(units[problem.dari..problem.sampai], [u16::from(b'?')]);
    assert_eq!(problem.baris, 2);
}

#[test]
fn rumus_ekstrem_ditolak_tanpa_macet() {
    for formula in [
        "(".repeat(200_000),
        "-".repeat(200_000),
        "bukan ".repeat(200_000),
        "a + ".repeat(200_000) + "a",
        "jumlah(r di mana ".repeat(50_000),
    ] {
        let source = small("a bulat \"A\" umum", &format!("a \"A\" jika {formula}"), "");
        let found = &errors(&source)[0];
        let expected = ["terlalu panjang", "terlalu bertumpuk", "di dalam jumlah"];
        assert!(expected.iter().any(|e| found.contains(e)), "{found}");
    }
    // Rantai syarat yang panjang sah dan tidak boleh menghabiskan tumpukan.
    let vars: String = (0..5000)
        .map(|i| format!("q{i} bulat \"Q\" umum "))
        .collect();
    let questions: String = (1..5000)
        .map(|i| format!("q{i} \"Q\" jika q{} = 1 ", i - 1))
        .collect();
    form(&small(&vars, &format!("q0 \"Q\" {questions}"), ""));
}

#[test]
fn syarat_tampil_mengikuti_arti_kosong() {
    let form = form(CONTOH);
    let work = |age: Value| {
        let answers =
            json!({ "baris": { "r_art": [{ "kunci": "k", "nilai": { "v_umur": age } }] } });
        let view = view(&form, &answers, json!({ "blok": 1 }));
        let questions = view.aktif.unwrap().pertanyaan;
        questions
            .into_iter()
            .find(|q| q.id == "v_bekerja")
            .map(|q| q.wajib)
    };
    assert_eq!(work(json!({ "isi": 15 })), Some(true));
    assert_eq!(work(json!({ "isi": 14 })), None);
    assert_eq!(work(json!({ "isi": null })), None);
    // Umur tidak diketahui: tetap ditanyakan, tetapi tidak wajib.
    assert_eq!(work(json!({ "status": "tidak_tahu" })), Some(false));
}

#[test]
fn jawaban_tersembunyi_tidak_dihitung() {
    let form = form(CONTOH);
    let person = |key: &str, age: i64| {
        let values = json!({ "v_umur": { "isi": age }, "v_bekerja": { "isi": 1 } });
        json!({ "kunci": key, "nilai": values })
    };
    let count = |second: i64| {
        let answers = json!({ "baris": { "r_art": [person("a", 40), person("b", second)] } });
        let view = view(&form, &answers, json!({}));
        let found = view
            .hitungan
            .into_iter()
            .find(|h| h.id == "v_jumlah_bekerja");
        found.unwrap().nilai
    };
    assert_eq!(count(30).as_deref(), Some("2"));
    // Umur dikoreksi menjadi 7: jawaban lama tidak ikut dihitung.
    assert_eq!(count(7).as_deref(), Some("1"));
}

#[test]
fn rujukan_putus_diminta_dipilih_ulang() {
    let form = form(CONTOH);
    let answers = |sex: i64| {
        json!({ "baris": { "r_art": [
            { "kunci": "siti", "nilai": { "v_nama": { "isi": "Siti" }, "v_jk": { "isi": sex }, "v_umur": { "isi": 30 } } },
            { "kunci": "andi", "nilai": { "v_nama": { "isi": "Andi" }, "v_umur": { "isi": 18 }, "v_ibu_kandung": { "isi": "siti" } } },
        ] } })
    };
    let position = json!({ "blok": 2, "baris": "andi" });
    let good = view(&form, &answers(2), position.clone());
    assert_eq!(good.pesan.len(), 1);
    assert_eq!(
        good.pesan[0].teks,
        "Selisih umur Andi dan ibu kandungnya, Siti, minimal 15 tahun"
    );
    assert_eq!(good.pesan[0].kunci, "R06:andi");
    let mother = &good.aktif.unwrap().pertanyaan[1];
    assert_eq!(mother.teks, "Siapa ibu kandung Andi?");
    // Diri sendiri dan yang bukan perempuan tidak ditawarkan.
    let options: Vec<&str> = mother
        .opsi
        .iter()
        .flatten()
        .map(|o| o.label.as_str())
        .collect();
    assert_eq!(options, ["Siti"]);

    let broken = view(&form, &answers(1), position);
    assert_eq!(broken.pesan.len(), 1);
    assert!(broken.pesan[0].teks.contains("Pilih ulang"));
    assert!(!broken.bisa_kirim);
}

#[test]
fn isian_rusak_ditolak() {
    let source = small(
        "n bulat \"N\" umum c pilihan yt \"C\" umum m pilihan ganda yt \"M\" umum
         d tanggal \"D\" umum t teks \"T\" umum",
        "n \"N\" c \"C\" m \"M\" d \"D\" t \"T\"",
        "",
    );
    let form = form(&source);
    for (id, value) in [
        ("v_n", json!({ "isi": "12" })),
        ("v_n", json!({ "isi": 1.5 })),
        ("v_n", json!({ "status": "tidak_tahu" })),
        ("v_c", json!({ "isi": 3 })),
        ("v_m", json!({ "isi": [1, 9] })),
        ("v_d", json!({ "isi": "2026-02-29" })),
        ("v_t", json!({ "isi": 5 })),
    ] {
        let view = view(&form, &json!({ "nilai": { id: value } }), json!({}));
        assert_eq!(view.pesan.len(), 1, "{id} {value}");
        assert!(!view.bisa_kirim);
    }
}

#[test]
fn siap_kirim_perlu_lengkap_dan_beralasan() {
    let source = agora_form::kerangka("x", "X").replace(
        "R01 galat umur < 0 atau umur > 120\n        pada umur  saat mengisi",
        "R01 peringatan umur > 98\n        pada umur  saat mengisi  minta alasan",
    );
    let form = form(&source);
    let mut answers = Isian::default();
    let empty = tampilkan(&form, &answers, &Posisi::default());
    assert_eq!(
        (empty.kurang, empty.terjawab, empty.bisa_kirim),
        (2, 0, false)
    );
    assert_eq!(ids(&empty), ["v_nama", "v_umur"]);
    for (id, value) in [
        ("v_nama", json!("Siti")),
        ("v_umur", json!(99)),
        ("v_bekerja", json!(2)),
    ] {
        answers.nilai.insert(id.into(), Jawaban::Isi(value));
    }
    let full = tampilkan(&form, &answers, &Posisi::default());
    assert_eq!((full.kurang, full.bisa_kirim), (0, false));
    answers
        .alasan
        .insert(full.pesan[0].kunci.clone(), "Sudah dicek KTP".into());
    assert!(tampilkan(&form, &answers, &Posisi::default()).bisa_kirim);
}

#[test]
fn teks_mandiri_dipakai_responden() {
    let form = form(CONTOH);
    let answers = json!({ "baris": { "r_art": [{ "kunci": "k" }] } });
    let text = |mode: Mode| {
        let view = view(&form, &answers, json!({ "blok": 1, "mode": mode }));
        view.aktif.unwrap().pertanyaan[4].teks.clone()
    };
    assert_eq!(text(Mode::Wawancara), "Berapa umur Anggota keluarga ke-1?");
    assert_eq!(
        text(Mode::Mandiri),
        "Umur Anggota keluarga ke-1 pada ulang tahun terakhir"
    );
}

#[test]
fn perubahan_versi_diperiksa() {
    let changes = |new: &str| -> Vec<(Tingkat, String)> {
        let found = periksa(new, Some(CONTOH)).masalah.into_iter();
        found.map(|m| (m.tingkat, m.pesan)).collect()
    };
    assert!(changes(CONTOH).is_empty());
    let renamed = CONTOH
        .replace("air_minum     pilihan", "sumber_minum pilihan")
        .replace("air_minum     \"", "sumber_minum \"");
    let found = changes(&renamed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Tingkat::Peringatan);
    assert!(found[0].1.contains("tambahkan \"id v_air_minum\""));
    let kept = renamed.replace(
        "sumber_minum pilihan sumber_air",
        "sumber_minum pilihan sumber_air id v_air_minum",
    );
    assert!(changes(&kept).is_empty());

    let retyped = changes(&CONTOH.replace("status_lain   teks ", "status_lain   tanggal "));
    assert!(
        retyped
            .iter()
            .any(|(t, m)| *t == Tingkat::Galat && m.contains("berubah dari teks"))
    );
    let relabeled = changes(&CONTOH.replace("5 \"Lainnya\" }\n\n", "5 \"Hujan\" }\n\n"));
    assert!(
        relabeled.iter().any(|(_, m)| m.contains("Label kode 5")),
        "{relabeled:?}"
    );
}

#[test]
fn versi_diganti_tanpa_mengubah_yang_lain() {
    let next = agora_form::ganti_versi(CONTOH, 12).unwrap();
    assert_eq!(next, CONTOH.replacen("versi 1 {", "versi 12 {", 1));
}

/// Target dokumen: 1.000 pertanyaan dan roster 50 baris tetap lancar.
#[test]
fn kuesioner_terbesar() {
    let vars: String = (0..1000)
        .map(|i| format!("q{i} bulat \"Q{i}\" umum boleh tidak_tahu\n"))
        .collect();
    let questions: String = (0..1000)
        .map(|i| match i % 3 {
            0 => format!("q{i} \"Isi {i} untuk {{q0}}?\" wajib\n"),
            _ => format!("q{i} \"Isi {i}?\" wajib jika q{} >= 5\n", i - 1),
        })
        .collect();
    let rules: String = (0..500)
        .map(|i| format!("R{i} galat q{i} > 100 atau q{i} < 0 pada q{i} saat mengisi \"Salah\"\n"))
        .collect();
    let source = format!(
        "kuesioner besar versi 1 {{ variabel {{ roster r \"R\" label q0 {{ {vars} }} }}
         blok b \"B\" daftar r {{ {questions} }} rule untuk r {{ {rules} }} }}"
    );
    let start = std::time::Instant::now();
    let form = form(&source);
    println!("periksa: {:?}", start.elapsed());
    let rows = (0..50).map(|row| BarisIsian {
        kunci: row.to_string(),
        nilai: (0..1000)
            .map(|i| (format!("v_q{i}"), Jawaban::Isi(json!(i % 10))))
            .collect(),
    });
    let answers = Isian {
        baris: [("r_r".to_owned(), rows.collect())].into(),
        ..Default::default()
    };
    let start = std::time::Instant::now();
    let view = tampilkan(&form, &answers, &Posisi::default());
    let json = serde_json::to_string(&view).unwrap();
    println!("tampilkan: {:?}, {} KB", start.elapsed(), json.len() / 1024);
    assert_eq!(view.aktif.unwrap().baris.len(), 50);
}
