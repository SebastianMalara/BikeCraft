//! Plan one validated frame-family replacement before Studio records it in history.
use crate::{
    assembly, documents, geometry, models, projects, special_frames, CoreError, CoreResult,
    Resources,
};
use serde_json::{json, Value};

fn frame(document: &Value) -> &Value {
    document.get("frame").unwrap_or(document)
}

fn validate(candidate: &Value, resources: &Resources) -> CoreResult<Value> {
    if candidate.get("assembly_version").is_some() {
        assembly::solve(candidate, resources)?;
        return assembly::normalize(candidate);
    }
    let doc = documents::load_document(candidate)?;
    if doc["special_frame"].is_object() || doc["geometry"]["longtail"].is_object() {
        special_frames::resolve(&doc, resources)?;
    } else {
        geometry::solve(&models::frame_spec(&doc["geometry"])?, resources)?;
    }
    Ok(doc)
}

fn populated(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Object(fields) => !fields.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    }
}

const COMPONENTS: &[&str] = &[
    "wheels",
    "front_end",
    "seating",
    "drivetrain",
    "brakes",
    "rider",
    "accessories",
    "fenders",
    "pump",
    "rack",
    "cables",
    "cargo",
    "mass_properties",
    "component_presets",
];

fn report(source: &Value, target: Value) -> Value {
    let before = frame(source);
    let after = frame(&target);
    let mut reset = Vec::new();
    let mut kept = Vec::new();
    for (key, value) in before["geometry"].as_object().unwrap() {
        if !populated(value) || value == &after["geometry"][key] || key == "source_id" {
            continue;
        }
        reset.push(key.as_str());
    }
    for key in [
        "special_frame",
        "constraints",
        "drawing_annotations",
        "appearance",
        "headset_standard",
    ] {
        if populated(&before[key]) && before[key] != after[key] {
            reset.push(key);
        }
    }
    for &key in COMPONENTS {
        if populated(&source[key]) {
            if source[key] == target[key] {
                kept.push(key);
            } else {
                reset.push(key);
            }
        }
    }
    json!({"document":target,"reset":reset,"kept_components":kept})
}

