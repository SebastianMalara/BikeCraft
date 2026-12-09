//! The Telaio and Tubi parameter panels (U2c): each command's fields, built from
//! the solved project the way Studio's panels show them, and how a panel's typed
//! values become one engine edit (one undo step).
//!
//! A panel is a [`Form`]: a list of [`Field`]s with their shown values. The
//! panel's draft (`ParamPanel::draft`) holds one text per field; a field whose
//! text differs from its shown value is pending. Selector fields (which tube,
//! which side) rebuild the form; instant fields (modes, locks, the reference)
//! act as soon as they change, as in Studio. Fields with a schematic anchor get
//! a letter, drawn on the panel's schematic of the real frame.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::app::BikeCraftApp;
use crate::engine::{self, Engine, REFERENCE_FIELDS};
use crate::i18n::Lang;
use crate::settings::Units;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Mm,
    Deg,
    /// A fraction 0–1 typed as a percentage.
    Pct,
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Heading,
    Number {
        unit: Unit,
        min: Option<f64>,
        max: Option<f64>,
    },
    /// (value, label) pairs.
    Choice(Vec<(String, String)>),
    Check,
    Text,
    /// A read-only value.
    Info,
    /// A button that runs [`action`].
    Button,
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
}

impl Field {
    fn new(key: impl Into<String>, label: impl Into<String>, kind: Kind, value: impl Into<String>) -> Self {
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
        }
    }
    fn at(mut self, a: Anchor) -> Self {
        self.anchor = Some(a);
        self
    }
    fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    fn behaviour(mut self, b: Behaviour) -> Self {
        self.behaviour = b;
        self
    }
    fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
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
fn clean(label: &str) -> String {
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
    /// Members drawn in the accent on the schematic.
    pub highlight: Vec<(&'static str, &'static str)>,
    /// Draw the lettered schematic on top.
    pub schematic: bool,
}

impl Form {
    fn push(&mut self, f: Field) {
        self.fields.push(f);
    }
    fn heading(&mut self, label: &str) {
        self.push(Field::new(format!("#{}", self.fields.len()), label, Kind::Heading, ""));
    }
    fn info(&mut self, key: &str, label: &str, value: String) {
        self.push(Field::new(key, label, Kind::Info, value));
    }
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

/// The commands with a real panel here (the primary dimensions have their own
/// form in the workspace).
pub const COMMANDS: &[&str] = &[
    "rear",
    "references",
    "topology",
    "add_tube",
    "lock",
    "solve_modes",
    "import_geometry",
    "sources",
    "tube_catalog",
    "profile",
    "sections",
    "sleeves",
    "seatstays",
    "chainstays",
    "rear_triangle",
];

pub fn has_form(cmd: &str) -> bool {
    COMMANDS.contains(&cmd)
}

// ----- formatting -----------------------------------------------------------------

pub fn format(units: Units, unit: Unit, v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    match unit {
        Unit::Mm => units.format(v),
        Unit::Deg => format!("{v:.1}"),
        Unit::Pct => format!("{:.1}", v * 100.0),
        Unit::Plain => {
            let s = format!("{v:.3}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
}

pub fn unit_text(units: Units, unit: Unit) -> &'static str {
    match unit {
        Unit::Mm => units.suffix(),
        Unit::Deg => "°",
        Unit::Pct => "%",
        Unit::Plain => "",
    }
}

/// Parse typed text back to model units; `None` when it is not a number.
pub fn parse(units: Units, unit: Unit, text: &str) -> Option<f64> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    v.is_finite().then(|| match unit {
        Unit::Mm => units.parse(v),
        Unit::Pct => v / 100.0,
        _ => v,
    })
}

// ----- building ------------------------------------------------------------------------

struct Ctx<'a> {
    lang: Lang,
    units: Units,
    app: &'a BikeCraftApp,
    sel: &'a BTreeMap<String, String>,
}

impl Ctx<'_> {
    fn t(&self, key: &str) -> String {
        self.lang.t(key).to_string()
    }
    fn scene(&self) -> &Value {
        &self.app.doc().drawing.scene
    }
    fn geometry(&self) -> &Value {
        engine::geometry(&self.app.doc().document)
    }
    fn frame(&self) -> bool {
        self.app.reference_frame
    }
    fn value(&self, key: &str) -> Option<f64> {
        Engine::field_value(&self.app.doc().drawing, key, self.frame())
    }
    fn num(&self, key: &str, label: &str, unit: Unit, v: Option<f64>) -> Field {
        let (min, max) = limits(key);
        Field::new(key, self.t(label), Kind::Number { unit, min, max }, v.map_or(String::new(), |v| format(self.units, unit, v)))
    }
    fn geo(&self, key: &str, unit: Unit) -> Field {
        self.num(key, &format!("geometry.field.{key}"), unit, self.value(key))
    }
    fn choice(&self, key: &str, label: &str, options: Vec<(String, String)>, value: &str) -> Field {
        Field::new(key, self.t(label), Kind::Choice(options), value)
    }
    fn check(&self, key: &str, label: &str, on: bool) -> Field {
        Field::new(key, self.t(label), Kind::Check, if on { "true" } else { "false" })
    }
    fn sel(&self, key: &str, default: &str) -> String {
        self.sel.get(key).cloned().unwrap_or_else(|| default.to_string())
    }
    fn active(&self) -> Vec<&'static str> {
        engine::active_controls(self.scene())
    }
    fn locked(&self) -> bool {
        self.scene()["constraints"]["frame_locked"] == true
    }
    fn mm(&self, v: Option<f64>) -> String {
        v.filter(|v| v.is_finite()).map_or("—".into(), |v| format!("{} {}", self.units.format(v), self.units.suffix()))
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
        _ => return (None, None),
    };
    (Some(r.0), Some(r.1))
}

