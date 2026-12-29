use crate::{models, CoreError, CoreResult};
use serde_json::{json, Map, Value};

/// Frame geometry fields, including fields omitted when their optional value is absent.
pub const FIELDS: &[&str] = &[
    "name",
    "reach",
    "stack",
    "head_angle",
    "head_length",
    "seat_angle",
    "seat_length",
    "chainstay",
    "bb_drop",
    "rear_old",
    "bb_width",
    "bb_od",
    "bb_bore",
    "bb_standard",
    "chainstay_layout",
    "head_od",
    "head_upper_od",
    "head_id",
    "seat_od",
    "seat_wall",
    "seat_bend_height",
    "seat_bend_offset",
    "seat_joint_inset",
    "seat_stay_drop",
    "top_joint_inset",
    "down_joint_inset",
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
    "front_bsd",
    "front_tire_height",
    "rear_bsd",
    "rear_tire_height",
    "rear_tire_width",
    "top_tube",
    "down_tube",
    "tube_overrides",
    "seat_sleeve",
    "seat_sleeve_lower",
    "seat_slot",
    "gussets",
    "rear_triangle",
    "topology",
    "longtail",
    "front_cargo",
    "tandem_variant",
    "joining",
    "source_id",
];
pub(crate) const NUMERIC: &[&str] = &[
    "reach",
    "stack",
    "head_angle",
    "head_length",
    "seat_angle",
    "seat_length",
    "chainstay",
    "bb_drop",
    "rear_old",
    "bb_width",
    "bb_od",
    "bb_bore",
    "head_od",
    "head_upper_od",
    "head_id",
    "seat_od",
    "seat_wall",
    "seat_bend_height",
    "seat_bend_offset",
    "seat_joint_inset",
    "seat_stay_drop",
    "top_joint_inset",
    "down_joint_inset",
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
    "front_bsd",
    "front_tire_height",
    "rear_bsd",
    "rear_tire_height",
    "rear_tire_width",
];
const CONSTRAINT_FIELDS: &[&str] = &[
    "mode",
    "locked_fields",
    "frame_locked",
    "rear_mode",
    "bb_mode",
];
fn invalid(message: &str) -> CoreError {
    CoreError::validation(message)
}
fn object<'a>(v: &'a Value, message: &str) -> CoreResult<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| invalid(message))
}
fn only(m: &Map<String, Value>, keys: &[&str]) -> CoreResult<()> {
    if m.keys().any(|k| !keys.contains(&k.as_str())) {
        return Err(invalid("Unknown fields"));
    }
    Ok(())
}
fn exact_object(v: &Value, expected: Value) -> CoreResult<()> {
    if v != &expected {
        return Err(invalid("Invalid document units or conventions"));
    }
    Ok(())
}
fn constraints(value: Option<&Value>) -> CoreResult<Value> {
    let defaults = json!({"mode":"reach_stack", "locked_fields":[], "frame_locked":false, "rear_mode":"chainstay", "bb_mode":"bb_drop"});
    let mut result = defaults.as_object().unwrap().clone();
    if let Some(v) = value {
        let m = object(v, "Constraints must be an object")?;
        only(m, CONSTRAINT_FIELDS)?;
        result.extend(m.clone());
    }
    for (field, allowed) in [
        (
            "mode",
            &[
                "reach_stack",
                "effective_top_tube_stack",
                "effective_top_tube_angle",
                "front_center_head_length",
                "handlebar_xy",
                "handlebar_distances",
                "hand_polar",
            ][..],
        ),
        (
            "rear_mode",
            &[
                "chainstay",
                "rear_horizontal",
                "rear_wheel_gap",
                crate::projects::AXLE_SEAT_DIRECT,
                crate::projects::AXLE_SEAT_HORIZONTAL,
            ],
        ),
        ("bb_mode", &["bb_drop", "bb_height", "pedal_axle_height"]),
    ] {
        if !result[field].as_str().is_some_and(|s| allowed.contains(&s)) {
            return Err(invalid("Invalid geometry constraint"));
        }
    }
    // Pydantic's ordinary bool accepts these legacy JSON representations.
    let frame_locked = match &result["frame_locked"] {
        Value::Bool(b) => Some(*b),
        Value::Number(n) if n.as_f64() == Some(0.0) => Some(false),
        Value::Number(n) if n.as_f64() == Some(1.0) => Some(true),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "0" | "off" | "f" | "false" | "n" | "no" => Some(false),
            "1" | "on" | "t" | "true" | "y" | "yes" => Some(true),
            _ => None,
        },
        _ => None,
    }
    .ok_or_else(|| invalid("Invalid frame lock"))?;
    result.insert("frame_locked".into(), Value::Bool(frame_locked));
    let locks = result["locked_fields"]
        .as_array()
        .ok_or_else(|| invalid("Invalid geometry locks"))?;
    let mut seen = std::collections::HashSet::new();
    for l in locks {
        let s = l
            .as_str()
            .ok_or_else(|| invalid("Invalid geometry locks"))?;
        if !NUMERIC.contains(&s) || !seen.insert(s) {
            return Err(invalid("Locks must be unique numeric geometry field names"));
        }
    }
    Ok(Value::Object(result))
}
/// Atomically replace provenance only for present numeric frame geometry fields.
pub(crate) fn update_evidence(document: &Value, changes: &Value) -> CoreResult<Value> {
    let edits = object(changes, "Evidence changes must be an object")?;
    if edits.is_empty() {
        return Err(invalid("Select at least one evidence field"));
    }
    let assembled = document.get("assembly_version").is_some();
    let mut result = if assembled {
        crate::assembly::normalize(document)?
    } else {
        load_document(document)?
    };
    let frame = if assembled {
        &mut result["frame"]
    } else {
        &mut result
    };
    for (field, value) in edits {
        if !NUMERIC.contains(&field.as_str()) || !frame["geometry"][field].is_number() {
            return Err(invalid(
                "Evidence field must be an existing numeric frame geometry field",
            ));
        }
        frame["evidence"][field] = value.clone();
    }
    // Revalidate the complete frame to apply the same provenance rules as loading.
    *frame = load_document(frame)?;
    Ok(result)
}

