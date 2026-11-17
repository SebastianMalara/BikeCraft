//! Side-view tube outlines from the core SVG, for selection and highlighting.
use eframe::egui;
use resvg::tiny_skia::{PathSegment, Point};

pub struct Outline {
    pub role: usize,
    pub points: Vec<egui::Pos2>,
}
impl Outline {
    pub fn contains(&self, p: egui::Pos2) -> bool {
        let mut inside = false;
        for (a, b) in self.points.iter().zip(self.points.iter().cycle().skip(1)).take(self.points.len()) {
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }
}

pub fn outlines(svg: &str) -> Vec<Outline> {
    outlines_for(svg, "data-tube", &super::profile::ROLES)
}

pub fn outlines_for(svg: &str, attribute: &str, roles: &[&str]) -> Vec<Outline> {
    let mut marked = String::new();
    let mut ids = Vec::new();
    for (index, part) in svg.split('<').enumerate() {
        if index == 0 {
            marked.push_str(part);
            continue;
        }
        marked.push('<');
        if let Some(tail) = part.strip_prefix("g ") {
            let tag = part.split('>').next().unwrap_or_default();
            if let Some(role) = roles.iter().position(|role| tag.contains(&format!("{attribute}=\"{role}\""))) {
                let id = format!("native-frame-tube-{}", ids.len());
                marked.push_str(&format!("g id=\"{id}\" "));
                marked.push_str(tail);
                ids.push((id, role));
                continue;
            }
        }
        marked.push_str(part);
    }
    let Ok(tree) = usvg::Tree::from_str(&marked, &usvg::Options::default()) else { return Vec::new() };
    // usvg's absolute transforms include the root viewBox-to-viewport mapping.
    // CanvasView takes the core's original drawing millimetres instead.
    let Some(view) = crate::drawing::ViewBox::parse(svg) else { return Vec::new() };
    let scale = (tree.size().width() / view.width).min(tree.size().height() / view.height);
    let to_drawing = resvg::tiny_skia::Transform::from_row(
        1.0 / scale,
        0.0,
        0.0,
        1.0 / scale,
        view.x - (tree.size().width() / scale - view.width) / 2.0,
        view.y - (tree.size().height() / scale - view.height) / 2.0,
    );
    let mut result = Vec::new();
    for (id, role) in ids {
        if let Some(node) = tree.node_by_id(&id) {
            paths(node, role, to_drawing, &mut result);
        }
    }
    result
}

fn paths(node: &usvg::Node, role: usize, to_drawing: resvg::tiny_skia::Transform, out: &mut Vec<Outline>) {
    match node {
        usvg::Node::Group(group) => {
            for child in group.children() {
                paths(child, role, to_drawing, out)
            }
        }
        usvg::Node::Path(path) => {
            // Catalogue tubes are stroked centreline polylines; custom tubes
            // are filled sweep outlines. Pick their visible material in both cases.
            let geometry = if path.fill().is_some() {
                Some(path.data().clone())
            } else {
                path.stroke().and_then(|stroke| {
                    path.data().stroke(
                        &resvg::tiny_skia::Stroke {
                            width: stroke.width().get(),
                            line_cap: resvg::tiny_skia::LineCap::Round,
                            line_join: resvg::tiny_skia::LineJoin::Round,
                            ..Default::default()
                        },
                        1.0,
                    )
                })
            };
            let Some(path) = geometry
                .and_then(|geometry| geometry.transform(path.abs_transform()))
                .and_then(|geometry| geometry.transform(to_drawing))
            else {
                return;
            };
            let mut points = Vec::new();
            let mut last = Point::from_xy(0.0, 0.0);
            for segment in path.segments() {
                match segment {
                    PathSegment::MoveTo(p) => {
                        if points.len() > 2 {
                            out.push(Outline { role, points: std::mem::take(&mut points) });
                        }
                        points.push(egui::pos2(p.x, p.y));
                        last = p;
                    }
                    PathSegment::LineTo(p) => {
                        points.push(egui::pos2(p.x, p.y));
                        last = p;
                    }
                    PathSegment::QuadTo(a, b) => {
                        for i in 1..=16 {
                            let t = i as f32 / 16.0;
                            let u = 1.0 - t;
                            points.push(egui::pos2(
                                u * u * last.x + 2.0 * u * t * a.x + t * t * b.x,
                                u * u * last.y + 2.0 * u * t * a.y + t * t * b.y,
                            ));
                        }
                        last = b;
                    }
                    PathSegment::CubicTo(a, b, c) => {
                        for i in 1..=16 {
                            let t = i as f32 / 16.0;
                            let u = 1.0 - t;
                            points.push(egui::pos2(
                                u * u * u * last.x + 3.0 * u * u * t * a.x + 3.0 * u * t * t * b.x + t * t * t * c.x,
                                u * u * u * last.y + 3.0 * u * u * t * a.y + 3.0 * u * t * t * b.y + t * t * t * c.y,
                            ));
                        }
                        last = c;
                    }
                    PathSegment::Close => {
                        if points.len() > 2 {
                            out.push(Outline { role, points: std::mem::take(&mut points) });
                        }
                    }
                }
            }
            if points.len() > 2 {
                out.push(Outline { role, points });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_tubes_are_pickable_without_picking_empty_bounding_box_space() {
        let project = crate::project::road();
        let outlines = outlines(project.preview()["svg"].as_str().unwrap());
        for role in 0..3 {
            assert!(outlines.iter().any(|path| path.role == role), "{role}");
        }
        let top = outlines.iter().find(|path| path.role == 0).unwrap();
        let centre = top.points.iter().fold(egui::Vec2::ZERO, |sum, p| sum + p.to_vec2()) / top.points.len() as f32;
        assert!(top.contains(centre.to_pos2()));
        assert!(!top.contains(egui::pos2(-900.0, -900.0)));
        // A centroid alone cannot catch an untranslated root viewBox: witness
        // the actual material in frame millimetres as well.
        assert!(outlines.iter().any(|path| path.role == 0 && path.contains(egui::pos2(120.0, -505.0))));
        assert!(outlines.iter().any(|path| path.role == 1 && path.contains(egui::pos2(200.0, -220.0))));
        assert!(outlines.iter().any(|path| path.role == 2 && path.contains(egui::pos2(-70.0, -235.0))));
    }

    #[test]
    fn custom_profiles_remain_in_frame_coordinates() {
        use super::super::profile::{self, Draft};
        for kind in profile::KINDS {
            let mut project = crate::project::road();
            let mut draft = Draft::initial(
                "top_tube",
                &project.preview()["effective_geometry"],
                &project.engine().resources().tubes,
            );
            draft.kind = kind.into();
            for section in &mut draft.sections {
                section.width = 30.0;
                section.height = 50.0;
                section.wall = 1.0;
                section.corner = 3.0;
            }
            let changes = profile::override_changes(
                &project.preview()["effective_geometry"],
                "top_tube",
                Some(draft.value().unwrap()),
            );
            project.edit("project.geometry", serde_json::json!({"changes":changes}), None).unwrap();
            let outlines = outlines(project.preview()["svg"].as_str().unwrap());
            assert!(outlines.iter().any(|path| path.role == 0 && path.contains(egui::pos2(120.0, -505.0))), "{kind}");
            assert!(
                !outlines.iter().any(|path| path.role == 0 && path.contains(egui::pos2(120.0, -100.0))),
                "empty space under {kind}"
            );
        }
    }
}
