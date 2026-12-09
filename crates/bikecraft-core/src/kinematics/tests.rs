use super::*;
use std::f64::consts::PI;

fn point(x: f64, z: f64) -> Point {
    Point { x, z }
}

fn attach(body: Body, x: f64, z: f64) -> Attachment {
    Attachment {
        body,
        top_out: point(x, z),
    }
}

fn single_pivot() -> Study {
    Study {
        version: 1,
        layout: Layout::SinglePivot { a: point(0.0, 0.0) },
        axle: attach(Body::Driver, -4.0, 0.0),
        shock_eyes: [
            attach(Body::Frame, -2.0, 4.0),
            attach(Body::Driver, -2.0, 0.0),
        ],
        end_angle_deg: -30.0,
        stroke_limit_mm: None,
        drive: None,
        provenance: None,
    }
}

fn four_bar(c: Point) -> Study {
    Study {
        layout: Layout::FourBar {
            a: point(0.0, 0.0),
            b: point(-4.0, 0.0),
            c,
            d: point(0.0, 3.0),
        },
        axle: attach(Body::Coupler, -4.0, 0.0),
        ..single_pivot()
    }
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} vs {expected} ± {tolerance}"
    );
}

fn same_point(actual: Point, expected: Point) {
    close((actual - expected).norm(), 0.0, 1e-8);
}

fn finite_centre(pose: &Pose) -> Point {
    match pose.instant_centre {
        InstantCentre::Finite { point } => point,
        other => panic!("Expected finite centre, got {other:?}"),
    }
}

#[test]
fn single_pivot_has_circular_path_and_analytic_leverage() {
    let study = Study {
        stroke_limit_mm: Some(0.75),
        ..single_pivot()
    };
    let sweep = study.solve(3).unwrap();
    let top = &sweep.poses[0];
    let last = &sweep.poses[2];
    let root_three = 3.0_f64.sqrt();
    same_point(top.axle_shift_mm, point(0.0, 0.0));
    same_point(last.axle, point(-2.0 * root_three, 2.0));
    same_point(finite_centre(last), point(0.0, 0.0));
    let eye_to_eye = (16.0 - 4.0 * root_three).sqrt();
    close(last.shock_length_mm, eye_to_eye, 1e-10);
    close(top.leverage_ratio.unwrap(), 2.0, 1e-10);
    let leverage_end = 2.0 * root_three * eye_to_eye / (4.0 * root_three - 2.0);
    close(last.leverage_ratio.unwrap(), leverage_end, 1e-10);
    close(
        sweep.progression_percent.unwrap(),
        100.0 * (1.0 - leverage_end / 2.0),
        1e-10,
    );
    assert!(sweep.sampled_wheel_travel_increasing);
    assert!(last.diagnostics.contains(&Diagnostic::Overstroke));
}

#[test]
fn kennedy_centre_and_parallel_link_limit() {
    let turning = four_bar(point(-2.0, 4.0));
    same_point(finite_centre(&turning.pose(0.0).unwrap()), point(6.0, 0.0));

    let translating = four_bar(point(-4.0, 3.0));
    for pose in translating.solve(5).unwrap().poses {
        let InstantCentre::AtInfinity { direction } = pose.instant_centre else {
            panic!("The parallelogram coupler translates");
        };
        let [a, b, c, d] = pose.pivots.as_slice() else {
            panic!("four pivots")
        };
        same_point(*c - *b, *d - *a);
        close(direction.cross(*b - *a), 0.0, 1e-10);
        same_point(pose.axle, *b);
    }
}

#[test]
fn preserves_both_branches_and_drives_the_shock_with_a_rocker() {
    let other_branch = point(-4.0 + 72.0 / 25.0, 54.0 / 25.0 - 3.0);
    // Reflect C = (-4,3) across the line from B = (-4,0) to D = (0,3).
    for (c, sign) in [(point(-4.0, 3.0), 1.0), (other_branch, -1.0)] {
        let mut study = four_bar(c);
        study.axle = attach(Body::Driver, -5.0, 0.0);
        study.shock_eyes[1] = attach(Body::Rocker, 0.0, 4.0);
        let poses = study.solve(7).unwrap().poses;
        for pose in &poses {
            let [a, b, c, d] = pose.pivots.as_slice() else {
                panic!("four pivots")
            };
            same_point(finite_centre(pose), *a);
            close((pose.axle - *a).norm(), 5.0, 1e-9);
            assert_eq!((*d - *b).cross(*c - *b).signum(), sign);
            close((pose.shock_eyes[1] - *d).norm(), 1.0, 1e-9);
        }
        assert!((poses[0].shock_eyes[1] - poses[6].shock_eyes[1]).norm() > 0.03);
    }
}

