//! The CPU fallback when eframe has no wgpu state (tests and snapshots): the
//! visible triangles projected on the CPU, clipped by the section plane, shaded
//! per corner like the shader (`gpu.rs`) and painted back to front as one
//! `egui::Mesh`.

use egui::{ecolor, Color32, Pos2, Rect};

use super::{dot, Frame};

/// The light: from the upper left, slightly in front (camera space: right, up, toward).
pub(crate) const LIGHT: [f32; 3] = [-0.38, 0.62, 0.69];

/// Shade a linear colour for a camera-space normal (the shader's formula).
pub(crate) fn shade(color: [f32; 3], n: [f32; 3], front: bool) -> [f32; 3] {
    let n = if front { n } else { n.map(|v| -v) };
    let len = dot(n, n).sqrt().max(1e-6);
    let n = n.map(|v| v / len);
    let l = dot(n, LIGHT).max(0.0);
    let h = {
        let h = [LIGHT[0], LIGHT[1], LIGHT[2] + 1.0];
        let hl = dot(h, h).sqrt();
        h.map(|v| v / hl)
    };
    let spec = dot(n, h).max(0.0).powf(40.0) * 0.18;
    let k = if front { 1.0 } else { 0.5 };
    color.map(|c| ((c * (0.38 + 0.66 * l) + spec) * k).min(1.0))
}

fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| ecolor::linear_f32_from_gamma_u8((v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

fn color32(c: [f32; 3]) -> Color32 {
    let [r, g, b] = c.map(ecolor::gamma_u8_from_linear_f32);
    Color32::from_rgb(r, g, b)
}

/// One corner: screen position, depth toward the viewer, camera-space normal.
#[derive(Clone, Copy)]
struct Corner {
    at: Pos2,
    depth: f32,
    normal: [f32; 3],
    world: [f32; 3],
}

fn lerp(a: &Corner, b: &Corner, t: f32) -> Corner {
    Corner {
        at: a.at.lerp(b.at, t),
        depth: a.depth + (b.depth - a.depth) * t,
        normal: [0, 1, 2].map(|k| a.normal[k] + (b.normal[k] - a.normal[k]) * t),
        world: [0, 1, 2].map(|k| a.world[k] + (b.world[k] - a.world[k]) * t),
    }
}

pub(crate) fn paint(painter: &egui::Painter, work: Rect, f: &Frame) {
    let m = &*f.model;
    let v = &f.view;
    let plane = f.section.plane();
    // Project every vertex once.
    let corners: Vec<Corner> = m
        .vertices
        .iter()
        .map(|p| {
            let world = [p[0], p[1], p[2]];
            let (at, depth) = v.project(world);
            let n = [p[3], p[4], p[5]];
            Corner { at, depth, normal: [dot(v.right, n), dot(v.up, n), dot(v.toward, n)], world }
        })
        .collect();
    let mut polys: Vec<(f32, [f32; 3], Vec<Corner>)> = Vec::new();
    for (bi, b) in m.bodies.iter().enumerate() {
        if !f.visible[bi] {
            continue;
        }
        let color = linear(f.color(bi));
        for t in (b.start..b.start + b.count).step_by(3) {
            let tri = [0, 1, 2].map(|k| corners[m.indices[t + k] as usize]);
            if !Rect::from_points(&tri.map(|c| c.at)).intersects(work) {
                continue;
            }
            let poly: Vec<Corner> = match plane {
                None => tri.to_vec(),
                Some((n, w)) => {
                    // Keep the side where n · p ≤ w (Sutherland–Hodgman, one plane).
                    let mut out = Vec::with_capacity(4);
                    for i in 0..3 {
                        let (a, b) = (&tri[i], &tri[(i + 1) % 3]);
                        let (da, db) = (dot(n, a.world) - w, dot(n, b.world) - w);
                        if da <= 0.0 {
                            out.push(*a);
                        }
                        if (da <= 0.0) != (db <= 0.0) {
                            out.push(lerp(a, b, da / (da - db)));
                        }
                    }
                    out
                }
            };
            if poly.len() < 3 {
                continue;
            }
            let depth = poly.iter().map(|c| c.depth).sum::<f32>() / poly.len() as f32;
            polys.push((depth, color, poly));
        }
    }
    // Back to front: farthest (smallest depth toward the viewer) first.
    polys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut mesh = egui::Mesh::default();
    for (_, color, poly) in &polys {
        let (p0, p1, p2) = (poly[0].at, poly[1].at, poly[2].at);
        // Screen y points down: counter-clockwise from outside turns clockwise.
        let front = (p1 - p0).x * (p2 - p0).y - (p1 - p0).y * (p2 - p0).x < 0.0;
        let base = mesh.vertices.len() as u32;
        for c in poly {
            mesh.colored_vertex(c.at, color32(shade(*color, c.normal, front)));
        }
        for k in 1..poly.len() as u32 - 1 {
            mesh.add_triangle(base, base + k, base + k + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}