pub fn load_document(payload: &Value) -> CoreResult<Value> {
    let p = object(payload, "A specification must be a JSON object")?;
    let native = p.contains_key("schema_version");
    let (geometry_input, cons, evidence_input, origin) = if native {
        only(
            p,
            &[
                "schema_version",
                "units",
                "conventions",
                "geometry",
                "constraints",
                "evidence",
                "origin_format",
                "drawing_annotations",
                "dimension_layout",
                "appearance",
                "special_frame",
                "size_family",
                "inspection",
                "studies",
                "headset_standard",
            ],
        )?;
        if p.get("schema_version").and_then(Value::as_i64) != Some(1) {
            return Err(invalid("Unsupported schema_version; expected integer 1"));
        }
        exact_object(
            p.get("units").ok_or_else(|| invalid("Missing units"))?,
            json!({"length":"mm","angle":"deg"}),
        )?;
        exact_object(
            p.get("conventions")
                .ok_or_else(|| invalid("Missing conventions"))?,
            json!({"coordinates":"bb_origin_x_forward_y_left_z_up","seat_angle_reference":"bb_to_seat_top_chord"}),
        )?;
        let origin = p
            .get("origin_format")
            .map(|v| v.as_str().unwrap_or(""))
            .unwrap_or("native_v1");
        if !["native_v1", "legacy_v0.1", "tabular_csv", "bikecad_bcad"].contains(&origin) {
            return Err(invalid("Invalid origin format"));
        }
        (
            p.get("geometry")
                .ok_or_else(|| invalid("Missing geometry"))?,
            constraints(p.get("constraints"))?,
            p.get("evidence"),
            origin,
        )
    } else {
        (payload, constraints(None)?, None, "legacy_v0.1")
    };
    let input = object(geometry_input, "Geometry must be an object")?;
    let mut spec = models::frame_spec(geometry_input)?;
    // Older writers omitted zero but retained the provenance of deliberate edits.
    if !input.contains_key("seat_joint_inset")
        && evidence_input
            .and_then(|e| e["seat_joint_inset"]["basis"].as_str())
            .is_some_and(|basis| basis != "assumed")
    {
        spec.seat_joint_inset = 0.;
    }
    if !input.contains_key("seat_joint_inset") {
        crate::geometry::reserve_seat_stays(&mut spec)?;
    }
    let mut geometry = serde_json::to_value(spec).map_err(|_| invalid("Invalid geometry"))?;
    if !input.contains_key("seat_joint_inset") {
        crate::geometry::follow_cargo_clamp(&mut geometry, None);
    }
    let mut evidence = Map::new();
    if let Some(e) = evidence_input {
        for (field, entry) in object(e, "Evidence must be an object")? {
            if !FIELDS.contains(&field.as_str()) {
                return Err(invalid("Evidence references unknown fields"));
            }
            let m = object(entry, "Evidence entry must be an object")?;
            only(m, &["basis", "reference", "note"])?;
            let basis = m
                .get("basis")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("Evidence basis is required"))?;
            if !["declared", "assumed", "imported", "measured", "catalog"].contains(&basis) {
                return Err(invalid("Invalid evidence basis"));
            }
            let reference = m.get("reference").cloned().unwrap_or(Value::Null);
            if !reference.is_null() && !reference.is_string() {
                return Err(invalid("Invalid evidence reference"));
            }
            if ["imported", "measured", "catalog"].contains(&basis)
                && reference.as_str().unwrap_or("").trim().is_empty()
            {
                return Err(invalid(
                    "Imported, measured and catalog evidence requires a reference",
                ));
            }
            let note = m.get("note").cloned().unwrap_or(json!(""));
            if !note.is_string() {
                return Err(invalid("Invalid evidence note"));
            }
            evidence.insert(
                field.clone(),
                json!({"basis":basis,"reference":reference,"note":note}),
            );
        }
    }
    for field in FIELDS {
        if [
            "tube_overrides",
            "seat_sleeve",
            "seat_sleeve_lower",
            "seat_slot",
            "gussets",
            "rear_triangle",
            "seat_joint_inset",
            "seat_stay_drop",
            "head_upper_od",
            "topology",
            "longtail",
            "front_cargo",
            "tandem_variant",
            "joining",
            "bb_standard",
        ]
        .contains(field)
            && geometry.get(*field).is_none()
            && !evidence.contains_key(*field)
        {
            continue;
        }
        if !evidence.contains_key(*field) {
            let explicit = input.contains_key(*field);
            evidence.insert((*field).into(),json!({"basis":if explicit {"declared"} else {"assumed"},"reference":null,"note":if explicit {"Provided value; not independently verified."} else {"Demonstration default; not a measured dimension."}}));
        }
    }
    let mut document = json!({"schema_version":1,"units":{"length":"mm","angle":"deg"},"conventions":{"coordinates":"bb_origin_x_forward_y_left_z_up","seat_angle_reference":"bb_to_seat_top_chord"},"geometry":geometry,"constraints":cons,"evidence":evidence,"origin_format":origin});
    if let Some(value) = p.get("dimension_layout") {
        let layout = object(value, "Dimension layout must be an object")?;
        only(
            layout,
            &[
                "effective_top_tube",
                "top_tube",
                "stack",
                "reach",
                "seat_length",
                "head_length",
                "lower_headset_stack",
                "fork_length",
                "fork_offset",
                "bb_drop",
                "chainstay",
                "wheelbase",
                "front_center",
                "trail",
                "seat_angle",
                "head_angle",
            ],
        )?;
        let mut steps = serde_json::Map::new();
        for (id, value) in layout {
            let step = value
                .as_i64()
                .filter(|step| (-20..=20).contains(step))
                .ok_or_else(|| invalid("Dimension layout steps must be integers from -20 to 20"))?;
            steps.insert(id.clone(), json!(step));
        }
        if !steps.is_empty() {
            document["dimension_layout"] = Value::Object(steps);
        }
    }
    if let Some(value) = p.get("drawing_annotations") {
        let rows = crate::annotations::read(value)?;
        if !rows.is_empty() {
            document["drawing_annotations"] = json!(rows);
        }
    }
    if let Some(value) = p.get("appearance") {
        let look = crate::appearance::read(value)?;
        if geometry["topology"]["omit_down_tube"] == true
            && look.marks.iter().any(|m| m.tube == "down_tube")
        {
            return Err(CoreError::geometry(
                "The standard down tube is absent from this topology",
            ));
        }
        if !look.is_empty() {
            document["appearance"] = json!(look);
        }
    }
    if let Some(value) = p.get("special_frame") {
        document["special_frame"] = crate::special_frames::marker(value)?;
    }
    if let Some(value) = p.get("size_family") {
        crate::size_run::validate_family(value)?;
        document["size_family"] = value.clone();
    }
    if let Some(value) = p.get("inspection") {
        let inspection = crate::inspection::read(value)?;
        if inspection["records"]
            .as_array()
            .is_some_and(|r| !r.is_empty())
        {
            document["inspection"] = inspection;
        }
    }
    if let Some(studies) = p.get("studies") {
        validate_studies(studies)?;
        document["studies"] = studies.clone();
    }
    if let Some(standard) = p.get("headset_standard") {
        validate_headset_standard(standard)?;
        // An empty declaration is not saved: nothing was declared.
        if standard
            .as_object()
            .is_some_and(|fields| !fields.is_empty())
        {
            document["headset_standard"] = standard.clone();
        }
    }
    Ok(document)
}