/// The form of `cmd` for the active project; `sel` holds the selector values.
pub fn build(app: &BikeCraftApp, cmd: &str, sel: &BTreeMap<String, String>) -> Form {
    let c = Ctx { lang: app.lang(), units: app.settings.units, app, sel };
    let form = match cmd {
        "rear" => rear(&c),
        "references" => references(&c),
        "topology" => topology(&c),
        "add_tube" => add_tube(&c),
        "lock" => lock(&c),
        "solve_modes" => solve_modes(&c),
        "import_geometry" => import_geometry(&c),
        "sources" => sources(&c),
        "tube_catalog" => tube_catalog(&c),
        "profile" => profile(&c),
        "sections" => sections(&c),
        "sleeves" => sleeves(&c),
        "seatstays" | "chainstays" => stays(&c, cmd == "chainstays"),
        "rear_triangle" => rear_triangle(&c),
        _ => Form::default(),
    };
    let mut form = form.letter();
    // Locking the frame freezes its geometry; the reference and the sources stay open (as in Studio).
    if c.locked() && !matches!(cmd, "lock" | "references" | "sources") {
        for f in &mut form.fields {
            if f.behaviour == Behaviour::Draft && !matches!(f.kind, Kind::Heading | Kind::Info) {
                f.enabled = false;
            }
        }
        form.notes.insert(0, c.t("drawing.sideLocked"));
    }
    form
}

fn rear(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("rear_axle", "bb")], ..Default::default() };
    let active = c.active();
    // The paired drivers: only the active one is typed, the others follow.
    for (key, anchor) in [
        ("chainstay", Some(Anchor::Between("rear_axle", "bb"))),
        ("rear_horizontal", None),
        ("rear_wheel_gap", None),
        ("rear_axle_to_seat_tube", None),
        ("bb_drop", Some(Anchor::Point("bb"))),
        ("bb_height", None),
        ("pedal_axle_height", None),
    ] {
        let Some(v) = c.value(key) else { continue };
        let field = c.geo(key, Unit::Mm);
        if active.contains(&key) {
            let field = if let Some(a) = anchor { field.at(a) } else { field };
            f.push(field);
        } else {
            f.info(key, &field.label, c.mm(Some(v)));
        }
    }
    f.heading(&c.t("geometry.group.rear"));
    f.push(c.geo("rear_old", Unit::Mm).at(Anchor::Point("rear_axle")));
    if c.geometry()["rear_tire_width"].is_number() {
        f.push(c.geo("rear_tire_width", Unit::Mm));
    }
    f.push(c.geo("bb_width", Unit::Mm).at(Anchor::Point("bb")));
    f.push(c.geo("bb_od", Unit::Mm));
    if c.geometry()["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm));
    }
    let layout = c.scene()["effective_geometry"]["chainstay_layout"].as_str().unwrap_or("tubular").to_string();
    f.push(c.choice(
        "chainstay_layout",
        "geometry.field.chainstay_layout",
        vec![("tubular".into(), c.t("geometry.tubular")), ("legacy_yoke".into(), c.t("geometry.yoke"))],
        &layout,
    ));
    f.notes.push(c.t("geometry.rearModeHelp"));
    f
}

fn reference_choice(c: &Ctx) -> Field {
    c.choice(
        "reference",
        "geometry.reference.entry",
        vec![("ground".into(), c.t("geometry.reference.ground")), ("frame".into(), c.t("geometry.reference.frame"))],
        if c.frame() { "frame" } else { "ground" },
    )
    .behaviour(Behaviour::Instant)
}

fn references(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(reference_choice(c).hint(c.t("geometry.reference.note")));
    f.heading(&format!(
        "{} · {} / {}",
        c.t("geometry.reference.measure"),
        c.t("geometry.reference.frame"),
        c.t("geometry.reference.ground")
    ));
    let d = &c.app.doc().drawing;
    for key in REFERENCE_FIELDS {
        let (Some(frame), Some(ground)) = (Engine::field_value(d, key, true), Engine::field_value(d, key, false)) else { continue };
        let unit = if key.ends_with("_angle") { Unit::Deg } else { Unit::Mm };
        let text = format!("{} / {} {}", format(c.units, unit, frame), format(c.units, unit, ground), unit_text(c.units, unit));
        f.info(key, &c.t(&format!("geometry.field.{key}")), text);
    }
    f.notes.push(c.t("geometry.reference.help"));
    f
}

/// The topology preset a document matches (Studio's `topology-presets.js`).
fn current_preset(topology: &Value) -> &'static str {
    if topology.is_null() || topology.as_object().is_some_and(|o| o.is_empty()) {
        return "diamond";
    }
    if topology["step_through"].is_object() {
        return "step-through";
    }
    match (topology["omit_top_tube"] == true, topology["omit_down_tube"] == true) {
        (true, true) => "branched",
        (true, false) => "mixte",
        _ if topology["extra_tubes"].as_array().is_none_or(|t| t.is_empty()) => "diamond",
        _ => "",
    }
}

fn preset_key(id: &str) -> &'static str {
    match id {
        "step-through" => "stepThrough",
        "mixte" => "mixte",
        "branched" => "branched",
        _ => "diamond",
    }
}

fn topology(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, ..Default::default() };
    let g = c.scene()["ground_controls"].clone();
    f.info("reach", &c.t("geometry.field.reach"), c.mm(g["reach"].as_f64()));
    f.info("stack", &c.t("geometry.field.stack"), c.mm(g["stack"].as_f64()));
    let topo = &c.geometry()["topology"];
    let current = current_preset(topo);
    let options: Vec<(String, String)> = ["diamond", "step-through", "mixte", "branched"]
        .iter()
        .map(|id| (id.to_string(), c.t(&format!("topology.preset.{}.label", preset_key(id)))))
        .collect();
    let chosen = c.sel("preset", if current.is_empty() { "diamond" } else { current });
    f.push(
        c.choice("preset", "topology.preset.group", options, current)
            .hint(c.t(&format!("topology.preset.{}.description", preset_key(&chosen)))),
    );
    if let Some(st) = topo["step_through"].as_object() {
        f.heading(&c.t("topology.preset.stepThrough.label"));
        let n = |k: &str| st.get(k).and_then(Value::as_f64);
        f.push(c.num("step.spacing_diameters", "topology.stepThrough.spacing", Unit::Plain, n("spacing_diameters")));
        f.push(
            c.num("step.head_offset_mm", "topology.stepThrough.headOffset", Unit::Mm, n("head_offset_mm")).at(Anchor::Point("head_bottom")),
        );
        f.push(
            c.num("step.seat_offset_mm", "topology.stepThrough.seatOffset", Unit::Mm, n("seat_offset_mm")).at(Anchor::Point("seat_top")),
        );
    }
    if current.is_empty() {
        f.notes.push(c.t("topology.configure"));
    } else {
        f.notes.push(format!("{}: {}", c.t("topology.preset.current"), c.t(&format!("topology.preset.{}.label", preset_key(current)))));
    }
    f
}

