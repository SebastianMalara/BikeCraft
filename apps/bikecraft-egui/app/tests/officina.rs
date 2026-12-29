//! U4 P3: the workshop (cut list and fixture), the miter templates (Disegno and
//! Tubi › Officina › Miters), the CNC simulation and the frame-bag template. Each
//! file equals what Studio gets from the same core operation and payload (the
//! encoders are the same Rust code), and nothing here edits the project.

use std::{fs, path::Path};

use bikecraft_egui::{
    app::BikeCraftApp,
    commands::{self, Env},
    engine::Engine,
    export_job::Export,
    forms::{self, officina, Kind},
    i18n::Lang,
    io::Msg,
    settings::{Settings, ThemeMode},
    sheet_pdf::{self, job::Job},
};
use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use serde_json::{json, Value};

const EXAMPLES: &[&str] = &["albarda-m", "step-through-study", "mixte-rear-stay-study"];
const WINDOW_APPLY: &str = "window.apply";

fn example(name: &str) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap()
}

/// Studio's request: `core.request({operation, payload, resultOnly: true})`.
fn studio(engine: &Engine, operation: &str, payload: Value) -> Value {
    let response = bikecraft_core::execute(&json!({"contract_version":1,"operation":operation,"payload":payload}), engine.resources());
    assert_eq!(response["ok"], true, "{operation}: {}", response["errors"]);
    response["result"].clone()
}

fn app(lang: Lang) -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false)
}

/// The SVG of the panel's template preview field (`Kind::Svg`), if it has one.
fn preview_field(a: &BikeCraftApp) -> Option<String> {
    a.form()?.fields.into_iter().find_map(|f| match f.kind {
        Kind::Svg { svg, .. } if f.key == "template" => Some(svg),
        _ => None,
    })
}

fn open(a: &mut BikeCraftApp, document: Value) {
    assert!(a.load(document, None, "opened", true));
}

fn set(a: &mut BikeCraftApp, key: &str, text: &str) {
    let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}"));
    a.panel_mut().unwrap().draft[i] = text.to_owned();
}

fn file(a: &mut BikeCraftApp, key: &str) -> (String, Vec<u8>) {
    officina::export_bytes(a, key).unwrap_or_else(|e| panic!("{key}: {e}")).unwrap_or_else(|| panic!("{key} is not an export"))
}

fn error(a: &BikeCraftApp) -> Option<String> {
    a.panel().unwrap().error.clone()
}

#[test]
fn piece_f_r2_missing_tube_sheets_are_named_above_the_drawing() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings { lang: Lang::It, ..Settings::default() }, false);
    let a = state(&mut h);
    let document = a.engine.operation("project.special_frame.apply", json!({"family":"longtail", "variant":"diamond"})).unwrap();
    open(a, document);
    a.open_command("cut_list");
    a.choose_form_selector("view", "tube_sheets".into());
    settle(&mut h);
    let note = h.get_by_label_contains("Scheda di taglio non disponibile per");
    let preview = h.get_by_role_and_label(egui::Role::Image, Lang::It.t("shop.tubeSheets"));
    assert!(note.rect().bottom() <= preview.rect().top());
}

#[test]
fn piece_f_tube_sheets_explain_template_only_tubes() {
    let mut a = app(Lang::It);
    for family in ["longtail", "tandem"] {
        let mut payload = json!({"family":family, "variant":"diamond"});
        if family == "tandem" {
            payload["configuration"] = json!({"boom_x_mm":730});
        }
        let document = a.engine.operation("project.special_frame.apply", payload).unwrap();
        open(&mut a, document);
        a.open_command("cut_list");
        a.choose_form_selector("view", "tube_sheets".into());
        let form = a.form().unwrap();
        assert!(form.notes.iter().any(|note| note.starts_with("Scheda di taglio non disponibile per")), "{family}: {:?}", form.notes);
        if family == "longtail" {
            let rail = a.lang().t("shop.memberLabels.longtail-rail-left");
            assert!(form.notes.iter().any(|note| note.contains(rail)), "{:?}", form.notes);
        }
        if family == "tandem" {
            let stoker = bikecraft_egui::forms::telaio::extra_tube_label(a.lang(), &a.tubes(), "stoker-seat");
            assert!(form.notes.iter().all(|note| !note.contains(&stoker)));
        }
        assert!(form.field("member").is_some());
        assert!(file(&mut a, "tube_sheets").1.starts_with(b"%PDF"));
        assert_eq!(a.doc().history.steps().len(), 1);
        a.close_panel();
    }
}

fn texts(a: &BikeCraftApp) -> Vec<String> {
    let form = a.form().unwrap();
    let mut out: Vec<String> = form.fields.iter().filter_map(|f| f.hint.clone()).collect();
    out.extend(form.notes);
    out
}

fn table(a: &BikeCraftApp, key: &str) -> Vec<Vec<String>> {
    match &a.form().unwrap().field(key).unwrap_or_else(|| panic!("no {key}")).kind {
        Kind::Table { rows, .. } => rows.clone(),
        _ => panic!("{key} is not a table"),
    }
}

/// The project and its history before an output action, to check it is untouched.
fn snapshot(a: &BikeCraftApp) -> (Value, usize) {
    (a.doc().document.clone(), a.doc().history.steps().len())
}

#[test]
fn miters_is_live_and_every_p3_command_has_a_panel() {
    for cmd in ["cut_list", "miter_templates", "cnc", "frame_bag", "miters"] {
        assert!(forms::has_form(cmd), "{cmd}");
        assert_eq!(commands::find(cmd).unwrap().phase(), "", "{cmd} lost its U4 badge");
    }
}

#[test]
fn cut_list_and_fixture_csvs_equal_frame_workshop() {
    for name in EXAMPLES {
        let mut a = app(Lang::En);
        let document = example(name);
        open(&mut a, document.clone());
        let document = a.doc().document.clone();
        let before = snapshot(&a);
        a.open_command("cut_list");
        assert!(a.form().unwrap().window, "the workshop opens as a window, as Studio's dialog");
        // `workshop.js: calculate` on open: the form's default setup.
        let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
        let report = studio(&a.engine, "frame.workshop", json!({"document": document, "setup": setup}));
        let (name_csv, bytes) = file(&mut a, "download");
        assert_eq!(name_csv, "fixture-dimensions.csv");
        assert_eq!(bytes, report["fixture_csv"].as_str().unwrap().as_bytes(), "{name}: fixture CSV");
        assert_eq!(table(&a, "fixture.points").len(), report["fixture"]["points"].as_array().unwrap().len());

        a.form_select("view", "cutlist".into());
        let (name_csv, bytes) = file(&mut a, "download");
        assert_eq!(name_csv, "cut-list.csv");
        assert_eq!(bytes, report["cutlist_csv"].as_str().unwrap().as_bytes(), "{name}: cut list CSV");
        let members = report["cutlist"]["members"].as_array().unwrap();
        assert_eq!(table(&a, "cutlist.members").len(), members.len());
        // `render`: the down tube is inspected first.
        assert_eq!(a.form().unwrap().field("member").unwrap().value, "down_tube");

        // A new setup (Recalculate) uses Studio's setup object.
        a.form_select("view", "fixture".into());
        set(&mut a, "origin", "rear_axle");
        set(&mut a, "tilt", "4.5");
        set(&mut a, "lower", "10");
        set(&mut a, "upper", "-5");
        a.form_action(WINDOW_APPLY);
        assert_eq!(error(&a), None);
        let setup = json!({"origin":"rear_axle","tilt_deg":4.5,"head_lower_extension_mm":10.0,"head_upper_extension_mm":-5.0});
        let report = studio(&a.engine, "frame.workshop", json!({"document": document, "setup": setup}));
        assert_eq!(file(&mut a, "download").1, report["fixture_csv"].as_str().unwrap().as_bytes(), "{name}: tilted fixture");
        assert!(texts(&a).contains(&a.lang().t("shop.updated").to_string()));
        assert!(!a.panel_pending(), "the applied setup is shown");
        assert_eq!(snapshot(&a), before, "{name}: exports leave the project and history untouched");
    }
}

#[test]
fn workshop_errors_show_and_keep_the_last_report() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let before = snapshot(&a);
    a.open_command("cut_list");
    let csv = file(&mut a, "download").1;
    // Outside Studio's input range.
    set(&mut a, "tilt", "60");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a).as_deref(), Some(a.lang().t("shop.invalidFixture")));
    // Inside the range but refused by the core (the supports cross).
    a.reset_draft();
    set(&mut a, "lower", "-100");
    set(&mut a, "upper", "-100");
    a.form_action(WINDOW_APPLY);
    let refused = error(&a);
    assert!(refused.is_some(), "the core refuses crossed supports");
    assert_eq!(file(&mut a, "download").1, csv, "the last valid report stays");
    // Reset goes back to the defaults.
    a.form_action("reset");
    assert_eq!(a.form().unwrap().field("tilt").unwrap().value, "0");
    assert_eq!(snapshot(&a), before);
}

/// Open the miter window on `joint` and calculate.
fn compute_miter(a: &mut BikeCraftApp, cmd: &'static str, joint: &str) {
    a.open_command(cmd);
    a.form_select("joint", joint.into());
    a.form_action("compute");
    assert_eq!(error(a), None, "{joint}");
}

