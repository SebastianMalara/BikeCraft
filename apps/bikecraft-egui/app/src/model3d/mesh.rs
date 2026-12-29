//! The preview mesh on the CPU: the bodies of `project.cad_mesh` (core package C2)
//! or of an OBJ file, Studio's section outline and the measurement extremes.
//!
//! Two sources give the same [`Model`]:
//! - [`Model::from_preview`] reads the core's indexed mesh (`PreviewMesh` v1: one
//!   entry per body with its id, colour, interleaved position + normal vertices and
//!   triangle indices);
//! - [`Model::parse_obj`] is Studio's `cad-preview.js: parseCadMesh`, line by line:
//!   one body per `o` line that has faces, triangles expanded in file order,
//!   Studio's limits and messages, the overall box over every `v` line.

use bikecraft_core::cad::PreviewMesh;

/// Studio's `maxFaces`.
const MAX_FACES: usize = 450_000;

/// Look up the body's fallback material in the viewer's theme.
pub(crate) fn material(name: &str) -> usize {
    let n = name.to_lowercase();
    if n.contains("tire") || n.contains("tyre") {
        return 1;
    }
    if ["tube", "rear_", "stay", "dropout", "shell", "bridge", "fork"].iter().any(|k| n.contains(k)) {
        return 0;
    }
    2
}

/// `#rrggbb` (the plan's colours) to sRGB fractions.
fn hex_color(text: &str) -> Option<[f32; 3]> {
    let h = text.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| f32::from(v) / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}

/// One body: its id (the plan's body name), colour, box and extremes, and its
/// triangles as a range of [`Model::indices`].
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub id: String,
    /// Authored sRGB colour from the project, when set.
    pub color: Option<[f32; 3]>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Studio's per-body `extrema`: minimum X, maximum X, minimum Y, … (the first
    /// vertex wins ties), over the triangle corners in order.
    pub extrema: [[f32; 3]; 6],
    pub start: usize,
    pub count: usize,
}

impl Body {
    pub fn center(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| (self.min[i] + self.max[i]) / 2.0)
    }
}

/// A whole preview mesh, bodies in plan order.
#[derive(Clone, Default, PartialEq)]
pub struct Model {
    /// Position then outward normal, millimetres (the core's `Vertex`).
    pub vertices: Vec<[f32; 6]>,
    /// Counter-clockwise triangles seen from outside, over all bodies.
    pub indices: Vec<u32>,
    pub bodies: Vec<Body>,
    /// Studio's `first` and `last`: the box over every vertex, in double precision.
    pub first: [f64; 3],
    pub last: [f64; 3],
    /// Studio's whole-mesh `extrema`.
    pub extrema: [[f32; 3]; 6],
    pub limitations: Vec<String>,
    /// Attached assembly sections the preview leaves out (`cargo`, `rack`, …).
    pub omitted: Vec<String>,
    /// Frame features the model only marks (#231): (id, reason).
    pub markers: Vec<(String, String)>,
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Model")
            .field("bodies", &self.bodies.len())
            .field("triangles", &self.triangles())
            .field("first", &self.first)
            .field("last", &self.last)
            .finish()
    }
}

/// Studio's `extendExtrema`: keep the first vertex that reaches each extreme.
fn extend(extrema: &mut [Option<[f32; 3]>; 6], p: [f32; 3]) {
    for axis in 0..3 {
        for side in 0..2 {
            let i = axis * 2 + side;
            let replace = match extrema[i] {
                None => true,
                Some(prev) => {
                    if side == 1 {
                        p[axis] > prev[axis]
                    } else {
                        p[axis] < prev[axis]
                    }
                }
            };
            if replace {
                extrema[i] = Some(p);
            }
        }
    }
}

