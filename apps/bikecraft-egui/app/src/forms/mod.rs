//! The parameter panels built from the solved project (U2c, U3): each command's
//! fields as Studio's panels show them, and how a panel's typed values become one
//! engine edit (one undo step).
//!
//! A panel is a [`Form`]: a list of [`Field`]s with their shown values. The
//! panel's draft (`ParamPanel::draft`) holds one text per field; a field whose
//! text differs from its shown value is pending. Selector fields (which tube,
//! which side) rebuild the form; instant fields (modes, locks, the reference)
//! act as soon as they change, as in Studio. Fields with a schematic anchor get
//! a letter, drawn on the panel's schematic of the real frame.
//!
//! Each ribbon group has its own module with a [`Panel`] table (`PANELS`) and a
//! tree hook (`tree`); [`REGISTRY`] lists the tables. A command with an entry
//! has a real panel; any other keeps the phase stub. Adding a panel touches only
//! its group's module (and its group's `assets/i18n/shell-<group>.json`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::app::BikeCraftApp;
use crate::engine::{self, Engine};
use crate::i18n::Lang;
use crate::settings::Units;

pub mod ciclista;
pub mod componenti;
pub(crate) mod diagram;
#[cfg(not(target_family = "wasm"))]
pub use diagram::{miter_angle_deg, miter_quarter_words, miter_quarter_words_for_joint};
pub mod features;
pub mod giunzioni;
pub mod ispezione;
mod panel_diagram;
pub mod studi;
pub mod telaio;
pub mod trasmissione;
pub mod tubi;
pub mod verifiche;

