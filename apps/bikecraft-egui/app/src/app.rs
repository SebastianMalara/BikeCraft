//! The app state and the frame: app bar with document tabs, Start page or work area
//! (ribbon, panels, drawing, bottom bar), Settings window, dialogs and toasts.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use bikecraft_host::history::{History, Step};
use bikecraft_host::{bcad, bikegeocalc, HostError};
use bikecraft_ui_kit::panels::{Layout, PanelPrefs, SizeClass};
use bikecraft_ui_kit::theme::{self, Tokens};
use egui::{Pos2, Rect, Ui};
use serde_json::Value;

use crate::commands::{self, Run, When, WORKSPACES};
use crate::engine::{Drawing, Engine};
use crate::i18n::{self, Lang};
use crate::io::{self, Action, Msg, Purpose};
use crate::raster;
use crate::settings::{self, Settings, ThemeMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Work,
}

/// The label and icon of a history step (its `kind` and `detail`, see
/// [`BikeCraftApp::commit`]), in the interface language.
pub fn step_label(lang: Lang, step: &Step) -> (String, &'static str) {
    let (key, icon) = match step.kind.as_str() {
        "opened" => ("opened_step", "folder-open"),
        "example" => ("opened_step", "book-open"),
        "archived" => ("archive_opened_step", "history"),
        "share" => ("share_opened_step", "lock"),
        "template" => ("template_step", "layout-template"),
        "template_new" => ("template_new_step", "layout-template"),
        "new" => ("new_step", "file-plus"),
        "imported" => ("imported", "file-input"),
        "params" => ("params_change", "ruler"),
        "dimension" => ("dim_change", "move-horizontal"),
        "dimension_layout" => ("dim_layout", "pencil-ruler"),
        "node" => ("node_move", "circle-dot"),
        "add_tube" if !step.detail.is_empty() => return (step.detail.clone(), "bc-add-member"),
        // A panel edit: the command's own name and icon.
        other => match commands::find(other) {
            // A detail that starts with the panel's name stands alone.
            Some(c) if step.detail.is_empty() || step.detail == c.label(lang) => return (c.label(lang).to_string(), c.icon),
            Some(c) if step.detail.starts_with(c.label(lang)) => return (step.detail.clone(), c.icon),
            Some(c) => return (format!("{} {}", c.label(lang), step.detail), c.icon),
            None => return (other.to_string(), "ruler"),
        },
    };
    let label = lang.t(key);
    if step.detail.is_empty() {
        (label.to_string(), icon)
    } else {
        (format!("{label} {}", step.detail), icon)
    }
}

/// Where an import under review came from.
pub enum ImportSource {
    /// A `.bcad` project file: its text and the preset that fills what it lacks.
    Bcad {
        text: String,
        preset: String,
    },
    Bikegeocalc,
    /// A CSV table read with a mapping preset: every row it holds, to open one or
    /// several (batch import).
    Csv(Box<CsvImport>),
}

/// Where a CSV mapping preset comes from.
#[derive(Clone)]
pub enum CsvPreset {
    /// One of [`bikecraft_host::csv_import::BUILTIN`], by id.
    Builtin(&'static str),
    /// A preset file the user picked: its name and validated JSON.
    File(String, Value),
}

/// One model (row) of a CSV import.
pub struct CsvModel {
    /// Zero-based data row after the header.
    pub row: usize,
    pub name: String,
    pub document: Value,
    /// (label, value) of the imported dimensions.
    pub rows: Vec<(String, String)>,
    /// Raw geometry field key corresponding to each entry in `rows`.
    pub row_keys: Vec<Option<String>>,
}

impl CsvModel {
    /// "Row 0 · name", numbered like the core's errors; just "Row 0" when the name
    /// is the core's default, which already ends with the row.
    pub fn label(&self, lang: Lang) -> String {
        if self.name.ends_with(&format!("row {}", self.row)) {
            format!("{} {}", lang.t("import.rowLabel"), self.row)
        } else {
            lang.f("import.projectCSV", &[("source", lang.t("import.rowLabel")), ("row", &self.row.to_string()), ("name", &self.name)])
        }
    }
}

/// A CSV import under review: the text, the preset and the units the user picked
/// (`None`: the preset's own), the rows read and the rows chosen for opening.
pub struct CsvImport {
    pub text: String,
    pub preset: CsvPreset,
    pub length: Option<String>,
    pub angle: Option<String>,
    pub models: Vec<CsvModel>,
    /// Indexes into `models` to open.
    pub chosen: BTreeSet<usize>,
    /// The model whose dimensions the review shows.
    pub shown: usize,
}

impl CsvImport {
    pub fn new(text: String) -> Self {
        Self {
            text,
            preset: CsvPreset::Builtin(bikecraft_host::csv_import::BUILTIN[0].0),
            length: None,
            angle: None,
            models: Vec::new(),
            chosen: BTreeSet::new(),
            shown: 0,
        }
    }

    /// The preset as picked, before the unit choice.
    pub fn base_preset(&self) -> Result<Value, HostError> {
        match &self.preset {
            CsvPreset::Builtin(id) => {
                let text = bikecraft_host::csv_import::BUILTIN.iter().find(|b| b.0 == *id).map_or("{}", |b| b.1);
                let raw: Value = serde_json::from_str(text).unwrap_or(Value::Null);
                bikecraft_host::csv_import::validate_preset(&raw)
            }
            CsvPreset::File(_, preset) => Ok(preset.clone()),
        }
    }

    /// The preset the import uses: the picked one with the picked units.
    pub fn preset(&self) -> Result<Value, HostError> {
        let base = self.base_preset()?;
        Ok(bikecraft_host::csv_import::with_units(&base, self.length.as_deref(), self.angle.as_deref()))
    }
}

/// A reviewed import: what Studio shows before "Use imported project".
pub struct Imported {
    pub document: Value,
    pub name: String,
    /// (label, value) of the dimensions read from the source.
    pub rows: Vec<(String, String)>,
    /// Raw geometry field key corresponding to each entry in `rows`.
    pub row_keys: Vec<Option<String>>,
    pub notes: Vec<String>,
}

/// An import waiting for the user (§3.4 dialogs).
pub struct ImportReview {
    pub source: ImportSource,
    /// File name or link.
    pub file: String,
    pub result: Result<Imported, String>,
}

/// The one parameter panel (§3.7 rule 7): which command it shows and its draft.
#[derive(Default)]
pub struct ParamPanel {
    pub cmd: &'static str,
    /// The reading a "dimension" panel edits (a `standard_dimensions::LABELS` id).
    pub target: Option<&'static str>,
    /// Typed text per field of the primary-dimensions form, in display units.
    pub draft: Vec<String>,
    /// A form panel's field keys and shown texts when `draft` was last reset:
    /// what [`BikeCraftApp::refresh_draft`] keeps typed text by.
    pub draft_keys: Vec<String>,
    pub draft_base: Vec<String>,
    pub error: Option<String>,
    /// Field to focus on the next frame.
    pub focus: Option<usize>,
    /// Return from the dimension row to the slider badge that opened it.
    pub slider_badge: Option<egui::Id>,
    /// Selector values of a [`crate::forms`] panel (which tube, which side).
    pub sel: std::collections::BTreeMap<String, String>,
    /// SC2-16 drafts retained by field and wheel side across form rebuilds.
    pub pending_drafts: std::collections::BTreeMap<String, String>,
    /// The suspension kinematics window's draft (K1), when [`KINEMATICS`] is open.
    pub study: Option<KinematicsPanel>,
    /// Which opening this is: the body's scroll position belongs to one opening,
    /// so every panel starts with its first field in view.
    pub opened: u64,
    /// The height the panel's content needs, measured on the last frame it was
    /// drawn (header, body and footer). The layout uses it instead of an estimate.
    pub measured: Option<f32>,
    /// The workspace it was opened in: it shows only there.
    pub workspace: usize,
    /// The drivetrain configurator's draft, when [`DRIVE_CONFIG`] is open.
    pub drive: Option<Box<DriveConfig>>,
    /// Whether this configurator waited for its web module.
    pub drive_waited: bool,
    pub sizes: Option<Box<crate::size_run::Editor>>,
    /// What this panel session's instant edits did so far (while its step is still
    /// the current one): later edits of the same open panel fold into it.
    pub session: Option<PanelSession>,
    /// Reusable opt-in revert snapshot for panels whose action buttons mutate the
    /// document before Apply (e.g. Passaggio cavi). Stay panels use StaySession instead.
    pub session_revert: Option<Box<SessionRevert>>,
    /// Stay previews use a separate document-only baseline, never the legacy revert path.
    pub(crate) stay_session: Option<Box<crate::forms::tubi::plan::StaySession>>,
}

/// Snapshot held while a panel session has unapplied action mutations.
#[derive(Clone)]
pub struct SessionRevert {
    /// Document to restore on revert (pre-session or last-applied state).
    pub doc: Value,
    /// History detail to restore when reverting back to a mid-session applied state.
    pub detail: String,
    /// Active history revision when the snapshot was recorded; any Undo/Redo/chip jump clears it.
    pub rev: String,
}

/// The instant edits of one open panel that make one history step.
#[derive(Clone)]
pub struct PanelSession {
    /// The revision the step left: while it is the document's, the session goes on.
    rev: String,
    /// One entry per changed field: its key, its value when the session began, its name.
    edits: Vec<(String, String, String)>,
}

impl ParamPanel {
    fn new(cmd: &'static str, target: Option<&'static str>, workspace: usize) -> Self {
        static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self { cmd, target, workspace, opened: OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed), ..Default::default() }
    }
}

/// The command of the drivetrain configurator window.
pub const DRIVE_CONFIG: &str = crate::forms::trasmissione::configurator::CMD;
use crate::forms::trasmissione::configurator::DriveConfig;

/// The command of the suspension kinematics study window (K1 P2).
pub const KINEMATICS: &str = "kinematics";

/// A `pending_cmd` that only dismisses the open window after Apply or Discard.
pub const DISMISS: &str = "dismiss";

/// The open kinematics window: its controller and the saved study it was opened
/// against (`null` when the project has none). When an undo, redo or another
/// edit changes the saved study, the window reopens against the new one.
pub struct KinematicsPanel {
    pub window: crate::kinematics::StudyWindow,
    pub saved: Value,
}

impl KinematicsPanel {
    pub fn open(document: &Value) -> Self {
        let saved = saved_study(document);
        let study = (!saved.is_null()).then(|| serde_json::from_value(saved.clone()).ok()).flatten();
        Self { window: crate::kinematics::StudyWindow::new(study), saved }
    }
}

/// The study a project document carries (`null` when it has none).
pub fn saved_study(document: &Value) -> Value {
    document.get("suspension_kinematics").cloned().unwrap_or(Value::Null)
}

/// One field of the primary-dimensions form: schematic letter, geometry key, angle?
/// The label is the message `field.<key>`.
pub struct Field {
    pub letter: &'static str,
    pub key: &'static str,
    pub angle: bool,
}

impl Field {
    pub fn label(&self, lang: Lang) -> &'static str {
        lang.t(&format!("field.{}", self.key))
    }
}

pub const PRIMARY: &[Field] = &[
    Field { letter: "A", key: "reach", angle: false },
    Field { letter: "B", key: "stack", angle: false },
    Field { letter: "C", key: "head_angle", angle: true },
    Field { letter: "D", key: "seat_angle", angle: true },
    Field { letter: "E", key: "chainstay", angle: false },
    Field { letter: "F", key: "bb_drop", angle: false },
];

/// What a drag on the drawing moves.
#[derive(Clone, Debug, PartialEq)]
pub enum DragTarget {
    /// Scrub a standard reading (its id).
    Reading(&'static str),
    /// Move a standard reading to another lane by its dimension line (Studio's
    /// grip): steps of `spacing` points along `axis`, within `min..=max`.
    Lane { id: &'static str, axis: [f64; 2], spacing: f64, min: i64, max: i64 },
    /// Move a drawing node (its id).
    Node(String),
    /// Edit one signed chainstay bend offset along the plan's Y axis.
    PlanBend { id: String, scale: f32, ghost: Vec<[f32; 2]> },
}

/// A drag in progress on the drawing. Every step re-solves from `base`, so the
/// gesture is one undo step and a value the solver refuses leaves the last good one.
pub struct Drag {
    pub target: DragTarget,
    /// Pointer position where it started, in points.
    pub start: Pos2,
    /// The reading's value or the node's position when it started.
    pub start_value: f64,
    pub start_xy: [f32; 2],
    pub base: Value,
    pub scene: Value,
    /// The last value or position sent to the solver.
    pub last: Option<[f64; 2]>,
    /// Some value along the way could not be solved; the last valid one stays.
    pub limited: bool,
    pub rejection: Option<String>,
}

/// Zoom limits of the canvas, in points per drawing millimetre.
pub const MIN_SCALE: f32 = 0.02;
pub const MAX_SCALE: f32 = 40.0;
/// One keyboard zoom step (⌘+ / ⌘−) and one mouse-wheel notch.
pub const ZOOM_STEP: f32 = 1.25;

/// Where the drawing sits on the canvas: the drawing point (mm) shown at the centre
/// of the work area and the zoom (points per mm). Panels never change it (§3.7);
/// only Fit view, a new or opened project, a UI scale change and the user's own
/// zoom and pan do.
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

    /// Zoom by `factor` keeping the drawing point under `at` (screen) where it is.
    pub fn zoom_at(&mut self, work: Rect, at: Pos2, factor: f32) {
        let new_scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let d = at - work.center();
        let p = [self.center[0] + d.x / self.scale, self.center[1] + d.y / self.scale];
        self.center = [p[0] - d.x / new_scale, p[1] - d.y / new_scale];
        self.scale = new_scale;
    }

    /// Move the drawing by `delta` screen points.
    pub fn pan(&mut self, delta: egui::Vec2) {
        self.center[0] -= delta.x / self.scale;
        self.center[1] -= delta.y / self.scale;
    }
}

pub struct Raster {
    pub texture: Option<egui::TextureHandle>,
    pub key: (u64, u32, u32, u32, [u32; 4], bool),
}

/// A point picked on the sheet ([`BikeCraftApp::request_pick`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// A point in model millimetres: `[x_mm, z_mm]`, z up (Studio's
    /// `annotations.js` `pickView` point anchor).
    Point([f64; 2]),
    /// The side view's datum clicked within 16 points (Studio's datum anchor).
    Datum(String),
}

