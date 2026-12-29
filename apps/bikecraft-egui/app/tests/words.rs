//! What people read is a word in their language, never an id.

use bikecraft_egui::app::{BikeCraftApp, family_label, import_label, opened_notice};
use bikecraft_egui::engine::{Engine, catalog_records};
use bikecraft_egui::forms::features::{JOINTS, joint_label};
use bikecraft_egui::forms::modello::body_label;
use bikecraft_egui::forms::trasmissione::configurator::mount_label;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_egui::tree::short_value;
use bikecraft_egui::workspace::{component_field_label, driver_label, extra_tube_name, part_label};

/// An id shown as it is, or with its underscores turned into spaces.
fn is_raw(label: &str, id: &str) -> bool {
    label == id || label == id.replace(['_', '-'], " ")
}

#[test]
fn every_fitting_joint_has_a_name() {
    for lang in Lang::ALL {
        for id in JOINTS {
            let label = joint_label(lang, id);
            assert!(!is_raw(&label, id) && !label.contains('_'), "{} {id}: {label}", lang.code());
        }
    }
}

#[test]
fn the_bridges_have_a_name() {
    for lang in Lang::ALL {
        for id in ["rear_chain_bridge", "rear_seat_bridge"] {
            let label = body_label(lang, &Default::default(), &Default::default(), &Default::default(), id);
            // English is the id in words; the others must not be.
            assert!(lang == Lang::En || !label.eq_ignore_ascii_case(&id.replace('_', " ")), "{} {id}: {label}", lang.code());
        }
    }
    assert_eq!(body_label(Lang::It, &Default::default(), &Default::default(), &Default::default(), "rear_chain_bridge"), "Ponticello foderi bassi");
    assert_eq!(body_label(Lang::En, &Default::default(), &Default::default(), &Default::default(), "rear_seat_bridge"), "Seatstay bridge");
}

#[test]
fn import_preview_rows_name_the_seat_and_front_fields() {
    for lang in Lang::ALL {
        for field in [
            "stem_bar_clamp_diameter_mm",
            "upper_headset_stack_mm",
            "stem_angle_deg",
            "stem_length_mm",
            "spacer_stack_mm",
            "crank_length_mm",
            "exposed_length_mm",
            "saddle_fore_aft_mm",
            "saddle_tilt_deg",
            "hand_offset_x_mm",
            "hand_offset_z_mm",
        ] {
            let label = import_label(lang, field);
            assert!(!label.contains('_') && !label.contains("(mm)") && !label.contains("(°)"), "{} {field}: {label}", lang.code());
        }
    }
}

/// Every body of every starter's 3D plan, and the generated ids a starter has none of.
fn body_ids() -> Vec<String> {
    let engine = Engine::new().unwrap();
    let presets = bikecraft_core::projects::presets(engine.resources()).unwrap();
    let mut ids: Vec<String> = [
        "envelope_attacco-1",
        "envelope_attacco-1_bottle",
        "feature_attacco-2_boss_3",
        "feature_attacco-1_adapter",
        "feature_attacco-1_left_adapter",
        "envelope_attacco-1_rail",
        "envelope_attacco-1_cage_2",
        "feature_guide-1_base",
        "feature_guide-1_1_clip",
        "feature_guide-1_2_sleeve",
        "feature_guide-1_1_stop",
        "fillet_top_head",
        "fillet_down_bb_seat",
        "extra_longherone-left",
        "extra_longherone-drive",
        "extra_tube_aggiuntivo_1",
        "Drive_yoke_ENVELOPE_ONLY",
        "rear_kickstand_plate",
    ]
    .map(str::to_owned)
    .to_vec();
    for preset in presets.as_array().unwrap() {
        let document = engine.new_project(preset["id"].as_str().unwrap(), "en").unwrap();
        let plan = bikecraft_core::cad::plan(&document, bikecraft_core::cad::Space::Frame, engine.resources()).unwrap();
        let plan = serde_json::to_value(plan).unwrap();
        let bodies = plan["bodies"].as_array().unwrap();
        ids.extend(bodies.iter().map(|b| b["name"].as_str().or_else(|| b["id"].as_str()).unwrap().to_owned()));
    }
    ids.sort();
    ids.dedup();
    ids
}

