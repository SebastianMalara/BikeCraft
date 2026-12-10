//! Print the generated bag SVG on overlapping A4 pages at its original scale.
use crate::{encode, Sheet, MAX_PAGES};

const PAGE: [f32; 2] = [210., 297.];
const MARGIN: f64 = 12.;
const OVERLAP: f64 = 10.;
const WINDOW: [f64; 2] = [186., 273.];

pub fn encode_bag_a4(sheet: &Sheet) -> Result<(Vec<u8>, [usize; 2]), String> {
    let (pages, grid) = bag_pages(sheet)?;
    Ok((encode(&pages)?, grid))
}

/// The A4 grid (columns, rows) [`encode_bag_a4`] prints, without encoding the PDF.
pub fn bag_a4_grid(sheet: &Sheet) -> Result<[usize; 2], String> {
    bag_pages(sheet).map(|(_, grid)| grid)
}

fn bag_pages(sheet: &Sheet) -> Result<(Vec<Sheet>, [usize; 2]), String> {
    let invalid = || "Invalid full-scale bag SVG.".to_string();
    let xml = roxmltree::Document::parse(&sheet.svg).map_err(|_| invalid())?;
    let root = xml.root_element();
    if !root.has_tag_name(("http://www.w3.org/2000/svg", "svg")) {
        return Err(invalid());
    }
    let box_values: Vec<f64> = root
        .attribute("viewBox")
        .ok_or_else(invalid)?
        .split_ascii_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| invalid())?;
    let [x, y, width, height]: [f64; 4] = box_values.try_into().map_err(|_| invalid())?;
    for (key, extent, page_extent) in [
        ("width", width, sheet.page_mm[0]),
        ("height", height, sheet.page_mm[1]),
    ] {
        let physical = root
            .attribute(key)
            .and_then(|value| value.strip_suffix("mm"))
            .and_then(|value| value.parse::<f64>().ok());
        if physical != Some(extent)
            || extent as f32 != page_extent
            || !extent.is_finite()
            || extent <= 0.
        {
            return Err(invalid());
        }
    }
    if !x.is_finite() || !y.is_finite() {
        return Err(invalid());
    }
    // A page at an exact boundary needs no extra sliver.
    let count = |length: f64, window: f64| {
        let steps = ((length - window).max(0.) / (window - OVERLAP)).ceil();
        (steps.min(MAX_PAGES as f64) as usize) + 1
    };
    let columns = count(width, WINDOW[0]);
    let rows = count(height, WINDOW[1]);
    if columns > MAX_PAGES || rows > MAX_PAGES || columns * rows > MAX_PAGES {
        return Err(format!("The A4 layout exceeds {MAX_PAGES} pages."));
    }

    let drawing: String = root
        .children()
        .filter(roxmltree::Node::is_element)
        .map(|node| &sheet.svg[node.range()])
        .collect();
    let mut pages = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        for col in 0..columns {
            let left = x + col as f64 * (WINDOW[0] - OVERLAP);
            let top = y + row as f64 * (WINDOW[1] - OVERLAP);
            let [w, h] = WINDOW;
            let mut marks = String::new();
            for (neighbor, mx, my) in [
                (col > 0, MARGIN + OVERLAP / 2., MARGIN + h / 2.),
                (
                    col + 1 < columns,
                    MARGIN + w - OVERLAP / 2.,
                    MARGIN + h / 2.,
                ),
                (row > 0, MARGIN + w / 2., MARGIN + OVERLAP / 2.),
                (row + 1 < rows, MARGIN + w / 2., MARGIN + h - OVERLAP / 2.),
            ] {
                if neighbor {
                    use std::fmt::Write;
                    write!(marks, "M {} {my} h 4 M {mx} {} v 4 ", mx - 2., my - 2.).unwrap();
                }
            }
            let page_number = row * columns + col + 1;
            let page_count = columns * rows;
            let row_number = row + 1;
            let col_number = col + 1;
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297">
<text x="{MARGIN}" y="8" font-family="sans-serif" font-size="3.5">1:1 · A4 · {page_number}/{page_count} · ({row_number}/{rows}, {col_number}/{columns})</text>
<svg x="{MARGIN}" y="{MARGIN}" width="{w}" height="{h}" viewBox="{left:.6} {top:.6} {w} {h}" overflow="hidden">{drawing}</svg>
<path d="{marks}" fill="none" stroke="#686868" stroke-width="0.25"/>
<path d="M 12 290 h 100 M 12 288 v 4 M 112 288 v 4" fill="none" stroke="black" stroke-width="0.25"/>
<text x="116" y="291" font-family="sans-serif" font-size="3.5">100 mm · {OVERLAP} mm overlap</text>
</svg>"##
            );
            pages.push(Sheet { svg, page_mm: PAGE });
        }
    }
    Ok((pages, [columns, rows]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(width: f32, height: f32) -> Sheet {
        Sheet {
            svg: format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{height}mm" viewBox="-12 -24 {width} {height}"><path id="outline" d="M 0 0 H 300 V 300 Z"/></svg>"#
            ),
            page_mm: [width, height],
        }
    }

    #[test]
    fn a4_tiles_have_exact_stride_and_registration() {
        let (pages, grid) = bag_pages(&example(362., 536.)).unwrap();
        assert_eq!(grid, [2, 2]);
        for (page, view_box) in pages.iter().zip([
            "-12.000000 -24.000000 186 273",
            "164.000000 -24.000000 186 273",
            "-12.000000 239.000000 186 273",
            "164.000000 239.000000 186 273",
        ]) {
            assert_eq!(page.page_mm, PAGE);
            assert!(page.svg.contains(view_box));
            assert!(page.svg.contains("id=\"outline\""));
            assert!(page.svg.contains("M 12 290 h 100"));
        }
        assert!(pages[0].svg.contains("M 191 148.5 h 4"));
        assert!(pages[1].svg.contains("M 15 148.5 h 4"));
        assert!(pages[0].svg.contains("M 103 280 h 4"));
        assert!(pages[2].svg.contains("M 103 17 h 4"));
        assert!(encode(&pages).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn a4_boundaries_reject_oversize_and_invalid_scale() {
        assert_eq!(bag_pages(&example(186., 273.)).unwrap().1, [1, 1]);
        assert!(bag_pages(&example(2000., 2000.)).is_err());
        let mut wrong = example(186., 273.);
        wrong.page_mm[0] = 188.;
        assert!(bag_pages(&wrong).is_err());
    }
}
