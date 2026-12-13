//! #233: the joint method changes the cut. Gap miters are checked against an
//! independent offset cylinder, zero gaps against the legacy outputs.
use super::*;
use crate::miter_exports::{Export, Language, Paper};

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

fn document(joining: Value) -> Value {
    let mut doc = crate::documents::load_document(&json!({})).unwrap();
    if !joining.is_null() {
        doc["geometry"]["joining"] = joining;
    }
    doc
}

fn spec(joining: Value) -> FrameSpec {
    crate::models::frame_spec(&document(joining)["geometry"]).unwrap()
}

fn run(spec: &FrameSpec, joint: &str, format: Option<Export>) -> Value {
    let output = Options {
        project: String::new(),
        format,
        language: Language::En,
        ..Default::default()
    };
    study(spec, &resources(), joint, None, false, output).unwrap()
}

fn axials(report: &Value, skin: &str) -> Vec<f64> {
    report["samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s[skin]["axial_mm"].as_f64().unwrap())
        .collect()
}

fn deepest(report: &Value) -> f64 {
    axials(report, "outer")
        .into_iter()
        .chain(axials(report, "inner"))
        .fold(0., f64::max)
}

fn machine() -> Value {
    json!({"dialect":"linuxcnc_xa_v1","x_origin_mm":0,"a_seam_deg":0,"x_direction":1,"a_direction":1,
        "x_range_mm":[-1000,1000],"a_range_deg":[-720,720],"surface_feed_mm_min":500,
        "x_max_mm_min":2000,"a_max_deg_min":20000,"tool_diameter_mm":6,"leave_stock_mm":0})
}

#[test]
fn equal_round_tubes_have_a_full_saddle_with_two_side_tangencies() {
    for (diameter, code) in [(28.6, "nominal/28.6x0.9x650"), (31.8, "CRMM12640")] {
        let mut frame = spec(Value::Null);
        frame.seat_bend_offset = 0.;
        frame.seat_od = diameter;
        frame.top_tube.code = code.into();
        frame.top_tube.trim_start = 0.;
        let report = run(&frame, "top_seat", Some(Export::Dxf));
        assert_eq!(report["missing_generators"], 0, "{diameter}");
        assert_eq!(report["status"], "lateral_contact");
        assert!(report["template_svg"].is_string());
        assert!(report["template_export"]["content_base64"].is_string());
        let outer = axials(&report, "outer");
        for i in [STEPS / 4, 3 * STEPS / 4] {
            assert!(outer[i].abs() < EPS);
            assert!(outer[i - 1] > EPS && outer[i + 1] > EPS);
        }
        // A genuine gap at the sides must still block the wrap.
        frame.seat_od -= 0.001;
        let miss = run(&frame, "top_seat", None);
        assert_eq!(miss["status"], "incomplete");
        assert!(miss["template_svg"].is_null());
    }
}

#[test]
fn a_fit_up_gap_offsets_the_cut_to_the_clearance_cylinder() {
    let gap = 0.3;
    let legacy = run(&spec(Value::Null), "top_head", None);
    let report = run(
        &spec(json!({"default": {"method": "tig", "gap_mm": gap}})),
        "top_head",
        None,
    );
    assert_eq!(report["status"], "lateral_contact");
    assert_eq!(report["cut_profile"]["kind"], "miter");
    // Independent check: every cut point lies on the head tube's outside
    // cylinder grown by the gap (head tube taper included).
    let target = &report["target"];
    let a = decode_point(&target["start_mm"]);
    let b = decode_point(&target["end_mm"]);
    let [d0, d1] = [0, 1].map(|i| target["outside_diameters_mm"][i].as_f64().unwrap());
    let axis = unit(sub(b, a)).unwrap();
    let length = norm(sub(b, a));
    for sample in report["samples"].as_array().unwrap() {
        for skin in ["outer", "inner"] {
            let p = decode_point(&sample[skin]["point_mm"]);
            let station = dot(sub(p, a), axis);
            let radial = norm(sub(sub(p, a), scale(axis, station)));
            let surface = (d0 + (d1 - d0) * station / length) / 2.;
            assert!(
                (radial - surface - gap).abs() < 1e-6,
                "{skin}: {radial} vs {surface} + {gap}"
            );
        }
    }
    // The gap shortens the tube at every generator.
    for (with, without) in axials(&report, "outer")
        .iter()
        .zip(axials(&legacy, "outer"))
    {
        assert!(*with > without + gap * 0.99, "{with} vs {without}");
    }
    let cutter = &report["cut_profile"]["cutters"][0];
    assert_eq!(cutter["diameter_basis"], "fit_up_gap");
    assert!((cutter["outside_diameters_mm"][0].as_f64().unwrap() - d0 - 2. * gap).abs() < 1e-12);
}

#[test]
fn zero_gap_methods_reproduce_the_legacy_templates_and_cnc() {
    let legacy = spec(Value::Null);
    let formats = [None, Some(Export::Dxf), Some(Export::Pdf(Paper::A4, None))];
    for method in ["tig", "fillet_brazed"] {
        let joined = spec(json!({"default": {"method": method}}));
        for joint in ["top_head", "down_bb_seat"] {
            for format in formats {
                let [a, b] = [&legacy, &joined].map(|s| run(s, joint, format));
                assert_eq!(a["samples"], b["samples"], "{method} {joint}");
                assert_eq!(a["template_svg"], b["template_svg"], "{method} {joint}");
                assert_eq!(
                    a["template_export"], b["template_export"],
                    "{method} {joint}"
                );
                assert_eq!(b["cut_profile"]["gap_mm"], 0.);
            }
        }
        let [a, b] = [&legacy, &joined]
            .map(|s| crate::miter_cnc::postprocess(&run(s, "top_head", None), &machine()).unwrap());
        assert_eq!(a["gcode"], b["gcode"], "{method}");
    }
    // A gap moves the CNC contour by the same profile as the template.
    let gapped = run(
        &spec(json!({"default": {"method": "tig", "gap_mm": 0.2}})),
        "top_head",
        None,
    );
    let cnc = crate::miter_cnc::postprocess(&gapped, &machine()).unwrap();
    let first = cnc["points"][1]["cut_axial_mm"].as_f64().unwrap();
    let sample = &gapped["samples"][1];
    let profile = sample["outer"]["axial_mm"]
        .as_f64()
        .unwrap()
        .max(sample["inner"]["axial_mm"].as_f64().unwrap());
    assert_eq!(first, profile);
}

#[test]
fn lugged_and_sleeved_ends_are_cut_square_with_a_socket_mark() {
    let legacy = run(&spec(Value::Null), "top_head", Some(Export::Dxf));
    let station = deepest(&legacy);
    let lugged = spec(json!({"default": {"method": "lugged_brazed"}}));
    let report = run(&lugged, "top_head", Some(Export::Dxf));
    let profile = &report["cut_profile"];
    assert_eq!(profile["kind"], "square");
    assert_eq!(profile["depth_kind"], "socket");
    assert_eq!(profile["end_station_mm"], station);
    assert_eq!(profile["socket_mark_mm"], station + 20.);
    assert_eq!(report["status"], "lateral_contact");
    for skin in ["outer", "inner"] {
        assert!(axials(&report, skin)
            .iter()
            .all(|a| (a - station).abs() < 1e-9));
    }
    // The square cut leaves no wall inside the host: the corner that reached
    // deepest now just meets it.
    assert_eq!(profile["cutters"][0]["diameter_basis"], "socket_square_cut");
    let dxf = |r: &Value| {
        String::from_utf8(
            STANDARD_B64
                .decode(r["template_export"]["content_base64"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap()
    };
    assert!(dxf(&report).contains("\nSOCKET\n"));
    assert!(!dxf(&legacy).contains("SOCKET"));
    let svg = report["template_svg"].as_str().unwrap();
    assert!(svg.contains("Socket depth mark · 20.0 mm"), "{svg}");
    assert!(!legacy["template_svg"]
        .as_str()
        .unwrap()
        .contains("Socket depth"));

    let sleeved = spec(json!({"joints": {"down_head": {"method": "sleeved", "overlap_mm": 35}}}));
    let seat = run(&sleeved, "down_head", None);
    let zero = run(&spec(Value::Null), "down_head", None);
    assert_eq!(seat["cut_profile"]["kind"], "square");
    assert_eq!(seat["cut_profile"]["depth_kind"], "overlap");
    assert_eq!(seat["cut_profile"]["socket_mark_mm"], deepest(&zero) + 35.);
    // The other joints keep their legacy cut.
    assert_eq!(
        run(&sleeved, "top_head", None)["samples"],
        legacy["samples"]
    );
}

#[test]
fn a_partial_socket_cut_follows_the_tube_inside_the_lug() {
    let partial = spec(json!({"default": {"method": "lugged_brazed", "socket_cut": "partial"}}));
    // Square against the shell alone (the `down_bb` study), mitered with the
    // gap against the seat tube that meets the down tube inside the BB lug.
    let shell = deepest(&run(&spec(Value::Null), "down_bb", None));
    let report = run(&partial, "down_bb_seat", None);
    let profile = &report["cut_profile"];
    assert_eq!(profile["kind"], "partial", "{profile}");
    assert_eq!(profile["end_station_mm"], shell);
    assert_eq!(profile["cutters"].as_array().unwrap().len(), 2);
    let outer = axials(&report, "outer");
    assert!(outer.iter().all(|a| *a >= shell - 1e-9));
    assert!(outer.iter().any(|a| (a - shell).abs() < 1e-9));
    let seat_reach = outer.iter().fold(0_f64, |m, a| m.max(*a));
    assert!(seat_reach > shell + 1., "{seat_reach} vs {shell}");
    // The tube reaches deeper into the lug than a square cut clear of both
    // tubes, and only the seat tube side is mitered (with the 0.05 mm gap).
    let square = run(
        &spec(json!({"default": {"method": "lugged_brazed"}})),
        "down_bb_seat",
        None,
    );
    assert!(shell < deepest(&square) - 1.);
    assert!(deepest(&report) < deepest(&square) + 0.2);
    // Without a tube inside the lug, partial falls back to square.
    let head = run(&partial, "top_head", None);
    assert_eq!(head["cut_profile"]["kind"], "square");
    assert_eq!(head["cut_profile"]["partial_without_internal_target"], true);
}

#[test]
fn socket_cut_is_validated_with_its_method() {
    for joining in [
        json!({"default": {"method": "tig", "socket_cut": "square"}}),
        json!({"default": {"method": "lugged_brazed", "socket_cut": "diagonal"}}),
        json!({"default": {"method": "sleeved", "socket_cut": "partial"}}),
    ] {
        assert!(crate::models::frame_spec(&json!({"joining": joining})).is_err());
    }
    let bonded = spec(json!({"default": {"method": "bonded", "socket_cut": "partial"}}));
    let rule = crate::joining::cut_rule(&bonded, "down_bb").unwrap();
    assert_eq!(
        (rule.gap_mm, rule.depth_mm, rule.partial),
        (0.15, 30., true)
    );
}

#[test]
fn fitted_tube_cad_cuts_follow_the_gap() {
    let brace = json!({"extra_tubes": [{"id": "brace", "diameter_mm": 22, "wall_mm": 1, "material": "steel",
        "start": {"tube": "down_tube", "fraction": 0.5}, "end": {"tube": "top_tube", "fraction": 0.5}}]});
    let mut legacy = document(Value::Null);
    legacy["geometry"]["topology"] = brace;
    let mut gapped = legacy.clone();
    gapped["geometry"]["joining"] =
        json!({"joints": {"extra:brace:start": {"method": "tig", "gap_mm": 0.4}}});
    let r = resources();
    let cuts = |doc: &Value| {
        let plan = crate::cad::plan(doc, crate::cad::Space::Frame, &r).unwrap();
        let body = plan
            .bodies
            .into_iter()
            .find(|b| b.name.contains("brace"))
            .unwrap();
        serde_json::to_value(&body.shape).unwrap()
    };
    let [a, b] = [&legacy, &gapped].map(cuts);
    let diameters = |shape: &Value, i: usize| {
        shape["cuts"][i]["outside_diameters_mm"][0]
            .as_f64()
            .unwrap()
    };
    assert!(
        (diameters(&b, 0) - diameters(&a, 0) - 0.8).abs() < 1e-9,
        "{a} {b}"
    );
    assert_eq!(diameters(&b, 1), diameters(&a, 1));
    assert!(b["volume_mm3"].as_f64().unwrap() < a["volume_mm3"].as_f64().unwrap());
}

use base64::{engine::general_purpose::STANDARD as STANDARD_B64, Engine};