// U4: the Disegno and 3D workspaces (`docs/u4-split-plan.md`). Their panels are in
// [`OUTPUT`], their tree hooks in [`output_tree_groups`]; the Progetto lists above
// and below stay as they are, so Progetto packages (K1) and U4 never edit the same line.
#[path = "confronta.rs"]
pub mod lazy_compare;
pub use lazy_compare as confronta;
pub(crate) mod compare_door;
pub mod esporta;
pub mod genera;
pub mod modello;
pub mod officina;
pub mod quote;
pub mod tavola;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Mm,
    Deg,
    /// A fraction 0–1 typed as a percentage.
    Pct,
    /// A percentage stored in percentage points.
    Percent,
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A draft value retained while editing another station.
    Hidden,
    Heading,
    Number {
        unit: Unit,
        min: Option<f64>,
        max: Option<f64>,
    },
    /// (value, label) pairs.
    Choice(Vec<(String, String)>),
    /// Wrapping buttons for short options (stations and presets).
    Chips(Vec<(String, String)>),
    /// A row of short selectors, all visible.
    Switch(Vec<(&'static str, String)>),
    Check,
    Text,
    /// A read-only value.
    Info,
    /// A button that runs the panel's action.
    Button,
    /// A read-only table of results (`value` unused): column titles, then rows.
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// A read-only line chart (`value` unused; the label is its title): the axis
    /// titles, then named series of (x, y) points in model units. Hovering a point
    /// shows its values (cable travel, ratios by gear).
    Plot {
        x: String,
        y: String,
        series: Vec<(String, Vec<[f64; 2]>)>,
    },
    /// A read-only SVG preview (`value` unused; the label is its title): the SVG
    /// text and the height it takes in points, drawn across the panel width on
    /// light paper in both themes ([`crate::preview`]). Comparison, templates,
    /// export previews.
    Svg {
        svg: String,
        height: f32,
    },
    /// A dimension drawing loaded through the shared lazy door. Its letters
    /// address the following lettered fields, up to the next drawing.
    PanelDiagram(&'static str),
    /// The shared diagram slot (#267): an SVG like [`Kind::Svg`] with lettered
    /// badges at `marks` (fractions of the drawing's width and height, from its
    /// top left). A badge's letter is the letter of the field it stands for, and
    /// clicking it focuses that field.
    Diagram {
        svg: String,
        height: f32,
        marks: Vec<(char, [f32; 2])>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behaviour {
    /// Typed into the draft, applied with Apply or Done.
    Draft,
    /// Picks what the form shows (a member, a side); rebuilds the form.
    Selector,
    /// Acts at once (a mode, a lock, the reference).
    Instant,
}

/// Where a field's letter sits on the schematic: a ground point of the frame,
/// or the middle of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Point(&'static str),
    Between(&'static str, &'static str),
}

#[derive(Clone, Debug)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub kind: Kind,
    /// The shown value as text: a formatted number, a choice value, "true"/"false".
    pub value: String,
    pub enabled: bool,
    pub behaviour: Behaviour,
    pub anchor: Option<Anchor>,
    pub letter: Option<char>,
    pub hint: Option<String>,
    pub error: Option<String>,
    /// A decorative icon before a heading's text.
    pub icon: Option<&'static str>,
    /// Visible but unavailable choices and the reason to show beside each.
    pub unavailable: std::collections::BTreeMap<String, String>,
}

impl Field {
    pub fn new(key: impl Into<String>, label: impl Into<String>, kind: Kind, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: clean(&label.into()),
            kind,
            value: value.into(),
            enabled: true,
            behaviour: Behaviour::Draft,
            anchor: None,
            letter: None,
            hint: None,
            error: None,
            icon: None,
            unavailable: Default::default(),
        }
    }
    pub fn at(mut self, a: Anchor) -> Self {
        self.anchor = Some(a);
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn behaviour(mut self, b: Behaviour) -> Self {
        self.behaviour = b;
        self
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }
    /// A heading's decorative icon (its text stays).
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    /// The letter a [`Kind::Diagram`] badge links to this field with.
    pub fn letter(mut self, l: char) -> Self {
        self.letter = Some(l);
        self
    }
    pub fn unit(&self) -> Option<Unit> {
        match self.kind {
            Kind::Number { unit, .. } => Some(unit),
            _ => None,
        }
    }
}

/// Studio labels sometimes carry their unit ("Lunghezza (mm)"); the field's unit
/// column already shows it.
pub(crate) fn clean(label: &str) -> String {
    for unit in [" (mm)", " (°)", " (%)"] {
        if let Some(stripped) = label.strip_suffix(unit) {
            return stripped.to_string();
        }
    }
    label.to_string()
}

#[derive(Clone, Debug, Default)]
pub struct Form {
    pub fields: Vec<Field>,
    pub notes: Vec<String>,
    /// A deferred panel message and whether it is a failure.
    pub deferred: Option<(bool, String)>,
    /// Members drawn in the accent on the schematic.
    pub highlight: Vec<(&'static str, &'static str)>,
    /// Draw the lettered schematic on top.
    pub schematic: bool,
    /// A dimension drawing from the shared lazy diagram bundle.
    pub diagram: Option<&'static str>,
    /// Open as a window (studies, wizards, labs; UI plan §3.4) instead of the
    /// parameter panel. Rendered in the panel until the window host lands (U3 P5).
    pub window: bool,
    /// There are no edits to apply (results, checks or immediate view controls).
    /// The footer has a single Close button.
    pub read_only: bool,
    /// Apply updates a local view or analysis, without writing the project or a library.
    pub transient_draft: bool,
    /// Used at the bench, with gloves or on a tablet: its buttons are
    /// [`bikecraft_ui_kit::theme::size::BENCH_HEIGHT`] tall.
    pub bench: bool,
}

impl Form {
    #[cfg_attr(target_family = "wasm", inline(never))]
    pub fn push(&mut self, f: Field) {
        self.fields.push(f);
    }
    #[inline(never)]
    pub fn dimension_view(&mut self, id: &'static str) {
        self.push(Field::new(format!("#{}", self.fields.len()), "", Kind::PanelDiagram(id), ""));
    }
    pub fn heading(&mut self, label: &str) {
        self.push(Field::new(format!("#{}", self.fields.len()), label, Kind::Heading, ""));
    }
    pub fn info(&mut self, key: &str, label: &str, value: String) {
        self.push(Field::new(key, label, Kind::Info, value));
    }
    #[cfg_attr(target_family = "wasm", inline(never))]
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
    /// Give letters A, B, C… to the anchored fields, in order.
    fn letter(mut self) -> Self {
        let mut next = b'A';
        for f in &mut self.fields {
            if f.anchor.is_some() && next <= b'Z' {
                f.letter = Some(next as char);
                next += 1;
            }
        }
        self
    }
}

// ----- formatting -----------------------------------------------------------------

pub fn format(lang: Lang, units: Units, unit: Unit, v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    match unit {
        Unit::Mm => units.format(v, lang),
        Unit::Deg => lang.number(v, 2),
        Unit::Pct => lang.number(v * 100.0, 1),
        Unit::Plain | Unit::Percent => lang.number(v, 3),
    }
}

pub fn unit_text(units: Units, unit: Unit) -> &'static str {
    match unit {
        Unit::Mm => units.suffix(),
        Unit::Deg => "°",
        Unit::Pct | Unit::Percent => "%",
        Unit::Plain => "",
    }
}

/// Parse typed text back to model units; `None` when it is not a number.
#[cfg_attr(target_family = "wasm", inline(never))]
pub fn parse(units: Units, unit: Unit, text: &str) -> Option<f64> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    v.is_finite().then(|| match unit {
        Unit::Mm => units.parse(v),
        Unit::Pct => v / 100.0,
        _ => v,
    })
}

// ----- building ------------------------------------------------------------------------

pub struct Ctx<'a> {
    pub lang: Lang,
    pub units: Units,
    pub app: &'a BikeCraftApp,
    pub sel: &'a BTreeMap<String, String>,
}

