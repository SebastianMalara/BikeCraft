//! #199: the persistent project revision archive (Studio's Project archive) on the
//! real app frame, headless. A revision archived in one session is listed and
//! reopens in the next one, and the record keeps the previous Online Studio's
//! format. The fixture at `tests/fixtures/online-archive-v1.json` opens here,
//! and saving to that archive preserves the existing rows.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::archive::{self, KEY};
use bikecraft_egui::commands::{self, Hit};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::settings::Settings;
use bikecraft_egui::store::{Store, StoreError};
use egui::Vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::Value;

/// One browser's `localStorage`, shared by the sessions of a test (a reload).
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<BTreeMap<String, String>>>);

impl Store for Shared {
    fn get(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    fn set(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
}

type State = Option<BikeCraftApp>;

fn session(store: &Shared) -> Harness<'static, State> {
    let store = store.clone();
    let settings = Settings { lang: Lang::En, ..Default::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1650.0, 962.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), settings.clone(), false);
                app.store = Box::new(store.clone());
                app
            });
            app.ui(ui);
        },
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

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn stored(store: &Shared) -> Value {
    serde_json::from_str(&store.0.lock().unwrap()[KEY]).unwrap()
}

#[test]
fn archive_times_show_utc_on_native_studio() {
    assert_eq!(archive::shown_time("2026-12-09T08:05:03.120Z"), "2026-12-09 08:05 UTC");
}

#[test]
fn a_revision_archived_before_a_reload_reopens_after_it() {
    let store = Shared::default();
    let mut h = session(&store);
    app(&mut h).open_sample();
    settle(&mut h);
    // An edit, then the archive from the command table (search, menus, Start rail).
    let edited = {
        let a = app(&mut h);
        let reach = a.engine.normalize(a.doc().history.document()).unwrap()["geometry"]["reach"].as_f64().unwrap();
        let doc = a.engine.set_geometry(a.doc().history.document(), &[("reach", reach + 7.0)]).unwrap();
        a.commit(doc, "params", "");
        reach + 7.0
    };
    settle(&mut h);
    let ctx = h.ctx.clone();
    app(&mut h).run_command("archive", &ctx);
    settle(&mut h);
    assert!(app(&mut h).archive.is_some(), "the archive command opens its window");
    app(&mut h).archive.as_mut().unwrap().note = "reach +7, saddle back".into();
    let (row, created) = app(&mut h).archive_current().expect("archived");
    assert!(created);
    assert_eq!(row.note.as_deref(), Some("reach +7, saddle back"));
    let (_, again) = app(&mut h).archive_current().unwrap();
    assert!(!again, "archiving the same revision again keeps the stored one");
    settle(&mut h);

    // The record is the previous Online Studio's: same key, fields and id.
    let state = stored(&store);
    assert_eq!(state["next_sequence"], 2);
    let entry = &state["entries"][0];
    let keys: Vec<&str> = entry.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["sequence", "revision", "name", "name_search", "kind", "archived_at", "document", "note", "changes"]);
    let text = entry["document"].as_str().unwrap();
    assert_eq!(entry["revision"], bikecraft_host::json::sha256_hex(text.as_bytes()));
    assert!(entry["archived_at"].as_str().unwrap().ends_with('Z'));

    // A reload: a new session on the same storage finds and restores it.
    drop(h);
    let mut h = session(&store);
    assert!(!app(&mut h).has_doc());
    app(&mut h).send(Action::Archive);
    settle(&mut h);
    let rows = app(&mut h).archive.as_ref().expect("window").rows.clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].revision, row.revision);
    assert!(app(&mut h).open_archived(&row.revision));
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.archive.is_none(), "opening a revision closes the window");
    assert!(!a.doc().dirty(), "an archived revision opens as a saved project");
    assert_eq!(a.doc().history.document()["geometry"]["reach"].as_f64(), Some(edited));
    assert_eq!(a.doc().history.revision(), row.revision, "the restored project is the archived revision");
    assert_eq!(a.doc().history.steps()[0].kind, "archived");
}

#[test]
fn the_previous_online_studios_archive_opens_and_stays_intact() {
    let fixture = include_str!("fixtures/online-archive-v1.json");
    let store = Shared::default();
    store.0.lock().unwrap().insert(KEY.into(), fixture.into());
    let mut h = session(&store);
    app(&mut h).send(Action::Archive);
    settle(&mut h);
    let rows = app(&mut h).archive.as_ref().expect("window").rows.clone();
    assert_eq!(rows.iter().map(|r| r.sequence).collect::<Vec<_>>(), [2, 1], "newest first");
    assert_eq!(rows[0].note.as_deref(), Some("reach +7, saddle back"));
    let summary = bikecraft_egui::project_windows::change_summary(Lang::En, rows[0].changes.as_ref());
    assert!(summary.contains("Reach") && summary.contains('→'), "{summary}");
    // Search by name, case-insensitive.
    app(&mut h).archive.as_mut().unwrap().query = "ALBARDA".into();
    app(&mut h).archive_refresh(None);
    assert_eq!(app(&mut h).archive.as_ref().unwrap().rows.len(), 2);
    for row in &rows {
        let (_, document) = archive::get(&store, &row.revision).unwrap();
        assert!(app(&mut h).open_archived(&row.revision), "{}", row.revision);
        settle(&mut h);
        let reach = app(&mut h).doc().history.document()["geometry"]["reach"].as_f64();
        assert_eq!(reach, document["geometry"]["reach"].as_f64());
        app(&mut h).send(Action::Archive);
        settle(&mut h);
    }
    // Saving onto it appends a row and leaves the earlier ones byte for byte.
    let before = stored(&store);
    {
        let a = app(&mut h);
        let reach = a.doc().history.document()["geometry"]["reach"].as_f64().unwrap();
        let doc = a.engine.set_geometry(a.doc().history.document(), &[("reach", reach - 20.0)]).unwrap();
        a.commit(doc, "params", "");
    }
    let (row, created) = app(&mut h).archive_current().unwrap();
    assert!(created);
    assert_eq!(row.sequence, 3);
    assert!(row.changes.is_some(), "compared with the previous revision of the same name");
    let after = stored(&store);
    assert_eq!(after["entries"][0], before["entries"][0]);
    assert_eq!(after["entries"][1], before["entries"][1]);
    assert_eq!(after["next_sequence"], 4);
}

#[test]
fn search_and_the_start_rail_reach_the_archive() {
    let ids = |q: &str, l: Lang| {
        commands::search(q, l, 20)
            .into_iter()
            .filter_map(|h| match h {
                Hit::Command(c) => Some(c.id),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(ids("archive", Lang::En).contains(&"archive"));
    assert!(ids("archivio", Lang::It).contains(&"archive"));
    assert_eq!(commands::find("archive").unwrap().when, commands::When::Always, "the archive opens without a project");
    // On the Start page the rail's Revisions entry opens it.
    let store = Shared::default();
    let mut h = session(&store);
    h.get_by_label("Revisions").click();
    settle(&mut h);
    assert!(app(&mut h).archive.is_some());
    assert_eq!(app(&mut h).archive.as_ref().unwrap().status, "The archive is empty.");
}
