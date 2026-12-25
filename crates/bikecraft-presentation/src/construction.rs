//! Stable, selectable construction measurements for one or several projects.
use super::{sheet::document_revision, solve_drawing, SolvedDrawing};
use bikecraft_core::{write_csv_row, CoreError, CoreResult, Resources};
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_DOCUMENTS: usize = 1000;

struct Field {
    id: &'static str,
    label: &'static str,
    unit: &'static str,
    group: &'static str,
    selected: bool,
    read: fn(&SolvedDrawing) -> Option<f64>,
}

macro_rules! field {
    ($id:literal, $label:literal, $unit:literal, $group:literal, $default:literal, $read:expr) => {
        Field {
            id: $id,
            label: $label,
            unit: $unit,
            group: $group,
            selected: $default,
            read: $read,
        }
    };
}

fn ground(s: &SolvedDrawing) -> &Value {
    s.resolved
        .as_ref()
        .map_or(&s.geometry["ground_metrics"], |r| &r["ground"])
}

const FIELDS: &[Field] = &[
    field!("reach_mm", "Reach a terra", "mm", "Telaio", true, |s| {
        ground(s)["reach_mm"].as_f64()
    }),
    field!("stack_mm", "Stack a terra", "mm", "Telaio", true, |s| {
        ground(s)["stack_mm"].as_f64()
    }),
    field!(
        "head_angle_deg",
        "Angolo sterzo nel telaio",
        "°",
        "Telaio",
        true,
        |s| Some(s.spec.head_angle)
    ),
    field!(
        "head_length_mm",
        "Lunghezza sterzo",
        "mm",
        "Telaio",
        true,
        |s| Some(s.spec.head_length)
    ),
    field!(
        "seat_angle_deg",
        "Angolo piantone nominale",
        "°",
        "Telaio",
        false,
        |s| Some(s.spec.seat_angle)
    ),
    field!(
        "seat_length_mm",
        "Lunghezza nominale piantone",
        "mm",
        "Telaio",
        false,
        |s| Some(s.spec.seat_length)
    ),
    field!(
        "effective_top_tube_mm",
        "Orizzontale virtuale a terra",
        "mm",
        "Telaio",
        false,
        |s| {
            let g = ground(s);
            Some(
                g["reach_mm"].as_f64()?
                    + g["stack_mm"].as_f64()?
                        / g["effective_seat_angle_deg"].as_f64()?.to_radians().tan(),
            )
        }
    ),
    field!("bb_drop_mm", "BB drop a terra", "mm", "Telaio", true, |s| {
        ground(s)["bb_drop_mm"].as_f64()
    }),
    field!(
        "bb_width_mm",
        "Larghezza scatola movimento",
        "mm",
        "Telaio",
        false,
        |s| Some(s.spec.bb_width)
    ),
    field!(
        "chainstay_direct_mm",
        "Carro diretto",
        "mm",
        "Telaio",
        true,
        |s| Some(s.spec.chainstay)
    ),
    field!(
        "rear_center_frame_mm",
        "Carro orizzontale nel telaio",
        "mm",
        "Telaio",
        false,
        |s| s.geometry["points"]["rear_axle"][0].as_f64().map(|x| -x)
    ),
    field!(
        "front_center_frame_mm",
        "Avancentro orizzontale nel telaio",
        "mm",
        "Telaio",
        true,
        |s| s.geometry["points"]["front_axle"][0].as_f64()
    ),
    field!(
        "wheelbase_frame_mm",
        "Interasse nel telaio",
        "mm",
        "Telaio",
        false,
        |s| s.geometry["wheelbase_frame_coordinates"].as_f64()
    ),
    field!(
        "rear_old_mm",
        "Battuta posteriore",
        "mm",
        "Telaio",
        false,
        |s| Some(s.spec.rear_old)
    ),
    field!(
        "bb_height_ground_mm",
        "Altezza movimento da terra",
        "mm",
        "Quote a terra",
        false,
        |s| ground(s)["bb_height_mm"].as_f64()
    ),
    field!(
        "standover_ground_mm",
        "Standover da terra",
        "mm",
        "Quote a terra",
        false,
        |s| ground(s)["standover_mm"].as_f64()
    ),
    field!(
        "head_angle_ground_deg",
        "Angolo sterzo a terra",
        "°",
        "Quote a terra",
        false,
        |s| ground(s)["effective_head_angle_deg"].as_f64()
    ),
    field!(
        "trail_ground_mm",
        "Avancorsa a terra",
        "mm",
        "Quote a terra",
        false,
        |s| ground(s)["trail_mm"].as_f64()
    ),
    field!(
        "front_center_ground_mm",
        "Avancentro a terra",
        "mm",
        "Quote a terra",
        false,
        |s| ground(s)["front_center_ground_mm"].as_f64()
    ),
    field!(
        "rear_center_ground_mm",
        "Carro a terra",
        "mm",
        "Quote a terra",
        false,
        |s| ground(s)["rear_center_ground_mm"].as_f64()
    ),
    field!(
        "wheelbase_ground_mm",
        "Interasse a terra",
        "mm",
        "Quote a terra",
        true,
        |s| {
            let g = ground(s);
            Some(g["front_center_ground_mm"].as_f64()? + g["rear_center_ground_mm"].as_f64()?)
        }
    ),
    field!(
        "ground_pitch_deg",
        "Inclinazione del telaio a terra",
        "°",
        "Quote a terra",
        false,
        |s| s.geometry["ground_pitch_deg"].as_f64()
    ),
    field!(
        "fork_length_mm",
        "Lunghezza forcella",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.fork_length)
    ),
    field!(
        "fork_offset_mm",
        "Offset forcella",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.fork_offset)
    ),
    field!(
        "front_bsd_mm",
        "BSD anteriore",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.front_bsd)
    ),
    field!(
        "rear_bsd_mm",
        "BSD posteriore",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.rear_bsd)
    ),
    field!(
        "front_tire_height_mm",
        "Altezza gomma anteriore",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.front_tire_height)
    ),
    field!(
        "rear_tire_height_mm",
        "Altezza gomma posteriore",
        "mm",
        "Forcella e ruote",
        false,
        |s| Some(s.spec.rear_tire_height)
    ),
    field!(
        "rear_tire_width_mm",
        "Larghezza gomma posteriore",
        "mm",
        "Forcella e ruote",
        false,
        |s| s.spec.rear_tire_width
    ),
    field!(
        "chain_stay_tip_cut_mm",
        "Taglio fodero orizzontale a catalogo, punta, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "chain_left", "tip_cut_mm")
    ),
    field!(
        "chain_stay_far_cut_mm",
        "Taglio fodero orizzontale a catalogo, lato movimento, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "chain_left", "far_cut_mm")
    ),
    field!(
        "seat_stay_tip_cut_mm",
        "Taglio fodero verticale a catalogo, punta, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "seat_left", "tip_cut_mm")
    ),
    field!(
        "seat_stay_far_cut_mm",
        "Taglio fodero verticale a catalogo, lato piantone, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "seat_left", "far_cut_mm")
    ),
    // Each side has its own cuts and length when the stays differ (#136/#137).
    field!(
        "chain_stay_drive_tip_cut_mm",
        "Taglio fodero orizzontale a catalogo, punta, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "chain_drive", "tip_cut_mm")
    ),
    field!(
        "chain_stay_drive_far_cut_mm",
        "Taglio fodero orizzontale a catalogo, lato movimento, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "chain_drive", "far_cut_mm")
    ),
    field!(
        "seat_stay_drive_tip_cut_mm",
        "Taglio fodero verticale a catalogo, punta, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "seat_drive", "tip_cut_mm")
    ),
    field!(
        "seat_stay_drive_far_cut_mm",
        "Taglio fodero verticale a catalogo, lato piantone, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| catalog_cut(s, "seat_drive", "far_cut_mm")
    ),
    field!(
        "chain_stay_left_length_mm",
        "Sviluppo fodero orizzontale, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| stay_length(s, "chain_left")
    ),
    field!(
        "chain_stay_drive_length_mm",
        "Sviluppo fodero orizzontale, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| stay_length(s, "chain_drive")
    ),
    field!(
        "seat_stay_left_length_mm",
        "Sviluppo fodero verticale, lato opposto",
        "mm",
        "Telaio",
        false,
        |s| stay_length(s, "seat_left")
    ),
    field!(
        "seat_stay_drive_length_mm",
        "Sviluppo fodero verticale, lato trasmissione",
        "mm",
        "Telaio",
        false,
        |s| stay_length(s, "seat_drive")
    ),
];

