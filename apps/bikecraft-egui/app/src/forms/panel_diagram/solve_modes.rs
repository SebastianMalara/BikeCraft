//! The dimensions each of the three calculation selectors sets and derives.

use std::fmt::Write as _;

use bikecraft_presentation::standard_dimensions;

use super::text;
use crate::i18n::Lang;

const ID: &str = "solve_modes";
const REACH: &str = "reach";
const STACK: &str = "stack";
const ETT: &str = "effective_top_tube";
const CS: &str = "chainstay";
const HORIZONTAL: &str = "rear_horizontal";
const AXLE_SEAT: &str = "rear_axle_to_seat_tube";
const BEND: &str = "seat_bend_offset";
const DROP: &str = "bb_drop";
const HEIGHT: &str = "bb_height";
const PEDAL: &str = "pedal_axle_height";

fn label(lang: Lang, part: &str) -> &'static str {
    text(lang, ID, part)
}

struct Guides {
    set: &'static [&'static str],
    calculated: &'static [&'static str],
    fixed: &'static [&'static str],
}

fn guides(mode: &str) -> Guides {
    let (set, calculated, fixed): (&[_], &[_], &[_]) = match mode {
        "effective_top_tube_stack" => (&[ETT, STACK], &[REACH], &[]),
        "effective_top_tube_angle" => (&[ETT, "top_tube_angle"], &[REACH, STACK], &[]),
        "front_center_head_length" => (&["front_center", "head_length"], &[REACH], &[STACK]),
        "handlebar_xy" => (&["handlebar_x", "handlebar_z"], &[REACH, STACK], &[]),
        "handlebar_distances" => (&["bb_to_handlebar", "saddle_to_handlebar"], &[REACH, STACK], &[]),
        "hand_polar" => (&["bb_to_hands", "bb_to_hands_angle"], &[REACH, STACK], &[]),
        "chainstay" => (&[CS], &[HORIZONTAL], &[]),
        "rear_horizontal" => (&[HORIZONTAL], &[CS], &[]),
        "rear_wheel_gap" => (&["rear_wheel_gap"], &[CS, HORIZONTAL], &[]),
        "rear_wheel_gap_bb" => (&["rear_wheel_gap_bb"], &[CS, HORIZONTAL], &[]),
        "rear_axle_seat_direct" => (&[AXLE_SEAT, CS], &[BEND, HORIZONTAL], &[]),
        "rear_axle_seat_horizontal" => (&[AXLE_SEAT, HORIZONTAL], &[BEND, CS], &[]),
        "bb_drop" => (&[DROP], &[HEIGHT], &[]),
        "bb_drop_pedal" => (&[DROP], &[HEIGHT, PEDAL], &[]),
        "bb_height" => (&[HEIGHT], &[DROP], &[]),
        "bb_height_pedal" => (&[HEIGHT], &[DROP, PEDAL], &[]),
        "pedal_axle_height" => (&[PEDAL], &[HEIGHT, DROP], &[]),
        _ => (&[REACH, STACK], &[ETT], &[]),
    };
    Guides { set, calculated, fixed }
}

fn name(lang: Lang, key: &str) -> &'static str {
    match standard_dimensions::code(key) {
        "?" => label(lang, if key == "rear_wheel_gap_bb" { "rear_wheel_gap" } else { key }),
        code => code,
    }
}

pub(super) fn note(lang: Lang) -> &'static str {
    label(lang, "edit")
}

pub(super) fn caption(lang: Lang, mode: &str) -> String {
    let guides = guides(mode);
    let names = |keys: &[&str]| keys.iter().map(|key| name(lang, key)).collect::<Vec<_>>().join(", ");
    let mut caption =
        format!("{} · {}\n{} · {}", label(lang, "set"), names(guides.set), label(lang, "calculated"), names(guides.calculated));
    let detail = match mode {
        "rear_axle_seat_direct" | "rear_axle_seat_horizontal" => "bend",
        "rear_wheel_gap" => "gap_seat",
        "rear_wheel_gap_bb" => "gap_bb",
        _ => return caption,
    };
    let separator = if caption.ends_with('.') { " " } else { ". " };
    let _ = write!(caption, "{separator}{}", label(lang, detail));
    caption
}

fn point(svg: &mut String, lang: Lang, key: &str, x: i32, y: i32, label_at: [i32; 2], anchor: &str) {
    let label = label(lang, key);
    let [label_x, label_y] = label_at;
    let _ = write!(
        svg,
        r##"<circle cx="{x}" cy="{y}" r="3.5" fill="black" stroke="white"/><text x="{label_x}" y="{label_y}" text-anchor="{anchor}" font-size="14" fill="black" stroke="white">{label}</text>"##
    );
}