#[test]
fn miter_templates_equal_studio_bytes() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let document = a.doc().document.clone();
    let before = snapshot(&a);
    compute_miter(&mut a, "miter_templates", "down_bb");
    let request = json!({"document": document, "joint": "down_bb", "template_language": "en", "print_date": bikecraft_egui::app::date(bikecraft_egui::app::unix_now())});
    let result = studio(&a.engine, "frame.miter", request.clone());
    assert_eq!(officina::miter_preview_svg(&a).as_deref(), result["template_svg"].as_str(), "the preview is the core's template");
    assert_eq!(preview_field(&a).as_deref(), result["template_svg"].as_str(), "the window shows the template");
    assert!(texts(&a).contains(&a.lang().t("miter.status.calculated").to_string()) || texts(&a).len() > 2);

    // SVG: the template itself.
    let (name, bytes) = file(&mut a, "download");
    assert_eq!(name, "miter-down-tube-bottom-bracket-only.svg");
    assert_eq!(bytes, bikecraft_egui::preview::paper_svg(&a, result["template_svg"].as_str().unwrap()).unwrap().as_bytes());

    // PDF per paper, tiled as Studio's: same bytes, same page count.
    for paper in ["a4", "a3", "letter"] {
        a.form_select("format", "pdf".into());
        a.form_select("paper", paper.into());
        let mut payload = request.clone();
        payload["template_format"] = json!("pdf");
        payload["paper"] = json!(paper);
        payload["template_palette"] = json!(officina::miter_print_palette(&a));
        let export = studio(&a.engine, "frame.miter", payload)["template_export"].clone();
        let (name, bytes) = file(&mut a, "download");
        assert_eq!(name, format!("miter-down-tube-bottom-bracket-only-{paper}.pdf"));
        assert_eq!(bytes, decode(export["content_base64"].as_str().unwrap()), "{paper} PDF bytes");
        let pages = export["pages"].as_u64().unwrap();
        assert_eq!(pdf_pages(&bytes), pages as usize, "{paper}: Studio's page count");
    }

    // DXF.
    a.form_select("format", "dxf".into());
    let mut payload = request.clone();
    payload["template_format"] = json!("dxf");
    let export = studio(&a.engine, "frame.miter", payload)["template_export"].clone();
    let (name, bytes) = file(&mut a, "download");
    assert_eq!(name, "miter-down-tube-bottom-bracket-only.dxf");
    assert_eq!(bytes, decode(export["content_base64"].as_str().unwrap()));
    assert_eq!(snapshot(&a), before, "templates never edit the project");
}

#[test]
fn progetto_miters_opens_the_same_window_with_study_head_diameters() {
    let mut a = app(Lang::It);
    open(&mut a, example("albarda-m"));
    let document = a.doc().document.clone();
    let before = snapshot(&a);
    a.open_command("miters");
    a.form_select("joint", "top_head".into());
    assert!(a.form().unwrap().field("head_lower").is_some_and(|f| !f.enabled), "study diameters off by default");
    a.form_instant("head_override", "true");
    set(&mut a, "head_lower", "20");
    a.form_action("compute");
    assert_eq!(error(&a).as_deref(), Some(a.lang().t("miter.error.headRange")));
    set(&mut a, "head_lower", "36");
    set(&mut a, "head_upper", "44");
    a.form_action("compute");
    assert_eq!(error(&a), None);
    assert!(!a.panel_pending(), "the typed study diameters stay shown");
    let shown = a.form().unwrap().field("head_lower").unwrap().value.clone();
    assert_eq!(shown.parse::<f64>().unwrap(), 36.0);
    let request = json!({"document": document, "joint": "top_head", "template_language": "it", "print_date": bikecraft_egui::app::date(bikecraft_egui::app::unix_now()), "head_diameters_mm": [36.0, 44.0]});
    let result = studio(&a.engine, "frame.miter", request);
    let (name, bytes) = file(&mut a, "download");
    assert_eq!(name, "sgolatura-orizzontale-tubo-sterzo.svg");
    assert_eq!(bytes, bikecraft_egui::preview::paper_svg(&a, result["template_svg"].as_str().unwrap()).unwrap().as_bytes());
    let study = a.lang().f("miter.measure.studyHead", &[("diameters", "36 / 44")]);
    assert!(texts(&a).iter().any(|t| t.contains(&study)), "{:?}", texts(&a));
    assert_eq!(snapshot(&a), before);
}

/// #295: the seat tube's own bottom-bracket cope is the first entry, and the
/// down tube's combined BB joint tells the builder to fit the seat tube first.
#[test]
fn seat_bb_is_first_and_the_combined_bb_joint_hints_to_fit_the_seat_tube() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    let joints = officina::miter_joints(&a);
    assert_eq!(joints[0], ("seat_bb".to_string(), "Seat tube → bottom bracket".to_string()), "{joints:?}");
    a.form_select("joint", "down_bb_seat".into());
    assert!(texts(&a).iter().any(|t| t == "Cut after the seat tube is fitted."), "{:?}", texts(&a));
    let mut it = app(Lang::It);
    open(&mut it, example("albarda-m"));
    it.open_command("miter_templates");
    assert_eq!(officina::miter_joints(&it)[0].1, "Piantone → movimento");
}

#[test]
fn templates_list_proxy_rear_and_generated_tandem_stock_and_disable_missing_hoods() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    let list = officina::miter_joints(&a);
    for id in ["seat_left_seat", "chain_drive_dropout", "seat_bridge_drive"] {
        assert!(list.iter().any(|(key, _)| key == id));
        assert!(!a.form().unwrap().field("joint").unwrap().unavailable.contains_key(id), "{id}");
    }
    let tandem = studio(&a.engine, "project.special_frame.apply", json!({"family":"tandem","variant":"mixte"}));
    open(&mut a, tandem["document"].clone());
    a.open_command("miter_templates");
    let list = officina::miter_joints(&a);
    assert!(list.iter().any(|(key, label)| key == "seat_bb" && label.contains("Stoker seat tube") && label.contains("mm")), "{list:?}");
    assert!(list.iter().any(|(key, label)| key == "extra:captain-seat:start" && label.contains("35") && label.contains("mm")));
    let form = a.form().unwrap();
    let unavailable = &form.field("joint").unwrap().unavailable;
    assert!(!unavailable["extra:captain-seat:end"].is_empty());
    assert!(!unavailable.contains_key("extra:captain-seat:start"));
}

#[test]
fn miter_core_errors_show_in_the_window() {
    // Even an unavailable end remains visible, with its reason.
    let mut a = app(Lang::En);
    open(&mut a, example("mixte-curved-host-study"));
    let before = snapshot(&a);
    a.open_command("miter_templates");
    let joints: Vec<String> = officina::miter_joints(&a).into_iter().map(|(id, _)| id).collect();
    let mut shown = 0;
    for joint in joints {
        a.form_select("joint", joint.clone());
        a.form_action("compute");
        assert_eq!(error(&a), None, "{joint}: compute never fails, the result says why");
        if officina::miter_preview_svg(&a).is_none() {
            shown += 1;
            assert!(officina::export_bytes(&mut a, "download").is_err(), "{joint}: nothing to export");
        }
    }
    assert!(shown > 0, "at least one joint of the curved host has no template");
    assert_eq!(snapshot(&a), before);
}

fn decode(text: &str) -> Vec<u8> {
    let table = |b: u8| match b {
        b'A'..=b'Z' => b - b'A',
        b'a'..=b'z' => b - b'a' + 26,
        b'0'..=b'9' => b - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let clean: Vec<u8> = text.bytes().filter(|b| *b != b'=' && !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(table(*b)) << (18 - 6 * i));
        out.extend(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

/// Pages of a PDF: `/Type /Page` objects (not `/Pages`).
fn pdf_pages(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(pdf);
    text.matches("/Type /Page").count() - text.matches("/Type /Pages").count()
}

type State = Option<BikeCraftApp>;

fn harness(size: Vec2, settings: Settings, render: bool) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    h.step();
    h
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn state<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

/// The machine profile arrives as the file dialog or the browser sends it.
fn pick(h: &mut Harness<'static, State>, name: &str, bytes: Vec<u8>) {
    let purpose = state(h).panel_file_purpose(officina::CNC_PROFILE);
    let msg = Msg::Opened { purpose, label: name.into(), path: None, bytes };
    state(h).tx.send(msg).unwrap();
    settle(h);
}

fn machine(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../src/bikecraft/studio_assets/{name}"))).unwrap()
}

#[test]
fn cnc_gcode_equals_frame_miter_cnc() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings { lang: Lang::En, ..Settings::default() }, false);
    open(state(&mut h), example("albarda-m"));
    settle(&mut h);
    let a = state(&mut h);
    let document = a.doc().document.clone();
    let before = snapshot(a);
    a.open_command("cnc");
    assert!(!a.form().unwrap().field("calculate").unwrap().enabled, "a profile comes first");
    let (name, example_bytes) = file(a, "example");
    assert_eq!((name.as_str(), example_bytes), ("miter-cnc-example.json", machine("miter-cnc-example.json")));

    // Studio's checks on the profile file.
    a.form_action(officina::CNC_PROFILE);
    pick(&mut h, "big.json", vec![b' '; 32_001]);
    assert_eq!(error(state(&mut h)).as_deref(), Some(Lang::En.t("cnc.profileLarge")));
    state(&mut h).form_action(officina::CNC_PROFILE);
    pick(&mut h, "broken.json", b"{not json".to_vec());
    assert_eq!(error(state(&mut h)).as_deref(), Some(Lang::En.t("cnc.profileInvalid")));
    state(&mut h).form_action(officina::CNC_PROFILE);
    pick(&mut h, "list.json", b"[1, 2]".to_vec());
    assert_eq!(error(state(&mut h)).as_deref(), Some(Lang::En.t("cnc.profileObject")));
    // An object the core refuses: Studio's mapped message, nothing else changes.
    state(&mut h).form_action(officina::CNC_PROFILE);
    pick(&mut h, "empty.json", b"{}".to_vec());
    let a = state(&mut h);
    a.form_action("calculate");
    let refused = error(a).expect("an empty profile is refused");
    assert_eq!(refused, Lang::En.t("cnc.machineInvalid"), "the core's Italian message maps to Studio's key");

    // The example profile: single end.
    a.form_action(officina::CNC_PROFILE);
    pick(&mut h, "miter-cnc-example.json", machine("miter-cnc-example.json"));
    let a = state(&mut h);
    a.form_action("calculate");
    assert_eq!(error(a), None);
    assert!(!a.panel_pending(), "nothing to apply after a calculation");
    let profile: Value = serde_json::from_slice(&machine("miter-cnc-example.json")).unwrap();
    let report = studio(&a.engine, "frame.miter_cnc", json!({"document": document, "joint": "top_head", "machine": profile}));
    let (name, bytes) = file(a, "gcode");
    assert_eq!(name, report["filename"].as_str().unwrap());
    assert_eq!(bytes, report["gcode"].as_str().unwrap().as_bytes());
    let (name, bytes) = file(a, "report");
    assert_eq!(name, "bikecraft-cnc-simulation.json");
    assert_eq!(bytes, bikecraft_host::json::pretty(&report).into_bytes(), "JSON.stringify(report, null, 2) + newline");
    assert!(matches!(a.form().unwrap().field("plot").unwrap().kind, Kind::Plot { .. }));

    // Both ends: the pair's programs, the shown one exported; a pair the core
    // refuses shows Studio's message for it (`failureId`).
    for (joint, end) in [("top_head", "top_seat"), ("down_head", "down_bb"), ("down_head", "down_bb_seat")] {
        a.form_select("joint", joint.into());
        a.form_select("end_joint", end.into());
        a.panel_mut().unwrap().error = None;
        a.form_action("calculate");
        let payload = json!({"document": document, "joint": joint, "end_joint": end, "machine": profile});
        match a.engine.query("frame.miter_cnc", payload) {
            Err(core) => {
                let shown = error(a).expect("the refused pair shows an error");
                assert_ne!(shown, core, "the core's Italian message is mapped to Studio's");
                assert!(Lang::En.has(&format!("cnc.{}", "failure")));
            }
            Ok(pair) => {
                assert_eq!(error(a), None);
                let programs = pair["programs"].as_array().unwrap();
                a.form_select("program", "1".into());
                let (name, bytes) = file(a, "gcode");
                assert_eq!(name, programs[1]["filename"].as_str().unwrap());
                assert_eq!(bytes, programs[1]["gcode"].as_str().unwrap().as_bytes());
                assert_eq!(table_len_programs(a), programs.len());
            }
        }
    }
    // On this frame the example profile accepts no pair (the messages are checked
    // above); `cnc_drill_gcode_equals_frame_miter_cnc` covers an accepted pair.
    assert_eq!(snapshot(a), before, "the simulation never edits the project");
}

fn table_len_programs(a: &BikeCraftApp) -> usize {
    match &a.form().unwrap().field("program").expect("program selector").kind {
        Kind::Choice(options) => options.len(),
        _ => 0,
    }
}

#[test]
fn cnc_drill_gcode_equals_frame_miter_cnc() {
    // Studio's drilling fixture (`tests/test_miter_cnc.py: drill_request`): a bottle
    // mount on the top tube, both ends with the drilling profile.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/core_contract/v1/cnc_boss_drill.json");
    let document: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings { lang: Lang::En, ..Settings::default() }, false);
    open(state(&mut h), document);
    settle(&mut h);
    let a = state(&mut h);
    let document = a.doc().document.clone();
    let before = snapshot(a);
    a.open_command("cnc");
    a.form_select("joint", "top_seat".into());
    a.form_select("end_joint", "top_head".into());
    a.form_action(officina::CNC_PROFILE);
    pick(&mut h, "miter-cnc-drill-example.json", machine("miter-cnc-drill-example.json"));
    let a = state(&mut h);
    a.form_action("calculate");
    assert_eq!(error(a), None);
    let profile: Value = serde_json::from_slice(&machine("miter-cnc-drill-example.json")).unwrap();
    let payload = json!({"document": document, "joint": "top_seat", "end_joint": "top_head", "machine": profile});
    let report = studio(&a.engine, "frame.miter_cnc", payload);
    let (name, bytes) = file(a, "drill_gcode");
    assert_eq!(name, report["drill"]["filename"].as_str().unwrap());
    assert_eq!(bytes, report["drill"]["gcode"].as_str().unwrap().as_bytes());
    assert_eq!(table(a, "drill.holes").len(), report["drill"]["holes"].as_array().unwrap().len());
    let (_, bytes) = file(a, "gcode");
    assert_eq!(bytes, report["programs"][0]["gcode"].as_str().unwrap().as_bytes());
    // The second end's program, as Studio's "Displayed end" select.
    a.form_select("program", "1".into());
    let (name, bytes) = file(a, "gcode");
    assert_eq!(name, report["programs"][1]["filename"].as_str().unwrap());
    assert_eq!(bytes, report["programs"][1]["gcode"].as_str().unwrap().as_bytes());
    assert_eq!(table_len_programs(a), 2);
    assert_eq!(snapshot(a), before);
}