impl Ctx<'_> {
    pub fn t(&self, key: &str) -> String {
        self.lang.t(key).to_string()
    }
    pub fn scene(&self) -> &Value {
        &self.app.doc().drawing.scene
    }
    pub fn geometry(&self) -> &Value {
        engine::geometry(&self.app.doc().document)
    }
    pub fn frame(&self) -> bool {
        self.app.reference_frame
    }
    pub fn value(&self, key: &str) -> Option<f64> {
        Engine::field_value(&self.app.doc().drawing, key, self.frame())
    }
    pub fn num(&self, key: &str, label: &str, unit: Unit, v: Option<f64>) -> Field {
        let (min, max) = limits(key);
        let value = v.map_or_else(String::new, |v| {
            if unit == Unit::Mm && key == "chain_pitch_mm" {
                self.lang.number(self.units.show(v), 2)
            } else if unit == Unit::Deg && key == "seat_angle" {
                self.app.value_text(key, v)
            } else {
                format(self.lang, self.units, unit, v)
            }
        });
        Field::new(key, self.t(label), Kind::Number { unit, min, max }, value)
    }
    pub fn geo(&self, key: &str, unit: Unit) -> Field {
        self.num(key, &format!("geometry.field.{key}"), unit, self.value(key))
    }
    pub fn choice(&self, key: &str, label: &str, options: Vec<(String, String)>, value: &str) -> Field {
        Field::new(key, self.t(label), Kind::Choice(options), value)
    }
    pub fn check(&self, key: &str, label: &str, on: bool) -> Field {
        Field::new(key, self.t(label), Kind::Check, if on { "true" } else { "false" })
    }
    pub fn sel(&self, key: &str, default: &str) -> String {
        self.sel.get(key).cloned().unwrap_or_else(|| default.to_string())
    }
    pub fn active(&self) -> Vec<&'static str> {
        engine::active_controls(self.scene())
    }
    pub fn locked(&self) -> bool {
        self.scene()["constraints"]["frame_locked"] == true
    }
    pub fn mm(&self, v: Option<f64>) -> String {
        v.filter(|v| v.is_finite()).map_or("—".into(), |v| format!("{} {}", self.units.format(v, self.lang), self.units.suffix()))
    }
}

/// Studio's range checks before solving (`geometry-limits.js`): (min, max), open.
pub fn limits(key: &str) -> (Option<f64>, Option<f64>) {
    let r = match key {
        "reach" => (100.0, 700.0),
        "stack" => (200.0, 1000.0),
        "head_angle" | "seat_angle" => (45.0, 90.0),
        "head_length" => (30.0, 400.0),
        "seat_length" => (200.0, 800.0),
        "chainstay" => (200.0, 700.0),
        "bb_drop" => (-100.0, 150.0),
        "rear_old" => (50.0, 250.0),
        "bb_width" => (30.0, 150.0),
        "bb_od" => (20.0, 80.0),
        "head_od" | "head_upper_od" => (30.0, 90.0),
        "head_id" => (20.0, 80.0),
        "seat_od" => (20.0, 50.0),
        "seat_wall" => (0.0, 5.0),
        "seat_bend_height" => (20.0, 300.0),
        "belt_pitch_mm" => bikecraft_core::BELT_PITCH_MM,
        "extra_pairs" => (bikecraft_core::EXTRA_PAIRS.0.into(), bikecraft_core::EXTRA_PAIRS.1.into()),
        "chain_pitch_mm" => bikecraft_core::CHAIN_PITCH_MM,
        _ => return (None, None),
    };
    (Some(r.0), Some(r.1))
}

// ----- registry ----------------------------------------------------------------------------

/// A panel's result: the new document, or `None` when nothing changed (or the
/// field only changed the view, or the button opened something else).
pub type Outcome = Result<Option<Value>, String>;

/// How a panel confirms edits. Read-only states may still offer named tool actions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Confirmation {
    Draft,
    Tool,
    Custom,
}

pub fn confirmation(cmd: &str) -> Option<Confirmation> {
    use Confirmation::{Custom, Draft, Tool};
    Some(match cmd {
        "dimension" | "size_run" | "kinematics" | "drive_wizard" => Custom,
        "references" | "import_geometry" | "gear_table" | "drive_compat" | "show_rider" | "steering" | "lean" | "fork_travel" | "uci"
        | "project_checks" | "connections" | "beam" | "standard_dims" | "reset_dims" | "drawing_settings" | "visible_parts"
        | "multi_sheet" | "view_side" | "view_chainstay" | "view_seatstay" | "view_cockpit" | "separate_window" | "vs_revision"
        | "vs_photo" | "deltas" | "miters" | "miter_templates" | "export_miter_pack" | "cnc" | "frame_bag" | "export_svg"
        | "export_dxf" | "export_png" | "export_pdf" | "export_csv" | "export_components" | "export_bom" | "orbit" | "measure3d"
        | "generate_step" | "open_solidcraft" | "open_freecad" | "export_step" | "export_bodies" | "export_mesh" | "export_reports" => Tool,
        "primary" | "rear" | "topology" | "special" | "sources" | "add_tube" | "lock" | "solve_modes" | "features" | "vents"
        | "tube_catalog" | "profile" | "sections" | "sleeves" | "material" | "seatstays" | "chainstays" | "rear_triangle" | "routing"
        | "joints" | "fork" | "headset" | "stem" | "handlebar" | "saddle" | "seatpost" | "wheels" | "brakes" | "bottles" | "fenders"
        | "pump" | "rack" | "bags" | "from_catalog" | "chainrings" | "cranks" | "chain" | "chainline" | "derailleurs" | "pedals"
        | "drive_lab" | "rider_profile" | "posture" | "shoes" | "assisted_fit" | "mass" | "tolerances" | "inspection" | "long_john"
        | "longtail" | "tandem" | "power_unit" | "add_dim" | "add_note" | "paper" | "title_block" | "tube_stock" | "cut_list"
        | "section" | "colours" | "decals" => Draft,
        _ => return None,
    })
}

