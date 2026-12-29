//! The workshop panels arrive with the second module: on a phone they open cold
//! from the rail's list and from a tap, keep the focus in view when their rows
//! come late, offer Retry after a failed download, and then refuse as the rest.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{MODULE, Status, TEXTS};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::accesskit::Role;
use egui::{Event, PointerButton, Pos2, Rect, TouchPhase};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

type State = Option<BikeCraftApp>;

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, egui::pos2(390.0, 844.0));
const WORKSHOP: [&str; 7] = ["cut_list", "tube_stock", "miter_templates", "miters", "export_miter_pack", "cnc", "frame_bag"];

/// A phone with the road sample in the Drawing workspace, no panel open and the
/// second module still on its way.
fn phone() -> Harness<'static, State> {
    MODULE.set(Status::Loading);
    TEXTS.set(Status::Ready);
    let mut h = Harness::builder().with_size(SCREEN.size()).with_max_steps(12).build_ui_state(
        |ui, app: &mut State| {
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui)
        },
        None,
    );
    h.step();
    app(&mut h).new_from_starter("road");
    app(&mut h).set_workspace(1);
    settle(&mut h);
    app(&mut h).close_panel();
    settle(&mut h);
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn settle(h: &mut Harness<'static, State>) {
    h.run_steps(8);
}

/// A finger's tap: the pointer's events come with the touch's.
fn tap(h: &mut Harness<'static, State>, pos: Pos2) {
    let touch = |phase| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None };
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    h.event(touch(TouchPhase::Start));
    h.event(Event::PointerMoved(pos));
    h.event(button(true));
    h.step();
    h.event(button(false));
    h.event(touch(TouchPhase::End));
    h.event(Event::PointerGone);
    settle(h);
}

/// The box of the first node whose name starts with `name`, if one is drawn.
fn find(h: &Harness<'static, State>, role: Role, name: &str) -> Option<Rect> {
    h.query_all_by(|n| n.role() == role && n.label().is_some_and(|l| l.starts_with(name)) && n.bounding_box().is_some())
        .next()
        .map(|n| n.rect())
}

/// Taps the node named `name`, which must be whole on the screen.
fn tap_on(h: &mut Harness<'static, State>, role: Role, name: &str) {
    let rect = find(h, role, name).unwrap_or_else(|| panic!("no {role:?} {name}"));
    assert!(SCREEN.contains_rect(rect.shrink(1.0)), "{name} off the screen: {rect:?}");
    tap(h, rect.center());
}

fn said(h: &Harness<'static, State>, text: &str) -> bool {
    h.query_all_by(|n| n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)).next().is_some()
}

/// The button named `name` has the keyboard.
fn assert_focus_on(h: &Harness<'static, State>, name: &str, what: &str) {
    let has = h.query_all_by(|n| n.is_focused() && n.role() == Role::Button && n.label().as_deref() == Some(name)).count();
    assert_eq!(has, 1, "{what}: {name} has not the keyboard");
}

/// The control with the keyboard, if any, is on the screen and not scrolled away.
fn assert_focus_in_view(h: &Harness<'static, State>, what: &str) {
    let Some(response) = h.ctx.memory(|m| m.focused()).and_then(|id| h.ctx.read_response(id)) else { return };
    assert!(SCREEN.contains_rect(response.rect.shrink(1.0)), "{what}: focus at {:?}", response.rect);
    assert!(response.interact_rect.height() + 1.0 >= response.rect.height(), "{what}: focus clipped to {:?}", response.interact_rect);
}