fn hosts(c: &Ctx, own: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ["seat_tube", "down_tube", "head_tube", "top_tube", "bb_shell", "rear_axle"]
        .iter()
        .map(|h| (h.to_string(), crate::workspace::part_label(c.lang, h)))
        .collect();
    for t in c.geometry()["topology"]["extra_tubes"].as_array().into_iter().flatten() {
        if let Some(id) = t["id"].as_str().filter(|id| *id != own) {
            out.push((id.to_string(), id.to_string()));
        }
    }
    out
}

fn add_tube(c: &Ctx) -> Form {
    let mut f = Form::default();
    let topo = &c.geometry()["topology"];
    f.push(c.check("omit_top_tube", "topology.omit", topo["omit_top_tube"] == true));
    f.push(c.check("omit_down_tube", "topology.omitDown", topo["omit_down_tube"] == true));
    for (i, t) in topo["extra_tubes"].as_array().into_iter().flatten().enumerate() {
        let id = t["id"].as_str().unwrap_or("");
        f.heading(id);
        let host = |end: &str| t[end]["tube"].as_str().unwrap_or("").to_string();
        f.push(c.choice(&format!("x{i}.start"), "topology.startAnchor", hosts(c, id), &host("start")));
        f.push(c.num(&format!("x{i}.start_fraction"), "topology.startPosition", Unit::Pct, t["start"]["fraction"].as_f64()));
        f.push(c.choice(&format!("x{i}.end"), "topology.endAnchor", hosts(c, id), &host("end")));
        f.push(c.num(&format!("x{i}.end_fraction"), "topology.endPosition", Unit::Pct, t["end"]["fraction"].as_f64()));
        f.push(c.num(&format!("x{i}.diameter_mm"), "tube.diameter", Unit::Mm, t["diameter_mm"].as_f64()));
        f.push(c.num(&format!("x{i}.wall_mm"), "tube.wall", Unit::Mm, t["wall_mm"].as_f64()));
        f.push(Field::new(format!("remove:{i}"), c.t("topology.remove"), Kind::Button, ""));
    }
    f.push(Field::new("add", c.t("topology.add"), Kind::Button, ""));
    f
}

/// The fields a lock can hold (numeric frame inputs of the geometry panel).
pub const LOCKABLE: &[&str] =
    &["reach", "stack", "head_angle", "seat_angle", "head_length", "seat_length", "chainstay", "bb_drop", "rear_old", "bb_width"];

fn lock(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(c.check("frame_locked", "inspector.lock", c.locked()).behaviour(Behaviour::Instant));
    f.heading(&c.t("geometry.locked"));
    let locked: Vec<&str> = c.scene()["constraints"]["locked_fields"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for key in LOCKABLE {
        f.push(
            c.check(&format!("lock:{key}"), &format!("geometry.field.{key}"), locked.contains(key))
                .behaviour(Behaviour::Instant)
                .enabled(!c.locked()),
        );
    }
    f.notes.push(c.t("geometry.lock"));
    f
}

fn solve_modes(c: &Ctx) -> Form {
    let mut f = Form::default();
    let k = &c.scene()["constraints"];
    let controls = &c.scene()["controls"];
    let opts = |list: &[(&str, &str)]| -> Vec<(String, String)> { list.iter().map(|(v, l)| (v.to_string(), c.t(l))).collect() };
    let mut modes = vec![
        ("reach_stack", "geometry.mode.reach_stack"),
        ("effective_top_tube_stack", "geometry.mode.effective_top_tube_stack"),
        ("effective_top_tube_angle", "geometry.mode.effective_top_tube_angle"),
        ("front_center_head_length", "geometry.mode.front_center_head_length"),
    ];
    // Cockpit modes need a rider set-up (their controls exist only then).
    for (m, key) in [("handlebar_xy", "handlebar_x"), ("handlebar_distances", "bb_to_handlebar"), ("hand_polar", "bb_to_hands")] {
        if c.scene()["ground_controls"][key].is_number() || controls[key].is_number() {
            modes.push((m, Box::leak(format!("geometry.mode.{m}").into_boxed_str())));
        }
    }
    let mode = k["mode"].as_str().unwrap_or("reach_stack");
    f.push(
        c.choice("mode", "geometry.frontMode", opts(&modes), mode)
            .behaviour(Behaviour::Instant)
            .hint(c.t(&format!("geometry.modeHelp.{mode}"))),
    );
    let mut rear = vec![("chainstay", "metrics.chainstay"), ("rear_horizontal", "metrics.rearHorizontal")];
    if controls["rear_wheel_gap"].as_f64().is_some_and(f64::is_finite) {
        rear.push(("rear_wheel_gap", "geometry.field.rear_wheel_gap"));
    }
    if controls["rear_axle_to_seat_tube"].as_f64().is_some_and(f64::is_finite) {
        rear.extend([("rear_axle_seat_direct", "geometry.axleSeatDirect"), ("rear_axle_seat_horizontal", "geometry.axleSeatHorizontal")]);
    }
    f.push(
        c.choice("rear_mode", "geometry.rearMode", opts(&rear), k["rear_mode"].as_str().unwrap_or("chainstay"))
            .behaviour(Behaviour::Instant)
            .hint(c.t("geometry.rearModeHelp")),
    );
    let mut bb = vec![("bb_drop", "geometry.field.bb_drop"), ("bb_height", "geometry.groundHeight")];
    if c.scene()["ground_controls"]["pedal_axle_height"].is_number() {
        bb.push(("pedal_axle_height", "geometry.pedalLowest"));
    }
    f.push(
        c.choice("bb_mode", "geometry.bbMode", opts(&bb), k["bb_mode"].as_str().unwrap_or("bb_drop"))
            .behaviour(Behaviour::Instant)
            .hint(c.t("geometry.bbModeHelp")),
    );
    if c.locked() {
        for field in &mut f.fields {
            field.enabled = false;
        }
    }
    f
}

fn import_geometry(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(Field::new("file", c.t("bikegeocalc.file"), Kind::Button, ""));
    f.push(Field::new("link", c.t("bikegeocalc.link"), Kind::Button, ""));
    f.notes.push(c.t("bikegeocalc.intro"));
    f
}

const BASES: &[&str] = &["assumed", "declared", "measured", "imported", "catalog"];

fn sources(c: &Ctx) -> Form {
    let mut f = Form::default();
    let evidence = &c.app.doc().document.get("frame").unwrap_or(&c.app.doc().document)["evidence"];
    let g = c.geometry();
    // Studio lists the frame's numeric fields that have evidence and a label.
    let keys: Vec<String> = g
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| v.is_number() && evidence[k.as_str()].is_object() && Lang::It.has(&format!("geometry.field.{k}")))
        .map(|(k, _)| k.clone())
        .collect();
    if keys.is_empty() {
        f.notes.push(c.t("frameEvidence.title"));
        return f;
    }
    let label = |k: &str| c.t(&format!("geometry.field.{k}"));
    let field = c.sel("field", &keys[0]);
    let field = if keys.contains(&field) { field } else { keys[0].clone() };
    f.push(
        c.choice("field", "frameEvidence.field", keys.iter().map(|k| (k.clone(), label(k))).collect(), &field)
            .behaviour(Behaviour::Selector),
    );
    let e = &evidence[field.as_str()];
    f.push(c.choice(
        "basis",
        "frameEvidence.basis",
        BASES.iter().map(|b| (b.to_string(), c.t(&format!("comparison.evidenceBasis.{b}")))).collect(),
        e["basis"].as_str().unwrap_or("declared"),
    ));
    f.push(Field::new("reference", c.t("frameEvidence.reference"), Kind::Text, e["reference"].as_str().unwrap_or("")));
    f.push(Field::new("note", c.t("frameEvidence.note"), Kind::Text, e["note"].as_str().unwrap_or("")));
    f
}

