//! Study controls and read-only reports, using the same operations as Studio.

use std::{cell::RefCell, rc::Rc};

use serde_json::{json, Map, Value};

use super::{no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::{app::BikeCraftApp, engine, form_ui::WINDOW_APPLY};

const APPLY_PROJECT: &str = "apply_project";
pub(crate) const SOURCE: &str = "study.source";
const PRESET: &str = "preset";
const PROJECT: &str = "project";
const CONFIG: &str = "configuration";
const POWER_PREVIEW: &str = "study.preview.project";
const SAVED: &str = "diagram.studies.saved";
const PROJECT_STUDIES: &[&str] = &["long_john", "longtail", "tandem"];
const GEOMETRY: &str = "geometry";
/// The line that says frame and study differ, and its button.
pub(crate) const NUMBERS: &str = "study.numbers";
const BSD: &[Number] = &[("front_bsd", Mm), ("rear_bsd", Mm)];
/// The entry of `Doc::study_numbers` for the last Apply; no study has this name.
const APPLIED: &str = "applied";
/// The panel's selector holding the core's refusal of a study that was not saved.
pub(super) const REFUSED: &str = "study.refused";

pub(crate) fn persists(cmd: &str) -> bool {
    PROJECT_STUDIES.contains(&cmd) || cmd == "power_unit"
}

pub(crate) fn selection_pending(app: &BikeCraftApp, panel: &crate::app::ParamPanel) -> bool {
    Study::from_command(panel.cmd).is_some_and(|study| {
        panel.sel.contains_key(POWER_PREVIEW) || panel.sel.get(SOURCE).is_some_and(|source| source != study.default_source(app))
    })
}

/// The saved motor row, shared by the panel and the on-demand canvas door.
pub(crate) fn saved_power(document: &Value) -> Option<&Value> {
    let row = &engine::frame(document)["studies"]["power_unit"];
    row["configuration"].is_object().then_some(row)
}

pub(crate) fn study_text(lang: crate::i18n::Lang, key: &str, fallback: &str) -> &'static str {
    if lang.has(key) {
        lang.t(key)
    } else {
        lang.t(fallback)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Study {
    LongJohn,
    Longtail,
    Tandem,
    Power,
}

impl Study {
    fn from_command(cmd: &str) -> Option<Self> {
        match cmd {
            "long_john" => Some(Self::LongJohn),
            "longtail" => Some(Self::Longtail),
            "tandem" => Some(Self::Tandem),
            "power_unit" => Some(Self::Power),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::LongJohn => "long_john",
            Self::Longtail => "longtail",
            Self::Tandem => "tandem",
            Self::Power => "power_unit",
        }
    }

    fn stored(self, app: &BikeCraftApp) -> &Value {
        &engine::frame(&app.doc().document)["studies"][self.key()]
    }

    fn operation(self) -> &'static str {
        match self {
            Self::LongJohn => "project.bakfiets",
            Self::Longtail => "project.longtail",
            Self::Tandem => "project.tandem",
            Self::Power => "project.power_unit",
        }
    }

    fn family(self) -> Option<&'static str> {
        match self {
            Self::LongJohn => Some("long_john"),
            Self::Tandem => Some("tandem"),
            _ => None,
        }
    }

    fn default_source(self, app: &BikeCraftApp) -> &str {
        let frame = engine::geometry(&app.doc().document);
        let default = if frame["longtail"].is_object() { PROJECT } else { PRESET };
        self.stored(app)["source"].as_str().unwrap_or(default)
    }

    pub(super) fn source(self, ctx: &Ctx) -> String {
        if self == Self::Longtail {
            ctx.sel(SOURCE, self.default_source(ctx.app))
        } else {
            PROJECT.to_owned()
        }
    }

    pub(super) fn saved<'a>(self, app: &'a BikeCraftApp, source: &str) -> &'a Value {
        let stored = self.stored(app);
        if self == Self::Longtail { &stored[source] } else { stored }
    }

    /// The study's numbers as the frame itself holds them; null where it holds none.
    pub(super) fn held(self, document: &Value, source: &str) -> Value {
        if self == Self::Longtail && source == PROJECT {
            let frame = engine::geometry(document);
            json!({"configuration": frame["longtail"], "geometry": longtail_geometry(frame)})
        } else if self.family().is_some_and(|family| document["special_frame"]["family"] == family) {
            json!({"configuration": document["special_frame"][CONFIG]})
        } else {
            Value::Null
        }
    }

    /// What Apply leaves in `Doc::study_numbers`: this panel, and the frame's numbers then.
    fn memory(self, app: &BikeCraftApp, document: &Value, source: &str) -> Value {
        json!([app.panel().map(|panel| panel.opened), source, self.held(document, source)])
    }

    /// After Apply the panel keeps showing the saved numbers, until it closes or the frame's own change.
    pub(super) fn shows_saved(self, app: &BikeCraftApp, source: &str) -> bool {
        app.doc().study_numbers.get(self.key()) == Some(&self.memory(app, &app.doc().document, source))
    }

    /// Which numbers the panel shows.
    fn inputs(self, ctx: &Ctx) -> Value {
        if self == Self::Power {
            if let Some(inputs) = ctx.sel.get(POWER_PREVIEW).and_then(|s| serde_json::from_str(s).ok()) {
                return inputs;
            }
        }
        let source = self.source(ctx);
        let saved = self.saved(ctx.app, &source);
        let doc = &ctx.app.doc().document;
        if saved.is_object() {
            let mut input = saved.clone();
            let held = self.held(doc, &source);
            if self.shows_saved(ctx.app, &source) {
                // A number that reads like the frame's is the frame's, to the last decimal.
                for section in [CONFIG, GEOMETRY] {
                    for (key, live) in held[section].as_object().into_iter().flatten() {
                        let unit = if key.ends_with("angle") || key.ends_with("_deg") { Deg } else { Mm };
                        let text = |v: &Value| v.as_f64().map(|v| super::format(ctx.lang, ctx.units, unit, v));
                        if input[section].get(key).is_some_and(|kept| text(kept) == text(live)) {
                            input[section][key] = live.clone();
                        }
                    }
                }
            } else {
                // The frame's numbers where it holds them, the saved study's for the rest.
                if let Some(live) = held[CONFIG].as_object() {
                    let mut config = input[CONFIG].as_object().cloned().unwrap_or_default();
                    config.extend(live.clone());
                    input[CONFIG] = Value::Object(config);
                }
                if let (Some(input), true) = (input.as_object_mut(), held[GEOMETRY].is_object()) {
                    input.remove(GEOMETRY);
                }
            }
            return input;
        }
        let mut input = json!({});
        if self == Self::Longtail {
            let saved = &engine::geometry(doc)["longtail"];
            input[CONFIG] = if self.source(ctx) == PROJECT && saved.is_object() { saved.clone() } else { longtail_preset().1.clone() };
        }
        if self.family().is_some_and(|family| doc["special_frame"]["family"] == family) {
            input[CONFIG] = doc["special_frame"][CONFIG].clone();
        }
        if self == Self::LongJohn {
            input["handlebar_deg"] = json!(0);
        }
        if self == Self::Power && !has_down_tube(doc) {
            // The engine default hangs the battery on the down tube.
            input[CONFIG]["battery_mount"] = json!("none");
        }
        input
    }
}

pub const PANELS: &[Panel] = &[
    study_panel("long_john", |c| build(c, Study::LongJohn)),
    study_panel("longtail", |c| build(c, Study::Longtail)),
    study_panel("tandem", |c| build(c, Study::Tandem)),
    study_panel("power_unit", |c| build(c, Study::Power)),
    Panel { cmd: "beam", frame_lock: false, build: beam, apply: |_| Ok(None), instant: no_instant, action: beam_action },
];

