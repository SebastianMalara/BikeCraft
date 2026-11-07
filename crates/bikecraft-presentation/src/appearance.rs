use bikecraft_core::appearance::{Art, ResolvedMark};
use std::fmt::Write;

pub(crate) fn artwork(markup: &mut String, marks: &[ResolvedMark<'_>]) -> Vec<(f64, f64)> {
    let mut extent = Vec::new();
    for resolved in marks {
        let mark = resolved.mark;
        let mut angle = (-resolved.tangent[2])
            .atan2(resolved.tangent[0])
            .to_degrees();
        if angle > 90. {
            angle -= 180.;
        }
        if angle < -90. {
            angle += 180.;
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        let x = resolved.origin[0] - sin * mark.offset_mm;
        let y = -resolved.origin[2] + cos * mark.offset_mm;
        angle += mark.rotation_deg;
        write!(markup,r#"<g data-artwork="{}" data-artwork-tube="{}" transform="translate({x:.3} {y:.3}) rotate({angle:.3})" fill="{}">"#,
            super::esc(&mark.id), mark.tube, mark.color).unwrap();
        let radius = match &mark.art {
            Art::Text { text } => {
                write!(markup,r#"<text x="0" y="{:.3}" text-anchor="middle" font-family="sans-serif" font-weight="700" font-size="{:.3}">{}</text>"#,
                    mark.size_mm * 0.34, mark.size_mm, super::esc(text)).unwrap();
                mark.size_mm * (text.chars().count() as f64 * 0.65 + 1.)
            }
            Art::Vector { polygons } => {
                for polygon in polygons {
                    let points = polygon
                        .iter()
                        .map(|[u, v]| format!("{:.3},{:.3}", u * mark.size_mm, v * mark.size_mm))
                        .collect::<Vec<_>>()
                        .join(" ");
                    write!(markup, r#"<polygon points="{points}"/>"#).unwrap();
                }
                mark.size_mm
            }
        };
        markup.push_str("</g>");
        extent.extend([(x - radius, y - radius), (x + radius, y + radius)]);
    }
    extent
}
