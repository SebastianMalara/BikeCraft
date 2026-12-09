//! Study controls and read-only reports, using the same operations as Studio.

use std::{cell::RefCell, rc::Rc};

use serde_json::{json, Map, Value};

use super::{no_action, no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::{app::BikeCraftApp, engine, form_ui::WINDOW_APPLY};

const APPLY_PROJECT: &str = "apply_project";
const SOURCE: &str = "study.source";
const PRESET: &str = "preset";
const PROJECT: &str = "project";
const CONFIG: &str = "configuration";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Study {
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

    fn source(self, ctx: &Ctx) -> String {
        if self == Self::Longtail {
            let frame = engine::geometry(&ctx.app.doc().document);
            ctx.sel(SOURCE, if frame["longtail"].is_object() { PROJECT } else { PRESET })
        } else {
            PROJECT.to_owned()
        }
    }

    fn input_key(self, ctx: &Ctx) -> String {
        format!("study.preview.{}", self.source(ctx))
    }

    fn inputs(self, ctx: &Ctx) -> Value {
        if let Some(inputs) = ctx.sel.get(&self.input_key(ctx)).and_then(|s| serde_json::from_str(s).ok()) {
            return inputs;
        }
        let doc = &ctx.app.doc().document;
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
        input
    }
}

pub const PANELS: &[Panel] = &[
    study_panel("long_john", |c| build(c, Study::LongJohn)),
    study_panel("longtail", |c| build(c, Study::Longtail)),
    study_panel("tandem", |c| build(c, Study::Tandem)),
    study_panel("power_unit", |c| build(c, Study::Power)),
    Panel { cmd: "beam", frame_lock: false, build: beam, apply: |_| Ok(None), instant: no_instant, action: no_action },
];

const fn study_panel(cmd: &'static str, build: fn(&Ctx) -> Form) -> Panel {
    Panel { cmd, frame_lock: false, build, apply: validate, instant: no_instant, action }
}

pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn beam(ctx: &Ctx) -> Form {
    // beam-study.js uses the self-hosted /api/beam-document solver. The
    // standalone native/wasm core has no equivalent operation.
    Form { window: true, notes: vec![ctx.t("study.beamUnavailable")], ..Form::default() }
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

/// The registry's write helper settles a returned document. Read-only operations
/// return the report itself, so use the same contract with the app's resources.
fn report(app: &BikeCraftApp, operation: &str, payload: Value) -> Result<Value, String> {
    let reply = bikecraft_core::execute(&json!({"contract_version":1, "operation":operation, "payload":payload}), app.engine.resources());
    if reply["ok"] == true {
        Ok(reply["result"].clone())
    } else {
        Err(reply["errors"][0]["message"].as_str().unwrap_or_else(|| app.lang().t("special.failure")).to_owned())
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
            return hit.preview.clone();
        }
        let preview = solve(ctx, study, inputs, &source).map(Rc::new);
        *cache = Some(CachedPreview {
            revision: revision.to_owned(),
            study,
            source,
            lang: ctx.lang,
            inputs: inputs.clone(),
            preview: preview.clone(),
        });
        preview
    })
}

fn solve(ctx: &Ctx, study: Study, inputs: &Value, source: &str) -> Result<Preview, String> {
    let app = ctx.app;
    let active = &app.doc().document;
    let mut payload = inputs.clone();
    let mut geometry = Map::new();
    if study == Study::Longtail {
        // longtail.js: start, geometryChanges and calculate run project.geometry
        // on the study copy, then ask project.longtail about that candidate.
        let frame = longtail_frame(app, source);
        let edited = payload.as_object_mut().expect("study inputs").remove("geometry").unwrap_or(Value::Null);
        let document = if edited.as_object().is_some_and(|m| !m.is_empty()) {
            let mut changes = edited;
            if let Some(height) = changes.get("rear_tire_height") {
                changes["rear_tire_width"] = height.clone();
            }
            app.engine.operation("project.geometry", json!({"document": frame, "changes": changes}))?
        } else {
            frame.clone()
        };
        for key in LONGTAIL_GEOMETRY.iter().map(|(key, _)| *key).chain(["front_bsd", "rear_bsd"]) {
            if let Some(value) = engine::geometry(&document).get(key) {
                geometry.insert(key.to_string(), value.clone());
            }
        }
        payload["document"] = document;
    } else {
        // bakfiets.js:calculate, tandem.js:calculate, power-unit.js:calculate.
        if study == Study::Tandem && engine::geometry(active)["tandem_variant"].is_string() {
            return Err(ctx.t("tandem.study.help"));
        }
        payload["document"] = active.clone();
    }
    let result = report(app, study.operation(), payload)?;
    Ok(Preview { result, geometry })
}