/// Loading is said and Close is at hand; then the panel's rows arrive.
fn arrives(h: &mut Harness<'static, State>, cmd: &str, what: &str) {
    assert_eq!(app(h).panel().map(|p| p.cmd), Some(cmd), "{what}");
    assert!(said(h, Lang::It.t("officina.loading")), "{what}: no loading text");
    assert_focus_in_view(h, what);
    MODULE.set(Status::Ready);
    settle(h);
    assert!(app(h).form().is_some_and(|f| f.deferred.is_none() && !f.fields.is_empty()), "{what}: no rows");
    // Drawn, not only built: the loading line is gone from the panel.
    let drawn = h.query_all_by(|n| n.role() == Role::Label && n.value().as_deref() == Some(Lang::It.t("officina.loading"))).count();
    assert_eq!(drawn, 0, "{what}: still says loading");
    assert_focus_on(h, "Chiudi (Esc)", what);
    assert_focus_in_view(h, what);
}

#[test]
fn a_workshop_panel_opens_cold_from_the_rails_list_on_a_phone() {
    let mut h = phone();
    tap_on(&mut h, Role::Button, "Espandi (");
    // The parts list is long: folded, the workshop's members come on screen.
    tap_on(&mut h, Role::DisclosureTriangle, "Parti visibili");
    tap_on(&mut h, Role::Button, "Obliquo ");
    assert_eq!(app(&mut h).panel().and_then(|p| p.sel.get("member").cloned()).as_deref(), Some("down_tube"));
    arrives(&mut h, "cut_list", "rail list");
    assert_eq!(app(&mut h).panel().and_then(|p| p.sel.get("member").cloned()).as_deref(), Some("down_tube"));
}

#[test]
fn a_workshop_panel_opens_cold_from_a_tap_on_a_phone() {
    for cmd in ["miter_templates", "cnc"] {
        let mut h = phone();
        tap_on(&mut h, Role::Button, "Cerca comandi (");
        let name = Lang::It.t(&format!("cmd.{cmd}")).to_owned();
        h.event(Event::Text(name.clone()));
        settle(&mut h);
        tap_on(&mut h, Role::Button, &name);
        arrives(&mut h, cmd, cmd);
    }
}

/// Opens `cmd` with its download failed, then taps Retry and lets it arrive.
fn retried(h: &mut Harness<'static, State>, cmd: &'static str) {
    app(h).close_panel();
    settle(h);
    MODULE.set(Status::Failed);
    app(h).open_command(cmd);
    settle(h);
    assert!(said(h, Lang::It.t("officina.loadFailed")), "{cmd}: no failure text");
    assert_focus_on(h, Lang::It.t("parts.retry"), cmd);
    assert_focus_in_view(h, cmd);
    tap_on(h, Role::Button, Lang::It.t("parts.retry"));
    // On the web the tap starts the download anew.
    MODULE.set(Status::Loading);
    settle(h);
    arrives(h, cmd, cmd);
}

#[test]
fn a_failed_download_offers_retry_in_view_in_every_workshop_panel() {
    let mut h = phone();
    for cmd in WORKSHOP {
        retried(&mut h, cmd);
    }
}

/// In a browser nothing may be drawn between Try again and the arrival.
#[test]
fn a_panel_that_arrives_at_once_after_retry_keeps_the_keyboard() {
    let mut h = phone();
    app(&mut h).close_panel();
    settle(&mut h);
    MODULE.set(Status::Failed);
    app(&mut h).open_command("frame_bag");
    settle(&mut h);
    assert_focus_on(&h, Lang::It.t("parts.retry"), "frame_bag");
    MODULE.set(Status::Ready);
    settle(&mut h);
    assert_focus_on(&h, "Chiudi (Esc)", "frame_bag");
}

