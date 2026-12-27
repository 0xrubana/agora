use agora_form::{
    Answer, AnswerRow, Answers, EXAMPLE, Form, Level, Mode, Position, Questionnaire, View, check,
    print, view as show,
};
use serde_json::{Value, json};

fn form(source: &str) -> Form {
    let result = check(source, None);
    result
        .form
        .unwrap_or_else(|| panic!("{:#?}", result.problems))
}

fn errors(source: &str) -> Vec<String> {
    let found = check(source, None).problems.into_iter();
    found
        .filter(|m| m.level == Level::Error)
        .map(|m| format!("{}: {}", m.line, m.message))
        .collect()
}

/// A small questionnaire: variables, questions, then the rest (rules and tests).
fn small(vars: &str, questions: &str, rest: &str) -> String {
    format!(
        "kuesioner x versi 1 {{ variabel {{ kode yt {{ 1 \"Ya\" 2 \"Tidak\" }} {vars} }}
         blok b \"B\" {{ {questions} }} {rest} }}"
    )
}

fn view(form: &Form, answers: &Value, position: Value) -> View {
    let answers: Answers = serde_json::from_value(answers.clone()).unwrap();
    let position: Position = serde_json::from_value(position).unwrap();
    show(form, &answers, &position)
}

fn ids(view: &View) -> Vec<&str> {
    let active = view.active.as_ref().unwrap();
    active.questions.iter().map(|q| q.id.as_str()).collect()
}

#[test]
fn example_is_clean_and_every_scenario_passes() {
    let result = check(EXAMPLE, None);
    assert!(result.problems.is_empty(), "{:#?}", result.problems);
    assert_eq!(result.scenarios.len(), 14);
    for test in &result.scenarios {
        assert!(test.passed, "{}: {:?}", test.name, test.problems);
    }
    let model = &result.form.unwrap().model;
    let questions: usize = model.blocks.iter().map(|b| b.questions.len()).sum();
    let size = (
        model.variables.len(),
        questions,
        model.blocks.len(),
        model.rules.len(),
    );
    assert_eq!(size, (18, 16, 4, 8));
}

#[test]
fn starter_is_publishable() {
    let source = agora_form::starter("survei_a", "Survei \"A\"");
    let result = check(&source, None);
    assert!(result.publishable(), "{:#?}", result.problems);
    assert_eq!(result.header.unwrap().title, "Survei \"A\"");

    let result = check(&agora_form::example("survei_b", "Survei B"), None);
    assert!(result.publishable());
    let head = result.header.unwrap();
    assert_eq!(
        (head.code.as_str(), head.title.as_str()),
        ("survei_b", "Survei B")
    );
}

#[test]
fn text_and_json_are_equivalent() {
    let extra = small(
        "a desimal \"A\" umum id v_lama b pilihan ganda yt \"B\" terbatas t tanggal \"T\" umum
         p foto \"P\" umum s tanda tangan \"S\" umum
         h desimal \"H\" umum = -(a + 1) * 2 / (a - (3 - a))",
        "a \"A\" b \"B\" jika bukan (a > 1 dan a < 5 atau terisi(a))
         t \"T\" jika b memuat 1 p \"P\" s \"\\\"S\\\" \\\\\"",
        "rule { R1 info t - tanggal(\"2026-01-01\") > 3 pada t saat kirim \"x\" }
         uji \"u\" { isi { a -1.5, b [1, 2], t \"2026-02-28\" } harap h = belum_diketahui }",
    );
    for source in [EXAMPLE, &extra] {
        let model = form(source).model;
        let json = serde_json::to_string(&model).unwrap();
        let from_json: Questionnaire = serde_json::from_str(&json).unwrap();
        assert_eq!(from_json, model);
        let text = print(&from_json);
        assert_eq!(form(&text).model, model, "{text}");
    }
}