#[test]
fn no_3d_body_is_named_by_its_id() {
    // The records that own the fitting bodies listed below.
    let document = serde_json::json!({"accessories": [{"id":"attacco-1"}, {"id":"attacco-2"}],
        "cables": {"guides": [{"id":"guide-1"}]}});
    let mut raw = Vec::new();
    for id in body_ids() {
        for lang in Lang::ALL {
            let label = body_label(lang, &Default::default(), &document, &Default::default(), &id);
            let english = lang == Lang::En && !id.starts_with("envelope_") && !id.starts_with("feature_") && !id.starts_with("extra_");
            if label.contains('_')
                || label.contains("ENVELOPE")
                || (lang != Lang::It && label.to_lowercase().contains("attacco"))
                || (!english && label.eq_ignore_ascii_case(&id.replace(['_', '-'], " ")))
            {
                raw.push(format!("{} {id}: {label}", lang.code()));
            }
        }
    }
    assert!(raw.is_empty(), "{}:\n{}", raw.len(), raw.join("\n"));
}

#[test]
fn the_size_run_names_its_families_in_the_readers_language() {
    let engine = Engine::new().unwrap();
    let presets = bikecraft_core::projects::presets(engine.resources()).unwrap();
    let mut families = 0;
    // The presets are the list the size-run window builds (`engine.starters`).
    for preset in presets.as_array().unwrap().iter().filter(|p| p["size"] == "M") {
        let Some(family) = preset["archetype"].as_str() else { continue };
        let library = preset["label"].as_str().unwrap().trim_end_matches(" M");
        let german = family_label(Lang::De, family, library);
        assert!(german != library && !german.ends_with(' ') && !german.contains('{'), "{family}: {german}");
        families += 1;
    }
    assert_eq!(families, 6);
}

#[test]
fn no_belt_mount_is_named_by_its_id() {
    // The engine reads the catalogue.
    let _engine = Engine::new().unwrap();
    let mounts: std::collections::BTreeSet<&str> = catalog_records()
        .components
        .iter()
        .filter(|r| r["kind"] == "belt_sprocket")
        .filter_map(|r| r["interfaces"]["mount"].as_str())
        .collect();
    assert!(!mounts.is_empty());
    for lang in Lang::ALL {
        for mount in &mounts {
            let label = mount_label(lang, mount);
            // "enviolo" is the maker's own spelling.
            assert!((!is_raw(&label, mount) || *mount == "enviolo") && !label.contains('_'), "{} {mount}: {label}", lang.code());
        }
    }
}

#[test]
fn a_long_cassette_is_shown_as_its_range() {
    assert_eq!(short_value("11 / 13 / 15 / 17 / 19 / 22 / 25 / 30 / 36"), "11–36 (9)");
    for value in ["15 / 17 / 19", "175 mm", "a / b / c / d", ""] {
        assert_eq!(short_value(value), value);
    }
}

fn gravel(lang: Lang) -> BikeCraftApp {
    let settings = Settings { lang, ..Settings::default() };
    let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
    let document = include_str!("../../../../examples/gravel-mass.json");
    assert!(app.load(serde_json::from_str(document).unwrap(), None, "opened", true));
    app
}

fn set(app: &mut BikeCraftApp, field: &str, text: &str) {
    let i = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
    app.panel_mut().unwrap().draft[i] = text.into();
}

#[test]
fn a_check_that_cannot_run_says_why_in_the_readers_language() {
    for lang in Lang::ALL {
        let mut app = gravel(lang);
        app.open_command("fork_travel");
        app.form_action("run");
        let error = app.panel().unwrap().error.clone().unwrap();
        assert!(lang.has("verifiche.needTelescopicFork") && error == lang.t("verifiche.needTelescopicFork"), "{}: {error}", lang.code());

        app.close_panel();
        app.open_command("steering");
        app.form_select("analysis", "mounted".into());
        set(&mut app, "left:lever", "true");
        app.form_action("pose");
        let error = app.panel().unwrap().error.clone().unwrap();
        let asked = lang.f("refusal.empty", &[("field", "")]);
        assert!(error.ends_with(&asked), "{}: {error}", lang.code());
    }
}

#[test]
fn a_project_file_the_app_cannot_read_is_refused_in_words() {
    for lang in Lang::ALL {
        let app = gravel(lang);
        let error = bikecraft_host::HostError::new("validation_error", "unknown field `wheelbaze`, expected one of `reach`, `stack`");
        let said = app.host_error(&error);
        assert!(said.contains("wheelbaze") && !said.contains("expected one of"), "{}: {said}", lang.code());
    }
}

// ---- Terms and form of address (L5) ----

/// Lowercase whole words; accented letters stay inside their word.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn holds(text: &[String], phrase: &str) -> bool {
    let phrase = words(phrase);
    text.windows(phrase.len()).any(|w| w == phrase.as_slice())
}