/// The tools ([`Confirmation::Tool`]) with something to type or choose, which is not a change to
/// apply. The others have no such field.
fn tool_with_inputs(cmd: &str) -> bool {
    cmd.starts_with("export_")
        || matches!(
            cmd,
            "references"
                | "standard_dims"
                | "visible_parts"
                | "drawing_settings"
                | "steering"
                | "lean"
                | "fork_travel"
                | "uci"
                | "orbit"
                | "generate_step"
                | "vs_photo"
                | "vs_revision"
                | "miters"
                | "miter_templates"
        )
}

#[test]
fn registered_panels_declare_confirmation() {
    for cmd in commands().into_iter().chain(["primary", "dimension", "size_run", "kinematics"]) {
        assert!(confirmation(cmd).is_some(), "{cmd}");
        assert!(!tool_with_inputs(cmd) || confirmation(cmd) == Some(Confirmation::Tool), "{cmd}");
    }
}

/// One command's panel.
pub struct Panel {
    pub cmd: &'static str,
    /// Its geometry fields freeze while the frame is locked (Telaio and Tubi).
    pub frame_lock: bool,
    pub build: fn(&Ctx) -> Form,
    /// Apply the typed values (called only when some differ from the shown ones).
    pub apply: fn(&Draft) -> Outcome,
    /// An instant field changed: (key, new value).
    pub instant: fn(&mut BikeCraftApp, &str, &str) -> Outcome,
    /// A button was pressed: its key.
    pub action: fn(&mut BikeCraftApp, &str) -> Outcome,
}

/// Defaults for panels without instant fields or buttons.
pub fn no_instant(_: &mut BikeCraftApp, _: &str, _: &str) -> Outcome {
    Ok(None)
}
pub fn no_action(_: &mut BikeCraftApp, _: &str) -> Outcome {
    Ok(None)
}

/// Every group's panels. Package owners edit only their own module's table.
pub const REGISTRY: &[&[Panel]] = &[
    telaio::PANELS,
    features::PANELS,
    tubi::PANELS,
    componenti::PANELS,
    trasmissione::PANELS,
    ciclista::PANELS,
    verifiche::PANELS,
    studi::PANELS,
];

/// The Disegno and 3D panels (U4), one table per package. A panel's command may
/// live in another workspace's ribbon (`miters`, Tubi › Officina, is in `officina`).
pub const OUTPUT: &[&[Panel]] =
    &[tavola::PANELS, quote::PANELS, compare_door::PANELS, officina::PANELS, esporta::PANELS, modello::PANELS, genera::PANELS];

fn all_panels() -> impl Iterator<Item = &'static Panel> {
    REGISTRY.iter().chain(OUTPUT.iter()).flat_map(|t| t.iter())
}

pub fn panel(cmd: &str) -> Option<&'static Panel> {
    all_panels().find(|p| p.cmd == cmd)
}

/// The commands with a real panel (the primary dimensions and the one-reading
/// panel have their own forms in `form_ui`).
pub fn commands() -> Vec<&'static str> {
    all_panels().map(|p| p.cmd).collect()
}

pub fn has_form(cmd: &str) -> bool {
    panel(cmd).is_some()
}

/// A group of rows a module adds to the project tree (U3: Components, Drivetrain,
/// Rider…); clicking a row opens `cmd`.
pub struct TreeGroup {
    pub icon: &'static str,
    pub label: String,
    pub rows: Vec<TreeRow>,
}

pub struct TreeRow {
    pub label: String,
    pub value: String,
    pub cmd: &'static str,
    /// Selector values to open the panel with (which wheel, which side).
    pub sel: Vec<(String, String)>,
    /// An eye left of the label that shows or hides the row's item without
    /// opening its panel (the 3D Bodies group).
    pub eye: Option<Eye>,
}

/// A tree row's eye: whether its item is shown, and what showing or hiding it
/// does, given the row's selector values.
#[derive(Clone, Copy)]
pub struct Eye {
    pub shown: bool,
    pub set: fn(&mut BikeCraftApp, &[(String, String)], bool),
}

/// The tree groups every module adds, in ribbon order.
pub fn tree_groups(app: &BikeCraftApp) -> Vec<TreeGroup> {
    [telaio::tree, features::tree, tubi::tree, componenti::tree, trasmissione::tree, ciclista::tree, verifiche::tree, studi::tree]
        .iter()
        .flat_map(|f| f(app))
        .collect()
}

