//! Measurement guides. Only compact drawing ids and field letters live in the initial form.
use super::{text, Lang, Slot, Spec};
use crate::forms::{parse, Form, Unit};
use crate::settings::Units;
use std::borrow::Cow;

#[inline(never)]
pub(in crate::forms) fn state(form: &Form, draft: &[String], units: Units) -> String {
    let get = |key: &str| form.fields.iter().position(|f| f.key == key).and_then(|i| draft.get(i)).map(String::as_str);
    match form.diagram {
        Some("guide_fit") => get("target_bike").or_else(|| get("target_rider")).or_else(|| get("target_custom")).unwrap_or_default().into(),
        Some("guide_fixture") if get("origin") == Some("rear_axle") => "rear".into(),
        Some("guide_photo") => {
            let point = |key, default, x, z| anchor(get(key).unwrap_or(default), |k| parse(units, Unit::Mm, get(k)?), x, z);
            let (a, b) = (point("atarget", "rear_axle", "amx", "amz"), point("btarget", "front_axle", "bmx", "bmz"));
            format!("{} {} {} {}", a.0, a.1, b.0, b.1)
        }
        _ => String::new(),
    }
}

// Schematic side elevation. Keep manual points within the illustration even for outlying coordinates.
fn anchor(target: &str, value: impl Fn(&str) -> Option<f64>, x: &str, z: &str) -> (usize, usize) {
    match target {
        "bb" => (104, 86),
        "head_top" => (163, 29),
        "front_axle" => (194, 76),
        "manual" => (
            (104. + value(x).unwrap_or_default() * 0.14).clamp(20., 220.) as usize,
            (86. - value(z).unwrap_or_default() * 0.14).clamp(20., 112.) as usize,
        ),
        _ => (46, 76),
    }
}

fn points(state: &str) -> [(usize, usize); 2] {
    let mut nums = state.split_whitespace().filter_map(|s| s.parse().ok());
    let mut next = || (nums.next().unwrap_or_default(), nums.next().unwrap_or_default());
    [next(), next()]
}

fn view<'a>(spec: &'a Spec) -> &'a str {
    if spec.id == "guide_fit" {
        spec.state
    } else {
        spec.id
    }
}

pub(super) fn caption(lang: Lang, spec: &Spec, slot: Option<&Slot>) -> Cow<'static, str> {
    Cow::Borrowed(text(lang, view(spec), slot.map_or("legend", |s| s.key)))
}

pub(super) fn marks(lang: Lang, spec: &Spec) -> Cow<'static, str> {
    if spec.id != "guide_photo" {
        return Cow::Borrowed(text(lang, view(spec), "marks"));
    }
    let [(mut x, y), (mut u, v)] = points(spec.state);
    // Two coincident matches are invalid, but both must stay reachable while correcting them.
    if x.abs_diff(u) < 32 && y.abs_diff(v) < 32 {
        x = ((x + u) / 2).clamp(36, 204) - 18;
        u = x + 36;
    }
    Cow::Owned(format!("ax {} {};bx {} {}", x as f32 / 240., y as f32 / 132., u as f32 / 240., v as f32 / 132.))
}

