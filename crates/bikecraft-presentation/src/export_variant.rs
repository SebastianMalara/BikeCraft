//! The exported drawing: Studio's `studio.js: drawingExportVariant`.
//!
//! Studio exports the drawing it shows: the core's SVG after the browser added
//! the node handles (`drawing-handles.js: mount`), the language
//! (`i18n.js: translateDrawing`), the centerline switch, the tube shades
//! (`tube-shades.js`), the visible parts (`drawing-parts.js`) and the standard
//! readings (`standard-dimensions.js`), then cleaned for a file (no handles,
//! focus or editor attributes, hidden layers removed, readings styled inline).
//! [`export_variant`] does the same from the preview result and the settings,
//! so a host without a DOM writes the same file.

use crate::drawing_parts::{self, Profile};
use crate::standard_dimensions::{self as standards, Choice, Placed, Placement, Rect, Screen};
use crate::svg_tree::{self, js_number, Element, Node, Selector};
use bikecraft_core::CoreResult;
use serde_json::Value;

const LANGUAGES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
const EDITOR_ATTRIBUTES: [&str; 10] = [
    "tabindex",
    "aria-disabled",
    "aria-pressed",
    "aria-expanded",
    "aria-controls",
    "aria-describedby",
    "aria-valuemin",
    "aria-valuemax",
    "aria-valuenow",
    "aria-orientation",
];
const BLOCKERS: &str = "[data-studio-shade], [data-tube-outline], [data-drag], [data-annotation] text, [data-builder-reading] text, [data-view-part=dimensions] text, [data-special-part=load-envelope]";

fn locale_tag(language: &str) -> &str {
    if language == "pt" {
        "pt-PT"
    } else {
        language
    }
}

/// A text element the host measures (fonts are the host's).
#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    pub text: String,
    pub x: Option<String>,
    pub y: Option<String>,
    pub font_size: Option<f64>,
    pub anchor: Option<String>,
    /// The anchor point in CSS px on screen.
    pub at: [f64; 2],
    /// CSS px per drawing unit at the text.
    pub scale: f64,
}

/// A rough text box when the host has no measurement: 0.55 em per character,
/// 1 em tall above the baseline and 0.25 em below.
pub fn estimate_text_box(item: &TextItem) -> Rect {
    let size = item.font_size.unwrap_or(16.) * item.scale;
    let width = item.text.chars().count() as f64 * 0.55 * size;
    let left = match item.anchor.as_deref() {
        Some("middle") => item.at[0] - width / 2.,
        Some("end") => item.at[0] - width,
        _ => item.at[0],
    };
    Rect {
        left,
        right: left + width,
        top: item.at[1] - size,
        bottom: item.at[1] + 0.25 * size,
    }
}

/// The drawing settings an export follows.
pub struct Options<'a> {
    /// The rendered view (`side`, `top`, `seat_plan`, `cockpit`).
    pub view: &'a str,
    /// The interface language (labels, numbers, the file description).
    pub language: &'a str,
    /// The active visibility profile; start from `Profile::reset(grid)`.
    pub parts: &'a Profile,
    /// "Tube centerlines".
    pub centerlines: bool,
    /// The canvas grid preference (the grid of a file is removed when it is
    /// off and the grid is hidden).
    pub grid: bool,
    /// The standard readings choice.
    pub choice: &'a Choice,
    /// The rear-triangle clear plan (overlays removed).
    pub rear_clear_plan: bool,
    /// The component whose handles are shown (`drawing.dataset.componentSelection`).
    pub component_selection: Option<&'a str>,
    /// The drawing on screen: needed for the readings and handle placement.
    pub screen: Screen,
    pub large_text: bool,
    pub narrow: bool,
    /// Label widths in CSS px (`600 12px system-ui`, 15 px with large text).
    pub text_width: &'a dyn Fn(&str) -> f64,
    /// Boxes of the drawing's own texts in CSS px, from the host's fonts;
    /// [`estimate_text_box`] when it has none.
    pub text_box: &'a dyn Fn(&TextItem) -> Rect,
}

