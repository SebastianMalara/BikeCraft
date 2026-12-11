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