#[test]
fn a_workshop_panel_refuses_a_value_after_retry_as_the_others_do() {
    let mut h = phone();
    retried(&mut h, "cut_list");
    let apply = Lang::It.t("apply");
    // The sentence is the panel's own: the drawings' wording need not be here.
    TEXTS.set(Status::Loading);
    let index = app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == "tilt").expect("tilt");
    app(&mut h).panel_mut().unwrap().draft[index] = "999".into();
    settle(&mut h);
    tap_on(&mut h, Role::Button, apply);
    let refused = Lang::It.t("shop.invalidFixture");
    assert_eq!(app(&mut h).panel().and_then(|p| p.error.clone()).as_deref(), Some(refused));
    assert!(!app(&mut h).panel().unwrap().wording_due());
    assert_eq!(h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(refused)).count(), 1);
    let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert_eq!(marked.len(), 1, "one marked field: {marked:?}");
    assert!(SCREEN.contains_rect(marked[0].shrink(1.0)), "marked field off the screen: {:?}", marked[0]);
    assert_focus_in_view(&h, "refused");
}

#[test]
fn a_grey_workshop_button_says_why_under_it() {
    let mut h = phone();
    retried(&mut h, "cnc");
    let why = Lang::It.t("officina.needProfile");
    let calculate = h
        .query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(Lang::It.t("cnc.calculate")))
        .next()
        .expect("calculate");
    assert!(calculate.accesskit_node().is_disabled());
    let button = calculate.rect();
    let reason = h.query_all_by(|n| n.value().as_deref() == Some(why) && n.bounding_box().is_some()).next().expect("reason").rect();
    assert!(reason.top() >= button.bottom() && reason.top() - button.bottom() < 24.0, "{reason:?} under {button:?}");
}

/// Every view where the module is here and only its texts can fail: the joint
/// sheet, the Joints panel, the tube procurement file and Project checks.
fn weight_views(h: &mut Harness<'static, State>, view: &'static str) {
    match view {
        "sheet" => {
            app(h).open_command("cut_list");
            app(h).form_select("view", "joints".into());
        }
        cmd => app(h).open_command(cmd),
    }
}

/// A TIG frame with a carbon head tube on a phone, module here, texts on the way.
fn carbon_phone() -> Harness<'static, State> {
    let mut h = phone();
    MODULE.set(Status::Ready);
    let mut doc = app(&mut h).doc().document.clone();
    doc["geometry"]["joining"] = serde_json::json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = serde_json::json!({"head_tube": "carbon"});
    assert!(app(&mut h).load(doc, None, "opened", true));
    settle(&mut h);
    h
}

#[test]
fn late_weight_texts_are_announced_and_keep_the_keyboard() {
    let line = Lang::It.t("mass.failed");
    let retry = Lang::It.t("parts.retry");
    let mut h = carbon_phone();
    for view in ["sheet", "joints", "export_bom", "project_checks"] {
        for immediate in [false, true] {
            let what = format!("{view} immediate={immediate}");
            app(&mut h).close_panel();
            settle(&mut h);
            TEXTS.set(Status::Loading);
            weight_views(&mut h, view);
            settle(&mut h);
            TEXTS.set(Status::Failed);
            settle(&mut h);
            // The same sentence a second time carries an invisible mark, to be heard again.
            let alerts =
                h.query_all_by(|n| n.role() == Role::Alert && n.label().is_some_and(|l| l.trim_end_matches('\u{200b}') == line)).count();
            assert_eq!(alerts, 1, "{what}: announcement");
            assert_focus_on(&h, retry, &what);
            assert_focus_in_view(&h, &what);
            let drawn =
                h.query_all_by(|n| n.role() == Role::Label && n.value().as_deref() == Some(line) && n.bounding_box().is_some()).count();
            assert!(drawn <= 1, "{what}: the reason shows {drawn} times");
            assert!(app(&mut h).form().is_some_and(|f| f.fields.len() > 1), "{what}: the panel was emptied");
            h.key_press(egui::Key::Enter);
            if !immediate {
                TEXTS.set(Status::Loading);
                settle(&mut h);
                assert_focus_on(&h, "Chiudi (Esc)", &what);
            }
            TEXTS.set(Status::Ready);
            settle(&mut h);
            assert_focus_on(&h, "Chiudi (Esc)", &what);
        }
    }
}