/// The two files of one export (`{svg, viewportSvg}`).
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    /// The whole drawing (the core's view box).
    pub svg: String,
    /// The drawing as framed on screen (the current view box).
    pub viewport_svg: String,
}

/// Studio's exports of the current drawing (`currentDrawingExport`).
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    /// Without the standard readings.
    pub plain: Variant,
    /// With the chosen readings that fit on screen.
    pub standard: Variant,
    /// The readings drawn on `standard`.
    pub drawn: Vec<&'static str>,
    /// The readings placed, in CSS px.
    pub placed: Vec<Placed>,
    /// Whether the export dialog starts with the readings included
    /// (`standards.active && codes.length`).
    pub standard_by_default: bool,
}

/// `translateDrawing`: the localized title, `aria-label`s and texts of a
/// switchable drawing; for an export the other languages are dropped.
fn translate(svg: &mut Element, language: &str, for_export: bool) {
    if !svg.has("data-drawing-aria-it") {
        return;
    }
    let (from, to) = if for_export {
        ("desc", "title")
    } else {
        ("title", "desc")
    };
    let metadata = svg.children.iter().position(|child| match child {
        Node::Element(e) => e.name == from && (!for_export || e.has("data-view-title")),
        Node::Text(_) => false,
    });
    if let Some(index) = metadata {
        let Node::Element(old) = &svg.children[index] else {
            unreachable!()
        };
        let mut replacement = Element {
            name: to.into(),
            attrs: old.attrs.clone(),
            children: Vec::new(),
        };
        replacement.toggle("data-view-title", !for_export);
        replacement.set_text(old.text());
        svg.children[index] = Node::Element(replacement);
    }
    let drawing_language = if svg.has(&format!("data-drawing-aria-{language}")) {
        language
    } else {
        "en"
    };
    svg.set("xml:lang", locale_tag(drawing_language));
    let copy = |node: &mut Element, kind: &str| -> String {
        let prefix = format!("data-drawing-{kind}-");
        let label = node
            .get(&format!("{prefix}{drawing_language}"))
            .or_else(|| node.get(&format!("{prefix}en")))
            .map_or_else(|| "null".to_string(), str::to_string);
        if for_export {
            for locale in LANGUAGES {
                node.remove(&format!("{prefix}{locale}"));
            }
        }
        label
    };
    let label = copy(svg, "aria");
    svg.set("aria-label", label);
    for path in svg.select_str("[data-drawing-aria-it]") {
        let node = svg.at_mut(&path);
        let label = copy(node, "aria");
        node.set("aria-label", label);
    }
    for path in svg.select_str("[data-drawing-text-it]") {
        let node = svg.at_mut(&path);
        let label = copy(node, "text");
        node.set_text(label);
    }
}