/// Where a command starts: the text, a sentence, after ": " or after "ou".
fn clauses(text: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = text.split(['.', '!', '?', ',', ':', ';', '\n']).map(words).collect();
    let after_or: Vec<Vec<String>> =
        out.iter().flat_map(|c| c.iter().enumerate().filter(|(_, w)| *w == "ou").map(|(i, _)| c[i + 1..].to_vec())).collect();
    out.extend(after_or);
    out
}

/// One name per language for the tube shop sheets.
const OTHER_SHEET_NAMES: [(&str, &[&str]); 4] = [
    ("de", &["werkstattblatt", "werkstattblätter"]),
    ("es", &["hoja de taller", "hojas de taller"]),
    ("fr", &["fiche d atelier", "fiches d atelier"]),
    ("it", &["scheda officina", "schede officina", "scheda d officina", "schede d officina"]),
];

/// The phrase that must not be there, if one is.
fn wrong(lang: &str, key: &str, text: &str) -> Option<&'static str> {
    let all = words(text);
    let sheets = OTHER_SHEET_NAMES.iter().filter(|(l, _)| *l == lang).flat_map(|(_, names)| names.iter());
    if let Some(name) = sheets.into_iter().find(|name| holds(&all, name)) {
        return Some(name);
    }
    let banned: &[&str] = match lang {
        "es" => &[
            "de la pipa",
            "en la pipa",
            "tubo de sillín",
            "tubo de dirección de la horquilla",
            "asiento de la taza",
            "asiento de la corona",
            "horquilla de vainas",
            "yugo de la horquilla",
        ],
        "pt" => &[
            "tubo de direção",
            "tubo da forqueta",
            "tubo do forqueta",
            "assento da pista",
            "assento inferior da pista",
            "do forqueta",
            "movimento central",
            "junção dos tirantes",
            "avanço da forqueta",
        ],
        "fr" => &[
            "tube de direction",
            "portée de cône",
            "portée de cuvette",
            "portée de la bague de fourche",
            "boîte de pédalier",
            "à empiècement",
            "tu",
            "ta",
            "tes",
        ],
        "it" => &["canotto sterzo", "foderi verticali", "foderi orizzontali", "foderi proxy"],
        "de" => &["sitz des gabelkonus"],
        _ => &[],
    };
    let skip_es_seat = lang == "es" && matches!(key, "shop.memberLabels.captain-seat" | "shop.memberLabels.stoker-seat");
    if let Some(phrase) = banned.iter().find(|p| !(skip_es_seat && **p == "tubo de sillín") && holds(&all, p)) {
        return Some(phrase);
    }
    if lang == "pt" && key == "diagram.seatstay_section.seat_stay_drop" && holds(&all, "união dos tirantes") {
        return Some("união dos tirantes");
    }
    if lang == "pt" && key == "geometry.lockFormHelp" && clauses(text).iter().any(|c| c.first().is_some_and(|w| w == "bloqueia")) {
        return Some("bloqueia");
    }
    // One cadence unit per language: giri/min, U/min, tr/min; "{rpm}" is a placeholder.
    if matches!(lang, "it" | "de" | "fr") && self::words(&text.replace("{rpm}", "")).iter().any(|w| w == "rpm") {
        return Some("rpm");
    }
    let article = |w: Option<&String>| w.is_some_and(|w| ["o", "a", "os", "as", "um", "uma"].contains(&w.as_str()));
    match lang {
        "pt" => {
            // Informal imperatives, always before an object.
            for verb in ["podes", "verifica", "escolhe", "introduz", "adiciona"] {
                let informal = verb == "podes" && all.iter().any(|w| w == verb);
                if informal || clauses(text).iter().any(|c| c.first().is_some_and(|w| w == verb) && article(c.get(1))) {
                    return Some("informal address");
                }
            }
            let start = ["copia", "confere", "mede", "insere", "corrige", "confirma", "ativa", "tira", "aumenta"];
            clauses(text)
                .iter()
                .any(|c| c.first().is_some_and(|w| start.contains(&w.as_str())) && article(c.get(1)))
                .then_some("informal address")
        }
        "fr" => clauses(text)
            .iter()
            .any(|c| c.first().is_some_and(|w| ["choisis", "saisis", "ajoute", "sélectionne", "vérifie", "prends", "verrouille"].contains(&w.as_str())))
            .then_some("informal address"),
        "de" => {
            // "Prüfen Sie": a verb in -en or -ern, then the capitalised address.
            let cased: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            let verb = cased.windows(2).any(|w| w[1] == "Sie" && (w[0].ends_with("en") || w[0].ends_with("ern")));
            // "Ihre" capitalised inside a sentence is the address.
            let owned = text.split(['.', '!', '?', ':', '\n']).any(|c| {
                let words = c.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).skip(1);
                words.into_iter().any(|w| ["Ihnen", "Ihr", "Ihre", "Ihrem", "Ihren", "Ihrer", "Ihres"].contains(&w))
            });
            (verb || owned).then_some("formal address")
        }
        _ => None,
    }
}