fn num(ctx: &Ctx, form: &mut Form, values: &Value, key: &str, label: &str, unit: Unit) {
    // Read-only study inputs use the study operation's limits, not the
    // geometry editor's limits (e.g. Longtail allows a 699 mm chainstay).
    form.push(Field::new(
        key,
        ctx.t(label),
        Kind::Number { unit, min: None, max: None },
        values[key].as_f64().map_or_else(String::new, |v| super::format(ctx.units, unit, if unit == Unit::Pct { v / 100.0 } else { v })),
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
    if let Err(error) = &solved {
        form.notes.push(error.clone());
        if study != Study::Longtail {
            return form;
        }
    }
    let result = solved.as_ref().ok().map(|p| &p.result);
    let config = result.map_or(&inputs[CONFIG], |value| &value[CONFIG]);
    match study {
        Study::LongJohn => {
            num(ctx, &mut form, &inputs, "handlebar_deg", "bakfiets.angle", Deg);
            numbers(ctx, &mut form, config, "special.bakfiets.", LONG_JOHN_LAYOUT);
        }
        Study::Longtail => numbers(ctx, &mut form, config, "longtail.field.", &LONGTAIL_DECK[..3]),
        Study::Tandem => numbers(ctx, &mut form, config, "special.tandem.", TANDEM_LAYOUT),
        Study::Power => {
            choice(
                ctx,
                &mut form,
                config,
                "kind",
                "power.kind",
                &[("mid_drive", "power.mid"), ("gearbox", "power.gearbox"), ("motor_gearbox", "power.motorGearbox")],
            );
            num(ctx, &mut form, config, "rotation_deg", "power.rotation", Deg);
        }
    }
    let doc = &ctx.app.doc().document;
    let frame_only = doc.get("assembly_version").is_none();
    let family_matches = study.family().is_some_and(|family| doc["special_frame"]["family"] == family);
    if let Some(result) = result {
        results(ctx, &mut form, study, result);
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
            form.heading(&ctx.t("bakfiets.details"));
            numbers(ctx, &mut form, config, "special.bakfiets.", LONG_JOHN_DETAILS);
        }
        Study::Longtail => {
            numbers(ctx, &mut form, config, "longtail.field.", &LONGTAIL_DECK[3..]);
            form.heading(&ctx.t("longtail.geometry"));
            let geo = match &solved {
                Ok(solved) => Value::Object(solved.geometry.clone()),
                Err(_) => engine::geometry(longtail_frame(ctx.app, &study.source(ctx))).clone(),
            };
            for key in ["front_bsd", "rear_bsd"] {
                let current = geo[key].as_f64().unwrap_or_default();
                let mut sizes = vec![406., 451., 507., 559., 584., 622.];
                if !sizes.contains(&current) {
                    sizes.push(current);
                }
                let options = sizes.into_iter().map(|mm| (mm.to_string(), ctx.mm(Some(mm)))).collect();
                form.push(ctx.choice(key, &format!("longtail.field.{key}"), options, &current.to_string()));
            }
            numbers(ctx, &mut form, &geo, "longtail.field.", LONGTAIL_GEOMETRY);
            form.heading(&ctx.t("longtail.load"));
            numbers(ctx, &mut form, config, "longtail.field.", LONGTAIL_LOAD);
        }
        Study::Tandem => {
            form.heading(&ctx.t("tandem.fit"));
            numbers(ctx, &mut form, config, "special.tandem.", TANDEM_FIT);
            form.heading(&ctx.t("tandem.chains"));
            numbers(ctx, &mut form, config, "special.tandem.", TANDEM_CHAINS);
        }
        Study::Power => {
            form.heading(&ctx.t("power.housing"));
            numbers(ctx, &mut form, config, "special.power-unit.", POWER_HOUSING);
            form.heading(&ctx.t("power.battery"));
            choice(
                ctx,
                &mut form,
                config,
                "battery_mount",
                "power.mount",
                &[
                    ("none", "power.none"),
                    ("downtube_inner", "power.inner"),
                    ("downtube_outer", "power.outer"),
                    ("rear_rack", "power.rack"),
                ],
            );
            numbers(ctx, &mut form, config, "special.power-unit.", POWER_BATTERY);
        }
    }
    form.push(Field::new(WINDOW_APPLY, ctx.t("apply"), Kind::Button, ""));
    form
}

fn result_table(ctx: &Ctx, form: &mut Form, key: &str, columns: &[&str], rows: Vec<Vec<String>>) {
    form.push(Field::new(key, ctx.t("results"), Kind::Table { columns: columns.iter().map(|k| ctx.t(k)).collect(), rows }, ""));
}

fn results(ctx: &Ctx, form: &mut Form, study: Study, result: &Value) {
    let mm = |v: &Value, digits: usize| {
        v.as_f64().map_or("—".to_owned(), |v| format!("{:.*} {}", digits, ctx.units.show(v), ctx.units.suffix()))
    };
    let angle = |v: &Value, digits: usize| {
        v.as_f64().map_or("—".to_owned(), |v| {
            let v = if v.abs() < 1e-9 { 0.0 } else { v };
            format!("{v:.digits$}°")
        })
    };
    let metric = |key: &str, value: String| vec![ctx.t(key), value];
    let rows = match study {
        Study::LongJohn => vec![
            metric("bakfiets.forkAngle", angle(&result["pose"]["fork_deg"], 1)),
            metric("bakfiets.rod", mm(&result["tie_rod_length_mm"], 1)),
            metric("bakfiets.wheelbase", mm(&result["neutral"]["wheelbase_ground_mm"], 1)),
            metric("study.state", ctx.t(&format!("special.bakfiets.{}", result["state"].as_str().unwrap_or_default()))),
        ],
        Study::Longtail => {
            let ground = &result["ground"];
            let deck = &result["deck"]["ground"];
            let checks = &result["checks"];
            let state = ctx.t(&format!("longtail.state.{}", checks["state"].as_str().unwrap_or_default()));
            let clearance = if checks["tire_deck_clearance_mm"].is_number() {
                format!("{} · {state}", mm(&checks["tire_deck_clearance_mm"], 1))
            } else {
                state
            };
            vec![
                metric("longtail.metric.wheelbase", mm(&ground["wheelbase_mm"], 1)),
                metric("longtail.metric.length", mm(&ground["overall_length_envelope_mm"], 1)),
                metric("longtail.metric.deckTop", mm(&deck["top_at_axle_mm"], 1)),
                metric("longtail.metric.overhang", mm(&deck["rear_overhang_mm"], 1)),
                metric("longtail.metric.bb", mm(&ground["bb_height_mm"], 1)),
                metric("longtail.metric.trail", mm(&ground["trail_mm"], 1)),
                metric("longtail.metric.pitch", angle(&ground["pitch_deg"], 2)),
                metric("longtail.metric.clearance", clearance),
            ]
        }
        Study::Tandem => {
            let circuit = |v: &Value| match v["state"].as_str() {
                Some("solved") => mm(&v["ideal_loop_length_mm"], 2),
                Some("misaligned") => ctx.app.lang().f(
                    "special.tandem.misaligned",
                    &[("value", &format!("{:.2}", v["chainline_offset_mm"].as_f64().unwrap_or_default().abs()))],
                ),
                _ => ctx.t("special.tandem.overlap"),
            };
            vec![
                metric("tandem.wheelbase", mm(&result["ground"]["wheelbase_mm"], 2)),
                metric("tandem.timing", circuit(&result["timing"])),
                metric("tandem.drive", circuit(&result["final_drive"])),
                metric("tandem.ratio", result["timing"]["speed_ratio"].as_f64().map_or("—".to_owned(), |v| format!("{v:.2}"))),
            ]
        }
        Study::Power => {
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
                let radial = pair["radial_offset_mm"].as_f64().map_or("—".to_owned(), |v| format!("{v:.2}"));
                let axial = pair["axial_offset_mm"].as_f64().map_or("—".to_owned(), |v| format!("{v:.2}"));
                rows.push(vec![label, lang.f("special.power.pointOffsets", &[("radial", &radial), ("axial", &axial)])]);
            }
            for (part, checks) in result["clearance"].as_object().into_iter().flatten() {
                for (target, row) in checks.as_object().into_iter().flatten() {
                    let part = ctx.t(&format!("special.power.{part}"));
                    let target = ctx.t(&format!("special.power.{target}"));
                    let label = lang.f("special.pair", &[("first", &part), ("second", &target)]);
                    let state = ctx.t(&format!("special.power.{}", row["status"].as_str().unwrap_or_default()));
                    let lower = row["lower_mm"].as_f64().map_or("—".to_owned(), |v| format!("{v:.2}"));
                    let upper = row["upper_mm"].as_f64().map_or("—".to_owned(), |v| format!("{v:.2}"));
                    rows.push(vec![label, lang.f("special.power.bounds", &[("state", &state), ("lower", &lower), ("upper", &upper)])]);
                }
            }
            rows
        }
    };
    result_table(ctx, form, "study.results", &["study.metric", "study.value"], rows);
}

