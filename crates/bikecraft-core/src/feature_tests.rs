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
/// the bottom bracket guide boss bolts under the shell (#228).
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
            // Under the shell, on the centre plane of the 68 mm shell (#228).
            let od = doc["frame"]["geometry"]["bb_od"].as_f64().unwrap();
            assert!(distance(point, [0., 0., -od / 2.]) < 1e-9, "{point:?}");
            assert_eq!(m["placement"]["host"], "bb_shell");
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
    // The CAD adapter (#231) cuts a tilted tool on a round tube too.
    assert_eq!(g["port_status"], "cad_cut");
    assert_eq!(tool["cut_limits"], json!([]));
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
        json!([])
    );
}

/// Ports on the down and seat tubes are CAD cuts (#231); a tool on a guide
/// or out of range is refused.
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
    assert_eq!(guides[0]["port_status"], "cad_cut");
    assert_eq!(guides[1]["tool"]["cut_limits"], json!([]));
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

// ----- bottom bracket shell standards and holes (#228) ----------------------------------

/// The workshop report of a document (the shell standard, holes, vents).
fn workshop(doc: &Value, r: &Resources) -> Value {
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"frame.workshop","payload":{"document":doc}}),
        r,
    );
    assert_eq!(response["ok"], true, "{}", response["errors"]);
    response["result"].clone()
}

fn geometry_edit(doc: &Value, changes: Value, r: &Resources) -> crate::CoreResult<Value> {
    assembly::apply_geometry(doc, &json!({ "changes": changes }), r)
}

/// The sourced table fixes width and bore; changing them takes the explicit
/// custom choice; the generic shell keeps its geometry and its warning.
#[test]
fn bb_standards_fix_width_and_bore_until_custom() {
    let r = resources();
    let table = crate::bb_shell::standards()["standards"]
        .as_array()
        .unwrap();
    let ids: Vec<_> = table.iter().map(|s| s["id"].as_str().unwrap()).collect();
    for id in [
        "bsa-68",
        "bsa-73",
        "italian-70",
        "t47-68",
        "t47-86",
        "bb30-68",
        "pf30-68",
        "bb86",
        "bb92",
        "eccentric-54-68",
    ] {
        assert!(ids.contains(&id), "{id}");
    }
    for s in table {
        assert!(!s["sources"].as_array().unwrap().is_empty(), "{}", s["id"]);
        assert!(s["bore_mm"].as_f64().unwrap() < s["od_mm"].as_f64().unwrap());
        assert_eq!(
            s["thread"].is_object(),
            s["kind"] == "threaded",
            "{}",
            s["id"]
        );
    }
    // Generic parity: no standard is written, and the warning stays.
    let doc = assembly::set_accessories(&road(&r), &[], &r).unwrap();
    assert!(doc["frame"]["geometry"].get("bb_standard").is_none());
    let generic = workshop(&doc, &r)["bb_shell"].clone();
    assert_eq!(generic["standard"], Value::Null);
    assert!(generic["warning"]
        .as_str()
        .unwrap()
        .contains("not verified"));

    let t47 = json!({"bb_standard":"t47-68","bb_width":68,"bb_bore":45.92,"bb_od":50.8});
    let doc = geometry_edit(&doc, t47, &r).unwrap();
    let shell = workshop(&doc, &r)["bb_shell"].clone();
    assert_eq!(shell["label"], "T47 68");
    assert_eq!(shell["thread"]["designation"], "M47 × 1.0");
    assert!(shell.get("warning").is_none());
    // A standard's width or bore changes only through custom.
    let error = geometry_edit(&doc, json!({"bb_width":73}), &r).unwrap_err();
    assert!(error.to_string().contains("choose custom"), "{error}");
    let error = geometry_edit(&doc, json!({"bb_bore":45}), &r).unwrap_err();
    assert!(error.to_string().contains("choose custom"), "{error}");
    let custom = geometry_edit(&doc, json!({"bb_standard":"custom","bb_width":73}), &r).unwrap();
    let shell = workshop(&custom, &r)["bb_shell"].clone();
    assert_eq!(
        (shell["kind"].as_str(), shell["width_mm"].as_f64()),
        (Some("custom"), Some(73.))
    );
    assert!(geometry_edit(&doc, json!({"bb_standard":"bsa-99"}), &r).is_err());

    // Applying the generic shell preset drops the recorded standard.
    let generic = component_library::library()["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "generic-bb-shell")
        .unwrap()
        .clone();
    let applied = component_library::apply(&doc, "bb_shell", &generic, &r).unwrap();
    let applied = applied.get("document").unwrap_or(&applied);
    assert!(
        applied["frame"]["geometry"]["bb_standard"].is_null(),
        "{}",
        applied["frame"]["geometry"]
    );
}

/// Holes on the shell: clock 0° on top, +90° forward, offset from the centre
/// plane; the legacy clock bases are refused around the shell's axis.
#[test]
fn shell_holes_sit_by_clock_and_offset_from_the_centre_plane() {
    let r = resources();
    let doc = road(&r);
    let od = doc["geometry"]["bb_od"].as_f64().unwrap();
    let mount = |angle: f64, offset: f64| {
        json!({"id":"guide-bolt","tube":"bb_shell","count":1,"equipment":"bosses","thread":"M5",
            "boss_diameter_mm":8,"boss_height_mm":1,
            "placement":{"reference":"joint","joint":"bb","offset_mm":offset,"around":"angle","angle_deg":angle}})
    };
    for (angle, offset, expected) in [
        (180., 0., [0., 0., -od / 2.]),
        (90., 10., [od / 2., 10., 0.]),
        (0., -20., [0., -20., od / 2.]),
    ] {
        let d = assembly::set_accessories(&doc, &[mount(angle, offset)], &r).unwrap();
        let solved = assembly::solve(&d, &r).unwrap();
        let boss = &solved["accessories"]["mounts"][0]["bosses"][0];
        let at = v(&boss["placement"]["surface_mm"]);
        assert!(distance(at, expected) < 1e-9, "{angle}: {at:?}");
        assert_eq!(boss["placement"]["host"], "bb_shell");
    }
    let mut legacy = mount(180., 0.);
    legacy.as_object_mut().unwrap().remove("placement");
    let error = assembly::set_accessories(&doc, &[legacy], &r).unwrap_err();
    assert!(error.to_string().contains("needs a placement"), "{error}");
    let port = json!({"id":"drain","kind":"port","tube":"bb_shell","length_mm":4,"width_mm":4,"channels":1,
        "stand_off_mm":0,"fitting":"drain"});
    let error = assembly::set_cables(&doc, &json!({"guides":[port],"routes":[]}), &r).unwrap_err();
    assert!(error.to_string().contains("needs a placement"), "{error}");
}

/// A shell hole inside the down tube's footprint is reported, one under the
/// shell is not; the footprint is the real tube cylinder, checked here
/// against the distance from the hole to the down tube's own axis.
#[test]
fn shell_holes_inside_a_tube_footprint_are_reported() {
    let r = resources();
    let doc = road_with_stays(&r);
    let od = doc["geometry"]["bb_od"].as_f64().unwrap();
    let geometry = crate::execute(
        &json!({"contract_version":1,"operation":"frame.solve","payload":{"document":doc}}),
        &r,
    )["result"]
        .clone();
    let tube = &geometry["tubes"]["down_tube"];
    let (start, end) = (v(&tube["start"]), v(&tube["end"]));
    let axis = {
        let d = sub(end, start);
        let n = dot(d, d).sqrt();
        [d[0] / n, d[1] / n, d[2] / n]
    };
    let radius = tube["stock"]["od"].as_f64().unwrap() / 2.;
    let clock = axis[0].atan2(axis[2]).to_degrees();
    let hole = 2.5;
    let mut inside = 0;
    for step in -12..12 {
        let angle = clock + f64::from(step) * 7.5;
        let angle = (angle + 180.).rem_euclid(360.) - 180.;
        let port = json!({"id":"internal","kind":"port","tube":"bb_shell","length_mm":5,"width_mm":5,"channels":1,
            "stand_off_mm":0,"placement":{"reference":"joint","joint":"bb","offset_mm":0,"around":"angle","angle_deg":angle}});
        let solved = solve_ports(&doc, json!([port]), json!([]), &r);
        let guide = &solved["cables"]["guides"][0];
        let point = v(&guide["surface_mm"]);
        assert!((point[0].hypot(point[2]) - od / 2.).abs() < 1e-9);
        let gap = off_line(point, start, axis);
        let expected = dot(sub(point, start), axis) > 0. && gap < radius + hole;
        let rows = guide["shell_footprints"].as_array().unwrap();
        let down = rows.iter().find(|f| f["tube"] == "down_tube");
        assert_eq!(down.is_some(), expected, "{angle}: {rows:?}");
        if let Some(found) = down {
            inside += 1;
            let clearance = found["clearance_mm"].as_f64().unwrap();
            assert!((clearance - (gap - radius - hole)).abs() < 1e-9, "{angle}");
        }
        if (angle - (clock - 180.)).abs() < 1e-9 || (angle - (clock + 180.)).abs() < 1e-9 {
            assert!(rows.is_empty(), "{rows:?}");
        }
    }
    assert!(inside >= 3, "{inside}");
    // Under the shell: no tube there.
    let port = json!({"id":"drain","kind":"port","tube":"bb_shell","length_mm":4,"width_mm":4,"channels":1,
        "stand_off_mm":0,"fitting":"drain","placement":{"reference":"joint","joint":"bb","offset_mm":0,"around":"angle","angle_deg":180}});
    let solved = solve_ports(&doc, json!([port]), json!([]), &r);
    assert_eq!(solved["cables"]["guides"][0]["shell_footprints"], json!([]));
    assert_eq!(solved["cables"]["drillings"][0]["tube"], "bb_shell");
}

/// The workshop lists every hole to drill: shell bosses and ports in the
/// shared convention, with size or thread and footprints, as rows and CSV.
#[test]
fn workshop_lists_the_holes_to_drill() {
    let r = resources();
    let doc = road(&r);
    let plain = workshop(&doc, &r);
    assert_eq!(plain["drilling"]["holes"], json!([]));
    assert_eq!(plain["drilling_csv"].as_str().unwrap().lines().count(), 1);
    assert!(plain["bb_shell"]["warning"].is_string());

    let guide_bolt = presets("feature_boss")
        .into_iter()
        .find(|p| p["id"] == "bb-cable-guide-m5")
        .unwrap();
    let doc = assembly::set_accessories(&doc, &[feature(&guide_bolt, "bolt")], &r).unwrap();
    let drain = json!({"id":"drain","kind":"port","tube":"bb_shell","length_mm":4,"width_mm":4,"channels":1,
        "stand_off_mm":0,"fitting":"drain","placement":{"reference":"joint","joint":"bb","offset_mm":12,"around":"angle","angle_deg":180}});
    let doc = assembly::set_cables(&doc, &json!({"guides":[drain],"routes":[]}), &r).unwrap();
    let report = workshop(&doc, &r);
    let holes = report["drilling"]["holes"].as_array().unwrap();
    assert_eq!(holes.len(), 2, "{holes:?}");
    let bolt = &holes[0];
    assert_eq!(
        (bolt["kind"].as_str(), bolt["host"].as_str()),
        (Some("boss"), Some("bb_shell"))
    );
    assert_eq!(
        (bolt["thread"].as_str(), bolt["diameter_mm"].as_f64()),
        (Some("M5"), Some(5.))
    );
    assert!((bolt["angle_deg"].as_f64().unwrap().abs() - 180.).abs() < 1e-9);
    let drain = &holes[1];
    assert_eq!(
        (drain["kind"].as_str(), drain["fitting"].as_str()),
        (Some("port"), Some("drain"))
    );
    assert!(
        (drain["station_mm"].as_f64().unwrap() - bolt["station_mm"].as_f64().unwrap() - 12.).abs()
            < 1e-9
    );
    let csv = report["drilling_csv"].as_str().unwrap();
    let lines: Vec<_> = csv.lines().collect();
    assert!(lines[0].starts_with("project,id,feature,kind,host,station_mm,angle_deg"));
    assert_eq!(lines.len(), 3);
    assert!(
        lines[2].contains("\"drain\"") && lines[2].contains("\"4.00 x 4.00\""),
        "{}",
        lines[2]
    );
}

// ----- vents and drains (#229) ---------------------------------------------------------

fn venting(doc: &Value, r: &Resources) -> Value {
    workshop(doc, r)["venting"].clone()
}

fn row<'a>(report: &'a Value, tube: &str) -> &'a Value {
    report["tubes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tube"] == tube)
        .unwrap()
}

