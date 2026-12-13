use crate::{models::Tube, CoreError, CoreResult, Resources};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

pub fn trimmed_profile(
    tube: &Tube,
    length: f64,
    trim_start: f64,
    reverse: bool,
) -> CoreResult<Vec<(f64, f64)>> {
    tube.validate()?;
    if !length.is_finite() || !trim_start.is_finite() || length <= 0. || trim_start < 0. {
        return Err(CoreError::geometry("Invalid cut length/trim"));
    }
    let end = trim_start + length;
    if !end.is_finite() || end > tube.length + 1e-8 {
        return Err(CoreError::geometry("Tube stock is too short for this cut"));
    }
    let [l1, t1, lc, t2, _] = tube.lengths;
    let [a, b, c] = tube.thickness;
    let mut stations = vec![
        (0., a),
        (l1, a),
        (l1 + t1, b),
        (l1 + t1 + lc, b),
        (l1 + t1 + lc + t2, c),
        (tube.length, c),
    ];
    if stations
        .iter()
        .any(|(x, t)| !x.is_finite() || !t.is_finite())
    {
        return Err(CoreError::geometry("Tube stations must be finite"));
    }
    if reverse {
        // Keep the physical order: coincident stations of a step must not be
        // reordered by wall (#310 review).
        for s in &mut stations {
            s.0 = tube.length - s.0;
        }
        stations.reverse();
    }
    let at = |x: f64| {
        for pair in stations.windows(2) {
            let (a, ta) = pair[0];
            let (b, tb) = pair[1];
            if a <= x && x <= b && b > a {
                return ta + (tb - ta) * (x - a) / (b - a);
            }
        }
        stations.last().unwrap().1
    };
    let mut result = vec![(0., at(trim_start))];
    result.extend(
        stations
            .iter()
            .filter(|(x, _)| trim_start < *x && *x < end)
            .map(|(x, t)| (x - trim_start, *t)),
    );
    result.push((length, at(end)));
    if result.iter().any(|(x, t)| !x.is_finite() || !t.is_finite()) {
        return Err(CoreError::geometry("Tube profile must be finite"));
    }
    Ok(result)
}
pub fn tube_volume(tube: &Tube, profile: &[(f64, f64)]) -> CoreResult<f64> {
    if !tube.od.is_finite()
        || profile
            .iter()
            .any(|(x, t)| !x.is_finite() || !t.is_finite())
    {
        return Err(CoreError::geometry("Tube volume inputs must be finite"));
    }
    let r = tube.od / 2.;
    let volume: f64 = profile
        .windows(2)
        .map(|p| {
            let (x, a) = p[0];
            let (y, b) = p[1];
            std::f64::consts::PI
                * (r * r - ((r - a).powi(2) + (r - a) * (r - b) + (r - b).powi(2)) / 3.)
                * (y - x)
        })
        .sum();
    if !volume.is_finite() {
        return Err(CoreError::geometry("Tube volume must be finite"));
    }
    Ok(volume)
}
pub fn cut(
    code: &str,
    length: f64,
    trim_start: f64,
    reverse: bool,
    resources: &Resources,
) -> CoreResult<Value> {
    let tube = resources.tube(code)?;
    let profile = trimmed_profile(tube, length, trim_start, reverse)?;
    let volume = tube_volume(tube, &profile)?;
    Ok(
        json!({"tube":tube,"profile_mm":profile,"volume_mm3":volume,"trim_end_mm":tube.length-trim_start-length}),
    )
}
// Catalog validation, moved from the CLI so every host and the parts
// library share one validator (#310).
pub(crate) fn reserved_separator(id: &str) -> Result<(), String> {
    if id.contains(':') {
        return Err(format!("Catalog IDs cannot contain ':': {id}"));
    }
    Ok(())
}

fn nonempty_str(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty())
}

fn json_number_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(xs), Value::Array(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| json_number_eq(x, y))
        }
        _ => a == b,
    }
}

fn unique_refs<'a>(
    value: Option<&'a Value>,
    allowed: impl Fn(&str) -> bool,
    err: &str,
) -> Result<Vec<&'a str>, String> {
    let items = value
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| err.to_owned())?;
    let mut seen = HashSet::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let id = nonempty_str(item).ok_or_else(|| err.to_owned())?;
        if !allowed(id) || !seen.insert(id) {
            return Err(err.to_owned());
        }
        out.push(id);
    }
    Ok(out)
}

