use bikecraft_core::{CoreError, CoreResult};
use roxmltree::{Document, Node};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};

const GROUPS: &[(&str, &[&str])] = &[
    ("frame", &["frame"]),
    ("wheels", &["front_wheel", "rear_wheel"]),
    (
        "front",
        &[
            "fork",
            "headset",
            "spacers",
            "stem",
            "handlebar",
            "seatpost",
            "saddle",
        ],
    ),
    (
        "drive",
        &[
            "crankset",
            "cassette",
            "rear_derailleur",
            "front_derailleur",
            "pedals",
            "chain",
            "front_brake",
            "rear_brake",
        ],
    ),
    (
        "accessories",
        &[
            "accessory_mounts",
            "fender_set",
            "frame_pump",
            "rear_rack",
            "cables",
            "cargo",
        ],
    ),
];

#[derive(Default)]
pub(crate) struct Selection(BTreeSet<String>);

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/components", message)
}

impl Selection {
    pub(crate) fn read(value: Option<&Value>) -> CoreResult<Option<Self>> {
        let Some(value) = value else { return Ok(None) };
        let values = value
            .as_array()
            .filter(|v| !v.is_empty() && v.len() <= 32)
            .ok_or_else(|| invalid("Choose at least one component or group."))?;
        let mut selected = Self::default();
        for value in values {
            let id = value
                .as_str()
                .ok_or_else(|| invalid("Expected component or group names."))?;
            if let Some((_, members)) = GROUPS
                .iter()
                .find(|(group, _)| id.strip_prefix("group:") == Some(group))
            {
                selected
                    .0
                    .extend(members.iter().map(|member| (*member).into()));
            } else if GROUPS.iter().any(|(_, members)| members.contains(&id))
                || matches!(id, "pedal_left" | "pedal_right")
            {
                selected.0.insert(id.into());
            } else {
                return Err(invalid("Unknown component or group."));
            }
        }
        Ok(Some(selected))
    }

    pub(crate) fn matches(&self, id: &str) -> bool {
        self.0.contains(id)
            || (matches!(id, "pedal_left" | "pedal_right") && self.0.contains("pedals"))
            || (id.starts_with("cable_") && self.0.contains("cables"))
    }

    pub(crate) fn inventory(&self, report: &Value) -> Value {
        let inventory: Vec<_> = report["inventory"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["id"].as_str().is_some_and(|id| self.matches(id)))
            .collect();
        json!({"inventory":inventory,"orphan_components":[],"loads":[]})
    }

    /// Keep the renderer's world coordinates and enclosing viewBox. Preserve
    /// transforms on ancestors while dropping unrelated geometry and readings.
    pub(crate) fn drawing(&self, svg: &str) -> CoreResult<String> {
        let xml = Document::parse(svg).map_err(|_| invalid("Invalid drawing SVG."))?;
        let root = xml.root_element();
        let mut keep = HashSet::new();
        let mut subtrees = HashSet::new();
        for node in root.descendants().filter(Node::is_element) {
            if component(node).is_some_and(|id| self.matches(id)) && !node.ancestors().any(hidden) {
                subtrees.insert(node.id());
                keep.extend(node.ancestors().map(|n| n.id()));
            }
        }
        if subtrees.is_empty() {
            return Err(invalid(
                "The selected components have no geometry in this view.",
            ));
        }
        let mut output = String::new();
        retain(svg, root, &keep, &subtrees, false, &mut output);
        Ok(output)
    }
}

fn retain(
    svg: &str,
    node: Node<'_, '_>,
    keep: &HashSet<roxmltree::NodeId>,
    subtrees: &HashSet<roxmltree::NodeId>,
    selected: bool,
    output: &mut String,
) {
    if hidden(node)
        || [
            "data-rear-measure",
            "data-drag",
            "data-handle-leader",
            "data-headset-target",
        ]
        .iter()
        .any(|key| node.has_attribute(*key))
    {
        return;
    }
    let selected = selected || subtrees.contains(&node.id());
    if !selected && !keep.contains(&node.id()) {
        if matches!(node.tag_name().name(), "defs" | "title" | "desc") {
            output.push_str(&svg[node.range()]);
        }
        return;
    }
    let mut children = node.children().filter(Node::is_element).peekable();
    let range = node.range();
    let Some(first) = children.peek() else {
        output.push_str(&svg[range]);
        return;
    };
    output.push_str(&svg[range.start..first.range().start]);
    let mut end = first.range().start;
    for child in children {
        retain(svg, child, keep, subtrees, selected, output);
        end = child.range().end;
    }
    output.push_str(&svg[end..range.end]);
}