#[test]
fn the_phrase_rules_catch_what_they_must_and_no_more() {
    for (lang, catch, pass) in [
        ("es", "extremo superior de la pipa", "centro de la pipeta"),
        ("it", "Velocità a 90 rpm", "Velocità a {rpm} giri/min"),
        ("de", "von 0 rpm bis 300 rpm", "Tempo bei {rpm} U/min"),
        ("fr", "Cadence (rpm)", "Cadence (tr/min)"),
        ("es", "Sin tubo de sillín", "Sin tubo del sillín"),
        ("es", "el tubo de dirección de la horquilla", "el tubo de dirección del cuadro"),
        ("es", "Eje a asiento de la taza", "Eje a asiento de la pista"),
        ("es", "la horquilla de vainas", "las vainas de la horquilla"),
        ("pt", "paralelo ao tubo de direção", "paralelo ao tubo da direção"),
        ("pt", "abraçadeira do tubo da forqueta", "abraçadeira da espiga da forqueta"),
        ("pt", "do assento da pista à face", "do assento do talão à face"),
        ("pt", "Braço do forqueta", "Braço da forqueta"),
        ("pt", "entre o tubo e o movimento central", "entre o tubo e o movimento pedaleiro"),
        ("pt", "Junção dos tirantes ao tubo", "Comprimento do tirante"),
        ("pt", "Verifica os dados.", "O relatório verifica apenas ligações"),
        ("pt", "Verifica os dados.", "Verifique os dados."),
        ("pt", "Mede o tubo.", "Meça o tubo."),
        ("pt", "Atenção: confirma a cota.", "O relatório confirma os dados"),
        ("fr", "Sommet du tube de direction", "Sommet de la douille de direction"),
        ("fr", "mesure de la portée de cône", "portée du cône de fourche"),
        ("fr", "jusqu’à la boîte de pédalier", "jusqu’au boîtier de pédalier"),
        ("fr", "Choisis la source.", "Choisissez la source."),
        ("fr", "Attention : vérifie la cote.", "Le rapport vérifie les liaisons"),
        ("fr", "Celui du préréglage est utilisé, vérifie-le.", "Celui du préréglage est utilisé, vérifiez-le."),
        ("fr", "Glissez ou saisis une valeur.", "Glissez ou saisissez une valeur."),
        ("it", "Canotto sterzo modellato", "Cannotto forcella"),
        ("it", "Foderi verticali", "Foderi alti"),
        ("es", "Tubo de sillín", "Tubo del sillín"),
        ("pt", "Zona desconhecida: tira-o de um desenho.", "Retire-o de um desenho."),
        ("pt", "A plataforma é curta: aumenta-a.", "A plataforma é curta: aumente-a."),
        ("fr", "Longueur inconnue : prends-la d'un plan.", "Longueur inconnue : prenez-la d'un plan."),
        ("de", "Lade Ihre Datei.", "Zwei Streben; ihre Enden sind gleich."),
        ("de", "Sitz des Gabelkonus", "Außendurchmesser des Gabelkonus"),
        ("de", "Prüfen Sie die Werte.", "Prüfe die Werte."),
        ("de", "Ändern Sie den Wert.", "Eine Eigenschaft des Rohrs: Sie ergibt eine Masse."),
        ("it", "Foderi orizzontali · vista dall’alto", "Foderi bassi · vista dall’alto"),
        ("fr", "Verrouille le cadre pour empêcher les modifications.", "Verrouillez le cadre pour empêcher les modifications."),
        ("fr", "Vue en plan indisponible pour le montage à empiècement", "Vue en plan indisponible avec le yoke de bases"),
        ("pt", "com o avanço da forqueta", "com o desvio da forqueta"),
    ] {
        assert!(wrong(lang, "", catch).is_some(), "{lang} must catch: {catch}");
        assert_eq!(wrong(lang, "", pass), None, "{lang} must pass: {pass}");
    }
    assert!(wrong("pt", "geometry.lockFormHelp", "Bloqueia este quadro.").is_some());
    assert!(wrong("pt", "geometry.lockFormHelp", "Bloqueia o quadro para impedir alterações.").is_some());
    assert_eq!(wrong("pt", "geometry.lockFormHelp", "Bloqueie este quadro."), None);
    assert_eq!(wrong("pt", "other.key", "Quando ativa, bloqueia o quadro."), None);
    assert_eq!(wrong("pt", "other.key", "O quadro bloqueia as alterações."), None);
    assert_eq!(wrong("es", "shop.memberLabels.captain-seat", "Tubo\u{00a0}de sillín delantero"), None);
    assert!(wrong("es", "shop.memberLabels.captain-seat", "Tubo de la pipa").is_some());
    assert!(wrong("es", "other.key", "Tubo de sillín").is_some());
    assert!(wrong("pt", "diagram.seatstay_section.seat_stay_drop", "à união dos tirantes.").is_some());
    assert_eq!(wrong("pt", "diagram.seatstay_section.seat_stay_drop", "à união das escoras superiores."), None);
    assert_eq!(wrong("pt", "other.key", "união dos tirantes"), None);
}