/// `drawing-handles.js: mount`: the node handles on the drawing, spread apart
/// where they coincide, with leaders back to their nodes.
fn mount_handles(
    svg: &mut Element,
    scene: &Value,
    view: &str,
    scale: f64,
    component_selection: Option<&str>,
) {
    let Some(nodes) = scene["drawing_nodes"]
        .as_object()
        .filter(|nodes| !nodes.is_empty())
    else {
        return;
    };
    svg.set("role", "group");
    svg.remove_all(svg.select_str("[data-handle-leader]"));
    let scale = if scale == 0. || scale.is_nan() {
        1.
    } else {
        scale
    };
    let spacing = f64::max(10., 11. / scale);
    let projected: Vec<String> = svg
        .select_str("[data-projected-stay]")
        .iter()
        .filter_map(|path| svg.at(path).get("data-rear-part").map(str::to_string))
        .collect();
    let rear_triangle = !scene["rear_triangle"].is_null() && scene["rear_triangle"] != false;
    let mut placed: Vec<[f64; 2]> = Vec::new();
    for (id, node) in nodes {
        let existing = svg
            .select_str("[data-drag]")
            .into_iter()
            .find(|path| svg.at(path).get("data-drag") == Some(id.as_str()));
        let mut parts = id.split(':');
        let kind = parts.next().unwrap_or_default();
        let member = parts.next();
        let component = node["component"].as_str().filter(|c| !c.is_empty());
        let hidden_component = component.is_some_and(|c| Some(c) != component_selection);
        let outside_seat_plane = component.is_none()
            && view == "seat_plan"
            && !["stay", "bend", "bridge", "dropout", "axle"].contains(&kind);
        let stay =
            member.is_some_and(|m| projected.iter().any(|p| *p == m.replacen("stay_", "_", 1)));
        if hidden_component || outside_seat_plane || stay {
            if let Some(path) = existing {
                svg.remove_all(vec![path]);
            }
            continue;
        }
        let xy = [
            node["xy"][0].as_f64().unwrap_or(f64::NAN),
            node["xy"][1].as_f64().unwrap_or(f64::NAN),
        ];
        let (mut cx, mut cy) = (xy[0], xy[1]);
        if rear_triangle && id.starts_with("axle:") {
            cy += if id == "axle:left" { 16. } else { -16. };
        }
        let mut n = 0;
        while placed
            .iter()
            .any(|p| (cx - p[0]).hypot(cy - p[1]) < spacing)
        {
            let angle = f64::from(n) * std::f64::consts::PI / 3.;
            let distance = f64::max(20., spacing) * (1. + (f64::from(n) / 6.).floor());
            cx = xy[0] + distance * angle.cos();
            cy = xy[1] + distance * angle.sin();
            n += 1;
        }
        placed.push([cx, cy]);
        let mut element = match existing {
            Some(path) => {
                let element = svg.at(&path).clone();
                svg.remove_all(vec![path]);
                element
            }
            None => Element::new("circle", &[]),
        };
        if cx != xy[0] || cy != xy[1] {
            let leader = Element::new(
                "line",
                &[
                    ("data-handle-leader", id),
                    ("x1", &js_number(xy[0])),
                    ("y1", &js_number(xy[1])),
                    ("x2", &js_number(cx)),
                    ("y2", &js_number(cy)),
                ],
            );
            svg.children.push(Node::Element(leader));
        }
        element.set("cx", js_number(cx));
        element.set("cy", js_number(cy));
        let nominal = element
            .get("data-nominal-radius")
            .or_else(|| element.get("r"))
            .and_then(|r| r.parse::<f64>().ok())
            .filter(|r| *r != 0.)
            .unwrap_or(if id.contains("joint") || id.contains(':') {
                6.
            } else {
                10.
            });
        element.set("data-nominal-radius", js_number(nominal));
        element.set("r", js_number(f64::max(nominal, 3.5 / scale)));
        element.set("data-drag", id.as_str());
        element.set("tabindex", "0");
        element.set("role", "button");
        svg.children.push(Node::Element(element));
    }
}

fn label(key: &str, language: &str) -> Option<&'static str> {
    let index = LANGUAGES.iter().position(|l| *l == language).unwrap_or(0);
    crate::drawing_labels::LABELS
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| crate::drawing_labels::LABELS[i].1[index])
}

const COMPONENTS: &str = r#"[data-wheel], [data-component], [data-seating], [data-drivetrain], [data-brake], [data-fender], [data-rack], [data-pump], [data-accessory], [data-cargo], [data-cable-guide], [data-cable-route], [data-rider], [data-view-part="fork"], [data-special-wheel], [data-special-member="fork"], [data-special-part="load-envelope"]"#;
const PARTS: &str = r#"[data-drawing-component], [data-tube]:not([data-seat-sleeve]), [data-extra-tube], [data-proxy-stay], [data-rear-part]:not([data-rear-part^="dropout"]):not([data-rear-part="kickstand_plate"]), [data-view-part="head_tube"], [data-view-part="bb_shell"]"#;

