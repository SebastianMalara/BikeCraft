//! The joint sheet and the files that carry its notes, opened before the tube
//! weight texts have arrived.
use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{Status, BASE_LATE, KEPT, MODULE, RETRIES, TEXTS};
use crate::forms::{esporta, officina, Kind};
use crate::i18n::Lang;
use crate::io::Action;
use crate::settings::Settings;
use serde_json::{json, Value};

/// A TIG frame with a carbon head tube: material notes and withheld fillers.
fn app() -> BikeCraftApp {
    let mut doc: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/core_contract/v1/bridge_miters.json")).unwrap();
    doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
    doc["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    assert!(a.load(doc, None, "opened", true));
    a
}

fn joints(a: &mut BikeCraftApp) -> crate::forms::Form {
    a.open_command("cut_list");
    a.form_select("view", "joints".into());
    a.form().unwrap()
}

#[test]
fn joint_sheet_and_procurement_file_wait_for_the_weight_texts() {
    MODULE.set(Status::Ready);
    for (state, key) in [(Status::Loading, "mass.loading"), (Status::Failed, "mass.failed")] {
        TEXTS.set(state);
        let line = Lang::It.t(key);
        let mut a = app();
        let form = joints(&mut a);
        let Some(Kind::Table { rows, .. }) = form.field("joints.rows").map(|f| &f.kind) else { panic!("no joint table") };
        assert!(rows.len() > 4, "geometry and settings stay usable: {rows:?}");
        assert!(!form.notes.iter().any(|n| n.contains("cannot join")), "{key}: {:?}", form.notes);
        let pdf = form.field("pdf").unwrap();
        assert_eq!((pdf.enabled, pdf.hint.as_deref()), (false, Some(line)), "{key}");
        assert_eq!(form.field("parts.retry").is_some(), state == Status::Failed, "{key}");
        assert_eq!(officina::export(&mut a, "pdf").err().as_deref(), Some(line), "{key}");

        a.open_command("export_bom");
        let form = a.form().unwrap();
        let download = form.field("download_tubes").unwrap();
        assert_eq!((download.enabled, download.hint.as_deref()), (false, Some(line)), "{key}");
        assert_eq!(esporta::export(&a, "download_tubes").err().as_deref(), Some(line), "{key}");
    }
    TEXTS.set(Status::Ready);
    let mut a = app();
    let form = joints(&mut a);
    let pdf = form.field("pdf").unwrap();
    assert_eq!((pdf.enabled, pdf.hint.as_deref()), (true, None));
    assert!(officina::export(&mut a, "pdf").unwrap().is_some());
}

#[test]
fn joints_panel_never_prints_the_core_sentence_while_the_texts_are_late() {
    MODULE.set(Status::Ready);
    for state in [Status::Loading, Status::Failed] {
        TEXTS.set(state);
        let mut a = app();
        a.open_command("joints");
        let form = a.form().unwrap();
        assert!(!form.notes.iter().any(|n| n.contains("cannot join") || n.contains("top_head")), "{:?}", form.notes);
        let general = format!("⚠ {}", Lang::It.t("joints.materialWarnings"));
        assert!(form.notes.contains(&general), "{:?}", form.notes);
        assert_eq!(form.field("parts.retry").is_some(), state == Status::Failed);
    }
    TEXTS.set(Status::Ready);
}

/// A file with nothing chosen and no weight in it asks for no weights.
#[test]
fn an_unchosen_procurement_file_does_not_ask_for_the_weights() {
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Failed);
    let mut a = app();
    let mut doc = a.doc().document.clone();
    doc["geometry"].as_object_mut().unwrap().remove("member_materials");
    assert!(a.load(doc, None, "opened", true));
    a.open_command("export_bom");
    let form = a.form().unwrap();
    assert!(form.field("download_tubes").unwrap().enabled);
    assert!(form.deferred.is_none());
    TEXTS.set(Status::Ready);
}