/// A desktop with a TIG frame and a carbon head tube, so the drawings show.
fn carbon_desktop() -> Harness<'static, State> {
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_max_steps(12).build_ui_state(
        |ui, app: &mut State| {
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui)
        },
        None,
    );
    h.step();
    app(&mut h).new_from_starter("road");
    let mut doc = app(&mut h).doc().document.clone();
    doc["geometry"]["joining"] = serde_json::json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = serde_json::json!({"head_tube": "carbon"});
    // Raw catalogue stock: a tube with a weight outside the report.
    doc["geometry"]["top_tube"]["code"] = serde_json::json!("SLFG11600");
    assert!(app(&mut h).load(doc, None, "opened", true));
    settle(&mut h);
    h
}

/// How often `text` is drawn (the spoken announcement aside).
fn drawn<S>(h: &Harness<'_, S>, text: &str) -> usize {
    h.query_all_by(|n| {
        !matches!(n.role(), Role::Alert | Role::Status)
            && n.bounding_box().is_some()
            && (n.label().is_some_and(|l| l.contains(text)) || n.value().is_some_and(|v| v.contains(text)))
    })
    .count()
}

fn retries<S>(h: &Harness<'_, S>) -> usize {
    let retry = Lang::It.t("parts.retry");
    h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(retry)).count()
}

/// The reason once and one Retry with the keyboard, however the weights fail.
fn says_it_once(h: &mut Harness<'static, State>, open: &dyn Fn(&mut Harness<'static, State>), module: bool, what: &str) {
    for state in [Status::Loading, Status::Failed] {
        let what = format!("{what} module={module} {}", state == Status::Failed);
        app(h).close_panel();
        settle(h);
        MODULE.set(if module { state } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { state });
        open(h);
        settle(h);
        let failed = state == Status::Failed;
        let line = Lang::It.t(if failed { "mass.failed" } else { "mass.loading" });
        assert_eq!(drawn(h, line), 1, "{what}: the reason");
        assert_eq!(retries(h), usize::from(failed), "{what}: Retry buttons");
        if failed {
            assert_focus_on(h, Lang::It.t("parts.retry"), &what);
        }
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        settle(h);
        assert_eq!((drawn(h, line), retries(h)), (0, 0), "{what}: restored");
    }
}

#[test]
fn the_section_inspector_says_once_why_its_weight_waits() {
    let mut h = carbon_desktop();
    // A tube of the weight report, and one with only the words to wait for.
    for tube in ["head_tube", "top_tube"] {
        for module in [false, true] {
            says_it_once(&mut h, &|h| app(h).open_tube(tube), module, tube);
        }
    }
    TEXTS.set(Status::Failed);
    app(&mut h).open_tube("head_tube");
    settle(&mut h);
    assert_eq!((drawn(&h, "Massa") > 0, drawn(&h, "Masse")), (true, 0), "the singular label");
}

#[test]
fn the_joints_panel_has_one_retry() {
    let mut h = carbon_desktop();
    for module in [false, true] {
        says_it_once(&mut h, &|h| app(h).open_command("joints"), module, "joints");
    }
}

#[test]
fn the_cut_list_detail_says_once_why_its_weight_waits() {
    let mut h = carbon_desktop();
    app(&mut h).set_workspace(1);
    settle(&mut h);
    let open = |h: &mut Harness<'static, State>| {
        app(h).open_command("cut_list");
        app(h).form_select("view", "cutlist".into());
        app(h).form_select("member", "head_tube".into());
    };
    says_it_once(&mut h, &open, false, "cut list");
}

