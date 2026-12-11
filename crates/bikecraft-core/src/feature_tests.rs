//! Frame features (#226): threads and bores of mounts, port fittings, and the
//! catalogue presets solved on a real frame.

use crate::interfaces::{distance, vector, Vector};
use crate::{assembly, component_library, Resources};
use serde_json::{json, Value};

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

fn road(r: &Resources) -> Value {
    crate::projects::new("road", None, r).unwrap()
}

/// The road frame with a modeled rear triangle, for the stay eyelets.
fn road_with_stays(r: &Resources) -> Value {
    let request = json!({"contract_version":1,"operation":"project.rear_triangle","payload":{"document":road(r)}});
    let response = crate::execute(&request, r);
    assert_eq!(response["ok"], true, "{}", response["errors"]);
    response["result"]["document"].clone()
}

fn v(value: &Value) -> Vector {
    vector(value).unwrap()
}

fn presets(family: &str) -> Vec<Value> {
    component_library::library()["presets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["family"] == family)
        .cloned()
        .collect()
}

fn feature(preset: &Value, id: &str) -> Value {
    let mut record = preset["parameters"].clone();
    record["id"] = json!(id);
    record["preset"] = preset["id"].clone();
    record
}

#[test]
fn threads_set_the_bore_and_the_tube_hole() {
    let r = resources();
    let doc = road(&r);
    let mount = |thread: Value, bore: Value| {
        let mut m = json!({"id":"m","count":1,"equipment":"bosses","placement":{"offset_mm":150,"angle_deg":0}});
        if !thread.is_null() {
            m["thread"] = thread;
        }
        if !bore.is_null() {
            m["bore_diameter_mm"] = bore;
        }
        assembly::set_accessories(&doc, &[m], &r).and_then(|d| assembly::solve(&d, &r))
    };
    for (thread, bore, label, expected) in [
        (Value::Null, Value::Null, "M5", (5., 5.)),
        (json!("M4"), Value::Null, "M4", (4., 4.)),
        (json!("M5_rivnut"), Value::Null, "M5_rivnut", (5., 7.)),
        (json!("plain"), json!(6.5), "plain", (6.5, 6.5)),
    ] {
        let solved = mount(thread, bore).unwrap();
        let m = &solved["accessories"]["mounts"][0];
        assert_eq!(m["thread"], label);
        assert_eq!(
            (
                m["bore_mm"].as_f64().unwrap(),
                m["tube_hole_mm"].as_f64().unwrap()
            ),
            expected,
            "{label}"
        );
    }
    // A plain hole needs its bore; a threaded one takes none; bores stay in range.
    assert!(mount(json!("plain"), Value::Null).is_err());
    assert!(mount(json!("M5"), json!(5)).is_err());
    assert!(mount(json!("plain"), json!(2)).is_err());
    // The bore stays inside its 10 mm boss: no ring with a negative wall.
    assert!(mount(json!("plain"), json!(10)).is_err());
    assert!(mount(json!("M6"), Value::Null).is_err());
}

/// The port schedule has one angle column in the legacy clock (0 on the
/// drive side): a placed port at a legacy port's spot gets the same clock.
#[test]
fn placed_and_legacy_ports_print_the_same_clock() {
    let r = resources();
    let doc = road(&r);
    let solve = |guides: Value| {
        let doc = assembly::set_cables(&doc, &json!({"guides":guides,"routes":[]}), &r).unwrap();
        assembly::solve(&doc, &r).unwrap()
    };
    let legacy = json!({"id":"old","kind":"port","tube":"down_tube","length_mm":8,"width_mm":4,
        "channels":1,"stand_off_mm":0,"reference":"start","distance_mm":200,"clock_deg":30});
    let migrated = solve(json!([legacy]))["cables"]["guides"][0]["migrated_placement"].clone();
    assert!(migrated.is_object(), "{migrated}");
    let placed = json!({"id":"new","kind":"port","tube":"down_tube","length_mm":8,"width_mm":4,
        "channels":1,"stand_off_mm":0,"placement":migrated});
    let solved = solve(json!([legacy, placed]));
    let holes = &solved["cables"]["drillings"];
    assert_eq!(holes[0]["clock_deg"], 30.0);
    // The handoff keeps a placed port's clock_deg null; the schedule derives it.
    assert!(holes[1]["clock_deg"].is_null(), "{holes}");
    for guide in solved["cables"]["guides"].as_array().unwrap() {
        let clock = crate::schedule_clock(&guide["placement"]).unwrap();
        assert!((clock - 30.0).abs() < 1e-6, "{guide}");
    }
}

#[test]
fn fittings_are_ports_and_routes_never_pass_vents_or_drains() {
    let r = resources();
    let doc = road(&r);
    let port = |id: &str, fitting: &str, offset: f64| {
        json!({"id":id,"kind":"port","tube":"down_tube","length_mm":8,"width_mm":4,"channels":1,"stand_off_mm":0,
            "fitting":fitting,"placement":{"offset_mm":offset,"angle_deg":180}})
    };
    let cables = |guides: Value, routes: Value| {
        assembly::set_cables(&doc, &json!({"guides":guides,"routes":routes}), &r)
    };
    let solved = assembly::solve(
        &cables(
            json!([port("vent", "vent", 200.), port("drain", "drain", 400.)]),
            json!([]),
        )
        .unwrap(),
        &r,
    )
    .unwrap();
    let drillings = solved["cables"]["guides"].as_array().unwrap();
    assert_eq!(drillings[0]["fitting"], "vent");
    assert_eq!(drillings[1]["fitting"], "drain");
    // Only ports take a fitting.
    let mut stop = port("stop", "grommet", 200.);
    stop["kind"] = json!("stop");
    assert!(cables(json!([stop]), json!([])).is_err());
    // A route through a vent is refused; through a grommet port it is fine.
    let route = |guide: &str| {
        json!([{"id":"wire","purpose":"rear_brake","diameter_mm":3,"bend_radius_mm":30,
            "waypoints":[[300,0,600],{"guide":guide,"channel":1},[-100,0,250]]}])
    };
    let error = cables(json!([port("vent", "vent", 200.)]), route("vent")).unwrap_err();
    assert!(error.to_string().contains("vent or drain"), "{error}");
    cables(json!([port("g", "grommet", 200.)]), route("g")).unwrap();
}

/// Every boss and port preset is a valid library entry and solves on a frame
/// with the stays it needs; the two-boss bottle preset sits 64 mm apart, and
/// the bottom bracket guide boss is a placeholder shell next to the BB.
#[test]
fn catalogue_presets_solve_on_a_real_frame() {
    let r = resources();
    let doc = road_with_stays(&r);
    let bosses = presets("feature_boss");
    let ports = presets("feature_port");
    assert!(bosses.len() >= 7 && ports.len() >= 8);
    for preset in bosses.iter().chain(&ports) {
        component_library::validate(preset, false)
            .unwrap_or_else(|e| panic!("{}: {e}", preset["id"]));
    }
    let mounts: Vec<Value> = bosses
        .iter()
        .enumerate()
        .map(|(i, p)| feature(p, &format!("m{i}")))
        .collect();
    let doc = assembly::set_accessories(&doc, &mounts, &r).unwrap();
    let guides: Vec<Value> = ports
        .iter()
        .enumerate()
        .map(|(i, p)| feature(p, &format!("g{i}")))
        .collect();
    let doc = assembly::set_cables(&doc, &json!({"guides":guides,"routes":[]}), &r).unwrap();
    let solved = assembly::solve(&doc, &r).unwrap();
    let solved_mounts = solved["accessories"]["mounts"].as_array().unwrap();
    for (m, p) in solved_mounts.iter().zip(&bosses) {
        assert_eq!(m["preset"], p["id"]);
        assert!(m["placement"]["surface_mm"].is_array(), "{}", p["id"]);
        let bosses = m["bosses"].as_array().unwrap();
        assert_eq!(
            bosses.len() as u64,
            p["parameters"]["count"].as_u64().unwrap()
        );
        if p["id"] == "bottle-bosses-m5-64" {
            let gap = distance(
                v(&bosses[0]["placement"]["surface_mm"]),
                v(&bosses[1]["placement"]["surface_mm"]),
            );
            assert!((gap - 64.).abs() < 1e-6, "{gap}");
            assert_eq!(m["thread"], "M5");
        }
        if p["id"] == "bb-cable-guide-m5" {
            let point = v(&m["placement"]["surface_mm"]);
            assert!(point[0].hypot(point[2]) < 80., "{point:?}");
            assert_eq!(m["placement"]["reference"]["kind"], "miter_start");
        }
    }
    for (g, p) in solved["cables"]["guides"]
        .as_array()
        .unwrap()
        .iter()
        .zip(&ports)
    {
        assert_eq!(g["preset"], p["id"]);
        assert_eq!(g["fitting"], p["parameters"]["fitting"]);
        assert!(g["placement"]["surface_mm"].is_array(), "{}", p["id"]);
    }
}

// ----- angled ports and slots (#227) ---------------------------------------------------

fn dot(a: Vector, b: Vector) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// Distance from a point to the line through `origin` along the unit `axis`.
fn off_line(p: Vector, origin: Vector, axis: Vector) -> f64 {
    let d = sub(p, origin);
    let along = dot(d, axis);
    (dot(d, d) - along * along).max(0.).sqrt()
}

fn port(id: &str, tool: Value, size: (f64, f64)) -> Value {
    json!({"id":id,"kind":"port","tube":"down_tube","length_mm":size.0,"width_mm":size.1,
        "channels":1,"stand_off_mm":0,"placement":{"offset_mm":250,"angle_deg":0},"tool":tool})
}

fn solve_ports(doc: &Value, guides: Value, routes: Value, r: &crate::Resources) -> Value {
    let doc = assembly::set_cables(doc, &json!({"guides":guides,"routes":routes}), r).unwrap();
    assembly::solve(&doc, r).unwrap()
}

/// A 6 mm round drill tilted 30° along a round down tube: every opening point
/// lies on both cylinders, and on the top generator, where the tube surface
/// is a straight line, the opening reaches exactly r / cos 30° each way, the
/// section of the tool cylinder by that plane.
#[test]
fn tilted_round_port_matches_the_cylinder_intersection() {
    let r = resources();
    let doc = road(&r);
    let solved = solve_ports(
        &doc,
        json!([port("p", json!({"tilt_along_deg":30}), (6., 6.))]),
        json!([]),
        &r,
    );
    let tube = &solved["geometry"]["tubes"]["down_tube"];
    let (start, end) = (v(&tube["start"]), v(&tube["end"]));
    let t = crate::interfaces::unit(sub(end, start)).unwrap();
    let radius = tube["stock"]["od"].as_f64().unwrap() / 2.;
    let g = &solved["cables"]["guides"][0];
    let tool = &g["tool"];
    let axis = v(&tool["tool_axis"]);
    let surface = v(&g["surface_mm"]);
    // 30° from the surface normal, leaning toward the tube end.
    assert!((tool["tool_angle_deg"].as_f64().unwrap() - 30.).abs() < 1e-9);
    assert!((dot(axis, t) - 0.5).abs() < 1e-12);
    for point in tool["opening"]["points_mm"].as_array().unwrap() {
        let p = v(point);
        assert!((off_line(p, start, t) - radius).abs() < 1e-9, "tube");
        assert!((off_line(p, surface, axis) - 3.).abs() < 1e-9, "drill");
    }
    let developed = tool["opening"]["developed_mm"].as_array().unwrap();
    let major = 3. / 30_f64.to_radians().cos();
    for (i, along) in [(0, major), (24, -major)] {
        assert!(
            (developed[i][0].as_f64().unwrap() - along).abs() < 1e-9,
            "{}",
            developed[i]
        );
        assert!(developed[i][1].as_f64().unwrap().abs() < 1e-9);
    }
    assert!((tool["opening"]["along_mm"].as_f64().unwrap() - 2. * major).abs() < 1e-9);
    // A tilted tool is not the existing radial CAD cut; the report says why.
    assert_eq!(g["port_status"], "marker_only");
    assert_eq!(tool["cut_limits"], json!(["tool_angle"]));
    let hole = &solved["cables"]["drillings"][0];
    assert_eq!(hole["tool"]["tool_angle_deg"], tool["tool_angle_deg"]);
}

/// The same drill on a straight oval down tube (40 × 28): opening points on
/// the elliptic cylinder and the drill, and the same r / cos 30° on the flat
/// generator at the top vertex.
#[test]
fn tilted_port_on_an_oval_tube_matches_the_elliptic_cylinder() {
    let r = resources();
    let mut doc = road(&r);
    let station =
        json!({"kind":"oval","width_mm":40,"height_mm":28,"wall_mm":1.2,"corner_radius_mm":0});
    let mut first = station.clone();
    first["s_mm"] = json!(0);
    let mut last = station;
    last["s_mm"] = json!(1000);
    doc["geometry"]["tube_overrides"] = json!({"down_tube":{"stock_length_mm":1000,
        "source":"Oval test stock","stations":[first,last]}});
    let solved = solve_ports(
        &doc,
        json!([
            port("p", json!({"tilt_along_deg":30}), (6., 6.)),
            port(
                "q",
                json!({"tilt_side_deg":-25,"slot_angle_deg":20,"end_radius_mm":1}),
                (10., 4.)
            )
        ]),
        json!([]),
        &r,
    );
    let tube = &solved["geometry"]["tubes"]["down_tube"];
    let (start, end) = (v(&tube["start"]), v(&tube["end"]));
    let t = crate::interfaces::unit(sub(end, start)).unwrap();
    let up = crate::placement::top(t).unwrap();
    let lateral = crate::interfaces::cross(up, t);
    for g in solved["cables"]["guides"].as_array().unwrap() {
        let tool = &g["tool"];
        let (axis, surface) = (v(&tool["tool_axis"]), v(&g["surface_mm"]));
        assert_eq!(tool["section_kind"], "oval");
        for point in tool["opening"]["points_mm"].as_array().unwrap() {
            let d = sub(v(point), start);
            let (x, y) = (dot(d, lateral) / 20., dot(d, up) / 14.);
            assert!((x * x + y * y - 1.).abs() < 1e-9, "{x} {y}");
            if g["id"] == "p" {
                assert!((off_line(v(point), surface, axis) - 3.).abs() < 1e-9);
            }
        }
    }
    let developed = &solved["cables"]["guides"][0]["tool"]["opening"]["developed_mm"];
    let major = 3. / 30_f64.to_radians().cos();
    assert!((developed[0][0].as_f64().unwrap() - major).abs() < 1e-9);
    assert_eq!(
        solved["cables"]["guides"][1]["tool"]["cut_limits"],
        json!(["host", "tool_angle", "slot_shape"])
    );
}

/// An untilted tool keeps the radial CAD cut on the down tube; a port on the
/// seat tube names its host; a tool on a guide or out of range is refused.
#[test]
fn port_tools_validate_and_name_their_cut_limits() {
    let r = resources();
    let doc = road(&r);
    let mut seat = port("s", json!({}), (8., 4.));
    seat["tube"] = json!("seat_tube");
    let solved = solve_ports(
        &doc,
        json!([port("p", json!({}), (8., 4.)), seat]),
        json!([]),
        &r,
    );
    let guides = solved["cables"]["guides"].as_array().unwrap();
    assert_eq!(guides[0]["port_status"], "straight_round_host");
    assert_eq!(guides[1]["tool"]["cut_limits"], json!(["host"]));
    // A radial stadium along the tube: 8 mm along, 4 mm around (chord ≈ arc).
    let opening = &guides[0]["tool"]["opening"];
    assert!((opening["along_mm"].as_f64().unwrap() - 8.).abs() < 1e-9);
    let set = |guide: Value| assembly::set_cables(&doc, &json!({"guides":[guide]}), &r);
    for tool in [
        json!({"tilt_along_deg":61}),
        json!({"axis":"skew"}),
        json!({"end_radius_mm":2.5}),
        json!({"slot_angle_deg":-91}),
    ] {
        assert!(set(port("p", tool.clone(), (8., 4.))).is_err(), "{tool}");
    }
    let mut guide = port("g", json!({}), (8., 4.));
    guide["kind"] = json!("guide");
    assert!(set(guide).is_err());
}

/// A route through a tilted port passes it along the tool axis: the bend
/// before the port ends exactly at the port heading inward, the bend after
/// starts there. A legacy port without a tool keeps its old corner rule.
#[test]
fn routes_enter_a_tilted_port_along_its_tool_axis() {
    let r = resources();
    let doc = road(&r);
    let route = |radius: f64| {
        json!([{"id":"wire","purpose":"rear_brake","routing":"mixed","diameter_mm":4,"bend_radius_mm":radius,
            "internal_spans":[{"entry":"in","exit":"out"}],
            "waypoints":[[400,0,700],{"guide":"in"},{"guide":"out"},[-200,0,150]]}])
    };
    let mut exit = port("out", json!({"tilt_along_deg":-40}), (6., 6.));
    exit["placement"] = json!({"offset_mm":120,"angle_deg":180});
    let mut entry = port("in", json!({"tilt_along_deg":40}), (6., 6.));
    entry["placement"] = json!({"offset_mm":450,"angle_deg":0});
    let guides = json!([entry, exit]);
    let solved = solve_ports(&doc, guides.clone(), route(20.), &r);
    let path = &solved["cables"]["routes"][0];
    assert_eq!(path["status"], "feasible", "{path}");
    assert_eq!(path["port_entries"][0]["direction"], "in");
    assert_eq!(path["port_entries"][1]["direction"], "out");
    let ports = solved["cables"]["guides"].as_array().unwrap();
    let (p, axis) = (
        v(&ports[0]["surface_mm"]),
        v(&ports[0]["tool"]["tool_axis"]),
    );
    let arcs: Vec<&Value> = path["segments"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kind"] == "arc")
        .collect();
    let into = arcs
        .iter()
        .find(|a| distance(v(&a["end_mm"]), p) < 1e-6)
        .expect("bend ending at the port");
    let heading = crate::interfaces::unit(crate::interfaces::cross(
        v(&into["normal"]),
        sub(v(&into["end_mm"]), v(&into["center_mm"])),
    ))
    .unwrap();
    assert!(
        distance(heading, [-axis[0], -axis[1], -axis[2]]) < 1e-6,
        "{heading:?}"
    );
    assert!(arcs.iter().any(|a| distance(v(&a["start_mm"]), p) < 1e-6));
    // A housing too stiff to make the turn into the port cannot be routed.
    let stiff = solve_ports(&doc, guides, route(200.), &r);
    assert_ne!(stiff["cables"]["routes"][0]["status"], "feasible");
    // Without a tool the port keeps the old rule: a corner there is sharp.
    let legacy = json!([
        {"id":"in","kind":"port","tube":"down_tube","length_mm":6,"width_mm":6,"channels":1,"stand_off_mm":0,"placement":{"offset_mm":450,"angle_deg":0}},
        {"id":"out","kind":"port","tube":"down_tube","length_mm":6,"width_mm":6,"channels":1,"stand_off_mm":0,"placement":{"offset_mm":120,"angle_deg":180}}
    ]);
    let old = solve_ports(&doc, legacy, route(20.), &r);
    assert_eq!(old["cables"]["routes"][0]["status"], "sharp_waypoint");
    assert!(old["cables"]["routes"][0].get("port_entries").is_none());
}
