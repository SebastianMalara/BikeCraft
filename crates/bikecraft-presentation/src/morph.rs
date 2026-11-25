//! Solve a sequence of compatible frames in one metric viewport.
use super::{
    comparison::{nested, union, view_box},
    drawing_language, preview_inner,
    sheet::{document_revision, Language, Style},
    solve_drawing,
};
use bikecraft_core::{CoreError, CoreResult, Resources};
use serde::Deserialize;
use serde_json::{json, Value};

const CONTINUOUS: &[&str] = &[
    "reach",
    "stack",
    "head_angle",
    "head_length",
    "seat_angle",
    "seat_length",
    "chainstay",
    "bb_drop",
    "rear_old",
    "bb_width",
    "bb_od",
    "bb_bore",
    "head_od",
    "head_upper_od",
    "head_id",
    "seat_od",
    "seat_wall",
    "seat_bend_height",
    "seat_bend_offset",
    "seat_joint_inset",
    "top_joint_inset",
    "down_joint_inset",
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
    "front_bsd",
    "front_tire_height",
    "rear_bsd",
    "rear_tire_height",
    "rear_tire_width",
];

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Alignment {
    #[default]
    Bb,
    RearWheel,
    Center,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    from: Value,
    to: Value,
    #[serde(default = "default_frames")]
    frame_count: usize,
    #[serde(default)]
    alignment: Alignment,
    #[serde(default)]
    language: Language,
}

fn default_frames() -> usize {
    12
}

fn invalid(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", path, message)
}

fn incompatible(field: &str, language: Language) -> CoreError {
    CoreError::new(
        "morph_incompatible",
        "/payload/to",
        format!(
            "{} {field}.",
            language.choose(
                "I progetti devono condividere la configurazione di",
                "Both projects must use the same configuration for",
                "Beide Projekte müssen dieselbe Konfiguration verwenden für",
                "Ambos proyectos deben usar la misma configuración para",
                "Les deux projets doivent partager la même configuration pour",
                "Os dois projetos têm de usar a mesma configuração para"
            )
        ),
    )
}

fn geometry(doc: &Value, assembly: bool) -> &Value {
    if assembly {
        &doc["frame"]["geometry"]
    } else {
        &doc["geometry"]
    }
}

fn compatible(from: &Value, to: &Value, assembly: bool, language: Language) -> CoreResult<()> {
    if from.get("assembly_version").is_some() != to.get("assembly_version").is_some() {
        return Err(incompatible(
            language.choose(
                "telaio o assieme",
                "frame or assembly",
                "Rahmen oder Baugruppe",
                "cuadro o conjunto",
                "cadre ou assemblage",
                "quadro ou conjunto",
            ),
            language,
        ));
    }
    if assembly {
        let mut left = from.as_object().expect("normalized assembly").clone();
        let mut right = to.as_object().expect("normalized assembly").clone();
        for key in ["frame", "component_presets"] {
            left.shift_remove(key);
            right.shift_remove(key);
        }
        if left != right {
            return Err(incompatible(
                language.choose(
                    "componenti montati",
                    "fitted components",
                    "montierte Bauteile",
                    "componentes montados",
                    "composants montés",
                    "componentes montados",
                ),
                language,
            ));
        }
    }
    let a = geometry(from, assembly)
        .as_object()
        .expect("normalized geometry");
    let b = geometry(to, assembly)
        .as_object()
        .expect("normalized geometry");
    for key in a.keys().chain(b.keys()) {
        let x = a.get(key);
        let y = b.get(key);
        if ["name", "source_id"].contains(&key.as_str()) || x == y {
            continue;
        }
        if CONTINUOUS.contains(&key.as_str()) {
            let defaultable = ["seat_joint_inset", "head_upper_od"].contains(&key.as_str());
            if (x.is_some_and(Value::is_number) || (defaultable && x.is_none()))
                && (y.is_some_and(Value::is_number) || (defaultable && y.is_none()))
            {
                continue;
            }
        }
        return Err(incompatible(key, language));
    }
    Ok(())
}

