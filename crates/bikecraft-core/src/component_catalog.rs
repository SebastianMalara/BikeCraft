//! Apply the published subset of a component while retaining its project snapshot.
use crate::{assembly, frontend::matching_dimensions, CoreError, CoreResult, Resources};
use serde_json::{json, Map, Value};

fn fail<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::geometry(message))
}

fn catalog_input(path: &'static str, message: &'static str) -> CoreError {
    CoreError::new("validation_error", path, message)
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

/// The band a declared SHIS nominal and a checked fork dimension must agree
/// within (D9): a verified 39.8 mm seat accepts a `/40` code.
pub const SHIS_FIT_BAND_MM: f64 = 0.25;

/// The fork dimension a declared SHIS mate is checked against.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShisDatum {
    /// Upper end: the fork steerer diameter.
    Steerer,
    /// Lower end: the fork crown-race seat.
    CrownRaceSeat,
}

/// The outcome of checking one declared end against the fork data.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ShisMateFit {
    /// The mate agrees with the checked dimension within the band.
    Match {
        datum: ShisDatum,
        declared: f64,
        actual: f64,
    },
    /// The mate conflicts with a published catalogue dimension beyond the band.
    Mismatch {
        datum: ShisDatum,
        declared: f64,
        actual: f64,
    },
    /// The dimension is not published (a mount default or a hand-typed value):
    /// warn, never refuse.
    Warning {
        datum: ShisDatum,
        declared: f64,
        actual: f64,
    },
    /// No dimension to check against: the missing datum is named.
    Unknown { datum: ShisDatum },
}

/// One declared end: the bore check against the frame head tube, then the mate.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ShisEndFit {
    /// The declared bore disagrees with the frame `head_id` beyond the band.
    pub bore_warning: bool,
    pub mate: ShisMateFit,
}

/// The fit of a manual `headset_standard` declaration against the fork data.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ManualShisFit {
    pub upper: Option<ShisEndFit>,
    pub lower: Option<ShisEndFit>,
}

impl ManualShisFit {
    /// A published mismatch refuses the Apply; warnings and missing data never do.
    pub fn refused(&self) -> bool {
        [self.upper, self.lower]
            .iter()
            .flatten()
            .any(|end| matches!(end.mate, ShisMateFit::Mismatch { .. }))
    }
}

/// The bore and mate of an offered SHIS code (`ZS44/28.6` → 44.0, 28.6).
fn shis_code(code: &str) -> Option<(f64, f64)> {
    let (bore, mate) = code.split_once('/')?;
    let bore = ["IS", "ZS", "EC"]
        .iter()
        .find_map(|prefix| bore.strip_prefix(prefix))?
        .parse()
        .ok()?;
    Some((bore, mate.parse().ok()?))
}