#[test]
fn json_field_names() {
    let model = serde_json::to_value(form(EXAMPLE).model).unwrap();
    let age = model["variables"].as_array().unwrap().iter();
    let age = age.clone().find(|v| v["code"] == "umur").unwrap();
    assert_eq!(
        *age,
        json!({
            "id": "v_umur", "code": "umur", "label": { "id": "Umur" }, "roster": "art",
            "data_type": "bulat", "unit": "tahun", "special_statuses": ["tidak_tahu"],
            "confidentiality": "umum",
            "concept": { "id": "Umur dalam tahun penuh pada ulang tahun terakhir." }
        })
    );
    assert_eq!(model["rules"][1]["condition"], "umur > 98 dan umur <= 120");
    assert_eq!(model["blocks"][1]["block_mode"], "daftar_baris");
}

#[test]
fn errors_are_reported_in_place() {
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
        errors(&EXAMPLE.replace("jika umur >= 10", "jika jumlah_anggota + umur >= 10")).is_empty()
    );
    assert!(errors(&EXAMPLE.replace("= jumlah(art)", "= umur"))[0].contains("jumlah(art di mana"));
}

#[test]
fn problem_positions_use_utf16() {
    let source = "# é😀\nkuesioner x versi 1 { ? }";
    let problem = &check(source, None).problems[0];
    let units: Vec<u16> = source.encode_utf16().collect();
    assert_eq!(units[problem.from..problem.to], [u16::from(b'?')]);
    assert_eq!(problem.line, 2);
}

#[test]
fn extreme_formulas_are_rejected_quickly() {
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
    // A long chain of conditions is valid and must not exhaust the stack.
    let vars: String = (0..5000)
        .map(|i| format!("q{i} bulat \"Q\" umum "))
        .collect();
    let questions: String = (1..5000)
        .map(|i| format!("q{i} \"Q\" jika q{} = 1 ", i - 1))
        .collect();
    form(&small(&vars, &format!("q0 \"Q\" {questions}"), ""));
}

#[test]
fn visibility_follows_the_meaning_of_empty() {
    let form = form(EXAMPLE);
    let work = |age: Value| {
        let answers = json!({ "rows": { "r_art": [{ "key": "k", "values": { "v_umur": age } }] } });
        let view = view(&form, &answers, json!({ "block": 1 }));
        let questions = view.active.unwrap().questions;
        questions
            .into_iter()
            .find(|q| q.id == "v_bekerja")
            .map(|q| q.required)
    };
    assert_eq!(work(json!({ "value": 15 })), Some(true));
    assert_eq!(work(json!({ "value": 14 })), None);
    assert_eq!(work(json!({ "value": null })), None);
    // Age unknown: still asked, but not required.
    assert_eq!(work(json!({ "status": "tidak_tahu" })), Some(false));
}

#[test]
fn hidden_answers_are_not_counted() {
    let form = form(EXAMPLE);
    let person = |key: &str, age: i64| {
        let values = json!({ "v_umur": { "value": age }, "v_bekerja": { "value": 1 } });
        json!({ "key": key, "values": values })
    };
    let count = |second: i64| {
        let answers = json!({ "rows": { "r_art": [person("a", 40), person("b", second)] } });
        let view = view(&form, &answers, json!({}));
        let found = view
            .computed
            .into_iter()
            .find(|h| h.id == "v_jumlah_bekerja");
        found.unwrap().value
    };
    assert_eq!(count(30).as_deref(), Some("2"));
    // Age corrected to 7: the old answer no longer counts.
    assert_eq!(count(7).as_deref(), Some("1"));
}

