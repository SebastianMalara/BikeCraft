use bikecraft_cad::{
    mesh::{tessellate, tessellate_body, write_obj, BodyMesh},
    Bounds, Plan,
};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
struct Measurement {
    id: String,
    bbox_mm: Bounds,
    volume_mm3: f64,
}

fn cases() -> impl Iterator<Item = (String, Plan, Vec<Measurement>)> {
    let reference: BTreeMap<String, Vec<Measurement>> =
        serde_json::from_str(include_str!("ocp_preview_reference.json")).unwrap();
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bikecraft-host/tests/fixtures/cad");
    assert_eq!(reference.len(), 11);
    reference
        .into_iter()
        .map(move |(case, measurements)| {
            let input = std::fs::read(files.join(format!("{case}.plan.json"))).unwrap();
            let plan: Plan = serde_json::from_slice(&input).unwrap();
            (case, plan, measurements)
        })
        .chain(std::iter::once((
            "albarda-m".into(),
            serde_json::from_str(include_str!("fixtures/albarda-m.plan.json")).unwrap(),
            serde_json::from_str(include_str!("fixtures/albarda-m.ocp.json")).unwrap(),
        )))
}

fn check_mesh(mesh: &BodyMesh) -> Result<(Bounds, f64), String> {
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    let mut position_ids = BTreeMap::new();
    let welded: Vec<_> = mesh
        .vertices
        .iter()
        .map(|&[x, y, z, nx, ny, nz]| {
            assert!(((nx * nx + ny * ny + nz * nz) - 1.).abs() < 1e-6);
            for (i, p) in [x, y, z].into_iter().map(f64::from).enumerate() {
                bounds[0][i] = bounds[0][i].min(p);
                bounds[1][i] = bounds[1][i].max(p);
            }
            let next = position_ids.len();
            *position_ids
                .entry([x, y, z].map(|p| if p == 0. { 0 } else { p.to_bits() }))
                .or_insert(next)
        })
        .collect();
    let origin: [f64; 3] = std::array::from_fn(|i| f64::from(mesh.vertices[0][i]));
    let mut edges = BTreeMap::<_, (usize, i32)>::new();
    let mut volume = 0.;
    assert_eq!(mesh.indices.len() % 3, 0);
    for face in mesh.indices.chunks_exact(3) {
        let ids = [face[0], face[1], face[2]].map(|id| id as usize);
        let [a, b, c] = ids.map(|id| welded[id]);
        assert!(a != b && b != c && c != a, "{}: degenerate face", mesh.id);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let (count, signed) = edges.entry((from.min(to), from.max(to))).or_default();
            *count += 1;
            *signed += if from < to { 1 } else { -1 };
        }
        let [a, b, c]: [[f64; 3]; 3] =
            ids.map(|id| std::array::from_fn(|i| f64::from(mesh.vertices[id][i]) - origin[i]));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.;
    }
    let unmatched = edges.values().filter(|&&edge| edge != (2, 0)).count();
    if unmatched != 0 {
        return Err(format!(
            "{unmatched} edges lack an oppositely wound partner"
        ));
    }
    Ok((bounds, volume))
}

#[test]
fn preview_matches_every_ocp_solid() {
    let (mut worst_bounds, mut worst_volume, mut count) = (0_f64, 0_f64, 0);
    let mut failures = Vec::new();
    for (case, plan, expected) in cases() {
        assert_eq!(plan.bodies.len(), expected.len(), "{case}");
        let (mut case_bounds, mut case_volume, mut triangles) = (0_f64, 0_f64, 0);
        for (body, expected) in plan.bodies.iter().zip(expected) {
            assert_eq!(body.name, expected.id);
            let actual = tessellate_body(body).and_then(|mesh| {
                triangles += mesh.indices.len() / 3;
                check_mesh(&mesh)
            });
            let (bounds, volume) = match actual {
                Ok(measured) => measured,
                Err(error) => {
                    failures.push(format!("{case}/{}: {error}", body.name));
                    continue;
                }
            };
            let bbox_error = bounds
                .iter()
                .flatten()
                .zip(expected.bbox_mm.iter().flatten())
                .map(|(a, b)| (a - b).abs())
                .fold(0., f64::max);
            let volume_error = (volume / expected.volume_mm3 - 1.).abs();
            if bbox_error > 0.5 || volume_error > 0.01 {
                failures.push(format!(
                    "{case}/{}: bounds {bbox_error:.5} mm, volume {:.5}% ({volume:.3} / {:.3})",
                    body.name,
                    100. * volume_error,
                    expected.volume_mm3
                ));
            }
            case_bounds = case_bounds.max(bbox_error);
            case_volume = case_volume.max(volume_error);
            count += 1;
        }
        if case == "albarda-m" {
            assert!(triangles < 50_000, "{case}: {triangles} triangles");
            eprintln!("{case}: {triangles} triangles, maximum bounds delta {case_bounds:.5} mm, maximum volume delta {:.5}%", 100. * case_volume);
        }
        worst_bounds = worst_bounds.max(case_bounds);
        worst_volume = worst_volume.max(case_volume);
    }
    eprintln!("{count} closed solids, maximum bounds delta {worst_bounds:.5} mm, maximum volume delta {:.5}%", 100. * worst_volume);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(count, 117);
}