/// `component-inspector.js: identity`.
fn identity(element: &Element) -> Option<String> {
    let d = |name: &str| element.get(name).filter(|v| !v.is_empty());
    if let Some(wheel) = element.get("data-special-wheel") {
        return Some(
            if wheel == "0" {
                "wheel.front"
            } else {
                "wheel.rear"
            }
            .into(),
        );
    }
    if element.get("data-special-member") == Some("fork") {
        return Some("fork".into());
    }
    if element.get("data-special-part") == Some("load-envelope") {
        return Some("bucket".into());
    }
    let part = element.get("data-drivetrain-part").unwrap_or_default();
    for (prefix, kind) in [("chainring_", "chainring"), ("cog_", "cassette")] {
        if let Some(rest) = part.strip_prefix(prefix) {
            let rest = rest.strip_prefix("bolt_").unwrap_or(rest);
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                return Some(format!("{kind}:{digits}"));
            }
        }
    }
    if part == "chain_route" {
        return Some("chain".into());
    }
    if part.starts_with("shoe_") {
        return Some(part.into());
    }
    for (key, prefix) in [
        ("data-accessory", "accessory"),
        ("data-cable-guide", "guide"),
        ("data-cable-route", "route"),
        ("data-brake", "brake"),
        ("data-fender", "fender"),
    ] {
        if let Some(value) = d(key) {
            return Some(format!("{prefix}:{value}"));
        }
    }
    [
        "data-wheel",
        "data-component",
        "data-seating",
        "data-drivetrain",
        "data-cargo",
        "data-rider",
    ]
    .iter()
    .find_map(|key| d(key).map(str::to_string))
    .or_else(|| d("data-rack").map(|_| "rack".into()))
    .or_else(|| d("data-pump").map(|_| "pump".into()))
    .or_else(|| d("data-view-part").map(str::to_string))
}

/// `component-inspector.js: componentName`; `None` where Studio has no message.
fn component_name(id: &str, language: &str) -> Option<String> {
    let (kind, instance) = id.split_once(':').map_or((id, None), |(k, i)| (k, Some(i)));
    match kind {
        "guide" | "route" | "accessory" => {
            let key = match kind {
                "guide" => "cables.guide.title",
                "route" => "cables.route.title",
                _ => "attachment.title",
            };
            return Some(format!(
                "{} · {}",
                label(key, language)?,
                instance.unwrap_or("undefined")
            ));
        }
        "cassette" | "chainring" => {
            let key = if kind == "cassette" {
                "drive.cog"
            } else {
                "drive.ring"
            };
            let n = instance
                .and_then(|i| i.parse::<f64>().ok())
                .map_or_else(|| "NaN".into(), |n| js_number(n + 1.));
            return Some(format!("{} {n}", label(key, language)?));
        }
        _ => {}
    }
    if id == "bucket" {
        let index = LANGUAGES.iter().position(|l| *l == language).unwrap_or(1);
        return Some(crate::drawing_labels::CARGO_BOX[index].into());
    }
    let copy = match id {
        "frame_bag" => Some("cargo.bag.title"),
        "rack_load" => Some("cargo.load.title"),
        "pannier_left" => Some("cargo.pannier.left"),
        "pannier_right" => Some("cargo.pannier.right"),
        "rider" => Some("rider.title"),
        "shoe_left" => Some("drive.leftShoe"),
        "shoe_right" => Some("drive.rightShoe"),
        _ => None,
    };
    if let Some(key) = copy {
        return label(key, language).map(str::to_string);
    }
    let layer = if let Some(position) = id.strip_prefix("wheel.") {
        format!("{position}-wheel")
    } else if id == "post" {
        "seatpost".into()
    } else if let Some(instance) = instance {
        format!("{instance}-{kind}")
    } else {
        id.into()
    };
    label(&format!("drawingLayers.part.{layer}"), language).map(str::to_string)
}

