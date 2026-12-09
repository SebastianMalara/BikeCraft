//! Phase 0(c) prototype: rebuild a BikeCraft STEP body plan with cadrum (OCCT 8.0.2)
//! and write one STEP file, following the construction used by `src/bikecraft/step_ocp.py`.
//!
//! Usage: `cadrum-step <plan.json> <out.step> [--report report.json]`

use cadrum::{Boundary, DVec3, Edge, Solid, Step, Unit, WriteAssembly};
use serde_json::{json, Value};
use std::f64::consts::TAU;
use std::time::Instant;

type R<T> = Result<T, String>;

fn e<E: std::fmt::Debug>(context: &str) -> impl Fn(E) -> String + '_ {
    move |err| format!("{context}: {err:?}")
}

// ------------------------------------------------------------------ plan access

fn num(v: &Value, what: &str) -> R<f64> {
    v.as_f64().ok_or_else(|| format!("{what}: expected a number"))
}

fn field<'a>(v: &'a Value, key: &str) -> R<&'a Value> {
    v.get(key).ok_or_else(|| format!("missing field `{key}`"))
}

fn fnum(v: &Value, key: &str) -> R<f64> {
    num(field(v, key)?, key)
}

fn vec3(v: &Value, what: &str) -> R<DVec3> {
    let a = v.as_array().filter(|a| a.len() == 3).ok_or_else(|| format!("{what}: expected [x,y,z]"))?;
    Ok(DVec3::new(num(&a[0], what)?, num(&a[1], what)?, num(&a[2], what)?))
}

fn fvec(v: &Value, key: &str) -> R<DVec3> {
    vec3(field(v, key)?, key)
}

fn arr<'a>(v: &'a Value, key: &str) -> R<&'a Vec<Value>> {
    field(v, key)?.as_array().ok_or_else(|| format!("`{key}`: expected an array"))
}

// --------------------------------------------------------------------- geometry

fn radial_seed(axis: DVec3) -> DVec3 {
    let seed = if axis.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    (seed - axis * seed.dot(axis)).normalize()
}

fn rotate(vector: DVec3, axis: DVec3, angle: f64) -> DVec3 {
    let (s, c) = angle.sin_cos();
    vector * c + axis.cross(vector) * s + axis * (axis.dot(vector) * (1.0 - c))
}

/// Number of interpolation points for an ellipse. cadrum 0.9.3 has no ellipse edge.
const ELLIPSE_POINTS: usize = 96;

/// Ellipse with semi-axis `a` along `u` and `b` along `v`, approximated by a periodic cubic
/// B-spline through `ELLIPSE_POINTS` exact points (cadrum has no analytic ellipse constructor).
fn ellipse(origin: DVec3, u: DVec3, v: DVec3, a: f64, b: f64) -> R<Edge> {
    let pts: Vec<DVec3> = (0..ELLIPSE_POINTS)
        .map(|i| {
            let t = TAU * i as f64 / ELLIPSE_POINTS as f64;
            origin + u * (a * t.cos()) + v * (b * t.sin())
        })
        .collect();
    Edge::bspline(pts.iter(), Boundary::Periodic).map_err(e("ellipse bspline"))
}

#[derive(Clone, Copy)]
struct Section {
    round: bool,
    a: f64,
    b: f64,
    wall: f64,
}

fn section_of(v: &Value) -> R<Section> {
    let kind = field(v, "kind")?.as_str().unwrap_or("");
    Ok(Section {
        round: kind == "round",
        a: fnum(v, "width_mm")? / 2.0,
        b: fnum(v, "height_mm")? / 2.0,
        wall: fnum(v, "wall_mm")?,
    })
}

/// The two loops (outer, bore) of an annular section in the plane through `origin`.
fn annulus(s: Section, origin: DVec3, tangent: DVec3, u: DVec3, v: DVec3) -> R<Vec<Edge>> {
    let mut loops = Vec::new();
    for w in [0.0, s.wall] {
        let (a, b) = (s.a - w, s.b - w);
        loops.push(if s.round {
            Edge::circle(a, tangent).map_err(e("circle"))?.translate(origin)
        } else {
            ellipse(origin, u, v, a, b)?
        });
    }
    Ok(loops)
}

fn fuse(a: &Solid, b: &Solid) -> R<Solid> {
    (a + b).build().map_err(e("fuse"))?.clean().map_err(e("clean after fuse"))
}