fn with_cables(doc: &Value, changes: Value, r: &Resources) -> Value {
    assembly::set_cables(doc, &changes, r).unwrap()
}

/// Sealing is inferred only where clear; stays wait for the user's mark. One
/// vent is proposed per sealed tube with none, the down tube's hidden inside
/// the shell under its footprint; applying them leaves nothing to propose.
#[test]
fn vents_are_proposed_once_per_sealed_tube_and_never_twice() {
    let r = resources();
    let doc = assembly::set_accessories(&road_with_stays(&r), &[], &r).unwrap();
    let report = venting(&doc, &r);
    for (tube, sealed, source) in [
        ("top_tube", json!(true), "inferred"),
        ("down_tube", json!(true), "inferred"),
        ("seat_tube", json!(false), "inferred"),
        ("head_tube", json!(false), "inferred"),
        ("chain_left", Value::Null, "uncertain"),
        ("seat_drive", Value::Null, "uncertain"),
    ] {
        let t = row(&report, tube);
        assert_eq!(
            (&t["sealed"], t["source"].as_str()),
            (&sealed, Some(source)),
            "{tube}"
        );
    }
    assert_eq!(report["unvented"], json!(["top_tube", "down_tube"]));
    assert_eq!(report["uncertain"].as_array().unwrap().len(), 4);
    let vents = report["proposed_vents"].as_array().unwrap();
    assert_eq!(vents.len(), 2);
    let down = &row(&report, "down_tube")["proposal"];
    assert_eq!(
        (down["guide"]["tube"].as_str(), down["hidden"].as_str()),
        (Some("bb_shell"), Some("inside_down_tube_footprint"))
    );
    assert_eq!(
        (
            down["guide"]["width_mm"].as_f64(),
            down["guide"]["fitting"].as_str()
        ),
        (Some(2.), Some("vent"))
    );
    // A vent hidden in the shell vents the down tube: its hole lies inside
    // the down tube's footprint.
    let applied = with_cables(&doc, json!({"guides":vents}), &r);
    let after = venting(&applied, &r);
    assert_eq!(after["proposed_vents"], json!([]));
    assert_eq!(after["unvented"], json!([]));
    assert_eq!(
        row(&after, "down_tube")["vented_by"],
        json!(["vent-down-tube"])
    );
    assert_eq!(
        row(&after, "top_tube")["vented_by"],
        json!(["vent-top-tube"])
    );

    // Marks: a stay marked sealed gets a vent; a tube marked open needs none.
    let marked = with_cables(
        &doc,
        json!({"sealed_tubes":{"chain_left":true,"top_tube":false}}),
        &r,
    );
    let report = venting(&marked, &r);
    assert_eq!(row(&report, "chain_left")["source"], "user");
    assert_eq!(report["unvented"], json!(["down_tube", "chain_left"]));
    let chain = &row(&report, "chain_left")["proposal"]["guide"];
    assert_eq!(chain["tube"], "chain_left");
    assert!(assembly::set_cables(&doc, &json!({"sealed_tubes":{"bb_shell":true}}), &r).is_err());
    // The seat tube starts at the shell: its vent sits just past the shell's
    // edge, not where a joint with the seat tube's own top would put it.
    let seat = with_cables(&doc, json!({"sealed_tubes":{"seat_tube":true}}), &r);
    let report = venting(&seat, &r);
    let vent = &row(&report, "seat_tube")["proposal"]["guide"];
    assert_eq!(vent["tube"], "seat_tube");
    let offset = vent["placement"]["offset_mm"].as_f64().unwrap();
    assert!(offset < 60., "{offset}");
    // A boss's hole vents its tube.
    let boss = json!({"id":"bosses","tube":"top_tube","count":1,"equipment":"bosses","placement":{"offset_mm":200,"angle_deg":0}});
    let bossed = assembly::set_accessories(&doc, &[boss], &r).unwrap();
    assert_eq!(
        row(&venting(&bossed, &r), "top_tube")["vented_by"],
        json!(["bosses"])
    );
}

/// Low points take a drain: under the shell, at the foot of the seat tube,
/// and at each chainstay's lower end, here the BB end, checked against the
/// stay's own end heights.
#[test]
fn drains_sit_at_the_low_points() {
    let r = resources();
    let doc = assembly::set_accessories(&road_with_stays(&r), &[], &r).unwrap();
    let report = venting(&doc, &r);
    let lows = report["low_points"].as_array().unwrap();
    let tubes: Vec<_> = lows.iter().map(|l| l["tube"].as_str().unwrap()).collect();
    assert_eq!(
        tubes,
        ["bb_shell", "seat_tube", "chain_left", "chain_drive"]
    );
    let od = doc["frame"]["geometry"]["bb_od"].as_f64().unwrap();
    assert!(distance(v(&lows[0]["surface_mm"]), [0., 0., -od / 2.]) < 1e-9);
    let solved = assembly::solve(&doc, &r).unwrap();
    for low in &lows[2..] {
        let stay = &solved["geometry"]["rear_triangle"]["stays"][low["tube"].as_str().unwrap()];
        let segments = stay["segments"].as_array().unwrap();
        let first = v(&segments[0]["start_mm"]);
        let last = v(&segments[segments.len() - 1]["end_mm"]);
        assert!(first[2] < last[2], "the BB end is the lower end here");
        let at = v(&low["surface_mm"]);
        assert!(distance(at, first) < distance(at, last), "{at:?}");
        assert!(at[2] < first[2], "underneath: {at:?}");
    }
    assert_eq!(report["proposed_drains"].as_array().unwrap().len(), 4);
    let drained = with_cables(&doc, json!({"guides":report["proposed_drains"]}), &r);
    let after = venting(&drained, &r);
    assert_eq!(after["proposed_drains"], json!([]));
    assert_eq!(after["low_points"][0]["drains"], json!(["drain-bb-shell"]));
}

/// The heat advisory: a sealed tube with no vent warns only when one of its
/// joints is welded or brazed; bonded or unset joints add no heat.
#[test]
fn sealed_tubes_without_a_vent_warn_only_under_heat() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[], &r).unwrap();
    assert_eq!(venting(&doc, &r)["warnings"], json!([]));
    let method =
        |m: &str| geometry_edit(&doc, json!({"joining":{"default":{"method":m}}}), &r).unwrap();
    assert_eq!(venting(&method("bonded"), &r)["warnings"], json!([]));
    for m in ["tig", "fillet_brazed", "lugged_brazed"] {
        let warnings = venting(&method(m), &r)["warnings"].clone();
        let tubes: Vec<_> = warnings
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["tube"].as_str().unwrap())
            .collect();
        assert_eq!(tubes, ["top_tube", "down_tube"], "{m}");
        assert_eq!(warnings[0]["methods"], json!([m]));
    }
    // A single brazed joint heats only its own tubes.
    let one = geometry_edit(
        &doc,
        json!({"joining":{"joints":{"down_head":{"method":"fillet_brazed"}}}}),
        &r,
    )
    .unwrap();
    let warnings = venting(&one, &r)["warnings"].clone();
    assert_eq!(warnings.as_array().unwrap().len(), 1);
    assert_eq!(warnings[0]["tube"], "down_tube");
    // The frame-only workshop report carries the same advisory.
    let frame = geometry_edit(
        &road(&r),
        json!({"joining":{"default":{"method":"tig"}}}),
        &r,
    )
    .unwrap();
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"frame.workshop","payload":{"document":frame}}),
        &r,
    );
    assert_eq!(
        response["result"]["venting"]["warnings"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "{}",
        response["errors"]
    );
    // Vents and drains may be 2 mm; other ports stay 3 mm and up.
    let small = |fitting: &str| {
        json!({"id":"small","kind":"port","tube":"down_tube","length_mm":2,"width_mm":2,"channels":1,
            "stand_off_mm":0,"fitting":fitting,"placement":{"offset_mm":200,"angle_deg":180}})
    };
    assert!(assembly::set_cables(&doc, &json!({"guides":[small("vent")]}), &r).is_ok());
    assert!(assembly::set_cables(&doc, &json!({"guides":[small("cable")]}), &r).is_err());
}

// ----- holes on wrap templates and drill-only wraps (#230) ------------------------------

fn feature_frame() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/cad_features/feature-frame.json"
    ))
    .unwrap()
}

fn miter(doc: &Value, joint: &str, extra: Value, r: &Resources) -> Value {
    let mut payload = json!({"document":doc, "joint":joint, "template_language":"en"});
    for (key, value) in extra.as_object().into_iter().flatten() {
        payload[key] = value.clone();
    }
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"frame.miter","payload":payload}),
        r,
    );
    assert_eq!(response["ok"], true, "{joint}: {}", response["errors"]);
    response["result"].clone()
}

/// #294: the pack's 1:1 geometry is opt-in and tiles like the single PDF.
#[test]
fn miter_template_geometry_is_opt_in_and_tiles_like_the_single_pdf() {
    let doc = feature_frame();
    let r = resources();
    let plain = miter(&doc, "down_bb", json!({}), &r);
    assert!(
        plain["template_geometry"].is_null(),
        "not sent unless asked"
    );
    let with = miter(
        &doc,
        "down_bb",
        json!({"include_template_geometry": true}),
        &r,
    );
    let geometry = &with["template_geometry"];
    let width = geometry["width"].as_f64().unwrap();
    let depth = geometry["depth"].as_f64().unwrap();
    assert!(width > 0. && depth > 0.);
    assert!(geometry["outer"].as_array().unwrap().len() > 10);
    assert_eq!(geometry["clock"].as_array().unwrap().len(), 5);
    // The single-template PDF's page count is the pack page count for the same
    // paper: the worker uses the same viewport and overlap.
    let export = miter(
        &doc,
        "down_bb",
        json!({"template_format":"pdf","paper":"a4"}),
        &r,
    )["template_export"]
        .clone();
    let viewport = [210. - 24., 297. - 80. - 64.];
    let tiles =
        |span: f64, space: f64| 1 + ((span - space).max(0.) / (space - 15.)).ceil() as usize;
    assert!(!geometry["tab"].as_array().unwrap().is_empty());
    let expected = tiles(width + 10., viewport[0]) * tiles(depth + 5., viewport[1]);
    assert_eq!(
        export["pages"],
        json!(expected),
        "geometry matches the exported pages"
    );
}