/// The material rows of the Materiale panel wait for the same module, offer
/// Retry after a failure and leave the profile pickers usable meanwhile.
#[test]
fn the_material_rows_hold_until_the_texts_arrive() {
    MODULE.set(Status::Ready);
    for (state, key) in [(Status::Loading, "mass.loading"), (Status::Failed, "mass.failed")] {
        TEXTS.set(state);
        let mut a = app();
        a.open_command("material");
        let form = a.form().unwrap();
        assert!(form.field("mm.head_tube").is_none(), "{key}");
        assert!(form.field("mat.top_tube").is_some(), "{key}");
        assert!(form.notes.iter().any(|n| n == Lang::It.t(key)), "{key}: {:?}", form.notes);
        assert_eq!(form.field("parts.retry").is_some(), state == Status::Failed, "{key}");
    }
    TEXTS.set(Status::Ready);
    let mut a = app();
    a.open_command("material");
    assert!(a.form().unwrap().field("mm.head_tube").is_some());
}

/// A stay's material conflict has no diagnostic of its own: Project checks
/// still says it is waiting, and offers Retry after a failure.
#[test]
fn project_checks_hold_a_material_conflict_until_the_texts_arrive() {
    MODULE.set(Status::Ready);
    for (state, key) in [(Status::Loading, "mass.loading"), (Status::Failed, "mass.failed")] {
        TEXTS.set(state);
        let mut a = app();
        let mut doc = a.doc().document.clone();
        doc["geometry"]["joining"] = json!({"joints": {"top_head": {"method": "bonded"}}});
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425", "source": "columbus-2023-bent-stays p. 28", "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        assert!(a.load(doc, None, "opened", true));
        a.open_command("project_checks");
        let form = a.form().unwrap();
        let Some(Kind::Table { rows, .. }) = form.field("findings").map(|f| &f.kind) else { panic!("no findings") };
        assert!(rows.iter().any(|r| r[0] == Lang::It.t(key)), "{key}: {rows:?}");
        assert_eq!(form.field("parts.retry").is_some(), state == Status::Failed, "{key}");
    }
    TEXTS.set(Status::Ready);
}

/// Retry on the open panel, after the module or its texts failed, keeps the
/// rows and a choice not yet applied.
#[test]
fn retry_on_the_same_panel_brings_the_material_rows_back() {
    for module in [true, false] {
        let fail = |status| if module { MODULE.set(status) } else { TEXTS.set(status) };
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        let mut a = app();
        a.open_command("material");
        let index = |a: &BikeCraftApp, key: &str| a.form().unwrap().fields.iter().position(|f| f.key == key);
        let i = index(&a, "mat.down_tube").unwrap();
        a.panel_mut().unwrap().draft[i] = "steel".into();
        // Rows once shown stay through a failure, with Retry under them.
        fail(Status::Failed);
        assert!(index(&a, "mm.head_tube").is_some());
        let before = RETRIES.get();
        a.form_action("parts.retry");
        assert_eq!(RETRIES.get(), before + 1, "module {module}");
        fail(Status::Ready);
        assert!(index(&a, "mm.head_tube").is_some());
        let i = index(&a, "mat.down_tube").unwrap();
        assert_eq!(a.panel().unwrap().draft[i], "steel", "module {module}");
    }
}

/// The rows that arrive late go above what the person is reading: the first row
/// in view stays where it is, and the focus with it.
#[test]
fn late_material_rows_do_not_move_the_row_in_view() {
    use egui_kittest::{kittest::Queryable as _, Harness};
    // At the top of a phone, and on the front table of a low one (keyboard open).
    for (height, scroll) in [(844.0, 0.0), (540.0, -340.0)] {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Loading);
        let mut h = Harness::builder().with_size(egui::vec2(390.0, height)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| {
                    let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    let mut fresh = app();
                    let doc = fresh.doc_mut().document.clone();
                    assert!(a.load(doc, None, "opened", true));
                    a.open_command("material");
                    a
                })
                .ui(ui)
            },
            None,
        );
        for _ in 0..6 {
            h.step();
        }
        let picker = |h: &Harness<'_, Option<BikeCraftApp>>| h.query_all_by_role(egui::Role::ComboBox).find(|n| n.is_focused()).map(|n| n.rect());
        let first = Lang::It.t("tube.role.top_tube");
        let over = h.query_all_by_label(first).next().unwrap().rect().center();
        if scroll == 0.0 {
            h.query_all_by_role(egui::Role::ComboBox).find(|n| n.rect().min.y > 150.0).expect("a picker").focus();
        }
        h.hover_at(over);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, scroll),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        for _ in 0..8 {
            h.step();
        }
        let seen = if scroll == 0.0 { first } else { Lang::It.t("tube.member") };
        let row = |h: &Harness<'_, Option<BikeCraftApp>>| h.query_all_by_label(seen).next().map(|n| n.rect().min.y);
        let before = (row(&h).expect("the row is there"), picker(&h));
        TEXTS.set(Status::Ready);
        for _ in 0..8 {
            h.step();
        }
        assert!(h.state().as_ref().unwrap().form().unwrap().field("mm.head_tube").is_some());
        let after = (row(&h).unwrap(), picker(&h));
        assert!((after.0 - before.0).abs() < 1.0, "scroll {scroll}: the row moved from {} to {}", before.0, after.0);
        assert_eq!(after.1, before.1, "scroll {scroll}: focus");
    }
}

