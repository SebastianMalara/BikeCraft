//! Kernel steps of the STEP tasks in `bikecraft-host::cad_tasks` (#365): read
//! supplied solids, place them, measure overlap and distance, split a tube at a
//! plane and measure its section, write named STEP and reopen it.

use super::{kernel_error, write_named, Result, OPTIONS, STEP_EXCHANGE};
use crate::{Bounds, Vector};
use cadrum::{Boolean, DMat3, DQuat, DVec3, SurfaceKind, Tessellation};

pub use cadrum::Solid;

/// The solids of a STEP file, in file order, read in millimetres.
pub fn read(step: &[u8]) -> Result<Vec<Solid>> {
    let _exchange = STEP_EXCHANGE
        .lock()
        .map_err(|_| "STEP exchange lock is poisoned")?;
    Solid::read_step(&mut &step[..], OPTIONS).map_err(kernel_error("read STEP"))
}

/// STEP text of `bodies` with their names, and the solids read back from it.
pub fn write(bodies: &[(&str, &Solid)]) -> Result<(String, Vec<Solid>)> {
    write_named(bodies.iter().map(|b| b.1), bodies.iter().map(|b| b.0), &[])
}

/// Whether `solid` is a valid solid with only closed shells. [read] keeps the
/// STEP reader's recovery of loose faces, which wraps even an open sewn shell in a
/// solid, so a count of solids does not show closure.
pub fn is_closed(solid: &Solid) -> bool {
    solid.is_closed().unwrap_or(false)
}

/// Kernel volume (mm³) and bounds.
pub fn measure(solid: &Solid) -> (f64, Bounds) {
    (solid.volume(), solid.bounding_box().map(|p| p.to_array()))
}

/// The orthonormality error a placement may carry: the tolerance of the datum and
/// core placement contract (`AXIS_TOLERANCE`), so a basis they accept can be corrected.
pub const BASIS_TOLERANCE: f64 = 1e-6;

fn rotation_of(matrix: &[f64; 12]) -> DMat3 {
    let row = |i: usize| DVec3::new(matrix[4 * i], matrix[4 * i + 1], matrix[4 * i + 2]);
    DMat3::from_cols(row(0), row(1), row(2)).transpose()
}

/// `matrix` (row-major 3×4, rotation rows then translation) with a rotation basis
/// off by up to [BASIS_TOLERANCE] (rounded axes, judged as the core does by `R·Rᵀ`)
/// replaced by a corrected rotation: the quaternion of the matrix, normalised. The
/// translation is unchanged, so the caller must recompute it for the corrected
/// rotation if a point has to land exactly. An exact basis comes back unchanged.
pub fn correct_rotation(matrix: &[f64; 12]) -> Result<[f64; 12]> {
    let rotation = rotation_of(matrix);
    let off = (rotation * rotation.transpose() - DMat3::IDENTITY)
        .to_cols_array()
        .iter()
        .fold((rotation.determinant() - 1.).abs(), |m, v| m.max(v.abs()));
    // `f64::max` skips NaN, so check every entry is finite as well.
    if !matrix.iter().all(|v| v.is_finite()) || off > BASIS_TOLERANCE {
        return Err("placement is not a rigid right-handed transform".into());
    }
    let mut corrected = *matrix;
    if off > 1e-12 {
        let rotation = DMat3::from_quat(DQuat::from_mat3(&rotation).normalize());
        for i in 0..3 {
            let row = rotation.transpose().col(i);
            corrected[4 * i..4 * i + 3].copy_from_slice(&row.to_array());
        }
    }
    Ok(corrected)
}

/// `solid` moved by a rigid row-major 3×4 matrix (rotation rows, then translation).
/// The rotation must be exact; pass a rounded one through [correct_rotation] first.
pub fn place(solid: Solid, matrix: &[f64; 12]) -> Result<Solid> {
    let rotation = rotation_of(matrix);
    let translation = DVec3::new(matrix[3], matrix[7], matrix[11]);
    let identity = (rotation.transpose() * rotation - DMat3::IDENTITY)
        .to_cols_array()
        .iter()
        .all(|v| v.abs() < 1e-9);
    if !identity || (rotation.determinant() - 1.).abs() > 1e-9 || !translation.is_finite() {
        return Err("placement is not a rigid right-handed transform".into());
    }
    let center = rotation * solid.center() + translation;
    let (axis, angle) = DQuat::from_mat3(&rotation).to_axis_angle();
    let rotated = if angle.abs() < 1e-15 {
        solid
    } else {
        solid.rotate(DVec3::ZERO, axis, angle)
    };
    let placed = rotated.translate(translation);
    // The kernel's own centre of mass must land where the matrix sends it.
    if placed.center().distance(center) > 1e-6 * (1. + center.length()) {
        return Err("the kernel did not apply the placement".into());
    }
    Ok(placed)
}