/// The tree groups of the Disegno (sheets and their content) or 3D (bodies)
/// workspace, from the U4 modules; empty for Progetto, whose tree is
/// [`tree_groups`]. While a workspace has none, `tree.rs` shows its placeholder rows.
pub fn output_tree_groups(app: &BikeCraftApp, env: crate::commands::Env) -> Vec<TreeGroup> {
    use crate::commands::Env;
    let hooks: &[fn(&BikeCraftApp) -> Vec<TreeGroup>] = match env {
        Env::Disegno => &[tavola::tree, quote::tree, compare_door::tree, officina::tree, esporta::tree],
        Env::Model => &[modello::tree, genera::tree],
        Env::Progetto | Env::App => &[],
    };
    hooks.iter().flat_map(|f| f(app)).collect()
}

/// The form of `cmd` for the active project; `sel` holds the selector values.
pub fn build(app: &BikeCraftApp, cmd: &str, sel: &BTreeMap<String, String>) -> Form {
    let c = Ctx { lang: app.lang(), units: app.settings.units, app, sel };
    let Some(p) = panel(cmd) else { return Form::default() };
    let mut form = (p.build)(&c);
    // A tool works through its own buttons, and an editor may have nothing to edit yet: neither
    // has anything to apply.
    if tool_with_inputs(cmd)
        || !has_apply_target(&form)
            && (form.window || !app.staged_panel())
            && !(cmd == "vents" && form.fields.iter().any(|f| f.key.starts_with("seal:")))
    {
        form.read_only = true;
    }
    if let Some(preview) = esporta::preview_field(app, cmd, sel) {
        form.fields.insert(0, preview);
    }
    if form.fields.iter().any(|f| {
        f.enabled
            && matches!(
                f.key.as_str(),
                "mount_front"
                    | "mount_seat"
                    | "catalog_apply"
                    | "catalog_restore"
                    | "mine.apply"
                    | "drivetrain_grid"
                    | "make_active"
                    | "estimates"
                    | "save_rider"
            )
    }) {
        form.notes.push(c.t("panel.immediate").to_owned());
    }
    let mut form = form.letter();
    // Locking the frame freezes its geometry; the reference, the lock itself and
    // the sources stay open, as in Studio.
    if p.frame_lock && c.locked() {
        for f in &mut form.fields {
            if f.behaviour == Behaviour::Draft
                && !(cmd == "rear_triangle" && f.key == "slider_position_mm")
                && !matches!(
                    f.kind,
                    Kind::Heading | Kind::Info | Kind::Table { .. } | Kind::Plot { .. } | Kind::Svg { .. } | Kind::PanelDiagram(_)
                )
            {
                f.enabled = false;
            }
        }
        if cmd != "add_tube" {
            form.notes.insert(0, c.t("drawing.sideLocked"));
        }
    }
    componenti::deferred::freeze(&c, &mut form);
    componenti::freeze_cockpit(&c, &mut form);
    form
}

/// True when a panel has an explicit Apply action or something to edit: a draft input or, outside
/// a floating window, one that takes effect at once. Without either it shows a single Close button
/// instead of Cancel + permanently disabled Apply.
#[inline(never)]
fn has_apply_target(form: &Form) -> bool {
    form.fields.iter().any(|f| {
        f.key == crate::form_ui::WINDOW_APPLY
            || (f.behaviour == Behaviour::Draft || !form.window && f.behaviour != Behaviour::Selector)
                && matches!(f.kind, Kind::Number { .. } | Kind::Check | Kind::Choice(_) | Kind::Chips(_) | Kind::Switch(_) | Kind::Text)
    })
}

// ----- applying ----------------------------------------------------------------------------

/// What a panel's Apply turns into: a new document and the history detail.
pub type Applied = Option<(Value, String)>;

/// The typed values that differ from the shown ones, parsed and range-checked.
fn changed<'a>(app: &BikeCraftApp, form: &'a Form, draft: &'a [String]) -> Result<Vec<(&'a Field, Value)>, String> {
    changed_with_focus(app, form, draft).map_err(|(_, message)| message)
}

type FormError = (Option<usize>, String);

#[inline(never)]
pub(crate) fn draft_differs(units: Units, unit: Option<Unit>, draft: &str, shown: &str) -> bool {
    draft.trim() != shown.trim()
        && !unit.is_some_and(|unit| parse(units, unit, draft).is_some_and(|value| parse(units, unit, shown) == Some(value)))
}

