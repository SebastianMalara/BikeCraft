//! A size family travels on the active frame. Other members are ordinary,
//! self-contained documents, never recursive projects or history entries.
use crate::{
    anthropometry::ReferenceGroup, assembly, ground, json::revision, projects, CoreError,
    CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod checks;
mod engineering;
#[cfg(test)]
mod tests;

const DIMENSIONS: [&str; 3] = ["stack", "reach", "seat_length"];
const INHERITED: [&str; 6] = [
    "head_angle",
    "seat_angle",
    "front_bsd",
    "rear_bsd",
    "front_tire_height",
    "rear_tire_height",
];
fn rule_key(field: &str) -> &str {
    if matches!(field, "front_bsd" | "rear_bsd") {
        "wheel_bsd"
    } else {
        field
    }
}
type Dimensions = [f64; 3];
const LIMIT: i32 = 12;

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Row {
    label: Option<String>,
    stack: Option<f64>,
    reach: Option<f64>,
    seat_length: Option<f64>,
    head_angle: Option<f64>,
    seat_angle: Option<f64>,
    wheel_bsd: Option<f64>,
    front_tire_height: Option<f64>,
    rear_tire_height: Option<f64>,
    lower: Option<f64>,
    upper: Option<f64>,
    inseam: Option<f64>,
    torso: Option<f64>,
    arm: Option<f64>,
    foot: Option<f64>,
    fit: BTreeMap<String, Option<f64>>,
    reset: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    base: String,
    smaller: i32,
    larger: i32,
    source: Option<String>,
    down: Option<Dimensions>,
    up: Option<Dimensions>,
    height: Option<f64>,
    height_step: Option<f64>,
    group: Option<ReferenceGroup>,
    clearance: Option<f64>,
    head_angle_limit: Option<f64>,
    seat_angle_limit: Option<f64>,
    #[serde(default)]
    rows: BTreeMap<i32, Row>,
}

fn frame(doc: &Value) -> &Value {
    doc.get("frame").unwrap_or(doc)
}
fn frame_mut(doc: &mut Value) -> &mut Value {
    if doc.get("frame").is_some() {
        &mut doc["frame"]
    } else {
        doc
    }
}

fn error(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", format!("/payload/{path}"), message)
}

/// The name a size takes when none is typed.
pub fn label(base: &str, id: i32) -> String {
    if id == 0 {
        return base.to_owned();
    }
    if let Ok(n) = base.parse::<i64>() {
        return n
            .checked_add(i64::from(id))
            .map(|v| v.to_string())
            .unwrap_or_default();
    }
    let xs = base.trim_start_matches('X');
    let index = match xs {
        "M" if base == "M" => 0,
        "S" => -(base.len() as i32),
        "L" => base.len() as i32,
        _ => return format!("{base}{id:+}"),
    } + id;
    if index == 0 {
        return "M".to_string();
    }
    format!(
        "{}{}",
        "X".repeat(index.unsigned_abs() as usize - 1),
        if index < 0 { "S" } else { "L" }
    )
}

fn validate_label(name: &str, seen: &mut BTreeSet<String>, id: i32) -> CoreResult<()> {
    if name.is_empty()
        || name.len() > 64
        || name.trim() != name
        || name.chars().any(char::is_control)
        || !seen.insert(name.to_lowercase())
    {
        return Err(error(
            &format!("rules/rows/{id}/label"),
            format!("Invalid or duplicate size label '{name}'"),
        ));
    }
    Ok(())
}

pub(crate) fn validate_family(f: &Value) -> CoreResult<()> {
    let invalid = || {
        error(
            "document/size_family",
            "Invalid size family or nested member",
        )
    };
    let members = f["members"].as_array().ok_or_else(invalid)?;
    if f["version"] != 1 || f["base"] != 0 || !f["rules"].is_object() || members.len() < 2 {
        return Err(invalid());
    }
    for key in ["smaller", "larger"] {
        if !f["rules"][key]
            .as_i64()
            .is_some_and(|n| (0..=i64::from(LIMIT)).contains(&n))
        {
            return Err(invalid());
        }
    }
    if !f["rules"]["rows"].as_object().is_some_and(|rows| {
        rows.values()
            .all(|r| r.is_object() && r.get("fit").is_none_or(Value::is_object))
    }) {
        return Err(invalid());
    }
    let mut ids = BTreeSet::new();
    let mut labels = BTreeSet::new();
    for m in members {
        let id = m["id"]
            .as_i64()
            .filter(|v| (-i64::from(LIMIT)..=i64::from(LIMIT)).contains(v))
            .ok_or_else(invalid)?;
        validate_label(
            m["label"].as_str().ok_or_else(invalid)?,
            &mut labels,
            id as i32,
        )?;
        let d = &m["document"];
        if !ids.insert(id)
            || if m["id"] == f["active"] {
                !d.is_null()
            } else {
                frame(d)["schema_version"] != 1 || frame(d).get("size_family").is_some()
            }
        {
            return Err(invalid());
        }
    }
    if !ids.contains(&0) || !ids.contains(&f["active"].as_i64().ok_or_else(invalid)?) {
        return Err(invalid());
    }
    Ok(())
}

/// The active member is inline so ordinary frame edits, including promotion
/// to an assembly, do not need a second storage or history path.
pub fn active(doc: &Value) -> Option<&Value> {
    let f = &frame(doc)["size_family"];
    f["members"]
        .as_array()?
        .iter()
        .find(|m| m["id"] == f["active"])
}

/// Project copy for a single-size export.
pub fn single(document: &Value) -> Value {
    let mut doc = document.clone();
    if let Some(obj) = frame_mut(&mut doc).as_object_mut() {
        obj.remove("size_family");
    }
    doc
}

/// Move the active document into its slot and take the requested one out.
pub fn activate(document: &Value, id: i64) -> CoreResult<Value> {
    let mut family = frame(document)["size_family"].clone();
    validate_family(&family)?;
    if family["active"] == id {
        return Ok(document.clone());
    }
    let active = family["active"].clone();
    let mut next = Value::Null;
    for member in family["members"].as_array_mut().unwrap() {
        if member["id"] == active {
            member["document"] = single(document)
        }
        if member["id"] == id {
            // Keep the inline slot absent, as it was after creation. Leaving
            // a null entry changes the project revision on a round trip.
            next = member.as_object_mut().unwrap().remove("document").unwrap();
        }
    }
    if next.is_null() {
        return Err(error("id", "Unknown size"));
    }
    family["active"] = json!(id);
    frame_mut(&mut next)["size_family"] = family;
    Ok(next)
}

fn controls(doc: &Value, res: &Resources) -> CoreResult<Value> {
    let mut controls = ground::measure(doc, res)?;
    controls["seat_length"] = frame(doc)["geometry"]["seat_length"].clone();
    for side in ["front", "rear"] {
        for (field, key) in [("bsd", "rim_bsd_mm"), ("tire_height", "tire_height_mm")] {
            let k = format!("{side}_{field}");
            controls[&k] = doc["wheels"][side]
                .get(key)
                .unwrap_or(&frame(doc)["geometry"][&k])
                .clone();
        }
    }
    Ok(controls)
}

fn number(v: &Value, key: &str) -> CoreResult<f64> {
    v[key]
        .as_f64()
        .ok_or_else(|| error("document", format!("Missing {key} reading")))
}

fn solve(doc: &Value, before: &Value, target: &Value, res: &Resources) -> CoreResult<Value> {
    let f = frame(doc);
    let g = &f["geometry"];
    let c = &f["constraints"];
    if c["mode"] != "reach_stack" || c["frame_locked"] == true {
        return Err(error(
            "document/constraints",
            "Review Solve modes and Locks. Size runs require editable reach and stack.",
        ));
    }
    let bb = c["bb_mode"].as_str().unwrap_or("bb_drop");
    number(before, bb)?;
    let mut edit = json!({"mode":"reach_stack","values":{"reach":g["reach"],"stack":g["stack"],(bb):if bb=="bb_drop"{&g[bb]}else{&before[bb]}},
        "changes":{"seat_length":target["seat_length"],"head_angle":g["head_angle"],"seat_angle":g["seat_angle"]},
        "ground_targets":{"reach":target["reach"],"stack":target["stack"],(bb):before[bb],
            "head_angle":target["head_angle"],"seat_angle":target["seat_angle"]}});
    for side in ["front", "rear"] {
        for (field, keys) in [
            ("bsd", &["rim_bsd_mm", "tire_bsd_mm"][..]),
            ("tire_height", &["tire_height_mm"][..]),
        ] {
            let k = format!("{side}_{field}");
            if target[&k].as_f64() == before[&k].as_f64() {
                continue;
            }
            if doc["assembly_version"].is_number() {
                for key in keys {
                    edit["wheel_changes"][side][*key] = target[&k].clone();
                }
            } else {
                edit["changes"][&k] = target[&k].clone();
            }
        }
    }
    let next = assembly::apply_geometry(doc, &edit, res).map_err(|mut e| {
        if c["locked_fields"]
            .as_array()
            .is_some_and(|locks| locks.iter().any(|k| k == "head_length"))
        {
            e.message = format!("Locked head_length. {}", e.message);
        }
        e
    })?;
    ground::check_locks(doc, &next, res)?;
    let after = controls(&next, res)?;
    for (k, v) in edit["ground_targets"].as_object().unwrap() {
        if (number(&after, k)? - v.as_f64().unwrap()).abs() > 1e-5 {
            return Err(error("rules", format!("Unmet ground target: {k}")));
        }
    }
    if frame(&next)["constraints"] != *c
        || (number(&after, "seat_length")? - number(target, "seat_length")?).abs() > 1e-5
    {
        return Err(error("rules", "Conflicting control mode or seat length"));
    }
    Ok(next)
}

fn parse_rules(p: &Value, base: &Value, f: &Value) -> CoreResult<Rules> {
    let starter = frame(base)["geometry"]["source_id"]
        .as_str()
        .and_then(projects::size_steps);
    let mut v = if f.is_object() {
        f["rules"].clone()
    } else {
        json!({"base":starter.map(|s|s.1),"source":starter.map(|s|s.0),"height":base["rider"]["body_measurements"]["height_mm"],"smaller":2,"larger":2})
    };
    if let Some(patch) = p.get("rules") {
        // A sparse edit to one member must not erase the other members' rules.
        if let Some(rows) = patch.get("rows") {
            let rows = rows
                .as_object()
                .ok_or_else(|| error("rules/rows", "Expected row map"))?;
            for (id, overrides) in rows {
                let Some(fields) = overrides.as_object() else {
                    return Err(error("rules/rows", "Expected row overrides"));
                };
                for (field, val) in fields {
                    if let ("fit", Some(targets)) = (field.as_str(), val.as_object()) {
                        for (key, value) in targets {
                            v["rows"][id][field][key] = value.clone();
                        }
                    } else {
                        v["rows"][id][field] = val.clone();
                    }
                }
            }
        }
        v.as_object_mut().unwrap().extend(
            patch
                .as_object()
                .ok_or_else(|| error("rules", "Expected rules object"))?
                .iter()
                .filter(|(k, _)| k.as_str() != "rows")
                .map(|(k, v)| (k.clone(), v.clone())),
        );
    }
    let rules: Rules = serde_json::from_value(v).map_err(|e| error("rules", e.to_string()))?;
    if !(0..=LIMIT).contains(&rules.smaller)
        || !(0..=LIMIT).contains(&rules.larger)
        || rules.smaller + rules.larger == 0
    {
        return Err(error(
            "rules",
            "Choose 0–12 sizes per side and at least one new size",
        ));
    }
    if rules.height.is_some_and(|h| h <= 0.)
        || rules.height_step.is_some_and(|h| h <= 0.)
        || rules.clearance.is_some_and(|h| h < 0.)
    {
        return Err(error(
            "rules/height",
            "Expected positive height and step, nonnegative clearance",
        ));
    }
    for (field, limit) in [
        ("head_angle_limit", rules.head_angle_limit),
        ("seat_angle_limit", rules.seat_angle_limit),
    ] {
        if limit.is_some_and(|n| n < 0.) {
            return Err(error(
                &format!("rules/{field}"),
                "Expected a nonnegative angle limit in degrees",
            ));
        }
    }
    for (id, row) in &rules.rows {
        if !(-LIMIT..=LIMIT).contains(id)
            || row.reset.iter().any(|k| {
                !DIMENSIONS.contains(&k.as_str()) && !INHERITED.iter().any(|f| rule_key(f) == k)
            })
        {
            return Err(error(
                &format!("rules/rows/{id}"),
                "Invalid member id or reset field",
            ));
        }
        if row.fit.keys().any(|k| {
            !matches!(
                k.as_str(),
                "saddle_height"
                    | "saddle_x"
                    | "saddle_z"
                    | "bar_x"
                    | "bar_z"
                    | "hands_x"
                    | "hands_z"
            )
        }) {
            return Err(error(
                &format!("rules/rows/{id}/fit"),
                "Unknown contact point",
            ));
        }
        for (field, v, lo, hi) in [
            ("lower", row.lower, 900., 2300.),
            ("upper", row.upper, 900., 2300.),
            ("inseam", row.inseam, 450., 1100.),
            ("torso", row.torso, 350., 850.),
            ("arm", row.arm, 450., 950.),
            ("foot", row.foot, 150., 350.),
        ] {
            if v.is_some_and(|n| !(lo..=hi).contains(&n)) {
                return Err(error(
                    &format!("rules/rows/{id}/{field}"),
                    format!("Expected {lo}–{hi} mm"),
                ));
            }
        }
    }
    Ok(rules)
}

// Accumulate unrounded increments across the S/M and M/L boundaries, even
// when starting at L or at a size beyond the reference catalogue.
fn increments(r: &Rules, id: i32) -> CoreResult<(Dimensions, bool)> {
    let steps = r
        .source
        .as_deref()
        .map(|s| {
            projects::size_steps(s).ok_or_else(|| error("rules/source", "Unknown step source"))
        })
        .transpose()?;
    let mut delta = [0.; 3];
    let mut repeated = false;
    for n in 0..id.abs() {
        let edge = label(&r.base, if id < 0 { -n - 1 } else { n });
        let manual = if id < 0 { r.down } else { r.up };
        let step = if let Some(step) = manual {
            step
        } else if let Some((_, _, steps)) = steps {
            repeated |= edge != "S" && edge != "M";
            steps[usize::from(
                !edge.ends_with('S') && (edge == "M" || edge.ends_with('L') || id > 0),
            )]
        } else {
            return Err(error(
                "rules",
                "Choose a starter family or enter steps in mm",
            ));
        };
        for i in 0..3 {
            delta[i] += f64::from(id.signum()) * step[i]
        }
    }
    Ok((delta, repeated))
}

fn without_private_data(doc: &Value) -> Value {
    let mut next = doc.clone();
    next.as_object_mut().unwrap().remove("rider");
    frame_mut(&mut next)
        .as_object_mut()
        .unwrap()
        .remove("inspection");
    next
}

fn member_documents(document: &Value) -> CoreResult<BTreeMap<i32, Value>> {
    let f = &frame(document)["size_family"];
    let mut docs = BTreeMap::new();
    if f.is_object() {
        validate_family(f)?;
        for m in f["members"].as_array().unwrap() {
            docs.insert(
                m["id"].as_i64().unwrap() as i32,
                if m["id"] == f["active"] {
                    single(document)
                } else {
                    m["document"].clone()
                },
            );
        }
    } else {
        docs.insert(0, document.clone());
    }
    Ok(docs)
}

/// Pure preview and compare-and-apply. The caller commits the returned project
/// as one undo step. No client-supplied preview geometry is ever trusted.
pub fn run(p: &Value, res: &Resources) -> CoreResult<Value> {
    run_explained(p, res, &mut Vec::new())
}

/// [`run`] that also hands over, in process, the typed refusal of each size it could not
/// make; the reply itself carries the message only.
pub fn run_explained(
    p: &Value,
    res: &Resources,
    refused: &mut Vec<(i32, Box<crate::Refusal>)>,
) -> CoreResult<Value> {
    let doc = &p["document"];
    if !doc.is_object() || frame(doc)["schema_version"] != 1 {
        return Err(error("document", "Expected a versioned frame or assembly"));
    }
    if let Some(fields) = p.as_object() {
        for key in fields.keys() {
            if !["document", "id", "action", "rules", "expected", "selected"]
                .contains(&key.as_str())
            {
                return Err(error(key, "Unknown size run field"));
            }
        }
    }
    let apply = match p.get("action").and_then(Value::as_str) {
        Some("preview") => false,
        Some("apply") => true,
        Some("activate") => {
            return activate(
                doc,
                p["id"]
                    .as_i64()
                    .ok_or_else(|| error("id", "Expected member id"))?,
            )
            .map(|document| json!({"document":document}))
        }
        Some("single") => return Ok(json!({"document":single(doc)})),
        _ => {
            return Err(error(
                "action",
                "Expected preview, apply, activate or single",
            ))
        }
    };
    let family = &frame(doc)["size_family"];
    let docs = member_documents(doc)?;
    let base = &docs[&0];
    if frame(base)["special_frame"].is_object() || frame(base)["schema_version"] != 1 {
        return Err(error(
            "document",
            "Open a solved standard frame or assembly",
        ));
    }
    let revisions: BTreeMap<_, _> = docs.iter().map(|(id, d)| (*id, revision(d))).collect();
    let expected = json!({"project":revision(doc),"members":revisions});
    if (apply || p.get("expected").is_some()) && expected != p["expected"] {
        return Err(CoreError::new(
            "stale_revision",
            "/payload/expected",
            "Preview the current base and member revisions first",
        ));
    }
    let mut rules = parse_rules(p, base, family)?;
    let range = -rules.smaller..=rules.larger;
    let selected: BTreeSet<i32> = if let Some(v) = p.get("selected") {
        serde_json::from_value(v.clone()).map_err(|e| error("selected", e.to_string()))?
    } else {
        range.clone().filter(|&id| id != 0).collect()
    };
    if selected.is_empty() || selected.iter().any(|&id| id == 0 || !range.contains(&id)) {
        return Err(error(
            "selected",
            "Select at least one valid non-base member",
        ));
    }
    let mut members = BTreeMap::new();
    let mut seen = BTreeSet::new();
    validate_label(&rules.base, &mut seen, 0)?;
    for m in family["members"].as_array().into_iter().flatten() {
        let id = m["id"].as_i64().unwrap() as i32;
        if id != 0 && !selected.contains(&id) {
            validate_label(m["label"].as_str().unwrap(), &mut seen, id)?;
        }
        let mut m = m.clone();
        if id != 0 {
            m["document"] = docs[&id].clone();
        }
        members.insert(id, m);
    }
    let root = controls(base, res)?;
    let template = without_private_data(base);
    let mut rows = Vec::new();
    let mut failed = 0;
    let mut previous_upper = None;
    let mut last: Option<Value> = None;
    for id in range {
        let (delta, repeated) = increments(&rules, id)?;
        let rule = rules.rows.entry(id).or_default();
        let name = if id == 0 {
            rules.base.clone()
        } else {
            rule.label.clone().unwrap_or_else(|| label(&rules.base, id))
        };
        let included = id == 0 || selected.contains(&id);
        if included && id != 0 {
            validate_label(&name, &mut seen, id)?;
        }
        let prev = members.get(&id).cloned().unwrap_or_default();
        let mut out = json!({"id":id,"label":name,"stale":prev.is_object() && prev["base_revision"]!=revisions[&0],"selected":included,"repeated":repeated,"previous":prev["generated"]});
        let mut target = json!({});
        let mut origins = json!({});
        let current = if id == 0 {
            Some(root.clone())
        } else {
            docs.get(&id).map(|d| controls(d, res)).transpose()?
        };
        out["current"] = json!(current);
        let fields = json!(rule);
        for (i, key) in DIMENSIONS.into_iter().chain(INHERITED).enumerate() {
            let input = rule_key(key);
            let reset = rule.reset.iter().any(|k| k == input);
            let explicit = fields[input].as_f64().filter(|_| !reset);
            let mut value =
                explicit.unwrap_or(number(&root, key)? + delta.get(i).copied().unwrap_or_default());
            let mut origin = if explicit.is_some() {
                "override"
            } else {
                "rule"
            };
            if id == 0 {
                origin = "base";
                value = number(&root, key)?
            } else if let Some(now) = out["current"][key].as_f64() {
                let edited = prev["generated"][key]
                    .as_f64()
                    .is_some_and(|v| (now - v).abs() > 1e-5);
                if (edited || prev["origins"][key] == "manual")
                    && !reset
                    && (explicit.is_none()
                        || family["rules"]["rows"][id.to_string()][input].as_f64() == explicit)
                {
                    value = now;
                    origin = "manual";
                }
            }
            target[key] = json!(value);
            origins[key] = json!(origin);
        }
        out["targets"] = target.clone();
        out["origins"] = origins.clone();
        let manual = docs.contains_key(&id) && id != 0 && prev["revision"] != revisions[&id];
        let keep = manual || prev["keep_parts"] == true;
        let result = if id == 0 {
            Ok(base.clone())
        } else if keep {
            solve(&docs[&id], &out["current"], &target, res)
        } else {
            solve(&template, &root, &target, res)
        }
        .and_then(|next| {
            let checked = checks::inspect(&next, &json!(rule.fit), res)?;
            Ok((next, checked))
        });
        if let Ok((next, checked)) = result {
            out.as_object_mut()
                .unwrap()
                .extend(checked.as_object().unwrap().clone());
            if let Some(prior) = last.take() {
                for k in DIMENSIONS {
                    out["delta"][k] = json!(number(&out["solved"], k)? - number(&prior, k)?);
                }
            }
            last = Some(out["solved"].clone());
            for (key, limit) in [
                ("head_angle", rules.head_angle_limit),
                ("seat_angle", rules.seat_angle_limit),
            ] {
                let change = number(&out["solved"], key)? - number(&root, key)?;
                out["angle_change"][key] = json!(change);
                if limit.is_some_and(|n| change.abs() > n + 1e-5) {
                    out["warnings"].as_array_mut().unwrap().push(json!({"code":"angle_limit","path":format!("/rules/rows/{id}/{key}"),"detail":{"field":key,"change_deg":change,"limit_deg":limit}}));
                }
            }
            checks::rider(&mut out, &rules, id, previous_upper);
            out["keep_parts"] = json!(keep);
            if included {
                let checks: BTreeSet<_> = out["warnings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|w| w["code"].as_str())
                    .collect();
                let mut m = json!({"id":id,"label":name,"checks":checks,"revision":revision(&next),"base_revision":revisions[&0],
                    "generated":target,"origins":origins,"keep_parts":keep,"rider":out["rider"]});
                if id != 0 {
                    m["document"] = next;
                }
                members.insert(id, m);
            }
        } else if let Err(mut e) = result {
            last = None;
            if id == 0 {
                return Err(e);
            }
            refused.extend(e.refusal.clone().map(|why| (id, why)));
            out["input_path"] = json!(e.path);
            e.path = format!("/payload/rules/rows/{id}");
            out["error"] = json!(e);
            if included {
                failed += 1
            }
        }
        previous_upper = rules.rows[&id].upper;
        rows.push(out);
    }
    let mut reply = json!({"units":{"length":"mm","angle":"deg"},"rules":rules,"expected":expected,
        "rows":rows,"failed":failed,"selected":selected,"can_apply":failed==0});
    if apply {
        if failed > 0 {
            return Err(error(
                "selected",
                "Fix or exclude unsolved sizes before applying",
            ));
        }
        let mut saved = json!(rules);
        for (id, row) in &rules.rows {
            let key = id.to_string();
            if *id != 0 && !selected.contains(id) && family["rules"]["rows"][&key].is_object() {
                saved["rows"][&key] = family["rules"]["rows"][&key].clone();
                continue;
            }
            for field in &row.reset {
                saved["rows"][&key][field] = Value::Null;
            }
            saved["rows"][&key]["reset"] = json!([]);
        }
        let mut output = base.clone();
        frame_mut(&mut output)["size_family"] = json!({"version":1,"base":0,"active":0,"rules":saved,
            "members":members.into_values().collect::<Vec<_>>()});
        validate_family(&frame(&output)["size_family"])?;
        reply["document"] = output;
    }
    Ok(reply)
}

fn incomplete_cuts(report: &Value) -> Vec<Value> {
    let mut extra = Vec::new();
    for m in report["cutlist"]["members"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some((cut, stock)) = m["lengths"]["cut_mm"]
            .as_f64()
            .zip(m["stock"]["length_mm"].as_f64())
        {
            if cut > stock + 1e-6 {
                extra.push(json!({"code":"stock_short","member":m["id"],"shortfall_mm":cut-stock}));
            }
        }
        for cut in m["cuts"].as_array().into_iter().flatten() {
            if matches!(
                cut["status"].as_str(),
                Some("incomplete" | "unsupported_profile")
            ) {
                extra.push(json!({"code":"cut_incomplete","member":m["id"],"joint":cut["joint"]}));
            }
        }
    }
    extra
}

/// Check current geometry even when a family member has been edited since
/// the last generation. Both the single workshop and batch use this gate.
pub(crate) fn cut_checks(
    report: &mut Value,
    doc: &Value,
    spec: &crate::models::FrameSpec,
    res: &Resources,
) {
    let extra = incomplete_cuts(report);
    let diagnostics = report["cutlist"]["diagnostics"].as_array_mut().unwrap();
    diagnostics.extend(extra);
    let mut witnesses = Vec::new();
    match assembly::promote_document(doc).and_then(|a| assembly::solve(&a, res)) {
        Ok(solved) => checks::clearances(spec, &solved, &mut witnesses),
        Err(e) => {
            diagnostics.push(json!({"code":"intersections_unchecked","message":e.message}));
            return;
        }
    }
    // A missing rider or an indeterminate sweep is a review item. A
    // confirmed frame clash invalidates cutting files for this member.
    for w in witnesses {
        let mut detail = w["detail"].clone();
        match w["code"].as_str() {
            Some("front_clearance" | "rear_clearance") if detail["status"] == "overlap" => (),
            Some(
                "tube_intersection"
                | "intersections_unchecked"
                | "rear_tire_overlap"
                | "fender_tire_overlap",
            ) => (),
            _ => continue,
        }
        detail["code"] = w["code"].clone();
        diagnostics.push(detail);
    }
}

/// Use the ordinary resolved miter, drill wrap or gusset exporter including
/// its member stamp, hole locations, calibration axes and tile numbering.
pub fn template(
    document: &Value,
    member_revision: &str,
    joint: &str,
    lang: &str,
    paper: &str,
    res: &Resources,
) -> Result<Vec<u8>, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let report=crate::dispatch("frame.miter",&json!({"document":document,"joint":joint,"template_format":"pdf","template_revision":member_revision,"template_language":lang,"paper":paper}),res)
        .map_err(|e|e.message)?;
    let content = report["template_export"]["content_base64"]
        .as_str()
        .ok_or_else(|| {
            report["status"]
                .as_str()
                .unwrap_or("No template available")
                .to_string()
        })?;
    STANDARD.decode(content).map_err(|e| e.to_string())
}