fn tube_catalog(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("seat_top", "head_top"), ("bb", "head_bottom")], ..Default::default() };
    let tubes = c.app.engine.tubes();
    let mut suppliers: Vec<String> = tubes.iter().map(|t| t.supplier.clone()).filter(|s| !s.is_empty()).collect();
    suppliers.sort();
    suppliers.dedup();
    for (member, anchor) in [("top_tube", Anchor::Between("seat_top", "head_top")), ("down_tube", Anchor::Between("bb", "head_bottom"))] {
        f.heading(&c.t(&format!("geometry.field.{member}")));
        let code = c.geometry()[member]["code"].as_str().unwrap_or("").to_string();
        let own = tubes.iter().find(|t| t.code == code).map(|t| t.supplier.clone()).unwrap_or_default();
        let supplier = c.sel(&format!("{member}.supplier"), &own);
        let mut sup: Vec<(String, String)> = vec![(String::new(), "—".into())];
        sup.extend(suppliers.iter().map(|s| (s.clone(), s.clone())));
        f.push(c.choice(&format!("{member}.supplier"), "catalog.tubeSupplier", sup, &supplier).behaviour(Behaviour::Selector));
        let mut codes: Vec<(String, String)> = tubes
            .iter()
            .filter(|t| supplier.is_empty() || t.supplier == supplier || t.code == code)
            .map(|t| (t.code.clone(), format!("{} · {} · Ø{:.1}", t.code, t.family, t.od)))
            .collect();
        if !code.is_empty() && !codes.iter().any(|(k, _)| *k == code) {
            codes.insert(0, (code.clone(), code.clone()));
        }
        f.push(c.choice(member, "catalog.tubeCode", codes, &code).at(anchor));
    }
    f
}

/// The wall at a tube's start, from its butting profile (`[[s, wall], …]`).
fn end_wall(details: &Value) -> Option<f64> {
    details["profile"][0][1].as_f64().or_else(|| details["wall"].as_f64())
}

pub const PROFILE_MEMBERS: &[&str] = &["top_tube", "down_tube", "seat_tube"];

fn tube_axis(member: &str) -> (&'static str, &'static str) {
    match member {
        "down_tube" => ("bb", "head_bottom"),
        "seat_tube" => ("bb", "seat_top"),
        _ => ("seat_top", "head_top"),
    }
}