const fn study_panel(cmd: &'static str, build: fn(&Ctx) -> Form) -> Panel {
    Panel { cmd, frame_lock: false, build, apply: validate, instant, action }
}

/// The Studies group links the inputs saved with this project to their panels.
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let document = &app.doc().document;
    let lang = app.lang();
    let mut rows = PROJECT_STUDIES
        .iter()
        .copied()
        .filter(|cmd| engine::frame(document)["studies"][cmd].is_object())
        .filter_map(|cmd| {
            crate::commands::find(cmd).map(|command| TreeRow {
                label: command.label(lang).to_owned(),
                value: String::new(),
                cmd,
                sel: vec![],
                eye: None,
            })
        })
        .collect::<Vec<_>>();
    let study = &document["suspension_kinematics"];
    if study.is_object() {
        let layout = if study["layout"]["kind"] == "four_bar" { "kinematics.four_bar" } else { "kinematics.single_pivot" };
        rows.push(TreeRow {
            label: lang.t(KINEMATICS_LABEL).into(),
            value: lang.t(layout).into(),
            cmd: crate::app::KINEMATICS,
            sel: vec![],
            eye: None,
        });
    }
    if rows.is_empty() {
        Vec::new()
    } else {
        vec![TreeGroup { icon: "spline", label: lang.t("tab.studi").into(), rows }]
    }
}

const KINEMATICS_LABEL: &str = "cmd.kinematics";

// ----- Beam (beam-study.js) -----------------------------------------------------
//
// A separate study: the opened (or created) beam document belongs to the window,
// never to the project, and the project's history does not change. Studio's
// self-hosted page asks a local SolidCraft service to build the CAD; here the core
// compiles the same SolidCraft plan (`beam.compile`) and the plan is saved as a
// file to open in SolidCraft.

/// The window's study, its resolved beam and the compiled plan's counts (JSON in
/// the panel's selector values).
const BEAM_STUDY: &str = "beam.study";
const BEAM_RESULT: &str = "beam.result";
const BEAM_PLAN: &str = "beam.plan";
/// Open a beam JSON document (the file chooser, then the same action with the file).
pub const BEAM_OPEN: &str = "beam_open";
const BEAM_CREATE: &str = "beam_create";
const BEAM_SAVE_STUDY: &str = "beam_save_study";
const BEAM_SAVE_PLAN: &str = "beam_save_plan";
/// Studio's limit for an opened beam document.
const BEAM_MAX_BYTES: usize = 512_000;

/// Studio's `number(x, 2)`: two decimals at most, the language's decimal mark.
fn beam_number(lang: crate::i18n::Lang, v: &Value) -> String {
    lang.number(v.as_f64().unwrap_or(0.0), 2)
}

/// Proven structural blockers consistent with `beam.rs` and `assembly::normalize`.
/// Does not claim readiness before core validation runs.
fn beam_blocker(doc: &Value) -> Option<&'static str> {
    if doc.get("assembly_version").is_none() {
        return Some("study.beamNeedAssembly");
    }
    if doc["seating"]["independent_fit_datum"].is_null() {
        return Some("study.beamNeedSaddle");
    }
    const MOUNTED: [&str; 12] = [
        "front_end",
        "drivetrain",
        "rider",
        "brakes",
        "mass_properties",
        "cargo",
        "cables",
        "rack",
        "pump",
        "fenders",
        "accessories",
        "component_presets",
    ];
    if MOUNTED.iter().any(|field| {
        let value = &doc[*field];
        !value.is_null() && !value.as_object().is_some_and(Map::is_empty) && !value.as_array().is_some_and(Vec::is_empty)
    }) {
        return Some("study.beamNoMounted");
    }
    let topo = &engine::geometry(doc)["topology"];
    if topo["omit_top_tube"] != true || topo["omit_down_tube"] != true || !topo["extra_tubes"].as_array().is_some_and(|a| a.len() >= 2) {
        return Some("study.beamNeedTopology");
    }
    None
}

/// Map core beam errors to localized text, with a localized fallback for unfamiliar errors.
fn beam_create_error(lang: crate::i18n::Lang, error: &str) -> String {
    let key = if error.contains("reference assembly") {
        "study.beamNeedAssembly"
    } else if error.contains("independent saddle reference") {
        "study.beamNeedSaddle"
    } else if error.contains("mounted components") {
        "study.beamNoMounted"
    } else if error.contains("omitted standard") {
        "study.beamNeedTopology"
    } else if error.contains("nominal path") {
        "study.beamNeedPath"
    } else {
        "study.beamCreateFailed"
    };
    lang.t(key).to_owned()
}

