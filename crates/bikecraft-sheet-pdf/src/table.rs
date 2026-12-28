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
const CONTENT_MM: f64 = 180.;
const TABLE_MM: f64 = 3.2;
const WARNING_MM: f64 = 4.;
const LEADING_MM: f64 = 1.4;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) fn advance(font: &ttf_parser::Face<'_>, c: char, size: f64) -> f64 {
    let em = font.units_per_em();
    let units = font
        .glyph_index(c)
        .and_then(|id| font.glyph_hor_advance(id))
        .unwrap_or(em);
    size * f64::from(units) / f64::from(em)
}

/// Measure the same face the PDF embeds. Prefer word boundaries, but a long
/// identifier or translated heading must also stay inside its column.
pub(crate) fn wrap(font: &ttf_parser::Face<'_>, text: &str, width: f64, size: f64) -> Vec<String> {
    let advance = |c| advance(font, c, size);
    let space = advance(' ');
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0.;
    for word in text.split_whitespace() {
        let length: f64 = word.chars().map(advance).sum();
        if !line.is_empty() {
            if used + space + length > width {
                lines.push(std::mem::take(&mut line));
                used = 0.;
            } else {
                line.push(' ');
                used += space;
            }
        }
        if length <= width {
            line.push_str(word);
            used += length;
        } else {
            for c in word.chars() {
                let w = advance(c);
                if used + w > width && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    used = 0.;
                }
                line.push(c);
                used += w;
            }
        }
    }
    lines.push(line);
    lines
}

/// No header breaks inside a word: a column too narrow for its longest one takes
/// the room from the others, and only when all of them are full do the headers'
/// letters get smaller. `widths` are the columns wanted, `size` the headers'
/// letters and `content` the width they share. Returns the widths and the size.
pub(crate) fn header_room(
    font: &ttf_parser::Face<'_>,
    columns: &[String],
    widths: &[f64],
    size: f64,
    content: f64,
) -> (Vec<f64>, f64) {
    let need: Vec<f64> = columns
        .iter()
        .map(|header| {
            // One line each, so the widest word; 2 mm is the gap between columns.
            let longest = header.split_whitespace().map(|word| word.chars().map(|c| advance(font, c, size)).sum());
            longest.fold(0., f64::max)
        })
        .collect();
    let gaps = 2. * need.len() as f64;
    let shrink = ((content - gaps) / need.iter().sum::<f64>()).min(1.);
    // A hair over, so that rounding never breaks the word it was measured on.
    let need: Vec<f64> = need.iter().map(|n| n * shrink + 2.01).collect();
    let short: f64 = widths.iter().zip(&need).map(|(w, n)| (n - w).max(0.)).sum();
    let free = (content - widths.iter().sum::<f64>()).max(0.);
    let slack: f64 = widths.iter().zip(&need).map(|(w, n)| (w - n).max(0.)).sum();
    let taken = ((short - free).max(0.) / slack).min(1.);
    let taken = if slack > 0. { taken } else { 0. };
    let widths = widths.iter().zip(&need).map(|(w, n)| if w < n { *n } else { w - (w - n) * taken });
    // A shade under, for the same reason.
    (widths.collect(), if shrink < 1. { size * shrink * 0.999 } else { size })
}