#[test]
fn the_sizes_menu_retry_has_the_keyboard_and_the_shared_ring() {
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    for module in [false, true] {
        let mut h = Harness::builder().with_size(egui::vec2(320.0, 700.0)).with_max_steps(12).build_ui_state(
            |ui, app: &mut State| {
                let app = app.get_or_insert_with(|| {
                    let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    app.new_from_starter("metal_endurance_road_m");
                    let run = |v: serde_json::Value, app: &BikeCraftApp| bikecraft_core::size_run::run(&v, app.engine.resources()).unwrap();
                    let preview = run(serde_json::json!({"action":"preview","document":app.doc().document}), &app);
                    let request = serde_json::json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]});
                    let mut result = run(request, &app);
                    app.commit(result["document"].take(), "size_run", "");
                    app.doc_mut().sheet.selected_sizes = vec![-2];
                    app
                });
                crate::family_files::menu(app, ui);
            },
            None,
        );
        h.step();
        let header = h.get_by_label(Lang::It.t("run.files")).rect().center();
        tap(&mut h, header);
        MODULE.set(if module { Status::Loading } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { Status::Loading });
        settle(&mut h);
        MODULE.set(if module { Status::Failed } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { Status::Failed });
        settle(&mut h);
        let retry = Lang::It.t("parts.retry");
        assert_eq!((drawn(&h, Lang::It.t("mass.failed")), retries(&h)), (1, 1), "module={module}");
        assert_focus_on(&h, retry, &format!("sizes module={module}"));
        let button = h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(retry)).next().unwrap().rect();
        let ringed = h.output().shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.rect.contains_rect(button) && r.rect.width() < button.width() + 8.0)
        });
        assert!(ringed, "module={module}: no focus ring around {button:?}");
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        settle(&mut h);
        assert_eq!(retries(&h), 0, "module={module}");
    }
}

/// The road sample with `joining` and `materials`, its Joints panel open.
fn joints_with(joining: serde_json::Value, materials: serde_json::Value) -> Harness<'static, State> {
    let mut h = carbon_desktop();
    let mut doc = app(&mut h).doc().document.clone();
    doc["geometry"]["joining"] = joining;
    doc["geometry"]["member_materials"] = materials;
    let what = format!("{} {}", doc["geometry"]["joining"], doc["geometry"]["member_materials"]);
    assert!(app(&mut h).load(doc, None, "opened", true), "{what}");
    app(&mut h).open_command("joints");
    settle(&mut h);
    h
}

#[test]
fn every_refused_joining_edit_says_why() {
    use serde_json::json;
    let tig = json!({"default": {"method": "tig"}});
    let top = |setting: serde_json::Value| json!({"default": {"method": "tig"}, "joints": {"top_head": setting}});
    // What is done, the document before it, and the words the refusal must use.
    let cases: [(&str, &str, serde_json::Value, serde_json::Value, &[&str]); 7] = [
        ("d.filler_alloy", "er4043", tig.clone(), json!({}), &["AWS A5.10 ER4043 non va bene per", "Acciaio"]),
        ("frame_method", "tig", json!({}), json!({"head_tube": "aluminium"}), &["metalli diversi", "Alluminio, Acciaio"]),
        ("frame_method", "tig", json!({}), json!({"head_tube": "carbon"}), &["TIG", "Carbonio"]),
        ("d.fillet_radius_mm", "99", tig.clone(), json!({}), &["Predefinito", "usa un valore tra 0 mm e 6 mm"]),
        ("frame_method", "fillet_brazed", top(json!({"filler_alloy": "er70s_2"})), json!({}), &["AWS A5.18 ER70S-2 non si usa con"]),
        ("frame_method", "", top(json!({"fillet_radius_mm": 4.0})), json!({}), &["Scegli prima un metodo"]),
        ("frame_method", "bonded", top(json!({"fillet_radius_mm": 4.0})), json!({}), &["non si usa con", "Congiunzioni incollate"]),
    ];
    for (key, value, joining, materials, words) in cases {
        let mut h = joints_with(joining, materials);
        let before = app(&mut h).doc().document.clone();
        if key == "frame_method" {
            app(&mut h).form_instant(key, value);
        } else {
            let p = app(&mut h).panel_mut().unwrap();
            let i = p.draft_keys.iter().position(|k| k == key).expect(key);
            p.draft[i] = value.into();
            app(&mut h).apply_panel();
        }
        settle(&mut h);
        let said = app(&mut h).panel().unwrap().error.clone().unwrap_or_default();
        for word in words {
            assert!(said.contains(word), "{key}={value}: {word:?} not in {said:?}");
        }
        assert_eq!(app(&mut h).doc().document, before, "{key}={value}: saved file");
        if key != "frame_method" {
            let p = app(&mut h).panel().unwrap();
            let i = p.draft_keys.iter().position(|k| k == key).unwrap();
            assert_eq!(p.draft[i], value, "the choice stays in the panel");
        }
    }
}

