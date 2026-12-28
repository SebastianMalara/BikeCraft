//! The printed cable sheet: it keeps its scale, and no text is cut by the
//! drawing frame or runs into the next column, in the faces the PDF uses.
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

const LANGUAGES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
/// The two typefaces a sheet prints in, with the suffix their sheets carry.
const FACES: [(&str, &str); 2] = [("sans", ""), ("mono", " mono")];
const PAPERS: [(&str, &str); 4] =
    [("a4", "portrait"), ("a4", "landscape"), ("a3", "portrait"), ("a3", "landscape")];

fn resources() -> bikecraft_core::Resources {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    bikecraft_core::Resources::from_catalog(&catalog).unwrap()
}

fn guide(id: &str, tube: &str, offset: f64, angle: f64, fitting: &str) -> Value {
    // A cable guide stands on the tube; everything else is a hole in it.
    let (kind, length, width, stand_off) = match fitting {
        "cable" => ("guide", 12, 5, 1),
        "grommet" => ("port", 9, 6, 0),
        _ => ("port", 2, 2, 0),
    };
    json!({"id":id,"tube":tube,"kind":kind,"length_mm":length,"width_mm":width,"channels":1,
        "stand_off_mm":stand_off,"fitting":fitting,
        "placement":{"reference":"start","offset_mm":offset,"around":"angle","angle_deg":angle}})
}

fn mount(id: &str, tube: &str, offset: f64) -> Value {
    json!({"id":id,"tube":tube,"count":2,"spacing_mm":64,"boss_diameter_mm":10,"boss_height_mm":6,
        "thread":"M5","preset":"bottle-bosses-m5-64-seat","equipment":"bosses",
        "bottle_diameter_mm":74,"bottle_height_mm":190,"bottle_offset_mm":-20,
        "placement":{"reference":"start","offset_mm":offset,"around":"angle","angle_deg":0}})
}