fn cut(a: &Solid, b: &Solid) -> R<Solid> {
    (a - b).build().map_err(e("cut"))?.clean().map_err(e("clean after cut"))
}

// ------------------------------------------------------------------ body kinds

fn make_revolution(b: &Value) -> R<Solid> {
    let origin = fvec(b, "start")?;
    let axis = if b.get("axis").is_some() {
        fvec(b, "axis")?.normalize()
    } else {
        (fvec(b, "end")? - origin).normalize()
    };
    revolve_profile(origin, axis, arr(b, "profile")?.iter().map(|p| Ok((num(&p[0], "station")?, num(&p[1], "radius")?))).collect::<R<Vec<_>>>()?)
}

fn revolve_profile(origin: DVec3, axis: DVec3, profile: Vec<(f64, f64)>) -> R<Solid> {
    let radial = radial_seed(axis);
    let pts: Vec<DVec3> = profile.iter().map(|&(s, r)| origin + axis * s + radial * r).collect();
    let edges = Edge::polygon(pts.iter()).map_err(e("profile polygon"))?;
    Solid::revolve(edges.iter(), origin, axis, TAU).map_err(e("revolve"))
}

fn make_bb_shell(b: &Value) -> R<Solid> {
    let (w, d, bore) = (fnum(b, "width")?, fnum(b, "diameter")?, fnum(b, "bore")?);
    revolve_profile(DVec3::new(0.0, -w / 2.0, 0.0), DVec3::Y, vec![(0.0, d / 2.0), (w, d / 2.0), (w, bore / 2.0), (0.0, bore / 2.0)])
}

fn make_fitted_tube(b: &Value) -> R<Solid> {
    let mut solid = make_revolution(b)?;
    for c in arr(b, "cuts")? {
        let (start, end) = (fvec(c, "start_mm")?, fvec(c, "end_mm")?);
        let d = arr(c, "outside_diameters_mm")?;
        let (r1, r2) = (num(&d[0], "d")? / 2.0, num(&d[1], "d")? / 2.0);
        let tool = if r1 == r2 { Solid::cylinder(r1, end - start) } else { Solid::cone(r1, r2, end - start) };
        solid = cut(&solid, &tool.translate(start))?;
    }
    Ok(solid)
}

enum Seg {
    Line { start: DVec3, end: DVec3, u: DVec3, v: DVec3, tangent: DVec3 },
    Arc { centre: DVec3, normal: DVec3, angle: f64, origin: DVec3, u: DVec3, v: DVec3, tangent: DVec3 },
}

/// One prism per line segment and one revolved annulus per arc, fused (as `_make_sweep`).
fn sweep(section: Section, segs: &[Seg]) -> R<Solid> {
    let mut result: Option<Solid> = None;
    for seg in segs {
        let piece = match seg {
            Seg::Line { start, end, u, v, tangent } => {
                let loops = annulus(section, *start, *tangent, *u, *v)?;
                Solid::extrude(loops.iter(), *end - *start).map_err(e("extrude segment"))?
            }
            Seg::Arc { centre, normal, angle, origin, u, v, tangent } => {
                let loops = annulus(section, *origin, *tangent, *u, *v)?;
                Solid::revolve(loops.iter(), *centre, *normal, *angle).map_err(e("revolve segment"))?
            }
        };
        result = Some(match result {
            None => piece,
            Some(acc) => fuse(&acc, &piece)?,
        });
    }
    result.ok_or_else(|| "empty sweep".to_string())
}

fn make_bent_tube(b: &Value) -> R<Solid> {
    let s = arr(b, "samples")?;
    let p = |i: usize| vec3(&s[i], "sample");
    let (start, entry, exit, end) = (p(0)?, p(1)?, p(s.len() - 2)?, p(s.len() - 1)?);
    let (radius, diameter, wall) = (fnum(b, "radius")?, fnum(b, "diameter")?, fnum(b, "wall")?);
    let incoming = (entry - start).normalize();
    let outgoing = (end - exit).normalize();
    let turn = incoming.cross(outgoing);
    let angle = turn.length().atan2(incoming.dot(outgoing));
    let normal = turn.normalize();
    let centre = entry + normal.cross(incoming) * radius;
    let u = radial_seed(incoming);
    let v = incoming.cross(u);
    let section = Section { round: true, a: diameter / 2.0, b: diameter / 2.0, wall };
    sweep(
        section,
        &[
            Seg::Line { start, end: entry, u, v, tangent: incoming },
            Seg::Arc { centre, normal, angle, origin: entry, u, v, tangent: incoming },
            Seg::Line { start: exit, end, u: rotate(u, normal, angle), v: rotate(v, normal, angle), tangent: outgoing },
        ],
    )
}