/// F-R19-02: the table of every joint names a filler by its classification.
#[test]
fn the_joints_table_names_the_filler_as_the_picker_does() {
    let mut h = joints_with(serde_json::json!({"default": {"method": "tig", "filler_alloy": "er70s_2"}}), serde_json::json!({}));
    let form = app(&mut h).form().unwrap();
    let cells: Vec<&String> =
        form.fields.iter().filter_map(|f| match &f.kind { crate::forms::Kind::Table { rows, .. } => Some(rows), _ => None }).flatten().flatten().collect();
    assert!(cells.iter().any(|c| c.contains("AWS A5.18 ER70S-2")) && !cells.iter().any(|c| c.contains("er70s")), "{cells:?}");
}

/// A box or a list changed as a person does it: nothing is applied.
fn put_draft(h: &mut Harness<'static, State>, key: &str, value: &str) {
    let p = app(h).panel().unwrap();
    let mut draft = p.draft.clone();
    draft[p.draft_keys.iter().position(|k| k == key).unwrap_or_else(|| panic!("no {key} in {}: {:?}", p.cmd, p.draft_keys))] = value.into();
    app(h).typed(draft);
    settle(h);
}

fn refused(h: &mut Harness<'static, State>) -> Option<String> {
    app(h).apply_panel();
    settle(h);
    app(h).panel().unwrap().error.clone()
}

/// The refusals batch's rules on the panels that take a weight's inputs.
#[test]
fn a_refusal_is_marked_kept_and_cleared_on_the_joints_and_material_panels() {
    for lang in [Lang::It, Lang::De] {
        let tig = serde_json::json!({"default": {"method": "tig"}});
        // A measure out of its limits: its box is marked. A list takes the refusal
        // away, and the next press says it again while it is still true.
        let mut h = joints_with(tig, serde_json::json!({}));
        app(&mut h).settings.lang = lang;
        settle(&mut h);
        let label = |key: &str| lang.t(key).to_owned();
        put_draft(&mut h, "d.fillet_radius_mm", "99");
        let said = refused(&mut h).expect("99 mm accepted");
        assert!(said.contains(&label("joints.weld")) && said.contains("6 mm"), "{lang:?}: {said:?}");
        let p = app(&mut h).panel().unwrap();
        let marked = p.error_field.map(|i| p.draft_keys[i].clone());
        assert_eq!(marked.as_deref(), Some("d.fillet_radius_mm"), "{lang:?}");
        put_draft(&mut h, "d.filler_alloy", "er80s_d2");
        assert_eq!(app(&mut h).panel().unwrap().error, None, "{lang:?}: a list changed");
        assert_eq!(refused(&mut h).as_deref(), Some(said.as_str()), "{lang:?}: still refused");
        // A new method takes the box away, and the refusal with it.
        app(&mut h).form_instant("frame_method", "bonded");
        settle(&mut h);
        assert_eq!(app(&mut h).panel().unwrap().error, None, "{lang:?}: moot");

        // A filler that misses the metal: gone once the list is put back.
        let mut h = joints_with(serde_json::json!({"default": {"method": "tig"}}), serde_json::json!({}));
        app(&mut h).settings.lang = lang;
        settle(&mut h);
        put_draft(&mut h, "d.filler_alloy", "er4043");
        let said = refused(&mut h).expect("er4043 accepted on steel");
        assert!(said.contains("AWS A5.10 ER4043") && said.contains(&label("diagram.mass.material.steel")), "{lang:?}: {said:?}");
        put_draft(&mut h, "d.filler_alloy", "er70s_2");
        assert_eq!(app(&mut h).panel().unwrap().error, None, "{lang:?}: put back");

        // A material the joints cannot take: gone at any list, said again at the press
        // until its own list is put back.
        app(&mut h).close_panel();
        app(&mut h).open_command("material");
        settle(&mut h);
        put_draft(&mut h, "mat.top_tube", "carbon");
        let said = refused(&mut h).expect("carbon accepted on TIG");
        assert_ne!(said, lang.t("refusal.fallback"), "{lang:?}");
        assert!(said.contains(&label("joints.method.tig")), "{lang:?}: {said:?}");
        put_draft(&mut h, "mat.down_tube", "steel");
        assert_eq!(app(&mut h).panel().unwrap().error, None, "{lang:?}: another tube changed");
        assert_eq!(refused(&mut h).as_deref(), Some(said.as_str()), "{lang:?}: still refused");
        put_draft(&mut h, "mat.top_tube", "");
        assert_eq!(app(&mut h).panel().unwrap().error, None, "{lang:?}: put back");
        assert_ne!(refused(&mut h), Some(said), "{lang:?}: not back once mended");
    }
}