/// Generated names, typed names of 30 characters, and typed names of wide letters.
fn documents() -> [(&'static str, Value); 3] {
    let base: Value =
        serde_json::from_str(include_str!("../../../examples/albarda-custom-m.json")).unwrap();
    let base = bikecraft_core::assembly::promote_document(&base).unwrap();
    let fittings = vec![
        guide("guida-1", "down_tube", 200., -90., "grommet"),
        guide("guida-2", "top_tube", 120., 0., "cable"),
        guide("guida-3", "down_tube", 300., 0., "vent"),
        guide("vent-top-tube", "top_tube", 420., 180., "vent"),
        guide("vent-down-tube", "bb_shell", 34., 180., "vent"),
        guide("vent-seat-tube", "seat_tube", 50., 180., "vent"),
    ];
    let with = |typed: &[(&str, &str, f64)]| {
        let mut guides = fittings.clone();
        guides.extend(typed.iter().map(|(id, tube, offset)| guide(id, tube, *offset, 90., "drain")));
        let mut doc = base.clone();
        doc["accessories"] =
            json!([mount("attacco-1", "seat_tube", 160.), mount("mio-attacco-1", "top_tube", 180.)]);
        doc["cables"] = json!({"guides":guides,"routes":[{"id":"percorso-1","purpose":"other",
            "diameter_mm":4.,"bend_radius_mm":25.,"routing":"external",
            "waypoints":[[440.,80.,570.],[480.,57.,505.],{"guide":"guida-2"}]}]});
        doc
    };
    [
        ("named", with(&[])),
        (
            "typed",
            with(&[
                ("fermaguainaanterioresinistrosu", "head_tube", 40.),
                ("scaricoposterioredestrolontano", "seat_tube", 300.),
            ]),
        ),
        (
            "wide",
            with(&[
                ("mmmmwwwwmmmmwwwwmmmmwwwwmmmmww", "top_tube", 100.),
                ("mammamia-mandata-manubrio-mmm1", "head_tube", 40.),
            ]),
        ),
    ]
}

/// Every sheet of the three documents: its name and the answer of the export.
fn sheets() -> &'static [(String, &'static str, Option<Value>)] {
    static SHEETS: OnceLock<Vec<(String, &'static str, Option<Value>)>> = OnceLock::new();
    SHEETS.get_or_init(export)
}

fn export() -> Vec<(String, &'static str, Option<Value>)> {
    let resources = resources();
    let mut all = Vec::new();
    for (name, document) in documents() {
        for view in ["side", "top"] {
            for (paper, orientation) in PAPERS {
                for (face, suffix) in FACES {
                    for language in LANGUAGES {
                        let settings = json!({"paper":paper,"orientation":orientation,"language":language,"font":face});
                        let sheet = sheet(&document, view, settings, &resources);
                        all.push((format!("{name} {view} {paper} {orientation}{suffix}"), language, sheet));
                    }
                }
            }
        }
    }
    all
}

/// The export's answer: the sheet, or `None` when it does not fit.
fn sheet(document: &Value, view: &str, settings: Value, resources: &bikecraft_core::Resources) -> Option<Value> {
    let payload = json!({"document":document,"view":view,"settings":settings});
    match bikecraft_presentation::sheet::from_payload(&payload, resources) {
        Ok(sheet) => Some(sheet),
        Err(error) => {
            assert_eq!(error.code, "sheet_does_not_fit", "{error:?}");
            None
        }
    }
}

/// Scales printed at cf3216ee (round 6), one column per language; 0 is refused.
const ROUND_6: &str = "
named side a3 landscape: 8 8 8 8 8 8
named side a3 portrait: 8 8 0 0 0 0
named side a4 landscape: 15 15 0 0 0 0
named side a4 portrait: 0 0 0 0 0 0
named top a3 landscape: 3 3 3 3 3 3
named top a3 portrait: 4 4 0 0 0 0
named top a4 landscape: 4 4 0 0 0 0
named top a4 portrait: 0 0 0 0 0 0
typed side a3 landscape: 8 8 8 8 8 8
typed side a3 portrait: 8 8 0 0 0 0
typed side a4 landscape: 20 20 0 0 0 0
typed side a4 portrait: 0 0 0 0 0 0
typed top a3 landscape: 3 3 3 3 3 3
typed top a3 portrait: 4 4 0 0 0 0
typed top a4 landscape: 5 5 0 0 0 0
typed top a4 portrait: 0 0 0 0 0 0
wide side a3 landscape: 8 8 8 8 8 8
wide side a3 portrait: 8 8 0 0 0 0
wide side a4 landscape: 20 20 0 0 0 0
wide side a4 portrait: 0 0 0 0 0 0
wide top a3 landscape: 3 3 3 3 3 3
wide top a3 portrait: 4 4 0 0 0 0
wide top a4 landscape: 5 5 0 0 0 0
wide top a4 portrait: 0 0 0 0 0 0
";

#[test]
fn no_sheet_prints_smaller_than_before() {
    let mut now = BTreeMap::<String, Vec<u64>>::new();
    for (name, _, sheet) in sheets() {
        now.entry(name.clone())
            .or_default()
            .push(sheet.as_ref().map_or(0, |s| s["sheet"]["scale"].as_u64().unwrap()));
    }
    for (name, scales) in &now {
        let scales: Vec<_> = scales.iter().map(u64::to_string).collect();
        println!("ROW {name}: {}", scales.join(" "));
    }
    let mut worse = Vec::new();
    for row in ROUND_6.lines().filter(|row| !row.is_empty()) {
        let (name, scales) = row.split_once(": ").unwrap();
        assert_eq!((scales.split(' ').count(), now[name].len()), (6, 6), "{name}");
        for ((before, after), language) in scales.split(' ').zip(&now[name]).zip(LANGUAGES) {
            let before: u64 = before.parse().unwrap();
            if before != 0 && (*after == 0 || *after > before) {
                worse.push(format!("{name} {language}: 1:{before} is now 1:{after}"));
            }
        }
    }
    let sans = now.keys().filter(|name| !name.ends_with(" mono")).count();
    assert_eq!(ROUND_6.lines().filter(|row| !row.is_empty()).count(), sans);
    assert!(worse.is_empty(), "{}", worse.join("\n"));
}

struct Text {
    value: String,
    size: f32,
    /// The line it sits on.
    baseline: i64,
    bounds: usvg::Rect,
}

fn texts(group: &usvg::Group, out: &mut Vec<Text>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => texts(group, out),
            usvg::Node::Text(text) => {
                let chunk = &text.chunks()[0];
                let bounds = text.abs_bounding_box();
                out.push(Text {
                    value: chunk.text().to_owned(),
                    size: chunk.spans()[0].font_size().get(),
                    // Every cell of a line shares its top: one font, one size.
                    baseline: (bounds.y() * 100.).round() as i64,
                    bounds,
                });
            }
            _ => {}
        }
    }
}