fn decoded(export: &Value) -> String {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(export["content_base64"].as_str().unwrap())
        .unwrap();
    // A PDF writes a string with a letter outside ASCII as hex, in WinAnsi:
    // read it back as the printed letters.
    String::from_utf8_lossy(&bytes)
        .split('\n')
        .map(|line| match line.strip_prefix('<').and_then(|l| l.strip_suffix("> Tj")) {
            Some(hex) => {
                let text: String = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap() as char).collect();
                format!("({text}) Tj")
            }
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The closed polylines on one DXF layer.
fn dxf_layer(dxf: &str, layer: &str) -> Vec<Vec<[f64; 2]>> {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < lines.len() {
        if lines[i] == "LWPOLYLINE" && lines[i + 4] == layer {
            let count: usize = lines[i + 8].parse().unwrap();
            let mut j = i + 11;
            let mut points = Vec::new();
            for _ in 0..count {
                points.push([
                    lines[j + 1].parse().unwrap(),
                    -lines[j + 3].parse::<f64>().unwrap(),
                ]);
                j += 4;
            }
            out.push(points);
        }
        i += 1;
    }
    out
}

/// Every hole of the down and top tubes is drawn once, on the template of
/// its nearer end, at the wrap position measured independently from the
/// template's datum, seam and quarter-turn (within 0.1 mm); the bottle boss
/// on the seam is drawn on both edges, and the tilted slot's outline spans
/// its developed opening. The cut itself does not change.
#[test]
fn miter_templates_draw_their_holes_in_wrap_coordinates() {
    let r = resources();
    let doc = feature_frame();
    let rows = workshop(&doc, &r)["drilling"]["holes"]
        .as_array()
        .unwrap()
        .clone();
    let mut seen = Vec::new();
    for joint in ["down_head", "down_bb", "top_head", "top_seat"] {
        let report = miter(&doc, joint, json!({}), &r);
        let source = &report["source"];
        let (origin, axis) = (v(&source["origin_mm"]), v(&source["inward_axis"]));
        let (up, side) = (
            v(&source["seam_direction"]),
            v(&source["quarter_turn_direction"]),
        );
        let wrap = report["wrap_mm"].as_f64().unwrap();
        let radius = wrap / std::f64::consts::TAU;
        for hole in report["holes"].as_array().into_iter().flatten() {
            let id = hole["id"].as_str().unwrap();
            seen.push(id.to_owned());
            let row = rows.iter().find(|row| row["id"] == id).unwrap();
            let d = sub(v(&row["surface_mm"]), origin);
            let y = dot(d, axis);
            let x = (radius * dot(d, side).atan2(dot(d, up))).rem_euclid(wrap);
            let [hx, hy] = [0, 1].map(|i| hole["wrap_mm"][i].as_f64().unwrap());
            let dx = (hx - x + wrap / 2.).rem_euclid(wrap) - wrap / 2.;
            assert!(
                dx.abs() < 0.1 && (hy - y).abs() < 0.1,
                "{joint} {id}: {hx} {hy} vs {x} {y}"
            );
            assert!(
                y >= 0. && y <= norm_len(&report) / 2. + 1e-9,
                "{joint} {id}"
            );
            assert_eq!(hole["spans_seam"], id.starts_with("bottle"), "{id}");
            if let Some(svg) = report["template_svg"].as_str() {
                assert!(
                    svg.contains(&format!("data-feature=\"{id}\"")),
                    "{joint} {id}"
                );
            }
        }
    }
    seen.sort();
    assert_eq!(seen, ["bottle_boss_1", "bottle_boss_2", "port", "vent"]);

    // The tilted slot on the DXF's HOLES layer: its outline spans the
    // developed opening along and around the tube.
    let joint = ["down_head", "down_bb"]
        .into_iter()
        .find(|j| {
            miter(&doc, j, json!({}), &r)["holes"]
                .as_array()
                .is_some_and(|h| h.iter().any(|h| h["id"] == "port"))
        })
        .unwrap();
    let report = miter(&doc, joint, json!({"template_format":"dxf"}), &r);
    let dxf = decoded(&report["template_export"]);
    assert!(dxf.contains("2\nHOLES\n70\n0\n62\n5\n"));
    assert!(dxf.contains("AcDbSymbolTable\n70\n6\n"));
    let port = rows.iter().find(|row| row["id"] == "port").unwrap();
    let developed = port["developed_mm"].as_array().unwrap();
    let span = |i: usize| {
        let values = developed.iter().map(|p| p[i].as_f64().unwrap());
        values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
    };
    let hole = report["holes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["id"] == "port")
        .unwrap();
    let [hx, hy] = [0, 1].map(|i| hole["wrap_mm"][i].as_f64().unwrap());
    let outline = dxf_layer(&dxf, "HOLES")
        .into_iter()
        .find(|p| p.len() > 40 && p.iter().all(|q| (q[0] - hx).hypot(q[1] - hy) < 12.))
        .expect("port outline");
    let extent = |i: usize| {
        let values = outline.iter().map(|p| p[i]);
        values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
    };
    assert!(
        (extent(0) - span(1)).abs() < 0.1,
        "{} {}",
        extent(0),
        span(1)
    );
    assert!(
        (extent(1) - span(0)).abs() < 0.1,
        "{} {}",
        extent(1),
        span(0)
    );
    assert!(span(0) > 10. / 30_f64.to_radians().cos() - 1.);

    // The fish-mouth is the same with and without the holes.
    let mut plain = doc.clone();
    plain["accessories"] = json!([]);
    plain["cables"] = json!({"guides":[],"routes":[]});
    for joint in ["down_bb", "top_head"] {
        let (a, b) = (
            miter(&doc, joint, json!({}), &r),
            miter(&plain, joint, json!({}), &r),
        );
        assert_eq!(a["samples"], b["samples"], "{joint}");
        assert_eq!(a["cut_profile"], b["cut_profile"], "{joint}");
        assert!(b["holes"].is_null());
    }
}

fn norm_len(report: &Value) -> f64 {
    report["source"]["center_to_center_mm"].as_f64().unwrap()
}

/// #295: the seat tube's own bottom-bracket cope is a first-class wrap. A
/// standard (straight) seat tube gives a saddle symmetric about the frame
/// plane, marked FRONT/BACK on every export.
#[test]
fn the_seat_tube_bb_wrap_marks_the_frame_plane() {
    let r = resources();
    let doc = road(&r);
    let report = miter(&doc, "seat_bb", json!({}), &r);
    assert_eq!(report["joint"], "seat_bb");
    assert_eq!(report["status"], "lateral_contact", "{report}");
    let plane = &report["template_frame_plane"];
    let wrap = report["wrap_mm"].as_f64().unwrap();
    assert_eq!(plane["front_wrap_mm"].as_f64().unwrap(), 0.);
    assert!((plane["back_wrap_mm"].as_f64().unwrap() - wrap / 2.).abs() < 1e-9);
    assert_eq!(
        plane["asymmetric"], false,
        "a straight seat tube is symmetric"
    );
    // The sampled cope mirrors about the front generator.
    let samples = report["samples"].as_array().unwrap();
    let n = samples.len();
    let axial = |i: usize| samples[i]["outer"]["axial_mm"].as_f64().unwrap();
    assert!((axial(0) - axial(n / 2)).abs() < 1e-6);
    assert!((axial(n / 4) - axial(3 * n / 4)).abs() < 1e-6);
    let svg = report["template_svg"].as_str().unwrap();
    assert!(svg.contains(r#"data-frame-plane="front""#), "{svg}");
    assert!(svg.contains(r#"data-asymmetric="false""#), "{svg}");
    assert!(svg.contains("FRONT") && svg.contains("BACK"), "{svg}");
    let caption = "TOP = FRONT · BOTTOM = BACK · frame plane";
    assert!(svg.contains(caption), "{svg}");

    let pdf = miter(
        &doc,
        "seat_bb",
        json!({"template_format":"pdf","paper":"a4"}),
        &r,
    );
    let text = decoded(&pdf["template_export"]);
    assert!(text.contains("Project tube"));
    assert!(text.contains("Turn off Fit to page"));
    assert!(!text.contains("DECLARED"));
    assert!(
        text.contains(caption),
        "the PDF must identify the same frame plane"
    );
    assert!(text.contains("Print check: 100 mm"));
    let dxf = miter(&doc, "seat_bb", json!({"template_format":"dxf"}), &r);
    let dxf = decoded(&dxf["template_export"]);
    assert!(
        dxf.contains("FRAME") && dxf.contains("FRONT") && dxf.contains("BACK"),
        "{dxf}"
    );
}

/// #295: an offset (bent) seat tube is developed from the tangent at the BB,
/// not the BB-to-top chord, and FRONT marks its forward generator.
#[test]
fn an_offset_seat_tube_wrap_uses_its_end_tangent_and_marks_front() {
    let r = resources();
    let mut doc = road(&r);
    doc["geometry"]["seat_bend_offset"] = json!(35);
    let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
    let frame = crate::geometry::solve(&spec, &r).unwrap();
    let samples = frame["seat_curve"]["samples"].as_array().unwrap();
    let start = v(&samples[0]);
    let end = v(&samples[1]);
    let tangent = crate::geometry::unit(crate::geometry::sub(end, start)).unwrap();
    let report = miter(&doc, "seat_bb", json!({}), &r);
    let axis = v(&report["source"]["inward_axis"]);
    assert!(
        distance(axis, tangent) < 1e-9,
        "the lower tangent drives the cut"
    );
    let chord = crate::geometry::unit(crate::geometry::sub(v(&frame["points"]["seat_top"]), start))
        .unwrap();
    assert!(
        distance(axis, chord) > 0.01,
        "the chord and the end tangent differ"
    );
    // The lower straight still starts at the BB centre: the saddle mirrors
    // front to back, so it is not called asymmetric.
    assert_eq!(report["template_frame_plane"]["asymmetric"], false);
    // FRONT (wrap 0) is the generator that faces forward (+X).
    let seam = v(&report["source"]["seam_direction"]);
    assert!(seam[0] > 0.9 && seam[1].abs() < 1e-9, "{seam:?}");
    let svg = report["template_svg"].as_str().unwrap();
    assert!(svg.contains(r#"data-asymmetric="false""#), "{svg}");
    assert!(
        svg.contains("FRONT") && svg.contains(r#"data-frame-plane="front""#),
        "{svg}"
    );
}

/// #295: a custom curved seat tube is developed from its terminal tangent at
/// the BB; the curve itself does not reject the wrap.
#[test]
fn a_curved_seat_tube_wrap_follows_its_terminal_tangent() {
    let r = resources();
    let doc: Value = serde_json::from_str(include_str!(
        "../../../crates/bikecraft-host/tests/fixtures/cad/rect-bend.json"
    ))
    .unwrap();
    let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
    let frame = crate::geometry::solve(&spec, &r).unwrap();
    let segment = &frame["tubing"]["seat_tube"]["path"]["segments"][0];
    assert_eq!(segment["kind"], "line");
    let tangent = crate::geometry::unit(crate::geometry::sub(
        v(&segment["end_mm"]),
        v(&segment["start_mm"]),
    ))
    .unwrap();
    let report = miter(&doc, "seat_bb", json!({}), &r);
    assert_eq!(report["status"], "lateral_contact", "{report}");
    assert!(distance(v(&report["source"]["inward_axis"]), tangent) < 1e-9);
    // Asymmetric only when the tube does not start on the BB centre line.
    let off_centre = distance(v(&segment["start_mm"]), v(&frame["points"]["bb"])) > 1e-6;
    assert_eq!(report["template_frame_plane"]["asymmetric"], off_centre);
}

/// PDF output keeps the 100 mm print check and tiles the taller wrap; the
/// registration marks still repeat on every sheet.
#[test]
fn hole_templates_keep_the_pdf_calibration_and_tiling() {
    let r = resources();
    let doc = feature_frame();
    let plain_doc = {
        let mut d = doc.clone();
        d["accessories"] = json!([]);
        d["cables"] = json!({"guides":[],"routes":[]});
        d
    };
    let args = json!({"template_format":"pdf","paper":"a4"});
    let plain = miter(&plain_doc, "down_bb", args.clone(), &r)["template_export"].clone();
    let holes = miter(&doc, "down_bb", args, &r)["template_export"].clone();
    assert!(
        holes["tile_rows"].as_u64() > plain["tile_rows"].as_u64(),
        "{} {}",
        holes["tile_rows"],
        plain["tile_rows"]
    );
    assert_eq!(holes["overlap_mm"], 15.);
    let text = decoded(&holes);
    assert!(text.contains("Print check: 100 mm"));
    assert!(text.contains("bottle - Boss 1 D"), "caption");
    assert_eq!(
        text.matches("Print check: 100 mm").count() as u64,
        holes["pages"].as_u64().unwrap()
    );
}

#[test]
fn stay_and_extra_drill_wraps_follow_the_hole_table() {
    let r = resources();
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/rear_miters.json"
    ))
    .unwrap();
    let geometry = &mut doc["geometry"];
    geometry["topology"] = json!({"extra_tubes":[{"id":"brace",
        "start":{"tube":"seat_tube","fraction":0.55},"end":{"tube":"head_tube","fraction":0.45},
        "diameter_mm":18.0,"wall_mm":1.0}]});
    let boss = |id: &str, tube: &str, station: f64| {
        json!({"id":id,"tube":tube,"equipment":"bosses","thread":"M5","count":1,
        "placement":{"reference":"start","offset_mm":station,"around":"angle","angle_deg":65}})
    };
    let doc = assembly::set_accessories(
        &doc,
        &[
            boss("rack", "chain_drive", 80.),
            boss("near", "seat_left", 60.),
            boss("far", "seat_left", 360.),
        ],
        &r,
    )
    .unwrap();
    let port = json!({"id":"wire","kind":"port","tube":"extra_tube_brace","length_mm":6,"width_mm":4,
        "channels":1,"stand_off_mm":0,"placement":{"reference":"start","offset_mm":70,"around":"angle","angle_deg":100}});
    let doc = assembly::set_cables(&doc, &json!({"guides":[port],"routes":[]}), &r).unwrap();
    let table = workshop(&doc, &r);
    let rows = table["drilling"]["holes"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    let plan = crate::cad::plan(&doc, crate::cad::Space::Frame, &r).unwrap();
    assert_eq!(plan.study["features"]["markers"], json!([]));
    assert_eq!(plan.study["features"]["holes"].as_array().unwrap().len(), 4);
    assert!(plan.bodies.iter().any(|body| body.name == "extra_brace"
        && matches!(body.shape, crate::cad::Shape::Drilled { .. })));
    for (host, count) in [
        ("chain_drive", 1),
        ("seat_left", 2),
        ("extra_tube_brace", 1),
    ] {
        let study = miter(
            &doc,
            &format!("drill:{host}"),
            json!({"template_format":"pdf","include_template_geometry":true}),
            &r,
        );
        let svg = study["template_svg"].as_str().unwrap();
        assert!(svg.contains("TOP 0°") && svg.contains("scale-100mm"));
        let holes = study["holes"].as_array().unwrap();
        assert_eq!(holes.len(), count);
        if host == "chain_drive" {
            let label = &study["template_geometry"]["hole_labels"][0];
            // On a small stay too the words stay on the wrap.
            assert!(label["x"].as_f64().unwrap() < study["wrap_mm"].as_f64().unwrap());
        }
        let pdf = decoded(&study["template_export"]);
        for hole in holes {
            let row = rows
                .iter()
                .find(|r| r["host"] == host && r["id"] == hole["id"])
                .unwrap();
            assert_eq!(hole["angle_deg"], row["angle_deg"]);
            let angle = row["angle_deg"].as_f64().unwrap();
            let wrap = study["wrap_mm"].as_f64().unwrap();
            // The printed face is outside. The right edge of the page goes
            // towards TOP × inward, opposite the table's positive rotation.
            let expected = (-angle / 360.).rem_euclid(1.) * wrap;
            assert!((hole["wrap_mm"][0].as_f64().unwrap() - expected).abs() < 0.01);
            assert_eq!(hole["wrap_mm"][1], row["station_mm"]);
            assert!(pdf.contains(&format!("{}°", crate::no_negative_zero(format!("{angle:.1}")))));
            assert!(svg.contains(&format!("{angle:.1}°")));
        }
    }
    for (joint, id) in [
        ("chain_drive_bb", "rack_boss_1"),
        ("extra:brace:start", "wire"),
    ] {
        let report = miter(&doc, joint, json!({}), &r);
        assert_eq!(report["holes"][0]["id"], id, "{joint}");
        assert!(report["template_svg"].as_str().unwrap().contains(id));
    }
    assert!(miter(&doc, "seat_left_seat", json!({}), &r)["holes"].is_null());

    // A tool wider than the bore cannot stop between the two walls.
    let mut doc = doc;
    doc["frame"]["geometry"]["topology"]["extra_tubes"][0]["wall_mm"] = json!(2.);
    let wire = &mut doc["cables"]["guides"][0];
    wire["width_mm"] = json!(15.);
    wire["length_mm"] = json!(15.);
    let plan = crate::cad::plan(&doc, crate::cad::Space::Frame, &r).unwrap();
    assert_eq!(plan.study["features"]["holes"].as_array().unwrap().len(), 3);
    assert_eq!(
        plan.study["features"]["markers"],
        json!([{"id":"wire","host":"extra_tube_brace","reason":"section"}])
    );
}

#[test]
fn oval_stay_uses_its_true_perimeter_in_the_table_and_on_paper() {
    let r = resources();
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/rear_miters.json"
    ))
    .unwrap();
    for side in ["chain_left", "chain_drive"] {
        doc["geometry"]["rear_triangle"]["stays"][side]["section"] =
            json!({"stations":[{"from_tip_mm":0,"side_mm":22,"plan_mm":16}]});
    }
    let boss = json!({"id":"rack","tube":"chain_drive","equipment":"bosses","count":1,
        "placement":{"reference":"start","offset_mm":80,"angle_deg":90}});
    let doc = assembly::set_accessories(&doc, &[boss], &r).unwrap();
    let study = miter(&doc, "drill:chain_drive", json!({}), &r);
    let length = study["wrap_mm"].as_f64().unwrap();
    let table = workshop(&doc, &r);
    assert_eq!(
        table["drilling"]["holes"][0]["perimeter_length_mm"],
        study["wrap_mm"]
    );
    // Ramanujan's ellipse perimeter, independently of the placement solver.
    let expected =
        std::f64::consts::PI * (3. * (11. + 8.) - ((3_f64 * 11. + 8.) * (11. + 3. * 8.)).sqrt());
    assert!((length - expected).abs() < 0.01);
}

/// A drill-only wrap for a host without a miter template: the BB shell and
/// an oval down tube, whose centres are measured independently along the
/// section outline from the top (within 0.1 mm).
#[test]
fn drill_wraps_place_holes_on_round_and_oval_hosts() {
    let r = resources();
    let doc = feature_frame();
    let rows = workshop(&doc, &r)["drilling"]["holes"]
        .as_array()
        .unwrap()
        .clone();
    let shell = miter(&doc, "drill:bb_shell", json!({"template_format":"dxf"}), &r);
    assert_eq!(shell["status"], "drill_only");
    let ids: Vec<&str> = shell["holes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["guide-bolt_boss_1", "drain"]);
    for hole in shell["holes"].as_array().unwrap() {
        let row = rows.iter().find(|row| row["id"] == hole["id"]).unwrap();
        let wrap = shell["wrap_mm"].as_f64().unwrap();
        let x = (-row["perimeter_mm"].as_f64().unwrap()).rem_euclid(wrap);
        assert!((hole["wrap_mm"][0].as_f64().unwrap() - x).abs() < 1e-6);
    }
    assert!(decoded(&shell["template_export"]).contains("8\nHOLES\n"));
    let error = crate::execute(
        &json!({"contract_version":1,"operation":"frame.miter","payload":{"document":doc,"joint":"drill:seat_tube"}}),
        &r,
    );
    assert_eq!(error["ok"], false);

    // An oval 40 × 28 down tube: no holes on its round miter study, all on
    // the drill wrap, x the outline length from the top.
    let mut oval = doc.clone();
    let station =
        json!({"kind":"oval","width_mm":40,"height_mm":28,"wall_mm":1.2,"corner_radius_mm":0});
    let (mut first, mut last) = (station.clone(), station);
    first["s_mm"] = json!(0);
    last["s_mm"] = json!(1000);
    oval["frame"]["geometry"]["tube_overrides"] = json!({"down_tube":{"stock_length_mm":1000,
        "source":"Oval test stock","stations":[first,last]}});
    let geometry = &assembly::solve(&oval, &r).unwrap()["geometry"];
    let tube = &geometry["tubes"]["down_tube"];
    let (start, end) = (v(&tube["start"]), v(&tube["end"]));
    let t = crate::interfaces::unit(sub(end, start)).unwrap();
    let up = crate::placement::top(t).unwrap();
    let side = crate::interfaces::cross(t, up);
    let wrap = miter(&oval, "drill:down_tube", json!({}), &r);
    let rows = workshop(&oval, &r)["drilling"]["holes"]
        .as_array()
        .unwrap()
        .clone();
    let length = wrap["wrap_mm"].as_f64().unwrap();
    let ellipse = |phi: f64| {
        // Arc length from the top (0, 14) toward +side, by Simpson's rule.
        let n = 2000;
        let h = phi / f64::from(n);
        let f = |a: f64| (20. * a.cos()).hypot(14. * a.sin());
        (0..=n)
            .map(|i| {
                let w = if i == 0 || i == n {
                    1.
                } else if i % 2 == 1 {
                    4.
                } else {
                    2.
                };
                w * f(h * f64::from(i))
            })
            .sum::<f64>()
            * h
            / 3.
    };
    assert!(
        (ellipse(std::f64::consts::TAU) - length).abs() < 0.1,
        "{length}"
    );
    let holes = wrap["holes"].as_array().unwrap();
    assert_eq!(holes.len(), 3);
    for hole in holes {
        let row = rows.iter().find(|row| row["id"] == hole["id"]).unwrap();
        let d = sub(v(&row["surface_mm"]), start);
        let phi = (dot(d, side) / 20.)
            .atan2(dot(d, up) / 14.)
            .rem_euclid(std::f64::consts::TAU);
        let x = length - ellipse(phi);
        let [hx, hy] = [0, 1].map(|i| hole["wrap_mm"][i].as_f64().unwrap());
        let dx = (hx - x + length / 2.).rem_euclid(length) - length / 2.;
        assert!(dx.abs() < 0.1, "{}: {hx} vs {x}", hole["id"]);
        assert!((hy - dot(d, t)).abs() < 0.1, "{}", hole["id"]);
    }
    for joint in ["down_head", "down_bb"] {
        assert!(
            miter(&oval, joint, json!({}), &r)["holes"].is_null(),
            "{joint}"
        );
    }
}

// ----- seat slot, relief hole and clamp (#243) ------------------------------------------

fn frame_solve(doc: &Value, r: &Resources) -> Value {
    let response = crate::execute(
        &json!({"contract_version":1,"operation":"frame.solve","payload":{"document":doc}}),
        r,
    );
    assert_eq!(response["ok"], true, "{}", response["errors"]);
    response["result"].clone()
}

fn slotted(doc: &Value, slot: Value, r: &Resources) -> Value {
    geometry_edit(doc, json!({ "seat_slot": slot }), r).unwrap()
}

/// The slot and relief hole are drilling rows on the seat tube, placed on
/// its drill wrap from the open top end (x at the rear generator, half the
/// wrap; y the slot's centre and the relief's), and a slot that reaches
/// the top tube's joint warns.
#[test]
fn seat_slot_is_drilled_from_the_top_end_and_warns_at_the_joint() {
    let r = resources();
    let doc = slotted(
        &road(&r),
        json!({"length_mm":30,"width_mm":2,"relief_diameter_mm":5,"clamp":"binder_bosses"}),
        &r,
    );
    let solved = json!({ "geometry": frame_solve(&doc, &r) });
    let slot = &solved["geometry"]["seat_slot"];
    let ids: Vec<&str> = slot["primitives"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["seat_binder_1", "seat_binder_2"]);
    let rows = workshop(&doc, &r)["drilling"]["holes"]
        .as_array()
        .unwrap()
        .clone();
    let kinds: Vec<(&str, &str)> = rows
        .iter()
        .map(|h| (h["id"].as_str().unwrap(), h["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [("seat_slot_relief", "relief"), ("seat_slot", "slot")]
    );
    let wrap = miter(
        &doc,
        "drill:seat_tube",
        json!({"template_format":"dxf"}),
        &r,
    );
    assert_eq!(wrap["source"]["datum"], "end");
    let length = wrap["wrap_mm"].as_f64().unwrap();
    for (hole, y) in wrap["holes"].as_array().unwrap().iter().zip([30., 15.]) {
        let [hx, hy] = [0, 1].map(|i| hole["wrap_mm"][i].as_f64().unwrap());
        assert!(
            (hx - length / 2.).abs() < 0.1 && (hy - y).abs() < 0.1,
            "{hole}"
        );
    }
    // Its words may take two lines.
    let written = decoded(&wrap["template_export"]);
    let words: Vec<&str> = written.split("\nAcDbEntity\n").filter(|e| e.starts_with("8\nHOLES\n") && e.contains("AcDbText"))
        .filter_map(|e| e.lines().skip_while(|l| *l != "1").nth(1)).collect();
    assert!(words.join(" ").contains("Seat slot 30x2"), "{words:?}");
    let clearance = solved["geometry"]["seat_clamp"]["clearance_mm"]
        .as_f64()
        .unwrap();
    let deep = slotted(
        &road(&r),
        json!({"length_mm":clearance + 5.,"width_mm":2}),
        &r,
    );
    let warnings = &frame_solve(&deep, &r)["seat_slot"]["warnings"];
    assert!(
        warnings
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "slot_reaches_joint"),
        "{warnings}"
    );
    assert!(geometry_edit(
        &road(&r),
        json!({"seat_slot":{"length_mm":40,"width_mm":2,"relief_diameter_mm":1}}),
        &r
    )
    .is_err());
}

/// The distance from `p` to the line through `a` and `b`.
fn from_axis(p: Vector, a: Vector, b: Vector) -> f64 {
    let u = crate::geometry::unit(crate::geometry::sub(b, a)).unwrap();
    crate::geometry::norm(crate::interfaces::cross(crate::geometry::sub(p, a), u))
}

/// A plate gusset starts where the member's and host's outer surfaces meet
/// (its corner is one radius off each axis, measured here from the solved
/// tubes); its flat pattern is the outline at 1:1 with the length and
/// height edges from the corner, and a wrap's is its developed rectangle.
#[test]
fn gussets_sit_in_the_joint_corner_and_export_flat_at_full_size() {
    let r = resources();
    let doc = geometry_edit(
        &road(&r),
        json!({"gussets":[
            {"id":"head","joint":"top_head","length_mm":60,"height_mm":40,"thickness_mm":1.5},
            {"id":"lower","joint":"down_head","length_mm":70,"height_mm":45,"thickness_mm":1.5,"outline":"concave"},
            {"id":"bb","joint":"down_bb","form":"wrap","length_mm":50,"height_mm":30,"thickness_mm":1}]}),
        &r,
    )
    .unwrap();
    let g = frame_solve(&doc, &r);
    let items = g["gussets"]["items"].as_array().unwrap();
    let ids: Vec<&str> = g["gussets"]["primitives"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["gusset_head", "gusset_lower", "gusset_bb"]);
    let point = |key: &str| vector(&g["points"][key]).unwrap();
    let top = &g["tubes"]["top_tube"];
    let corner = vector(&items[0]["corner_mm"]).unwrap();
    let rm = top["stock"]["od"].as_f64().unwrap() / 2.;
    let rh = doc["geometry"]["head_od"].as_f64().unwrap() / 2.;
    let head = from_axis(corner, point("head_bottom"), point("head_top"));
    let member = from_axis(
        corner,
        vector(&top["start"]).unwrap(),
        vector(&top["end"]).unwrap(),
    );
    assert!((member - rm).abs() < 1e-6, "{member} {rm}");
    assert!((head - rh).abs() < 1e-6, "{head} {rh}");
    // The plate's triangle: 1/2 L H sin(angle between the tubes).
    let flat = |i: usize| -> Vec<[f64; 2]> {
        serde_json::from_value(items[i]["flat_mm"].clone()).unwrap()
    };
    let tri = flat(0);
    let sine = tri[2][1] / 40.;
    let area = items[0]["flat_area_mm2"].as_f64().unwrap();
    assert!((area - 0.5 * 60. * 40. * sine).abs() < 1e-6);
    assert!(items[1]["flat_area_mm2"].as_f64() < Some(0.5 * 70. * 45.));
    assert_eq!(items[2]["flat_area_mm2"], 1500.);
    // The DXF outline at 1:1, closed, with no clock lines.
    let export = miter(&doc, "gusset:head", json!({"template_format":"dxf"}), &r);
    assert_eq!(export["status"], "flat_pattern");
    let dxf = decoded(&export["template_export"]);
    assert!(dxf_layer(&dxf, "CLOCK").is_empty());
    let outer = &dxf_layer(&dxf, "OUTER")[0];
    assert_eq!(outer.len(), 4);
    assert_eq!(outer[0], outer[3]);
    let side = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut sides: Vec<f64> = (0..3).map(|i| side(outer[i], outer[i + 1])).collect();
    sides.sort_by(f64::total_cmp);
    assert!(sides.iter().any(|s| (s - 60.).abs() < 1e-3), "{sides:?}");
    assert!(sides.iter().any(|s| (s - 40.).abs() < 1e-3), "{sides:?}");
    let pdf = miter(
        &doc,
        "gusset:head",
        json!({"template_format":"pdf","paper":"a4"}),
        &r,
    );
    let text = decoded(&pdf["template_export"]);
    assert!(
        text.contains("Print check: 100 mm") && text.contains("Extent"),
        "pdf"
    );
    let wrap = miter(&doc, "gusset:bb", json!({}), &r);
    assert!(wrap["template_svg"]
        .as_str()
        .unwrap()
        .contains("Gusset · Down tube–Seat tube · bb"));
    for bad in [
        json!([{"id":"a","joint":"seat_stay","length_mm":60,"height_mm":40,"thickness_mm":1}]),
        json!([{"id":"a","joint":"top_head","length_mm":60,"height_mm":40,"thickness_mm":1},
               {"id":"a","joint":"down_bb","length_mm":60,"height_mm":40,"thickness_mm":1}]),
        json!([{"id":"a","joint":"top_head","length_mm":60,"height_mm":40,"thickness_mm":9}]),
    ] {
        assert!(geometry_edit(&road(&r), json!({ "gussets": bad }), &r).is_err());
    }
}

/// A cable-guide bolt under the shell takes the low point: the shell drain
/// moves along the shell axis clear of it (3 mm of wall between the holes).
#[test]
fn the_shell_drain_steers_clear_of_a_boss_under_the_bb() {
    let r = resources();
    let guide_bolt = presets("feature_boss")
        .into_iter()
        .find(|p| p["id"] == "bb-cable-guide-m5")
        .unwrap();
    let doc = assembly::set_accessories(&road(&r), &[feature(&guide_bolt, "bolt")], &r).unwrap();
    let report = venting(&doc, &r);
    let shell = &report["low_points"][0];
    assert_eq!(shell["tube"], "bb_shell");
    let bolt = workshop(&doc, &r)["drilling"]["holes"][0].clone();
    let gap = distance(v(&shell["surface_mm"]), v(&bolt["surface_mm"]));
    assert!(gap >= 5. / 2. + 2. + 3. - 1e-9, "{gap}");
    assert!(shell["proposal"].is_object() && shell["blocked_by_hole"].is_null());
    assert_ne!(shell["proposal"]["placement"]["offset_mm"], 0.);
}

fn shifters() -> Value {
    json!({"id":"pair","equipment":"bosses","thread":"M5",
      "placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-120,"angle_deg":90},
      "trunnions":{}})
}

/// A drill wrap says which way it reads with the words of its language, never
/// the English codes.
#[test]
fn a_drill_wrap_says_which_way_it_reads_in_its_language() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    for (language, way) in [
        ("it", "Sterzo > MC"),
        ("en", "HT > BB"),
        ("de", "Steuerrohr > TL"),
        ("es", "Dirección > Ped."),
        ("fr", "Douille > Péd."),
        ("pt", "Direção > MC"),
    ] {
        let extra = json!({"template_language":language,"template_revision":"decaf12345","template_format":"dxf"});
        let wrap = miter(&doc, "drill:down_tube", extra, &r);
        let text = decoded(&wrap["template_export"]);
        let reversed: Vec<&str> = way.split(" > ").collect();
        let reversed = format!("{} > {}", reversed[1], reversed[0]);
        // DXF text is in plain letters.
        let (way, reversed) = (crate::hole_wrap::plain(way), crate::hole_wrap::plain(&reversed));
        let header = braze_header(&text);
        assert!(header.contains(&way) || header.contains(&reversed), "{language}: {header}");
        assert_eq!(header.contains("HT > BB") || header.contains("BB > HT"), language == "en", "{language}");
        if language == "de" {
            assert!(header.contains("OBEN / ") && !text.contains("DRIVE") && !text.contains("LEFT"), "{text}");
        }
    }
}

#[test]
fn trunnions_are_one_mirrored_pair_without_any_tube_hole() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    let solved = assembly::solve(&doc, &r).unwrap();
    let m = &solved["accessories"]["mounts"][0];
    assert!(m["tube_hole_mm"].is_null());
    assert!(crate::drill_rows(&solved).is_empty());
    assert_eq!(m["coaxial"], true);
    assert_eq!(m["clearance"]["status"], "missing_lever");
    for (i, sign) in [(0, 1.), (1, -1.)] {
        let b = &m["bosses"][i];
        assert!(
            (m["tube_length_mm"].as_f64().unwrap() - 120. - b["station_mm"].as_f64().unwrap())
                .abs()
                < 1e-6
        );
        assert!(v(&b["base_mm"])[1] * sign < 0.);
        assert_eq!(b["placement"]["angle_deg"], 90. * sign);
        assert!(b["edge_mm"].as_f64().unwrap() < 120.);
    }
}

#[test]
fn trunnion_routing_and_sweep_follow_the_pair() {
    let r = resources();
    let mut m = feature(&presets("feature_trunnion")[0], "shift");
    component_library::validate(&presets("feature_trunnion")[0], false).unwrap();
    let doc = assembly::add_front_end(&road(&r), &json!({}), &r).unwrap();
    let solve = |m: &Value, bottle: bool| {
        let mut mounts = vec![m.clone()];
        if bottle {
            mounts.push(
                json!({"id":"water","placement":{"reference":"end","offset_mm":80,"angle_deg":0}}),
            );
        }
        let doc = assembly::set_accessories(&doc, &mounts, &r).unwrap();
        assembly::solve(&doc, &r).unwrap()["accessories"]["mounts"][0].clone()
    };
    let before = solve(&m, false);
    assert_eq!(before["supported"], true);
    assert_eq!(before["routes"].as_array().unwrap().len(), 2);
    m["trunnions"]["flat_deg"] = json!(30);
    m["trunnions"]["routing"] = json!("stops");
    let after = solve(&m, false);
    assert_eq!(
        after["bosses"][0]["base_mm"],
        before["bosses"][0]["base_mm"]
    );
    assert_ne!(
        after["bosses"][0]["flat_axis"],
        before["bosses"][0]["flat_axis"]
    );
    assert_eq!(after["routes"].as_array().unwrap().len(), 4);
    m["trunnions"] = json!({"lever_length_mm":85,"lever_width_mm":12,"start_deg":0,"end_deg":160});
    assert_eq!(solve(&m, false)["clearance"]["status"], "missing_lock");
    m["trunnions"]["lock_deg"] = json!(50);
    let check = &solve(&m, true)["clearance"];
    assert_eq!(check["contact"], true, "{check}");
    assert!(
        check["obstacle"].as_str().unwrap().starts_with("water"),
        "{check}"
    );
    m["placement"]["offset_mm"] = json!(-50);
    m["trunnions"]["start_deg"] = json!(-130);
    m["trunnions"]["end_deg"] = json!(10);
    let fork = &solve(&m, false)["clearance"];
    assert_eq!(fork["contact"], true, "{fork}");
    assert!(matches!(
        fork["obstacle"].as_str(),
        Some("fork_crown" | "front_tyre")
    ));
    m["placement"]["angle_deg"] = json!(80);
    m["trunnions"]["routing"] = json!("adapters");
    let adapters = solve(&m, false);
    assert_eq!(adapters["coaxial"], false);
    assert_eq!(adapters["clearance"]["status"], "adapters");
}

#[test]
fn trunnion_saddles_follow_both_tube_faces_and_leave_separate_ports_alone() {
    let r = resources();
    for (kind, width) in [("round", 32.), ("oval", 40.), ("rectangular", 30.)] {
        let mut doc = road(&r);
        let station = |s| json!({"kind":kind,"width_mm":width,"height_mm":if kind=="round"{width}else{28.},"wall_mm":1.2,"corner_radius_mm":if kind=="rectangular"{3.}else{0.},"s_mm":s});
        doc["geometry"]["tube_overrides"] = json!({"down_tube":{"stock_length_mm":1000,"source":"Test section","stations":[station(0),station(1000)]}});
        let doc = assembly::set_accessories(&doc, &[shifters()], &r).unwrap();
        let solved = assembly::solve(&doc, &r).unwrap();
        let m = &solved["accessories"]["mounts"][0];
        for i in 0..2 {
            let b = &m["bosses"][i];
            assert!((v(&b["base_mm"])[1].abs() - width / 2.).abs() < 1e-6);
            let wall = &m["primitives"][i]["saddle_sections"][12][0];
            assert_eq!(b["developed_mm"].as_array().unwrap().len(), 48);
            assert_eq!(v(wall)[1].abs() < width / 2. - 0.01, kind != "rectangular");
        }
    }
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    let solved = solve_ports(
        &doc,
        json!([port("port", json!({}), (6., 6.))]),
        json!([]),
        &r,
    );
    let rows = crate::drill_rows(&solved);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], "port");
}

fn braze_dxf(doc: &Value, language: &str, r: &Resources) -> String {
    let extra = json!({"template_language":language,"template_revision":"decaf12345","template_format":"dxf"});
    decoded(&miter(doc, "down_head", extra, r)["template_export"])
}

/// The lines above the wrap read from the top, as one text: a narrow wrap
/// breaks them.
fn braze_header(dxf: &str) -> String {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut texts: Vec<(f64, &str)> = lines
        .split(|line| *line == "AcDbEntity")
        .filter(|e| e.get(1) == Some(&"BRAZE") && e.contains(&"AcDbText"))
        .filter_map(|e| {
            let value = |code: &str| e.chunks_exact(2).find(|p| p[0] == code).map(|p| p[1]);
            (value("10") == Some("0")).then(|| (value("20").unwrap().parse().unwrap(), value("1").unwrap()))
        })
        .collect();
    texts.sort_by(|a, b| b.0.total_cmp(&a.0));
    texts.into_iter().map(|t| t.1).collect::<Vec<_>>().join(" ")
}

/// The sheet carries both sides, so its header names the mount and no side.
#[test]
fn a_braze_sheet_header_names_the_mount() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    for language in ["it", "de", "es", "fr", "pt"] {
        let dxf = braze_dxf(&doc, language, &r);
        let header = braze_header(&dxf);
        assert!(header.contains("decaf12345 / pair / "), "{language}: {header}");
    }
}

/// DXF text is in plain letters, side and direction words like the names.
#[test]
fn braze_dxf_text_has_no_accents() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    for language in ["it", "de", "es", "fr", "pt"] {
        let dxf = braze_dxf(&doc, language, &r);
        let accented: Vec<&str> = dxf.lines().filter(|line| !line.is_ascii()).collect();
        assert!(accented.is_empty(), "{language}: {accented:?}");
    }
}

/// R13-04: a project name keeps every letter, without its accent.
#[test]
fn braze_dxf_keeps_the_letters_of_the_project_name() {
    let r = resources();
    let mut doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    doc["frame"]["geometry"]["name"] = json!("Contrôle Łódź Ærø");
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let dxf = braze_dxf(&doc, language, &r);
        assert!(braze_header(&dxf).contains("Controle Lodz AEro / Rev"), "{language}");
    }
}

/// F-R16-02: the lines above a braze wrap stay within its width, whatever the
/// project's name, and keep every letter of it.
#[test]
fn a_braze_dxf_s_lines_stay_within_the_wrap() {
    let r = resources();
    let mut doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    let long = "Long distance road frame for Anna ".repeat(4);
    for name in ["Albarda", "Łódź ½ ß Æ ø Š 中", &long[..60], long[..120].trim_end()] {
        doc["frame"]["geometry"]["name"] = json!(name);
        for language in ["it", "en", "de", "es", "fr", "pt"] {
            let dxf = braze_dxf(&doc, language, &r);
            let lines: Vec<&str> = dxf.lines().collect();
            let mut texts = Vec::new();
            let (mut width, mut top) = (0f64, f64::MIN);
            for entity in lines.split(|line| *line == "AcDbEntity") {
                // Group code and value pairs; the layer's code stands first.
                let layer = entity.get(1).copied().unwrap_or_default();
                let pairs: Vec<_> = entity.chunks_exact(2).map(|p| (p[0], p[1])).collect();
                let numbers = |code: &str| pairs.iter().filter(|p| p.0 == code).filter_map(|p| p.1.parse::<f64>().ok()).collect::<Vec<_>>();
                if layer == "OUTER" {
                    width = numbers("10").into_iter().fold(width, f64::max);
                    top = numbers("20").into_iter().fold(top, f64::max);
                } else if entity.contains(&"AcDbText") && layer == "BRAZE" {
                    let text = entity[entity.iter().position(|l| *l == "1").unwrap() + 1];
                    // The lines of the header start at the left edge.
                    if numbers("10").first() == Some(&0.) {
                        texts.push((numbers("20")[0], numbers("40")[0], text));
                    }
                }
            }
            assert!(width > 0. && texts.len() >= 4, "{language}: {width} {texts:?}");
            for (y, size, text) in &texts {
                // A CAD font's letter is about 0.62 of its height wide.
                let room = text.chars().count() as f64 * size * 0.65;
                assert!(room <= width, "{language} {name}: {text:?} needs {room:.0} of {width:.0} mm");
                assert!(*y > top, "{language}: {text:?} at {y} is over the wrap, up to {top}");
            }
            texts.sort_by(|a, b| b.0.total_cmp(&a.0));
            assert!(texts.windows(2).all(|p| p[0].0 - p[1].0 >= p[0].1 * 1.2), "{language}: {texts:?}");
            // Read from the top, the pieces say what the one line said.
            let said = texts.iter().map(|t| t.2).collect::<Vec<_>>().join(" ");
            let flat = |text: &str| text.split_whitespace().collect::<String>();
            let kept = crate::hole_wrap::plain(name);
            assert!(flat(&said).contains(&flat(&kept)), "{language}: {kept:?} in {said:?}");
        }
    }
}

/// R14-05: the whole project name stays on a braze sheet.
#[test]
fn a_braze_sheet_keeps_the_whole_project_name() {
    let r = resources();
    let mut doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    doc["frame"]["geometry"]["name"] = json!("Łódź Ångström Ærø - ČŽŠ long distance road frame");
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let dxf = braze_dxf(&doc, language, &r);
        let header = braze_header(&dxf);
        assert!(header.contains("Lodz Angstrom AEro - CZS long distance road frame / Rev"), "{language}: {header}");
    }
}

/// R13-05: the numbers printed on a braze sheet take the language's mark.
#[test]
fn braze_sheet_numbers_take_the_languages_decimal_mark() {
    let r = resources();
    let doc = assembly::set_accessories(&road(&r), &[shifters()], &r).unwrap();
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        let dxf = braze_dxf(&doc, language, &r);
        let header = braze_header(&dxf);
        let mark = if language == "en" { '.' } else { ',' };
        assert!(header.contains(&format!("+0{mark}00 mm")), "{language}: {header}");
        let width = header.split(" mm / ").next().unwrap().rsplit(' ').next().unwrap();
        assert!(width.contains(mark), "{language}: {header}");
    }
}

