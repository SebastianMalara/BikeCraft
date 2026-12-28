//! Rider profile, posture, pedal fit and assisted fit.

use crate::i18n::Lang;
use std::{cell::Cell, cell::RefCell, collections::BTreeMap, rc::Rc};

use bikecraft_core::anthropometry::{self, BodyInputs, ReferenceGroup};
use serde_json::{Map, Value, json};

use super::{Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit, format, no_action, no_instant, parse};
use crate::app::BikeCraftApp;

pub mod assisted;

pub const PANELS: &[Panel] = &[
    Panel { cmd: "rider_profile", frame_lock: false, build: profile, apply: save_profile, instant: no_instant, action: profile_action },
    Panel { cmd: "posture", frame_lock: false, build: posture, apply: save_posture, instant: no_instant, action: posture_action },
    Panel { cmd: "shoes", frame_lock: false, build: shoes, apply: save_shoes, instant: no_instant, action: shoes_action },
    Panel { cmd: "assisted_fit", frame_lock: false, build: fit, apply: apply_fit, instant: no_instant, action: fit_action },
    Panel { cmd: "show_rider", frame_lock: false, build: visibility, apply: unchanged, instant: show_rider, action: no_action },
];

pub(crate) const BODY: [(&str, f64, f64); 5] =
    [("height_mm", 900., 2300.), ("inseam_mm", 450., 1100.), ("torso_mm", 350., 850.), ("arm_mm", 450., 950.), ("foot_mm", 150., 350.)];
const PROVENANCE: [(&str, &str); 3] = [
    ("self_measured", "riderProfile.provenance.self_measured"),
    ("assisted", "riderProfile.provenance.assisted"),
    ("fitter", "riderProfile.provenance.fitter"),
];
const POSTURE: [(&str, &str); 5] = [
    ("", "riderProfile.posture.none"),
    ("aero", "bikeWizard.posture.aero"),
    ("sport", "bikeWizard.posture.sport"),
    ("endurance", "bikeWizard.posture.endurance"),
    ("upright", "bikeWizard.posture.upright"),
];

pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let rider = &app.doc().document["rider"];
    let lang = app.lang();
    let height = rider["body_measurements"]["height_mm"].as_f64();
    let units = app.settings.units;
    let value = height.map_or_else(String::new, |v| format!("{} {}", units.format(v, lang), units.suffix()));
    vec![TreeGroup {
        icon: "user",
        label: lang.t("panel.rider").into(),
        rows: vec![
            TreeRow { label: lang.t("riderProfile.title").into(), value, cmd: "rider_profile", sel: vec![], eye: None },
            TreeRow { label: lang.t("cmd.posture").into(), value: String::new(), cmd: "posture", sel: vec![], eye: None },
            TreeRow { label: lang.t("rider.shoes").into(), value: String::new(), cmd: "shoes", sel: vec![], eye: None },
        ],
    }]
}

pub(super) fn choices(ctx: &Ctx, options: &[(&str, &str)]) -> Vec<(String, String)> {
    options.iter().map(|(value, label)| (value.to_string(), ctx.t(label))).collect()
}

pub(super) fn button(ctx: &Ctx, key: &str, label: &str) -> Field {
    Field::new(key, ctx.t(label), Kind::Button, "")
}

pub(super) fn table(ctx: &Ctx, key: &str, headers: &[&str], rows: Vec<Vec<String>>) -> Field {
    Field::new(key, "", Kind::Table { columns: headers.iter().map(|key| ctx.t(key)).collect(), rows }, "")
}

pub(super) fn unchanged(_: &Draft) -> Outcome {
    Ok(None)
}

pub(super) fn run_with_button(d: &Draft) -> Outcome {
    Err(d.app.lang().t("p4.runInputs").into())
}

/// Apply here only sends to Calculate, but a value the core refuses is said first.
fn apply_fit(d: &Draft) -> Outcome {
    let ctx = context(d.app);
    let measurements: Map<String, Value> =
        d.pairs().into_iter().filter_map(|(key, v)| Some((key.strip_prefix("measurement:")?.to_owned(), v))).collect();
    if !measurements.is_empty() {
        let payload = json!({"document":d.app.doc().document,"scheme":fit_scheme(&ctx)?["scheme"],"measurements":measurements});
        d.app.engine.query("project.fit", payload)?;
    }
    run_with_button(d)
}

type Report = Result<Rc<Value>, String>;
/// A result beside the whole of its failure.
type Kept = (Value, Report, Option<crate::engine::Fail>);

thread_local! {
    /// Set while [`aside`] runs: what is solved then is not kept.
    static ASIDE: Cell<bool> = const { Cell::new(false) };
    // Forms are built during layout. Keep the last result per named request,
    // including errors, so repeated frames never rerun a core study.
    static REPORTS: RefCell<BTreeMap<&'static str, Kept>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn cached(ctx: &Ctx, slot: &'static str, op: &str, params: Value) -> Report {
    let doc = &ctx.app.doc().document;
    REPORTS.with_borrow_mut(|reports| {
        let hit = reports.get(slot).filter(|entry| {
            entry.0["document"] == *doc
                && params.as_object().is_some_and(|p| {
                    entry.0.as_object().is_some_and(|cached| cached.len() == p.len() + 1)
                        && p.iter().all(|(key, value)| entry.0.get(key) == Some(value))
                })
        });
        if let Some(entry) = hit {
            ctx.app.engine.put_back(&entry.2);
            return entry.1.clone();
        }
        let mut payload = params;
        payload["document"] = doc.clone();
        let result = ctx.app.engine.query(op, payload.clone()).map(Rc::new);
        if !ASIDE.get() {
            let fail = ctx.app.engine.taken(&result);
            reports.insert(slot, (payload, result.clone(), fail));
        }
        result
    })
}

pub(crate) fn context(app: &BikeCraftApp) -> Ctx<'_> {
    Ctx { lang: app.lang(), units: app.settings.units, app, sel: &app.panel().expect("active form").sel }
}

/// The kept requests and what they gave, for a test that proves a look leaves them alone.
#[cfg(test)]
pub(crate) fn kept() -> String {
    REPORTS.with_borrow(|reports| reports.iter().map(|(slot, kept)| format!("{slot} {} {:?}", kept.0, kept.2)).collect())
}

/// Whether [`aside`] is running: the reports other modules keep, and export jobs, wait too.
pub(crate) fn asking() -> bool {
    ASIDE.get()
}

/// `ask` calls made only to find out something: the kept results are only read.
pub(crate) fn aside<T>(ask: impl FnOnce() -> T) -> T {
    ASIDE.set(true);
    let answer = ask();
    ASIDE.set(false);
    answer
}

pub(super) fn draft_values(app: &BikeCraftApp, form: &Form) -> Result<Map<String, Value>, String> {
    draft_values_with_focus(app, form).map_err(|(_, message)| message)
}

pub(super) fn draft_values_with_focus(app: &BikeCraftApp, form: &Form) -> Result<Map<String, Value>, (Option<usize>, String)> {
    let panel = app.panel().expect("active form");
    let mut out = Map::new();
    for (i, (field, text)) in form.fields.iter().zip(&panel.draft).enumerate() {
        if field.behaviour != Behaviour::Draft || !field.enabled {
            continue;
        }
        let text = text.trim();
        let value = match field.kind {
            Kind::Number { unit, .. } if !text.is_empty() => {
                let v = parse(app.settings.units, unit, text)
                    .ok_or_else(|| (Some(i), app.lang().f("field_invalid", &[("field", &field.label), ("text", text)])))?;
                json!(v)
            }
            Kind::Number { .. } => Value::Null,
            Kind::Choice(_) | Kind::Text => json!(text),
            Kind::Check => json!(text == "true"),
            _ => continue,
        };
        out.insert(field.key.clone(), value);
    }
    Ok(out)
}