/// SHIS interface codes the headset panel offers for the upper end.
pub const HEADSET_UPPER_CODES: &[&str] = &[
    "IS41/28.6",
    "IS42/28.6",
    "ZS44/28.6",
    "EC34/28.6",
    "EC44/28.6",
    "ZS56/28.6",
];
/// SHIS interface codes the headset panel offers for the lower end.
pub const HEADSET_LOWER_CODES: &[&str] = &[
    "IS41/30", "IS42/30", "IS47/33", "IS52/40", "IS52/30", "ZS44/30", "ZS55/40", "ZS56/40",
    "ZS56/30", "EC34/30", "EC44/30", "EC44/33", "EC44/40", "EC49/40", "EC49/30",
];

/// A manual headset standard declaration belongs to the frame, like `studies`:
/// one offered code per end, anything else refused.
fn validate_headset_standard(value: &Value) -> CoreResult<()> {
    let bad = "Invalid headset standard declaration";
    let standard = object(value, bad)?;
    if standard
        .keys()
        .any(|key| !matches!(key.as_str(), "upper" | "lower"))
    {
        return Err(invalid(bad));
    }
    for (key, codes) in [
        ("upper", HEADSET_UPPER_CODES),
        ("lower", HEADSET_LOWER_CODES),
    ] {
        if let Some(code) = standard.get(key) {
            match code.as_str() {
                Some(code) if codes.contains(&code) => {}
                _ => return Err(invalid(bad)),
            }
        }
    }
    Ok(())
}
/// Study inputs belong to the frame, including when it is nested in an assembly.
fn validate_studies(value: &Value) -> CoreResult<()> {
    let bad = "Invalid saved study inputs";
    let studies = object(value, bad)?;
    only(studies, &["long_john", "longtail", "tandem", "power_unit"])?;
    let inputs = |value: &Value, keys: &[&str]| {
        let row = object(value, bad)?;
        only(row, keys)?;
        for key in ["configuration", "geometry"] {
            if key == "configuration" || row.contains_key(key) {
                let dimensions = object(&value[key], bad)?;
                if dimensions.len() > 19 || !dimensions.values().all(Value::is_number) {
                    return Err(invalid(bad));
                }
            }
        }
        Ok(())
    };
    if let Some(cargo) = studies.get("long_john") {
        inputs(cargo, &["configuration", "handlebar_deg"])?;
        if !cargo["handlebar_deg"]
            .as_f64()
            .is_some_and(|angle| (-70.0..=70.0).contains(&angle))
        {
            return Err(invalid(bad));
        }
    }
    if let Some(tandem) = studies.get("tandem") {
        inputs(tandem, &["configuration"])?;
    }
    if let Some(longtail) = studies.get("longtail") {
        only(object(longtail, bad)?, &["source", "preset", "project"])?;
        let source = longtail["source"]
            .as_str()
            .filter(|s| matches!(*s, "preset" | "project"))
            .ok_or_else(|| invalid(bad))?;
        if longtail.get(source).is_none() {
            return Err(invalid(bad));
        }
        for source in ["preset", "project"] {
            if let Some(row) = longtail.get(source) {
                inputs(row, &["configuration", "geometry"])?;
            }
        }
    }
    if let Some(power_unit) = studies.get("power_unit") {
        crate::power_unit::validate_saved(power_unit)?;
    }
    Ok(())
}

