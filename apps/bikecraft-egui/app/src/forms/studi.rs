//! Study controls and read-only reports, using the same operations as Studio.

use std::{cell::RefCell, rc::Rc};

use serde_json::{json, Map, Value};

use super::{no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::{app::BikeCraftApp, engine, form_ui::WINDOW_APPLY};

const APPLY_PROJECT: &str = "apply_project";
const OPEN_ROAD: &str = "tandem.open_road";
pub(crate) const SOURCE: &str = "study.source";
const PRESET: &str = "preset";
const PROJECT: &str = "project";
const CONFIG: &str = "configuration";
const POWER_PREVIEW: &str = "study.preview.project";
/// Set once the refusal of the candidate in [`POWER_PREVIEW`] is answered: its sentence went with it.
const ANSWERED: &str = "study.preview.answered";

/// The panel's refusal goes: a support that was tried and not kept has nothing left to say.
pub(crate) fn answered(sel: &mut std::collections::BTreeMap<String, String>) {
    if sel.contains_key(POWER_PREVIEW) {
        sel.insert(ANSWERED.into(), String::new());
    }
}

const SAVED: &str = "diagram.studies.saved";
const KEPT_BROKEN: &str = "diagram.studies.keptBroken";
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
                    let member_id = &super::telaio::extra_tube_label(lang, &ctx.app.tubes(), m["id"].as_str().unwrap_or(""));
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
                lang.f("study.beamConnLabel", &[("id", &super::telaio::extra_tube_label(lang, &ctx.app.tubes(), c["member"].as_str().unwrap_or(""))), ("endpoint", &endpoint)]),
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
    // The motor as kept, while a support that is not kept is being looked at.
    static KEPT: RefCell<Option<CachedPreview>> = const { RefCell::new(None) };
}

fn preview(ctx: &Ctx, study: Study, inputs: &Value) -> Result<Rc<Preview>, String> {
    preview_in(&PREVIEW, ctx, study, inputs)
}

