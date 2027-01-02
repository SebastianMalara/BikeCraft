//! The browser export smoke (U5), on only with `?export_smoke=1`: one export of
//! each kind through the panels' own actions, one step per frame, each waiting for
//! the previous file. `window.bikecraftExports` lists `{label, ms, error}` per file
//! (ms from the click to the download) and `window.bikecraftExportsDone` is set at
//! the end; `app/tests/export-web.cjs` collects the downloads and compares them.
//! The whole module is behind the `export-smoke` cargo feature (or `cfg(test)` for
//! the native reference test), off in the release build: without it the module
//! links nothing into the startup file.
#[cfg(any(test, feature = "export-smoke"))]
use serde_json::json;

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
use std::cell::RefCell;
#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
use serde_json::Value;
#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
use wasm_bindgen::JsValue;

#[cfg(any(test, feature = "export-smoke"))]
use crate::app::BikeCraftApp;

#[cfg(any(test, feature = "export-smoke"))]
enum Step {
    Setup(fn(&mut BikeCraftApp)),
    Open(&'static str),
    Select(&'static str, &'static str),
    Edit(&'static str, &'static str),
    Press(&'static str),
    Export(&'static str, &'static str),
}

#[cfg(any(test, feature = "export-smoke"))]
use Step::*;

#[cfg(any(test, feature = "export-smoke"))]
const STEPS: &[Step] = &[
    Setup(disegno),
    Open("export_pdf"),
    Export("pdf-cold", "download_pdf"),
    Export("multi-pdf", "download_multi_pdf"),
    Select("archive", "pdf"),
    Export("zip-pdf", "download_zip"),
    Select("archive", "svg"),
    Export("zip-svg", "download_zip"),
    Open("export_png"),
    Select("format", "png"),
    Export("png", "download_image"),
    Select("format", "jpg"),
    Export("jpg", "download_image"),
    Select("format", "bmp"),
    Export("bmp", "download_image"),
    Open("export_dxf"),
    Export("dxf", "download_dxf"),
    Open("export_svg"),
    Export("svg", "download_svg"),
    // #294 and #293: the all-templates PDF (prepared over several frames) and
    // the tube shop sheets.
    Open("miter_templates"),
    Export("miter-pack", "pack"),
    Select("joint", "seat_bb"),
    Press("compute"),
    Select("format", "pdf"),
    Export("seat-pdf", "download"),
    Select("format", "dxf"),
    Export("seat-dxf", "download"),
    Open("cut_list"),
    Select("view", "tube_sheets"),
    Export("tube-sheets", "tube_sheets"),
    Setup(frame_bag),
    Open("frame_bag"),
    Export("bag-pdf", "pdf"),
    Select("paper", "a4"),
    Export("bag-a4-pdf", "pdf"),
    Setup(history_step),
    Open("vs_revision"),
    Press("use_history"),
    // History adds the morph controls. Native runs without a UI frame between steps.
    Setup(BikeCraftApp::reset_draft),
    Edit("frames", "3"),
    Edit("width", "160"),
    Export("gif", "gif"),
    Setup(discard),
    Setup(disegno),
    Open("export_pdf"),
    Export("pdf-warm", "download_pdf"),
];

/// Disegno, where the sheet exports start.
#[cfg(any(test, feature = "export-smoke"))]
fn disegno(app: &mut BikeCraftApp) {
    app.workspace = 1;
}

/// Drop the GIF panel's typed fields, so the next command opens without a prompt.
#[cfg(any(test, feature = "export-smoke"))]
fn discard(app: &mut BikeCraftApp) {
    app.reset_draft();
}

/// The sample with Studio's default frame bag (`assembly.cargo`), as tests/officina.rs.
#[cfg(any(test, feature = "export-smoke"))]
fn frame_bag(app: &mut BikeCraftApp) {
    let changes = json!({"frame_bag": {"width_mm":64,"gap_mm":12,"offset_x_mm":0,"offset_z_mm":0,"outline_mm":null,"area_percent":null}});
    let document = app.doc().document.clone();
    if let Ok(next) = app.engine.operation("assembly.cargo", json!({"document": document, "changes": changes})) {
        app.load(next, None, "opened", true);
    }
}

/// One earlier state to compare with (tests/confronta.rs `edit_stack`).
#[cfg(any(test, feature = "export-smoke"))]
fn history_step(app: &mut BikeCraftApp) {
    let stack = app.reading_value("stack").unwrap_or_default() + 12.0;
    let d = app.doc();
    if let Ok(next) = app.engine.set_reading(&d.document, &d.drawing.scene, "stack", stack) {
        app.commit(next, "dimension", "STK");
    }
}

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
const GAP_MS: f64 = 700.0;

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
#[derive(Default)]
struct Run {
    on: Option<bool>,
    next: usize,
    /// The export in flight: label, start, when its action returned.
    waiting: Option<(&'static str, f64, f64)>,
    /// Chromium drops anchor downloads that follow each other within a few
    /// milliseconds: the next step waits until then.
    resume_at: f64,
    /// When the wait for the wrap preview began.
    wrap_since: Option<f64>,
    results: Vec<Value>,
}

/// Stop the run with an explicit failed result.
#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
fn fail(run: &mut Run, why: &str) {
    run.results.push(json!({"label": "smoke", "ms": 0, "error": why}));
    run.next = STEPS.len() + 1;
    publish(&run.results, true);
}

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
thread_local! {
    static RUN: RefCell<Run> = RefCell::default();
}

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
fn publish(results: &[Value], done: bool) {
    let Some(window) = web_sys::window() else { return };
    let _ = js_sys::Reflect::set(&window, &"bikecraftExports".into(), &JsValue::from_str(&Value::from(results.to_vec()).to_string()));
    if done {
        let _ = js_sys::Reflect::set(&window, &"bikecraftExportsDone".into(), &JsValue::TRUE);
    }
}

#[cfg(all(target_family = "wasm", feature = "export-smoke"))]
pub fn step(app: &mut BikeCraftApp, ctx: &egui::Context) {
    RUN.with_borrow_mut(|run| {
        if !*run.on.get_or_insert_with(|| crate::app::env("export_smoke").is_some()) || !app.has_doc() || run.next > STEPS.len() {
            return;
        }
        if let Some((label, start, returned)) = run.waiting {
            if crate::export_job::busy() || crate::forms::officina::pack_progress(app).is_some() {
                return;
            }
            let end = crate::export_job::finished_at().filter(|&at| at > returned).unwrap_or(returned);
            let error = app.panel().and_then(|p| p.error.clone());
            run.results.push(json!({"label": label, "ms": ((end - start) * 10.0).round() / 10.0, "error": error}));
            run.waiting = None;
            run.resume_at = end + GAP_MS;
            publish(&run.results, false);
        }
        if crate::export_job::now() < run.resume_at {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let Some(step) = STEPS.get(run.next) else {
            run.next += 1;
            publish(&run.results, true);
            return;
        };
        // The deferred panels' doors drop actions while the shared module
        // loads; wait for it before driving their buttons. A module that failed
        // ends the run with that as its result, not with actions that do nothing.
        // The sheet exports before them run without it: "pdf-cold" is cold.
        use crate::forms::componenti::deferred::{Status, module_status};
        if run.next >= STEPS.iter().position(|s| matches!(s, Open("miter_templates"))).unwrap_or(0) {
            let status = module_status();
            if status == Status::Failed {
                fail(run, "the deferred module failed to load");
                return;
            }
            if status == Status::Loading {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
                return;
            }
        }
        // The worker prepares the wrap asynchronously after Calculate.
        if matches!(step, Select("format", "pdf"))
            && app.panel().is_some_and(|p| p.cmd == "miter_templates")
            && crate::forms::officina::miter_preview_svg(app).is_none()
        {
            let since = *run.wrap_since.get_or_insert_with(crate::export_job::now);
            if crate::export_job::now() - since > 60_000.0 {
                fail(run, "the wrap preview did not arrive within a minute");
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            return;
        }
        run.next += 1;
        if let Some((label, key)) = prepare(app, step) {
            let start = crate::export_job::now();
            app.form_action(key);
            run.waiting = Some((label, start, crate::export_job::now()));
        }
        ctx.request_repaint();
    });
}

/// The browser and the native reference generator must perform the same edits.
#[cfg(any(test, feature = "export-smoke"))]
fn prepare(app: &mut BikeCraftApp, step: &Step) -> Option<(&'static str, &'static str)> {
    match *step {
        Setup(f) => f(app),
        Open(cmd) => app.open_command(cmd),
        Select(key, value) => app.form_select(key, value.into()),
        Edit(key, value) => {
            let index = app.form().and_then(|form| form.fields.iter().position(|f| f.key == key));
            if let (Some(index), Some(panel)) = (index, app.panel_mut()) {
                panel.draft[index] = value.into();
            }
        }
        Press(key) => app.form_action(key),
        Export(label, key) => return Some((label, key)),
    }
    None
}

#[cfg(all(test, not(target_family = "wasm")))]
#[test]
fn native_export_references() {
    use crate::{
        forms::{confronta, esporta, officina},
        i18n::Lang,
        settings::{Settings, ThemeMode},
    };
    use std::{fs, path::Path};

    let dir = std::env::var_os("BIKECRAFT_EXPORT_PARITY_DIR");
    for (folder, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let out = dir.as_ref().map(|root| Path::new(root).join(folder));
        if let Some(path) = &out {
            fs::create_dir_all(path).unwrap();
        }
        let settings = Settings { lang: Lang::En, theme, ..Default::default() };
        let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
        app.open_sample();
        let mut index = 0;
        for step in STEPS {
            let Some((_, key)) = prepare(&mut app, step) else { continue };
            let (name, bytes) = match key {
                "gif" => {
                    let (name, bytes) = confronta::file(&app, key).unwrap();
                    (name.to_owned(), bytes)
                }
                "pack" | "tube_sheets" | "download" | "pdf" => officina::export_bytes(&mut app, key).unwrap().unwrap(),
                _ => esporta::export(&app, key).unwrap().into_bytes().unwrap(),
            };
            index += 1;
            assert!(!bytes.is_empty(), "{folder}/{name}");
            if let Some(path) = &out {
                fs::write(path.join(format!("{index:02}-{name}")), bytes).unwrap();
            }
        }
        assert_eq!(index, 17);
    }
}
