//! #236: the workshop joint sheet. One row per joint with its effective method
//! and parameters (#232: gap, fillet radius, socket, filler) and fabrication
//! notes: heat treatment, back purge, torch access and thin wall. The notes are
//! advisory; the hard material diagnostics come from `joining.rs`. Spec:
//! `docs/specs/joining.md#joint-sheet-236`.
use serde_json::{json, Value};

use crate::{
    joining::{self, Method},
    models::FrameSpec,
    Resources,
};

/// Below this angle between the tube axes a torch cup or brazing tip hardly
/// reaches the root on the narrow side (BikeCraft guidance bound).
pub const TORCH_MIN_DEG: f64 = 30.;

/// The thinnest tube wall at a welded or fillet-brazed joint, by tube material
/// (BikeCraft guidance bounds; unknown materials use steel's).
pub const MIN_WALL_MM: [(&str, f64); 3] = [("steel", 0.6), ("titanium", 0.7), ("aluminium", 1.0)];

const BASIS: &str = "Fabrication notes for planning the joints, not a structural assessment.";

/// One modeled cut: (joint, angle between the axes, tube wall at the joint).
#[cfg(test)]
pub type CutReading<'a> = (&'a str, Option<f64>, Option<f64>);

/// One modeled cut with its source member role ID (for per-member wall thresholds).
pub type MemberCutReading<'a> = (&'a str, Option<&'a str>, Option<f64>, Option<f64>);

pub fn report_with_members(
    spec: &FrameSpec,
    resources: &Resources,
    cuts: &[MemberCutReading],
) -> Value {
    let joints: Vec<Value> = joining::resolve(spec, resources)
        .into_iter()
        .map(|row| {
            let least = |a: Option<f64>, b: Option<f64>| match (a, b) {
                (Some(a), Some(b)) => Some(a.min(b)),
                _ => a.or(b),
            };
            let affected = !spec.member_materials.is_empty()
                && row
                    .members
                    .iter()
                    .any(|m| spec.member_materials.contains_key(m.as_str()));
            let row_cuts: Vec<&MemberCutReading> =
                cuts.iter().filter(|c| c.0 == row.id).collect();
            let (angle, wall) = row_cuts
                .iter()
                .fold((None, None), |(a, w), c| (least(a, c.2), least(w, c.3)));
            let tig = row.method == Some(Method::Tig);
            let heat = tig || row.method == Some(Method::FilletBrazed);
            let has = |m| row.materials.contains(&m);
            // A stay enters its dropout along the dropout's own axis: no crotch to reach.
            let narrow = !row.id.ends_with("_dropout") && angle.is_some_and(|a| a < TORCH_MIN_DEG);
            let thin = if affected {
                row_cuts.iter().any(|c| {
                    let Some(w) = c.3 else { return false };
                    let mat = c
                        .1
                        .and_then(|src| joining::effective_member_material(spec, src, resources));
                    let Some(threshold) = mat.and_then(|m| {
                        MIN_WALL_MM.iter().find(|entry| entry.0 == m).map(|entry| entry.1)
                    }) else {
                        return false;
                    };
                    w < threshold - 1e-9
                })
            } else {
                let min_wall = MIN_WALL_MM
                    .iter()
                    .rev()
                    .find(|m| has(m.0))
                    .map_or(MIN_WALL_MM[0].1, |m| m.1);
                wall.is_some_and(|w| w < min_wall - 1e-9)
            };
            let notes: Vec<Value> = [
                (tig && has("aluminium"), "heat_treatment", None),
                (tig && has("titanium"), "back_purge", None),
                (heat && narrow, "torch_access", angle),
                (heat && thin, "thin_wall", wall),
            ]
            .into_iter()
            .filter(|n| n.0)
            .map(|(_, code, value)| json!({"code": code, "value": value}))
            .collect();
            let mut out = json!(row);
            out["angle_deg"] = json!(angle);
            out["wall_mm"] = json!(wall);
            out["notes"] = json!(notes);
            if affected {
                let conflicts: Vec<Value> = row
                    .members
                    .iter()
                    .filter_map(|m| {
                        let info = crate::member_mass::member_material_info(spec, m, resources);
                        info.conflict.then(|| {
                            json!({
                                "member": m,
                                "chosen": info.chosen.map(crate::member_mass::material_name),
                                "stock_alloy": info.stock_alloy.map(crate::member_mass::material_name),
                                "stock_code": info.stock_code,
                                "stock_source": info.stock_source,
                            })
                        })
                    })
                    .collect();
                if !conflicts.is_empty() {
                    out["material_conflicts"] = json!(conflicts);
                }
            }
            out
        })
        .collect();
    json!({"joints": joints, "basis": BASIS})
}

