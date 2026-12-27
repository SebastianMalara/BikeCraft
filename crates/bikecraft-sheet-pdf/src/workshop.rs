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

/// #240: the plan's table on A4 pages, one cut per line under its piece.
/// `rows` are the app's table rows; their fifth cell lists the cuts joined by "; ".
pub fn cut_plan_sheets(
    title: &str,
    kerf: &str,
    header: &[String],
    rows: &[Vec<String>],
) -> Vec<Sheet> {
    // Room for "Origin · location" (about 40 characters) before the stock length.
    let mut widths = vec![12.0, 28.0, 44.0, 18.0, 68.0, 16.0];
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
    for row in rows {
        let mut row = row.clone();
        let cuts = row.get_mut(4).map(std::mem::take).unwrap_or_default();
        let mut cuts = cuts.split("; ");
        if let Some(cell) = row.get_mut(4) {
            *cell = cuts.next().unwrap_or_default().into();
        }
        lines.push((false, row));
        lines.extend(cuts.map(|c| {
            (
                false,
                vec![
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    c.into(),
                ],
            )
        }));
    }
    lines
        .chunks(48)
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
