//! Indexed preview geometry in millimetres. Each body is tessellated independently.
//! Fitted stock shows its mating end cuts (#265), and bodies may overlap.

mod drill;
mod loft;
mod primitives;

use crate::{Body, Bounds, Plan, Point2, Vector};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::io::{self, Write};

/// Chord tolerance used by the preview operation.
pub const DEFAULT_TOLERANCE_MM: f64 = 0.1;

/// GPU vertex layout. Position occupies bytes 0–11 and normal bytes 12–23.
pub type Vertex = [f32; 6];

/// Version 1 of the preview mesh, with the same body order and IDs as the plan.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PreviewMesh {
    pub version: u32,
    pub units: String,
    pub bodies: Vec<BodyMesh>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limitations: Vec<String>,
    /// Frame omissions and attached assembly sections left out of the preview and OBJ.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted: Vec<String>,
    /// Frame features shown only as a marker (#231), with the reason:
    /// `host` (no solid wall to cut), `section` (no safe one-wall depth) or `route` (cable housings are not modelled).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<FeatureMarker>,
}

/// A frame feature the model marks instead of cutting or building.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FeatureMarker {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub reason: String,
}

/// Counterclockwise triangles viewed from outside. Sharp edges can have multiple
/// vertices at the same position, each with its own normal.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BodyMesh {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub bbox_mm: Bounds,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl BodyMesh {
    /// Interleaved float32 position and normal data, ready to upload.
    pub fn vertex_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.vertices)
    }

    /// Uint32 triangle index data, ready to upload.
    pub fn index_bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.indices)
    }
}

/// Tessellate a v1 body plan at the default preview resolution.
pub fn tessellate(plan: &Plan) -> Result<PreviewMesh, String> {
    if plan.version != 1 || plan.units != "mm" {
        return Err("The preview requires a version 1 body plan in millimetres".into());
    }
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    let (mut limitations, mut omitted) = (plan.limitations.clone(), plan.omitted.clone());
    // The preview draws a cut bridge whole: say so, in the mesh and the OBJ header.
    #[cfg(not(target_family = "wasm"))]
    if plan
        .bodies
        .iter()
        .any(|body| matches!(body.shape, crate::Shape::Bored { .. }))
    {
        omitted.push("bridge_brake_holes".into());
        limitations.push("The preview draws a bridge without its brake hole and nut recess; the STEP export cuts them.".into());
    }
    Ok(PreviewMesh {
        version: 1,
        units: plan.units.clone(),
        bodies: plan
            .bodies
            .iter()
            .map(tessellate_body)
            .collect::<Result<_, _>>()?,
        limitations,
        omitted,
        markers: Vec::new(),
    })
}

/// Tessellate one nominal body.
pub fn tessellate_body(body: &Body) -> Result<BodyMesh, String> {
    let mut mesh = Builder::default();
    primitives::build(&mut mesh, &body.shape)
        .and_then(|()| mesh.finish(body))
        .map_err(|error| format!("{}: {error}", body.name))
}

/// Write a Wavefront OBJ with one object per body and outward vertex normals.
/// Position indices are welded within each body, preserving closed rims across
/// normal seams. Names are kept on one line and indices are global, one-based.
pub fn write_obj(mesh: &PreviewMesh, mut out: impl Write) -> io::Result<()> {
    if mesh.units != "mm" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected millimetres",
        ));
    }
    writeln!(out, "# BikeCraft preview (mm)")?;
    if !mesh.omitted.is_empty() {
        let names = mesh.omitted.join(", ").replace(char::is_control, " ");
        writeln!(out, "# Not included: {names}")?;
    }
    let (mut vertex_offset, mut normal_offset) = (1, 1);
    for body in &mesh.bodies {
        if !body.indices.len().is_multiple_of(3)
            || body
                .indices
                .iter()
                .any(|&i| i as usize >= body.vertices.len())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid triangle indices",
            ));
        }
        let name = body
            .id
            .replace(|c: char| c.is_control() || matches!(c, '#' | '\\'), "_");
        writeln!(out, "o {name}")?;
        let mut positions = BTreeMap::new();
        let mut obj_indices = Vec::with_capacity(body.vertices.len());
        for &[x, y, z, nx, ny, nz] in &body.vertices {
            let key = [x, y, z].map(|v| if v == 0. { 0 } else { v.to_bits() });
            let position = match positions.entry(key) {
                std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    writeln!(out, "v {x} {y} {z}")?;
                    entry.insert(vertex_offset);
                    vertex_offset += 1;
                    vertex_offset - 1
                }
            };
            obj_indices.push(position);
            writeln!(out, "vn {nx} {ny} {nz}")?;
        }
        for face in body.indices.chunks_exact(3) {
            let [a, b, c] = [face[0], face[1], face[2]].map(|index| {
                let index = index as usize;
                (obj_indices[index], normal_offset + index)
            });
            writeln!(out, "f {}//{} {}//{} {}//{}", a.0, a.1, b.0, b.1, c.0, c.1)?;
        }
        normal_offset += body.vertices.len();
    }
    Ok(())
}