/// A choice on a rear row is still there, and still read as not applied, while its
/// texts are waited for, fail, are retried and arrive.
#[test]
fn a_pick_on_a_rear_row_outlives_its_texts_going_away() {
    use egui_kittest::Harness;
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    let mut h = Harness::builder().with_size(egui::vec2(390.0, 844.0)).with_max_steps(12).build_ui_state(
        |ui, a: &mut Option<BikeCraftApp>| {
            a.get_or_insert_with(|| {
                let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                let mut fresh = app();
                assert!(a.load(fresh.doc_mut().document.clone(), None, "opened", true));
                a.open_command("material");
                a
            })
            .ui(ui)
        },
        None,
    );
    let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..6).for_each(|_| h.step());
    steps(&mut h);
    let form = |h: &Harness<'_, Option<BikeCraftApp>>| h.state().as_ref().unwrap().form().unwrap();
    let key = form(&h).fields.iter().map(|f| f.key.clone()).find(|k| k.starts_with("mm.pair.")).expect("a rear pair");
    let index = |h: &Harness<'_, Option<BikeCraftApp>>| form(h).fields.iter().position(|f| f.key == key).unwrap();
    let (i, saved) = (index(&h), form(&h).field(&key).unwrap().hint.clone());
    h.state_mut().as_mut().unwrap().panel_mut().unwrap().draft[i] = "carbon".into();
    steps(&mut h);
    h.hover_at(egui::pos2(200.0, 450.0));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -200.0),
        modifiers: Default::default(),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    steps(&mut h);
    let recalc = Lang::It.t("diagram.mass.recalc");
    for status in [Status::Loading, Status::Failed] {
        TEXTS.set(status);
        steps(&mut h);
        assert!(form(&h).field(&key).is_some());
    }
    h.state_mut().as_mut().unwrap().form_action("parts.retry");
    TEXTS.set(Status::Loading);
    steps(&mut h);
    TEXTS.set(Status::Ready);
    // Read before the panel has refitted its draft, and after.
    for refit in [false, true] {
        if refit {
            steps(&mut h);
            let i = index(&h);
            assert_eq!(h.state().as_ref().unwrap().panel().unwrap().draft[i], "carbon", "{saved:?}");
        }
        let hint = form(&h).field(&key).unwrap().hint.clone().unwrap();
        assert!(hint.starts_with(recalc), "refit {refit}: {hint}");
        let others = form(&h).fields.iter().filter(|f| f.key != key).filter_map(|f| f.hint.clone()).filter(|h| h.starts_with(recalc)).count();
        assert!(others <= 1, "only the chosen row (and the sum) waits: {others}");
    }
}

/// A front picker in focus stays where it is while the rows are waited for, fail,
/// are retried and arrive; the warning about plain tubes is there all along.
#[test]
fn a_front_picker_in_focus_does_not_move_when_the_texts_arrive() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    // On a low one the picker sits at the end of the list, with Retry under it.
    for (member, height) in [("down_tube", 844.0), ("seat_tube", 844.0), ("seat_tube", 540.0)] {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Loading);
        let mut h = Harness::builder().with_size(egui::vec2(390.0, height)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| {
                    let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    let mut fresh = app();
                    assert!(a.load(fresh.doc_mut().document.clone(), None, "opened", true));
                    a.open_command("material");
                    a
                })
                .ui(ui)
            },
            None,
        );
        let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..8).for_each(|_| h.step());
        steps(&mut h);
        let label = h.state().as_ref().unwrap().form().unwrap().field(&format!("mat.{member}")).unwrap().label.clone();
        let picker = |h: &Harness<'_, Option<BikeCraftApp>>| {
            h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str())).map(|n| n.rect())
        };
        h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str())).unwrap().focus();
        steps(&mut h);
        let warned = |h: &Harness<'_, Option<BikeCraftApp>>| {
            h.query_all_by_label(Lang::It.t("tube.front_replaces")).next().is_some()
        };
        let before = picker(&h).unwrap();
        for status in [Status::Failed, Status::Loading, Status::Ready] {
            TEXTS.set(status);
            steps(&mut h);
            assert_eq!(picker(&h), Some(before), "{member} {height} {status:?}: the picker moved");
            assert!(warned(&h), "{member} {height}");
            let focused = h
                .query_all_by_role(egui::Role::ComboBox)
                .find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str()))
                .is_some_and(|n| n.accesskit_node().is_focused());
            assert!(focused, "{member} {height} {status:?}: the focus left the picker");
        }
    }
    TEXTS.set(Status::Ready);
}