fn profile(c: &Ctx) -> Form {
    let member = c.sel("member", "top_tube");
    let axis = tube_axis(&member);
    let mut f = Form { schematic: true, highlight: vec![axis], ..Default::default() };
    f.push(
        c.choice(
            "member",
            "tube.member",
            PROFILE_MEMBERS.iter().map(|m| (m.to_string(), c.t(&format!("tube.role.{m}")))).collect(),
            &member,
        )
        .behaviour(Behaviour::Selector),
    );
    let o = &c.scene()["effective_geometry"]["tube_overrides"][member.as_str()];
    let st = &o["stations"][0];
    let details = &c.scene()["tube_details"][member.as_str()];
    let od = details["diameters"][0].as_f64();
    let length = c.app.doc().drawing.parts.iter().find(|p| p.id == member).and_then(|p| p.length);
    let n = |v: &Value, d: Option<f64>| v.as_f64().or(d);
    let kind = st["kind"].as_str().unwrap_or("round");
    f.push(c.choice(
        "kind",
        "tube.shape",
        ["round", "oval", "rectangular", "aero"].iter().map(|k| (k.to_string(), c.t(&format!("tube.kind.{k}")))).collect(),
        kind,
    ));
    f.push(c.num("width_mm", "tube.width", Unit::Mm, n(&st["width_mm"], od)).at(Anchor::Between(axis.0, axis.1)));
    f.push(c.num("height_mm", "tube.height", Unit::Mm, n(&st["height_mm"], od)));
    f.push(c.num("wall_mm", "tube.wall", Unit::Mm, n(&st["wall_mm"], end_wall(details).or(Some(0.9)))));
    f.push(c.num("corner_radius_mm", "tube.cornerRadius", Unit::Mm, n(&st["corner_radius_mm"], Some(0.0))));
    f.push(c.num("stock_length_mm", "tube.stockLength", Unit::Mm, n(&o["stock_length_mm"], length.map(|l| l.ceil() + 20.0))));
    f.push(c.num("trim_start_mm", "tube.trim", Unit::Mm, n(&o["trim_start_mm"], Some(0.0))).at(Anchor::Point(axis.0)));
    f.push(c.num("roll_deg", "tube.roll", Unit::Deg, n(&o["roll_deg"], Some(0.0))));
    f.push(c.check("reverse", "tube.reverse", o["reverse"] == true));
    f.push(Field::new("source", c.t("tube.source"), Kind::Text, o["source"].as_str().unwrap_or("BikeCraft")));
    f.heading(&c.t("tube.chordPosition"));
    for i in 0..3 {
        let b = &o["bends"][i];
        f.push(c.num(&format!("bend{i}.fraction"), "tube.chordPosition", Unit::Pct, b["fraction"].as_f64()));
        f.push(c.num(&format!("bend{i}.offset_mm"), "tube.offset", Unit::Mm, b["offset_mm"].as_f64()));
        f.push(c.num(&format!("bend{i}.radius_mm"), "tube.radius", Unit::Mm, b["radius_mm"].as_f64()));
    }
    if o.is_object() {
        let reset = if member == "seat_tube" { "tube.resetStandard" } else { "tube.resetCatalogue" };
        f.push(Field::new("reset", c.t(reset), Kind::Button, ""));
    }
    f
}

fn sections(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("bb", "seat_top"), ("head_top", "head_bottom")], ..Default::default() };
    f.heading(&c.t("tube.role.seat_tube"));
    f.push(c.geo("seat_od", Unit::Mm).at(Anchor::Between("bb", "seat_top")));
    f.push(c.geo("seat_wall", Unit::Mm));
    f.heading(&crate::workspace::part_label(c.lang, "head_tube"));
    f.push(c.geo("head_od", Unit::Mm).at(Anchor::Between("head_top", "head_bottom")));
    f.push(c.geo("head_id", Unit::Mm));
    if c.geometry()["head_upper_od"].is_number() {
        f.push(c.geo("head_upper_od", Unit::Mm));
    }
    f.heading(&crate::workspace::part_label(c.lang, "bb_shell"));
    f.push(c.geo("bb_od", Unit::Mm).at(Anchor::Point("bb")));
    if c.geometry()["bb_bore"].is_number() {
        f.push(c.geo("bb_bore", Unit::Mm));
    }
    f.heading(&c.t("tube.section"));
    let details = &c.scene()["tube_details"];
    for member in ["top_tube", "down_tube", "chainstay_drive", "seatstay_drive"] {
        let d = &details[member];
        let Some(od) = d["diameters"][0].as_f64() else { continue };
        let wall = end_wall(d).map_or(String::new(), |w| format!(" × {}", c.units.format(w)));
        f.info(member, &crate::workspace::part_label(c.lang, member), format!("Ø{}{wall} {}", c.units.format(od), c.units.suffix()));
    }
    f
}

fn sleeves(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("bb", "seat_top")], ..Default::default() };
    for (key, title, datum, anchor) in [
        ("seat_sleeve", "sleeve.titleUpper", "sleeve.datumUpper", Anchor::Point("seat_top")),
        ("seat_sleeve_lower", "sleeve.titleLower", "sleeve.datumLower", Anchor::Point("bb")),
    ] {
        let s = &c.geometry()[key];
        f.heading(&c.t(title));
        let on = s.is_object();
        f.push(c.check(&format!("{key}.on"), if key == "seat_sleeve" { "sleeve.addUpper" } else { "sleeve.addLower" }, on));
        let n = |k: &str, d: f64| Some(s[k].as_f64().unwrap_or(d));
        f.push(c.num(&format!("{key}.length_mm"), "sleeve.length", Unit::Mm, n("length_mm", 60.0)).at(anchor));
        f.push(c.num(&format!("{key}.wall_mm"), "sleeve.wall", Unit::Mm, n("wall_mm", 1.5)));
        f.push(c.num(&format!("{key}.setback_mm"), datum, Unit::Mm, n("setback_mm", 0.0)));
        f.push(c.num(&format!("{key}.radial_gap_mm"), "sleeve.gap", Unit::Mm, n("radial_gap_mm", 0.0)));
    }
    f
}