/// The tags, the table cells and every other text of one sheet's drawing as
/// the PDF draws them, and the frame they must stay in.
fn drawn(sheet: &Value, options: &usvg::Options) -> (Vec<Text>, Vec<Text>, Vec<Text>, [f32; 4]) {
    let svg = sheet["svg"].as_str().unwrap().replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let frame = xml.root_element().children().find(|n| n.has_tag_name("svg")).unwrap();
    let [x, y, w, h] = ["x", "y", "width", "height"].map(|k| frame.attribute(k).unwrap().parse::<f32>().unwrap());
    let tree = usvg::Tree::from_str(&svg, options).unwrap();
    let mut all = Vec::new();
    texts(tree.root(), &mut all);
    // The tree is in CSS pixels; the frame is in millimetres.
    let px = tree.size().width() / sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32;
    let scale = sheet["sheet"]["scale"].as_f64().unwrap() as f32;
    let (tags, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| t.size == 10.);
    let (cells, others): (Vec<_>, Vec<_>) = rest.into_iter().partition(|t| (t.size - 2.7 * scale).abs() < 1e-3);
    // The footer and the joint table lie outside the drawing's own rectangle.
    let others = others
        .into_iter()
        .filter(|t| t.bounds.top() < (y + h) * px && t.bounds.left() < (x + w) * px)
        .collect();
    (tags, cells, others, [x * px, y * px, (x + w) * px, (y + h) * px])
}

fn options() -> usvg::Options<'static> {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(include_bytes!("../../bikecraft-sheet-pdf/assets/DejaVuSans.ttf").to_vec());
    fonts.load_font_data(include_bytes!("../../bikecraft-sheet-pdf/assets/DejaVuSansMono.ttf").to_vec());
    usvg::Options { fontdb: Arc::new(fonts), font_family: "DejaVu Sans".into(), ..Default::default() }
}

/// What is wrong on one sheet: texts past the drawing frame, cells that run
/// into the next column, and lines that begin with a separator.
fn faults(sheet: &Value, options: &usvg::Options) -> [Vec<String>; 3] {
    let [mut cut, mut overlapping, mut leading] = <[Vec<String>; 3]>::default();
    let (tags, mut cells, others, [left, top, right, bottom]) = drawn(sheet, options);
    for text in tags.iter().chain(&cells).chain(&others) {
        let b = text.bounds;
        if b.left() < left - 0.5 || b.top() < top - 0.5 || b.right() > right + 0.5 || b.bottom() > bottom + 0.5 {
            cut.push(format!("{} by {:.1} px", text.value, (b.right() - right).max(left - b.left())));
        }
        if text.value.starts_with('·') {
            leading.push(text.value.clone());
        }
    }
    cells.sort_by(|a, b| a.baseline.cmp(&b.baseline).then(a.bounds.left().total_cmp(&b.bounds.left())));
    for pair in cells.windows(2) {
        if pair[0].baseline == pair[1].baseline && pair[0].bounds.right() > pair[1].bounds.left() {
            overlapping.push(format!("{} | {}", pair[0].value, pair[1].value));
        }
    }
    [cut, overlapping, leading]
}

