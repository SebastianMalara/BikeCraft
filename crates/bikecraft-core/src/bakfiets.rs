//! Rigid two-axis steering study with a fixed-length spherical-ended tie rod.
use crate::{
    assembly, connectivity, documents,
    geometry::{self, add, dot, norm, scale, sub},
    ground::GroundPose,
    interfaces::{cross, vector, Vector},
    models, CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Configuration {
    front_offset_x_mm: f64,
    front_offset_z_mm: f64,
    front_head_angle_deg: f64,
    front_head_length_mm: f64,
    fork_length_mm: f64,
    fork_offset_mm: f64,
    front_tire_radius_mm: f64,
    handlebar_arm_mm: f64,
    fork_arm_mm: f64,
    bucket_offset_x_mm: f64,
    bucket_offset_z_mm: f64,
    bucket_length_mm: f64,
    bucket_width_mm: f64,
    bucket_height_mm: f64,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            front_offset_x_mm: 720.,
            front_offset_z_mm: -90.,
            front_head_angle_deg: 72.,
            front_head_length_mm: 115.,
            fork_length_mm: 355.,
            fork_offset_mm: 40.,
            front_tire_radius_mm: 251.,
            handlebar_arm_mm: 75.,
            fork_arm_mm: 75.,
            bucket_offset_x_mm: 55.,
            bucket_offset_z_mm: -105.,
            bucket_length_mm: 600.,
            bucket_width_mm: 490.,
            bucket_height_mm: 320.,
        }
    }
}

impl Configuration {
    fn validate(&self) -> CoreResult<()> {
        for (field, value, min, max) in [
            ("front_offset_x_mm", self.front_offset_x_mm, 300., 1300.),
            ("front_offset_z_mm", self.front_offset_z_mm, -300., 200.),
            ("front_head_angle_deg", self.front_head_angle_deg, 55., 90.),
            ("front_head_length_mm", self.front_head_length_mm, 50., 250.),
            ("fork_length_mm", self.fork_length_mm, 170., 550.),
            ("fork_offset_mm", self.fork_offset_mm, 0., 100.),
            (
                "front_tire_radius_mm",
                self.front_tire_radius_mm,
                170.,
                410.,
            ),
            ("handlebar_arm_mm", self.handlebar_arm_mm, 25., 150.),
            ("fork_arm_mm", self.fork_arm_mm, 25., 150.),
            ("bucket_offset_x_mm", self.bucket_offset_x_mm, -150., 1200.),
            ("bucket_offset_z_mm", self.bucket_offset_z_mm, -400., 250.),
            ("bucket_length_mm", self.bucket_length_mm, 200., 1200.),
            ("bucket_width_mm", self.bucket_width_mm, 200., 1000.),
            ("bucket_height_mm", self.bucket_height_mm, 50., 650.),
        ] {
            if !(min..=max).contains(&value) {
                let error = CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{field}"),
                    format!("{field} must be between {min} and {max}"),
                )
                .range(field, min, max, true);
                return Err(if field.ends_with("_deg") {
                    error.unit("deg")
                } else {
                    error
                });
            }
        }
        Ok(())
    }
}

fn rotate(vector: Vector, axis: Vector, angle: f64) -> Vector {
    let (sin, cos) = angle.sin_cos();
    add(
        add(scale(vector, cos), scale(cross(axis, vector), sin)),
        scale(axis, dot(axis, vector) * (1. - cos)),
    )
}

fn wrap(angle: f64) -> f64 {
    let pi = std::f64::consts::PI;
    (angle + pi).rem_euclid(2. * pi) - pi
}

struct Linkage {
    front: Vector,
    fork_arm: Vector,
    fork_tangent: Vector,
    length: f64,
    branch: f64,
}

impl Linkage {
    fn new(
        middle: Vector,
        front: Vector,
        input_arm: Vector,
        fork_arm: Vector,
        axis: Vector,
    ) -> CoreResult<Self> {
        let delta = sub(front, add(middle, input_arm));
        let fork_tangent = cross(axis, fork_arm);
        let derivative = dot(delta, fork_tangent);
        if derivative.abs() < 1e-6 {
            return Err(CoreError::geometry(
                "Neutral cargo steering linkage is singular",
            ));
        }
        Ok(Self {
            front,
            fork_arm,
            fork_tangent,
            length: norm(add(delta, fork_arm)),
            // At neutral sin(theta - phi) = -B / hypot(A,B).
            branch: -derivative.signum(),
        })
    }