fn edited_inputs(ctx: &Ctx, study: Study, edits: impl IntoIterator<Item = (String, Value)>) -> Result<Value, String> {
    let mut inputs = study.inputs(ctx);
    if study != Study::Longtail {
        let baseline = preview(ctx, study, &inputs)?;
        inputs[CONFIG] = baseline.result[CONFIG].clone();
    }
    for (key, mut value) in edits {
        if key == "handlebar_deg" {
            inputs[&key] = value;
        } else if study == Study::Longtail
            && (LONGTAIL_GEOMETRY.iter().any(|(field, _)| *field == key) || matches!(key.as_str(), "front_bsd" | "rear_bsd"))
        {
            if let Some(size) = value.as_str().and_then(|s| s.parse::<f64>().ok()) {
                value = json!(size);
            }
            inputs["geometry"][&key] = value;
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
            if study == Study::Longtail && value.is_null() && matches!(key.as_str(), "load_height_mm" | "load_width_mm") {
                inputs[CONFIG].as_object_mut().expect("study configuration").remove(&key);
            } else {
                inputs[CONFIG][&key] = value;
            }
        }
    }
    Ok(inputs)
}

fn validate(draft: &Draft) -> Outcome {
    let Some(study) = Study::from_command(draft.cmd) else { return Ok(None) };
    let ctx = Ctx { lang: draft.app.lang(), units: draft.app.settings.units, app: draft.app, sel: draft.sel };
    let inputs = edited_inputs(&ctx, study, draft.edits.iter().map(|(field, value)| (field.key.clone(), value.clone())))?;
    preview(&ctx, study, &inputs)?;
    Ok(None)
}

fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if !matches!(key, WINDOW_APPLY | APPLY_PROJECT) {
        return Ok(None);
    }
    let Some(panel) = app.panel() else { return Ok(None) };
    let Some(study) = Study::from_command(panel.cmd) else { return Ok(None) };
    let ctx = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &panel.sel };
    let form = build(&ctx, study);
    if !form.field(key).is_some_and(|field| field.enabled) {
        return Ok(None);
    }
    let mut edits = Vec::new();
    for (field, text) in form.fields.iter().zip(&panel.draft) {
        let text = text.trim();
        if field.behaviour != Behaviour::Draft || !field.enabled || text == field.value {
            continue;
        }
        let value = match &field.kind {
            Kind::Number { unit, .. } if !text.is_empty() => {
                let n = super::parse(ctx.units, *unit, text)
                    .ok_or_else(|| ctx.lang.f("field_invalid", &[("field", &field.label), ("text", text)]))?;
                json!(n)
            }
            Kind::Number { .. } => Value::Null,
            Kind::Choice(_) => json!(text),
            _ => continue,
        };
        edits.push((field.key.clone(), value));
    }
    let inputs = edited_inputs(&ctx, study, edits)?;
    let solved = preview(&ctx, study, &inputs)?;
    if key == APPLY_PROJECT {
        let next = apply_project(app, study, &solved)?;
        if study.family().is_some() {
            app.close_panel();
        }
        return Ok(Some(next));
    }
    let slot = study.input_key(&ctx);
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert(slot, inputs.to_string());
    }
    app.reset_draft();
    Ok(None)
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