pub(super) fn setting(ctx: &Ctx, key: &str) -> Value {
    ctx.sel.get(key).and_then(|v| serde_json::from_str(v).ok()).unwrap_or(Value::Null)
}

pub(super) fn store(app: &mut BikeCraftApp, key: &str, value: &Value) {
    app.panel_mut().expect("active form").sel.insert(key.into(), value.to_string());
    app.reset_draft();
}

// A saved or pending estimate becomes a measurement as soon as the rider edits it.
fn estimated_reading(lang: Lang, units: crate::settings::Units, saved: &Value, prefill: &Value, field: &Field, text: &str) -> bool {
    (text == field.value && saved.as_array().is_some_and(|keys| keys.iter().any(|k| k == &field.key)))
        || prefill[&field.key].as_f64().is_some_and(|v| text == units.format(v, lang))
}

fn profile(ctx: &Ctx) -> Form {
    let rider = &ctx.app.doc().document["rider"];
    let body = &rider["body_measurements"];
    let mut form = Form::default();
    let mut readings = Vec::new();
    let prefill = setting(ctx, "prefill_values");
    let marks = vec![
        ('A', [19. / 240., 79. / 210.]),
        ('B', [95. / 240., 150. / 210.]),
        ('C', [95. / 240., 68. / 210.]),
        ('D', [192. / 240., 19. / 210.]),
        ('E', [173. / 240., 184. / 210.]),
    ];
    let body_guide = Kind::Diagram { svg: include_str!("../../assets/rider-body.svg").into(), height: 208., marks };
    form.push(Field::new("body_guide", ctx.t("riderGuide.body"), body_guide, ""));
    for (letter, (key, _, _)) in ('A'..).zip(BODY) {
        let mut field = ctx
            .num(key, &format!("riderProfile.field.{key}"), Unit::Mm, body[key].as_f64())
            .letter(letter)
            .hint(ctx.t(&format!("riderProfile.method.{key}")));
        if key == "foot_mm" {
            field.hint.as_mut().unwrap().push_str(&format!(" {}", ctx.t("body.foot")));
        }
        let text = ctx.app.panel().and_then(|p| p.draft.get(form.fields.len())).map_or(field.value.as_str(), |v| v.trim());
        let value = parse(ctx.units, Unit::Mm, text);
        let mut line = format!("{letter}  {} · {}", field.label, ctx.mm(value));
        if value.is_some() {
            let estimated = estimated_reading(ctx.lang, ctx.units, &body["estimated_fields"], &prefill, &field, text);
            line.push_str(" · ");
            line.push_str(ctx.lang.t(if estimated { "riderGuide.estimate" } else { "library.basis.measured" }));
        }
        readings.push(line);
        form.push(field);
    }
    form.fields[0].hint = Some(readings.join("\n"));
    assisted::fields(ctx, &mut form, body);
    form.push(ctx.choice(
        "provenance",
        "riderProfile.provenance",
        choices(ctx, &PROVENANCE),
        body["provenance"].as_str().unwrap_or("self_measured"),
    ));
    form.push(ctx.choice(
        "posture_preference",
        "riderProfile.posture",
        choices(ctx, &POSTURE),
        rider["posture_preference"].as_str().unwrap_or(""),
    ));
    form.push(ctx.choice(
        "reference_group",
        "riderProfile.prefill.group",
        choices(
            ctx,
            &[
                ("", "riderProfile.prefill.groupNone"),
                ("female", "riderProfile.prefill.groupFemale"),
                ("male", "riderProfile.prefill.groupMale"),
            ],
        ),
        body["reference_group"].as_str().unwrap_or(""),
    ));
    form.push(ctx.check("replace_manual", "riderProfile.prefill.replaceAll", false));
    form.push(button(ctx, "prefill", "riderProfile.prefill.apply"));
    let has_links = form.fields.iter().enumerate().any(|(i, f)| {
        (BODY.iter().any(|(key, _, _)| f.key == *key) || matches!(f.key.as_str(), "thigh_mm" | "hip_height"))
            && !ctx.app.panel().and_then(|p| p.draft.get(i)).unwrap_or(&f.value).trim().is_empty()
    });
    form.push(button(ctx, "estimates", "body.apply").enabled(has_links));
    // The reusable rider profile file (Q128): save this rider, or load one into this project.
    form.push(button(ctx, "save_rider", "riderFile.save").enabled(rider.is_object()));
    form.push(button(ctx, "load_rider", "riderFile.load"));
    if ctx.app.doc().document["assembly_version"].is_null() {
        form.notes.push(ctx.t("riderProfile.frameNote"));
    }
    form
}

fn reference(v: &Value) -> Option<ReferenceGroup> {
    match v.as_str()? {
        "male" => Some(ReferenceGroup::Male),
        "female" => Some(ReferenceGroup::Female),
        _ => None,
    }
}

const AVATAR_DEFAULTS: [(&str, f64); 8] = [
    ("thigh_mm", 450.),
    ("shank_mm", 430.),
    ("torso_mm", 490.),
    ("upper_arm_mm", 310.),
    ("forearm_mm", 295.),
    ("nominal_foot_mm", 270.),
    ("nominal_heel_to_pedal_mm", 170.),
    ("ankle_above_sole_mm", 65.),
];

// rider-profile.js withProfile: preserve explicit and legacy avatar lengths,
// and derive the same ANSUR II estimates via the core's shared implementation.
pub(crate) fn with_profile(rider: &Value, body: Value, posture: Value, force: bool) -> Value {
    let mut config = rider.as_object().cloned().unwrap_or_else(|| Map::from_iter([("avatar_basis".into(), json!("example"))]));
    config.remove("body_measurements");
    config.remove("posture_preference");
    let basis = config.get("avatar_basis").and_then(Value::as_str);
    if force || matches!(basis, Some("example" | "profile_estimated")) {
        let inputs = BodyInputs {
            height_mm: body["height_mm"].as_f64(),
            inseam_mm: body["inseam_mm"].as_f64(),
            torso_mm: body["torso_mm"].as_f64(),
            arm_mm: body["arm_mm"].as_f64(),
            foot_mm: body["foot_mm"].as_f64(),
            reference_group: reference(&body["reference_group"]),
        };
        let estimate = anthropometry::estimate_with_legs(inputs, body["thigh_mm"].as_f64().zip(body["shank_mm"].as_f64()));
        let derived = !estimate.derived_fields.is_empty();
        if derived || basis == Some("profile_estimated") {
            let estimate = json!(estimate);
            for (key, default) in AVATAR_DEFAULTS {
                config.insert(key.into(), json!(estimate[key].as_f64().unwrap_or(default)));
            }
            config.insert("avatar_basis".into(), json!(if derived { "profile_estimated" } else { "example" }));
        }
    }
    if body.is_object() {
        config.insert("body_measurements".into(), body);
    }
    if posture.as_str().is_some_and(|p| !p.is_empty()) {
        config.insert("posture_preference".into(), posture);
    }
    Value::Object(config)
}

fn rider_edit(app: &BikeCraftApp, configuration: Value) -> Outcome {
    // studio.js bindRider/bindRiderProfile save.
    app.engine.operation("assembly.rider", json!({"document":app.doc().document,"configuration":configuration})).map(Some)
}

