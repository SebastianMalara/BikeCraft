//! A ruled solid loft in STEP: its exact reference volume, a taper and a thin saddle.
#![cfg(feature = "step")]
use bikecraft_cad::{solid_loft_volume, step, EllipseSection, Plan};
use serde_json::{json, Value};

fn section(x: f64, a: f64, b: f64, centre_z: f64) -> Value {
    json!({"origin_mm": [x, 0., centre_z], "axis_u": [0., 1., 0.], "axis_v": [0., 0., 1.], "a": a, "b": b})
}

fn plan(sections: Vec<Value>) -> Plan {
    serde_json::from_value(json!({
        "version": 1, "units": "mm", "label": null, "profile": "test", "datums": {},
        "bodies": [{"name": "loft", "kind": "solid_loft", "sections": sections}]
    }))
    .unwrap()
}

fn sections(plan: &Plan) -> Vec<EllipseSection> {
    let value = serde_json::to_value(&plan.bodies[0]).unwrap();
    serde_json::from_value(value["sections"].clone()).unwrap()
}

#[test]
fn a_coaxial_taper_exports_at_its_exact_volume() {
    // Both semi-axes run from 20 to 10 mm over 40 mm: the area is quadratic in the
    // distance, not the 31,415.9 mm3 of an endpoint trapezoid.
    let plan = plan(vec![section(0., 20., 20., 0.), section(40., 10., 10., 0.)]);
    let exact = std::f64::consts::PI * 40. * ((400. + 100.) / 2. - (-10. * -10.) / 6.);
    assert!((solid_loft_volume(&sections(&plan)).unwrap() - exact).abs() < 1e-9);
    assert!((exact - 29_321.531434).abs() < 1e-5);
    let export = step::export(&plan, None).unwrap();
    let body = &export.report.bodies[0];
    assert!((body.reopened_volume_mm3 / exact - 1.).abs() < 1e-3, "{}", body.reopened_volume_mm3);
}

fn saddle_like(length: f64, width: f64, thickness: f64) -> Plan {
    // 193 sections like the densified saddle, tilted 40 degrees, its ends slivers
    // 6 % of the thickness.
    let count = 193;
    plan(
        (0..count)
            .map(|i| {
                let t = i as f64 / (count - 1) as f64;
                let bulge = (std::f64::consts::PI * t).sin().max(0.06);
                section(length * t, width / 2. * bulge.sqrt(), thickness / 2. * bulge, 0.8 * length * t)
            })
            .collect(),
    )
}

fn export_saddle(length: f64, width: f64, thickness: f64) {
    let plan = saddle_like(length, width, thickness);
    let exact = solid_loft_volume(&sections(&plan)).unwrap();
    let started = std::time::Instant::now();
    let export = step::export(&plan, None).unwrap();
    eprintln!("{length} x {width} x {thickness}: {:?}", started.elapsed());
    let body = &export.report.bodies[0];
    assert!(matches!(body.measurement, step::Measurement::AdaptiveIntegral));
    for volume in [body.volume_mm3, body.reopened_volume_mm3] {
        assert!((volume / exact - 1.).abs() < 1e-4, "{volume} against {exact}");
    }
}

#[test]
fn a_thin_saddle_like_loft_exports_within_the_tolerance() {
    // 51 x 31 mm, 1.01 mm thick: a tessellated volume reads it 0.16 % low.
    export_saddle(51., 31., 1.01);
}

#[test]
fn the_largest_thinnest_saddle_like_loft_exports() {
    // 499 x 399 mm, 1.01 mm thick, the extreme of what the solver allows.
    export_saddle(499., 399., 1.01);
}

#[test]
fn a_swept_revolution_touching_its_axis_is_refused_by_step_and_mesh() {
    // Sweeping [[0,0],[8,0],[8,10],[0,10]] 90 degrees about -y reopens as a solid in the
    // kernel but the preview cannot mesh it: both refuse, with the same reason.
    let body = |profile: Value| {
        serde_json::from_value::<Plan>(json!({
            "version": 1, "units": "mm", "label": null, "profile": "test", "datums": {},
            "bodies": [{"name": "sweep", "kind": "swept_revolution", "start_mm": [0., 0., 0.],
                "axis": [0., -1., 0.], "radial": [1., 0., 0.], "profile": profile, "sweep_deg": 90.}]
        }))
        .unwrap()
    };
    let touching = body(json!([[0., 0.], [8., 0.], [8., 10.], [0., 10.]]));
    let error = step::export(&touching, None).unwrap_err();
    assert!(error.contains("clear of the axis"), "{error}");
    let error = bikecraft_cad::mesh::tessellate_body(&touching.bodies[0]).unwrap_err();
    assert!(error.contains("clear of the axis"), "{error}");
    // The same profile lifted off the axis exports and meshes.
    let clear = body(json!([[0., 4.], [8., 4.], [8., 10.], [0., 10.]]));
    assert!(step::export(&clear, None).is_ok());
    assert!(bikecraft_cad::mesh::tessellate_body(&clear.bodies[0]).is_ok());
}

#[test]
fn sections_with_no_exact_volume_are_refused_not_estimated() {
    let skewed = {
        let mut skewed = section(40., 10., 10., 0.);
        skewed["axis_u"] = json!([0., 0.6, 0.8]);
        skewed
    };
    let scaled = {
        let mut doubled = section(0., 20., 20., 0.);
        doubled["axis_u"] = json!([0., 2., 0.]);
        plan(vec![doubled.clone(), {
            doubled["origin_mm"] = json!([40., 0., 0.]);
            doubled
        }])
    };
    assert!(solid_loft_volume(&sections(&scaled)).is_err());
    assert!(step::export(&scaled, None).is_err());
    let tilted = plan(vec![section(0., 20., 20., 0.), skewed]);
    assert!(solid_loft_volume(&sections(&tilted)).is_err());
    assert!(step::export(&tilted, None).is_err());
    let back = plan(vec![section(0., 20., 20., 0.), section(40., 10., 10., 0.), section(20., 12., 12., 0.)]);
    assert!(solid_loft_volume(&sections(&back)).is_err());
    assert!(step::export(&back, None).is_err());
    let flat = plan(vec![section(0., 20., 20., 0.)]);
    assert!(solid_loft_volume(&sections(&flat)).is_err());
}