fn beam(ctx: &Ctx) -> Form {
    let lang = ctx.lang;
    let held = |key: &str| ctx.sel.get(key).and_then(|s| serde_json::from_str::<Value>(s).ok());
    let loaded = held(BEAM_STUDY).zip(held(BEAM_RESULT));
    let rear = loaded.as_ref().and_then(|(_, b)| b["rear_support"].is_object().then_some(&b["rear_support"]));
    let mut form =
        Form { window: true, read_only: true, diagram: Some(if rear.is_some() { "beam-rear" } else { "beam" }), ..Form::default() };
    let blocker = beam_blocker(&ctx.app.doc().document);
    form.push(Field::new(BEAM_OPEN, ctx.t("beam.open"), Kind::Button, ""));
    form.push(
        Field::new(BEAM_CREATE, ctx.t("study.beamCreate"), Kind::Button, "")
            .enabled(blocker.is_none())
            .hint(ctx.t(blocker.unwrap_or("beam.help"))),
    );
    let Some((study, beam)) = loaded.as_ref() else {
        form.heading(&ctx.t("study.beamExampleHeading"));
        for (letter, key, label, value) in [
            ('A', "beam.head", "beam.head", "study.beamBody"),
            ('B', "beam.bb", "beam.bb", "study.beamOrigin"),
            ('C', "beam.od", "study.beamOd", "study.beamSectionValue"),
            ('D', "beam.wall", "study.beamWall", "study.beamSectionValue"),
            ('E', "beam.seat", "study.beamSeat", "study.beamDatumOnly"),
            ('F', "beam.axle", "beam.axle", "study.beamOffsetsValue"),
        ] {
            form.push(Field::new(key, ctx.t(label), Kind::Info, ctx.t(value)).letter(letter));
        }
        return form;
    };
    let name = study["reference_assembly"]["frame"]["geometry"]["name"].as_str().unwrap_or("");
    form.heading(&ctx.t("study.beamLoadedHeading"));
    form.info("beam.status", &ctx.t("study.state"), lang.f("beam.loaded", &[("name", name)]));
    form.heading(&ctx.t("beam.inventory"));
    let members = beam["members"].as_array().cloned().unwrap_or_default();
    for id in beam["modeled_bodies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        match id {
            "Head_tube_PROXY" => form.push(Field::new("beam.head", ctx.t("beam.head"), Kind::Info, ctx.t("study.beamBody")).letter('A')),
            "BB_shell_PROXY" => form.push(Field::new("beam.bb", ctx.t("beam.bb"), Kind::Info, ctx.t("study.beamOrigin")).letter('B')),
            "rear_dropout_left" => {
                form.push(Field::new("beam.plate.left", ctx.t("beam.rearPlateLeft"), Kind::Info, ctx.t("study.beamSideLeft")).letter('G'));
            }
            "rear_dropout_drive" => {
                form.push(
                    Field::new("beam.plate.drive", ctx.t("beam.rearPlateDrive"), Kind::Info, ctx.t("study.beamSideDrive")).letter('G'),
                );
            }
            "beam_rear_axle" => {
                let axle = rear.map_or(&Value::Null, |r| &r["axle"]);
                form.push(
                    Field::new(
                        "beam.axle_od",
                        ctx.t("study.beamAxleOd"),
                        Kind::Info,
                        format!("{} mm", beam_number(lang, &axle["diameter_mm"])),
                    )
                    .letter('H'),
                );
                form.push(
                    Field::new(
                        "beam.axle_len",
                        ctx.t("study.beamAxleLen"),
                        Kind::Info,
                        format!("{} mm", beam_number(lang, &axle["length_mm"])),
                    )
                    .letter('I'),
                );
            }
            _ => {
                if let Some((idx, m)) = members
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m["id"].as_str().is_some_and(|m| format!("extra_tube_{}", m.replace('-', "_")) == id))
                {
                    let member_id = m["id"].as_str().unwrap_or("");
                    form.push(
                        Field::new(
                            format!("beam.member.{idx}.od"),
                            lang.f("study.beamMemberOd", &[("id", member_id)]),
                            Kind::Info,
                            format!("{} mm", beam_number(lang, &m["diameter_mm"])),
                        )
                        .letter('C'),
                    );
                    form.push(
                        Field::new(
                            format!("beam.member.{idx}.wall"),
                            lang.f("study.beamMemberWall", &[("id", member_id)]),
                            Kind::Info,
                            format!("{} mm", beam_number(lang, &m["wall_mm"])),
                        )
                        .letter('D'),
                    );
                } else {
                    form.info(&format!("beam.other.{id}"), id, ctx.t("study.beamBody"));
                }
            }
        }
    }
    form.heading(&ctx.t("study.beamDatumsHeading"));
    form.push(Field::new("beam.seat", ctx.t("study.beamSeat"), Kind::Info, ctx.t("study.beamDatumOnly")).letter('E'));
    let datum = &beam["rear_axle_datum_mm"];
    let coordinates = lang.f(
        "beam.coordinates",
        &[("x", &beam_number(lang, &datum[0])), ("y", &beam_number(lang, &datum[1])), ("z", &beam_number(lang, &datum[2]))],
    );
    form.push(
        Field::new("beam.axle", ctx.t(if rear.is_some() { "beam.rearAxle" } else { "beam.axle" }), Kind::Info, coordinates)
            .letter('F')
            .hint(ctx.t(if rear.is_some() { "beam.rearAxleHelp" } else { "beam.axleHelp" })),
    );
    if let Some(rear) = rear {
        form.heading(&ctx.t("beam.rearConnections"));
        let connections = rear["connections"].as_array().map(Vec::as_slice).unwrap_or_default();
        for (idx, c) in connections.iter().enumerate() {
            let endpoint = ctx.t(&format!("beam.endpoint.{}", c["endpoint"].as_str().unwrap_or("")));
            let side = ctx.t(&format!("beam.side.{}", c["side"].as_str().unwrap_or("")));
            let mut row = Field::new(
                format!("beam.conn.{}.{idx}", c["side"].as_str().unwrap_or("")),
                lang.f("study.beamConnLabel", &[("id", c["member"].as_str().unwrap_or("")), ("endpoint", &endpoint)]),
                Kind::Info,
                lang.f("study.beamConnSide", &[("side", &side)]),
            )
            .letter('J');
            if idx + 1 == connections.len() {
                row = row.hint(ctx.t("beam.rearConnectionsHelp"));
            }
            form.push(row);
        }
    }
    form.heading(&ctx.t("study.beamSaveHeading"));
    form.push(Field::new(BEAM_SAVE_STUDY, ctx.t("study.beamSaveStudy"), Kind::Button, ""));
    let mut save_plan = Field::new(BEAM_SAVE_PLAN, ctx.t("study.beamSavePlan"), Kind::Button, "");
    if let Some(plan) = held(BEAM_PLAN) {
        let count = plan["commands"].to_string();
        let bodies = plan["bodies"].to_string();
        save_plan = save_plan.hint(lang.f("study.beamPlanReady", &[("count", &count), ("bodies", &bodies)]));
    }
    form.push(save_plan);
    form.notes.push(ctx.t(if rear.is_some() { "beam.rearScope" } else { "beam.scope" }));
    form
}

/// Hold a loaded `{study, beam}` in the window (a new study drops an older plan).
fn beam_hold(app: &mut BikeCraftApp, loaded: &Value) {
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert(BEAM_STUDY.into(), loaded["study"].to_string());
        panel.sel.insert(BEAM_RESULT.into(), loaded["beam"].to_string());
        panel.sel.remove(BEAM_PLAN);
        panel.error = None;
    }
}

fn beam_study(app: &BikeCraftApp) -> Option<Value> {
    app.panel().and_then(|p| p.sel.get(BEAM_STUDY)).and_then(|s| serde_json::from_str(s).ok())
}

/// The Beam window's buttons. None of them edits the project.
fn beam_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let invalid = |app: &BikeCraftApp| app.lang().t("beam.invalid").to_owned();
    let compile_failed = |app: &BikeCraftApp| app.lang().t("study.beamCompileFailed").to_owned();
    match key {
        BEAM_OPEN => {
            let Some((_, bytes)) = app.take_panel_file() else {
                app.pick_panel_file(BEAM_OPEN);
                return Ok(None);
            };
            if bytes.len() > BEAM_MAX_BYTES {
                return Err(invalid(app));
            }
            let study: Value = serde_json::from_slice(&bytes).map_err(|_| invalid(app))?;
            let loaded = app.engine.query("beam.document.load", json!({"study": study})).map_err(|_| invalid(app))?;
            beam_hold(app, &loaded);
        }
        BEAM_CREATE => {
            let lang = app.lang();
            let study = app
                .engine
                .query("beam.document.create", json!({"document": app.doc().document}))
                .map_err(|e| beam_create_error(lang, &e))?;
            let loaded = app.engine.query("beam.document.load", json!({"study": study})).map_err(|e| beam_create_error(lang, &e))?;
            beam_hold(app, &loaded);
        }
        BEAM_SAVE_STUDY => {
            let study = beam_study(app).ok_or_else(|| invalid(app))?;
            let bytes = serde_json::to_vec_pretty(&study).map_err(|_| compile_failed(app))?;
            crate::io::export_file("beam-study.json", &bytes).map_err(|_| compile_failed(app))?;
        }
        BEAM_SAVE_PLAN => {
            let study = beam_study(app).ok_or_else(|| invalid(app))?;
            let plan = app.engine.query("beam.compile", json!({"study": study})).map_err(|_| compile_failed(app))?;
            let bytes = serde_json::to_vec_pretty(&plan).map_err(|_| compile_failed(app))?;
            crate::io::export_file("beam-study-solidcraft-plan.json", &bytes).map_err(|_| compile_failed(app))?;
            let counts = json!({
                "commands": plan["commands"].as_array().map_or(0, Vec::len),
                "bodies": plan["beam"]["modeled_bodies"].as_array().map_or(0, Vec::len),
            });
            if let Some(panel) = app.panel_mut() {
                panel.sel.insert(BEAM_PLAN.into(), counts.to_string());
            }
        }
        _ => {}
    }
    Ok(None)
}

fn longtail_preset() -> &'static (Value, Value) {
    static PRESET_DATA: std::sync::OnceLock<(Value, Value)> = std::sync::OnceLock::new();
    PRESET_DATA.get_or_init(|| {
        (
            serde_json::from_str(include_str!("../../../../../examples/longtail-559-406-frame.json")).expect("longtail preset frame"),
            serde_json::from_str(include_str!("../../../../../examples/longtail-559-406-study.json")).expect("longtail preset deck"),
        )
    })
}

fn longtail_frame<'a>(app: &'a BikeCraftApp, source: &str) -> &'a Value {
    if source == PRESET {
        &longtail_preset().0
    } else {
        engine::frame(&app.doc().document)
    }
}

struct Preview {
    result: Value,
    geometry: Map<String, Value>,
}

struct CachedPreview {
    revision: String,
    study: Study,
    source: String,
    lang: crate::i18n::Lang,
    inputs: Value,
    preview: Result<Rc<Preview>, String>,
    fail: Option<crate::engine::Fail>,
}