/// One kind of fault over every sheet; fails with the first of them.
fn assert_none(kind: usize) {
    let options = options();
    let found: Vec<_> = sheets()
        .iter()
        .filter_map(|(name, language, sheet)| Some((name, language, sheet.as_ref()?)))
        .flat_map(|(name, language, sheet)| {
            faults(sheet, &options)[kind].iter().map(|f| format!("{name} {language}: {f}")).collect::<Vec<_>>()
        })
        .collect();
    let first = found.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(found.is_empty(), "{} found\n{first}", found.len());
}

#[test]
fn no_text_is_cut_by_the_drawing_frame() {
    assert_none(0);
}

#[test]
fn no_cell_runs_into_the_next_column() {
    assert_none(1);
}

#[test]
fn no_second_line_begins_with_a_separator() {
    assert_none(2);
}

/// Round 7 made the A3 portrait and A4 landscape sheets of these documents
/// export in every language. (With names of wide letters they cannot all
/// without a cut or an overlap.)
#[test]
fn sheets_that_round_7_gained_still_export() {
    for (name, language, sheet) in sheets() {
        if !name.starts_with("wide") && (name.ends_with("a3 portrait") || name.ends_with("a4 landscape")) {
            assert!(sheet.is_some(), "{name} {language} is refused");
        }
    }
}

fn fittings_and_routes(document: &Value) -> usize {
    ["guides", "routes"].iter().map(|key| document["cables"][key].as_array().unwrap().len()).sum()
}

/// A sheet no scale fits is not checked above: at least as many must export as
/// did in round 6, in both faces.
#[test]
fn as_many_sheets_export_as_before() {
    let before: usize = ROUND_6
        .lines()
        .filter_map(|row| row.split_once(": "))
        .map(|(_, scales)| scales.split(' ').filter(|scale| *scale != "0").count())
        .sum();
    for (_, suffix) in FACES {
        let exported = sheets()
            .iter()
            .filter(|(name, _, sheet)| sheet.is_some() && name.ends_with(" mono") != suffix.is_empty())
            .count();
        assert!(exported >= before, "{suffix}: {exported} of {before}");
    }
}

/// The labels the drawing puts at fixed places (the BB and the OLD) count in
/// its size, so a chosen scale of 1:100 or 1:200 cuts none of them.
#[test]
fn fixed_labels_stay_inside_the_frame_at_small_scales() {
    let (resources, options, documents) = (resources(), options(), documents());
    let mut found = Vec::new();
    // A refused sheet checks nothing: each one is named here, so none is lost unseen.
    let mut refused = Vec::new();
    for (name, document) in &documents {
        for view in ["side", "top", "seat_plan"] {
            for scale in [20, 50, 100, 200] {
                for (face, language) in [("sans", "fr"), ("mono", "de")] {
                    let settings = json!({"paper":"a3","orientation":"landscape","language":language,"font":face,"scale":scale});
                    let Some(sheet) = sheet(document, view, settings, &resources) else {
                        refused.push(format!("{name} {view} 1:{scale} {language}"));
                        continue;
                    };
                    let cut = faults(&sheet, &options)[0].clone();
                    found.extend(cut.iter().map(|f| format!("{name} {view} 1:{scale} {language}: {f}")));
                }
            }
        }
    }
    let first = found.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(found.is_empty(), "{} found\n{first}", found.len());
    assert_eq!(refused, REFUSED_AT_A_SMALL_SCALE);
}

const REFUSED_AT_A_SMALL_SCALE: &[&str] = &[];

