use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    geometry,
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult, Resources,
};

pub(crate) type Vector = [f64; 3];
type Matrix = [Vector; 3];

const X: Vector = [1., 0., 0.];
const Y: Vector = [0., 1., 0.];
const Z: Vector = [0., 0., 1.];
const IDENTITY: Matrix = [X, Y, Z];
const AXIS_TOLERANCE: f64 = 1e-6;

pub(crate) fn add(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(crate) fn scale(vector: Vector, scalar: f64) -> Vector {
    vector.map(|component| component * scalar)
}

fn dot(a: Vector, b: Vector) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

pub(crate) fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn distance(a: Vector, b: Vector) -> f64 {
    let [x, y, z] = sub(a, b);
    x.hypot(y).hypot(z)
}

pub(crate) fn unit(vector: Vector) -> CoreResult<Vector> {
    let length = distance(vector, [0.; 3]);
    if !length.is_finite() || length <= 1e-9 {
        return Err(CoreError::geometry(
            "Cannot normalize a degenerate interface axis",
        ));
    }
    Ok(vector.map(|component| component / length))
}

fn transpose(matrix: Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| matrix[j][i]))
}

fn matvec(matrix: Matrix, vector: Vector) -> Vector {
    matrix.map(|row| dot(row, vector))
}

fn matmul(a: Matrix, b: Matrix) -> Matrix {
    let columns = transpose(b);
    a.map(|row| columns.map(|column| dot(row, column)))
}