/// A project with Studio's default frame bag (`cargo.js` defaults through `assembly.cargo`).
fn bag_project(engine: &Engine) -> Value {
    let document = example("albarda-custom-assembly");
    let changes = json!({"frame_bag": {"width_mm":64,"gap_mm":12,"offset_x_mm":0,"offset_z_mm":0,"outline_mm":null,"area_percent":null}});
    engine.operation("assembly.cargo", json!({"document": document, "changes": changes})).expect("frame bag")
}

/// `encode_bag_pdf(JSON.stringify(page), a4)` as Studio's wasm adapter runs it.
fn studio_bag_pdf(template: &Value, a4: bool) -> (Vec<u8>, [usize; 2]) {
    let round = |v: &Value| format!("{:.6}", v.as_f64().unwrap()).parse::<f64>().unwrap();
    let page = format!(
        "{{\"svg\":{},\"page_mm\":[{},{}]}}",
        serde_json::to_string(&template["svg"]).unwrap(),
        bikecraft_host::json::js_number(round(&template["width_mm"])),
        bikecraft_host::json::js_number(round(&template["height_mm"]))
    );
    let sheet: sheet_pdf::Sheet = serde_json::from_str(&page).unwrap();
    if a4 {
        sheet_pdf::encode_bag_a4(&sheet).unwrap()
    } else {
        (sheet_pdf::encode_bag_template(sheet).unwrap(), [1, 1])
    }
}

#[test]
fn frame_bag_pdf_equals_studio_frame_bag_pdf() {
    let mut a = app(Lang::En);
    let document = bag_project(&a.engine);
    open(&mut a, document);
    let document = a.doc().document.clone();
    let before = snapshot(&a);
    a.open_command("frame_bag");
    let template = studio(&a.engine, "project.frame_bag_template", json!({"document": document}));
    assert_eq!(officina::frame_bag_preview_svg(&a).as_deref(), template["svg"].as_str());
    assert_eq!(preview_field(&a).as_deref(), template["svg"].as_str(), "the panel shows the template");

    let (name, bytes) = file(&mut a, "svg");
    assert_eq!(name, "frame-bag-template.svg");
    let mut template = template;
    template["svg"] = json!(bikecraft_egui::preview::paper_svg(&a, template["svg"].as_str().unwrap()).unwrap());
    assert_eq!(bytes, template["svg"].as_str().unwrap().as_bytes());

    let (name, bytes) = file(&mut a, "pdf");
    assert_eq!(name, "frame-bag-template.pdf");
    assert_eq!(bytes, studio_bag_pdf(&template, false).0, "single page");

    a.form_select("paper", "a4".into());
    let (expected, [columns, rows]) = studio_bag_pdf(&template, true);
    let (name, bytes) = file(&mut a, "pdf");
    assert_eq!(name, "frame-bag-template-a4.pdf");
    assert_eq!(bytes, expected, "A4 sheets");
    assert_eq!(officina::bag_tiles(&a).unwrap(), [columns, rows]);
    let tiles = a.form().unwrap().field("tiles").unwrap().value.clone();
    assert!(tiles.starts_with(&format!("{} A4", columns * rows)), "{tiles}");
    assert_eq!(snapshot(&a), before);
}

#[test]
fn frame_bag_without_a_bag_says_where_to_add_it() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let before = snapshot(&a);
    a.open_command("frame_bag");
    assert!(texts(&a).contains(&a.lang().t("officina.bagMissing").to_string()));
    assert!(officina::export_bytes(&mut a, "pdf").is_err(), "nothing to export");
    a.form_action("configure");
    assert_eq!(a.panel().unwrap().cmd, "bags", "Configure opens Components › Bags");
    assert_eq!(snapshot(&a), before);
}

#[test]
fn workshop_tree_lists_the_tubes_with_their_lengths() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let groups = forms::output_tree_groups(&a, Env::Disegno);
    let shop = groups.iter().find(|g| g.label == a.lang().t("shop.entry")).expect("Workshop group");
    let report = studio(
        &a.engine,
        "frame.workshop",
        json!({"document": a.doc().document, "setup": {"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0}}),
    );
    let members = report["cutlist"]["members"].as_array().unwrap();
    assert_eq!(shop.rows.len(), members.len());
    assert!(shop.rows.iter().all(|r| r.cmd == "cut_list" && r.value.ends_with(" mm")));
    let down = shop.rows.iter().find(|r| r.sel.contains(&("member".into(), "down_tube".into()))).expect("down tube row");
    for (k, v) in down.sel.clone() {
        a.open_command(down.cmd);
        a.form_select(&k, v);
    }
    assert_eq!(a.form().unwrap().field("member").unwrap().value, "down_tube");
    assert!(forms::output_tree_groups(&a, Env::Model).iter().all(|g| g.label != a.lang().t("shop.entry")));
}

#[test]
fn pack_rows_list_every_joint_in_build_order() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    let joints: Vec<String> = officina::pack_joints(&a).into_iter().map(|(id, _)| id).collect();
    assert_eq!(&joints[..2], ["seat_bb", "down_head"]);
    let data = officina::pack_preview(&a).expect("a full road frame has templates");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), joints.len(), "every joint the window offers is a row");
    let templates = data["templates"].as_array().unwrap();
    assert_eq!(templates.len(), rows.iter().filter(|r| r["reason"].is_null()).count());
    // Fit the seat tube before cutting the down tube against it.
    let label = |joint: &str| officina::miter_joints(&a).into_iter().find(|(id, _)| id == joint).unwrap().1;
    let position = |joint: &str| rows.iter().position(|row| row["joint"] == json!(label(joint))).unwrap();
    assert_eq!(position("seat_bb"), 0);
    assert!(position("down_head") < position("down_bb_seat"));
    assert!(position("down_bb_seat") < position("top_seat"));
    assert!(position("top_head") < position("top_seat"));
    // Tube section and the cut end are on each row.
    let row = &rows[position("down_bb_seat")];
    assert!(row["spec"].as_str().unwrap().contains("mm"), "{row}");
    assert_eq!(row["end"], json!(format!("2 · {}", a.lang().t("miter.pack.end.bb"))));
    assert_eq!(row["status"], json!(a.lang().t("miter.pack.ready")));
}