/// Every way a row holding a choice could leave the open panel: another language
/// whose texts are away or failed, the module, another document and back, the
/// tab switch and close questions. The row stays, in one language, with the
/// choice; only a commit, Undo or an answer that discards drops it.
#[test]
fn a_pending_rear_choice_is_never_hidden() {
    let rows = |a: &BikeCraftApp| -> Vec<(String, String, String)> {
        let fields = a.form().unwrap().fields;
        fields.iter().filter(|f| f.key.starts_with("mm.")).map(|f| (f.key.clone(), f.label.clone(), format!("{:?}", f.kind))).collect()
    };
    let chosen = |a: &BikeCraftApp, key: &str| {
        let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("the row left: {key}"));
        a.panel().unwrap().draft[i].clone()
    };
    let saved = |a: &mut BikeCraftApp| a.doc_mut().document["geometry"]["member_materials"]["chain_left"].clone();
    let open = || {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        // Italian is on screen: loaded for good.
        KEPT.set(Some(Lang::It));
        let mut a = app();
        a.open_command("material");
        let key = a.form().unwrap().fields.iter().map(|f| f.key.clone()).find(|k| k == "mm.pair.chain").expect("a rear pair");
        let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap();
        a.panel_mut().unwrap().draft[i] = "carbon".into();
        (a, key)
    };
    let cases = [
        (Lang::De, Status::Ready, Status::Loading),
        (Lang::De, Status::Ready, Status::Failed),
        (Lang::It, Status::Loading, Status::Ready),
        (Lang::It, Status::Failed, Status::Ready),
    ];
    for (lang, module, texts) in cases {
        let at = format!("{lang:?} module {module:?} texts {texts:?}");
        let away = |a: &mut BikeCraftApp| {
            a.settings.lang = lang;
            MODULE.set(module);
            TEXTS.set(texts);
            a.refresh_draft();
        };

        // The row stays as it was, in its own language, and counts as pending.
        let (mut a, key) = open();
        let shown = rows(&a);
        away(&mut a);
        assert_eq!(rows(&a), shown, "{at}");
        assert_eq!(chosen(&a, &key), "carbon", "{at}");
        let hint = a.form().unwrap().field(&key).unwrap().hint.clone().unwrap();
        assert!(hint.starts_with(Lang::It.t("diagram.mass.recalc")), "{at}: {hint}");
        assert_eq!(a.form().unwrap().field("parts.retry").is_some(), texts == Status::Failed || module == Status::Failed, "{at}");

        // Another document and back.
        let mut other = a.doc().document.clone();
        other["geometry"]["head_length"] = json!(160.0);
        assert!(a.load(other, None, "opened", true));
        assert!(a.panel().is_none(), "{at}");
        a.switch_to(0);
        assert_eq!((rows(&a), chosen(&a, &key)), (shown.clone(), "carbon".into()), "{at}: back");

        // The close button and the tab switch ask first; Cancel on the question keeps all.
        for leave in ["close", "tab"] {
            if leave == "close" {
                a.dismiss_panel();
            } else {
                a.switch_to(1);
            }
            assert_eq!(a.active, 0, "{at} {leave}");
            assert_eq!((chosen(&a, &key), saved(&mut a)), ("carbon".into(), Value::Null), "{at} {leave}");
            a.answer_pending(None);
        }

        // Done applies the choice with the row on screen.
        assert!(a.finish_panel(), "{at}: {:?}", a.panel().and_then(|p| p.error.clone()));
        assert_eq!(saved(&mut a), json!("carbon"), "{at}: Done");

        // Undo and Redo drop an unapplied choice, as they do any other, and keep the row.
        let (mut a, key) = open();
        let front = a.form().unwrap().fields.iter().position(|f| f.key == "mat.down_tube").unwrap();
        let pair = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap();
        a.panel_mut().unwrap().draft[pair] = String::new();
        a.panel_mut().unwrap().draft[front] = "steel".into();
        assert!(a.apply_panel(), "{at}");
        let pair = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap();
        a.panel_mut().unwrap().draft[pair] = "carbon".into();
        away(&mut a);
        for action in [Action::Undo, Action::Redo] {
            a.run(action, &egui::Context::default());
            assert_eq!((chosen(&a, &key), saved(&mut a)), (String::new(), Value::Null), "{at}");
            assert!(!a.panel_pending(), "{at}");
        }

        // Cancel, with the texts gone for good, throws the choice away.
        let (mut a, key) = open();
        away(&mut a);
        assert_eq!(chosen(&a, &key), "carbon", "{at}");
        a.dismiss_panel();
        a.answer_pending(Some(false));
        assert!(a.panel().is_none(), "{at}");
        assert_eq!(saved(&mut a), Value::Null, "{at}");
    }
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    KEPT.set(None);
}