#[test]
fn broken_references_must_be_chosen_again() {
    let form = form(EXAMPLE);
    let answers = |sex: i64| {
        json!({ "rows": { "r_art": [
            { "key": "siti", "values": { "v_nama": { "value": "Siti" }, "v_jk": { "value": sex }, "v_umur": { "value": 30 } } },
            { "key": "andi", "values": { "v_nama": { "value": "Andi" }, "v_umur": { "value": 18 }, "v_ibu_kandung": { "value": "siti" } } },
        ] } })
    };
    let position = json!({ "block": 2, "row": "andi" });
    let good = view(&form, &answers(2), position.clone());
    assert_eq!(good.messages.len(), 1);
    assert_eq!(
        good.messages[0].text,
        "Selisih umur Andi dan ibu kandungnya, Siti, minimal 15 tahun"
    );
    assert_eq!(good.messages[0].key, "R06:andi");
    let mother = &good.active.unwrap().questions[1];
    assert_eq!(mother.text, "Siapa ibu kandung Andi?");
    // The person themselves and anyone who is not female are not offered.
    let options: Vec<&str> = mother
        .options
        .iter()
        .flatten()
        .map(|o| o.label.as_str())
        .collect();
    assert_eq!(options, ["Siti"]);

    let broken = view(&form, &answers(1), position);
    assert_eq!(broken.messages.len(), 1);
    assert!(broken.messages[0].text.contains("Pilih ulang"));
    assert!(!broken.can_submit);
}

#[test]
fn malformed_answers_are_rejected() {
    let source = small(
        "n bulat \"N\" umum c pilihan yt \"C\" umum m pilihan ganda yt \"M\" umum
         d tanggal \"D\" umum t teks \"T\" umum",
        "n \"N\" c \"C\" m \"M\" d \"D\" t \"T\"",
        "",
    );
    let form = form(&source);
    for (id, value) in [
        ("v_n", json!({ "value": "12" })),
        ("v_n", json!({ "value": 1.5 })),
        ("v_n", json!({ "status": "tidak_tahu" })),
        ("v_c", json!({ "value": 3 })),
        ("v_m", json!({ "value": [1, 9] })),
        ("v_d", json!({ "value": "2026-02-29" })),
        ("v_t", json!({ "value": 5 })),
    ] {
        let view = view(&form, &json!({ "values": { id: value } }), json!({}));
        assert_eq!(view.messages.len(), 1, "{id} {value}");
        assert!(!view.can_submit);
    }
}

#[test]
fn submission_needs_complete_answers_and_reasons() {
    let source = agora_form::starter("x", "X").replace(
        "R01 galat umur < 0 atau umur > 120\n        pada umur  saat mengisi",
        "R01 peringatan umur > 98\n        pada umur  saat mengisi  minta alasan",
    );
    let form = form(&source);
    let mut answers = Answers::default();
    let empty = show(&form, &answers, &Position::default());
    assert_eq!(
        (empty.missing, empty.answered, empty.can_submit),
        (2, 0, false)
    );
    assert_eq!(ids(&empty), ["v_nama", "v_umur"]);
    for (id, value) in [
        ("v_nama", json!("Siti")),
        ("v_umur", json!(99)),
        ("v_bekerja", json!(2)),
    ] {
        answers.values.insert(id.into(), Answer::Value(value));
    }
    let full = show(&form, &answers, &Position::default());
    assert_eq!((full.missing, full.can_submit), (0, false));
    answers
        .reasons
        .insert(full.messages[0].key.clone(), "Sudah dicek KTP".into());
    assert!(show(&form, &answers, &Position::default()).can_submit);
}

#[test]
fn respondents_see_self_completion_text() {
    let form = form(EXAMPLE);
    let answers = json!({ "rows": { "r_art": [{ "key": "k" }] } });
    let text = |mode: Mode| {
        let view = view(&form, &answers, json!({ "block": 1, "mode": mode }));
        view.active.unwrap().questions[4].text.clone()
    };
    assert_eq!(text(Mode::Interview), "Berapa umur Anggota keluarga ke-1?");
    assert_eq!(
        text(Mode::SelfCompletion),
        "Umur Anggota keluarga ke-1 pada ulang tahun terakhir"
    );
}

