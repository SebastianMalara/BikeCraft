//! The app state and the frame: app bar, Start page or work area (ribbon, panels,
//! drawing, bottom bar), Settings window and dialogs.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use bikecraft_ui_kit::panels::{Layout, PanelPrefs, SizeClass};
use bikecraft_ui_kit::theme::{self, Tokens};
use egui::{Rect, Ui};
use serde_json::Value;

use crate::commands::{self, WORKSPACES};
use crate::engine::{Dimension, Drawing, Engine};
use crate::i18n::Lang;
use crate::io::{self, Action, Msg, Purpose};
use crate::raster;
use crate::settings::{self, Settings, ThemeMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Work,
}

pub struct HistoryEntry {
    pub label: String,
    pub icon: &'static str,
    pub document: Value,
}

/// The one parameter panel (§3.7 rule 7): which command it shows and its draft.
pub struct ParamPanel {
    pub cmd: &'static str,
    /// Typed text per field of the primary-dimensions form, in display units.
    pub draft: Vec<String>,
    pub error: Option<String>,
    /// Field to focus on the next frame.
    pub focus: Option<usize>,
}

/// One field of the primary-dimensions form: schematic letter, geometry key, labels, angle?
pub struct Field {
    pub letter: &'static str,
    pub key: &'static str,
    pub it: &'static str,
    pub en: &'static str,
    pub angle: bool,
}

pub const PRIMARY: &[Field] = &[
    Field { letter: "A", key: "reach", it: "Reach", en: "Reach", angle: false },
    Field { letter: "B", key: "stack", it: "Stack", en: "Stack", angle: false },
    Field { letter: "C", key: "head_angle", it: "Angolo sterzo", en: "Head angle", angle: true },
    Field { letter: "D", key: "seat_angle", it: "Angolo sella", en: "Seat angle", angle: true },
    Field { letter: "E", key: "chainstay", it: "Foderi orizzontali", en: "Chainstay", angle: false },
    Field { letter: "F", key: "bb_drop", it: "Drop movimento", en: "BB drop", angle: false },
];

pub struct Drag {
    pub start_x: f32,
    pub start_value: f64,
    pub base: Value,
    pub dimension: Dimension,
    /// Some value along the way could not be solved; the last valid one stays.
    pub limited: bool,
}

/// Where the drawing sits on the canvas: the drawing point (mm) shown at the centre
/// of the work area and the zoom (points per mm). Panels never change it (§3.7);
/// only Fit view, a new or opened project and a UI scale change do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewXf {
    pub center: [f32; 2],
    pub scale: f32,
}

impl ViewXf {
    /// Fit a `content` box (drawing units) into `target`, for a canvas filling `work`.
    pub fn fit(content: [f32; 4], target: Rect, work: Rect) -> Self {
        let [x, y, w, h] = content;
        let fitted = bikecraft_ui_kit::panels::fit_drawing(target, w, h);
        let scale = fitted.width() / w.max(1e-3);
        let off = (work.center() - fitted.center()) / scale;
        Self { center: [x + w / 2.0 + off.x, y + h / 2.0 + off.y], scale }
    }

    /// The screen rectangle of a drawing-space box.
    pub fn to_screen(&self, work: Rect, b: [f32; 4]) -> Rect {
        let min = work.center() + egui::vec2((b[0] - self.center[0]) * self.scale, (b[1] - self.center[1]) * self.scale);
        Rect::from_min_size(min, egui::vec2(b[2] * self.scale, b[3] * self.scale))
    }

    /// The drawing-space box the work area shows.
    pub fn visible(&self, work: Rect) -> [f32; 4] {
        let (w, h) = (work.width() / self.scale, work.height() / self.scale);
        [self.center[0] - w / 2.0, self.center[1] - h / 2.0, w, h]
    }
}

pub struct Raster {
    pub texture: Option<egui::TextureHandle>,
    pub key: (u64, u32, u32, u32, [u32; 4]),
}

/// Geometry of the last frame, for tests and the ergonomic checks.
#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub screen_size: egui::Vec2,
    pub layout: Option<Layout>,
    /// The drawing's own box on screen (the core's view box), or the A3 paper.
    pub sheet: Option<Rect>,
    /// The canvas behind the panels: the whole work area.
    pub canvas: Option<Rect>,
    pub pill: Option<Rect>,
    pub view_bar: Option<Rect>,
}