fn make_custom_fillet(b: &Value) -> R<Solid> {
    let mut section = None;
    let mut segs = Vec::new();
    for sg in arr(b, "segments")? {
        let st = field(sg, "station")?;
        section.get_or_insert(section_of(field(st, "section")?)?);
        let (origin, u, v, tangent) = (fvec(st, "origin_mm")?, fvec(st, "axis_u")?, fvec(st, "axis_v")?, fvec(st, "tangent")?);
        match field(sg, "kind")?.as_str() {
            Some("line") => segs.push(Seg::Line { start: fvec(sg, "start_mm")?, end: fvec(sg, "end_mm")?, u, v, tangent }),
            Some("arc") => segs.push(Seg::Arc {
                centre: fvec(sg, "center_mm")?,
                normal: fvec(sg, "normal")?,
                angle: fnum(sg, "angle_rad")?,
                origin,
                u,
                v,
                tangent,
            }),
            other => return Err(format!("unsupported segment {other:?}")),
        }
    }
    sweep(section.ok_or("no segments")?, &segs)
}

fn make_oval_loft(b: &Value) -> R<Solid> {
    let mut outer = Vec::new();
    let mut inner = Vec::new();
    for st in arr(b, "stations")? {
        let (origin, u, v) = (fvec(st, "origin_mm")?, fvec(st, "axis_u")?, fvec(st, "axis_v")?);
        let s = section_of(field(st, "section")?)?;
        outer.push(vec![ellipse(origin, u, v, s.a, s.b)?]);
        inner.push(vec![ellipse(origin, u, v, s.a - s.wall, s.b - s.wall)?]);
    }
    let hull = Solid::loft(outer.iter().map(|w| w.iter()), true).map_err(e("loft outer"))?;
    let core = Solid::loft(inner.iter().map(|w| w.iter()), true).map_err(e("loft inner"))?;
    cut(&hull, &core)
}

/// Outline wire (outer or inner) of one section plane as edges.
fn outline(plane: &Value, key: &str) -> R<Vec<Edge>> {
    let (origin, u, v) = (fvec(plane, "origin_mm")?, fvec(plane, "axis_u")?, fvec(plane, "axis_v")?);
    let world = |p: &Value| -> R<DVec3> { Ok(origin + u * num(&p[0], "x")? + v * num(&p[1], "y")?) };
    let mut edges = Vec::new();
    for ed in arr(plane, key)? {
        match field(ed, "kind")?.as_str() {
            Some("line") => edges.push(Edge::line(world(field(ed, "start")?)?, world(field(ed, "end")?)?).map_err(e("line"))?),
            Some("arc") => {
                let c = field(ed, "center")?;
                let (cx, cy) = (num(&c[0], "cx")?, num(&c[1], "cy")?);
                let (r, a0, sw) = (fnum(ed, "radius")?, fnum(ed, "start_deg")?.to_radians(), fnum(ed, "sweep_deg")?.to_radians());
                let at = |t: f64| origin + u * (cx + r * t.cos()) + v * (cy + r * t.sin());
                edges.push(Edge::arc_3pts(at(a0), at(a0 + sw / 2.0), at(a0 + sw)).map_err(e("arc"))?);
            }
            Some("ellipse") => edges.push(ellipse(origin, u, v, fnum(ed, "a")?, fnum(ed, "b")?)?),
            Some("spline") => {
                let mut pts = arr(ed, "points")?.iter().map(world).collect::<R<Vec<_>>>()?;
                if pts.len() > 1 && pts[0].distance(*pts.last().unwrap()) < 1e-9 {
                    pts.pop();
                }
                edges.push(Edge::bspline(pts.iter(), Boundary::Periodic).map_err(e("spline"))?);
            }
            other => return Err(format!("unsupported outline edge {other:?}")),
        }
    }
    Ok(edges)
}