fn save_profile(d: &Draft) -> Outcome {
    if d.edits.iter().all(|(f, _)| f.key == "replace_manual") {
        return Ok(None);
    }
    let rider = &d.doc()["rider"];
    let previous = &rider["body_measurements"];
    let mut body = Map::new();
    let prefill: Value = d.sel.get("prefill_values").and_then(|v| serde_json::from_str(v).ok()).unwrap_or(Value::Null);
    let mut estimated = Vec::new();
    let same_height = prefill["stature"].as_f64().is_some_and(|height| {
        d.num("height_mm", Unit::Mm) == Some(height)
            || d.text("height_mm").is_some_and(|s| s == format(d.app.lang(), d.app.settings.units, Unit::Mm, height))
    });
    let prefilled_group =
        same_height && prefill["reference_group"].as_str().is_some_and(|g| d.text("reference_group").as_deref() == Some(g));
    for (key, lo, hi) in BODY {
        let draft = d.get(key).unwrap_or(&previous[key]);
        let from_prefill = prefilled_group
            && prefill[key]
                .as_f64()
                .is_some_and(|v| d.text(key).is_some_and(|s| s == format(d.app.lang(), d.app.settings.units, Unit::Mm, v)));
        let old_estimate = d.get(key).is_none()
            && d.get("height_mm").is_none()
            && d.get("reference_group").is_none()
            && previous["estimated_fields"].as_array().is_some_and(|fields| fields.iter().any(|f| f == key));
        if let Some(value) = if from_prefill { prefill[key].as_f64() } else { draft.as_f64() } {
            if !(lo..=hi).contains(&value) {
                let said = assisted::range(d.app.lang(), d.app.lang().t(&format!("riderProfile.field.{key}")), d.app.settings.units, lo, hi);
                return Err(d.field_error(key, said));
            }
            body.insert(key.into(), json!(value));
            if from_prefill || old_estimate {
                estimated.push(key);
            }
        }
    }
    let index = d.form.fields.iter().position(|f| f.key == assisted::FIRST).unwrap();
    assisted::write(d.draft[index..index + assisted::COUNT].try_into().unwrap(), previous, d.app.settings.units, d.app.lang(), &mut body)?;
    if !body.is_empty() {
        body.entry("protocol").or_insert_with(|| json!("bikecraft-body-v1"));
        body.insert("provenance".into(), json!(d.text("provenance").unwrap_or_default()));
        if let Some(group) = d.text("reference_group").filter(|s| !s.is_empty()) {
            body.insert("reference_group".into(), json!(group));
        }
        if !estimated.is_empty() {
            body.insert("prefill_method".into(), json!(anthropometry::PREFILL_METHOD));
            body.insert("estimated_fields".into(), json!(estimated));
        }
    }
    let body = if body.is_empty() { Value::Null } else { Value::Object(body) };
    rider_edit(d.app, with_profile(rider, body, json!(d.text("posture_preference")), false))
}

fn profile_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "save_rider" && app.panel_pending() && !app.apply_panel() {
        return Ok(None);
    }
    if key == "save_rider" {
        let rider = &app.doc().document["rider"];
        if rider.is_object() {
            let bytes = crate::rider_file::save(rider);
            crate::io::export_file(&crate::rider_file::file_name(&app.doc_name()), &bytes)?;
        }
        return Ok(None);
    }
    if key == "load_rider" {
        app.pick_rider_file();
        return Ok(None);
    }
    let rider = &app.doc().document["rider"];
    if key == "estimates" {
        let panel = app.panel().unwrap();
        let form = app.form().unwrap();
        let typed = super::apply(app, panel.cmd, &form, &panel.draft, &panel.sel)?;
        let rider = typed.as_ref().map_or(rider, |(doc, _)| &doc["rider"]);
        return rider_edit(app, with_profile(rider, rider["body_measurements"].clone(), rider["posture_preference"].clone(), true));
    }
    let form = profile(&context(app));
    let values = Value::Object(draft_values(app, &form)?);
    let (Some(height), Some(group)) = (values["height_mm"].as_f64(), reference(&values["reference_group"])) else {
        return Err(app.lang().t("riderProfile.prefill.needInputs").into());
    };
    let estimate = anthropometry::estimate_body_from_height(height, group).map_err(|e| e.message)?;
    let mut prefill = json!(estimate);
    let (lang, units) = (app.lang(), app.settings.units);
    let saved = rider["body_measurements"]["estimated_fields"].clone();
    let pending_estimates = setting(&context(app), "prefill_values");
    let replace = values["replace_manual"] == true;
    let panel = app.panel_mut().expect("active form");
    for (key, _, _) in BODY.into_iter().skip(1) {
        let i = form.fields.iter().position(|f| f.key == key).expect("body field");
        let previously_estimated = estimated_reading(lang, units, &saved, &pending_estimates, &form.fields[i], &panel.draft[i]);
        if replace || values[key].is_null() || previously_estimated {
            panel.draft[i] = format(lang, units, Unit::Mm, prefill[key].as_f64().expect("body estimate"));
        } else {
            prefill.as_object_mut().expect("body estimate").remove(key);
        }
    }
    // Stature is an input to prefill and is always an entered measurement.
    prefill["stature"] = prefill.as_object_mut().expect("body estimate").remove("height_mm").unwrap_or(Value::Null);
    panel.sel.insert("prefill_values".into(), prefill.to_string());
    panel.error = None;
    Ok(None)
}

const POSE_FIELDS: &[(&str, &str, Unit)] = &[
    ("torso_deg", "rider.torso", Unit::Deg),
    ("thigh_mm", "fit.axis.thigh_mm", Unit::Mm),
    ("shank_mm", "fit.axis.shank_mm", Unit::Mm),
    ("torso_mm", "fit.axis.torso_mm", Unit::Mm),
    ("upper_arm_mm", "fit.axis.upper_arm_mm", Unit::Mm),
    ("forearm_mm", "fit.axis.forearm_mm", Unit::Mm),
    ("hip_x_mm", "fit.axis.hip_x_mm", Unit::Mm),
    ("hip_z_mm", "fit.axis.hip_z_mm", Unit::Mm),
    ("ankle_from_heel_mm", "fit.axis.ankle_from_heel_mm", Unit::Mm),
    ("ankle_above_sole_mm", "fit.axis.ankle_above_sole_mm", Unit::Mm),
    ("nominal_foot_mm", "rider.nominal_foot_mm", Unit::Mm),
    ("nominal_heel_to_pedal_mm", "rider.nominal_heel_to_pedal_mm", Unit::Mm),
];
const PITCH: [(&str, &str, f64); 4] = [
    ("phase_a_deg", "rider.phase_a_deg", 90.),
    ("pitch_a_deg", "rider.pitch_a_deg", 10.),
    ("phase_b_deg", "rider.phase_b_deg", 270.),
    ("pitch_b_deg", "rider.pitch_b_deg", -10.),
];

/// The button that opens the setup panel for a missing prerequisite (E6).
const SETUP_BUTTON: &str = "open_setup";

/// The ribbon command that provides a missing rider prerequisite.
fn setup_command(part: &str) -> Option<&'static str> {
    match part {
        "drivetrain" => Some("drive_wizard"),
        "front_end" => Some("fork"),
        "seating" => Some("saddle"),
        _ => None,
    }
}

fn posture_report(ctx: &Ctx) -> Report {
    let phase = setting(ctx, "phase_deg");
    let mut args = json!({"include_frames":true});
    if phase.is_number() {
        args["phase_deg"] = phase;
    }
    cached(ctx, "posture", "project.rider", args)
}