pub struct BikeCraftApp {
    pub engine: Engine,
    pub settings: Settings,
    pub tokens: Tokens,
    pub screen: Screen,
    pub workspace: usize,
    pub tabs: [usize; 3],
    pub document: Value,
    pub path: Option<PathBuf>,
    pub history: Vec<HistoryEntry>,
    pub current: usize,
    pub saved_at: Option<usize>,
    pub drawing: Drawing,
    pub prepared: Vec<raster::Prepared>,
    pub generation: u64,
    pub raster: Raster,
    pub drag: Option<Drag>,
    /// Per workspace (Progetto, Disegno); `None` fits on the next frame.
    pub views: [Option<ViewXf>; 2],
    pub panel: Option<ParamPanel>,
    pub pending_cmd: Option<&'static str>,
    pub view3d: bool,
    pub settings_open: bool,
    pub settings_page: settings::Page,
    pub search: String,
    pub link_dialog: Option<String>,
    pub about_open: bool,
    pub toast: Option<(String, bool, f64)>,
    pub starters: Vec<(String, String, String)>,
    pub examples: Vec<(&'static str, Value)>,
    pub probe: Probe,
    pub class: SizeClass,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    applied_style: Option<(bool, bikecraft_ui_kit::Accent)>,
    applied_lang: Lang,
    #[cfg(target_os = "macos")]
    menu: Option<crate::menu::NativeMenu>,
}

/// Bundled example projects (read-only copies of files in `examples/`).
const EXAMPLES: &[(&str, &str)] = &[
    ("Albarda 3 M", include_str!("../../../../examples/albarda-m.json")),
    ("Albarda custom M", include_str!("../../../../examples/albarda-custom-m.json")),
    ("Longtail 559/406", include_str!("../../../../examples/longtail-559-406-frame.json")),
];

/// Milliseconds on a monotonic clock, on native and in the browser.
pub fn now_ms() -> f64 {
    #[cfg(not(target_family = "wasm"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
    #[cfg(target_family = "wasm")]
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

/// Seconds since the Unix epoch.
pub fn unix_now() -> u64 {
    #[cfg(not(target_family = "wasm"))]
    return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    #[cfg(target_family = "wasm")]
    return (js_sys::Date::now() / 1000.0) as u64;
}

/// `YYYY-MM-DD` for a Unix time (UTC), without a date library.
pub fn date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Options read from the environment (native) or the page address (web), for
/// screenshots and smokes: theme, lang, screen, panel, scale, tab, workspace.
pub fn env(name: &str) -> Option<String> {
    #[cfg(not(target_family = "wasm"))]
    return std::env::var(format!("BIKECRAFT_{}", name.to_uppercase())).ok();
    #[cfg(target_family = "wasm")]
    {
        let search = web_sys::window()?.location().search().ok()?;
        search.trim_start_matches('?').split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == name).then(|| v.to_string())
        })
    }
}