/// Geometry of the last frame, for tests and the ergonomic checks.
#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub(crate) params_focus: Option<(egui::Id, Rect)>,
    pub screen_size: egui::Vec2,
    pub layout: Option<Layout>,
    /// The drawing's own box on screen (the core's view box), or the A3 paper.
    pub sheet: Option<Rect>,
    /// The canvas behind the panels: the whole work area.
    pub canvas: Option<Rect>,
    /// Placed standard readings: id and label box.
    pub readings: Vec<(&'static str, Rect)>,
    /// Their dimension lines (Studio's grips), dragged to change lane.
    pub grips: Vec<(&'static str, Vec<Pos2>)>,
    /// Shown readings that found no room on the uncovered canvas.
    pub unplaced: Vec<&'static str>,
    /// Screen boxes of the drawing's drag handles (its nodes).
    pub handles: Vec<Rect>,
    /// Tube centre lines on screen, by part id (for selection tests).
    pub parts: Vec<(String, Vec<Pos2>)>,
    pub view_bar: Option<Rect>,
    /// The document tabs in the app bar.
    pub doc_tabs: Vec<Rect>,
    /// The open form window (studies, wizard, lab, catalog).
    pub window: Option<Rect>,
    /// Disegno: where the side view sits on the paper (its view box on screen).
    pub sheet_view: Option<Rect>,
    /// Bottom bar rect (collapsed strip or expanded history/measurements tables).
    pub bottom_bar: Option<Rect>,
    /// Actual rendered rectangles of active modal / overlay windows (Settings, Templates, Share, Archive, Import review, etc.).
    pub overlays: Vec<Rect>,
    /// Final painted rectangles of active floating toasts.
    pub toasts: Vec<Rect>,
    /// Inline bottom-bar toast fallback rectangle when no floating canvas zone was clear.
    pub toast_fallback: Option<Rect>,
    /// Motor/battery clearance envelopes and their legend on the side canvas.
    pub power_unit: Vec<Rect>,
    pub power_unit_legend: Option<Rect>,
}

static NEXT_DOC_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// One open project: its document, file, history, drawing, view and panel.
pub struct Doc {
    /// Stable id for the tab (egui ids, saves that finish after a tab switch), unique
    /// in the process: caches keyed by it outlive an app (tests make many).
    pub id: u64,
    /// The document shown: the history's current step, or the live result of a drag
    /// in progress (committed when the drag ends).
    pub document: Value,
    pub path: Option<PathBuf>,
    /// Undo and redo over every edit, with the revision on disk (`bikecraft-host`).
    pub history: History,
    pub drawing: Drawing,
    pub prepared: Vec<raster::Prepared>,
    /// Per workspace (Progetto, Disegno); `None` fits on the next frame.
    pub views: [Option<ViewXf>; 2],
    pub plan_view: Option<ViewXf>,
    plan_family: Option<&'static str>,
    pub panel: Option<ParamPanel>,
    pub paused_run: Option<Box<crate::size_run::Editor>>,
    /// The selected tube (an `editable_parts` id), highlighted on the drawing.
    pub selected: Option<String>,
    /// The project-tree groups the user collapsed in this tab (keys from `tree.rs`);
    /// every group starts expanded.
    pub tree_closed: BTreeSet<String>,
    /// The Disegno canvas's state for this tab (U4 P1, `sheet.rs`).
    pub sheet: crate::sheet::State,
    /// The 3D view's state for this tab (U4 P5, `model3d.rs`).
    pub model: crate::model3d::State,
}

impl Doc {
    pub fn dirty(&self) -> bool {
        self.history.dirty()
    }

    pub fn name(&self, lang: Lang) -> String {
        let name = if self.drawing.name.is_empty() { lang.t("untitled").to_string() } else { self.drawing.name.clone() };
        match crate::size_run::active(&self.document) {
            Some(m) => format!("{} · {}", name, m["label"].as_str().unwrap_or_default()),
            None => name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: f64,
    pub(crate) paused_at: Option<f64>,
    pub undo: Option<u64>,
    pub(crate) undo_label: Option<&'static str>,
}

/// A question waiting in a modal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// Save the changes of this document before closing its tab?
    Close(u64),
    /// Quit with unsaved projects?
    Quit,
}

pub struct BikeCraftApp {
    ctx: egui::Context,
    pub(crate) announcements: crate::a11y::Announcements,
    pub engine: Engine,
    pub settings: Settings,
    #[cfg(target_family = "wasm")]
    web_recents: io::web::Recents,
    pub tokens: Tokens,
    pub screen: Screen,
    pub workspace: usize,
    pub tabs: [usize; 3],
    pub docs: Vec<Doc>,
    pub active: usize,
    /// Bumped whenever the drawing to rasterise changes (redraw, theme, tab switch).
    pub generation: u64,
    pub raster: Raster,
    pub drag: Option<Drag>,
    pub pending_cmd: Option<&'static str>,
    /// The reading to open when `pending_cmd` is "dimension".
    pub pending_reading: Option<&'static str>,
    /// The tube to open when `pending_cmd` is "tube_inspector".
    pub pending_tube: Option<String>,
    /// A button that needs another panel, pressed while this one had pending
    /// changes: `(its panel, its key)`, pressed again after Apply or Discard
    /// (a pinned part's Update, Add your own).
    pub pending_action: Option<(&'static str, String)>,
    /// Destinations held while a stay-specific pending prompt is open.
    pub pending_tab: Option<usize>,
    pub pending_home: bool,
    pub pending_close: Option<usize>,
    /// Dimensioni principali and the Riferimenti panel read the frame axes instead
    /// of the ground (Studio's reference select; back to the ground on load).
    pub reference_frame: bool,
    pub view3d: bool,
    /// eframe's wgpu device and queue, for the 3D view (U4 P5); `None` in tests.
    pub wgpu: Option<eframe::egui_wgpu::RenderState>,
    pub settings_open: bool,
    pub settings_page: settings::Page,
    pub search: String,
    pub link_dialog: Option<String>,
    /// The project archive window ([`crate::project_windows`]).
    pub archive: Option<crate::project_windows::ArchiveWindow>,
    /// The encrypted sharing window; its keys go when it closes.
    pub share: Option<crate::project_windows::ShareWindow>,
    /// The reusable templates window.
    pub templates: Option<crate::project_windows::TemplatesWindow>,
    /// Where the archive lives: `localStorage` in the browser, a data folder natively.
    pub store: Box<dyn crate::store::Store>,
    pub import_review: Option<ImportReview>,
    /// The Settings window's search text.
    pub settings_query: String,
    dialog_focus: DialogFocus,
    pub about_open: bool,
    /// The bike wizard's draft while its window is open (Start page, #188).
    pub wizard: Option<crate::wizard::Wizard>,
    pub toasts: Vec<Toast>,
    pub prompt: Option<Prompt>,
    /// Close this document as soon as its save finishes.
    pub close_after_save: Option<u64>,
    /// The user confirmed quitting with unsaved changes.
    quit_confirmed: bool,
    pub starters: Vec<(String, String, String)>,
    pub examples: Vec<(&'static str, Value)>,
    pub probe: Probe,
    pub class: SizeClass,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// The file a panel asked for ([`Self::pick_panel_file`]), while its action runs.
    panel_file: Option<(String, Vec<u8>)>,
    /// The panel that asked for a point on the sheet and its action key
    /// ([`Self::request_pick`]).
    pick_request: Option<(&'static str, &'static str)>,
    /// The point the user picked, while that action runs.
    pick: Option<Pick>,
    /// The last point picked (kept after its action ran; the pick tests read it).
    pub last_pick: Option<Pick>,
    applied_style: Option<(bool, bikecraft_ui_kit::Accent)>,
    applied_lang: Lang,
    /// The fetched-table revision already drawn.
    applied_i18n: u64,
    /// Set after the first frame has been drawn (web: tells the page to drop its loader).
    pub frames: u64,
    /// Frames left in which the text of the S that focused the command search is
    /// dropped (it can arrive a frame after the key, in the browser too).
    search_key_text: u8,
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
    unix_now_ms() / 1000
}

/// Milliseconds since the Unix epoch.
pub fn unix_now_ms() -> u64 {
    #[cfg(not(target_family = "wasm"))]
    return std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    #[cfg(target_family = "wasm")]
    return js_sys::Date::now() as u64;
}

pub use bikecraft_host::utc_date as date;

/// Options read from the environment (native) or the page address (web), for
/// screenshots and smokes: theme, lang, screen, panel, view, scale, tab, workspace.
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

/// Shortcut texts use macOS symbols on macOS (native, or a Mac browser).
pub fn mac(ctx: &egui::Context) -> bool {
    ctx.os() == egui::os::OperatingSystem::Mac
}

impl BikeCraftApp {
    /// A new app on the Start page with no project open. `native_menu` installs the
    /// macOS menu bar (not in tests).
    pub fn new(ctx: &egui::Context, mut settings: Settings, native_menu: bool) -> Self {
        theme::install_fonts(ctx, Some(crate::engine::drawing_font()));
        // The app has its own UI scale setting; ⌘+ / ⌘− zoom the drawing instead.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        match env("theme").as_deref() {
            Some("dark") => settings.theme = ThemeMode::Dark,
            Some("light") => settings.theme = ThemeMode::Light,
            Some("system") => settings.theme = ThemeMode::System,
            _ => {}
        }
        if let Some(l) = env("lang").as_deref().and_then(Lang::from_code) {
            settings.lang = l;
        }
        if let Some(s) = env("scale").and_then(|s| s.parse::<f32>().ok()) {
            settings.ui_scale = s;
        }
        let engine = Engine::new().expect("engine");
        let (tx, rx) = channel();
        #[cfg(target_os = "macos")]
        let menu = native_menu.then(|| crate::menu::NativeMenu::install(settings.lang, tx.clone(), ctx.clone()));
        #[cfg(not(target_os = "macos"))]
        let _ = native_menu;
        let examples = EXAMPLES.iter().filter_map(|(n, s)| Some((*n, serde_json::from_str(s).ok()?))).collect();
        let lang = settings.lang;
        let mut app = Self {
            ctx: ctx.clone(),
            starters: Vec::new(),
            engine,
            tokens: Tokens::light(),
            screen: Screen::Home,
            workspace: 0,
            tabs: [0; 3],
            docs: Vec::new(),
            active: 0,
            generation: 0,
            raster: Raster { texture: None, key: (u64::MAX, 0, 0, 0, [0; 4], false) },
            drag: None,
            pending_cmd: None,
            pending_reading: None,
            pending_tube: None,
            pending_action: None,
            pending_tab: None,
            pending_home: false,
            pending_close: None,
            reference_frame: false,
            view3d: false,
            wgpu: None,
            settings_open: false,
            settings_page: settings::Page::General,
            search: String::new(),
            link_dialog: None,
            archive: None,
            share: None,
            templates: None,
            store: crate::store::default_store(),
            import_review: None,
            settings_query: String::new(),
            dialog_focus: DialogFocus::default(),
            about_open: false,
            wizard: None,
            announcements: Default::default(),
            toasts: Vec::new(),
            prompt: None,
            close_after_save: None,
            quit_confirmed: false,
            examples,
            probe: Probe::default(),
            class: SizeClass::of(ctx.content_rect().width()),
            tx,
            rx,
            panel_file: None,
            pick_request: None,
            pick: None,
            last_pick: None,
            applied_style: None,
            applied_lang: lang,
            applied_i18n: i18n::revision(),
            frames: 0,
            search_key_text: 0,
            settings,
            #[cfg(target_family = "wasm")]
            web_recents: io::web::Recents::load(),
            #[cfg(target_os = "macos")]
            menu,
        };
        app.starters = app.localised_starters();
        // The web build fetches languages it does not embed; native has them all.
        i18n::ensure_loaded(lang, ctx);
        if env("screen").as_deref() == Some("work") || env("workspace").is_some() || env("panel").is_some() {
            app.open_sample();
        }
        if let Some(ws) = env("workspace").and_then(|w| w.parse::<usize>().ok()) {
            app.workspace = ws.min(WORKSPACES.len() - 1);
        }
        if let Some(cmd) = env("panel") {
            if let Some(c) = commands::find(&cmd) {
                app.open_command(c.id);
            }
            // The panel's view: Parts → My parts with `view=mine`.
            if let Some(view) = env("view") {
                if cmd == "from_catalog" && view == "rear_dropout" {
                    app.form_select("slot", view);
                } else if cmd == "from_catalog" && matches!(view.as_str(), "mine" | "shapes") {
                    app.form_select("view", view);
                } else if !matches!(cmd.as_str(), "from_catalog" | "parts_library") {
                    app.form_select("view", view);
                }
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
            for d in &mut self.docs {
                d.views = [None; 2];
                d.plan_view = None;
            }
        }
        // A fetched web table that failed: say so and keep the interface in English.
        while let Some((lang, _)) = i18n::take_failure() {
            if lang == self.settings.lang {
                self.settings.lang = if lang == Lang::En { Lang::It } else { Lang::En };
                self.toast(
                    self.lang().f("language_load_failed", &[("language", lang.native_name()), ("fallback", self.lang().native_name())]),
                    true,
                );
            }
        }
        let revision = i18n::revision();
        if self.applied_lang != self.settings.lang {
            self.applied_lang = self.settings.lang;
            self.applied_i18n = revision;
            i18n::ensure_loaded(self.settings.lang, ctx);
            self.relabel();
        } else if self.applied_i18n != revision {
            // A fetched table arrived: draw again with its text.
            self.applied_i18n = revision;
            self.relabel();
        }
    }

    /// Rewrites the texts computed once: starter names, menus, drawing labels.
    fn relabel(&mut self) {
        self.starters = self.localised_starters();
        #[cfg(target_os = "macos")]
        if let Some(m) = &self.menu {
            m.localise(self.settings.lang);
        }
        // The drawing's labels follow the language: redraw every open project.
        for i in 0..self.docs.len() {
            self.redraw_doc(i);
        }
        // Texts that arrive late (a fetched language, My parts) keep what is typed.
        self.refresh_draft();
    }

    /// Starter projects (id, name, description) in the interface language: Studio's
    /// `preset.<id>` messages, else the core's own text.
    fn localised_starters(&self) -> Vec<(String, String, String)> {
        let lang = self.lang();
        self.engine
            .starters()
            .into_iter()
            .map(|starter| {
                let id = starter.id;
                if let (Some(family), Some(size)) = (starter.archetype, starter.size) {
                    let name = format!("metalStarter.{family}");
                    let help = format!("metalStarter.{family}Help");
                    if Lang::It.has(&name) && Lang::It.has(&help) {
                        return (id, lang.f(&name, &[("size", &size)]), lang.t(&help).to_owned());
                    }
                }
                let name = format!("preset.{id}");
                let help = format!("preset.{id}Help");
                let pick = |key: &str, fallback: String| if lang.has(key) { lang.t(key).to_string() } else { fallback };
                (id, pick(&name, starter.label), pick(&help, starter.description))
            })
            .collect()
    }

    // ----- documents ------------------------------------------------------------------

    pub fn lang(&self) -> Lang {
        self.settings.lang
    }

    pub fn has_doc(&self) -> bool {
        !self.docs.is_empty()
    }

    /// The active project. Only call with a project open ([`Self::has_doc`]).
    pub fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    pub fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    pub fn doc_index(&self, id: u64) -> Option<usize> {
        self.docs.iter().position(|d| d.id == id)
    }

    pub fn dirty(&self) -> bool {
        self.has_doc() && self.doc().dirty()
    }

    pub fn doc_name(&self) -> String {
        if self.has_doc() {
            self.doc().name(self.lang())
        } else {
            self.lang().t("no_project").to_string()
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.notify(text, if error { ToastKind::Error } else { ToastKind::Success });
    }

    pub fn notify(&mut self, text: impl Into<String>, kind: ToastKind) {
        let text = text.into();
        // The same message again restarts its timer instead of stacking.
        self.toasts.retain(|t| t.text != text);
        self.announcements.toast = true;
        self.toasts.push(Toast { text, kind, at: now_ms(), paused_at: None, undo: None, undo_label: None });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn redraw_doc(&mut self, i: usize) {
        let lang = self.lang().code();
        match self.engine.side(&self.docs[i].document, lang) {
            Ok(d) => {
                self.docs[i].prepared = raster::prepare(&d);
                self.docs[i].drawing = d;
                self.generation += 1;
            }
            Err(e) => self.toast(e, true),
        }
    }

    pub fn redraw(&mut self) {
        if self.has_doc() {
            self.redraw_doc(self.active);
        }
    }

    /// Open `document` in a new tab (or switch to the tab that already has `path`).
    /// The document is normalised as Studio does on open; `kind` names the first
    /// history step; `saved`: it counts as on disk (opened, or new and untouched).
    /// Imported projects start unsaved, as in Studio. False when it does not solve.
    pub fn load(&mut self, document: Value, path: Option<PathBuf>, kind: &str, saved: bool) -> bool {
        if let Some(i) = path.as_ref().and_then(|p| self.docs.iter().position(|d| d.path.as_ref() == Some(p))) {
            self.switch_to(i);
            self.screen = Screen::Work;
            return true;
        }
        let document = match self.engine.normalize(&document) {
            Ok(d) => d,
            Err(e) => {
                let msg = self.host_error(&e);
                self.toast(msg, true);
                return false;
            }
        };
        let drawing = match self.engine.side(&document, self.lang().code()) {
            Ok(d) => d,
            Err(e) => {
                self.toast(e, true);
                return false;
            }
        };
        let doc = Doc {
            id: NEXT_DOC_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            history: History::new(document.clone(), kind, "", saved),
            document,
            path,
            prepared: raster::prepare(&drawing),
            drawing,
            views: [None; 2],
            plan_view: None,
            plan_family: None,
            panel: None,
            paused_run: None,
            selected: None,
            tree_closed: BTreeSet::new(),
            sheet: Default::default(),
            model: Default::default(),
        };
        self.cancel_drag();
        self.docs.push(doc);
        self.active = self.docs.len() - 1;
        self.reference_frame = false;
        self.generation += 1;
        self.screen = Screen::Work;
        self.workspace = 0;
        true
    }

    /// A host error in the interface language: Studio's message for its key when
    /// there is one, else the host's own text.
    pub fn host_error(&self, e: &HostError) -> String {
        let lang = self.lang();
        match e.key.as_str() {
            "import.error.number" => {
                let key = e.message.split('«').nth(1).and_then(|r| r.split('»').next()).unwrap_or("");
                lang.f("import.error.number", &[("key", key)])
            }
            k if lang.has(k) => lang.f(k, &[("detail", &e.message)]),
            k if k.starts_with("import.") => lang.f("import.unknownError", &[("detail", &e.message)]),
            _ => e.message.clone(),
        }
    }

    /// The bundled reference frame in a new tab (smokes, tests, `BIKECRAFT_SCREEN=work`).
    pub fn open_sample(&mut self) {
        self.load(Engine::sample_document(), None, "example", true);
    }

    /// Drop a drag in progress and put back the committed document it was changing,
    /// so the drawing never shows geometry that the history (and Save) lacks.
    pub(crate) fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            if self.has_doc() && self.doc().document != drag.base {
                self.doc_mut().document = drag.base;
                self.redraw();
            }
        }
    }

    pub fn switch_to(&mut self, i: usize) {
        // A change waiting for the library's lock keeps its tab until it has
        // run or is stopped.
        let i = if crate::forms::componenti::deferred::parked(self) { self.active } else { i };
        if i < self.docs.len() && i != self.active {
            if crate::workspace::plan_door::stay_pending(self) {
                self.pending_tab = Some(i);
                self.pending_cmd = Some(DISMISS);
                return;
            }
            self.cancel_drag();
            self.revert_and_close_panel();
            self.active = i;
            self.pending_cmd = None;
            self.pending_action = None;
            self.generation += 1;
        }
        if self.has_doc() {
            self.screen = Screen::Work;
        }
    }

    /// Close tab `i`, asking first when it has unsaved changes.
    pub fn request_close(&mut self, i: usize) {
        if i == self.active && crate::workspace::plan_door::stay_pending(self) {
            self.pending_close = Some(i);
            self.pending_cmd = Some(DISMISS);
            return;
        }
        if i == self.active {
            self.revert_and_close_panel();
        }
        let Some((id, dirty)) = self.docs.get(i).map(|d| (d.id, d.dirty())) else { return };
        // Another tab waits for the change in view to run or be stopped.
        if i != self.active && crate::forms::componenti::deferred::parked(self) {
            return;
        }
        // My parts' unsaved work, or a change waiting for the library, is in
        // the panel, not the project: the panel asks or waits first, and the
        // tab closes on the next ×.
        if self.docs[i].panel.as_ref().is_some_and(crate::forms::componenti::deferred::unsaved) {
            self.switch_to(i);
            self.dismiss_panel();
            return;
        }
        if dirty {
            self.switch_to(i);
            self.prompt = Some(Prompt::Close(id));
        } else {
            self.close_doc(i);
        }
    }

    /// Close tab `i` without asking.
    pub fn close_doc(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        self.cancel_drag();
        crate::forms::compare_door::close_tab(self.docs.remove(i).id);
        if self.active > i || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.pending_cmd = None;
        self.pending_action = None;
        self.generation += 1;
        if self.docs.is_empty() {
            self.screen = Screen::Home;
            self.active = 0;
        }
    }

    /// Save document `i`: straight to its file on native, else through the dialog
    /// (a download in the browser). The result arrives as `Msg::Saved`.
    pub fn save_doc(&mut self, i: usize, ctx: &egui::Context, ask: bool) {
        if i == self.active && crate::workspace::plan_door::stay_pending(self) {
            let message = self.lang().t("plan.pending").to_string();
            self.toast(message, true);
            return;
        }
        crate::workspace::clear_plan_nudges(ctx);
        let Some(d) = self.docs.get(i) else { return };
        // The committed document, byte-identical to what Studio would save.
        let bytes = bikecraft_host::project::save(d.history.document());
        let revision = d.history.revision().to_string();
        let id = d.id;
        #[cfg(not(target_family = "wasm"))]
        let checkpoint = self.frame_save_checkpoint();
        #[cfg(not(target_family = "wasm"))]
        if !ask {
            if let Some(path) = d.path.clone() {
                match io::write_now(&path, &bytes) {
                    Ok(()) => {
                        let _ = self.tx.send(Msg::Saved { doc: id, label: String::new(), path: Some(path), revision, checkpoint });
                    }
                    Err(e) => self.toast(e, true),
                }
                return;
            }
        }
        let _ = ask;
        let name = io::file_name_for(&d.name(self.lang()));
        #[cfg(not(target_family = "wasm"))]
        let revision = (revision, checkpoint);
        io::pick_save(self.tx.clone(), ctx.clone(), id, d.path.clone(), name, bytes, revision);
    }

    #[cfg(not(target_family = "wasm"))]
    #[doc(hidden)]
    pub fn frame_save_checkpoint(&self) -> Option<io::FrameSaveCheckpoint> {
        let d = self.doc();
        // Colours folds like the frame panels, so an in-flight save protects its
        // captured step the same way.
        let p = d.panel.as_ref().filter(|p| frame_panel_session(p.cmd) || p.cmd == "colours")?;
        let session = p.session.as_ref()?;
        if session.rev != d.history.revision() || !d.history.dirty() {
            return None;
        }
        d.history.save_checkpoint().map(|checkpoint| (p.opened, checkpoint))
    }

    /// Record a change as a new undo step (dropping any redo steps). `kind` and
    /// `detail` name it in the history ([`step_label`]).
    pub fn commit(&mut self, document: Value, kind: &str, detail: &str) {
        self.commit_step(document, kind, detail);
    }

    pub(crate) fn commit_step(&mut self, document: Value, kind: &str, detail: &str) -> bool {
        self.record_step(document, kind, detail, false)
    }

    pub(crate) fn record_step(&mut self, document: Value, kind: &str, detail: &str, replace_tip: bool) -> bool {
        let d = self.doc_mut();
        let changed =
            if replace_tip { d.history.replace_unsaved_tip(document, kind, detail) } else { d.history.commit(document, kind, detail) };
        self.recorded(changed);
        changed
    }

    /// A panel's instant edit of field `key` (`old` before, `detail` its name): the
    /// first one of an open panel is a new undo step, the later ones fold into it, so
    /// a session is one step. The step is named by its fields, each once with its
    /// last value, and by none that is back at its start value.
    pub(crate) fn commit_panel(&mut self, document: Value, kind: &str, edit: (&str, &str, &str, &str)) {
        let (key, old, value, detail) = edit;
        let d = self.doc();
        let session = self.panel().and_then(|p| p.session.clone());
        let live = session.filter(|s| s.rev == d.history.revision() && d.history.dirty());
        let (len, folding) = (d.history.steps().len(), live.is_some());
        let mut edits = live.map(|s| s.edits).unwrap_or_default();
        match edits.iter().position(|e| e.0 == key) {
            Some(i) if edits[i].1 == value => drop(edits.remove(i)),
            Some(i) => edits[i].2 = detail.into(),
            None => edits.push((key.into(), old.into(), detail.into())),
        }
        let named = if edits.is_empty() { detail.into() } else { edits.iter().map(|e| e.2.as_str()).collect::<Vec<_>>().join(" · ") };
        self.record_step(document, kind, &named, folding);
        // A session that undid itself left no step: the next edit starts a new one.
        let d = self.doc();
        let session = (d.history.steps().len() >= len).then(|| PanelSession { rev: d.history.revision().to_string(), edits });
        if let Some(p) = self.panel_mut() {
            p.session = session;
        }
    }

    /// Fold mount-then-edit and repeated Apply commits from one opening of a panel
    /// into a single undo step while the panel stays open on that revision.
    pub(crate) fn commit_form_session(&mut self, document: Value, kind: &str, detail: &str) -> bool {
        let d = self.doc();
        let live = self.panel().and_then(|p| p.session.clone()).filter(|s| s.rev == d.history.revision() && d.history.dirty());
        let (len, folding) = (d.history.steps().len(), live.is_some());
        let mut edits = live.map(|s| s.edits).unwrap_or_default();
        if !detail.is_empty() && edits.last().is_none_or(|e| e.2 != detail) {
            edits.push((kind.into(), String::new(), detail.into()));
        }
        let named = if edits.is_empty() { detail.into() } else { edits.iter().map(|e| e.2.as_str()).collect::<Vec<_>>().join(" · ") };
        if kind == "profile" {
            if let Some(p) = self.panel_mut() {
                p.sel.remove("rows.base");
                p.sel.remove("rows.stations");
                p.sel.remove("rows.bends");
            }
        }
        let changed = self.record_step(document, kind, &named, folding);
        let d = self.doc();
        let active = if folding { d.history.steps().len() >= len } else { changed };
        let session = active.then(|| PanelSession { rev: d.history.revision().to_string(), edits });
        if let Some(p) = self.panel_mut() {
            p.session = session;
        }
        changed
    }

    fn recorded(&mut self, changed: bool) {
        let d = self.doc_mut();
        d.document = d.history.document().clone();
        if changed {
            let id = d.id;
            self.toasts.retain(|toast| toast.undo != Some(id));
        }
        self.redraw();
        self.reset_draft();
    }

    /// Whether the open panel holds an active unapplied session-revert snapshot.
    pub fn has_session_revert(&self) -> bool {
        self.has_doc()
            && self
                .panel()
                .and_then(|p| p.session_revert.as_ref())
                .is_some_and(|r| r.rev == self.doc().history.revision() && self.doc().history.dirty() && !self.doc().history.can_redo())
    }

    #[inline(never)]
    fn revert_and_close_panel(&mut self) {
        if self.has_doc() && self.revert_session_if_unapplied() {
            self.close_panel();
        }
    }

    /// Revert unapplied session additions back to the saved snapshot (popping the temporary tip
    /// cleanly when nothing was applied yet). Returns true when a revert occurred.
    #[inline(never)]
    pub(crate) fn revert_session_if_unapplied(&mut self) -> bool {
        let valid = self.has_session_revert() && self.doc().history.can_undo();
        let Some((cmd, revert)) = self.panel_mut().and_then(|p| Some((p.cmd, p.session_revert.take()?))).filter(|_| valid) else {
            return false;
        };
        let steps_before = self.doc().history.steps().len();
        self.doc_mut().history.replace_unsaved_tip(revert.doc, cmd, &revert.detail);
        let steps_after = self.doc().history.steps().len();
        let new_rev = self.doc().history.revision().to_string();
        if let Some(p) = self.panel_mut() {
            if steps_after < steps_before {
                p.session = None;
            } else if let Some(s) = p.session.as_mut() {
                s.rev = new_rev;
            }
        }
        self.recorded(true);
        true
    }

    /// Undo or redo to history step `index`.
    pub fn go_to(&mut self, index: usize) {
        if crate::workspace::plan_door::stay_pending(self) {
            let message = self.lang().t("plan.pending").to_string();
            self.set_panel_error(Some(message));
            return;
        }
        crate::workspace::plan_door::end_stay(self);
        self.cancel_drag();
        let d = self.doc_mut();
        if d.history.go_to(index) {
            d.document = d.history.document().clone();
            if let Some(p) = d.panel.as_mut() {
                p.session_revert = None;
                if p.cmd == "special" || crate::forms::studi::persists(p.cmd) {
                    p.sel.clear();
                    p.session = None;
                } else if p.cmd == "colours" {
                    p.session = None;
                }
            }
            let id = d.id;
            self.toasts.retain(|toast| toast.undo != Some(id));
            self.redraw();
            self.reset_draft();
        }
    }

    // ----- parameter panel ------------------------------------------------------------

    /// Display an editable value in its current units and precision.
    pub fn value_text(&self, key: &str, v: f64) -> String {
        if key == "seat_angle" {
            return self.lang().number(v, 1);
        }
        let unit = if key.ends_with("_angle") { crate::forms::Unit::Deg } else { crate::forms::Unit::Mm };
        crate::forms::format(self.lang(), self.settings.units, unit, v)
    }

    /// A field's value as shown: the posed (ground) reading, as Studio's default
    /// reference and the drawing's readings, or the frame value without one; with
    /// the frame reference, the reference fields on the frame axes.
    pub fn field_text(&self, f: &Field) -> String {
        self.value_text(f.key, Engine::field_value(&self.doc().drawing, f.key, self.reference_frame).unwrap_or(f64::NAN))
    }

    /// The form of a [`crate::forms`] panel as it stands.
    pub fn form(&self) -> Option<crate::forms::Form> {
        let p = self.panel()?;
        if p.cmd == "dimension" {
            return Some(crate::forms::tubi::section::inspector(&crate::forms::ciclista::context(self), p.sel.get("member")?));
        }
        if !crate::forms::has_form(p.cmd) {
            return None;
        }
        Some(crate::forms::build(self, p.cmd, &p.sel))
    }

    /// The current value of standard reading `id` on the drawing.
    pub fn reading_value(&self, id: &str) -> Option<f64> {
        bikecraft_presentation::standard_dimensions::readings(&self.doc().drawing.scene).into_iter().find(|r| r.id == id).map(|r| r.value)
    }

    fn panel_texts(&self) -> Vec<String> {
        self.panel_fields().1.into_iter().map(|(_, text)| text).collect()
    }

    /// The open panel's field keys (forms only), and each field's text edit id
    /// and shown text.
    fn panel_fields(&self) -> (Vec<String>, Vec<(egui::Id, String)>) {
        let id = egui::Id::NULL;
        match self.panel() {
            Some(p) if p.cmd == "primary" => {
                (Vec::new(), PRIMARY.iter().map(|f| (id.with(("primary-field", f.key)), self.field_text(f))).collect())
            }
            Some(ParamPanel { cmd: "dimension", target: Some(key), sel, .. }) if !sel.contains_key("member") => (
                Vec::new(),
                vec![(id.with(("reading-field", key)), self.reading_value(key).map_or_else(String::new, |v| self.value_text(key, v)))],
            ),
            Some(_) => self
                .form()
                .map(|f| {
                    f.fields
                        .into_iter()
                        .map(|f| {
                            let text = if matches!(f.kind, crate::forms::Kind::Info) { String::new() } else { f.value };
                            (f.key.clone(), (id.with(("form-field", &f.key)), text))
                        })
                        .unzip()
                })
                .unwrap_or_default(),
            None => Default::default(),
        }
    }

    /// [`Self::reset_draft`] for a form that changed under the typing (a
    /// filter, or texts and fields that arrived later): what was typed or
    /// picked stays on its field while the form has it, a choice while it
    /// still offers it.
    pub fn refresh_draft(&mut self) {
        crate::forms::diagram::remember_cockpit_draft(self);
        let edits: Vec<(String, String)> = self
            .panel()
            .map(|p| {
                let typed = p.draft_keys.iter().zip(&p.draft_base).zip(&p.draft);
                typed.filter(|((_, base), text)| base.trim() != text.trim()).map(|((key, _), text)| (key.clone(), text.clone())).collect()
            })
            .unwrap_or_default();
        self.reset_draft();
        crate::forms::diagram::restore_cockpit_draft(self);
        if edits.is_empty() {
            return;
        }
        let Some(form) = self.form() else { return };
        let Some(p) = self.panel_mut() else { return };
        for (key, text) in edits {
            let Some(i) = form.fields.iter().position(|f| f.key == key) else { continue };
            let offered = match &form.fields[i].kind {
                crate::forms::Kind::Choice(options) | crate::forms::Kind::Chips(options) => options.iter().any(|(v, _)| *v == text),
                _ => true,
            };
            if let (true, Some(draft)) = (offered, p.draft.get_mut(i)) {
                *draft = text;
            }
        }
    }

    pub fn reset_draft(&mut self) {
        if !self.has_doc() {
            return;
        }
        let (keys, fields) = self.panel_fields();
        let texts: Vec<_> = fields
            .into_iter()
            .map(|(id, text)| {
                if let Some(mut state) = egui::TextEdit::load_state(&self.ctx, id) {
                    state.clear_undoer();
                    egui::TextEdit::store_state(&self.ctx, id, state);
                }
                text
            })
            .collect();
        let d = self.doc_mut();
        let saved = saved_study(&d.document);
        if let Some(p) = &mut d.panel {
            if p.cmd == "shoes" {
                p.sel.remove("fore_aft_ref_synced");
            }
            // The stay being edited is also the one highlighted on the drawing.
            if matches!(p.cmd, "chainstays" | "seatstays") {
                let side = if texts.first().is_some_and(|s| s == "true") {
                    p.sel.get("side").map(String::as_str).unwrap_or("drive")
                } else {
                    "drive"
                };
                d.selected = Some(format!("{}_{side}", p.cmd.trim_end_matches('s')));
            }
            p.draft_keys = keys;
            p.draft_base = texts.clone();
            p.draft = texts;
            p.error = None;
            // The study keeps its draft across unrelated edits and reopens when
            // the saved study changes (undo, redo). After its own Apply or
            // Detach the window already shows the saved study: it stays, with
            // its travel sample, and so does Undo after Detach.
            if p.cmd == KINEMATICS {
                match &mut p.study {
                    Some(s) if s.saved == saved => {}
                    Some(s) => {
                        if s.window.follow_saved(&saved) {
                            s.saved = saved;
                        } else {
                            p.study = Some(KinematicsPanel::open(&d.document));
                        }
                    }
                    None => p.study = Some(KinematicsPanel::open(&d.document)),
                }
            }
        }
        // The configurator keeps its draft until Apply or Cancel closes it.
        if self.panel().is_some_and(|p| p.cmd == DRIVE_CONFIG && p.drive.is_none()) && crate::forms::componenti::deferred::module_here() {
            let config = crate::forms::trasmissione::drive_door::open(self);
            if let Some(p) = self.panel_mut() {
                p.drive = Some(Box::new(config));
            }
        }
        // D6: a rebuilt draft is not a touch — the headset watcher compares
        // against these seen texts, so refresh them with every reset.
        if self.panel().is_some_and(|p| p.cmd == "headset") {
            crate::forms::diagram::seen_headset_draft(self);
        }
    }

    /// Keep a tube's existing reading and its stock summary in the same panel.
    /// The open panel is this tube's own (its highlight belongs to it).
    pub fn tube_panel_open(&self, member: &str) -> bool {
        self.panel().is_some_and(|p| match p.cmd {
            "dimension" => p.sel.get("member").is_some_and(|m| m == member),
            // The stays panels highlight their own stay (`chainstay_drive`, ...).
            "chainstays" | "seatstays" => member.strip_prefix(p.cmd.trim_end_matches('s')).is_some_and(|r| r.starts_with('_')),
            _ => false,
        })
    }

    /// Open a tube's panel and highlight it. With pending changes in the open
    /// panel the tube waits for the answer and the highlight stays where it is,
    /// so Cancel leaves the panel and its own highlight.
    pub fn open_tube(&mut self, member: &str) {
        if crate::forms::diagram::return_to_pending_wheel_side(self) {
            return;
        }
        if self.panel_holds() {
            self.pending_cmd = Some("tube_inspector");
            self.pending_tube = Some(member.into());
            return;
        }
        self.revert_session_if_unapplied();
        self.cancel_pick();
        self.doc_mut().selected = Some(member.into());
        let target = crate::workspace::part_reading(member);
        let mut p = ParamPanel::new("dimension", target, self.workspace);
        p.sel.insert("member".into(), member.into());
        self.doc_mut().panel = Some(p);
        self.reset_draft();
        self.set_params_collapsed(false);
    }

    /// Clicking a reading on the drawing or in the tree: the primary-dimensions
    /// panel on its field (A–F), or a one-field panel for any other reading.
    pub fn open_reading(&mut self, id: &'static str) {
        if let Some(i) = PRIMARY.iter().position(|f| f.key == id) {
            self.open_command("primary");
            if let Some(p) = self.panel_mut().filter(|p| p.cmd == "primary") {
                p.focus = Some(i);
            }
            return;
        }
        if !self.has_doc() || self.panel().is_some_and(|p| p.target == Some(id)) {
            self.set_params_collapsed(false);
            return;
        }
        if crate::forms::diagram::return_to_pending_wheel_side(self) {
            return;
        }
        if self.panel_holds() {
            self.pending_cmd = Some("dimension");
            self.pending_reading = Some(id);
            return;
        }
        self.revert_session_if_unapplied();
        self.cancel_pick();
        self.doc_mut().selected = None;
        self.doc_mut().panel = Some(ParamPanel { focus: Some(0), ..ParamPanel::new("dimension", Some(id), self.workspace) });
        self.reset_draft();
        self.set_params_collapsed(false);
    }

    pub fn panel(&self) -> Option<&ParamPanel> {
        self.docs.get(self.active).and_then(|d| d.panel.as_ref())
    }

    pub fn panel_mut(&mut self) -> Option<&mut ParamPanel> {
        self.docs.get_mut(self.active).and_then(|d| d.panel.as_mut())
    }

    pub(crate) fn plan_bend_dragging(&self) -> bool {
        matches!(&self.drag, Some(Drag { target: DragTarget::PlanBend { .. }, .. }))
    }

    /// The panel has typed values that differ from the document (or the
    /// kinematics window has edits it has not applied).
    pub fn panel_pending(&self) -> bool {
        if self.plan_bend_dragging() {
            return false; // The drag starts with a clean form and displays a temporary value.
        }
        if let Some(study) = self.panel().and_then(|p| p.study.as_ref()) {
            return study.window.has_edits();
        }
        if let Some(drive) = self.panel().and_then(|p| p.drive.as_ref()) {
            return drive.has_edits();
        }
        self.panel().is_some_and(|p| {
            (p.cmd == "special" && !p.sel.is_empty())
                || (p.cmd == "add_tube" && p.sel.contains_key("remove"))
                || (crate::forms::componenti::cockpit_panel(p.cmd) && !p.pending_drafts.is_empty())
                || p.draft.iter().zip(self.panel_texts()).any(|(d, shown)| d.trim() != shown)
        })
    }

    /// The panel holds what replacing it would lose: typed values, My parts'
    /// unsaved work, or a change waiting for the library's lock.
    pub fn panel_holds(&self) -> bool {
        use crate::forms::componenti::deferred;
        (self.panel_pending() && !crate::forms::componenti::in_saved_shapes(self))
            || crate::workspace::plan_door::stay_pending(self)
            || deferred::dirty(self)
            || deferred::parked(self)
    }

    /// Open a command's panel; with pending changes, ask first (rule 7).
    pub fn open_command(&mut self, cmd: &'static str) {
        if !self.has_doc() {
            return;
        }
        let panel_cmd = if cmd == "parts_library" { "from_catalog" } else { cmd };
        if self.panel().is_some_and(|p| p.cmd == panel_cmd) {
            if cmd == "parts_library" {
                self.form_select("view", "shapes".into());
            }
            self.set_params_collapsed(false);
            return;
        }
        if crate::forms::diagram::return_to_pending_wheel_side(self) {
            return;
        }
        if self.panel_holds() {
            self.pending_cmd = Some(cmd);
            return;
        }
        self.revert_session_if_unapplied();
        self.cancel_pick();
        // The highlight belongs to the panel that set it (the stays panels set it again).
        self.doc_mut().selected = None;
        let mut panel = ParamPanel::new(panel_cmd, None, self.workspace);
        if cmd == "parts_library" {
            panel.sel.insert("view".into(), "shapes".into());
        }
        if panel_cmd == "from_catalog" {
            crate::forms::componenti::parts_tabs::remember_invoker(&self.ctx);
        }
        if cmd == "rear_triangle" {
            if let Some(base) = self.doc().drawing.scene["metrics"]["wheelbase_mm"].as_f64() {
                panel.sel.insert("slide.opening".into(), base.to_string());
            }
        }
        self.doc_mut().panel = Some(panel);
        self.reset_draft();
        self.set_params_collapsed(false);
    }

    /// Open what was asked while the panel had pending changes (after Apply or Discard).
    pub fn open_pending(&mut self, next: &'static str) {
        match (next, self.pending_reading.take()) {
            (DISMISS, _) => {}
            ("dimension", Some(id)) => self.open_reading(id),
            ("tube_inspector", _) => {
                if let Some(id) = self.pending_tube.take() {
                    self.open_tube(&id);
                }
            }
            _ => {
                self.open_command(next);
                if let Some((cmd, key)) = self.pending_action.take() {
                    self.run_action(cmd, &key);
                }
            }
        }
    }

    /// The pending-changes question answered: Apply (`Some(true)`), Discard
    /// (`Some(false)`) or Cancel (`None`, the typed values stay).
    pub fn answer_pending(&mut self, answer: Option<bool>) {
        let Some(next) = self.pending_cmd else { return };
        let (tab, home, close) = (self.pending_tab, self.pending_home, self.pending_close);
        let go = match answer {
            Some(true) => self.apply_panel(),
            Some(false) => {
                crate::workspace::plan_door::discard_stay(self);
                self.revert_session_if_unapplied();
                crate::forms::diagram::clear_all_cockpit_drafts(self);
                true
            }
            None => false,
        };
        if go && crate::forms::diagram::return_to_pending_wheel_side(self) {
            self.pending_cmd = None;
            self.pending_action = None;
            return;
        }
        if go {
            if tab.is_some() || home || close.is_some() {
                self.doc_mut().panel = None;
                self.pending_cmd = None;
                self.pending_action = None;
                self.pending_tab = None;
                self.pending_home = false;
                self.pending_close = None;
                if let Some(index) = tab {
                    self.switch_to(index);
                } else if home {
                    self.screen = Screen::Home;
                } else if let Some(index) = close {
                    self.request_close(index);
                }
                return;
            }
            if next == DISMISS && self.panel().is_some_and(|p| p.cmd == "from_catalog") {
                self.close_panel();
            } else {
                self.doc_mut().panel = None;
                self.open_pending(next);
            }
        } else if answer == Some(true) && crate::forms::componenti::deferred::parked(self) {
            // Apply's save waits for the library's lock: where the user was
            // going waits with it ([`Self::after_wait`]).
            return;
        }
        self.pending_cmd = None;
        self.pending_action = None;
        self.pending_tab = None;
        self.pending_home = false;
        self.pending_close = None;
    }

    /// A change that waited for the library's lock has run: go where the user
    /// asked meanwhile (close, another panel). After a failure the panel stays
    /// with its error; with unsaved work left the pending question shows.
    pub fn after_wait(&mut self) {
        if self.pending_cmd.is_none() {
            return;
        }
        if self.panel().is_some_and(|p| p.error.is_some()) {
            self.pending_cmd = None;
            self.pending_reading = None;
            self.pending_action = None;
        } else if !self.panel_holds() {
            self.answer_pending(Some(false));
        }
    }

/// Apply the active panel and close only when no other wheel side holds a draft.
    pub fn finish_panel(&mut self) -> bool {
        crate::forms::diagram::remember_cockpit_draft(self);
        if !self.apply_panel() || crate::forms::diagram::return_to_pending_wheel_side(self) {
            return false;
        }
        self.close_panel();
        true
    }

    /// Top-bar Start tab: go to Start, asking first when a stay preview is
    /// pending, so the visible tab cannot bypass the prompt that guards keyboard
    /// Home. One-way: unlike `Action::Home` it never toggles back to Work, so
    /// clicking the already-selected Start tab stays on Start.
    pub fn request_home_tab(&mut self) {
        let going_home = !(self.screen == Screen::Home && self.has_doc());
        if going_home && crate::workspace::plan_door::stay_pending(self) {
            self.pending_home = true;
            self.pending_cmd = Some(DISMISS);
            return;
        }
        self.screen = Screen::Home;
    }

    /// Close a window the user dismisses (Cancel, ×, Esc). The kinematics study
    /// asks first while it has edits it has not applied, as opening another
    /// command does, and so does Parts with unsaved measured work; a change waiting
    /// for the library's lock runs first. Every other panel closes at once.
    pub fn dismiss_panel(&mut self) {
        use crate::forms::componenti::deferred;
        if crate::workspace::plan_door::stay_pending(self) {
            self.pending_cmd = Some(DISMISS);
            return;
        }
        let study = self.panel().is_some_and(|p| p.study.is_some()) && self.panel_pending();
        if study || deferred::dirty(self) || deferred::parked(self) {
            self.pending_reading = None;
            self.pending_cmd = Some(DISMISS);
        } else {
            self.close_panel();
        }
    }

    pub fn close_panel(&mut self) {
        crate::forms::diagram::clear_all_cockpit_drafts(self);
        if self.has_doc() && self.panel().is_some_and(|p| p.cmd == "from_catalog") {
            crate::forms::componenti::parts_tabs::restore_invoker(&self.ctx);
        }
        let closing_cmd = self.panel().map(|p| p.cmd);
        let cta_opener = self.ctx.data_mut(|d| d.remove_temp::<Option<egui::Id>>(egui::Id::NULL.with("drive-compat-cta-opener"))).flatten();
        self.revert_session_if_unapplied();
        self.cancel_drag();
        self.cancel_pick();
        if self.has_doc() {
            self.doc_mut().panel = None;
            self.doc_mut().selected = None;
        }
        self.pending_cmd = None;
        self.pending_action = None;
// Return focus to the Compatibility CTA that opened Configura, when still visible.
        let mut focus_restored = false;
        if let Some(id) = cta_opener {
            if self.ctx.read_response(id).is_some() {
                self.ctx.memory_mut(|m| m.request_focus(id));
                self.ctx.request_repaint();
                focus_restored = true;
            }
        }
        // When the CTA is gone (Configura replaced the Compatibility panel), fall back
        // to the ribbon control so keyboard and screen-reader users land on a visible opener.
        // Persist across several frames: DialogFocus::begin can reclaim focus when the
        // modal layer changes, so re-request until the opener has rendered and focus sticks.
        if !focus_restored {
            let ribbon_cmd = match closing_cmd {
                Some("drive_compat") | Some(DRIVE_CONFIG) => Some("drive_compat"),
                _ => None,
            };
            if let Some(cmd) = ribbon_cmd {
                self.ctx.data_mut(|d| d.insert_temp(egui::Id::NULL.with("focus-ribbon-command"), Some((cmd.to_string(), 4u8))));
                self.ctx.request_repaint();
            }
        }
        self.pending_tab = None;
        self.pending_home = false;
        self.pending_close = None;
    }

    pub(crate) fn commit_special(&mut self, next: Value, summary: &str, dropped: bool, headset_dropped: bool) {
        let history = &self.doc().history;
        let index = history.current();
        let folding = history.dirty()
            && !history.can_redo()
            && self.panel().and_then(|p| p.session.as_ref()).is_some_and(|s| s.rev == history.revision());
        self.panel_mut().unwrap().sel.clear();
        if next == self.doc().document || !self.record_step(next, "special", summary, folding) {
            self.reset_draft();
            return;
        }
        let d = self.doc_mut();
        let id = d.id;
        // Returning to the start of this opening removes its step.
        let owns_step = !folding || d.history.current() == index;
        let session = owns_step.then(|| PanelSession { rev: d.history.revision().to_string(), edits: Vec::new() });
        d.views = [None; 2];
        d.plan_view = None;
        d.model.request_fit();
        self.panel_mut().unwrap().session = session;
        let lang = self.lang();
        let mut message = lang.f("special.applied", &[("frame", summary)]);
        // D13 SHOULD 1: a full stop separates the conversion sentence from the
        // removal sentences, which read as their own sentences.
        let mut removed: Vec<&str> = Vec::new();
        if dropped {
            removed.push(lang.t("special.partsDropped"));
        }
        if headset_dropped {
            removed.push(lang.t("special.headsetDropped"));
        }
        if !removed.is_empty() {
            message.push_str(". ");
            message.push_str(&removed.join(" "));
        }
        self.toast(message, false);
        if let Some(toast) = self.toasts.last_mut() {
            toast.undo = owns_step.then_some(id);
            toast.undo_label = Some("special.undo");
        }
    }

    /// Apply the typed values; false (and an error in the panel) when they do not solve.
    pub fn apply_panel(&mut self) -> bool {
        self.cancel_drag();
        self.announcements.retry();
        let Some(p) = self.panel() else { return false };
        if let (Some(id), "dimension") = (p.target, p.cmd) {
            if !self.panel_pending() {
                return true;
            }
            return self.apply_reading(id);
        }
        if p.study.is_some() {
            return self.apply_kinematics();
        }
        if p.drive.is_some() {
            return self.apply_drive();
        }
        if p.cmd == "special" {
            return crate::forms::telaio::apply_special_panel(self);
        }
        if crate::forms::tubi::plan::family(p.cmd).is_some() {
            return crate::workspace::plan_door::apply_stay(self);
        }
        if crate::forms::has_form(p.cmd) {
            return self.apply_form();
        }
        if p.cmd != "primary" {
            return true;
        }
        let lang = self.lang();
        let mut changes = Vec::new();
        let mut named = Vec::new();
        for (text, f) in p.draft.iter().zip(PRIMARY) {
            if text.trim() == self.field_text(f) {
                continue;
            }
            let Some(v) = crate::forms::parse(self.settings.units, crate::forms::Unit::Plain, text) else {
                let msg = lang.f("field_invalid", &[("field", f.label(lang)), ("text", text.trim())]);
                if let Some(p) = self.panel_mut() {
                    p.error = Some(msg);
                }
                return false;
            };
            let unit = if f.angle { "°" } else { self.settings.units.suffix() };
            named.push(format!("{} {}", f.label(lang), crate::forms::change_text(&self.field_text(f), &self.value_text(f.key, v), unit)));
            changes.push((f.key, if f.angle { v } else { self.settings.units.parse(v) }));
        }
        if changes.is_empty() {
            return true;
        }
        let d = self.doc();
        let values: Vec<(&str, Value)> = changes.iter().map(|(k, v)| (*k, serde_json::json!(v))).collect();
        match self.engine.set_fields(&d.document, &d.drawing.scene, &values, self.reference_frame) {
            Ok(next) => {
                named.truncate(3);
                self.commit(next, "params", &named.join(" · "));
                self.announcements.status(lang.t("primary_applied"));
                true
            }
            Err(e) => {
                if let Some(p) = self.panel_mut() {
                    p.error = Some(e);
                }
                false
            }
        }
    }

    /// Attach the kinematics window's validated draft to the project through
    /// `project.kinematics.apply`: one undo step. A draft that does not solve is
    /// never sent; when the core refuses it, the document stays as it was and the
    /// window keeps the draft with the error. True when nothing is left to apply.
    pub fn apply_kinematics(&mut self) -> bool {
        let Some(window) = self.panel().and_then(|p| p.study.as_ref()).map(|s| &s.window) else { return false };
        if !window.has_edits() && window.pending_study().is_none() {
            return true;
        }
        let Some(study) = window.pending_study() else { return false };
        let payload = serde_json::json!({"document": self.doc().document, "study": study});
        match self.engine.operation("project.kinematics.apply", payload) {
            Ok(next) => {
                if let Some(study) = self.panel_mut().and_then(|p| p.study.as_mut()) {
                    study.window.applied();
                }
                // An unchanged document is no edit (no empty undo step).
                if next != self.doc().document {
                    self.commit(next, KINEMATICS, "");
                }
                true
            }
            Err(e) => {
                if let Some(study) = self.panel_mut().and_then(|p| p.study.as_mut()) {
                    study.window.apply_failed(e);
                }
                false
            }
        }
    }

    /// Remove the project's saved kinematics study through
    /// `project.kinematics.apply` with `null`: one undo step. The window keeps
    /// its draft as an unattached study.
    pub fn detach_kinematics(&mut self) -> bool {
        if !self.has_doc() || saved_study(&self.doc().document).is_null() {
            return false;
        }
        let payload = serde_json::json!({"document": self.doc().document, "study": Value::Null});
        match self.engine.operation("project.kinematics.apply", payload) {
            Ok(next) => {
                if let Some(study) = self.panel_mut().and_then(|p| p.study.as_mut()) {
                    study.window.detached();
                }
                self.commit(next, KINEMATICS, "");
                true
            }
            Err(e) => {
                if let Some(study) = self.panel_mut().and_then(|p| p.study.as_mut()) {
                    study.window.apply_failed(e);
                }
                false
            }
        }
    }

    /// Write the drivetrain configurator's choices to the project as one undo
    /// step and close it. When the choices do not fit or the core refuses them,
    /// nothing is written and the window keeps them with the error.
    pub fn apply_drive(&mut self) -> bool {
        let Some(config) = self.panel().and_then(|p| p.drive.as_deref()) else { return false };
        // Nothing changed: close without writing (no empty undo step). On a
        // project with no drivetrain the proposal itself is the edit.
        if !config.has_edits() && self.doc().document["drivetrain"].is_object() {
            self.close_panel();
            return true;
        }
        match crate::forms::trasmissione::drive_door::result(self, config) {
            Ok(next) => {
                // An unchanged document is no edit (no empty undo step).
                if next != self.doc().document {
                    self.commit(next, DRIVE_CONFIG, "");
                }
                self.close_panel();
                true
            }
            Err(e) => {
                if let Some(drive) = self.panel_mut().and_then(|p| p.drive.as_mut()) {
                    drive.error = Some(e);
                }
                false
            }
        }
    }

    fn set_panel_error(&mut self, e: Option<String>) {
        if let Some(p) = self.panel_mut() {
            p.error = e;
        }
    }

    /// Apply the draft of a [`crate::forms`] panel as one undo step.
    fn apply_form(&mut self) -> bool {
        if let Some(message) = crate::forms::componenti::cockpit_block_error(self) {
            self.set_panel_error(Some(message));
            return false;
        }
        let Some(p) = self.panel() else { return false };
        let (cmd, sel, draft) = (p.cmd, p.sel.clone(), p.draft.clone());
        if cmd == "from_catalog" {
            // My parts saves its draft; the catalog view has nothing to apply.
            if !crate::forms::componenti::deferred::dirty(self) {
                return true;
            }
            self.form_select("view", "mine".into());
            return match crate::forms::action(self, cmd, crate::form_ui::WINDOW_APPLY) {
                // A save that waits for the library's lock keeps the window.
                Ok(_) => !crate::forms::componenti::deferred::parked(self),
                Err(e) => {
                    self.set_panel_error(Some(e));
                    false
                }
            };
        }
        if crate::forms::studi::persists(cmd) {
            self.run_action(cmd, crate::form_ui::WINDOW_APPLY);
            return self.panel().is_none_or(|p| p.error.is_none());
        }
        let form = crate::forms::build(self, cmd, &sel);
        if draft.len() != form.fields.len() {
            self.reset_draft();
            return true;
        }
        if let Some((index, field)) = form.fields.iter().enumerate().find(|(_, f)| f.key == "slider_position_mm" && f.error.is_some()) {
            if let Some(p) = self.panel_mut() {
                p.focus = Some(index);
                p.error.clone_from(&field.error);
            }
            return false;
        }
        match crate::forms::apply_with_focus(self, cmd, &form, &draft, &sel) {
            Ok(Some((next, detail))) => {
                crate::forms::diagram::clear_cockpit_draft(self);
                if (cmd == "rear_triangle" && form.field("slide.state").is_some())
                    || frame_panel_session(cmd)
                    || crate::forms::componenti::accessory_panel(cmd)
                    || matches!(
                        cmd,
                        "fork"
                            | "stem"
                            | "headset"
                            | "handlebar"
                            | "routing"
                            | "saddle"
                            | "seatpost"
                            | "wheels"
                            | "chainrings"
                            | "cranks"
                            | "chain"
                            | "pedals"
                            | "derailleurs"
                            | "colours"
                            | "profile"
                            | "posture"
                            | "shoes"
                            | "seatstays"
                            | "mass"
                            | "tolerances"
                            | "inspection"
                    )
                {
                    self.commit_form_session(next, cmd, &detail);
                } else {
                    self.commit(next, cmd, &detail);
                }
                if let Some(p) = self.panel_mut() {
                    p.session_revert = None;
                    if cmd == "headset" {
                        // D6: an applied declaration settles the mode contest.
                        p.sel.remove("headset_mode");
                        p.sel.remove("headset_note");
                    }
                }
                self.reset_draft();
                true
            }
            Ok(None) => {
                let reset = cmd == "derailleurs" || self.has_session_revert();
                if let Some(p) = self.panel_mut() {
                    p.session_revert = None;
                }
                if reset {
                    self.reset_draft();
                }
                true
            }
            Err((field, e)) => {
                // MUST 7: a refused headset Apply focuses the affected selector.
                if matches!(cmd, "sleeves" | "headset") {
                    if let Some(p) = self.panel_mut() {
                        p.focus = field;
                    }
                }
                self.set_panel_error(Some(e));
                false
            }
        }
    }

    /// A selector of a form panel changed: show the form for the new choice.
    pub fn form_select(&mut self, key: &str, value: String) {
        // A change waiting for the library's lock runs with the panel as it
        // was clicked: nothing in it changes meanwhile.
        if crate::forms::componenti::deferred::parked(self) {
            return;
        }
        let wheel_side = key == "side" && self.panel().is_some_and(|p| p.cmd == "wheels");
        if wheel_side {
            crate::forms::diagram::remember_cockpit_draft(self);
        }
        if (key == "view" || key.starts_with("mine.")) && self.panel().is_some_and(|p| p.cmd == "from_catalog") {
            // My parts folds the typed values into its working copy first.
            self.form_instant(key, &value);
            return;
        }
        if key == "station" && self.panel().is_some_and(|p| p.cmd == "profile") {
            if value == "add_station" {
                self.form_action("add_station");
            } else if let Some(p) = self.panel_mut() {
                p.sel.insert(key.into(), value);
            }
            return;
        }
        if key == crate::forms::studi::SOURCE && self.panel_pending() {
            let msg = crate::forms::studi::study_text(self.lang(), "diagram.studies.pending", "plan.pending");
            self.announcements.retry();
            self.set_panel_error(Some(msg.into()));
            return;
        }
        let stay_family = self.panel().and_then(|p| crate::forms::tubi::plan::family(p.cmd));
        if let Some(family) = stay_family.filter(|_| key == "diagram_view") {
            self.cancel_drag();
            if value == "plan" {
                self.view3d = false;
                let doc = self.doc_mut();
                if doc.plan_family != Some(family) {
                    doc.plan_family = Some(family);
                    doc.plan_view = None;
                }
            }
            if let Some(p) = self.panel_mut() {
                p.sel.insert(key.into(), value);
            }
            self.refresh_draft();
            return;
        }
        if key == "side"
            && (stay_family.is_some() || self.panel().is_some_and(|p| matches!(p.cmd, "shoes" | "derailleurs")))
            && self.panel_pending()
        {
            let lang = self.lang();
            let err_key = match self.panel().map(|p| p.cmd) {
                Some("shoes") => "diagram.shoes.pending_side",
                Some("derailleurs") => "diagram.derailleurs.pending_side",
                _ => "plan.pending",
            };
            let msg = if lang.has(err_key) { lang.t(err_key) } else { lang.t("plan.pending") };
            self.announcements.retry();
            self.set_panel_error(Some(msg.into()));
            return;
        }
        if key == "diagram_view" || (key == "station" && self.panel().is_some_and(|p| p.cmd == "dimension")) {
            crate::forms::tubi::restructure(
                self,
                |s| {
                    s.insert(key.into(), value);
                },
                &[],
            );
            return;
        }
        if self.panel().is_some_and(|p| p.cmd == "special") {
            crate::forms::telaio::select_special(self, key, value);
            return;
        }
        if key == "member" && self.panel().is_some_and(|p| p.cmd == "add_tube") && self.panel_pending() {
            self.set_panel_error(Some(self.lang().t("extraTube.pending").into()));
            return;
        }
        if let Some(p) = self.panel_mut() {
            if key == "member" && p.cmd == "profile" {
                p.sel.clear();
            }
            p.sel.insert(key.to_owned(), value);
        }
        if crate::forms::componenti::in_saved_shapes(self) {
            crate::forms::componenti::remember_shape_input(self);
        }
        // A supplier only filters the list: the other tube's pick stays.
        if key.ends_with(".supplier") || key.starts_with("slide.") {
            self.refresh_draft();
        } else {
            self.reset_draft();
        }
        if wheel_side {
            crate::forms::diagram::restore_cockpit_draft(self);
        }
    }

    /// An instant field of a form panel (mode, lock, reference) changed.
    pub fn form_instant(&mut self, key: &str, value: &str) {
        let Some(cmd) = self.panel().map(|p| p.cmd).filter(|_| !crate::forms::componenti::deferred::parked(self)) else { return };
        let independent_stay = key == "per_side" && crate::forms::tubi::plan::family(cmd).is_some();
        if independent_stay && crate::workspace::plan_door::stay_pending(self) {
            self.set_panel_error(Some(self.lang().t("plan.pending").into()));
            return;
        }
        self.cancel_drag();
        if independent_stay {
            crate::workspace::plan_door::end_stay(self);
        }
        if cmd == "saddle" && key == "position_control" && self.panel_pending() {
            let lang = self.lang();
            let msg = if lang.has("diagram.saddle.pending_mode") { lang.t("diagram.saddle.pending_mode") } else { lang.t("plan.pending") };
            self.set_panel_error(Some(msg.into()));
            return;
        }
        let old = self.form().and_then(|f| f.field(key).map(|f| f.value.clone())).unwrap_or_default();
        match crate::forms::instant(self, cmd, key, value) {
            Ok(Some((next, detail))) => self.commit_panel(next, cmd, (key, &old, value, &detail)),
            Ok(None) => self.reset_draft(),
            Err(e) => {
                self.reset_draft();
                self.set_panel_error(Some(e));
            }
        }
    }

    /// A button of a form panel.
    /// Ask for a JSON file for the open panel: the native dialog, or the browser's
    /// file chooser. When the user picks one, the panel's action `key` runs again
    /// and [`Self::take_panel_file`] returns the file; when they cancel, nothing
    /// happens. A panel action uses one key for both steps:
    /// `let Some((name, bytes)) = app.take_panel_file() else { app.pick_panel_file(KEY); return Ok(None) };`
    pub fn pick_panel_file(&mut self, key: &'static str) {
        self.send(Action::PickPanelFile(key));
    }

    /// The file a panel asked for, while its action runs (`None` otherwise).
    pub fn take_panel_file(&mut self) -> Option<(String, Vec<u8>)> {
        self.panel_file.take()
    }

    /// Ask for a point on the sheet for the open panel (Studio's `annotations.js`
    /// `pickView`). The Disegno canvas shows a crosshair; when the user clicks the
    /// drawing, the panel's action `key` runs again and [`Self::take_pick`] returns
    /// the point ([`crate::sheet::pick_point`]); Esc or closing the panel cancels. One key for both steps:
    /// `let Some(pick) = app.take_pick() else { app.request_pick(KEY); return Ok(None) };`
    pub fn request_pick(&mut self, key: &'static str) {
        let Some(cmd) = self.panel().map(|p| p.cmd) else { return };
        self.pick_request = Some((cmd, key));
        self.pick = None;
    }

    /// The action waiting for a pick, if any (the canvas shows the crosshair):
    /// only while the panel that asked is the one open.
    pub fn pick_request(&self) -> Option<&'static str> {
        let (cmd, key) = self.pick_request?;
        self.panel().is_some_and(|p| p.cmd == cmd).then_some(key)
    }

    /// Answer a pick (the Disegno canvas): the waiting action of the panel that
    /// asked runs with it.
    pub fn answer_pick(&mut self, pick: Pick) {
        let Some(key) = self.pick_request() else { return };
        self.pick_request = None;
        self.last_pick = Some(pick.clone());
        self.pick = Some(pick);
        self.form_action(key);
        self.pick = None;
    }

    pub fn cancel_pick(&mut self) {
        self.pick_request = None;
        self.pick = None;
    }

    /// The picked point, while the action that asked for it runs (`None` otherwise).
    pub fn take_pick(&mut self) -> Option<Pick> {
        self.pick.take()
    }

    pub fn form_action(&mut self, key: &str) {
        // While a change waits, only what the frozen form leaves on works
        // (Try again of a failed load).
        if crate::forms::componenti::deferred::parked(self) && !self.form().is_some_and(|f| f.field(key).is_some_and(|f| f.enabled)) {
            return;
        }
        if key == "unlock_catalog" && crate::workspace::plan_door::stay_pending(self) {
            let message = self.lang().t("plan.pending").to_string();
            self.set_panel_error(Some(message));
            return;
        }
        self.cancel_drag();
        self.announcements.retry();
        if key == "edit_profile" {
            if self.panel_pending() {
                return;
            }
            let Some(member) = self.panel().and_then(|p| p.sel.get("member")).cloned() else { return };
            let Some(at) = self.form().and_then(|f| f.field(key).map(|field| field.value.clone())) else { return };
            self.open_command("profile");
            self.form_select("member", member);
            self.form_select("at", at);
            return;
        }
        let Some(cmd) = self.panel().map(|p| p.cmd) else { return };
        self.run_action(cmd, key);
    }

    /// Press button `key` of panel `cmd`: its change becomes one undo step.
    pub fn run_action(&mut self, cmd: &'static str, key: &str) {
        // MUST 9-10: the headset mount button works while the deferred module
        // loads or has failed; every other action and Apply stay guarded.
        let headset_mount = cmd == "headset" && key == "mount_front";
        if !headset_mount {
            if let Some(message) = crate::forms::componenti::cockpit_block_error(self) {
                self.set_panel_error(Some(message));
                return;
            }
        }
        // The step is named after the button pressed ("Add bend").
        let name = self.form().and_then(|f| f.field(key).map(|f| f.label.clone())).unwrap_or_default();
        if crate::forms::tubi::plan::family(cmd).is_some() {
            if key == "add_bend" || key.starts_with("remove_bend:") {
                crate::workspace::plan_door::stay_action(self, key);
                return;
            }
            if key == "unlock_catalog" {
                if crate::workspace::plan_door::stay_pending(self) {
                    let message = self.lang().t("plan.pending").to_string();
                    self.set_panel_error(Some(message));
                    return;
                }
                crate::workspace::plan_door::end_stay(self);
            }
        }
        let revert_before = if cmd == "routing"
            && matches!(key, "add_guide" | "add_route" | "add_steering_route" | "add_bottle_mount" | "remove_item")
            && self.panel().is_some_and(|p| p.session_revert.is_none())
        {
            let h = &self.doc().history;
            Some((self.doc().document.clone(), h.steps()[h.current()].detail.clone()))
        } else {
            None
        };
        // D6: a headset mount keeps the pending draft (A and the pickers):
        // capture before the action, restore after the commit rebuilds it.
        if headset_mount {
            crate::forms::diagram::remember_cockpit_draft(self);
        }
        match crate::forms::action(self, cmd, key) {
            Ok(Some((next, _))) => {
                if key == "mount_front" && !headset_mount {
                    crate::forms::diagram::clear_cockpit_draft(self);
                }
                let refit = matches!(key, "mount_front" | "mount_seat") && next != self.doc().document;
                if key == crate::form_ui::WINDOW_APPLY
                    || key.starts_with("slide.")
                    || cmd == "from_catalog"
                    || frame_panel_session(cmd)
                    || crate::forms::componenti::accessory_panel(cmd)
                    || matches!(
                        cmd,
                        "fork"
                            | "stem"
                            | "headset"
                            | "handlebar"
                            | "routing"
                            | "saddle"
                            | "seatpost"
                            | "chainrings"
                            | "cranks"
                            | "chain"
                            | "pedals"
                            | "derailleurs"
                            | "profile"
                            | "posture"
                            | "shoes"
                            | "seatstays"
                            | "mass"
                            | "tolerances"
                            | "inspection"
                    )
                {
                    if matches!(key, "mount_front" | "mount_seat")
                        || (cmd == "routing"
                            && (matches!(key, "add_guide" | "add_route")
                                || (matches!(key, "add_steering_route" | "add_bottle_mount")
                                    && !self.probe.layout.is_some_and(|l| l.forced_sheet))))
                    {
                        self.settings.flags.insert(crate::form_ui::diagram_open_key(cmd).into(), true);
                    }
                    self.commit_form_session(next, cmd, &name);
                    if cmd == "routing"
                        && matches!(key, "add_guide" | "add_route" | "add_steering_route" | "add_bottle_mount" | "remove_item")
                    {
                        let rev = self.doc().history.revision().to_string();
                        if let Some(p) = self.panel_mut() {
                            if let Some(r) = &mut p.session_revert {
                                r.rev = rev;
                            } else if let Some((doc, detail)) = revert_before {
                                p.session_revert = Some(Box::new(SessionRevert { doc, detail, rev }));
                            }
                        }
                        self.reset_draft();
                    }
                } else {
                    self.commit(next, cmd, &name);
                }
                if refit {
                    self.doc_mut().views[0] = None;
                }
                if headset_mount {
                    crate::forms::diagram::restore_cockpit_draft(self);
                    crate::forms::diagram::seen_headset_draft(self);
                }
            }
            Ok(None) => {}
            Err(e) => self.set_panel_error(Some(e)),
        }
    }

    /// Studio's "Reset layout" of the standard readings (`reset_layout`): every
    /// reading back to its automatic lane, one undo step; nothing when none moved.
    pub fn reset_reading_layout(&mut self) {
        let doc = &self.doc().document;
        if bikecraft_presentation::standard_dimensions::layout(doc).is_empty() {
            return;
        }
        let next = bikecraft_presentation::standard_dimensions::reset_layout(doc);
        let label = self.lang().t("readings_reset").to_string();
        self.commit(next, "dimension_layout", &label);
    }

    /// Switch Dimensioni principali between the ground and the frame reference.
    pub fn set_reference(&mut self, frame: bool) {
        self.reference_frame = frame;
        self.reset_draft();
    }

    fn apply_reading(&mut self, id: &'static str) -> bool {
        let lang = self.lang();
        let Some(text) = self.panel().and_then(|p| p.draft.first()).map(|t| t.trim().to_string()) else { return false };
        let shown = self.reading_value(id).map(|v| self.value_text(id, v));
        if shown.as_deref() == Some(text.as_str()) {
            return true;
        }
        let name = lang.t(bikecraft_presentation::standard_dimensions::message(id));
        let Some(v) = crate::forms::parse(self.settings.units, crate::forms::Unit::Plain, &text) else {
            let msg = lang.f("field_invalid", &[("field", name), ("text", &text)]);
            if let Some(p) = self.panel_mut() {
                p.error = Some(msg);
            }
            return false;
        };
        let value = if bikecraft_presentation::standard_dimensions::is_angle(id) { v } else { self.settings.units.parse(v) };
        let d = self.doc();
        match self.engine.set_reading(&d.document, &d.drawing.scene, id, value) {
            Ok(next) => {
                let detail = format!("{} {}", bikecraft_presentation::standard_dimensions::code(id), self.value_text(id, value));
                self.commit(next, "dimension", &detail);
                self.announcements.status(lang.t("fit.applied"));
                true
            }
            Err(e) => {
                if let Some(p) = self.panel_mut() {
                    p.error = Some(e);
                }
                false
            }
        }
    }

    /// Show or hide one standard reading on the drawing (remembered, as Studio does).
    pub fn toggle_reading(&mut self, id: &str) {
        let hidden = &mut self.settings.hidden_readings;
        if let Some(i) = hidden.iter().position(|h| h == id) {
            hidden.remove(i);
        } else {
            hidden.push(id.to_owned());
        }
    }

    /// Whether Progetto currently uses the compact 6-label phone preset (default on phone,
    /// reversible without mutating saved desktop `hidden_readings`).
    pub fn phone_compact_readings(&self, width: f32) -> bool {
        width < crate::chrome::PHONE_BAR && !self.settings.flags.get("phone_all_readings").copied().unwrap_or(false)
    }

    pub fn set_phone_all_readings(&mut self, all: bool) {
        if all {
            self.settings.flags.insert("phone_all_readings".to_owned(), true);
        } else {
            self.settings.flags.remove("phone_all_readings");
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

    // ----- view ------------------------------------------------------------------------------

    /// The view of the active workspace, if it has a 2D canvas and has been fitted.
    pub fn view_mut(&mut self) -> Option<&mut ViewXf> {
        let ws = self.workspace;
        let view3d = self.view3d;
        let plan = crate::forms::tubi::plan::active(self);
        let d = self.docs.get_mut(self.active)?;
        match ws {
            0 if plan => d.plan_view.as_mut(),
            0 if !view3d => d.views[0].as_mut(),
            1 => d.views[1].as_mut(),
            _ => None,
        }
    }

    /// Whether the canvas shows the 3D view: the 3D workspace, or Progetto switched to 3D.
    pub fn shows_3d(&self) -> bool {
        self.has_doc() && self.screen == Screen::Work && (WORKSPACES[self.workspace].id == "3d" || (self.workspace == 0 && self.view3d))
    }

    /// The open panel belongs to the workspace on screen (the one it was opened
    /// in). Another workspace's panel stays hidden there.
    pub fn panel_shown(&self) -> bool {
        self.panel().is_some_and(|p| p.workspace == self.workspace)
    }

    /// Switch workspace. A panel of the workspace left behind closes, unless it
    /// holds something ([`Self::panel_holds`]): then it waits, hidden, until
    /// its workspace returns.
    pub fn set_workspace(&mut self, i: usize) {
        if self.workspace != i {
            self.cancel_drag();
        }
        self.workspace = i.min(WORKSPACES.len() - 1);
        if self.has_doc() && self.panel().is_some() && !self.panel_shown() && !self.panel_holds() {
            self.close_panel();
        }
    }

    /// Keyboard zoom: around the centre of the area the panels leave uncovered, or
    /// around the 3D view's pivot.
    fn zoom_step(&mut self, factor: f32) {
        if self.shows_3d() {
            self.doc_mut().model.zoom(factor);
            return;
        }
        let (Some(work), Some(layout)) = (self.probe.canvas, self.probe.layout) else { return };
        let at = layout.drawing_area().center();
        if let Some(v) = self.view_mut() {
            v.zoom_at(work, at, factor);
        }
    }

    // ----- commands ----------------------------------------------------------------------------

    /// Whether a command can run now (its `When` in the command table).
    pub fn enabled(&self, when: When) -> bool {
        match when {
            When::Always => true,
            When::Document => self.has_doc(),
            When::CanUndo => self.has_doc() && self.doc().history.can_undo(),
            When::CanRedo => self.has_doc() && self.doc().history.can_redo(),
            When::SeveralDocuments => self.docs.len() > 1,
            When::Native => !commands::WEB && self.has_doc(),
        }
    }

    /// Run a command of the table by id (ribbon, search, menu).
    pub fn run_command(&mut self, id: &str, ctx: &egui::Context) {
        let Some(c) = commands::find(id) else { return };
        if !self.enabled(c.when) {
            return;
        }
        match c.run {
            Run::Action(a) => self.run(a, ctx),
            Run::Panel { .. } => {
                self.screen = Screen::Work;
                if let Some(wi) = commands::workspace_of(c.env) {
                    self.set_workspace(wi);
                    if let Some(ti) = commands::tabs(c.env).iter().position(|t| *t == c.tab) {
                        self.tabs[wi] = ti;
                    }
                }
                self.open_command(c.id);
            }
        }
    }

    pub fn run(&mut self, action: Action, ctx: &egui::Context) {
        let needs_doc = matches!(
            action,
            Action::Save
                | Action::SaveAs
                | Action::Undo
                | Action::Redo
                | Action::CloseTab
                | Action::ToggleTree
                | Action::ToggleParams
                | Action::FitView
                | Action::ZoomIn
                | Action::ZoomOut
                | Action::Workspace(_)
                | Action::PickPanelFile(_)
        );
        if needs_doc && !self.has_doc() {
            return;
        }
        if matches!(action, Action::FitView | Action::ZoomIn | Action::ZoomOut)
            && matches!(&self.drag, Some(Drag { target: DragTarget::PlanBend { .. }, .. }))
        {
            return;
        }
        match action {
            Action::Home => {
                let going_home = !(self.screen == Screen::Home && self.has_doc());
                if going_home && crate::workspace::plan_door::stay_pending(self) {
                    self.pending_home = true;
                    self.pending_cmd = Some(DISMISS);
                    return;
                }
                if going_home {
                    self.revert_and_close_panel();
                }
                self.screen = if going_home { Screen::Home } else { Screen::Work };
            }
            Action::New => {
                self.revert_and_close_panel();
                self.screen = Screen::Home;
            }
            Action::Open => {
                io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Project, self.docs.get(self.active).and_then(|d| d.path.clone()))
            }
            Action::ImportBikegeocalc => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Bikegeocalc, None),
            Action::ImportBcad => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Bcad, None),
            Action::ImportCsv => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Csv, None),
            Action::ImportCsvPreset => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::CsvPreset, None),
            Action::Archive => self.open_archive(),
            Action::Share => self.open_share(None),
            Action::Templates => self.open_templates(),
            Action::Save => self.save_doc(self.active, ctx, false),
            Action::SaveAs => self.save_doc(self.active, ctx, true),
            Action::CloseTab => self.request_close(self.active),
            Action::NextTab | Action::PrevTab => {
                let n = self.docs.len();
                if n > 1 {
                    let i = if action == Action::NextTab { (self.active + 1) % n } else { (self.active + n - 1) % n };
                    self.switch_to(i);
                }
            }
            Action::Undo => {
                if self.drag.is_none() && self.doc().history.can_undo() {
                    self.go_to(self.doc().history.current() - 1);
                    self.announcements.status(self.lang().t("undo"));
                }
            }
            Action::Redo => {
                if self.drag.is_none() {
                    self.go_to(self.doc().history.current() + 1);
                }
            }
            Action::Settings => self.settings_open = !self.settings_open,
            Action::ToggleTheme => {
                self.settings.theme = if self.dark(ctx) { ThemeMode::Light } else { ThemeMode::Dark };
            }
            Action::SetLang(l) => self.settings.lang = l,
            Action::Workspace(i) => {
                self.screen = Screen::Work;
                self.set_workspace(i);
            }
            Action::ToggleTree => {
                let mut p = self.prefs();
                p.tree_collapsed = !p.tree_collapsed;
                self.set_prefs(p);
            }
            Action::ToggleParams => {
                if self.panel().is_none() {
                    self.screen = Screen::Work;
                    self.set_workspace(0);
                    self.open_command("primary");
                } else {
                    let mut p = self.prefs();
                    p.params_collapsed = !p.params_collapsed;
                    self.set_prefs(p);
                }
            }
            Action::FitView => {
                self.screen = Screen::Work;
                if self.shows_3d() {
                    self.doc_mut().model.request_fit();
                } else if crate::forms::tubi::plan::active(self) {
                    self.doc_mut().plan_view = None;
                } else {
                    self.doc_mut().views = [None; 2];
                }
            }
            Action::ZoomIn => self.zoom_step(ZOOM_STEP),
            Action::ZoomOut => self.zoom_step(1.0 / ZOOM_STEP),
            Action::About => self.about_open = true,
            Action::PickPanelFile(key) => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Panel(key), None),
            Action::OpenRider => io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Rider, None),
            Action::Quit => {
                if self.docs.iter().any(Doc::dirty) && !self.quit_confirmed {
                    self.prompt = Some(Prompt::Quit);
                } else {
                    self.quit_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// The user chose "Quit without saving".
    pub fn quit_now(&mut self, ctx: &egui::Context) {
        self.quit_confirmed = true;
        self.prompt = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Pick a template file: to start a new project from it, or to apply it.
    pub fn send_pick_template(&self, ctx: &egui::Context, start: bool) {
        let purpose = if start { Purpose::TemplateStart } else { Purpose::Template };
        io::pick_open(self.tx.clone(), ctx.clone(), purpose, None);
    }

    /// Pick the encrypted file for the sharing window.
    pub fn send_pick_share(&self, ctx: &egui::Context) {
        io::pick_open(self.tx.clone(), ctx.clone(), Purpose::Share, None);
    }

    pub fn send(&mut self, action: Action) {
        // eframe runs pointer releases in the browser's event handler. Open
        // pickers and start downloads there, before the next frame can lose
        // the user activation that the browser requires.
        #[cfg(target_family = "wasm")]
        if matches!(
            action,
            Action::Open
                | Action::Save
                | Action::SaveAs
                | Action::ImportBikegeocalc
                | Action::ImportBcad
                | Action::ImportCsv
                | Action::ImportCsvPreset
                | Action::PickPanelFile(_)
                | Action::OpenRider
        ) {
            self.run(action, &self.ctx.clone());
            return;
        }
        let _ = self.tx.send(Msg::Action(action));
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            let lang = self.lang();
            match msg {
                Msg::Action(a) => self.run(a, ctx),
                Msg::Command(id) if matches!(id.as_str(), "undo" | "redo") => {
                    let shortcut = commands::find(&id).unwrap().shortcut.unwrap().egui();
                    ctx.input_mut(|input| {
                        if !input.events.iter().any(|event| {
                            matches!(event, egui::Event::Key { key, pressed: true, modifiers, .. }
                            if *key == shortcut.logical_key && modifiers.matches_logically(shortcut.modifiers) && modifiers.shift == shortcut.modifiers.shift)
                        }) {
                            input.events.push(egui::Event::Key {
                                key: shortcut.logical_key,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: shortcut.modifiers,
                            });
                        }
                    });
                }
                Msg::Command(id) => self.run_command(&id, ctx),
                Msg::Opened { purpose: Purpose::Project, label, path, bytes } => {
                    match bikecraft_host::project::open(&bytes, self.engine.resources()) {
                        Ok(doc) => {
                            let shown = path.as_ref().map_or(label.clone(), |p| p.display().to_string());
                            let before = self.docs.len();
                            self.load(doc, path.clone(), "opened", true);
                            if self.docs.len() > before {
                                self.toast(format!("{}: {shown}", lang.t("opened")), false);
                                if let Some(p) = &path {
                                    let name = self.doc_name();
                                    self.settings.add_recent(&name, &p.display().to_string(), unix_now());
                                }
                                #[cfg(target_family = "wasm")]
                                {
                                    let snapshot = bikecraft_host::project::save(&self.doc().document);
                                    self.record_web_recent(self.doc_name(), label, snapshot);
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("{label}: {}", self.host_error(&e));
                            self.toast(msg, true);
                        }
                    }
                }
                Msg::Opened { purpose: Purpose::Bikegeocalc, label, bytes, .. } => match bikegeocalc::decode(&bytes) {
                    Ok(text) => self.review_bikegeocalc(bikegeocalc::Source::File, label, &text),
                    Err(e) => {
                        let msg = format!("{label}: {}", self.host_error(&e));
                        self.toast(msg, true);
                    }
                },
                Msg::Opened { purpose: Purpose::Bcad, label, bytes, .. } => match bcad::decode(&bytes) {
                    Ok(text) => {
                        let preset = self.default_bcad_preset();
                        self.review_bcad(label, text, preset);
                    }
                    Err(e) => {
                        let msg = format!("{label}: {}", self.host_error(&e));
                        self.toast(msg, true);
                    }
                },
                Msg::Opened { purpose: Purpose::Csv, label, bytes, .. } => match bikecraft_host::csv_import::decode(&bytes) {
                    Ok(text) => self.review_csv(label, CsvImport::new(text)),
                    Err(e) => {
                        let msg = format!("{label}: {}", self.host_error(&e));
                        self.toast(msg, true);
                    }
                },
                Msg::Opened { purpose: Purpose::CsvPreset, label, bytes, .. } => self.use_csv_preset(label, &bytes),
                Msg::Opened { purpose: Purpose::Rider, label, bytes, .. } => self.rider_opened(label, &bytes),
                Msg::Opened { purpose: Purpose::Share, label, bytes, .. } => self.share_file(label, bytes),
                Msg::Opened { purpose: Purpose::Template, label, bytes, .. } => self.template_file(label, bytes),
                Msg::Opened { purpose: Purpose::TemplateStart, label, bytes, .. } => {
                    self.start_from_template(&label, &bytes);
                }
                // The file a panel asked for: its action runs again and takes it.
                Msg::Opened { purpose: Purpose::Panel(key), label, bytes, .. } => {
                    if self.panel().is_some() {
                        self.panel_file = Some((label, bytes));
                        self.form_action(key);
                        self.panel_file = None;
                    }
                }
                Msg::Saved {
                    doc,
                    label,
                    path,
                    revision,
                    #[cfg(not(target_family = "wasm"))]
                    checkpoint,
                    #[cfg(target_family = "wasm")]
                    bytes,
                } => {
                    let Some(i) = self.doc_index(doc) else { continue };
                    let clear_colour_session = i == self.active && self.docs[i].panel.as_ref().is_some_and(|p| p.cmd == "colours");
                    let shown = path.as_ref().map_or_else(|| label.clone(), |p| p.display().to_string());
                    self.toast(format!("{}: {shown}", lang.t("saved")), false);
                    crate::workspace::plan_door::stay_saved(self, doc, revision.clone());
                    let d = &mut self.docs[i];
                    #[cfg(not(target_family = "wasm"))]
                    if let Some((opened, checkpoint)) = checkpoint {
                        if d.history.restore_save_checkpoint(checkpoint) {
                            if let Some(p) = d.panel.as_mut().filter(|p| p.opened == opened) {
                                p.session = Some(PanelSession { rev: d.history.revision().to_owned(), edits: Vec::new() });
                            }
                        }
                    }
                    d.history.set_saved(revision);
                    if clear_colour_session {
                        if let Some(p) = d.panel.as_mut() {
                            p.session = None;
                        }
                    }
                    if let Some(p) = path {
                        let name = d.name(lang);
                        d.path = Some(p.clone());
                        self.settings.add_recent(&name, &p.display().to_string(), unix_now());
                    }
                    #[cfg(target_family = "wasm")]
                    {
                        let name = d.name(lang);
                        self.record_web_recent(name, label, bytes);
                    }
                    if self.close_after_save == Some(doc) {
                        self.close_after_save = None;
                        self.close_doc(i);
                    }
                }
                Msg::SaveCancelled { doc } => {
                    if self.close_after_save == Some(doc) {
                        self.close_after_save = None;
                    }
                }
                Msg::Failed(e) => {
                    self.close_after_save = None;
                    self.toast(e, true);
                }
            }
        }
    }

    pub fn recent_projects(&self) -> impl Iterator<Item = &settings::Recent> {
        #[cfg(not(target_family = "wasm"))]
        return self.settings.recent.iter();
        #[cfg(target_family = "wasm")]
        self.web_recents.entries()
    }

    #[cfg(target_family = "wasm")]
    fn record_web_recent(&mut self, name: String, label: String, bytes: Vec<u8>) {
        let entry = settings::Recent { name, path: label, when: unix_now() };
        if !self.web_recents.record(entry, bytes) {
            self.toast(self.lang().t("recent_storage_failed"), true);
        }
    }

    /// Open a recent project from disk or from a browser-local snapshot.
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
        if let Some(bytes) = self.web_recents.open(path) {
            let _ = self.tx.send(Msg::Opened { purpose: Purpose::Project, label: path.to_owned(), path: None, bytes });
        }
    }

    /// A rider profile file arrived: into the open bike wizard, else into the
    /// active project from Rider → Profile (one undo step).
    pub fn rider_opened(&mut self, label: String, bytes: &[u8]) {
        let lang = self.lang();
        let rider = match crate::rider_file::load(bytes, &self.engine) {
            Ok(rider) => rider,
            Err(e) => {
                let text = crate::rider_file::error_text(lang, &e);
                match self.wizard.as_mut() {
                    Some(w) => w.error = Some(text),
                    None => self.toast(text, true),
                }
                return;
            }
        };
        let units = self.settings.units;
        if let Some(w) = self.wizard.as_mut() {
            w.load_profile(label, rider, units, lang);
            return;
        }
        // Only Rider → Profile asks for a file outside the wizard: one that arrives
        // after the wizard was cancelled changes nothing.
        if !self.has_doc() || self.panel().map(|p| p.cmd) != Some("rider_profile") {
            return;
        }
        match crate::rider_file::apply(&self.engine, &self.doc().document, &rider) {
            Ok(next) => {
                if next != self.doc().document {
                    self.commit(next, "rider_profile", "");
                }
                self.reset_draft();
                self.toast(lang.f("riderFile.applied", &[("name", &label)]), false);
            }
            Err(e) => self.toast(lang.f("riderFile.invalid", &[("message", &e)]), true),
        }
    }

    pub(crate) fn starter_document(&self, id: &str) -> Result<Value, String> {
        let mut doc = self.engine.new_project(id, self.lang().code())?;
        if id == "road" {
            doc["geometry"]["source_id"] = Value::String("road".into());
        }
        if let Some((_, name, _)) = self.starters.iter().find(|(preset, _, _)| preset == id && id.starts_with("metal_")) {
            doc["geometry"]["name"] = Value::String(name.clone());
        }
        Ok(doc)
    }

    pub fn new_from_starter(&mut self, id: &str) {
        match self.starter_document(id) {
            Ok(doc) => {
                if self.load(doc, None, "new", true) {
                    let name = self.doc_name();
                    self.toast(format!("{}: {name}", self.lang().t("created")), false);
                }
            }
            Err(e) => self.toast(e, true),
        }
    }

    // ----- imports ------------------------------------------------------------------------------

    /// The preset a `.bcad` import starts from: road when the core has it.
    pub fn default_bcad_preset(&self) -> String {
        let has = |id: &str| self.starters.iter().any(|s| s.0 == id);
        if has("road") {
            "road".into()
        } else {
            self.starters.first().map_or_else(|| "blank".into(), |s| s.0.clone())
        }
    }

    /// A field's label as Studio's import review names it.
    fn import_field(&self, field: &str) -> String {
        let lang = self.lang();
        for key in [format!("geometry.field.{field}"), format!("import.field.{field}"), format!("bikegeocalc.{field}")] {
            if lang.has(&key) {
                return lang.t(&key).replace(" (mm)", "").replace(" (°)", "");
            }
        }
        field.to_string()
    }

    fn quantity(&self, value: &Value, unit: &str) -> String {
        let lang = self.lang();
        let units = self.settings.units;
        match (value.as_f64(), unit) {
            (Some(v), "deg") => format!("{}°", lang.number(v, 2)),
            (Some(v), "mm") => format!("{} {}", units.format(v, lang), units.suffix()),
            (Some(v), u) => format!("{} {u}", lang.number(v, 3)),
            (None, _) => value.as_str().unwrap_or("—").to_string(),
        }
    }

    /// Import a `.bcad` text over `preset` and show the review.
    pub fn review_bcad(&mut self, file: String, text: String, preset: String) {
        let lang = self.lang();
        let result = bcad::import(&text, &preset, None, self.engine.resources()).map_err(|e| self.host_error(&e)).map(|import| {
            let report = &import.report;
            let mapped = report["mapped_fields"].as_array().into_iter().flatten();
            let mut rows = Vec::new();
            let mut row_keys = Vec::new();
            for m in mapped {
                let field = m["field"].as_str().unwrap_or("");
                let label = lang.f("import.pair", &[("label", &self.import_field(field)), ("value", m["key"].as_str().unwrap_or(""))]);
                rows.push((label, self.quantity(&m["value"], m["unit"].as_str().unwrap_or(""))));
                row_keys.push((!field.is_empty()).then(|| field.to_owned()));
            }
            let preset_name = self.starters.iter().find(|s| s.0 == preset).map_or(preset.clone(), |s| s.1.clone());
            let mut notes = vec![lang.f(
                "import.presetNotes",
                &[("preset", &preset_name), ("count", &report["ignored_count"].as_u64().unwrap_or(0).to_string())],
            )];
            for w in report["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                notes.push(bcad::message_key(w).filter(|k| lang.has(k)).map_or(w.to_string(), |k| lang.t(k).to_string()));
            }
            let assumed = report["assumed_fields"].as_array().map_or(0, Vec::len);
            if assumed > 0 {
                notes.push(lang.f("import.assumptions", &[("count", &assumed.to_string())]));
            }
            let name = bikecraft_host::project::name(&import.document).unwrap_or("").to_string();
            let version = report["source_version"].as_str().map_or_else(|| lang.t("import.unknownVersion").to_string(), String::from);
            Imported {
                name: lang.f("import.projectBCAD", &[("version", &version), ("name", &name)]),
                document: import.document,
                rows,
                row_keys,
                notes,
            }
        });
        self.import_review = Some(ImportReview { source: ImportSource::Bcad { text, preset }, file, result });
    }

    /// Import a geometry-calculator file or link and show the review.
    pub fn review_bikegeocalc(&mut self, source: bikegeocalc::Source, file: String, text: &str) {
        let result = bikegeocalc::import(source, text, self.engine.resources()).map_err(|e| self.host_error(&e)).map(|r| {
            let mut rows = Vec::new();
            let mut row_keys = Vec::new();
            for m in ["read", "derived"].iter().flat_map(|k| r[*k].as_array().cloned().unwrap_or_default()) {
                let field = m["field"].as_str().unwrap_or("");
                rows.push((self.import_field(field), self.quantity(&m["value"], m["unit"].as_str().unwrap_or(""))));
                row_keys.push((!field.is_empty()).then(|| field.to_owned()));
            }
            let lang = self.lang();
            let mut notes = Vec::new();
            if let Some(bsd) = r["assumed_bsd_mm"].as_f64() {
                notes.push(lang.f("bikegeocalc.defaultRim", &[("diameter", &format!("{bsd:.0}"))]));
            }
            let name = bikecraft_host::project::name(&r["document"]).unwrap_or("").to_string();
            Imported { document: r["document"].clone(), name, rows, row_keys, notes }
        });
        self.import_review = Some(ImportReview { source: ImportSource::Bikegeocalc, file, result });
    }

    /// Read a CSV text with its preset and units and show the review: every row
    /// becomes a model; all of them start chosen, the first one is shown.
    pub fn review_csv(&mut self, file: String, mut csv: CsvImport) {
        let lang = self.lang();
        let result = csv.preset().and_then(|preset| {
            bikecraft_host::csv_import::import(&csv.text, &preset, None, self.engine.resources()).map(|report| (preset, report))
        });
        let result = result.map_err(|e| self.host_error(&e)).map(|(preset, report)| {
            let fields: Vec<String> =
                report["imported_fields"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            let angle = |f: &str| matches!(f, "head_angle" | "seat_angle");
            csv.models = report["results"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| {
                    let row = r["row"].as_u64().unwrap_or(0) as usize;
                    let geometry = &r["document"]["geometry"];
                    CsvModel {
                        row,
                        name: bikecraft_host::project::name(&r["document"]).unwrap_or("").to_string(),
                        document: r["document"].clone(),
                        rows: fields
                            .iter()
                            .map(|f| (self.import_field(f), self.quantity(&geometry[f.as_str()], if angle(f) { "deg" } else { "mm" })))
                            .collect(),
                        row_keys: fields.iter().map(|f| Some(f.clone())).collect(),
                    }
                })
                .collect();
            csv.chosen = (0..csv.models.len()).collect();
            csv.shown = 0;
            let mut notes = Vec::new();
            let ignored: Vec<&str> = report["ignored_columns"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if !ignored.is_empty() {
                notes.push(lang.f("import.ignored", &[("columns", &ignored.join(", "))]));
            }
            for w in report["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let key = match w {
                    "Tabular import only; this is not a .bcad parser." => Some("import.warning.table"),
                    "Vertical CSV import only; this is not a .bcad parser." => Some("import.warning.vertical"),
                    "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent." => Some("import.warning.seat"),
                    "Assumed fields remain demonstration defaults and require review." => Some("import.warning.assumed"),
                    _ => None,
                };
                notes.push(key.map_or_else(|| w.to_string(), |k| lang.t(k).to_string()));
            }
            let assumed = report["results"][0]["assumed_fields"].as_array().map_or(0, Vec::len);
            if assumed > 0 {
                notes.push(lang.f("import.assumptions", &[("count", &assumed.to_string())]));
            }
            let units = |angle: bool| {
                bikecraft_host::csv_import::uniform_unit(&preset, angle).unwrap_or_else(|| lang.t("import.csvMixedUnits").to_string())
            };
            notes.push(lang.f("import.csvUnits", &[("length", &units(false)), ("angle", &units(true))]));
            notes
        });
        let result = result.map(|notes| self.csv_imported(&csv, notes));
        self.import_review = Some(ImportReview { source: ImportSource::Csv(Box::new(csv)), file, result });
    }

    /// The review's dimensions and title for the shown model of a CSV import.
    fn csv_imported(&self, csv: &CsvImport, notes: Vec<String>) -> Imported {
        let lang = self.lang();
        let Some(model) = csv.models.get(csv.shown) else {
            return Imported { document: Value::Null, name: String::new(), rows: Vec::new(), row_keys: Vec::new(), notes };
        };
        Imported {
            name: model.label(lang),
            document: model.document.clone(),
            rows: model.rows.clone(),
            row_keys: model.row_keys.clone(),
            notes,
        }
    }

    /// Show another row of the CSV import under review.
    pub fn show_csv_model(&mut self, index: usize) {
        let Some(review) = self.import_review.take() else { return };
        let mut review = review;
        if let (ImportSource::Csv(csv), Ok(imported)) = (&mut review.source, &review.result) {
            if index < csv.models.len() {
                csv.shown = index;
                let notes = imported.notes.clone();
                review.result = Ok(self.csv_imported(csv, notes));
            }
        }
        self.import_review = Some(review);
    }

    /// Change the preset or the units of the CSV import under review and read it again.
    pub fn change_csv(&mut self, change: impl FnOnce(&mut CsvImport)) {
        let Some(review) = self.import_review.take() else { return };
        match review.source {
            ImportSource::Csv(mut csv) => {
                change(&mut csv);
                self.review_csv(review.file, *csv);
            }
            source => self.import_review = Some(ImportReview { source, ..review }),
        }
    }

    /// A picked mapping preset file for the CSV import under review.
    fn use_csv_preset(&mut self, label: String, bytes: &[u8]) {
        let preset = serde_json::from_slice::<Value>(bytes)
            .map_err(|_| self.lang().t("import.error.json").to_string())
            .and_then(|raw| bikecraft_host::csv_import::validate_preset(&raw).map_err(|e| self.host_error(&e)));
        match preset {
            Ok(preset) if matches!(self.import_review.as_ref().map(|r| &r.source), Some(ImportSource::Csv(_))) => {
                self.change_csv(|csv| {
                    csv.preset = CsvPreset::File(label, preset);
                    csv.length = None;
                    csv.angle = None;
                });
            }
            Ok(_) => {}
            Err(e) => self.toast(format!("{label}: {e}"), true),
        }
    }

    /// "Use imported project": open it in a new tab, unsaved. A CSV import opens
    /// every chosen row, each in its own tab.
    pub fn accept_import(&mut self) {
        let Some(review) = self.import_review.take() else { return };
        if let ImportSource::Csv(csv) = review.source {
            let mut opened = 0;
            for (i, model) in csv.models.into_iter().enumerate() {
                if csv.chosen.contains(&i) && self.load(model.document, None, "imported", false) {
                    opened += 1;
                }
            }
            if opened > 0 {
                let msg = format!("{}: {} ({opened})", self.lang().t("imported"), review.file);
                self.toast(msg, false);
            }
            return;
        }
        let Ok(imported) = review.result else { return };
        if self.load(imported.document, None, "imported", false) {
            let msg = format!("{}: {}", self.lang().t("imported"), review.file);
            self.toast(msg, false);
        }
    }

    // A popup row disappears as soon as it opens the dialog. Return to the
    // persistent control that owned the popup instead.
    pub(crate) fn dialog_opener(&mut self, id: egui::Id) {
        self.dialog_focus.opener = Some(id);
    }

    pub(crate) fn panel_opener(&self, ctx: &egui::Context) -> Option<egui::Id> {
        ctx.memory(|m| m.focused()).or(self.dialog_focus.opener)
    }

    // ----- shortcuts ----------------------------------------------------------------------------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let typing = ctx.egui_wants_keyboard_input();
        let was_text_edit = ctx.data(|d| d.get_temp::<bool>(egui::Id::NULL.with("was-text-edit")).unwrap_or(false));
        // From the command table. On macOS the native menu has the same key
        // equivalents and wins; the app still handles the ones the menu lacks.
        // egui matches modifiers logically (an extra Shift still matches), so the
        // Shift shortcuts go first: ⇧⌘Z is Redo, not Undo; ⌃⇧Tab is the previous tab.
        // The colour picker popup is modal in every state (loading, failure, ready): its
        // open commands wait until it closes, and Escape never reaches the panel below.
        // Gated on the active-well temp alone so the held-loading state is covered too.
        let colour_popup_open = self.panel().is_some_and(|p| {
            p.cmd == "colours" && ctx.data(|d| d.get_temp::<String>(crate::forms::diagram::colour_active_id(p.opened))).is_some()
        });
        let shifted = commands::COMMANDS.iter().filter(|c| c.shortcut.is_some_and(|s| s.shift));
        let plain = commands::COMMANDS.iter().filter(|c| c.shortcut.is_some_and(|s| !s.shift));
        if !colour_popup_open {
            for c in shifted.chain(plain) {
                let Some(s) = c.shortcut else { continue };
                if cfg!(target_os = "macos") && self.menu_handles(c.id) {
                    continue;
                }
                if matches!(c.id, "undo" | "redo") {
                    continue;
                }
                if ctx.input_mut(|i| i.consume_shortcut(&s.egui())) {
                    self.run_command(c.id, ctx);
                }
            }
            // ⌘+ also arrives as Plus on some layouts.
            if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus))) {
                self.run(Action::ZoomIn, ctx);
            }
        }
        // An open list or menu takes Esc first and closes itself; the window under it stays.
        if !colour_popup_open
            && (self.drag.is_some() || !egui::Popup::is_any_open(ctx))
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape) || i.consume_key(Modifiers::SHIFT, Key::Escape))
        {
            if let Some(drag) = &self.drag {
                let bend = matches!(drag.target, DragTarget::PlanBend { .. });
                self.cancel_drag();
                ctx.data_mut(|d| d.remove::<String>(egui::Id::NULL.with("component-drag-error")));
                if bend {
                    self.toast(self.lang().t("plan.cancelled"), false);
                }
            } else if self.prompt.is_some() {
                self.prompt = None;
                self.close_after_save = None;
            } else if self.pending_cmd.is_some() && !crate::forms::componenti::deferred::parked(self) {
                // The pending-changes question: Esc is its Cancel, the typed values stay.
                self.answer_pending(None);
            } else if self.settings_open {
                // Esc first clears a Settings search, then closes the window.
                if self.settings_query.is_empty() {
                    self.settings_open = false;
                } else {
                    self.settings_query.clear();
                }
            } else if self.about_open {
                self.about_open = false;
            } else if self.link_dialog.is_some() {
                self.link_dialog = None;
            } else if self.templates.is_some() {
                self.templates = None;
            } else if self.share.is_some() {
                self.close_share();
            } else if self.archive.is_some() {
                self.archive = None;
            } else if self.import_review.is_some() {
                self.import_review = None;
            } else if self.wizard.is_some() {
                self.wizard = None;
            } else {
                // Every Esc that reaches the work area clears the 3D measurement,
                // however briefly the key was down (the canvas never sees the event).
                if self.has_doc() {
                    self.doc_mut().model.clear_measure();
                }
                if self.pick_request().is_some() {
                    // Esc first cancels a point pick, the panel stays.
                    self.cancel_pick();
                } else if self.panel_mut().and_then(|p| p.sel.remove("preview_zoom")).is_some() {
                    if let Some(p) = self.panel_mut() {
                        p.sel.insert("z_ret".into(), String::new());
                    }
                    ctx.request_repaint();
                } else if let Some(badge) = self.panel_mut().and_then(|p| p.slider_badge.take()) {
                    ctx.memory_mut(|m| m.request_focus(badge));
                    ctx.request_repaint();
                } else if self.panel_shown()
                    && (self.panel().is_some_and(|p| p.cmd == "drive_compat")
                        || if self.has_session_revert() {
                            !typing && !was_text_edit
                        } else {
                            crate::workspace::card_owns_escape(self, ctx)
                        })
                {
                    self.dismiss_panel();
                } else if typing {
                    ctx.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                } else if self.screen == Screen::Home && crate::home::close_drawer_if_open(ctx) {
                    // Closed the expanded phone Home drawer and returned focus to its toggle.
                } else if self.screen == Screen::Home && self.has_doc() {
                    self.screen = Screen::Work;
                }
            }
        }
        if !typing && ctx.memory(|m| m.top_modal_layer().is_none()) && ctx.input(|i| i.key_pressed(Key::S) && i.modifiers.is_none()) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("command-search")));
            self.search_key_text = 3;
        }
        // The key's own text must not land in the field it just focused.
        if self.search_key_text > 0 {
            self.search_key_text -= 1;
            let mut dropped = false;
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    let key_text = !dropped && matches!(e, egui::Event::Text(t) if t.eq_ignore_ascii_case("s"));
                    dropped |= key_text;
                    !key_text
                })
            });
            if dropped {
                self.search_key_text = 0;
            }
        }
    }

    fn history_shortcuts(&mut self, ctx: &egui::Context, editing: bool) {
        // TextEdit processes the key while drawing. It can report a change
        // even when an edit and its undo arrive together and leave equal text.
        if ctx.memory(|m| m.top_modal_layer().is_some())
            || ctx.output(|o| {
                o.events.iter().any(|e| {
                    e.widget_info().prev_text_value.is_some()
                        || matches!(e, egui::output::OutputEvent::ValueChanged(info) if info.role == egui::Role::TextInput)
                })
            })
        {
            return;
        }
        for id in ["redo", "undo"] {
            let shortcut = commands::find(id).unwrap().shortcut.unwrap().egui();
            if ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                if !editing || !self.panel_pending() {
                    self.run_command(id, ctx);
                    ctx.request_repaint();
                }
                break;
            }
        }
    }

    /// Commands whose key equivalents the macOS menu bar owns.
    fn menu_handles(&self, id: &str) -> bool {
        #[cfg(target_os = "macos")]
        if let Some(m) = &self.menu {
            return m.has(id);
        }
        let _ = id;
        false
    }

    // ----- frame ----------------------------------------------------------------------------------

    /// Draw one frame into `ui` (the whole window).
    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // The window's close button or ⌘Q: ask first when projects have unsaved changes.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed && self.docs.iter().any(Doc::dirty) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.prompt = Some(Prompt::Quit);
        }
        self.dialog_focus.begin(&ctx);
        self.pump(&ctx);
        #[cfg(target_os = "macos")]
        if let Some(m) = &self.menu {
            m.update_enabled(|w| self.enabled(w));
        }
        self.sync_style(&ctx);
        self.shortcuts(&ctx);
        let editing = ctx.text_edit_focused();
        if !self.has_doc() {
            self.screen = Screen::Home;
        }
        let screen = ctx.content_rect();
        self.class = SizeClass::of(screen.width());
        let previous_readings = std::mem::take(&mut self.probe.readings);
        self.probe = Probe { screen_size: screen.size(), ..Default::default() };
        let t = self.tokens;
        ui.painter().rect_filled(screen, 0.0, t.panel);

        let bar = Rect::from_min_size(screen.min, egui::vec2(screen.width(), theme::size::APP_BAR_HEIGHT));
        crate::chrome::app_bar(self, ui, bar);
        if self.screen == Screen::Home {
            self.revert_and_close_panel();
        }
        let below = Rect::from_min_max(egui::pos2(screen.left(), bar.bottom()), screen.max);
        match self.screen {
            Screen::Home => crate::home::show(self, ui, below),
            Screen::Work => crate::workspace::show(self, ui, below, &previous_readings),
        }
        crate::forms::componenti::parts_tabs::finish_focus_return(ui);
        // A separate sheet window (U4 P1) stays live while another workspace or
        // Home shows; the Disegno canvas registers it itself.
        #[cfg(not(target_family = "wasm"))]
        if !(self.screen == Screen::Work && WORKSPACES[self.workspace].id == "disegno") {
            crate::sheet::show_detached(self, ui.ctx());
        }
        if self.settings_open {
            let layout_note = {
                let p = self.prefs();
                format!(
                    "{} · {:?} · {} {:.0} pt, {} {:.0} pt",
                    self.lang().t(&format!("ws_{}", WORKSPACES[self.workspace].id)),
                    self.class,
                    self.lang().t("tree"),
                    p.tree_width,
                    self.lang().t("toggle_params"),
                    p.params_width
                )
            };
            let mut page = self.settings_page;
            let before = self.prefs();
            let mut win = before;
            let info = settings::Info {
                layout_note,
                tube_records: self.engine.resources().tubes.len(),
                recent: self.recent_projects().count(),
                programs: [crate::forms::genera::Program::SolidCraft, crate::forms::genera::Program::FreeCad]
                    .into_iter()
                    .map(|p| (p.name(), p.locate().map(|path| path.display().to_string())))
                    .collect(),
            };
            let mut query = std::mem::take(&mut self.settings_query);
            let outs = settings::window(ui, &mut self.settings, &mut page, &mut query, &info, &mut win);
            self.probe.overlays.push(bikecraft_ui_kit::panels::window_rect(screen, &win, 600.0));
            self.settings_query = query;
            if win != before {
                self.set_prefs(win);
            }
            for out in outs {
                match out {
                    settings::Out::Close => self.settings_open = false,
                    settings::Out::ResetLayout => self.settings.layout.reset(),
                    settings::Out::ClearRecent => {
                        self.settings.recent.clear();
                        #[cfg(target_family = "wasm")]
                        self.web_recents.clear();
                    }
                }
            }
            self.settings_page = page;
        }
        crate::chrome::dialogs(self, ui);
        crate::wizard::show(self, ui);
        crate::project_windows::show(self, ui);
        crate::chrome::toasts(self, ui);
        crate::export_job::show(self, ui);
        crate::forms::componenti::deferred::frame(self, ui.ctx());
        self.history_shortcuts(&ctx, editing);
        crate::a11y::update(self, &ctx);
        // D6: settle the headset draft precedence after the panel drew.
        if self.panel().is_some_and(|p| p.cmd == "headset") {
            crate::forms::diagram::watch_headset_mode(self);
        }
        // #294: the all-templates pack prepares one joint per frame.
        crate::forms::officina::pack_step(self, ui.ctx());
        #[cfg(target_family = "wasm")]
        io::web::set_unsaved(self.docs.iter().any(Doc::dirty));
        let editing_end = ctx.text_edit_focused();
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL.with("was-text-edit"), editing_end));
        focus_ring(&ctx, self.probe.params_focus);
        self.frames += 1;
    }
}