fn localize_rider_error(app: &BikeCraftApp, error: String) -> String {
    // A refusal that names its limit is worded with the field (`localize_refusal`).
    if matches!(app.engine.failure(error.clone()).core, Some(Some(_))) {
        return error;
    }
    let lang = app.lang();
    let key = match error.as_str() {
        "Controlla misure del manichino, inclinazione del busto e riferimenti del piede." => "diagram.posture.err_config",
        "Scegli due fasi distinte da 0° a meno di 360°, con inclinazioni fra −45° e 45°." => "diagram.posture.err_foot_motion",
        "La caviglia supera la lunghezza di una scarpa montata." => "diagram.posture.err_ankle_shoe",
        "La fase deve essere fra 0° e 360°." => "diagram.posture.err_phase",
        "Shoe or cleat dimensions are out of bounds" => "diagram.shoes.err_bounds",
        "Axle reference must be between heel and toe" => "diagram.shoes.err_reference",
        _ => return error,
    };
    if lang.has(key) { lang.t(key).into() } else { error }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoseGapContact {
    Both,
    Bar,
    PedalRight,
    PedalLeft,
    PedalBoth,
}

impl PoseGapContact {
    pub(crate) fn state_key(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Bar => "bar",
            Self::PedalRight => "pedal-right",
            Self::PedalLeft => "pedal-left",
            Self::PedalBoth => "pedal",
        }
    }

    fn row_key(self) -> &'static str {
        match self {
            Self::Both => "diagram.posture.gap_row_both",
            Self::Bar => "diagram.posture.gap_row_bar",
            Self::PedalRight => "diagram.posture.gap_row_pedal_right",
            Self::PedalLeft => "diagram.posture.gap_row_pedal_left",
            Self::PedalBoth => "diagram.posture.gap_row_pedal",
        }
    }
}

pub(crate) fn posture_gap(preview: &Value) -> (PoseGapContact, Option<f64>) {
    let right = preview["pose"]["right"]["knee"]["reach_gap_mm"].as_f64();
    let left = preview["pose"]["left"]["knee"]["reach_gap_mm"].as_f64();
    let arm = preview["pose"]["arm"]["reach_gap_mm"].as_f64();
    let (r, l, a) = (right.unwrap_or(0.0), left.unwrap_or(0.0), arm.unwrap_or(0.0));
    let leg = r.max(l);
    let max_val = [right, left, arm].into_iter().flatten().reduce(f64::max);
    const EPS: f64 = 1e-6;
    if leg <= EPS && a <= EPS {
        return (PoseGapContact::Both, max_val);
    }
    if a > leg + EPS {
        return (PoseGapContact::Bar, arm);
    }
    if leg > a + EPS {
        if r > l + EPS {
            return (PoseGapContact::PedalRight, right);
        }
        if l > r + EPS {
            return (PoseGapContact::PedalLeft, left);
        }
        return (PoseGapContact::PedalBoth, right.or(left));
    }
    (PoseGapContact::Both, arm.or(right).or(left))
}

pub(crate) fn posture_gap_contact(app: &BikeCraftApp) -> PoseGapContact {
    let Some(panel) = app.panel() else {
        return PoseGapContact::Both;
    };
    let ctx = Ctx { lang: app.lang(), units: app.settings.units, app, sel: &panel.sel };
    let Ok(data) = posture_report(&ctx) else {
        return PoseGapContact::Both;
    };
    if data["status"] != "ready" {
        return PoseGapContact::Both;
    }
    let draft = setting(&ctx, "pose_preview");
    let preview = if draft["revision"] == app.doc().history.revision() {
        cached(&ctx, "posture_preview", "project.rider", draft["params"].clone()).unwrap_or_else(|_| data.clone())
    } else {
        data
    };
    posture_gap(&preview).0
}

