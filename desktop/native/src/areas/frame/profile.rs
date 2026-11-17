//! Drafts and transactions from Studio's tube editor and seat-sleeve.js.
use super::construction::{bounded, num};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const ROLES: [&str; 3] = ["top_tube", "down_tube", "seat_tube"];
pub const KINDS: [&str; 4] = ["round", "oval", "rectangular", "aero"];

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub s: f64,
    pub width: f64,
    pub height: f64,
    pub wall: f64,
    pub corner: f64,
}
impl Section {
    fn read(value: &Value) -> Self {
        Self {
            s: num(value, "s_mm", 0.0),
            width: num(value, "width_mm", 35.0),
            height: num(value, "height_mm", 35.0),
            wall: num(value, "wall_mm", 0.8),
            corner: num(value, "corner_radius_mm", 0.0),
        }
    }
    fn value(&self, kind: &str, s: f64) -> Value {
        json!({"s_mm":s,"kind":kind,"width_mm":self.width,"height_mm":if kind=="round" {self.width} else {self.height},"wall_mm":self.wall,"corner_radius_mm":if kind=="rectangular" {self.corner} else {0.0}})
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bend {
    pub fraction: f64,
    pub offset_mm: f64,
    pub radius_mm: f64,
}
#[derive(Clone, Debug)]
pub struct Draft {
    pub stock: f64,
    pub trim: f64,
    pub roll: f64,
    pub reverse: bool,
    pub source: String,
    pub kind: String,
    pub uniform: bool,
    pub sections: Vec<Section>,
    pub bends: Vec<Bend>,
}

/// First widest interval, including the ends (Studio's widestTubeInterval).
fn interval(values: &[f64]) -> Option<(usize, f64)> {
    let mut best = (0, 0.0, 0.0);
    for (index, pair) in values.windows(2).enumerate() {
        if pair[1] - pair[0] > best.1 {
            best = (index, pair[1] - pair[0], (pair[1] + pair[0]) / 2.0);
        }
    }
    (best.1 > 0.0).then_some((best.0, best.2))
}

impl Draft {
    pub fn read(value: &Value) -> Self {
        let sections: Vec<_> = value["stations"].as_array().into_iter().flatten().map(Section::read).collect();
        let uniform = sections.len() == 2 && {
            let a = &sections[0];
            let b = &sections[1];
            a.width == b.width && a.height == b.height && a.wall == b.wall && a.corner == b.corner
        };
        Self {
            stock: num(value, "stock_length_mm", 1000.0),
            trim: num(value, "trim_start_mm", 0.0),
            roll: num(value, "roll_deg", 0.0),
            reverse: value["reverse"] == true,
            source: value["source"].as_str().unwrap_or_default().into(),
            kind: value["stations"][0]["kind"].as_str().unwrap_or("round").into(),
            uniform,
            sections,
            bends: value["bends"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect(),
        }
    }
    pub fn initial(role: &str, spec: &Value, tubes: &[bikecraft_core::models::Tube]) -> Self {
        let catalog = tubes.iter().find(|tube| Some(tube.code.as_str()) == spec[role]["code"].as_str());
        let diameter =
            if role == "seat_tube" { num(spec, "seat_od", 35.0) } else { catalog.map_or(35.0, |tube| tube.od) };
        let wall = if role == "seat_tube" {
            num(spec, "seat_wall", 0.8)
        } else {
            catalog.map_or(0.8, |tube| tube.thickness[1])
        };
        Self::read(
            &json!({"stock_length_mm":1000,"trim_start_mm":0,"roll_deg":0,"reverse":false,"source":"Quote iniziali di studio",
            "stations":[{"s_mm":0,"kind":"round","width_mm":diameter,"height_mm":diameter,"wall_mm":wall},{"s_mm":1000,"kind":"round","width_mm":diameter,"height_mm":diameter,"wall_mm":wall}],"bends":[]}),
        )
    }
    pub fn add_section(&mut self) {
        if self.sections.len() >= 16 || self.sections.len() < 2 {
            return;
        }
        let mut positions: Vec<_> = self.sections.iter().map(|s| s.s).collect();
        *positions.last_mut().unwrap() = self.stock;
        let Some((index, s)) = interval(&positions) else { return };
        let (left, right) = (&self.sections[index], &self.sections[index + 1]);
        let midpoint = Section {
            s,
            width: (left.width + right.width) / 2.0,
            height: (left.height + right.height) / 2.0,
            wall: (left.wall + right.wall) / 2.0,
            corner: (left.corner + right.corner) / 2.0,
        };
        self.sections.insert(index + 1, midpoint);
    }
    pub fn add_bend(&mut self) {
        if self.bends.len() >= 3 {
            return;
        }
        let mut positions = vec![0.0];
        positions.extend(self.bends.iter().map(|b| b.fraction));
        positions.push(1.0);
        let Some((index, fraction)) = interval(&positions) else { return };
        self.bends.insert(
            index,
            Bend {
                fraction,
                offset_mm: if self.bends.len().is_multiple_of(2) { 15.0 } else { -15.0 },
                radius_mm: 40.0,
            },
        );
    }
    pub fn value(&self) -> Result<Value, &'static str> {
        if !bounded(self.stock, 0.0, 5000.0)
            || !bounded(self.trim, 0.0, 5000.0)
            || !bounded(self.roll, -180.0, 180.0)
            || self.source.is_empty()
            || self.sections.len() < 2
        {
            return Err("geometry.invalid");
        }
        let sections: Vec<_> =
            if self.uniform { vec![&self.sections[0], &self.sections[0]] } else { self.sections.iter().collect() };
        for (index, s) in sections.iter().enumerate() {
            if !bounded(s.width, 0.0, 200.0)
                || !bounded(s.wall, 0.0, 100.0)
                || (self.kind != "round" && !bounded(s.height, 0.0, 200.0))
                || (self.kind == "rectangular" && !bounded(s.corner, 0.0, 100.0))
                || (index > 0 && index + 1 < sections.len() && !bounded(s.s, 0.0, 5000.0))
            {
                return Err("geometry.invalid");
            }
        }
        for bend in &self.bends {
            if !bounded(bend.fraction, 0.0, 1.0)
                || !bounded(bend.offset_mm, -200.0, 200.0)
                || !bounded(bend.radius_mm, 0.0, 2000.0)
            {
                return Err("geometry.invalid");
            }
        }
        Ok(
            json!({"stock_length_mm":self.stock,"trim_start_mm":self.trim,"roll_deg":self.roll,"reverse":self.reverse,"source":self.source.trim(),
            "stations":sections.iter().enumerate().map(|(index,s)|s.value(&self.kind,if index==0 {0.0} else if index+1==sections.len() {self.stock} else {s.s})).collect::<Vec<_>>(),"bends":self.bends}),
        )
    }
}

pub fn override_changes(spec: &Value, role: &str, draft: Option<Value>) -> Value {
    let mut overrides = spec["tube_overrides"].as_object().cloned().unwrap_or_default();
    if let Some(value) = draft {
        overrides.insert(role.into(), value);
    } else {
        overrides.remove(role);
    }
    json!({"tube_overrides":overrides})
}

pub fn error_key(message: &str, draft: Option<&Value>) -> Option<&'static str> {
    if draft.is_some_and(|draft| {
        draft["stations"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|s| s["kind"] == "aero" && num(s, "height_mm", 0.0) <= num(s, "width_mm", 0.0) + 0.1)
    }) {
        return Some("tube.aeroError");
    }
    match message {
        "Tube stock is too short for the curved cut" => Some("tube.stockError"),
        "Bend radius is too small for section envelope" => Some("tube.bendError"),
        "Seat sleeve dimensions are out of bounds" => Some("sleeve.dimensions"),
        "Seat sleeve requires a circular seat tube section" => Some("sleeve.roundOnly"),
        "Seat sleeve must stay on the upper straight segment" => Some("sleeve.upperFit"),
        "Seat sleeve must stay on the lower straight segment" => Some("sleeve.lowerFit"),
        "Seat sleeves overlap on the straight seat tube" => Some("sleeve.overlap"),
        _ => None,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sleeve {
    pub length_mm: f64,
    pub wall_mm: f64,
    pub setback_mm: f64,
    pub radial_gap_mm: f64,
}
impl Default for Sleeve {
    fn default() -> Self {
        Self { length_mm: 60.0, wall_mm: 1.5, setback_mm: 0.0, radial_gap_mm: 0.0 }
    }
}
impl Sleeve {
    pub fn value(&self) -> Result<Value, &'static str> {
        if !bounded(self.length_mm, 5.0, 300.0)
            || !bounded(self.wall_mm, 0.2, 10.0)
            || !bounded(self.setback_mm, 0.0, 300.0)
            || !bounded(self.radial_gap_mm, 0.0, 5.0)
        {
            return Err("sleeve.dimensions");
        }
        Ok(serde_json::to_value(self).unwrap())
    }
}
