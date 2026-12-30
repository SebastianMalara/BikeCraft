use super::{Slot, Spec, frame, lit_svg, lit_width, mark, reference_svg, text, visible_svg};
use crate::{i18n::Lang, preview};
use bikecraft_ui_kit::theme::{Accent, Tokens};
use egui::{Color32, ColorImage, Id, Pos2, Rect, Vec2, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use usvg::{roxmltree::Document, tiny_skia_path::PathSegment};

const SECTIONS: &str = "seat_od seat_wall head_od head_id head_upper_od bb_od bb_bore:2";
const BEND: &str = "offset_y_mm offset_z_mm radius_mm fraction:2";
const BEAM: &str = "beam_head beam_bb:2 beam_seat:2 beam_rear_datum beam_tube_od beam_tube_wall";
const BEAM_REAR: &str = "beam_plates_left beam_plates_drive beam_axle_od beam_axle_len beam_connections_left beam_connections_drive";
const MOTOR: &str = "rotation_deg:2 housing_length_mm:2 housing_height_mm:2 housing_center_x_mm housing_center_z_mm:2 output_z_mm output_x_mm:2 housing_width_mm:2 output_chainline_mm:3";
const BATTERY: &str = "battery_station_pct:2 battery_gap_mm:2 battery_length_mm:2 battery_height_mm:2 battery_width_mm:2";
const CARGO: &str = "cfg.deck_length_mm cfg.deck_height_mm cfg.front_bsd cfg.head_angle";
/// Diagram, element counts, desktop heights at 300 pt, phone heights at 220 pt.
type ViewFits = (&'static str, &'static [&'static str], &'static [u32], &'static [u32]);
const VIEWS: &[ViewFits] = &[
    ("tube_sections", &[SECTIONS], &[150, 165, 134], &[100]),
    ("seatstay_section", &["diameter_mm wall_mm seat_stay_drop"], &[150, 134], &[100]),
    ("chainstay_section", &["diameter_mm wall_mm rear_old:2"], &[150, 134], &[100]),
    ("stay_bend", &[BEND], &[150, 134], &[100]),
    ("stay_bend-seat", &[BEND], &[150, 134], &[100]),
    ("primary", &["reach:2 stack:2 head_angle:2 seat_angle:2 chainstay:2 bb_drop:2"], &[150, 134], &[121, 100]),
    (
        "import_frame",
        &[
            "reach:2 stack:2 head_angle:2 head_length:2 seat_angle:2 seat_length:2 chainstay:2 bb_drop:2 seat_bend_height:2 seat_bend_offset:2 seat_joint_inset:2 seat_stay_drop:2 top_joint_inset:2 down_joint_inset:2",
        ],
        &[164, 134],
        &[100],
    ),
    ("beam", &[BEAM], &[135, 134], &[99]),
    ("beam-rear", &[BEAM, BEAM_REAR], &[135, 134], &[99]),
    ("motor", &[MOTOR, BATTERY], &[135], &[99, 72]),
    ("motor-outer", &[MOTOR, BATTERY], &[135], &[99, 72]),
    ("motor-rack", &[MOTOR, BATTERY], &[135], &[99, 72]),
    ("motor-none", &[MOTOR], &[135], &[99, 72]),
    ("special_cargo", &[CARGO], &[144, 134], &[106]),
    ("special_wheel_deck", &[CARGO], &[144, 134], &[106]),
    (
        "special_longtail",
        &["cfg.deck_length_mm cfg.deck_top_from_axle_mm cfg.deck_front_from_axle_mm cfg.deck_width_mm"],
        &[144, 134],
        &[106],
    ),
];

fn expected(fields: &[&'static str]) -> BTreeMap<&'static str, usize> {
    fields
        .iter()
        .flat_map(|fields| fields.split_whitespace())
        .map(|field| field.split_once(':').map_or((field, 1), |(key, n)| (key, n.parse().unwrap())))
        .collect()
}

fn slots<'a>(keys: impl IntoIterator<Item = &'a str>) -> Vec<Slot<'a>> {
    ('A'..='Z')
        .zip(keys)
        .map(|(letter, key)| Slot { letter, key, name: key, field: Id::NULL, framed: true, enabled: true, focused: false, hovered: false })
        .collect()
}

fn art(id: &str, slots: &[Slot]) -> String {
    let lang = Lang::En;
    if id.starts_with("beam") {
        return lang.f(
            &format!("diagram.{id}.svg"),
            &[
                ("side", text(lang, "beam", "side")),
                ("section", text(lang, "beam", "section")),
                ("rear", text(lang, "beam", "rear")),
                ("left", text(lang, "beam", "left")),
                ("drive", text(lang, "beam", "drive")),
                ("example", ""),
            ],
        );
    }
    if id.starts_with("special_") && id != "special_tandem" {
        let spec = Spec {
            id,
            height: 144.0,
            aspect: 0.48,
            min_height: Some(134.0),
            chips: false,
            badges_below: false,
            room: 450.0,
            frame: false,
            context: None,
            tube_ends: None,
            tube_hosts: [""; 2],
            open: true,
            state: "",
        };
        return frame::svg(lang, &spec, slots, None, false);
    }
    let svg = text(lang, id, "svg");
    if matches!(id, "tube_sections" | "import_frame") { visible_svg(svg, slots) } else { svg.to_owned() }
}

fn counts(svg: &str) -> BTreeMap<String, usize> {
    let doc = Document::parse(svg).unwrap();
    let mut counts = BTreeMap::new();
    for key in doc.descendants().filter_map(|n| n.attribute("data-d")) {
        *counts.entry(key.to_owned()).or_default() += 1;
    }
    counts
}

fn discrepancies(id: &str, svg: &str, expected: &BTreeMap<&str, usize>) -> Vec<String> {
    let found = counts(svg);
    expected
        .keys()
        .copied()
        .chain(found.keys().map(String::as_str))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|key| {
            let want = expected.get(key).copied().unwrap_or_default();
            let got = found.get(key).copied().unwrap_or_default();
            (want != got).then(|| format!("{id}/{key}: {got} elements, expected {want}"))
        })
        .collect()
}

#[test]
fn measurement_stroke_element_counts() {
    let errors: Vec<_> = VIEWS
        .iter()
        .flat_map(|&(id, fields, _, _)| {
            let expected = expected(fields);
            discrepancies(id, &art(id, &slots(expected.keys().copied())), &expected)
        })
        .collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn measurement_stroke_count_rejects_a_missing_element_with_other_leaders_present() {
    for (id, field, want) in [("stay_bend", "fraction", BEND), ("chainstay_section", "rear_old", "diameter_mm wall_mm rear_old:2")] {
        let expected = expected(&[want]);
        let svg = art(id, &slots(expected.keys().copied()));
        let doc = Document::parse(&svg).unwrap();
        let removed = doc.descendants().find(|n| n.attribute("data-d") == Some(field)).unwrap();
        let mut damaged = svg.clone();
        damaged.replace_range(removed.range(), "");
        assert_eq!(discrepancies(id, &damaged, &expected), [format!("{id}/{field}: 1 elements, expected 2")]);
    }
}

#[test]
fn filtering_optional_measurements_then_lighting_keeps_valid_xml() {
    for (id, present, absent) in [("tube_sections", "bb_bore", "head_upper_od"), ("import_frame", "seat_bend_height", "seat_bend_offset")] {
        let svg = art(id, &slots([present]));
        let lit = lit_svg(&svg, present, 3.6);
        for drawing in [&svg, &lit] {
            let doc = Document::parse(drawing).unwrap();
            assert!(doc.descendants().any(|n| n.attribute("data-d") == Some(present)));
            assert!(!doc.descendants().any(|n| n.attribute("data-d") == Some(absent)));
        }
    }
}

#[test]
fn rest_and_lit_dashes_keep_the_authored_gap() {
    for &(id, fields, _, _) in VIEWS {
        let expected = expected(fields);
        let svg = art(id, &slots(expected.keys().copied()));
        for key in expected.keys() {
            let lit = lit_svg(&svg, key, lit_width(id, id.starts_with("beam")));
            let doc = Document::parse(&lit).unwrap();
            for guide in doc.descendants().filter(|n| n.attribute("data-d") == Some(key)) {
                for node in guide.descendants().filter(|n| n.has_attribute("stroke-dasharray")) {
                    assert_eq!(node.attribute("stroke-linecap"), Some("butt"), "{id}/{key}: rounded ends close the dash gap");
                    if matches!(id, "import_frame" | "beam" | "beam-rear") {
                        assert_eq!(node.attribute("stroke-dasharray"), Some("7 3"), "{id}/{key}: inconsistent dash pattern");
                    }
                }
            }
        }
    }
}

#[test]
fn references_keep_their_dash_gaps_when_selected() {
    let slots = slots(crate::engine::REFERENCE_FIELDS.iter().copied());
    for (i, slot) in slots.iter().enumerate() {
        for frame in [false, true] {
            let svg = reference_svg(Lang::En, &slots, frame, Some(i));
            let doc = Document::parse(&svg).unwrap();
            for guide in doc.descendants().filter(|n| n.attribute("data-ref").is_some_and(|tag| tag.ends_with(slot.key))) {
                for path in guide.descendants().filter(|n| n.has_attribute("stroke-dasharray")) {
                    assert_eq!(path.attribute("stroke-linecap"), Some("butt"), "{}", guide.attribute("data-ref").unwrap());
                }
            }
        }
    }
}

#[test]
fn motor_chainline_crossbar_clears_the_housing() {
    for lang in Lang::ALL {
        for id in ["motor", "motor-outer", "motor-rack", "motor-none"] {
            let doc = Document::parse(text(lang, id, "svg")).unwrap();
            assert!(doc.descendants().any(|n| n.attribute("data-d") == Some("output_chainline_mm")
                && n.attribute("d") == Some("M510 184L518 184M514.0 179.0L514.0 189.0")), "{id}/{lang:?}");
        }
    }
}

struct Span {
    points: Vec<Pos2>,
    dashes: Vec<f32>,
    dash_offset: f32,
    width: f32,
}

fn flatten(node: &usvg::Node, spans: &mut Vec<Span>) {
    if let usvg::Node::Group(group) = node {
        for child in group.children() {
            flatten(child, spans);
        }
    }
    let usvg::Node::Path(path) = node else { return };
    let Some(stroke) = path.stroke() else { return };
    let matrix = path.abs_transform();
    let project = |mut p: usvg::tiny_skia_path::Point| {
        matrix.map_point(&mut p);
        pos2(p.x, p.y)
    };
    let (mut points, mut start, mut prev) = (Vec::new(), Pos2::ZERO, Pos2::ZERO);
    let mut end_span = |points: &mut Vec<Pos2>| {
        points.dedup();
        if points.len() > 1 {
            spans.push(Span {
                points: std::mem::take(points),
                dashes: stroke.dasharray().unwrap_or_default().into(),
                dash_offset: stroke.dashoffset(),
                width: stroke.width().get(),
            });
        }
        points.clear();
    };
    for segment in path.data().segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                end_span(&mut points);
                start = project(p);
                prev = start;
                points.push(start);
            }
            PathSegment::LineTo(p) => {
                prev = project(p);
                points.push(prev);
            }
            PathSegment::QuadTo(a, b) => {
                let [a, b] = [project(a), project(b)];
                for step in 1..=32 {
                    let t = step as f32 / 32.0;
                    points.push(prev.lerp(a, t).lerp(a.lerp(b, t), t));
                }
                prev = b;
            }
            PathSegment::CubicTo(a, b, c) => {
                let [a, b, c] = [project(a), project(b), project(c)];
                for step in 1..=32 {
                    let t = step as f32 / 32.0;
                    let middle = a.lerp(b, t);
                    points.push(prev.lerp(a, t).lerp(middle, t).lerp(middle.lerp(b.lerp(c, t), t), t));
                }
                prev = c;
            }
            PathSegment::Close => {
                points.push(start);
                prev = start;
            }
        }
    }
    end_span(&mut points);
}