/// The smallest and largest length or radius (mm) a primitive is built from. OCCT
/// raises a C++ exception for a degenerate one (its direction vector underflows
/// below ~1e-154), and an exception cannot cross the infallible FFI constructors.
pub const MIN_PRIMITIVE_MM: f64 = 1e-6;
pub const MAX_PRIMITIVE_MM: f64 = 1e6;

pub(super) fn primitive_size(name: &str, value: f64) -> Result<f64> {
    if value.is_finite() && (MIN_PRIMITIVE_MM..=MAX_PRIMITIVE_MM).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name} {value} mm is outside the {MIN_PRIMITIVE_MM} to {MAX_PRIMITIVE_MM} mm the kernel builds"
        ))
    }
}

fn primitive_point(name: &str, point: Vector) -> Result<Vector> {
    point
        .iter()
        .all(|v| v.abs() <= MAX_PRIMITIVE_MM)
        .then_some(point)
        .ok_or_else(|| format!("{name} {point:?} is outside the kernel's range"))
}

/// `axis` as a vector, if its components are finite and it has unit length. A NaN
/// compares false with everything, so finiteness must be checked on its own.
fn unit_axis(name: &str, axis: Vector) -> Result<DVec3> {
    let vector = DVec3::from(axis);
    if vector.is_finite() && (vector.length() - 1.).abs() <= 1e-6 {
        Ok(vector)
    } else {
        Err(format!("{name} {axis:?} is not a unit vector"))
    }
}

/// A finite cylinder from `start` along unit `axis`. A size the kernel cannot
/// build is an error, never a kernel exception.
pub fn cylinder(start: Vector, axis: Vector, length: f64, radius: f64) -> Result<Solid> {
    let (length, radius) = (
        primitive_size("cylinder length", length)?,
        primitive_size("cylinder radius", radius)?,
    );
    let start = primitive_point("cylinder start", start)?;
    unit_axis("cylinder axis", axis)?;
    Ok(Solid::cylinder(radius, DVec3::from(axis) * length).translate(start.into()))
}

pub fn sphere(center: Vector, radius: f64) -> Result<Solid> {
    let radius = primitive_size("sphere radius", radius)?;
    let center = primitive_point("sphere centre", center)?;
    Ok(Solid::sphere(radius).translate(center.into()))
}

/// The common volume of two solids (mm³) and, when they do not overlap, the
/// exact minimum distance between them (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clearance {
    pub overlap_mm3: f64,
    pub distance_mm: Option<f64>,
}

/// Overlaps below this volume (mm³) count as contact, as SolidCraft's `min_volume`.
pub const MIN_OVERLAP_MM3: f64 = 1e-6;

pub fn clearance(a: &Solid, b: &Solid) -> Result<Clearance> {
    let common = (Boolean::from(a) * b)
        .build_vec()
        .map_err(kernel_error("intersect"))?;
    let overlap_mm3 = common.iter().map(Solid::volume).sum::<f64>();
    let distance_mm = if overlap_mm3 > MIN_OVERLAP_MM3 {
        None
    } else {
        Some(a.distance(b).map_err(kernel_error("distance"))?)
    };
    Ok(Clearance {
        overlap_mm3,
        distance_mm,
    })
}

/// The pieces of `solid` behind and ahead of the plane through `origin` with `normal`.
pub fn split(solid: &Solid, origin: Vector, normal: Vector) -> Result<[Vec<Solid>; 2]> {
    let normal = unit_axis("split normal", normal)?;
    let origin = DVec3::from(primitive_point("split origin", origin)?);
    let half = Solid::half_space(origin, normal);
    let mut pieces = (Boolean::from(solid) * &half)
        .build_vec()
        .map_err(kernel_error("split"))?;
    pieces.extend(
        (Boolean::from(solid) - &half)
            .build_vec()
            .map_err(kernel_error("split"))?,
    );
    let (ahead, behind) = pieces
        .into_iter()
        .partition(|piece| (piece.center() - origin).dot(normal) > 0.);
    Ok([behind, ahead])
}

/// A planar face of a solid: area, centroid and the radii of its edge points
/// around a centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Annulus {
    pub area_mm2: f64,
    pub centroid_mm: Vector,
    pub inner_radius_mm: f64,
    pub outer_radius_mm: f64,
    /// The largest distance of an edge point from the nearer of the two radii.
    pub off_circle_mm: f64,
    /// The largest distance of an edge point from the section plane.
    pub off_plane_mm: f64,
}

