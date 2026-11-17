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
    let Ok(xml) = usvg::roxmltree::Document::parse(svg) else { return Vec::new() };
    let mut marked = svg.to_string();
    let mut ids = Vec::new();
    let mut edits = Vec::new();
    for node in xml.descendants().filter(|node| node.has_tag_name("g")) {
        let hidden = node.ancestors().any(|ancestor| {
            ancestor.attribute("display") == Some("none")
                || matches!(ancestor.attribute("visibility"), Some("hidden" | "collapse"))
                || ancestor.attribute("style").is_some_and(|style| {
                    style.split(';').any(|item| {
                        item.split_once(':').is_some_and(|(key, value)| {
                            key.trim() == "display" && value.trim() == "none"
                                || key.trim() == "visibility" && ["hidden", "collapse"].contains(&value.trim())
                        })
                    })
                })
        });
        if hidden {
            continue;
        }
        let target = TARGETS.iter().find_map(|(selector, target)| {
            let (key, value) = selector.split_once("=\"")?;
            (node.attribute(key) == Some(value.trim_end_matches('"'))).then_some(*target)
        });
        if let Some(target) = target {
            let id = format!("native-component-hit-{}", ids.len());
            if let Some(attribute) = node.attributes().find(|attribute| attribute.name() == "id") {
                edits.push((attribute.range_value(), id.clone()));
            } else {
                let at = node.range().start + 2;
                edits.push((at..at, format!(" id=\"{id}\"")));
            }
            ids.push((id, target));
        }
    }
    for (range, replacement) in edits.into_iter().rev() {
        marked.replace_range(range, &replacement);
    }
    let Ok(tree) = usvg::Tree::from_str(&marked, &usvg::Options::default()) else { return Vec::new() };
    // usvg bounds include the root viewBox transform. Overlay coordinates are
    // the original model millimetres, just as for tube and annotation picking.
    let Some(view) = crate::drawing::ViewBox::parse(svg) else { return Vec::new() };
    let scale = (tree.size().width() / view.width).min(tree.size().height() / view.height);
    let origin =
        egui::vec2((tree.size().width() - view.width * scale) / 2., (tree.size().height() - view.height * scale) / 2.);
    ids.into_iter()
        .filter_map(|(id, target)| {
            let r = tree.node_by_id(&id)?.abs_layer_bounding_box()?;
            Some(Hit {
                target,
                rect: egui::Rect::from_min_size(
                    egui::pos2((r.x() - origin.x) / scale + view.x, (r.y() - origin.y) / scale + view.y),
                    egui::vec2(r.width() / scale, r.height() / scale),
                ),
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
    fn hidden_ancestor_groups_are_not_targets_and_root_viewbox_is_inverted() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="600" viewBox="-400 -300 800 600">
        <g data-wheel="wheel.front"><circle cx="100" cy="-80" r="30"/></g>
        <g display="none"><g data-component="stem"><rect x="1" y="2" width="3" height="4"/></g></g>
        <g visibility="hidden"><g data-drivetrain="crankset"><rect x="1" y="2" width="3" height="4"/></g></g>
        <g style="display: none"><g data-seating="saddle"><rect x="1" y="2" width="3" height="4"/></g></g>
        </svg>"#;
        let targets = hits(svg);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].target, Target::Wheel("front"));
        assert!(targets[0].rect.center().distance(egui::pos2(100., -80.)) < 0.001);
        let canvas = CanvasView {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.)),
            view: View::Side,
            camera: Camera::fit(ViewBox::parse(svg).unwrap()),
            source_svg: svg.into(),
            source_revision: 1,
        };
        assert!(targets[0].contains(&canvas, canvas.to_screen((130., 80.))));
    }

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
            source_svg: svg.into(),
            source_revision: 0,
        };
        let wheel = targets.iter().find(|h| h.target == Target::Wheel("rear")).unwrap();
        let rect = wheel.screen(&canvas);
        assert!(wheel.contains(&canvas, rect.left_center()));
        assert!(!wheel.contains(&canvas, rect.center() + egui::vec2(rect.width() / 4., 0.)));
        p.set_wheel_visible("rear", false).unwrap();
        assert!(!hits(p.preview()["svg"].as_str().unwrap()).iter().any(|h| h.target == Target::Wheel("rear")));
    }
}
