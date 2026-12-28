//! Tube shades: Studio's `tube-shades.js` (`applyTubeShades`).
//!
//! Every frame member gets its own lightness of the frame colour so neighbouring
//! tubes read apart on screen. Studio marks the member's shape with
//! `data-studio-shade` (`fill` or `stroke`) and a `--tube-shade` CSS colour; the
//! exported drawing drops both again (`drawingExportVariant`). [`marks`] finds
//! the shapes and their colours, [`apply`] writes Studio's marks, [`paint`]
//! writes plain `fill`/`stroke` colours for renderers without CSS.

use crate::svg_tree::{Element, Path, Selector};
use serde_json::Value;

/// Ordinary members have separated lightness levels.
const LEVELS: &[(&str, f64)] = &[
    ("bb_shell", 0.32),
    ("top_tube", 0.43),
    ("down_tube", 0.36),
    ("seat_tube", 0.53),
    ("head_tube", 0.58),
    ("fork", 0.64),
    ("fork_steerer", 0.48),
    ("fork_crown", 0.50),
    ("fork_blade_left", 0.42),
    ("fork_blade_drive", 0.63),
    ("fork_blade_right", 0.63),
    ("seatstay_left", 0.39),
    ("seatstay_drive", 0.46),
    ("chainstay_left", 0.49),
    ("chainstay_drive", 0.55),
    ("seat_bridge", 0.61),
    ("chain_bridge", 0.41),
    ("captain-seat", 0.53),
    ("stoker-seat", 0.37),
    ("stoker-top", 0.61),
    ("boom", 0.47),
    ("head", 0.58),
    ("chain-stay", 0.55),
    ("seat-stay", 0.43),
];

const MEMBERS: &str = r#"[data-special-member], [data-extra-tube], [data-rear-part], [data-proxy-stay], [data-tube]:not([data-seat-sleeve]), [data-view-part="bb_shell"], [data-view-part="head_tube"], [data-view-part="fork"], [data-component="fork"][data-front-end]"#;

/// The default frame colour when the project has no appearance.
pub const DEFAULT_HUE: &str = "#40644f";

/// A member's lightness: its fixed level, or one derived from its id (FNV-1a,
/// then mixed), so removing a neighbour never recolours a tube.
pub fn lightness(id: &str) -> f64 {
    if let Some((_, level)) = LEVELS.iter().find(|(key, _)| *key == id) {
        return *level;
    }
    let mut hash: u32 = 0x811c_9dc5;
    for character in id.chars() {
        hash = (hash ^ character as u32).wrapping_mul(0x0100_0193);
    }
    hash = (hash ^ (hash >> 16)).wrapping_mul(0x045d_9f3b);
    0.34 + f64::from(hash ^ (hash >> 16)) / 4_294_967_296. * 0.30
}

/// Whether the shape is shaded as a fill or as a stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Fill,
    Stroke,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::Stroke => "stroke",
        }
    }
}

/// One shaded shape.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    /// The member element.
    pub member: Path,
    /// The shape inside it (the member itself for a polyline).
    pub shape: Path,
    pub mode: Mode,
    /// The member id the lightness comes from.
    pub id: String,
    /// The frame colour of its part (`appearance.colors[part]`, `base`, default).
    pub hue: String,
}

impl Mark {
    /// Studio's CSS colour, `oklch(from <hue> <L> min(c, 0.065) h)`.
    pub fn css(&self) -> String {
        format!(
            "oklch(from {} {} min(c, 0.065) h)",
            self.hue,
            crate::svg_tree::js_number(lightness(&self.id))
        )
    }

    /// The same colour as `#rrggbb`.
    pub fn hex(&self) -> String {
        shade_hex(&self.hue, lightness(&self.id))
    }
}

fn dataset<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    element.get(name)
}