thread_local! {
    // Forms rebuild for rendering and dirty checks. One cached report keeps
    // those reads from rerunning the solver, including on an unsupported frame.
    static PREVIEW: RefCell<Option<CachedPreview>> = const { RefCell::new(None) };
}

fn preview(ctx: &Ctx, study: Study, inputs: &Value) -> Result<Rc<Preview>, String> {
    let revision = ctx.app.doc().history.revision();
    let source = study.source(ctx);
    PREVIEW.with_borrow_mut(|cache| {
        if let Some(hit) = cache.as_ref().filter(|hit| {
            hit.revision == revision && hit.study == study && hit.source == source && hit.lang == ctx.lang && hit.inputs == *inputs
        }) {
            ctx.app.engine.put_back(&hit.fail);
            return hit.preview.clone();
        }
        let preview = solve(ctx, study, inputs, &source, &ctx.app.doc().document).map(Rc::new);
        *cache = Some(CachedPreview {
            revision: revision.to_owned(),
            study,
            source,
            lang: ctx.lang,
            inputs: inputs.clone(),
            preview: preview.clone(),
            fail: ctx.app.engine.taken(&preview),
        });
        preview
    })
}

/// The wheel and frame numbers the Long-tail panel holds, as a geometry has them.
#[inline(never)]
fn longtail_geometry(geometry: &Value) -> Map<String, Value> {
    let mut held = Map::new();
    for &(key, _) in BSD.iter().chain(LONGTAIL_GEOMETRY) {
        if let Some(value) = geometry.get(key) {
            held.insert(key.to_owned(), value.clone());
        }
    }
    held
}

/// `active` is the project the study is read on: the open one, or the one about to be committed.
fn solve(ctx: &Ctx, study: Study, inputs: &Value, source: &str, active: &Value) -> Result<Preview, String> {
    let app = ctx.app;
    let mut payload = inputs.clone();
    let mut geometry = Map::new();
    if study == Study::Longtail {
        // longtail.js: start, geometryChanges and calculate run project.geometry
        // on the study copy, then ask project.longtail about that candidate.
        let frame = if source == PRESET { &longtail_preset().0 } else { engine::frame(active) };
        let mut edited = payload.as_object_mut().expect("study inputs").remove("geometry").unwrap_or(Value::Null);
        if let Some(typed) = edited.as_object_mut() {
            // Only real overrides: repeating a number is no redesign.
            for (key, value) in longtail_geometry(engine::geometry(frame)) {
                if typed.get(&key).is_some_and(|number| number.as_f64() == value.as_f64()) {
                    typed.remove(&key);
                }
            }
        }
        let document = if edited.as_object().is_some_and(|m| !m.is_empty()) {
            // The candidate takes what project.longtail.apply takes: no tyre width.
            let change = |changes: &Value| app.engine.operation("project.geometry", json!({"document": frame, "changes": changes}));
            change(&edited).or_else(|error| {
                // What the refusal's rule said, for the panel: the retry would replace it.
                let fail = app.engine.failure(error.clone());
                // A study is not the frame: its tyre may touch a deck, which the results say and only
                // the frame's apply refuses. So try with the deck raised above every tyre; the study
                // reads its own deck from the payload.
                let mut deck = engine::geometry(frame)["longtail"].clone();
                let Some(raised) = deck.as_object_mut() else { return Err(error) };
                raised.insert("deck_top_from_axle_mm".to_owned(), json!(700));
                raised.insert("min_tire_clearance_mm".to_owned(), json!(0));
                edited["longtail"] = deck;
                change(&edited).map_err(|_| {
                    app.engine.restore(fail);
                    error
                })
            })?
        } else {
            frame.clone()
        };
        geometry = longtail_geometry(engine::geometry(&document));
        payload["document"] = document;
    } else {
        // bakfiets.js:calculate, tandem.js:calculate, power-unit.js:calculate.
        if study == Study::Tandem && engine::geometry(active)["tandem_variant"].is_string() {
            return Err(ctx.t("tandem.study.help"));
        }
        payload["document"] = active.clone();
    }
    let result = app.engine.query(study.operation(), payload)?;
    Ok(Preview { result, geometry })
}

fn num(ctx: &Ctx, form: &mut Form, values: &Value, key: &str, label: &str, unit: Unit) {
    // Study operations validate these values with their own limits.
    form.push(Field::new(
        key,
        ctx.t(label),
        Kind::Number { unit, min: None, max: None },
        values[key]
            .as_f64()
            .map_or_else(String::new, |v| super::format(ctx.lang, ctx.units, unit, if unit == Unit::Pct { v / 100.0 } else { v })),
    ));
}