/// `drawing-overlays.js: drawingPartId`.
fn part_id(element: &Element) -> String {
    let d = |name: &str| element.get(name).filter(|v| !v.is_empty());
    if element.get("data-drag") == Some("seat_stay_joint") {
        return "seatstay_drive".into();
    }
    if let Some(component) = d("data-drawing-component") {
        return component.into();
    }
    if let Some(extra) = d("data-extra-tube") {
        return format!("extra_tube_{extra}");
    }
    if let Some(rear) = d("data-rear-part") {
        return if rear.ends_with("_bridge") {
            rear.into()
        } else {
            rear.replacen('_', "stay_", 1)
        };
    }
    d("data-proxy-stay")
        .or_else(|| d("data-tube"))
        .or_else(|| d("data-view-part"))
        .unwrap_or("undefined")
        .into()
}

/// The inspectors' labels (`tube-inspector.js: refresh` with
/// `component-inspector.js: decorate`): selectable components and members
/// become buttons named in the interface language. Studio stops at a part it
/// has no name for.
fn decorate(svg: &mut Element, scene: &Value, view: &str, language: &str) {
    let editable = &scene["editable_parts"];
    let component = |id: &str| crate::standard_dimensions::truthy(&editable[id]["component"]);
    let mut seen: Vec<String> = Vec::new();
    if component("headset")
        && view == "side"
        && !svg.select_str(r#"[data-component="headset"]"#).is_empty()
    {
        if svg.select_str("[data-headset-target]").is_empty() {
            let mut target = Element::new(
                "g",
                &[
                    ("data-headset-target", ""),
                    ("data-drawing-component", "headset"),
                    ("role", "button"),
                    ("tabindex", "0"),
                ],
            );
            for tag in ["line", "rect", "text"] {
                target.children.push(Node::Element(Element::new(tag, &[])));
            }
            svg.children.push(Node::Element(target));
        }
        seen.push("headset".into());
    }
    for path in svg.select_str(COMPONENTS) {
        let Some(id) = identity(svg.at(&path)) else {
            continue;
        };
        if !component(&id) {
            continue;
        }
        let Some(name) = component_name(&id, language) else {
            return;
        };
        let element = svg.at_mut(&path);
        element.set("data-drawing-component", id.as_str());
        element.set("tabindex", if seen.contains(&id) { "-1" } else { "0" });
        seen.push(id);
        element.set("role", "button");
        element.set("aria-label", name);
    }
    for path in svg.select_str(PARTS) {
        if svg.at(&path).has("data-drawing-component") {
            continue;
        }
        let id = part_id(svg.at(&path));
        let name = match id.strip_prefix("extra_tube_") {
            Some(name) => name.to_string(),
            None => match label(&format!("shop.memberLabels.{id}"), language) {
                Some(name) => name.into(),
                None => return,
            },
        };
        let element = svg.at_mut(&path);
        element.set("tabindex", "0");
        element.set("role", "button");
        element.set("aria-label", name);
    }
}

/// The boxes the readings keep clear of (`drawStandards`' blockers), in CSS
/// px: tube shades (strokes with half their width), handles, the drawing's
/// own dimension and annotation texts, and a load envelope.
pub(crate) fn blockers(
    svg: &Element,
    screen: &Screen,
    rear_clear_plan: bool,
    text_box: &dyn Fn(&TextItem) -> Rect,
) -> Vec<Rect> {
    let to_screen: svg_tree::Matrix = [screen.scale, 0., 0., screen.scale, screen.e, screen.f];
    let mut out = Vec::new();
    for path in svg.select_str(BLOCKERS) {
        // Studio's stylesheet hides the replaced BB reading and, in the clear
        // plan, the seating and drivetrain overlays.
        let styled_out = (0..=path.len()).any(|depth| {
            let node = svg.at(&path[..depth]);
            node.has("data-standard-replaced")
                || (rear_clear_plan && (node.has("data-seating") || node.has("data-drivetrain")))
        });
        if styled_out || !svg_tree::displayed(svg, &path) {
            continue;
        }
        let element = svg.at(&path);
        let matrix = svg_tree::multiply(to_screen, svg_tree::user_matrix(svg, &path));
        let rect = if element.name == "text" {
            let n = |k: &str| element.get(k).and_then(|v| v.trim().parse::<f64>().ok());
            let font_size = inherited(svg, &path, "font-size")
                .and_then(|v| v.trim_end_matches("px").parse().ok());
            let anchor = inherited(svg, &path, "text-anchor").map(str::to_string);
            let at = svg_tree::apply(matrix, [n("x").unwrap_or(0.), n("y").unwrap_or(0.)]);
            let unit = svg_tree::apply(matrix, [1., 0.]);
            let origin = svg_tree::apply(matrix, [0., 0.]);
            text_box(&TextItem {
                text: element.text(),
                x: element.get("x").map(str::to_string),
                y: element.get("y").map(str::to_string),
                font_size,
                anchor,
                at,
                scale: (unit[0] - origin[0]).hypot(unit[1] - origin[1]),
            })
        } else {
            let Some(local) = svg_tree::object_box(element) else {
                continue;
            };
            local.mapped(matrix)
        };
        let gap = if element.get("data-studio-shade") == Some("stroke") {
            element
                .get("stroke-width")
                .and_then(|w| w.parse::<f64>().ok())
                .unwrap_or(f64::NAN)
                * screen.scale
                / 2.
                + 3.
        } else {
            3.
        };
        out.push(Rect {
            left: rect.left - gap,
            right: rect.right + gap,
            top: rect.top - gap,
            bottom: rect.bottom + gap,
        });
    }
    out
}

fn inherited<'a>(svg: &'a Element, path: &[usize], name: &str) -> Option<&'a str> {
    (0..=path.len())
        .rev()
        .find_map(|depth| svg.at(&path[..depth]).get(name))
}