/// Keep each row or note on one page when it fits. A longer block can
/// continue across pages without losing lines below the bottom margin.
pub fn pages(table: &Table) -> Result<Vec<Sheet>, String> {
    let font = ttf_parser::Face::parse(crate::fonts()?.0, 0)
        .map_err(|_| "I font del disegno non sono validi.")?;
    let mut header = r##"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297"><rect width="210" height="297" fill="white"/><g font-family="DejaVu Sans" fill="#1c302a">"##.to_owned();
    let mut top = 20.;
    for line in wrap(&font, &table.title, CONTENT_MM, 5.) {
        header += &format!(
            r#"<text x="15" y="{top}" font-size="5" font-weight="600">{}</text>"#,
            esc(&line)
        );
        top += 6.;
    }
    top += 4.;
    if top + WARNING_MM + LEADING_MM > BOTTOM {
        return Err("La tavola supera il limite di dimensione.".into());
    }
    let mut pages = Vec::new();
    let mut svg = header.clone();
    let mut y = top;
    // `again` opens a further page: the title, and under it the column headings
    // while the rows run.
    let mut block = |cells: Vec<(f64, Vec<String>)>, bold: bool, gap: f64, size: f64, again: &(String, f64)| {
        let lines = cells.iter().map(|c| c.1.len()).max().unwrap_or(0);
        let step = size + LEADING_MM;
        let height = step * lines as f64;
        let move_block = y + height > BOTTOM && again.1 + height <= BOTTOM;
        let weight = if bold { r#" font-weight="600""# } else { "" };
        for i in 0..lines {
            if y + step > BOTTOM || (i == 0 && move_block) {
                if pages.len() + 1 >= crate::MAX_PAGES {
                    return Err(format!(
                        "Scegli da 1 a {} tavole per il PDF.",
                        crate::MAX_PAGES
                    ));
                }
                svg += "</g></svg>";
                pages.push(Sheet {
                    svg: std::mem::replace(&mut svg, again.0.clone()),
                    page_mm: [210., 297.],
                });
                y = again.1;
            }
            y += step;
            for (x, lines) in &cells {
                if let Some(line) = lines.get(i) {
                    svg += &format!(
                        r#"<text x="{x}" y="{y:.1}" font-size="{size}"{weight}>{}</text>"#,
                        esc(line)
                    );
                }
            }
        }
        y += gap;
        Ok((svg.clone(), y))
    };
    let (widths, header_mm) = header_room(&font, &table.columns, &table.widths, TABLE_MM, CONTENT_MM);
    let mut again = (header.clone(), top);
    for (i, row) in std::iter::once(&table.columns)
        .chain(&table.rows)
        .enumerate()
    {
        let size = if i == 0 { header_mm } else { TABLE_MM };
        let mut x = 15.;
        let cells = row
            .iter()
            .zip(&widths)
            .map(|(cell, w)| {
                x += w;
                let lines = cell
                    .split('\n')
                    .flat_map(|line| wrap(&font, line, w - 2., size))
                    .collect();
                (x - w, lines)
            })
            .collect();
        let gap = if i == table.rows.len() { 4.3 } else { 1.3 };
        let drawn = block(cells, i == 0, gap, size, &again)?;
        // The headings repeat where they leave the rows room.
        if i == 0 && drawn.1 < BOTTOM - 40. {
            again = drawn;
        }
    }
    let again = (header.clone(), top);
    for (warn, note) in &table.notes {
        let size = if *warn { WARNING_MM } else { TABLE_MM };
        block(
            vec![(15., wrap(&font, note, CONTENT_MM, size))],
            *warn,
            0.8,
            size,
            &again,
        )?;
    }
    pages.push(Sheet {
        svg: svg + "</g></svg>",
        page_mm: [210., 297.],
    });
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_follow_printed_width_and_split_oversize_tokens() {
        let table = Table {
            title: "Test".into(),
            columns: vec!["ID".into()],
            widths: vec![13.],
            rows: vec![
                vec!["WWW WWW".into()],
                vec!["iiii iiii".into()],
                vec!["É".repeat(12)],
            ],
            notes: vec![],
        };
        let pages = pages(&table).unwrap();
        let svg = &pages[0].svg;
        assert_eq!(svg.matches(">WWW<").count(), 2);
        assert!(svg.contains(">iiii iiii<"));
        assert!(!svg.contains(&"É".repeat(12)));
        assert_eq!(svg.matches('É').count(), 12);
        assert!(svg.contains(r#"font-size="3.2""#));
    }

    /// F-R15-05: a narrow column takes room rather than cut its header's word.
    #[test]
    fn no_header_breaks_inside_a_word() {
        let columns = ["Steuerrohr Länge", "Enjambement", "Tamanho", "Hinweise"];
        for widths in [[16., 17., 17., 130.], [16., 17., 17., 18.], [5., 5., 5., 5.]] {
            let table = Table {
                title: "Test".into(),
                columns: columns.map(str::to_owned).to_vec(),
                widths: widths.to_vec(),
                rows: vec![],
                notes: vec![],
            };
            let svg = pages(&table).unwrap().remove(0).svg;
            for word in columns.iter().flat_map(|c| c.split(' ')) {
                assert!(svg.contains(&format!(">{word}<")), "{word} {widths:?} {svg}");
            }
        }
        // Thirty long words cannot all keep their size: the letters get smaller.
        let table = Table {
            title: "Test".into(),
            columns: vec!["Steuerrohrlänge".into(); 30],
            widths: vec![6.; 30],
            rows: vec![],
            notes: vec![],
        };
        let svg = pages(&table).unwrap().remove(0).svg;
        assert_eq!(svg.matches(">Steuerrohrlänge<").count(), 30, "{svg}");
    }

    /// F-R15-01: letters of any length in bytes, in every part of a table, at
    /// any column width.
    #[test]
    fn a_table_of_any_letters_prints() {
        let text = "Łódź中𝔅e\u{301}👨\u{200d}👩🇮🇹½ ".repeat(6);
        for width in [1., 3., 5., 13., 40., 90.] {
            let table = Table {
                title: text.clone(),
                columns: vec![text.clone(), "ź".into()],
                widths: vec![width, width],
                rows: vec![vec![text.clone(), "中".repeat(90)]],
                notes: vec![(true, text.clone()), (false, "𝔅".repeat(200))],
            };
            let pages = pages(&table).unwrap();
            // The face has no Chinese and no emoji: the writer says which letter.
            match crate::encode(&pages) {
                Ok(pdf) => assert!(pdf.starts_with(b"%PDF-"), "{width}"),
                Err(why) => assert!(why.contains(" non contiene il carattere U+"), "{width}: {why}"),
            }
        }
        // The accented letters and the half are the face's own.
        let table = Table {
            title: "Łódź Ångström Ærø – ČŽŠ ß ñ \"½\"".into(),
            columns: vec!["ź".into()],
            widths: vec![13.],
            rows: vec![],
            notes: vec![],
        };
        assert!(crate::encode(&pages(&table).unwrap()).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn explicit_cell_breaks_print_even_when_both_messages_fit_on_one_line() {
        let table = Table {
            title: "Test".into(),
            columns: vec!["Checks".into()],
            widths: vec![80.],
            rows: vec![vec!["Check bore.\nCheck depth.".into()]],
            notes: vec![],
        };
        let pages = pages(&table).unwrap();
        let svg = &pages[0].svg;
        assert!(svg.contains(">Check bore.</text>"));
        assert!(svg.contains(">Check depth.</text>"));
    }

    #[test]
    fn one_oversize_cell_continues_below_the_repeated_title() {
        let table = Table {
            title: "Test".into(),
            columns: vec!["ID".into()],
            widths: vec![13.],
            rows: vec![vec!["W".repeat(240)]],
            notes: vec![],
        };
        let pages = pages(&table).unwrap();
        assert_eq!(pages.len(), 2);
        for page in &pages {
            assert!(page.svg.contains(">WWW<") && page.svg.contains(">Test<"));
            let doc = roxmltree::Document::parse(&page.svg).unwrap();
            for node in doc.descendants().filter(|n| n.has_tag_name("text")) {
                assert!(node.attribute("y").unwrap().parse::<f64>().unwrap() <= BOTTOM);
            }
        }
        assert_eq!(
            pages
                .iter()
                .map(|p| p.svg.matches(">WWW<").count())
                .sum::<usize>(),
            80
        );
    }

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
        let pages = pages(&table).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(pages
            .iter()
            .all(|p| p.svg.contains("Frame &lt;A&gt; &amp; B") && p.svg.ends_with("</g></svg>")));
        // Each page that holds rows names its columns.
        assert!(pages.iter().all(|p| p.svg.contains(">Joint<") && p.svg.contains(">Method<")));
        assert!(pages[0].svg.contains(">j0<") && pages[1].svg.contains(">j59<"));
        // All the words in the larger warning survive line wrapping.
        assert_eq!(pages[1].svg.matches("word").count(), 60);
        assert!(
            pages[1]
                .svg
                .matches(r#"font-size="4" font-weight="600">word"#)
                .count()
                > 1
        );
        assert!(pages[1].svg.contains(">last<"));
        assert!(crate::encode(&pages).unwrap().starts_with(b"%PDF-"));
    }
}