// The original four cut columns read the non-drive (left) stay.
fn catalog_cut(s: &SolvedDrawing, role: &str, key: &str) -> Option<f64> {
    s.geometry["rear_triangle"]["stays"][role]["catalog_tube"][key].as_f64()
}

// Developed length of a declared stay; empty without a declared rear triangle.
fn stay_length(s: &SolvedDrawing, role: &str) -> Option<f64> {
    s.geometry["rear_triangle"]["stays"][role]["length_mm"].as_f64()
}

// Coordinate reference of the measures that depend on one (#140).
// "frame": the nominal frame axes, BB at the origin, as the frame is designed.
// "ground": both tyres on a level ground plane at their declared heights; an
// assembly also uses its mounted pose, including sag. The remaining measures
// are intrinsic lengths, widths and sizes, equal in both references.
const FRAME_REFERENCE: &[&str] = &[
    "head_angle_deg",
    "seat_angle_deg",
    "rear_center_frame_mm",
    "front_center_frame_mm",
    "wheelbase_frame_mm",
];
const GROUND_REFERENCE: &[&str] = &[
    "reach_mm",
    "stack_mm",
    "effective_top_tube_mm",
    "bb_drop_mm",
    "bb_height_ground_mm",
    "standover_ground_mm",
    "head_angle_ground_deg",
    "trail_ground_mm",
    "front_center_ground_mm",
    "rear_center_ground_mm",
    "wheelbase_ground_mm",
    "ground_pitch_deg",
];

fn reference(field: &Field) -> Option<&'static str> {
    if FRAME_REFERENCE.contains(&field.id) {
        Some("frame")
    } else if GROUND_REFERENCE.contains(&field.id) {
        Some("ground")
    } else {
        None
    }
}

