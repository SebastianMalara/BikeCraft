//! Temporary, never committed: writes the L8.4 check PDFs.
use bikecraft_sheet_pdf::{encode, shop};
use serde_json::{json, Value};

#[test]
fn pdfs() {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    let resources = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
    let out =
        std::path::PathBuf::from(std::env::var("CARGO_TARGET_DIR").unwrap()).join("labels-check");
    std::fs::create_dir_all(&out).unwrap();
    let raw: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/dropout_miters.json"
    ))
    .unwrap();
    let mut dropout = raw.clone();
    dropout["geometry"]["seat_od"] = json!(38.);
    let mut tapered: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/road.json"
    ))
    .unwrap();
    tapered["geometry"]["seat_od"] = json!(38.);
    tapered["geometry"]["head_od"] = json!(56.);
    tapered["geometry"]["head_upper_od"] = json!(50.);
    let write = |name: String, doc: &Value, language: &str, page: [f32; 2], member: &str| {
        let sheets =
            shop::sheets(doc, &resources, language, page, Some(member), "2026-12-25").unwrap();
        std::fs::write(out.join(format!("{name}.pdf")), encode(&sheets).unwrap()).unwrap();
    };
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        for (paper, page) in [("a4", [297., 210.]), ("letter", [279.4, 215.9])] {
            for member in ["top_tube", "down_tube"] {
                write(
                    format!("{member}-{language}-{paper}"),
                    &dropout,
                    language,
                    page,
                    member,
                );
            }
        }
    }
    // The two-cutter sheet asked for is down_tube-*: its lower end has two.
    write(
        "tapered-head-top_tube-de-a4".into(),
        &tapered,
        "de",
        [297., 210.],
        "top_tube",
    );
    write(
        "tapered-head-down_tube-pt-letter".into(),
        &tapered,
        "pt",
        [279.4, 215.9],
        "down_tube",
    );
    write(
        "no-cut-length-top_tube-de-letter".into(),
        &raw,
        "de",
        [279.4, 215.9],
        "top_tube",
    );

    // The worst cases, for the second look.
    let worst = out.join("worst");
    std::fs::create_dir_all(&worst).unwrap();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/core_contract/v1");
    let load = |name: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(fixtures.join(name)).unwrap()).unwrap()
    };
    let save = |name: &str, sheets: &[bikecraft_sheet_pdf::Sheet]| {
        std::fs::write(worst.join(format!("{name}.pdf")), encode(sheets).unwrap()).unwrap();
    };
    let pick =
        |name: &str, doc: &Value, language: &str, page: [f32; 2], wanted: &dyn Fn(&str) -> bool| {
            let sheets = shop::sheets(doc, &resources, language, page, None, "2026-12-25").unwrap();
            match sheets.into_iter().find(|s| wanted(&s.svg)) {
                Some(sheet) => save(name, &[sheet]),
                None => println!("MISSING {name}"),
            }
        };
    let letter = [279.4, 215.9];
    let a4 = [297., 210.];
    let road = load("road.json");
    let mut butted = road.clone();
    let stations: Vec<Value> = [
        [0., 0.9],
        [30., 0.9],
        [45., 0.6],
        [575., 0.6],
        [590., 0.9],
        [620., 0.9],
    ]
    .iter()
    .map(|[s, w]| json!({"s_mm":s,"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":w}))
    .collect();
    butted["geometry"]["tube_overrides"] =
        json!({"top_tube":{"source":"butted witness","stock_length_mm":620,"stations":stations}});
    butted["geometry"]["joining"] =
        json!({"default":{"method":"lugged_brazed","socket_depth_mm":60}});
    let short = (0..300).map(|i| 400. + f64::from(i) * 0.5).find_map(|far| {
        butted["geometry"]["tube_overrides"]["top_tube"]["stations"] = json!([[0.,0.9],[30.,0.9],[45.,0.6],[far,0.6],[far + 15.,0.9],[620.,0.9]]
            .map(|p: [f64; 2]| json!({"s_mm":p[0],"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":p[1]})));
        let sheets = shop::sheets(&butted, &resources, "fr", letter, Some("top_tube"), "2026-12-25").ok()?;
        // Both ends short: the warning names 1 and 2.
        let both = far == 460.;
        both.then(|| {
            println!("SHORT far={far}");
            sheets
        })
    });
    match short {
        Some(sheets) => save("two-short-butts-fr-letter", &sheets),
        None => println!("MISSING two-short"),
    }
    butted["geometry"]["joining"] = json!({"default":{"method":"tig"}});
    let mut at = |far: f64| {
        butted["geometry"]["tube_overrides"]["top_tube"]["stations"] = json!([[0.,0.9],[45.,0.9],[60.,0.6],[far,0.6],[far + 15.,0.9],[620.,0.9]]
            .map(|p: [f64; 2]| json!({"s_mm":p[0],"kind":"round","width_mm":28.6,"height_mm":28.6,"wall_mm":p[1]})));
        shop::sheets(
            &butted,
            &resources,
            "de",
            letter,
            Some("top_tube"),
            "2026-12-25",
        )
        .unwrap()
    };
    let lengths = |svg: &str| {
        let line = svg
            .split(">Verstärk.")
            .nth(1)
            .unwrap()
            .split('<')
            .next()
            .unwrap()
            .to_owned();
        let n: Vec<f64> = line
            .split('×')
            .skip(1)
            .map(|p| {
                p.trim()
                    .split(' ')
                    .next()
                    .unwrap()
                    .replace(',', ".")
                    .parse()
                    .unwrap()
            })
            .collect();
        (n[0], n[1])
    };
    let (l1, l2) = lengths(&at(500.)[0].svg);
    let guess = 500. + (l1 - l2);
    println!("LENGTHS at 500: {l1} {l2}");
    match (-40..=40)
        .map(|i| guess + f64::from(i) * 0.01)
        .find(|far| at(*far)[0].svg.contains("gleich viel"))
    {
        Some(far) => {
            println!("EQUAL far={far:.2}");
            save("equal-butts-de-letter", &at(far));
        }
        None => println!("MISSING equal-butts {:?}", lengths(&at(guess)[0].svg)),
    }
    let mut sleeved = road.clone();
    sleeved["geometry"]["joining"] = json!({"default":{"method":"sleeved","gap_mm":1.0}});
    pick("sleeved-gap-1mm-es-a4", &sleeved, "es", a4, &|s| {
        s.contains("holgura 1 mm")
    });
    pick("phase-90-either-side-en-a4", &road, "en", a4, &|s| {
        s.contains("(either side)")
    });
    pick(
        "phase-90-either-side-fr-letter",
        &road,
        "fr",
        letter,
        &|s| s.contains("(sens indifférent)"),
    );
    for file in [
        "dropout_miters.json",
        "bridge_miters.json",
        "gravel.json",
        "bent_seat.json",
        "road.json",
    ] {
        let Ok(sheets) = shop::sheets(&load(file), &resources, "fr", a4, None, "2026-12-25") else {
            continue;
        };
        if let Some(sheet) = sheets
            .into_iter()
            .find(|s| s.svg.contains("(transmission)"))
        {
            println!("DRIVE from {file}");
            save("drive-side-stay-fr-a4", &[sheet]);
            break;
        }
    }
    pick("a3-down-tube-pt", &dropout, "pt", [420., 297.], &|s| {
        s.contains("TUBO DIAGONAL")
    });
    let id = "w".repeat(24);
    let mut long = load("gravel.json");
    long["geometry"]["topology"] = json!({"extra_tubes":[{"id":id,
        "start":{"tube":"head_tube","fraction":0.45},"end":{"tube":"seat_tube","fraction":0.5},
        "diameter_mm":16.0,"wall_mm":0.8,"material":"steel"}]});
    long["geometry"]["name"] = json!("Telaio di prova con un nome molto lungo ".repeat(8));
    pick(
        "24-char-tube-long-name-pt-letter",
        &long,
        "pt",
        letter,
        &|s| s.contains("WWWWWWWW"),
    );
    // Real offsets on both axes, if any fixture has them.
    let mut both = 0;
    for entry in std::fs::read_dir(&fixtures).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let Ok(sheets) = shop::sheets(&load(&file), &resources, "en", letter, None, "2026-12-25")
        else {
            continue;
        };
        for sheet in sheets {
            let two = sheet.svg.split(">Offset ").skip(1).any(|rest| {
                let line = rest.split('<').next().unwrap();
                line.contains("toward") && line.contains(" · ")
            });
            if two && both < 1 {
                both += 1;
                println!("OFFSETS from {file}");
                save("offsets-both-axes-en-letter", &[sheet]);
            }
        }
    }
    if both == 0 {
        println!("MISSING offsets-both-axes");
    }
    for language in ["it", "pt"] {
        let pack = json!({"project":"Strada","stamp":"rev test · 2026-12-25","paper":"a4","language":language,"rows":[{"joint":"Top tube → head tube","tube":"Top tube","spec":"Ø 28.6 × 0.9 mm","end":"Head tube","status":"Ready"}],
            "templates":[{"row":0,"joint":"Top tube → head tube","tube":"Top tube","end":"Head tube","geometry":{"width":90.,"depth":40.,
                "clock":[[[0.,0.],[0.,40.]],[[22.,0.],[22.,40.]],[[45.,0.],[45.,40.]],[[67.,0.],[67.,40.]],[[90.,0.],[90.,40.]]],
                "outer":[[0.,0.],[90.,0.],[90.,40.]],"inner":[[0.,2.],[90.,2.]]}}],
            "shop_sheets":{"document":dropout,"catalog":catalog}});
        std::fs::write(
            worst.join(format!("pack-contents-{language}.pdf")),
            bikecraft_sheet_pdf::miter_pack::encode(pack).unwrap(),
        )
        .unwrap();
    }

    // Two copes a quarter turn apart: hosts whose axes cross.
    for (file, start, end) in [
        ("road.json", ("head_tube", 0.5), ("bb_shell", 0.5)),
        ("road.json", ("top_tube", 0.5), ("bb_shell", 0.5)),
        ("road.json", ("head_tube", 0.5), ("rear_axle", 0.5)),
        ("road.json", ("seat_tube", 0.5), ("rear_axle", 0.5)),
        ("road.json", ("head_tube", 0.5), ("rear_chain_left", 0.5)),
        ("road.json", ("bb_shell", 0.2), ("rear_seat_left", 0.5)),
        ("road.json", ("head_tube", 0.2), ("rear_seat_drive", 0.7)),
    ] {
        let mut doc = load(file);
        doc["geometry"]["topology"] = json!({"extra_tubes":[{"id":"brace",
            "start":{"tube":start.0,"fraction":start.1},"end":{"tube":end.0,"fraction":end.1},
            "diameter_mm":16.0,"wall_mm":0.8,"material":"steel"}]});
        match shop::sheets(&doc, &resources, "fr", letter, None, "2026-12-25").map(|v| v.into_iter().filter(|s| s.svg.contains(">BRACE<")).collect::<Vec<_>>()) {
            Ok(sheets) if sheets.is_empty() => println!("BRACE {} {}: no sheet", start.0, end.0),
            Ok(sheets) => {
                for line in sheets[0].svg.split('<') {
                    let line = line.rsplit('>').next().unwrap_or_default();
                    if ["PHASE", "Décalage", "asym", "Phase"].iter().any(|w| line.contains(w)) {
                        println!("BRACE {} {}: {line}", start.0, end.0);
                    }
                }
                if sheets[0].svg.contains(">PHASE 90° (sens indifférent)") {
                    save(&format!("two-copes-phase-90-{}-{}-fr-letter", start.0, end.0), &sheets);
                }
            }
            Err(error) => println!("BRACE {} {}: {error}", start.0, end.0),
        }
    }
}