type Number = (&'static str, Unit);
use Unit::{Deg, Mm, Plain};

fn numbers(ctx: &Ctx, form: &mut Form, values: &Value, prefix: &str, fields: &[Number]) {
    for &(key, unit) in fields {
        num(ctx, form, values, key, &format!("{prefix}{key}"), unit);
    }
}

fn choice(ctx: &Ctx, form: &mut Form, values: &Value, key: &str, label: &str, choices: &[(&str, &str)]) {
    form.push(ctx.choice(
        key,
        label,
        choices.iter().map(|(value, text)| ((*value).to_owned(), ctx.t(text))).collect(),
        values[key].as_str().unwrap_or_default(),
    ));
}

const LONG_JOHN_LAYOUT: &[Number] = &[("front_offset_x_mm", Mm), ("front_offset_z_mm", Mm)];
const LONG_JOHN_DETAILS: &[Number] = &[
    ("front_head_angle_deg", Deg),
    ("front_head_length_mm", Mm),
    ("fork_length_mm", Mm),
    ("fork_offset_mm", Mm),
    ("front_tire_radius_mm", Mm),
    ("handlebar_arm_mm", Mm),
    ("fork_arm_mm", Mm),
    ("bucket_offset_x_mm", Mm),
    ("bucket_offset_z_mm", Mm),
    ("bucket_length_mm", Mm),
    ("bucket_width_mm", Mm),
    ("bucket_height_mm", Mm),
];
const LONGTAIL_GEOMETRY: &[Number] = &[
    ("reach", Mm),
    ("stack", Mm),
    ("head_angle", Deg),
    ("chainstay", Mm),
    ("bb_drop", Mm),
    ("fork_length", Mm),
    ("fork_offset", Mm),
    ("front_tire_height", Mm),
    ("rear_tire_height", Mm),
];
const LONGTAIL_DECK: &[Number] = &[
    ("deck_front_from_axle_mm", Mm),
    ("deck_length_mm", Mm),
    ("deck_width_mm", Mm),
    ("deck_thickness_mm", Mm),
    ("deck_top_from_axle_mm", Mm),
    ("min_tire_clearance_mm", Mm),
];
const LONGTAIL_LOAD: &[Number] = &[("load_height_mm", Mm), ("load_width_mm", Mm)];
const TANDEM_LAYOUT: &[Number] = &[("boom_x_mm", Mm), ("stoker_bb_z_mm", Mm)];
const TANDEM_FIT: &[Number] = &[
    ("stoker_seat_length_mm", Mm),
    ("stoker_seat_angle_deg", Deg),
    ("captain_saddle_rise_mm", Mm),
    ("stoker_saddle_rise_mm", Mm),
    ("stoker_bar_back_mm", Mm),
    ("stoker_bar_rise_mm", Mm),
];
const TANDEM_CHAINS: &[Number] = &[
    ("timing_captain_teeth", Plain),
    ("timing_stoker_teeth", Plain),
    ("drive_ring_teeth", Plain),
    ("rear_cog_teeth", Plain),
    ("timing_captain_line_mm", Mm),
    ("timing_stoker_line_mm", Mm),
    ("drive_ring_line_mm", Mm),
    ("rear_cog_line_mm", Mm),
    ("chain_pitch_mm", Mm),
];
const POWER_HOUSING: &[Number] = &[
    ("housing_length_mm", Mm),
    ("housing_width_mm", Mm),
    ("housing_height_mm", Mm),
    ("housing_center_x_mm", Mm),
    ("housing_center_z_mm", Mm),
    ("output_x_mm", Mm),
    ("output_z_mm", Mm),
    ("output_chainline_mm", Mm),
];
const POWER_BATTERY: &[Number] = &[
    ("battery_length_mm", Mm),
    ("battery_width_mm", Mm),
    ("battery_height_mm", Mm),
    ("battery_station_pct", Unit::Pct),
    ("battery_gap_mm", Mm),
];

/// The motor drawing's letters, in the order of the fields.
const POWER_LETTERS: [(&str, char); 14] = [
    ("rotation_deg", 'A'),
    ("housing_length_mm", 'B'),
    ("housing_width_mm", 'C'),
    ("housing_height_mm", 'D'),
    ("housing_center_x_mm", 'E'),
    ("housing_center_z_mm", 'F'),
    ("output_x_mm", 'G'),
    ("output_z_mm", 'H'),
    ("output_chainline_mm", 'I'),
    ("battery_length_mm", 'J'),
    ("battery_width_mm", 'K'),
    ("battery_height_mm", 'L'),
    ("battery_station_pct", 'M'),
    ("battery_gap_mm", 'N'),
];

fn build(ctx: &Ctx, study: Study) -> Form {
    let mut form = Form { window: true, ..Form::default() };
    let inputs = study.inputs(ctx);
    if study == Study::Longtail {
        form.push(
            ctx.choice(
                SOURCE,
                "study.source",
                [(PRESET, "longtail.usePreset"), (PROJECT, "longtail.useProject")]
                    .map(|(key, label)| (key.to_owned(), ctx.t(label)))
                    .into(),
                &study.source(ctx),
            )
            .behaviour(Behaviour::Selector),
        );
    }
    let solved = preview(ctx, study, &inputs);
    let shown_error = ctx.app.panel().and_then(|p| p.error.as_ref());
    let mut initial_study_error = None;
    if let Err(error) = &solved {
        if study == Study::Power {
            let message = engine_error(ctx, error);
            if shown_error != Some(&message) {
                form.notes.push(message);
            }
        } else {
            initial_study_error = Some(form.fields.len());
            form.info("study.error", "", String::new());
        }
    }
    // The motor's readings are not shown beside an error: they would be the last good ones.
    let stale = study == Study::Power && shown_error.is_some();
    let result = solved.as_ref().ok().map(|p| &p.result).filter(|_| !stale);
    // The numbers in the fields are not readings: a refusal leaves them as they were.
    let config = solved.as_ref().map_or(&inputs[CONFIG], |p| &p.result[CONFIG]);
    let line_row = form.fields.len();
    // "Updated" answers an Apply made in this panel, not a study found already saved.
    // The row stays with no text: the draft is kept by row, and the mark comes after its reset.
    if study != Study::Power && study.saved(ctx.app, &study.source(ctx)).is_object() {
        // The mark also holds which message that Apply gave; the line says the same.
        let answer = ctx.app.doc().study_numbers.get(APPLIED).filter(|mark| mark[0] == applied_mark(ctx.app));
        let status = match answer.and_then(|mark| Some((mark[1].as_str()?, mark[2].as_str()))) {
            Some((key, why)) if shown_error.is_none() => outcome(ctx.lang, key, why),
            _ => String::new(),
        };
        form.info("study.saved", &status, String::new());
        // The line's row, with or without a line: typed text is kept by row.
        form.push(Field::new(NUMBERS, "", Kind::Info, "").behaviour(Behaviour::Instant));
    }
    match study {
        Study::LongJohn => {
            form.dimension_view("study_long_john_side");
            numbers(ctx, &mut form, config, "special.bakfiets.", LONG_JOHN_LAYOUT);
            numbers(ctx, &mut form, config, "special.bakfiets.", &LONG_JOHN_DETAILS[..5]);
        }
        Study::Longtail => {
            form.dimension_view("study_longtail_deck");
            numbers(ctx, &mut form, config, "longtail.field.", LONGTAIL_DECK);
            numbers(ctx, &mut form, config, "longtail.field.", LONGTAIL_LOAD);
        }
        Study::Tandem => {
            form.dimension_view("study_tandem_fit");
            numbers(ctx, &mut form, config, "special.tandem.", TANDEM_LAYOUT);
            numbers(ctx, &mut form, config, "special.tandem.", TANDEM_FIT);
        }
        Study::Power => {
            choice(
                ctx,
                &mut form,
                config,
                "kind",
                "power.kind",
                &[("mid_drive", "power.mid"), ("gearbox", "power.gearbox"), ("motor_gearbox", "power.motorGearbox")],
            );
            // The drawing of the numbers below, one letter each (`forms/diagram.rs`).
            // It follows the battery support: a drawing without a battery, or on the outer side
            // or on a rack, shows that (`motor` and its variants, `shell-diagram-motor.json`).
            let drawing = match config["battery_mount"].as_str().unwrap_or_default() {
                "none" => "motor-none",
                "downtube_outer" => "motor-outer",
                "rear_rack" => "motor-rack",
                _ => "motor",
            };
            form.diagram = Some(drawing);
            num(ctx, &mut form, config, "rotation_deg", "power.rotation", Deg);
        }
    }
    let doc = &ctx.app.doc().document;
    let frame_only = doc.get("assembly_version").is_none();
    let family_matches = study.family().is_some_and(|family| doc["special_frame"]["family"] == family);
    if let Some(result) = result {
        results(ctx, &mut form, study, result);
        // Beside a refusal they are the last good readings: greyed, not current.
        if let Some(table) = form.fields.last_mut() {
            table.enabled = shown_error.is_none();
        }
        if frame_only && (family_matches || (study == Study::Longtail && doc["special_frame"].is_null())) {
            let eligible = match study {
                Study::LongJohn => result["state"] == "solved",
                Study::Tandem => result["frame_connectivity"].is_object(),
                _ => true,
            };
            form.push(Field::new(APPLY_PROJECT, ctx.t("special.catalog.applyConfiguration"), Kind::Button, "").enabled(eligible));
        } else if study == Study::Longtail {
            form.notes.push(ctx.t("study.longtailFrameOnly"));
        }
    }

    match study {
        Study::LongJohn => {
            form.dimension_view("study_long_john_deck");
            form.heading(&ctx.t("bakfiets.details"));
            num(ctx, &mut form, &inputs, "handlebar_deg", "bakfiets.angle", Deg);
            numbers(ctx, &mut form, config, "special.bakfiets.", &LONG_JOHN_DETAILS[5..]);
        }
        Study::Longtail => {
            form.dimension_view("study_longtail_wheels");
            form.heading(&ctx.t("longtail.geometry"));
            let geo = match &solved {
                Ok(solved) => Value::Object(solved.geometry.clone()),
                Err(_) => engine::geometry(longtail_frame(ctx.app, &study.source(ctx))).clone(),
            };
            for key in ["front_bsd", "rear_bsd"] {
                let current = geo[key].as_f64().unwrap_or_default();
                let mut sizes = vec![406., 451., 507., 559., 584., 622.];
                // A custom size on either side of the line keeps its name once copied.
                let source = study.source(ctx);
                let saved = study.saved(ctx.app, &source)[GEOMETRY][key].as_f64();
                let held = study.held(&ctx.app.doc().document, &source)[GEOMETRY][key].as_f64();
                for size in [Some(current), saved, held].into_iter().flatten() {
                    if !sizes.contains(&size) {
                        sizes.push(size);
                    }
                }
                let options = sizes.into_iter().map(|mm| (mm.to_string(), ctx.mm(Some(mm)))).collect();
                form.push(ctx.choice(key, &format!("longtail.field.{key}"), options, &current.to_string()));
            }
            numbers(ctx, &mut form, &geo, "longtail.field.", LONGTAIL_GEOMETRY);
        }
        Study::Tandem => {
            form.dimension_view("study_tandem_chains");
            form.heading(&ctx.t("tandem.chains"));
            numbers(ctx, &mut form, config, "special.tandem.", TANDEM_CHAINS);
        }
        Study::Power => {
            form.heading(&ctx.t("power.housing"));
            numbers(ctx, &mut form, config, "special.power-unit.", POWER_HOUSING);
            form.heading(&ctx.t("power.battery"));
            let mounts: &[(&str, &str)] = if has_down_tube(doc) {
                &[("none", "power.none"), ("downtube_inner", "power.inner"), ("downtube_outer", "power.outer"), ("rear_rack", "power.rack")]
            } else {
                &[("none", "power.none"), ("rear_rack", "power.rack")]
            };
            // Picking a support checks it at once, with the other typed values (`instant`).
            let mount = config["battery_mount"].as_str().unwrap_or_default();
            let mut options = mounts.iter().map(|(value, text)| ((*value).to_owned(), ctx.t(text))).collect::<Vec<_>>();
            let offered = mounts.iter().any(|(value, _)| *value == mount);
            let invalid_host = solved.as_ref().err().is_some_and(|error| error.contains("rear rack") || error.contains("down tube"));
            if invalid_host || !offered {
                // Keep an invalid saved mount visible and repairable after a frame change.
                let fallback = if mount == "rear_rack" { ctx.t("special.power.rackError") } else { ctx.t("power.noDownTube") };
                if !offered {
                    let label =
                        if ctx.lang.has("diagram.pu.unavailableMount") { ctx.t("diagram.pu.unavailableMount") } else { fallback.clone() };
                    options.push((mount.to_owned(), label.to_owned()));
                }
                let repair = if ctx.lang.has("diagram.pu.repairMount") { ctx.t("diagram.pu.repairMount") } else { fallback };
                if shown_error.is_none() {
                    form.notes.push(repair.to_owned());
                }
            }
            let mut choice = ctx.choice("battery_mount", "power.mount", options, mount).behaviour(Behaviour::Instant);
            if mount == "none" {
                choice = choice.hint(ctx.t("power.noBatteryHint"));
            }
            form.push(choice);
            let first = form.fields.len();
            numbers(ctx, &mut form, config, "special.power-unit.", POWER_BATTERY);
            for field in form.fields[first..].iter_mut().filter(|_| mount == "none") {
                field.enabled = false;
            }
            // A greyed field has no letter: it is not on the drawing either.
            for field in form.fields.iter_mut().filter(|f| f.enabled) {
                field.letter = POWER_LETTERS.iter().find(|(key, _)| *key == field.key).map(|&(_, letter)| letter);
            }
        }
    }
    if study != Study::Power {
        let dimensions =
            form.fields.iter_mut().filter(|field| matches!(field.kind, Kind::Number { .. } | Kind::Choice(_)) && field.key != SOURCE);
        for (field, letter) in dimensions.zip('A'..='Z') {
            field.letter = Some(letter);
        }
    }
    if let (Some(row), Err(error), None) = (initial_study_error, &solved, shown_error) {
        form.fields[row].label = super::diagram::study_error(ctx.lang, &form, error);
    }
    if let Some(line) = super::diagram::study_numbers_line(ctx, study, &form.fields) {
        // After "study.saved", which took `line_row`.
        form.fields[line_row + 1] = line;
    }
    form.push(Field::new(WINDOW_APPLY, ctx.t(if study == Study::Power { "power.study.save" } else { "apply" }), Kind::Button, ""));
    form
}

/// A step that changed the frame's numbers forgets what Apply left; Undo and Redo do not come here.
pub(crate) fn forget_stale(document: &Value, memory: &mut Map<String, Value>) {
    memory.retain(|key, kept| {
        Study::from_command(key).is_none_or(|study| study.held(document, kept[1].as_str().unwrap_or_default()) == kept[2])
    });
}

/// The panel and revision an Apply answered: its "updated" line shows only there.
fn applied_mark(app: &BikeCraftApp) -> Value {
    json!([app.panel().map(|panel| panel.opened), app.doc().history.revision()])
}

/// Which half of a study's inputs a number belongs to.
pub(super) fn section(key: &str) -> &'static str {
    if BSD.iter().chain(LONGTAIL_GEOMETRY).any(|(field, _)| *field == key) { GEOMETRY } else { CONFIG }
}