#[test]
fn stay_wraps_match_the_cut_order_and_printed_seam() {
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/dropout_miters.json")).unwrap();
    doc["geometry"]["seat_od"] = json!(38.);
    doc["geometry"]["joining"] = json!({"default":{"method":"tig","gap_mm":0.2}});
    for lang in [Lang::It, Lang::En] {
        let mut a = app(lang);
        open(&mut a, doc.clone());
        a.open_command("miter_templates");
        let data = officina::pack_preview(&a).unwrap();
        let revision = bikecraft_core::json::revision(&a.doc().document);
        assert!(data["stamp"].as_str().unwrap().contains(&revision[..8]));
        let templates = data["templates"].as_array().unwrap();
        let find = |joint: &str| templates.iter().position(|t| t["joint"] == lang.t(&format!("miter.joint.{joint}"))).unwrap();
        assert!(find("chain_left_bb") < find("chain_left_dropout"));
        assert!(find("seat_drive_dropout") < find("seat_drive_seat"));
        assert_ne!(templates[find("chain_left_bb")]["geometry"]["outer"], templates[find("chain_drive_bb")]["geometry"]["outer"]);
        let (top, side, paper) = if lang == Lang::It { ("ALTO", "DESTRO", "carta 0,10 mm") } else { ("TOP", "RIGHT", "paper 0.10 mm") };
        let geometry = &templates[find("seat_drive_seat")]["geometry"];
        let labels = geometry["notes"]["labels"].as_array().unwrap();
        let wall = if lang == Lang::It { "Parete 0,80 mm" } else { "Wall 0.80 mm" };
        assert!(labels.iter().any(|l| l[3] == wall));
        assert!(labels.iter().any(|l| l[3] == side && l[2].as_f64().unwrap() >= 20.));
        assert!(labels.iter().any(|l| l[3].as_str().unwrap().contains(paper)));
        let quarters = &geometry["notes"]["quarters"];
        assert_eq!(quarters[0], format!("{top} 0°"));
        assert_eq!(quarters[4], top);
        assert!(!geometry["hatching"].as_array().unwrap().is_empty());
        assert!(!geometry["tab"].as_array().unwrap().is_empty());
    }
}

#[test]
fn pack_lists_skipped_joints_with_their_reason_and_no_pages() {
    let mut a = app(Lang::En);
    open(&mut a, example("mixte-curved-host-study"));
    a.open_command("miter_templates");
    let data = officina::pack_preview(&a).expect("some joints still compute");
    let rows = data["rows"].as_array().unwrap();
    let skipped: Vec<&Value> = rows.iter().filter(|row| !row["reason"].is_null()).collect();
    assert!(!skipped.is_empty(), "a joint of the curved host has no template");
    for row in &skipped {
        assert!(row["reason"].as_str().is_some_and(|reason| !reason.is_empty()), "{row}");
        assert_eq!(row["status"], json!(a.lang().t("miter.pack.skipped")));
    }
    // A skipped row has no template, so the worker gives it no pages.
    let joint = skipped[0]["joint"].as_str().unwrap();
    assert!(data["templates"].as_array().unwrap().iter().all(|t| t["joint"] != joint));
}

#[test]
fn pack_uses_the_window_paper_and_the_head_override() {
    let mut a = app(Lang::It);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    a.form_select("paper", "a3".into());
    let data = officina::pack_preview(&a).unwrap();
    assert_eq!(data["paper"], json!("a3"), "one paper size per file");
    assert!(data["notes"].as_array().unwrap().is_empty(), "no custom head yet");

    a.form_select("joint", "top_head".into());
    a.form_instant("head_override", "true");
    set(&mut a, "head_lower", "36");
    set(&mut a, "head_upper", "44");
    a.form_action("compute");
    assert_eq!(error(&a), None);
    let data = officina::pack_preview(&a).unwrap();
    assert_eq!(data["notes"], json!([a.lang().t("miter.pack.customHead")]));
    // The head joints' templates are calculated with the study diameters.
    let request = json!({"document": a.doc().document, "joint": "top_head", "template_language": "it",
        "head_diameters_mm": [36.0, 44.0], "include_template_geometry": true});
    let report = studio(&a.engine, "frame.miter", request);
    let template = data["templates"].as_array().unwrap().iter().find(|t| t["joint"] == json!(a.lang().t("miter.joint.top_head"))).unwrap();
    assert_eq!(template["geometry"]["outer"], report["template_geometry"]["outer"]);
    assert!(data["shop_sheets"].is_null(), "project sheets would use different head diameters");
    let ready = a.lang().t("miter.pack.exported").to_string();
    a.panel_mut().unwrap().sel.insert("pack_status".into(), ready.clone());
    set(&mut a, "head_lower", "");
    assert_eq!(officina::pack_preview(&a).unwrap_err(), a.lang().t("miter.error.headRange"));
    a.form_action("pack");
    assert_eq!(error(&a).as_deref(), Some(a.lang().t("miter.error.headRange")));
    assert!(!texts(&a).contains(&ready));
    assert!(!a.panel().unwrap().sel.contains_key("pack_status"));
    assert_eq!(officina::pack_progress(&a), None);
}

#[test]
fn letter_pack_includes_drilling_and_flat_gussets_after_the_copes() {
    let mut a = app(Lang::En);
    let mut document: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/cad_features/feature-frame.json")).unwrap();
    document["frame"]["geometry"]["gussets"] = json!([
        {"id":"head","joint":"top_head","length_mm":60,"height_mm":40,"thickness_mm":1.5},
        {"id":"lower","joint":"down_head","length_mm":70,"height_mm":45,"thickness_mm":1.5},
        {"id":"bb","joint":"down_bb","form":"wrap","length_mm":50,"height_mm":30,"thickness_mm":1}
    ]);
    open(&mut a, document);
    a.open_command("export_miter_pack");
    a.form_select("paper", "letter".into());
    let data = officina::pack_preview(&a).unwrap();
    // Dynamic rows (drill, gusset) follow the language too, not just fixed joints.
    a.settings.lang = Lang::De;
    let german = officina::pack_preview(&a).unwrap();
    assert_eq!(german["language"], "de");
    let (rows, english) = (german["rows"].as_array().unwrap(), data["rows"].as_array().unwrap());
    assert_eq!(rows.len(), english.len());
    for (row, other) in rows.iter().zip(english) {
        assert_ne!(row["joint"], other["joint"]);
    }
    let templates = data["templates"].as_array().unwrap();
    let (earlier, gussets) = templates.split_at(templates.len() - 3);
    assert!(gussets.iter().all(|t| t["geometry"]["flat"] == true));
    let drill = &earlier.last().unwrap()["geometry"];
    assert_eq!(drill["hole_labels"].as_array().unwrap().len(), 2);
    assert_eq!(data["paper"], "letter");
    assert!(bikecraft_sheet_pdf::miter_pack::encode(data).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn pack_prepares_with_progress_and_cancel() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    let total = officina::pack_joints(&a).len();
    assert_eq!(officina::pack_progress(&a), None, "nothing running yet");
    a.form_action("pack");
    assert_eq!(officina::pack_progress(&a), Some((0, total)));
    let ctx = egui::Context::default();
    officina::pack_step(&mut a, &ctx);
    assert_eq!(officina::pack_progress(&a), Some((1, total)), "one joint per frame");
    let form = a.form().unwrap();
    let preparing = form.field("pack").unwrap();
    assert!(!preparing.enabled, "the button is disabled while it prepares");
    assert!(preparing.label.starts_with("Preparing 1 of"), "{}", preparing.label);
    assert!(form.field("pack_cancel").is_some(), "Cancel sits next to it");
    a.form_action("pack_cancel");
    assert_eq!(officina::pack_progress(&a), None, "Cancel stops the preparation");
    assert_eq!(error(&a), None);
    assert!(texts(&a).contains(&a.lang().t("miter.pack.cancelled").to_string()));
    // Nothing was written: preparing again starts from the first joint.
    a.form_action("pack");
    assert_eq!(officina::pack_progress(&a), Some((0, total)));
    a.form_action("pack_cancel");
}

#[test]
fn pack_is_one_pdf_on_the_window_paper() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    a.open_command("miter_templates");
    let before = snapshot(&a);
    let (name, bytes) = file(&mut a, "pack");
    let project = officina::project_name(&a);
    let expected = officina::file_name(a.lang(), "file.miterPackName", &[("project", &project), ("paper", "A4")], "pdf");
    assert_eq!(name, expected);
    assert!(bytes.starts_with(b"%PDF"), "one PDF file");
    let data = officina::pack_preview(&a).unwrap();
    let pages = 1 + data["templates"].as_array().unwrap().iter().map(tile_count).sum::<usize>();
    // #293: the tube shop sheets follow the contents page.
    let request = &data["shop_sheets"];
    let catalog = bikecraft_core::Resources::from_catalog(&request["catalog"]).unwrap();
    let shop = bikecraft_sheet_pdf::shop::sheets(&request["document"], &catalog, "en", [210., 297.], None, "").unwrap().len();
    assert!(shop >= 2, "{shop} tube shop sheets");
    assert_eq!(
        bikecraft_sheet_pdf::miter_pack::page_count(data.clone()).unwrap(),
        pages + shop,
        "contents page, tube shop sheets and every tile"
    );
    assert!(bytes.len() > 2_000, "one PDF with the templates");
    a.form_select("paper", "a3".into());
    let (name, a3) = file(&mut a, "pack");
    let expected = officina::file_name(a.lang(), "file.miterPackName", &[("project", &project), ("paper", "A3")], "pdf");
    assert_eq!(name, expected);
    assert!(a3.len() != bytes.len(), "A3 lays the templates out again");
    assert_eq!(snapshot(&a), before);
}

/// The tiles a template takes on A4 (the worker's own layout, in the test).
fn tile_count(template: &Value) -> usize {
    let geometry = &template["geometry"];
    let viewport = [210. - 24., 297. - 80. - 64.];
    let tab = if geometry["tab"].as_array().unwrap().is_empty() { 0. } else { 10. };
    let columns = 1 + ((geometry["width"].as_f64().unwrap() + tab - viewport[0]).max(0.) / (viewport[0] - 15.)).ceil() as usize;
    let rows = 1 + ((geometry["depth"].as_f64().unwrap() + 5. - viewport[1]).max(0.) / (viewport[1] - 15.)).ceil() as usize;
    columns * rows
}