/// The sizes in a refusal use the decimal mark of the language it is said in.
#[test]
fn a_refusal_writes_its_sizes_with_the_languages_decimal_mark() {
    let (resources, documents) = (resources(), documents());
    for language in LANGUAGES {
        let payload = json!({"document":documents[0].1,"view":"side","ui_language":language,
            "settings":{"paper":"a4","orientation":"portrait","scale":1,"language":language}});
        let error = bikecraft_presentation::sheet::from_payload(&payload, &resources).unwrap_err();
        // The first size, the width, is what stands before " × ".
        let width = error.message.split(" × ").next().unwrap().rsplit(' ').next().unwrap();
        let mark = if language == "en" { '.' } else { ',' };
        assert!(width.contains(mark), "{language}: {}", error.message);
    }
}

/// A frame's five joints, and two more for each added tube, which the person
/// named with the longest id a tube can have, in wide letters.
fn with_tubes(document: &Value, count: u32) -> Value {
    let mut document = document.clone();
    let tubes: Vec<_> = (1..=count)
        .map(|n| {
            let at = 0.1 + 0.05 * f64::from(n);
            json!({"id":format!("wwwwwwwwwwwwwwwwwwwww-{n:02}"),"start":{"tube":"top_tube","fraction":at},
                "end":{"tube":"down_tube","fraction":at},"diameter_mm":16.,"wall_mm":1.,"material":"steel"})
        })
        .collect();
    document["accessories"] = json!([]);
    document["cables"] = json!({"guides":[],"routes":[]});
    let geometry = &mut document["frame"]["geometry"];
    geometry["topology"] = json!({"extra_tubes":tubes});
    geometry["joining"] = json!({"default":{"method":"tig"}});
    document
}

/// The joint table keeps its type size and every row, clear of the drawing, the
/// frame and the footer.
#[test]
fn a_long_joint_table_stays_readable_and_whole() {
    let (resources, options, documents) = (resources(), options(), documents());
    for tubes in [0, 4, 14] {
        let document = with_tubes(&documents[0].1, tubes);
        for (paper, orientation) in [("a4", "landscape"), ("a3", "landscape"), ("a3", "portrait")] {
            for language in ["de", "fr"] {
                let settings = json!({"paper":paper,"orientation":orientation,"language":language,"scale":20});
                let at = format!("{tubes} tubes {paper} {orientation} {language}");
                let sheet = sheet(&document, "side", settings, &resources).expect(&at);
                let svg = sheet["svg"].as_str().unwrap().replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
                let start = svg.find("<g id=\"joint-table\"").expect("a joint table");
                let table = &svg[start..start + svg[start..].find("</g>").unwrap()];
                assert!(table.contains("font-size=\"1.8\""), "{at}");
                // Every joint has its row of values, and every name is whole.
                assert_eq!(table.matches(">TIG<").count() as u32, 5 + 2 * tubes, "{at}");
                let joined: String = table.split("</text>").filter_map(|t| t.rsplit_once('>')).map(|t| t.1).collect();
                for n in 1..=tubes {
                    assert!(joined.contains(&format!("(wwwwwwwwwwwwwwwwwwwww-{n:02})")), "{at}: {n}");
                }
                let tree = usvg::Tree::from_str(&svg, &options).unwrap();
                let mut all = Vec::new();
                texts(tree.root(), &mut all);
                let px = tree.size().width() / sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32;
                let [width, height] = [0, 1].map(|i| sheet["sheet"]["page_mm"][i].as_f64().unwrap() as f32);
                let drawing = svg.split("<svg x=\"").nth(1).unwrap();
                let number = |text: &str| text.split('"').next().unwrap().parse::<f32>().unwrap();
                let right = number(drawing) + number(drawing.split(" width=\"").nth(1).unwrap());
                for text in all.iter().filter(|t| (t.size - 1.8).abs() < 1e-3) {
                    let b = text.bounds;
                    assert!(
                        b.left() >= right * px && b.right() <= (width - 10.) * px && b.bottom() <= (height - 44.) * px,
                        "{at}: {} at {b:?}",
                        text.value
                    );
                }
            }
        }
    }
}