impl BikeCraftApp {
    /// A new app. `native_menu` installs the macOS menu bar (not in tests).
    pub fn new(ctx: &egui::Context, mut settings: Settings, native_menu: bool) -> Self {
        theme::install_fonts(ctx, Some(crate::engine::FONT));
        match env("theme").as_deref() {
            Some("dark") => settings.theme = ThemeMode::Dark,
            Some("light") => settings.theme = ThemeMode::Light,
            _ => {}
        }
        match env("lang").as_deref() {
            Some("en") => settings.lang = Lang::En,
            Some("it") => settings.lang = Lang::It,
            _ => {}
        }
        if let Some(s) = env("scale").and_then(|s| s.parse::<f32>().ok()) {
            settings.ui_scale = s;
        }
        let engine = Engine::new().expect("engine");
        let document = Engine::sample_document();
        let drawing = engine.side(&document, settings.lang.code()).expect("sample drawing");
        let (tx, rx) = channel();
        #[cfg(target_os = "macos")]
        let menu = native_menu.then(|| crate::menu::NativeMenu::install(settings.lang, tx.clone(), ctx.clone()));
        #[cfg(not(target_os = "macos"))]
        let _ = native_menu;
        let examples = EXAMPLES.iter().filter_map(|(n, s)| Some((*n, serde_json::from_str(s).ok()?))).collect();
        let lang = settings.lang;
        let mut app = Self {
            starters: engine.starters(),
            engine,
            tokens: Tokens::light(),
            screen: if env("screen").as_deref() == Some("work") { Screen::Work } else { Screen::Home },
            workspace: 0,
            tabs: [0; 3],
            history: vec![HistoryEntry { label: lang.t("opened_step").into(), icon: "folder-open", document: document.clone() }],
            document,
            path: None,
            current: 0,
            saved_at: Some(0),
            prepared: raster::prepare(&drawing),
            drawing,
            generation: 0,
            raster: Raster { texture: None, key: (u64::MAX, 0, 0, 0, [0; 4]) },
            drag: None,
            views: [None; 2],
            panel: None,
            pending_cmd: None,
            view3d: false,
            settings_open: false,
            settings_page: settings::Page::General,
            search: String::new(),
            link_dialog: None,
            about_open: false,
            toast: None,
            examples,
            probe: Probe::default(),
            class: SizeClass::of(ctx.content_rect().width()),
            tx,
            rx,
            applied_style: None,
            applied_lang: lang,
            settings,
            #[cfg(target_os = "macos")]
            menu,
        };
        if let Some(ws) = env("workspace").and_then(|w| w.parse::<usize>().ok()) {
            app.workspace = ws.min(WORKSPACES.len() - 1);
            app.screen = Screen::Work;
        }
        if let Some(cmd) = env("panel") {
            if let Some((_, _, c)) = commands::find(&cmd) {
                app.screen = Screen::Work;
                app.open_command(c.id);
            }
        }
        app.sync_style(ctx);
        app
    }

    // ----- style ----------------------------------------------------------------