#[cfg_attr(target_family = "wasm", inline(never))]
fn changed_with_focus<'a>(app: &BikeCraftApp, form: &'a Form, draft: &'a [String]) -> Result<Vec<(&'a Field, Value)>, FormError> {
    let lang = app.lang();
    let units = app.settings.units;
    let mut out = Vec::new();
    for (i, (f, text)) in form.fields.iter().zip(draft).enumerate() {
        if f.behaviour != Behaviour::Draft || !f.enabled || !draft_differs(units, f.unit(), text, &f.value) {
            continue;
        }
        let value = match &f.kind {
            Kind::Number { unit, min, max } => {
                let required_sleeve_value = form.diagram == Some("frame_sleeves")
                    && f.key.split_once('.').is_some_and(|(sleeve, key)| {
                        matches!(sleeve, "seat_sleeve" | "seat_sleeve_lower")
                            && matches!(key, "setback_mm" | "radial_gap_mm")
                            && form.fields.iter().zip(draft).any(|(field, value)| field.key == format!("{sleeve}.on") && value == "true")
                    });
                if text.trim().is_empty() && !required_sleeve_value {
                    Value::Null
                } else {
                    let v = parse(units, *unit, text)
                        .ok_or_else(|| (Some(i), lang.f("field_invalid", &[("field", &f.label), ("text", text.trim())])))?;
                    if let (Some(lo), Some(hi)) = (min, max) {
                        let closed = matches!(f.key.as_str(), "bb_drop" | "slider_position_mm" | "extra_pairs");
                        let inside = if closed { v >= *lo && v <= *hi } else { v > *lo && v < *hi };
                        if !inside {
                            let u = unit_text(units, *unit);
                            let read = |v| {
                                if f.key == "slider_position_mm" { lang.number(units.show(v), 6) } else { format(lang, units, *unit, v) }
                            };
                            let (a, b) = (format!("{}{u}", read(*lo)), format!("{}{u}", read(*hi)));
                            let key = if closed { "geometry.range.closed" } else { "geometry.range.open" };
                            return Err((Some(i), lang.f(key, &[("field", &f.label), ("min", &a), ("max", &b)])));
                        }
                    }
                    json!(v)
                }
            }
            Kind::Check => json!(text == "true"),
            Kind::Choice(_) | Kind::Chips(_) | Kind::Text => json!(text.trim()),
            _ => continue,
        };
        out.push((f, value));
    }
    Ok(out)
}

/// A panel's typed values, handed to its `apply`.
pub struct Draft<'a> {
    pub app: &'a BikeCraftApp,
    pub cmd: &'a str,
    pub form: &'a Form,
    pub draft: &'a [String],
    pub sel: &'a BTreeMap<String, String>,
    /// The changed fields with their parsed values (never empty).
    pub edits: Vec<(&'a Field, Value)>,
    /// The field rejected by a shared reader during panel-specific validation.
    error_field: std::cell::Cell<Option<usize>>,
}

impl Draft<'_> {
    /// Keep a field-specific validation error with its input.
    pub(super) fn field_error(&self, key: &str, message: String) -> String {
        self.error_field.set(self.form.fields.iter().position(|field| field.key == key));
        message
    }

    fn first_edit(&self) -> Option<usize> {
        let field = self.edits.iter().find(|(_, value)| value.is_null()).or_else(|| self.edits.first())?.0;
        self.form.fields.iter().position(|candidate| candidate.key == field.key)
    }
    pub fn doc(&self) -> &Value {
        &self.app.doc().document
    }
    pub fn scene(&self) -> &Value {
        &self.app.doc().drawing.scene
    }
    pub fn engine(&self) -> &Engine {
        &self.app.engine
    }
    pub fn geometry(&self) -> &Value {
        engine::geometry(self.doc())
    }
    /// The parsed value of a changed field.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.edits.iter().find(|(f, _)| f.key == key).map(|(_, v)| v)
    }
    /// The typed text of a field, changed or not (for edits that rewrite a whole object).
    pub fn text(&self, key: &str) -> Option<String> {
        self.form.fields.iter().position(|f| f.key == key).map(|i| self.draft[i].trim().to_string())
    }
    /// The typed number of a field, changed or not, in model units.
    pub fn num(&self, key: &str, unit: Unit) -> Option<f64> {
        self.text(key).and_then(|t| parse(self.app.settings.units, unit, &t))
    }
    pub fn sel(&self, key: &str, default: &str) -> String {
        self.sel.get(key).cloned().unwrap_or_else(|| default.to_string())
    }
    /// The changes as (key, value) pairs.
    pub fn pairs(&self) -> Vec<(&str, Value)> {
        self.edits.iter().map(|(f, v)| (f.key.as_str(), v.clone())).collect()
    }
    /// Whether any changed field's key starts with `prefix`.
    pub fn touched(&self, prefix: &str) -> bool {
        self.edits.iter().any(|(f, _)| f.key.starts_with(prefix))
    }
}

/// A shown number without its needless ".0" (or ",0").
pub fn short(text: &str) -> &str {
    let t = text.trim();
    t.strip_suffix(".0").or_else(|| t.strip_suffix(",0")).unwrap_or(t)
}

/// "425 → 430.5 mm": old and new value in the same format, then the unit.
pub fn change_text(old: &str, new: &str, unit: &str) -> String {
    let gap = if unit == "°" || unit == "%" || unit.is_empty() { "" } else { " " };
    format!("{} → {}{gap}{unit}", short(old), short(new))
}