#[derive(Default)]
struct Builder {
    positions: Vec<Vector>,
    normals: Vec<Vector>,
    indices: Vec<u32>,
}

type MeshResult<T = ()> = Result<T, &'static str>;

impl Builder {
    fn ring(&mut self, points: &[Vector]) -> Vec<u32> {
        points.iter().map(|&point| self.vertex(point)).collect()
    }

    fn vertex(&mut self, point: Vector) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(point);
        self.normals.push([0.; 3]);
        index
    }

    fn triangle(&mut self, mut face: [u32; 3], reverse: bool) {
        if reverse {
            face.swap(1, 2);
        }
        let [a, b, c] = face.map(|i| self.positions[i as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        if dot(normal, normal) == 0. {
            return;
        }
        for index in face {
            let sum = &mut self.normals[index as usize];
            *sum = add(*sum, normal);
        }
        self.indices.extend(face);
    }

    fn strip(&mut self, a: &[u32], b: &[u32], reverse: bool) {
        let count = a.len().max(b.len());
        for i in 0..count {
            let j = (i + 1) % count;
            let (a0, a1) = (a[i % a.len()], a[j % a.len()]);
            let (b0, b1) = (b[i % b.len()], b[j % b.len()]);
            self.triangle([a0, a1, b1], reverse);
            self.triangle([a0, b1, b0], reverse);
        }
    }

    fn finish(mut self, body: &Body) -> MeshResult<BodyMesh> {
        let reference = *self.positions.first().ok_or("Empty surface")?;
        let volume: f64 = self
            .indices
            .chunks_exact(3)
            .map(|face| {
                let [a, b, c] = [face[0], face[1], face[2]]
                    .map(|index| sub(self.positions[index as usize], reference));
                dot(a, cross(b, c)) / 6.
            })
            .sum();
        if !volume.is_finite() || volume == 0. {
            return Err("The preview surface encloses no finite volume");
        }
        let handedness = volume.signum();
        if handedness < 0. {
            for triangle in self.indices.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
        }
        let mut bbox_mm = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        let vertices = self
            .positions
            .into_iter()
            .zip(self.normals)
            .map(|(p, n)| {
                let n = scale(unit(n)?, handedness);
                for (axis, coordinate) in p.into_iter().enumerate() {
                    bbox_mm[0][axis] = bbox_mm[0][axis].min(coordinate);
                    bbox_mm[1][axis] = bbox_mm[1][axis].max(coordinate);
                }
                let [x, y, z] = p.map(|x| x as f32);
                let [nx, ny, nz] = n.map(|x| x as f32);
                if [x, y, z].iter().any(|x| !x.is_finite()) {
                    return Err("Vertex outside the preview coordinate range");
                }
                Ok([x, y, z, nx, ny, nz])
            })
            .collect::<MeshResult<_>>()?;
        Ok(BodyMesh {
            id: body.name.clone(),
            color: body.color.clone(),
            bbox_mm,
            vertices,
            indices: self.indices,
        })
    }
}

/// Bound the radial error of a circular chord and the volume loss of a sweep.
fn arc_steps(radius: f64, angle: f64) -> usize {
    let chord_angle = 2. * (1. - DEFAULT_TOLERANCE_MM / radius).clamp(0., 1.).acos();
    (angle.abs() / chord_angle.min(TAU / 48.))
        .ceil()
        .clamp(1., 2048.) as usize
}

fn circle(a: f64, b: f64, angle: f64) -> Point2 {
    let (sin, cos) = angle.sin_cos();
    [a * cos, b * sin]
}

fn add(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] + b[i])
}

pub(crate) fn sub(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] - b[i])
}

pub(crate) fn scale(a: Vector, s: f64) -> Vector {
    a.map(|x| x * s)
}

pub(crate) fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: Vector) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: Vector) -> MeshResult<Vector> {
    let n = length(a);
    if n > 0. && n.is_finite() {
        Ok(scale(a, 1. / n))
    } else {
        Err("Expected a finite direction")
    }
}

fn radial_axes(axis: Vector) -> MeshResult<[Vector; 2]> {
    let seed = if axis[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let u = unit(sub(seed, scale(axis, dot(seed, axis))))?;
    Ok([u, cross(axis, u)])
}

fn basis_point(origin: Vector, [u, v]: [Vector; 2], [x, y]: Point2) -> Vector {
    add(origin, add(scale(u, x), scale(v, y)))
}

fn rotate(vector: Vector, axis: Vector, angle: f64) -> Vector {
    let (s, c) = angle.sin_cos();
    add(
        add(scale(vector, c), scale(cross(axis, vector), s)),
        scale(axis, dot(axis, vector) * (1. - c)),
    )
}

fn rotate_about(point: Vector, center: Vector, axis: Vector, angle: f64) -> Vector {
    add(center, rotate(sub(point, center), axis, angle))
}