#[test]
fn trunnion_templates_are_registered_placements_not_drill_operations() {
    let r = resources();
    let mut m = shifters();
    m["trunnions"] = json!({"routing":"stops","flat_deg":15});
    let doc = assembly::set_accessories(&road(&r), &[m], &r).unwrap();
    let report = workshop(&doc, &r);
    let warning = "Brazing position only. Do not drill the tube.";
    assert_eq!(report["trunnions"][0]["instruction"], warning);
    assert_eq!(report["drilling"]["holes"], json!([]));
    assert!(!report["drilling_csv"].as_str().unwrap().contains("pair"));
    let spec = crate::models::frame_spec(&doc["frame"]["geometry"]).unwrap();
    let frame = crate::geometry::solve(&spec, &r).unwrap();
    assert!(assembly::cnc_mounts(&doc, &frame, &spec, "down_tube")
        .unwrap()
        .is_empty());
    let report = miter(
        &doc,
        "down_head",
        json!({"template_revision":"decaf12345","template_format":"dxf"}),
        &r,
    );
    let svg = report["template_svg"].as_str().unwrap();
    assert!(svg.contains(warning) && svg.contains("decaf12345") && svg.contains("vertical-100mm"));
    let dxf = decoded(&report["template_export"]);
    assert!(dxf.contains("BRAZE") && !dxf.contains("HOLES"));
    assert_eq!(report["holes"], json!([]));
    let marks = report["placements"].as_array().unwrap();
    assert_eq!(marks.len(), 2);
    for mark in marks {
        assert!((mark["wrap_mm"][1].as_f64().unwrap() - 120.).abs() < 1e-6);
        assert!(mark["caption"].as_str().unwrap().contains("+15.0"));
    }
    for paper in ["a4", "a3", "letter"] {
        let pdf = miter(
            &doc,
            "down_head",
            json!({"template_format":"pdf","paper":paper}),
            &r,
        );
        let text = decoded(&pdf["template_export"]);
        assert!(
            text.contains(warning) && text.contains("100 x 100 mm"),
            "{paper}"
        );
        assert!(
            text.contains("RIGHT +15.0°") && text.contains("LEFT +15.0°"),
            "{paper}"
        );
    }
    for (language, sides) in [
        ("de", ["RECHTS", "LINKS"]),
        ("es", ["DER", "IZQ"]),
        ("fr", ["DROITE", "GAUCHE"]),
        ("pt", ["DIR", "ESQ"]),
    ] {
        let dxf = braze_dxf(&doc, language, &r);
        for side in sides {
            assert!(dxf.contains(&format!("{side} +15,0 deg")), "{language} {side}");
        }
    }
    let it = miter(
        &doc,
        "down_head",
        json!({"template_language":"it","include_template_geometry":true,"template_format":"pdf"}),
        &r,
    );
    let text = decoded(&it["template_export"]);
    let geometry = &it["template_geometry"];
    for side in ["DX", "SX"] {
        let caption = format!("{side} +15,0°");
        assert!(text.contains(&caption));
        let label = geometry["hole_labels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["text"] == caption)
            .unwrap();
        let x = label["x"].as_f64().unwrap();
        assert!(x > 12. && x < geometry["width"].as_f64().unwrap() - 12.);
        // Over or under its own mark, not towards the other one.
        let mark = if label["x"].as_f64().unwrap() < geometry["width"].as_f64().unwrap() / 2. { 30. } else { 90. };
        assert!((label["x"].as_f64().unwrap() - mark).abs() < 6. && (label["y"].as_f64().unwrap() - 120.).abs() < 16., "{label}");
        assert_eq!(label["centered"], true);
        assert!(label.get("center").is_none());
    }
    assert!(it["template_svg"]
        .as_str()
        .unwrap()
        .contains("Solo posizione di brasatura. Non forare il tubo."));
}

#[test]
fn shifter_routes_reuse_stops_and_point_towards_the_installed_shell_guide() {
    let r = resources();
    let mut m = shifters();
    m["trunnions"]["routing"] = json!("stops");
    let wired = assembly::set_cables(
        &road(&r),
        &json!({"guides":[
            {"id":"existing","kind":"stop","tube":"down_tube","placement":{
                "reference":"joint","joint":"down_head_joint","offset_mm":-165,"angle_deg":90}},
            {"id":"shell","kind":"guide","tube":"bb_shell","placement":{
                "reference":"joint","joint":"bb","offset_mm":-10,"angle_deg":180}}
        ]}),
        &r,
    )
    .unwrap();
    let solve = |m: &Value| {
        let doc = assembly::set_accessories(&wired, std::slice::from_ref(m), &r).unwrap();
        assembly::solve(&doc, &r).unwrap()
    };
    let auto = solve(&m);
    let pair = &auto["accessories"]["mounts"][0];
    assert_eq!(pair["routes"][0]["fittings"], json!(["existing"]));
    assert_eq!(pair["routes"][1]["bb_guide"], "shell");
    assert_eq!(
        pair["routes"][1]["points_mm"][1],
        auto["cables"]["guides"][1]["channels"][0]["center_mm"]
    );
    assert_eq!(pair["primitives"].as_array().unwrap().len(), 5);
    assert!((pair["spacing_mm"].as_f64().unwrap() - 34.).abs() < 1e-6);
    let shoulder = &pair["primitives"][3];
    let sleeve = &pair["primitives"][2];
    let direction = crate::geometry::sub(v(&shoulder["center_mm"]), v(&sleeve["center_mm"]));
    assert!(crate::geometry::dot(direction, v(&sleeve["axis"])) < 0.);
    m["trunnions"]["right_stop"] = json!("existing");
    assert_eq!(
        solve(&m)["accessories"]["mounts"][0]["routes"],
        pair["routes"]
    );
    m["trunnions"]["routing"] = json!("continuous");
    let continuous = solve(&m);
    let pair = &continuous["accessories"]["mounts"][0];
    assert_eq!(pair["primitives"].as_array().unwrap().len(), 2);
    assert_eq!(pair["routes"].as_array().unwrap().len(), 2);
    assert_eq!(pair["routes"][0]["diameter_mm"], 4.);
}

#[test]
fn curved_and_lofted_stays_are_drilled_at_the_wrap_coordinates() {
    use crate::cad::{plan, Shape, Space};
    let r = resources();
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/rear_miters.json"
    ))
    .unwrap();
    let stays = &mut doc["geometry"]["rear_triangle"]["stays"];
    stays["chain_left"]["bends"] = json!([{"fraction":0.5,"offset_y_mm":15,"radius_mm":150}]);
    stays["chain_drive"]["section"] = json!({"stations":[
        {"from_tip_mm":0,"side_mm":18,"plan_mm":14},
        {"from_tip_mm":450,"side_mm":24,"plan_mm":18}]});
    let port = |host: &str, length| {
        json!({"id":host.replace("_","-"),"kind":"port","tube":host,
        "length_mm":length,"width_mm":4,"channels":1,"stand_off_mm":0,
        "placement":{"reference":"start","offset_mm":197,"around":"angle","angle_deg":65},
        "tool":{"tilt_along_deg":15,"slot_angle_deg":20}})
    };
    let doc = assembly::set_cables(
        &doc,
        &json!({"guides":[port("chain_left",4),port("chain_drive",9)],"routes":[]}),
        &r,
    )
    .unwrap();
    let pose =
        crate::ground::GroundPose::for_geometry(&assembly::solve(&doc, &r).unwrap()["geometry"]);
    let table = workshop(&doc, &r);
    assert_eq!(table["drilling"]["holes"].as_array().unwrap().len(), 2);
    let plan = plan(&doc, Space::Ground, &r).unwrap();
    assert_eq!(plan.study["features"]["markers"], json!([]));
    let mesh = crate::cad::preview_mesh(&doc, Space::Ground, &r).unwrap();
    assert!(mesh.markers.is_empty());
    for row in table["drilling"]["holes"].as_array().unwrap() {
        let host = row["host"].as_str().unwrap();
        let name = format!("rear_{host}");
        let wrap = miter(&doc, &format!("drill:{host}"), json!({}), &r);
        let print = &wrap["holes"][0];
        if host == "chain_drive" {
            assert!(print["caption"].as_str().unwrap().contains("slot 20.0°"));
        }
        assert_eq!(row["port_status"], "cad_cut");
        assert_eq!(print["angle_deg"], row["angle_deg"]);
        assert_eq!(print["wrap_mm"][1], row["station_mm"]);
        assert!(
            (print["wrap_mm"][0].as_f64().unwrap() + row["perimeter_mm"].as_f64().unwrap()
                - wrap["wrap_mm"].as_f64().unwrap())
            .abs()
                < 1e-6
        );
        let body = plan.bodies.iter().find(|b| b.name == name).unwrap();
        let Shape::Drilled { base, holes } = &body.shape else {
            panic!("{name}")
        };
        assert!(matches!(
            (&**base, host),
            (Shape::CustomFillet { .. }, "chain_left") | (Shape::SectionLoft { .. }, "chain_drive")
        ));
        let h = &holes[0];
        assert!(distance(h.center_mm, pose.place(v(&row["surface_mm"]))) < 1e-6);
        assert!(distance(h.axis, pose.place(v(&row["axis"]))) < 1e-6);
        assert!(h.depth_mm > 1. && h.depth_mm < 14.);
        let cut = mesh.bodies.iter().find(|b| b.id == name).unwrap();
        let stock =
            bikecraft_cad::mesh::tessellate_body(&crate::cad::Body::new(&name, (**base).clone()))
                .unwrap();
        let volume = |mesh: &crate::cad::BodyMesh| {
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|tri| {
                    let [a, b, c] = tri
                        .map(|i| std::array::from_fn(|j| f64::from(mesh.vertices[i as usize][j])));
                    dot(a, crate::interfaces::cross(b, c)) / 6.
                })
                .sum::<f64>()
        };
        let removed = volume(&stock) - volume(cut);
        assert!(
            (0.7..1.2).contains(&(removed / h.area())),
            "{name}: {removed}"
        );
        #[cfg(all(feature = "step", not(target_family = "wasm")))]
        {
            let export = bikecraft_cad::step::export(&plan, Some(&name)).unwrap();
            let reopened = export.report.bodies[0].reopened_volume_mm3;
            let original = bikecraft_cad::step::export(
                &crate::cad::Plan {
                    bodies: vec![crate::cad::Body::new(&name, (**base).clone())],
                    ..plan.clone()
                },
                None,
            )
            .unwrap();
            let loss = original.report.bodies[0].reopened_volume_mm3 - reopened;
            assert!(
                (loss / removed - 1.).abs() < 0.1,
                "{name}: {removed} vs {loss}"
            );
        }
    }
}