#[test]
fn a_refusal_without_its_texts_stays_general() {
    let mut h = joints_with(serde_json::json!({"default": {"method": "tig"}}), serde_json::json!({}));
    TEXTS.set(Status::Loading);
    let p = app(&mut h).panel_mut().unwrap();
    let i = p.draft_keys.iter().position(|k| k == "d.filler_alloy").unwrap();
    p.draft[i] = "er4043".into();
    app(&mut h).apply_panel();
    assert_eq!(app(&mut h).panel().unwrap().error.as_deref(), Some(Lang::It.t("refusal.fallback")));
    TEXTS.set(Status::Ready);
}

/// The Sizes menu on its own, its size not ticked yet.
fn sizes_menu() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(egui::vec2(320.0, 700.0)).with_max_steps(12).build_ui_state(
        |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                app.new_from_starter("metal_endurance_road_m");
                let run = |v: serde_json::Value, app: &BikeCraftApp| bikecraft_core::size_run::run(&v, app.engine.resources()).unwrap();
                let preview = run(serde_json::json!({"action":"preview","document":app.doc().document}), &app);
                let request = serde_json::json!({"action":"apply","document":app.doc().document,"expected":preview["expected"]});
                let mut result = run(request, &app);
                app.commit(result["document"].take(), "size_run", "");
                app
            });
            crate::family_files::menu(app, ui);
        },
        None,
    );
    h.step();
    let header = h.get_by_label(Lang::It.t("run.files")).rect().center();
    tap(&mut h, header);
    h
}

fn ringed_retry(h: &Harness<'static, State>, what: &str) {
    let retry = Lang::It.t("parts.retry");
    assert_focus_on(h, retry, what);
    let button = h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(retry)).next().unwrap().rect();
    let ringed = h.output().shapes.iter().any(|s| {
        matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.rect.contains_rect(button) && r.rect.width() < button.width() + 8.0)
    });
    assert!(ringed, "{what}: no ring around {button:?}");
}