fn describe(field: &Field) -> Value {
    json!({"id":field.id,"label":field.label,"unit":field.unit,"group":field.group,"default":field.selected,
        "reference":reference(field)})
}

pub fn catalog() -> Value {
    json!({"fields":FIELDS.iter().map(describe).collect::<Vec<_>>(),"max_documents":MAX_DOCUMENTS})
}

fn invalid(path: &str, message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", path, message)
}

fn select(fields: Option<&Value>) -> CoreResult<Vec<&'static Field>> {
    let Some(fields) = fields else {
        return Ok(FIELDS.iter().filter(|field| field.selected).collect());
    };
    let requested = fields
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= FIELDS.len())
        .ok_or_else(|| invalid("/payload/fields", "Scegli almeno una quota di costruzione."))?;
    let mut seen = HashSet::new();
    requested
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = format!("/payload/fields/{index}");
            let field = FIELDS
                .iter()
                .find(|field| value.as_str() == Some(field.id))
                .ok_or_else(|| invalid(&path, "Quota di costruzione sconosciuta."))?;
            if !seen.insert(field.id) {
                return Err(invalid(&path, "Quota di costruzione duplicata."));
            }
            Ok(field)
        })
        .collect()
}

fn decimal(value: f64) -> String {
    let number = format!("{value:.6}");
    let number = number.trim_end_matches('0').trim_end_matches('.');
    if number == "-0" {
        "0".into()
    } else {
        number.into()
    }
}

pub fn from_payload(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let object = payload
        .as_object()
        .ok_or_else(|| invalid("/payload", "Expected object"))?;
    if object
        .keys()
        .any(|key| !["documents", "fields"].contains(&key.as_str()))
    {
        return Err(invalid("/payload", "Usa solo documents e fields."));
    }
    let fields = select(object.get("fields"))?;
    let documents = payload["documents"]
        .as_array()
        .filter(|docs| (1..=MAX_DOCUMENTS).contains(&docs.len()))
        .ok_or_else(|| {
            invalid(
                "/payload/documents",
                format!("Scegli da 1 a {MAX_DOCUMENTS} progetti."),
            )
        })?;
    let mut rows = Vec::with_capacity(documents.len());
    // Existing columns keep their names, order and meaning. Each measure that
    // depends on a coordinate reference gains a trailing `<id>_reference`
    // column, so the file states its basis without Studio (#140).
    let references: Vec<_> = fields
        .iter()
        .filter_map(|field| reference(field).map(|basis| (field.id, basis)))
        .collect();
    let mut csv = format!(
        "project,revision,{}\r\n",
        fields
            .iter()
            .map(|field| field.id.to_owned())
            .chain(references.iter().map(|(id, _)| format!("{id}_reference")))
            .collect::<Vec<_>>()
            .join(",")
    );
    for (index, document) in documents.iter().enumerate() {
        let solved = solve_drawing(document, resources).map_err(|error| {
            let path = error.path.strip_prefix("/payload").unwrap_or(&error.path);
            let path = if path.starts_with('/') { path } else { "" };
            CoreError::new(
                error.code,
                format!("/payload/documents/{index}{path}"),
                format!("Progetto {}. {}", index + 1, error.message),
            )
        })?;
        let revision = document_revision(&solved.doc);
        let values: Vec<_> = fields
            .iter()
            .map(|field| {
                (field.read)(&solved)
                    .filter(|value| value.is_finite())
                    .map(decimal)
            })
            .collect();
        write_csv_row(
            &mut csv,
            [solved.spec.name.clone(), revision.clone()]
                .into_iter()
                .chain(values.iter().map(|value| value.clone().unwrap_or_default()))
                .chain(references.iter().map(|(_, basis)| (*basis).to_owned())),
        );
        let numbers: Vec<_> = values
            .iter()
            .map(|value| value.as_ref().and_then(|v| v.parse::<f64>().ok()))
            .collect();
        rows.push(json!({"project":solved.spec.name,"revision":revision,"values":numbers}));
    }
    let fields: Vec<_> = fields.into_iter().map(describe).collect();
    Ok(
        json!({"filename":"construction-dimensions.csv","content_type":"text/csv","fields":fields,"rows":rows,"csv":csv}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_measure_has_a_known_reference_or_none() {
        for id in FRAME_REFERENCE.iter().chain(GROUND_REFERENCE) {
            assert!(FIELDS.iter().any(|field| field.id == *id), "{id}");
        }
        for field in FIELDS {
            let basis = reference(field);
            if field.id.contains("_ground_") || field.id.starts_with("ground_") {
                assert_eq!(basis, Some("ground"), "{}", field.id);
            }
            if field.id.contains("_frame_") {
                assert_eq!(basis, Some("frame"), "{}", field.id);
            }
            if field.group == "Quote a terra" {
                assert_eq!(basis, Some("ground"), "{}", field.id);
            }
            assert_eq!(describe(field)["reference"], json!(basis));
        }
        assert_eq!(reference(&FIELDS[0]), Some("ground"));
    }
}