#[test]
fn loose_extra_wraps_name_both_hosts() {
    let r = resources();
    let mut doc = road(&r);
    doc["geometry"]["topology"] = json!({"extra_tubes":[{"id":"brace",
        "start":{"tube":"seat_tube","fraction":0.55},"end":{"tube":"head_tube","fraction":0.45},
        "diameter_mm":18.0,"wall_mm":1.0}]});
    for (end, label) in [("start", "End 1 · Seat tube"), ("end", "End 2 · Head tube")] {
        let study = miter(&doc, &format!("extra:brace:{end}"), json!({}), &r);
        let svg = study["template_svg"].as_str().unwrap();
        // "brace" is the person's own id: the general title, the id beside it.
        assert!(svg.contains("EXTRA TUBE") && svg.contains(">brace<") && svg.contains(label), "{label}");
    }
}

/// Wraps that carry holes: the braze-only one, and drilled and coped tubes of a
/// frame with many mounts and ports, some side by side and some at the cut.
fn holed_wraps(r: &Resources, language: &str, format: &str) -> Vec<(String, Value)> {
    let extra = || json!({"template_language":language,"template_revision":"decaf12345",
        "template_format":format,"include_template_geometry":true});
    let braze = assembly::set_accessories(&road(r), &[shifters()], r).unwrap();
    let mount = |id: &str, tube: &str, station: f64, angle: f64| {
        json!({"id":id,"tube":tube,"equipment":"bosses","thread":"M5","count":1,
        "placement":{"reference":"start","offset_mm":station,"angle_deg":angle}})
    };
    let doc = assembly::set_accessories(
        &road_with_stays(r),
        &[
            mount("rack", "chain_drive", 80., 90.),
            mount("near", "seat_left", 60., 65.),
            mount("far", "seat_left", 360., 65.),
            mount("low", "down_tube", 20., 0.),
            mount("a", "down_tube", 250., 90.),
            mount("b", "down_tube", 262., 90.),
            mount("c", "down_tube", 250., -90.),
            mount("edge", "seat_tube", 120., -1.),
        ],
        r,
    )
    .unwrap();
    let port = |tube: &str, width: u32| {
        json!({"id":format!("wire-{}", tube.replace('_', "-")),"kind":"port","tube":tube,"length_mm":width,"width_mm":4,"channels":1,
        "stand_off_mm":0,"placement":{"reference":"start","offset_mm":55,"around":"angle","angle_deg":100}})
    };
    let doc = assembly::set_cables(&doc, &json!({"guides":[port("chain_left",4),port("chain_drive",9),port("top_tube",6)],"routes":[]}), r).unwrap();
    let mut out = vec![("down_head".to_owned(), miter(&braze, "down_head", extra(), r))];
    let holes = workshop(&doc, r)["drilling"]["holes"].clone();
    let mut hosts: Vec<&str> = holes.as_array().unwrap().iter().map(|h| h["host"].as_str().unwrap()).collect();
    hosts.sort_unstable();
    hosts.dedup();
    for host in hosts {
        let joint = format!("drill:{host}");
        out.push((joint.clone(), miter(&doc, &joint, extra(), r)));
    }
    for joint in ["down_head", "down_bb", "top_head", "seat_bb", "chain_left_bb", "seat_left_seat"] {
        out.push((joint.to_owned(), miter(&doc, joint, extra(), r)));
    }
    // A joint this frame has no template for has nothing to caption.
    out.retain(|(_, wrap)| wrap["template_export"].is_object());
    assert!(out.len() > 6, "{:?}", out.iter().map(|w| &w.0).collect::<Vec<_>>());
    out
}