    pub fn dark(&self, ctx: &egui::Context) -> bool {
        match self.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => ctx.system_theme() == Some(egui::Theme::Dark),
        }
    }

    fn sync_style(&mut self, ctx: &egui::Context) {
        let want = (self.dark(ctx), self.settings.accent);
        if self.applied_style != Some(want) {
            self.tokens = Tokens::new(want.0, want.1);
            theme::apply(ctx, &self.tokens);
            self.applied_style = Some(want);
            // The drawing is rasterised in the theme's colours: render it again.
            self.generation += 1;
        }
        if (ctx.zoom_factor() - self.settings.ui_scale).abs() > 1e-3 {
            ctx.set_zoom_factor(self.settings.ui_scale);
            self.views = [None; 2];
        }
        if self.applied_lang != self.settings.lang {
            self.applied_lang = self.settings.lang;
            self.starters = self.engine.starters();
            #[cfg(target_os = "macos")]
            if let Some(m) = &self.menu {
                m.localise(self.settings.lang);
            }
            self.redraw();
            self.reset_draft();
        }
    }

    // ----- document ---------------------------------------------------------------

    pub fn lang(&self) -> Lang {
        self.settings.lang
    }

    pub fn dirty(&self) -> bool {
        self.saved_at != Some(self.current)
    }

    pub fn doc_name(&self) -> String {
        if self.drawing.name.is_empty() {
            self.lang().t("untitled").to_string()
        } else {
            self.drawing.name.clone()
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some((text.into(), error, now_ms()));
    }

    pub fn redraw(&mut self) {
        match self.engine.side(&self.document, self.lang().code()) {
            Ok(d) => {
                self.prepared = raster::prepare(&d);
                self.generation += 1;
                self.drawing = d;
            }
            Err(e) => self.toast(e, true),
        }
    }

    /// Replace the document and start a new history.
    pub fn load(&mut self, document: Value, path: Option<PathBuf>, label: &str, icon: &'static str) {
        if let Err(e) = self.engine.validate(&document) {
            self.toast(e, true);
            return;
        }
        self.document = document.clone();
        self.path = path;
        self.history = vec![HistoryEntry { label: label.to_string(), icon, document }];
        self.current = 0;
        self.saved_at = if self.path.is_some() { Some(0) } else { None };
        self.panel = None;
        self.drag = None;
        self.views = [None; 2];
        self.redraw();
        self.screen = Screen::Work;
        self.workspace = 0;
    }

    /// Record a change as a new undo step (dropping any redo steps).
    pub fn commit(&mut self, document: Value, label: String, icon: &'static str) {
        self.history.truncate(self.current + 1);
        if self.saved_at.is_some_and(|s| s > self.current) {
            self.saved_at = None;
        }
        self.history.push(HistoryEntry { label, icon, document: document.clone() });
        self.current = self.history.len() - 1;
        self.document = document;
        self.redraw();
        self.reset_draft();
    }

    pub fn go_to(&mut self, index: usize) {
        if index < self.history.len() && index != self.current {
            self.current = index;
            self.document = self.history[index].document.clone();
            self.redraw();
            self.reset_draft();
        }
    }

    // ----- parameter panel ------------------------------------------------------------

    pub fn field_text(&self, f: &Field) -> String {
        let v = self.drawing.geometry[f.key].as_f64().unwrap_or(f64::NAN);
        if f.angle {
            format!("{v:.1}")
        } else {
            self.settings.units.format(v)
        }
    }

    pub fn reset_draft(&mut self) {
        let texts: Vec<String> = PRIMARY.iter().map(|f| self.field_text(f)).collect();
        if let Some(p) = &mut self.panel {
            if p.cmd == "primary" {
                p.draft = texts;
                p.error = None;
            }
        }
    }

    /// The panel has typed values that differ from the document.
    pub fn panel_pending(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.cmd == "primary" && p.draft.iter().zip(PRIMARY).any(|(d, f)| d.trim() != self.field_text(f)))
    }

    /// Open a command's panel; with pending changes, ask first (rule 7).
    pub fn open_command(&mut self, cmd: &'static str) {
        if self.panel.as_ref().is_some_and(|p| p.cmd == cmd) {
            self.set_params_collapsed(false);
            return;
        }
        if self.panel_pending() {
            self.pending_cmd = Some(cmd);
            return;
        }
        self.panel = Some(ParamPanel { cmd, draft: Vec::new(), error: None, focus: None });
        self.reset_draft();
        self.set_params_collapsed(false);
    }

    pub fn close_panel(&mut self) {
        self.panel = None;
        self.pending_cmd = None;
    }

    /// Apply the typed values; false (and an error in the panel) when they do not solve.
    pub fn apply_panel(&mut self) -> bool {
        let Some(p) = &self.panel else { return false };
        if p.cmd != "primary" {
            return true;
        }
        let mut changes = Vec::new();
        for (text, f) in p.draft.iter().zip(PRIMARY) {
            if text.trim() == self.field_text(f) {
                continue;
            }
            let Ok(v) = text.trim().replace(',', ".").parse::<f64>() else {
                let msg = format!("{}: «{}» ?", self.lang().pick(f.it, f.en), text.trim());
                if let Some(p) = &mut self.panel {
                    p.error = Some(msg);
                }
                return false;
            };
            changes.push((f.key, if f.angle { v } else { self.settings.units.parse(v) }));
        }
        if changes.is_empty() {
            return true;
        }
        match self.engine.set_geometry(&self.document, &changes) {
            Ok(next) => {
                let label = self.lang().t("params_change").to_string();
                self.commit(next, label, "ruler");
                true
            }
            Err(e) => {
                if let Some(p) = &mut self.panel {
                    p.error = Some(e);
                }
                false
            }
        }
    }

    // ----- layout memory ------------------------------------------------------------------

    /// The window size class of the last frame (§3.7 rule 5: memory per size class).
    pub fn prefs(&self) -> PanelPrefs {
        self.settings.layout.get(WORKSPACES[self.workspace].id, self.class)
    }

    pub fn set_prefs(&mut self, prefs: PanelPrefs) {
        self.settings.layout.set(WORKSPACES[self.workspace].id, self.class, prefs);
    }

    fn set_params_collapsed(&mut self, collapsed: bool) {
        let mut p = self.prefs();
        if p.params_collapsed != collapsed {
            p.params_collapsed = collapsed;
            self.set_prefs(p);
        }
    }

    // ----- actions --------------------------------------------------------------------------

    pub fn run(&mut self, action: Action, ctx: &egui::Context) {
        let lang = self.lang();
        match action {
            Action::Home => self.screen = if self.screen == Screen::Home { Screen::Work } else { Screen::Home },
            Action::New => {
                self.screen = Screen::Home;
            }
            Action::Open => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Project, self.path.clone()),
            Action::ImportBikegeocalc => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Bikegeocalc, self.path.clone()),
            Action::Save | Action::SaveAs => {
                let bytes = serde_json::to_vec_pretty(&self.document).unwrap_or_default();
                #[cfg(not(target_family = "wasm"))]
                if action == Action::Save {
                    if let Some(path) = self.path.clone() {
                        match io::write_now(&path, &bytes) {
                            Ok(()) => {
                                let _ = self.tx.send(Msg::Saved { label: String::new(), path: Some(path) });
                            }
                            Err(e) => self.toast(e, true),
                        }
                        return;
                    }
                }
                io::pick_save(self.tx.clone(), ctx.clone(), self.path.clone(), io::file_name_for(&self.doc_name()), bytes);
            }
            Action::Undo => {
                if self.current > 0 {
                    self.go_to(self.current - 1);
                }
            }
            Action::Redo => self.go_to(self.current + 1),
            Action::Settings => self.settings_open = !self.settings_open,
            Action::ToggleTheme => {
                self.settings.theme = if self.dark(ctx) { ThemeMode::Light } else { ThemeMode::Dark };
            }
            Action::LangIt => self.settings.lang = Lang::It,
            Action::LangEn => self.settings.lang = Lang::En,
            Action::Workspace(i) => {
                self.workspace = i.min(WORKSPACES.len() - 1);
                self.screen = Screen::Work;
            }
            Action::ToggleTree => {
                let mut p = self.prefs();
                p.tree_collapsed = !p.tree_collapsed;
                self.set_prefs(p);
            }
            Action::ToggleParams => {
                if self.panel.is_none() {
                    self.screen = Screen::Work;
                    self.workspace = 0;
                    self.open_command("primary");
                } else {
                    let mut p = self.prefs();
                    p.params_collapsed = !p.params_collapsed;
                    self.set_prefs(p);
                }
            }
            Action::FitView => {
                self.screen = Screen::Work;
                self.views = [None; 2];
            }
            Action::About => self.about_open = true,
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
        let _ = lang;
    }

    pub fn send(&self, action: Action) {
        let _ = self.tx.send(Msg::Action(action));
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            let lang = self.lang();
            match msg {
                Msg::Action(a) => self.run(a, ctx),
                Msg::Opened { purpose: Purpose::Project, label, path, bytes } => match serde_json::from_slice::<Value>(&bytes) {
                    Ok(doc) => {
                        let shown = path.as_ref().map_or(label.clone(), |p| p.display().to_string());
                        self.load(doc, path.clone(), lang.t("opened_step"), "folder-open");
                        if self.screen == Screen::Work {
                            self.toast(format!("{}: {shown}", lang.t("opened")), false);
                            if let Some(p) = &path {
                                let name = self.doc_name();
                                self.settings.add_recent(&name, &p.display().to_string(), unix_now());
                            }
                        }
                    }
                    Err(e) => self.toast(e.to_string(), true),
                },
                Msg::Opened { purpose: Purpose::Bikegeocalc, label, bytes, .. } => {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    match self.engine.import_bikegeocalc("file", &text) {
                        Ok(doc) => {
                            self.load(doc, None, lang.t("imported"), "file-input");
                            self.toast(format!("{}: {label}", lang.t("imported")), false);
                        }
                        Err(e) => self.toast(e, true),
                    }
                }
                Msg::Saved { label, path } => {
                    let shown = path.as_ref().map_or(label, |p| p.display().to_string());
                    self.toast(format!("{}: {shown}", lang.t("saved")), false);
                    self.saved_at = Some(self.current);
                    if let Some(p) = path {
                        let name = self.doc_name();
                        self.settings.add_recent(&name, &p.display().to_string(), unix_now());
                        self.path = Some(p);
                    }
                }
                Msg::Failed(e) => self.toast(e, true),
            }
        }
    }

    /// Open a recent file by path (native only).
    pub fn open_recent(&mut self, path: &str) {
        #[cfg(not(target_family = "wasm"))]
        match std::fs::read(path) {
            Ok(bytes) => {
                let _ = self.tx.send(Msg::Opened {
                    purpose: Purpose::Project,
                    label: path.to_string(),
                    path: Some(PathBuf::from(path)),
                    bytes,
                });
            }
            Err(e) => {
                self.toast(format!("{path}: {e}"), true);
                self.settings.recent.retain(|r| r.path != path);
            }
        }
        #[cfg(target_family = "wasm")]
        let _ = path;
    }

    pub fn new_from_starter(&mut self, id: &str) {
        match self.engine.new_project(id, self.lang().code()) {
            Ok(doc) => {
                let label = self.lang().t("new_step");
                self.load(doc, None, label, "file-plus");
                let name = self.doc_name();
                self.toast(format!("{}: {name}", self.lang().t("created")), false);
            }
            Err(e) => self.toast(e, true),
        }
    }

    // ----- shortcuts ----------------------------------------------------------------------------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let typing = ctx.egui_wants_keyboard_input();
        // Covered by the native menu on macOS (its key equivalents win there).
        #[cfg(not(target_os = "macos"))]
        {
            let cmd = Modifiers::COMMAND;
            let shift = Modifiers::COMMAND | Modifiers::SHIFT;
            let table: [(Modifiers, Key, Action); 15] = [
                (cmd, Key::N, Action::New),
                (cmd, Key::O, Action::Open),
                (shift, Key::S, Action::SaveAs),
                (cmd, Key::S, Action::Save),
                (cmd, Key::I, Action::ImportBikegeocalc),
                (shift, Key::Z, Action::Redo),
                (cmd, Key::Z, Action::Undo),
                (cmd, Key::Comma, Action::Settings),
                (cmd, Key::Num1, Action::Workspace(0)),
                (cmd, Key::Num2, Action::Workspace(1)),
                (cmd, Key::Num3, Action::Workspace(2)),
                (cmd, Key::B, Action::ToggleTree),
                (cmd, Key::E, Action::ToggleParams),
                (cmd, Key::Num0, Action::FitView),
                (shift, Key::H, Action::Home),
            ];
            for (m, k, a) in table {
                if matches!(a, Action::Undo | Action::Redo) && typing {
                    continue;
                }
                if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k))) {
                    self.run(a, ctx);
                }
            }
        }
        if !typing && ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Escape))) {
            if self.settings_open {
                self.settings_open = false;
            } else if self.about_open {
                self.about_open = false;
            } else if self.link_dialog.is_some() {
                self.link_dialog = None;
            } else if self.screen == Screen::Home {
                self.screen = Screen::Work;
            } else if self.panel.is_some() {
                // Esc closes the parameter panel (= Cancel).
                self.close_panel();
            }
        }
        if !typing && ctx.input(|i| i.key_pressed(Key::S) && i.modifiers.is_none()) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("command-search")));
        }
    }

    // ----- frame ----------------------------------------------------------------------------------

    /// Draw one frame into `ui` (the whole window).
    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        self.sync_style(&ctx);
        self.shortcuts(&ctx);
        let screen = ctx.content_rect();
        self.class = SizeClass::of(screen.width());
        self.probe = Probe { screen_size: screen.size(), ..Default::default() };
        let t = self.tokens;
        ui.painter().rect_filled(screen, 0.0, t.panel);

        let bar = Rect::from_min_size(screen.min, egui::vec2(screen.width(), theme::size::APP_BAR_HEIGHT));
        crate::chrome::app_bar(self, ui, bar);
        let below = Rect::from_min_max(egui::pos2(screen.left(), bar.bottom()), screen.max);
        match self.screen {
            Screen::Home => crate::home::show(self, ui, below),
            Screen::Work => crate::workspace::show(self, ui, below),
        }
        if self.settings_open {
            let note = {
                let p = self.prefs();
                format!(
                    "{} · {:?} · {} {:.0} pt, {} {:.0} pt",
                    WORKSPACES[self.workspace].id,
                    self.class,
                    self.lang().t("tree"),
                    p.tree_width,
                    self.lang().t("toggle_params"),
                    p.params_width
                )
            };
            let mut page = self.settings_page;
            for out in settings::window(ui, &mut self.settings, &mut page, &note) {
                match out {
                    settings::Out::Close => self.settings_open = false,
                    settings::Out::ResetLayout => self.settings.layout.reset(),
                }
            }
            self.settings_page = page;
        }
        crate::chrome::dialogs(self, ui);
        crate::chrome::toast(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_796_774_400), "2026-12-09");
    }

    #[test]
    fn bundled_examples_solve() {
        let engine = Engine::new().unwrap();
        for (name, src) in EXAMPLES {
            let doc: Value = serde_json::from_str(src).unwrap();
            engine.validate(&doc).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