/// The shaded shapes of a drawing (`applyTubeShades` without the writes).
pub(crate) fn marks(svg: &Element, project: &Value) -> Vec<Mark> {
    let frame = project
        .get("frame")
        .filter(|f| !f.is_null())
        .unwrap_or(project);
    let paint = &frame["appearance"];
    let selector = Selector::parse(MEMBERS);
    let mut out = Vec::new();
    for path in svg.select(&selector) {
        let member = svg.at(&path);
        let rear_part = dataset(member, "data-rear-part");
        if rear_part.is_some_and(|p| p.starts_with("dropout")) {
            continue;
        }
        let rear_tube = rear_part.map(|part| match part.split_once('_') {
            Some((kind @ ("chain" | "seat"), side @ ("left" | "drive"))) => {
                format!("{kind}stay_{side}")
            }
            _ => part.to_string(),
        });
        let front_end = dataset(member, "data-front-end");
        let id = dataset(member, "data-special-member")
            .map(str::to_string)
            .or_else(|| dataset(member, "data-extra-tube").map(|t| format!("extra:{t}")))
            .or(rear_tube)
            .or_else(|| dataset(member, "data-proxy-stay").map(str::to_string))
            .or_else(|| dataset(member, "data-tube").map(str::to_string))
            .or_else(|| dataset(member, "data-view-part").map(str::to_string))
            .or_else(|| front_end.map(str::to_string));
        let Some(id) = id else { continue };
        let part = if id.starts_with("seatstay_") || id == "seat_bridge" {
            "seat_stays"
        } else if id.starts_with("chainstay_") || id == "chain_bridge" {
            "chain_stays"
        } else if front_end.is_some() {
            "fork"
        } else {
            id.as_str()
        };
        let hue = paint["colors"][part]
            .as_str()
            .or_else(|| paint["base"].as_str())
            .unwrap_or(DEFAULT_HUE)
            .to_string();
        let (shape, mode) = if member.name == "polyline" {
            (path.clone(), Mode::Stroke)
        } else {
            let Some(index) = member
                .children
                .iter()
                .position(|child| matches!(child, crate::svg_tree::Node::Element(_)))
            else {
                continue;
            };
            let child = member.at(&[index]);
            if !matches!(
                child.name.as_str(),
                "path" | "polygon" | "rect" | "circle" | "polyline"
            ) {
                continue;
            }
            let mut shape = path.clone();
            shape.push(index);
            let mode = if child.name == "polyline" {
                Mode::Stroke
            } else {
                Mode::Fill
            };
            (shape, mode)
        };
        out.push(Mark {
            member: path,
            shape,
            mode,
            id,
            hue,
        });
    }
    out
}

/// Studio's live marks: `data-studio-shade`, the `--tube-shade` style property
/// and `data-shaded-member`.
pub(crate) fn apply(svg: &mut Element, project: &Value) {
    for mark in marks(svg, project) {
        let css = mark.css();
        let shape = svg.at_mut(&mark.shape);
        shape.set("data-studio-shade", mark.mode.as_str());
        let style = shape.get("style").unwrap_or_default();
        let style = if style.trim().is_empty() {
            format!("--tube-shade: {css};")
        } else {
            format!("{} --tube-shade: {css};", style.trim())
        };
        shape.set("style", style);
        svg.at_mut(&mark.member).set("data-shaded-member", "");
    }
}

/// One shaded shape of a drawing, in document order.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    /// The member id the lightness comes from (`top_tube`, `extra:3`, …).
    pub id: String,
    pub mode: Mode,
    /// Studio's CSS colour (`--tube-shade`).
    pub css: String,
    /// The same colour as `#rrggbb`.
    pub hex: String,
}

/// The tube shades of a drawing SVG for `project` (the document).
pub fn shades(svg: &str, project: &Value) -> bikecraft_core::CoreResult<Vec<Shade>> {
    let tree = crate::svg_tree::parse(svg)?;
    Ok(marks(&tree, project)
        .into_iter()
        .map(|mark| Shade {
            css: mark.css(),
            hex: mark.hex(),
            id: mark.id,
            mode: mark.mode,
        })
        .collect())
}