#[test]
fn version_changes_are_checked() {
    let changes = |new: &str| -> Vec<(Level, String)> {
        let found = check(new, Some(EXAMPLE)).problems.into_iter();
        found.map(|m| (m.level, m.message)).collect()
    };
    assert!(changes(EXAMPLE).is_empty());
    let renamed = EXAMPLE
        .replace("air_minum     pilihan", "sumber_minum pilihan")
        .replace("air_minum     \"", "sumber_minum \"");
    let found = changes(&renamed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Level::Warning);
    assert!(found[0].1.contains("tambahkan \"id v_air_minum\""));
    let kept = renamed.replace(
        "sumber_minum pilihan sumber_air",
        "sumber_minum pilihan sumber_air id v_air_minum",
    );
    assert!(changes(&kept).is_empty());

    let retyped = changes(&EXAMPLE.replace("status_lain   teks ", "status_lain   tanggal "));
    assert!(
        retyped
            .iter()
            .any(|(t, m)| *t == Level::Error && m.contains("berubah dari teks"))
    );
    let relabeled = changes(&EXAMPLE.replace("5 \"Lainnya\" }\n\n", "5 \"Hujan\" }\n\n"));
    assert!(
        relabeled.iter().any(|(_, m)| m.contains("Label kode 5")),
        "{relabeled:?}"
    );
}

#[test]
fn version_is_replaced_without_other_changes() {
    let next = agora_form::with_version(EXAMPLE, 12).unwrap();
    assert_eq!(next, EXAMPLE.replacen("versi 1 {", "versi 12 {", 1));
}

/// Document target: 1,000 questions and a 50-row roster stay smooth.
#[test]
fn largest_questionnaire() {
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
    println!("check: {:?}", start.elapsed());
    let rows = (0..50).map(|row| AnswerRow {
        key: row.to_string(),
        values: (0..1000)
            .map(|i| (format!("v_q{i}"), Answer::Value(json!(i % 10))))
            .collect(),
    });
    let answers = Answers {
        rows: [("r_r".to_owned(), rows.collect())].into(),
        ..Default::default()
    };
    let start = std::time::Instant::now();
    let view = show(&form, &answers, &Position::default());
    let json = serde_json::to_string(&view).unwrap();
    println!("view: {:?}, {} KB", start.elapsed(), json.len() / 1024);
    assert_eq!(view.active.unwrap().rows.len(), 50);
}

#[test]
fn an_empty_form_previews_but_cannot_be_published() {
    let source = agora_form::empty_form("susenas", "Susenas \"2027\"");
    let result = check(&source, None);
    assert!(result.problems.is_empty(), "{:#?}", result.problems);
    assert!(result.form.is_some() && !result.publishable());
    let block = source.replace("}\n", "blok tempat \"Tempat\" { }\n}\n");
    let result = check(&block, None);
    assert!(errors(&block).is_empty() && result.form.is_some());
    assert!(!result.publishable());
    assert_eq!(
        print(&result.form.unwrap().model).matches("blok").count(),
        1
    );
}

#[test]
fn width_and_range_are_checked_for_every_answer() {
    let source = small(
        "harga bulat lebar 7 min 500 maks 2000000 satuan \"rupiah\" \"Harga\" umum
         suhu desimal lebar 4,1 min -40 \"Suhu\" umum
         kode_pos teks lebar 5 \"Kode pos\" umum
         lebar bulat \"Lebar jalan\" umum
         min pilihan yt \"Min\" umum",
        "harga \"Harga?\" wajib suhu \"Suhu?\" kode_pos \"Kode pos?\" lebar \"Lebar?\" min \"Min?\"",
        "",
    );
    let form = form(&source);
    let again = check(&print(&form.model), None).form.unwrap();
    assert_eq!(print(&again.model), print(&form.model));
    assert_eq!(again.model.variables[1].min, Some(-40.0));

    let text = |id: &str, value: Value| {
        let view = view(&form, &json!({"values": {id: {"value": value}}}), json!({}));
        let texts: Vec<String> = view.messages.into_iter().map(|m| m.text).collect();
        texts.join("|")
    };
    let range = "Isi angka 500 sampai 2.000.000.";
    assert_eq!(text("v_harga", json!(499)), range);
    assert_eq!(text("v_harga", json!(2_000_001)), range);
    assert_eq!(text("v_harga", json!(500)), "");
    assert_eq!(text("v_harga", json!(2_000_000)), "");
    assert_eq!(
        text("v_suhu", json!(-40.5)),
        "Isi angka paling sedikit -40."
    );
    let digits = "Paling banyak 3 angka sebelum koma dan 1 angka sesudahnya.";
    assert_eq!(text("v_suhu", json!(36.55)), digits);
    assert_eq!(text("v_suhu", json!(1000)), digits);
    assert_eq!(text("v_suhu", json!(0.5)), "");
    assert_eq!(
        text("v_kode_pos", json!("133301")),
        "Paling banyak 5 huruf."
    );
    assert_eq!(text("v_kode_pos", json!("13330")), "");

    let price = |n: i64| {
        view(
            &form,
            &json!({"values": {"v_harga": {"value": n}}}),
            json!({}),
        )
    };
    assert!(price(1000).can_submit);
    assert!(!price(100).can_submit);
    assert_eq!((price(100).missing, price(100).blocks[0].errors), (0, 1));
}

