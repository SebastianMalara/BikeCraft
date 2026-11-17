//! Native hit targets from the very same projected SVG groups Studio selects.
use crate::area::CanvasView;
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Wheel(&'static str),
    Cockpit(&'static str),
    Seating(&'static str),
    Brake,
    Drivetrain(&'static str),
}
const TARGETS: &[(&str, Target)] = &[
    ("data-drivetrain-part=\"shoe_left\"", Target::Drivetrain("shoe_left")),
    ("data-drivetrain-part=\"shoe_right\"", Target::Drivetrain("shoe_right")),
    ("data-drivetrain=\"crankset\"", Target::Drivetrain("crankset")),
    ("data-drivetrain=\"cassette\"", Target::Drivetrain("cassette")),
    ("data-drivetrain=\"pedals\"", Target::Drivetrain("pedals")),
    ("data-drivetrain=\"rear-derailleur\"", Target::Drivetrain("rear-derailleur")),
    ("data-drivetrain=\"front-derailleur\"", Target::Drivetrain("front-derailleur")),
    ("data-wheel=\"wheel.front\"", Target::Wheel("front")),
    ("data-wheel=\"wheel.rear\"", Target::Wheel("rear")),
    ("data-component=\"fork\"", Target::Cockpit("fork")),
    ("data-component=\"headset\"", Target::Cockpit("headset")),
    ("data-component=\"stem\"", Target::Cockpit("stem")),
    ("data-component=\"handlebar\"", Target::Cockpit("handlebar")),
    ("data-seating=\"post\"", Target::Seating("post")),
    ("data-seating=\"saddle\"", Target::Seating("saddle")),
    ("data-brake=\"front\"", Target::Brake),
    ("data-brake=\"rear\"", Target::Brake),
];
pub(super) struct Hit {
    pub target: Target,
    pub rect: egui::Rect,
}
impl Hit {
    pub fn screen(&self, canvas: &CanvasView) -> egui::Rect {
        egui::Rect::from_two_pos(
            canvas.to_screen((self.rect.left() as f64, -self.rect.top() as f64)),
            canvas.to_screen((self.rect.right() as f64, -self.rect.bottom() as f64)),
        )
    }
    pub fn contains(&self, canvas: &CanvasView, pointer: egui::Pos2) -> bool {
        let rect = self.screen(canvas);
        if !rect.expand(4.).contains(pointer) {
            return false;
        }
        if matches!(self.target, Target::Wheel(_)) && canvas.view == crate::project::View::Side {
            let radius = rect.width() / 2.;
            let distance = pointer.distance(rect.center());
            distance < 12. || (distance - radius).abs() < 12.
        } else {
            true
        }
    }
}
pub(super) fn hits(svg: &str) -> Vec<Hit> {
    let mut marked = String::new();
    let mut ids = Vec::new();
    for (index, part) in svg.split('<').enumerate() {
        if index == 0 {
            marked.push_str(part);
            continue;
        }
        marked.push('<');
        if let Some(stripped) = part.strip_prefix("g ") {
            let tag = part.split('>').next().unwrap_or_default();
            if let Some((_, target)) =
                TARGETS.iter().find(|(attribute, _)| tag.contains(attribute) && !tag.contains("visibility=\"hidden\""))
            {
                let id = format!("native-component-hit-{}", ids.len());
                marked.push_str(&format!("g id=\"{id}\" "));
                marked.push_str(stripped);
                ids.push((id, *target));
                continue;
            }
        }
        marked.push_str(part);
    }
    let Ok(tree) = usvg::Tree::from_str(&marked, &usvg::Options::default()) else { return Vec::new() };
    ids.into_iter()
        .filter_map(|(id, target)| {
            let r = tree.node_by_id(&id)?.abs_layer_bounding_box()?;
            Some(Hit {
                target,
                rect: egui::Rect::from_min_size(egui::pos2(r.x(), r.y()), egui::vec2(r.width(), r.height())),
            })
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        drawing::{Camera, ViewBox},
        project::{road, View},
    };
    use serde_json::json;
    #[test]
    fn real_core_groups_can_be_picked_and_hidden_wheels_cannot() {
        let mut p = road();
        p.edit("assembly.front_end", json!({}), None).unwrap();
        p.edit("assembly.seating", json!({}), None).unwrap();
        let svg = p.preview()["svg"].as_str().unwrap();
        let targets = hits(svg);
        for target in
            [Target::Wheel("rear"), Target::Wheel("front"), Target::Cockpit("stem"), Target::Seating("saddle")]
        {
            assert!(targets.iter().any(|hit| hit.target == target), "{target:?}");
        }
        let canvas = CanvasView {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 800.)),
            view: View::Side,
            camera: Camera::fit(ViewBox::parse(svg).unwrap()),
        };
        let wheel = targets.iter().find(|h| h.target == Target::Wheel("rear")).unwrap();
        let rect = wheel.screen(&canvas);
        assert!(wheel.contains(&canvas, rect.left_center()));
        assert!(!wheel.contains(&canvas, rect.center() + egui::vec2(rect.width() / 4., 0.)));
        p.set_wheel_visible("rear", false).unwrap();
        assert!(!hits(p.preview()["svg"].as_str().unwrap()).iter().any(|h| h.target == Target::Wheel("rear")));
    }
}