    fn pose(&self, input: Vector) -> Option<(f64, Vector, &'static str)> {
        let d = sub(self.front, input);
        let a = dot(d, self.fork_arm);
        let b = dot(d, self.fork_tangent);
        let c = (self.length.powi(2) - dot(d, d) - dot(self.fork_arm, self.fork_arm)) / 2.;
        let magnitude = a.hypot(b);
        if magnitude < 1e-6 || c.abs() > magnitude * (1. + 1e-12) {
            return None;
        }
        let ratio = (c / magnitude).clamp(-1., 1.);
        let angle = wrap(b.atan2(a) + self.branch * ratio.acos());
        let (sin, cos) = angle.sin_cos();
        let pin = add(
            self.front,
            add(scale(self.fork_arm, cos), scale(self.fork_tangent, sin)),
        );
        let state = if 1. - ratio.abs() < 1e-10 {
            "singular"
        } else {
            "solved"
        };
        Some((angle, pin, state))
    }
}

pub(crate) fn study(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let document = crate::object_member(payload, "document")?;
    let spec = if document.get("assembly_version").is_some() {
        assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&spec)?;
    let config: Configuration = match payload.get("configuration") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| {
            CoreError::new("validation_error", "/payload/configuration", e.to_string())
        })?,
        None => Configuration::default(),
    };
    config.validate()?;
    let angle_deg = match payload.get("handlebar_deg") {
        None => 0.,
        Some(v) => v
            .as_f64()
            .filter(|n| (-70. ..=70.).contains(n))
            .ok_or_else(|| {
                CoreError::new(
                    "validation_error",
                    "/payload/handlebar_deg",
                    "Handlebar angle must be between -70 and 70 degrees",
                )
                .range("handlebar_deg", -70., 70., true)
                .unit("deg")
            })?,
    };
    let frame = geometry::solve(&spec, resources)?;
    let points = &frame["points"];
    let middle = vector(&points["head_bottom"])?;
    let middle_top = vector(&points["head_top"])?;
    let middle_axis = vector(&frame["steering_axis"])?;
    let front = add(
        middle,
        [config.front_offset_x_mm, 0., config.front_offset_z_mm],
    );
    let (sin, cos) = config.front_head_angle_deg.to_radians().sin_cos();
    let front_axis = [-cos, 0., sin];
    let front_top = add(front, scale(front_axis, config.front_head_length_mm));
    let crown = sub(front, scale(front_axis, spec.lower_headset_stack));
    let axial = (config.fork_length_mm.powi(2) - config.fork_offset_mm.powi(2)).sqrt();
    let neutral_axle = add(
        sub(crown, scale(front_axis, axial)),
        scale([sin, 0., cos], config.fork_offset_mm),
    );

    let rear = vector(&points["rear_axle"])?;
    let rear_radius = spec.rear_bsd / 2. + spec.rear_tire_height;
    let ground = GroundPose::solve_forward(
        neutral_axle,
        rear,
        config.front_tire_radius_mm,
        rear_radius,
        "Cargo wheels cannot share a forward ground plane",
    )?;
    let ground_z = ground.place(rear)[2] - rear_radius;
    let wheelbase = ground.place(sub(neutral_axle, rear))[0];
    let [front_axis_x, _, front_axis_z] = ground.place(front_axis);
    let [front_ground_x, _, front_ground_z] = ground.place(front);
    let trail = (front_axis_z.abs() > 1e-12).then(|| {
        front_ground_x + front_axis_x * (ground_z - front_ground_z) / front_axis_z
            - ground.place(neutral_axle)[0]
    });

    let input_arm = [0., config.handlebar_arm_mm, 0.];
    let output_arm = [0., config.fork_arm_mm, 0.];
    let linkage = Linkage::new(middle, front, input_arm, output_arm, front_axis)?;
    let input = add(
        middle,
        rotate(input_arm, middle_axis, angle_deg.to_radians()),
    );
    let (state, pose) = match linkage.pose(input) {
        Some((angle, pin, state)) => (
            state,
            json!({
                "fork_deg": angle.to_degrees(),
                "fork_pin_mm": pin,
                "front_axle_mm": add(front, rotate(sub(neutral_axle, front), front_axis, angle)),
                "wheel_forward": rotate([1.,0.,0.], front_axis, angle),
                "wheel_up": rotate([0.,0.,1.], front_axis, angle),
            }),
        ),
        None => ("unreachable", Value::Null),
    };
    let bucket_start = add(
        middle,
        [
            config.bucket_offset_x_mm,
            -config.bucket_width_mm / 2.,
            config.bucket_offset_z_mm,
        ],
    );
    // The additive `base_frame` is the nominal graph of the base frame as
    // actually resolved, built by the shared `frame.connectivity` code. The
    // bakfiets keeps the whole base bicycle (unlike a tandem, which replaces
    // the rear end), so the full report applies. `Head_tube_PROXY` is the one
    // CAD body shared with the fixed two-steerer subgraph above; the bucket
    // and the steering linkage add no members, joints or physical links.
    let base_frame = connectivity::report(&spec)?;
    Ok(json!({
        "configuration": config, "handlebar_deg": angle_deg, "state": state, "pose": pose,
        "input_pin_mm": input, "tie_rod_length_mm": linkage.length,
        "frame_connectivity": {
            "basis": "shared_nominal_centerline_datum",
            "anchors_mm": {
                "middle_bottom": middle, "middle_top": middle_top,
                "front_bottom": front, "front_top": front_top,
            },
            "members": {
                "Head_tube_PROXY": ["middle_bottom", "middle_top"],
                "bakfiets_front_head": ["front_bottom", "front_top"],
                "bakfiets_upper_boom": ["middle_top", "front_top"],
                "bakfiets_lower_boom": ["middle_bottom", "front_bottom"],
            },
            "base_frame": base_frame,
            "base_frame_shared_cad_bodies": ["Head_tube_PROXY"],
        },
        "neutral": {
            "middle_bottom_mm": middle, "middle_top_mm": middle_top,
            "front_bottom_mm": front, "front_top_mm": front_top, "fork_crown_mm": crown,
            "front_axle_mm": neutral_axle, "rear_axle_mm": rear, "rear_tire_radius_mm": rear_radius,
            "seat_top_mm": points["seat_top"], "bb_mm": points["bb"],
            "input_pin_mm": add(middle, input_arm), "fork_pin_mm": add(front, output_arm),
            "bucket_min_mm": bucket_start,
            "bucket_max_mm": add(bucket_start, [config.bucket_length_mm, config.bucket_width_mm, config.bucket_height_mm]),
            "ground_pitch_deg": ground.pitch.to_degrees(), "ground_z_mm": ground_z,
            "wheelbase_ground_mm": wheelbase, "bb_height_mm": -ground_z, "trail_mm": trail,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_axes_and_equal_arms_are_one_to_one() {
        let axis = [-0.3, 0., 0.91];
        let axis = geometry::unit(axis).unwrap();
        let middle = [0., 0., 0.];
        let front = [700., 0., -100.];
        let arm = [0., 75., 0.];
        let link = Linkage::new(middle, front, arm, arm, axis).unwrap();
        for deg in [-60_f64, -25., 0., 30., 60.] {
            let input = rotate(arm, axis, deg.to_radians());
            let (angle, pin, status) = link.pose(input).unwrap();
            assert_eq!(status, "solved");
            assert!((angle.to_degrees() - deg).abs() < 1e-9);
            assert!((norm(sub(pin, input)) - link.length).abs() < 1e-9);
        }
    }

    #[test]
    fn impossible_pose_is_reported() {
        let arm = [0., 75., 0.];
        let link = Linkage::new([0.; 3], [700., 0., 0.], arm, arm, [0., 0., 1.]).unwrap();
        assert!(link.pose([-200., 0., 0.]).is_none());
    }

    #[test]
    fn study_matches_shared_ground_pose() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let document = documents::load_document(&json!({})).unwrap();
        let solved = study(&json!({"document": document}), &resources).unwrap();
        let neutral = &solved["neutral"];
        let front = vector(&neutral["front_axle_mm"]).unwrap();
        let rear = vector(&neutral["rear_axle_mm"]).unwrap();
        let rear_radius = neutral["rear_tire_radius_mm"].as_f64().unwrap();
        let front_radius = solved["configuration"]["front_tire_radius_mm"]
            .as_f64()
            .unwrap();
        let pose = GroundPose::solve(front, rear, front_radius, rear_radius).unwrap();
        let ground_z = pose.place(rear)[2] - rear_radius;
        assert_eq!(
            neutral["ground_pitch_deg"].as_f64().unwrap(),
            pose.pitch.to_degrees()
        );
        assert_eq!(neutral["ground_z_mm"].as_f64().unwrap(), ground_z);
        assert_eq!(
            neutral["wheelbase_ground_mm"].as_f64().unwrap(),
            pose.place(sub(front, rear))[0]
        );
        assert_eq!(neutral["bb_height_mm"].as_f64().unwrap(), -ground_z);
    }
}
