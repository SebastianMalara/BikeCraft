//! Cut the same one-wall prism as STEP. Clip only the triangles under the
//! tool, then join the resulting outer and inner rims on each tool face.
use super::*;
use crate::{Shape, WallHole};

const EPS: f64 = 1e-8;
type Edge = [Vector; 2];

fn edges(p: &[Vector]) -> impl Iterator<Item = Edge> + '_ {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(&a, &b)| [a, b])
}

fn near(a: Vector, b: Vector) -> bool {
    length(sub(a, b)) < EPS
}

struct Plane {
    origin: Vector,
    normal: Vector,
}

impl Plane {
    fn distance(&self, p: Vector) -> f64 {
        dot(sub(p, self.origin), self.normal)
    }

    fn contains(&self, [a, b]: Edge) -> bool {
        self.distance(a).abs() < EPS && self.distance(b).abs() < EPS
    }
}

fn sides(h: &WallHole) -> MeshResult<Vec<Plane>> {
    let x = unit(sub(h.long_axis, scale(h.axis, dot(h.axis, h.long_axis))))?;
    let basis = [x, cross(h.axis, x)];
    let rim: Vec<_> = h
        .outline(8)
        .into_iter()
        .map(|p| basis_point(h.center_mm, basis, p))
        .collect();
    edges(&rim)
        .map(|[a, b]| {
            Ok(Plane {
                origin: a,
                normal: unit(cross(sub(b, a), h.axis))?,
            })
        })
        .collect()
}

fn clip(tri: [Vector; 3], planes: &[Plane]) -> Vec<Vector> {
    // Reject untouched facets before allocating the clip buffers.
    if planes
        .iter()
        .any(|side| tri.iter().all(|&p| side.distance(p) > EPS))
    {
        return Vec::new();
    }
    let mut poly = tri.to_vec();
    let mut next = Vec::new();
    for plane in planes {
        next.clear();
        for [a, b] in edges(&poly) {
            let (da, db) = (plane.distance(a), plane.distance(b));
            if da <= EPS {
                next.push(a);
            }
            if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
                next.push(add(a, scale(sub(b, a), da / (da - db))));
            }
        }
        if next.len() < 3 {
            return Vec::new();
        }
        std::mem::swap(&mut poly, &mut next);
    }
    poly
}

fn triangle(mesh: &Builder, ids: &[u32; 3]) -> [Vector; 3] {
    ids.map(|i| mesh.positions[i as usize])
}

impl WallHole {
    /// Intersect the actual stock with the tool axis. The first pair of
    /// crossings measures local wall thickness along the tilted tool. Stop
    /// inside the bore, between the two walls, across the entire footprint.
    pub fn wall_span(&self, base: &Shape) -> MeshResult<(f64, f64)> {
        let mut mesh = Builder::default();
        primitives::build(&mut mesh, base)?;
        let planes = sides(self)?;
        let depth = |p| dot(sub(self.center_mm, p), self.axis);
        let mut hits = Vec::new();
        let mut spans = Vec::new();
        for ids in mesh.indices.as_chunks::<3>().0 {
            let tri = triangle(&mesh, ids);
            let poly = clip(tri, &planes);
            if poly.is_empty() {
                continue;
            }
            let [a, b, c] = tri;
            let n = cross(sub(b, a), sub(c, a));
            let d = dot(n, self.axis);
            if d.abs() > EPS
                && edges(&tri).all(|[p, q]| {
                    dot(cross(sub(q, p), sub(self.center_mm, p)), self.axis) * d.signum() >= -EPS
                })
            {
                hits.push(dot(n, sub(self.center_mm, a)) / d);
            }
            let z = poly.iter().copied().map(depth);
            spans.push((
                z.clone().fold(f64::INFINITY, f64::min),
                z.fold(f64::NEG_INFINITY, f64::max),
            ));
        }
        hits.sort_by(f64::total_cmp);
        hits.dedup_by(|a, b| (*a - *b).abs() < EPS);
        let error = "Tool does not cross one wall";
        let [outer, inner, rest @ ..] = hits.as_slice() else {
            return Err(error);
        };
        let mut near = *inner;
        let mut far = rest.first().copied().unwrap_or(near + self.length_mm + 2.);
        // Only a gap after the inner surface and before the far wall is safe.
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (lo, hi) in spans {
            if lo <= near + EPS {
                near = near.max(hi);
            } else {
                far = far.min(lo);
                break;
            }
        }
        if far - near < 2. * DEFAULT_TOLERANCE_MM || near <= 0. {
            return Err(error);
        }
        Ok((inner - outer, (near + far) / 2.))
    }
}

