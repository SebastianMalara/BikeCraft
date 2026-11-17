//! Hit regions come from the core's projected SVG, in every supported view.
use eframe::egui;

use crate::area::CanvasView;

pub struct Hit {
    pub request: String,
    pub rect: egui::Rect,
    mask: Vec<u8>,
    width: u32,
    height: u32,
}

impl Hit {
    pub fn screen(&self, canvas: &CanvasView) -> egui::Rect {
        egui::Rect::from_two_pos(
            canvas.to_screen((f64::from(self.rect.left()), -f64::from(self.rect.top()))),
            canvas.to_screen((f64::from(self.rect.right()), -f64::from(self.rect.bottom()))),
        )
    }

    pub fn contains(&self, canvas: &CanvasView, pointer: egui::Pos2) -> bool {
        let rect = self.screen(canvas);
        if !rect.expand(3.0).contains(pointer) {
            return false;
        }
        let x = (pointer.x - rect.left()) / rect.width() * self.width as f32;
        let y = (pointer.y - rect.top()) / rect.height() * self.height as f32;
        let dx = (3.0 / rect.width() * self.width as f32).ceil().clamp(1.0, 8.0) as i32;
        let dy = (3.0 / rect.height() * self.height as f32).ceil().clamp(1.0, 8.0) as i32;
        for row in (y.floor() as i32 - dy).max(0)..=(y.ceil() as i32 + dy).min(self.height as i32 - 1) {
            for column in (x.floor() as i32 - dx).max(0)..=(x.ceil() as i32 + dx).min(self.width as i32 - 1) {
                if self.mask[row as usize * self.width as usize + column as usize] > 0 {
                    return true;
                }
            }
        }
        false
    }
}

pub fn hits(svg: &str) -> Vec<Hit> {
    let mut marked = String::new();
    let mut targets = Vec::new();
    for (index, part) in svg.split('<').enumerate() {
        if index == 0 {
            marked.push_str(part);
            continue;
        }
        marked.push('<');
        if let Some((element, rest)) =
            part.split_once(' ').filter(|(element, _)| ["g", "circle", "polyline"].contains(element))
        {
            let tag = part.split('>').next().unwrap_or_default();
            if !tag.contains("visibility=\"hidden\"") {
                let request = ["accessory", "rack", "pump", "fender", "cargo", "cable-guide", "cable-route"]
                    .into_iter()
                    .find_map(|family| {
                        let value = tag.split_once(&format!("data-{family}=\""))?.1.split('"').next()?;
                        Some(match family {
                            "accessory" => format!("accessory:{value}"),
                            "fender" => format!("fender-{value}"),
                            "cargo" => format!("cargo:{value}"),
                            "cable-guide" | "cable-route" => format!("{family}:{value}"),
                            _ => family.to_string(),
                        })
                    });
                if let Some(request) = request {
                    let id = format!("native-equipment-hit-{}", targets.len());
                    if element == "g" {
                        marked.push_str(&format!("g id=\"{id}\" {rest}"));
                    } else if let Some((tag, tail)) = part.split_once('>') {
                        // A horizontal/vertical route has a zero-height/width
                        // path box. A group includes its stroke in the layer box.
                        marked.push_str(&format!("g id=\"{id}\"><{tag}></g>{tail}"));
                    }
                    targets.push((id, request));
                    continue;
                }
            }
        }
        marked.push_str(part);
    }
    // Keep frame coordinates: usvg otherwise applies the outer viewBox's
    // translation to every absolute box. The canvas already applies that viewBox.
    if let Some(start) = marked.find("<svg") {
        let Some(end) = marked[start..].find('>') else {
            return Vec::new();
        };
        marked.replace_range(start..=start + end,
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10000" height="10000">"#);
    }
    let Ok(tree) = usvg::Tree::from_str(&marked, &usvg::Options::default()) else {
        return Vec::new();
    };
    targets
        .into_iter()
        .filter_map(|(id, request)| {
            let node = tree.node_by_id(&id)?;
            let rect = node.abs_layer_bounding_box()?;
            // An arc's bounding rectangle includes the wheel interior. Hit its
            // rendered shape so empty space never opens a fender editor.
            let scale = (512.0 / rect.width().max(rect.height())).min(4.0);
            let width = (rect.width() * scale).ceil().max(1.0) as u32;
            let height = (rect.height() * scale).ceil().max(1.0) as u32;
            let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
            resvg::render_node(node, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut())?;
            Some(Hit {
                request,
                rect: egui::Rect::from_min_size(
                    egui::pos2(rect.x(), rect.y()),
                    egui::vec2(rect.width(), rect.height()),
                ),
                mask: pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect(),
                width,
                height,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{road, View};
    use serde_json::json;

    #[test]
    fn every_equipment_family_is_pickable_from_the_real_projection_in_side_and_plan_views() {
        let mut project = road();
        project.edit("assembly.accessories", json!({"mounts":[{"id":"water"}]}), None).unwrap();
        for operation in ["assembly.rack", "assembly.pump"] {
            project.edit(operation, json!({"changes":{}}), None).unwrap();
        }
        project.edit("assembly.fenders", json!({"changes":{"front":{},"rear":{}}}), None).unwrap();
        for view in [View::Side, View::Top] {
            project.set_view(view).unwrap();
            let regions = hits(project.preview()["svg"].as_str().unwrap());
            for request in ["accessory:water", "rack", "pump", "fender-front", "fender-rear"] {
                assert!(
                    regions.iter().any(|hit| hit.request == request
                        && hit.rect.area() > 0.0
                        && hit.mask.iter().any(|alpha| *alpha > 0)),
                    "{view:?}: {request}"
                );
            }
            if view == View::Side {
                let face = &project.preview()["accessories"]["mounts"][0]["bosses"][0]["face_mm"];
                let position = egui::pos2(face[0].as_f64().unwrap() as f32, -face[2].as_f64().unwrap() as f32);
                assert!(
                    regions
                        .iter()
                        .any(|hit| hit.request == "accessory:water" && hit.rect.expand(5.0).contains(position)),
                    "Hit boxes must stay in frame coordinates"
                );
                let svg = project.preview()["svg"].as_str().unwrap();
                let canvas = CanvasView {
                    rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0)),
                    view,
                    camera: crate::drawing::Camera::fit(crate::drawing::ViewBox::parse(svg).unwrap()),
                    source_svg: svg.into(),
                    source_revision: 0,
                };
                for hit in regions.iter().filter(|hit| hit.request.starts_with("fender-")) {
                    assert!(!hit.contains(&canvas, hit.screen(&canvas).center()), "The arc interior must remain empty");
                }
            }
        }
    }
}