#[test]
fn import_sketch_insets_and_drop_end_on_base_tube_endpoints() {
    let raw: serde_json::Value = serde_json::from_str(include_str!("../assets/i18n/shell-diagram-import.json")).unwrap();
    let svg = raw["diagram.import_frame.svg"]["*"].as_str().unwrap();
    let parse_points = |d: &str| -> Vec<String> {
        let mut pts = Vec::new();
        for seg in d.split('M').filter(|s| !s.is_empty()) {
            for pair in seg.split('L').filter(|s| !s.is_empty()) {
                pts.push(pair.trim().to_owned());
            }
        }
        pts
    };
    let base_line = svg.lines().find(|l| l.contains("stroke=\"#24392d\"")).expect("base tube path");
    let base_d = base_line.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
    let endpoints: std::collections::BTreeSet<String> = parse_points(base_d).into_iter().collect();

    for key in ["seat_joint_inset", "seat_stay_drop", "top_joint_inset", "down_joint_inset"] {
        let tag = format!("data-d=\"{key}\"");
        let dashed = svg.lines().find(|l| l.contains(&tag) && l.contains("stroke-dasharray")).unwrap_or_else(|| panic!("missing {key}"));
        let d = dashed.split(" d=\"").nth(1).unwrap().split('"').next().unwrap();
        let leaders: Vec<&str> = d.split('M').filter(|s| !s.is_empty()).collect();
        assert_eq!(leaders.len(), 2, "{key}: expected two leader lines in {d}");
        for leader in leaders {
            let start = leader.split('L').next().unwrap().trim();
            assert!(
                endpoints.contains(start),
                "{key}: leader starts at ({start}) which is not a tube endpoint in {endpoints:?}"
            );
        }
    }
}

#[test]
fn import_sketch_captions_match_row_names_in_all_six_languages() {
    let import: serde_json::Value = serde_json::from_str(include_str!("../assets/i18n/shell-diagram-import.json")).unwrap();
    for code in ["it", "en", "de", "es", "fr", "pt"] {
        let studio: serde_json::Value = match code {
            "it" => serde_json::from_str(include_str!("../assets/i18n/studio.it.json")).unwrap(),
            "en" => serde_json::from_str(include_str!("../assets/i18n/studio.en.json")).unwrap(),
            "de" => serde_json::from_str(include_str!("../assets/i18n/studio.de.json")).unwrap(),
            "es" => serde_json::from_str(include_str!("../assets/i18n/studio.es.json")).unwrap(),
            "fr" => serde_json::from_str(include_str!("../assets/i18n/studio.fr.json")).unwrap(),
            _ => serde_json::from_str(include_str!("../assets/i18n/studio.pt.json")).unwrap(),
        };
        for field in ["chainstay", "seat_joint_inset"] {
            let row = studio[format!("geometry.field.{field}")].as_str().unwrap();
            let caption = import[format!("diagram.import_frame.{field}")][code].as_str().unwrap();
            assert!(
                caption.starts_with(row),
                "{code} {field}: caption {caption:?} must start with row name {row:?}"
            );
        }
    }
}

/// `some_id` outside a `{placeholder}`.
fn shows_an_id(text: &str) -> bool {
    // A drawing names its own parts.
    if text.starts_with("<svg") {
        return false;
    }
    let mut depth = 0;
    let outside: String = text
        .chars()
        .filter(|&c| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            depth == 0
        })
        .collect();
    outside.as_bytes().windows(3).any(|w| w[0].is_ascii_lowercase() && w[1] == b'_' && w[2].is_ascii_lowercase())
}