pub(super) fn svg(lang: Lang, spec: &Spec, empty: bool) -> String {
    let id = view(spec);
    let mut art = text(lang, id, "svg").to_owned();
    match id {
        "guide_fixture" => art = art.replace("{origin}", if spec.state == "rear" { "36 92" } else { "94 92" }),
        "guide_photo" => {
            let [(x, y), (u, v)] = points(spec.state);
            let mut line = format!(r#"<path stroke-dasharray="4 2" d="M{x} {y}L{u} {v}"/>"#);
            for (key, letter, a, b) in [("ax", "A", x, y), ("bx", "B", u, v)] {
                line.push_str(&format!(r#"<circle data-d="{key}" cx="{a}" cy="{b}" r="16"/>"#));
                if empty {
                    line.push_str(&format!(r#"<g transform="translate({a} {b})" fill="black" stroke="none"><circle data-theme="marker" fill="black" r="14"/><circle fill="white" r="11"/><text data-theme="marker-label" text-anchor="middle" font-size="16" y="5">{letter}</text></g>"#));
                }
            }
            art = art.replace("{span}", &line);
        }
        _ => {}
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::{Field, Kind};
    use bikecraft_ui_kit::theme::{Accent, Tokens};

    #[test]
    fn guides_have_localized_datums_and_separate_targets() {
        for (id, state, keys) in [
            ("guide_fit", "saddle_height", "saddle_height"),
            ("guide_fit", "crank_length", "crank"),
            ("guide_fit", "saddle_xy", "saddle_x saddle_z"),
            ("guide_fit", "handlebar_xy", "bar_x bar_z"),
            ("guide_fit", "hands_xy", "hands_x hands_z"),
            ("guide_fit", "rider_anatomy", "thigh shank torso upper_arm forearm"),
            ("guide_fixture", "", "tilt lower upper"),
            ("guide_fixture", "rear", "tilt lower upper"),
            ("guide_cut", "", "head_top head_bottom bb_left bb_drive"),
            ("guide_gears", "", "cadence_rpm ratio rollout speed"),
            ("guide_photo", "46 76 194 76", "ax bx"),
            ("guide_photo", "104 86 104 86", "ax bx"),
        ] {
            let spec = Spec {
                id,
                state,
                height: 130.,
                aspect: 0.59,
                min_height: None,
                chips: false,
                badges_below: false,
                room: 400.,
                frame: false,
                context: None,
                tube_ends: None,
                tube_hosts: [""; 2],
                open: true,
            };
            for lang in Lang::ALL {
                let art = svg(lang, &spec, false);
                assert!(!art.contains('{') && lang.has(&format!("diagram.{}.legend", view(&spec))));
                for chunk in art.split("font-size=\"").skip(1) {
                    assert!(chunk.split('"').next().unwrap().parse::<f32>().unwrap() * 0.9 >= 11.);
                }
                for dark in [false, true] {
                    let tokens = Tokens::new(dark, Accent::Blue);
                    for empty in [true, false] {
                        let themed = crate::preview::themed_svg(&svg(lang, &spec, empty), &tokens, false, false).unwrap();
                        usvg::Tree::from_str(&themed, &usvg::Options::default()).unwrap();
                    }
                }
                let mut seen: Vec<(f32, f32)> = vec![];
                for field in keys.split_whitespace() {
                    let key = if id == "guide_fit" { format!("measurement:{field}") } else { field.into() };
                    assert!(art.contains(&format!(r#"data-d="{key}""#)) && lang.has(&format!("diagram.{}.{key}", view(&spec))));
                    let [x, y] = super::super::mark(&marks(lang, &spec), &key).unwrap();
                    let xml = usvg::roxmltree::Document::parse(&art).unwrap();
                    for node in xml.descendants().filter(|n| n.has_tag_name("text")) {
                        let offset = if node.parent_element().unwrap().has_attribute("transform") {
                            if state == "rear" {
                                (36., 92.)
                            } else {
                                (94., 92.)
                            }
                        } else {
                            (0., 0.)
                        };
                        let coord = |attr: &str| node.attribute(attr).unwrap().parse::<f32>().unwrap();
                        let (left, base) = (coord("x") + offset.0, coord("y") + offset.1);
                        let right = left
                            + match node.text().unwrap() {
                                "BB (0,0)" => 64.,
                                "← +Y" => 42.,
                                "+" | "−" => 12.,
                                _ => 24.,
                            };
                        for width in 224..=360 {
                            let scale = ((width - 8) as f32 / 240.).min(122. / 132.);
                            let r = 12. / scale;
                            let (cx, cy) = (240. * x, 132. * y);
                            assert!(
                                cx + r < left || cx - r > right || cy + r < base - 14. || cy - r > base + 4.,
                                "{id} {key} touches {:?}",
                                node.text()
                            );
                        }
                    }
                    // At 224 pt width, after the 4 pt inset, one drawing unit is 0.9 pt.
                    let (x, y) = (216. * x, 118.8 * y);
                    assert!((12.0..=204.).contains(&x) && (12.0..=106.8).contains(&y));
                    assert!(seen.iter().all(|(a, b)| (x - a).abs() >= 24. || (y - b).abs() >= 24.));
                    let tips: &[(f32, f32)] = match view(&spec) {
                        "saddle_height" => &[(56., 26.), (78., 101.)],
                        "crank_length" => &[(111., 23.), (187., 78.)],
                        "guide_fixture" => &[(132., 70.), (142., 6.), (186., 119.), (155., 40.), (166., 68.)],
                        "guide_cut" => &[(59., 9.), (59., 123.), (103., 66.), (231., 66.)],
                        _ => &[],
                    };
                    assert!(tips.iter().all(|(a, b)| (x - a * 0.9).hypot(y - b * 0.9) > 16.));
                    seen.push((x, y));
                }
            }
        }
    }

    #[test]
    fn guides_follow_live_draft_selections() {
        let draft = |id, pairs: &[(&str, &str)]| {
            let mut form = Form { diagram: Some(id), ..Default::default() };
            for (key, _) in pairs {
                form.push(Field::new(*key, "", Kind::Text, ""));
            }
            state(&form, &pairs.iter().map(|(_, v)| v.to_string()).collect::<Vec<_>>(), Units::Millimetres)
        };
        for mode in ["target_custom", "target_bike", "target_rider"] {
            assert_eq!(draft("guide_fit", &[(mode, "saddle_xy")]), "saddle_xy");
        }
        assert_eq!(draft("guide_fixture", &[("origin", "rear_axle")]), "rear");
        assert_eq!(draft("guide_fixture", &[("origin", "bb")]), "");
        assert_eq!(draft("guide_photo", &[]), "46 76 194 76");
        assert_eq!(draft("guide_photo", &[("atarget", "bb"), ("btarget", "head_top")]), "104 86 163 29");
        assert_eq!(draft("guide_photo", &[("atarget", "manual"), ("amx", "100"), ("amz", "200")]), "118 58 194 76");
    }

    #[test]
    fn guides_keep_contrast() {
        use super::super::tests::contrast;
        for dark in [false, true] {
            let t = Tokens::new(dark, Accent::Blue);
            assert!(contrast(t.drawing.frame, t.drawing.bg) >= 4.5 && contrast(t.text, t.drawing.bg) >= 4.5);
            for active in [false, true] {
                let (fill, ink) = t.badge_colors(active);
                assert!(contrast(fill, ink) >= 4.5);
            }
            assert!(contrast(t.drawing.dimension, t.drawing.bg) >= 3. && contrast(t.accent, t.drawing.bg) >= 3.);
        }
    }

    #[test]
    fn guides_only_on_relevant_views() {
        let mut app = crate::app::BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.new_from_starter("road");
        for cmd in ["cut_list", "tube_stock"] {
            app.open_command(cmd);
            assert_eq!(crate::form_ui::diagram_open_key(cmd), "diagram_open_workshop");
            for view in ["fixture", "cutlist", "stock", "inventory", "joints", "inspection", "tube_sheets"] {
                app.panel_mut().unwrap().sel.insert("view".into(), view.into());
                let form = crate::forms::build(&app, cmd, &app.panel().unwrap().sel);
                let expected = match view {
                    "fixture" => Some("guide_fixture"),
                    "cutlist" => Some("guide_cut"),
                    _ => None,
                };
                assert_eq!(form.diagram, expected);
            }
        }
        let custom = crate::forms::build(&app, "assisted_fit", &[("mode".into(), "custom".into())].into());
        assert_eq!(custom.diagram, None);
        for (mode, targets) in [("bike", "saddle_height saddle_xy handlebar_xy hands_xy crank_length"), ("rider", "rider_anatomy")] {
            for target in targets.split_whitespace() {
                let sel = [("mode".into(), mode.into()), (format!("target_{mode}"), target.into())].into();
                let form = crate::forms::build(&app, "assisted_fit", &sel);
                let draft: Vec<_> = form.fields.iter().map(|f| f.value.clone()).collect();
                assert_eq!(state(&form, &draft, Units::Millimetres), target);
                let marks = text(Lang::It, target, "marks");
                for (field, letter) in form.fields.iter().filter(|f| f.key.starts_with("measurement:")).zip('A'..) {
                    assert_eq!(field.letter, Some(letter));
                    assert!(super::super::mark(marks, &field.key).is_some());
                }
            }
        }
    }
}