/// egui confines Tab to the top modal layer. Remember the activating widget
/// before it loses focus (notably Enter in command search), including for
/// dialogs opened on top of another dialog.
#[derive(Default)]
struct DialogFocus {
    stack: Vec<(egui::LayerId, Option<egui::Id>)>,
    opener: Option<egui::Id>,
}

impl DialogFocus {
    fn begin(&mut self, ctx: &egui::Context) {
        let (modal, focus) = ctx.memory(|m| (m.top_modal_layer(), m.focused()));
        if self.stack.last().map(|s| s.0) != modal {
            if let Some(layer) = modal.filter(|layer| !self.stack.iter().any(|s| s.0 == *layer)) {
                self.stack.push((layer, self.opener.take()));
                if focus.and_then(|id| ctx.read_response(id)).is_none_or(|r| r.layer_id != layer) {
                    ctx.memory_mut(|m| {
                        if let Some(id) = focus {
                            m.surrender_focus(id);
                        }
                        m.move_focus(egui::FocusDirection::Next);
                    });
                }
            } else {
                while self.stack.last().map(|s| s.0) != modal {
                    if let Some((_, Some(id))) = self.stack.pop() {
                        ctx.memory_mut(|m| m.request_focus(id));
                    }
                }
            }
        }
        if let Some(id) = ctx.interaction_snapshot(|s| s.clicked).or(focus) {
            self.opener = Some(id);
        }
    }
}

