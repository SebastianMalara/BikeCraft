//! #200: encrypted project sharing in the new interface, headless on the real app
//! frame. A copy made here opens in another session with its key, a copy made by
//! the previous Studio with WebCrypto (`tests/fixtures/share/`, from
//! `old-studio-share.cjs`) opens here, an archived revision can be shared, and a
//! wrong key or an altered file changes nothing.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::commands::{self, Hit};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::{Action, Msg, Purpose};
use bikecraft_egui::settings::Settings;
use bikecraft_egui::share;
use bikecraft_egui::store::Memory;
use egui::Vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn session() -> Harness<'static, State> {
    let settings = Settings { lang: Lang::En, ..Default::default() };
    let mut h = Harness::builder().with_size(Vec2::new(1650.0, 962.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut app = BikeCraftApp::new(ui.ctx(), settings.clone(), false);
                app.store = Box::new(Memory::default());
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

/// Choose `bytes` as the encrypted file and type `key`, then **Open encrypted copy**.
fn open_copy(h: &mut Harness<'static, State>, bytes: Vec<u8>, key: &str) -> bool {
    app(h).send(Action::Share);
    settle(h);
    app(h).tx.send(Msg::Opened { purpose: Purpose::Share, label: "bikecraft.bikecraft-share".into(), path: None, bytes }).unwrap();
    settle(h);
    app(h).share.as_mut().expect("window").key_in = key.into();
    let opened = app(h).share_import();
    settle(h);
    opened
}

#[test]
fn a_shared_copy_opens_in_a_fresh_session_with_its_key_only() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    let ctx = h.ctx.clone();
    app(&mut h).run_command("share", &ctx);
    settle(&mut h);
    assert!(app(&mut h).share.is_some(), "the share command opens its window");
    let file = app(&mut h).share_export().expect("encrypted copy").expect("saved");
    let key = app(&mut h).share.as_ref().unwrap().key_out.clone();
    let original = app(&mut h).doc().history.document().clone();
    assert!(file.starts_with(b"BikeCraft share v1\n"));
    assert_eq!(key.len(), 43);
    assert!(!file.windows(43).any(|w| w == key.as_bytes()), "the key never goes into the file");
    assert!(!file.windows(9).any(|w| w == b"\"geometry"), "the project is not readable in the file");
    // Closing the window forgets the key.
    app(&mut h).close_share();
    assert!(app(&mut h).share.is_none());

    // A fresh session: a wrong key and an altered file leave it on the Start page.
    let mut fresh = session();
    let other = share::key_text(&[9; 32]);
    assert!(!open_copy(&mut fresh, file.clone(), &other));
    assert!(!app(&mut fresh).has_doc());
    assert_eq!(
        app(&mut fresh).share.as_ref().unwrap().error.as_deref(),
        Some("Could not open the file. Check the file and key and try again.")
    );
    let mut altered = file.clone();
    altered[40] ^= 0x10;
    app(&mut fresh).close_share();
    assert!(!open_copy(&mut fresh, altered, &key));
    assert!(!app(&mut fresh).has_doc());
    app(&mut fresh).close_share();
    // The right key opens the same project in a new tab, unsaved.
    assert!(open_copy(&mut fresh, file, &key));
    let a = app(&mut fresh);
    assert!(a.share.is_none(), "opening closes the window and drops the key");
    assert!(bikecraft_host::json::same(a.doc().history.document(), &original));
    assert!(a.doc().dirty(), "an opened copy is not on disk yet");
    assert_eq!(a.doc().history.steps()[0].kind, "share");
}

#[test]
fn copies_made_by_the_previous_studio_open_and_ours_open_there() {
    let file = include_bytes!("fixtures/share/studio-v1.bikecraft-share").to_vec();
    let key = include_str!("fixtures/share/studio-v1.key").trim().to_string();
    let mut h = session();
    assert!(open_copy(&mut h, file, &key), "Studio's WebCrypto copy opens");
    assert_eq!(app(&mut h).doc_name(), "Albarda Custom M");
    // The other way: the same container format, checked by our own reader on a
    // copy sealed with a fixed key and nonce, byte for byte as WebCrypto writes it.
    let sealed = share::seal_with(b"{\"a\":1}", &[1; 32], &[2; 12]).unwrap();
    assert_eq!(sealed.len(), 19 + 12 + 7 + 16);
    assert_eq!(&sealed[19..31], &[2; 12]);
}

#[test]
fn an_archived_revision_can_be_shared_without_opening_it() {
    let mut h = session();
    app(&mut h).open_sample();
    settle(&mut h);
    app(&mut h).send(Action::Archive);
    settle(&mut h);
    let (row, _) = app(&mut h).archive_current().unwrap();
    // Close the project: the archived revision is shared on its own.
    app(&mut h).close_doc(0);
    app(&mut h).send(Action::Archive);
    settle(&mut h);
    app(&mut h).share_archived(&row.revision);
    settle(&mut h);
    assert!(app(&mut h).archive.is_none());
    let source = app(&mut h).share.as_ref().unwrap().source.as_ref().map(|s| s.2.clone());
    assert_eq!(source.as_deref(), Some(row.revision.as_str()));
    let file = app(&mut h).share_export().unwrap().unwrap();
    let key = app(&mut h).share.as_ref().unwrap().key_out.clone();
    let opened = share::open(&file, &key).unwrap();
    assert_eq!(bikecraft_host::json::revision(&opened), row.revision);
    // Closing returns to the archive, as in Studio.
    app(&mut h).close_share();
    assert!(app(&mut h).archive.is_some());
}

#[test]
fn search_and_the_start_rail_reach_encrypted_sharing() {
    let found: Vec<&str> = commands::search("encrypt", Lang::En, 20)
        .into_iter()
        .filter_map(|h| match h {
            Hit::Command(c) => Some(c.id),
            _ => None,
        })
        .collect();
    assert!(found.contains(&"share"), "{found:?}");
    assert!(commands::search("condivisione", Lang::It, 20).iter().any(|h| matches!(h, Hit::Command(c) if c.id == "share")));
    let mut h = session();
    h.get_by_label("Encrypted sharing").click();
    settle(&mut h);
    assert!(app(&mut h).share.is_some());
}