/// Paint the shades as plain colours (for rasterisers without CSS): the shape's
/// `fill` or `stroke` becomes the shade.
pub fn paint(svg: &str, project: &Value) -> bikecraft_core::CoreResult<String> {
    let mut tree = crate::svg_tree::parse(svg)?;
    for mark in marks(&tree, project) {
        let hex = mark.hex();
        tree.at_mut(&mark.shape).set(mark.mode.as_str(), hex);
    }
    Ok(tree.serialize())
}

fn parse_hex(hue: &str) -> Option<[f64; 3]> {
    // Cut two bytes at a time below: only ASCII is a colour.
    let hex = hue.strip_prefix('#').filter(|hex| hex.is_ascii())?;
    let digits: Vec<u8> = match hex.len() {
        3 | 4 => hex
            .chars()
            .take(3)
            .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
            .collect::<Option<_>>()?,
        6 | 8 => (0..3)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
            .collect::<Option<_>>()?,
        _ => return None,
    };
    Some([0, 1, 2].map(|i| f64::from(digits[i]) / 255.))
}

fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    }
}

/// `oklch(from <hue> <lightness> min(c, 0.065) h)` as sRGB `#rrggbb`.
pub fn shade_hex(hue: &str, lightness: f64) -> String {
    let [r, g, b] = parse_hex(hue)
        .unwrap_or([0.251, 0.392, 0.310])
        .map(to_linear);
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let bb = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    let chroma = a.hypot(bb).min(0.065);
    let angle = bb.atan2(a);
    let (a, bb) = (chroma * angle.cos(), chroma * angle.sin());
    let l_ = lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * bb;
    let m_ = lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * bb;
    let s_ = lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * bb;
    let (l, m, s) = (l_.powi(3), m_.powi(3), s_.powi(3));
    let rgb = [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ];
    let [r, g, b] = rgb.map(|c| (from_linear(c).clamp(0., 1.) * 255.).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lightness_matches_studio() {
        assert_eq!(lightness("top_tube"), 0.43);
        // Values from Studio's lightness() in the browser.
        let extra = lightness("extra:1");
        assert!((0.34..0.64).contains(&extra));
        assert_ne!(lightness("extra:1"), lightness("extra:2"));
    }

    /// A project's colour is text a file may carry: anything else is no colour.
    #[test]
    fn a_colour_of_any_letters_is_no_colour() {
        for hue in ["#€€", "#中中", "#ź1ź", "#é1234", "#👨", "#", ""] {
            assert_eq!(parse_hex(hue), None, "{hue}");
        }
    }

    #[test]
    fn marks_follow_the_members_and_colours() {
        let svg = crate::svg_tree::parse(r##"<svg xmlns="http://www.w3.org/2000/svg"><g data-tube="top_tube"><path d="M0 0"/></g><g data-tube="seat_tube" data-seat-sleeve=""><path/></g><polyline data-rear-part="chain_left"/><g data-rear-part="dropout_left"><path/></g><g data-component="fork" data-front-end="fork_crown"><rect/></g></svg>"##).unwrap();
        let project = json!({"appearance":{"base":"#aa0000","colors":{"fork":"#0000aa"}}});
        let marks = marks(&svg, &project);
        let summary: Vec<_> = marks
            .iter()
            .map(|m| (m.id.as_str(), m.mode, m.hue.as_str()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("top_tube", Mode::Fill, "#aa0000"),
                ("chainstay_left", Mode::Stroke, "#aa0000"),
                ("fork_crown", Mode::Fill, "#0000aa"),
            ]
        );
        // A grey stays grey; lightness sets the level.
        assert_eq!(shade_hex("#808080", 0.0), "#000000");
        assert_eq!(shade_hex("#808080", 1.0), "#ffffff");
    }
}