fn stays(c: &Ctx, chain: bool) -> Form {
    let family = if chain { "chain" } else { "seat" };
    let side = c.sel("side", "drive");
    let member = format!("{family}stay_{side}");
    let axis = if chain { ("rear_axle", "bb") } else { ("rear_axle", "seat_top") };
    let mut f = Form { schematic: true, highlight: vec![axis], ..Default::default() };
    f.push(
        c.choice(
            "side",
            "rear.perSide",
            ["drive", "left"].iter().map(|s| (s.to_string(), c.t(&format!("rear.part.{family}_{s}")))).collect(),
            &side,
        )
        .behaviour(Behaviour::Selector),
    );
    let d = &c.scene()["tube_details"][member.as_str()];
    let length = c.app.doc().drawing.parts.iter().find(|p| p.id == member).and_then(|p| p.length);
    f.info("length", &crate::workspace::part_label(c.lang, &member), c.mm(length));
    f.push(c.num("diameter_mm", "rear.field.stayDiameter", Unit::Mm, d["diameters"][0].as_f64()).at(Anchor::Between(axis.0, axis.1)));
    f.push(c.num("wall_mm", "rear.field.stayWall", Unit::Mm, end_wall(d)));
    let rear = &c.scene()["rear_triangle"];
    let per_side =
        rear[format!("{family}_stays_per_side")] == true || c.geometry()["rear_triangle"][format!("{family}_stays_per_side")] == true;
    f.push(c.check("per_side", "rear.perSide", per_side).behaviour(Behaviour::Instant));
    // A schematic yoke has no stays of its own to edit (the core refuses).
    let layout = c.scene()["effective_geometry"]["chainstay_layout"].as_str().unwrap_or("tubular").to_string();
    if layout == "legacy_yoke" {
        for field in &mut f.fields {
            if matches!(field.key.as_str(), "diameter_mm" | "wall_mm" | "per_side") {
                field.enabled = false;
            }
        }
        f.notes.push(c.t("stays_tubular"));
    }
    if chain {
        f.push(c.geo("rear_old", Unit::Mm).at(Anchor::Point("rear_axle")));
        f.push(c.choice(
            "chainstay_layout",
            "geometry.field.chainstay_layout",
            vec![("tubular".into(), c.t("geometry.tubular")), ("legacy_yoke".into(), c.t("geometry.yoke"))],
            &layout,
        ));
    } else {
        let drop = c.geometry()["seat_stay_drop"].as_f64().or(Some(0.0));
        f.push(c.num("seat_stay_drop", "geometry.field.seat_stay_drop", Unit::Mm, drop).at(Anchor::Point("seat_top")));
    }
    f
}

fn rear_triangle(c: &Ctx) -> Form {
    let mut f = Form { schematic: true, highlight: vec![("rear_axle", "bb"), ("rear_axle", "seat_top")], ..Default::default() };
    let r = &c.geometry()["rear_triangle"];
    if !r.is_object() {
        f.push(Field::new("seed", c.t("rear.configure"), Kind::Button, ""));
        f.notes.push(c.t("rear.panel"));
        return f;
    }
    let d = &r["dropouts"];
    let n = |k: &str| d[k].as_f64();
    let mode = d["mode"].as_str().unwrap_or("fixed");
    f.push(c.choice(
        "mode",
        "rear.dropout.type",
        vec![("fixed".into(), c.t("rear.dropout.fixed")), ("slider".into(), c.t("rear.dropout.slider"))],
        mode,
    ));
    if mode == "slider" {
        f.push(c.num("slider_position_mm", "rear.slider.position", Unit::Mm, n("slider_position_mm")).at(Anchor::Point("rear_axle")));
        f.push(c.num("slider_min_mm", "rear.field.forwardLimit", Unit::Mm, n("slider_min_mm")));
        f.push(c.num("slider_max_mm", "rear.field.rearwardLimit", Unit::Mm, n("slider_max_mm")));
    }
    f.push(c.num("left_reference_y_mm", "rear.field.leftY", Unit::Mm, n("left_reference_y_mm")));
    f.push(c.num("drive_reference_y_mm", "rear.field.driveY", Unit::Mm, n("drive_reference_y_mm")));
    f.push(c.num("plate_length_mm", "rear.field.plateLength", Unit::Mm, n("plate_length_mm")).at(Anchor::Point("rear_axle")));
    f.push(c.num("plate_height_mm", "rear.field.plateHeight", Unit::Mm, n("plate_height_mm")));
    f.push(c.num("plate_thickness_mm", "rear.field.plateThickness", Unit::Mm, n("plate_thickness_mm")));
    f.push(c.num("axle_diameter_mm", "rear.field.axleHole", Unit::Mm, n("axle_diameter_mm")));
    if c.locked() {
        for field in &mut f.fields {
            field.enabled = field.key == "slider_position_mm";
        }
    }
    f
}

// ----- applying ----------------------------------------------------------------------------

/// What a panel's Apply turns into: a new document and the history detail.
pub type Applied = Option<(Value, String)>;

/// The typed values that differ from the shown ones, parsed and range-checked.
fn changed<'a>(app: &BikeCraftApp, form: &'a Form, draft: &'a [String]) -> Result<Vec<(&'a Field, Value)>, String> {
    let lang = app.lang();
    let units = app.settings.units;
    let mut out = Vec::new();
    for (f, text) in form.fields.iter().zip(draft) {
        if f.behaviour != Behaviour::Draft || !f.enabled || text.trim() == f.value.trim() {
            continue;
        }
        let value = match &f.kind {
            Kind::Number { unit, min, max } => {
                if text.trim().is_empty() {
                    Value::Null
                } else {
                    let v =
                        parse(units, *unit, text).ok_or_else(|| lang.f("field_invalid", &[("field", &f.label), ("text", text.trim())]))?;
                    if let (Some(lo), Some(hi)) = (min, max) {
                        let closed = f.key == "bb_drop";
                        let inside = if closed { v >= *lo && v <= *hi } else { v > *lo && v < *hi };
                        if !inside {
                            let u = unit_text(units, *unit);
                            let (a, b) = (format!("{}{u}", format(units, *unit, *lo)), format!("{}{u}", format(units, *unit, *hi)));
                            let key = if closed { "geometry.range.closed" } else { "geometry.range.open" };
                            return Err(lang.f(key, &[("field", &f.label), ("min", &a), ("max", &b)]));
                        }
                    }
                    json!(v)
                }
            }
            Kind::Check => json!(text == "true"),
            Kind::Choice(_) | Kind::Text => json!(text.trim()),
            _ => continue,
        };
        out.push((f, value));
    }
    Ok(out)
}

fn letters(fields: &[(&Field, Value)]) -> String {
    fields.iter().map(|(f, _)| f.letter.map_or_else(|| f.label.clone(), |l| l.to_string())).collect::<Vec<_>>().join(" ")
}

