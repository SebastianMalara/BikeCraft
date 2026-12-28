//! Workshop printouts laid out in the export worker, so the web startup module
//! only sends their text: the #240 cut plan on A4 pages and the #241 tube-end
//! labels on label sheets, both at 1:1.
use crate::Sheet;
use serde_json::Value;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// #240: one row per stock piece with its cuts and offcut (what the CSV and the
/// printed plan list).
pub fn plan_rows(
    plan: &Value,
    number: impl Fn(&Value) -> String,
    member: impl Fn(&str) -> String,
    source_label: impl Fn(&str) -> String,
) -> Vec<Vec<String>> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mm = |v: &Value| {
        if v.is_null() {
            String::new()
        } else {
            format!("{} mm", number(v))
        }
    };
    // The pieces, then the members to order to length and those without stock, as the CSV.
    let rows = [&plan["pieces"], &plan["buy"], &plan["unplanned"]];
    rows.into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .map(|p| {
            let cuts = p["cuts"].as_array().into_iter().flatten().map(|c| {
                let turn = if c["reversed"] == true { " ↺" } else { "" };
                let from = if c["from_mm"].is_null() {
                    String::new()
                } else {
                    number(&c["from_mm"]) + "–"
                };
                format!(
                    "{} {from}{}{turn}",
                    member(c["member"].as_str().unwrap_or_default()),
                    number(&c["to_mm"])
                )
            });
            let mut source = source_label(&text(&p["source"]));
            if let Some(at) = p["location"].as_str() {
                source += &format!(" · {at}");
            }
            vec![
                text(&p["id"]),
                bikecraft_core::parts::label(&text(&p["spec"])).to_owned(),
                source,
                mm(&p["length_mm"]),
                cuts.collect::<Vec<_>>().join("; "),
                mm(&p["offcut_mm"]),
            ]
        })
        .collect()
}

const HEADER_MM: f64 = 2.6;
/// The lines of the plan's table one A4 page holds.
const PAGE_LINES: usize = 48;

