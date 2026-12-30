//! Canonical mass report for the eight frame members covered by
//! `FrameSpec::member_materials`, and the closed known-stock alloy table.
//!
//! Only the small lookup helpers are called from primary WASM code (`joining`,
//! section inspector). The report builder (`report`, `report_for_document`) is
//! kept behind the deferred door on WASM and called on native `frame.workshop`
//! and PDF exports.

use std::{collections::BTreeMap, f64::consts::PI};

use serde_json::{json, Value};

use crate::{
    assembly, documents, geometry, joining,
    models::{self, FrameSpec, Tube},
    parts, special_frames,
    tubing::TubeMaterial,
    CoreResult, Resources,
};

/// Panel / report order for the eight members covered by `member_materials`.
pub const REPORT_ORDER: &[&str] = &[
    "head_tube",
    "seat_left",
    "seat_drive",
    "chain_left",
    "chain_drive",
    "chain_bridge",
    "seat_bridge",
    "steering_column",
];

/// Closed allowlist of Reynolds OEM 2019 families confirmed as steel.
/// A future non-steel family under the same `source_id` stays unknown.
pub const REYNOLDS_STEEL_FAMILIES: &[&str] =
    &["525", "631", "725", "853", "853 Pro Team", "921", "953"];

/// Parse a canonical material name into [`TubeMaterial`].
pub fn parse_material(name: &str) -> Option<TubeMaterial> {
    match name {
        "steel" => Some(TubeMaterial::Steel),
        "aluminium" => Some(TubeMaterial::Aluminium),
        "titanium" => Some(TubeMaterial::Titanium),
        "carbon" => Some(TubeMaterial::Carbon),
        _ => None,
    }
}

/// Canonical snake_case name of a [`TubeMaterial`].
pub fn material_name(material: TubeMaterial) -> &'static str {
    match material {
        TubeMaterial::Steel => "steel",
        TubeMaterial::Aluminium => "aluminium",
        TubeMaterial::Titanium => "titanium",
        TubeMaterial::Carbon => "carbon",
    }
}

/// Density basis identifier for a [`TubeMaterial`].
/// Carbon is a nominal composite tube, never a laminate model.
pub fn density_basis(material: TubeMaterial) -> &'static str {
    match material {
        TubeMaterial::Steel => "nominal_steel",
        TubeMaterial::Aluminium => "nominal_aluminium",
        TubeMaterial::Titanium => "nominal_titanium",
        TubeMaterial::Carbon => "nominal_composite_not_laminate",
    }
}

/// Closed table mapping exact catalogue `source_id` (and `family` for
/// Reynolds OEM 2019) to alloy. Anything not listed is unknown (`None`).
pub fn straight_source_alloy(source_id: &str, family: Option<&str>) -> Option<&'static str> {
    match source_id {
        "columbus-2021"
        | "columbus-2024"
        | "columbus-2023-bent-stays"
        | "dedacciai-steel-2025"
        | "dedacciai-zero-2017" => Some("steel"),
        "tubes-133-reynolds-oem-2019" => match family {
            Some(f) if REYNOLDS_STEEL_FAMILIES.contains(&f) => Some("steel"),
            _ => None,
        },
        "tubes-133-dedacciai-aluminium-2017" => Some("aluminium"),
        "tubes-133-dedacciai-titanium-2024" => Some("titanium"),
        "tubes-133-nominal-round" => None,
        _ => None,
    }
}

/// Closed-table alloy lookup for a catalogue straight [`Tube`].
pub fn straight_tube_alloy(tube: &Tube) -> Option<&'static str> {
    straight_source_alloy(&tube.source_id, Some(&tube.family))
}

/// Alloy lookup for a saved bent stay's `catalog_tube.source`.
/// Accepts a bare recognized source ID or that exact ID followed by ` p. <page>`.
/// Unrecognized or ambiguous provenance returns `None`.
pub fn bent_stay_source_alloy(source: &str) -> Option<&'static str> {
    let id = match source.split_once(" p. ") {
        Some((id, page)) => {
            if page.is_empty() || !page.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            id
        }
        None => source,
    };
    straight_source_alloy(id, None)
}

/// Closed-table alloy lookup for a straight catalogue tube by SKU code.
pub fn stock_alloy(resources: &Resources, code: &str) -> Option<&'static str> {
    let tube = resources.tube(code).ok()?;
    straight_tube_alloy(tube)
}

/// Whether `spec` is a material Long John family project (§10 text 2).
/// A `wheel_deck` extra named `steering-column` is outside this feature.
pub fn is_long_john_spec(spec: &FrameSpec) -> bool {
    spec.front_cargo
        .as_ref()
        .is_some_and(|c| c.family == "long_john")
}

/// Whether `document` (frame, assembly, or legacy `special_frame`) is a Long
/// John family project (§10 text 2).
pub fn is_long_john_document(document: &Value) -> bool {
    let geometry = if document.get("assembly_version").is_some() {
        &document["frame"]["geometry"]
    } else {
        &document["geometry"]
    };
    geometry["front_cargo"]["family"] == "long_john"
        || document["special_frame"]["family"] == "long_john"
}

fn map_role(workshop_id: &str, long_john: bool) -> &str {
    match workshop_id {
        "chainstay_left" => "chain_left",
        "chainstay_drive" => "chain_drive",
        "seatstay_left" => "seat_left",
        "seatstay_drive" => "seat_drive",
        "extra_tube_steering-column" if long_john => "steering_column",
        other => other,
    }
}

/// Map a workshop cut-list member ID to its canonical role key for `spec`.
/// Maps `extra_tube_steering-column` to `steering_column` only on Long John
/// family projects (`wheel_deck` extras of the same name stay outside).
pub fn member_role_id_for<'a>(spec: &FrameSpec, workshop_id: &'a str) -> &'a str {
    map_role(workshop_id, is_long_john_spec(spec))
}

/// Map a workshop cut-list member ID to its canonical role key for `document`.
/// Maps `extra_tube_steering-column` to `steering_column` only on Long John
/// family projects (`wheel_deck` extras of the same name stay outside).
pub fn member_role_id_for_document<'a>(document: &Value, workshop_id: &'a str) -> &'a str {
    map_role(workshop_id, is_long_john_document(document))
}

/// Resolved material provenance for one member.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberMaterialInfo {
    pub effective: Option<TubeMaterial>,
    pub chosen: Option<TubeMaterial>,
    /// Independently resolved alloy from the pinned part or recognized catalogue
    /// source, *before* applying any `member_materials` override.
    pub stock_alloy: Option<TubeMaterial>,
    /// Original SKU code (unchanged even when `conflict` is true).
    pub stock_code: Option<String>,
    /// Original saved source text (unchanged even when `conflict` is true).
    pub stock_source: Option<String>,
    /// `"chosen"`, `"inferred_pin"`, `"inferred_stock"`, or `"unknown"`.
    pub source: &'static str,
    pub conflict: bool,
}