/// The planar faces of `solid` normal to `axis` whose centroid is within
/// `tolerance` of `center`, with their edge radii about `center`.
pub fn section_faces(solid: &Solid, center: Vector, axis: Vector, tolerance: f64) -> Vec<Annulus> {
    let (center, axis) = (DVec3::from(center), DVec3::from(axis));
    let sampling = Tessellation {
        deflection_linear: tolerance / 10.,
        deflection_angular: 0.05,
        relative_linear: false,
    };
    solid
        .iter_face()
        .filter(|face| {
            face.surface().is_some_and(|surface| {
                matches!(surface.kind, SurfaceKind::Plane)
                    && surface.axis_z.dot(axis).abs() > 1. - 1e-6
            }) && face.center().distance(center) <= tolerance
                && face.area() > 0.
        })
        .map(|face| {
            let points: Vec<DVec3> = face
                .iter_edge()
                .flat_map(|edge| {
                    let mut points = edge.approximation_segments(sampling);
                    points.extend([edge.start_point(), edge.end_point()]);
                    points
                })
                .collect();
            let radius = |p: &DVec3| (*p - center).length();
            let inner = points.iter().map(radius).fold(f64::INFINITY, f64::min);
            let outer = points.iter().map(radius).fold(0., f64::max);
            Annulus {
                area_mm2: face.area(),
                centroid_mm: face.center().to_array(),
                inner_radius_mm: inner,
                outer_radius_mm: outer,
                off_circle_mm: points
                    .iter()
                    .map(|p| (radius(p) - inner).abs().min((radius(p) - outer).abs()))
                    .fold(0., f64::max),
                off_plane_mm: points
                    .iter()
                    .map(|p| (*p - center).dot(axis).abs())
                    .fold(0., f64::max),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_moves_an_asymmetric_solid_as_the_matrix_says() {
        // A 10 × 20 × 30 box at the origin; rotate +90° about z and move.
        let solid = Solid::cube(DVec3::ZERO, DVec3::new(10., 20., 30.));
        let matrix = [0., -1., 0., 100., 1., 0., 0., 50., 0., 0., 1., -5.];
        let placed = place(solid, &matrix).unwrap();
        let [low, high] = measure(&placed).1;
        let want = [[80., 50., -5.], [100., 60., 25.]];
        for (a, b) in low.iter().chain(&high).zip(want.iter().flatten()) {
            assert!((a - b).abs() < 1e-6, "{low:?} {high:?}");
        }
        let mirror = [-1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        assert!(place(Solid::sphere(1.), &mirror).is_err());
    }

    #[test]
    fn a_rounded_basis_is_corrected_to_an_exact_rotation() {
        // The datum contract accepts axes off by 1e-6; the corrected rotation is exact
        // and the translation is left to the caller.
        let matrix = [1.0000002, 0., 0., 5., 0., 1., 0., 6., 0., 0., 1., 7.];
        let applied = correct_rotation(&matrix).unwrap();
        assert_ne!(applied, matrix);
        let rows: Vec<DVec3> = (0..3)
            .map(|i| DVec3::new(applied[4 * i], applied[4 * i + 1], applied[4 * i + 2]))
            .collect();
        for (i, a) in rows.iter().enumerate() {
            for (j, b) in rows.iter().enumerate() {
                assert!((a.dot(*b) - f64::from(u8::from(i == j))).abs() < 1e-12);
            }
        }
        assert_eq!([applied[3], applied[7], applied[11]], [5., 6., 7.]);
        // An exact basis is returned as it is; the corrected one can be placed.
        let exact = [0., -1., 0., 1., 1., 0., 0., 2., 0., 0., 1., 3.];
        assert_eq!(correct_rotation(&exact).unwrap(), exact);
        let solid = Solid::cube(DVec3::ZERO, DVec3::new(10., 20., 30.));
        assert!(place(solid, &applied).is_ok());
        // Beyond the contract's tolerance it is still refused.
        let skewed = [1.00001, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        assert!(correct_rotation(&skewed).is_err());
        let nan = [f64::NAN, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        assert!(correct_rotation(&nan).is_err());
    }

    #[test]
    fn a_primitive_the_kernel_cannot_build_is_refused_before_it_is_made() {
        // 1e-200 mm underflows OCCT's direction vector: a C++ exception that would
        // abort the process if it reached the infallible FFI constructor.
        let axis = [0., 0., 1.];
        for (length, radius) in [
            (1e-200, 1.),
            (1., 1e-200),
            (0., 1.),
            (f64::NAN, 1.),
            (1e300, 1.),
        ] {
            assert!(
                cylinder([0.; 3], axis, length, radius).is_err(),
                "{length} {radius}"
            );
        }
        assert!(cylinder([0.; 3], [0., 0., 1e-200], 1., 1.).is_err());
        // NaN compares false with everything: it must not pass the unit-axis check.
        assert!(cylinder([0.; 3], [f64::NAN, 0., 1.], 1., 1.).is_err());
        assert!(cylinder([0.; 3], [0., f64::INFINITY, 0.], 1., 1.).is_err());
        let block = Solid::cube(DVec3::ZERO, DVec3::ONE);
        assert!(split(&block, [0.5; 3], [f64::NAN, 0., 1.]).is_err());
        assert!(split(&block, [0.5; 3], [0., 0., 1e-200]).is_err());
        assert!(split(&block, [f64::NAN, 0., 0.], [0., 0., 1.]).is_err());
        assert!(split(&block, [0.5; 3], [0., 0., 1.]).is_ok());
        assert!(cylinder([f64::INFINITY, 0., 0.], axis, 1., 1.).is_err());
        assert!(sphere([0.; 3], 1e-200).is_err() && sphere([1e300, 0., 0.], 1.).is_err());
        assert!(cylinder([0.; 3], axis, 1e-3, 1e-3).is_ok());
    }

    /// The STEP of a cube whose closed shell lacks its last face.
    fn open_cube_step() -> String {
        let (step, _) = write(&[("cube", &Solid::cube(DVec3::ZERO, DVec3::ONE))]).unwrap();
        let faces = step.find("CLOSED_SHELL(").unwrap();
        let end = faces + step[faces..].find("));").unwrap();
        let last = faces + step[faces..end].rfind(",#").unwrap();
        format!("{}{}", &step[..last], &step[end..])
    }

    #[test]
    fn an_open_shell_is_read_as_a_solid_but_is_not_closed() {
        let cube = Solid::cube(DVec3::ZERO, DVec3::ONE);
        assert!(is_closed(&cube));
        let open = read(open_cube_step().as_bytes()).unwrap();
        // The reader wraps the open shell in a solid with a measurable volume and box.
        let [solid] = &open[..] else {
            panic!("{} solids", open.len());
        };
        assert!(measure(solid).0 > 0.5);
        assert!(!is_closed(solid));
    }

    #[test]
    fn clearance_reports_overlap_volume_or_exact_distance() {
        let block = Solid::cube(DVec3::ZERO, DVec3::new(10., 10., 10.));
        let inside = sphere([5., 5., 10.], 2.).unwrap();
        let hit = clearance(&block, &inside).unwrap();
        let half = 2. / 3. * std::f64::consts::PI * 8.;
        assert!((hit.overlap_mm3 - half).abs() < 1e-6 && hit.distance_mm.is_none());
        let apart = clearance(
            &block,
            &cylinder([5., 5., 13.], [0., 0., 1.], 4., 1.).unwrap(),
        )
        .unwrap();
        assert_eq!(apart.overlap_mm3, 0.);
        assert!((apart.distance_mm.unwrap() - 3.).abs() < 1e-9);
    }

    #[test]
    fn a_tube_splits_into_two_pieces_with_an_annular_section() {
        let outer = cylinder([0., 0., 0.], [1., 0., 0.], 100., 10.).unwrap();
        let bore = cylinder([-1., 0., 0.], [1., 0., 0.], 102., 8.).unwrap();
        let tube = (Boolean::from(&outer) - &bore).build().unwrap();
        let [behind, ahead] = split(&tube, [30., 0., 0.], [1., 0., 0.]).unwrap();
        assert_eq!((behind.len(), ahead.len()), (1, 1));
        let ring = std::f64::consts::PI * (100. - 64.);
        assert!((behind[0].volume() - 30. * ring).abs() < 1e-6);
        for piece in [&behind[0], &ahead[0]] {
            assert!(is_closed(piece));
            let [face] = section_faces(piece, [30., 0., 0.], [1., 0., 0.], 1e-3)[..] else {
                panic!("one section face");
            };
            assert!((face.area_mm2 - ring).abs() < 1e-6);
            assert!((face.inner_radius_mm - 8.).abs() < 1e-9);
            assert!((face.outer_radius_mm - 10.).abs() < 1e-9);
            assert!(face.off_circle_mm < 1e-9 && face.off_plane_mm < 1e-9);
        }
    }

    #[test]
    fn written_bodies_keep_their_names_and_reopen() {
        let a = Solid::cube(DVec3::ZERO, DVec3::ONE);
        let b = sphere([5., 0., 0.], 1.).unwrap();
        let (step, reopened) = write(&[("block", &a), ("ball", &b)]).unwrap();
        assert!(step.contains("'block'") && step.contains("'ball'"));
        assert_eq!(reopened.len(), 2);
        assert_eq!(read(step.as_bytes()).unwrap().len(), 2);
    }
}