/// A rear picker in use keeps the focus and its place while another language's
/// texts are waited for, fail and are retried; when they arrive the row is all in
/// the new language, with the same choice, focused and in view.
#[test]
fn a_rear_picker_in_use_follows_the_rows_into_the_new_language() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    for height in [844.0, 540.0] {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        KEPT.set(Some(Lang::It));
        let mut h = Harness::builder().with_size(egui::vec2(390.0, height)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| {
                    let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    let mut fresh = app();
                    assert!(a.load(fresh.doc_mut().document.clone(), None, "opened", true));
                    a.open_command("material");
                    a
                })
                .ui(ui)
            },
            None,
        );
        let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..8).for_each(|_| h.step());
        steps(&mut h);
        let row = |h: &Harness<'_, Option<BikeCraftApp>>| h.state().as_ref().unwrap().form().unwrap().field("mm.pair.chain").unwrap().clone();
        let italian = row(&h);
        let picker = |h: &Harness<'_, Option<BikeCraftApp>>, label: &str| {
            let node = h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label));
            node.map(|n| (n.accesskit_node().is_focused(), n.rect()))
        };
        h.query_all_by_label(&format!("{} — {}", italian.letter.unwrap(), italian.label)).next().expect("its letter").click_accesskit();
        steps(&mut h);
        let a = h.state_mut().as_mut().unwrap();
        let i = a.form().unwrap().fields.iter().position(|f| f.key == "mm.pair.chain").unwrap();
        a.panel_mut().unwrap().draft[i] = "carbon".into();
        steps(&mut h);
        assert!(picker(&h, &italian.label).unwrap().0, "{height}: the rear picker has the focus");

        // The language changes, its texts are away: the focus stays on the row.
        TEXTS.set(Status::Loading);
        h.state_mut().as_mut().unwrap().settings.lang = Lang::De;
        steps(&mut h);
        let waiting = picker(&h, &italian.label).unwrap();
        assert!(waiting.0, "{height}: waiting");
        // The front table under the rows: Retry comes in above it and goes again.
        let table = |h: &Harness<'_, Option<BikeCraftApp>>| h.query_all_by_label(Lang::De.t("tube.member")).next().expect("the table").rect().min;
        let under = table(&h);
        TEXTS.set(Status::Failed);
        steps(&mut h);
        assert_eq!(picker(&h, &italian.label), Some(waiting), "{height} failed");
        let retry = h.get_by_label(Lang::De.t("parts.retry"));
        let room = retry.rect().height();
        let failed = table(&h);
        assert!(failed.x == under.x && failed.y > under.y && failed.y - under.y < 2.0 * room, "{height}: {under:?} to {failed:?}");
        retry.click();
        h.step();
        TEXTS.set(Status::Loading);
        steps(&mut h);
        assert_eq!(picker(&h, &italian.label), Some(waiting), "{height} retrying");
        assert_eq!(table(&h), under, "{height}: table after Retry");

        TEXTS.set(Status::Ready);
        steps(&mut h);
        let german = row(&h);
        assert_ne!(german.label, italian.label);
        assert!(german.hint.unwrap().starts_with(Lang::De.t("diagram.mass.recalc")), "{height}");
        let (focused, rect) = picker(&h, &german.label).expect("the row, in German");
        assert!(focused, "{height}: focus after arrival");
        assert!((rect.min.y - waiting.1.min.y).abs() < 1.0, "{height}: moved from {} to {}", waiting.1.min.y, rect.min.y);
        let a = h.state().as_ref().unwrap();
        let i = a.form().unwrap().fields.iter().position(|f| f.key == "mm.pair.chain").unwrap();
        assert_eq!(a.panel().unwrap().draft[i], "carbon", "{height}");
    }
    TEXTS.set(Status::Ready);
    KEPT.set(None);
}