/// Resolve a member's effective material, independent stock alloy, SKU, source
/// text, provenance tag, and conflict flag.
pub fn member_material_info(
    spec: &FrameSpec,
    member: &str,
    resources: &Resources,
) -> MemberMaterialInfo {
    member_material_info_with_stay(spec, member, None, resources)
}

/// Single provenance resolver shared by `member_material_info` and `stay_row`.
/// Uses `spec` first; if the spec lacks a stay `catalog_tube`, falls back to
/// the resolved JSON stay's `catalog_tube` (for synthetic or resolved frames).
fn member_material_info_with_stay(
    spec: &FrameSpec,
    member: &str,
    resolved_stay_catalog: Option<&Value>,
    resources: &Resources,
) -> MemberMaterialInfo {
    let chosen = spec.member_materials.get(member).copied();
    let (stock_alloy, stock_code, stock_source, from_pin) = match member {
        "top_tube" | "down_tube" => {
            let code = if member == "top_tube" {
                &spec.top_tube.code
            } else {
                &spec.down_tube.code
            };
            if let Some(pin) = spec.parts_used.get(code) {
                let alloy = parts::tube_material(&pin["part"]["record"]).and_then(parse_material);
                (alloy, Some(code.clone()), None, true)
            } else {
                let tube = resources.tube(code).ok();
                let alloy = tube.and_then(straight_tube_alloy).and_then(parse_material);
                let source = tube.map(|t| t.source_id.clone());
                (alloy, Some(code.clone()), source, false)
            }
        }
        "chain_left" | "chain_drive" | "seat_left" | "seat_drive" => {
            let stay = spec
                .rear_triangle
                .as_ref()
                .and_then(|r| r.stays.get(member));
            if let Some(cat) = stay.and_then(|s| s.catalog_tube.as_ref()) {
                let alloy = bent_stay_source_alloy(&cat.source).and_then(parse_material);
                (
                    alloy,
                    Some(cat.code.clone()),
                    Some(cat.source.clone()),
                    false,
                )
            } else if let Some(cat) = resolved_stay_catalog.filter(|v| v.is_object()) {
                let code = cat["code"].as_str().map(str::to_owned);
                let source = cat["source"].as_str().map(str::to_owned);
                let alloy = source
                    .as_deref()
                    .and_then(bent_stay_source_alloy)
                    .and_then(parse_material);
                (alloy, code, source, false)
            } else {
                (None, None, None, false)
            }
        }
        _ => (None, None, None, false),
    };
    let (effective, source) = if let Some(m) = chosen {
        (Some(m), "chosen")
    } else if let Some(m) = stock_alloy {
        (
            Some(m),
            if from_pin {
                "inferred_pin"
            } else {
                "inferred_stock"
            },
        )
    } else {
        (None, "unknown")
    };
    let conflict = chosen.is_some() && stock_alloy.is_some() && chosen != stock_alloy;
    MemberMaterialInfo {
        effective,
        chosen,
        stock_alloy,
        stock_code,
        stock_source,
        source,
        conflict,
    }
}

fn positive_finite(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite() && *x > 0.0)
}