fn settle(extrema: [Option<[f32; 3]>; 6]) -> [[f32; 3]; 6] {
    extrema.map(|e| e.unwrap_or_default())
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// A triangle's corners (positions).
    pub fn triangle(&self, t: usize) -> [[f32; 3]; 3] {
        [0, 1, 2].map(|k| self.position(self.indices[t * 3 + k] as usize))
    }

    pub fn position(&self, v: usize) -> [f32; 3] {
        let p = self.vertices[v];
        [p[0], p[1], p[2]]
    }

    /// The body a triangle belongs to.
    pub fn body_of(&self, t: usize) -> usize {
        let i = t * 3;
        self.bodies.partition_point(|b| b.start + b.count <= i).min(self.bodies.len().saturating_sub(1))
    }

    /// The overall box as single-precision corners.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        (self.first.map(|v| v as f32), self.last.map(|v| v as f32))
    }

    /// The result of `project.cad_mesh` (C2's `PreviewMesh` v1).
    pub fn from_preview(mesh: PreviewMesh) -> Result<Self, String> {
        let markers = mesh.markers.into_iter().map(|m| (m.id, m.reason)).collect();
        let mut model = Model { limitations: mesh.limitations, omitted: mesh.omitted, markers, ..Model::default() };
        let mut all = [None; 6];
        let (mut first, mut last) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for b in mesh.bodies {
            let base = model.vertices.len() as u32;
            if b.indices.len() % 3 != 0 || b.indices.iter().any(|&i| i as usize >= b.vertices.len()) {
                return Err(format!("{}: invalid triangle indices", b.id));
            }
            let start = model.indices.len();
            let mut ext = [None; 6];
            let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for v in &b.vertices {
                for a in 0..3 {
                    min[a] = min[a].min(v[a]);
                    max[a] = max[a].max(v[a]);
                    first[a] = first[a].min(f64::from(v[a]));
                    last[a] = last[a].max(f64::from(v[a]));
                }
            }
            for &i in &b.indices {
                let v = b.vertices[i as usize];
                let p = [v[0], v[1], v[2]];
                extend(&mut ext, p);
                extend(&mut all, p);
                model.indices.push(base + i);
            }
            let color = b.color.as_deref().and_then(hex_color);
            let count = model.indices.len() - start;
            model.vertices.extend(b.vertices);
            if count == 0 {
                continue;
            }
            model.bodies.push(Body { id: b.id, color, min, max, extrema: settle(ext), start, count });
        }
        if model.bodies.is_empty() {
            return Err("Invalid CAD mesh face count".into());
        }
        model.first = first;
        model.last = last;
        model.extrema = settle(all);
        Ok(model)
    }

    /// Studio's `parseCadMesh(source)`: the same bodies, box, extremes and errors.
    pub fn parse_obj(source: &str) -> Result<Self, String> {
        let face = |l: &str| l.starts_with("f ") || l.starts_with("f\t");
        let faces = source.split('\n').filter(|l| face(l)).count();
        if faces == 0 || faces > MAX_FACES {
            return Err("Invalid CAD mesh face count".into());
        }
        let mut model = Model::default();
        let (mut positions, mut normals): (Vec<[f64; 3]>, Vec<[f64; 3]>) = (Vec::new(), Vec::new());
        let (mut first, mut last) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        let mut all = [None; 6];
        // The open body: name, colour, extremes, box, first corner; pushed at its first face.
        let mut body: Option<Body> = None;
        let mut ext = [None; 6];
        let mut name = String::new();
        let flush = |model: &mut Model, body: &mut Option<Body>, ext: &mut [Option<[f32; 3]>; 6]| {
            if let Some(mut b) = body.take() {
                b.count = model.indices.len() - b.start;
                b.extrema = settle(*ext);
                model.bodies.push(b);
            }
            *ext = [None; 6];
        };
        for line in source.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if let Some(rest) = line.strip_prefix("o ") {
                flush(&mut model, &mut body, &mut ext);
                name = rest.trim().to_string();
            } else if line.starts_with("v ") || line.starts_with("v\t") || line.starts_with("vn ") || line.starts_with("vn\t") {
                let mut parts = line.split_whitespace();
                let kind = parts.next().unwrap_or_default();
                let values: Vec<f64> = parts.map(|s| js_number(s).unwrap_or(f64::NAN)).collect();
                if values.len() != 3 || !values.iter().all(|v| v.is_finite() && v.abs() <= 1e7) {
                    return Err("Invalid CAD mesh vertex".into());
                }
                let v = [values[0], values[1], values[2]];
                if kind == "vn" {
                    normals.push(v);
                } else {
                    for a in 0..3 {
                        first[a] = first[a].min(v[a]);
                        last[a] = last[a].max(v[a]);
                    }
                    positions.push(v);
                }
            } else if face(line) {
                let corners: Vec<&str> = line.split_whitespace().skip(1).collect();
                if corners.len() != 3 {
                    return Err("Invalid CAD mesh triangle".into());
                }
                if body.is_none() {
                    body = Some(Body {
                        id: name.clone(),
                        color: None,
                        min: [f32::INFINITY; 3],
                        max: [f32::NEG_INFINITY; 3],
                        extrema: [[0.0; 3]; 6],
                        start: model.indices.len(),
                        count: 0,
                    });
                }
                for c in corners {
                    let mut parts = c.split('/');
                    let index = |s: Option<&str>| s.and_then(|s| s.parse::<usize>().ok()).and_then(|i| i.checked_sub(1));
                    let vi = index(parts.next());
                    let ni = index(parts.nth(1));
                    let (Some(v), Some(n)) = (vi.and_then(|i| positions.get(i)), ni.and_then(|i| normals.get(i))) else {
                        return Err("Invalid CAD mesh index".into());
                    };
                    // Float32Array.set: each double rounded to single precision.
                    let p = v.map(|x| x as f32);
                    let nn = n.map(|x| x as f32);
                    extend(&mut ext, p);
                    extend(&mut all, p);
                    if let Some(b) = body.as_mut() {
                        for a in 0..3 {
                            b.min[a] = b.min[a].min(p[a]);
                            b.max[a] = b.max[a].max(p[a]);
                        }
                    }
                    model.indices.push(model.vertices.len() as u32);
                    model.vertices.push([p[0], p[1], p[2], nn[0], nn[1], nn[2]]);
                }
            }
        }
        flush(&mut model, &mut body, &mut ext);
        let center: Vec<f64> = (0..3).map(|a| (first[a] + last[a]) / 2.0).collect();
        let radius = (0..3).map(|a| (last[a] - center[a]).powi(2)).sum::<f64>().sqrt();
        if !(radius > 0.0 && radius.is_finite()) {
            return Err("Invalid CAD mesh bounds".into());
        }
        model.first = first;
        model.last = last;
        model.extrema = settle(all);
        Ok(model)
    }

    /// Studio's `sectionSegments` over this mesh's triangles (in index order),
    /// limited to the bodies `visible` keeps.
    pub fn section(&self, axis: usize, position: f64, visible: impl Fn(usize) -> bool) -> Vec<[f32; 3]> {
        let mut out = Vec::new();
        for (bi, b) in self.bodies.iter().enumerate() {
            if !visible(bi) {
                continue;
            }
            let tris = (b.start / 3..(b.start + b.count) / 3).map(|t| self.triangle(t));
            out.extend(section_segments(tris, axis, position));
        }
        out
    }
}