/// Retry pressed by hand, by pointer or by a screen reader, hands the focus back
/// to the picker used last, and neither it nor the table under it moves.
#[test]
fn pressing_retry_gives_the_focus_back_to_the_picker_without_a_jump() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    for (height, pointer) in [(540.0, true), (540.0, false), (844.0, true)] {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Loading);
        let mut h = Harness::builder().with_size(egui::vec2(390.0, height)).with_max_steps(12).build_ui_state(
            |ui, a: &mut Option<BikeCraftApp>| {
                a.get_or_insert_with(|| {
                    let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                    let mut fresh = app();
                    assert!(a.load(fresh.doc_mut().document.clone(), None, "opened", true));
                    a.open_command("material");
                    a
                })
                .ui(ui)
            },
            None,
        );
        let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..8).for_each(|_| h.step());
        steps(&mut h);
        let label = h.state().as_ref().unwrap().form().unwrap().field("mat.seat_tube").unwrap().label.clone();
        let picker = |h: &Harness<'_, Option<BikeCraftApp>>| {
            let node = h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str()));
            node.map(|n| (n.accesskit_node().is_focused(), n.rect())).expect("the seat tube picker")
        };
        h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str())).unwrap().focus();
        steps(&mut h);
        let before = picker(&h);
        TEXTS.set(Status::Failed);
        steps(&mut h);
        assert_eq!(picker(&h), before, "{height}: failed");
        let retry = h.get_by_label(Lang::It.t("parts.retry"));
        if pointer {
            retry.click();
        } else {
            retry.click_accesskit();
        }
        h.step();
        TEXTS.set(Status::Loading);
        steps(&mut h);
        assert_eq!(picker(&h), before, "{height} pointer {pointer}: retrying");
        TEXTS.set(Status::Ready);
        steps(&mut h);
        assert_eq!(picker(&h), before, "{height} pointer {pointer}: arrived");
    }
    TEXTS.set(Status::Ready);
}

/// A language comes in two files, its base texts and the texts that arrive with
/// the module. The rows change language when both are there, in either order, and
/// everything a row and the drawing say is in one language until then.
#[test]
fn material_rows_change_language_only_with_both_of_its_files() {
    type Rows = Vec<(String, String, String, String, Option<String>)>;
    let rows = |a: &BikeCraftApp| -> Rows {
        let fields = a.form().unwrap().fields;
        let mine = fields.iter().filter(|f| f.key.starts_with("mm."));
        mine.map(|f| (f.key.clone(), f.label.clone(), format!("{:?}", f.kind), f.value.clone(), f.hint.clone())).collect()
    };
    let ready = || {
        MODULE.set(Status::Ready);
        TEXTS.set(Status::Ready);
        BASE_LATE.set(None);
        KEPT.set(Some(Lang::It));
    };
    // A catalogue steel stay marked carbon, for the conflict line; `draft` adds a
    // choice not applied, for the words and the subtotal that wait for Apply.
    let open = |lang: Lang, draft: bool| {
        let mut a = app();
        let mut doc = a.doc().document.clone();
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425", "source": "columbus-2023-bent-stays p. 28", "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        a.settings.lang = lang;
        assert!(a.load(doc, None, "opened", true));
        a.open_command("material");
        if draft {
            let i = a.form().unwrap().fields.iter().position(|f| f.key == "mm.pair.seat").expect("the seat pair");
            a.panel_mut().unwrap().draft[i] = "carbon".into();
        }
        a
    };
    for draft in [false, true] {
        for base_first in [true, false] {
            for failed in [false, true] {
                let at = format!("draft {draft}, base first {base_first}, failed {failed}");
                ready();
                let spanish = rows(&open(Lang::Es, draft));
                let mut a = open(Lang::It, draft);
                let italian = rows(&a);
                assert!(italian.iter().any(|r| r.4.as_deref().is_some_and(|h| h.contains('⚠'))), "{at}");
                assert_ne!(italian, spanish, "{at}");

                a.settings.lang = Lang::Es;
                BASE_LATE.set(Some(Lang::Es));
                TEXTS.set(Status::Loading);
                a.refresh_draft();
                assert_eq!(rows(&a), italian, "{at}: both away");
                if failed {
                    TEXTS.set(Status::Failed);
                    assert_eq!(rows(&a), italian, "{at}: failed");
                    a.form_action("parts.retry");
                    TEXTS.set(Status::Loading);
                    assert_eq!(rows(&a), italian, "{at}: retrying");
                }
                if base_first {
                    BASE_LATE.set(None);
                } else {
                    TEXTS.set(Status::Ready);
                }
                assert_eq!(rows(&a), italian, "{at}: one file");
                assert!(a.form().unwrap().deferred.is_some(), "{at}: still waiting");
                BASE_LATE.set(None);
                TEXTS.set(Status::Ready);
                a.refresh_draft();
                assert_eq!(rows(&a), spanish, "{at}: both");
                assert!(a.form().unwrap().deferred.is_none(), "{at}");
            }
        }
    }
    // Opened with the base file still on its way: the wait is said, then the rows.
    ready();
    KEPT.set(None);
    BASE_LATE.set(Some(Lang::Es));
    let a = open(Lang::Es, false);
    assert!(rows(&a).is_empty() && a.form().unwrap().deferred.is_some());
    BASE_LATE.set(None);
    assert!(!rows(&a).is_empty());
}

