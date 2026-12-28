//! Shared special-frame catalog and atomic replacement of a frame project.
pub use crate::front_cargo::configuration as cargo_configuration;
use crate::{documents, geometry, models, projects, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

pub fn catalog() -> Value {
    serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/special_frames.json"
    ))
    .expect("packaged special-frame catalog")
}
fn error(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload", message)
}
fn definition(family: &str, variant: &str) -> CoreResult<(Value, Value)> {
    let data = catalog();
    let f = data["families"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == family)
        .ok_or_else(|| error("Unknown special frame family"))?
        .clone();
    if f["apply"] != true {
        return Err(error(
            "This family is study-only; it cannot be applied as a complete frame preset",
        ));
    }
    if !f["variants"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == variant)
    {
        return Err(error("Unknown special frame variant"));
    }
    let mut v = data["variants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == variant)
        .unwrap()
        .clone();
    if let Some(over) = f["topology_overrides"].get(variant) {
        v["topology"] = over.clone();
    }
    Ok((f, v))
}
pub fn marker(value: &Value) -> CoreResult<Value> {
    let object = value
        .as_object()
        .ok_or_else(|| error("Invalid special frame declaration"))?;
    if object.len() != 3
        || !object.contains_key("configuration")
        || !value["configuration"].is_object()
    {
        return Err(error("Invalid special frame declaration"));
    }
    let family = value["family"]
        .as_str()
        .ok_or_else(|| error("Invalid special frame family"))?;
    let variant = value["variant"]
        .as_str()
        .ok_or_else(|| error("Invalid special frame variant"))?;
    definition(family, variant)?;
    if family == "longtail" {
        return Err(error(
            "Longtail configuration belongs to its material frame geometry",
        ));
    }
    if family == "wheel_deck" {
        return Err(error(
            "Over-wheel cargo belongs to its material frame geometry",
        ));
    }
    Ok(value.clone())
}
pub fn bare(document: &Value) -> Value {
    let mut base = document.clone();
    if let Some(object) = base.as_object_mut() {
        object.remove("special_frame");
    }
    base
}
pub fn resolve(document: &Value, resources: &Resources) -> CoreResult<Value> {
    let doc = documents::load_document(document)?;
    if let Some(variant) = doc["geometry"].get("tandem_variant") {
        let spec = models::frame_spec(&doc["geometry"])?;
        return Ok(
            json!({"family":"tandem","variant":variant,"geometry":geometry::solve(&spec,resources)?}),
        );
    }
    if let Some(cargo) = doc["geometry"].get("front_cargo") {
        let spec = models::frame_spec(&doc["geometry"])?;
        return Ok(
            json!({"family":cargo["family"],"variant":cargo["variant"],"geometry":geometry::solve(&spec,resources)?}),
        );
    }
    if doc["geometry"]["longtail"].is_object() {
        let spec = models::frame_spec(&doc["geometry"])?;
        let front = spec.topology.as_ref();
        let variant = if front.is_some_and(|t| t.omit_down_tube) {
            "branched"
        } else if doc["geometry"]["topology"]["extra_tubes"]
            .as_array()
            .is_some_and(|t| {
                t.iter().any(|m| {
                    m["id"]
                        .as_str()
                        .is_some_and(|id| id.starts_with("longherone-"))
                })
            })
        {
            "mixte"
        } else if front.is_some_and(|t| t.omit_top_tube || t.step_through.is_some()) {
            "step-through"
        } else {
            "diamond"
        };
        let geometry = crate::longtail::study(
            &json!({"document":doc,"configuration":doc["geometry"]["longtail"]}),
            resources,
        )?;
        return Ok(
            json!({"family":"longtail","variant":variant,"configuration":doc["geometry"]["longtail"],"geometry":geometry,"base_geometry":geometry::solve(&spec,resources)?}),
        );
    }
    let m = marker(&doc["special_frame"])?;
    let base = bare(&doc);
    let (family, variant) = (
        m["family"].as_str().unwrap(),
        m["variant"].as_str().unwrap(),
    );
    let (_, v) = definition(family, variant)?;
    let spec = models::frame_spec(&base["geometry"])?;
    let target: Option<crate::topology::FrameTopology> =
        serde_json::from_value(v["topology"].clone())
            .map_err(|_| error("Invalid catalog topology"))?;
    if serde_json::to_value(&spec.topology).unwrap() != serde_json::to_value(target).unwrap() {
        return Err(error(
            "Special frame variant does not match its reference topology",
        ));
    }
    let payload = json!({"document":base,"configuration":m["configuration"]});
    let study = if family == "tandem" {
        crate::tandem::study(&payload, resources)?
    } else {
        crate::bakfiets::study(&payload, resources)?
    };
    if family == "tandem" && study["frame_connectivity"].is_null() {
        return Err(error(
            "Special frame has no supported connected member graph",
        ));
    }
    if family == "long_john" && study["state"] != "solved" {
        return Err(error(
            "Long john steering linkage must solve before applying the frame",
        ));
    }
    Ok(
        json!({"family":family,"variant":variant,"configuration":study["configuration"],"geometry":study,"base_geometry":geometry::solve(&spec,resources)?}),
    )
}
/// Every replacement keeps the materials of the members the new frame has.
pub fn apply(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut source = Value::Null;
    let mut result = replace(payload, resources, &mut source)?;
    if let Some(document) = result.get_mut("document") {
        models::retain_member_materials(&source, document);
    }
    Ok(result)
}

/// `loaded` receives the source as loaded: the raw one may be in the old bare form.
fn replace(payload: &Value, resources: &Resources, loaded: &mut Value) -> CoreResult<Value> {
    let family = crate::member(payload, "family")?
        .as_str()
        .ok_or_else(|| error("Special frame family must be text"))?;
    let data = catalog();
    let family_def = data["families"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == family)
        .ok_or_else(|| error("Unknown special frame family"))?;
    if let Some(source) = payload.get("document") {
        if source.get("assembly_version").is_some() {
            return Err(error(
                "Special frame replacement requires a frame document, not an assembly",
            ));
        }
        let source = documents::load_document(source)?;
        if source["constraints"]["frame_locked"] == true
            || source["constraints"]["locked_fields"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
        {
            return Err(error(
                "Unlock the frame and its dimensions before applying a special frame",
            ));
        }
        *loaded = source;
    }
    // An omitted variant is the loaded frame's in the same family, else the default.
    let variant = match payload.get("variant").filter(|v| !v.is_null()) {
        None => [&loaded["special_frame"], &loaded["geometry"]["front_cargo"]]
            .into_iter()
            .find(|own| own["family"] == family)
            .map(|own| &own["variant"])
            .or_else(|| (family == "tandem").then(|| &loaded["geometry"]["tandem_variant"]))
            .and_then(Value::as_str)
            .unwrap_or_else(|| family_def["default_variant"].as_str().unwrap()),
        Some(v) => v
            .as_str()
            .ok_or_else(|| error("Special frame variant must be text"))?,
    };
    let (f, v) = definition(family, variant)?;
    if let Some(geometry) = payload.get("geometry") {
        if !geometry
            .as_object()
            .is_some_and(|o| o.values().all(Value::is_number))
        {
            return Err(error("Special frame geometry requires numeric dimensions"));
        }
    }
    let name = payload
        .get("name")
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().ok_or_else(|| error("Project name must be text")))
        .transpose()?;
    if family == "tandem"
        && payload["document"]["special_frame"]["family"] != "tandem"
        && !payload["configuration"].as_object().is_some_and(|c| {
            c.keys().any(|k| {
                !f["launch_fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|field| field["key"] == k.as_str())
            })
        })
    {
        return crate::tandem_project::apply(payload, &f, variant, resources);
    }
    // The frame's own family and variant: only what was given changes, as with a drag.
    let marker = &loaded["special_frame"];
    let own = marker["family"] == family && marker["variant"] == variant;
    // On its own frame the material route is asked for with one of its cargo dimensions.
    let asks_material = payload["configuration"].as_object().is_some_and(|c| {
        c.keys()
            .any(|k| f["cargo_presets"][0]["inputs"].get(k).is_some())
    });
    let marker_frame = family == "long_john"
        && (payload["configuration"].get("front_offset_x_mm").is_some() || own && !asks_material);
    if crate::front_cargo::is_family(family) && !marker_frame {
        if payload
            .get("geometry")
            .is_some_and(|g| g.as_object().is_some_and(|o| !o.is_empty()))
        {
            return Err(error(
                "Front cargo presets accept cargo dimensions in configuration",
            ));
        }
        return crate::front_cargo::apply(payload, &f, variant, resources);
    }
    if family == "longtail" {
        let mut p = json!({"topology":v.get("ordinary_topology").unwrap_or(&v["topology"])});
        for key in ["configuration", "geometry"] {
            if let Some(value) = payload.get(key) {
                p[key] = value.clone();
            }
        }
        let mut result = crate::longtail_project::apply(&p, resources)?;
        if let Some(name) = name {
            result["document"] = projects::apply_geometry(
                &result["document"],
                &json!({"changes":{"name":name}}),
                resources,
            )?;
        }
        result["family"] = json!(family);
        result["variant"] = json!(variant);
        return Ok(result);
    }
    let mut changes = payload.get("geometry").cloned().unwrap_or(json!({}));
    if !changes.is_object() {
        return Err(error("Special frame geometry must be an object"));
    }
    let mut configuration = payload
        .get("configuration")
        .filter(|v| !v.is_null())
        .cloned();
    let mut doc = if own {
        let base = bare(loaded);
        if let Some(name) = name {
            changes["name"] = json!(name);
        }
        let changes = changes.as_object_mut().unwrap();
        changes.retain(|key, value| {
            let old = &base["geometry"][key];
            old.as_f64()
                .map_or(old != value, |old| value.as_f64() != Some(old))
        });
        if configuration.as_ref().is_none_or(Value::is_object) {
            let mut kept = marker["configuration"].clone();
            if let Some(patch) = configuration.as_ref().and_then(Value::as_object) {
                kept.as_object_mut().unwrap().extend(patch.clone());
            }
            configuration = Some(kept);
        }
        if changes.is_empty() {
            base
        } else {
            projects::apply_geometry(&base, &json!({"changes":changes}), resources)?
        }
    } else {
        changes["topology"] = v["topology"].clone();
        let base = projects::new_family_base(f["base_preset"].as_str().unwrap(), name, resources)?;
        projects::apply_geometry(&base, &json!({"changes":changes}), resources)?
    };
    let mut p = json!({"document":doc});
    if let Some(config) = configuration {
        p["configuration"] = config;
    }
    let study = if family == "tandem" {
        crate::tandem::study(&p, resources)?
    } else {
        crate::bakfiets::study(&p, resources)?
    };
    doc["special_frame"] =
        json!({"family":family,"variant":variant,"configuration":study["configuration"]});
    let result = resolve(&doc, resources)?;
    Ok(json!({"document":doc,"family":family,"variant":variant,"special_frame":result}))
}
