//! Reusable, typed snapshots of independent portions of a project.
use crate::{
    annotations, appearance, assembly, documents, geometry, models, parts, CoreError, CoreResult,
    Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Project,
    Geometry,
    Components,
    Dimensions,
    Notes,
    Appearance,
    Rider,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    template_version: u8,
    kind: Kind,
    data: Value,
}

fn kind(value: &Value) -> CoreResult<Kind> {
    serde_json::from_value(value.clone())
        .map_err(|_| CoreError::validation("Tipo di template sconosciuto."))
}

fn normalize(document: &Value) -> CoreResult<Value> {
    if document.get("assembly_version").is_some() {
        assembly::normalize(document)
    } else {
        documents::load_document(document)
    }
}

fn frame(document: &Value) -> &Value {
    document.get("frame").unwrap_or(document)
}

fn frame_mut(document: &mut Value) -> &mut Value {
    if document.get("frame").is_some() {
        &mut document["frame"]
    } else {
        document
    }
}

fn annotation_group(document: &Value, notes: bool) -> impl Iterator<Item = &Value> {
    frame(document)["drawing_annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |row| (row["kind"] == "note") == notes)
}

/// The frame dimensions and their evidence. Only the tubes' pinned copies go
/// along: the component copies belong to the project's bindings.
fn geometry_data(frame: &Value) -> Value {
    let mut frame = frame.clone();
    parts::prune(&mut frame);
    let without_identity = |field: &str| {
        let mut object = frame[field].as_object().unwrap().clone();
        object.remove("name");
        object.remove("source_id");
        object
    };
    json!({"geometry":without_identity("geometry"), "evidence":without_identity("evidence")})
}

/// The component part of an assembly, with the pinned copies its bindings
/// name (`parts_used`), so the template applies without the library.
fn components(document: &Value) -> Map<String, Value> {
    let mut result = document.as_object().unwrap().clone();
    for field in ["assembly_version", "frame", "mass_properties"] {
        result.remove(field);
    }
    let pins = parts::binding_pins(document);
    if !pins.is_empty() {
        result.insert("parts_used".into(), Value::Object(pins));
    }
    result
}

/// Add pinned copies to the frame geometry of `document`. A key already
/// there has the same values (one digest) and keeps its copy.
fn add_pins(document: &mut Value, pins: Map<String, Value>) {
    if pins.is_empty() {
        return;
    }
    let geometry = &mut frame_mut(document)["geometry"];
    if !geometry["parts_used"].is_object() {
        geometry["parts_used"] = json!({});
    }
    let used = geometry["parts_used"].as_object_mut().unwrap();
    for (key, pin) in pins {
        used.entry(key).or_insert(pin);
    }
}

fn require_rider_assembly(document: &Value) -> CoreResult<()> {
    if document.get("assembly_version").is_none() {
        return Err(CoreError::validation(
            "Il template ciclista richiede un assieme.",
        ));
    }
    Ok(())
}

pub fn extract(document: &Value, requested_kind: &Value) -> CoreResult<Value> {
    let kind = kind(requested_kind)?;
    let document = normalize(document)?;
    let data = match kind {
        Kind::Project => document,
        Kind::Geometry => geometry_data(frame(&document)),
        Kind::Components => {
            if document.get("assembly_version").is_none() {
                return Err(CoreError::validation(
                    "Aggiungi componenti al progetto prima di creare questo template.",
                ));
            }
            Value::Object(components(&document))
        }
        Kind::Dimensions | Kind::Notes => Value::Array(
            annotation_group(&document, matches!(kind, Kind::Notes))
                .cloned()
                .collect(),
        ),
        Kind::Appearance => frame(&document)
            .get("appearance")
            .cloned()
            .unwrap_or_else(|| json!({})),
        Kind::Rider => {
            require_rider_assembly(&document)?;
            document["rider"].clone()
        }
    };
    Ok(json!({"template":{"template_version":1,"kind":kind,"data":data}}))
}

fn apply_geometry(document: &mut Value, data: &Value) -> CoreResult<()> {
    // The component bindings stay: keep the pinned copies they name.
    let kept = parts::binding_pins(document);
    let section = frame_mut(document);
    let fields = data
        .as_object()
        .ok_or_else(|| CoreError::validation("Template geometria non valido."))?;
    let before = section["geometry"].clone();
    let mut candidate = section.clone();
    for key in ["geometry", "evidence"] {
        let mut group = fields
            .get(key)
            .ok_or_else(|| {
                CoreError::new(
                    "template_missing_field",
                    format!("/payload/template/data/{key}"),
                    format!("The geometry template is missing the {key} field."),
                )
            })?
            .as_object()
            .cloned()
            .ok_or_else(|| CoreError::validation("Template geometria non valido."))?;
        if group.contains_key("name") || group.contains_key("source_id") {
            return Err(CoreError::validation(
                "Un template geometria conserva l’identità del progetto.",
            ));
        }
        for identity in ["name", "source_id"] {
            if let Some(value) = section[key].get(identity) {
                group.insert(identity.to_owned(), value.clone());
            }
        }
        candidate[key] = Value::Object(group);
    }
    if fields.len() != 2 {
        return Err(CoreError::validation("Template geometria non valido."));
    }
    candidate = documents::load_document(&candidate)?;
    let after = &candidate["geometry"];
    let supplied = fields["geometry"].as_object().unwrap();
    let mut required = after
        .as_object()
        .unwrap()
        .keys()
        .filter(|key| !matches!(key.as_str(), "name" | "source_id"));
    if !required.all(|key| supplied.contains_key(key)) {
        return Err(CoreError::validation(
            "Il template deve contenere tutte le quote del telaio.",
        ));
    }
    // Neither pinned copies nor tube materials are dimensions: a tube's code
    // already names its digest, and materials change under a frame lock.
    let dimensions = |geometry: &Value| {
        let mut geometry = geometry.clone();
        let fields = geometry.as_object_mut().unwrap();
        fields.remove("parts_used");
        fields.remove("member_materials");
        geometry
    };
    let constraints = &section["constraints"];
    if (constraints["frame_locked"] == true && dimensions(&before) != dimensions(after))
        || constraints["locked_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|key| {
                let key = key.as_str().unwrap();
                before[key] != after[key]
            })
    {
        return Err(CoreError::validation(
            "La geometria del template modifica quote bloccate.",
        ));
    }
    *section = candidate;
    add_pins(document, kept);
    parts::prune(document);
    Ok(())
}