fn spans(svg: &str, attr: &str, options: &usvg::Options<'_>) -> (Vec<(String, Vec<Span>)>, Vec2) {
    let doc = Document::parse(svg).unwrap();
    let mut indexed = svg.to_owned();
    let nodes: Vec<_> =
        doc.descendants().filter(|n| !n.has_attribute("data-tag")).filter_map(|n| Some((n, n.attribute(attr)?.to_owned()))).collect();
    for (i, (node, _)) in nodes.iter().enumerate().rev() {
        assert!(!node.has_attribute("id"));
        let at = node.range().start + 1 + node.tag_name().name().len();
        indexed.insert_str(at, &format!(r#" id="measure-{i}""#));
    }
    let tree = usvg::Tree::from_str(&indexed, options).unwrap();
    let mut result: Vec<(String, Vec<Span>)> = Vec::new();
    for (i, (source, key)) in nodes.into_iter().enumerate() {
        let Some(node) = tree.node_by_id(&format!("measure-{i}")) else {
            // Some battery placements have no extension from either end of the gap.
            let zero = source.attribute("d").is_some_and(|d| {
                d.split('M').skip(1).all(|part| part.split_once('L').is_some_and(|(a, b)| a.trim() == b.trim())) && d.starts_with('M')
            });
            assert!(zero, "no geometry for {key}: {}", &svg[source.range()]);
            continue;
        };
        let mut parts = Vec::new();
        flatten(node, &mut parts);
        if let Some((_, existing)) = result.iter_mut().find(|(k, _)| k == &key) {
            existing.extend(parts);
        } else {
            result.push((key, parts));
        }
    }
    (result, vec2(tree.size().width(), tree.size().height()))
}

fn end_tick(span: &Span, others: &[Span]) -> bool {
    let [a, b] = span.points.as_slice() else { return false };
    let mid = a.lerp(*b, 0.5);
    let tick = *b - *a;
    tick.length() <= 12.0
        && others.iter().any(|other| {
            !std::ptr::eq(span, other)
                && [(&other.points[0], &other.points[1]), (&other.points[other.points.len() - 1], &other.points[other.points.len() - 2])]
                    .into_iter()
                    .any(|(end, next)| mid.distance(*end) < 0.2 && tick.normalized().dot((*next - *end).normalized()).abs() < 0.05)
        })
}

fn pixel(image: &ColorImage, at: Pos2, bg: Color32) -> Color32 {
    let (x, y) = (at.x.floor() as isize, at.y.floor() as isize);
    let [width, height] = image.resolution();
    if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
        return bg;
    }
    image[(x as usize, y as usize)]
}

fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_unstable_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

fn dash_is_ink(span: &Span, length: f32) -> bool {
    if span.dashes.is_empty() {
        return true;
    }
    let mut phase = (length + span.dash_offset).rem_euclid(span.dashes.iter().sum());
    for (i, interval) in span.dashes.iter().enumerate() {
        if phase < *interval {
            return i.is_multiple_of(2);
        }
        phase -= interval;
    }
    true
}

struct Sample {
    p: Pos2,
    normal: Vec2,
}

fn sample_points(span: &Span, scale: f32, badges: &[Rect]) -> Vec<Sample> {
    let mut distance = 0.0;
    let mut next = 0.375 / scale;
    let mut samples = Vec::new();
    for segment in span.points.windows(2) {
        let (a, b) = (segment[0], segment[1]);
        let len = a.distance(b);
        let normal = (b - a).normalized().rot90();
        while next < distance + len {
            let p = a.lerp(b, (next - distance) / len) * scale;
            if dash_is_ink(span, next) && !badges.iter().any(|rect| rect.contains(p)) {
                samples.push(Sample { p, normal });
            }
            next += 0.75 / scale;
        }
        distance += len;
    }
    if distance * scale <= 0.375 && dash_is_ink(span, distance / 2.0) {
        let (a, b) = (span.points[0], *span.points.last().unwrap());
        let p = a.lerp(b, 0.5) * scale;
        if !badges.iter().any(|rect| rect.contains(p)) {
            samples.push(Sample { p, normal: (b - a).normalized().rot90() });
        }
    }
    samples
}

fn isolated(svg: &str, attr: &str, key: &str) -> String {
    let doc = Document::parse(svg).unwrap();
    let keep: HashSet<_> = doc
        .descendants()
        .filter(|n| n.attribute(attr) == Some(key) && !n.has_attribute("data-tag"))
        .flat_map(|n| n.ancestors().chain(n.descendants()))
        .map(|n| n.id())
        .collect();
    assert!(keep.contains(&doc.root_element().id()), "no stroke for {key}");
    let mut result = svg.to_owned();
    let remove = doc.descendants().filter(|n| {
        n.is_element()
            && !matches!(n.tag_name().name(), "defs" | "style")
            && !keep.contains(&n.id())
            && n.parent().is_some_and(|p| keep.contains(&p.id()))
    });
    for node in remove.collect::<Vec<_>>().into_iter().rev() {
        result.replace_range(node.range(), "");
    }
    result
}

fn contrast_ratio(image: &ColorImage, samples: &[Sample], bg: Color32) -> Option<f32> {
    median(samples.iter().map(|&Sample { p, normal }| {
        let contrast = |offset| super::tests::contrast(pixel(image, p + normal * offset, bg), bg);
        contrast(-0.5).max(contrast(0.5))
    }).collect())
}

fn coverage_width(mask: &ColorImage, samples: &[Sample], half_width: f32) -> Option<f32> {
    let extent = ((half_width + 1.0) * 4.0).ceil() as i32;
    median(samples.iter().map(|&Sample { p, normal }| {
        // On transparent backing, alpha is the fraction of ink in each pixel.
        let coverage = (-extent..=extent).map(|i| f32::from(pixel(mask, p + normal * (i as f32 / 4.0), Color32::TRANSPARENT).a()));
        coverage.sum::<f32>() / (4.0 * 255.0)
    }).collect())
}

fn measure(id: &str, svg: &str, desk: &[u32], phone: &[u32], errors: &mut Vec<String>) {
    let options = usvg::Options::default();
    let (all_spans, size) = spans(svg, "data-d", &options);
    let mut minimum = (f32::INFINITY, f32::INFINITY);
    let mut failures = BTreeMap::<(String, usize, &str, u32), f32>::new();
    let marks = text(Lang::En, id, "marks");
    let strokes: Vec<_> = all_spans.iter().map(|(key, _)| isolated(svg, "data-d", key)).collect();
    for (width, heights, ppps) in [(300, desk, [1, 2]), (220, phone, [2, 3])] {
        let chips = id == "drive_compat" || width < 240 && !id.starts_with("beam") && !id.starts_with("special_");
        for (&height, ppp) in heights.iter().flat_map(|h| ppps.map(|p| (h, p))) {
            let (w, h) = ((width - 8) * ppp, (height - 8) * ppp);
            let scale = (w as f32 / size.x).min(h as f32 / size.y);
            let raster = size * scale;
            let target = 12.0 * ppp as f32;
            let mut badges: Vec<_> = if chips {
                vec![]
            } else {
                all_spans
                    .iter()
                    .filter_map(|(key, _)| {
                        let [x, y] = mark(marks, key)?;
                        let centre =
                            pos2(x * raster.x, y * raster.y).clamp(pos2(target, target), pos2(raster.x - target, raster.y - target));
                        Some(Rect::from_center_size(centre, Vec2::splat(target * 2.0)))
                    })
                    .collect()
            };
            // These panels put their letters in chips when the fitted targets would overlap.
            let overlap = |same: fn(Rect, Rect) -> bool, pad: f32| {
                badges.iter().enumerate().any(|(i, a)| badges[i + 1..].iter().any(|b| same(a.expand(pad), b.expand(pad))))
            };
            if id.starts_with("motor") && overlap(|a, b| a.intersect(b).is_positive(), 0.0)
                || id == "import_frame" && overlap(|a, b| a.intersects(b), 0.5 * ppp as f32)
            {
                badges.clear();
            }
            for dark in [false, true] {
                let draw = |drawing: &str, t: &Tokens| {
                    let themed = preview::themed_svg(drawing, t, false, false).unwrap();
                    (
                        preview::render_svg(&themed, &options, w, h, t.drawing.bg).unwrap(),
                        preview::render_svg(&themed, &options, w, h, Color32::TRANSPARENT).unwrap(),
                    )
                };
                let t = Tokens::new(dark, Accent::Blue);
                let bg = t.drawing.bg;
                let weight = lit_width(id, id.starts_with("beam") || id.starts_with("special_"));
                for ((key, spans), stroke) in all_spans.iter().zip(&strokes) {
                    let (rest, rest_mask) = draw(stroke, &t);
                    let samples: Vec<_> = spans
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| !end_tick(s, spans))
                        .map(|(i, s)| (i, s.width, sample_points(s, scale, &badges)))
                        .collect();
                    for (i, _, _) in samples.iter().filter(|(_, _, points)| points.is_empty()) {
                        failures.entry((key.clone(), *i, "no samples", ppp)).or_default();
                    }
                    let resting: Vec<_> = samples
                        .iter()
                        .map(|(i, width, points)| {
                            if let Some(ratio) = contrast_ratio(&rest, points, bg) {
                                minimum.0 = minimum.0.min(ratio);
                                if ratio < 3.0 {
                                    failures.entry((key.clone(), *i, "rest", ppp)).and_modify(|r| *r = r.min(ratio)).or_insert(ratio);
                                }
                            }
                            coverage_width(&rest_mask, points, width.max(weight) * scale / 2.0)
                        })
                        .collect();
                    let svg = lit_svg(stroke, key, weight);
                    for accent in Accent::ALL {
                        let t = Tokens::new(dark, accent);
                        let solid = super::tests::contrast(preview::dark_annotation_ink(&t), bg);
                        let (lit, lit_mask) = draw(&svg, &t);
                        for ((i, width, points), resting) in samples.iter().zip(&resting) {
                            if let Some(ratio) = contrast_ratio(&lit, points, bg) {
                                minimum.1 = minimum.1.min(ratio);
                                if solid >= 3.0 && ratio < 3.0 {
                                    failures.entry((key.clone(), *i, "lit", ppp)).and_modify(|r| *r = r.min(ratio)).or_insert(ratio);
                                }
                            }
                            let thick = coverage_width(&lit_mask, points, width.max(weight) * scale / 2.0);
                            if let Some((thick, resting)) = thick.zip(*resting).filter(|(thick, resting)| thick <= resting) {
                                failures
                                    .entry((key.clone(), *i, "lit growth", ppp))
                                    .and_modify(|r| *r = r.min(thick - resting))
                                    .or_insert(thick - resting);
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{id}: resting {:.3}, lit {:.3}", minimum.0, minimum.1);
    errors.extend(failures.into_iter().map(|((key, i, state, ppp), ratio)| {
        let label = format!("{id}/{key} subpath {} {state} at {ppp} px/pt", i + 1);
        if state == "no samples" { label } else { format!("{label}: {ratio:.3}") }
    }));
}

#[test]
fn measurement_strokes_reject_a_span_hidden_by_its_badge() {
    let [x, y] = mark(text(Lang::En, "beam", "marks"), "beam_head").unwrap();
    let (x, y) = (x * 300.0, y * 125.0);
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="125" fill="none" stroke="black" stroke-width="3"><path data-d="beam_head" d="M{} {y}H{}"/></svg>"#, x - 7.0, x + 7.0);
    let mut errors = Vec::new();
    measure("beam", &svg, &[134], &[], &mut errors);
    assert!(errors.iter().any(|e| e.starts_with("beam/beam_head subpath 1 no samples")), "{errors:?}");
}

#[test]
fn drive_compat_rear_old_reads_at_panel_size() {
    let svg = isolated(text(Lang::En, "drive_compat", "svg"), "data-d", "rear_old");
    let mut errors = Vec::new();
    measure("drive_compat", &svg, &[180, 100, 72], &[160], &mut errors);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn measurement_strokes_read_at_panel_size() {
    for dark in [false, true] {
        for accent in Accent::ALL {
            let t = Tokens::new(dark, accent);
            let ratio = super::tests::contrast(preview::dark_annotation_ink(&t), t.drawing.bg);
            if ratio < 3.0 {
                println!("Palette {accent:?}, dark={dark}: {ratio:.3} solid; growth only");
            }
        }
    }
    let mut errors = Vec::new();
    for &(id, fields, desk, phone) in VIEWS {
        let svg = art(id, &slots(expected(fields).keys().copied()));
        measure(id, &svg, desk, phone, &mut errors);
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn selected_reference_traces_receive_their_ink_in_both_themes() {
    let slots = slots(crate::engine::REFERENCE_FIELDS.iter().copied());
    for (i, slot) in slots.iter().enumerate() {
        for frame in [false, true] {
            let svg = reference_svg(Lang::En, &slots, frame, Some(i));
            for dark in [false, true] {
                for accent in Accent::ALL {
                    let tokens = Tokens::new(dark, accent);
                    let themed = preview::themed_svg(&svg, &tokens, false, false).unwrap();
                    let doc = Document::parse(&themed).unwrap();
                    let find = |basis| {
                        let tag = format!("{basis} {}", slot.key);
                        doc.descendants().find(|n| n.attribute("data-ref") == Some(&tag) && !n.has_attribute("data-tag")).unwrap()
                    };
                    assert_eq!(
                        find("frame").attribute("stroke"),
                        Some(bikecraft_ui_kit::theme::hex(preview::dark_annotation_ink(&tokens)).as_str())
                    );
                    assert!(find("ground").has_attribute("stroke"));
                }
            }
        }
    }
}

#[test]
fn selected_reference_traces_are_readable_at_panel_size() {
    let options = usvg::Options::default();
    let slots = slots(crate::engine::REFERENCE_FIELDS.iter().copied());
    let mut failures = BTreeMap::<String, f32>::new();
    let mut minimum = f32::INFINITY;
    for (i, slot) in slots.iter().enumerate() {
        for frame in [false, true] {
            let svg = reference_svg(Lang::En, &slots, frame, Some(i));
            let (traces, size) = spans(&svg, "data-ref", &options);
            for (w, h) in [(292, 116), (584, 232), (424, 184), (636, 276)] {
                let scale = (w as f32 / size.x).min(h as f32 / size.y);
                for dark in [false, true] {
                    for accent in Accent::ALL {
                        let t = Tokens::new(dark, accent);
                        for (key, spans) in traces.iter().filter(|(key, _)| key.split_once(' ').is_some_and(|(_, field)| field == slot.key)) {
                            let svg = isolated(&svg, "data-ref", key);
                            let themed = preview::themed_svg(&svg, &t, false, false).unwrap();
                            let image = preview::render_svg(&themed, &options, w, h, t.drawing.bg).unwrap();
                            let solid = preview::dark_annotation_ink(&t);
                            let low_accent = key.starts_with("frame ") && super::tests::contrast(solid, t.drawing.bg) < 3.0;
                            for (i, span) in spans.iter().enumerate().filter(|(_, s)| !end_tick(s, spans)) {
                                let points = sample_points(span, scale, &[]);
                                assert!(!points.is_empty(), "references/{key} subpath {} no samples at {w}×{h}", i + 1);
                                if let Some(ratio) = contrast_ratio(&image, &points, t.drawing.bg) {
                                    minimum = minimum.min(ratio);
                                    if ratio < 3.0 && !low_accent {
                                        let trace = format!("{key}, subpath {}", i + 1);
                                        failures.entry(trace).and_modify(|r| *r = r.min(ratio)).or_insert(ratio);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("references: selected {minimum:.3}");
    assert!(failures.is_empty(), "selected reference traces below 3:1: {failures:#?}");
}

#[test]
#[ignore = "Run the drawing inventory separately from the acceptance fits"]
fn contrast_inventory() {
    let tandem = art("special_tandem", &[]);
    println!("Read-only Tandem: {} tagged leaders", counts(&tandem).values().sum::<usize>());
    let mut bundled: Vec<_> = crate::i18n::deferred_texts(Lang::En, "diagram.")
        .filter_map(|(key, svg)| Some((key.strip_suffix(".svg")?, svg)))
        .filter(|(id, _)| !VIEWS.iter().any(|view| view.0 == *id))
        .collect();
    bundled.sort_unstable_by_key(|(id, _)| *id);
    for (id, svg) in bundled {
        println!(
            "{id}: {} tagged leaders, {} reference traces, {} theme guides",
            svg.matches("data-d=").count(),
            svg.matches("data-ref=").count(),
            svg.matches("data-guide=").count()
        );
    }
    println!("Direct painters: frame schematic, Rider Profile, unlinked overviews");
    for (mode, front) in [("effective_top_tube_stack", true), ("rear_horizontal", false), ("bb_drop", false)] {
        let art = super::solve_modes::svg(Lang::En, mode, front);
        let doc = Document::parse(&art).unwrap();
        let roles: BTreeSet<_> = doc.descendants().filter_map(|n| n.attribute("data-theme")).collect();
        println!("Generated solve_modes/{mode}: {roles:?}");
    }
}
