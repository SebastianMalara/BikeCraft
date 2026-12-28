//! F-R16-01: in every table of this crate's PDFs no two headers touch and none
//! leaves its column, measured on the text as the PDF draws it.
use serde_json::Value;

use crate::Sheet;

const LANGS: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
/// The white two neighbouring headers keep between them.
const GAP_MM: f64 = 0.5;

/// The boxes of a sheet's texts, in mm, by their words.
pub(crate) fn drawn(sheet: &Sheet) -> Vec<(String, [f64; 4])> {
    fn walk(group: &usvg::Group, out: &mut Vec<(String, [f64; 4])>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(group) => walk(group, out),
                usvg::Node::Text(text) => {
                    let b = text.abs_bounding_box();
                    let words = text.chunks().iter().map(|c| c.text()).collect();
                    out.push((words, [b.left(), b.top(), b.right(), b.bottom()].map(f64::from)));
                }
                _ => {}
            }
        }
    }
    let options = crate::svg_options().unwrap();
    let tree = usvg::Tree::from_str(&sheet.svg, &options).unwrap();
    // usvg works in pixels; the sheets' units are mm.
    let px = f64::from(tree.size().width()) / f64::from(sheet.page_mm[0]);
    let mut out = Vec::new();
    walk(tree.root(), &mut out);
    out.iter_mut().for_each(|(_, b)| b.iter_mut().for_each(|v| *v /= px));
    out
}

/// `texts` as drawn are apart from each other and inside `right`.
pub(crate) fn apart(texts: &[&(String, [f64; 4])], right: f64, context: &str) {
    for (i, (a, x)) in texts.iter().enumerate() {
        assert!(x[2] <= right, "{context}: {a:?} ends at {:.2}, past {right}", x[2]);
        for (b, y) in &texts[i + 1..] {
            let same_line = x[1] < y[3] && y[1] < x[3];
            let gap = (y[0] - x[2]).max(x[0] - y[2]);
            assert!(!same_line || gap >= GAP_MM, "{context}: {a:?} and {b:?} are {gap:.2} mm apart");
        }
    }
}

/// The header words the app sends, from the app's own catalogues.
fn word(key: &str, lang: &str) -> String {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/bikecraft-egui/app/assets/i18n");
    // A catalogue is either one language's (`key: words`) or all six (`key: {lang: words}`).
    let own = format!(".{lang}.json");
    let mut files: Vec<_> = std::fs::read_dir(assets).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let Ok(json) = serde_json::from_slice::<Value>(&std::fs::read(&file).unwrap()) else { continue };
        let one = json[key].as_str().filter(|_| name.ends_with(&own));
        if let Some(words) = one.or_else(|| json[key][lang].as_str()) {
            return words.to_owned();
        }
    }
    panic!("{key} {lang}")
}

/// Every table the app sends to [`crate::table`]: its columns' keys (or words)
/// and widths, as `family_files.rs` and `forms/officina.rs` give them.
#[test]
fn every_text_table_s_headers_stand_apart_in_every_language() {
    const MM: &str = " mm";
    // A table's name, its columns as (key, unit) and their widths.
    type Spec<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [f64]);
    let tables: [Spec; 5] = [
        (
            "family",
            &[("run.size", ""), ("=Stack mm", ""), ("=Reach mm", ""), ("run.seat", MM), ("run.head", MM), ("run.stand", MM), ("=Rev.", ""), ("run.checks", "")],
            &[16., 17., 17., 18., 18., 20., 28., 46.],
        ),
        (
            "joints",
            &[("joints.joint", ""), ("joints.method", ""), ("joints.gap_mm", ""), ("joints.fillet_radius_mm", ""), ("joints.depth", ""), ("joints.filler_alloy", "")],
            &[40., 30., 28., 20., 30., 32.],
        ),
        (
            "cuts",
            &[("shop.member", ""), ("shop.stock", ""), ("shop.developed", ""), ("shop.cutLength", ""), ("joints.joint", "")],
            &[36., 34., 25., 27., 58.],
        ),
        ("fixture", &[("shop.reference", ""), ("=X", ""), ("=Y", ""), ("=Z", "")], &[78., 34., 34., 34.]),
        (
            "inspection",
            &[("p4.measure", ""), ("inspection.design", ""), ("inspection.measured", ""), ("inspection.deviation", ""), ("inspection.tolerance", "")],
            &[56., 33., 31., 30., 30.],
        ),
    ];
    for (name, keys, widths) in tables {
        for lang in LANGS {
            let columns: Vec<String> = keys
                .iter()
                .map(|(key, unit)| key.strip_prefix('=').map_or_else(|| word(key, lang), str::to_owned) + unit)
                .collect();
            let table = crate::table::Table {
                title: "T".into(),
                rows: vec![vec!["·".into(); columns.len()]],
                columns,
                widths: widths.to_vec(),
                notes: vec![],
            };
            let pages = crate::table::pages(&table).unwrap();
            let texts = drawn(&pages[0]);
            let first_row = texts.iter().find(|t| t.0 == "·").unwrap().1[1];
            // Under the title, above the first row.
            let head: Vec<_> = texts.iter().filter(|t| t.0 != "T" && t.1[3] < first_row).collect();
            assert!(head.len() >= table.columns.len(), "{name} {lang}: {head:?}");
            apart(&head, 195., &format!("{name} {lang}"));
        }
    }
}

#[test]
fn the_cut_plan_headers_stand_apart_in_every_language() {
    let keys = ["shop.piece", "shop.spec", "shop.sourceCol", "shop.stock", "shop.cuts", "shop.offcut"];
    for lang in LANGS {
        let header: Vec<String> = keys.iter().map(|k| word(k, lang)).collect();
        let row: Vec<String> = ["12", "CrMo 31.8 × 0.9/0.6", "Magazzino · A3", "750 mm", "down 0–640; top 650–1190", "90 mm"]
            .map(str::to_owned)
            .to_vec();
        let sheets = crate::workshop::cut_plan_sheets("Plan", "Kerf 1 mm", &header, &vec![row; 3]);
        let texts = drawn(&sheets[0]);
        // The header lines stand between the kerf line and the first row.
        let first_row = texts.iter().find(|t| t.0 == "12").unwrap().1[1];
        let head: Vec<_> = texts.iter().filter(|t| t.1[1] > 24. && t.1[3] < first_row).collect();
        let printed: Vec<&str> = head.iter().flat_map(|t| t.0.split_whitespace()).collect();
        for word in header.iter().flat_map(|h| h.split_whitespace()) {
            assert!(printed.contains(&word), "{lang}: {word:?} is cut: {printed:?}");
        }
        apart(&head, 198., lang);
    }
}