/// Draw last, above custom controls and toasts as well as native egui widgets.
/// Two contrasting strokes remain visible over both filled and quiet actions.
fn focus_ring(ctx: &egui::Context, params: Option<(egui::Id, Rect)>) {
    let Some(response) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) else { return };
    let rect = params.filter(|(id, _)| *id == response.id).map_or(response.interact_rect, |(_, rect)| rect);
    if !rect.is_positive() || !response.enabled() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::TOP, egui::Id::NULL.with("focus-ring")));
    for (width, color) in [(3.0, egui::Color32::WHITE), (1.5, egui::Color32::BLACK)] {
        painter.rect_stroke(rect.expand(1.0), 5, egui::Stroke::new(width, color), egui::StrokeKind::Middle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_family = "wasm"))]
    fn sleeve_length(app: &mut BikeCraftApp, value: &str) {
        let panel = app.panel_mut().unwrap();
        let i = panel.draft_keys.iter().position(|key| key == "seat_sleeve.length_mm").unwrap();
        panel.draft[i] = value.into();
        assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn frame_save_acknowledgement_restores_folded_sleeve_edit() {
        let ctx = egui::Context::default();
        let mut app = BikeCraftApp::new(&ctx, Settings::default(), false);
        app.open_sample();
        app.open_command("sleeves");
        let initial = app.doc().document.clone();
        let on = app.panel().unwrap().draft_keys.iter().position(|key| key == "seat_sleeve.on").unwrap();
        app.panel_mut().unwrap().draft[on] = "true".into();
        sleeve_length(&mut app, "50");
        let saved = app.doc().document.clone();
        let revision = app.doc().history.revision().to_owned();
        let checkpoint = Some(app.frame_save_checkpoint().expect("the panel owns the pending save"));
        let doc = app.doc().id;

        sleeve_length(&mut app, "52");
        assert_eq!(app.doc().history.steps().len(), 2);
        app.tx.send(Msg::Saved { doc, label: "test".into(), path: None, revision, checkpoint }).unwrap();
        app.pump(&ctx);
        sleeve_length(&mut app, "54");
        let latest = app.doc().document.clone();
        assert_eq!(app.doc().history.steps().len(), 3);
        assert!(app.doc().history.dirty());

        app.go_to(1);
        assert_eq!(app.doc().document, saved);
        assert!(!app.doc().history.dirty());
        app.go_to(0);
        assert_eq!(app.doc().document, initial);
        assert!(app.doc().history.dirty());
        app.go_to(2);
        assert_eq!(app.doc().document, latest);
        assert!(app.doc().history.dirty());
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn frame_save_keeps_a_when_the_folded_edit_returns_to_the_predecessor() {
        let ctx = egui::Context::default();
        let mut app = BikeCraftApp::new(&ctx, Settings::default(), false);
        app.open_sample();
        app.open_command("lock");
        app.form_instant("frame_locked", "true");
        let saved = app.doc().document.clone();
        let revision = app.doc().history.revision().to_owned();
        let checkpoint = app.frame_save_checkpoint();
        assert!(checkpoint.is_some());
        app.form_instant("frame_locked", "false");
        assert_eq!(app.doc().history.steps().len(), 1);
        let doc = app.doc().id;
        app.tx.send(Msg::Saved { doc, label: "test".into(), path: None, revision, checkpoint }).unwrap();
        app.pump(&ctx);
        app.form_instant("lock:reach", "true");
        assert_eq!(app.doc().history.steps().len(), 3);
        app.go_to(1);
        assert_eq!(app.doc().document, saved);
        assert!(!app.doc().history.dirty());
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn failed_and_cancelled_frame_saves_leave_ordinary_folding() {
        let ctx = egui::Context::default();
        for cancelled in [false, true] {
            let mut app = BikeCraftApp::new(&ctx, Settings::default(), false);
            app.open_sample();
            app.open_command("sleeves");
            let initial = app.doc().document.clone();
            let on = app.panel().unwrap().draft_keys.iter().position(|key| key == "seat_sleeve.on").unwrap();
            app.panel_mut().unwrap().draft[on] = "true".into();
            sleeve_length(&mut app, "50");
            let pending = app.frame_save_checkpoint().expect("save captured the current step");
            sleeve_length(&mut app, "52");

            drop(pending);
            let result = if cancelled { Msg::SaveCancelled { doc: app.doc().id } } else { Msg::Failed("write failed".into()) };
            app.tx.send(result).unwrap();
            app.pump(&ctx);
            sleeve_length(&mut app, "54");
            assert_eq!(app.doc().history.steps().len(), 2);
            app.go_to(0);
            assert_eq!(app.doc().document, initial);
            assert!(!app.doc().history.dirty());
        }
    }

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

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let work = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 600.0));
        let mut v = ViewXf { center: [100.0, 50.0], scale: 0.5 };
        let at = egui::pos2(800.0, 100.0);
        let before = v.visible(work);
        let p = |v: &ViewXf| [v.center[0] + (at.x - 500.0) / v.scale, v.center[1] + (at.y - 300.0) / v.scale];
        let p0 = p(&v);
        v.zoom_at(work, at, 2.0);
        let p1 = p(&v);
        assert!((p0[0] - p1[0]).abs() < 1e-3 && (p0[1] - p1[1]).abs() < 1e-3);
        assert!((v.scale - 1.0).abs() < 1e-6);
        assert!(v.visible(work)[2] < before[2]);
        v.zoom_at(work, at, 1e6);
        assert_eq!(v.scale, MAX_SCALE);
        let c = v.center;
        v.pan(egui::vec2(40.0, -20.0));
        assert!((c[0] - v.center[0] - 1.0).abs() < 1e-4 && (v.center[1] - c[1] - 0.5).abs() < 1e-4);
    }
}

/// These panel forms fold committed actions and Apply into their opening's history step.
fn frame_panel_session(cmd: &str) -> bool {
    matches!(cmd, "lock" | "special" | "features" | "vents" | "joints" | "sleeves" | "power_unit")
}