#[test]
fn rejects_hidden_toggles_and_bad_study_inputs() {
    let mut study = four_bar(point(-4.0, 3.0));
    // Both endpoints can close, but the circles touch at -90°.
    study.end_angle_deg = -180.0;
    assert!(study.solve(2).unwrap_err().message.contains("toggle"));
    study.end_angle_deg = -30.0;
    assert!(study.solve(1).is_err());
    assert!(study.solve(1002).is_err());
    assert!(study.pose(f64::NAN).is_err());
    study.axle.body = Body::Frame;
    assert!(study.validate().is_err());
    study.axle.body = Body::Driver;
    study.version = 2;
    assert!(study.validate().is_err());
}

#[test]
fn stationary_and_reversing_travel_is_reported() {
    let mut study = single_pivot();
    study.shock_eyes[0] = attach(Body::Frame, 0.0, 0.0);
    study.end_angle_deg = -180.0;
    let sweep = study.solve(3).unwrap();
    assert!(sweep.poses[2]
        .diagnostics
        .contains(&Diagnostic::WheelReversal));
    assert!(sweep.poses.iter().all(|pose| pose.leverage_ratio.is_none()
        && pose.diagnostics.contains(&Diagnostic::StationaryShock)));
    assert!(!sweep.sampled_wheel_travel_increasing);

    study.end_angle_deg = 30.0;
    study.shock_eyes[0] = attach(Body::Frame, -2.0, 4.0);
    let pose = study.pose(0.0).unwrap();
    assert!(pose.diagnostics.contains(&Diagnostic::ShockReversal));

    let mut rocker = four_bar(point(-2.0, 0.0));
    rocker.axle = attach(Body::Rocker, -4.0, 0.0);
    let pose = rocker.pose(0.0).unwrap();
    assert!(matches!(pose.instant_centre, InstantCentre::Stationary));
}

#[test]
fn direct_and_idler_routes_include_only_the_loaded_run() {
    let mut study = single_pivot();
    study.drive = Some(Drive {
        ring_radius_mm: 0.2,
        cog_radius_mm: 0.2,
        ring_side: TangentSide::Right,
        cog_side: TangentSide::Right,
        idler: None,
    });
    let direct = study.pose(0.0).unwrap().drive.unwrap();
    same_point(direct.spans[0].start, point(0.0, 0.2));
    same_point(direct.spans[0].end, point(-4.0, 0.2));
    close(direct.length_mm, 4.0, 1e-10);

    study.drive.as_mut().unwrap().cog_side = TangentSide::Left;
    let crossed = study.pose(0.0).unwrap().drive.unwrap();
    close(crossed.length_mm, (16.0_f64 - 0.16).sqrt(), 1e-10);
    study.drive.as_mut().unwrap().cog_side = TangentSide::Right;

    let mut idler = Idler {
        centre: attach(Body::Frame, -2.0, 2.0),
        radius_mm: 0.2,
        side: TangentSide::Right,
    };
    study.drive.as_mut().unwrap().idler = Some(idler);
    let routed = study.solve(2).unwrap();
    let top = routed.poses[0].drive.as_ref().unwrap();
    let last = routed.poses[1].drive.as_ref().unwrap();
    close(top.idler_wrap_deg.unwrap(), 90.0, 1e-10);
    close(top.length_mm, 2.0 * 8.0_f64.sqrt() + 0.2 * PI / 2.0, 1e-10);
    close(
        last.growth_mm.unwrap(),
        last.length_mm - top.length_mm,
        1e-10,
    );
    same_point(routed.poses[1].axle, single_pivot().pose(1.0).unwrap().axle);

    idler.centre.body = Body::Driver;
    study.drive.as_mut().unwrap().idler = Some(idler);
    let moving = study.pose(1.0).unwrap().drive.unwrap();
    same_point(
        moving.idler_centre.unwrap(),
        point(1.0 - 3.0_f64.sqrt(), 1.0 + 3.0_f64.sqrt()),
    );
    close(moving.growth_mm.unwrap(), 0.0, 1e-10);

    study.drive.as_mut().unwrap().ring_radius_mm = 4.0;
    let blocked = study.pose(1.0).unwrap();
    assert!(blocked.drive.is_none());
    assert!(blocked
        .diagnostics
        .contains(&Diagnostic::OverlappingPitchCircles));
}