#[test]
fn every_drawn_part_of_every_starter_has_a_name() {
    let engine = Engine::new().unwrap();
    let presets = bikecraft_core::projects::presets(engine.resources()).unwrap();
    let mut raw = std::collections::BTreeSet::new();
    let mut seen = 0;
    for preset in presets.as_array().unwrap() {
        let document = engine.new_project(preset["id"].as_str().unwrap(), "en").unwrap();
        let mut app = gravel(Lang::En);
        assert!(app.load(document, None, "example", true));
        for part in &app.doc().drawing.parts {
            seen += 1;
            for lang in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
                let label = part_label(lang, &app.tubes(), &part.id);
                if is_raw(&label, &part.id) || label.contains('_') {
                    raw.insert(format!("{} {}: {label}", lang.code(), part.id));
                }
            }
        }
    }
    assert!(seen > 0 && raw.is_empty(), "{raw:#?}");
}

/// Every text of the locale files except recorded program text, as (file, key, language, text).
fn texts() -> Vec<(String, String, String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/i18n");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if !file.ends_with(".json") {
            continue;
        }
        let table: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for (key, value) in table.as_object().unwrap() {
            // `recorded.` keeps main's words for the files a program reads.
            if key.starts_with("recorded.") {
                continue;
            }
            if let Some(lang) = file.strip_prefix("studio.") {
                if let Some(text) = value.as_str() {
                    out.push((file.clone(), key.clone(), lang.trim_end_matches(".json").into(), text.into()));
                }
            } else {
                for (lang, text) in value.as_object().into_iter().flatten() {
                    if let Some(text) = text.as_str() {
                        out.push((file.clone(), key.clone(), lang.clone(), text.into()));
                    }
                }
            }
        }
    }
    out
}

#[test]
fn the_tables_use_one_name_per_part_and_one_form_of_address() {
    let found: Vec<String> = texts()
        .into_iter()
        .filter(|(_, _, lang, _)| lang != "*")
        .filter_map(|(file, key, lang, text)| {
            // tubeBom.note quotes the codes the CSV itself writes.
            let id = key != "tubeBom.note" && shows_an_id(&text);
            let why = wrong(&lang, &key, &text)
                .or_else(|| id.then_some("an id"))
                // A backtick is a table note copied in as text.
                .or_else(|| (!text.starts_with("<svg") && text.contains('`')).then_some("a note"));
            why.map(|why| format!("{file} {key} [{lang}] {why}: {text}"))
        })
        .collect();
    assert!(found.is_empty(), "{}:\n{}", found.len(), found.join("\n"));
}

/// The tail of a longtail has one name in French, on every page that lists it.
#[test]
fn the_french_tail_tubes_share_one_name() {
    for part in ["rail-left", "rail-drive", "cross-front", "cross-back", "brace-left", "brace-drive"] {
        let name = Lang::Fr.t(&format!("shop.memberLabels.longtail-{part}"));
        assert!(name.ends_with(" de queue") && !name.contains("avant arrière"), "{part}: {name}");
    }
}

// ---- Drawing handles (fix round 1) ----

/// Every dimension a geometry node of `direct_edit.rs` and `tube_bend.rs` can be driven by.
fn geometry_drivers() -> Vec<String> {
    let mut out: Vec<String> = "reach stack effective_top_tube top_tube_angle front_center head_length v/head_length \
        handlebar_x handlebar_z bb_to_hands bb_to_hands_angle bb_to_handlebar saddle_to_handlebar \
        chainstay rear_horizontal v/chainstay v/rear_horizontal v/bb_drop v/bb_height head_angle seat_angle seat_length \
        lower_headset_stack fork_length fork_offset seat_stay_drop top_joint_inset down_joint_inset seat_joint_inset \
        rear_old bb_width seat_bend_height seat_bend_offset \
        topology/step_through/head_offset_mm topology/step_through/seat_offset_mm \
        topology/joints/0/host/fraction topology/joints/0/position_mm/0 topology/joints/0/position_mm/1 topology/joints/0/position_mm/2 \
        longtail/deck_front_from_axle_mm longtail/deck_length_mm longtail/deck_top_from_axle_mm longtail/deck_width_mm \
        rear_triangle/dropouts/slider_position_mm rear_triangle/dropouts/left_reference_y_mm rear_triangle/dropouts/drive_reference_y_mm \
        tube_overrides/down_tube/bends/0/fraction tube_overrides/down_tube/bends/0/offset_mm"
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    for stay in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
        let base = format!("rear_triangle/stays/{stay}");
        out.push(format!("{base}/start_host/fraction"));
        for field in ["start_offset_mm", "end_offset_mm"] {
            out.extend((0..3).map(|axis| format!("{base}/{field}/{axis}")));
        }
        out.extend(["fraction", "offset_y_mm", "offset_z_mm"].map(|f| format!("{base}/bends/0/{f}")));
    }
    for bridge in ["chain_bridge", "seat_bridge"] {
        let fields = ["drive_offset_mm", "from_dropout_mm", "axle_to_center_xz_mm", "axle_to_hole_face_xz_mm", "rise_mm"];
        out.extend(fields.map(|f| format!("rear_triangle/bridges/{bridge}/{f}")));
    }
    out
}