/// Front-cargo and other special topologies leave the standard down tube out.
fn has_down_tube(doc: &Value) -> bool {
    engine::geometry(doc)["topology"]["omit_down_tube"] != true
}

/// The engine words the study window shows; the rest pass through unchanged.
fn engine_error(ctx: &Ctx, error: &str) -> String {
    if error.contains("down tube is absent") {
        ctx.t("power.noDownTube")
    } else if error.contains("requires a configured rear rack") {
        ctx.t("special.power.rackError")
    } else {
        error.to_owned()
    }
}

fn result_table(ctx: &Ctx, form: &mut Form, key: &str, columns: &[&str], rows: Vec<Vec<String>>) {
    form.push(Field::new(key, ctx.t("results"), Kind::Table { columns: columns.iter().map(|k| ctx.t(k)).collect(), rows }, ""));
}

fn results(ctx: &Ctx, form: &mut Form, study: Study, result: &Value) {
    let rows = match study {
        Study::Power => {
            let mm = |v: &Value, digits: usize| {
                v.as_f64().map_or("—".to_owned(), |v| format!("{} {}", ctx.lang.number(ctx.units.show(v), digits), ctx.units.suffix()))
            };
            let metric = |key: &str, value: String| vec![ctx.t(key), value];
            let mounting = &result["mounting"];
            let status = mounting["status"].as_str().unwrap_or_default();
            let mut rows = vec![
                metric("power.offset", mm(&result["output_to_rear_center_distance_mm"], 2)),
                metric("study.mounting", ctx.t(&format!("special.power.{status}"))),
            ];
            let lang = ctx.app.lang();
            for pair in mounting["pairs"].as_array().into_iter().flatten() {
                let index = pair["index"].to_string();
                let label = lang.f("special.power.point", &[("index", &index)]);
                let radial = pair["radial_offset_mm"].as_f64().map_or("—".to_owned(), |v| ctx.lang.number(v, 2));
                let axial = pair["axial_offset_mm"].as_f64().map_or("—".to_owned(), |v| ctx.lang.number(v, 2));
                rows.push(vec![label, lang.f("special.power.pointOffsets", &[("radial", &radial), ("axial", &axial)])]);
            }
            for (part, checks) in result["clearance"].as_object().into_iter().flatten() {
                for (target, row) in checks.as_object().into_iter().flatten() {
                    let part = ctx.t(&format!("special.power.{part}"));
                    let target = ctx.t(&format!("special.power.{target}"));
                    let label = lang.f("special.pair", &[("first", &part), ("second", &target)]);
                    let state = ctx.t(&format!("special.power.{}", row["status"].as_str().unwrap_or_default()));
                    let value = match (row["lower_mm"].as_f64(), row["upper_mm"].as_f64()) {
                        (Some(lower), Some(upper)) => super::diagram::power_range(ctx.lang, ctx.units, &state, lower, upper),
                        _ => "—".to_owned(),
                    };
                    rows.push(vec![label, value]);
                }
            }
            rows
        }
        _ => super::diagram::study_readings(ctx, study, result),
    };
    result_table(ctx, form, "study.results", &["study.metric", "study.value"], rows);
}