fn make_section_loft(b: &Value) -> R<Solid> {
    let planes = arr(b, "sections")?;
    let mut result: Option<Solid> = None;
    for piece in arr(b, "pieces")? {
        let first = field(piece, "first")?.as_u64().ok_or("first")? as usize;
        let last = field(piece, "last")?.as_u64().ok_or("last")? as usize;
        let chain = &planes[first..=last];
        let mode = field(piece, "mode")?.as_str().unwrap_or("");
        let solid = if mode == "revolve" {
            let mut loops = outline(&chain[0], "outer")?;
            loops.extend(outline(&chain[0], "inner")?);
            Solid::revolve(loops.iter(), fvec(piece, "center_mm")?, fvec(piece, "normal")?, fnum(piece, "angle_rad")?).map_err(e("revolve bend"))?
        } else {
            let ruled = mode == "ruled";
            let outer = chain.iter().map(|p| outline(p, "outer")).collect::<R<Vec<_>>>()?;
            let inner = chain.iter().map(|p| outline(p, "inner")).collect::<R<Vec<_>>>()?;
            let hull = Solid::loft(outer.iter().map(|w| w.iter()), ruled).map_err(e("loft outer"))?;
            let core = Solid::loft(inner.iter().map(|w| w.iter()), ruled).map_err(e("loft inner"))?;
            cut(&hull, &core)?
        };
        result = Some(match result {
            None => solid,
            Some(acc) => fuse(&acc, &solid)?,
        });
    }
    result.ok_or_else(|| "no pieces".to_string())
}

fn make_plate(b: &Value, dropout: bool) -> R<Solid> {
    let (origin, x, y) = (fvec(b, if dropout { "origin" } else { "origin_mm" })?, fvec(b, "x_axis")?.normalize(), fvec(b, "y_axis")?.normalize());
    let normal = if dropout { x.cross(y) } else { fvec(b, "normal_axis")?.normalize() };
    let (length, height, thickness) = if dropout {
        (fnum(b, "length")?, fnum(b, "height")?, fnum(b, "thickness")?)
    } else {
        (fnum(b, "length_mm")?, fnum(b, "height_mm")?, fnum(b, "thickness_mm")?)
    };
    let holes: Vec<(f64, f64, f64)> = if dropout {
        vec![(0.0, 0.0, fnum(b, "hole_diameter")?)]
    } else {
        arr(b, "holes")?.iter().map(|h| Ok((fnum(h, "x_mm")?, fnum(h, "y_mm")?, fnum(h, "diameter_mm")?))).collect::<R<_>>()?
    };
    let corners: Vec<DVec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(sx, sy)| origin + x * (sx * length / 2.0) + y * (sy * height / 2.0))
        .collect();
    let edges = Edge::polygon(corners.iter()).map_err(e("plate polygon"))?;
    let mut plate = Solid::extrude(edges.iter(), normal * thickness).map_err(e("extrude plate"))?;
    for (hx, hy, d) in holes {
        let centre = origin + x * hx + y * hy;
        let tool = Solid::cylinder(d / 2.0, normal * (thickness + 2.0)).translate(centre - normal);
        plate = cut(&plate, &tool)?;
    }
    Ok(plate)
}

fn make_open_bucket(b: &Value) -> R<Solid> {
    let (lo, hi, wall) = (fvec(b, "min_mm")?, fvec(b, "max_mm")?, fnum(b, "wall_mm")?);
    let outer = Solid::cube(lo, hi);
    let cavity = Solid::cube(lo + DVec3::splat(wall), DVec3::new(hi.x - wall, hi.y - wall, hi.z + 1.0));
    cut(&outer, &cavity)
}

fn make_body(b: &Value) -> R<Solid> {
    match field(b, "kind")?.as_str().unwrap_or("") {
        "revolution" => make_revolution(b),
        "fitted_tube" => make_fitted_tube(b),
        "bb_shell" => make_bb_shell(b),
        "bent_tube" => make_bent_tube(b),
        "custom_fillet" => make_custom_fillet(b),
        "oval_loft" => make_oval_loft(b),
        "section_loft" => make_section_loft(b),
        "dropout_plate" => make_plate(b, true),
        "mounting_plate" => make_plate(b, false),
        "open_bucket" => make_open_bucket(b),
        other => Err(format!("unsupported body kind {other:?}")),
    }
}