fn interpolate(from: &Value, to: &Value, assembly: bool, progress: f64) -> Value {
    let a = geometry(from, assembly);
    let b = geometry(to, assembly);
    let mut document = from.clone();
    let geometry = if assembly {
        &mut document["frame"]["geometry"]
    } else {
        &mut document["geometry"]
    };
    for key in CONTINUOUS {
        match (a[*key].as_f64(), b[*key].as_f64()) {
            (Some(x), Some(y)) if x != y => geometry[*key] = json!(x + (y - x) * progress),
            (x, y) if *key == "head_upper_od" && (x.is_some() || y.is_some()) => {
                let lower_a = a["head_od"].as_f64().unwrap();
                let lower_b = b["head_od"].as_f64().unwrap();
                let x = x.unwrap_or(lower_a);
                geometry[*key] = json!(x + (y.unwrap_or(lower_b) - x) * progress);
            }
            (x, y) if *key == "seat_joint_inset" && x != y => {
                let default = bikecraft_core::models::FrameSpec::default().seat_joint_inset;
                let x = x.unwrap_or(default);
                geometry[*key] = json!(x + (y.unwrap_or(default) - x) * progress);
            }
            _ => {}
        }
    }
    document
}

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let requested_language = drawing_language(payload.get("language"))?;
    let Request {
        from,
        to,
        frame_count,
        alignment,
        language,
    } = serde_json::from_value(payload.clone()).map_err(|_| {
        invalid(
            "/payload",
            requested_language.choose(
                "Indica i due progetti e le impostazioni del morph.",
                "Choose the two projects and morph settings.",
                "Wähle die beiden Projekte und die Morph-Einstellungen.",
                "Elegir los dos proyectos y los ajustes de transición.",
                "Choisir les deux projets et les réglages de transition.",
                "Escolher os dois projetos e as definições da transição.",
            ),
        )
    })?;
    if !(2..=48).contains(&frame_count) {
        return Err(invalid(
            "/payload/frame_count",
            language.choose(
                "Scegli da 2 a 48 fotogrammi.",
                "Choose between 2 and 48 frames.",
                "Wähle 2 bis 48 Einzelbilder.",
                "Elegir entre 2 y 48 fotogramas.",
                "Choisir de 2 à 48 images.",
                "Escolher entre 2 e 48 fotogramas.",
            ),
        ));
    }
    let normalized = |doc: &Value, field: &str| {
        solve_drawing(doc, resources)
            .map(|s| s.doc)
            .map_err(|error| CoreError::new(error.code, format!("/payload/{field}"), error.message))
    };
    let from = normalized(&from, "from")?;
    let to = normalized(&to, "to")?;
    let assembly = from.get("assembly_version").is_some();
    compatible(&from, &to, assembly, language)?;
    let mut style = Style::overlay();
    style.language = language;
    let mut bounds = None;
    let mut rendered = Vec::with_capacity(frame_count);
    let mut samples = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let progress = i as f64 / (frame_count - 1) as f64;
        let intermediate;
        let document = if i == 0 {
            &from
        } else if i + 1 == frame_count {
            &to
        } else {
            intermediate = interpolate(&from, &to, assembly, progress);
            &intermediate
        };
        let drawing = preview_inner(document, "side", resources, None, style).map_err(|error| {
            CoreError::new(
                error.code,
                "/payload",
                format!(
                    "{} {}. {}",
                    language.choose(
                        "Fotogramma",
                        "Frame",
                        "Einzelbild",
                        "Fotograma",
                        "Image",
                        "Fotograma"
                    ),
                    i + 1,
                    error.message
                ),
            )
        })?;
        let [x, y, w, h] = view_box(drawing["svg"].as_str().expect("generated SVG"));
        let dx = match alignment {
            Alignment::Bb => 0.,
            Alignment::Center => -x - w / 2.,
            Alignment::RearWheel => {
                let rear = &drawing["drawing"]["datums"]["rear_axle"];
                let geometry = &drawing["effective_geometry"];
                let radius =
                    super::n(&geometry["rear_bsd"]) / 2. + super::n(&geometry["rear_tire_height"]);
                radius - super::n(&rear[0])
            }
        };
        let current_box = [x + dx, y, w, h];
        bounds = Some(bounds.map_or(current_box, |previous| union(previous, current_box)));
        rendered.push(nested(&drawing, [dx, 0.]));
        samples.push(
            json!({"progress":progress,"reach_mm":drawing["ground_controls"]["reach"],
            "stack_mm":drawing["ground_controls"]["stack"],"bb_drop_mm":drawing["ground_controls"]["bb_drop"]}),
        );
    }
    let bounds @ [x, y, w, h] = bounds.expect("at least two frames");
    let frames: Vec<_> = rendered
        .into_iter()
        .map(|body| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}">{body}</svg>"#
            )
        })
        .collect();
    Ok(json!({
        "from_revision":document_revision(&from),"to_revision":document_revision(&to),
        "view_box":bounds,"frames":frames,"samples":samples,
    }))
}