pub fn apply(document: &Value, template: &Value, resources: &Resources) -> CoreResult<Value> {
    let template: Template = serde_json::from_value(template.clone())
        .map_err(|_| CoreError::validation("File template BikeCraft non valido."))?;
    if template.template_version != 1 {
        return Err(CoreError::validation(
            "Versione del template non supportata.",
        ));
    }
    let mut document = normalize(document)?;
    match template.kind {
        Kind::Project => {
            if template.data.get("schema_version").is_none()
                && template.data.get("assembly_version").is_none()
            {
                return Err(CoreError::validation(
                    "Il template deve contenere un progetto versionato.",
                ));
            }
            document = normalize(&template.data)?;
        }
        Kind::Geometry => apply_geometry(&mut document, &template.data)?,
        Kind::Components => {
            let fields = template
                .data
                .as_object()
                .filter(|data| {
                    data.contains_key("wheels")
                        && !["assembly_version", "frame", "mass_properties"]
                            .iter()
                            .any(|key| data.contains_key(*key))
                })
                .ok_or_else(|| CoreError::validation("Template componenti non valido."))?;
            let mut candidate = fields.clone();
            let pins = match candidate.remove("parts_used") {
                Some(Value::Object(pins)) => pins,
                None => Map::new(),
                Some(_) => return Err(CoreError::validation("Template componenti non valido.")),
            };
            candidate.insert("assembly_version".into(), json!(1));
            candidate.insert("frame".into(), frame(&document).clone());
            candidate.insert(
                "mass_properties".into(),
                document["mass_properties"].clone(),
            );
            let mut candidate = Value::Object(candidate);
            add_pins(&mut candidate, pins);
            document = assembly::normalize(&candidate)?;
            parts::prune(&mut document);
        }
        Kind::Appearance => return appearance::apply(&document, &template.data),
        Kind::Rider => {
            require_rider_assembly(&document)?;
            return Ok(json!({"document":assembly::set_rider(&document, &template.data)?}));
        }
        Kind::Dimensions | Kind::Notes => {
            let notes = matches!(template.kind, Kind::Notes);
            let rows = template
                .data
                .as_array()
                .filter(|rows| rows.iter().all(|row| (row["kind"] == "note") == notes))
                .ok_or_else(|| {
                    CoreError::validation("Il template contiene annotazioni di un altro tipo.")
                })?;
            let combined = annotation_group(&document, !notes)
                .chain(rows)
                .cloned()
                .collect();
            return annotations::apply(&document, &Value::Array(combined));
        }
    }
    // Geometry or component changes can introduce incompatibilities that are not
    // caught by document normalization. Reject before publishing any update.
    if document.get("assembly_version").is_some() {
        assembly::solve(&document, resources)?;
    } else {
        geometry::solve(&models::frame_spec(&document["geometry"])?, resources)?;
    }
    Ok(json!({"document":document}))
}