// ----------------------------------------------------------------------- output

/// cadrum 0.9.3 cannot name solids, so the names are patched into the STEP text:
/// the n-th `MANIFOLD_SOLID_BREP('',` becomes `MANIFOLD_SOLID_BREP('<name>',`.
/// (Prototype shortcut; relies on OCCT writing solids in input order.)
fn name_solids(step: &str, names: &[String]) -> (String, usize) {
    let marker = "MANIFOLD_SOLID_BREP('',";
    let mut out = String::with_capacity(step.len() + names.len() * 16);
    let mut rest = step;
    let mut count = 0;
    while let Some(pos) = rest.find(marker) {
        out.push_str(&rest[..pos]);
        let name = names.get(count).map(|n| n.replace('\'', "")).unwrap_or_default();
        out.push_str(&format!("MANIFOLD_SOLID_BREP('{name}',"));
        rest = &rest[pos + marker.len()..];
        count += 1;
    }
    out.push_str(rest);
    (out, count)
}

fn run() -> R<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: cadrum-step <plan.json> <out.step> [--report report.json]".into());
    }
    let report_path = args.iter().position(|a| a == "--report").and_then(|i| args.get(i + 1));
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(&args[0]).map_err(e("read plan"))?).map_err(e("parse plan"))?;

    let total = Instant::now();
    let mut solids = Vec::new();
    let mut names = Vec::new();
    let mut rows = Vec::new();
    let mut failures = Vec::new();
    for body in arr(&plan, "bodies")? {
        let name = field(body, "name")?.as_str().unwrap_or("").to_string();
        let kind = field(body, "kind")?.as_str().unwrap_or("").to_string();
        let t = Instant::now();
        match make_body(body) {
            Ok(solid) => {
                let ms = t.elapsed().as_secs_f64() * 1e3;
                let [lo, hi] = solid.bounding_box();
                println!("{name:<24} {kind:<14} volume {:>14.4} mm3  build {ms:>8.1} ms", solid.volume());
                rows.push(json!({"name": name, "kind": kind, "volume_mm3": solid.volume(), "bbox_mm": [lo.to_array(), hi.to_array()], "build_ms": ms}));
                names.push(name);
                solids.push(solid);
            }
            Err(err) => {
                println!("{name:<24} {kind:<14} FAILED: {err}");
                failures.push(json!({"name": name, "kind": kind, "error": err}));
            }
        }
    }
    let build_s = total.elapsed().as_secs_f64();

    let t = Instant::now();
    let mut bytes = Vec::new();
    Solid::write_step(solids.iter(), &mut bytes, Step { assembly: WriteAssembly::Off, unit: Unit::Millimeter }).map_err(e("write_step"))?;
    let (text, named) = name_solids(&String::from_utf8_lossy(&bytes), &names);
    std::fs::write(&args[1], text).map_err(e("write file"))?;
    let write_s = t.elapsed().as_secs_f64();

    // Re-import in cadrum.
    let mut file = std::fs::File::open(&args[1]).map_err(e("reopen"))?;
    let back = Solid::read_step(&mut file, Step::default()).map_err(e("read_step"))?;
    let volume: f64 = solids.iter().map(Solid::volume).sum();
    let back_volume: f64 = back.iter().map(Solid::volume).sum();
    println!(
        "\nbodies built {}/{}  failures {}  total volume {volume:.3} mm3\nre-import in cadrum: {} solids, volume {back_volume:.3} mm3 (delta {:.4} %)\nnamed solids in file: {named}\nbuild {build_s:.3} s, write {write_s:.3} s, total {:.3} s",
        solids.len(),
        arr(&plan, "bodies")?.len(),
        failures.len(),
        back.len(),
        100.0 * (back_volume - volume) / volume,
        total.elapsed().as_secs_f64()
    );
    if let Some(path) = report_path {
        let report = json!({"bodies": rows, "failures": failures, "build_seconds": build_s, "write_seconds": write_s,
            "total_volume_mm3": volume, "reimport_solids": back.len(), "reimport_volume_mm3": back_volume});
        std::fs::write(path, serde_json::to_string_pretty(&report).map_err(e("report"))?).map_err(e("write report"))?;
    }
    if failures.is_empty() { Ok(()) } else { Err(format!("{} bodies failed", failures.len())) }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