pub fn normalize(payload: &Value) -> CoreResult<Value> {
    let document = load_document(payload)?;
    let mut assumed: Vec<&str> = document["evidence"]
        .as_object()
        .unwrap()
        .iter()
        .filter_map(|(k, v)| (v["basis"] == "assumed").then_some(k.as_str()))
        .collect();
    assumed.sort();
    Ok(
        json!({"migrated":!payload.as_object().unwrap().contains_key("schema_version"),"assumed_fields":assumed,"warnings":["Migration preserves the legacy BB-to-seat-top chord interpretation of seat_angle.","Evidence is a recorded claim; references are not independently verified by normalization."],"document":document}),
    )
}
pub fn compare(before: &Value, after: &Value) -> CoreResult<Value> {
    let a = load_document(before)?;
    let b = load_document(after)?;
    let changes = |group: &str, fields: &[&str]| -> Vec<Value> {
        fields
            .iter()
            .filter(|key| a[group][**key] != b[group][**key])
            .map(|key| json!({"field":key,"before":a[group][*key],"after":b[group][*key]}))
            .collect()
    };
    let geometry_changes = changes("geometry", FIELDS);
    // An absent map compares as an empty one.
    let mut material_changes = changes("geometry", &["member_materials"]);
    for change in &mut material_changes {
        for side in ["before", "after"] {
            if change[side].is_null() {
                change[side] = json!({});
            }
        }
    }
    let mut report = json!({"requires_geometry_rebuild":!geometry_changes.is_empty(),"geometry_changes":geometry_changes,"material_changes":material_changes,"evidence_changes":changes("evidence",FIELDS),"constraints_changes":changes("constraints",CONSTRAINT_FIELDS),"origin_format_changed":a["origin_format"]!=b["origin_format"]});
    if a["drawing_annotations"] != b["drawing_annotations"] {
        report["drawing_annotations_changed"] = true.into();
    }
    if a["appearance"] != b["appearance"] {
        report["appearance_changed"] = true.into();
    }
    if a["inspection"] != b["inspection"] {
        report["inspection_changed"] = true.into();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_change_baseline_is_byte_identical_and_same_revision() {
        // A project that does not use member_materials saves byte for byte as
        // before the field was added, with the same revision. The fixture was
        // recorded from main (ec8922f0) before this change.
        let doc = load_document(&json!({})).unwrap();
        let pretty = crate::json::pretty(&doc);
        let revision = crate::json::revision(&doc);
        let expected_bytes =
            include_str!("../../../tests/fixtures/core_contract/v1/pre_change_baseline.json");
        let expected_revision =
            include_str!("../../../tests/fixtures/core_contract/v1/pre_change_baseline.revision")
                .trim();
        assert_eq!(
            pretty, expected_bytes,
            "saved bytes differ from pre-change baseline"
        );
        assert_eq!(
            revision, expected_revision,
            "revision differs from pre-change baseline"
        );
        // The saved document has no member_materials key.
        assert!(doc["geometry"].get("member_materials").is_none());
    }

    #[test]
    fn compare_reports_material_changes_separately_from_geometry() {
        let before = load_document(&json!({})).unwrap();
        let mut after = before.clone();
        after["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
        let after = load_document(&after).unwrap();
        let report = compare(&before, &after).unwrap();
        // Material changes are reported separately and do not trigger a rebuild.
        assert_eq!(report["requires_geometry_rebuild"], false);
        assert_eq!(report["geometry_changes"].as_array().unwrap().len(), 0);
        assert_eq!(report["material_changes"].as_array().unwrap().len(), 1);
        assert_eq!(report["material_changes"][0]["field"], "member_materials");
        assert_eq!(report["material_changes"][0]["before"], json!({}));
        assert_eq!(
            report["material_changes"][0]["after"],
            json!({"head_tube": "carbon"})
        );
        // Removing the map reports the absent `after` side as an empty object too.
        let cleared = compare(&after, &before).unwrap();
        assert_eq!(cleared["material_changes"].as_array().unwrap().len(), 1);
        assert_eq!(
            cleared["material_changes"][0]["before"],
            json!({"head_tube": "carbon"})
        );
        assert_eq!(cleared["material_changes"][0]["after"], json!({}));
        // Nothing changed: the list is there and empty.
        assert_eq!(
            compare(&after, &after).unwrap()["material_changes"],
            json!([])
        );
        // A geometry change still triggers a rebuild.
        let mut after2 = before.clone();
        after2["geometry"]["reach"] = json!(390.0);
        let after2 = load_document(&after2).unwrap();
        let report2 = compare(&before, &after2).unwrap();
        assert_eq!(report2["requires_geometry_rebuild"], true);
    }

    #[test]
    fn migration_preserves_explicit_evidence_and_defaults() {
        let normalized = normalize(&json!({"reach":400})).unwrap();
        assert_eq!(normalized["migrated"], true);
        assert_eq!(
            normalized["document"]["evidence"]["reach"]["basis"],
            "declared"
        );
        assert_eq!(
            normalized["document"]["evidence"]["stack"]["basis"],
            "assumed"
        );
        assert!(normalized["assumed_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "stack"));
        assert!(load_document(&json!({"schema_version":1.0})).is_err());
        assert!(load_document(&json!({"unrecognized":4})).is_err());
    }
    #[test]
    fn frame_lock_coerces_legacy_boolean_values() {
        let doc = load_document(&json!({})).unwrap();
        for (value, expected) in [
            (json!(true), true),
            (json!(1), true),
            (json!(1.0), true),
            (json!("YES"), true),
            (json!("off"), false),
            (json!(0), false),
            (json!(false), false),
        ] {
            let mut input = doc.clone();
            input["constraints"]["frame_locked"] = value;
            assert_eq!(
                load_document(&input).unwrap()["constraints"]["frame_locked"],
                expected
            );
        }
        for value in [json!(null), json!(2), json!(" true "), json!([])] {
            let mut input = doc.clone();
            input["constraints"]["frame_locked"] = value;
            assert!(load_document(&input).is_err());
        }
    }
    #[test]
    fn invalid_document_nulls_and_versions_return_errors() {
        let doc = load_document(&json!({})).unwrap();
        for (key, value) in [
            ("schema_version", json!(true)),
            ("schema_version", json!(1.0)),
            ("schema_version", json!(null)),
            ("evidence", json!(null)),
            ("constraints", json!(null)),
            ("geometry", json!(null)),
            ("origin_format", json!(null)),
            ("units", json!(null)),
        ] {
            let mut input = doc.clone();
            input[key] = value;
            assert!(load_document(&input).is_err(), "{key}");
        }
        for entry in [
            json!(null),
            json!({}),
            json!({"basis":"declared","note":null}),
            json!({"basis":"catalog","reference":null}),
        ] {
            let mut input = doc.clone();
            input["evidence"]["reach"] = entry;
            assert!(load_document(&input).is_err());
        }
        let mut input = doc;
        input["evidence"]["reach"] = json!({"basis":"declared","reference":null});
        assert!(load_document(&input).is_ok());
    }
    #[test]
    fn evidence_and_locks_are_validated() {
        let mut doc = load_document(&json!({})).unwrap();
        doc["evidence"]["reach"] = json!({"basis":"measured","reference":" "});
        assert!(load_document(&doc).is_err());
        doc["evidence"]["reach"] = json!({"basis":"measured","reference":"drawing"});
        doc["constraints"]["locked_fields"] = json!(["reach", "reach"]);
        assert!(load_document(&doc).is_err());
    }
}

#[cfg(test)]
mod dimension_layout_tests {
    use super::*;

    #[test]
    fn layout_is_optional_and_round_trips() {
        let baseline = load_document(&json!({})).unwrap();
        assert!(baseline.get("dimension_layout").is_none());
        let mut edited = baseline.clone();
        edited["dimension_layout"] = json!({"stack": -3, "wheelbase": 0, "seat_angle": 20});
        assert_eq!(load_document(&edited).unwrap(), edited);
        edited["dimension_layout"] = json!({});
        assert_eq!(load_document(&edited).unwrap(), baseline);
    }

    #[test]
    fn layout_rejects_unknown_dimensions_and_invalid_steps() {
        let mut document = load_document(&json!({})).unwrap();
        for layout in [
            json!({"invalid": 1}),
            json!({"reach": 1.0}),
            json!({"reach": true}),
            json!({"reach": 21}),
            json!({"reach": -21}),
            json!(null),
        ] {
            document["dimension_layout"] = layout;
            assert!(load_document(&document).is_err());
        }
    }
}

#[cfg(test)]
mod headset_standard_tests {
    use super::*;

    #[test]
    fn offered_codes_round_trip_and_empty_declaration_is_not_saved() {
        let baseline = load_document(&json!({})).unwrap();
        assert!(baseline.get("headset_standard").is_none());
        let mut edited = baseline.clone();
        edited["headset_standard"] = json!({"upper": "ZS44/28.6", "lower": "EC49/30"});
        assert_eq!(load_document(&edited).unwrap(), edited);
        // One end alone is a complete declaration.
        edited["headset_standard"] = json!({"lower": "IS52/40"});
        assert_eq!(load_document(&edited).unwrap(), edited);
        // An empty object carries nothing.
        edited["headset_standard"] = json!({});
        assert_eq!(load_document(&edited).unwrap(), baseline);
    }

    #[test]
    fn declaration_refuses_codes_outside_the_offered_lists() {
        let mut document = load_document(&json!({})).unwrap();
        for declaration in [
            json!({"upper": "ZS44/31.8"}), // not an offered upper code
            json!({"lower": "ZS56/28.6"}), // an upper code on the lower end
            json!({"upper": "zs44/28.6"}), // case matters
            json!({"upper": 44}),
            json!({"middle": "ZS44/28.6"}), // unknown end
            json!("ZS44/28.6"),
            json!(null),
        ] {
            document["headset_standard"] = declaration.clone();
            assert!(load_document(&document).is_err(), "{declaration}");
        }
    }

    #[test]
    fn every_offered_code_is_accepted_on_its_own_end() {
        let mut document = load_document(&json!({})).unwrap();
        for code in HEADSET_UPPER_CODES {
            document["headset_standard"] = json!({"upper": code});
            assert!(load_document(&document).is_ok(), "{code}");
        }
        for code in HEADSET_LOWER_CODES {
            document["headset_standard"] = json!({"lower": code});
            assert!(load_document(&document).is_ok(), "{code}");
        }
    }
}