/// Follow oriented edges to close each remaining patch. On a tool side the
/// two skins end at the same corner; join those ends along the tool axis.
fn patches(
    mesh: &mut Builder,
    mut boundary: Vec<Edge>,
    normal: Vector,
    axis: Option<Vector>,
) -> MeshResult {
    let basis = radial_axes(normal)?;
    boundary.retain(|&[a, b]| !near(a, b));
    while let Some([a, b]) = boundary.pop() {
        let mut ring = vec![a];
        let mut end = b;
        while !near(a, end) {
            ring.push(end);
            if let Some(i) = boundary.iter().position(|e| near(end, e[0])) {
                end = boundary.swap_remove(i)[1];
            } else {
                let axis = axis.ok_or("Open cut boundary")?;
                let start = std::iter::once(a)
                    .chain(boundary.iter().map(|e| e[0]))
                    .filter(|&p| length(cross(sub(p, end), axis)) < EPS)
                    .min_by(|&p, &q| length(sub(p, end)).total_cmp(&length(sub(q, end))))
                    .ok_or("Cut does not reach the inner wall")?;
                end = start;
            }
        }
        if ring.len() < 3 {
            continue;
        }
        let xy = project(&ring, ring[0], basis);
        let reverse = crate::signed_area(&xy) < 0.;
        // A tool face can have several collinear points along each rim.
        // Fan from the interior when visible from every edge, so a later
        // intersecting slot never has to split a zero-area ear.
        if axis.is_some() {
            let center = scale(
                ring.iter().copied().fold([0.; 3], add),
                1. / ring.len() as f64,
            );
            let dir = if reverse { scale(normal, -1.) } else { normal };
            if edges(&ring).all(|[p, q]| dot(cross(sub(q, p), sub(center, p)), dir) > EPS) {
                let middle = mesh.vertex(center);
                let rim = mesh.ring(&ring);
                mesh.strip(&[middle], &rim, true);
                continue;
            }
        }
        primitives::face(mesh, &[xy], &[ring], reverse)?;
    }
    Ok(())
}

fn project(ring: &[Vector], origin: Vector, basis: [Vector; 2]) -> Vec<Point2> {
    ring.iter()
        .map(|&p| basis.map(|axis| dot(sub(p, origin), axis)))
        .collect()
}

fn trim(
    mesh: &mut Builder,
    tri: [Vector; 3],
    poly: &[Vector],
    planes: &[Plane],
    walls: &mut [Vec<Edge>],
) -> MeshResult {
    for edge in edges(poly) {
        if let Some(i) = planes.iter().position(|side| side.contains(edge)) {
            walls[i].push(edge);
        }
    }
    // A previous cut can leave collinear vertices on its rim. A fully
    // removed facet has no remaining skin to split or project.
    if poly == tri {
        return Ok(());
    }
    let [a, b, c] = tri;
    let n = unit(cross(sub(b, a), sub(c, a)))?;
    // Subtract the clipped spans from the three original edges. Each
    // new rim edge closes the retained skin and, reversed, the cut wall.
    let mut boundary = Vec::new();
    let mut shared = Vec::new();
    for [p, q] in edges(&tri) {
        let edge = Plane {
            origin: p,
            normal: unit(cross(n, sub(q, p)))?,
        };
        if let Some([u, v]) = edges(poly).find(|&e| edge.contains(e)) {
            shared.push([u, v]);
            boundary.extend([[p, u], [v, q]]);
        } else {
            boundary.push([p, q]);
        }
    }
    if !shared.is_empty() {
        for [p, q] in edges(poly) {
            if !shared.contains(&[p, q]) {
                boundary.push([q, p]);
            }
        }
        patches(mesh, boundary, n, None)
    } else {
        // A small hole can be wholly inside a single broad, flat facet.
        let basis = radial_axes(n)?;
        primitives::face(
            mesh,
            &[project(&tri, a, basis), project(poly, a, basis)],
            &[tri.to_vec(), poly.to_vec()],
            false,
        )
    }
}

pub(super) fn drill(mesh: &mut Builder, h: &WallHole) -> MeshResult {
    let planes = sides(h)?;
    let mut walls = vec![Vec::new(); planes.len()];
    let indices = std::mem::take(&mut mesh.indices);
    for ids in indices.as_chunks::<3>().0 {
        let tri = triangle(mesh, ids);
        let poly = clip(tri, &planes);
        if poly.is_empty() || dot(sub(h.center_mm, poly[0]), h.axis) > h.depth_mm {
            mesh.indices.extend(ids);
        } else {
            trim(mesh, tri, &poly, &planes, &mut walls)?;
        }
    }
    for (boundary, side) in walls.into_iter().zip(planes) {
        patches(mesh, boundary, side.normal, Some(h.axis))?;
    }
    Ok(())
}
