//! Geometry-aligned drawing layers and two-point photograph calibration.
use super::{
    preview_inner,
    sheet::{document_revision, Style},
};
use bikecraft_core::{write_csv_row, CoreError, CoreResult, Resources};
use serde::Deserialize;
use serde_json::{json, Value};

type Point = [f64; 2];
const ANCHORS: &[&str] = &["bb", "rear_axle", "front_axle", "head_top"];

fn invalid(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", path, message)
}

pub(super) fn view_box(svg: &str) -> [f64; 4] {
    let mut numbers = svg
        .split_once("viewBox=\"")
        .expect("generated viewBox")
        .1
        .split_once('"')
        .expect("generated viewBox terminator")
        .0
        .split_whitespace()
        .map(|word| word.parse().expect("finite viewBox number"));
    std::array::from_fn(|_| numbers.next().expect("four viewBox numbers"))
}

fn render(document: &Value, name: &str, resources: &Resources) -> CoreResult<Value> {
    preview_inner(document, "side", resources, None, Style::overlay()).map_err(|error| {
        let suffix = error.path.strip_prefix("/payload").unwrap_or(&error.path);
        CoreError::new(
            error.code,
            format!("/payload/{name}{suffix}"),
            format!(
                "{}. {}",
                if name == "current" {
                    "Progetto corrente"
                } else {
                    "Riferimento"
                },
                error.message
            ),
        )
    })
}

fn layer(rendered: &Value) -> Value {
    let svg = rendered["svg"].as_str().expect("generated SVG");
    json!({
        "project": rendered["effective_geometry"]["name"],
        "revision": document_revision(&rendered["document"]),
        "view_box": view_box(svg),
        "svg": svg,
        "datums_mm": rendered["drawing"]["datums"],
    })
}

pub(super) fn union([x, y, w, h]: [f64; 4], [a, b, c, d]: [f64; 4]) -> [f64; 4] {
    let left = x.min(a);
    let top = y.min(b);
    [
        left,
        top,
        (x + w).max(a + c) - left,
        (y + h).max(b + d) - top,
    ]
}

pub(super) fn nested(layer: &Value, [dx, dz]: Point) -> String {
    let svg = layer["svg"].as_str().expect("generated SVG");
    let [x, y, w, h] = view_box(svg);
    let inner = svg.strip_prefix("<svg ").expect("generated SVG root");
    format!(
        "<svg x=\"{}\" y=\"{}\" width=\"{w}\" height=\"{h}\" {inner}",
        x + dx,
        y - dz
    )
}

fn deltas(current: &Value, reference: &Value) -> Vec<Value> {
    [
        ("reach", "Reach", "mm", "/controls/reach"),
        ("stack", "Stack", "mm", "/controls/stack"),
        ("bb_drop", "BB drop", "mm", "/controls/bb_drop"),
        ("chainstay", "Carro diretto", "mm", "/controls/chainstay"),
        ("front_center", "Avancentro nel telaio", "mm", "/controls/front_center"),
        ("wheelbase", "Interasse nel telaio", "mm", "/metrics/wheelbase"),
        ("head_angle", "Angolo sterzo nel telaio", "°", "/effective_geometry/head_angle"),
        ("head_length", "Lunghezza sterzo", "mm", "/controls/head_length"),
        ("trail", "Avancorsa a terra", "mm", "/metrics/trail_mm"),
    ].into_iter().filter_map(|(id,label,unit,path)| {
        let value = current.pointer(path)?.as_f64()?;
        let baseline = reference.pointer(path)?.as_f64()?;
        Some(json!({"id":id,"label":label,"unit":unit,"current":value,"reference":baseline,"delta":value-baseline}))
    }).collect()
}