fn posture(ctx: &Ctx) -> Form {
    let mut form = Form { window: true, ..Form::default() };
    let data = match posture_report(ctx) {
        Ok(data) => data,
        Err(error) => {
            form.notes.push(localize_rider_error(ctx.app, error));
            return form;
        }
    };
    if data["status"] != "ready" {
        let missing: Vec<&str> = data["missing"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let parts = missing.iter().map(|part| ctx.t(&format!("rider.part.{part}"))).collect::<Vec<_>>().join(", ");
        form.notes.push(ctx.lang.f("rider.missing", &[("parts", &parts)]));
        // One setup command for the first missing part, so the rider can fix it
        // without leaving the panel to find the right ribbon command.
        if let Some(cmd) = missing.first().and_then(|part| setup_command(part)) {
            let label = ctx.lang.f("cad.open", &[("panel", &ctx.t(&format!("cmd.{cmd}")))]);
            form.push(Field::new(SETUP_BUTTON, label, Kind::Button, ""));
        }
        return form;
    }
    form.diagram = Some("posture");
    let config = &data["configuration"];
    let draft = setting(ctx, "pose_preview");
    let preview = if draft["revision"] == ctx.app.doc().history.revision() {
        cached(ctx, "posture_preview", "project.rider", draft["params"].clone()).unwrap_or_else(|_| data.clone())
    } else {
        data.clone()
    };
    form.push(ctx.num("phase_deg", "rider.phase", Unit::Deg, data["phase_deg"].as_f64()).letter('A'));
    form.push(button(ctx, "phase", "p4.calculatePose"));
    let angle = |n: &Value| n.as_f64().map_or_else(|| "—".into(), |v| format!("{}°", ctx.lang.number(v, 1)));
    let rows: Vec<Vec<String>> = [
        ("rider.kneeRight", &preview["pose"]["right"]["knee"]),
        ("rider.kneeLeft", &preview["pose"]["left"]["knee"]),
        ("rider.elbow", &preview["pose"]["arm"]),
    ]
    .into_iter()
    .map(|(label, joint)| {
        let value = if joint["angle_deg"].is_number() {
            angle(&joint["angle_deg"])
        } else {
            ctx.t(&format!("rider.diagnosis.{}", joint["status"].as_str().unwrap_or("unreachable")))
        };
        vec![ctx.t(label), value, ctx.mm(joint["reach_gap_mm"].as_f64())]
    })
    .collect();
    let (gap_contact, max_gap) = posture_gap(&preview);
    let knee_label = if ctx.lang.has("diagram.posture.knee_row") {
        ctx.t("diagram.posture.knee_row")
    } else {
        format!("{} / {}", ctx.t("rider.kneeRight"), ctx.t("rider.kneeLeft"))
    };
    let gap_label = if ctx.lang.has(gap_contact.row_key()) { ctx.t(gap_contact.row_key()) } else { ctx.t("p4.gap") };
    let knee_value = format!("{} / {}", rows[0][1], rows[1][1]);
    let elbow_value = rows[2][1].clone();
    form.push(table(ctx, "pose", &["p4.measure", "p4.angle", "p4.gap"], rows));
    form.push(Field::new("pose_knee", knee_label, Kind::Info, knee_value).letter('R'));
    form.push(Field::new("pose_elbow", ctx.t("rider.elbow"), Kind::Info, elbow_value).letter('S'));
    form.push(Field::new("pose_gap", gap_label, Kind::Info, ctx.mm(max_gap)).letter('T'));
    let cycle = &preview["cycle"];
    if let Some(frames) = cycle["frames"].as_array() {
        let mut series = Vec::new();
        // Keep gaps in an unreachable cycle. Never join separate reachable arcs.
        for side in ["right", "left"] {
            let path = |f: &Value| {
                let p = &f[side]["knee"]["joint_xz_mm"];
                Some([p[0].as_f64()?, p[1].as_f64()?])
            };
            for arc in frames.split(|f| path(f).is_none()).filter(|arc| !arc.is_empty()) {
                series.push((
                    ctx.t(if side == "right" { "rider.kneeRight" } else { "rider.kneeLeft" }),
                    arc.iter().filter_map(path).collect(),
                ));
            }
        }
        form.push(Field::new("knee_path", ctx.t("body.path"), Kind::Plot { x: "X (mm)".into(), y: "Z (mm)".into(), series }, ""));
    }
    let range = |side: &str| {
        let value = &cycle[side]["knee_range_deg"];
        let range = if value.is_array() { format!("{}–{}", angle(&value[0]), angle(&value[1])) } else { ctx.t("rider.unreachable") };
        let missed = cycle[side]["unreachable_samples"].as_u64().unwrap_or(0);
        if missed == 0 {
            return range;
        }
        let count = ctx.lang.f("rider.samples", &[("missed", &missed.to_string()), ("total", &cycle["samples_per_leg"].to_string())]);
        format!("{range} · {count}")
    };
    form.notes
        .push(ctx.lang.f("rider.cycle", &[("step", &angle(&cycle["step_deg"])), ("right", &range("right")), ("left", &range("left"))]));
    if ["left", "right"].iter().any(|side| preview["pose"][*side]["foot_basis"] == "nominal_foot") {
        form.notes.push(ctx.t("rider.nominal"));
    }
    let mut letters = 'B'..='Z';
    for &(key, label, unit) in POSE_FIELDS {
        let mut field = ctx.num(key, label, unit, config[key].as_f64()).letter(letters.next().expect("posture letter"));
        let source = &data["avatar_source"];
        if source["basis"] == "profile_estimated" && AVATAR_DEFAULTS.iter().any(|(k, _)| *k == key) {
            field.hint = Some(match source["derived_fields"][key].as_str() {
                Some("thigh_mm" | "shank_mm") => ctx.t("library.basis.measured"),
                Some(input) => format!("{} · {}", ctx.t("riderGuide.estimate"), ctx.t(&format!("riderProfile.field.{input}"))),
                None => ctx.t("body.example"),
            });
        }
        form.push(field);
    }
    // Varia is a selector: toggling it rebuilds the form so the four dependent
    // phase/tilt inputs enable and disable with it, keeping their typed drafts.
    let saved_vary = config["foot_motion"].is_object();
    let vary = ctx.sel("vary_pitch", if saved_vary { "true" } else { "false" }) == "true";
    form.push(ctx.check("vary_pitch", "rider.pitch", vary).behaviour(Behaviour::Selector));
    for (key, label, default) in PITCH {
        let mut field =
            ctx.num(key, label, Unit::Deg, config["foot_motion"][key].as_f64().or(Some(default))).letter(letters.next().expect("pitch letter"));
        if !vary {
            field.enabled = false;
            field.hint = Some(ctx.t("rider.pitchNeedsVaria"));
        }
        form.push(field);
    }
    form.push(button(ctx, "remove", "rider.remove").enabled(data["saved"] == true));
    form
}

// rider.js schedule: the pose receives avatar fields and phase only.
fn pose_inputs(data: &Value, get: impl Fn(&str) -> Option<Value>) -> Value {
    let current = &data["configuration"];
    let mut config = Map::new();
    for &(key, _, _) in POSE_FIELDS {
        config.insert(key.into(), get(key).unwrap_or_else(|| current[key].clone()));
    }
    let varying = get("vary_pitch").and_then(|v| v.as_bool()).unwrap_or(current["foot_motion"].is_object());
    let motion = if varying {
        let fields: Map<String, Value> = PITCH
            .into_iter()
            .map(|(key, _, default)| {
                (key.into(), get(key).unwrap_or_else(|| current["foot_motion"].get(key).cloned().unwrap_or(json!(default))))
            })
            .collect();
        Value::Object(fields)
    } else {
        Value::Null
    };
    config.insert("foot_motion".into(), motion);
    json!({"configuration":config,"include_frames":true,"phase_deg":get("phase_deg").unwrap_or_else(||data["phase_deg"].clone())})
}

fn save_posture(d: &Draft) -> Outcome {
    let ctx = Ctx { lang: d.app.lang(), units: d.app.settings.units, app: d.app, sel: d.sel };
    if d.edits.iter().all(|(f, _)| f.key == "phase_deg") {
        // Only Calculate pose uses it: a refused phase is still said first.
        let data = posture_report(&ctx).map_err(|e| localize_rider_error(d.app, e))?;
        let args = pose_inputs(&data, |key| d.get(key).cloned());
        cached(&ctx, "posture_preview", "project.rider", args).map_err(|e| localize_rider_error(d.app, e))?;
        return run_with_button(d);
    }
    let data = posture_report(&ctx).map_err(|e| localize_rider_error(d.app, e))?;
    let saved_vary = data["configuration"]["foot_motion"].is_object();
    let args = pose_inputs(&data, |key| {
        if key == "vary_pitch" {
            let on = d.sel.get("vary_pitch").map_or(saved_vary, |v| v == "true");
            Some(Value::Bool(on))
        } else {
            d.get(key).cloned()
        }
    });
    let avatar_changed = AVATAR_DEFAULTS[..5].iter().any(|(axis, _)| data["configuration"][*axis] != args["configuration"][*axis]);
    // studio.js save: use the normalized configuration, then attach profile
    // metadata with the same rider-profile.js withAvatar semantics.
    let mut next =
        cached(&ctx, "posture_preview", "project.rider", args).map_err(|e| localize_rider_error(d.app, e))?["configuration"].clone();
    let rider = &d.doc()["rider"];
    if avatar_changed {
        next["avatar_basis"] = json!("entered");
    } else if rider.is_null() {
        next["avatar_basis"] = json!("example");
    } else if let Some(basis) = rider.get("avatar_basis") {
        next["avatar_basis"] = basis.clone();
    }
    for key in ["body_measurements", "posture_preference"] {
        if let Some(value) = rider.get(key) {
            next[key] = value.clone();
        }
    }
    rider_edit(d.app, next)
}

fn posture_action(app: &mut BikeCraftApp, action: &str) -> Outcome {
    let rider = &app.doc().document["rider"];
    if action == SETUP_BUTTON {
        // Open the setup panel for the first missing prerequisite.
        let ctx = context(app);
        if let Ok(data) = posture_report(&ctx) {
            if let Some(cmd) = data["missing"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(setup_command) {
                app.open_command(cmd);
            }
        }
        return Ok(None);
    }
    if action == "remove" {
        // rider-profile.js withAvatar(null) retains the saved body profile.
        let config = if rider["body_measurements"].is_object() || rider["posture_preference"].is_string() {
            with_profile(&Value::Null, rider["body_measurements"].clone(), rider["posture_preference"].clone(), false)
        } else {
            Value::Null
        };
        return rider_edit(app, config);
    }
    let ctx = context(app);
    let form = posture(&ctx);
    let mut values = draft_values(app, &form)?;
    let panel = app.panel().expect("active form");
    for (field, draft) in form.fields.iter().zip(&panel.draft) {
        if field.value == draft.trim() {
            values.remove(&field.key);
        }
    }
    let report = posture_report(&ctx).map_err(|e| localize_rider_error(app, e))?;
    let saved_vary = report["configuration"]["foot_motion"].is_object();
    let sel_vary = panel.sel.get("vary_pitch").map_or(saved_vary, |v| v == "true");
    let args = pose_inputs(report.as_ref(), |key| if key == "vary_pitch" { Some(Value::Bool(sel_vary)) } else { values.get(key).cloned() });
    let result = cached(&ctx, "posture_preview", "project.rider", args.clone()).map_err(|e| localize_rider_error(app, e))?;
    // Change the view's phase and pose while retaining unsaved avatar edits.
    let i = form.fields.iter().position(|f| f.key == "phase_deg").expect("phase");
    let (lang, units) = (app.lang(), app.settings.units);
    let phase = &result["phase_deg"];
    let preview = json!({"params":args,"revision":app.doc().history.revision()});
    let panel = app.panel_mut().expect("active form");
    panel.sel.insert("phase_deg".into(), phase.to_string());
    panel.sel.insert("pose_preview".into(), preview.to_string());
    panel.draft[i] = format(lang, units, Unit::Deg, phase.as_f64().expect("phase"));
    panel.error = None;
    Ok(None)
}

const SHOE: &[(&str, &str, Unit, f64)] = &[
    ("fore_aft_mm", "p4.shoeDistance", Unit::Mm, 95.),
    ("lateral_offset_mm", "shoe.lateral", Unit::Mm, 0.),
    ("cleat_stack_mm", "shoe.cleatStack", Unit::Mm, 6.),
    ("length_mm", "shoe.length", Unit::Mm, 270.),
    ("width_mm", "shoe.width", Unit::Mm, 100.),
    ("height_mm", "shoe.height", Unit::Mm, 48.),
    ("pitch_deg", "shoe.pitch", Unit::Deg, 0.),
    ("yaw_deg", "shoe.yaw", Unit::Deg, 0.),
    ("cleat_length_mm", "shoe.cleatLength", Unit::Mm, 35.),
    ("cleat_width_mm", "shoe.cleatWidth", Unit::Mm, 35.),
];

/// Keep `fore_aft_mm` consistent with the physical pedal axle as soon as the user
/// switches `fore_aft_reference` between toe and heel in the UI draft.
pub fn on_shoe_reference_change(app: &mut BikeCraftApp, form: &Form, old_ref: &str, new_ref: &str) {
    if old_ref == new_ref || !matches!(new_ref, "toe" | "heel") {
        return;
    }
    let (Some(len_i), Some(dist_i)) =
        (form.fields.iter().position(|f| f.key == "length_mm"), form.fields.iter().position(|f| f.key == "fore_aft_mm"))
    else {
        return;
    };
    let (lang, units) = (app.lang(), app.settings.units);
    let Some(panel) = app.panel_mut() else { return };
    if panel.draft.len() != form.fields.len() {
        return;
    }
    if let (Some(length), Some(distance)) = (parse(units, Unit::Mm, &panel.draft[len_i]), parse(units, Unit::Mm, &panel.draft[dist_i])) {
        panel.draft[dist_i] = format(lang, units, Unit::Mm, length - distance);
        panel.sel.insert("fore_aft_ref_synced".into(), new_ref.to_owned());
    }
}

fn shoes(ctx: &Ctx) -> Form {
    let mut form = Form::default();
    let drive = &ctx.app.doc().document["drivetrain"];
    if drive.is_null() {
        form.notes.push(ctx.t("rider.shoesSetup"));
        let label = ctx.lang.f("cad.open", &[("panel", &ctx.t("cmd.drive_wizard"))]);
        form.push(Field::new(SETUP_BUTTON, label, Kind::Button, ""));
        return form;
    }
    let side = ctx.sel("side", "left");
    let shoe = &drive["pedal_fit"][side.as_str()];
    form.push(
        ctx.choice("side", "riderProfile.field.foot_mm", choices(ctx, &[("left", "drive.leftShoe"), ("right", "drive.rightShoe")]), &side)
            .behaviour(Behaviour::Selector),
    );
    let saved = shoe["mounting"].as_str().unwrap_or("none");
    let mounting = ctx.app.panel().and_then(|p| p.draft.get(form.fields.len())).map_or(saved, String::as_str);
    form.push(ctx.choice(
        "mounting",
        "p4.shoeMounting",
        choices(ctx, &[("none", "drive.noShoe"), ("platform", "drive.platform"), ("clipless", "drive.clipless")]),
        saved,
    ));
    let clipless = mounting == "clipless";
    let fitted = mounting != "none";
    if fitted {
        form.diagram = Some(if clipless { "shoes-clipless" } else { "shoes-platform" });
    }
    let saved_ref = shoe["fore_aft_reference"].as_str().unwrap_or("toe");
    let ref_index = form.fields.len();
    let active_ref = ctx.app.panel().and_then(|p| p.draft.get(ref_index)).map_or(saved_ref, String::as_str);
    let mut ref_field =
        ctx.choice("fore_aft_reference", "drive.reference", choices(ctx, &[("toe", "drive.toe"), ("heel", "drive.heel")]), saved_ref);
    if !fitted {
        ref_field.kind = Kind::Hidden;
    }
    form.push(ref_field);
    let mut letters = 'A'..='Z';
    for &(key, label, unit, value) in SHOE {
        let mut field = ctx.num(key, label, unit, shoe[key].as_f64().or(Some(value)));
        if key == "fore_aft_mm" {
            let ref_tag = ctx.t(if active_ref == "heel" { "drive.heel" } else { "drive.toe" });
            field.label = format!("{} · {ref_tag}", field.label);
        }
        // Keep draft indices stable across none / platform / clipless transitions.
        if !fitted || (!clipless && key.starts_with("cleat_")) {
            field.kind = Kind::Hidden;
            form.push(field);
        } else {
            form.push(field.letter(letters.next().expect("shoe letter")));
        }
    }
    if fitted {
        let title = ctx.t(if clipless { "riderGuide.shoes" } else { "riderGuide.platform" });
        let (readings, stance) = shoe_readings(ctx, &form, &side, shoe, clipless);
        form.push(Field::new("shoe_guide", title.clone(), Kind::Info, "").hint(readings));
        let stance_label = if ctx.lang.has("diagram.shoes.stance_row") { ctx.t("diagram.shoes.stance_row") } else { title };
        form.push(Field::new("stance_width_mm", stance_label, Kind::Info, ctx.mm(stance)).letter(letters.next().expect("stance letter")));
    } else {
        let hint = format!("{} / {}", ctx.t("drive.platform"), ctx.t("drive.clipless"));
        form.push(Field::new("shoe_guide", ctx.t("drive.noShoe"), Kind::Info, "").hint(hint));
        form.push(Field::new("stance_width_mm", "", Kind::Hidden, ""));
    }
    form
}

fn shoe_readings(ctx: &Ctx, form: &Form, side: &str, shoe: &Value, clipless: bool) -> (String, Option<f64>) {
    let draft = |key: &str| {
        let (i, field) = form.fields.iter().enumerate().find(|(_, f)| f.key == key).expect("shoe field");
        let text = ctx.app.panel().and_then(|p| p.draft.get(i)).map_or(field.value.as_str(), |v| v.trim());
        (text, text != field.value)
    };
    let mm = |key: &str| {
        let (text, changed) = draft(key);
        if changed {
            parse(ctx.units, Unit::Mm, text)
        } else {
            // save_shoes keeps the original millimetres, even when inches round.
            shoe[key].as_f64().or_else(|| SHOE.iter().find(|f| f.0 == key).map(|f| f.3))
        }
    };
    let draft_ref = draft("fore_aft_reference").0;
    let synced = ctx.sel.get("fore_aft_ref_synced").map(String::as_str) == Some(draft_ref);
    // When the UI converted the distance on toggle (or the user typed a new distance),
    // read against the active reference; otherwise keep the saved datum until Apply.
    let heel = if synced || draft("fore_aft_mm").1 { draft_ref == "heel" } else { shoe["fore_aft_reference"] == "heel" };
    let distance = mm("fore_aft_mm");
    let rest = mm("length_mm").zip(distance).map(|(len, d)| len - d);
    let (toe, heel) = if heel { (rest, distance) } else { (distance, rest) };
    let stack = if clipless { ctx.lang.f("riderGuide.stack", &[("stack", &ctx.mm(mm("cleat_stack_mm")))]) + "\n" } else { String::new() };
    let offset = mm("lateral_offset_mm");
    // pedal_fit::resolve places each axle at half Q plus half pedal width plus that foot's outward offset.
    let params = &ctx.scene()["drivetrain"]["parameters"];
    let other = if side == "left" { "right" } else { "left" };
    let stance = offset.and_then(|v| {
        let opposite = params["pedal_fit"][other]["lateral_offset_mm"].as_f64()?;
        Some(params["q_factor_mm"].as_f64()? + params["pedal_width_mm"].as_f64()? + opposite + v)
    });
    (
        ctx.lang.f(
            "riderGuide.contact",
            &[("toe", &ctx.mm(toe)), ("heel", &ctx.mm(heel)), ("offset", &ctx.mm(offset)), ("stack", &stack), ("stance", &ctx.mm(stance))],
        ),
        stance,
    )
}

fn shoes_action(app: &mut BikeCraftApp, action: &str) -> Outcome {
    if action == SETUP_BUTTON {
        app.open_command("drive_wizard");
    }
    Ok(None)
}

fn save_shoes(d: &Draft) -> Outcome {
    let side = d.sel("side", "left");
    let current = &d.doc()["drivetrain"]["pedal_fit"];
    let existing = &current[side.as_str()];
    let mounting = d.text("mounting").unwrap_or_default();
    let mut feet = json!({"left":current["left"],"right":current["right"]});
    if mounting == "none" {
        if existing.is_null() {
            return Ok(None);
        }
        feet[side] = Value::Null;
    } else {
        let reference = d.text("fore_aft_reference").unwrap_or_default();
        let mut next = json!({"mounting":mounting,"fore_aft_reference":reference});
        for &(key, _, _, default) in SHOE {
            let previous = existing[key].as_f64().unwrap_or(default);
            next[key] = if mounting != "clipless" && key.starts_with("cleat_") {
                json!(previous)
            } else {
                d.get(key).cloned().unwrap_or_else(|| json!(previous))
            };
        }
        // Keep the physical axle position if only the datum changed without a live
        // UI conversion (programmatic edits); when synced in the UI, `fore_aft_mm`
        // is already expressed in `reference`.
        let synced = d.sel.get("fore_aft_ref_synced").map(String::as_str) == Some(reference.as_str());
        if !synced && d.get("fore_aft_reference").is_some() && d.get("fore_aft_mm").is_none() {
            if let (Some(length), Some(distance)) = (next["length_mm"].as_f64(), next["fore_aft_mm"].as_f64()) {
                next["fore_aft_mm"] = json!(length - distance);
            }
        }
        feet[side] = next;
    }
    let pedal_fit = if feet["left"].is_null() && feet["right"].is_null() { Value::Null } else { feet };
    // pedal-fit.js changes → studio.js drivetrainDraft / previewPayload.
    d.engine()
        .geometry_edit(
            d.doc(),
            d.scene(),
            &[],
            d.app.reference_frame,
            Map::from_iter([("drivetrain_changes".into(), json!({"pedal_fit":pedal_fit}))]),
        )
        .map_err(|e| shoe_refusal(d, localize_rider_error(d.app, e)))
        .map(Some)
}

/// The box a shoe sentence is about: the axle's own, or the only measure changed.
fn shoe_refusal(d: &Draft, said: String) -> String {
    if said == d.app.lang().t("diagram.shoes.err_reference") {
        return d.field_error("fore_aft_mm", said);
    }
    let mut measures = d.edits.iter().filter(|(f, _)| SHOE.iter().any(|row| row.0 == f.key));
    match (measures.next(), measures.next()) {
        (Some((f, _)), None) => d.field_error(&f.key, said),
        _ => said,
    }
}

fn visibility(ctx: &Ctx) -> Form {
    let mut form = Form { read_only: true, ..Form::default() };
    form.push(
        ctx.check("show_rider", "riderProfile.drawing.showLayer", ctx.app.settings.flags.get("show_rider").copied().unwrap_or(false))
            .behaviour(Behaviour::Instant),
    );
    form
}

fn show_rider(app: &mut BikeCraftApp, _: &str, value: &str) -> Outcome {
    app.settings.flags.insert("show_rider".into(), value == "true");
    Ok(None)
}

fn fit_scheme(ctx: &Ctx) -> Report {
    let custom = setting(ctx, "scheme");
    let args = match ctx.sel("mode", "bike").as_str() {
        "rider" => json!({"scheme":"rider-direct"}),
        "custom" if custom.is_object() => json!({"scheme":custom}),
        _ => json!({}),
    };
    cached(ctx, "fit_scheme", "project.fit", args)
}

fn fit_reason(ctx: &Ctx, reason: &str) -> String {
    let key = match reason {
        "Mancano le misure richieste." => "fit.required",
        "La formula produce una quota fuori intervallo." => "fit.outOfRange",
        "Aggiungi Sella e reggisella al progetto." => "fit.needsSeat",
        "Aggiungi Forcella e cockpit al progetto." => "fit.needsCockpit",
        "Aggiungi Trasmissione al progetto." => "fit.needsDrive",
        "Il progetto non raggiunge la quota indicata." => "fit.unreached",
        _ if reason.starts_with("Locked geometry fields cannot change:") => "fit.locked",
        _ => return reason.into(),
    };
    ctx.t(key)
}

fn fit(ctx: &Ctx) -> Form {
    let mut form = Form { window: true, transient_draft: true, ..Form::default() };
    let mode = ctx.sel("mode", "bike");
    form.push(
        ctx.choice(
            "mode",
            "p4.fitScheme",
            choices(ctx, &[("bike", "fit.referenceName"), ("rider", "fit.riderName"), ("custom", "fit.custom")]),
            &mode,
        )
        .behaviour(Behaviour::Selector),
    );
    if mode == "custom" {
        form.push(Field::new("scheme_json", ctx.t("p4.fitJson"), Kind::Text, ""));
        form.push(button(ctx, "load_scheme", "p4.fitLoad"));
        if setting(ctx, "scheme").is_null() {
            return form;
        }
    }
    let schema = match fit_scheme(ctx) {
        Ok(schema) => schema,
        Err(e) => {
            form.notes.push(e);
            return form;
        }
    };
    let scheme = &schema["scheme"];
    if mode == "custom" {
        form.info("scheme_name", &ctx.t("p4.fitScheme"), scheme["name"].as_str().unwrap_or("").into());
    }
    let targets: Vec<_> = schema["targets"].as_array().into_iter().flatten().filter_map(|row| row["id"].as_str()).collect();
    let Some(default) = targets.first() else {
        return form;
    };
    let selected = ctx.sel(&format!("target_{mode}"), default);
    let target = if targets.contains(&selected.as_str()) { selected.as_str() } else { default };
    form.push(
        ctx.choice(
            &format!("target_{mode}"),
            "fit.target",
            targets.into_iter().map(|id| (id.into(), ctx.t(&format!("fit.target.{id}")))).collect(),
            target,
        )
        .behaviour(Behaviour::Selector),
    );
    let input_label = |id: &str| match mode.as_str() {
        "rider" => ctx.t(&format!("fit.axis.{id}_mm")),
        "custom" => scheme["inputs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["id"] == id)
            .and_then(|row| row["label"].as_str())
            .unwrap_or(id)
            .to_string(),
        _ => ctx.t(&format!("fit.input.{id}")),
    };
    let groups = &scheme["targets"][target];
    let mut used = std::collections::BTreeSet::new();
    for formula in groups.as_object().into_iter().flat_map(Map::values) {
        if let Some(terms) = formula["terms"].as_object() {
            used.extend(terms.keys().map(String::as_str));
        }
    }
    let inputs = scheme["inputs"].as_array().into_iter().flatten();
    let sources: Vec<_> = inputs
        .clone()
        .filter(|row| row["id"].as_str().is_some_and(|id| used.contains(id)))
        .filter_map(|row| row["estimate"]["from"].as_str())
        .collect();
    used.extend(sources);
    let last = setting(ctx, &format!("fit_{mode}"));
    let inputs_match = last["params"]["scheme"] == *scheme;
    form.diagram = Some("guide_fit");
    let mut letters = 'A'..='E';
    let mut prefills_match = true;
    for input in inputs {
        let Some(id) = input["id"].as_str().filter(|id| used.contains(id)) else {
            continue;
        };
        // Size Run supplies a starting measurement in model units for the selected member.
        let saved = last["params"]["measurements"][id].as_f64().filter(|_| inputs_match);
        let seeded = (mode == "bike").then(|| ctx.sel(&format!("size_run:{id}"), "").parse::<f64>().ok()).flatten();
        prefills_match &= seeded.is_none() || seeded == saved;
        let mut field = ctx.num(&format!("measurement:{id}"), "p4.measure", Unit::Mm, seeded.or(saved));
        field.label = input_label(id);
        if mode != "custom" {
            field.letter = letters.next();
        }
        if let Some(from) = input["estimate"]["from"].as_str() {
            field.hint = Some(ctx.lang.f("fit.estimateHelp", &[("label", &input_label(from))]));
        }
        form.push(field);
    }
    form.push(button(ctx, "compare", "fit.calculate"));
    if inputs_match && prefills_match && last["params"]["target"] == target && last["revision"] == ctx.app.doc().history.revision() {
        let row = &last["row"];
        let rows = row["axes"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, axis)| {
                vec![
                    ctx.t(&format!("fit.axis.{}", axis.as_str().unwrap_or("x"))),
                    ctx.mm(row["current_mm"][i].as_f64()),
                    ctx.mm(row["target_mm"][i].as_f64()),
                    ctx.mm(row["delta_mm"][i].as_f64()),
                ]
            })
            .collect();
        form.push(table(ctx, "comparison", &["p4.measure", "p4.current", "p4.target", "p4.delta"], rows));
        if let Some(reason) = row["reason"].as_str() {
            form.notes.push(fit_reason(ctx, reason));
        } else if row["can_apply"] == true {
            form.notes.push(ctx.t(&format!("fit.adjust.{target}")));
        }
        for id in row["estimated"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let reading = &last["readings"][id];
            if let (Some(value), Some(from)) = (reading["value_mm"].as_f64(), reading["from"].as_str()) {
                form.notes.push(ctx.lang.f(
                    "fit.estimate",
                    &[("label", &input_label(id)), ("value", &ctx.lang.number(value, 1)), ("source", &input_label(from))],
                ));
            }
        }
        form.push(
            button(ctx, "apply_proposal", if target == "rider_anatomy" { "fit.saveRider" } else { "fit.apply" })
                .enabled(row["can_apply"] == true),
        );
    }
    form
}

fn fit_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let ctx = context(app);
    let mode = ctx.sel("mode", "bike");
    let form = fit(&ctx);
    let values = draft_values(app, &form)?;
    if key == "load_scheme" {
        let raw = values["scheme_json"].as_str().unwrap_or("");
        if raw.len() > 64_000 {
            return Err(ctx.t("fit.size"));
        }
        let scheme: Value = serde_json::from_str(raw).map_err(|_| ctx.t("fit.badJson"))?;
        if !scheme.is_object() {
            return Err(ctx.t("fit.badJson"));
        }
        let response = app.engine.query("project.fit", json!({"document":app.doc().document,"scheme":scheme}))?;
        store(app, "scheme", &response["scheme"]);
        return Ok(None);
    }
    let target = form.field(&format!("target_{mode}")).ok_or_else(|| ctx.t("fit.noBikeTarget"))?.value.as_str();
    let scheme = fit_scheme(&ctx)?["scheme"].clone();
    let revision = app.doc().history.revision();
    let last_key = format!("fit_{mode}");
    let last = setting(&ctx, &last_key);
    if key == "apply_proposal" {
        if app.panel_pending()
            || last["revision"] != revision
            || last["params"]["target"] != target
            || last["params"]["scheme"] != scheme
            || last["row"]["can_apply"] != true
        {
            return Err(ctx.t("p4.runInputs"));
        }
        // fit.js apply: the exact scheme and measurements used for the proposal.
        let mut payload = last["params"].clone();
        payload["document"] = app.doc().document.clone();
        return app.engine.operation("project.fit.apply", payload).map(Some);
    }
    // fit.js payload / compare: submit the complete selected scheme and only
    // finite entered measurements, without a target for the read operation.
    let mut measurements =
        last["params"]["measurements"].as_object().cloned().filter(|_| last["params"]["scheme"] == scheme).unwrap_or_default();
    for (field, value) in values {
        if let Some(id) = field.strip_prefix("measurement:") {
            if value.is_number() {
                if !measurements.get(id).and_then(Value::as_f64).is_some_and(|v| {
                    form.field(&field).is_some_and(|f| {
                        f.value == format(ctx.lang, ctx.units, Unit::Mm, v) && value.as_f64() == parse(ctx.units, Unit::Mm, &f.value)
                    })
                }) {
                    measurements.insert(id.into(), value);
                }
            } else {
                measurements.remove(id);
            }
        }
    }
    let mut params = json!({"scheme":scheme,"measurements":measurements});
    let result = cached(&ctx, "fit_proposal", "project.fit", params.clone())?;
    let row =
        result["targets"].as_array().into_iter().flatten().find(|row| row["id"] == target).ok_or_else(|| ctx.t("fit.noBikeTarget"))?;
    params["target"] = json!(target);
    let state = json!({"revision":revision,"params":params,"row":row,"readings":result["readings"]});
    store(app, &last_key, &state);
    if mode == "bike" {
        if let Some(panel) = app.panel_mut() {
            for field in &form.fields {
                if let Some(id) = field.key.strip_prefix("measurement:") {
                    panel.sel.remove(&format!("size_run:{id}"));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(right: f64, left: f64, arm: f64) -> Value {
        json!({
            "pose": {
                "right": {"knee": {"reach_gap_mm": right}},
                "left": {"knee": {"reach_gap_mm": left}},
                "arm": {"reach_gap_mm": arm},
            }
        })
    }

    #[test]
    fn posture_gap_identifies_limiting_contact() {
        assert_eq!(posture_gap(&pose(0.0, 0.0, 0.0)), (PoseGapContact::Both, Some(0.0)));
        assert_eq!(posture_gap(&pose(171.2, 0.0, 164.3)), (PoseGapContact::PedalRight, Some(171.2)));
        assert_eq!(posture_gap(&pose(0.0, 145.5, 110.0)), (PoseGapContact::PedalLeft, Some(145.5)));
        assert_eq!(posture_gap(&pose(80.0, 80.0, 20.0)), (PoseGapContact::PedalBoth, Some(80.0)));
        assert_eq!(posture_gap(&pose(12.0, 0.0, 164.3)), (PoseGapContact::Bar, Some(164.3)));
        assert_eq!(posture_gap(&pose(95.0, 0.0, 95.0)), (PoseGapContact::Both, Some(95.0)));
    }
}
