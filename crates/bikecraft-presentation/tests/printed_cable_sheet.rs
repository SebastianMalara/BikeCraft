//! The printed cable sheet: it keeps its scale, and no text is cut by the
//! drawing frame or runs into the next column, in the faces the PDF uses.
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

const LANGUAGES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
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
                for language in LANGUAGES {
                    let payload = json!({"document":document,"view":view,"settings":
                        {"paper":paper,"orientation":orientation,"language":language}});
                    let sheet = match bikecraft_presentation::sheet::from_payload(&payload, &resources) {
                        Ok(sheet) => Some(sheet),
                        Err(error) => {
                            assert_eq!(error.code, "sheet_does_not_fit", "{error:?}");
                            None
                        }
                    };
                    all.push((format!("{name} {view} {paper} {orientation}"), language, sheet));
                }
            }
        }
    }
    all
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
        for ((before, after), language) in scales.split(' ').zip(&now[name]).zip(LANGUAGES) {
            let before: u64 = before.parse().unwrap();
            if before != 0 && (*after == 0 || *after > before) {
                worse.push(format!("{name} {language}: 1:{before} is now 1:{after}"));
            }
        }
    }
    assert_eq!(ROUND_6.lines().filter(|row| !row.is_empty()).count(), now.len());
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

/// The tags and table cells of one sheet as the PDF draws them, and the drawing
/// frame they must stay in.
fn drawn(sheet: &Value, options: &usvg::Options) -> (Vec<Text>, Vec<Text>, [f32; 4]) {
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
    let cells = rest.into_iter().filter(|t| (t.size - 2.7 * scale).abs() < 1e-3).collect();
    (tags, cells, [x * px, y * px, (x + w) * px, (y + h) * px])
}

fn options() -> usvg::Options<'static> {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_font_data(include_bytes!("../../bikecraft-sheet-pdf/assets/DejaVuSans.ttf").to_vec());
    usvg::Options { fontdb: Arc::new(fonts), font_family: "DejaVu Sans".into(), ..Default::default() }
}

/// What is wrong on one sheet: texts past the drawing frame, cells that run
/// into the next column, and lines that begin with a separator.
fn faults(sheet: &Value, options: &usvg::Options) -> [Vec<String>; 3] {
    let [mut cut, mut overlapping, mut leading] = <[Vec<String>; 3]>::default();
    let (tags, mut cells, [left, top, right, bottom]) = drawn(sheet, options);
    for text in tags.iter().chain(&cells) {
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

/// A tag reads the fitting's whole name; one that would repeat also says which
/// tube it is on, so no two tags of a sheet read the same.
#[test]
fn tags_keep_their_full_names() {
    let options = options();
    let documents = documents();
    for (name, language, sheet) in sheets() {
        let Some(sheet) = sheet else { continue };
        let (tags, _, _) = drawn(sheet, &options);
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
        assert_eq!(read.len(), tags.len(), "{name} {language}: a tag repeats");
    }
}