/// F-R16-01: the joint table's headers, as drawn, stand apart and on the paper.
#[test]
fn the_joint_table_s_headers_stand_apart_in_every_language() {
    let (resources, options, documents) = (resources(), options(), documents());
    let document = with_tubes(&documents[0].1, 0);
    for (face, _) in FACES {
        for language in LANGUAGES {
            let settings = json!({"paper":"a3","orientation":"landscape","language":language,"font":face,"scale":20});
            let at = format!("{face} {language}");
            let sheet = sheet(&document, "side", settings, &resources).expect(&at);
            let svg = sheet["svg"].as_str().unwrap().replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
            let tree = usvg::Tree::from_str(&svg, &options).unwrap();
            let px = tree.size().width() / sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32;
            let right = (sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32 - 10.) * px;
            let mut all = Vec::new();
            texts(tree.root(), &mut all);
            all.retain(|t| (t.size - 1.8).abs() < 1e-3);
            let top = all.iter().map(|t| t.bounds.top()).fold(f32::MAX, f32::min);
            all.retain(|t| t.bounds.top() < top + px);
            all.sort_by(|a, b| a.bounds.left().total_cmp(&b.bounds.left()));
            assert_eq!(all.len(), 5, "{at}");
            for pair in all.windows(2) {
                let gap = (pair[1].bounds.left() - pair[0].bounds.right()) / px;
                assert!(gap >= 0.3, "{at}: {:?} and {:?} are {gap:.2} mm apart", pair[0].value, pair[1].value);
            }
            assert!(all[4].bounds.right() <= right, "{at}: {:?}", all[4].value);
        }
    }
}

/// A list too long for the paper is refused, never cut short.
#[test]
fn a_joint_table_too_long_for_the_paper_asks_for_a_larger_one() {
    let (resources, documents) = (resources(), documents());
    let payload = json!({"document":with_tubes(&documents[0].1, 17),"view":"side","ui_language":"de",
        "settings":{"paper":"a4","orientation":"landscape","language":"de","scale":20}});
    let error = bikecraft_presentation::sheet::from_payload(&payload, &resources).unwrap_err();
    assert_eq!(
        (error.code.as_str(), error.message.as_str()),
        ("sheet_does_not_fit", "Die Verbindungstabelle passt nicht auf das Blatt A4 Querformat. Wähle ein größeres Blatt.")
    );
}

/// A tag reads the fitting's whole name; one that would repeat also says which
/// tube it is on, so no two tags of a sheet read the same.
#[test]
fn tags_keep_their_full_names() {
    let options = options();
    let documents = documents();
    for (name, language, sheet) in sheets() {
        let Some(sheet) = sheet else { continue };
        let (tags, _, _, _) = drawn(sheet, &options);
        let index = LANGUAGES.iter().position(|l| l == language).unwrap();
        let (_, document) = documents.iter().find(|(n, _)| name.starts_with(n)).unwrap();
        let fittings: std::collections::BTreeSet<_> = document["cables"]["guides"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| bikecraft_core::guide_named(index, g))
            .collect();
        let read: std::collections::BTreeSet<_> = tags.iter().map(|t| &t.value).collect();
        assert!(
            fittings.iter().all(|f| read.iter().any(|r| r.starts_with(f.as_str()))),
            "{name} {language}: {fittings:?} read {read:?}"
        );
        // One tag for every fitting and route, and no two the same.
        let count = fittings_and_routes(document);
        assert_eq!((tags.len(), read.len()), (count, count), "{name} {language}");
    }
}