fn finish_row(
    member: &str,
    info: &MemberMaterialInfo,
    volume_mm3: Option<f64>,
    volume_source: Option<&'static str>,
    excluded: &[&'static str],
    volume_unavailable_reason: Option<&'static str>,
    target: Option<&'static str>,
) -> Value {
    let stock_alloy = info.stock_alloy.map(material_name);
    let conflict = if info.conflict {
        json!({
            "chosen": info.chosen.map(material_name),
            "stock_alloy": stock_alloy,
            "stock_code": info.stock_code,
            "stock_source": info.stock_source,
        })
    } else {
        Value::Null
    };
    let (basis, mass_g, density_g_cm3, density_basis_val, unavailable_reason) =
        match (volume_mm3, info.effective) {
            (None, _) => (
                "unavailable",
                None,
                None,
                None,
                volume_unavailable_reason.or(Some("geometry_unavailable")),
            ),
            (Some(_), None) => (
                "unavailable",
                None,
                None,
                None,
                Some("unknown_material_density"),
            ),
            (Some(v), Some(mat)) => {
                let d = mat.density_g_cm3();
                (
                    "modelled_stock",
                    Some(v * d / 1000.0),
                    Some(d),
                    Some(density_basis(mat)),
                    None,
                )
            }
        };
    let mut row = json!({
        "member": member,
        "volume_mm3": volume_mm3,
        "volume_source": volume_source,
        "basis": basis,
        "excluded": excluded,
        "material": info.effective.map(material_name),
        "material_source": info.source,
        "density_g_cm3": density_g_cm3,
        "density_basis": density_basis_val,
        "mass_g": mass_g,
        "unavailable_reason": unavailable_reason,
        "stock_alloy": stock_alloy,
        "stock_code": info.stock_code,
        "stock_source": info.stock_source,
        "conflict": conflict,
    });
    if let Some(target) = target {
        row["target"] = json!(target);
    }
    row
}

fn head_tube_row(spec: &FrameSpec, resources: &Resources) -> Value {
    let info = member_material_info(spec, "head_tube", resources);
    let l = spec.head_length;
    let d0 = spec.head_od;
    let d1 = spec.head_upper_od.unwrap_or(d0);
    let di = spec.head_id;
    let (r0, r1, rb) = (d0 / 2.0, d1 / 2.0, di / 2.0);
    let valid = [l, d0, d1, di].iter().all(|x| x.is_finite())
        && l > 0.0
        && d0 > 0.0
        && d1 > 0.0
        && di >= 0.0
        && r0 > rb
        && r1 > rb;
    let volume = valid.then(|| PI * l * ((r0 * r0 + r0 * r1 + r1 * r1) / 3.0 - rb * rb));
    finish_row(
        "head_tube",
        &info,
        volume,
        volume.map(|_| "frustum_with_bore"),
        &["facing_reaming_machining"],
        (!valid).then_some("invalid_head_tube_dimensions"),
        None,
    )
}

fn stay_row(spec: &FrameSpec, member: &str, stay: &Value, resources: &Resources) -> Value {
    let info = member_material_info_with_stay(spec, member, Some(&stay["catalog_tube"]), resources);
    let (volume, volume_source, reason) = if stay["section_profile"].is_object() {
        match positive_finite(stay["section_profile"]["loft"]["volume_mm3"].as_f64()) {
            Some(v) => (Some(v), Some("loft"), None),
            None => (None, None, Some("loft_volume_absent")),
        }
    } else {
        let l = positive_finite(stay["length_mm"].as_f64());
        let d = positive_finite(stay["diameter_mm"].as_f64());
        let w = positive_finite(stay["wall_mm"].as_f64());
        match (l, d, w) {
            (Some(l), Some(d), Some(w)) if 2.0 * w < d => (
                Some(PI * w * (d - w) * l),
                Some("round_developed_axis"),
                None,
            ),
            _ => (None, None, Some("unresolved_stay_dimensions")),
        }
    };
    finish_row(
        member,
        &info,
        volume,
        volume_source,
        &["mitres", "dropout_flanges"],
        reason,
        None,
    )
}

fn bridge_row(spec: &FrameSpec, member: &str, bridge: &Value, resources: &Resources) -> Value {
    let info = member_material_info(spec, member, resources);
    let l = positive_finite(bridge["length_mm"].as_f64());
    let d = positive_finite(bridge["diameter_mm"].as_f64());
    let normal_d = bridge["normal_diameter_mm"].as_f64();
    let w = positive_finite(bridge["wall_mm"].as_f64());
    let b_diam = match normal_d {
        Some(n) => positive_finite(Some(n)),
        None => d,
    };
    let (volume, volume_source, reason) = match (l, d, b_diam, w) {
        (Some(l), Some(d), Some(nd), Some(w)) => {
            let (a, b) = (d / 2.0, nd / 2.0);
            if a - w > 0.0 && b - w > 0.0 {
                let v = PI * l * (a * b - (a - w) * (b - w));
                let src = if normal_d.is_some() {
                    "oval_developed_axis"
                } else {
                    "round_developed_axis"
                };
                (Some(v), Some(src), None)
            } else {
                (None, None, Some("invalid_bridge_inner_axes"))
            }
        }
        _ => (None, None, Some("unresolved_bridge_dimensions")),
    };
    finish_row(
        member,
        &info,
        volume,
        volume_source,
        &["mitres", "brake_hole", "nut_recess"],
        reason,
        None,
    )
}

fn steering_column_row(
    spec: &FrameSpec,
    frame: &Value,
    special_frame: Option<&Value>,
    resources: &Resources,
) -> Option<Value> {
    let is_legacy_lj = special_frame.is_some_and(|sf| sf["family"] == "long_john");
    if is_legacy_lj {
        let info = member_material_info(spec, "steering_column", resources);
        let mut row = finish_row(
            "steering_column",
            &info,
            None,
            None,
            &["whole_mass"],
            Some("legacy_long_john_cad_proxy_section"),
            Some("bakfiets_front_head"),
        );
        let anchors = &special_frame?["geometry"]["frame_connectivity"]["anchors_mm"];
        row["path"] = json!([anchors["front_bottom"], anchors["front_top"]]);
        return Some(row);
    }
    if !is_long_john_spec(spec) {
        return None;
    }
    let has_spec_column = spec
        .topology
        .as_ref()
        .is_some_and(|t| t.extra_tubes.iter().any(|e| e.id == "steering-column"));
    let info = member_material_info(spec, "steering_column", resources);
    let Some(tube) = frame["extra_tubes"]
        .as_array()
        .and_then(|a| a.iter().find(|t| t["id"] == "steering-column"))
    else {
        return has_spec_column.then(|| {
            finish_row(
                "steering_column",
                &info,
                None,
                None,
                &["mitres"],
                Some("unresolved_steering_column_dimensions"),
                None,
            )
        });
    };
    let l = positive_finite(tube["length_mm"].as_f64());
    let d = positive_finite(tube["diameter_mm"].as_f64());
    let w = positive_finite(tube["wall_mm"].as_f64());
    let (volume, volume_source, reason) = match (l, d, w) {
        (Some(l), Some(d), Some(w)) if 2.0 * w < d => {
            (Some(PI * w * (d - w) * l), Some("resolved_annulus"), None)
        }
        _ => (None, None, Some("unresolved_steering_column_dimensions")),
    };
    let mut row = finish_row(
        "steering_column",
        &info,
        volume,
        volume_source,
        &["mitres"],
        reason,
        None,
    );
    // The solved ends, for a drawing that would otherwise solve the frame again.
    row["path"] = json!([tube["start"], tube["end"]]);
    Some(row)
}

/// Compute the canonical eight-member mass report from a solved frame.
/// `special_frame` is `Some` only for legacy `special_frame` documents.
pub fn report(
    spec: &FrameSpec,
    frame: &Value,
    special_frame: Option<&Value>,
    resources: &Resources,
) -> Value {
    let mut members = Vec::new();
    for &key in REPORT_ORDER {
        let row = match key {
            "head_tube" => Some(head_tube_row(spec, resources)),
            "seat_left" | "seat_drive" | "chain_left" | "chain_drive" => {
                let stay = &frame["rear_triangle"]["stays"][key];
                if stay.is_object() {
                    Some(stay_row(spec, key, stay, resources))
                } else if spec.rear_triangle.is_none() {
                    // A frame without a `rear_triangle` block still has its
                    // four stays and accepts material choices for them.
                    let info = member_material_info(spec, key, resources);
                    Some(finish_row(
                        key,
                        &info,
                        None,
                        None,
                        &["mitres", "dropout_flanges"],
                        Some("no_rear_triangle_stays"),
                        None,
                    ))
                } else {
                    None
                }
            }
            "chain_bridge" | "seat_bridge" => {
                let bridge = &frame["rear_triangle"]["bridges"][key];
                if bridge.is_object() {
                    Some(bridge_row(spec, key, bridge, resources))
                } else if spec
                    .rear_triangle
                    .as_ref()
                    .is_some_and(|r| r.bridges.contains_key(key))
                {
                    let info = member_material_info(spec, key, resources);
                    Some(finish_row(
                        key,
                        &info,
                        None,
                        None,
                        &["mitres", "brake_hole", "nut_recess"],
                        Some("unresolved_bridge_dimensions"),
                        None,
                    ))
                } else {
                    None
                }
            }
            "steering_column" => steering_column_row(spec, frame, special_frame, resources),
            _ => None,
        };
        if let Some(row) = row {
            members.push(row);
        }
    }
    let mut subtotal = 0.0;
    let mut have_any = false;
    let mut missing_count = 0usize;
    for row in &members {
        match row["mass_g"].as_f64() {
            Some(m) => {
                subtotal += m;
                have_any = true;
            }
            None => missing_count += 1,
        }
    }
    let fitted_extras: Vec<Value> = frame["extra_tubes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tube| {
            let fab = tube["fabrication"].as_object()?;
            let mass_g = fab.get("estimated_mass_g")?.as_f64()?;
            let has_removed = fab
                .get("estimated_removed_mm3")
                .and_then(Value::as_f64)
                .is_some();
            let mat = tube["material"].as_str().and_then(parse_material);
            Some(json!({
                "id": tube["id"],
                "material": tube["material"],
                "mass_g": mass_g,
                "density_g_cm3": fab.get("assumed_density_g_cm3"),
                "density_basis": mat.map(density_basis),
                "basis": if has_removed { "modelled_with_cuts" } else { "unavailable" },
                "estimated_removed_mm3": fab.get("estimated_removed_mm3"),
            }))
        })
        .collect();
    json!({
        "members": members,
        "subtotal_mass_g": have_any.then_some(subtotal),
        "missing_count": missing_count,
        "exclusions": [
            "bb_shell",
            "legacy_yoke",
            "longtail_second_row",
            "tandem_rails",
            "other_extra_tubes"
        ],
        "fitted_extras_outside_subtotal": fitted_extras,
    })
}