/// The history name of an Apply, in words: "Reach 385 → 391 mm". At most three
/// fields are named. A checkbox says on or off.
fn describe(app: &BikeCraftApp, form: &Form, draft: &[String], edits: &[(&Field, Value)]) -> String {
    let (lang, units) = (app.lang(), app.settings.units);
    let mut parts: Vec<String> = edits
        .iter()
        .take(3)
        .map(|(f, _)| {
            let new = form.fields.iter().position(|g| std::ptr::eq(g, *f)).map_or("", |i| draft[i].trim());
            match &f.kind {
                Kind::Number { unit, .. } => {
                    // The typed value shown like the old one, not as typed.
                    let shown = parse(units, *unit, new).map_or_else(|| new.to_string(), |v| format(lang, units, *unit, v));
                    format!("{} {}", f.label, change_text(&f.value, &shown, unit_text(units, *unit)))
                }
                Kind::Choice(options) | Kind::Chips(options) => {
                    format!("{} → {}", f.label, options.iter().find(|(v, _)| v == new).map_or(new, |(_, l)| l.as_str()))
                }
                Kind::Check => format!("{}: {}", f.label, lang.t(if new == "true" { "p4.on" } else { "p4.off" })),
                _ => f.label.clone(),
            }
        })
        .collect();
    if edits.len() > 3 {
        parts.push("…".into());
    }
    parts.join(" · ")
}

/// Apply the draft of panel `cmd`. `Ok(None)`: nothing to change.
pub fn apply(app: &BikeCraftApp, cmd: &str, form: &Form, draft: &[String], sel: &BTreeMap<String, String>) -> Result<Applied, String> {
    apply_with_focus(app, cmd, form, draft, sel).map_err(|(_, message)| message)
}

/// Which declaration mode wins the headset panel's Apply (D6/D11): the last
/// control touched, else the dirty draft, else the saved state. A catalogue
/// binding saved in the document wins over a saved manual declaration (D3).
/// The body lives in the deferred cockpit module (`panel_diagram::cockpit`);
/// startup callers go through `diagram::cockpit_headset_mode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HeadsetMode {
    None,
    Manual,
    Catalogue,
}

pub(crate) fn apply_with_focus(
    app: &BikeCraftApp,
    cmd: &str,
    form: &Form,
    draft: &[String],
    sel: &BTreeMap<String, String>,
) -> Result<Applied, (Option<usize>, String)> {
    let Some(p) = panel(cmd) else { return Ok(None) };
    let edits = changed_with_focus(app, form, draft)?;
    let add_tube = cmd == "add_tube";
    // D11: a saved catalogue selection stays eligible only while the catalogue
    // mode wins the draft (D6); a manual edit gates the reapply out.
    let shis_reapply = cmd == "headset"
        && diagram::cockpit_headset_mode(app, form, draft, sel) == HeadsetMode::Catalogue
        && form.fields.iter().zip(draft).any(|(field, text)| field.key == "headset_preset" && text.trim() != "custom");
    if add_tube && app.doc().drawing.scene["constraints"]["frame_locked"] == true || !add_tube && edits.is_empty() && !shis_reapply {
        return Ok(None);
    }
    let d = Draft { app, cmd, form, draft, sel, edits, error_field: Default::default() };
    Ok((p.apply)(&d)
        .map_err(|message| {
            let field = d
                .error_field
                .get()
                .or_else(|| match cmd {
                    "sleeves" => tubi::sleeve_error_field(&d, &message),
                    "headset" => diagram::cockpit_headset_error_field(&d, &message),
                    _ => None,
                })
                .or_else(|| d.first_edit());
            // An emptied number the engine cannot read: name the field, not its parser.
            let emptied = d.edits.iter().find(|(f, value)| value.is_null() && matches!(f.kind, Kind::Number { .. }));
            match emptied.filter(|_| app.engine.refusal(&message).is_some_and(|refusal| refusal.is_none())) {
                Some((f, _)) => {
                    let index = form.fields.iter().position(|other| other.key == f.key);
                    (index, app.lang().f("refusal.empty", &[("field", &f.label)]))
                }
                None => (field, message),
            }
        })?
        .map(|next| {
            let detail = if add_tube { diagram::tube_history(&d, &next) } else { describe(app, form, draft, &d.edits) };
            (next, detail)
        }))
}

