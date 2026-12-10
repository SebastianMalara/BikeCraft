//! Active-project centreline drawing for the shared special-frame operation.
use crate::{esc, n, p};
use bikecraft_core::{CoreError, CoreResult};
use serde_json::{json, Value};
use std::fmt::Write;

type Point = [f64; 3];
fn path(value: &Value) -> Vec<Point> {
    value
        .as_array()
        .or_else(|| value.get("samples").and_then(Value::as_array))
        .into_iter()
        .flatten()
        .map(p)
        .collect()
}
pub(crate) fn svg(
    document: &Value,
    resolved: &Value,
    style: super::Style,
) -> CoreResult<(String, Value)> {
    let study = &resolved["geometry"];
    let base = &resolved["base_geometry"];
    let tandem = resolved["family"] == "tandem";
    let mut rows: Vec<(String, Vec<Point>)> = Vec::new();
    let (pitch, gz, wheelbase, wheels) = if tandem {
        for member in study["frame_connectivity"]["spatial_members"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing tandem spatial graph"))?
        {
            rows.push((
                member["id"].as_str().unwrap().into(),
                path(&member["points"]),
            ));
        }
        rows.push((
            "fork".into(),
            vec![
                p(&base["points"]["fork_crown"]),
                p(&study["wheels"]["front"]["center_mm"]),
            ],
        ));
        (
            n(&study["ground"]["pitch_deg"]),
            n(&study["ground"]["z_mm"]),
            n(&study["ground"]["wheelbase_mm"]),
            vec![
                (
                    p(&study["wheels"]["front"]["center_mm"]),
                    n(&study["wheels"]["front"]["radius_mm"]),
                ),
                (
                    p(&study["wheels"]["rear"]["center_mm"]),
                    n(&study["wheels"]["rear"]["radius_mm"]),
                ),
            ],
        )
    } else {
        for (id, tube) in base["tubes"].as_object().unwrap() {
            rows.push((id.clone(), vec![p(&tube["start"]), p(&tube["end"])]));
        }
        rows.push(("seat_tube".into(), path(&base["seat_path"])));
        if let Some(stays) = base["rear_triangle"]["stays"].as_object() {
            for (id, stay) in stays {
                rows.push((id.clone(), path(stay)));
            }
        } else {
            for (side, suffix) in [("Left", "left"), ("Drive", "drive")] {
                rows.push((
                    format!("chain_{suffix}"),
                    path(&base["chainstay_paths"][side]),
                ));
                let s = &base["study_proxies"]["seatstays"][side];
                rows.push((format!("seat_{suffix}"), vec![p(&s["start"]), p(&s["end"])]));
            }
        }
        for tube in base["extra_tubes"].as_array().into_iter().flatten() {
            rows.push((
                format!("extra_tube_{}", tube["id"].as_str().unwrap()),
                vec![p(&tube["start"]), p(&tube["end"])],
            ));
        }
        let graph = &study["frame_connectivity"];
        for (id, ends) in graph["members"].as_object().unwrap() {
            rows.push((
                id.clone(),
                ends.as_array()
                    .unwrap()
                    .iter()
                    .map(|key| p(&graph["anchors_mm"][key.as_str().unwrap()]))
                    .collect(),
            ));
        }
        let neutral = &study["neutral"];
        rows.push((
            "fork".into(),
            vec![p(&neutral["fork_crown_mm"]), p(&neutral["front_axle_mm"])],
        ));
        (
            n(&neutral["ground_pitch_deg"]),
            n(&neutral["ground_z_mm"]),
            n(&neutral["wheelbase_ground_mm"]),
            vec![
                (
                    p(&neutral["front_axle_mm"]),
                    n(&study["configuration"]["front_tire_radius_mm"]),
                ),
                (
                    p(&neutral["rear_axle_mm"]),
                    n(&neutral["rear_tire_radius_mm"]),
                ),
            ],
        )
    };
    let (s, c) = pitch.to_radians().sin_cos();
    // Write SVG in millionths of a millimetre; trigonometric roundoff from
    // native and WASM must not produce different paths for the same bicycle.
    let project = |[x, _, z]: Point| {
        [x * c - z * s, gz - x * s - z * c].map(|mm| {
            let units = (mm * 1e6).round() as i64;
            units as f64 / 1e6
        })
    };
    let mut points: Vec<[f64; 2]> = rows
        .iter()
        .flat_map(|(_, ps)| ps.iter().copied().map(project))
        .collect();
    for &(point, r) in &wheels {
        let [x, y] = project(point);
        points.extend([[x - r, y - r], [x + r, y + r]]);
    }
    let minx = points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 45.;
    let maxx = points
        .iter()
        .map(|p| p[0])
        .fold(f64::NEG_INFINITY, f64::max)
        + 45.;
    let miny = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - 70.;
    let maxy = 45.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{minx} {miny} {} {}" role="img" aria-label="{}"><title>{}</title><rect x="{minx}" y="{miny}" width="{}" height="{}" fill="#f7faf6"/><path d="M{minx} 0H{maxx}" stroke="#86998b" stroke-width="1.5"/>"##,
        maxx - minx,
        maxy - miny,
        esc(document["geometry"]["name"].as_str().unwrap()),
        esc(document["geometry"]["name"].as_str().unwrap()),
        maxx - minx,
        maxy - miny
    );
    if !tandem {
        let a = p(&study["neutral"]["bucket_min_mm"]);
        let b = p(&study["neutral"]["bucket_max_mm"]);
        let corners = [a, [b[0], 0., a[2]], b, [a[0], 0., b[2]]];
        let coords = corners
            .into_iter()
            .map(project)
            .map(|[x, y]| format!("{x},{y}"))
            .collect::<Vec<_>>()
            .join(" ");
        write!(svg,r##"<polygon data-special-part="load-envelope" points="{coords}" fill="#e1e8e2" stroke="#96a99a" stroke-width="2"/>"##).unwrap();
    }
    for (id, points) in &rows {
        let coords = points
            .iter()
            .copied()
            .map(project)
            .map(|[x, y]| format!("{x},{y}"))
            .collect::<Vec<_>>()
            .join(" ");
        let seat = if matches!(id.as_str(), "seat_tube" | "captain-seat" | "stoker-seat") {
            r#" data-tube="seat_tube""#
        } else {
            ""
        };
        write!(svg, r#"<g{seat} data-special-member="{}">"#, esc(id)).unwrap();
        if style.technical {
            let posed: Vec<_> = points
                .iter()
                .copied()
                .map(project)
                .map(|[x, y]| [x, 0., -y])
                .collect();
            super::round_tube(&mut svg, &posed, true, "#345644", 12., style);
        } else {
            write!(svg, r##"<polyline points="{coords}" fill="none" stroke="#345644" stroke-width="12" stroke-linecap="round" stroke-linejoin="round"/>"##).unwrap();
        }
        if style.centerlines() {
            super::centerline_svg(&mut svg, &coords, style);
        }
        svg.push_str("</g>");
    }
    for (i, (point, r)) in wheels.iter().enumerate() {
        let [x, y] = project(*point);
        write!(svg,r##"<circle data-special-wheel="{i}" cx="{x}" cy="{y}" r="{r}" fill="none" stroke="#8a9e90" stroke-width="2"/>"##).unwrap();
    }
    svg.push_str("</svg>");
    Ok((
        svg,
        json!({"wheelbase":wheelbase,"wheelbase_ground_mm":wheelbase,"pitch":pitch,"bb_height_mm":-gz}),
    ))
}
