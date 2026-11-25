//! Auxiliary view along the chainstay attachment chord, retaining the transverse Y axis.
use super::{p, scaled, sum};
use bikecraft_core::ground::GroundPose;
use serde_json::Value;

pub(super) fn pose(g: &Value) -> GroundPose {
    let stays = &g["rear_triangle"]["stays"];
    let chord = if stays.is_object() {
        let chord = |role: &str| {
            sum(
                p(&stays[role]["end_mm"]),
                scaled(p(&stays[role]["start_mm"]), -1.),
            )
        };
        sum(chord("chain_left"), chord("chain_drive"))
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
    let other = if role == "chain_left" {
        "chain_drive"
    } else {
        "chain_left"
    };
    rear["stays"][other]["bends"] = mirrored(&rear["stays"][role]["bends"]);
}

pub(super) fn matched(rear: &Value) -> bool {
    rear["stays"]["chain_drive"]["bends"] == mirrored(&rear["stays"]["chain_left"]["bends"])
}

pub(super) fn out_of_plane(g: &Value) -> bool {
    let stays = &g["rear_triangle"]["stays"];
    let paths = if stays.is_object() {
        [&stays["chain_left"], &stays["chain_drive"]]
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

    #[test]
    fn chain_plane_edits_share_the_analytic_path_and_obey_locks() {
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/rear_clearance_assumed_29.json"
        ))
        .unwrap();
        let base = preview(&doc, "top", &res).unwrap();
        let c = &base["controls"];
        let values = json!({"reach":c["reach"], "stack":c["stack"], "chainstay":c["chainstay"], "bb_drop":c["bb_drop"]});
        let mut add = json!({"document":doc,"view":"top","member":"chainstay_drive","link_stays":true,"values":values});
        let first = tube_bend::change(&add, &res).unwrap();
        add["document"] = first["document"].clone();
        let curved = tube_bend::change(&add, &res).unwrap();
        assert_eq!(curved["chain_out_of_plane"], false);
        assert_eq!(curved["chain_bends_matched"], true);
        let stay = &curved["rear_triangle"]["stays"]["chain_drive"];
        let opposite = &curved["rear_triangle"]["stays"]["chain_left"];
        assert!((n(&stay["length_mm"]) - n(&opposite["length_mm"])).abs() < 1e-8);
        assert!(
            n(&stay["length_mm"]) > n(&base["rear_triangle"]["stays"]["chain_drive"]["length_mm"])
        );
        let nodes = &curved["drawing_nodes"];
        let start = &nodes["stay:chain_drive:start"]["xy"];
        let end = &nodes["stay:chain_drive:end"]["xy"];
        let chord = (n(&end[0]) - n(&start[0])).hypot(n(&end[1]) - n(&start[1]));
        let straight = n(&base["rear_triangle"]["stays"]["chain_drive"]["length_mm"]);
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
        let id = "bend:chainstay_drive:0";
        let xy = &nodes[id]["xy"];
        let mut drag = json!({"document":curved["document"],"view":"top","values":values,"node":id,
            "target":[n(&xy[0])+5.,n(&xy[1])+4.],"link_stays":true});
        let moved = direct_edit::preview(&drag, &res).unwrap();
        assert_eq!(moved["chain_bends_matched"], true);
        assert_ne!(
            moved["rear_triangle"]["clearance"]["rows"],
            curved["rear_triangle"]["clearance"]["rows"]
        );
        drag["link_stays"] = json!(false);
        let solo = direct_edit::preview(&drag, &res).unwrap();
        assert_eq!(solo["chain_bends_matched"], false);
        assert_eq!(solo["rear_triangle"]["stays"]["chain_left"], *opposite);
        drag["document"]["frame"]["constraints"]["locked_fields"] = json!(["rear_triangle"]);
        assert!(direct_edit::preview(&drag, &res).is_err());
        add["document"]["frame"]["constraints"]["frame_locked"] = json!(true);
        assert!(tube_bend::change(&add, &res).is_err());
    }
}