/// The joint sheet: each joining row (`resolve`) with the smallest angle and
/// wall of its `cuts` and its notes.
#[cfg(test)]
pub fn report(spec: &FrameSpec, resources: &Resources, cuts: &[CutReading]) -> Value {
    let wrapped: Vec<MemberCutReading> = cuts.iter().map(|c| (c.0, None, c.1, c.2)).collect();
    report_with_members(spec, resources, &wrapped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::frame_spec;

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn spec(geometry: Value) -> FrameSpec {
        frame_spec(&geometry).unwrap()
    }

    fn codes(sheet: &Value, joint: &str) -> Vec<String> {
        let row = sheet["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == joint)
            .unwrap();
        row["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["code"].as_str().unwrap().to_owned())
            .collect()
    }

    /// One cut per joint with the given angle and wall.
    fn cuts(angle: f64, wall: f64) -> [CutReading<'static>; 4] {
        ["top_head", "top_seat", "down_head", "down_bb_seat"].map(|j| (j, Some(angle), Some(wall)))
    }

    #[test]
    fn the_workshop_lists_each_joint_with_method_fillet_angle_and_wall() {
        let r = resources();
        let s = spec(json!({"joining": {"default": {"method": "tig"},
            "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8}}}}));
        let report =
            crate::workshop::analyze(&s, &r, Default::default(), None, &Value::Null).unwrap();
        let sheet = &report["joints"];
        assert!(sheet["basis"]
            .as_str()
            .unwrap()
            .contains("not a structural"));
        let rows = sheet["joints"].as_array().unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert_eq!(
            ids,
            [
                "seat_bb",
                "top_head",
                "top_seat",
                "down_head",
                "down_bb_seat"
            ]
        );
        let top = rows.iter().find(|row| row["id"] == "top_head").unwrap();
        assert_eq!(top["method"], "fillet_brazed");
        assert_eq!(top["parameters"]["fillet_radius_mm"]["value"], 8.);
        assert_eq!(top["parameters"]["filler_alloy"]["value"], "brass");
        // The angle is the one between the top tube and head tube axes.
        let frame = crate::geometry::solve(&s, &r).unwrap();
        let v = |p: &Value| crate::interfaces::vector(p).unwrap();
        let tube = &frame["tubes"]["top_tube"];
        let tube = crate::geometry::unit(crate::geometry::sub(v(&tube["end"]), v(&tube["start"])));
        let steering = crate::geometry::unit(v(&frame["steering_axis"]));
        let expected = crate::geometry::dot(tube.unwrap(), steering.unwrap())
            .abs()
            .acos()
            .to_degrees();
        let angle = top["angle_deg"].as_f64().unwrap();
        assert!((angle - expected).abs() < 0.5, "{angle} vs {expected}");
        assert!(top["wall_mm"].as_f64().unwrap() > 0.);
        // Steel TIG and fillet brazing at the road frame's angles and walls: no notes.
        assert!(rows.iter().all(|r| r["notes"] == json!([])), "{sheet}");
        // Without joining: every joint is listed with no method, parameters or notes.
        let legacy =
            crate::workshop::analyze(&spec(json!({})), &r, Default::default(), None, &Value::Null)
                .unwrap();
        for row in legacy["joints"]["joints"].as_array().unwrap() {
            assert!(
                row["method"].is_null() && row["parameters"] == json!({}),
                "{row}"
            );
            assert_eq!(row["notes"], json!([]));
        }
    }

    #[test]
    fn aluminium_tig_needs_heat_treatment_and_titanium_tig_a_back_purge() {
        let r = resources();
        let tig = json!({"default": {"method": "tig"}});
        let al = spec(json!({"top_tube": {"code": "MTO360E301"}, "joining": tig}));
        let sheet = report(&al, &r, &cuts(70., 1.2));
        assert_eq!(codes(&sheet, "top_head"), ["heat_treatment"]);
        assert_eq!(codes(&sheet, "down_head"), Vec::<String>::new());
        let ti = spec(json!({"top_tube": {"code": "MTO317T101"}, "joining": tig}));
        let sheet = report(&ti, &r, &cuts(70., 1.2));
        assert_eq!(codes(&sheet, "top_seat"), ["back_purge"]);
        // Bonded aluminium needs neither: no heat.
        let bonded = spec(json!({"top_tube": {"code": "MTO360E301"},
            "joining": {"default": {"method": "bonded"}}}));
        assert_eq!(
            codes(&report(&bonded, &r, &cuts(70., 1.2)), "top_head"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn narrow_angles_and_thin_walls_are_noted_for_heat_joints_only() {
        let r = resources();
        let tig = spec(json!({"joining": {"default": {"method": "tig"}}}));
        assert_eq!(
            codes(&report(&tig, &r, &cuts(25., 0.8)), "top_head"),
            ["torch_access"]
        );
        assert_eq!(
            codes(&report(&tig, &r, &cuts(30., 0.8)), "top_head"),
            Vec::<String>::new()
        );
        let sheet = report(&tig, &r, &cuts(60., 0.5));
        assert_eq!(codes(&sheet, "down_head"), ["thin_wall"]);
        assert_eq!(sheet["joints"][2]["notes"][0]["value"], 0.5);
        assert_eq!(
            codes(&report(&tig, &r, &cuts(60., 0.6)), "down_head"),
            Vec::<String>::new()
        );
        // Aluminium wants a thicker wall.
        let al = spec(
            json!({"top_tube": {"code": "MTO360E301"}, "joining": {"default": {"method": "tig"}}}),
        );
        assert_eq!(
            codes(&report(&al, &r, &cuts(60., 0.9)), "top_head"),
            ["heat_treatment", "thin_wall"]
        );
        // Lugs and sleeves spread the joint: neither note.
        let lugged = spec(json!({"joining": {"default": {"method": "lugged_brazed"}}}));
        assert_eq!(
            codes(&report(&lugged, &r, &cuts(20., 0.4)), "top_head"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn affected_joint_uses_source_member_wall_threshold_and_reports_conflict() {
        let r = resources();
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let mut doc = crate::documents::load_document(&raw).unwrap();
        doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
        // Steel top_tube (0.8 >= 0.6 OK) meets aluminium head_tube (0.8 < 1.0 thin!).
        doc["geometry"]["member_materials"] = json!({
            "head_tube": "aluminium",
            "chain_left": "carbon"
        });
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425",
            "source": "columbus-2023-bent-stays p. 28",
            "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        let s = crate::models::frame_spec(&doc["geometry"]).unwrap();
        // Steel cut at 0.8 mm is OK; aluminium cut at 0.8 mm is thin_wall; carbon cut at 0.5 mm is not checked against steel.
        let sheet = report_with_members(
            &s,
            &r,
            &[
                ("top_head", Some("top_tube"), Some(70.), Some(0.8)),
                ("top_head", Some("head_tube"), Some(70.), Some(0.8)),
                ("chain_left_bb", Some("chain_left"), Some(70.), Some(0.5)),
            ],
        );
        let th_notes = sheet["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["id"] == "top_head")
            .unwrap()["notes"]
            .as_array()
            .unwrap();
        assert!(
            th_notes.iter().any(|n| n["code"] == "thin_wall"),
            "aluminium 0.8 mm must flag thin_wall: {th_notes:?}"
        );
        let cl_row = sheet["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["id"] == "chain_left_bb")
            .unwrap();
        assert!(
            !cl_row["notes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["code"] == "thin_wall"),
            "carbon cut must not be checked against steel's 0.6 mm threshold: {cl_row}"
        );
        assert!(
            cl_row["material_conflicts"]
                .as_array()
                .is_some_and(|c| c.iter().any(|x| x["stock_code"] == "ZON114V10425"
                    && x["chosen"] == "carbon"
                    && x["stock_alloy"] == "steel")),
            "joint sheet must carry conflict with both alloys and unchanged SKU: {cl_row}"
        );
    }
}