/// The drawing as Studio shows it, before the export clean-up.
fn live_drawing(scene: &Value, options: &Options) -> CoreResult<Element> {
    let source = scene["svg"].as_str().unwrap_or_default();
    let mut svg = svg_tree::parse(source)?;
    // render(): centerlines, tube shades, handles, language; then the parts.
    for path in svg.select_str("[data-tube-centerline]") {
        let axis = svg.at_mut(&path);
        if options.centerlines {
            axis.remove("display");
        } else {
            axis.set("display", "none");
        }
    }
    if svg.select_str("[data-tube-outline]").is_empty() {
        crate::tube_shades::apply(&mut svg, &scene["document"]);
    }
    mount_handles(
        &mut svg,
        scene,
        options.view,
        options.screen.scale,
        options.component_selection,
    );
    translate(&mut svg, options.language, false);
    drawing_parts::apply(&mut svg, options.parts);
    decorate(&mut svg, scene, options.view, options.language);
    // standard-dimensions.js refresh: the readings own the BB drop on the side view.
    if options.view == "side" && !standards::readings(scene).is_empty() {
        if let Some(path) = svg
            .select_str("[data-view-part=dimensions]")
            .into_iter()
            .next()
        {
            let replaced = standards::replaces_drawing_drop(scene, options.choice);
            svg.at_mut(&path).toggle("data-standard-replaced", replaced);
        }
    }
    Ok(svg)
}

