//! A text table with notes on A4 portrait pages (the workshop joint sheet, #236).
//! Laid out here so the web build does it in the export worker, not at startup.
use serde::{Deserialize, Serialize};

use crate::Sheet;

/// The table as the app shows it: a title, the header row, the rows with one
/// column width (mm) per column, then notes (`true` prints in bold).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
    pub notes: Vec<(bool, String)>,
}

const BOTTOM: f64 = 282.;
const NOTE_MM: f64 = 180.;
/// The width of an average DejaVu Sans character at the 2.8 mm font size.
const CHAR_MM: f64 = 1.6;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `text` in lines of at most `width` millimetres, broken between words.
fn wrap(text: &str, width: f64) -> Vec<String> {
    let chars = (width / CHAR_MM).max(1.) as usize;
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("one line");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > chars {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// The SVG pages, a new page whenever the next row or note would pass the
/// bottom margin. Cells and notes wrap within their width.
pub fn pages(table: &Table) -> Vec<Sheet> {
    let mut pages = Vec::new();
    let mut svg = String::new();
    let mut y = BOTTOM;
    // One block of lines: (x, lines) per cell, `gap` mm below it.
    let mut block = |cells: Vec<(f64, Vec<String>)>, bold: bool, gap: f64, size: f64| {
        let lines = cells.iter().map(|c| c.1.len()).max().unwrap_or(0) as f64;
        if y + (size + 1.4) * lines > BOTTOM {
            if !svg.is_empty() {
                pages.push(std::mem::take(&mut svg) + "</g></svg>");
            }
            svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297"><rect width="210" height="297" fill="white"/><g font-family="DejaVu Sans" font-size="2.8" fill="#1c302a"><text x="15" y="20" font-size="5" font-weight="600">{}</text>"##,
                esc(&table.title)
            );
            y = 30.;
        }
        let weight = if bold { r#" font-weight="600""# } else { "" };
        for (x, lines) in cells {
            for (i, line) in lines.iter().enumerate() {
                svg += &format!(
                    r#"<text x="{x}" y="{:.1}" font-size="{size}"{weight}>{}</text>"#,
                    y + (size + 1.4) * (i + 1) as f64,
                    esc(line)
                );
            }
        }
        y += (size + 1.4) * lines + gap;
    };
    for (i, row) in std::iter::once(&table.columns)
        .chain(&table.rows)
        .enumerate()
    {
        let mut x = 15.;
        let cells = (row.iter().zip(&table.widths))
            .map(|(cell, w)| {
                x += w;
                (x - w, wrap(cell, w - 2.))
            })
            .collect();
        block(cells, i == 0, 1.3, 2.8);
    }
    block(Vec::new(), false, 3., 2.8);
    for (warn, note) in &table.notes {
        let size = if *warn { 4.0 } else { 3.2 };
        block(
            vec![(15., wrap(note, NOTE_MM * 2.8 / size))],
            *warn,
            0.8,
            size,
        );
    }
    pages.push(svg + "</g></svg>");
    pages
        .into_iter()
        .map(|svg| Sheet {
            svg,
            page_mm: [210., 297.],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_tables_continue_on_new_pages_with_the_title() {
        let table = Table {
            title: "Frame <A> & B".into(),
            columns: vec!["Joint".into(), "Method".into()],
            widths: vec![40., 40.],
            rows: (0..60)
                .map(|i| vec![format!("j{i}"), "TIG".into()])
                .collect(),
            notes: vec![(true, "word ".repeat(60)), (false, "last".into())],
        };
        let pages = pages(&table);
        assert_eq!(pages.len(), 2);
        assert!(pages
            .iter()
            .all(|p| p.svg.contains("Frame &lt;A&gt; &amp; B") && p.svg.ends_with("</g></svg>")));
        assert!(pages[0].svg.contains(">j0<") && pages[1].svg.contains(">j59<"));
        // The bold 4 mm warning wraps at 78 characters per line.
        assert_eq!(pages[1].svg.matches(r#"font-weight="600">word"#).count(), 4);
        // A long cell wraps within its column.
        assert_eq!(
            wrap("Down tube → bottom bracket and seat tube", 42.),
            ["Down tube → bottom bracket", "and seat tube"]
        );
        assert!(pages[1].svg.contains(">last<"));
        assert!(crate::encode(&pages).unwrap().starts_with(b"%PDF-"));
    }
}
