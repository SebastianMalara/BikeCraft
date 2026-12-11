//! Visible parts of the drawing: Studio's `drawing-parts.js`.
//!
//! The parts, their groups and selectors, the visibility profiles (one shared
//! profile and optional separate ones for the plan views), the wheel detail
//! modes and "bare frame", and [`apply`], which hides the parts of a profile on a
//! drawing SVG exactly as Studio does on its live drawing.

use crate::svg_tree::{Element, Selector};
use bikecraft_core::{CoreError, CoreResult};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The drawing's grid rectangle.
pub const GRID_SELECTOR: &str = r#"rect[fill="url(#bike-grid)"]"#;

/// One part: (part, selector, wheel position).
pub type Part = (&'static str, &'static str, Option<&'static str>);

/// (group, parts), in Studio's order.
pub const PART_GROUPS: &[(&str, &[Part])] = &[
    (
        "frame",
        &[
            (
                "top-tube",
                r#"[data-tube="top_tube"], [data-artwork-tube="top_tube"]"#,
                None,
            ),
            (
                "down-tube",
                r#"[data-tube="down_tube"], [data-artwork-tube="down_tube"]"#,
                None,
            ),
            (
                "seat-tube",
                r#"[data-tube="seat_tube"], [data-artwork-tube="seat_tube"]"#,
                None,
            ),
            (
                "head-tube",
                r#"[data-view-part="head_tube"], [data-artwork-tube="head_tube"]"#,
                None,
            ),
            ("bb-shell", r#"[data-view-part="bb_shell"]"#, None),
            ("seat-stays", r#"[data-view-part="seat_stays"]"#, None),
            ("chain-stays", r#"[data-view-part="chain_stays"]"#, None),
            (
                "seat-left",
                r#"[data-rear-part="seat_left"], [data-proxy-stay="seatstay_left"]"#,
                None,
            ),
            (
                "seat-drive",
                r#"[data-rear-part="seat_drive"], [data-proxy-stay="seatstay_drive"]"#,
                None,
            ),
            (
                "chain-left",
                r#"[data-rear-part="chain_left"], [data-proxy-stay="chainstay_left"]"#,
                None,
            ),
            (
                "chain-drive",
                r#"[data-rear-part="chain_drive"], [data-proxy-stay="chainstay_drive"]"#,
                None,
            ),
            ("dropout-left", r#"[data-rear-part="dropout_left"]"#, None),
            ("dropout-drive", r#"[data-rear-part="dropout_drive"]"#, None),
            (
                "bridges",
                r#"[data-rear-part="seat_bridge"], [data-rear-part="chain_bridge"]"#,
                None,
            ),
            ("extra-tubes", "[data-extra-tube]", None),
            // #234: fillet outlines and radii (native builds).
            ("joint-fillets", r#"[data-view-part="joint_fillets"]"#, None),
        ],
    ),
    (
        "wheels",
        &[
            (
                "front-wheel",
                r#"[data-wheel="wheel.front"]"#,
                Some("front"),
            ),
            ("rear-wheel", r#"[data-wheel="wheel.rear"]"#, Some("rear")),
        ],
    ),
    (
        "front",
        &[
            (
                "fork",
                r#"[data-component="fork"], [data-view-part="fork"]"#,
                None,
            ),
            ("headset", r#"[data-component="headset"]"#, None),
            ("stem", r#"[data-component="stem"]"#, None),
            ("handlebar", r#"[data-component="handlebar"]"#, None),
            ("saddle", r#"[data-seating="saddle"]"#, None),
            ("seatpost", r#"[data-seating="post"]"#, None),
        ],
    ),
    (
        "drive",
        &[
            ("crankset", r#"[data-drivetrain="crankset"]"#, None),
            ("cassette", r#"[data-drivetrain="cassette"]"#, None),
            (
                "front-derailleur",
                r#"[data-drivetrain="front-derailleur"]"#,
                None,
            ),
            (
                "rear-derailleur",
                r#"[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])"#,
                None,
            ),
            ("chain", r#"[data-drivetrain-part="chain_route"]"#, None),
            ("pedals", r#"[data-drivetrain="pedals"]"#, None),
            ("front-brake", r#"[data-brake="front"]"#, None),
            ("rear-brake", r#"[data-brake="rear"]"#, None),
        ],
    ),
    (
        "accessories",
        &[
            ("accessories", "[data-accessory]", None),
            ("front-fender", r#"[data-fender="front"]"#, None),
            ("rear-fender", r#"[data-fender="rear"]"#, None),
            ("rack", "[data-rack]", None),
            ("pump", "[data-pump]", None),
            ("cargo", "[data-cargo]", None),
            ("cables", "[data-cable-guide], [data-cable-route]", None),
        ],
    ),
    (
        "references",
        &[
            ("rider", "[data-rider]", None),
            ("grid", GRID_SELECTOR, None),
            (
                "dimensions",
                r#"[data-view-part="dimensions"], [data-rear-measure]"#,
                None,
            ),
            ("annotations", "[data-drawing-annotations]", None),
            ("handles", "[data-drag], [data-handle-leader]", None),
        ],
    ),
];

/// Wheel drawing details, in Studio's order.
pub const WHEEL_MODES: [&str; 3] = ["complete", "rim", "tire"];
/// Views that may keep a separate profile.
pub const PLAN_VIEWS: [&str; 3] = ["top", "seat_plan", "cockpit"];

/// Every part id, in Studio's order.
pub fn part_ids() -> impl Iterator<Item = &'static str> {
    PART_GROUPS
        .iter()
        .flat_map(|(_, parts)| parts.iter().map(|(id, _, _)| *id))
}

/// The message key of a part's label (`drawingLayers.part.<id>`, the rider's
/// own title) and of a group's legend.
pub fn part_message(id: &str) -> String {
    if id == "rider" {
        "rider.title".into()
    } else {
        format!("drawingLayers.part.{id}")
    }
}

pub fn group_message(group: &str) -> String {
    format!("drawingLayers.group.{group}")
}

fn part(
    id: &str,
) -> Option<(
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
)> {
    PART_GROUPS.iter().find_map(|(group, parts)| {
        parts
            .iter()
            .find(|(part, _, _)| *part == id)
            .map(|(part, selector, wheel)| (*group, *part, *selector, *wheel))
    })
}

/// One visibility profile: the hidden parts and the wheel detail per position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub hidden: BTreeSet<String>,
    /// `front`/`rear` → `complete`, `rim` or `tire` (absent: complete).
    pub wheels: BTreeMap<String, String>,
}

impl Profile {
    /// A fresh profile (`resetProfile`): everything visible, the grid hidden when
    /// the canvas grid preference is off.
    pub fn reset(default_grid: bool) -> Self {
        let mut profile = Self::default();
        profile.apply_default_grid(default_grid);
        profile
    }

    /// `applyDefaultGrid`.
    pub fn apply_default_grid(&mut self, default_grid: bool) {
        if default_grid {
            self.hidden.remove("grid");
        } else {
            self.hidden.insert("grid".into());
        }
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.contains(id)
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) {
        if visible {
            self.hidden.remove(id);
        } else {
            self.hidden.insert(id.into());
        }
    }

    pub fn wheel_mode(&self, position: &str) -> &str {
        self.wheels.get(position).map_or("complete", String::as_str)
    }

    /// "Bare frame": the frame parts and the fork stay, every other drawn part
    /// is hidden; the references are left as they are. `present` is the set of
    /// parts the drawing has (Studio only lists those, but hides by id).
    pub fn bare_frame(&mut self) {
        for (group, parts) in PART_GROUPS {
            if *group == "references" {
                continue;
            }
            for (id, _, _) in *parts {
                let keep = *group == "frame" || *id == "fork";
                self.set_visible(id, keep);
            }
        }
    }

    /// `snapshotProfile`.
    pub fn snapshot(&self) -> Value {
        json!({"hidden": self.hidden.iter().collect::<Vec<_>>(), "wheels": self.wheels})
    }

    /// `readProfile`: a stored profile, with `enabled` for a separate one.
    pub fn read(data: &Value, separate: bool) -> CoreResult<(Self, bool)> {
        let invalid = || {
            CoreError::new(
                "validation_error",
                "/payload/visibility",
                "Invalid visibility profile.",
            )
        };
        let allowed: &[&str] = if separate {
            &["hidden", "wheels", "enabled"]
        } else {
            &["hidden", "wheels"]
        };
        let object = only_keys(data, allowed).ok_or_else(invalid)?;
        let hidden = object
            .get("hidden")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?;
        let mut set = BTreeSet::new();
        for id in hidden {
            let id = id
                .as_str()
                .filter(|id| part(id).is_some())
                .ok_or_else(invalid)?;
            if !set.insert(id.to_string()) {
                return Err(invalid());
            }
        }
        let wheels = only_keys(
            object.get("wheels").unwrap_or(&Value::Null),
            &["front", "rear"],
        )
        .ok_or_else(invalid)?;
        let mut modes = BTreeMap::new();
        for (position, mode) in wheels {
            let mode = mode
                .as_str()
                .filter(|mode| WHEEL_MODES.contains(mode))
                .ok_or_else(invalid)?;
            modes.insert(position.clone(), mode.to_string());
        }
        let enabled = if separate {
            object
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(invalid)?
        } else {
            false
        };
        Ok((
            Self {
                hidden: set,
                wheels: modes,
            },
            enabled,
        ))
    }
}

fn only_keys<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Map<String, Value>> {
    value
        .as_object()
        .filter(|object| object.keys().all(|key| keys.contains(&key.as_str())))
}

/// The shared profile and the separate plan-view profiles (`snapshot`,
/// `restore`, the saved visibility defaults).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles {
    pub shared: Profile,
    /// view → (profile, enabled).
    pub separate: BTreeMap<String, (Profile, bool)>,
}

impl Profiles {
    /// The profile in use for `view`.
    pub fn active(&self, view: &str) -> &Profile {
        match self.separate.get(view) {
            Some((profile, true)) => profile,
            _ => &self.shared,
        }
    }

    pub fn snapshot(&self) -> Value {
        let mut data = Map::new();
        data.insert("shared".into(), self.shared.snapshot());
        for (view, (profile, enabled)) in &self.separate {
            let mut entry = profile.snapshot();
            entry["enabled"] = json!(enabled);
            data.insert(view.clone(), entry);
        }
        Value::Object(data)
    }

    /// `restoreProfiles`.
    pub fn read(data: &Value) -> CoreResult<Self> {
        let mut keys = vec!["shared"];
        keys.extend(PLAN_VIEWS);
        let object = only_keys(data, &keys).ok_or_else(|| {
            CoreError::new(
                "validation_error",
                "/payload/visibility",
                "Invalid visibility view.",
            )
        })?;
        let (shared, _) = Profile::read(object.get("shared").unwrap_or(&Value::Null), false)?;
        let mut separate = BTreeMap::new();
        for view in PLAN_VIEWS {
            if let Some(entry) = object.get(view) {
                separate.insert(view.to_string(), Profile::read(entry, true)?);
            }
        }
        Ok(Self { shared, separate })
    }

    /// The saved defaults template (`bikecraft:visibility-defaults:v1`).
    pub fn template(&self) -> Value {
        json!({"template_version":1, "kind":"visibility", "data": self.snapshot()})
    }

    pub fn read_template(template: &Value) -> CoreResult<Self> {
        if template["template_version"] != 1 || template["kind"] != "visibility" {
            return Err(CoreError::new(
                "validation_error",
                "/payload/visibility",
                "Invalid visibility view.",
            ));
        }
        Self::read(&template["data"])
    }
}

/// Which parts a drawing has (Studio lists only those).
pub fn present_parts(svg: &str) -> CoreResult<Vec<&'static str>> {
    let svg = crate::svg_tree::parse(svg)?;
    Ok(part_ids()
        .filter(|id| {
            let (_, _, selector, _) = part(id).expect("known part");
            !svg.select_str(selector).is_empty()
        })
        .collect())
}

/// Remove assembly geometry for the frame-only sheet. The same part selectors
/// drive the per-part eyes. Plan-only drivetrain guides and the rider also go.
pub fn without_components(svg: &str) -> CoreResult<String> {
    let mut svg = crate::svg_tree::parse(svg)?;
    let mut paths = PART_GROUPS
        .iter()
        .filter(|(group, _)| !matches!(*group, "frame" | "references"))
        .flat_map(|(_, parts)| {
            parts
                .iter()
                .flat_map(|(_, selector, _)| svg.select_str(selector))
        })
        .collect::<Vec<_>>();
    paths.extend(svg.select_str("[data-rider], [data-plan-chainline], [data-chainring-envelope]"));
    svg.remove_all(paths);
    Ok(svg.serialize())
}

/// Hide and show the drawing's parts as `profile` says (`apply`,
/// `applyWheelDetail` and `applyWheelView`): a hidden part gets
/// `display="none"`, a visible one loses its `display`; a hidden wheel is
/// `visibility="hidden"` instead, and its rim and spokes follow the detail.
pub(crate) fn apply(svg: &mut Element, profile: &Profile) {
    for (_, parts) in PART_GROUPS {
        for (id, selector, wheel) in *parts {
            let visible = !profile.is_hidden(id);
            let paths = svg.select(&Selector::parse(selector));
            if let Some(position) = wheel {
                let mode = profile.wheel_mode(position);
                for path in &paths {
                    let node = svg.at_mut(path);
                    for segment in node.select_str("[data-wheel-part]") {
                        let segment = node.at_mut(&segment);
                        let role = segment.get("data-wheel-part").unwrap_or_default();
                        let shown = mode == "complete"
                            || role == "tire"
                            || (mode == "rim" && role == "rim");
                        if shown {
                            segment.remove("display");
                        } else {
                            segment.set("display", "none");
                        }
                    }
                }
                continue;
            }
            for path in paths {
                let node = svg.at_mut(&path);
                if visible {
                    node.remove("display");
                } else {
                    node.set("display", "none");
                }
            }
        }
    }
    // applyWheelView: every wheel element follows its position's checkbox.
    for path in svg.select_str("[data-wheel]") {
        let node = svg.at_mut(&path);
        let position = node
            .get("data-wheel")
            .and_then(|wheel| wheel.split('.').nth(1))
            .unwrap_or_default()
            .to_string();
        let id = if position == "front" {
            "front-wheel"
        } else {
            "rear-wheel"
        };
        node.set(
            "visibility",
            if profile.is_hidden(id) {
                "hidden"
            } else {
                "visible"
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_round_trip_and_reject_unknown_parts() {
        let mut profiles = Profiles::default();
        profiles.shared.set_visible("rider", false);
        profiles.shared.wheels.insert("front".into(), "rim".into());
        let mut plan = Profile::reset(false);
        plan.bare_frame();
        profiles.separate.insert("top".into(), (plan, true));
        let read = Profiles::read_template(&profiles.template()).unwrap();
        assert_eq!(read, profiles);
        assert!(read.active("top").is_hidden("grid"));
        assert!(read.active("top").is_hidden("stem"));
        assert!(!read.active("top").is_hidden("fork"));
        assert!(Profile::read(&json!({"hidden":["nope"],"wheels":{}}), false).is_err());
        assert!(Profile::read(&json!({"hidden":["rider","rider"],"wheels":{}}), false).is_err());
        assert_eq!(part_ids().count(), 44);
    }

    #[test]
    fn apply_hides_parts_and_wheel_details() {
        let mut svg = crate::svg_tree::parse(r#"<svg xmlns="http://www.w3.org/2000/svg"><rect fill="url(#bike-grid)"/><g data-wheel="wheel.front"><circle data-wheel-part="rim"/><circle data-wheel-part="tire"/><path data-wheel-part="spokes"/></g><g data-tube="top_tube" display="none"/></svg>"#).unwrap();
        let mut profile = Profile::reset(false);
        profile.wheels.insert("front".into(), "rim".into());
        apply(&mut svg, &profile);
        assert_eq!(
            svg.serialize(),
            r#"<svg xmlns="http://www.w3.org/2000/svg"><rect fill="url(#bike-grid)" display="none"/><g data-wheel="wheel.front" visibility="visible"><circle data-wheel-part="rim"/><circle data-wheel-part="tire"/><path data-wheel-part="spokes" display="none"/></g><g data-tube="top_tube"/></svg>"#
        );
    }
}
