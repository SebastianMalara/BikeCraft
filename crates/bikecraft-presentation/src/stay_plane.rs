//! Auxiliary view along the stay attachment chord, retaining the transverse Y axis.
use super::{p, scaled, sum};
use bikecraft_core::ground::GroundPose;
use serde_json::Value;

pub(super) fn family(view: &str) -> Option<&'static str> {
    match view {
        "top" => Some("chain"),
        "seat_plan" => Some("seat"),
        _ => None,
    }
}

pub(super) fn pose(g: &Value, family: &str) -> GroundPose {
    let stays = &g["rear_triangle"]["stays"];
    let chord = if stays.is_object() {
        let chord = |role: &str| {
            sum(
                p(&stays[role]["end_mm"]),
                scaled(p(&stays[role]["start_mm"]), -1.),
            )
        };
        sum(
            chord(&format!("{family}_left")),
            chord(&format!("{family}_drive")),
        )
    } else if family == "seat" {
        let stay = &g["study_proxies"]["seatstays"]["Left"];
        sum(p(&stay["end"]), scaled(p(&stay["start"]), -1.))
    } else {
        let points = g["chainstay_paths"]["Left"]["points"].as_array().unwrap();
        sum(p(points.last().unwrap()), scaled(p(&points[0]), -1.))
    };
    GroundPose::from_pitch(chord[2].atan2(-chord[0]))
}

fn mirrored(bends: &Value) -> Value {
    let mut copy = bends.clone();
    for bend in copy.as_array_mut().into_iter().flatten() {
        bend["offset_y_mm"] = serde_json::json!(-bend["offset_y_mm"].as_f64().unwrap_or(0.));
    }
    copy
}

pub(super) fn mirror(rear: &mut Value, role: &str) {
    let (family, side) = role.split_once('_').unwrap();
    let other = format!("{family}_{}", if side == "left" { "drive" } else { "left" });
    rear["stays"][other]["bends"] = mirrored(&rear["stays"][role]["bends"]);
}

pub(super) fn matched(rear: &Value, family: &str) -> bool {
    rear["stays"][format!("{family}_drive")]["bends"]
        == mirrored(&rear["stays"][format!("{family}_left")]["bends"])
}

pub(super) fn out_of_plane(g: &Value, family: &str) -> bool {
    let stays = &g["rear_triangle"]["stays"];
    let paths = if stays.is_object() {
        [
            &stays[format!("{family}_left")],
            &stays[format!("{family}_drive")],
        ]
    } else if family == "seat" {
        return false; // The two construction proxies have reflected endpoints.
    } else {
        [
            &g["chainstay_paths"]["Left"],
            &g["chainstay_paths"]["Drive"],
        ]
    };
    let z = p(&paths[0]["points"][0])[2];
    paths
        .iter()
        .flat_map(|s| s["points"].as_array().into_iter().flatten())
        .any(|pt| (p(pt)[2] - z).abs() > 1e-6)
}