fn preview_in(
    slot: &'static std::thread::LocalKey<RefCell<Option<CachedPreview>>>,
    ctx: &Ctx,
    study: Study,
    inputs: &Value,
) -> Result<Rc<Preview>, String> {
    let revision = ctx.app.doc().history.revision();
    let source = study.source(ctx);
    slot.with_borrow_mut(|cache| {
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
        // The study's copy takes the numbers as they are: no frame edit, which would
        // move the frame's deck members and judge them against the study's tyre.
        let mut document = frame.clone();
        if let Some(typed) = edited.as_object() {
            for (key, value) in typed {
                document["geometry"][key] = value.clone();
            }
        }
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
    if study == Study::Tandem && engine::geometry(&ctx.app.doc().document)["tandem_variant"].is_string() {
        form.diagram = Some("special_tandem");
        form.read_only = true;
        form.notes.push(study_text(ctx.lang, "diagram.tandem.completed", "tandem.study.help").into());
        if ctx.lang.has("diagram.tandem.openRoad") {
            form.push(Field::new(OPEN_ROAD, ctx.t("diagram.tandem.openRoad"), Kind::Button, ""));
        }
        return form;
    }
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
    // Once the refusal of a support that was not kept is answered, what the window says of
    // the support is of the motor the project keeps. Asked before the candidate's own
    // solve, so that the engine's last failure stays the candidate's.
    let kept = (study == Study::Power && ctx.sel.contains_key(ANSWERED)).then(|| {
        let mut sel = ctx.sel.clone();
        sel.remove(POWER_PREVIEW);
        let ctx = Ctx { sel: &sel, ..*ctx };
        let inputs = study.inputs(&ctx);
        // A solved motor names its support, the solver's own before any Save; a refused one
        // has only what was saved, which may be nothing.
        let mount = |config: &Value| config["battery_mount"].as_str().unwrap_or_default().to_owned();
        match preview_in(&KEPT, &ctx, study, &inputs) {
            Ok(solved) => (mount(&solved.result[CONFIG]), None),
            Err(e) => (mount(&inputs[CONFIG]), Some(ctx.app.engine.failure(e))),
        }
    });
    let solved = preview(ctx, study, &inputs);
    let kept = kept.filter(|_| solved.is_err());
    let shown_error = ctx.app.panel().and_then(|p| p.error.as_ref());
    let mut initial_study_error = None;
    // The motor says its own at the end, when the boxes it names are built.
    if solved.is_err() && study != Study::Power {
        initial_study_error = Some(form.fields.len());
        form.info("study.error", "", String::new());
    }
    // The motor's readings are not shown beside an error: they would be the last good ones.
    let stale = study == Study::Power && shown_error.is_some();
    let result = solved.as_ref().ok().map(|p| &p.result).filter(|_| !stale);
    // The numbers in the fields are not readings: a refusal leaves them as they were.
    let config = solved.as_ref().map_or(&inputs[CONFIG], |p| &p.result[CONFIG]);
    let line_row = form.fields.len();
    // A kept study's reason is worded once the fields it names are all there.
    let mut kept_line = false;
    // "Updated" answers an Apply made in this panel, not a study found already saved.
    // The row stays with no text: the draft is kept by row, and the mark comes after its reset.
    if study != Study::Power && study.saved(ctx.app, &study.source(ctx)).is_object() {
        // The mark also holds which message that Apply gave; the line says the same.
        let answer = ctx.app.doc().study_numbers.get(APPLIED).filter(|mark| mark[0] == applied_mark(ctx.app));
        let status = match answer.and_then(|mark| mark[1].as_str()) {
            Some(key) if shown_error.is_none() => {
                kept_line = key == KEPT_BROKEN;
                outcome(ctx.lang, key, None)
            }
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
            form.push(Field::new(APPLY_PROJECT, study_text(ctx.lang, "diagram.study.applyFrame", "special.catalog.applyConfiguration"), Kind::Button, "")
                .hint(study_text(ctx.lang, "diagram.study.applyFrameHelp", "special.catalog.applyConfiguration"))
                .enabled(eligible));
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
            let offered = |mount: &str| mounts.iter().any(|(value, _)| *value == mount);
            let fallback = |mount: &str| if mount == "rear_rack" { ctx.t("special.power.rackError") } else { ctx.t("power.noDownTube") };
            // Keep an invalid saved mount visible and repairable after a frame change.
            if !offered(mount) {
                let label =
                    if ctx.lang.has("diagram.pu.unavailableMount") { ctx.t("diagram.pu.unavailableMount") } else { fallback(mount) };
                options.push((mount.to_owned(), label.to_owned()));
            }
            let (spoken, refused) = match &kept {
                Some((mount, fail)) => (mount.as_str(), fail.as_ref().map(|fail| &fail.text)),
                None => (mount, solved.as_ref().err()),
            };
            let invalid_host = refused.is_some_and(|error| error.contains("rear rack") || error.contains("down tube"));
            // With no support named there is none saved to repair; the reason is said below.
            if !spoken.is_empty() && (invalid_host || !offered(spoken)) && shown_error.is_none() {
                let repair = if ctx.lang.has("diagram.pu.repairMount") { ctx.t("diagram.pu.repairMount") } else { fallback(spoken) };
                form.notes.push(repair.to_owned());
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
    let save = if study == Study::Power {
        Field::new(WINDOW_APPLY, ctx.t("power.study.save"), Kind::Button, "")
    } else {
        Field::new(WINDOW_APPLY, study_text(ctx.lang, "diagram.study.save", "apply"), Kind::Button, "")
            .hint(study_text(ctx.lang, "diagram.study.saveHelp", "apply"))
    };
    form.push(save);
    if let (Study::Power, Err(error), None) = (study, &solved, shown_error) {
        // What a support that was not kept is refused for goes with that refusal.
        let note = match &kept {
            Some((_, fail)) => fail.as_ref().map(|fail| engine_words(ctx, &form, fail)),
            None => Some(engine_error(ctx, &form, error)),
        };
        if let Some(note) = note {
            form.notes.insert(0, note);
        }
    }
    if let Some(why) = kept_line.then(|| ctx.app.doc().study_kept.as_deref()).flatten().and_then(|fail| kept_why(ctx.app, &form, fail)) {
        form.fields[line_row].label = outcome(ctx.lang, KEPT_BROKEN, Some(&why));
    }
    form
}

thread_local! {
    static WORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Why a kept study cannot be calculated, from the failure's data: in the words and
/// language of the moment. Wording a range asks for the panel's form, which asks for
/// this again: that inner ask gets nothing.
fn kept_why(app: &BikeCraftApp, form: &Form, fail: &crate::engine::Fail) -> Option<String> {
    if WORDING.replace(true) {
        return None;
    }
    let why = limit(app, fail).unwrap_or_else(|| super::diagram::study_error(app.lang(), form, &fail.text));
    WORDING.set(false);
    Some(why)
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

/// The engine's refusal as the motor window words it. A box is named from `form`, the
/// one being built or pressed: building another here would build this window inside itself.
fn engine_error(ctx: &Ctx, form: &Form, error: &str) -> String {
    engine_words(ctx, form, &ctx.app.engine.failure(error.to_owned()))
}

/// [`engine_error`] for a failure already taken from the engine.
fn engine_words(ctx: &Ctx, form: &Form, fail: &crate::engine::Fail) -> String {
    if fail.text.contains("down tube is absent") {
        ctx.t("power.noDownTube")
    } else if fail.text.contains("requires a configured rear rack") {
        ctx.t("special.power.rackError")
    } else {
        super::localize_refusal_in(ctx.app, fail, Some(form)).1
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
fn limit(app: &BikeCraftApp, fail: &crate::engine::Fail) -> Option<String> {
    if fail.text.contains("behind the rear axle") {
        return Some(app.lang().t("longtail.error.deckBehind").to_owned());
    }
    fail.core.as_ref()?.as_ref()?;
    Some(super::localize_refusal(app, fail).1)
}

fn study_refusal(app: &BikeCraftApp, form: &Form, error: &str) -> String {
    // A rule with its data is worded where the panel shows it: keep the core's text.
    if matches!(app.engine.failure(error.to_owned()).core, Some(Some(_))) {
        return error.to_owned();
    }
    let shown = super::diagram::study_error(app.lang(), form, error);
    match limit(app, &app.engine.failure(error.to_owned())) {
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

fn edited_inputs(ctx: &Ctx, study: Study, edits: Vec<(&Field, Value)>) -> Value {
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
    // Not read without a battery: the project keeps its last good sizes, or the core's defaults.
    if study == Study::Power && inputs[CONFIG]["battery_mount"] == "none" {
        let saved = &study.stored(ctx.app)[CONFIG];
        if let Some(config) = inputs[CONFIG].as_object_mut() {
            for &(key, _) in POWER_BATTERY {
                match saved.get(key) {
                    Some(value) => config.insert(key.to_owned(), value.clone()),
                    None => config.remove(key),
                };
            }
        }
    }
    inputs
}

fn validate(draft: &Draft) -> Outcome {
    let Some(study) = Study::from_command(draft.cmd) else { return Ok(None) };
    let ctx = Ctx { lang: draft.app.lang(), units: draft.app.settings.units, app: draft.app, sel: draft.sel };
    let inputs = edited_inputs(&ctx, study, draft.edits.clone());
    preview(&ctx, study, &inputs).map_err(|error| engine_error(&ctx, draft.form, &error))?;
    Ok(None)
}

/// The sentence of a solve that was refused. A rule with its data is worded where the
/// panel shows it: keep the core's text.
fn refusal(ctx: &Ctx, study: Study, form: &Form, error: String) -> String {
    if study != Study::Power {
        study_refusal(ctx.app, form, &error)
    } else if matches!(ctx.app.engine.failure(error.clone()).core, Some(Some(_))) {
        error
    } else {
        engine_error(ctx, form, &error)
    }
}

pub(crate) fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == OPEN_ROAD && app.panel().is_some_and(|p| p.cmd == "tandem")
        && engine::geometry(&app.doc().document)["tandem_variant"].is_string()
    {
        let tandem = app.doc().id;
        app.new_from_starter("road");
        if app.doc().id != tandem {
            app.open_command("tandem");
        }
        return Ok(None);
    }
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
        // As typed: the edit can answer a refusal.
        let mut draft = panel.draft.clone();
        for (row, text) in typed {
            draft[row] = text;
        }
        app.typed(draft);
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
        let inputs = edited_inputs(&ctx, study, edits);
        preview(&ctx, study, &inputs).map(|solved| (solved, inputs)).map_err(|error| refusal(&ctx, study, &form, error))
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
                    broken = solve(&ctx, study, &inputs, &source, &next).err().map(|error| Box::new(app.engine.failure(error)));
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
            (false, true, Some(_)) => KEPT_BROKEN,
        };
        let kept = broken.filter(|_| said == KEPT_BROKEN);
        let why = kept.as_deref().and_then(|fail| kept_why(app, &form, fail));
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
        let mark = json!([applied_mark(app), said]);
        app.doc_mut().study_kept = kept;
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
    let mut form = build(&ctx, study);
    // Without a battery its boxes are not read, whatever is typed in them.
    if key == "battery_mount" && value == "none" {
        for field in form.fields.iter_mut().filter(|f| POWER_BATTERY.iter().any(|(key, _)| *key == f.key)) {
            field.enabled = false;
        }
    }
    let Some(field) = form.field(key) else { return Ok(None) };
    let mut edits = super::changed(app, &form, &panel.draft)?;
    edits.push((field, json!(value)));
    let inputs = edited_inputs(&ctx, study, edits);
    // Said as Apply says it, and the whole failure goes on to the panel: it marks the box
    // and words the sentence again when the late texts arrive.
    let checked = preview(&ctx, study, &inputs).map(|_| ()).map_err(|error| refusal(&ctx, study, &form, error));
    let fail = app.engine.taken(&checked);
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert(POWER_PREVIEW.into(), inputs.to_string());
        panel.sel.remove(ANSWERED);
    }
    app.reset_draft();
    app.engine.put_back(&fail);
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
    use super::{APPLY_PROJECT, NUMBERS, WINDOW_APPLY};
    use crate::app::BikeCraftApp;
    use crate::forms::componenti::deferred::{Status, MODULE};
    use crate::i18n::Lang;
    use crate::settings::{Settings, Units};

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

    /// The wizard's Long-tail applied with a deck and a geometry patch.
    fn longtail_applied(a: &mut BikeCraftApp, configuration: serde_json::Value, geometry: serde_json::Value) -> serde_json::Value {
        let payload = serde_json::json!({"document": example("longtail-wizard-project"), "configuration": configuration, "geometry": geometry});
        a.engine.operation("project.longtail.apply", payload).unwrap()
    }

    #[test]
    fn the_tyre_clearance_asked_for_is_enough_when_typed_back() {
        for (units, unit, minimum) in [(Units::Inches, 25.4, 10.0), (Units::Millimetres, 1.0, 10.0), (Units::Millimetres, 1.0, 10.04)] {
            let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { units, ..Settings::default() }, false);
            // Level: both wheels 406 with 50 tyres, so the gap is the deck top less 278 mm.
            let document = longtail_applied(
                &mut a,
                serde_json::json!({"deck_top_from_axle_mm": 310, "deck_thickness_mm": 25, "min_tire_clearance_mm": minimum}),
                serde_json::json!({"front_bsd": 406, "front_tire_height": 50, "rear_tire_height": 50}),
            );
            assert!(a.load(document, None, "opened", true));
            a.open_command("longtail");
            typed(&mut a, "deck_top_from_axle_mm", &(280.0 / unit).to_string());
            a.form_action(APPLY_PROJECT);
            let error = a.panel().unwrap().error.clone().expect("the tyre touches");
            let printed: f64 = error
                .split_whitespace()
                .filter_map(|word| word.replace(',', ".").parse().ok())
                .next_back()
                .unwrap_or_else(|| panic!("no number: {error}"));
            typed(&mut a, "deck_top_from_axle_mm", &((278.0 + printed * unit) / unit).to_string());
            a.form_action(APPLY_PROJECT);
            assert!(a.panel().is_none_or(|p| p.error.is_none()), "{units:?} {minimum}: {printed} was asked for: {error}");
        }
    }

    #[test]
    fn a_saved_study_still_calculates_after_its_numbers_go_to_the_frame() {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let mut document = longtail_applied(
            &mut a,
            serde_json::json!({"deck_top_from_axle_mm": 310, "deck_thickness_mm": 25, "min_tire_clearance_mm": 10}),
            serde_json::json!({"rear_tire_height": 50}),
        );
        // A hand-made strut to a point the deck's front corner would reach if raised to 700.
        let topology = &mut document["geometry"]["topology"];
        topology["joints"].as_array_mut().unwrap().push(serde_json::json!(
            {"id": "mine-top", "reference": "rear_axle", "position_mm": [515.0, 75.0, 687.5]}));
        topology["extra_tubes"].as_array_mut().unwrap().push(serde_json::json!(
            {"id": "mine", "start": {"tube": "joint:longtail-front-left", "fraction": 0.0},
             "end": {"tube": "joint:mine-top", "fraction": 0.0}, "diameter_mm": 16.0, "wall_mm": 1.0}));
        let mut configuration = document["geometry"]["longtail"].clone();
        configuration["deck_top_from_axle_mm"] = serde_json::json!(292.0);
        let study = serde_json::json!({"configuration": configuration, "geometry": {"rear_tire_height": 60.0}});
        document["studies"]["longtail"] = serde_json::json!({"source": "project", "project": study});
        assert!(a.load(document, None, "opened", true));
        a.open_command("longtail");
        assert!(current(&a), "it calculates before");
        typed(&mut a, "deck_top_from_axle_mm", "292");
        a.form_action(APPLY_PROJECT);
        assert!(a.panel().is_none_or(|p| p.error.is_none()), "{:?}", a.panel().map(|p| &p.error));
        a.close_panel();
        a.open_command("longtail");
        a.form_action(NUMBERS);
        a.form_action(WINDOW_APPLY);
        let error = a.panel().and_then(|p| p.error.clone());
        assert!(error.is_none(), "the saved study calculates after: {error:?}");
    }

    /// Level wheels and a 25 mm deck applied at 310: 280 leaves the tyre 2 mm.
    fn level_longtail(a: &mut BikeCraftApp) -> serde_json::Value {
        longtail_applied(
            a,
            serde_json::json!({"deck_top_from_axle_mm": 310, "deck_thickness_mm": 25, "min_tire_clearance_mm": 10}),
            serde_json::json!({"front_bsd": 406, "front_tire_height": 50, "rear_tire_height": 50}),
        )
    }

    fn refused(a: &BikeCraftApp) -> bool {
        a.panel().unwrap().error.is_some()
    }

    #[test]
    fn an_edit_that_can_answer_the_tyre_takes_its_refusal_away() {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let document = level_longtail(&mut a);
        for (field, value) in [("deck_thickness_mm", "15"), ("rear_tire_height", "30"), ("rear_bsd", "451"), ("min_tire_clearance_mm", "0")] {
            assert!(a.load(document.clone(), None, "opened", true));
            a.close_panel();
            a.open_command("longtail");
            typed(&mut a, "deck_top_from_axle_mm", "280");
            a.form_action(APPLY_PROJECT);
            assert!(refused(&a), "{field}");
            typed(&mut a, "deck_width_mm", "155");
            assert!(refused(&a), "the width answers nothing about the tyre");
            typed(&mut a, field, value);
            assert!(!refused(&a), "{field}");
            assert!(current(&a), "{field}");
        }
    }

    #[test]
    fn the_study_s_numbers_button_takes_the_tyre_refusal_away() {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let mut document = level_longtail(&mut a);
        let mut configuration = document["geometry"]["longtail"].clone();
        configuration["deck_top_from_axle_mm"] = serde_json::json!(330.0);
        document["studies"]["longtail"] = serde_json::json!({"source": "project", "project": {"configuration": configuration}});
        assert!(a.load(document, None, "opened", true));
        a.open_command("longtail");
        typed(&mut a, "rear_tire_height", "75");
        a.form_action(APPLY_PROJECT);
        assert!(refused(&a), "a 75 tyre touches the frame's 310 deck");
        a.form_action(NUMBERS);
        assert!(!refused(&a), "the study's 330 deck was filled in");
        assert!(current(&a));
    }

    #[test]
    fn the_reason_kept_with_a_study_is_worded_when_it_is_shown() {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let mut document = level_longtail(&mut a);
        let mut configuration = document["geometry"]["longtail"].clone();
        configuration["deck_thickness_mm"] = serde_json::json!(101.0);
        document["studies"]["longtail"] = serde_json::json!({"source": "project", "project": {"configuration": configuration}});
        assert!(a.load(document, None, "opened", true));
        a.open_command("longtail");
        let line = |a: &BikeCraftApp| a.form().unwrap().field("study.saved").unwrap().label.clone();
        MODULE.set(Status::Loading);
        typed(&mut a, "deck_width_mm", "171");
        a.form_action(APPLY_PROJECT);
        let kept = a.lang().t("diagram.studies.keptBroken");
        assert!(line(&a).starts_with(kept) && !line(&a).contains("100"), "{}", line(&a));
        MODULE.set(Status::Ready);
        assert!(line(&a).starts_with(kept) && line(&a).contains("100"), "the range arrives: {}", line(&a));
        let italian = line(&a);
        a.settings.lang = Lang::En;
        assert_ne!(line(&a), italian);
        assert!(line(&a).starts_with(a.lang().t("diagram.studies.keptBroken")) && line(&a).contains("100"), "{}", line(&a));
    }

    fn level_with_a_study(a: &mut BikeCraftApp) -> serde_json::Value {
        let mut document = level_longtail(a);
        let mut configuration = document["geometry"]["longtail"].clone();
        configuration["deck_top_from_axle_mm"] = serde_json::json!(330.0);
        document["studies"]["longtail"] = serde_json::json!({"source": "project", "project": {"configuration": configuration}});
        document
    }

    /// What a screen reader finds in the alert region after the next update.
    fn heard(a: &mut BikeCraftApp) -> String {
        crate::a11y::update(a, &egui::Context::default());
        a.announcements.heard().trim_end_matches('\u{200b}').to_owned()
    }

    #[test]
    fn an_answered_refusal_is_not_left_to_be_read() {
        for way in ["typing", "numbers", "undo", "row"] {
            let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
            let document = level_with_a_study(&mut a);
            assert!(a.load(document, None, "opened", true));
            a.open_command("longtail");
            if way == "undo" {
                typed(&mut a, "deck_width_mm", "160");
                a.form_action(APPLY_PROJECT);
                assert!(!refused(&a), "a step to take back");
                a.close_panel();
                a.open_command("longtail");
            }
            typed(&mut a, "rear_tire_height", "75");
            a.form_action(APPLY_PROJECT);
            assert!(refused(&a), "{way}");
            assert_eq!(Some(heard(&mut a)), a.panel().unwrap().error.clone(), "{way}: spoken");
            match way {
                "typing" => typed(&mut a, "rear_tire_height", "50"),
                "numbers" => a.form_action(NUMBERS),
                "undo" => a.run_command("undo", &egui::Context::default()),
                _ => a.form_select("rear_bsd", "451".to_owned()),
            }
            assert!(a.panel().is_none_or(|p| p.error.is_none()), "{way}: still shown");
            assert_eq!(heard(&mut a), "", "{way}");
        }
    }

    #[test]
    fn a_mounted_tyre_that_answers_the_deck_takes_the_refusal_away() {
        for (field, value) in [("tire_height_mm", "45"), ("rim_bsd_mm", "406"), ("tire_bsd_mm", "406")] {
            let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
            let mut document = example("albarda-custom-assembly");
            document["frame"] = level_longtail(&mut a);
            for side in ["front", "rear"] {
                for (key, mm) in [("rim_bsd_mm", 406.0), ("tire_bsd_mm", 406.0), ("tire_height_mm", 50.0)] {
                    document["wheels"][side][key] = serde_json::json!(mm);
                }
                if side == "rear" {
                    document["wheels"][side]["hub_old_mm"] = serde_json::json!(135.0);
                }
            }
            assert!(a.load(document, None, "opened", true), "{}", a.toasts.last().map_or(String::new(), |t| t.text.clone()));
            a.open_command("wheels");
            a.form_select("side", "rear".to_owned());
            typed(&mut a, "rim_bsd_mm", "451");
            typed(&mut a, "tire_bsd_mm", "451");
            assert!(!a.apply_panel(), "the tyre touches");
            typed(&mut a, field, value);
            assert!(!refused(&a), "{field}: {:?}", a.panel().unwrap().error);
        }
    }

    #[test]
    fn a_locked_frame_or_reach_is_said_in_every_language() {
        for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
            for (key, value, sentence) in
                [("frame_locked", serde_json::json!(true), "extraTube.locked"), ("locked_fields", serde_json::json!(["reach"]), "fit.locked")]
            {
                let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
                let mut document = level_longtail(&mut a);
                document["constraints"][key] = value;
                assert!(a.load(document, None, "opened", true));
                a.open_command("longtail");
                typed(&mut a, "reach", "470");
                a.form_action(APPLY_PROJECT);
                let said = a.panel().unwrap().error.clone().unwrap_or_default();
                assert_eq!(said, a.lang().t(sentence), "{lang:?} {key}");
            }
        }
    }

    #[test]
    fn a_study_the_new_frame_makes_impossible_is_kept_and_says_why() {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        let mut document = example("longtail-wizard-project");
        let mut configuration = document["geometry"]["longtail"].clone();
        // Behind the bottom bracket with 650 chainstays, ahead of it with 640.
        configuration["deck_front_from_axle_mm"] = serde_json::json!(642.0);
        let study = serde_json::json!({"configuration": configuration});
        document["studies"]["longtail"] = serde_json::json!({"source": "project", "project": study.clone()});
        assert!(a.load(document, None, "opened", true));
        a.open_command("longtail");
        typed(&mut a, "chainstay", "640");
        a.form_action(APPLY_PROJECT);
        assert!(a.panel().is_none_or(|p| p.error.is_none()), "{:?}", a.panel().map(|p| &p.error));
        assert_eq!(a.doc().document["geometry"]["chainstay"], 640.0);
        assert_eq!(a.doc().document["studies"]["longtail"]["project"]["configuration"]["deck_front_from_axle_mm"], 642.0);
        let kept = a.lang().t("diagram.studies.keptBroken");
        let line = a.form().unwrap().field("study.saved").unwrap().label.clone();
        assert!(line.starts_with(kept) && line.len() > kept.len() + 10, "{line}");
        // Asking for the study's numbers again says which of them cannot stand.
        a.close_panel();
        a.open_command("longtail");
        a.form_action(NUMBERS);
        a.form_action(WINDOW_APPLY);
        let said = a.panel().unwrap().error.clone().unwrap_or_default();
        assert!(said.starts_with("Inizio piano"), "{said}");
    }
}