/// Apply the draft of panel `cmd`. `Ok(None)`: nothing to change.
pub fn apply(app: &BikeCraftApp, cmd: &str, form: &Form, draft: &[String], sel: &BTreeMap<String, String>) -> Result<Applied, String> {
    let edits = changed(app, form, draft)?;
    if edits.is_empty() {
        return Ok(None);
    }
    let d = app.doc();
    let (doc, scene, eng) = (&d.document, &d.drawing.scene, &app.engine);
    let detail = letters(&edits);
    let g = engine::geometry(doc).clone();
    let get = |key: &str| -> Option<&Value> { edits.iter().find(|(f, _)| f.key == key).map(|(_, v)| v) };
    // The draft value of a field, changed or not (for edits that rewrite a whole object).
    let text = |key: &str| -> Option<String> { form.fields.iter().position(|f| f.key == key).map(|i| draft[i].trim().to_string()) };
    let units = app.settings.units;
    let num = |key: &str, unit: Unit| -> Option<f64> { text(key).and_then(|t| parse(units, unit, &t)) };
    let next = match cmd {
        "rear" | "sections" => {
            let pairs: Vec<(&str, Value)> = edits.iter().map(|(f, v)| (f.key.as_str(), v.clone())).collect();
            eng.set_fields(doc, scene, &pairs, app.reference_frame)?
        }
        "topology" => {
            if let Some(preset) = get("preset").and_then(Value::as_str) {
                eng.operation(
                    "project.special_frame.apply",
                    json!({"document": doc, "family": "ordinary", "variant": preset, "change_type": true}),
                )?
            } else {
                let mut topo = g["topology"].clone();
                for (f, v) in &edits {
                    if let Some(k) = f.key.strip_prefix("step.") {
                        topo["step_through"][k] = v.clone();
                    }
                }
                eng.set_fields(doc, scene, &[("topology", topo)], false)?
            }
        }
        "add_tube" => {
            let mut topo = g["topology"].clone();
            if !topo.is_object() {
                topo = json!({});
            }
            for (f, v) in &edits {
                match f.key.as_str() {
                    "omit_top_tube" | "omit_down_tube" => topo[f.key.as_str()] = v.clone(),
                    key => {
                        let Some((i, k)) = key.strip_prefix('x').and_then(|r| r.split_once('.')) else { continue };
                        let Ok(i) = i.parse::<usize>() else { continue };
                        let t = &mut topo["extra_tubes"][i];
                        match k {
                            "start" | "end" => t[k]["tube"] = v.clone(),
                            "start_fraction" => t["start"]["fraction"] = v.clone(),
                            "end_fraction" => t["end"]["fraction"] = v.clone(),
                            _ => t[k] = v.clone(),
                        }
                    }
                }
            }
            eng.set_fields(doc, scene, &[("topology", tidy_topology(topo))], false)?
        }
        "sources" => {
            let field = sel.get("field").cloned().or_else(|| text("field")).unwrap_or_default();
            let reference = text("reference").unwrap_or_default();
            let note = text("note").unwrap_or_default();
            let basis = text("basis").unwrap_or_else(|| "declared".into());
            if reference.is_empty() && matches!(basis.as_str(), "measured" | "imported" | "catalog") {
                return Err(app.lang().t("frameEvidence.referenceRequired").to_string());
            }
            let entry = json!({
                "basis": basis,
                "reference": if reference.is_empty() { Value::Null } else { json!(reference) },
                "note": note,
            });
            let mut changes = Map::new();
            changes.insert(field, entry);
            eng.operation("project.evidence", json!({"document": doc, "changes": changes}))?
        }
        "tube_catalog" => {
            let pairs: Vec<(&str, Value)> = edits
                .iter()
                .filter(|(f, _)| f.key == "top_tube" || f.key == "down_tube")
                .map(|(f, v)| (f.key.as_str(), json!({"code": v, "trim_start": 0, "reverse": false})))
                .collect();
            if pairs.is_empty() {
                return Ok(None);
            }
            eng.set_fields(doc, scene, &pairs, false)?
        }
        "profile" => {
            let member = sel.get("member").cloned().unwrap_or_else(|| "top_tube".into());
            let kind = text("kind").unwrap_or_else(|| "round".into());
            let width = num("width_mm", Unit::Mm).ok_or("width")?;
            let height = if kind == "round" { width } else { num("height_mm", Unit::Mm).ok_or("height")? };
            let wall = num("wall_mm", Unit::Mm).ok_or("wall")?;
            let corner = num("corner_radius_mm", Unit::Mm).unwrap_or(0.0);
            let stock = num("stock_length_mm", Unit::Mm).ok_or("stock")?;
            let station = |s: f64| json!({"s_mm": s, "kind": kind, "width_mm": width, "height_mm": height, "wall_mm": wall, "corner_radius_mm": corner});
            let mut bends = Vec::new();
            for i in 0..3 {
                if let (Some(fr), Some(off), Some(r)) = (
                    num(&format!("bend{i}.fraction"), Unit::Pct),
                    num(&format!("bend{i}.offset_mm"), Unit::Mm),
                    num(&format!("bend{i}.radius_mm"), Unit::Mm),
                ) {
                    bends.push(json!({"fraction": fr, "offset_mm": off, "radius_mm": r}));
                }
            }
            let o = json!({
                "stock_length_mm": stock,
                "trim_start_mm": num("trim_start_mm", Unit::Mm).unwrap_or(0.0),
                "reverse": text("reverse").as_deref() == Some("true"),
                "roll_deg": num("roll_deg", Unit::Deg).unwrap_or(0.0),
                "source": text("source").filter(|s| !s.is_empty()).unwrap_or_else(|| "BikeCraft".into()),
                "stations": [station(0.0), station(stock)],
                "bends": bends,
            });
            let mut all = scene["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
            all.insert(member, o);
            eng.set_fields(doc, scene, &[("tube_overrides", Value::Object(all))], false)?
        }
        "sleeves" => {
            let mut pairs = Vec::new();
            for key in ["seat_sleeve", "seat_sleeve_lower"] {
                if !edits.iter().any(|(f, _)| f.key.starts_with(&format!("{key}."))) {
                    continue;
                }
                let value = if text(&format!("{key}.on")).as_deref() == Some("true") {
                    let n = |k: &str| num(&format!("{key}.{k}"), Unit::Mm).unwrap_or(0.0);
                    json!({"length_mm": n("length_mm"), "wall_mm": n("wall_mm"), "setback_mm": n("setback_mm"), "radial_gap_mm": n("radial_gap_mm")})
                } else {
                    Value::Null
                };
                pairs.push((key, value));
            }
            eng.set_fields(doc, scene, &pairs, false)?
        }
        "seatstays" | "chainstays" => {
            let family = if cmd == "chainstays" { "chain" } else { "seat" };
            let side = sel.get("side").cloned().unwrap_or_else(|| "drive".into());
            let member = format!("{family}stay_{side}");
            let mut next = doc.clone();
            let mut scene = scene.clone();
            if get("diameter_mm").is_some() || get("wall_mm").is_some() {
                let section = json!({"diameter_mm": num("diameter_mm", Unit::Mm), "wall_mm": num("wall_mm", Unit::Mm)});
                next = eng.stay_edit(&next, &scene, &member, json!({"set_section": section}))?;
                scene = eng.side(&next, app.lang().code())?.scene;
            }
            let others: Vec<(&str, Value)> = edits
                .iter()
                .filter(|(f, _)| !matches!(f.key.as_str(), "diameter_mm" | "wall_mm"))
                .map(|(f, v)| (f.key.as_str(), v.clone()))
                .collect();
            if !others.is_empty() {
                next = eng.set_fields(&next, &scene, &others, false)?;
            }
            next
        }
        "rear_triangle" => {
            let mut r = g["rear_triangle"].clone();
            for (f, v) in &edits {
                r["dropouts"][f.key.as_str()] = v.clone();
            }
            eng.set_fields(doc, scene, &[("rear_triangle", r)], false)?
        }
        _ => return Ok(None),
    };
    Ok(Some((next, detail)))
}

/// A topology with nothing left in it is no topology (Studio sends `null`).
fn tidy_topology(mut topo: Value) -> Value {
    if let Some(o) = topo.as_object_mut() {
        if o.get("extra_tubes").and_then(Value::as_array).is_some_and(|t| t.is_empty()) {
            o.remove("extra_tubes");
        }
        o.retain(|_, v| *v != Value::Bool(false));
        if o.is_empty() {
            return Value::Null;
        }
    }
    topo
}

/// An instant field changed to `value`: the new document (and the history
/// detail), or `None` when it only changed the view (the reference).
pub fn instant(app: &mut BikeCraftApp, cmd: &str, key: &str, value: &str) -> Result<Applied, String> {
    let d = app.doc();
    let (doc, scene, eng) = (&d.document, &d.drawing.scene, &app.engine);
    let next = match (cmd, key) {
        (_, "reference") => {
            app.reference_frame = value == "frame";
            return Ok(None);
        }
        ("solve_modes", "mode" | "rear_mode" | "bb_mode") => eng.set_constraints(doc, json!({ key: value }))?,
        ("lock", "frame_locked") => eng.set_constraints(doc, json!({"frame_locked": value == "true"}))?,
        ("lock", k) if k.starts_with("lock:") => {
            let field = &k[5..];
            let mut locked: Vec<Value> = scene["constraints"]["locked_fields"].as_array().cloned().unwrap_or_default();
            locked.retain(|f| f != field);
            if value == "true" {
                locked.push(json!(field));
            }
            eng.set_constraints(doc, json!({"locked_fields": locked}))?
        }
        ("seatstays" | "chainstays", "per_side") => {
            let family = if cmd == "chainstays" { "chain" } else { "seat" };
            eng.stay_edit(doc, scene, &format!("{family}stay_drive"), json!({"set_per_side": value == "true"}))?
        }
        _ => return Ok(None),
    };
    Ok(Some((next, key.trim_start_matches("lock:").to_string())))
}

/// A button in panel `cmd`: the new document and its history detail, or `None`
/// when the button opened something else (an import).
pub fn action(app: &mut BikeCraftApp, cmd: &str, key: &str) -> Result<Applied, String> {
    let d = app.doc();
    let (doc, scene, eng) = (&d.document, &d.drawing.scene, &app.engine);
    let g = engine::geometry(doc).clone();
    let next = match (cmd, key) {
        ("import_geometry", "file") => {
            app.send(crate::io::Action::ImportBikegeocalc);
            return Ok(None);
        }
        ("import_geometry", "link") => {
            app.link_dialog = Some(String::new());
            return Ok(None);
        }
        ("add_tube", "add") => {
            let mut topo = if g["topology"].is_object() { g["topology"].clone() } else { json!({}) };
            let tubes = topo["extra_tubes"].as_array().cloned().unwrap_or_default();
            let mut n = tubes.len() + 1;
            while tubes.iter().any(|t| t["id"] == format!("aggiuntivo-{n}")) {
                n += 1;
            }
            let end = if topo["omit_down_tube"] == true { "head_tube" } else { "down_tube" };
            let mut tubes = tubes;
            tubes.push(json!({"id": format!("aggiuntivo-{n}"), "start": {"tube": "seat_tube", "fraction": 0.48},
                "end": {"tube": end, "fraction": 0.72}, "diameter_mm": 28.6, "wall_mm": 1.0}));
            topo["extra_tubes"] = json!(tubes);
            eng.set_fields(doc, scene, &[("topology", topo)], false)?
        }
        ("add_tube", k) if k.starts_with("remove:") => {
            let i: usize = k[7..].parse().map_err(|_| "index")?;
            let mut topo = g["topology"].clone();
            if let Some(t) = topo["extra_tubes"].as_array_mut() {
                if i < t.len() {
                    t.remove(i);
                }
            }
            eng.set_fields(doc, scene, &[("topology", tidy_topology(topo))], false)?
        }
        ("profile", "reset") => {
            let member = app.panel().and_then(|p| p.sel.get("member").cloned()).unwrap_or_else(|| "top_tube".into());
            // As Studio: the remaining overrides, an empty object when none is left.
            let mut all = scene["effective_geometry"]["tube_overrides"].as_object().cloned().unwrap_or_default();
            all.remove(&member);
            eng.set_fields(doc, scene, &[("tube_overrides", Value::Object(all))], false)?
        }
        ("rear_triangle", "seed") => eng.operation("project.rear_triangle", json!({"document": doc}))?,
        _ => return Ok(None),
    };
    Ok(Some((next, String::new())))
}