/// Every component and field `editable_parts.rs` gives a handle.
const COMPONENT_FIELDS: [(&str, &str); 33] = [
    ("fork", "fork_length fork_offset"),
    ("headset", "lower_headset_stack upper_headset_stack_mm spacer_stack_mm"),
    ("stem", "stem_length_mm stem_angle_deg spacer_stack_mm"),
    ("handlebar", "drop_width_mm drop_reach_mm drop_depth_mm handlebar_width_mm handlebar_rise_mm handlebar_sweep_deg"),
    ("saddle", "saddle_fore_aft_mm exposed_length_mm saddle_tilt_deg"),
    ("post", "exposed_length_mm post_setback_mm"),
    ("wheel.front", "rim_bsd_mm tire_height_mm tire_width_mm front_bsd front_tire_height"),
    ("wheel.rear", "rim_bsd_mm tire_height_mm tire_width_mm rear_bsd rear_tire_height"),
    ("brake:front", "mount_radius_mm pad_drop_mm rotor_diameter_mm caliper_angle_deg rotor_thickness_mm"),
    ("brake:rear", "mount_radius_mm pad_drop_mm rotor_diameter_mm caliper_angle_deg rotor_thickness_mm"),
    ("fender:front", "fixed_inner_radius_mm gap_mm inner_width_mm sweep_deg"),
    ("fender:rear", "fixed_inner_radius_mm gap_mm inner_width_mm sweep_deg"),
    ("crankset", "crank_length_mm q_factor_mm crank_phase_deg"),
    ("pedals", "pedal_length_mm pedal_width_mm"),
    ("front-derailleur", "mount_height_mm pitch_gap_mm cage_length_mm"),
    ("rear-derailleur", "pitch_gap_mm cage_length_mm"),
    ("chain", "chain_pitch_mm"),
    ("rack", "deck_height_mm deck_offset_mm deck_length_mm"),
    ("pump", "distance_mm extended_length_mm compression_mm"),
    ("frame_bag", "offset_x_mm offset_z_mm width_mm"),
    ("rack_load", "length_mm height_mm width_mm"),
    ("pannier_left", "length_mm height_mm width_mm"),
    ("pannier_right", "length_mm height_mm width_mm"),
    ("accessory:a", "distance_mm spacing_mm bottle_height_mm"),
    ("guide:a", "distance_mm length_mm stand_off_mm"),
    ("route:a", "diameter_mm bend_radius_mm"),
    ("rider", "torso_deg torso_mm hip_z_mm"),
    ("shoe_left", "length_mm width_mm fore_aft_mm"),
    ("shoe_right", "length_mm width_mm fore_aft_mm"),
    ("chainring:0", "teeth chainline_mm thickness_mm"),
    ("chainring:1", "teeth"),
    ("cassette:0", "teeth chainline_mm thickness_mm"),
    ("cassette:1", "teeth"),
];

#[test]
fn no_drawing_handle_is_named_by_its_id() {
    let mut raw = Vec::new();
    for lang in Lang::ALL {
        for driver in geometry_drivers() {
            match driver_label(lang, &Default::default(), "joint:a", &driver) {
                Some(label) if !label.contains('_') && !label.contains('/') && !label.contains('{') => {}
                other => raw.push(format!("{} {driver}: {other:?}", lang.code())),
            }
        }
        for (id, keys) in COMPONENT_FIELDS {
            for key in keys.split(' ') {
                match component_field_label(lang, id, key) {
                    Some(label) if !label.contains('_') => {}
                    other => raw.push(format!("{} {id} {key}: {other:?}", lang.code())),
                }
            }
        }
    }
    assert!(raw.is_empty(), "{}:\n{}", raw.len(), raw.join("\n"));
}

#[test]
fn the_mixte_stays_have_their_name_on_the_drawing() {
    for lang in Lang::ALL {
        // The mixte's own pair, as its preset draws it; alone, an id is the person's.
        let topology = serde_json::json!({"topology": {"omit_top_tube": true,
            "extra_tubes": [{"id": "longherone-drive"}, {"id": "longherone-left"}]}});
        let mixte = bikecraft_core::FamilyTubes::of(&topology, &serde_json::Value::Null);
        for id in ["longherone-left", "longherone-drive"] {
            assert_eq!(extra_tube_name(lang, &mixte, id), lang.t(&format!("shop.memberLabels.{id}")), "{}", lang.code());
            assert_eq!(extra_tube_name(lang, &Default::default(), id), id, "a typed name stays as typed");
        }
        assert_eq!(extra_tube_name(lang, &mixte, "aggiuntivo-2"), lang.f("extraTube.name", &[("n", "2")]));
        assert_eq!(extra_tube_name(lang, &mixte, "my_tube"), "my_tube", "a typed name stays as typed");
    }
}