/// F-R15-01: a name of accented, wide and four byte letters prints a sheet.
#[test]
fn a_title_of_any_letters_prints_on_every_paper() {
    let (resources, documents) = (resources(), documents());
    let words = "Łódź Ångström Ærø – ČŽŠ ß ñ \"½\" 中 𝔅 e\u{301} 👨\u{200d}👩 ".repeat(12);
    for count in [1, 40, 60, 91, 92, 93, 120, 180, 240, 241, 300] {
        let name: String = words.chars().take(count).collect();
        let mut document = documents[0].1.clone();
        let frame = if document.get("frame").is_some() { &mut document["frame"] } else { &mut document };
        frame["geometry"]["name"] = json!(name.trim());
        for (paper, orientation) in PAPERS {
            let settings = json!({"paper":paper,"orientation":orientation,"language":"it","scale":20});
            // Some papers are too small for this frame at 1:20: the name changes none of that.
            let plain = sheet(&documents[0].1, "side", settings.clone(), &resources).is_some();
            assert_eq!(sheet(&document, "side", settings, &resources).is_some(), plain, "{count} letters on {paper} {orientation}");
        }
    }
}

/// A long project name stays readable: on two lines when one is not enough,
/// cut with "…" only when two are not either, and never past the frame.
#[test]
fn a_long_title_stays_readable_and_whole_when_it_can() {
    let (options, resources, documents) = (options(), resources(), documents());
    let words = "Telaio artigianale da viaggio per Maria e Giovanni ".repeat(8);
    let names = [60, 120, 300].map(|n| words[..n].trim_end().to_owned());
    let mut checked = 0;
    for name in names.iter().chain([&"W".repeat(120)]) {
        let mut document = documents[0].1.clone();
        let frame = if document.get("frame").is_some() { &mut document["frame"] } else { &mut document };
        frame["geometry"]["name"] = json!(name);
        for (paper, orientation) in PAPERS {
            let at = format!("{} {paper} {orientation}", name.len());
            let settings = json!({"paper":paper,"orientation":orientation,"language":"it","scale":20});
            let plain = sheet(&documents[0].1, "side", settings.clone(), &resources).is_some();
            let sheet = sheet(&document, "side", settings, &resources);
            assert_eq!(sheet.is_some(), plain, "{at}");
            let Some(sheet) = sheet else { continue };
            checked += 1;
            let svg = sheet["svg"].as_str().unwrap().replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
            let bottom: f32 = svg.split("<path d=\"M10 ").nth(1).unwrap().split('h').next().unwrap().parse().unwrap();
            let tree = usvg::Tree::from_str(&svg, &options).unwrap();
            let mut all = Vec::new();
            texts(tree.root(), &mut all);
            let px = tree.size().width() / sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32;
            let width = sheet["sheet"]["page_mm"][0].as_f64().unwrap() as f32;
            let title: Vec<&Text> = all
                .iter()
                .filter(|t| t.bounds.top() > bottom * px && t.bounds.top() < (bottom + 9.) * px && t.bounds.left() < 20. * px)
                .collect();
            assert!(!title.is_empty() && title.len() <= 2, "{at}: {} lines", title.len());
            for line in &title {
                assert!(line.size >= 2.5, "{at}: {} mm letters", line.size);
                assert!(line.bounds.right() <= (width - 10.) * px, "{at}: past the frame: {}", line.value);
            }
            let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            let shown = letters(&title.iter().map(|t| t.value.as_str()).collect::<Vec<_>>().join(" "));
            let whole = letters(name);
            // 300 letters fit a wide A3, and 120 every paper.
            if name.len() <= 120 && !name.starts_with('W') || (paper, orientation) == ("a3", "landscape") {
                assert_eq!(shown, whole, "{at}");
            } else {
                assert!(shown == whole || shown.ends_with('…') && whole.starts_with(shown.trim_end_matches('…')), "{at}: {shown}");
            }
        }
    }
    assert!(checked >= 12, "{checked} sheets checked");
}
