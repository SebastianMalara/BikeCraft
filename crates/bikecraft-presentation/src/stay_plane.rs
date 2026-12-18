//! Auxiliary view along the stay attachment chord, retaining the transverse Y axis.
use super::{n, p, scaled, sum};
use bikecraft_core::ground::GroundPose;
use serde_json::Value;
use std::fmt::Write;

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

fn envelopes(drive: &Value) -> impl Iterator<Item = (&Value, f64, bool)> {
    drive["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            r["kind"] == "annulus"
                && r["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("chainring_"))
        })
        .map(|ring| {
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
            (ring, radius, outer.is_some())
        })
}

pub(super) fn chainring_envelopes(m: &mut String, drive: &Value) {
    for (ring, radius, outer) in envelopes(drive) {
        envelope(m, ring, radius, outer);
    }
}

fn envelope(m: &mut String, ring: &Value, radius: f64, outer: bool) {
    let [x, y, _] = p(&ring["center_mm"]);
    let width = super::n(&ring["thickness_mm"]);
    let basis = if outer { "outer" } else { "pitch" };
    write!(m, r##"<rect data-chainring-envelope="{basis}" x="{:.3}" y="{:.3}" width="{:.3}" height="{width:.3}" fill="#ac7141" fill-opacity=".45" stroke="#88562f" stroke-width=".7"/>"##, x-radius, -y-width/2., 2.*radius).unwrap();
}

/// A cropped sheet projection, in millimetres. Keep UI labels and units out of
/// the geometry so the inspector can lay them out at a readable size.
pub struct Plan {
    pub markup: String,
    pub axle_x: f64,
    pub end_x: f64,
    pub half_width: f64,
    pub old: f64,
    pub bb_width: f64,
    pub ring: Option<(usize, bool)>,
    pub gaps: Vec<Gap>,
    pub nominal_tyre: bool,
    /// Projected bend vertices indexed in the order from the front attachment.
    pub bend_vertices: Vec<Option<[f32; 2]>>,
    pub centerline: Vec<[f32; 2]>,
}

pub struct Gap {
    pub drive: bool,
    pub ring: bool,
    pub at: [f64; 2],
    pub lower: f64,
    pub upper: f64,
}

/// The same clearance interval used by the drawing sheet, in millimetres.
pub fn clearance(scene: &Value, role: &str, ring: bool) -> Option<[f64; 2]> {
    super::builder_readings::stay_gap(scene, role, ring)
        .map(|row| [n(&row["lower_mm"]), n(&row["upper_mm"])])
}

pub fn plan(
    document: &Value,
    resources: &super::Resources,
    chain: bool,
    drive: bool,
) -> super::CoreResult<Plan> {
    let super::SolvedDrawing {
        mut geometry,
        spec,
        mut resolved,
        ..
    } = super::solve_drawing(document, resources)?;
    let family = if chain { "chain" } else { "seat" };
    let view = if chain { "top" } else { "seat_plan" };
    if spec.chainstay_layout == "legacy_yoke" {
        return Err(super::CoreError::validation(
            "The yoke layout has no stay plane",
        ));
    }
    // A bare frame can declare the same nominal tyre that this view draws.
    let nominal = if resolved.is_some() {
        None
    } else if geometry["rear_triangle"].is_object() {
        bikecraft_core::rear_clearance::nominal_tyre(
            &geometry["rear_triangle"],
            p(&geometry["points"]["rear_axle"]),
            &spec,
        )
        .map(|clearance| ("rear_triangle", clearance))
    } else if !chain {
        bikecraft_core::rear_clearance::nominal_proxy_seat_tyre(&geometry, &spec)
            .map(|clearance| ("proxy_seat_stays", clearance))
    } else {
        None
    };
    let nominal_tyre = nominal.is_some();
    if let Some((section, clearance)) = nominal {
        geometry[section]["clearance"] = clearance;
    }
    let plane = pose(&geometry, family);
    let mut gaps = Vec::new();
    for side in ["left", "drive"] {
        let role = format!("{family}_{side}");
        for ring in [false, true] {
            if ring && !chain {
                continue;
            }
            if let Some(row) = super::builder_readings::stay_gap(&geometry, &role, ring) {
                let [x, y, _] = plane.place(p(&row["witness_center_mm"]));
                gaps.push(Gap {
                    drive: side == "drive",
                    ring,
                    at: [x, -y],
                    lower: n(&row["lower_mm"]),
                    upper: n(&row["upper_mm"]),
                });
            }
        }
    }
    let g = plane.geometry_in_axes(geometry);
    if let Some(assembly) = &mut resolved {
        plane.components(assembly);
    }
    let axle_x = n(&g["points"]["rear_axle"][0]);
    let mut markup = String::new();
    if let Some(w) = &resolved {
        super::wheel(&mut markup, &w["wheels"]["rear"], false);
    } else if let Some(width) = spec.rear_tire_width {
        let r = spec.rear_bsd / 2. + spec.rear_tire_height;
        write!(markup,r##"<rect x="{}" y="{}" width="{}" height="{width}" rx="{}" fill="#e0e9e0" stroke="#a4b9a9"/>"##,axle_x-r,-width/2.,2.*r,width/2.).unwrap();
    }
    let rear = &g["rear_triangle"];
    let mut style = super::Style::overlay();
    style.selected_stay = Some(if drive { "drive" } else { "left" });
    let look = super::Appearance::default();
    let ends = if rear.is_null() {
        super::implicit_stay_projection(&mut markup, &g, view, &look, style)
    } else {
        super::rear_projection(&mut markup, rear, view, style, &look, None)
    };
    let half_width = ends
        .iter()
        .map(|(_, y)| y.abs())
        .fold(spec.rear_old / 2., f64::max);
    let mut end_x = 0.;
    let mut ring = None;
    if chain {
        write!(
            markup,
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#24392d"/>"##,
            -spec.bb_od / 2.,
            -spec.bb_width / 2.,
            spec.bb_od,
            spec.bb_width
        )
        .unwrap();
        if let Some((r, radius, outer)) = resolved
            .as_ref()
            .and_then(|a| envelopes(&a["drivetrain"]).max_by(|a, b| a.1.total_cmp(&b.1)))
        {
            envelope(&mut markup, r, radius, outer);
            ring = r["id"]
                .as_str()
                .and_then(|id| id.strip_prefix("chainring_"))
                .and_then(|id| id.parse().ok())
                .map(|i| (i, outer));
            end_x = radius;
        }
    } else {
        end_x = if rear.is_null() {
            n(&g["study_proxies"]["seatstays"]["Left"]["start"][0])
        } else {
            (n(&rear["stays"]["seat_left"]["start_mm"][0])
                + n(&rear["stays"]["seat_drive"]["start_mm"][0]))
                / 2.
        };
        write!(
            markup,
            r##"<circle cx="{end_x}" cy="0" r="{}" fill="#24392d"/>"##,
            spec.seat_od / 2.
        )
        .unwrap();
    }
    let selected = &rear["stays"][format!("{family}_{}", if drive { "drive" } else { "left" })];
    let project = |point: &Value| {
        let [x, y, _] = p(point);
        [x as f32, -y as f32]
    };
    let bend_vertices = selected["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, s)| s["kind"] == "arc")
        .map(|(index, arc)| {
            (selected["catalog_tube"].is_null() && super::tube_bend::projects_as_curve(arc, false))
                .then(|| project(&selected["points"][index.div_ceil(2)]))
        })
        .collect();
    let centerline = selected["samples"]
        .as_array()
        .into_iter()
        .flatten()
        .map(project)
        .collect();
    Ok(Plan {
        markup,
        axle_x,
        end_x,
        half_width,
        old: spec.rear_old,
        bb_width: spec.bb_width,
        ring,
        gaps,
        nominal_tyre,
        bend_vertices,
        centerline,
    })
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
        let outline = |drawing: &Value, id: &str| {
            let plan = plan(&drawing["document"], &res, family == "chain", true).unwrap();
            let start = format!("data-rear-part=\"{id}\"");
            plan.markup
                .split_once(&start)
                .unwrap()
                .1
                .split_once("</g>")
                .unwrap()
                .0
                .to_string()
        };
        assert_eq!(outline(&curved, &left), outline(&solo, &left));
        assert_ne!(outline(&curved, &drive), outline(&solo, &drive));
        assert_eq!(solo["rear_triangle"]["stays"][&left], *opposite);
        drag["document"]["frame"]["constraints"]["locked_fields"] = json!(["rear_triangle"]);
        assert!(direct_edit::preview(&drag, &res).is_err());
        add["document"]["frame"]["constraints"]["frame_locked"] = json!(true);
        assert!(tube_bend::change(&add, &res).is_err());
    }
    fn check_exact_plan_offset(view: &str, family: &str) {
        let drive = format!("{family}_drive");
        let left = format!("{family}_left");
        let res = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/rear_clearance_assumed_29.json"
        ))
        .unwrap();
        let rear = "/frame/geometry/rear_triangle";
        let stays = doc.pointer_mut(rear).unwrap();
        stays["stays"][&drive]["bends"] = json!([{
            "offset_y_mm": -10.0, "offset_z_mm": 4.0, "fraction": 0.53, "radius_mm": 100.0,
        }]);
        mirror(stays, &drive);
        let start = preview(&doc, view, &res).unwrap();
        let c = &start["controls"];
        let values = json!({"reach":c["reach"], "stack":c["stack"], "chainstay":c["chainstay"], "bb_drop":c["bb_drop"]});
        let make_input = |doc: &Value, offset: f64| {
            json!({"document":doc,"view":view,"node":format!("bend:{family}stay_drive:0"),
                "values":values,"target":[500., 500.],"lateral_offset_mm":offset})
        };
        let moved = direct_edit::preview(&make_input(&doc, -12.1), &res).unwrap();
        let updated = moved["document"].pointer(rear).unwrap();
        let before = doc.pointer(rear).unwrap();
        let updated_drive = &updated["stays"][&drive]["bends"][0];
        let untouched = &before["stays"][&drive]["bends"][0];
        for field in ["fraction", "radius_mm", "offset_z_mm"] {
            assert_eq!(updated_drive[field], untouched[field]);
        }
        assert_eq!(updated_drive["offset_y_mm"], -12.1);
        assert_eq!(updated["stays"][&left]["bends"][0]["offset_y_mm"], 12.1);
        assert_eq!(moved[format!("{family}_out_of_plane")], true);

        doc.pointer_mut(rear).unwrap()[format!("{family}_stays_per_side")] = json!(true);
        let solo = direct_edit::preview(&make_input(&doc, -11.5), &res).unwrap();
        let updated = solo["document"].pointer(rear).unwrap();
        assert_eq!(
            updated["stays"][&left]["bends"],
            doc.pointer(rear).unwrap()["stays"][&left]["bends"]
        );
        assert!(direct_edit::preview(&make_input(&doc, -201.0), &res).is_err());
        let mut side = make_input(&doc, -11.5);
        side["view"] = json!("side");
        assert!(direct_edit::preview(&side, &res).is_err());
        let mut locked = make_input(&doc, -11.5);
        locked["document"]["frame"]["constraints"]["frame_locked"] = json!(true);
        assert!(direct_edit::preview(&locked, &res).is_err());
        let mut yoke = make_input(&doc, -11.5);
        yoke["document"]["frame"]["geometry"]["chainstay_layout"] = json!("legacy_yoke");
        assert!(direct_edit::preview(&yoke, &res).is_err());
    }

    #[test]
    fn exact_stay_plan_offset_preserves_the_other_bend_parameters() {
        check_exact_plan_offset("top", "chain");
        check_exact_plan_offset("seat_plan", "seat");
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