/// Focus that moves to another picker in the very frame the texts arrive does not
/// scroll the list by the distance between the two.
#[test]
fn a_focus_that_moves_as_the_texts_arrive_does_not_scroll_the_list() {
    use egui_kittest::{kittest::NodeT as _, kittest::Queryable as _, Harness};
    MODULE.set(Status::Ready);
    TEXTS.set(Status::Ready);
    KEPT.set(Some(Lang::It));
    let mut h = Harness::builder().with_size(egui::vec2(390.0, 844.0)).with_max_steps(12).build_ui_state(
        |ui, a: &mut Option<BikeCraftApp>| {
            a.get_or_insert_with(|| {
                let mut a = BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false);
                let mut fresh = app();
                assert!(a.load(fresh.doc_mut().document.clone(), None, "opened", true));
                a.open_command("material");
                a
            })
            .ui(ui)
        },
        None,
    );
    let steps = |h: &mut Harness<'_, Option<BikeCraftApp>>| (0..8).for_each(|_| h.step());
    steps(&mut h);
    let field = |h: &Harness<'_, Option<BikeCraftApp>>, key: &str| h.state().as_ref().unwrap().form().unwrap().field(key).unwrap().clone();
    let rect = |h: &Harness<'_, Option<BikeCraftApp>>, key: &str| {
        let label = field(h, key).label;
        let node = h.query_all_by_role(egui::Role::ComboBox).find(|n| n.accesskit_node().label().as_deref() == Some(label.as_str()));
        node.map(|n| n.rect()).expect("its picker")
    };
    let (from, to) = ("mm.pair.seat", "mm.pair.chain");
    let badge = |h: &Harness<'_, Option<BikeCraftApp>>, key: &str| format!("{} — {}", field(h, key).letter.unwrap(), field(h, key).label);
    let mut ids = Vec::new();
    for key in [to, from] {
        let name = badge(&h, key);
        h.query_all_by_label(&name).next().expect("its letter").click_accesskit();
        steps(&mut h);
        ids.push(h.ctx.memory(|m| m.focused()).expect("the picker has the focus"));
    }
    TEXTS.set(Status::Loading);
    h.state_mut().as_mut().unwrap().settings.lang = Lang::De;
    steps(&mut h);
    let (a, b) = (rect(&h, from), rect(&h, to));
    assert!(b.min.y - a.min.y > 60.0, "two rows apart: {a:?} {b:?}");
    h.ctx.memory_mut(|m| m.request_focus(ids[0]));
    TEXTS.set(Status::Ready);
    steps(&mut h);
    let after = rect(&h, to);
    assert!((after.min.y - b.min.y).abs() < 40.0, "the list jumped: {} to {}", b.min.y, after.min.y);
    TEXTS.set(Status::Ready);
    KEPT.set(None);
}