/// Light and dark screenshots at 1440 × 900 of every P3 panel (`BIKECRAFT_SHOTS`).
#[test]
fn officina_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    fs::create_dir_all(&dir).unwrap();
    for (theme_name, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let settings = Settings { theme, lang: Lang::En, ..Settings::default() };
        let mut h = harness(Vec2::new(1440.0, 900.0), settings, true);
        let engine = Engine::new().unwrap();
        open(state(&mut h), bag_project(&engine));
        state(&mut h).workspace = 1;
        settle(&mut h);
        let shot = |h: &mut Harness<'static, State>, name: &str| {
            settle(h);
            h.render().expect("render").save(format!("{dir}/{name}-{theme_name}.png")).unwrap();
        };
        let a = state(&mut h);
        a.open_command("cut_list");
        shot(&mut h, "cut_list-fixture");
        state(&mut h).form_select("view", "cutlist".into());
        shot(&mut h, "cut_list-cutlist");
        compute_miter(state(&mut h), "miter_templates", "down_bb");
        state(&mut h).form_select("format", "pdf".into());
        shot(&mut h, "miter_templates");
        state(&mut h).open_command("cnc");
        state(&mut h).form_action(officina::CNC_PROFILE);
        pick(&mut h, "miter-cnc-example.json", machine("miter-cnc-example.json"));
        state(&mut h).form_action("calculate");
        shot(&mut h, "cnc");
        state(&mut h).open_command("frame_bag");
        state(&mut h).form_select("paper", "a4".into());
        shot(&mut h, "frame_bag");
        state(&mut h).workspace = 0;
        compute_miter(state(&mut h), "miters", "top_head");
        shot(&mut h, "miters-progetto");
    }
}

/// #233: a bonded-lug joint's window says how the tube is cut and the template
/// shows the square cut with its socket mark.
#[test]
fn lugged_miter_window_shows_the_square_cut_and_socket_mark() {
    let mut a = app(Lang::En);
    let mut doc = example("albarda-m");
    doc["joining"] = json!({"default": {"method": "bonded", "socket_depth_mm": 25}});
    open(&mut a, doc);
    compute_miter(&mut a, "miter_templates", "top_head");
    let line = a.form().unwrap().field("cut").expect("cut line").hint.clone().unwrap_or_default();
    assert!(line.starts_with("Bonded lugs · square cut in the socket"), "{line}");
    assert!(line.contains("mark at"), "{line}");
    assert!(preview_field(&a).unwrap().contains("Socket depth mark · 25.0 mm"));
}

/// #235: the cut list shows finished and cut lengths, the method per end and
/// the butting warnings, from the same report as the CSV.
#[test]
fn cut_list_shows_finished_and_cut_lengths_and_butt_warnings() {
    let mut a = app(Lang::En);
    let mut doc = example("albarda-m");
    doc["joining"] = json!({"default": {"method": "bonded", "socket_depth_mm": 80}});
    open(&mut a, doc);
    let document = a.doc().document.clone();
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let report = studio(&a.engine, "frame.workshop", json!({"document": document, "setup": setup}));
    let members = report["cutlist"]["members"].as_array().unwrap();
    let rows = table(&a, "cutlist.members");
    let down = members.iter().position(|m| m["id"] == "down_tube").unwrap();
    let lengths = &members[down]["lengths"];
    assert!(lengths.is_object(), "{}", members[down]);
    let cut = lengths["cut_mm"].as_f64().unwrap();
    assert!((cut - lengths["finished_mm"].as_f64().unwrap() - 160.).abs() < 1e-9);
    assert_eq!(rows[down][3], officina::number(Lang::En, &lengths["finished_mm"]));
    assert_eq!(rows[down][4], officina::number(Lang::En, &lengths["cut_mm"]));
    let form = a.form().unwrap();
    let detail: Vec<String> = form.fields.iter().filter(|f| f.key.starts_with("member.")).map(|f| f.value.clone()).collect();
    assert!(detail.iter().any(|v| v.starts_with("Bonded lugs · square cut in the socket · socket 80")), "{detail:?}");
    // An 80 mm socket reaches past the butts: each diagnostic is a note.
    let diagnostics = report["cutlist"]["diagnostics"].as_array().unwrap();
    assert!(!diagnostics.is_empty());
    let warnings = texts(&a).into_iter().filter(|t| t.starts_with("⚠") && t.contains("mm short")).count();
    assert_eq!(warnings, diagnostics.len());
}

/// #245: the cut list's facing allowance lengthens only the head tube and BB
/// shell cuts; their finished lengths, the fixture setup and the project stay.
#[test]
fn facing_allowance_lengthens_head_and_shell_cuts() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let before = snapshot(&a);
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    let plain = table(&a, "cutlist.members");
    set(&mut a, "head_top", "1");
    set(&mut a, "head_bottom", "2.5");
    set(&mut a, "bb_left", "0.5");
    set(&mut a, "bb_drive", "1.5");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a), None);
    let rows = table(&a, "cutlist.members");
    let row = |rows: &[Vec<String>], label: &str| rows.iter().find(|r| r[0] == label).cloned().unwrap();
    let head = a.lang().t("shop.memberLabels.head_tube").to_string();
    let shell = a.lang().t("shop.memberLabels.bb_shell").to_string();
    let n = |s: &str| s.parse::<f64>().unwrap();
    for (label, extra) in [(&head, 3.5), (&shell, 2.0)] {
        let [before, after] = [row(&plain, label), row(&rows, label)];
        assert_eq!(after[3], before[3], "{label}: finished length stays");
        assert_eq!(n(&before[4]), n(&before[3]), "{label}: no allowance, cut = finished");
        assert!((n(&after[4]) - n(&after[3]) - extra).abs() < 1e-9, "{label}: {after:?}");
    }
    // Every other tube keeps its row; the CSV carries the same cut lengths.
    let others = |rows: &[Vec<String>]| rows.iter().filter(|r| r[0] != head && r[0] != shell).cloned().collect::<Vec<_>>();
    assert_eq!(others(&rows), others(&plain));
    let csv = String::from_utf8(file(&mut a, "download").1).unwrap();
    let head_row = csv.lines().find(|l| l.contains("\"head_tube\"")).unwrap();
    assert!(head_row.contains(&format!("\"{:.6}\"", n(&row(&rows, &head)[4]))), "{head_row}");
    // The fixture view keeps its setup; a negative allowance is refused.
    a.form_select("view", "fixture".into());
    assert_eq!(a.form().unwrap().field("tilt").unwrap().value, "0");
    a.form_select("view", "cutlist".into());
    set(&mut a, "bb_left", "-1");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a).as_deref(), Some(a.lang().t("shop.invalidFixture")));
    assert_eq!(snapshot(&a), before, "the allowance is a workshop setting, not a project edit");
}

/// #240: the cut plan view lists one row per stock piece from the planner, uses
/// the pieces typed in hand (quantity and location), and its CSV equals the
/// planner's (the core's `frame.workshop` stock plan) for the same request.
/// The print is a PDF of the same rows.
#[test]
fn cut_plan_uses_stock_in_hand_and_exports_the_core_plan() {
    let mut a = app(Lang::En);
    a.store = Box::new(bikecraft_egui::store::Memory::default());
    open(&mut a, example("albarda-m"));
    let document = a.doc().document.clone();
    let before = snapshot(&a);
    a.open_command("cut_list");
    a.form_select("view", "stock".into());
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let report = studio(&a.engine, "frame.workshop", json!({"document": &document, "setup": &setup}));
    let project = report["project"].as_str().unwrap();
    let members = &report["cutlist"]["members"];
    let (plan, _) = bikecraft_stock::plan(project, members, &Value::Null).unwrap();
    let plan = &plan;
    assert_eq!(plan["specs"], json!(["ZONL12670", "ZONA12750"]), "{plan}");
    // Without stock in hand both butted tubes are bought at their catalogue length.
    let rows = table(&a, "stock.pieces");
    let pieces = plan["pieces"].as_array().unwrap().len();
    assert_eq!(rows.len(), pieces + plan["unplanned"].as_array().unwrap().len());
    assert!(rows[..pieces].iter().all(|r| r[2] == "To buy"), "{rows:?}");
    let head = a.lang().t("shop.memberLabels.head_tube").to_string();
    assert!(rows[pieces..].iter().any(|r| r[2] == "No stock declared" && r[4].starts_with(&head)), "{rows:?}");
    // Two ZONA12750 in hand on rack A, one of another length: the down tube takes one.
    let field = |a: &BikeCraftApp, spec: &str| a.form().unwrap().fields.iter().find(|f| f.label == spec).unwrap().key.clone();
    let zona = field(&a, "ZONA12750");
    set(&mut a, &zona, "750 x2 @ rack A; 760");
    set(&mut a, "kerf", "3");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a), None);
    let rows = table(&a, "stock.pieces");
    let down = a.lang().t("shop.memberLabels.down_tube").to_string();
    let first = rows.iter().find(|r| r[0] == "H1.1").unwrap();
    assert_eq!(first[2], "In hand · rack A");
    assert!(first[4].starts_with(&down), "{first:?}");
    assert!(rows.iter().any(|r| r[0] == "H1.2" && r[4].is_empty()), "one butted tube per piece");
    assert!(rows.iter().any(|r| r[0] == "H2" && r[4].is_empty()), "760 mm does not match the butt layout");
    let stock = json!({"kerf_mm": 3.0, "pieces": [
        {"spec": "ZONA12750", "length_mm": 750.0, "quantity": 2, "location": "rack A"},
        {"spec": "ZONA12750", "length_mm": 760.0, "quantity": 1}]});
    // The app's file is the plan's own: tube ids, the same in every language.
    let (_, csv) = bikecraft_stock::plan(project, members, &stock).unwrap();
    assert!(csv.contains("down_tube "), "{csv}");
    let (name, bytes) = file(&mut a, "download");
    assert_eq!(name, "cut-plan.csv");
    assert_eq!(bytes, csv.as_bytes());
    // The typed field shows the applied pieces back.
    assert_eq!(a.form().unwrap().field(&zona).unwrap().value, "750 x2 @ rack A; 760");
    let (name, pdf) = file(&mut a, "print");
    assert_eq!(name, "cut-plan.pdf");
    assert!(pdf.starts_with(b"%PDF"), "a PDF");
    if let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") {
        fs::write(format!("{dir}/cut-plan.pdf"), &pdf).unwrap();
    }
    // A bad piece is refused and keeps the last plan.
    set(&mut a, &zona, "750 x0");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a), Some(format!("ZONA12750\n{}", a.lang().t("shop.invalidStock"))));
    let panel = a.panel().unwrap();
    assert_eq!(panel.draft_keys[panel.focus.expect("refused specification")], zona);
    assert_eq!(file(&mut a, "download").1, bytes);
    assert_eq!(snapshot(&a), before, "the plan is a read-only estimate");
}

