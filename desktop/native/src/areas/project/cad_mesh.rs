//! Studio's OBJ subset and exact axis-plane intersections, in model millimetres.
use std::sync::atomic::{AtomicBool, Ordering};
pub type Point = [f64; 3];
pub type Extrema = [Point; 6];
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub p: Point,
    pub n: Point,
    pub color: Point,
}
#[derive(Debug)]
pub struct Body {
    pub name: String,
    pub extrema: Extrema,
}
#[derive(Debug)]
pub struct Mesh {
    pub triangles: Vec<[Vertex; 3]>,
    pub first: Point,
    pub last: Point,
    pub center: Point,
    pub radius: f64,
    pub extrema: Extrema,
    pub bodies: Vec<Body>,
}
fn extend(extrema: &mut Option<Extrema>, p: Point) {
    let e = extrema.get_or_insert([p; 6]);
    for axis in 0..3 {
        if p[axis] < e[axis * 2][axis] {
            e[axis * 2] = p;
        }
        if p[axis] > e[axis * 2 + 1][axis] {
            e[axis * 2 + 1] = p;
        }
    }
}
fn color(name: &str) -> Point {
    let name = name.to_lowercase();
    if ["tire", "tyre"].iter().any(|s| name.contains(s)) {
        [0.15, 0.19, 0.18]
    } else if ["tube", "rear_", "stay", "dropout", "shell", "bridge", "fork"].iter().any(|s| name.contains(s)) {
        [0.22, 0.47, 0.39]
    } else {
        [0.56, 0.65, 0.61]
    }
}
// Studio converts OBJ tokens with Number(), including integral exponent/decimal indices.
fn numeric(s: &str) -> Option<f64> {
    let radix = match s.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0b" | "0B") => Some(2),
        Some("0o" | "0O") => Some(8),
        _ => None,
    };
    if let Some(radix) = radix {
        u64::from_str_radix(&s[2..], radix).ok().map(|n| n as f64)
    } else {
        s.parse().ok()
    }
}
fn index(s: &str) -> Option<usize> {
    numeric(s).filter(|v| v.is_finite() && *v >= 1. && v.fract() == 0.).map(|v| (v - 1.) as usize)
}
pub fn parse(source: &str) -> Result<Mesh, &'static str> {
    if source.len() > 32 * 1024 * 1024 {
        return Err("mesh bytes");
    }
    let face = |line: &str| line.starts_with("f ") || line.starts_with("f\t");
    let faces = source.lines().filter(|l| face(l)).count();
    if !(1..=450_000).contains(&faces) {
        return Err("mesh faces");
    }
    let (mut vertices, mut normals) = (Vec::<Point>::new(), Vec::<Point>::new());
    let (mut first, mut last) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let (mut extrema, mut body_extrema) = (None, None);
    let mut bodies: Vec<Body> = Vec::new();
    let mut name = String::new();
    let mut shade = color("");
    let mut triangles = Vec::with_capacity(faces);
    for line in source.lines() {
        if let Some(label) = line.strip_prefix("o ") {
            name = label.trim().into();
            shade = color(&name);
            body_extrema = None;
        } else if line.starts_with("v ")
            || line.starts_with("v\t")
            || line.starts_with("vn ")
            || line.starts_with("vn\t")
        {
            let mut words = line.split_whitespace();
            let normal = words.next() == Some("vn");
            let values = words.map(numeric).collect::<Option<Vec<_>>>().ok_or("mesh coordinate")?;
            let p: Point = values.try_into().map_err(|_| "mesh coordinate")?;
            if p.iter().any(|v| !v.is_finite() || v.abs() > 1e7) {
                return Err("mesh coordinate");
            }
            if normal {
                normals.push(p);
            } else {
                vertices.push(p);
                for axis in 0..3 {
                    first[axis] = first[axis].min(p[axis]);
                    last[axis] = last[axis].max(p[axis]);
                }
            }
        } else if face(line) {
            let indices = line.split_whitespace().skip(1).collect::<Vec<_>>();
            if indices.len() != 3 {
                return Err("mesh triangle");
            }
            let mut triangle = [Vertex { p: [0.; 3], n: [0.; 3], color: shade }; 3];
            let new_body = body_extrema.is_none();
            for (i, token) in indices.iter().enumerate() {
                let mut parts = token.split('/');
                let v = parts.next().and_then(index).and_then(|v| vertices.get(v)).ok_or("mesh vertex index")?;
                let _ = parts.next();
                let n = parts.next().and_then(index).and_then(|v| normals.get(v)).ok_or("mesh normal index")?;
                // Match the exact Float32 coordinates actually sent to Studio's renderer.
                let p = v.map(|v| v as f32 as f64);
                triangle[i] = Vertex { p, n: n.map(|v| v as f32 as f64), color: shade };
                extend(&mut extrema, p);
                extend(&mut body_extrema, p);
            }
            if new_body {
                bodies.push(Body { name: name.clone(), extrema: body_extrema.unwrap() });
            } else {
                bodies.last_mut().unwrap().extrema = body_extrema.unwrap();
            }
            triangles.push(triangle);
        }
    }
    let center = std::array::from_fn(|i| (first[i] + last[i]) / 2.);
    let radius = distance(last, center);
    if !(radius > 0. && radius.is_finite()) {
        return Err("mesh bounds");
    }
    Ok(Mesh { triangles, first, last, center, radius, extrema: extrema.ok_or("mesh extrema")?, bodies })
}
pub fn distance(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt()
}
pub fn section(mesh: &Mesh, axis: usize, position: f64, cancel: &AtomicBool) -> Vec<[Point; 2]> {
    let mut result = Vec::new();
    if axis > 2 || !position.is_finite() || !(position as f32).is_finite() {
        return result;
    }
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        if index % 1024 == 0 && cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let p = triangle.map(|v| v.p);
        if p.iter().flatten().any(|v| !v.is_finite()) {
            continue;
        }
        let d = p.map(|v| v[axis] - position);
        if d == [0.; 3] {
            continue;
        }
        let ab: Point = std::array::from_fn(|i| p[1][i] - p[0][i]);
        let ac: Point = std::array::from_fn(|i| p[2][i] - p[0][i]);
        if cross(ab, ac) == [0.; 3] {
            continue;
        }
        let mut cuts = Vec::with_capacity(2);
        for i in 0..3 {
            if d[i] == 0. {
                cuts.push(p[i]);
            }
        }
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (d[i] < 0. && d[j] > 0.) || (d[i] > 0. && d[j] < 0.) {
                let t = d[i] / (d[i] - d[j]);
                let mut cut: Point = std::array::from_fn(|k| p[i][k] + t * (p[j][k] - p[i][k]));
                cut[axis] = position;
                cuts.push(cut);
            }
        }
        if cuts.len() == 2 && cuts[0].map(|v| v as f32) != cuts[1].map(|v| v as f32) {
            result.push([cuts[0].map(|v| v as f32 as f64), cuts[1].map(|v| v as f32 as f64)]);
        }
    }
    result
}
pub fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    pub fn obj(points: &[[Point; 3]]) -> String {
        let mut s = String::from("vn 0 -1 0\n");
        for tri in points {
            for p in tri {
                s += &format!("v {} {} {}\n", p[0], p[1], p[2]);
            }
        }
        for i in 0..points.len() {
            s += &format!("f {}//1 {}//1 {}//1\n", i * 3 + 1, i * 3 + 2, i * 3 + 3);
        }
        s
    }
    pub fn cube() -> Mesh {
        let p = [
            [-1., -1., -1.],
            [1., -1., -1.],
            [1., 1., -1.],
            [-1., 1., -1.],
            [-1., -1., 1.],
            [1., -1., 1.],
            [1., 1., 1.],
            [-1., 1., 1.],
        ];
        let f = [
            [0, 1, 2],
            [0, 2, 3],
            [4, 6, 5],
            [4, 7, 6],
            [0, 5, 1],
            [0, 4, 5],
            [3, 2, 6],
            [3, 6, 7],
            [0, 3, 7],
            [0, 7, 4],
            [1, 6, 2],
            [1, 5, 6],
        ];
        parse(&obj(&f.map(|t| t.map(|i| p[i])))).unwrap()
    }
    #[test]
    fn parser_matches_float32_first_referenced_extrema_and_distinct_body_occurrences() {
        let source="v 100 0 0\nv 0.123456789 0 0\nv 2 1 0\nv 2 9 1\nvn 0 1 0\no tube\nf 2//1 3//1 4//1\no tube\nf 4//1 3//1 2//1\no \nf 3//1 4//1 2//1\n";
        let m = parse(source).unwrap();
        assert_eq!(m.first, [0.123456789, 0., 0.]);
        assert_eq!(m.last, [100., 9., 1.]);
        assert_eq!(m.extrema[1], [2., 1., 0.]);
        assert_eq!(m.bodies[1].extrema[1], [2., 9., 1.]);
        assert_eq!(m.extrema[0][0], 0.123456789_f64 as f32 as f64);
        assert_eq!(m.bodies.len(), 3);
        assert_eq!(m.bodies[2].name, "");
        assert_eq!(m.triangles[0][0].color, [0.22, 0.47, 0.39]);
    }
    #[test]
    fn malformed_unbounded_faces_coordinates_normals_and_indices_are_rejected() {
        let valid = obj(&[[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]]);
        assert!(parse(&valid).is_ok());
        assert!(parse(&valid.replace("3//1", "3.0//1e0").replace("v 1 0 0", "v 0x1 0 0")).is_ok());
        for invalid in [
            valid.replace("vn 0 -1 0", "vn NaN 0 0"),
            valid.replace("v 0 0 0", "v 10000001 0 0"),
            valid.replace("3//1", "9//1"),
            valid.replace("3//1", "3//2"),
            valid.replace("3//1", "3//1 1//1"),
            valid.replace("3//1", "3"),
            valid.replace("1//1", "-1//1"),
            "f 1 2 3\n".into(),
            "v 0 0 0\n".into(),
        ] {
            assert!(parse(&invalid).is_err());
        }
        assert!(parse(&"f 1//1 1//1 1//1\n".repeat(450001)).is_err());
        assert!(parse(&"#".repeat(32 * 1024 * 1024 + 1)).is_err());
    }
    #[test]
    fn section_matches_studio_crossings_edges_tangencies_and_no_epsilon_expansion() {
        let cases = [
            ([[-1., 0., 0.], [1., 2., 0.], [1., 0., 2.]], vec![[[0., 1., 0.], [0., 0., 1.]]]),
            ([[0., 0., 0.], [-1., 2., 0.], [1., 0., 2.]], vec![[[0., 0., 0.], [0., 1., 1.]]]),
            ([[0., 0., 0.], [0., 2., 0.], [1., 0., 2.]], vec![[[0., 0., 0.], [0., 2., 0.]]]),
            ([[0., 0., 0.], [1., 2., 0.], [1., 0., 2.]], vec![]),
            ([[0., 0., 0.], [0., 2., 0.], [0., 0., 2.]], vec![]),
            ([[-1., 0., 0.], [0., 0., 0.], [1., 0., 0.]], vec![]),
            ([[1e-7, 0., 0.], [1., 2., 0.], [1., 0., 2.]], vec![]),
        ];
        let cancel = AtomicBool::new(false);
        for (points, expected) in cases {
            let mesh = parse(&obj(&[points])).unwrap();
            assert_eq!(section(&mesh, 0, 0., &cancel), expected);
        }
        let mut mesh = cube();
        mesh.triangles[0][0].p[0] = f64::NAN;
        assert!(section(&mesh, 0, 0., &cancel).iter().flatten().flatten().all(|v| v.is_finite()));
        assert!(section(&mesh, 3, 0., &cancel).is_empty());
        assert!(section(&mesh, 0, f64::INFINITY, &cancel).is_empty());
    }
    #[test]
    fn cube_sections_have_all_edges_and_exact_perimeters_on_every_axis() {
        let mesh = cube();
        let cancel = AtomicBool::new(false);
        for axis in 0..3 {
            let segments = section(&mesh, axis, 0., &cancel);
            assert_eq!(segments.len(), 8);
            assert_eq!(segments.iter().map(|[a, b]| distance(*a, *b)).sum::<f64>(), 8.);
            assert!(section(&mesh, axis, 2., &cancel).is_empty());
        }
        assert!(section(&mesh, 0, 0., &AtomicBool::new(true)).is_empty());
    }
}