/// F-R16 captions: putting the words elsewhere moves no line or hole.
#[test]
fn hole_captions_move_no_geometry() {
    use sha2::{Digest, Sha256};
    let r = resources();
    let rounded = |text: &str| {
        text.split_inclusive(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .map(|piece| {
                let split = piece.len() - usize::from(!piece.ends_with(|c: char| c.is_ascii_digit() || c == '.'));
                let (number, rest) = piece.split_at(split);
                match number.parse::<f64>() {
                    Ok(v) if number.contains('.') => format!("{v:.3}{rest}"),
                    _ => piece.to_owned(),
                }
            })
            .collect::<String>()
    };
    let mut all = Sha256::new();
    for (joint, wrap) in holed_wraps(&r, "it", "dxf") {
        let dxf = decoded(&wrap["template_export"]);
        for entity in dxf.split("\nAcDbEntity\n").filter(|e| !e.contains("AcDbText")) {
            all.update(rounded(entity.trim_end_matches("\n0\nLWPOLYLINE\n100").trim_end_matches("\n0\nTEXT\n100")));
        }
        let geometry = &wrap["template_geometry"];
        for key in ["width", "depth", "outer", "inner", "mark", "clock", "hole_paths", "bend", "frame_plane"] {
            all.update(rounded(&geometry[key].to_string()));
        }
        all.update(joint);
    }
    let digest: String = all.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(digest, "771a0e6a69facba69c3bc4b500c822172b8efa05c61e7543148245e12a107e2a");
}

/// Every hole caption stays on the tube, inside the wrap, and off the cut
/// line, the holes, their centre marks and the other captions.
#[test]
fn hole_captions_stay_inside_the_wrap_and_off_every_line() {
    let r = resources();
    let points = |v: &Value| -> Vec<[f64; 2]> {
        v.as_array().into_iter().flatten().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect()
    };
    let mut wrong = Vec::new();
    for language in ["it", "en", "de", "es", "fr", "pt"] {
        for (joint, wrap) in holed_wraps(&r, language, "dxf") {
            // The rendered sheet names every hole once, in the holes' order.
            let svg = wrap["template_svg"].as_str().unwrap();
            let mut named: Vec<&str> = svg.split("<text data-feature=\"").skip(1).filter_map(|t| t.split('"').next()).collect();
            named.dedup();
            // A joint of the frame without the shifters has nothing to name.
            let labelled = !wrap["template_geometry"]["hole_labels"].as_array().unwrap().is_empty();
            assert_eq!(!named.is_empty(), labelled, "{language} {joint}");
            // The braze wrap reports no drilled holes: its two marks are the shifter pair.
            if joint == "down_head" && labelled {
                assert_eq!(named, ["pair_right", "pair_left"], "{language}");
            }
            if let Some(holes) = wrap["holes"].as_array().filter(|holes| !holes.is_empty()) {
                let mut ids: Vec<&str> = holes.iter().filter_map(|h| h["id"].as_str()).collect();
                ids.dedup();
                assert_eq!(named, ids, "{language} {joint}");
                let mut centres: Vec<&Value> = wrap["template_geometry"]["hole_labels"].as_array().unwrap().iter().map(|l| &l["center"]).collect();
                centres.dedup();
                if centres.iter().all(|c| !c.is_null()) {
                    assert_eq!(centres.len(), holes.len(), "{language} {joint}: one group of lines per hole");
                }
            }
            let g = &wrap["template_geometry"];
            let (width, depth) = (g["width"].as_f64().unwrap(), g["depth"].as_f64().unwrap());
            let outer = points(&g["outer"]);
            let mut lines = vec![outer.clone(), points(&g["inner"]), points(&g["mark"])];
            lines.extend(g["hole_paths"].as_array().unwrap().iter().map(points));
            let mut boxes: Vec<([f64; 4], String)> = Vec::new();
            let labels = g["hole_labels"].as_array().unwrap();
            for label in labels {
                let text = label["text"].as_str().unwrap();
                let braze = label["centered"] == true;
                let size = if braze { 4. } else { 3.2 };
                let w = text.chars().count() as f64 * size * 0.6;
                let x = label["x"].as_f64().unwrap() - if braze { w / 2. } else { 0. };
                let y = label["y"].as_f64().unwrap();
                let b = [x, y - 0.75 * size, x + w, y + 0.2 * size];
                let name = format!("{language} {joint} {text:?} {b:?} of {width:.0}x{depth:.0}");
                if b[0] < 0. || b[2] > width || b[1] < 0. || b[3] > depth {
                    wrong.push(format!("outside: {name}"));
                }
                // The cut at the caption's middle is above it.
                let middle = (b[0] + b[2]) / 2.;
                let cut = outer
                    .windows(2)
                    .filter(|s| (s[0][0] - middle) * (s[1][0] - middle) <= 0. && s[0][0] != s[1][0])
                    .map(|s| s[0][1] + (s[1][1] - s[0][1]) * (middle - s[0][0]) / (s[1][0] - s[0][0]))
                    .fold(f64::NEG_INFINITY, f64::max);
                if (b[1] + b[3]) / 2. < cut {
                    wrong.push(format!("past the cut: {name}"));
                }
                for line in &lines {
                    // Sampled along each stroke, every tenth of a millimetre.
                    let hit = line.windows(2).any(|s| {
                        let steps = ((s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]) * 10.).ceil().max(1.) as usize;
                        (0..=steps).any(|i| {
                            let t = i as f64 / steps as f64;
                            let p = [0, 1].map(|a| s[0][a] + t * (s[1][a] - s[0][a]));
                            p[0] > b[0] && p[0] < b[2] && p[1] > b[1] && p[1] < b[3]
                        })
                    });
                    if hit {
                        wrong.push(format!("on a line: {name}"));
                        break;
                    }
                }
                for (o, other) in &boxes {
                    if b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3] {
                        wrong.push(format!("on {other}: {name}"));
                    }
                }
                boxes.push((b, format!("{text:?}")));
            }
            // The DXF keeps the nominal wrap, so its words are placed and checked apart.
            wrong.extend(dxf_caption_faults(&format!("{language} {joint} DXF"), &decoded(&wrap["template_export"]), &wrap));
        }
    }
    assert!(wrong.is_empty(), "{}: {:#?}", wrong.len(), &wrong[..wrong.len().min(30)]);
}

