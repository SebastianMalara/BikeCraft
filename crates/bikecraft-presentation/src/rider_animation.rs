//! Render a full pedal revolution from the rider solver with a single side camera.
use super::{comparison::union, drawing_language, sheet::document_revision, Language};
use bikecraft_core::{assembly, documents, rider_study, CoreError, CoreResult, Resources};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fmt::Write;

type Point = [f64; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    document: Value,
    configuration: Option<Value>,
    phase_deg: Option<f64>,
    #[serde(default = "default_frames")]
    frame_count: u16,
    language: Option<Value>,
}

fn default_frames() -> u16 {
    36
}

fn point(value: &Value) -> Point {
    [value[0].as_f64().unwrap(), -value[1].as_f64().unwrap()]
}

#[derive(Default)]
struct Layer {
    svg: String,
    bounds: Option<[f64; 4]>,
}

impl Layer {
    fn include(&mut self, bounds: [f64; 4]) {
        self.bounds = Some(self.bounds.map_or(bounds, |current| union(current, bounds)));
    }

    fn line(&mut self, style: &str, points: impl IntoIterator<Item = Point>) {
        write!(self.svg, r#"<polyline class="{style}" points=""#).unwrap();
        for [x, y] in points {
            self.include([x, y, 0., 0.]);
            write!(self.svg, "{x:.3},{y:.3} ").unwrap();
        }
        self.svg.push_str("\"/>");
    }

    fn circle(&mut self, style: &str, [x, y]: Point, radius: f64) {
        self.include([x - radius, y - radius, 2. * radius, 2. * radius]);
        write!(
            self.svg,
            r#"<circle class="{style}" cx="{x:.3}" cy="{y:.3}" r="{radius:.3}"/>"#
        )
        .unwrap();
    }
}

fn fixed(report: &Value) -> Layer {
    let mut layer = Layer::default();
    let bike = &report["bicycle"];
    for wheel in bike["wheels"].as_array().unwrap() {
        layer.circle(
            "bike",
            point(&wheel["center_xz_mm"]),
            wheel["radius_mm"].as_f64().unwrap(),
        );
    }
    for path in bike["paths_xz_mm"].as_array().unwrap() {
        layer.line("bike", path.as_array().unwrap().iter().map(point));
    }
    let pose = &report["pose"];
    let contacts = &report["contacts"];
    let hip = point(&pose["hip_xz_mm"]);
    let shoulder = point(&pose["shoulder_xz_mm"]);
    let hand = point(&contacts["hand_xz_mm"]);
    layer.line("body", [hip, shoulder]);
    if !pose["arm"]["joint_xz_mm"].is_null() {
        layer.line("body", [shoulder, point(&pose["arm"]["joint_xz_mm"]), hand]);
    }
    for datum in [hip, shoulder, hand, point(&contacts["saddle_xz_mm"])] {
        layer.circle("datum", datum, 9.);
    }
    layer
}

fn legs(frame: &Value, hip: Point) -> Layer {
    let mut layer = Layer::default();
    for side in ["left", "right"] {
        let leg = &frame[side];
        layer.line("bike", [[0., 0.], point(&leg["pedal_axis_xz_mm"])]);
        if !leg["knee"]["joint_xz_mm"].is_null() {
            layer.line(
                side,
                [
                    hip,
                    point(&leg["knee"]["joint_xz_mm"]),
                    point(&leg["ankle_xz_mm"]),
                ],
            );
        }
        layer.line(side, [point(&leg["heel_xz_mm"]), point(&leg["toe_xz_mm"])]);
        layer.circle("datum", point(&leg["pedal_contact_xz_mm"]), 9.);
    }
    layer
}

const STYLE: &str = r#"<style>
polyline { fill:none; stroke-width:12; stroke-linecap:round; stroke-linejoin:round }
.bike { fill:none; stroke:#71877c; stroke-width:7 }
.body,.right { stroke:#235b45 }
.left { stroke:#9d4929; stroke-dasharray:16 12 }
.datum { fill:#f8fbf7; stroke:#244c38; stroke-width:6 }
</style>"#;

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let request: Request = serde_json::from_value(payload.clone()).map_err(|_| {
        CoreError::validation("Indica progetto, fase e impostazioni della pedalata.")
    })?;
    let selected_language = drawing_language(request.language.as_ref())?;
    let english = matches!(selected_language, Language::En);
    if !(2..=48).contains(&request.frame_count) {
        return Err(CoreError::new(
            "validation_error",
            "/payload/frame_count",
            selected_language.choose(
                "Scegli da 2 a 48 fotogrammi.",
                "Choose 2 to 48 frames.",
                "Wähle 2 bis 48 Einzelbilder.",
                "Elegir entre 2 y 48 fotogramas.",
                "Choisir de 2 à 48 images.",
                "Escolher entre 2 e 48 fotogramas.",
            ),
        ));
    }
    let document = if request.document.get("assembly_version").is_some() {
        assembly::normalize(&request.document)?
    } else {
        documents::load_document(&request.document)?
    };
    let phase = request.phase_deg.map(|phase| json!(phase));
    let report = rider_study(
        &document,
        request.configuration.as_ref(),
        phase.as_ref(),
        Some(request.frame_count),
        resources,
    )?;
    if report["status"] != "ready" {
        return Err(CoreError::geometry(selected_language.choose(
            "Monta sella, cockpit e trasmissione per esportare la pedalata.",
            "Add seating, cockpit and drivetrain to export the pedal stroke.",
            "Füge Sattel, Cockpit und Antrieb hinzu, um die Tretbewegung zu exportieren.",
            "Añadir sillín, cockpit y transmisión para exportar el pedaleo.",
            "Ajouter selle, poste de pilotage et transmission pour exporter le pédalage.",
            "Adicionar selim, guiador e transmissão para exportar a pedalada.",
        )));
    }
    let fixed = fixed(&report);
    let hip = point(&report["pose"]["hip_xz_mm"]);
    let poses = report["cycle"]["frames"].as_array().unwrap();
    let mut bounds = fixed.bounds.unwrap();
    let stations: Vec<_> = poses
        .iter()
        .map(|frame| {
            let layer = legs(frame, hip);
            bounds = union(bounds, layer.bounds.unwrap());
            layer.svg
        })
        .collect();
    let [x, y, width, height] = bounds;
    let camera @ [x, y, width, height] = [x - 35., y - 68., width + 70., height + 103.];
    let (title, crank) = match selected_language {
        Language::It => ("Postura e pedalata", "Pedivella destra"),
        Language::En => ("Rider posture and pedal stroke", "Right crank"),
        Language::De => ("Fahrerhaltung und Tretbewegung", "Rechte Kurbel"),
        Language::Es => ("Postura del ciclista y pedaleo", "Biela derecha"),
        Language::Fr => ("Posture du cycliste et pédalage", "Manivelle droite"),
        Language::Pt => (
            "Postura do ciclista e pedalada",
            "Braço direito do pedaleiro",
        ),
    };
    let frames: Vec<_> = poses.iter().zip(stations).map(|(pose, moving)| {
        let phase = pose["phase_deg"].as_f64().unwrap();
        let phase = (phase * 10.).round().rem_euclid(3600.) / 10.;
        let phase = format!("{phase:.1}");
        let phase = if !english && request.language.is_some() {
            phase.replace('.', ",")
        } else {
            phase
        };
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x:.3} {y:.3} {width:.3} {height:.3}"><title>{title}</title>{STYLE}<rect x="{x:.3}" y="{y:.3}" width="{width:.3}" height="{height:.3}" fill="#eef3ed"/><text x="{:.3}" y="{:.3}" font-family="system-ui" font-size="25" fill="#244c38">{crank} · {phase}°</text>{}{moving}</svg>"##, x + 24., y + 37., fixed.svg)
    }).collect();
    let samples: Vec<_> = poses
        .iter()
        .map(|pose| {
            json!({
                "phase_deg":pose["phase_deg"],
                "right_pedal_axis_xz_mm":pose["right"]["pedal_axis_xz_mm"],
                "left_pedal_axis_xz_mm":pose["left"]["pedal_axis_xz_mm"],
                "right_knee_deg":pose["right"]["knee"]["angle_deg"],
                "left_knee_deg":pose["left"]["knee"]["angle_deg"],
            })
        })
        .collect();
    Ok(
        json!({"revision":document_revision(&document),"camera":"side_xz","view_box":camera,
        "direction":report["cycle"]["direction"],"configuration":report["configuration"],
        "frames":frames,"samples":samples}),
    )
}