#[test]
fn impossible_widths_and_ranges_are_rejected() {
    for (vars, expected) in [
        ("a bulat min 5 maks 1 \"A\" umum", "lebih besar dari maks"),
        (
            "a teks min 5 \"A\" umum",
            "hanya untuk tipe bulat dan desimal",
        ),
        ("a desimal lebar 8 \"A\" umum", "lebar 8,2"),
        ("a desimal lebar 2,3 \"A\" umum", "tidak boleh melebihinya"),
        ("a bulat lebar 16 \"A\" umum", "1 sampai 15"),
        ("a teks lebar 0 \"A\" umum", "1 sampai 10000"),
        ("a tanggal lebar 5 \"A\" umum", "hanya untuk tipe teks"),
        ("a bulat lebar 2.5 \"A\" umum", "bilangan bulat"),
    ] {
        let found = errors(&small(vars, "a \"A?\"", ""));
        assert!(
            found.iter().any(|e| e.contains(expected)),
            "{vars}: {found:?}"
        );
    }
}

#[test]
fn a_stricter_range_in_a_new_version_is_a_warning() {
    let version = |limits: &str| small(&format!("a bulat {limits} \"A\" umum"), "a \"A?\"", "");
    let warned = |old: &str, new: &str| {
        let found = check(&version(new), Some(&version(old))).problems;
        assert!(found.iter().all(|p| p.level == Level::Warning));
        found.iter().any(|p| p.message.contains("lebih ketat"))
    };
    assert!(warned("", "maks 10"));
    assert!(warned("lebar 5 min 0", "lebar 4 min 0"));
    assert!(!warned("lebar 3 min 0 maks 10", "lebar 4 min -1 maks 20"));
}

#[test]
fn a_parallel_block_shows_every_row() {
    let source = |order: &str| {
        format!(
            "kuesioner x versi 1 {{ variabel {{ roster art \"Anggota\" label nama {{
               nama teks \"Nama\" umum umur bulat \"Umur\" umum kerja teks \"Kerja\" umum }} }}
             blok a \"A\" daftar art {order} {{ nama \"Nama?\" umur \"Umur {{nama}}?\" wajib
               kerja \"Kerja {{nama}}?\" jika umur >= 15 }} }}"
        )
    };
    let answers = json!({"rows": {"r_art": [
        {"key": "1", "values": {"v_nama": {"value": "Ani"}, "v_umur": {"value": 40}}},
        {"key": "2", "values": {"v_nama": {"value": "Budi"}, "v_umur": {"value": 3}}}]}});
    let parallel = form(&source("paralel"));
    assert!(print(&parallel.model).contains("daftar art paralel {"));
    let grid = view(&parallel, &answers, json!({})).active.unwrap().grid;
    let texts = |row: usize| -> Vec<&str> {
        grid[row]
            .questions
            .iter()
            .map(|q| q.text.as_str())
            .collect()
    };
    assert_eq!(texts(0), ["Nama?", "Umur Ani?", "Kerja Ani?"]);
    assert_eq!(texts(1), ["Nama?", "Umur Budi?"]);

    for order in ["", "serial"] {
        let serial = form(&source(order));
        assert!(!print(&serial.model).contains("serial"));
        let active = view(&serial, &answers, json!({})).active.unwrap();
        assert_eq!((active.grid.len(), active.questions.len()), (0, 3));
    }
}