/// What an Apply did, in one sentence, with the limit that fails when there is one.
fn outcome(lang: crate::i18n::Lang, key: &str, why: Option<&str>) -> String {
    let said = study_text(lang, key, "done");
    why.map_or_else(|| said.to_owned(), |why| format!("{said} {why}"))
}

/// The limit a refused study fails, in words, where the engine or the panel knows it.
fn limit(app: &BikeCraftApp, error: &str) -> Option<String> {
    if error.contains("behind the rear axle") {
        return Some(app.lang().t("longtail.error.deckBehind").to_owned());
    }
    let fail = app.engine.failure(error.to_owned());
    fail.core.as_ref()?.as_ref()?;
    Some(super::localize_refusal(app, &fail).1)
}

fn study_refusal(app: &BikeCraftApp, form: &Form, error: &str) -> String {
    // A rule with its data is worded where the panel shows it: keep the core's text.
    if matches!(app.engine.failure(error.to_owned()).core, Some(Some(_))) {
        return error.to_owned();
    }
    let shown = super::diagram::study_error(app.lang(), form, error);
    match limit(app, error) {
        Some(limit) => format!("{shown} {limit}"),
        None => shown,
    }
}

/// Equal as a person reads them: 800 and 800.0 are one number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

/// What the user edited: a saved study takes that and keeps the rest of itself.
fn edited_only(mut saved: Value, shown: &Value, edited: &[String]) -> Value {
    for key in edited {
        if key == "handlebar_deg" {
            saved[key] = shown[key].clone();
            continue;
        }
        let section = section(key);
        if let Some(value) = shown[section].get(key) {
            saved[section][key] = value.clone();
        } else if let Some(values) = saved[section].as_object_mut() {
            values.remove(key);
        }
    }
    saved
}

fn edited_inputs(ctx: &Ctx, study: Study, edits: Vec<(&Field, Value)>) -> Result<Value, String> {
    let mut inputs = study.inputs(ctx);
    if study != Study::Longtail {
        // A stored study that fails keeps its configuration, so an edit can repair it.
        // A saved power configuration can have lost its host: validate the edited
        // candidate instead of rejecting the baseline.
        if let Ok(baseline) = preview(ctx, study, &inputs) {
            inputs[CONFIG] = baseline.result[CONFIG].clone();
        }
    }
    for (field, mut value) in edits {
        let key = field.key.as_str();
        if key == "handlebar_deg" {
            inputs[key] = value;
        } else if study == Study::Longtail
            && (LONGTAIL_GEOMETRY.iter().any(|(field, _)| *field == key) || matches!(key, "front_bsd" | "rear_bsd"))
        {
            if let Some(size) = value.as_str().and_then(|s| s.parse::<f64>().ok()) {
                value = json!(size);
            }
            inputs["geometry"][key] = value;
        } else {
            if key == "battery_station_pct" {
                if let Some(fraction) = value.as_f64() {
                    value = json!(fraction * 100.0);
                }
            }
            if study == Study::Tandem && key.ends_with("_teeth") {
                if let Some(n) = value.as_f64().filter(|n| n.fract() == 0.0 && (0.0..=u16::MAX as f64).contains(n)) {
                    value = json!(n as u16);
                }
            }
            if study == Study::Longtail && value.is_null() && matches!(key, "load_height_mm" | "load_width_mm") {
                inputs[CONFIG].as_object_mut().expect("study configuration").remove(key);
            } else {
                inputs[CONFIG][key] = value;
            }
        }
    }
    Ok(inputs)
}

fn validate(draft: &Draft) -> Outcome {
    let Some(study) = Study::from_command(draft.cmd) else { return Ok(None) };
    let ctx = Ctx { lang: draft.app.lang(), units: draft.app.settings.units, app: draft.app, sel: draft.sel };
    let inputs = edited_inputs(&ctx, study, draft.edits.clone())?;
    preview(&ctx, study, &inputs).map_err(|error| engine_error(&ctx, &error))?;
    Ok(None)
}

pub(crate) fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if !matches!(key, WINDOW_APPLY | APPLY_PROJECT | NUMBERS) {
        return Ok(None);
    }
    let Some(panel) = app.panel() else { return Ok(None) };
    let Some(study) = Study::from_command(panel.cmd) else { return Ok(None) };
    let ctx = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &panel.sel };
    let form = build(&ctx, study);
    if !form.field(key).is_some_and(|field| field.enabled) {
        return Ok(None);
    }
    if key == NUMBERS {
        // Fill the other side's numbers in as if they had been typed.
        let typed = super::diagram::study_other_numbers(&ctx, study, &form.fields);
        if let Some(panel) = app.panel_mut() {
            for (row, text) in typed {
                panel.draft[row] = text;
            }
        }
        return Ok(None);
    }
    let edits = match super::changed_with_focus(app, &form, &panel.draft) {
        Ok(edits) => edits,
        Err((field, error)) => {
            return Err(app.focus_panel_error(field, error));
        }
    };
    let source_changed = selection_pending(app, panel);
    if study != Study::Power && key == WINDOW_APPLY && edits.is_empty() && !source_changed {
        app.reset_draft();
        return Ok(None);
    }
    let required = edits.iter().find(|(field, value)| {
        value.is_null() && (study != Study::Longtail || !matches!(field.key.as_str(), "load_height_mm" | "load_width_mm"))
    });
    let invalid = required.map(|(field, _)| ctx.lang.f("field_invalid", &[("field", &field.label), ("text", "")]));
    let field = required.or_else(|| edits.first()).and_then(|(f, _)| form.fields.iter().position(|row| row.key == f.key));
    let edited: Vec<String> = edits.iter().map(|(field, _)| field.key.clone()).collect();
    let solved = if let Some(error) = invalid {
        Err(error)
    } else {
        let inputs = edited_inputs(&ctx, study, edits)?;
        preview(&ctx, study, &inputs).map(|solved| (solved, inputs)).map_err(|error| {
            if study == Study::Power { engine_error(&ctx, &error) } else { study_refusal(app, &form, &error) }
        })
    };
    let (solved, mut inputs) = match solved {
        Ok(value) => value,
        Err(error) => {
            return Err(app.focus_panel_error(field, error));
        }
    };
    let Some(panel) = app.panel() else { return Ok(None) };
    if study != Study::Power {
        let cmd = panel.cmd;
        let source = study.source(&ctx);
        let applying_geometry = key == APPLY_PROJECT;
        let before = &app.doc().document;
        let mut studies = engine::frame(before)["studies"].clone();
        inputs[CONFIG] = solved.result[CONFIG].clone();
        let stored = if study == Study::Longtail { &studies[cmd][&source] } else { &studies[cmd] };
        // What is saved must solve too, on the frame that is committed, not only what is shown.
        let mut next = before.clone();
        if applying_geometry {
            // A refusal is worded where the panel shows it, from its rule's data.
            next = apply_project(app, study, &solved)?;
        }
        let framed = !same(before, &next);
        let saved_before = studies.clone();
        let mut refused = None;
        // Why a study the frame's apply left as it was cannot be calculated on that frame.
        let mut broken = None;
        if stored.is_object() {
            let merged = edited_only(stored.clone(), &inputs, &edited);
            match solve(&ctx, study, &merged, &source, &next) {
                Ok(_) => inputs = merged,
                // The frame still takes what is shown; the study stays as it was.
                Err(_) if applying_geometry => {
                    inputs = stored.clone();
                    broken = solve(&ctx, study, &inputs, &source, &next)
                        .err()
                        .map(|error| limit(app, &error).unwrap_or_else(|| super::diagram::study_error(ctx.lang, &form, &error)));
                }
                Err(error) => refused = Some(error),
            }
        }
        if let Some(error) = refused {
            let shown = study_refusal(app, &form, &error);
            if let Some(panel) = app.panel_mut() {
                panel.sel.insert(REFUSED.to_owned(), error);
            }
            return Err(app.focus_panel_error(field, shown));
        }
        if study == Study::Longtail {
            studies[cmd][&source] = inputs;
            studies[cmd]["source"] = json!(source);
        } else {
            studies[cmd] = inputs;
        }
        // "Updated" only for a study that is not what it was.
        let said = match (!same(&saved_before, &studies), framed, &broken) {
            (true, ..) => SAVED,
            (false, false, _) => "diagram.studies.unchanged",
            (false, true, None) => "diagram.studies.kept",
            (false, true, Some(_)) => "diagram.studies.keptBroken",
        };
        let why = broken.filter(|_| said == "diagram.studies.keptBroken");
        let frame = if next.get("assembly_version").is_some() { &mut next["frame"] } else { &mut next };
        frame["studies"] = studies;
        if let Some(panel) = app.panel_mut() {
            panel.sel.remove(SOURCE);
            panel.sel.remove(REFUSED);
        }
        // Saving keeps the saved numbers in sight; applying to the frame shows the frame's.
        let memory = study.memory(app, &next, &source);
        if applying_geometry {
            app.doc_mut().study_numbers.remove(study.key());
        } else {
            app.doc_mut().study_numbers.insert(study.key().to_owned(), memory);
        }
        app.commit_step(next, cmd, "");
        let mark = json!([applied_mark(app), said, why]);
        app.doc_mut().study_numbers.insert(APPLIED.to_owned(), mark);
        if applying_geometry && study.family().is_some() {
            app.close_panel();
        }
        let message = outcome(app.lang(), said, why.as_deref());
        app.toast(message.clone(), false);
        app.announcements.status(&message);
        return Ok(None);
    }
    inputs[CONFIG] = solved.result[CONFIG].clone();
    let mut next = app.doc().document.clone();
    let frame = if next.get("assembly_version").is_some() { &mut next["frame"] } else { &mut next };
    frame["studies"]["power_unit"] = inputs;
    if let Some(panel) = app.panel_mut() {
        panel.sel.remove(POWER_PREVIEW);
    }
    app.commit_step(next, "power_unit", "");
    let message = study_text(app.lang(), SAVED, "done");
    // The toast is what AccessKit announces, so it names the visible envelope state
    // when the deferred drawing can actually paint it: once per Apply, not per repaint.
    let lang = app.lang();
    let text = if crate::forms::componenti::deferred::status_for(lang) == crate::forms::componenti::deferred::Status::Ready
        && lang.has("diagram.pu.motorLegend")
    {
        format!("{message} {}", lang.t("diagram.pu.appliedEnvelopes"))
    } else {
        message.to_owned()
    };
    app.toast(text, false);
    Ok(None)
}