/// Every word drawn in the headset drawing stays on the sheet and clear of the others.
/// The drawing scales as one piece, so this holds at any panel width.
#[test]
fn the_headset_drawing_has_room_for_its_words() {
    fn boxes(group: &usvg::Group, out: &mut Vec<(String, usvg::Rect)>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(g) => boxes(g, out),
                usvg::Node::Text(t) => out.push((t.chunks().iter().map(|c| c.text()).collect(), t.abs_bounding_box())),
                _ => {}
            }
        }
    }
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_font_data(include_bytes!("../assets/fonts/DejaVuSans-subset.ttf").to_vec());
    let mut wrong = Vec::new();
    for lang in Lang::ALL {
        let tree = usvg::Tree::from_str(lang.t("diagram.headset.svg"), &options).unwrap();
        let mut words = Vec::new();
        boxes(tree.root(), &mut words);
        assert!(words.len() >= 10, "{}: {} words", lang.code(), words.len());
        for (i, (word, a)) in words.iter().enumerate() {
            if a.left() < 0.0 || a.right() > 400.0 {
                wrong.push(format!("{} {word}: {} to {}", lang.code(), a.left(), a.right()));
            }
            for (other, b) in &words[i + 1..] {
                if a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom() {
                    wrong.push(format!("{}: {word} over {other}", lang.code()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_open_notice_spaces_its_colon_the_french_way() {
    assert_eq!(opened_notice(Lang::Fr, "a.json"), "Ouvert : a.json");
    assert_eq!(opened_notice(Lang::En, "a.json"), "Opened: a.json");
}

/// The 3D list of real projects: a drive yoke, a kickstand plate, fillets and
/// fittings, one with a name the user typed.
#[test]
fn the_3d_list_of_fitted_projects_is_all_words() {
    let engine = Engine::new().unwrap();
    let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
    let mut yoke = read(include_str!("../../../../examples/albarda-custom-assembly.json"));
    yoke["frame"]["geometry"]["chainstay_layout"] = "legacy_yoke".into();
    let mut plate = read(include_str!("../../../../examples/mixte-mounted-assembly-study.json"));
    plate["frame"]["geometry"]["rear_triangle"]["kickstand_plate"] = read(bikecraft_core::kickstand_plate::DEFAULT_JSON);
    let mut fitted = gravel(Lang::En);
    fitted.open_command("bottles");
    fitted.form_action("add");
    let mut fitted = fitted.doc().document.clone();
    let mut typed = fitted["accessories"][0].clone();
    typed["id"] = "porta-attrezzi".into();
    typed["tube"] = "seat_tube".into();
    typed["clock_deg"] = serde_json::json!(-90);
    fitted["accessories"].as_array_mut().unwrap().push(typed);
    fitted["frame"]["geometry"]["joining"] =serde_json::json!({"default": {"method": "fillet_brazed"}});

    let mut ids = Vec::new();
    for (name, document) in [("yoke", &yoke), ("plate", &plate), ("fitted", &fitted)] {
        // The mesh the 3D view lists.
        let mesh = bikecraft_core::cad::preview_mesh(document, bikecraft_core::cad::Space::Ground, engine.resources())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        ids.extend(mesh.bodies.into_iter().map(|b| (b.id, document.clone())));
    }
    for part in ["Drive_yoke_", "rear_kickstand_plate", "fillet_", "envelope_attacco-1", "feature_attacco-1", "porta-attrezzi"] {
        assert!(ids.iter().any(|(id, _)| id.contains(part)), "no {part} body");
    }
    let mut raw = Vec::new();
    for (id, document) in &ids {
        for lang in Lang::ALL {
            let label = body_label(lang, &Default::default(), document, &Default::default(), id);
            let typed = id.contains("porta-attrezzi");
            if typed != label.contains("porta-attrezzi")
                || label.contains('_')
                || label.contains("ENVELOPE")
                || (lang != Lang::It && !typed && label.to_lowercase().contains("attacco"))
            {
                raw.push(format!("{} {id}: {label}", lang.code()));
            }
        }
    }
    assert!(raw.is_empty(), "{raw:#?}");
}