pub(crate) fn vector(value: &Value) -> CoreResult<Vector> {
    let point = serde_json::from_value::<Vector>(value.clone())
        .map_err(|_| CoreError::geometry("Expected a resolved three-dimensional point or axis"))?;
    if point.iter().any(|component| !component.is_finite()) {
        return Err(CoreError::geometry("Resolved coordinates must be finite"));
    }
    Ok(point)
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Basis {
    Derived,
    Proxy,
    Measured,
}

fn default_x() -> Vector {
    X
}

fn default_z() -> Vector {
    Z
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datum {
    name: String,
    origin_mm: Vector,
    #[serde(default = "default_x")]
    x_axis: Vector,
    #[serde(default = "default_z")]
    z_axis: Vector,
    basis: Basis,
    #[serde(default)]
    source_ids: Vec<String>,
    #[serde(default)]
    note: String,
}

impl Datum {
    fn validate(&self) -> CoreResult<()> {
        if !(1..=120).contains(&self.name.chars().count()) {
            return Err(CoreError::validation(
                "Datum name must contain 1 to 120 characters",
            ));
        }
        if [self.origin_mm, self.x_axis, self.z_axis]
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
        {
            return Err(CoreError::validation("Datum coordinates must be finite"));
        }
        if [self.x_axis, self.z_axis]
            .iter()
            .any(|&axis| (dot(axis, axis) - 1.).abs() > AXIS_TOLERANCE)
        {
            return Err(CoreError::validation("Datum axes must be unit vectors"));
        }
        if dot(self.x_axis, self.z_axis).abs() > AXIS_TOLERANCE {
            return Err(CoreError::validation(
                "Datum X and Z axes must be perpendicular",
            ));
        }
        if self.source_ids.iter().any(|value| value.trim().is_empty()) {
            return Err(CoreError::validation("Source references must not be blank"));
        }
        if self.basis == Basis::Measured && self.source_ids.is_empty() {
            return Err(CoreError::validation(
                "A measured datum needs a measurement source reference",
            ));
        }
        Ok(())
    }

    fn rotation(&self) -> Matrix {
        transpose([self.x_axis, cross(self.z_axis, self.x_axis), self.z_axis])
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Facing {
    #[default]
    Same,
    Opposed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    source: Datum,
    target: Datum,
    #[serde(default)]
    facing: Facing,
    #[serde(default)]
    roll_deg: f64,
    #[serde(default)]
    offset_mm: f64,
}

pub fn place(request: &Value) -> CoreResult<Value> {
    if !request.is_object() || !request["source"].is_object() || !request["target"].is_object() {
        return Err(CoreError::validation(
            "Placement requires source and target datum objects",
        ));
    }
    let mut request = request.clone();
    for name in ["source", "target"] {
        for field in ["origin_mm", "x_axis", "z_axis"] {
            if let Some(vector) = request[name].get_mut(field).and_then(Value::as_array_mut) {
                vector.iter_mut().for_each(coerce_number);
            }
        }
    }
    for field in ["roll_deg", "offset_mm"] {
        if let Some(value) = request.get_mut(field) {
            coerce_number(value);
        }
    }
    let request: Placement = serde_json::from_value(request)
        .map_err(|error| CoreError::validation(error.to_string()))?;
    request.source.validate()?;
    request.target.validate()?;
    if !(-360. ..=360.).contains(&request.roll_deg)
        || !(-10000. ..=10000.).contains(&request.offset_mm)
    {
        return Err(CoreError::validation(
            "Placement roll or offset is out of bounds",
        ));
    }

    let (sin, cos) = request.roll_deg.to_radians().sin_cos();
    let roll = [[cos, -sin, 0.], [sin, cos, 0.], Z];
    let flip = match request.facing {
        Facing::Same => IDENTITY,
        Facing::Opposed => [X, scale(Y, -1.), scale(Z, -1.)],
    };
    let rotation = matmul(
        matmul(matmul(request.target.rotation(), roll), flip),
        transpose(request.source.rotation()),
    );
    let gram = matmul(rotation, transpose(rotation));
    if gram.iter().zip(IDENTITY).any(|(row, identity)| {
        row.iter()
            .zip(identity)
            .any(|(actual, expected)| (actual - expected).abs() > AXIS_TOLERANCE)
    }) {
        return Err(CoreError::validation(
            "Rotation must be orthonormal; scaling/shear are unsupported",
        ));
    }
    if (dot(rotation[0], cross(rotation[1], rotation[2])) - 1.).abs() > AXIS_TOLERANCE {
        return Err(CoreError::validation(
            "Rotation must have determinant +1; reflections are unsupported",
        ));
    }
    let target = add(
        request.target.origin_mm,
        scale(request.target.z_axis, request.offset_mm),
    );
    let rotated_origin = matvec(rotation, request.source.origin_mm);
    let translation = sub(target, rotated_origin);
    let residual = distance(add(rotated_origin, translation), target);
    if !residual.is_finite() || translation.iter().any(|component| !component.is_finite()) {
        return Err(CoreError::validation(
            "Placement exceeds the finite coordinate range",
        ));
    }
    let matrix: [[f64; 4]; 4] = std::array::from_fn(|i| {
        if i == 3 {
            [0., 0., 0., 1.]
        } else {
            [
                rotation[i][0],
                rotation[i][1],
                rotation[i][2],
                translation[i],
            ]
        }
    });
    Ok(json!({
        "schema_version": 1,
        "transform": {"rotation": rotation, "translation_mm": translation},
        "matrix4x4": matrix,
        "source_datum": request.source,
        "target_datum": request.target,
        "facing": request.facing,
        "roll_deg": request.roll_deg,
        "offset_mm": request.offset_mm,
        "origin_residual_mm": residual,
        "compatibility": "not_evaluated",
        "warnings": ["Rigid placement only: dimensions, standards, interference and asset provenance are not validated."],
    }))
}

pub fn frame(spec: &FrameSpec, resources: &Resources) -> CoreResult<Value> {
    frame_resolved(spec, &geometry::solve(spec, resources)?)
}

pub(crate) fn frame_resolved(spec: &FrameSpec, solved: &Value) -> CoreResult<Value> {
    let points = &solved["points"];
    let steering = vector(&solved["steering_axis"])?;
    let seat_path = solved["seat_path"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Invalid seat path"))?;
    let seat_axis = unit(sub(
        vector(&points["seat_top"])?,
        vector(
            &seat_path[seat_path
                .len()
                .checked_sub(2)
                .ok_or_else(|| CoreError::geometry("Invalid seat path"))?],
        )?,
    ))?;
    let steering_x = unit(cross(Y, steering))?;
    let seat_x = unit(cross(Y, seat_axis))?;
    let datum = |name: &str, point: &str, z_axis, x_axis, basis, note: &str| {
        let datum = Datum {
            name: name.into(),
            origin_mm: vector(&points[point])?,
            z_axis,
            x_axis,
            basis,
            source_ids: vec![spec.source_id.clone()],
            note: note.into(),
        };
        datum.validate()?;
        Ok::<_, CoreError>(datum)
    };
    Ok(json!({
        "schema_version": 1,
        "coordinate_system": "right-handed; X forward, Y rider-left, Z up; BB origin",
        "units": {"length": "mm", "angle": "deg"},
        "datums": {
            "bb_axis": datum("bb_axis", "bb", Y, X, Basis::Derived, "")?,
            "head_top": datum("head_top", "head_top", steering, steering_x, Basis::Derived, "")?,
            "head_bottom": datum("head_bottom", "head_bottom", steering, steering_x, Basis::Derived, "")?,
            "rear_axle": datum("rear_axle", "rear_axle", Y, X, Basis::Derived, "")?,
            "front_axle": datum("front_axle", "front_axle", Y, X, Basis::Derived, "")?,
            "seatpost_axis": datum("seatpost_axis", "seat_top", seat_axis, seat_x, Basis::Proxy,
                "Upper tangent of the provisional bent seat tube, not an OEM seat-angle claim.")?,
        },
        "declared_seat_chord_angle_deg": spec.seat_angle,
        "upper_seat_tangent_angle_deg": seat_axis[2].atan2(-seat_axis[0]).to_degrees(),
        "warnings": [
            "Datums are derived from input geometry, not independently verified manufacturer interfaces.",
            "head_top/head_bottom are tube ends, not headset bearing or crown-race seating surfaces.",
            "rear_axle is an axis reference: OLD does not locate stay sockets or dropout plate faces.",
            "front_axle locates the resolved fork axle, without specifying fork or hub mounting faces.",
            "Legacy FrameSpec.seat_angle describes the BB-to-top chord; its upper tangent differs when bent.",
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposed_placement_maps_origin_normal_and_roll() {
        let result = place(&json!({
            "source": {"name":"source", "origin_mm":[10,"20",30], "basis":"proxy", "x_axis":[0,true,0], "z_axis":[1,0,0]},
            "target": {"name":"target", "origin_mm":[-4,8,11], "basis":"proxy", "x_axis":[1,0,0], "z_axis":[0,1,0]},
            "facing": "opposed", "roll_deg": 90, "offset_mm": 7,
        })).unwrap();
        let rotation: Matrix =
            serde_json::from_value(result["transform"]["rotation"].clone()).unwrap();
        let translation = vector(&result["transform"]["translation_mm"]).unwrap();
        assert!(
            distance(
                add(matvec(rotation, [10., 20., 30.]), translation),
                [-4., 15., 11.]
            ) < 1e-12
        );
        assert!(distance(matvec(rotation, X), [0., -1., 0.]) < 1e-12);
        assert!(distance(matvec(rotation, Y), [0., 0., -1.]) < 1e-12);
        assert!((dot(rotation[0], cross(rotation[1], rotation[2])) - 1.).abs() < 1e-12);
    }

    #[test]
    fn rejects_degenerate_axes_and_missing_measurement_source() {
        let mut request = json!({
            "source": {"name":"source", "origin_mm":[0,0,0], "basis":"proxy", "x_axis":[0,0,1]},
            "target": {"name":"target", "origin_mm":[0,0,0], "basis":"proxy"},
        });
        assert!(place(&request).is_err());
        request["source"]["x_axis"] = json!([1, 0, 0]);
        request["source"]["basis"] = json!("measured");
        assert!(place(&request).is_err());
    }

    #[test]
    fn rejects_overflowed_placement() {
        let request = json!({
            "source": {"name":"source", "origin_mm":[1.7e308,1.7e308,0], "basis":"proxy"},
            "target": {"name":"target", "origin_mm":[0,0,0], "basis":"proxy"},
            "roll_deg": "45",
        });
        assert!(place(&request).is_err());
    }
}