fn validate_counts(
    declared: Option<&Value>,
    actual: BTreeMap<&str, usize>,
    label: &str,
) -> Result<(), String> {
    let Some(declared) = declared.filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let map = declared
        .as_object()
        .ok_or_else(|| format!("{label} must be an object"))?;
    let mut expected = BTreeMap::new();
    for (source_id, count) in map {
        let count = count
            .as_u64()
            .filter(|&c| c > 0)
            .ok_or_else(|| format!("{label} must contain positive integers"))?;
        expected.insert(source_id.as_str(), count as usize);
    }
    if expected != actual {
        return Err(format!("{label} must match the records grouped by source"));
    }
    Ok(())
}

fn validate_component<'a>(
    component: &'a Value,
    by_source: &BTreeMap<&str, &Value>,
    ids: &mut HashSet<&'a str>,
) -> Result<(), String> {
    let id = nonempty_str(&component["id"])
        .ok_or_else(|| "Catalog component requires a non-empty id".to_owned())?;
    reserved_separator(id)?;
    if !ids.insert(id) {
        return Err(format!("Duplicate source or catalog record ID: {id}"));
    }
    let refs_vec = unique_refs(
        component.get("source_ids"),
        |ref_id| by_source.contains_key(ref_id),
        &format!("Invalid sources for {id}"),
    )?;
    let refs: HashSet<&str> = refs_vec.iter().copied().collect();

    let mut field_sources = BTreeMap::<&str, Vec<&str>>::new();
    if let Some(fs_val) = component.get("field_sources").filter(|v| !v.is_null()) {
        let fs_map = fs_val
            .as_object()
            .ok_or_else(|| format!("Invalid field provenance for {id}"))?;
        for (field, field_refs) in fs_map {
            let ordered = unique_refs(
                Some(field_refs),
                |ref_id| refs.contains(ref_id),
                &format!("Invalid field provenance for {id}: {field}"),
            )?;
            field_sources.insert(field.as_str(), ordered);
        }
    }

    match component["geometry_quality"].as_str() {
        Some("dimensioned") => {
            let mut declared_count = 0usize;
            for key in ["dimensions_mm", "angles_deg"] {
                if let Some(map) = component.get(key).and_then(Value::as_object) {
                    declared_count += map.len();
                    for name in map.keys() {
                        let qualified = format!("{key}.{name}");
                        if !field_sources.contains_key(qualified.as_str()) {
                            return Err(format!(
                                "Every declared dimension requires field provenance: {id}: {qualified}"
                            ));
                        }
                    }
                }
            }
            if declared_count == 0 {
                return Err(format!(
                    "Dimensioned quality requires declared dimensions: {id}"
                ));
            }
        }
        Some("envelope") if !field_sources.contains_key("envelope_mm") => {
            return Err(format!("Envelope quality requires field provenance: {id}"));
        }
        _ => {}
    }

    if let Some(uv_val) = component.get("unofficial_values").filter(|v| !v.is_null()) {
        let uv_map = uv_val
            .as_object()
            .ok_or_else(|| format!("Invalid unofficial values for {id}"))?;
        for (field, evidence) in uv_map {
            let err = format!("Invalid unofficial citations for {id}: {field}");
            let citations = evidence
                .get("citations")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
                .ok_or_else(|| err.clone())?;
            let mut seen = HashSet::with_capacity(citations.len());
            let mut citation_ids = Vec::with_capacity(citations.len());
            for citation in citations {
                let ref_id = nonempty_str(&citation["source_id"]).ok_or_else(|| err.clone())?;
                if nonempty_str(&citation["printed"]).is_none()
                    || !refs.contains(ref_id)
                    || !seen.insert(ref_id)
                    || by_source[ref_id]["official"] != false
                {
                    return Err(err);
                }
                citation_ids.push(ref_id);
            }
            let Some((group, name)) = field
                .split_once('.')
                .filter(|(g, n)| matches!(*g, "drivetrain" | "dimensions_mm") && !n.is_empty())
            else {
                return Err(format!("Invalid unofficial field for {id}: {field}"));
            };
            let note_only = evidence["note_only"]
                .as_bool()
                .ok_or_else(|| format!("Invalid unofficial value for {id}: {field}"))?;
            let active_refs = field_sources
                .get(field.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if note_only {
                if citation_ids.iter().any(|c| active_refs.contains(c)) {
                    return Err(format!(
                        "Unofficial note cannot source an active value: {id}: {field}"
                    ));
                }
            } else {
                let active = component
                    .get(group)
                    .and_then(|g| g.get(name))
                    .filter(|v| !v.is_null());
                if !active.is_some_and(|a| json_number_eq(&evidence["value"], a))
                    || citation_ids.as_slice() != active_refs
                {
                    return Err(format!(
                        "Unofficial value must match the active field and its citations: {id}: {field}"
                    ));
                }
            }
        }
    }

    if component.get("drivetrain").is_some_and(|v| !v.is_null()) {
        if nonempty_str(&component["model"]).is_none() || !field_sources.contains_key("drivetrain")
        {
            return Err(format!(
                "Drivetrain records require a model and field sources: {id}"
            ));
        }
        if refs_vec.iter().any(|&ref_id| {
            let source = by_source[ref_id];
            nonempty_str(&source["url"]).is_none()
                || nonempty_str(&source["page_numbering"]).is_none()
        }) {
            return Err(format!(
                "Drivetrain sources require a URL and page or section: {id}"
            ));
        }
    }

    if let Some(asset) = component.get("asset").filter(|v| !v.is_null()) {
        if !nonempty_str(&asset["rights_source_id"]).is_some_and(|r| refs.contains(r)) {
            return Err(format!("Asset rights source not declared for {id}"));
        }
    }

    if let Some(conflicts) = component.get("conflicts").filter(|v| !v.is_null()) {
        let conflicts = conflicts
            .as_array()
            .ok_or_else(|| format!("Conflict source not declared for {id}"))?;
        for conflict in conflicts {
            let values = conflict
                .get("values")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("Conflict source not declared for {id}"))?;
            if values
                .iter()
                .any(|v| !nonempty_str(&v["source_id"]).is_some_and(|r| refs.contains(r)))
            {
                return Err(format!("Conflict source not declared for {id}"));
            }
        }
    }
    Ok(())
}