pub(super) fn chainring_envelopes(m: &mut String, drive: &Value) {
    use std::fmt::Write;
    for ring in drive["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            r["kind"] == "annulus"
                && r["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("chainring_"))
        })
    {
        let outer_id = format!("{}_outer", ring["id"].as_str().unwrap());
        let outer = drive["sprocket_outer_envelopes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|e| e["id"] == outer_id);
        let radius = outer.map_or_else(
            || super::n(&ring["outer_radius_mm"]),
            |e| super::n(&e["radius_mm"]),
        );
        let [x, y, _] = p(&ring["center_mm"]);
        let width = super::n(&ring["thickness_mm"]);
        let basis = if outer.is_some() { "outer" } else { "pitch" };
        write!(m, r##"<rect data-chainring-envelope="{basis}" x="{:.3}" y="{:.3}" width="{:.3}" height="{width:.3}" fill="#ac7141" fill-opacity=".45" stroke="#88562f" stroke-width=".7"/>"##, x-radius, -y-width/2., 2.*radius).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{direct_edit, n, preview, tube_bend};
    use bikecraft_core::Resources;
    use serde_json::json;

    fn check_stay_plane(view: &str, family: &str) {
        let drive = format!("{family}_drive");
        let left = format!("{family}_left");
        let matched = format!("{family}_bends_matched");
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/rear_clearance_assumed_29.json"
        ))
        .unwrap();
        if family == "seat" {
            doc["brakes"] = json!({"rear":{}});
        }
        let base = preview(&doc, view, &res).unwrap();
        let c = &base["controls"];
        let values = json!({"reach":c["reach"], "stack":c["stack"], "chainstay":c["chainstay"], "bb_drop":c["bb_drop"]});
        let mut add = json!({"document":doc,"view":view,"member":format!("{family}stay_drive"),"link_stays":true,"values":values});
        let first = tube_bend::change(&add, &res).unwrap();
        add["document"] = first["document"].clone();
        let curved = tube_bend::change(&add, &res).unwrap();
        assert_eq!(curved[format!("{family}_out_of_plane")], false);
        assert_eq!(curved[&matched], true);
        let stay = &curved["rear_triangle"]["stays"][&drive];
        let opposite = &curved["rear_triangle"]["stays"][&left];
        assert!((n(&stay["length_mm"]) - n(&opposite["length_mm"])).abs() < 1e-8);
        assert!(n(&stay["length_mm"]) > n(&base["rear_triangle"]["stays"][&drive]["length_mm"]));
        let nodes = &curved["drawing_nodes"];
        let start = &nodes[format!("stay:{drive}:start")]["xy"];
        let end = &nodes[format!("stay:{drive}:end")]["xy"];
        let chord = (n(&end[0]) - n(&start[0])).hypot(n(&end[1]) - n(&start[1]));
        let straight = n(&base["rear_triangle"]["stays"][&drive]["length_mm"]);
        assert!((chord - straight).abs() < 1e-8);

        let segments = stay["segments"].as_array().unwrap();
        assert_eq!(segments.len(), 5);
        let developed: f64 = segments
            .iter()
            .map(|s| {
                if s["kind"] == "arc" {
                    n(&s["angle_rad"]) * n(&s["radius_mm"])
                } else {
                    let a = p(&s["start_mm"]);
                    let b = p(&s["end_mm"]);
                    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
                }
            })
            .sum();
        assert!((developed - n(&stay["length_mm"])).abs() < 1e-8);
        let id = format!("bend:{family}stay_drive:0");
        let xy = &nodes[&id]["xy"];
        let mut drag = json!({"document":curved["document"],"view":view,"values":values,"node":id,
            "target":[n(&xy[0])+5.,n(&xy[1])+4.],"link_stays":true});
        let moved = direct_edit::preview(&drag, &res).unwrap();
        assert_eq!(moved[&matched], true);
        assert_ne!(
            moved["rear_triangle"]["clearance"]["rows"],
            curved["rear_triangle"]["clearance"]["rows"]
        );
        if family == "seat" {
            let brake = &moved["seat_brake_clearance"][&drive];
            assert!(n(&brake["lower_mm"]) < n(&brake["upper_mm"]));
            assert_ne!(brake, &curved["seat_brake_clearance"][&drive]);
            let mut spatial = moved["document"].clone();
            spatial["frame"]["geometry"]["rear_triangle"]["stays"][&drive]["bends"][0]
                ["offset_z_mm"] = json!(4.);
            let planar = preview(&spatial, view, &res).unwrap();
            let side = preview(&spatial, "side", &res).unwrap();
            assert_eq!(planar["seat_out_of_plane"], true);
            assert_eq!(planar["rear_triangle"], side["rear_triangle"]);
        }
        drag["link_stays"] = json!(false);
        let solo = direct_edit::preview(&drag, &res).unwrap();
        assert_eq!(solo[&matched], false);
        assert_eq!(solo["rear_triangle"]["stays"][&left], *opposite);
        drag["document"]["frame"]["constraints"]["locked_fields"] = json!(["rear_triangle"]);
        assert!(direct_edit::preview(&drag, &res).is_err());
        add["document"]["frame"]["constraints"]["frame_locked"] = json!(true);
        assert!(tube_bend::change(&add, &res).is_err());
    }
    #[test]
    fn chain_plane_edits_share_the_analytic_path_and_obey_locks() {
        check_stay_plane("top", "chain");
    }
    #[test]
    fn seat_plane_edits_share_the_analytic_path_and_obey_locks() {
        check_stay_plane("seat_plan", "seat");
    }
}