/// An engine refusal in the panel's language, with the field its rule names.
/// The wording comes from the rule's data, never from the engine's sentence;
/// a rule without data gets the neutral fallback. Other text passes through.
pub(crate) fn localize_refusal(app: &BikeCraftApp, message: String) -> (Option<String>, String) {
    let Some(refusal) = app.engine.refusal(&message) else { return (None, message) };
    let lang = app.lang();
    let fallback = || (None, lang.t("refusal.fallback").to_owned());
    // A rule that gives no detail: English keeps the core's own sentence, the
    // other languages never show it.
    let Some(refusal) = refusal else {
        return if lang == crate::i18n::Lang::En { (None, message) } else { fallback() };
    };
    let value = |name: &str| refusal.values.iter().find(|(key, _)| *key == name).map(|(_, v)| v);
    let part = |name: &str| value(name).and_then(Value::as_str).unwrap_or_default();
    // Lengths, angles or bare counts, told by the datum's name.
    let measure = |datum: &str, v: Option<&Value>| match v {
        Some(Value::String(text)) => text.replace('_', " "),
        Some(v) => match v.as_f64() {
            Some(number) => {
                let unit = if datum.ends_with("_deg") || datum.ends_with("_angle") {
                    Unit::Deg
                } else if datum == "extra_pairs" || datum.starts_with("teeth") {
                    Unit::Plain
                } else {
                    Unit::Mm
                };
                format!("{}{}", format(lang, app.settings.units, unit, number), unit_text(app.settings.units, unit))
            }
            None => v.to_string(),
        },
        None => String::new(),
    };
    match refusal.rule {
        "mismatch" => {
            let (first, second) = (part("first"), part("second"));
            let name = |key: &str| lang.t(&format!("refusal.part.{key}")).to_owned();
            let args =
                [("first", name(first)), ("a", measure(first, value("a"))), ("second", name(second)), ("b", measure(second, value("b")))];
            (None, lang.f("refusal.mismatch", &args.each_ref().map(|(k, v)| (*k, v.as_str()))))
        }
        "disc_first" => (None, lang.t("refusal.discFirst").to_owned()),
        // The value comes from the fitted wheel: say where it is edited.
        "mounted" => {
            let field = part("field");
            let width = value("limit").filter(|v| !v.is_null());
            let place = format!("{} → {}", lang.t("tab.componenti"), lang.t("cmd.wheels"));
            let message = match width {
                Some(_) => lang.f("refusal.mountedTyre", &[("width", &measure(field, width)), ("place", &place)]),
                None => lang.f("refusal.mountedWheel", &[("place", &place)]),
            };
            (Some(field.to_owned()), message)
        }
        rule => {
            let field = part("field");
            let form = app.form();
            let label = match form.as_ref().and_then(|form| form.field(field)) {
                Some(f) => f.label.clone(),
                None => match [format!("geometry.field.{field}"), format!("refusal.part.{field}")].into_iter().find(|key| lang.has(key)) {
                    Some(key) => lang.t(&key).to_owned(),
                    None => return fallback(),
                },
            };
            let key = match rule {
                "open" => "geometry.range.open",
                "closed" => "geometry.range.closed",
                "below" => "refusal.below",
                "above" => "refusal.above",
                "unreachable" => "refusal.unreachable",
                _ => return fallback(),
            };
            let args = ["min", "max", "limit"].map(|name| (name, measure(field, value(name))));
            let [(a, min), (b, max), (c, limit)] = &args;
            let text = lang.f(key, &[("field", &label), (a, min), (b, max), (c, limit)]);
            (Some(field.to_owned()), text)
        }
    }
}

/// An instant field changed to `value`: the new document (and the history
/// detail), or `None` when it only changed the view (the reference).
pub fn instant(app: &mut BikeCraftApp, cmd: &str, key: &str, value: &str) -> Result<Applied, String> {
    if key == "reference" {
        app.reference_frame = value == "frame";
        return Ok(None);
    }
    let Some(p) = panel(cmd) else { return Ok(None) };
    // Named in words: the field's label (and the chosen option), not its key.
    let detail = match app.form().and_then(|f| f.field(key).cloned()) {
        Some(f) => match &f.kind {
            Kind::Choice(options) | Kind::Chips(options) => {
                format!("{} → {}", f.label, options.iter().find(|(v, _)| v == value).map_or(value, |(_, l)| l.as_str()))
            }
            Kind::Check => format!("{}: {}", f.label, app.lang().t(if value == "true" { "p4.on" } else { "p4.off" })),
            _ => f.label,
        },
        None => key.rsplit_once(':').map_or(key, |(_, k)| k).replace('_', " "),
    };
    Ok((p.instant)(app, key, value)?.map(|next| (next, detail)))
}

/// A button in panel `cmd`: the new document and its history detail, or `None`
/// when the button opened something else (an import).
pub fn action(app: &mut BikeCraftApp, cmd: &str, key: &str) -> Result<Applied, String> {
    let Some(p) = panel(cmd) else { return Ok(None) };
    Ok((p.action)(app, key)?.map(|next| (next, String::new())))
}

#[cfg(test)]
mod tests {
    #[test]
    fn panels_call_the_core_through_engine_query() {
        // Ponytail audit #261: four forms kept their own copy of `Engine::query`,
        // and Studies reported core errors differently.
        let forms = [
            ("componenti", include_str!("componenti.rs")),
            ("ciclista", include_str!("ciclista.rs")),
            ("trasmissione", include_str!("trasmissione.rs")),
            ("studi", include_str!("studi.rs")),
            ("features", include_str!("features.rs")),
            ("giunzioni", include_str!("giunzioni.rs")),
            ("ispezione", include_str!("ispezione.rs")),
        ];
        for (name, source) in forms {
            assert!(!source.contains("bikecraft_core::execute("), "{name} calls the core directly");
        }
    }
}