fn restore_geometry(
    source: &Value,
    target: Value,
    family: &str,
    configuration: &Value,
    resources: &Resources,
) -> Value {
    let mut keys: Vec<_> = documents::NUMERIC
        .iter()
        .copied()
        .chain(["top_tube", "down_tube", "source_id", "joining"])
        .filter(|key| source["geometry"][key] != target["geometry"][key])
        .filter(|key| {
            // Cargo reach/stack, wheel and fork dimensions locate the remote steering head.
            if (crate::front_cargo::is_family(family)
                || source["geometry"]["front_cargo"].is_object())
                && matches!(
                    *key,
                    "reach"
                        | "stack"
                        | "head_angle"
                        | "head_length"
                        | "head_od"
                        | "head_id"
                        | "fork_length"
                        | "fork_offset"
                        | "lower_headset_stack"
                        | "front_bsd"
                        | "rear_bsd"
                        | "front_tire_height"
                        | "rear_tire_height"
                        | "rear_tire_width"
                        | "bb_drop"
                        | "chainstay"
                        | "top_joint_inset"
                        | "down_joint_inset"
                )
            {
                return false;
            }
            // The Tandem launch controls explicitly set the rear seat tube.
            if family == "tandem"
                && match *key {
                    "seat_length" => configuration.get("stoker_seat_length_mm").is_some(),
                    "seat_angle" => configuration.get("stoker_seat_angle_deg").is_some(),
                    _ => false,
                }
            {
                return false;
            }
            !(family == "longtail"
                && crate::longtail_project::GEOMETRY_FIELDS.contains(key)
                && !matches!(*key, "reach" | "stack" | "head_angle"))
        })
        .collect();
    if family == "ordinary" {
        keys.extend([
            "seat_sleeve",
            "seat_sleeve_lower",
            "seat_slot",
            "gussets",
            "tube_overrides",
            "chainstay_layout",
        ]);
        if source["geometry"]["longtail"].is_null() && source["geometry"]["front_cargo"].is_null() {
            keys.push("rear_triangle");
        }
    }
    let copy = |doc: &mut Value, key: &str| {
        if let Some(value) = source["geometry"].get(key) {
            doc["geometry"][key] = value.clone();
            if let Some(evidence) = source["evidence"].get(key) {
                doc["evidence"][key] = evidence.clone();
            }
        }
    };
    let mut all = target.clone();
    for key in &keys {
        copy(&mut all, key);
    }
    geometry::follow_cargo_clamp(&mut all["geometry"], Some(&target["geometry"]));
    let mut result = if let Ok(doc) = validate(&all, resources) {
        doc
    } else {
        // Individually incompatible inherited values cannot invalidate the destination preset.
        let mut accepted = target;
        for key in keys {
            let mut next = accepted.clone();
            copy(&mut next, key);
            geometry::follow_cargo_clamp(&mut next["geometry"], Some(&accepted["geometry"]));
            if let Ok(doc) = validate(&next, resources) {
                accepted = doc;
            }
        }
        accepted
    };
    for key in [
        "appearance",
        "drawing_annotations",
        "dimension_layout",
        "inspection",
        "studies",
    ] {
        if let Some(value) = source.get(key) {
            let mut next = result.clone();
            next[key] = value.clone();
            if let Ok(doc) = validate(&next, resources) {
                result = doc;
            }
        }
    }
    // D10: the declaration survives only when the target keeps the head tube
    // bore; a conversion that clears it drops the declaration (and `report`
    // lists the reset before Apply).
    if source["geometry"]["head_id"] == result["geometry"]["head_id"] {
        if let Some(value) = source.get("headset_standard") {
            let mut next = result.clone();
            next["headset_standard"] = value.clone();
            if let Ok(doc) = validate(&next, resources) {
                result = doc;
            }
        }
    }
    result["origin_format"] = source["origin_format"].clone();
    for (key, evidence) in source["evidence"].as_object().into_iter().flatten() {
        if source["geometry"].get(key).is_some()
            && source["geometry"][key] == result["geometry"][key]
        {
            result["evidence"][key] = evidence.clone();
        }
    }
    // Member material retention: one shared function filters the map to the
    // members that exist in the new design and sets or removes it in place.
    models::retain_member_materials(source, &mut result);
    result
}

fn mount(source: &Value, target: Value, resources: &Resources) -> Value {
    if source.get("assembly_version").is_none() || target["special_frame"].is_object() {
        return target;
    }
    let mut candidate = source.clone();
    candidate["frame"] = target.clone();
    // Mounted wheels and suspension can override the cargo layout even when an
    // assembly is mechanically valid. Keep each wheel only if it fits the preset.
    let material_cargo =
        target["geometry"]["front_cargo"].is_object() || target["geometry"]["longtail"].is_object();
    if material_cargo {
        let Ok(preset) = assembly::promote_document(&target) else {
            return target;
        };
        for side in ["front", "rear"] {
            let wheel = &source["wheels"][side];
            let replacement = &preset["wheels"][side];
            let incompatible = ["tire_bsd_mm", "tire_height_mm"]
                .iter()
                .any(|&k| wheel[k] != replacement[k])
                || side == "rear"
                    && ["hub_old_mm", "tire_width_mm"]
                        .iter()
                        .any(|&k| wheel[k] != replacement[k]);
            if incompatible {
                candidate["wheels"][side] = replacement.clone();
            }
        }
    }
    let compatible = |doc: &Value| -> CoreResult<Value> {
        if material_cargo
            && doc["front_end"]["suspension"].is_object()
            && assembly::effective_geometry(doc)?["fork_length"]
                != target["geometry"]["fork_length"]
        {
            return Err(CoreError::validation(
                "Mounted suspension changes the cargo fork length",
            ));
        }
        validate(doc, resources)
    };
    if let Ok(doc) = compatible(&candidate) {
        return doc;
    }
    let base = json!({"frame":target, "assembly_version":1, "wheels":candidate["wheels"]});
    let Ok(mut accepted) = validate(&base, resources) else {
        return target;
    };
    for &key in &COMPONENTS[1..] {
        if populated(&source[key]) {
            let mut next = accepted.clone();
            next[key] = source[key].clone();
            if let Ok(doc) = compatible(&next) {
                accepted = doc;
            }
        }
    }
    accepted
}