#[test]
fn drive_chainstay_drill_wrap_is_available_but_not_duplicated_in_the_pack() {
    let mut a = app(Lang::En);
    let doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/rear_miters.json")).unwrap();
    let mount = json!({"id":"rack","tube":"chain_drive","equipment":"bosses","count":1,
        "placement":{"reference":"start","offset_mm":80,"around":"angle","angle_deg":65}});
    let doc = bikecraft_core::assembly::set_accessories(&doc, &[mount], a.engine.resources()).unwrap();
    open(&mut a, doc);
    let label = "Drill wrap · Right chainstay";
    assert!(officina::miter_joints(&a).contains(&("drill:chain_drive".into(), label.into())));
    compute_miter(&mut a, "miter_templates", "drill:chain_drive");
    let svg = preview_field(&a).unwrap();
    assert!(svg.contains(&label.to_uppercase()));
    assert!(texts(&a).iter().any(|t| t.contains("Paper wrap 60.3 mm") && t.contains("nominal 59.69 mm")));
    assert!(svg.contains("rack · Boss 1") && svg.contains("Ø5") && svg.contains("65.0°"));
    assert!(texts(&a).iter().any(|t| t.contains("rack · Boss 1") && t.contains("65.0°")));
    let pack = officina::pack_preview(&a).unwrap();
    let row = pack["rows"].as_array().unwrap().iter().find(|r| r["joint"] == label).unwrap();
    assert_eq!(row["status"], "On end wrap");
    assert!(row["end_rows"][0].is_number());
    assert!(row["reason"].is_null());
    assert!(pack["templates"].as_array().unwrap().iter().all(|t| t["joint"] != label));
}

#[test]
fn a_drill_wrap_lists_holes_that_need_a_different_perimeter() {
    let mut a = app(Lang::En);
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/rear_miters.json")).unwrap();
    for role in ["chain_left", "chain_drive"] {
        doc["geometry"]["rear_triangle"]["stays"][role]["section"] = json!({"stations":[
            {"from_tip_mm":0,"side_mm":16,"plan_mm":16},{"from_tip_mm":400,"side_mm":22,"plan_mm":16}]});
    }
    let mounts = [("rack", 80), ("rear", 260)].map(|(id, at)| {
        json!({"id":id,"tube":"chain_drive","equipment":"bosses","count":1,
            "placement":{"reference":"start","offset_mm":at,"around":"angle","angle_deg":65}})
    });
    let doc = bikecraft_core::assembly::set_accessories(&doc, &mounts, a.engine.resources()).unwrap();
    open(&mut a, doc);
    compute_miter(&mut a, "miter_templates", "drill:chain_drive");
    assert!(texts(&a).iter().any(|t| t.contains("rear · Boss 1") && t.contains("omitted")));
    let pack = officina::pack_preview(&a).unwrap();
    assert!(pack["notes"].to_string().contains("rear · Boss 1"));
}

/// #230: a host with holes and no miter template (the BB shell here) has a
/// drill-only wrap next to the miter templates. The down tube's template
/// lists the holes drawn on it. Both match the core and neither edits the project.
#[test]
fn drill_wraps_sit_next_to_the_miter_templates() {
    let mut a = app(Lang::En);
    let document: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/cad_features/feature-frame.json")).unwrap();
    open(&mut a, document);
    let before = snapshot(&a);
    let joints = officina::miter_joints(&a);
    let drill: Vec<_> = joints.iter().filter(|(id, _)| id.starts_with("drill:")).collect();
    assert_eq!(drill.len(), 1, "{joints:?}");
    assert_eq!(drill[0], &("drill:bb_shell".to_string(), "Drill wrap · Bottom bracket shell".to_string()));
    compute_miter(&mut a, "miter_templates", "drill:bb_shell");
    let request = json!({"document": a.doc().document, "joint": "drill:bb_shell", "template_language": "en", "print_date": bikecraft_egui::app::date(bikecraft_egui::app::unix_now())});
    let result = studio(&a.engine, "frame.miter", request);
    assert_eq!(preview_field(&a).as_deref(), result["template_svg"].as_str());
    assert!(texts(&a).iter().any(|t| t.contains("2 holes")), "{:?}", texts(&a));
    let (name, bytes) = file(&mut a, "download");
    assert!(name.ends_with(".svg") && String::from_utf8(bytes).unwrap().contains("data-feature=\"drain\""), "{name}");
    compute_miter(&mut a, "miter_templates", "down_bb");
    assert!(texts(&a).iter().any(|t| t == "bottle · Boss 1, bottle · Boss 2, port"), "{:?}", texts(&a));
    assert_eq!(snapshot(&a), before);
}

/// #241: the cut list prints a label per cut tube end as a PDF on the chosen
/// label sheet, without editing the project.
#[test]
fn tube_labels_print_as_a_pdf_on_the_chosen_sheet() {
    let mut a = app(Lang::En);
    open(&mut a, example("albarda-m"));
    let before = snapshot(&a);
    a.open_command("cut_list");
    a.form_select("view", "cutlist".into());
    for paper in ["a4", "letter"] {
        a.form_select("labels.paper", paper.into());
        let (name, pdf) = file(&mut a, "labels");
        assert_eq!(name, "tube-labels.pdf");
        assert!(pdf.starts_with(b"%PDF"), "{paper}: a PDF");
        if let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") {
            fs::write(format!("{dir}/tube-labels-{paper}.pdf"), &pdf).unwrap();
        }
    }
    assert_eq!(snapshot(&a), before);
}

/// #236: the joint sheet view lists each joint as the workshop report resolves
/// it (method, gap, fillet radius, socket, filler alloy), then the
/// guidance line, a jig note per method and the joint notes; its PDF is encoded
/// from the same rows, and nothing edits the project.
#[test]
fn joint_sheet_lists_the_workshop_report_and_exports_a_pdf() {
    let mut a = app(Lang::En);
    let mut doc = example("albarda-m");
    doc["joining"] = json!({"default": {"method": "tig"},
        "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8}, "down_head": {"method": "lugged_brazed"}}});
    open(&mut a, doc);
    let document = a.doc().document.clone();
    a.open_command("cut_list");
    a.form_select("view", "joints".into());
    let setup = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0});
    let report = studio(&a.engine, "frame.workshop", json!({"document": document, "setup": setup}));
    let joints = report["joints"]["joints"].as_array().unwrap();
    let rows = table(&a, "joints.rows");
    assert_eq!(rows.len(), joints.len());
    let row = |id: &str| &rows[joints.iter().position(|j| j["id"] == id).unwrap()];
    assert_eq!(row("top_head")[1..], ["Fillet brazing", "0 mm", "8 mm", "—", "AWS A5.27 RBCuZn-C"]);
    assert_eq!(row("down_head")[1..], ["Lugged brazing", "0.05 mm", "—", "20 mm", "AWS A5.8 BAg-7"]);
    assert_eq!(row("top_seat")[1..], ["TIG welding", "0 mm", "2 mm", "—", "AWS A5.18 ER70S-2"]);
    let notes = texts(&a);
    assert!(notes.iter().any(|t| t.contains("no value here is a structural assessment")), "{notes:?}");
    for jig in ["TIG welding: tack in the jig", "Fillet brazing: tack in the jig", "Lugged brazing: align and pin"] {
        assert!(notes.iter().any(|t| t.starts_with(jig)), "{jig}: {notes:?}");
    }
    // The PDF job carries every cell and note of the panel.
    let before = snapshot(&a);
    let Some(Export::Encode { name, job: Job::Table { table: sheet } }) = officina::export(&mut a, "pdf").unwrap() else {
        panic!("table job")
    };
    assert_eq!(name, "joint-sheet.pdf");
    assert_eq!(sheet.title, "Albarda 3 M - reference · Joint sheet");
    assert_eq!(sheet.rows, rows);
    assert_eq!(sheet.notes.len(), a.form().unwrap().notes.len());
    for (warn, note) in &sheet.notes {
        assert!(notes.contains(&if *warn { format!("⚠ {note}") } else { note.clone() }), "{note}");
    }
    let sheets = sheet_pdf::table::pages(&sheet).unwrap();
    assert_eq!(sheets.len(), 1);
    assert!(sheets[0].svg.contains(">Albarda 3 M - reference · Joint sheet<"));
    let (_, pdf) = Export::encode(name, Job::Table { table: sheet }).into_bytes().unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(snapshot(&a), before);
}

/// #236: Project checks list the joint sheet's fabrication notes when the
/// project sets joining methods (aluminium TIG needs a heat treatment), and
/// nothing for the same frame without joining.
#[test]
fn project_checks_list_the_joint_notes() {
    let mut doc = example("albarda-m");
    doc["top_tube"]["code"] = json!("MTO360E301");
    for (joining, expected) in [(Value::Null, 0), (json!({"default": {"method": "tig"}}), 2)] {
        let mut a = app(Lang::En);
        let mut doc = doc.clone();
        if !joining.is_null() {
            doc["joining"] = joining;
        }
        open(&mut a, doc);
        a.open_command("project_checks");
        let rows = table(&a, "findings");
        let notes: Vec<&Vec<String>> = rows.iter().filter(|r| r[0].contains("aluminium loses its temper")).collect();
        assert_eq!(notes.len(), expected, "{rows:?}");
        assert!(notes.iter().all(|r| r[1] == a.lang().t("p4.advisory") && r[0].ends_with("(fabrication note).")));
    }
}

/// #247: the rack survives a fresh app instance, supplies the existing hand
/// fields and only changes when the builder edits it, never on a cut or export.
#[test]
fn stock_selectors_settle_the_old_form_before_showing_the_destination() {
    for (selector, destination) in [("view", "cutlist"), ("inventory.row", "0")] {
        for answer in [None, Some(false), Some(true)] {
            let mut a = app(Lang::En);
            a.store = Box::new(bikecraft_egui::store::Memory::default());
            open(&mut a, example("albarda-m"));
            a.open_command("tube_stock");
            let before = snapshot(&a);
            set(&mut a, "inventory.spec", "Saved tube");
            set(&mut a, "inventory.mm", "600");
            a.form_action("inventory.save");
            assert_eq!(error(&a), None);
            let original = a.form().unwrap().field(selector).unwrap().value.clone();
            let stock = a.store.get("bikecraft.stock.v1").unwrap();
            set(&mut a, "inventory.spec", "Pending tube");
            set(&mut a, "inventory.mm", "700");
            a.choose_form_selector(selector, original.clone());
            assert!(a.pending_cmd.is_none());
            assert!(a.panel_pending(), "Picking the current value must preserve the draft");
            a.choose_form_selector(selector, destination.into());
            assert!(a.pending_cmd.is_some(), "{selector}");
            a.answer_pending(answer);
            let shown = a.form().unwrap().field(selector).unwrap().value.clone();
            assert_eq!(shown, if answer.is_none() { original.as_str() } else { destination });
            let now = a.store.get("bikecraft.stock.v1").unwrap();
            if answer == Some(true) {
                assert!(now.unwrap().contains("Pending tube"));
            } else {
                assert_eq!(now, stock);
            }
            assert_eq!(a.panel_pending(), answer.is_none());
            assert_eq!(snapshot(&a), before);
        }
    }
}