pub(super) fn svg(lang: Lang, mode: &str, front: bool) -> String {
    let (view, bounds, style, legend_y) =
        if front { ("front", "-8 -25 411 294", "primary", 259) } else { ("rear", "0 0 400 278", "rear", 267) };
    let guides = guides(mode);
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{bounds}" fill="none" stroke="#657568" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" font-family="DejaVu Sans" font-size="17" font-weight="bold" paint-order="stroke" >"##
    );
    // Keep the frame and wheel silhouettes of Fix 01 and RZ-02. Only the rear's five side
    // outline elements are used here, before its first dimension guide.
    let bend = guides.calculated.contains(&BEND);
    let pedal = guides.set.contains(&PEDAL) || guides.calculated.contains(&PEDAL);
    for outline in text(lang, style, "svg").lines().skip(1).take_while(|line| !line.contains("data-d=")) {
        if front {
            svg.push_str(outline);
        } else {
            let mut outline = outline.replace("M8 291H392M195 300V462", "");
            if bend {
                outline = outline.replace("M214 18L250 153M260 146L226 18H214", "M214 18L258 106L247 150M260 151L270 105L226 18H214");
            }
            if !pedal {
                outline = outline.replace("M253 151V191M242 191H266", "").replace("M250 191h6m-3 -3v6", "");
            }
            svg.push_str(&outline);
        }
    }
    let cockpit = matches!(mode, "handlebar_xy" | "handlebar_distances" | "hand_polar");
    if cockpit {
        svg.push_str(r##"<path d="M262 62L251 28L295 17Q315 14 330 25L334 36" stroke="black" stroke-width="2.5"/>"##);
        if mode == "handlebar_distances" {
            svg.push_str(r##"<path d="M118 73L108 36M95 37L119 36" stroke="black" stroke-width="2.5"/>"##);
        }
    }
    for line in label(lang, view).lines() {
        let Some(key) = line.split_once(r#"data-guide=""#).and_then(|(_, tail)| tail.split('"').next()) else { continue };
        let (role, dash, name) = if guides.set.contains(&key) {
            ("mode-set", "", name(lang, key).to_owned())
        } else if guides.calculated.contains(&key) {
            ("mode-calculated", r#"stroke-dasharray="6 4""#, name(lang, key).to_owned())
        } else if guides.fixed.contains(&key) {
            ("mode-fixed", "", format!("{} · {}", name(lang, key), label(lang, "fixed")))
        } else {
            continue;
        };
        let width = if role == "mode-fixed" { 1.5 } else { 2.8 };
        let ink = format!(r##"data-theme="{role}" stroke="#657568" stroke-width="{width}" {dash}"##);
        svg.push_str(&line.replace(r#"data-ink="""#, &ink).replace("{role}", role).replace("{name}", &name));
    }
    if cockpit {
        if mode == "hand_polar" {
            point(&mut svg, lang, "hand_point", 334, 36, [400, 18], "end");
        } else {
            point(&mut svg, lang, "bar_point", 295, 17, [400, -4], "end");
            if mode == "handlebar_distances" {
                point(&mut svg, lang, "saddle_point", 108, 36, [12, 27], "start");
            }
        }
    }
    for (x, key, role, dash) in [(12, "set", "mode-set", ""), (213, "calculated", "mode-calculated", r#"stroke-dasharray="6 4""#)] {
        let y = legend_y - 6;
        let label = label(lang, key);
        let _ = write!(
            svg,
            r##"<path d="M{x} {y}h26" data-theme="{role}" stroke="#657568" stroke-width="2.8" {dash}/><text x="{}" y="{legend_y}" data-theme="{role}" fill="#657568" stroke="white" stroke-width="2">{label}</text>"##,
            x + 34
        );
    }
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_guides_have_localised_names_and_match_their_roles() {
        for (front, modes) in [
            (
                true,
                &[
                    "reach_stack",
                    "effective_top_tube_stack",
                    "effective_top_tube_angle",
                    "front_center_head_length",
                    "handlebar_xy",
                    "handlebar_distances",
                    "hand_polar",
                ][..],
            ),
            (
                false,
                &[
                    "chainstay",
                    "rear_horizontal",
                    "rear_wheel_gap",
                    "rear_wheel_gap_bb",
                    "rear_axle_seat_direct",
                    "rear_axle_seat_horizontal",
                    "bb_drop",
                    "bb_drop_pedal",
                    "bb_height",
                    "bb_height_pedal",
                    "pedal_axle_height",
                ],
            ),
        ] {
            for mode in modes {
                let expected = guides(mode);
                for lang in Lang::ALL {
                    let svg = svg(lang, mode, front);
                    let xml = usvg::roxmltree::Document::parse(&svg).unwrap();
                    let shown: Vec<_> = xml.descendants().filter(|n| n.has_attribute("data-guide")).collect();
                    assert_eq!(shown.len(), expected.set.len() + expected.calculated.len() + expected.fixed.len(), "{mode}");
                    for (keys, role) in
                        [(expected.set, "mode-set"), (expected.calculated, "mode-calculated"), (expected.fixed, "mode-fixed")]
                    {
                        for key in keys {
                            let node = shown.iter().find(|n| n.attribute("data-guide") == Some(key)).expect(key);
                            assert_eq!(node.attribute("data-theme"), Some(role), "{mode} {key}");
                            assert_eq!(node.has_attribute("stroke-dasharray"), role == "mode-calculated");
                            let text = node.children().find(|n| n.has_tag_name("text")).unwrap().text().unwrap();
                            assert!(text.starts_with(name(lang, key)) && !text.starts_with("diagram."), "{mode} {key}: {text}");
                        }
                    }
                }
            }
        }
        assert_eq!(guides("front_center_head_length").fixed, &[STACK]);
        for mode in ["rear_axle_seat_direct", "rear_axle_seat_horizontal"] {
            assert!(guides(mode).calculated.contains(&BEND));
        }
        assert!(!guides("bb_height").calculated.contains(&PEDAL));
        assert!(guides("bb_height_pedal").calculated.contains(&PEDAL));
    }
}