/// JavaScript's `Number(text)` for the decimal numbers an OBJ holds.
fn js_number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    t.parse::<f64>().ok().filter(|_| !t.eq_ignore_ascii_case("inf") && !t.eq_ignore_ascii_case("nan"))
}

/// Studio's `cad-section.js: sectionSegments(buffer, axis, position)`: the
/// segments where an axis-aligned plane crosses the triangles, as endpoint pairs.
/// Same arithmetic: single-precision corners compared and interpolated in double
/// precision, exact comparisons, results rounded to single precision; coplanar
/// and zero-area triangles and isolated tangent vertices give nothing.
pub fn section_segments(triangles: impl Iterator<Item = [[f32; 3]; 3]>, axis: usize, position: f64) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    if axis > 2 || !position.is_finite() || !(position as f32).is_finite() {
        return out;
    }
    for tri in triangles {
        let v: [[f64; 3]; 3] = tri.map(|p| p.map(f64::from));
        if !v.iter().flatten().all(|x| x.is_finite()) {
            continue;
        }
        let d = [0, 1, 2].map(|i| v[i][axis] - position);
        if d.iter().all(|&x| x == 0.0) {
            continue;
        }
        let ab = [0, 1, 2].map(|k| v[1][k] - v[0][k]);
        let ac = [0, 1, 2].map(|k| v[2][k] - v[0][k]);
        let n = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
        if n == [0.0; 3] {
            continue;
        }
        let mut cuts: Vec<[f64; 3]> = Vec::with_capacity(2);
        for i in 0..3 {
            if d[i] == 0.0 {
                cuts.push(v[i]);
            }
        }
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (d[i] < 0.0 && d[j] > 0.0) || (d[i] > 0.0 && d[j] < 0.0) {
                let t = d[i] / (d[i] - d[j]);
                let mut c = [0, 1, 2].map(|k| v[i][k] + t * (v[j][k] - v[i][k]));
                c[axis] = position;
                cuts.push(c);
            }
        }
        if cuts.len() != 2 {
            continue;
        }
        let (a, b) = (cuts[0].map(|x| x as f32), cuts[1].map(|x| x as f32));
        if a == b {
            continue;
        }
        out.push(a);
        out.push(b);
    }
    out
}