pub(crate) fn change(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    if payload.as_object().unwrap().keys().any(|k| {
        ![
            "change_type",
            "family",
            "variant",
            "document",
            "configuration",
        ]
        .contains(&k.as_str())
    }) {
        return Err(CoreError::validation(
            "Frame type changes accept only the destination family and variant",
        ));
    }
    let source = crate::object_member(payload, "document")?;
    let source = if source.get("assembly_version").is_some() {
        assembly::normalize(source)?
    } else {
        documents::load_document(source)?
    };
    let before = frame(&source);
    let family = payload["family"]
        .as_str()
        .ok_or_else(|| CoreError::validation("Missing frame family"))?;
    let variant = &payload["variant"];
    let cargo = crate::front_cargo::is_family(family);
    if payload.get("configuration").is_some() && !cargo && !matches!(family, "tandem" | "longtail")
    {
        return Err(CoreError::validation(
            "Dimensions require a compatible frame type",
        ));
    }
    let mut target = if family == "ordinary" {
        let catalog = special_frames::catalog();
        let definition = catalog["variants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == *variant && v["id"] != "study")
            .ok_or_else(|| CoreError::validation("Unknown frame topology"))?;
        let topology = definition
            .get("ordinary_topology")
            .unwrap_or(&definition["topology"]);
        let edit = json!({"changes":{"topology":topology}});
        if before["special_frame"].is_null()
            && before["geometry"]["longtail"].is_null()
            && before["geometry"]["front_cargo"].is_null()
        {
            if let Ok(doc) = assembly::apply_geometry(&source, &edit, resources)
                .and_then(|candidate| validate(&candidate, resources))
            {
                return Ok(report(&source, doc));
            }
        }
        let base =
            projects::new_family_base("gravel", before["geometry"]["name"].as_str(), resources)?;
        projects::apply_geometry(&base, &edit, resources)?
    } else {
        let mut request =
            json!({"family":family,"variant":variant,"name":before["geometry"]["name"]});
        if cargo {
            if let Some(configuration) = payload.get("configuration") {
                if configuration.get("front_offset_x_mm").is_some() {
                    return Err(CoreError::validation(
                        "Select material front cargo dimensions",
                    ));
                }
                request["configuration"] = configuration.clone();
            }
        } else if matches!(family, "tandem" | "longtail") {
            if let Some(configuration) = payload.get("configuration") {
                request["configuration"] = configuration.clone();
            }
        }
        let config = if cargo {
            &Value::Null
        } else if family == "longtail" {
            payload
                .get("configuration")
                .unwrap_or(&before["geometry"]["longtail"])
        } else if before["special_frame"]["family"] == family {
            &before["special_frame"]["configuration"]
        } else {
            &Value::Null
        };
        let mut default = special_frames::apply(&request, resources)?;
        // A stored configuration can be a second candidate, but a Longtail
        // request can already carry exactly those inputs in the first solve.
        if config.is_object() && request.get("configuration") != Some(config) {
            request["configuration"] = config.clone();
            if let Ok(configured) = special_frames::apply(&request, resources) {
                default = configured;
            }
        }
        default["document"].take()
    };
    target = restore_geometry(before, target, family, &payload["configuration"], resources);
    let target = mount(&source, target, resources);
    Ok(report(&source, target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_type_change_carries_the_declaration_only_when_the_head_tube_is_kept() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let change_to = |source: &Value, family: &str, variant: &str| {
            change(
                &json!({"document":source,"family":family,"variant":variant,"change_type":true}),
                &resources,
            )
            .unwrap()
        };
        let declaration = json!({"upper": "ZS44/28.6", "lower": "EC44/30"});
        let mut base = projects::new("road", Some("Edited frame"), &resources).unwrap();
        // A 34 mm bore (EC34): the cargo conversions below keep their own
        // preset bore instead of inheriting this one.
        base["geometry"]["head_id"] = json!(34.0);
        base["headset_standard"] = declaration.clone();

        // An ordinary retopology keeps the bore: the declaration rides along
        // and the reset report does not list it.
        let plan = change_to(&base, "ordinary", "step-through");
        assert_eq!(plan["document"]["geometry"]["head_id"], json!(34.0));
        assert_eq!(plan["document"]["headset_standard"], declaration);
        assert!(!plan["reset"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "headset_standard"));

        // A family that keeps the bore carries the declaration through the
        // geometry restore (D10).
        let plan = change_to(&base, "tandem", "diamond");
        assert_eq!(
            plan["document"]["geometry"]["head_id"],
            json!(34.0),
            "premise: tandem inherits the bore"
        );
        assert_eq!(plan["document"]["headset_standard"], declaration);

        // A conversion that clears the bore drops the declaration and lists
        // the reset before Apply (D10).
        let plan = change_to(&base, "long_john", "diamond");
        assert_ne!(
            plan["document"]["geometry"]["head_id"],
            json!(34.0),
            "premise: long_john clears the bore"
        );
        assert!(plan["document"].get("headset_standard").is_none());
        assert!(plan["reset"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "headset_standard"));
    }

    #[test]
    fn every_family_and_variant_pair_can_replace_an_edited_document() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let change_to = |source: &Value, family, variant| {
            change(
                &json!({"document":source,"family":family,"variant":variant,"change_type":true}),
                &resources,
            )
            .unwrap()
        };
        let base = projects::new("road", Some("Edited frame"), &resources).unwrap();
        let variants = ["diamond", "step-through", "mixte", "branched"];
        let families = ["ordinary", "longtail", "tandem", "long_john", "wheel_deck"];
        for from in families {
            for from_variant in variants {
                let mut source = change_to(&base, from, from_variant)["document"].clone();
                source["constraints"]["frame_locked"] = json!(true);
                source["constraints"]["locked_fields"] = json!(["reach"]);
                for to in families {
                    for to_variant in variants {
                        let undo = source.clone();
                        let plan = change_to(&source, to, to_variant);
                        let target = &plan["document"];
                        assert_eq!(validate(target, &resources).unwrap(), *target);
                        if !crate::front_cargo::is_family(from)
                            && !crate::front_cargo::is_family(to)
                        {
                            assert_eq!(target["geometry"]["reach"], source["geometry"]["reach"]);
                        }
                        assert_eq!(target["geometry"]["name"], "Edited frame");
                        if to == "ordinary" {
                            assert!(
                                target["special_frame"].is_null()
                                    && target["geometry"]["longtail"].is_null()
                                    && target["geometry"]["front_cargo"].is_null()
                            );
                        } else {
                            let resolved = special_frames::resolve(target, &resources).unwrap();
                            assert_eq!(resolved["family"], to);
                            assert_eq!(resolved["variant"], to_variant);
                        }
                        assert_eq!(source, undo);
                        assert_eq!(validate(&undo, &resources).unwrap(), source);
                    }
                }
            }
        }
    }

    #[test]
    fn type_change_applies_longtail_and_tandem_launch_dimensions() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let source = projects::new("road", Some("Configured type"), &resources).unwrap();
        let longtail_configuration: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-559-406-study.json"
        ))
        .unwrap();
        let longtail = change(
            &json!({
                "document":source,"family":"longtail","variant":"branched",
                "configuration":longtail_configuration,"change_type":true
            }),
            &resources,
        )
        .unwrap();
        assert_eq!(
            longtail["document"]["geometry"]["longtail"]["deck_length_mm"].as_f64(),
            Some(800.0)
        );
        assert_eq!(
            validate(&longtail["document"], &resources).unwrap(),
            longtail["document"]
        );

        let source = projects::new("road", Some("Configured type"), &resources).unwrap();
        let tandem = change(
            &json!({
                "document":source,"family":"tandem","variant":"mixte",
                "configuration":{"boom_x_mm":805},"change_type":true
            }),
            &resources,
        )
        .unwrap();
        assert_eq!(tandem["document"]["geometry"]["tandem_variant"], "mixte");
        assert_eq!(
            tandem["document"]["geometry"]["topology"]["joints"][0]["position_mm"][0].as_f64(),
            Some(805.0)
        );
        assert_eq!(
            validate(&tandem["document"], &resources).unwrap(),
            tandem["document"]
        );
    }
}