/// Validate catalog IDs and provenance references (mirroring `catalog_schema.py`).
/// Record ids and tube codes never contain `:`, which keeps the `user:` and
/// `catalog:` part references unambiguous.
pub fn validate(catalog: &Value) -> Result<(), String> {
    let array = |name| {
        catalog
            .get(name)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("Catalog requires an array named {name}"))
    };
    let (sources, tubes, components) = (array("sources")?, array("tubes")?, array("components")?);

    let mut by_source = BTreeMap::<&str, &Value>::new();
    for source in sources {
        let id = nonempty_str(&source["id"])
            .ok_or_else(|| "Catalog source requires a non-empty id".to_owned())?;
        if by_source.insert(id, source).is_some() {
            return Err(format!("Duplicate source or catalog record ID: {id}"));
        }
        if source["official"] == false
            && !(nonempty_str(&source["publisher"]).is_some()
                && nonempty_str(&source["url"]).is_some_and(|u| u.starts_with("https://")))
        {
            return Err(format!(
                "Unofficial sources require a publisher and HTTPS URL: {id}"
            ));
        }
    }

    let bent_records: &[Value] = match catalog.get("bent_stays").filter(|v| !v.is_null()) {
        None => &[],
        Some(bent) => bent
            .get("records")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .ok_or_else(|| "Catalog bent_stays requires a records array".to_owned())?,
    };

    let mut ids = HashSet::new();
    let mut tube_counts = BTreeMap::<&str, usize>::new();
    for tube in tubes {
        let code = nonempty_str(&tube["code"])
            .ok_or_else(|| "Catalog tube requires a non-empty code".to_owned())?;
        reserved_separator(code)?;
        if !ids.insert(code) {
            return Err(format!("Duplicate source or catalog record ID: {code}"));
        }
        let source_id = nonempty_str(&tube["source_id"])
            .ok_or_else(|| format!("Tube requires a source_id: {code}"))?;
        let source = by_source
            .get(source_id)
            .ok_or_else(|| format!("Unknown tube source: {source_id}"))?;
        *tube_counts.entry(source_id).or_insert(0) += 1;
        let supplier = source["tube_supplier"].as_str();
        let has_page = tube.get("source_page").is_some_and(|v| !v.is_null());
        if supplier == Some("generic") {
            if has_page {
                return Err(format!(
                    "Nominal tube values have no manufacturer page: {code}"
                ));
            }
        } else if !has_page {
            return Err(format!("Tube requires a source page: {code}"));
        }
        if let Some(supplier) = supplier.filter(|&s| s != "generic") {
            if !(nonempty_str(&source["url"]).is_some()
                && source["catalog_year"].as_i64().is_some_and(|y| y >= 1900)
                && nonempty_str(&source["catalog_status"]).is_some())
            {
                return Err(format!(
                    "Incomplete manufacturer source ({supplier}): {source_id}"
                ));
            }
        }
    }
    validate_counts(
        catalog.get("tube_counts_by_source"),
        tube_counts,
        "Tube counts",
    )?;

    let mut bent_counts = BTreeMap::<&str, usize>::new();
    for record in bent_records {
        let code = nonempty_str(&record["code"])
            .ok_or_else(|| "Bent stay requires a non-empty code".to_owned())?;
        reserved_separator(code)?;
        if !ids.insert(code) {
            return Err(format!("Duplicate source or catalog record ID: {code}"));
        }
        let source_id = nonempty_str(&record["source_id"])
            .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
        let mut refs = HashSet::new();
        if !by_source.contains_key(source_id) || !refs.insert(source_id) {
            return Err(format!("Invalid bent stay sources: {code}"));
        }
        *bent_counts.entry(source_id).or_insert(0) += 1;
        if let Some(confirmed) = record.get("confirmed_by").filter(|v| !v.is_null()) {
            let confirmed = confirmed
                .as_array()
                .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
            for item in confirmed {
                let ref_id = nonempty_str(&item["source_id"])
                    .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
                if !by_source.contains_key(ref_id) || !refs.insert(ref_id) {
                    return Err(format!("Invalid bent stay sources: {code}"));
                }
            }
        }
    }
    validate_counts(
        catalog.get("bent_stay_counts_by_source"),
        bent_counts,
        "Bent stay counts",
    )?;

    for component in components {
        validate_component(component, &by_source, &mut ids)?;
    }

    let mut aliases = HashSet::new();
    for record in bent_records {
        if let Some(list) = record.get("aliases").filter(|v| !v.is_null()) {
            let list = list
                .as_array()
                .ok_or_else(|| "Bent stay aliases must be an array".to_owned())?;
            for alias in list {
                let alias = nonempty_str(alias).ok_or_else(|| {
                    "Bent stay aliases must be unique and differ from record IDs".to_owned()
                })?;
                if !aliases.insert(alias) || ids.contains(alias) {
                    return Err(
                        "Bent stay aliases must be unique and differ from record IDs".to_owned(),
                    );
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constant_wall_volume_and_reverse() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 20.,
            length: 100.,
            thickness: [1., 1., 1.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        let p = trimmed_profile(&t, 50., 10., true).unwrap();
        assert!((tube_volume(&t, &p).unwrap() - std::f64::consts::PI * 19. * 50.).abs() < 1e-8);
        assert!(trimmed_profile(&t, 100., 1., false).is_err());
    }

    #[test]
    fn reverse_clips_and_interpolates_transitions() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 20.,
            length: 100.,
            thickness: [1., 0.5, 2.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        assert_eq!(
            trimmed_profile(&t, 50., 25., true).unwrap(),
            vec![(0., 1.25), (5., 0.5), (45., 0.5), (50., 0.75)]
        );
    }

    #[test]
    fn huge_finite_tubes_cannot_emit_nonfinite_results() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 1e308,
            length: 100.,
            thickness: [1., 1., 1.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        let resources = Resources {
            tubes: vec![t.clone()],
            drivetrain_components: Default::default(),
        };
        assert!(cut("x", 50., 0., false, &resources).is_err());
        assert!(tube_volume(&t, &[(0., 1.), (50., 1.)]).is_err());
        assert!(trimmed_profile(&t, 1e308, 1e308, false).is_err());
        let transition = Tube {
            od: 1e152,
            length: 1e200,
            thickness: [1e150, 2e150, 1e150],
            lengths: [0., 1e200, 0., 0., 0.],
            ..t
        };
        assert!(trimmed_profile(&transition, 1e199, 5e199, false).is_err());
    }
}