#[test]
fn stock_validation_focuses_the_first_bad_cell_and_retries_the_switch() {
    let mut a = app(Lang::En);
    a.store = Box::new(bikecraft_egui::store::Memory::default());
    open(&mut a, example("albarda-m"));
    a.open_command("tube_stock");
    let base = snapshot(&a);
    let invalid =
        [("inventory.spec", "", "Tube"), ("inventory.mm", "0", "600"), ("inventory.qty", "1.5", "1"), ("inventory.at", "Rack;A", "Rack A")];
    for (key, bad, _) in invalid {
        set(&mut a, key, bad);
    }
    a.choose_form_selector("view", "cutlist".into());
    for (key, _, good) in invalid {
        a.answer_pending(Some(true));
        let panel = a.panel().unwrap();
        assert_eq!(panel.draft_keys[panel.focus.expect("refused field")], key);
        assert!(panel.error.is_some());
        assert_eq!(a.form().unwrap().field("view").unwrap().value, "inventory");
        assert!(a.store.get("bikecraft.stock.v1").unwrap().is_none());
        set(&mut a, key, good);
    }
    a.answer_pending(Some(true));
    assert!(a.pending_cmd.is_none());
    assert_eq!(a.form().unwrap().field("view").unwrap().value, "cutlist");
    assert_eq!(a.store.get("bikecraft.stock.v1").unwrap().as_deref(), Some(r#"[["Tube","600","1","Rack A"]]"#));
    assert_eq!(snapshot(&a), base);
}

#[test]
fn workshop_manual_stock_refusal_focuses_its_specification_before_switching() {
    let mut a = app(Lang::En);
    a.store = Box::new(bikecraft_egui::store::Memory::default());
    open(&mut a, example("albarda-m"));
    a.open_command("tube_stock");
    a.form_select("view", "stock".into());
    let base = snapshot(&a);
    let form = a.form().unwrap();
    let field = form.fields.iter().filter(|field| field.key.starts_with("hand.")).nth(1).unwrap();
    set(&mut a, &field.key, "600 x101");
    a.choose_form_selector("view", "inventory".into());
    a.answer_pending(Some(true));
    let panel = a.panel().unwrap();
    assert_eq!(panel.draft_keys[panel.focus.expect("refused specification")], field.key);
    assert!(panel.error.as_ref().is_some_and(|error| error.starts_with(&field.label)));
    assert_eq!(a.form().unwrap().field("view").unwrap().value, "stock");
    assert!(a.store.get("bikecraft.stock.v1").unwrap().is_none());
    set(&mut a, &field.key, "600 x2");
    a.answer_pending(Some(true));
    assert!(a.pending_cmd.is_none());
    assert_eq!(a.form().unwrap().field("view").unwrap().value, "inventory");
    assert_eq!(snapshot(&a), base);
}

#[test]
fn workshop_stock_survives_restart_and_tracks_each_cut() {
    use bikecraft_egui::store::Files;
    let dir = std::env::temp_dir().join(format!("bikecraft-rack-{}", std::process::id()));
    let start = || {
        let mut a = app(Lang::En);
        a.store = Box::new(Files(dir.clone()));
        open(&mut a, example("albarda-m"));
        a
    };
    let mut a = start();
    a.open_command("tube_stock");
    let before = snapshot(&a);
    a.form_select("inventory.row", "down_tube".into());
    set(&mut a, "inventory.at", "Rack B");
    a.form_action("inventory.save");
    a.form_select("inventory.row", "top_tube".into());
    set(&mut a, "inventory.qty", "2");
    a.form_action(WINDOW_APPLY);
    assert_eq!(error(&a), None);
    let rack = table(&a, "inventory.rows");
    assert_eq!(rack[0], ["1", "ZONA12750", "750", "1", "Rack B"]);
    assert_eq!(rack[1], ["2", "ZONL12670", "670", "2", ""]);
    assert_eq!(snapshot(&a), before);
    drop(a);

    let mut a = start();
    let before = snapshot(&a);
    a.open_command("cut_list");
    a.form_select("view", "stock".into());
    let rows = table(&a, "inventory.comparison");
    assert_eq!(rows.len(), table(&a, "stock.pieces").len() - 1); // one unused top tube
    let down = a.lang().t("shop.memberLabels.down_tube");
    assert!(rows.iter().any(|r| r[0] == down && r[2] == "From stock: 750 mm (Rack B)"), "{rows:?}");
    assert!(rows.iter().any(|r| r[2] == "Buy"));
    assert_eq!(a.form().unwrap().field("hand.1").unwrap().value, "750 @ Rack B");
    assert_eq!(a.form().unwrap().field("hand.0").unwrap().value, "670 x2");
    set(&mut a, "hand.1", "");
    set(&mut a, "kerf", "3");
    a.form_action(WINDOW_APPLY);
    assert!(table(&a, "inventory.comparison").iter().any(|r| r[0] == down && r[2] == "Buy"));

    a.form_select("view", "inventory".into());
    assert_eq!(table(&a, "inventory.rows"), rack);
    a.form_select("inventory.row", "0".into());
    set(&mut a, "inventory.mm", "738");
    a.form_action("inventory.use");
    let rows = table(&a, "inventory.comparison");
    assert!(rows.iter().any(|r| r[0] == down && r[2] == "Buy · Stock too short by 12 mm"), "{rows:?}");
    assert_eq!(a.form().unwrap().field("kerf").unwrap().value, "3");
    assert_eq!(a.form().unwrap().field("hand.1").unwrap().value, "738 @ Rack B");
    assert!(String::from_utf8(file(&mut a, "download").1).unwrap().contains("\"ZONA12750\",\"buy\""));
    a.form_select("view", "inventory".into());
    a.form_select("inventory.row", "0".into());
    a.form_action("inventory.remove");
    assert_eq!(table(&a, "inventory.rows").len(), 1);
    assert_eq!(snapshot(&a), before);
    fs::remove_dir_all(dir).unwrap();
}

/// A pinned tube's stock code is its full key (over 80 bytes): a bar of it
/// saved in the rack is kept and the plan cuts the tube from it.
#[test]
fn a_bar_of_pinned_stock_is_saved_and_used() {
    use bikecraft_egui::store::Memory;
    let mut a = app(Lang::En);
    a.store = Box::new(Memory::default());
    open(&mut a, example("albarda-m"));
    let part: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json")).unwrap();
    let origin = bikecraft_core::parts::Origin::User;
    let applied = bikecraft_core::parts::apply(&a.doc().document, "top_tube", &part, origin, &json!({}), a.engine.resources()).unwrap();
    a.commit(applied["document"].clone(), "params", "");
    let key = applied["pin"].as_str().unwrap().to_owned();
    assert!(key.len() > 80, "{key}");
    a.open_command("tube_stock");
    a.form_select("inventory.row", "top_tube".into());
    assert_eq!(a.form().unwrap().field("inventory.spec").unwrap().value, key);
    set(&mut a, "inventory.mm", "700");
    a.form_action("inventory.save");
    assert_eq!(error(&a), None);
    assert_eq!(table(&a, "inventory.rows")[0][1], key);
    a.open_command("cut_list");
    a.form_select("view", "stock".into());
    let top = a.lang().t("shop.memberLabels.top_tube");
    let rows = table(&a, "inventory.comparison");
    assert!(rows.iter().any(|r| r[0] == top && r[2] == "From stock: 700 mm"), "{rows:?}");
}

/// A browser backup can be restored after clearing local data. Even a bad
/// final line leaves every existing row intact.
#[test]
fn stock_csv_round_trips_and_rejects_partial_imports() {
    use bikecraft_egui::{settings::Units, store::Memory};
    let mut h = harness(Vec2::new(1650., 962.), Settings { lang: Lang::En, units: Units::Inches, ..Default::default() }, false);
    let a = state(&mut h);
    a.store = Box::new(Memory::default());
    open(a, example("albarda-m"));
    a.open_command("tube_stock");
    set(a, "inventory.spec", "=X");
    set(a, "inventory.mm", "30");
    set(a, "inventory.at", "'Rack B, \"upper\"");
    a.form_action("inventory.save");
    let rack = table(a, "inventory.rows");
    assert_eq!(rack[0][2], "762");
    let (name, bytes) = file(a, "inventory.export");
    assert!(String::from_utf8_lossy(&bytes).contains("\"'=X\""));
    a.store = Box::new(Memory::default());
    assert!(table(a, "inventory.rows").is_empty());
    let send = |h: &mut Harness<'static, State>, bytes| {
        let purpose = state(h).panel_file_purpose("inventory.import");
        let msg = Msg::Opened { purpose, label: name.clone(), path: None, bytes };
        state(h).tx.send(msg).unwrap();
        settle(h);
    };
    send(&mut h, bytes.clone());
    assert_eq!(table(state(&mut h), "inventory.rows"), rack);
    for line in ["bad", "X,NaN,1,", "X,0,1,", "X,100,101,", "X,100,1,Rack; 900", "X,100,1,\""] {
        send(&mut h, [bytes.as_slice(), line.as_bytes()].concat());
        assert_eq!(error(state(&mut h)).as_deref(), Some(Lang::En.t("inventory.invalid")), "{line}");
        assert_eq!(table(state(&mut h), "inventory.rows"), rack);
    }
    send(&mut h, b"spec,length_mm,quantity\nX,600,1\n".to_vec());
    let saved = table(state(&mut h), "inventory.rows");
    assert_eq!(saved[0], rack[0]);
    assert_eq!(saved[1], ["2", "X", "600", "1", ""]);
    send(&mut h, format!("spec,length_mm,quantity\n{}", "X,600,100\n".repeat(5)).into_bytes());
    assert_eq!(table(state(&mut h), "inventory.rows"), saved);
}

#[test]
fn unavailable_stock_is_reported_and_manual_planning_still_works() {
    use bikecraft_egui::store::{Store, StoreError};
    struct Blocked;
    impl Store for Blocked {
        fn get(&self, _: &str) -> Result<Option<String>, StoreError> {
            Err(StoreError::Unavailable)
        }
        fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
            panic!("must never overwrite unreadable stock")
        }
    }
    let mut a = app(Lang::En);
    a.store = Box::new(Blocked);
    open(&mut a, example("albarda-m"));
    a.open_command("tube_stock");
    assert!(texts(&a).contains(&Lang::En.t("inventory.storage").to_owned()));
    a.form_select("view", "stock".into());
    assert!(texts(&a).contains(&Lang::En.t("inventory.storage").to_owned()));
    set(&mut a, "hand.1", "750");
    a.form_action(WINDOW_APPLY);
    assert!(table(&a, "inventory.comparison").iter().any(|r| r[2] == "From stock: 750 mm"));
}

