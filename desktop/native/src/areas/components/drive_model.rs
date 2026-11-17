//! Studio's drivetrain-grid-model: one payload per accepted gesture.
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Rings,
    Cogs,
}
impl Part {
    pub const ALL: [Self; 2] = [Self::Rings, Self::Cogs];
    pub fn key(self) -> &'static str {
        if self == Self::Rings {
            "chainrings"
        } else {
            "cassette"
        }
    }
    pub fn selection(self) -> &'static str {
        if self == Self::Rings {
            "selected_chainring"
        } else {
            "selected_cog"
        }
    }
    pub fn name(self) -> &'static str {
        if self == Self::Rings {
            "ring"
        } else {
            "cog"
        }
    }
    pub fn limit(self) -> usize {
        if self == Self::Rings {
            3
        } else {
            14
        }
    }
    pub fn presets(self) -> &'static [(&'static str, &'static [i64])] {
        if self == Self::Rings {
            &[
                ("gravel1x", &[40]),
                ("mtb1x", &[32]),
                ("road2x", &[50, 34]),
                ("gravel2x", &[46, 30]),
                ("touring3x", &[48, 36, 26]),
            ]
        } else {
            &[
                ("road", &[11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32]),
                ("gravel", &[11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42]),
                ("mtb", &[11, 13, 15, 18, 21, 24, 28, 32, 36, 42, 50]),
                ("mtb12", &[10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52]),
            ]
        }
    }
}
#[derive(Debug, PartialEq)]
pub(super) enum Refusal {
    Range,
    Limit(usize),
    Occupied(i64),
    Missing,
    Minimum,
    NoSpace,
}
#[derive(Clone, Debug)]
pub(super) enum Action {
    Add(i64, bool),
    Move(usize, i64),
    Remove(usize),
    Select(usize),
    Preset(Vec<i64>, bool),
}
fn teeth(row: &Value) -> i64 {
    row["teeth"].as_i64().unwrap_or(0)
}
fn valid(n: i64) -> Result<(), Refusal> {
    if (8..=100).contains(&n) {
        Ok(())
    } else {
        Err(Refusal::Range)
    }
}
fn ordered(part: Part, rows: &mut [Value]) {
    rows.sort_by_key(|r| if part == Part::Rings { -teeth(r) } else { teeth(r) });
}
fn line(part: Part, rows: &[Value], n: i64, thickness: f64, preferred: Option<f64>) -> Result<f64, Refusal> {
    let sign = if part == Part::Rings { 1. } else { -1. };
    let lower = rows.iter().filter(|r| teeth(r) < n).max_by_key(|r| teeth(r));
    let upper = rows.iter().filter(|r| teeth(r) > n).min_by_key(|r| teeth(r));
    let val = |r: &Value| r["chainline_mm"].as_f64().unwrap_or(0.);
    let mut targets: Vec<f64> = preferred.into_iter().collect();
    if let (Some(l), Some(u)) = (lower, upper) {
        targets.push((val(l) + val(u)) / 2.);
    }
    let step = if part == Part::Rings { 5. } else { 4. };
    if let Some(l) = lower {
        targets.push(val(l) + sign * step);
    }
    if let Some(u) = upper {
        targets.push(val(u) - sign * step);
    }
    targets.push(if part == Part::Rings { 47.5 } else { 42. });
    let free = |v: f64| {
        (0. ..150.).contains(&v)
            && rows
                .iter()
                .all(|r| (val(r) - v).abs() >= (r["thickness_mm"].as_f64().unwrap_or(0.) + thickness) / 2. - 1e-9)
    };
    let in_order =
        |v: f64| lower.is_none_or(|r| sign * v > sign * val(r)) && upper.is_none_or(|r| sign * v < sign * val(r));
    let candidates: Vec<_> = (0..300)
        .flat_map(|i| targets.iter().flat_map(move |b| [b + f64::from(i) * 0.5, b - f64::from(i) * 0.5]))
        .collect();
    candidates
        .iter()
        .copied()
        .find(|v| free(*v) && in_order(*v))
        .or_else(|| candidates.into_iter().find(|v| free(*v)))
        .map(|v| (v * 1000.).round() / 1000.)
        .ok_or(Refusal::NoSpace)
}
fn retarget(drive: &Value, mut row: Value, n: i64) -> Value {
    if teeth(&row) != n
        && row["outer_diameter_mm"].as_f64().is_some_and(|d| {
            d + 1e-9 < drive["chain_pitch_mm"].as_f64().unwrap_or(12.7) / (std::f64::consts::PI / n as f64).sin()
        })
    {
        row.as_object_mut().unwrap().remove("outer_diameter_mm");
    }
    row["teeth"] = json!(n);
    row
}
pub(super) fn nearest(rows: &[Value], wanted: i64) -> i64 {
    for distance in 0..=100 {
        for n in [wanted + distance, wanted - distance] {
            if (8..=100).contains(&n) && !rows.iter().any(|r| teeth(r) == n) {
                return n;
            }
        }
    }
    wanted
}
pub(super) fn change(drive: &Value, part: Part, action: Action) -> Result<Option<Value>, Refusal> {
    let original = drive[part.key()].as_array().ok_or(Refusal::Missing)?;
    let selected = drive[part.selection()].as_u64().unwrap_or(0) as usize;
    let selected_row = original.get(selected).cloned();
    if let Action::Select(index) = action {
        if index >= original.len() {
            return Err(Refusal::Missing);
        }
        return Ok((index != selected).then(|| json!({part.selection():index})));
    }
    let mut rows = original.clone();
    let mut keep = selected_row;
    match action {
        Action::Add(n, cleared) => {
            valid(n)?;
            if cleared {
                rows.clear();
            }
            if rows.len() >= part.limit() {
                return Err(Refusal::Limit(part.limit()));
            }
            if rows.iter().any(|r| teeth(r) == n) {
                return Err(Refusal::Occupied(n));
            }
            let thickness = if part == Part::Rings { 3. } else { 2. };
            let row = json!({"teeth":n,"thickness_mm":thickness,"chainline_mm":line(part,&rows,n,thickness,None)?});
            if cleared {
                keep = Some(row.clone());
            }
            rows.push(row);
        }
        Action::Move(index, n) => {
            valid(n)?;
            let row = rows.get(index).ok_or(Refusal::Missing)?.clone();
            if teeth(&row) == n {
                return Ok(None);
            }
            if rows.iter().enumerate().any(|(i, r)| i != index && teeth(r) == n) {
                return Err(Refusal::Occupied(n));
            }
            let others: Vec<_> = rows.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, r)| r.clone()).collect();
            let mut next = retarget(drive, row.clone(), n);
            next["chainline_mm"] = json!(line(
                part,
                &others,
                n,
                row["thickness_mm"].as_f64().unwrap_or(0.),
                row["chainline_mm"].as_f64()
            )?);
            if index == selected {
                keep = Some(next.clone());
            }
            rows[index] = next;
        }
        Action::Remove(index) => {
            if index >= rows.len() {
                return Err(Refusal::Missing);
            }
            if rows.len() <= 1 {
                return Err(Refusal::Minimum);
            }
            rows.remove(index);
            if index == selected {
                keep = rows.get(index.min(rows.len() - 1)).cloned();
            }
        }
        Action::Preset(wanted, cleared) => {
            if wanted.len() > part.limit() {
                return Err(Refusal::Limit(part.limit()));
            }
            for &n in &wanted {
                valid(n)?;
            }
            let mut wanted = wanted;
            wanted.sort_by_key(|n| if part == Part::Rings { -*n } else { *n });
            ordered(part, &mut rows);
            let rank =
                if cleared { 0 } else { keep.as_ref().and_then(|r| rows.iter().position(|v| v == r)).unwrap_or(0) };
            if cleared {
                rows.clear();
            }
            let old = rows.clone();
            rows.clear();
            let mut pending = Vec::new();
            for (i, n) in wanted.into_iter().enumerate() {
                if let Some(row) = old.get(i) {
                    rows.push(retarget(drive, row.clone(), n));
                } else {
                    pending.push(n);
                }
            }
            for n in pending {
                let t = if part == Part::Rings { 3. } else { 2. };
                let l = line(part, &rows, n, t, None)?;
                rows.push(json!({"teeth":n,"thickness_mm":t,"chainline_mm":l}));
            }
            ordered(part, &mut rows);
            keep = rows.get(rank.min(rows.len().saturating_sub(1))).cloned();
        }
        Action::Select(_) => unreachable!(),
    }
    ordered(part, &mut rows);
    let selected = keep
        .as_ref()
        .and_then(|r| rows.iter().position(|v| v == r))
        .unwrap_or(selected.min(rows.len().saturating_sub(1)));
    Ok(Some(json!({part.key():rows,part.selection():selected})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    fn apply(p: &mut crate::project::Project, part: Part, action: Action) {
        let changes = change(&p.document()["drivetrain"], part, action).unwrap().unwrap();
        p.edit("assembly.drivetrain", json!({"changes":changes}), None).unwrap();
    }
    #[test]
    fn every_studio_preset_and_retarget_preserve_metadata_selection_and_undo() {
        for part in Part::ALL {
            for (_, preset) in part.presets() {
                let mut p = road();
                p.edit("assembly.drivetrain", json!({}), None).unwrap();
                let before = p.document().clone();
                let lines: Vec<_> = before["drivetrain"][part.key()]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r["chainline_mm"].clone())
                    .collect();
                apply(&mut p, part, Action::Preset(preset.to_vec(), false));
                let current = &p.document()["drivetrain"];
                assert_eq!(
                    current[part.key()]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r["teeth"].as_i64().unwrap())
                        .collect::<Vec<_>>(),
                    preset.to_vec()
                );
                for (i, line) in lines.iter().take(preset.len()).enumerate() {
                    assert_eq!(&current[part.key()][i]["chainline_mm"], line);
                }
                p.undo().unwrap();
                assert_eq!(p.document(), &before);
                p.redo().unwrap();
            }
        }
    }
    #[test]
    fn drag_payload_keeps_custom_bolts_clears_insufficient_envelope_and_follows_selection() {
        let mut p = road();
        p.edit("assembly.drivetrain", json!({}), None).unwrap();
        let changes = json!({"chainrings":[{"teeth":40,"chainline_mm":47.5,"thickness_mm":3,"outer_diameter_mm":170,"bolt_heads":{"count":4,"bolt_circle_mm":64,"head_diameter_mm":10,"inward_projection_mm":3,"phase_offset_deg":12.3456789}},{"teeth":24,"chainline_mm":42.5,"thickness_mm":3}],"selected_chainring":0});
        p.edit("assembly.drivetrain", json!({"changes":changes}), None).unwrap();
        let before = p.document().clone();
        apply(&mut p, Part::Rings, Action::Move(0, 60));
        let d = &p.document()["drivetrain"];
        assert_eq!(d["selected_chainring"], 0);
        assert_eq!(d["chainrings"][0]["teeth"], 60);
        assert!(d["chainrings"][0].get("outer_diameter_mm").is_none());
        assert_eq!(d["chainrings"][0]["bolt_heads"], before["drivetrain"]["chainrings"][0]["bolt_heads"]);
        p.undo().unwrap();
        assert_eq!(p.document(), &before);
    }
    #[test]
    fn add_clear_remove_and_refusals_never_create_an_empty_saved_transmission() {
        let mut p = road();
        p.edit("assembly.drivetrain", json!({}), None).unwrap();
        let drive = p.document()["drivetrain"].clone();
        assert_eq!(change(&drive, Part::Rings, Action::Move(0, 24)), Err(Refusal::Occupied(24)));
        assert_eq!(change(&drive, Part::Rings, Action::Add(101, false)), Err(Refusal::Range));
        assert_eq!(change(&drive, Part::Rings, Action::Select(0)), Ok(None));
        apply(&mut p, Part::Rings, Action::Add(50, false));
        assert_eq!(change(&p.document()["drivetrain"], Part::Rings, Action::Add(60, false)), Err(Refusal::Limit(3)));
        apply(&mut p, Part::Rings, Action::Add(32, true));
        assert_eq!(p.document()["drivetrain"]["chainrings"].as_array().unwrap().len(), 1);
        assert_eq!(change(&p.document()["drivetrain"], Part::Rings, Action::Remove(0)), Err(Refusal::Minimum));
        assert_eq!(nearest(p.document()["drivetrain"]["chainrings"].as_array().unwrap(), 32), 33);
        p.undo().unwrap();
        p.undo().unwrap();
        assert_eq!(drive, p.document()["drivetrain"]);
    }
}