/// The frame `document` describes, with its legacy `special_frame` study if any.
fn document_spec(
    document: &Value,
    resources: &Resources,
) -> CoreResult<(FrameSpec, Option<Value>)> {
    let (geometry, special) = if document["special_frame"].is_object() {
        let normalized = documents::load_document(document)?;
        let resolved = special_frames::resolve(&normalized, resources)?;
        let bare = special_frames::bare(&normalized);
        (bare["geometry"].clone(), Some(resolved))
    } else if document.get("assembly_version").is_some() {
        (assembly::effective_geometry(document)?, None)
    } else {
        (
            documents::load_document(document)?["geometry"].clone(),
            None,
        )
    };
    Ok((models::frame_spec(&geometry)?, special))
}

/// Compute the canonical eight-member mass report for a frame, assembly, or
/// legacy `special_frame` document.
pub fn report_for_document(document: &Value, resources: &Resources) -> CoreResult<Value> {
    let (spec, special) = document_spec(document, resources)?;
    let frame = geometry::solve(&spec, resources)?;
    Ok(report(&spec, &frame, special.as_ref(), resources))
}

/// Why each joint's diagnostics and withheld filler are what they are, by joint.
pub fn joint_causes(
    document: &Value,
    resources: &Resources,
) -> CoreResult<BTreeMap<String, joining::Cause>> {
    let (spec, _) = document_spec(document, resources)?;
    Ok(joining::resolve(&spec, resources)
        .into_iter()
        .map(|row| (row.id, row.cause))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn catalog_json() -> Value {
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap()
    }

    fn row<'a>(report: &'a Value, id: &str) -> &'a Value {
        report["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["member"] == id)
            .unwrap_or_else(|| panic!("missing member row {id} in {report}"))
    }

    fn approx(actual: f64, expected: f64, tol: f64, label: &str) {
        assert!(
            (actual - expected).abs() <= tol,
            "{label}: expected {expected}, got {actual} (diff {})",
            (actual - expected).abs()
        );
    }

    // --- 1. Closed known-stock table & full catalogue coverage ---

    #[test]
    fn closed_stock_table_covers_entire_catalog_and_bent_stays() {
        let cat = catalog_json();
        let tubes = cat["tubes"].as_array().unwrap();
        assert_eq!(tubes.len(), 203, "expected pinned 203 straight tubes");

        for t in tubes {
            let source_id = t["source_id"].as_str().unwrap();
            let family = t["family"].as_str().unwrap();
            let alloy = straight_source_alloy(source_id, Some(family));
            match source_id {
                "tubes-133-nominal-round" => {
                    assert_eq!(alloy, None, "nominal tube must be unknown: {t}");
                }
                "tubes-133-reynolds-oem-2019" => {
                    assert!(
                        REYNOLDS_STEEL_FAMILIES.contains(&family),
                        "Reynolds family {family} missing from REYNOLDS_STEEL_FAMILIES"
                    );
                    assert_eq!(alloy, Some("steel"), "Reynolds {family}");
                }
                "tubes-133-dedacciai-aluminium-2017" => assert_eq!(alloy, Some("aluminium")),
                "tubes-133-dedacciai-titanium-2024" => assert_eq!(alloy, Some("titanium")),
                "columbus-2021"
                | "columbus-2024"
                | "dedacciai-steel-2025"
                | "dedacciai-zero-2017" => assert_eq!(alloy, Some("steel"), "{source_id}"),
                other => panic!("uncovered straight tube source_id: {other}"),
            }
        }

        // Unknown Reynolds family must NOT default to steel.
        assert_eq!(
            straight_source_alloy("tubes-133-reynolds-oem-2019", Some("999-Titanium")),
            None
        );
        assert_eq!(
            straight_source_alloy("tubes-133-reynolds-oem-2019", None),
            None
        );
        assert_eq!(straight_source_alloy("unknown-source", None), None);
        assert_eq!(
            straight_source_alloy("columbus-2021-aluminum-custom", None),
            None
        );

        // Walk all bent_stays.records and run the saved-stay lookup on each source.
        let bent = cat["bent_stays"]["records"].as_array().unwrap();
        assert_eq!(bent.len(), 29, "expected pinned 29 bent stays");
        let mut seen_sources = std::collections::BTreeSet::new();
        for rec in bent {
            let sid = rec["source_id"].as_str().unwrap();
            let page = rec["bend_page"].as_u64().unwrap();
            seen_sources.insert(sid.to_owned());
            let encoded = format!("{sid} p. {page}");
            assert_eq!(
                bent_stay_source_alloy(&encoded),
                Some("steel"),
                "encoded stay source failed: {encoded}"
            );
            assert_eq!(
                bent_stay_source_alloy(sid),
                Some("steel"),
                "bare stay source failed: {sid}"
            );
        }
        assert!(seen_sources.contains("columbus-2023-bent-stays"));
        assert!(seen_sources.contains("dedacciai-steel-2025"));

        // Reject ambiguous or unrecognized saved bent-stay provenance.
        for bad in [
            "",
            "columbus-2023-bent-stays p. ",
            "columbus-2023-bent-stays p. 28 extra",
            "columbus-2023-bent-stays p. abc",
            "columbus-2023-bent-stays-copy",
            "dedacciai-steel-2025 p. 11/12",
            "tubes-133-nominal-round",
            "tubes-133-nominal-round p. 1",
            "tubes-133-reynolds-oem-2019 p. 5",
            "steel",
        ] {
            assert_eq!(bent_stay_source_alloy(bad), None, "should reject {bad:?}");
        }
    }

    // --- 2. The seven hand examples from Plan §8 ---

    #[test]
    fn hand_examples_head_tube_cylindrical_and_tapered() {
        let r = resources();
        // Default cylindrical head tube: od 52, id 44, L 155 -> 93 493.80 mm3
        // steel 733.93 g; aluminium 252.43 g
        let cyl = models::frame_spec(&json!({
            "head_od": 52.0,
            "head_id": 44.0,
            "head_length": 155.0,
            "member_materials": {"head_tube": "steel"}
        }))
        .unwrap();
        let f = geometry::solve(&cyl, &r).unwrap();
        let rep = report(&cyl, &f, None, &r);
        let ht = row(&rep, "head_tube");
        assert_eq!(ht["basis"], "modelled_stock");
        assert_eq!(ht["excluded"], json!(["facing_reaming_machining"]));
        approx(ht["volume_mm3"].as_f64().unwrap(), 93_493.80, 0.05, "cyl V");
        approx(ht["mass_g"].as_f64().unwrap(), 733.93, 0.05, "cyl steel");

        let cyl_al = models::frame_spec(&json!({
            "head_od": 52.0,
            "head_id": 44.0,
            "head_length": 155.0,
            "member_materials": {"head_tube": "aluminium"}
        }))
        .unwrap();
        let rep_al = report(&cyl_al, &geometry::solve(&cyl_al, &r).unwrap(), None, &r);
        approx(
            row(&rep_al, "head_tube")["mass_g"].as_f64().unwrap(),
            252.43,
            0.05,
            "cyl aluminium",
        );

        // Tapered head tube: od 44->56, id 34, L 120 -> 127 799.99 mm3 -> 1 003.23 g steel
        let tap = models::frame_spec(&json!({
            "head_od": 56.0,
            "head_upper_od": 44.0,
            "head_id": 34.0,
            "head_length": 120.0,
            "member_materials": {"head_tube": "steel"}
        }))
        .unwrap();
        let rep_tap = report(&tap, &geometry::solve(&tap, &r).unwrap(), None, &r);
        let ht_tap = row(&rep_tap, "head_tube");
        assert_eq!(ht_tap["basis"], "modelled_stock");
        approx(
            ht_tap["volume_mm3"].as_f64().unwrap(),
            127_799.99,
            0.05,
            "tap V",
        );
        approx(
            ht_tap["mass_g"].as_f64().unwrap(),
            1_003.23,
            0.05,
            "tap steel",
        );
    }

    #[test]
    fn hand_examples_round_stays_and_round_bridge() {
        let r = resources();
        let spec = models::frame_spec(&json!({
            "member_materials": {
                "chain_left": "steel",
                "chain_drive": "titanium",
                "seat_left": "steel",
                "chain_bridge": "aluminium"
            }
        }))
        .unwrap();
        // Synthetic resolved rear_triangle matching hand-example dimensions exactly.
        let frame = json!({
            "rear_triangle": {
                "stays": {
                    "chain_left": {"length_mm": 420.0, "diameter_mm": 19.0, "wall_mm": 0.9},
                    "chain_drive": {"length_mm": 420.0, "diameter_mm": 19.0, "wall_mm": 0.9},
                    "seat_left": {"length_mm": 500.0, "diameter_mm": 16.0, "wall_mm": 0.8},
                },
                "bridges": {
                    "chain_bridge": {"length_mm": 100.0, "diameter_mm": 19.0, "wall_mm": 0.9},
                }
            }
        });
        let rep = report(&spec, &frame, None, &r);

        let cl = row(&rep, "chain_left");
        assert_eq!(cl["basis"], "modelled_stock");
        assert_eq!(cl["volume_source"], "round_developed_axis");
        assert_eq!(cl["excluded"], json!(["mitres", "dropout_flanges"]));
        approx(cl["volume_mm3"].as_f64().unwrap(), 21_494.15, 0.05, "cs V");
        approx(cl["mass_g"].as_f64().unwrap(), 168.73, 0.05, "cs steel");

        let cd = row(&rep, "chain_drive");
        approx(cd["mass_g"].as_f64().unwrap(), 96.94, 0.05, "cs ti");

        let sl = row(&rep, "seat_left");
        assert_eq!(sl["basis"], "modelled_stock");
        approx(sl["volume_mm3"].as_f64().unwrap(), 19_100.88, 0.05, "ss V");
        approx(sl["mass_g"].as_f64().unwrap(), 149.94, 0.05, "ss steel");

        let br = row(&rep, "chain_bridge");
        assert_eq!(br["basis"], "modelled_stock");
        assert_eq!(br["volume_source"], "round_developed_axis");
        assert_eq!(
            br["excluded"],
            json!(["mitres", "brake_hole", "nut_recess"])
        );
        approx(br["volume_mm3"].as_f64().unwrap(), 5_117.65, 0.05, "br V");
        approx(br["mass_g"].as_f64().unwrap(), 13.82, 0.05, "br al");
    }

    #[test]
    fn hand_example_fitted_extra_and_authored_override_top_tube() {
        let r = resources();
        // Uncut fitted extra tube: d 28.6, wall 0.8, L 300 -> 20 960.71 mm3 -> 56.59 g Al
        let vol_extra = PI * 0.8 * (28.6 - 0.8) * 300.0;
        approx(vol_extra, 20_960.71, 0.05, "extra V");
        let spec = models::frame_spec(&json!({})).unwrap();
        let frame = json!({
            "extra_tubes": [{
                "id": "rack-strut",
                "material": "aluminium",
                "length_mm": 300.0,
                "diameter_mm": 28.6,
                "wall_mm": 0.8,
                "volume_mm3": vol_extra,
                "fabrication": {
                    "estimated_removed_mm3": 0.0,
                    "estimated_mass_g": vol_extra * 2.70 / 1000.0,
                    "assumed_density_g_cm3": 2.70,
                }
            }]
        });
        let rep = report(&spec, &frame, None, &r);
        let extras = rep["fitted_extras_outside_subtotal"].as_array().unwrap();
        assert_eq!(extras.len(), 1);
        assert_eq!(extras[0]["basis"], "modelled_with_cuts");
        approx(
            extras[0]["mass_g"].as_f64().unwrap(),
            56.59,
            0.05,
            "extra Al",
        );
        // Fitted extra is outside the 8-member report and subtotal.
        assert!(rep["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["member"] != "rack-strut"));

        // Override top tube: round od 28.6, wall 0.8, L 500 -> 34 934.51 mm3
        // carbon 54.15 g; titanium 157.55 g
        let vol_tt = std::f64::consts::FRAC_PI_4 * (28.6_f64.powi(2) - 27.0_f64.powi(2)) * 500.0;
        approx(vol_tt, 34_934.51, 0.05, "override tt V");
        approx(vol_tt * 1.55 / 1000.0, 54.15, 0.05, "override tt carbon");
        approx(vol_tt * 4.51 / 1000.0, 157.55, 0.05, "override tt ti");
    }

    // --- 3. Oval bridge (§10 text 3) and mitered / profiled stay ---

    #[test]
    fn oval_bridge_uses_both_axes_not_round_formula() {
        let r = resources();
        let spec = models::frame_spec(&json!({
            "member_materials": {"seat_bridge": "steel"}
        }))
        .unwrap();
        // §10 text 3 fixture: 24 x 16 mm, wall 1 mm, L 100 mm -> 5,969.03 mm3, 46.86 g steel
        let frame = json!({
            "rear_triangle": {
                "bridges": {
                    "seat_bridge": {
                        "length_mm": 100.0,
                        "diameter_mm": 24.0,
                        "normal_diameter_mm": 16.0,
                        "wall_mm": 1.0,
                    }
                }
            }
        });
        let rep = report(&spec, &frame, None, &r);
        let sb = row(&rep, "seat_bridge");
        assert_eq!(sb["basis"], "modelled_stock");
        assert_eq!(sb["volume_source"], "oval_developed_axis");
        assert_eq!(
            sb["excluded"],
            json!(["mitres", "brake_hole", "nut_recess"])
        );
        approx(sb["volume_mm3"].as_f64().unwrap(), 5_969.03, 0.05, "oval V");
        approx(sb["mass_g"].as_f64().unwrap(), 46.86, 0.05, "oval steel");
        // Round formula with diameter_mm=24 would give 7,225.66 mm3 / 56.72 g.
        assert!((sb["volume_mm3"].as_f64().unwrap() - 7_225.66).abs() > 1000.0);

        // Invalid inner semi-axis (w >= b/2) -> unavailable with reason.
        let bad = json!({
            "rear_triangle": {
                "bridges": {
                    "seat_bridge": {
                        "length_mm": 100.0,
                        "diameter_mm": 24.0,
                        "normal_diameter_mm": 4.0,
                        "wall_mm": 2.5,
                    }
                }
            }
        });
        let bad_rep = report(&spec, &bad, None, &r);
        let bad_sb = row(&bad_rep, "seat_bridge");
        assert_eq!(bad_sb["basis"], "unavailable");
        assert!(bad_sb["mass_g"].is_null());
        assert!(bad_sb["unavailable_reason"].is_string());
    }

    #[test]
    fn mitered_stay_uses_developed_axis_and_profiled_stay_uses_loft() {
        let r = resources();
        let spec = models::frame_spec(&json!({
            "member_materials": {"chain_left": "steel", "seat_left": "carbon"}
        }))
        .unwrap();
        let frame = json!({
            "rear_triangle": {
                "stays": {
                    // Mitered round stay: finished_mm is shorter, MUST NOT be used.
                    "chain_left": {
                        "length_mm": 420.0,
                        "diameter_mm": 19.0,
                        "wall_mm": 0.9,
                        "finished_mm": 380.0,
                    },
                    // Profiled stay: loft volume MUST be used, not round diameter_mm.
                    "seat_left": {
                        "length_mm": 500.0,
                        "diameter_mm": 20.0,
                        "wall_mm": 0.8,
                        "section_profile": {
                            "loft": {"volume_mm3": 15_000.0}
                        }
                    }
                }
            }
        });
        let rep = report(&spec, &frame, None, &r);
        let cl = row(&rep, "chain_left");
        approx(
            cl["volume_mm3"].as_f64().unwrap(),
            21_494.15,
            0.05,
            "developed axis",
        );
        assert_eq!(cl["basis"], "modelled_stock");
        assert_eq!(cl["excluded"], json!(["mitres", "dropout_flanges"]));

        let sl = row(&rep, "seat_left");
        assert_eq!(sl["volume_source"], "loft");
        approx(sl["volume_mm3"].as_f64().unwrap(), 15_000.0, 1e-6, "loft V");
        approx(
            sl["mass_g"].as_f64().unwrap(),
            15_000.0 * 1.55 / 1000.0,
            1e-6,
            "loft carbon",
        );
        assert_eq!(sl["density_basis"], "nominal_composite_not_laminate");

        // Profiled stay with absent loft -> unavailable with reason (never falls back to round).
        let no_loft = json!({
            "rear_triangle": {
                "stays": {
                    "seat_left": {
                        "length_mm": 500.0,
                        "diameter_mm": 20.0,
                        "wall_mm": 0.8,
                        "section_profile": {}
                    }
                }
            }
        });
        let no_loft_rep = report(&spec, &no_loft, None, &r);
        let nl = row(&no_loft_rep, "seat_left");
        assert_eq!(nl["basis"], "unavailable");
        assert!(nl["mass_g"].is_null());
        assert!(nl["unavailable_reason"].is_string());
    }

    // --- 4. Stock conflict & unknown stock ---

    #[test]
    fn stock_conflict_keeps_estimate_and_reports_both_alloys_and_sku() {
        let r = resources();
        let spec = models::frame_spec(&json!({
            "member_materials": {"chain_left": "carbon", "seat_left": "steel"}
        }))
        .unwrap();
        let frame = json!({
            "rear_triangle": {
                "stays": {
                    // Recognized steel bent stay overridden with carbon -> conflict!
                    "chain_left": {
                        "length_mm": 420.0,
                        "diameter_mm": 19.0,
                        "wall_mm": 0.9,
                        "catalog_tube": {
                            "code": "ZON114V10425",
                            "source": "columbus-2023-bent-stays p. 28"
                        }
                    },
                    // Unknown stock overridden with steel -> NOT a conflict!
                    "seat_left": {
                        "length_mm": 500.0,
                        "diameter_mm": 16.0,
                        "wall_mm": 0.8,
                        "catalog_tube": {
                            "code": "NOM-16-08",
                            "source": "tubes-133-nominal-round"
                        }
                    },
                    // Unknown stock with no override -> unavailable with reason!
                    "chain_drive": {
                        "length_mm": 420.0,
                        "diameter_mm": 19.0,
                        "wall_mm": 0.9,
                        "catalog_tube": {
                            "code": "NOM-19-09",
                            "source": "tubes-133-nominal-round"
                        }
                    }
                }
            }
        });
        let rep = report(&spec, &frame, None, &r);
        let cl = row(&rep, "chain_left");
        assert_eq!(cl["material"], "carbon");
        assert_eq!(cl["material_source"], "chosen");
        assert_eq!(cl["stock_alloy"], "steel");
        assert_eq!(cl["stock_code"], "ZON114V10425");
        assert_eq!(cl["stock_source"], "columbus-2023-bent-stays p. 28");
        assert_eq!(cl["conflict"]["chosen"], "carbon");
        assert_eq!(cl["conflict"]["stock_alloy"], "steel");
        assert_eq!(cl["conflict"]["stock_code"], "ZON114V10425");
        approx(
            cl["mass_g"].as_f64().unwrap(),
            21_494.15 * 1.55 / 1000.0,
            0.05,
            "conflict carbon mass",
        );

        let sl = row(&rep, "seat_left");
        assert!(
            sl["conflict"].is_null(),
            "unknown stock is never a conflict"
        );
        assert!(sl["stock_alloy"].is_null());
        assert_eq!(sl["stock_code"], "NOM-16-08");
        approx(
            sl["mass_g"].as_f64().unwrap(),
            149.94,
            0.05,
            "chosen steel on unknown",
        );

        let cd = row(&rep, "chain_drive");
        assert_eq!(cd["basis"], "unavailable");
        assert!(cd["mass_g"].is_null());
        assert!(cd["unavailable_reason"].is_string());
    }

    // --- 5. Two Long John paths + wheel_deck exclusion ---

    #[test]
    fn long_john_material_has_mass_and_legacy_is_unavailable_and_wheel_deck_excluded() {
        let r = resources();
        // Material Long John at 400 mm carbon, 40 x 1.6 mm -> 119.67 g
        let mat_spec = models::frame_spec(&json!({
            "front_cargo": {"family": "long_john", "variant": "diamond"},
            "member_materials": {"steering_column": "carbon"}
        }))
        .unwrap();
        let mat_frame = json!({
            "extra_tubes": [{
                "id": "steering-column",
                "length_mm": 400.0,
                "diameter_mm": 40.0,
                "wall_mm": 1.6,
            }]
        });
        let mat_rep = report(&mat_spec, &mat_frame, None, &r);
        let sc = row(&mat_rep, "steering_column");
        assert_eq!(sc["basis"], "modelled_stock");
        assert_eq!(sc["volume_source"], "resolved_annulus");
        assert_eq!(sc["excluded"], json!(["mitres"]));
        approx(
            sc["mass_g"].as_f64().unwrap(),
            119.67,
            0.05,
            "material LJ carbon",
        );

        // Legacy Long John: resolves to bakfiets_front_head, proxy -> unavailable with reason!
        let legacy_sf = json!({"family": "long_john"});
        let leg_rep = report(&mat_spec, &json!({}), Some(&legacy_sf), &r);
        let leg_sc = row(&leg_rep, "steering_column");
        assert_eq!(leg_sc["target"], "bakfiets_front_head");
        assert_eq!(leg_sc["basis"], "unavailable");
        assert_eq!(leg_sc["material"], "carbon");
        assert!(leg_sc["volume_mm3"].is_null());
        assert!(leg_sc["mass_g"].is_null());
        assert!(leg_sc["unavailable_reason"].is_string());

        // wheel_deck extra named steering-column is OUTSIDE this feature (§10 text 2).
        let wd_spec = models::frame_spec(&json!({
            "front_cargo": {"family": "wheel_deck", "variant": "diamond"}
        }))
        .unwrap();
        let wd_rep = report(&wd_spec, &mat_frame, None, &r);
        assert!(wd_rep["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["member"] != "steering_column"));

        // Real generated material Long John document end-to-end (no `if let Ok`).
        let road: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let applied = crate::dispatch(
            "project.special_frame.apply",
            &json!({"document": road, "family": "long_john", "variant": "diamond"}),
            &r,
        )
        .unwrap();
        let mut doc = applied["document"].clone();
        assert!(
            doc["special_frame"].is_null(),
            "generated long_john should be a material frame"
        );
        doc["geometry"]["member_materials"] = json!({"steering_column": "carbon"});
        let live = report_for_document(&doc, &r).unwrap();
        let live_sc = row(&live, "steering_column");
        assert_eq!(live_sc["member"], "steering_column");
        assert_eq!(live_sc["basis"], "modelled_stock");
        assert!(live_sc["mass_g"].as_f64().unwrap() > 0.0);

        // Real legacy special_frame Long John end-to-end.
        let gravel = crate::projects::new("gravel", None, &r).unwrap();
        let legacy_applied = crate::dispatch(
            "project.special_frame.apply",
            &json!({
                "document": gravel,
                "family": "long_john",
                "variant": "diamond",
                "configuration": {"front_offset_x_mm": 500.0}
            }),
            &r,
        )
        .unwrap();
        let mut legacy_doc = legacy_applied["document"].clone();
        assert!(legacy_doc["special_frame"].is_object());
        legacy_doc["geometry"]["member_materials"] = json!({"steering_column": "carbon"});
        let legacy_live = report_for_document(&legacy_doc, &r).unwrap();
        let legacy_sc = row(&legacy_live, "steering_column");
        assert_eq!(legacy_sc["target"], "bakfiets_front_head");
        assert_eq!(legacy_sc["basis"], "unavailable");
        assert!(legacy_sc["mass_g"].is_null());
        assert!(legacy_sc["unavailable_reason"].is_string());
    }

    // --- 6. Mass properties snapshot stays current after material edit ---

    #[test]
    fn mass_properties_records_stay_current_and_balance_unchanged_after_material_edit() {
        let r = resources();
        let asm: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        ))
        .unwrap();
        let with_mass = crate::assembly::add_mass_properties(
            &asm,
            &json!({
                "components": {
                    "frame": {
                        "basis": "measured",
                        "source": "Hanging scale",
                        "mass_g": 1850.0,
                        "center_mm": [200.0, 0.0, 300.0],
                        "center_basis": "measured",
                        "center_source": "Suspension test"
                    },
                    "fork": {
                        "basis": "declared",
                        "source": "Manufacturer spec",
                        "mass_g": 420.0,
                        "center_mm": [600.0, 0.0, 250.0],
                        "center_basis": "declared",
                        "center_source": "Manufacturer spec"
                    }
                }
            }),
            &r,
        )
        .unwrap();
        let before = crate::assembly::solve(&with_mass, &r).unwrap();
        let before_mp = &before["mass_properties"];
        let before_total = before_mp["groups"]["bike"]["known_mass_g"]
            .as_f64()
            .unwrap();
        approx(before_total, 2270.0, 1e-6, "before total");

        let edited = crate::assembly::apply_geometry(
            &with_mass,
            &json!({"member_materials": {"head_tube": "carbon"}}),
            &r,
        )
        .unwrap();
        let after = crate::assembly::solve(&edited, &r).unwrap();
        let after_mp = &after["mass_properties"];
        assert_eq!(
            after_mp["groups"]["bike"]["known_mass_g"].as_f64().unwrap(),
            before_total,
            "balance total must not move"
        );
        for id in ["frame", "fork"] {
            let status = |mp: &Value| {
                mp["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["id"] == id)
                    .unwrap()["status"]
                    .clone()
            };
            assert_eq!(status(before_mp), "current", "{id} before");
            assert_eq!(status(after_mp), "current", "{id} after material edit");
        }
    }

    // --- 7. Review round 1 reproduction tests ---

    #[test]
    fn stays_without_rear_triangle_block_appear_as_unavailable_and_match_accepted_keys() {
        let r = resources();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon"});
        let rep = report_for_document(&doc, &r).unwrap();
        let cl = row(&rep, "chain_left");
        assert_eq!(cl["basis"], "unavailable");
        assert!(cl["mass_g"].is_null());
        assert_eq!(cl["unavailable_reason"], "no_rear_triangle_stays");
        // head_tube (unknown material) + 4 stays (no rear_triangle) = 5 missing.
        assert_eq!(rep["missing_count"], 5, "head_tube + 4 stays: {rep}");
        assert!(rep["subtotal_mass_g"].is_null());

        // With head_tube chosen as steel, subtotal is head_tube alone and missing_count is 4.
        doc["geometry"]["member_materials"] = json!({"head_tube": "steel", "chain_left": "carbon"});
        let rep_ht = report_for_document(&doc, &r).unwrap();
        assert_eq!(
            rep_ht["missing_count"], 4,
            "all four stays lack geometry: {rep_ht}"
        );
        assert!(rep_ht["subtotal_mass_g"].as_f64().unwrap() > 0.0);

        // General rule over all presets and both special families:
        // accepted keys == report row member IDs.
        let presets = crate::projects::presets(&r).unwrap();
        let mut docs: Vec<(String, Value)> = presets
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let id = p["id"].as_str().unwrap();
                (id.to_owned(), crate::projects::new(id, None, &r).unwrap())
            })
            .collect();
        for family in ["long_john", "wheel_deck"] {
            let applied = crate::dispatch(
                "project.special_frame.apply",
                &json!({"document": doc, "family": family, "variant": "diamond"}),
                &r,
            )
            .unwrap();
            docs.push((format!("special:{family}"), applied["document"].clone()));
        }
        // Also verify real legacy Long John special_frame.
        let gravel = crate::projects::new("gravel", None, &r).unwrap();
        let legacy_applied = crate::dispatch(
            "project.special_frame.apply",
            &json!({
                "document": gravel,
                "family": "long_john",
                "variant": "diamond",
                "configuration": {"front_offset_x_mm": 500.0}
            }),
            &r,
        )
        .unwrap();
        docs.push((
            "legacy:long_john".into(),
            legacy_applied["document"].clone(),
        ));
        for (name, d) in docs {
            let accepted: std::collections::BTreeSet<String> = models::MEMBER_MATERIAL_KEYS
                .iter()
                .copied()
                .filter(|k| models::has_member(&d, k))
                .map(str::to_owned)
                .collect();
            let rep = report_for_document(&d, &r).unwrap();
            let reported: std::collections::BTreeSet<String> = rep["members"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["member"].as_str().unwrap().to_owned())
                .collect();
            assert_eq!(
                accepted, reported,
                "{name}: accepted keys must equal report rows"
            );
        }
    }

    #[test]
    fn suppressing_auto_filler_keeps_bead_outlines_and_reports_missing_filler_row() {
        let r = resources();
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let mut doc = documents::load_document(&raw).unwrap();
        doc["geometry"]["joining"] = json!({"default": {"method": "tig", "fillet_radius_mm": 2.0}});
        doc["geometry"]["member_materials"] = json!({"head_tube": "carbon", "chain_left": "steel"});
        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        let rows = crate::joining::resolve(&spec, &r);
        let outlines = crate::fillet::outlines(&spec, &r, &rows);
        // Modeled bead (top_head) keeps its geometry profiles even with suppressed filler.
        let th_outline = outlines
            .iter()
            .find(|f| f["joint"] == "top_head")
            .expect("modeled bead outline must remain even when automatic filler is suppressed");
        assert!(
            th_outline["profiles"]
                .as_array()
                .is_some_and(|p| !p.is_empty()),
            "modeled bead profiles must remain: {th_outline}"
        );
        assert!(
            outlines.iter().any(|f| f["joint"] == "chain_left_bb"),
            "chain_left_bb bead must remain in outlines even when automatic filler is suppressed"
        );
        let fillers = crate::fillet::fillers(&spec, &r);
        for jid in ["top_head", "chain_left_bb"] {
            let f = fillers["joints"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["joint"] == jid)
                .expect("suppressed bead must keep a filler row saying weight is unavailable");
            assert!(
                f["filler"].is_null(),
                "suppressed bead {jid} has no filler mass: {f}"
            );
            assert!(
                f["filler_unavailable_reason"].is_string(),
                "suppressed bead {jid} must carry a reason: {f}"
            );
        }
        assert!(
            fillers["missing_count"].as_u64().unwrap_or(0) >= 2,
            "filler report must count unavailable bead weights: {fillers}"
        );
    }

    #[test]
    fn empty_map_tig_carbon_tube_keeps_filler_mismatch_diagnostic() {
        let r = resources();
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let mut doc = documents::load_document(&raw).unwrap();
        doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
        doc["geometry"]["tube_overrides"] = json!({
            "top_tube": {
                "source": "custom carbon",
                "material": "carbon",
                "stock_length_mm": 600.0,
                "stations": [
                    {"s_mm": 0.0, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": 1.0},
                    {"s_mm": 600.0, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": 1.0}
                ]
            }
        });
        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        let rows = crate::joining::resolve(&spec, &r);
        let th = rows.iter().find(|x| x.id == "top_head").unwrap();
        let codes: Vec<&str> = th
            .diagnostics
            .iter()
            .map(|d| d["code"].as_str().unwrap())
            .collect();
        assert!(
            codes.contains(&"incompatible_material"),
            "missing incompatible_material: {codes:?}"
        );
        assert!(
            codes.contains(&"filler_mismatch"),
            "empty map must keep 62d6dc7f filler_mismatch on TIG with carbon tube: {codes:?}"
        );
    }

    #[test]
    fn steering_column_choice_reaches_joints_and_suppresses_steel_filler() {
        let r = resources();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let applied = crate::dispatch(
            "project.special_frame.apply",
            &json!({"document": doc, "family": "long_john", "variant": "diamond"}),
            &r,
        )
        .unwrap();
        doc = applied["document"].clone();
        doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
        doc["geometry"]["member_materials"] = json!({"steering_column": "carbon"});
        let extras = doc["geometry"]["topology"]["extra_tubes"]
            .as_array_mut()
            .unwrap();
        let col = extras
            .iter_mut()
            .find(|t| t["id"] == "steering-column")
            .expect("material long_john must have steering-column extra tube");
        col["material"] = json!("steel");

        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        let rows = crate::joining::resolve(&spec, &r);
        let j = rows
            .iter()
            .find(|x| x.id == "extra:steering-column:start")
            .expect("extra:steering-column:start joint");
        assert!(
            j.materials.contains(&"carbon"),
            "steering_column carbon choice must reach joint: {:?}",
            j.materials
        );
        assert!(
            j.diagnostics
                .iter()
                .any(|d| d["code"] == "incompatible_material"),
            "steering_column carbon on TIG must emit incompatible_material: {:?}",
            j.diagnostics
        );
        assert!(
            !j.parameters.contains_key("filler_alloy"),
            "steering_column carbon choice must suppress steel filler: {:?}",
            j.parameters
        );
    }
}