#[test]
fn a_size_ticked_after_the_failure_keeps_the_keyboard_and_tab_reaches_retry() {
    for module in [false, true] {
        MODULE.set(if module { Status::Failed } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { Status::Failed });
        let mut h = sizes_menu();
        let size = h.query_all_by(|n| n.role() == Role::CheckBox).next().unwrap().rect().center();
        tap(&mut h, size);
        let on_box = h.query_all_by(|n| n.is_focused() && n.role() == Role::CheckBox).count();
        assert_eq!(on_box, 1, "module={module}: the keyboard stays on the tick box");
        let retry = Lang::It.t("parts.retry");
        for _ in 0..8 {
            h.key_press(egui::Key::Tab);
            h.run_steps(2);
            if h.query_all_by(|n| n.is_focused() && n.label().as_deref() == Some(retry)).count() == 1 {
                break;
            }
        }
        ringed_retry(&h, &format!("present module={module}"));
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert_eq!(retries(&h), 0, "module={module}");
    }
}

#[test]
fn a_wait_that_fails_on_screen_hands_retry_the_keyboard() {
    for module in [false, true] {
        MODULE.set(if module { Status::Loading } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { Status::Loading });
        let mut h = sizes_menu();
        let size = h.query_all_by(|n| n.role() == Role::CheckBox).next().unwrap().rect().center();
        tap(&mut h, size);
        MODULE.set(if module { Status::Failed } else { Status::Ready });
        TEXTS.set(if module { Status::Ready } else { Status::Failed });
        settle(&mut h);
        ringed_retry(&h, &format!("live module={module}"));
    }
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
}

/// Retry, a refusal's line and a grey button's reason stay on a small phone, at
/// the normal and the largest text size.
#[test]
fn retry_refusal_and_reason_lines_fit_small_phones() {
    for (size, scale) in [(egui::vec2(320.0, 568.0), 1.0), (egui::vec2(320.0, 568.0), 1.5), (egui::vec2(390.0, 844.0), 1.0), (egui::vec2(390.0, 844.0), 1.5)] {
        for lang in Lang::ALL {
            let at = format!("{size:?} x{scale} {lang:?}");
            let mut h = phone();
            app(&mut h).settings.lang = lang;
            app(&mut h).settings.ui_scale = scale;
            settle(&mut h);
            h.set_size(size / scale);
            settle(&mut h);
            let screen = h.ctx.content_rect().expand(0.5);
            let fits = |rect: Option<Rect>, what: &str| {
                let rect = rect.unwrap_or_else(|| panic!("{at}: no {what}"));
                assert!(screen.contains_rect(rect), "{at}: {what} off the screen: {rect:?}");
            };
            let line = |h: &Harness<'static, State>, text: &str| {
                h.query_all_by(|n| (n.label().as_deref() == Some(text) || n.value().as_deref() == Some(text)) && n.bounding_box().is_some())
                    .next()
                    .map(|n| n.rect())
            };
            for cmd in ["cut_list", "cnc"] {
                app(&mut h).close_panel();
                settle(&mut h);
                MODULE.set(Status::Failed);
                app(&mut h).open_command(cmd);
                settle(&mut h);
                fits(line(&h, lang.t("officina.loadFailed")), "failure line");
                fits(find(&h, Role::Button, lang.t("parts.retry")), "Retry");
                MODULE.set(Status::Ready);
                settle(&mut h);
                // What is under the fold has to be whole once scrolled to.
                let scroll = |h: &mut Harness<'static, State>| {
                    h.event(Event::PointerMoved(screen.lerp_inside(egui::vec2(0.5, 0.45))));
                    let delta = egui::vec2(0.0, -300.0);
                    let unit = egui::MouseWheelUnit::Point;
                    h.event(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() });
                    h.run_steps(20);
                };
                if cmd == "cnc" {
                    scroll(&mut h);
                    fits(line(&h, lang.t("officina.needProfile")), "reason under Calculate");
                } else {
                    let index = app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == "tilt").expect("tilt");
                    app(&mut h).panel_mut().unwrap().draft[index] = "999".into();
                    settle(&mut h);
                    assert!(!app(&mut h).apply_panel(), "{at}: accepted");
                    settle(&mut h);
                    fits(line(&h, lang.t("shop.invalidFixture")), "refusal line");
                }
            }
        }
    }
}