pub fn filter_svg(svg: &str, components: &Value) -> CoreResult<String> {
    Selection::read(Some(components))?
        .expect("selection supplied")
        .drawing(svg)
}

pub fn filter_inventory(report: &Value, components: &Value) -> CoreResult<Value> {
    Ok(Selection::read(Some(components))?
        .expect("selection supplied")
        .inventory(report))
}

fn hidden(node: Node<'_, '_>) -> bool {
    node.attribute("display") == Some("none") || node.attribute("visibility") == Some("hidden")
}

fn component<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    if let Some(wheel) = node.attribute("data-wheel") {
        return match wheel {
            "wheel.front" => Some("front_wheel"),
            "wheel.rear" => Some("rear_wheel"),
            _ => None,
        };
    }
    if node.attribute("data-front-end") == Some("spacers") {
        return Some("spacers");
    }
    if let Some(part) = node.attribute("data-component") {
        return Some(part);
    }
    if let Some(part) = node.attribute("data-seating") {
        return Some(if part == "post" { "seatpost" } else { part });
    }
    if let Some(part) = node.attribute("data-drivetrain") {
        return Some(
            if node.attribute("data-drivetrain-part") == Some("chain_route") {
                "chain"
            } else {
                match part {
                    "front-derailleur" => "front_derailleur",
                    "rear-derailleur" => "rear_derailleur",
                    "pedals" => match node.attribute("data-drivetrain-part") {
                        Some(part) if part.contains("left") => "pedal_left",
                        Some(part) if part.contains("right") => "pedal_right",
                        _ => "pedals",
                    },
                    _ => part,
                }
            },
        );
    }
    if let Some(part) = node.attribute("data-brake") {
        return Some(if part == "front" {
            "front_brake"
        } else {
            "rear_brake"
        });
    }
    for (attribute, id) in [
        ("data-accessory", "accessory_mounts"),
        ("data-fender", "fender_set"),
        ("data-pump", "frame_pump"),
        ("data-rack", "rear_rack"),
        ("data-cargo", "cargo"),
        ("data-cable-guide", "cables"),
        ("data-cable-route", "cables"),
        ("data-tube", "frame"),
        ("data-rear-part", "frame"),
        ("data-extra-tube", "frame"),
        ("data-artwork-tube", "frame"),
        ("data-proxy-stay", "frame"),
    ] {
        if node.has_attribute(attribute) {
            return Some(id);
        }
    }
    match node.attribute("data-view-part") {
        Some("fork") => Some("fork"),
        Some("head_tube" | "bb_shell" | "seat_stays" | "chain_stays") => Some("frame"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn drawing_keeps_only_selected_visible_geometry_and_its_transform() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-20 -10 100 200">
            <title>Assembly</title><rect width="100" height="200"/>
            <g transform="rotate(10)"><g data-component="fork"><path d="M0 0 L10 0"/></g>
            <g data-wheel="wheel.front" display="none"><circle r="50"/></g>
            <g data-wheel="wheel.rear"><circle r="70"/><g data-wheel-part="hub" display="none"><path d="M0 0 L2 0"/></g></g>
            <g data-view-part="dimensions"><text>BB</text></g></g></svg>"#;
        let result = filter_svg(svg, &json!(["group:wheels"])).unwrap();
        let tree = Document::parse(&result).unwrap();
        assert_eq!(
            tree.root_element().attribute("viewBox"),
            Some("-20 -10 100 200")
        );
        assert!(result.contains(r#"transform="rotate(10)""#));
        assert!(result.contains(r#"r="70""#));
        for other in ["dimensions", "wheel.front", "fork", "hub", "<rect"] {
            assert!(!result.contains(other), "{other} survived: {result}");
        }
        for invalid in [
            json!([]),
            json!(["not-a-component"]),
            json!(["front_wheel"]),
        ] {
            assert!(filter_svg(svg, &invalid).is_err());
        }
    }

    #[test]
    fn overlapping_scope_keeps_each_inventory_row_once() {
        let report = json!({"inventory":[{"id":"frame","quantity":1},{"id":"stem","quantity":3},
            {"id":"front_wheel","quantity":1},{"id":"rear_wheel","quantity":2}],
            "orphan_components":[{"id":"fork"}],"loads":[{"id":"rider"}]});
        let selected =
            filter_inventory(&report, &json!(["rear_wheel", "group:wheels", "stem"])).unwrap();
        assert_eq!(
            selected,
            json!({"inventory":[{"id":"stem","quantity":3},
            {"id":"front_wheel","quantity":1},{"id":"rear_wheel","quantity":2}],
            "orphan_components":[],"loads":[]})
        );
    }
}
