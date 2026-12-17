//! Apply the published subset of a component while retaining its project snapshot.
use crate::{assembly, frontend::matching_dimensions, CoreError, CoreResult, Resources};
use serde_json::{json, Map, Value};

fn fail<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::geometry(message))
}

pub(crate) fn is_snapshot(value: &Value) -> bool {
    value["catalog_version"] == 1
}

fn sides(slot: &str, prefix: &str) -> Option<&'static str> {
    match slot.strip_prefix(prefix)? {
        "front" => Some("front"),
        "rear" => Some("rear"),
        _ => None,
    }
}

fn shis_mate(value: &Value) -> Option<f64> {
    value.as_str()?.split_once('/')?.1.parse().ok()
}

fn matches_if_known(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b).is_none_or(|(a, b)| matching_dimensions(a, b))
}

fn apply_derailleur(
    document: &Value,
    slot: &str,
    reference: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let id = reference["id"]
        .as_str()
        .ok_or_else(|| CoreError::validation("Catalog derailleur requires an ID"))?;
    resources.drivetrain_component(id, slot)?;
    let doc = assembly::add_drivetrain(document, &json!({}), resources)?;
    let mut bindings = doc["drivetrain"]["catalog"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    bindings.insert(format!("{slot}_id"), json!(id));
    let bound = assembly::add_drivetrain(&doc, &json!({"catalog":bindings}), resources)?;
    let solved = assembly::solve(&bound, resources)?;
    let fit = &solved["drivetrain"]["catalog"][slot];
    let mut study = bound["drivetrain"][slot]
        .as_object()
        .cloned()
        .unwrap_or_default();
    if let Some(fields) = fit["study_preset"]
        .as_object()
        .filter(|fields| !fields.is_empty())
    {
        study.extend(fields.clone());
        let updated = assembly::add_drivetrain(&bound, &json!({(slot):study}), resources)?;
        return Ok(json!({"document":updated, "fit":fit}));
    }
    Ok(json!({"document":bound, "fit":fit}))
}

/// A new pair is centered on the current wheel. Existing stay and plate
/// dimensions are a frame study and never come from the guide-slot dimensions.
fn mount_slider(mut doc: Value, snapshot: &Value, resources: &Resources) -> CoreResult<Value> {
    crate::parts::validate_slider(snapshot)?;
    if doc["frame"]["constraints"]["frame_locked"] == true {
        return fail("Unlock the frame before replacing the sliding dropout");
    }
    let mut triangle = doc["frame"]["geometry"]["rear_triangle"].clone();
    if !triangle.is_object() {
        return fail("Configure the rear triangle before choosing a sliding dropout");
    }
    let d = &mut triangle["dropouts"];
    if !d["fittings"].is_null()
        || !d["hub_seat_diameter_mm"].is_null()
        || d["hoods"].as_object().is_some_and(|h| !h.is_empty())
    {
        return fail(
            "Review fixed fittings, hoods and hub seats before choosing a sliding dropout",
        );
    }
    d["mode"] = json!("slider");
    d["slider_position_mm"] = json!(0.);
    for key in ["slider_min_mm", "slider_max_mm", "axle_diameter_mm"] {
        d[key] = snapshot["parameters"][key].clone();
    }
    let spec: crate::rear_triangle::RearTriangle = serde_json::from_value(triangle.clone())
        .map_err(|e| CoreError::validation(e.to_string()))?;
    let plate = &spec.dropouts;
    let length = plate.slider_max_mm * 2. + plate.axle_diameter_mm;
    if length >= plate.plate_length_mm || plate.axle_diameter_mm >= plate.plate_height_mm {
        let (w, h) = crate::dropout_plate::fit(&spec);
        return Err(CoreError::geometry(format!("Plate length must exceed {length} mm and height must exceed {} mm. Confirm a study plate of at least {w} × {h} mm in Rear Triangle, then retry.",plate.axle_diameter_mm)));
    }
    if spec.stays.values().any(|stay| stay.end_on_dropout) {
        return fail("Review fixed plate endpoints in the stay editor before choosing a slider");
    }
    // A replacement may change both travel and axle interface. Do not
    // validate that intermediate frame against the previously mounted part.
    if let Some(bindings) = doc
        .get_mut("component_presets")
        .and_then(Value::as_object_mut)
    {
        bindings.remove("rear_dropout");
    }
    let mut updated = assembly::apply_geometry(
        &doc,
        &json!({"changes":{"rear_triangle":triangle}}),
        resources,
    )?;
    updated["component_presets"]["rear_dropout"] = snapshot.clone();
    assembly::solve(&updated, resources)?;
    Ok(
        json!({"document":updated, "warnings":["Study plate and insert placement only. Brake bolt and hanger datums are unverified."]}),
    )
}

pub(crate) fn apply(
    document: &Value,
    slot: &str,
    snapshot: &Value,
    gear_rows: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    if matches!(slot, "front_derailleur" | "rear_derailleur") {
        return apply_derailleur(document, slot, snapshot, resources);
    }
    let measures = snapshot["parameters"]
        .as_object()
        .filter(|values| !values.is_empty())
        .ok_or_else(|| CoreError::geometry("Catalog component has no published preset fields"))?;
    if !is_snapshot(snapshot)
        || ["id", "brand", "model", "variant"].iter().any(|key| {
            snapshot[key]
                .as_str()
                .is_none_or(|value| value.trim().is_empty())
        })
    {
        return fail("Invalid catalog component identity");
    }
    let mut doc = assembly::promote_document(document)?;
    if slot == "rear_dropout" {
        return mount_slider(doc, snapshot, resources);
    }
    let params: &[&str];
    let mut edits = json!({});
    let mut patch = Map::new();
    let group = match slot {
        "fork" => {
            params = &[
                "fork_length",
                "fork_offset",
                "steerer_diameter_mm",
                "fork_hub_old_mm",
                "fork_axle_diameter_mm",
            ];
            patch.insert("suspension".into(), Value::Null);
            "front_end_changes"
        }
        "headset" => {
            params = &["upper_headset_stack_mm", "lower_headset_stack"];
            "front_end_changes"
        }
        "stem" => {
            params = &[
                "stem_length_mm",
                "stem_angle_deg",
                "stem_clamp_height_mm",
                "stem_steerer_clamp_diameter_mm",
                "stem_bar_clamp_diameter_mm",
            ];
            "front_end_changes"
        }
        "handlebar" => {
            params = &[
                "handlebar_kind",
                "drop_width_mm",
                "drop_reach_mm",
                "drop_depth_mm",
                "drop_flare_deg",
                "handlebar_clamp_diameter_mm",
            ];
            "front_end_changes"
        }
        "seatpost" => {
            params = &[
                "post_kind",
                "post_diameter_mm",
                "post_setback_mm",
                "minimum_insertion_mm",
            ];
            "seating_changes"
        }
        "crankset" | "cassette" => {
            params = if slot == "crankset" {
                &[
                    "crank_length_mm",
                    "q_factor_mm",
                    "spindle_diameter_mm",
                    "chainring_teeth",
                    "chainline_mm",
                ]
            } else {
                &["cassette_teeth"]
            };
            "drivetrain_changes"
        }
        _ if sides(slot, "hub_").is_some() => {
            params = &["hub_old_mm", "axle_diameter_mm"];
            "wheel_changes"
        }
        _ if sides(slot, "rotor_").is_some() => {
            params = &["rotor_diameter_mm", "rotor_thickness_mm"];
            "brake_changes"
        }
        _ if sides(slot, "caliper_").is_some() => {
            params = &["mount_family"];
            "brake_changes"
        }
        _ => return fail("Unknown catalog component slot"),
    };
    if measures.keys().any(|key| !params.contains(&key.as_str())) {
        return fail("Invalid catalog component parameters");
    }
    if group == "front_end_changes" && doc["front_end"].is_null() {
        doc = assembly::add_front_end(&doc, &json!({}), resources)?;
    }
    if group == "seating_changes" && doc["seating"].is_null() {
        doc = assembly::add_seating(&doc, &json!({}), resources)?;
    }
    if measures
        .get("post_kind")
        .is_some_and(|kind| kind == "rigid")
    {
        patch.insert("dropper_travel_mm".into(), json!(0.0));
        patch.insert("dropper_compression_mm".into(), json!(0.0));
    }
    let bindings = &doc["component_presets"];
    for (key, value) in measures {
        match key.as_str() {
            "fork_length" | "fork_offset" | "lower_headset_stack" => {
                if edits["changes"].is_null() {
                    edits["changes"] = json!({});
                }
                edits["changes"][key] = value.clone();
            }
            "chainring_teeth" | "cassette_teeth" | "chainline_mm" => {}
            _ => {
                patch.insert(key.clone(), value.clone());
            }
        }
    }
    let interfaces = |binding: &Value| binding["interfaces"].clone();
    match slot {
        "headset" | "fork" => {
            let headset = interfaces(if slot == "headset" {
                snapshot
            } else {
                &bindings["headset"]
            });
            let fork = if slot == "fork" {
                snapshot
            } else {
                &bindings["fork"]
            };
            let steerer = measures
                .get("steerer_diameter_mm")
                .and_then(Value::as_f64)
                .or_else(|| doc["front_end"]["steerer_diameter_mm"].as_f64());
            if !matches_if_known(
                shis_mate(&headset["upper_shis"]).or_else(|| headset["upper_steerer"].as_f64()),
                steerer,
            ) || !matches_if_known(
                shis_mate(&headset["lower_shis"])
                    .or_else(|| headset["headset_crown_race"].as_f64()),
                fork["interfaces"]["crown_race_seat"].as_f64(),
            ) {
                return fail("Catalog headset SHIS does not match the fork");
            }
        }
        _ => {}
    }
    if slot == "hub_rear"
        && measures
            .get("axle_diameter_mm")
            .and_then(Value::as_f64)
            .zip(doc["frame"]["geometry"]["rear_triangle"]["dropouts"]["axle_diameter_mm"].as_f64())
            .is_some_and(|(axle, hole)| axle > hole + 1e-6)
    {
        return fail("Rear hub axle diameter exceeds the declared dropout hole.");
    }
    if let Some(side) = sides(slot, "hub_").or_else(|| sides(slot, "rotor_")) {
        let opposite = if slot.starts_with("hub_") {
            "rotor"
        } else {
            "hub"
        };
        let new_mount = snapshot["interfaces"]["rotor_mount"].as_str();
        let other_mount =
            bindings[format!("{opposite}_{side}")]["interfaces"]["rotor_mount"].as_str();
        if new_mount
            .zip(other_mount)
            .is_some_and(|(a, b)| !a.eq_ignore_ascii_case(b))
        {
            return fail("Catalog rotor mount does not match the hub");
        }
    }
    if let Some(side) = sides(slot, "rotor_").or_else(|| sides(slot, "caliper_")) {
        let brake = &doc["brakes"][side];
        if brake.is_null() || brake["kind"] == "rim" {
            return fail("Configure a disc brake on this wheel first");
        }
        if slot.starts_with("caliper_")
            && bindings[slot] != *snapshot
            && measures["mount_family"] != brake["mount_family"]
            && !(measures["mount_family"] == "flat_mount" && brake["mount_family"] == "flat_thru")
        {
            return fail("Catalog caliper mount does not match the configured brake");
        }
        if slot.starts_with("caliper_")
            && brake["mount_family"] == "flat_thru"
            && measures["mount_family"] == "flat_mount"
        {
            // Flat-thru is the frame-side pattern. Keep the project's installation.
            patch.clear();
        }
        edits[group] = json!({(side):patch});
    } else if let Some(side) = sides(slot, "hub_") {
        edits[group] = json!({(side):patch});
    } else {
        if slot == "crankset" || slot == "cassette" {
            let (rows_key, teeth_key, selected) = if slot == "crankset" {
                ("chainrings", "chainring_teeth", "selected_chainring")
            } else {
                ("cassette", "cassette_teeth", "selected_cog")
            };
            if measures.contains_key(teeth_key) || measures.contains_key("chainline_mm") {
                let rows = gear_rows
                    .as_array()
                    .filter(|rows| !rows.is_empty())
                    .ok_or_else(|| CoreError::geometry("Invalid catalog gear rows"))?;
                let teeth = Value::Array(rows.iter().map(|row| row["teeth"].clone()).collect());
                if measures
                    .get(teeth_key)
                    .is_some_and(|expected| *expected != teeth)
                {
                    return fail("Catalog tooth counts do not match the new gear rows");
                }
                if let Some(line) = measures.get("chainline_mm").and_then(Value::as_f64) {
                    let mean = rows
                        .iter()
                        .map(|row| row["chainline_mm"].as_f64().unwrap_or(f64::NAN))
                        .sum::<f64>()
                        / rows.len() as f64;
                    if !matching_dimensions(line, mean) {
                        return fail("Catalog chainline does not match the new gear rows");
                    }
                }
                patch.insert(rows_key.into(), gear_rows.clone());
                let index = doc["drivetrain"][selected].as_u64().unwrap_or_default();
                patch.insert(selected.into(), json!(index.min(rows.len() as u64 - 1)));
            }
        }
        edits[group] = Value::Object(patch);
    }
    if doc["frame"]["constraints"]["locked_fields"]
        .as_array()
        .is_some_and(|fields| !fields.is_empty())
    {
        edits["ground_targets"] = json!({});
    }
    doc = assembly::apply_geometry(&doc, &edits, resources)?;
    if doc["component_presets"].is_null() {
        doc["component_presets"] = json!({});
    }
    let bindings = doc["component_presets"].as_object_mut().unwrap();
    for other in crate::component_library::overlapping_wheel_slots(slot) {
        bindings.remove(*other);
    }
    if slot == "fork" {
        bindings.remove("suspension_fork");
    }
    bindings.insert(slot.into(), snapshot.clone());
    Ok(json!({"document": doc}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Value, Resources) {
        let doc = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        ))
        .unwrap();
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        (doc, Resources::from_catalog(&catalog).unwrap())
    }

    fn snapshot(name: &str, parameters: Value, interfaces: Value) -> Value {
        json!({"catalog_version":1, "id":name, "brand":"Test", "model":name,
            "variant":"Test variant", "parameters":parameters, "interfaces":interfaces})
    }

    #[test]
    fn partial_snapshot_keeps_study_values_and_restores_after_reopen() {
        let (doc, resources) = fixture();
        let preset = snapshot("stem", json!({"stem_length_mm": 95.}), json!({}));
        let result = apply(&doc, "stem", &preset, &Value::Null, &resources).unwrap();
        let applied = &result["document"];
        assert_eq!(applied["front_end"]["stem_length_mm"], 95.);
        assert_eq!(
            applied["front_end"]["stem_clamp_height_mm"],
            doc["front_end"]["stem_clamp_height_mm"]
        );
        let edited = assembly::apply_geometry(
            applied,
            &json!({"front_end_changes":{"stem_length_mm":105.}}),
            &resources,
        )
        .unwrap();
        let reopened = assembly::normalize(&edited).unwrap();
        assert_eq!(reopened["component_presets"]["stem"], preset);
        assert_eq!(reopened["front_end"]["stem_length_mm"], 105.);
        let restored = apply(
            &reopened,
            "stem",
            &reopened["component_presets"]["stem"],
            &Value::Null,
            &resources,
        )
        .unwrap();
        assert_eq!(restored["document"]["front_end"]["stem_length_mm"], 95.);
    }

    #[test]
    fn incompatible_published_interfaces_are_refused() {
        let (doc, resources) = fixture();
        let stem = snapshot(
            "stem",
            json!({"stem_bar_clamp_diameter_mm": 31.7}),
            json!({}),
        );
        let err = apply(&doc, "stem", &stem, &Value::Null, &resources).unwrap_err();
        assert_eq!(
            err.message,
            "Stem bar clamp diameter must match handlebar clamp diameter"
        );

        let fork = snapshot("fork", json!({"fork_axle_diameter_mm": 12.}), json!({}));
        let err = apply(&doc, "fork", &fork, &Value::Null, &resources).unwrap_err();
        assert_eq!(
            err.message,
            "Front axle diameter differs from fork axle diameter"
        );

        let headset = snapshot(
            "headset",
            json!({"upper_headset_stack_mm": 9.}),
            json!({"upper_shis":"IS42/31.8"}),
        );
        let err = apply(&doc, "headset", &headset, &Value::Null, &resources).unwrap_err();
        assert_eq!(err.message, "Catalog headset SHIS does not match the fork");
    }
}