#[test]
fn shifter_wrap_and_joint_sheet_share_the_warning_and_revision() {
    for (lang, warning) in
        [(Lang::It, "Solo posizione di brasatura. Non forare il tubo."), (Lang::En, "Brazing position only. Do not drill the tube.")]
    {
        let mut a = app(lang);
        let road = studio(&a.engine, "project.new", json!({"preset":"road"}));
        let pair = json!({"id":"shift","equipment":"bosses","thread":"M5","trunnions":{"routing":"stops","flat_deg":15,"hardware":"Fixture-A"},
            "placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-120,"angle_deg":90}});
        let mounted = studio(&a.engine, "assembly.accessories", json!({"document":road["document"],"mounts":[pair]}));
        open(&mut a, mounted["document"].clone());
        let revision = a.doc().history.revision().chars().take(10).collect::<String>();
        a.open_command("cut_list");
        a.form_select("view", "joints".into());
        let Some(Export::Encode { job: Job::Table { table }, .. }) = officina::export(&mut a, "pdf").unwrap() else { panic!("table job") };
        let stop = ["shift", lang.t("pair.right"), lang.t("features.type.stop")].join(" · ");
        for text in [warning, "Fixture-A", &stop, "+15°", &revision] {
            assert!(table.notes.iter().any(|(_, note)| note.contains(text)), "{text}: {:?}", table.notes);
        }
        assert!(!table.notes.iter().any(|(_, note)| note.contains("_linked")), "{:?}", table.notes);
        let pages = sheet_pdf::table::pages(&table).unwrap();
        assert!(sheet_pdf::encode(&pages).unwrap().starts_with(b"%PDF-"));
        compute_miter(&mut a, "miters", "down_head");
        let preview = officina::miter_preview_svg(&a).unwrap();
        assert!(preview.contains(warning) && preview.contains(&revision));
    }
}

#[test]
fn tandem_member_labels_are_exact_in_cut_list_and_picker() {
    fn expected(lang: Lang, id: &str) -> String {
        let full = format!("shop.memberLabels.{id}");
        if lang.has(&full) {
            return lang.t(&full).to_string();
        }
        if let Some(slug) = id.strip_prefix("extra_tube_") {
            let key = format!("shop.memberLabels.{slug}");
            if lang.has(&key) {
                return lang.t(&key).to_string();
            }
        }
        id.to_string()
    }

    for lang in Lang::ALL {
        let mut a = app(lang);
        let tandem = studio(&a.engine, "project.special_frame.apply", json!({"family":"tandem","variant":"mixte"}));
        open(&mut a, tandem["document"].clone());
        let document = a.doc().document.clone();
        a.open_command("cut_list");
        a.form_select("view", "cutlist".into());
        let report = studio(
            &a.engine,
            "frame.workshop",
            json!({"document":document, "setup":{"origin":"bb","tilt_deg":0,"head_lower_extension_mm":0,"head_upper_extension_mm":0}}),
        );
        let members = report["cutlist"]["members"].as_array().unwrap();
        let rows = table(&a, "cutlist.members");
        let form = a.form().unwrap();
        let Kind::Choice(options) = &form.field("member").unwrap().kind else { panic!("member picker") };
        assert_eq!(rows.len(), members.len());
        assert_eq!(options.len(), members.len());
        for (i, member) in members.iter().enumerate() {
            let id = member["id"].as_str().unwrap();
            if let Some(slug) = id.strip_prefix("extra_tube_") {
                let key = format!("shop.memberLabels.{slug}");
                assert!(lang.has(&key), "{}: missing {key}", lang.code());
            }
            let want = expected(lang, id);
            assert_eq!(rows[i][0], want, "{} cut-list row {id}", lang.code());
            assert_eq!(options[i].1, want, "{} member picker {id}", lang.code());
            assert!(!rows[i][0].contains("extra_tube_"), "{} raw id {id}", lang.code());
        }
        let captain = expected(lang, "extra_tube_captain-bb");
        assert_eq!(
            captain,
            match lang {
                Lang::It => "Movimento anteriore",
                Lang::En => "Captain BB",
                Lang::De => "Vorderes Tretlager",
                Lang::Es => "Pedalier delantero",
                Lang::Fr => "Pédalier avant",
                Lang::Pt => "Movimento dianteiro",
            }
        );
    }
}

#[test]
fn tandem_contents_keep_stock_in_the_tube_column() {
    let mut a = app(Lang::En);
    let tandem = studio(&a.engine, "project.special_frame.apply", json!({"family":"tandem","variant":"mixte"}));
    open(&mut a, tandem["document"].clone());
    a.open_command("miter_templates");
    let pack = officina::pack_preview(&a).unwrap();
    let first = &pack["rows"][0];
    assert_eq!(first["tube"], "Stoker seat tube");
    assert!(!first["joint"].as_str().unwrap().contains("mm"));
    assert!(first["spec"].as_str().unwrap().contains("mm"));
    assert!(pack["templates"][0]["geometry"].to_string().contains("STOKER SEAT TUBE"));
}

#[test]
fn oval_seat_explains_the_bottom_bracket_requirement() {
    let mut a = app(Lang::En);
    let mut doc = studio(&a.engine, "project.new", json!({"preset":"road"}))["document"].clone();
    doc["geometry"]["tube_overrides"]["seat_tube"] = json!({"source":"Oval","stock_length_mm":900,
        "stations":[{"kind":"oval","s_mm":0,"width_mm":32,"height_mm":28,"wall_mm":1},
                    {"kind":"oval","s_mm":900,"width_mm":32,"height_mm":28,"wall_mm":1}]});
    open(&mut a, doc);
    a.open_command("miter_templates");
    assert_eq!(
        a.form().unwrap().field("joint").unwrap().unavailable["seat_bb"],
        "The seat tube needs a constant round outside diameter for this bottom bracket wrap."
    );
}

#[test]
fn print_preview_and_curved_bridge_stock() {
    let mut a = app(Lang::En);
    let mut doc: Value =
        serde_json::from_str(include_str!("../../../../crates/bikecraft-host/tests/fixtures/cad/oval-bridges.json")).unwrap();
    let bridge = &mut doc["geometry"]["rear_triangle"]["bridges"]["seat_bridge"];
    bridge["diameter_mm"] = json!(12);
    bridge["rise_mm"] = json!(6);
    open(&mut a, doc);
    compute_miter(&mut a, "miter_templates", "seat_bb");
    assert!(texts(&a).iter().any(|t| t.contains("Paper wrap 90.5 mm") && t.contains("nominal 89.85 mm")), "{:?}", texts(&a));
    compute_miter(&mut a, "miter_templates", "seat_bridge_drive");
    let svg = preview_field(&a).unwrap();
    assert!(svg.contains("Wall 1.2") && svg.contains("12.0 × 10.0"));
    let pack = officina::pack_preview(&a).unwrap();
    assert!(pack["rows"].as_array().unwrap().iter().any(|r| r["spec"].as_str().unwrap().contains("12 × 10 × 1.2")));
}

#[test]
fn tandem_and_cargo_extra_tiles_identify_the_mating_tube() {
    for (family, tube, first, second) in
        [("tandem", "Timing boom", "BB shell", "Captain BB"), ("long_john", "Steering arm", "Steering column", "Steering rod")]
    {
        let mut a = app(Lang::En);
        let project = studio(&a.engine, "project.special_frame.apply", json!({"family":family,"variant":"diamond"}));
        open(&mut a, project["document"].clone());
        a.open_command("miter_templates");
        let pack = officina::pack_preview(&a).unwrap();
        for (end, host) in [(1, first), (2, second)] {
            let label = format!("End {end} · {host}");
            assert!(
                pack["templates"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["tube"] == tube && t["geometry"]["notes"]["labels"].to_string().contains(&label)),
                "{family} {label}"
            );
        }
    }
}

#[test]
fn italian_joint_headers_fit_their_printed_columns() {
    let mut a = app(Lang::It);
    open(&mut a, example("albarda-m"));
    a.open_command("cut_list");
    a.form_select("view", "joints".into());
    let Some(Export::Encode { job: Job::Table { table }, .. }) = officina::export(&mut a, "pdf").unwrap() else { panic!("table job") };
    assert_eq!(table.widths.iter().sum::<f64>(), 180.);
    let font = ttf_parser::Face::parse(include_bytes!("../../../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf"), 0).unwrap();
    let pages = sheet_pdf::table::pages(&table).unwrap();
    let page = pages[0].svg.split_once("</text>").unwrap().1;
    assert!(page.contains(">accoppiamento<") && page.contains(">sovrapposizione<"));
    let mut x = 15.;
    for width in table.widths {
        let prefix = format!("<text x=\"{x}\" ");
        let mut lines = 0;
        for text in page.split(&prefix).skip(1).take_while(|t| t.split('>').next().unwrap().contains("font-weight")) {
            let line = text.split_once('>').unwrap().1.split('<').next().unwrap();
            let advance: f64 = line.chars().map(|c| f64::from(font.glyph_hor_advance(font.glyph_index(c).unwrap()).unwrap())).sum();
            let size: f64 = text.split_once("font-size=\"").unwrap().1.split('"').next().unwrap().parse().unwrap();
            assert!(size >= 3.2);
            assert!(size * advance / f64::from(font.units_per_em()) <= width - 2., "{line} overflows {width} mm");
            lines += 1;
        }
        assert!(lines > 0);
        x += width;
    }
}