/// `staticDrawing`: a file keeps no handles, focus, selection or button
/// semantics; the readings carry their style inline; a description says
/// what the file is.
fn static_drawing(svg: &mut Element, language: &str, large_text: bool) {
    svg.remove_all(svg.select_str(
        "[data-drag], [data-handle-leader], [data-headset-target], [data-dimension-grip]",
    ));
    fn clean(node: &mut Element) {
        for name in EDITOR_ATTRIBUTES {
            node.remove(name);
        }
        match node.get("role") {
            Some("button") => node.remove("role"),
            Some("slider") => node.set("role", "img"),
            _ => {}
        }
        if let Some(class) = node.get("class") {
            let tokens: Vec<&str> = class.split_ascii_whitespace().collect();
            let state = |t: &&str| {
                ["selected", "hover", "focus", "active"].iter().any(|s| {
                    t.strip_prefix(s)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
                })
            };
            if tokens.iter().any(state) {
                let mut kept: Vec<&str> = Vec::new();
                for token in tokens.iter().filter(|t| !state(t)) {
                    if !kept.contains(token) {
                        kept.push(token);
                    }
                }
                let kept = kept.join(" ");
                node.set("class", kept);
            }
            if node
                .get("class")
                .is_some_and(|c| c.split_ascii_whitespace().next().is_none())
            {
                node.remove("class");
            }
        }
        node.remove("data-emphasized");
        for child in &mut node.children {
            if let Node::Element(child) = child {
                clean(child);
            }
        }
    }
    clean(svg);
    for path in svg.select_str("[data-standard-dimension-line]") {
        let line = svg.at_mut(&path);
        line.set("fill", "none");
        line.set("stroke", "#637d8e");
        line.set("stroke-width", "1");
    }
    for path in svg.select_str("[data-standard-dimension]") {
        let reading = svg.at_mut(&path);
        if let Some(rect) = reading.select_str("rect").into_iter().next() {
            let rect = reading.at_mut(&rect);
            rect.set("fill", "#fafcff");
            rect.set("stroke", "#a6b9c7");
            rect.set("stroke-width", ".65");
        }
        if let Some(text) = reading.select_str("text").into_iter().next() {
            let text = reading.at_mut(&text);
            text.set("fill", "#1b394d");
            text.set("font-family", "system-ui, sans-serif");
            text.set("font-weight", "600");
            text.set("text-anchor", "middle");
            text.set("font-size", if large_text { "15" } else { "12" });
        }
    }
    svg.children.retain(|child| !matches!(child, Node::Element(e) if e.name == "desc" && e.has("data-export-description")));
    let mut description = Element::new("desc", &[("data-export-description", "")]);
    description.set_text(standards::text("export.svgDescription", language));
    let title = svg
        .children
        .iter()
        .position(|child| matches!(child, Node::Element(e) if e.name == "title"));
    svg.children
        .insert(title.map_or(0, |i| i + 1), Node::Element(description));
}