/// A 64-bit FNV-1a hash of single-precision values in little-endian bytes (the
/// golden files of the parity tests store this instead of every number).
pub fn fnv64(values: impl Iterator<Item = f32>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in values {
        for byte in v.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: &str = "o box\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\nvn 0 0 -1\nvn 0 0 1\n\
f 1//1 3//1 2//1\nf 1//1 4//1 3//1\nf 5//2 6//2 7//2\nf 5//2 7//2 8//2\no tire\nv 3 0 0\nf 1//1 2//1 9//1\n";

    #[test]
    fn obj_bodies_box_and_extremes_follow_studio() {
        let m = Model::parse_obj(CUBE).unwrap();
        assert_eq!(m.bodies.len(), 2);
        assert_eq!(m.bodies[0].id, "box");
        assert_eq!(m.bodies[0].count, 12);
        assert_eq!(m.bodies[1].color, None);
        assert_eq!(material(&m.bodies[1].id), 1);
        assert_eq!(m.first, [0.0; 3]);
        assert_eq!(m.last, [3.0, 1.0, 1.0]);
        // Minimum X: the first corner reaching it (vertex 1).
        assert_eq!(m.extrema[0], [0.0, 0.0, 0.0]);
        assert_eq!(m.extrema[1], [3.0, 0.0, 0.0]);
        assert_eq!(m.body_of(0), 0);
        assert_eq!(m.body_of(4), 1);
        assert!(Model::parse_obj("v 0 0 0\n").is_err());
        assert!(Model::parse_obj("v 0 0\nf 1 1 1\n").is_err());
        assert!(Model::parse_obj("v 0 0 0\nf 1 2 3\n").is_err());
    }

    #[test]
    fn section_cuts_the_cube_walls_only() {
        let m = Model::parse_obj(CUBE).unwrap();
        // Through the middle in Z: the bottom and top faces are parallel, so nothing.
        assert!(m.section(2, 0.5, |_| true).is_empty());
        // At X = 0.5 the bottom and top faces each give one segment per triangle crossed.
        let s = m.section(0, 0.5, |b| b == 0);
        assert_eq!(s.len(), 8);
        assert!(s.iter().all(|p| p[0] == 0.5));
    }

    fn cut(triangles: &[[[f32; 3]; 3]], axis: usize, position: f64) -> Vec<[f32; 3]> {
        section_segments(triangles.iter().copied(), axis, position)
    }

    #[test]
    fn section_edge_cases_follow_studio() {
        let p = [[-1., 0., 0.], [1., 2., 0.], [1., 0., 2.]];
        assert_eq!(cut(&[p], 0, 0.0), [[0., 1., 0.], [0., 0., 1.]]);
        // One corner on the plane, then a whole edge on it.
        assert_eq!(cut(&[[[0., 0., 0.], [-1., 2., 0.], [1., 0., 2.]]], 0, 0.0), [[0., 0., 0.], [0., 1., 1.]]);
        let edge = [[0., 0., 0.], [0., 2., 0.], [1., 0., 2.]];
        assert_eq!(cut(&[edge], 0, 0.0), [[0., 0., 0.], [0., 2., 0.]]);
        // Tangent, coplanar, zero area, and a near miss that no tolerance widens into a cut.
        for none in [
            [[0., 0., 0.], [1., 2., 0.], [1., 0., 2.]],
            [[0., 0., 0.], [0., 2., 0.], [0., 0., 2.]],
            [[-1., 0., 0.], [0., 0., 0.], [1., 0., 0.]],
            [[1e-7, 0., 0.], [1e-7, 2., 0.], [1., 0., 2.]],
        ] {
            assert!(cut(&[none], 0, 0.0).is_empty(), "{none:?}");
        }
        // An edge two triangles share is drawn once for each.
        assert_eq!(cut(&[edge, [[0., 0., 0.], [0., 2., 0.], [-1., 0., 2.]]], 0, 0.0).len(), 4);
        // A nonfinite triangle is skipped, not the ones after it.
        assert_eq!(cut(&[[[f32::NAN, 0., 0.], p[1], p[2]], p], 0, 0.0).len(), 2);
        // The other two axes, off the origin.
        assert_eq!(cut(&[[[-1., 0., 0.], [1., 0., 0.], [1., 2., 0.]]], 1, 1.0), [[1., 1., 0.], [0., 1., 0.]]);
        assert_eq!(cut(&[[[0., 0., -1.], [2., 0., 1.], [0., 2., 1.]]], 2, 0.0), [[1., 0., 0.], [0., 1., 0.]]);
        assert!(cut(&[p], 3, 0.0).is_empty());
        assert!(cut(&[p], 0, f64::INFINITY).is_empty());
        assert!(cut(&[p], 0, 1e39).is_empty());
    }
}
