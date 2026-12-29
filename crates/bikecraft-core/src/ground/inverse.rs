use super::{frame, frame_mut, measure};
use crate::{CoreError, CoreResult};
use serde_json::{json, Value};

/// Solve the linearized physical readings against the available fabrication
/// drivers. Row pivoting admits redundant locks. Earlier columns are the
/// directly requested drivers, followed by companions in the active mode.
fn correction(mut matrix: Vec<Vec<f64>>, mut rhs: Vec<f64>, columns: usize) -> Vec<f64> {
    let mut pivots = vec![];
    for column in 0..columns {
        let row = pivots.len();
        let Some(pivot) = (row..rhs.len())
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))
        else {
            break;
        };
        if matrix[pivot][column].abs() < 1e-8 {
            continue;
        }
        matrix.swap(row, pivot);
        rhs.swap(row, pivot);
        for other in row + 1..rhs.len() {
            let factor = matrix[other][column] / matrix[row][column];
            let (prior, next) = matrix.split_at_mut(other);
            for (entry, &pivot_value) in next[0][column..].iter_mut().zip(&prior[row][column..]) {
                *entry -= factor * pivot_value;
            }
            rhs[other] -= factor * rhs[row];
        }
        pivots.push(column);
    }
    let mut x = vec![0.; columns];
    for (row, &column) in pivots.iter().enumerate().rev() {
        let rest: f64 = (column + 1..columns).map(|j| matrix[row][j] * x[j]).sum();
        x[column] = (rhs[row] - rest) / matrix[row][column];
    }
    x
}

/// A lock can be a derived dimension in the active mode. Its compensating
/// inputs must belong to that mode (e.g. ETT and stack can control reach).
fn lock_drivers(key: &str, mode: &str, trial: &Value) -> Vec<String> {
    let candidates: &[&str] = match (key, mode) {
        ("reach" | "stack", "effective_top_tube_angle") => {
            &["effective_top_tube", "top_tube_angle"]
        }
        ("reach" | "stack", "effective_top_tube_stack") => &["effective_top_tube", "stack"],
        ("reach" | "stack", "handlebar_xy") => &["handlebar_x", "handlebar_z"],
        ("reach" | "stack", "hand_polar") => &["bb_to_hands", "bb_to_hands_angle"],
        ("reach" | "stack", "handlebar_distances") => &["bb_to_handlebar", "saddle_to_handlebar"],
        ("reach", "front_center_head_length") => &["front_center", "head_length"],
        ("bb_drop", _) => &["bb_drop", "bb_height", "pedal_axle_height"],
        ("chainstay", _) => &["chainstay", "rear_horizontal", "rear_wheel_gap"],
        ("seat_bend_offset", _) if trial["values"]["rear_axle_to_seat_tube"].is_number() => {
            &["rear_axle_to_seat_tube"]
        }
        _ => &[],
    };
    let mut paths = vec![];
    if trial["values"][key].is_number() {
        paths.push(format!("/values/{key}"));
    }
    for &other in candidates {
        if other != key && trial["values"][other].is_number() {
            paths.push(format!("/values/{other}"));
        }
    }
    if paths.is_empty() {
        paths.push(format!("/changes/{key}"));
    }
    paths
}

/// A component-only transaction can omit the mode and all its values. When
/// the cockpit locates the head tube, only its active controls may be varied.
fn seed_cockpit(
    trial: &mut Value,
    source: &Value,
    mode: &str,
    before: &Value,
    res: &crate::Resources,
) -> CoreResult<()> {
    if trial["mode"].is_null()
        && matches!(mode, "handlebar_xy" | "hand_polar" | "handlebar_distances")
    {
        let local = crate::assembly::solve(source, res)?;
        let points = &local["front_end"]["datums"];
        let values = match mode {
            "handlebar_xy" => {
                json!({"handlebar_x":points["handlebar_center"][0],"handlebar_z":points["handlebar_center"][2]})
            }
            "hand_polar" => {
                let hand = serde_json::from_value(points["hand_left"].clone())
                    .map_err(|_| CoreError::geometry("Hand controls require a mounted cockpit"))?;
                let (length, angle) = crate::frontend::hand_polar(hand);
                json!({"bb_to_hands":length,"bb_to_hands_angle":angle})
            }
            _ => {
                json!({"bb_to_handlebar":before["bb_to_handlebar"],"saddle_to_handlebar":before["saddle_to_handlebar"]})
            }
        };
        trial["mode"] = json!(mode);
        trial["values"] = values;
    }
    Ok(())
}

fn drivers_for_seat_angle(trial: &mut Value, document: &Value) -> Option<Vec<String>> {
    let key = "/seating_changes/position_control";
    let original = &document["seating"]["position_control"];
    let control = trial.pointer(key).unwrap_or(original);
    if !matches!(control["mode"].as_str(), Some("saddle_xy" | "clamp_xy")) {
        return None;
    }
    if trial.pointer(key).is_none() {
        trial["seating_changes"]["position_control"] = original.clone();
    }
    Some(
        ["x_mm", "z_mm"]
            .map(|axis| format!("{key}/{axis}"))
            .to_vec(),
    )
}

