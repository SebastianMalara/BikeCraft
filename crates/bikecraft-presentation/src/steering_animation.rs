//! Render sampled steering poses with one orthographic plan camera.
use super::{
    comparison::union, convex_hull, drawing_language, p, sheet::document_revision, Language,
};
use bikecraft_core::{
    assembly, documents, solve_steering_document, steering_pose, CoreError, CoreResult, Resources,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fmt::Write;

#[derive(Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
enum Analysis {
    #[default]
    Front,
    Toe,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    document: Value,
    from_deg: f64,
    to_deg: f64,
    #[serde(default = "default_frames")]
    frame_count: usize,
    #[serde(default)]
    analysis: Analysis,
    language: Option<Value>,
}

fn default_frames() -> usize {
    12
}

fn invalid(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", path, message)
}

fn scene(pose: &Value, front: bool) -> (String, [f64; 4]) {
    let shapes = if front {
        &pose["front_vertices_mm"]
    } else {
        &pose["shoe_vertices_mm"]
    };
    let mut markup = String::new();
    let mut points = Vec::new();
    let outline = |vertices: &Value| {
        convex_hull(
            vertices
                .as_array()
                .expect("pose vertices")
                .iter()
                .map(|point| {
                    let [x, y, _] = p(point);
                    (x, -y)
                })
                .collect(),
        )
    };
    let parts = std::iter::once(("tire", &pose["tire_vertices_mm"])).chain(
        shapes
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, vertices)| (name.as_str(), vertices)),
    );
    for (name, vertices) in parts {
        let outline = outline(vertices);
        if outline.is_empty() {
            continue;
        }
        let (fill, stroke) = match name {
            "tire" => ("#c6d9cc", "#2c654a"),
            "down_tube" => ("#dadfdf", "#505d5d"),
            "crown" => ("#bed6ea", "#305779"),
            _ => ("#ebd5ac", "#815b2b"),
        };
        write!(
            markup,
            r#"<polygon fill="{fill}" stroke="{stroke}" stroke-width="2" points=""#
        )
        .unwrap();
        for (x, y) in &outline {
            write!(markup, "{x:.3},{y:.3} ").unwrap();
        }
        markup.push_str("\"/>");
        points.extend(outline);
    }
    let [ax, ay, _] = p(&pose["front_axle_mm"]);
    let [cx, cy, _] = p(&pose["fork_crown_mm"]);
    points.extend([(ax, -ay), (cx, -cy)]);
    write!(markup, r##"<line x1="{cx:.3}" y1="{:.3}" x2="{ax:.3}" y2="{:.3}" stroke="#456052" stroke-width="3"/>"##, -cy,-ay).unwrap();
    let rows = if front {
        &pose["front_clearances"]
    } else {
        &pose["feet"]
    };
    for row in rows.as_object().into_iter().flatten().map(|(_, row)| row) {
        let [x, y, _] = p(&row["witness_mm"]);
        points.push((x, -y));
        write!(markup,r##"<circle cx="{x:.3}" cy="{:.3}" r="4" fill="#783a2e" stroke="white" stroke-width="1"/>"##,-y).unwrap();
    }
    let (mut left, mut top, mut right, mut bottom) = (ax, -ay, ax, -ay);
    for (x, y) in points {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    (
        markup,
        [
            left - 24.,
            top - 56.,
            right - left + 48.,
            bottom - top + 80.,
        ],
    )
}

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let Request {
        document,
        from_deg,
        to_deg,
        frame_count,
        analysis,
        language,
    } = serde_json::from_value(payload.clone()).map_err(|_| {
        invalid(
            "/payload",
            "Indica il progetto, gli angoli dello sterzo e le impostazioni della sequenza.",
        )
    })?;
    let selected_language = drawing_language(language.as_ref())?;
    let english = matches!(selected_language, Language::En);
    if !(2..=48).contains(&frame_count) {
        return Err(invalid(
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
    let front = matches!(analysis, Analysis::Front);
    let limit = if front { 110. } else { 70. };
    for (value, path) in [(from_deg, "/payload/from_deg"), (to_deg, "/payload/to_deg")] {
        if !(-limit..=limit).contains(&value) {
            return Err(invalid(
                path,
                match selected_language {
                    Language::It => format!("Scegli un angolo da −{limit}° a +{limit}°."),
                    Language::En => format!("Choose an angle from −{limit}° to +{limit}°."),
                    Language::De => format!("Wähle einen Winkel von −{limit}° bis +{limit}°."),
                    Language::Es => format!("Elegir un ángulo de −{limit}° a +{limit}°."),
                    Language::Fr => format!("Choisir un angle de −{limit}° à +{limit}°."),
                    Language::Pt => format!("Escolher um ângulo de −{limit}° a +{limit}°."),
                },
            ));
        }
    }
    if from_deg == to_deg {
        return Err(invalid(
            "/payload/to_deg",
            selected_language.choose(
                "Scegli due angoli distinti.",
                "Choose two distinct angles.",
                "Wähle zwei unterschiedliche Winkel.",
                "Elegir dos ángulos distintos.",
                "Choisir deux angles distincts.",
                "Escolher dois ângulos distintos.",
            ),
        ));
    }
    let normalized = if document.get("assembly_version").is_some() {
        assembly::normalize(&document)?
    } else {
        documents::load_document(&document)?
    };
    let solved = solve_steering_document(&normalized, resources)?;
    let mut bounds = None;
    let mut stations = Vec::with_capacity(frame_count);
    let mut samples = Vec::with_capacity(frame_count);
    let row_key = if front { "front_clearances" } else { "feet" };
    for index in 0..frame_count {
        let progress = index as f64 / (frame_count - 1) as f64;
        let angle = if index + 1 == frame_count {
            to_deg
        } else {
            from_deg + (to_deg - from_deg) * progress
        };
        let pose = steering_pose(&solved, angle, front)?;
        let (body, frame_box) = scene(&pose, front);
        bounds = Some(bounds.map_or(frame_box, |previous| union(previous, frame_box)));
        stations.push((angle, body));
        samples.push(
            json!({"angle_deg":angle,"front_axle_mm":pose["front_axle_mm"],
            "clearances":pose[row_key]}),
        );
    }
    let camera @ [x, y, w, h] = bounds.expect("at least two frames");
    let title_x = x + 15.;
    let title_y = y + 27.;
    let (title, label) = match selected_language {
        Language::It => ("Pianta dello sterzo", "Sterzo"),
        Language::En => ("Steering plan view", "Steering"),
        Language::De => ("Lenkung in Draufsicht", "Lenkung"),
        Language::Es => ("Dirección en planta", "Dirección"),
        Language::Fr => ("Direction en vue de dessus", "Direction"),
        Language::Pt => ("Direção em vista superior", "Direção"),
    };
    let frames: Vec<_> = stations.into_iter().map(|(angle,body)| {
        let angle_text = format!("{angle:.1}");
        let angle_text = if !english && language.is_some() {
            angle_text.replace('.', ",")
        } else {
            angle_text
        };
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x:.3} {y:.3} {w:.3} {h:.3}"><title>{title}</title><text x="{title_x:.3}" y="{title_y:.3}" font-family="system-ui" font-size="20" fill="#254938">{label} {angle_text}°</text>{body}</svg>"##)
    }).collect();
    Ok(
        json!({"revision":document_revision(&normalized),"camera":"plan_xy","view_box":camera,
        "analysis":if front {"front"} else {"toe"},"frames":frames,"samples":samples}),
    )
}