/// A support picked in the window: keep it with the typed values and check the
/// study now, so the message shows (or goes) at once. A failing pick stays in the
/// window, so the user sees what failed and can pick again.
fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let Some(panel) = app.panel() else { return Ok(None) };
    if panel.cmd != Study::Power.key() {
        return Ok(None);
    }
    let study = Study::Power;
    let ctx = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &panel.sel };
    let form = build(&ctx, study);
    let Some(field) = form.field(key) else { return Ok(None) };
    let mut edits = super::changed(app, &form, &panel.draft)?;
    edits.push((field, json!(value)));
    let inputs = edited_inputs(&ctx, study, edits)?;
    let checked = preview(&ctx, study, &inputs).map(|_| ()).map_err(|error| engine_error(&ctx, &error));
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert(POWER_PREVIEW.into(), inputs.to_string());
    }
    app.reset_draft();
    checked.map(|()| None)
}

fn apply_project(app: &BikeCraftApp, study: Study, solved: &Preview) -> Result<Value, String> {
    let doc = &app.doc().document;
    let configuration = &solved.result[CONFIG];
    if study == Study::Longtail {
        // longtail-wizard.js:read exposes these geometry and deck values
        // separately. The material apply uses the project.longtail.apply contract.
        let geometry = solved
            .geometry
            .iter()
            .filter(|(k, v)| engine::geometry(doc)[*k] != **v)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Map<_, _>>();
        let mut configuration = configuration.clone();
        let saved = &engine::geometry(doc)["longtail"];
        for key in ["load_height_mm", "load_width_mm"] {
            if saved.get(key).is_some() && configuration.get(key).is_none() {
                // Material apply merges the patch into the existing deck.
                // An absent optional value therefore needs an explicit clear.
                configuration[key] = Value::Null;
            }
        }
        return app.engine.operation(
            "project.longtail.apply",
            json!({
                "document": doc, "configuration": configuration, "geometry": geometry,
            }),
        );
    }
    // studio.js: bindBakfiets/bindTandem applyProject callbacks.
    match study {
        Study::LongJohn if solved.result["state"] != "solved" => {
            return Err(app.lang().t(&format!("special.bakfiets.{}", solved.result["state"].as_str().unwrap_or_default())).to_owned());
        }
        Study::Tandem if !solved.result["frame_connectivity"].is_object() => return Err(app.lang().t("special.failure").to_owned()),
        _ => {}
    }
    let geometry = engine::geometry(doc)
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| v.is_number())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect::<Map<_, _>>();
    app.engine.operation(
        "project.special_frame.apply",
        json!({
            "document":doc, "family":doc["special_frame"]["family"], "variant":doc["special_frame"]["variant"],
            "name":doc["geometry"]["name"], "geometry":geometry, "configuration":configuration,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::{APPLY_PROJECT, WINDOW_APPLY};
    use crate::app::BikeCraftApp;
    use crate::settings::Settings;

    fn example(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../examples/{name}.json"));
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn app(study: &str) -> BikeCraftApp {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let document = if study == "longtail" {
            example("longtail-wizard-project")
        } else {
            let fixture = if study == "tandem" { "tandem-two-station-study" } else { "bakfiets-long-john-study" };
            let family = if study == "tandem" { "tandem" } else { "long_john" };
            let payload = serde_json::json!({"family": family, "variant": "diamond", "configuration": example(fixture)});
            a.engine.operation("project.special_frame.apply", payload).unwrap()
        };
        assert!(a.load(document, None, "opened", true));
        a
    }

    fn typed(a: &mut BikeCraftApp, field: &str, value: &str) {
        let i = a.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
        let mut draft = a.panel().unwrap().draft.clone();
        draft[i] = value.to_owned();
        a.typed(draft);
    }

    /// Whether the results are drawn as current: a disabled row is greyed.
    fn current(a: &BikeCraftApp) -> bool {
        a.form().unwrap().field("study.results").expect("study results").enabled
    }

    #[test]
    fn a_refused_value_dims_the_results_until_it_is_answered() {
        for (study, field, refused, press) in [
            // The frame refuses the deck: the preview alone accepts it.
            ("longtail", "deck_top_from_axle_mm", "260", APPLY_PROJECT),
            ("longtail", "deck_length_mm", "1", WINDOW_APPLY),
            ("long_john", "bucket_length_mm", "x", WINDOW_APPLY),
            ("tandem", "stoker_seat_length_mm", "x", WINDOW_APPLY),
        ] {
            let mut a = app(study);
            a.open_command(study);
            assert!(current(&a), "{study}");
            let good = a.panel().unwrap().draft.clone();
            let i = a.form().unwrap().fields.iter().position(|f| f.key == field).unwrap();
            for escape in [false, true] {
                typed(&mut a, field, refused);
                a.form_action(press);
                assert!(a.panel().unwrap().error.is_some(), "{study} {field}");
                assert!(!current(&a), "{study} {field}");
                if escape {
                    a.typed(good.clone());
                } else {
                    typed(&mut a, field, &good[i]);
                }
                assert!(a.panel().unwrap().error.is_none(), "{study} {field}");
                assert!(current(&a), "{study} {field}");
            }
        }
    }
}