/// The captions of a DXF wrap that leave it or meet a line or each other.
fn dxf_caption_faults(name: &str, dxf: &str, wrap: &Value) -> Vec<String> {
    let mut lines: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut texts = Vec::new();
    for entity in dxf.split("\nAcDbEntity\n").skip(1) {
        let rows: Vec<&str> = entity.lines().collect();
        let layer = rows[1];
        let pairs = || rows.chunks(2).filter(|c| c.len() == 2);
        let number = |code: &str| pairs().filter(|c| c[0] == code).filter_map(|c| c[1].parse::<f64>().ok()).collect::<Vec<_>>();
        if !["OUTER", "INNER", "SOCKET", "HOLES", "BRAZE"].contains(&layer) {
            continue;
        }
        if rows.contains(&"AcDbText") {
            // Below the datum; the header of a braze sheet is above it.
            let (x, y, size) = (number("10")[0], -number("20")[0], number("40")[0]);
            let text = pairs().find(|c| c[0] == "1").map(|c| c[1].to_owned()).unwrap_or_default();
            // The list of numbered holes is above the datum.
            if y > 0. || layer == "HOLES" {
                texts.push(([x, y - 0.75 * size, x + text.len() as f64 * size * 0.6, y + 0.2 * size], text));
            }
        } else {
            lines.push(number("10").into_iter().zip(number("20")).map(|(x, y)| [x, -y]).collect());
        }
    }
    let width = wrap["wrap_mm"].as_f64().or_else(|| wrap["template_geometry"]["width"].as_f64()).unwrap() + 0.5;
    let mut wrong = Vec::new();
    for (i, (b, text)) in texts.iter().enumerate() {
        let at = format!("{name} {text:?} {b:?} of {width:.0}");
        if b[0] < 0. || b[2] > width {
            wrong.push(format!("outside: {at}"));
        }
        let hit = lines.iter().any(|line| line.windows(2).any(|s| {
            let steps = ((s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]) * 10.).ceil().max(1.) as usize;
            (0..=steps).any(|i| {
                let p = [0, 1].map(|a| s[0][a] + i as f64 / steps as f64 * (s[1][a] - s[0][a]));
                p[0] > b[0] && p[0] < b[2] && p[1] > b[1] && p[1] < b[3]
            })
        }));
        if hit {
            wrong.push(format!("on a line: {at}"));
        }
        for (o, other) in &texts[..i] {
            if b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3] {
                wrong.push(format!("on {other:?}: {at}"));
            }
        }
    }
    wrong
}