#[test]
fn literature_layouts_match_independent_constraint_solution() {
    // Reference outputs use the Aalborg §6.1 closure constraints, solved for
    // coupler and rocker angles by Newton iteration. Leverage is estimated
    // independently with centred differences of the two resulting readings.
    // The fixtures use declared geometry and analytical predictions.
    let horst = (
        include_str!("fixtures/horst_four_bar.json"),
        [
            [
                -419.44582279,
                52.78802835,
                344.70943753,
                370.42367768,
                -39.23448670,
                5.22746830,
            ],
            [
                -409.55413933,
                106.00872747,
                329.58623504,
                54.89997138,
                -13.22704897,
                2.60080238,
            ],
        ],
    );
    let twin_link = (
        include_str!("fixtures/twin_short_link.json"),
        [
            [
                -444.48117215,
                29.08214081,
                170.94341784,
                154.22679331,
                106.43702731,
                5.77965532,
            ],
            [
                -447.36025775,
                59.74862398,
                166.73177848,
                112.42383830,
                92.82841862,
                9.17669048,
            ],
        ],
    );
    for (source, expected) in [horst, twin_link] {
        let study: Study = serde_json::from_str(source).unwrap();
        let sweep = study.solve(3).unwrap();
        for (pose, expected) in sweep.poses[1..].iter().zip(expected) {
            let centre = finite_centre(pose);
            let actual = [
                pose.axle.x,
                pose.axle.z,
                pose.shock_length_mm,
                centre.x,
                centre.z,
                pose.leverage_ratio.unwrap(),
            ];
            for (actual, expected) in actual.into_iter().zip(expected) {
                close(actual, expected, 1e-5);
            }
        }
        for pair in study.solve(101).unwrap().poses.windows(2) {
            assert!(pair[0].axle.z < pair[1].axle.z);
        }
    }
}

#[test]
fn high_pivot_routing_preserves_axle_path_and_changes_chain_growth() {
    let mut study = Study {
        layout: Layout::SinglePivot {
            a: point(0.0, 160.0),
        },
        axle: attach(Body::Driver, -450.0, 25.0),
        shock_eyes: [
            attach(Body::Frame, 15.0, 340.0),
            attach(Body::Driver, -120.0, 88.0),
        ],
        end_angle_deg: -16.0,
        drive: Some(Drive {
            ring_radius_mm: 64.0,
            cog_radius_mm: 31.0,
            ring_side: TangentSide::Right,
            cog_side: TangentSide::Right,
            idler: None,
        }),
        ..single_pivot()
    };
    let direct = study.pose(1.0).unwrap();
    study.drive.as_mut().unwrap().idler = Some(Idler {
        centre: attach(Body::Frame, -65.0, 155.0),
        radius_mm: 31.0,
        side: TangentSide::Right,
    });
    let via_idler = study.pose(1.0).unwrap();
    same_point(direct.axle, via_idler.axle);
    same_point(finite_centre(&direct), point(0.0, 160.0));
    assert!(direct.axle_shift_mm.x < 0.0 && direct.axle_shift_mm.z > 0.0);
    let direct_growth = direct.drive.unwrap().growth_mm.unwrap();
    let routed_growth = via_idler.drive.unwrap().growth_mm.unwrap();
    assert!(
        direct_growth - routed_growth > 15.0,
        "{direct_growth} vs {routed_growth}"
    );
}