#[test]
fn obj_preserves_body_objects_faces_and_welded_positions() {
    let (_, plan, _) = cases().find(|(name, _, _)| name == "albarda-m").unwrap();
    let mesh = tessellate(&plan).unwrap();
    let mut bytes = Vec::new();
    write_obj(&mesh, &mut bytes).unwrap();
    let obj = std::str::from_utf8(&bytes).unwrap();
    let (mut positions, mut normals, mut faces) = (0, 0, 0);
    let mut objects = Vec::new();
    let mut previous_positions = 0;
    let mut previous_normals = 0;
    for line in obj.lines() {
        if let Some(id) = line.strip_prefix("o ") {
            objects.push(id);
            previous_positions = positions;
            previous_normals = normals;
        } else if line.starts_with("v ") {
            positions += 1;
        } else if line.starts_with("vn ") {
            normals += 1;
        } else if let Some(face) = line.strip_prefix("f ") {
            let corners: Vec<_> = face.split_whitespace().collect();
            assert_eq!(corners.len(), 3);
            for corner in corners {
                let (p, n) = corner.split_once("//").unwrap();
                assert!((previous_positions + 1..=positions).contains(&p.parse().unwrap()));
                assert!((previous_normals + 1..=normals).contains(&n.parse().unwrap()));
            }
            faces += 1;
        }
    }
    assert_eq!(
        objects,
        mesh.bodies
            .iter()
            .map(|b| b.id.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        faces,
        mesh.bodies
            .iter()
            .map(|b| b.indices.len() / 3)
            .sum::<usize>()
    );
    assert!(
        positions < normals,
        "OBJ should share positions across normal seams"
    );
}

#[test]
#[cfg(not(debug_assertions))]
fn preview_tube_timing() {
    use bikecraft_cad::Shape;
    use std::{hint::black_box, time::Instant};

    let mut times = Vec::new();
    for (_, plan, _) in cases() {
        for body in plan.bodies.iter().filter(|b| {
            !matches!(
                b.shape,
                Shape::DropoutPlate { .. } | Shape::MountingPlate { .. } | Shape::OpenBucket { .. }
            )
        }) {
            // Warm up the allocator and take the best of three independent batches
            // to limit the effect of scheduling interruptions on the build host.
            black_box(tessellate_body(body).unwrap());
            let fastest_ms = (0..3)
                .map(|_| {
                    let start = Instant::now();
                    for _ in 0..30 {
                        black_box(tessellate_body(black_box(body)).unwrap());
                    }
                    start.elapsed().as_secs_f64() * 1_000. / 30.
                })
                .fold(f64::INFINITY, f64::min);
            assert!(fastest_ms < 2., "{} took {fastest_ms:.3} ms", body.name);
            times.push(fastest_ms);
        }
    }
    times.sort_by(f64::total_cmp);
    eprintln!(
        "{} tubes/shells: {:.4} ms median, {:.4} ms slowest",
        times.len(),
        times[times.len() / 2],
        times.last().unwrap()
    );
}

/// #265: the preview cuts a fitted tube's end where each generator enters the
/// cutter. A Ø20 × 2 tube along x butts a Ø40 cylinder along z at the origin:
/// the side generators (y = ±10) start at √300 mm, and the solid stays closed
/// with the stock's volume less the part inside the cylinder.
#[test]
fn fitted_tube_preview_shows_the_end_cut() {
    use bikecraft_cad::{Body, EndCut, Shape};
    let mut body = Body::new(
        "tube",
        Shape::FittedTube {
            start: [0., 0., 0.],
            end: [100., 0., 0.],
            profile: vec![[0., 10.], [100., 10.], [100., 8.], [0., 8.]],
            cuts: vec![EndCut {
                start_mm: [0., 0., -40.],
                end_mm: [0., 0., 40.],
                outside_diameters_mm: [40., 40.],
                evidence: Default::default(),
            }],
            volume_mm3: 0.,
            bbox_mm: [[0.; 3]; 2],
        },
    );
    let (bounds, volume) = check_mesh(&tessellate_body(&body).unwrap()).unwrap();
    assert!((bounds[0][0] - 300_f64.sqrt()).abs() < 1e-4, "{bounds:?}");
    assert!((bounds[1][0] - 100.).abs() < 1e-4, "{bounds:?}");
    // Inside the cylinder: x < √(400 − y²) over the annulus 8 ≤ r ≤ 10.
    let (rings, turns) = (200, 2000);
    let mut removed = 0.;
    for i in 0..rings {
        let r = 8. + 2. * (i as f64 + 0.5) / rings as f64;
        for j in 0..turns {
            let y = r * (std::f64::consts::TAU * (j as f64 + 0.5) / turns as f64).cos();
            removed += (400. - y * y).sqrt() * r;
        }
    }
    removed *= 2. / rings as f64 * std::f64::consts::TAU / turns as f64;
    let expected = std::f64::consts::PI * (100. - 64.) * 100. - removed;
    assert!(
        (volume / expected - 1.).abs() < 0.005,
        "{volume} vs {expected}"
    );

    // A cut crosses the first wall transition of a tapered tube.
    if let Shape::FittedTube { profile, .. } = &mut body.shape {
        *profile = vec![[0., 10.], [100., 12.], [100., 10.], [19., 8.5], [0., 8.]];
    }
    let (bounds, _) = check_mesh(&tessellate_body(&body).unwrap()).unwrap();
    assert_eq!(bounds[1], [100., 12., 12.]);
}

#[test]
fn wall_cuts_leave_a_closed_mesh_and_an_intact_opposite_wall() {
    use bikecraft_cad::{Body, Shape, WallHole};
    let base = Shape::BbShell {
        width: 68.,
        diameter: 40.,
        bore: 36.,
    };
    let stock = tessellate_body(&Body::new("shell", base.clone())).unwrap();
    let (_, volume) = check_mesh(&stock).unwrap();
    let mut holes = Vec::new();
    for (station, length) in [(-12., 4.), (12., 10.)] {
        let mut hole = WallHole {
            id: format!("port-{station}"),
            center_mm: [0., station, 20.],
            axis: [0., 0., 1.],
            normal: [0., 0., 1.],
            long_axis: [0., 1., 0.],
            length_mm: length,
            width_mm: 4.,
            end_radius_mm: 2.,
            depth_mm: 0.,
        };
        let (thickness, depth) = hole.wall_span(&base).unwrap();
        assert!((thickness - 2.).abs() < 1e-6);
        assert!(depth > 2. && depth < 38.);
        hole.depth_mm = depth;
        holes.push(hole);
    }
    let expected = holes.iter().map(|h| h.area() * 2.).sum::<f64>();
    let body = Body::new(
        "shell",
        Shape::Drilled {
            base: Box::new(base),
            holes,
        },
    );
    let mesh = tessellate_body(&body).unwrap();
    let (_, remaining) = check_mesh(&mesh).unwrap();
    assert!(((volume - remaining) / expected - 1.).abs() < 0.01);
}

#[test]
fn a_prism_is_closed_and_outward_for_either_winding_and_extrusion_side() {
    use bikecraft_cad::{Body, Shape};
    let square = vec![[40., 100.], [140., 100.], [140., 200.], [40., 200.]];
    let reversed: Vec<_> = square.iter().rev().copied().collect();
    for outline in [square, reversed] {
        for z_axis in [[0., 0., 1.], [0., 0., -1.]] {
            let body = Body::new(
                "prism",
                Shape::Prism {
                    origin_mm: [0., 0., 0.],
                    x_axis: [1., 0., 0.],
                    y_axis: [0., 1., 0.],
                    z_axis,
                    outline_mm: outline.clone(),
                    height_mm: 20.,
                },
            );
            let mesh = tessellate_body(&body).unwrap();
            let (bounds, volume) = check_mesh(&mesh).unwrap();
            assert!((volume - 100. * 100. * 20.).abs() < 1e-3, "{volume}");
            assert_eq!(bounds[0][..2], [40., 100.]);
            // Every triangle faces away from the prism's centre.
            let centre = [90., 150., z_axis[2] * 10.];
            for face in mesh.indices.chunks_exact(3) {
                let p = |i: usize| {
                    std::array::from_fn::<f64, 3, _>(|k| f64::from(mesh.vertices[face[i] as usize][k]))
                };
                let (a, b, c) = (p(0), p(1), p(2));
                let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let out = (0..3).map(|k| normal[k] * (a[k] - centre[k])).sum::<f64>();
                assert!(out > 0., "an inward triangle");
            }
        }
    }
}

#[test]
fn a_solid_loft_is_closed_and_outward_in_either_section_order() {
    use bikecraft_cad::{solid_loft_bounds, solid_loft_volume, Body, EllipseSection, Shape};
    let along: Vec<_> = (0..5)
        .map(|i| EllipseSection {
            origin_mm: [10. * f64::from(i), 0., 5.],
            axis_u: [0., 1., 0.],
            axis_v: [0., 0., 1.],
            a: 20. - 2. * f64::from(i),
            b: 10. - f64::from(i),
        })
        .collect();
    let against: Vec<_> = along.iter().rev().cloned().collect();
    for sections in [along, against] {
        let expected = solid_loft_volume(&sections).unwrap();
        let bounds = solid_loft_bounds(&sections);
        let body = Body::new("loft", Shape::SolidLoft { sections });
        let mesh = tessellate_body(&body).unwrap();
        let (found, volume) = check_mesh(&mesh).unwrap();
        // The 48-point rings sit inside the ellipses: under 1 % of the volume.
        assert!((volume / expected - 1.).abs() < 1e-2, "{volume} against {expected}");
        for axis in 0..3 {
            assert!((found[0][axis] - bounds[0][axis]).abs() < 0.5 && (found[1][axis] - bounds[1][axis]).abs() < 0.5);
        }
        let centre = [20., 0., 5.];
        for face in mesh.indices.chunks_exact(3) {
            let p = |i: usize| std::array::from_fn::<f64, 3, _>(|k| f64::from(mesh.vertices[face[i] as usize][k]));
            let (a, b, c) = (p(0), p(1), p(2));
            let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
            let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let out = (0..3).map(|k| normal[k] * (a[k] - centre[k])).sum::<f64>();
            assert!(out > 0., "an inward triangle");
        }
    }
}

#[test]
fn a_swept_revolution_is_closed_and_outward_for_either_profile_winding() {
    use bikecraft_cad::{Body, Shape};
    // A 2 x 10 mm rectangle at radius 100 to 110 mm, swept 90 degrees about -y.
    let profile = vec![[-5., 100.], [5., 100.], [5., 110.], [-5., 110.]];
    let reversed: Vec<_> = profile.iter().rev().copied().collect();
    for profile in [profile, reversed] {
        let body = Body::new(
            "fender",
            Shape::SweptRevolution {
                start_mm: [0., 0., 0.],
                axis: [0., -1., 0.],
                radial: [1., 0., 0.],
                profile,
                sweep_deg: 90.,
            },
        );
        let mesh = tessellate_body(&body).unwrap();
        let (bounds, volume) = check_mesh(&mesh).unwrap();
        // Pappus: the area times the sweep at the centroid radius of 105 mm.
        let expected = 10. * 10. * 105. * std::f64::consts::FRAC_PI_2;
        assert!((volume / expected - 1.).abs() < 5e-3, "{volume} against {expected}");
        // From +x towards +z: the arc stays in x >= 0 and z >= 0.
        assert!(bounds[0][0] > -1e-6 && bounds[0][2] > -1e-6, "{bounds:?}");
        assert!((bounds[1][0] - 110.).abs() < 1e-6 && (bounds[1][2] - 110.).abs() < 1e-3);
        // The directed edges pair up (`check_mesh`), so one outward wall makes every face
        // outward. Each triangle faces away from the core of the arc, the circle of radius
        // 105 mm at the angle of its centroid (the end caps lie in the core's own plane).
        for face in mesh.indices.chunks_exact(3) {
            let p = |i: usize| std::array::from_fn::<f64, 3, _>(|k| f64::from(mesh.vertices[face[i] as usize][k]));
            let (a, b, c) = (p(0), p(1), p(2));
            let g: [f64; 3] = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.);
            let angle = g[2].atan2(g[0]).clamp(0., std::f64::consts::FRAC_PI_2);
            let core = [105. * angle.cos(), 0., 105. * angle.sin()];
            let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
            let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let out = (0..3).map(|k| normal[k] * (g[k] - core[k])).sum::<f64>();
            assert!(out > -1e-6, "an inward triangle");
        }
    }
}