/// M7: long port ids on a 57 mm stay, two at one station, on a wrap several
/// sheets long: a number by each hole that has no room, its words in the list,
/// and nothing off the wrap, over a line or over other words.
#[test]
fn a_hole_with_no_room_is_numbered_and_listed_in_every_file() {
    let r = resources();
    let port = |id: &str, station: f64, angle: f64| {
        json!({"id":id,"kind":"port","tube":"chain_left","length_mm":6,"width_mm":4,"channels":1,
        "stand_off_mm":0,"placement":{"reference":"start","offset_mm":station,"around":"angle","angle_deg":angle}})
    };
    // Two long names at one station, and a short one far along the stay.
    let guides =
        [port("abcdefghijklmnopqrstuvwxyzabcdef", 55., 100.), port("zyxwvutsrqponmlkjihgfedcbazyxwvu", 55., -100.), port("far", 320., 100.)];
    let doc = assembly::set_cables(&road_with_stays(&r), &json!({"guides":guides,"routes":[]}), &r).unwrap();
    for language in ["it", "de"] {
        for format in ["dxf", "pdf"] {
            let extra = json!({"template_language":language,"template_format":format,"include_template_geometry":true});
            let wrap = miter(&doc, "drill:chain_left", extra, &r);
            let holes = wrap["holes"].as_array().unwrap().len();
            let geometry = &wrap["template_geometry"];
            let labels = geometry["hole_labels"].as_array().unwrap();
            let listed: Vec<&str> = geometry["hole_list"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
            // One group of printed lines per hole, in the holes' order.
            let mut centres: Vec<&Value> = labels.iter().map(|l| &l["center"]).collect();
            centres.dedup();
            assert_eq!(centres.len(), holes, "{labels:?}");
            let numbers: Vec<&str> = labels.iter().filter_map(|l| l["text"].as_str()).filter(|t| t.parse::<u32>().is_ok()).collect();
            // The numbers are the holes' places on the tube, not the order they are drawn in.
            assert_eq!(numbers, ["2", "1"], "{labels:?}");
            let joined = listed.concat();
            for (number, id) in [("2 = a", "abcdefghijklmnopqrstuvwxyzabcdef"), ("1 = z", "zyxwvutsrqponmlkjihgfedcbazyxwvu")] {
                assert!(joined.contains(number) && joined.contains(id), "{listed:?}");
            }
            let file = decoded(&wrap["template_export"]);
            if format == "dxf" {
                assert_eq!(dxf_caption_faults(language, &file, &wrap), Vec::<String>::new());
                assert!(file.contains("\n1 = ") && file.contains("\n2 = "), "the list is above the outline");
                let svg = wrap["template_svg"].as_str().unwrap();
                assert!(svg.contains(">1 = ") && svg.contains(">1</text>") && svg.contains(">2</text>"), "{svg}");
                // The list moves the outline, its angle words and the arrow below it together.
                let head = 4. * listed.len() as f64;
                let depth = geometry["depth"].as_f64().unwrap();
                for moved in [format!("translate(2 {})", 50. + head), format!(r#"y="{}" text-anchor"#, 78. + head), format!("M14 {}v8", 96. + head + depth)] {
                    assert!(svg.contains(&moved), "{moved}: {svg}");
                }
            } else {
                let pages = wrap["template_export"]["pages"].as_u64().unwrap() as usize;
                assert!(pages > 1, "{pages}");
                assert_eq!(file.matches("(1 = ").count(), pages, "the list is on every sheet");
                // Seen, not only written: before the sheet's clip opens.
                for stream in file.split("endstream").filter(|s| s.contains("(1 = ")) {
                    let clip = stream.find("\nW\n").expect("a clipped body");
                    assert!(stream.rfind("(1 = ").unwrap() < clip && stream.rfind("(2 = ").unwrap() < clip, "{stream}");
                }
            }
        }
    }
}

/// Round 19, M2: an end wrap prints the hole's number on its tube, not its
/// number among the holes of that end. The down tube holds two bottle bosses,
/// nine ports near its start and nine near its end, so the far end's ports are
/// holes 12 to 20.
#[test]
fn an_end_wrap_numbers_a_hole_from_the_whole_tube() {
    let r = resources();
    let guides: Vec<Value> = ["start", "end"]
        .iter()
        .flat_map(|from| (0..9).map(move |i| json!({
            "id":format!("{from}{i}").repeat(8)[..32].to_string(),"kind":"port","tube":"down_tube","length_mm":12,"width_mm":6,
            "channels":1,"stand_off_mm":0,"placement":{"reference":from,"offset_mm":70,"around":"angle","angle_deg":-90. + 27. * f64::from(i)}})))
        .collect();
    let doc = assembly::set_cables(&feature_frame(), &json!({"guides":guides,"routes":[]}), &r).unwrap();
    for format in ["dxf", "pdf"] {
        let extra = json!({"template_format":format,"include_template_geometry":true});
        let wrap = miter(&doc, "down_head", extra, &r);
        let listed: Vec<&str> = wrap["template_geometry"]["hole_list"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        let numbered: Vec<(u32, u32)> = listed
            .iter()
            .filter_map(|line| {
                let (number, words) = line.split_once(" = end")?;
                Some((number.parse().ok()?, words[..1].parse().ok()?))
            })
            .collect();
        assert!(!numbered.is_empty(), "{listed:?}");
        let file = decoded(&wrap["template_export"]);
        let svg = wrap["template_svg"].as_str().unwrap();
        for (number, port) in numbered {
            assert_eq!(number, 12 + port, "{listed:?}");
            assert!(svg.contains(&format!(">{number}</text>")) && svg.contains(&format!(">{number} = end{port}")), "{number}");
            let printed = if format == "dxf" { format!("\n{number} = end{port}") } else { format!("({number} = end{port}") };
            assert!(file.contains(&printed), "{format} {number}");
        }
    }
}

/// Round 20, M9: a wrap refused only for its captions still answers with its
/// numbers; a print or a file of it is refused. Two ports on one spot of a
/// 20 mm brace, whose names are wider than its wrap.
#[test]
fn a_refused_template_keeps_the_numbers_of_the_cut() {
    let r = resources();
    let study: Value = serde_json::from_str(include_str!("../../../examples/custom-joint-frame-study.json")).unwrap();
    let guides: Vec<Value> = ["a", "b"]
        .iter()
        .map(|c| json!({"id":c.repeat(32),"kind":"port","tube":"brace","length_mm":6,"width_mm":4,"channels":1,"stand_off_mm":0,
            "placement":{"reference":"start","offset_mm":60,"around":"angle","angle_deg":90}}))
        .collect();
    let doc = assembly::set_cables(&study, &json!({"guides":guides,"routes":[]}), &r).unwrap();
    let ask = |joint: &str, extra: Value| {
        let mut payload = json!({"document":doc,"joint":joint,"template_language":"en"});
        for (key, value) in extra.as_object().into_iter().flatten() {
            payload[key] = value.clone();
        }
        crate::execute(&json!({"contract_version":1,"operation":"frame.miter","payload":payload}), &r)
    };
    for joint in ["extra:brace:start", "drill:brace"] {
        let answer = ask(joint, json!({}));
        assert_eq!(answer["ok"], true, "{joint}: {}", answer["errors"]);
        let result = &answer["result"];
        assert!(result["template_svg"].is_null(), "{joint}");
        assert_eq!(result["template_unavailable"]["subcode"], "caption_room", "{joint}");
        assert!(result["template_unavailable"]["message"].as_str().unwrap().starts_with("There is no room"), "{joint}");
        if joint == "drill:brace" {
            assert_eq!(result["holes"].as_array().unwrap().len(), 2);
        } else {
            assert!(result["samples"].as_array().unwrap().len() > 100 && result["outer_depth_range_mm"].is_array(), "{result}");
        }
        for print in [json!({"template_format":"pdf"}), json!({"template_format":"dxf"}), json!({"include_template_geometry":true})] {
            let refused = ask(joint, print.clone());
            assert_eq!(refused["errors"][0]["subcode"], "caption_room", "{joint} {print}: {refused}");
        }
    }
}