/// Translate editable ground readings back to fabrication drivers. Requested
/// readings and the original locked readings are equations of one inverse
/// problem. Only validated, final documents leave the transaction.
pub fn edit(document: &Value, payload: &Value, res: &crate::Resources) -> CoreResult<Value> {
    let targets = payload["ground_targets"]
        .as_object()
        .ok_or_else(|| CoreError::validation("Expected ground dimension targets"))?;
    let mut trial = payload.clone();
    let edits = trial.as_object_mut().unwrap();
    edits.remove("ground_targets");
    edits.remove("document");
    let mut goals = std::collections::BTreeMap::new();
    let mut paths = vec![];
    for (key, value) in targets {
        let path = match key.as_str() {
            "saddle_x" | "clamp_x" => "/seating_changes/position_control/x_mm".to_owned(),
            "saddle_z" | "clamp_z" => "/seating_changes/position_control/z_mm".to_owned(),
            _ if trial["values"][key].is_number() => format!("/values/{key}"),
            _ => format!("/changes/{key}"),
        };
        if !trial.pointer(&path).is_some_and(Value::is_number) {
            return Err(CoreError::validation(
                "Ground dimension needs an active numeric driver",
            ));
        }
        let target = value
            .as_f64()
            .ok_or_else(|| CoreError::validation("Invalid ground dimension"))?;
        if key == "bb_to_hands_angle" && (target <= -180. || target > 180.) {
            return Err(CoreError::geometry(
                "Hand distance must be positive and angle in (-180, 180]",
            ));
        }
        goals.insert(key.clone(), target);
        paths.push(path);
    }
    let mut source = if document.get("assembly_version").is_some() {
        crate::assembly::normalize(document)?
    } else {
        crate::documents::load_document(document)?
    };
    let mut solved_locks = vec![];
    let constraints = frame(&source)["constraints"].clone();
    let restored = payload
        .get("constraints")
        .and_then(|c| c.get("locked_fields"))
        .unwrap_or(&constraints["locked_fields"])
        .clone();
    let mode = payload["mode"]
        .as_str()
        .or(constraints["mode"].as_str())
        .unwrap_or("reach_stack");
    let locks = constraints["locked_fields"].as_array().unwrap();
    let head_length_locked = locks.iter().any(|key| key == "head_length");
    let geometry = &frame(&source)["geometry"];
    // A length lock keeps the ordinary stack driver available, subject to the
    // explicitly locked ground dimensions.
    let stack_only = mode == "reach_stack"
        && constraints["mode"] == mode
        && !head_length_locked
        && targets.len() == 1
        && targets.contains_key("stack")
        && ["reach", "bb_drop"].iter().all(|&key| {
            trial["values"][key]
                .as_f64()
                .zip(geometry[key].as_f64())
                .is_none_or(|(provided, current)| (provided - current).abs() <= 1e-8)
        })
        && trial
            .as_object()
            .unwrap()
            .iter()
            .all(|(key, value)| match key.as_str() {
                "mode" | "values" => true,
                "changes" => {
                    value.is_null()
                        || value
                            .as_object()
                            .is_some_and(|edits| edits.keys().all(|k| k == "stack"))
                }
                _ => value.is_null() || value.as_object().is_some_and(|edits| edits.is_empty()),
            });
    let preserve: &[&str] = if stack_only {
        &["reach", "head_angle", "seat_angle", "bb_drop"]
    } else {
        &[]
    };
    if !locks.is_empty() || stack_only {
        let before = measure(&source, res)?;
        if locks.iter().any(|k| k == "reach" || k == "stack") {
            seed_cockpit(&mut trial, &source, mode, &before, res)?;
        }
        let keys = locks.iter().filter_map(Value::as_str).chain(
            preserve
                .iter()
                .copied()
                .filter(|key| !locks.iter().any(|lock| lock == key)),
        );
        for key in keys {
            if before[key].is_null() && !matches!(key, "chainstay" | "seat_bend_offset") {
                continue; // An intrinsic dimension stays under the ordinary fabrication lock.
            }
            let raw = &frame(&source)["geometry"][key];
            let Some(old) = before[key].as_f64().or(raw.as_f64()) else {
                continue;
            };
            let raw_edit = trial["changes"][key]
                .as_f64()
                .or(trial["values"][key].as_f64());
            if goals.get(key).is_some_and(|v| (v - old).abs() > 1e-7)
                || (!goals.contains_key(key)
                    && raw_edit
                        .zip(raw.as_f64())
                        .is_some_and(|(a, b)| (a - b).abs() > 1e-8))
            {
                return Err(CoreError::geometry(format!(
                    "Locked geometry fields cannot change: {key}"
                )));
            }
            goals.insert(key.to_owned(), old);
            if locks.iter().any(|lock| lock == key) {
                solved_locks.push(key);
            }
            let drivers = if key == "seat_angle" {
                drivers_for_seat_angle(&mut trial, &source)
            } else {
                None
            }
            .unwrap_or_else(|| lock_drivers(key, mode, &trial));
            for path in drivers {
                if path.starts_with("/changes/") && trial.pointer(&path).is_none() {
                    trial["changes"][key] = raw.clone();
                }
                if let Some(input) = path.strip_prefix("/values/") {
                    if !goals.contains_key(input)
                        && matches!(
                            input,
                            "head_length"
                                | "chainstay"
                                | "bb_to_hands"
                                | "bb_to_handlebar"
                                | "saddle_to_handlebar"
                                | "rear_wheel_gap"
                                | "rear_axle_to_seat_tube"
                        )
                        && trial["values"][input]
                            .as_f64()
                            .zip(
                                before[input]
                                    .as_f64()
                                    .or_else(|| frame(document)["geometry"][input].as_f64()),
                            )
                            .is_some_and(|(provided, baseline)| (provided - baseline).abs() > 1e-8)
                    {
                        continue;
                    }
                }
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
        }
        frame_mut(&mut source)["constraints"]["locked_fields"]
            .as_array_mut()
            .unwrap()
            .retain(|v| !solved_locks.contains(&v.as_str().unwrap_or("")));
    }
    // With both stack and BB drop constrained, the fork and wheels can keep
    // their pose by moving the bottom of the head tube relative to its top.
    // Give length priority over compensating via frame pitch. Respect an
    // explicit length edit or lock, leaving the solve to reject conflicts.
    if mode == "reach_stack"
        && targets.contains_key("stack")
        && ["bb_drop", "bb_height", "pedal_axle_height"]
            .iter()
            .any(|k| goals.contains_key(*k))
        && !head_length_locked
        && (trial["changes"].is_null() || trial["changes"].is_object())
        && trial["changes"].get("head_length").is_none()
    {
        trial["changes"]["head_length"] = frame(&source)["geometry"]["head_length"].clone();
        paths.insert(0, "/changes/head_length".to_owned());
    }
    if goals.is_empty() {
        return crate::assembly::apply_geometry(&source, &trial, res);
    }
    let solve = |p: &Value| -> CoreResult<(Value, Vec<f64>)> {
        let doc = crate::assembly::apply_geometry(&source, p, res)?;
        let measured = measure(&doc, res)?;
        let residual = goals
            .iter()
            .map(|(key, &target)| {
                measured[key]
                    .as_f64()
                    .or_else(|| frame(&doc)["geometry"][key].as_f64())
                    .map(|actual| target - actual)
                    .ok_or_else(|| CoreError::validation("Unknown ground dimension"))
            })
            .collect::<CoreResult<Vec<_>>>()?;
        Ok((doc, residual))
    };
    let (mut fitted, mut residual) = solve(&trial)?;
    let norm = |r: &[f64]| r.iter().map(|x| x.abs()).fold(0., f64::max);
    for _ in 0..24 {
        let error = norm(&residual);
        if error < 1e-8 {
            if !solved_locks.is_empty() {
                frame_mut(&mut fitted)["constraints"]["locked_fields"] = restored;
            }
            return Ok(fitted);
        }
        let mut jacobian = vec![vec![0.; paths.len()]; goals.len()];
        for (column, path) in paths.iter().enumerate() {
            let base = trial
                .pointer(path)
                .and_then(Value::as_f64)
                .ok_or_else(|| CoreError::validation("Invalid ground dimension driver"))?;
            let mut probe = trial.clone();
            for h in [0.0001, -0.0001] {
                *probe.pointer_mut(path).unwrap() = json!(base + h);
                if let Ok((_, next)) = solve(&probe) {
                    for (row, j) in jacobian.iter_mut().enumerate() {
                        j[column] = (residual[row] - next[row]) / h;
                    }
                    break;
                }
            }
        }
        let step = correction(jacobian, residual.clone(), paths.len());
        let mut improved = false;
        let mut stock_err: Option<CoreError> = None;
        let mut other_err = false;
        for fraction in [1., 0.5, 0.25, 0.125, 0.0625, 0.03125] {
            let mut probe = trial.clone();
            for (path, step) in paths.iter().zip(&step) {
                let v = probe.pointer_mut(path).unwrap();
                *v = json!(v.as_f64().unwrap() + fraction * step);
            }
            match solve(&probe) {
                Ok((doc, next)) if norm(&next) < error => {
                    trial = probe;
                    fitted = doc;
                    residual = next;
                    improved = true;
                    break;
                }
                Ok(_) => other_err = true,
                Err(err) if err.refusal.as_deref().is_some_and(|r| r.rule == "stock_short") => {
                    if stock_err.is_none() {
                        stock_err = Some(err);
                    }
                }
                Err(_) => other_err = true,
            }
        }
        if !improved {
            if !other_err {
                if let Some(err) = stock_err {
                    return Err(err);
                }
            }
            break;
        }
    }
    Err(CoreError::geometry(format!(
        "Cannot satisfy ground dimensions with the active driving mode or locks: {}",
        goals.keys().cloned().collect::<Vec<_>>().join(", ")
    ))
    // Name what was asked to change, not a value kept still to get there.
    .unreachable(goals.keys().find(|k| targets.contains_key(k.as_str())).or(goals.keys().next())))
}