/// Check a manual SHIS declaration against the fork data of `document`.
///
/// `applying` is the catalogue fork snapshot being applied right now (the
/// `component.catalog_apply` fork path): its published dimensions are what the
/// model will carry, so they can refuse. Without it the document's own bound
/// fork snapshot and modelled values are used (the app's Apply path): only a
/// published dimension of the bound snapshot can refuse, and a model steerer
/// hand-edited away from its published value downgrades the upper check to a
/// warning (D9). Missing data never refuses.
pub fn manual_shis_fit(
    document: &Value,
    declaration: &Value,
    applying: Option<&Value>,
) -> ManualShisFit {
    let frame = document
        .get("frame")
        .filter(|v| v.is_object())
        .unwrap_or(document);
    let head_id = frame["geometry"]["head_id"].as_f64();
    let bound = applying.or_else(|| {
        let binding = &document["component_presets"]["fork"];
        is_snapshot(binding).then_some(binding)
    });
    let published = |pointer: &str| {
        bound
            .and_then(|snapshot| snapshot.pointer(pointer))
            .and_then(Value::as_f64)
    };
    let model_steerer = document["front_end"]["steerer_diameter_mm"].as_f64();
    let end = |code: Option<&Value>,
               datum: ShisDatum,
               actual: Option<f64>,
               verified: bool|
     -> Option<ShisEndFit> {
        let (bore, mate) = shis_code(code?.as_str()?)?;
        let bore_warning = head_id.is_some_and(|id| (bore - id).abs() > SHIS_FIT_BAND_MM);
        let mate = match actual {
            Some(actual) if (mate - actual).abs() <= SHIS_FIT_BAND_MM => ShisMateFit::Match {
                datum,
                declared: mate,
                actual,
            },
            Some(actual) if verified => ShisMateFit::Mismatch {
                datum,
                declared: mate,
                actual,
            },
            Some(actual) => ShisMateFit::Warning {
                datum,
                declared: mate,
                actual,
            },
            None => ShisMateFit::Unknown { datum },
        };
        Some(ShisEndFit { bore_warning, mate })
    };
    // Upper: the published steerer of the bound (or applying) fork snapshot;
    // a model steerer hand-edited away from it counts as hand-typed (D9).
    let upper_published = published("/interfaces/upper_steerer")
        .or_else(|| published("/parameters/steerer_diameter_mm"));
    let (upper_actual, upper_verified) = if applying.is_some() {
        (upper_published, true)
    } else if let (Some(published), Some(model)) = (upper_published, model_steerer) {
        if (model - published).abs() > SHIS_FIT_BAND_MM {
            (Some(model), false)
        } else {
            (Some(published), true)
        }
    } else {
        (upper_published.or(model_steerer), upper_published.is_some())
    };
    // Lower: only the bound snapshot publishes a crown-race seat; the model
    // carries no such dimension, so without it there is nothing to check.
    let lower_actual = published("/interfaces/crown_race_seat");
    ManualShisFit {
        upper: end(
            declaration.get("upper"),
            ShisDatum::Steerer,
            upper_actual,
            upper_verified,
        ),
        lower: end(
            declaration.get("lower"),
            ShisDatum::CrownRaceSeat,
            lower_actual,
            lower_actual.is_some(),
        ),
    }
}