/// #240: the plan's table on A4 pages, one cut per line under its piece.
/// `rows` are the app's table rows; their fifth cell lists the cuts joined by "; ".
pub fn cut_plan_sheets(
    title: &str,
    kerf: &str,
    header: &[String],
    rows: &[Vec<String>],
) -> Vec<Sheet> {
    // Room for "Origin · location" (about 40 characters) before the stock length.
    let mut widths = vec![12.0, 28.0, 44.0, 20.0, 62.0, 20.0];
    let mut size = HEADER_MM;
    let mut head = header.to_vec();
    // The headers take the room of the other tables' rule. Without fonts they
    // stay as they are: nothing can be encoded then either.
    let font = crate::fonts().ok().and_then(|f| ttf_parser::Face::parse(f.0, 0).ok());
    if let Some(font) = &font {
        (widths, size) = crate::table::header_room(font, header, &widths, HEADER_MM, widths.iter().sum());
        head = header
            .iter()
            .zip(&widths)
            .map(|(cell, w)| crate::table::wrap(font, cell, w - 2.0, size).join("\n"))
            .collect();
    }
    let x: Vec<f64> = widths
        .iter()
        .scan(12.0, |x, w| {
            *x += w;
            Some(*x - w)
        })
        .collect();
    let head_lines = head.iter().map(|h| h.split('\n').count()).max().unwrap_or(1);
    let mut lines: Vec<(bool, Vec<String>)> = (0..head_lines)
        .map(|i| (true, head.iter().map(|h| h.split('\n').nth(i).unwrap_or_default().into()).collect()))
        .collect();
    let columns = widths.len();
    // A cell's words stay inside its column, as the headers do.
    let fit = |text: &str, column: usize| match &font {
        Some(font) if !text.is_empty() => crate::table::wrap(font, text, widths[column] - 2.0, HEADER_MM),
        _ => vec![text.to_owned()],
    };
    // Every page opens with the column headings.
    let headings = std::mem::take(&mut lines);
    let mut pages = vec![headings.clone()];
    for row in rows {
        let cells: Vec<Vec<String>> = (0..columns)
            .map(|i| {
                let cell = row.get(i).map_or("", String::as_str);
                // One cut per line, under its piece.
                let parts = if i == 4 { cell.split("; ").collect() } else { vec![cell] };
                parts.into_iter().flat_map(|part| fit(part, i)).collect()
            })
            .collect();
        let height = cells.iter().map(Vec::len).max().unwrap_or(1);
        // A row stays whole on a page where one page can hold it.
        let used = pages.last().map_or(0, Vec::len);
        if used + height > PAGE_LINES && height <= PAGE_LINES - headings.len() {
            pages.push(headings.clone());
        }
        for line in 0..height {
            if pages.last().is_some_and(|page| page.len() == PAGE_LINES) {
                pages.push(headings.clone());
            }
            let cells = cells.iter().map(|cell| cell.get(line).cloned().unwrap_or_default()).collect();
            pages.last_mut().expect("a page").push((false, cells));
        }
    }
    pages
        .iter()
        .map(|page| {
            let mut svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297" font-family="DejaVu Sans" font-size="2.6"><rect width="210" height="297" fill="white"/><text x="12" y="16" font-size="4.5">{}</text><text x="12" y="22">{}</text>"#,
                esc(title),
                esc(kerf)
            );
            for (i, (bold, cells)) in page.iter().enumerate() {
                let y = 32.0 + i as f64 * 5.2;
                let weight = if *bold { format!(r#" font-weight="bold" font-size="{size}""#) } else { String::new() };
                for (cell, x) in cells.iter().zip(&x) {
                    svg += &format!(r#"<text x="{x}" y="{y:.1}"{weight}>{}</text>"#, esc(cell));
                }
            }
            Sheet { svg: svg + "</svg>", page_mm: [210.0, 297.0] }
        })
        .collect()
}

/// #241: label sheets (A4 3 × 8 of 70 × 37 mm, US Letter 2 × 5 of 4 × 2 in):
/// page, label size, columns and rows, first label corner and pitch, in mm.
type LabelSheet = (
    &'static str,
    [f32; 2],
    [f64; 2],
    [usize; 2],
    [f64; 2],
    [f64; 2],
);
const LABEL_SHEETS: [LabelSheet; 2] = [
    (
        "a4",
        [210.0, 297.0],
        [70.0, 37.0],
        [3, 8],
        [0.0, 4.5],
        [70.0, 37.0],
    ),
    (
        "letter",
        [215.9, 279.4],
        [101.6, 50.8],
        [2, 5],
        [3.97, 12.7],
        [106.36, 50.8],
    ),
];

/// #241: the tube-end labels at 1:1, four lines each (tube, end, side, cut
/// length) under the `seam` arrow: the wrap's 0°, the top seam the miter
/// template marks with the same word.
pub fn label_sheets(paper: &str, seam: &str, labels: &[[String; 4]]) -> Vec<Sheet> {
    let (_, page, [w, h], [cols, rows], [x0, y0], [dx, dy]) = LABEL_SHEETS
        .into_iter()
        .find(|s| s.0 == paper)
        .unwrap_or(LABEL_SHEETS[0]);
    let seam = esc(seam);
    labels
        .chunks(cols * rows)
        .map(|labels| {
            let [pw, ph] = page;
            let mut svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{pw}mm" height="{ph}mm" viewBox="0 0 {pw} {ph}" font-family="DejaVu Sans" font-size="2.8"><rect width="{pw}" height="{ph}" fill="white"/>"#
            );
            for (i, lines) in labels.iter().enumerate() {
                let (x, y) = (x0 + (i % cols) as f64 * dx, y0 + (i / cols) as f64 * dy);
                let c = x + w / 2.0;
                svg += &format!(
                    r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="none" stroke="#bbbbbb" stroke-width="0.1"/><path d="M{c},{:.2} l-2.5,4.5 h5 z"/><text x="{:.2}" y="{:.2}">{seam}</text>"##,
                    y + 1.5,
                    c + 3.5,
                    y + 5.5
                );
                for (k, line) in lines.iter().enumerate() {
                    let weight = if k == 0 { r#" font-weight="bold" font-size="3.4""# } else { "" };
                    svg += &format!(
                        r#"<text x="{:.2}" y="{:.2}"{weight}>{}</text>"#,
                        x + 4.0,
                        y + 12.0 + k as f64 * 5.0,
                        esc(line)
                    );
                }
            }
            Sheet { svg: svg + "</svg>", page_mm: page }
        })
        .collect()
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    /// S6: long locations, ids and tube names break inside their column, a
    /// piece's lines stay on one page, and the letters keep their size.
    #[test]
    fn a_long_cell_breaks_inside_its_column_and_its_row_stays_whole() {
        let font = ttf_parser::Face::parse(crate::fonts().unwrap().0, 0).unwrap();
        let long = "Scaffale-".repeat(7);
        let header: Vec<String> = ["Id", "Spec", "Origin", "Stock", "Cuts", "Offcut"].map(String::from).into();
        let row = |i: usize| -> Vec<String> {
            let cuts = ["Extra tube with a very long typed name of its own 0–533.4"; 3].join("; ");
            vec![format!("H{i}-{long}"), "ZONA12750".into(), format!("In hand · {long}"), "750 mm".into(), cuts, "12 mm".into()]
        };
        let rows: Vec<Vec<String>> = (0..12).map(row).collect();
        let sheets = cut_plan_sheets("Plan", "Kerf 1 mm", &header, &rows);
        assert!(sheets.len() > 1);
        let mut seen = 0;
        let mut joined = String::new();
        for sheet in &sheets {
            assert!(!sheet.svg.contains("font-size=\"2\""));
            let mut ids = 0;
            for text in sheet.svg.split("<text x=\"").skip(1) {
                let (x, rest) = text.split_once('"').unwrap();
                let x: f64 = x.parse().unwrap();
                let body = rest.split_once('>').unwrap().1.split_once('<').unwrap().0;
                let width: f64 = body.chars().map(|c| crate::table::advance(&font, c, HEADER_MM)).sum();
                // The columns start at 12, 24, 52, 96, 116 and 178 millimetres.
                let right = [12., 24., 52., 96., 116., 178., 198.].into_iter().find(|edge| *edge > x + 0.01).unwrap();
                if body != "Plan" && body != "Kerf 1 mm" {
                    assert!(x + width <= right + 0.01, "{body:?} at {x} passes {right}");
                }
                ids += usize::from(body.starts_with('H') && x < 13.);
                joined.push_str(body);
            }
            seen += ids;
            assert_eq!(sheet.svg.matches("ZONA12750").count(), ids, "a row split over two pages");
        }
        assert_eq!(seen, rows.len());
        assert_eq!(joined.matches("750 mm").count(), rows.len());
    }
}
