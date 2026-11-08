//! Geometry-aligned drawing layers and two-point photograph calibration.
use super::{
    drawing_language, preview_inner,
    sheet::{document_revision, Language, Style},
};
use bikecraft_core::{documents, write_csv_row, CoreError, CoreResult, Resources};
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

fn render(
    document: &Value,
    name: &str,
    resources: &Resources,
    language: Language,
) -> CoreResult<Value> {
    let mut style = Style::overlay();
    style.language = language;
    preview_inner(document, "side", resources, None, style).map_err(|error| {
        let suffix = error.path.strip_prefix("/payload").unwrap_or(&error.path);
        CoreError::new(
            error.code,
            format!("/payload/{name}{suffix}"),
            format!(
                "{}. {}",
                if name == "current" {
                    language.choose(
                        "Progetto corrente",
                        "Current project",
                        "Aktuelles Projekt",
                        "Proyecto actual",
                        "Projet actuel",
                        "Projeto atual",
                    )
                } else {
                    language.choose(
                        "Riferimento",
                        "Reference project",
                        "Referenzprojekt",
                        "Proyecto de referencia",
                        "Projet de référence",
                        "Projeto de referência",
                    )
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

fn deltas(current: &Value, reference: &Value, language: Language) -> Vec<Value> {
    [
        ("reach", "Reach", "Reach", "Reach", "Reach", "Reach", "Reach", "mm", "/controls/reach"),
        ("stack", "Stack", "Stack", "Stack", "Stack", "Stack", "Stack", "mm", "/controls/stack"),
        ("bb_drop", "BB drop", "BB drop", "Tretlagerabsenkung", "Caída del pedalier", "Abaissement du pédalier", "Descida do pedaleiro", "mm", "/controls/bb_drop"),
        ("chainstay", "Carro diretto", "Direct chainstay length", "Direkte Kettenstrebenlänge", "Longitud directa de la vaina", "Longueur directe de base", "Comprimento direto da escora", "mm", "/controls/chainstay"),
        ("front_center", "Avancentro nel telaio", "Front centre in frame coordinates", "Vorderbaulänge in Rahmenkoordinaten", "Distancia delantera en coordenadas del cuadro", "Longueur avant dans le cadre", "Distância dianteira nas coordenadas do quadro", "mm", "/controls/front_center"),
        ("wheelbase", "Interasse nel telaio", "Wheelbase in frame coordinates", "Radstand in Rahmenkoordinaten", "Distancia entre ejes en coordenadas del cuadro", "Empattement dans le cadre", "Distância entre eixos nas coordenadas do quadro", "mm", "/metrics/wheelbase"),
        ("head_angle", "Angolo sterzo nel telaio", "Frame head angle", "Lenkwinkel im Rahmen", "Ángulo de dirección en el cuadro", "Angle de direction dans le cadre", "Ângulo de direção no quadro", "°", "/effective_geometry/head_angle"),
        ("head_length", "Lunghezza sterzo", "Head tube length", "Steuerrohrlänge", "Longitud del tubo de dirección", "Longueur de la douille de direction", "Comprimento do tubo de direção", "mm", "/controls/head_length"),
        ("trail", "Avancorsa a terra", "Ground trail", "Nachlauf am Boden", "Avance en el suelo", "Chasse au sol", "Avanço no solo", "mm", "/metrics/trail_mm"),
    ].into_iter().filter_map(|(id,it,en,de,es,fr,pt,unit,path)| {
        let label = language.choose(it, en, de, es, fr, pt);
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
        .any(|key| !["current", "reference", "anchor", "language"].contains(&key.as_str()))
    {
        return Err(invalid(
            "/payload",
            "Expected current, reference, anchor and optional language",
        ));
    }
    let language = drawing_language(fields.get("language"))?;
    let current_document = fields.get("current").ok_or_else(|| {
        invalid(
            "/payload/current",
            language.choose(
                "Indica il progetto corrente.",
                "Choose the current project.",
                "Wähle das aktuelle Projekt.",
                "Elegir el proyecto actual.",
                "Choisir le projet actuel.",
                "Escolher o projeto atual.",
            ),
        )
    })?;
    let anchor = fields
        .get("anchor")
        .map_or(Some("bb"), Value::as_str)
        .filter(|anchor| ANCHORS.contains(anchor))
        .ok_or_else(|| {
            invalid(
                "/payload/anchor",
                language.choose("Scegli movimento, asse ruota o sommità sterzo.", "Choose the bottom bracket, a wheel axle or the top of the head tube.", "Wähle Tretlager, eine Laufradachse oder die Steuerrohroberkante.", "Elegir el pedalier, un eje de rueda o la parte superior del tubo de dirección.", "Choisir le pédalier, un axe de roue ou le sommet de la douille de direction.", "Escolher o pedaleiro, um eixo de roda ou o topo do tubo de direção."),
            )
        })?;
    let current_rendered = render(current_document, "current", resources, language)?;
    let current = layer(&current_rendered);
    let current_box = view_box(current["svg"].as_str().expect("generated SVG"));
    let Some(reference_document) = fields.get("reference") else {
        return Ok(
            json!({"current":current,"view_box":current_box,"reference":null,"deltas":[],"evidence_changes":[]}),
        );
    };
    let reference_rendered = render(reference_document, "reference", resources, language)?;
    let reference = layer(&reference_rendered);
    let point = |model: &Value| -> CoreResult<Point> {
        serde_json::from_value(model["datums_mm"][anchor].clone()).map_err(|_| {
            invalid(
                "/payload/anchor",
                language.choose(
                    "Riferimento non disponibile per entrambi i progetti.",
                    "The alignment point must exist in both projects.",
                    "Der Ausrichtungspunkt muss in beiden Projekten vorhanden sein.",
                    "El punto de alineación debe existir en ambos proyectos.",
                    "Le point d’alignement doit exister dans les deux projets.",
                    "O ponto de alinhamento tem de existir nos dois projetos.",
                ),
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
    let label = language.choose(
        "Confronto geometrico",
        "Geometry comparison",
        "Geometrievergleich",
        "Comparación geométrica",
        "Comparaison géométrique",
        "Comparação geométrica",
    );
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} {top} {width} {height}" role="img" aria-label="{label}"><defs><filter id="reference-color" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="0 0 0 0 .38 0 0 0 0 .23 0 0 0 0 .60 0 0 0 1 0"/></filter></defs><g data-comparison-layer="reference" filter="url(#reference-color)" opacity=".55">{reference_svg}</g><g data-comparison-layer="current">{current_svg}</g></svg>"##
    );
    let deltas = deltas(&current_rendered, &reference_rendered, language);
    let csv = delta_csv(&current, &reference, anchor, &deltas);
    let current_document = &current_rendered["document"];
    let reference_document = &reference_rendered["document"];
    let evidence_report = documents::compare(
        reference_document
            .get("frame")
            .unwrap_or(reference_document),
        current_document.get("frame").unwrap_or(current_document),
    )?;
    Ok(json!({
        "view_box":bounds, "current":current, "reference":reference, "anchor":anchor,
        "reference_offset_mm":[dx,dz], "svg":svg, "deltas":deltas, "csv":csv,
        "evidence_changes":evidence_report["evidence_changes"],
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Calibration {
    image_size_px: [u32; 2],
    source_points_px: [Point; 2],
    target_points_mm: [Point; 2],
    #[serde(default)]
    language: Language,
}

pub fn calibration(payload: &Value, _: &Resources) -> CoreResult<Value> {
    let requested_language = drawing_language(payload.get("language"))?;
    let Calibration { image_size_px: [width, height], source_points_px: [p,q], target_points_mm: [a,b], language } =
        serde_json::from_value(payload.clone())
            .map_err(|_| invalid("/payload", requested_language.choose("Indica dimensioni dell’immagine, due punti in pixel e due coordinate X/Z in millimetri.", "Enter the image size, two pixel points and two X/Z coordinates in millimetres.", "Gib Bildgröße, zwei Pixelpunkte und zwei X/Z-Koordinaten in Millimetern ein.", "Introducir el tamaño de imagen, dos puntos en píxeles y dos coordenadas X/Z en milímetros.", "Saisir les dimensions de l’image, deux points en pixels et deux coordonnées X/Z en millimètres.", "Introduzir as dimensões da imagem, dois pontos em píxeis e duas coordenadas X/Z em milímetros.")))?;
    if width == 0
        || height == 0
        || width > 16000
        || height > 16000
        || u64::from(width) * u64::from(height) > 40_000_000
    {
        return Err(invalid(
            "/payload/image_size_px",
            language.choose(
                "L’immagine supera il limite di 16.000 pixel per lato o 40 megapixel.",
                "The image exceeds 16,000 pixels on one side or 40 megapixels.",
                "Das Bild überschreitet 16.000 Pixel pro Seite oder 40 Megapixel.",
                "La imagen supera 16.000 píxeles por lado o 40 megapíxeles.",
                "L’image dépasse 16 000 pixels par côté ou 40 mégapixels.",
                "A imagem excede 16 000 píxeis por lado ou 40 megapíxeis.",
            ),
        ));
    }
    for [x, y] in [p, q] {
        if !(0. ..=f64::from(width)).contains(&x) || !(0. ..=f64::from(height)).contains(&y) {
            return Err(invalid(
                "/payload/source_points_px",
                language.choose(
                    "I punti devono essere dentro l’immagine.",
                    "Both points must be inside the image.",
                    "Beide Punkte müssen im Bild liegen.",
                    "Ambos puntos deben estar dentro de la imagen.",
                    "Les deux points doivent être dans l’image.",
                    "Os dois pontos têm de estar dentro da imagem.",
                ),
            ));
        }
    }
    if a.into_iter()
        .chain(b)
        .any(|coordinate| !(-100_000. ..=100_000.).contains(&coordinate))
    {
        return Err(invalid(
            "/payload/target_points_mm",
            language.choose(
                "Le coordinate devono essere entro ±100.000 mm.",
                "Coordinates must be within ±100,000 mm.",
                "Koordinaten müssen innerhalb von ±100.000 mm liegen.",
                "Las coordenadas deben estar dentro de ±100.000 mm.",
                "Les coordonnées doivent être comprises dans ±100 000 mm.",
                "As coordenadas têm de estar entre ±100 000 mm.",
            ),
        ));
    }
    let [px, py] = [q[0] - p[0], q[1] - p[1]];
    let [mx, my] = [b[0] - a[0], a[1] - b[1]]; // SVG y points down, model Z points up.
    let square = px * px + py * py;
    if square < 1. {
        return Err(invalid(
            "/payload/source_points_px",
            language.choose(
                "Scegli due punti distanti almeno un pixel.",
                "Choose two points at least one pixel apart.",
                "Wähle zwei Punkte mit mindestens einem Pixel Abstand.",
                "Elegir dos puntos separados al menos un píxel.",
                "Choisir deux points distants d’au moins un pixel.",
                "Escolher dois pontos separados por pelo menos um píxel.",
            ),
        ));
    }
    if mx.hypot(my) < 0.001 {
        return Err(invalid(
            "/payload/target_points_mm",
            language.choose(
                "Scegli due coordinate distinte.",
                "Choose two different coordinates.",
                "Wähle zwei unterschiedliche Koordinaten.",
                "Elegir dos coordenadas distintas.",
                "Choisir deux coordonnées distinctes.",
                "Escolher duas coordenadas distintas.",
            ),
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