fn apply_derailleur(
    document: &Value,
    slot: &str,
    reference: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let id = reference["id"].as_str().ok_or_else(|| {
        catalog_input("/payload/snapshot/id", "Catalog derailleur requires an ID")
    })?;
    resources.drivetrain_component(id, slot).map_err(|_| {
        catalog_input(
            "/payload/snapshot/id",
            "Unknown catalog derailleur for this slot",
        )
    })?;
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
        .ok_or_else(|| {
            catalog_input(
                "/payload/snapshot/parameters",
                "Catalog component has no published preset fields",
            )
        })?;
    if !is_snapshot(snapshot)
        || ["id", "brand", "model", "variant"].iter().any(|key| {
            snapshot[key]
                .as_str()
                .is_none_or(|value| value.trim().is_empty())
        })
    {
        return Err(catalog_input(
            "/payload/snapshot/id",
            "Invalid catalog component identity",
        ));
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
        _ => {
            return Err(catalog_input(
                "/payload/slot",
                "Unknown catalog component slot",
            ))
        }
    };
    if measures.keys().any(|key| !params.contains(&key.as_str())) {
        return Err(catalog_input(
            "/payload/snapshot/parameters",
            "Invalid catalog component parameters",
        ));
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
            for (end, wanted, part, actual) in [
                (
                    "headset_upper",
                    shis_mate(&headset["upper_shis"]).or_else(|| headset["upper_steerer"].as_f64()),
                    "steerer",
                    steerer,
                ),
                (
                    "headset_lower",
                    shis_mate(&headset["lower_shis"])
                        .or_else(|| headset["headset_crown_race"].as_f64()),
                    "crown_seat",
                    fork["interfaces"]["crown_race_seat"].as_f64(),
                ),
            ] {
                if !matches_if_known(wanted, actual) {
                    return Err(CoreError::geometry(
                        "Catalog headset SHIS does not match the fork",
                    )
                    .mismatch(part, actual, end, wanted));
                }
            }
        }
        _ => {}
    }
    // A manual declaration already on the frame is checked against the
    // catalogue fork being applied (D9): its published dimensions can refuse.
    // A bound catalogue headset wins every check (D3), so it skips this.
    if slot == "fork" && !is_snapshot(&bindings["headset"]) {
        let declaration = &doc["frame"]["headset_standard"];
        if declaration
            .as_object()
            .is_some_and(|fields| !fields.is_empty())
        {
            let fit = manual_shis_fit(&doc, declaration, Some(snapshot));
            for (end, side) in [("headset_upper", fit.upper), ("headset_lower", fit.lower)] {
                if let Some(ShisMateFit::Mismatch {
                    datum,
                    declared,
                    actual,
                }) = side.map(|side| side.mate)
                {
                    let part = match datum {
                        ShisDatum::Steerer => "steerer",
                        ShisDatum::CrownRaceSeat => "crown_seat",
                    };
                    return Err(CoreError::geometry(
                        "Manual headset standard does not match the catalog fork",
                    )
                    .mismatch(part, actual, end, declared));
                }
            }
        }
    }
    if slot == "hub_rear" {
        if let Some((axle, hole)) = measures
            .get("axle_diameter_mm")
            .and_then(Value::as_f64)
            .zip(doc["frame"]["geometry"]["rear_triangle"]["dropouts"]["axle_diameter_mm"].as_f64())
            .filter(|(axle, hole)| *axle > hole + 1e-6)
        {
            return Err(CoreError::geometry(
                "Rear hub axle diameter exceeds the declared dropout hole.",
            )
            .mismatch("hub_axle", axle, "dropout_hole", hole));
        }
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
            return Err(
                CoreError::geometry("Catalog rotor mount does not match the hub").mismatch_words(
                    "rotor",
                    if slot.starts_with("rotor_") {
                        new_mount
                    } else {
                        other_mount
                    }
                    .unwrap_or_default(),
                    "hub_mount",
                    if slot.starts_with("rotor_") {
                        other_mount
                    } else {
                        new_mount
                    }
                    .unwrap_or_default(),
                ),
            );
        }
    }
    if let Some(side) = sides(slot, "rotor_").or_else(|| sides(slot, "caliper_")) {
        let brake = &doc["brakes"][side];
        if brake.is_null() || brake["kind"] == "rim" {
            return Err(
                CoreError::geometry("Configure a disc brake on this wheel first").refused(
                    "disc_first",
                    "",
                    "",
                    None,
                    None,
                ),
            );
        }
        if slot.starts_with("caliper_")
            && bindings[slot] != *snapshot
            && measures["mount_family"] != brake["mount_family"]
            && !(measures["mount_family"] == "flat_mount" && brake["mount_family"] == "flat_thru")
        {
            return Err(CoreError::geometry(
                "Catalog caliper mount does not match the configured brake",
            )
            .mismatch_words(
                "caliper",
                measures["mount_family"].as_str().unwrap_or_default(),
                "brake",
                brake["mount_family"].as_str().unwrap_or_default(),
            ));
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
                    .ok_or_else(|| {
                        catalog_input("/payload/gear_rows", "Invalid catalog gear rows")
                    })?;
                let teeth = Value::Array(rows.iter().map(|row| row["teeth"].clone()).collect());
                if measures
                    .get(teeth_key)
                    .is_some_and(|expected| *expected != teeth)
                {
                    return Err(CoreError::geometry(
                        "Catalog tooth counts do not match the new gear rows",
                    )
                    .mismatch_words(
                        "teeth_part",
                        &measures[teeth_key].to_string(),
                        "teeth_rows",
                        &teeth.to_string(),
                    ));
                }
                if let Some(line) = measures.get("chainline_mm").and_then(Value::as_f64) {
                    let mean = rows
                        .iter()
                        .map(|row| row["chainline_mm"].as_f64().unwrap_or(f64::NAN))
                        .sum::<f64>()
                        / rows.len() as f64;
                    if !matching_dimensions(line, mean) {
                        return Err(CoreError::geometry(
                            "Catalog chainline does not match the new gear rows",
                        )
                        .mismatch(
                            "chainline_part",
                            line,
                            "chainline_rows",
                            mean,
                        ));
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
    if slot == "headset" {
        // A catalogue headset wins over a manual declaration (D3): the same
        // step that binds it removes the declaration from the frame.
        if let Some(frame) = doc.get_mut("frame").and_then(Value::as_object_mut) {
            frame.remove("headset_standard");
        }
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

    #[test]
    fn manual_declaration_fit_follows_fork_data_provenance() {
        let (doc, _) = fixture();
        // A bound catalogue fork publishes both dimensions: a verified 39.8 mm
        // seat accepts the /40 code within the shared band (D9).
        let mut bound = doc.clone();
        bound["component_presets"] = json!({"fork": snapshot(
            "fork",
            json!({"steerer_diameter_mm": 28.6}),
            json!({"upper_steerer": 28.6, "crown_race_seat": 39.8}),
        )});
        let fit = manual_shis_fit(
            &bound,
            &json!({"upper": "ZS44/28.6", "lower": "IS52/40"}),
            None,
        );
        assert!(!fit.refused());
        assert!(matches!(fit.upper.unwrap().mate, ShisMateFit::Match { .. }));
        assert!(matches!(fit.lower.unwrap().mate, ShisMateFit::Match { .. }));
        // The bore check compares each end with the single frame head_id (44).
        assert!(!fit.upper.unwrap().bore_warning);
        assert!(fit.lower.unwrap().bore_warning);

        // A published dimension beyond the band refuses.
        let fit = manual_shis_fit(&bound, &json!({"lower": "EC44/30"}), None);
        assert!(fit.refused());
        assert!(matches!(
            fit.lower.unwrap().mate,
            ShisMateFit::Mismatch { .. }
        ));

        // A model steerer hand-edited away from its published value downgrades
        // the upper check to a warning: never a refusal (D9).
        let mut edited = bound.clone();
        edited["front_end"]["steerer_diameter_mm"] = json!(31.8);
        let fit = manual_shis_fit(&edited, &json!({"upper": "ZS44/28.6"}), None);
        assert!(!fit.refused());
        assert!(matches!(
            fit.upper.unwrap().mate,
            ShisMateFit::Warning { .. }
        ));

        // No bound fork: the modelled steerer is a default or hand-typed, so it
        // can only warn; the crown-race seat has no datum at all.
        let fit = manual_shis_fit(
            &doc,
            &json!({"upper": "ZS44/28.6", "lower": "IS52/40"}),
            None,
        );
        assert!(!fit.refused());
        assert!(matches!(fit.upper.unwrap().mate, ShisMateFit::Match { .. }));
        assert!(matches!(
            fit.lower.unwrap().mate,
            ShisMateFit::Unknown { .. }
        ));
        let mut typed = doc.clone();
        typed["front_end"]["steerer_diameter_mm"] = json!(31.8);
        let fit = manual_shis_fit(&typed, &json!({"upper": "ZS44/28.6"}), None);
        assert!(!fit.refused());
        assert!(matches!(
            fit.upper.unwrap().mate,
            ShisMateFit::Warning { .. }
        ));

        // The applying path judges the incoming snapshot's published dimensions.
        let fork = snapshot(
            "fork",
            json!({"steerer_diameter_mm": 28.6}),
            json!({"crown_race_seat": 30.}),
        );
        let fit = manual_shis_fit(&doc, &json!({"lower": "IS52/40"}), Some(&fork));
        assert!(fit.refused());
        let fork = snapshot(
            "fork",
            json!({"steerer_diameter_mm": 28.6}),
            json!({"crown_race_seat": 39.8}),
        );
        let fit = manual_shis_fit(&doc, &json!({"lower": "IS52/40"}), Some(&fork));
        assert!(!fit.refused());
        // No published datum on the incoming snapshot: nothing to refuse with.
        let fork = snapshot("fork", json!({"steerer_diameter_mm": 28.6}), json!({}));
        let fit = manual_shis_fit(&doc, &json!({"lower": "IS52/40"}), Some(&fork));
        assert!(!fit.refused());
        assert!(matches!(
            fit.lower.unwrap().mate,
            ShisMateFit::Unknown { .. }
        ));
    }

    #[test]
    fn catalog_fork_apply_checks_a_saved_manual_declaration() {
        let (doc, resources) = fixture();
        let mut doc = doc;
        doc["frame"]["headset_standard"] = json!({"lower": "IS52/40"});
        let parameters = json!({
            "fork_length": 400., "fork_offset": 50., "steerer_diameter_mm": 28.6,
            "fork_hub_old_mm": 100., "fork_axle_diameter_mm": 10.,
        });
        // A verified 39.8 mm seat accepts /40 through the catalogue entry point.
        let fork = snapshot("fork", parameters.clone(), json!({"crown_race_seat": 39.8}));
        let applied = apply(&doc, "fork", &fork, &Value::Null, &resources).unwrap();
        assert_eq!(
            applied["document"]["frame"]["headset_standard"]["lower"],
            "IS52/40"
        );
        // A published 30 mm seat refuses the /40 declaration.
        let fork = snapshot("fork", parameters, json!({"crown_race_seat": 30.}));
        let err = apply(&doc, "fork", &fork, &Value::Null, &resources).unwrap_err();
        assert_eq!(
            err.message,
            "Manual headset standard does not match the catalog fork"
        );
        // A bound catalogue headset wins every check (D3): the manual
        // declaration is not consulted while it stands, so the fork whose
        // published seat matches the catalogue headset applies even though the
        // manual /40 declaration would refuse it.
        let mut with_headset = doc.clone();
        with_headset["component_presets"] = json!({"headset": snapshot(
            "headset",
            json!({"upper_headset_stack_mm": 10., "lower_headset_stack": 12.}),
            json!({"upper_shis": "ZS44/28.6", "lower_shis": "EC44/30"}),
        )});
        let fork = snapshot(
            "fork",
            json!({
                "fork_length": 400., "fork_offset": 50., "steerer_diameter_mm": 28.6,
                "fork_hub_old_mm": 100., "fork_axle_diameter_mm": 10.,
            }),
            json!({"crown_race_seat": 30.}),
        );
        let applied = apply(&with_headset, "fork", &fork, &Value::Null, &resources).unwrap();
        assert_eq!(
            applied["document"]["frame"]["headset_standard"]["lower"],
            "IS52/40"
        );
    }

    #[test]
    fn catalog_headset_apply_removes_the_manual_declaration() {
        let (doc, resources) = fixture();
        let mut doc = doc;
        doc["frame"]["headset_standard"] = json!({"upper": "ZS44/28.6", "lower": "EC44/30"});
        let headset = snapshot(
            "headset",
            json!({"upper_headset_stack_mm": 10., "lower_headset_stack": 12.}),
            json!({"upper_shis": "ZS44/28.6", "lower_shis": "EC44/30"}),
        );
        let applied = apply(&doc, "headset", &headset, &Value::Null, &resources).unwrap();
        assert!(applied["document"]["frame"]
            .get("headset_standard")
            .is_none());
        assert_eq!(
            applied["document"]["component_presets"]["headset"]["id"],
            "headset"
        );
        // The declaration alone never blocks applying a catalogue headset.
        let mut bare = doc.clone();
        bare["frame"]
            .as_object_mut()
            .unwrap()
            .remove("headset_standard");
        assert!(apply(&bare, "headset", &headset, &Value::Null, &resources).is_ok());
    }
}