fn delta_csv(current: &Value, reference: &Value, anchor: &str, deltas: &[Value]) -> String {
    let mut csv = "reference_project,reference_revision,current_project,current_revision,anchor,field,label,unit,reference,current,delta\r\n".to_owned();
    let metadata = [
        &reference["project"],
        &reference["revision"],
        &current["project"],
        &current["revision"],
    ]
    .map(|value| value.as_str().expect("comparison metadata"));
    for row in deltas {
        let labels = [&row["id"], &row["label"], &row["unit"]]
            .map(|value| value.as_str().expect("comparison label"));
        let numbers = [&row["reference"], &row["current"], &row["delta"]].map(|value| {
            let value = value.as_f64().expect("comparison measurement");
            format!("{:.6}", if value.abs() < 0.0000005 { 0. } else { value })
        });
        write_csv_row(
            &mut csv,
            metadata
                .into_iter()
                .chain([anchor])
                .chain(labels)
                .map(str::to_owned)
                .chain(numbers),
        );
    }
    csv
}

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let fields = payload
        .as_object()
        .ok_or_else(|| invalid("/payload", "Expected object"))?;
    if fields
        .keys()
        .any(|key| !["current", "reference", "anchor"].contains(&key.as_str()))
    {
        return Err(invalid("/payload", "Usa solo current, reference e anchor."));
    }
    let current_document = fields
        .get("current")
        .ok_or_else(|| invalid("/payload/current", "Indica il progetto corrente."))?;
    let anchor = fields
        .get("anchor")
        .map_or(Some("bb"), Value::as_str)
        .filter(|anchor| ANCHORS.contains(anchor))
        .ok_or_else(|| {
            invalid(
                "/payload/anchor",
                "Scegli movimento, asse ruota o sommità sterzo.",
            )
        })?;
    let current_rendered = render(current_document, "current", resources)?;
    let current = layer(&current_rendered);
    let current_box = view_box(current["svg"].as_str().expect("generated SVG"));
    let Some(reference_document) = fields.get("reference") else {
        return Ok(json!({"current":current,"view_box":current_box,"reference":null,"deltas":[]}));
    };
    let reference_rendered = render(reference_document, "reference", resources)?;
    let reference = layer(&reference_rendered);
    let point = |model: &Value| -> CoreResult<Point> {
        serde_json::from_value(model["datums_mm"][anchor].clone()).map_err(|_| {
            invalid(
                "/payload/anchor",
                "Riferimento non disponibile per entrambi i progetti.",
            )
        })
    };
    let [ax, az] = point(&current)?;
    let [bx, bz] = point(&reference)?;
    let [dx, dz] = [ax - bx, az - bz];
    let [x, y, w, h] = view_box(reference["svg"].as_str().expect("generated SVG"));
    let bounds @ [left, top, width, height] = union(current_box, [x + dx, y - dz, w, h]);
    let current_svg = nested(&current, [0., 0.]);
    let reference_svg = nested(&reference, [dx, dz]);
    // Keep both models in millimetre coordinates and distinguish the reference
    // by color and lower opacity. No user strings enter the filter or viewBox.
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} {top} {width} {height}" role="img" aria-label="Confronto geometrico"><defs><filter id="reference-color" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="0 0 0 0 .38 0 0 0 0 .23 0 0 0 0 .60 0 0 0 1 0"/></filter></defs><g data-comparison-layer="reference" filter="url(#reference-color)" opacity=".55">{reference_svg}</g><g data-comparison-layer="current">{current_svg}</g></svg>"##
    );
    let deltas = deltas(&current_rendered, &reference_rendered);
    let csv = delta_csv(&current, &reference, anchor, &deltas);
    Ok(json!({
        "view_box":bounds, "current":current, "reference":reference, "anchor":anchor,
        "reference_offset_mm":[dx,dz], "svg":svg, "deltas":deltas, "csv":csv,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Calibration {
    image_size_px: [u32; 2],
    source_points_px: [Point; 2],
    target_points_mm: [Point; 2],
}

pub fn calibration(payload: &Value, _: &Resources) -> CoreResult<Value> {
    let Calibration { image_size_px: [width, height], source_points_px: [p,q], target_points_mm: [a,b] } =
        serde_json::from_value(payload.clone())
            .map_err(|_| invalid("/payload", "Indica dimensioni dell’immagine, due punti in pixel e due coordinate X/Z in millimetri."))?;
    if width == 0
        || height == 0
        || width > 16000
        || height > 16000
        || u64::from(width) * u64::from(height) > 40_000_000
    {
        return Err(invalid(
            "/payload/image_size_px",
            "L’immagine supera il limite di 16.000 pixel per lato o 40 megapixel.",
        ));
    }
    for [x, y] in [p, q] {
        if !(0. ..=f64::from(width)).contains(&x) || !(0. ..=f64::from(height)).contains(&y) {
            return Err(invalid(
                "/payload/source_points_px",
                "I punti devono essere dentro l’immagine.",
            ));
        }
    }
    if a.into_iter()
        .chain(b)
        .any(|coordinate| !(-100_000. ..=100_000.).contains(&coordinate))
    {
        return Err(invalid(
            "/payload/target_points_mm",
            "Le coordinate devono essere entro ±100.000 mm.",
        ));
    }
    let [px, py] = [q[0] - p[0], q[1] - p[1]];
    let [mx, my] = [b[0] - a[0], a[1] - b[1]]; // SVG y points down, model Z points up.
    let square = px * px + py * py;
    if square < 1. {
        return Err(invalid(
            "/payload/source_points_px",
            "Scegli due punti distanti almeno un pixel.",
        ));
    }
    if mx.hypot(my) < 0.001 {
        return Err(invalid(
            "/payload/target_points_mm",
            "Scegli due coordinate distinte.",
        ));
    }
    let cos_scale = (mx * px + my * py) / square;
    let sin_scale = (my * px - mx * py) / square;
    let x = a[0] - cos_scale * p[0] + sin_scale * p[1];
    let y = -a[1] - sin_scale * p[0] - cos_scale * p[1];
    Ok(json!({
        "matrix_svg":[cos_scale,sin_scale,-sin_scale,cos_scale,x,y],
        "scale_mm_per_px":cos_scale.hypot(sin_scale),
        "rotation_svg_deg":sin_scale.atan2(cos_scale).to_degrees(),
    }))
}