/// `drawingExportVariant(original, standards)` on the live drawing.
fn variant(
    live: &Element,
    options: &Options,
    with_standards: bool,
    base_view_box: &str,
) -> Variant {
    let mut svg = live.clone();
    translate(&mut svg, options.language, true);
    let replaced = svg
        .select_str("[data-standard-replaced]")
        .into_iter()
        .next();
    if with_standards {
        // The screen hides the original BB reading when the standard set owns it.
        if let Some(path) = replaced {
            svg.remove_all(vec![path]);
        }
    } else {
        svg.remove_all(svg.select_str("[data-standard-dimension-layer]"));
        if let Some(path) = replaced {
            svg.at_mut(&path).remove("data-standard-replaced");
        }
    }
    for path in svg.select_str("[data-shaded-member]") {
        svg.at_mut(&path).remove("data-shaded-member");
    }
    for path in svg.select_str("[data-studio-shade]") {
        let shape = svg.at_mut(&path);
        if let Some(style) = shape.get("style") {
            let kept = match style.find("--tube-shade:") {
                Some(at) => {
                    let end = style[at..].find(';').map_or(style.len(), |i| at + i + 1);
                    format!("{}{}", &style[..at], &style[end..])
                        .trim()
                        .to_string()
                }
                None => style.to_string(),
            };
            if kept.is_empty() {
                shape.remove("style");
            } else {
                shape.set("style", kept);
            }
        }
        shape.remove("data-studio-shade");
    }
    if !options.centerlines {
        svg.remove_all(svg.select_str("[data-tube-centerline]"));
    }
    svg.remove_all(svg.select_str(r#"[data-plan-chainline][display="none"]"#));
    if let Some(grid) = svg
        .select_str(drawing_parts::GRID_SELECTOR)
        .into_iter()
        .next()
    {
        if !options.grid && svg.at(&grid).get("display") == Some("none") {
            let mut remove = vec![grid];
            remove.extend(
                svg.select(&Selector::parse(r#"[id="bike-grid"]"#))
                    .into_iter()
                    .take(1),
            );
            svg.remove_all(remove);
        }
    }
    if options.rear_clear_plan {
        svg.remove_all(svg.select_str("[data-seating], [data-drivetrain]"));
    }
    static_drawing(&mut svg, options.language, options.large_text);
    let viewport_svg = svg.serialize();
    svg.set("viewBox", base_view_box);
    Variant {
        svg: svg.serialize(),
        viewport_svg,
    }
}

/// Studio's two exports of a drawing (`currentDrawingExport`): `scene` is the
/// preview result (`preview_switchable`: `svg`, `document`, `drawing_nodes`,
/// …). The standard variant draws every chosen reading that fits on
/// `options.screen` (`withChosenReadings`); the plain one has none.
pub fn export_variant(scene: &Value, options: &Options) -> CoreResult<Export> {
    let mut live = live_drawing(scene, options)?;
    let base_view_box = live.get("viewBox").unwrap_or_default().to_string();
    let chosen = standards::chosen(scene, options.view, options.choice);
    let mut placed = Vec::new();
    if !chosen.rows.is_empty() {
        live.remove_all(live.select_str("[data-standard-dimension-layer]"));
        let blockers = blockers(
            &live,
            &options.screen,
            options.rear_clear_plan,
            options.text_box,
        );
        placed = standards::place(
            &chosen.rows,
            &Placement {
                screen: options.screen,
                blockers,
                text_width: options.text_width,
                narrow: options.narrow,
                large_text: options.large_text,
                language: options.language,
                drag: None,
            },
        );
        if !placed.is_empty() {
            let layers = standards::layers(&placed, &options.screen, options.large_text, false);
            standards::insert_layers(&mut live, layers);
        }
    }
    let drawn: Vec<&'static str> = placed.iter().map(|p| p.id).collect();
    let standard = variant(&live, options, true, &base_view_box);
    let plain = variant(&live, options, false, &base_view_box);
    let (with_codes, _) = standards::export_standards(&scene["document"], &chosen, Some(&drawn));
    Ok(Export {
        plain,
        standard,
        drawn,
        placed,
        standard_by_default: chosen.active && !with_codes.codes.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_drawing_drops_editor_state() {
        let mut svg = svg_tree::parse(r#"<svg xmlns="http://www.w3.org/2000/svg" role="group"><title>T</title><circle data-drag="x" r="3"/><g class="selected-wheel" tabindex="0" role="button"><path class="a hover b"/></g></svg>"#).unwrap();
        static_drawing(&mut svg, "en", false);
        assert_eq!(
            svg.serialize(),
            r#"<svg xmlns="http://www.w3.org/2000/svg" role="group"><title>T</title><desc data-export-description="">Static drawing exported from BikeCraft Studio. Lengths in millimetres, angles in degrees; 1 SVG unit = 1 mm.</desc><g><path class="a b"/></g></svg>"#
        );
    }

    #[test]
    fn translation_switches_title_and_labels() {
        let mut svg = svg_tree::parse(r#"<svg xmlns="http://www.w3.org/2000/svg" data-drawing-aria-it="Bici" data-drawing-aria-en="Bike"><title data-x="1">Bici</title><text data-drawing-text-it="ciao" data-drawing-text-en="hello">ciao</text></svg>"#).unwrap();
        translate(&mut svg, "en", false);
        translate(&mut svg, "en", true);
        assert_eq!(
            svg.serialize(),
            r#"<svg xmlns="http://www.w3.org/2000/svg" xml:lang="en" aria-label="Bike"><title data-x="1">Bici</title><text>hello</text></svg>"#
        );
    }
}
