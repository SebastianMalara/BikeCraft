//! Single-cable hub studies. Published compatibility, modeled travel and
//! engagement have separate evidence and verdicts.
use crate::{assembly, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

const GEARS: usize = 11;
const EPS: f64 = 1e-9;
const FORMAT: &str = "bikecraft-drivetrain-lab-v1";
type Positions = [Option<f64>; GEARS];

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Study {
    format: String,
    evidence_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline: Option<Baseline>,
    hub: String,
    shifter: String,
    drum: String,
    plate: Option<String>,
    lever_revision: Option<String>,
    // Retain saved values for the future derailleur range study.
    personal_margin_percent: f64,
    overrides: Overrides,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    internal_drive_id: Option<String>,
    belt: bool,
}

impl Baseline {
    fn from_document(doc: &Value) -> Self {
        let drive = &doc["drivetrain"];
        Self {
            internal_drive_id: drive["catalog"]["internal_drive"]["id"]
                .as_str()
                .map(str::to_owned),
            belt: drive["sizing"]["mode"] == "belt",
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Overrides {
    target_mm: Positions,
    take_up_mm: Positions,
    release_mm: Positions,
    detent_deg: Positions,
    engagement_min_mm: Positions,
    engagement_max_mm: Positions,
    fixing_mm: Option<f64>,
    alignment_gear: Option<u32>,
    datum_gear: Option<u32>,
    diameter_mm: Option<f64>,
    effective_radius_mm: Option<f64>,
    travel_mm: Option<f64>,
    reserve_mm: Option<f64>,
    offset_mm: Option<f64>,
    adjustment_max_mm: Option<f64>,
    uncertainty_mm: Option<f64>,
    note: String,
}

impl Default for Study {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            evidence_version: 1,
            baseline: None,
            hub: "s7001_chain".into(),
            shifter: "sl_s700".into(),
            drum: "5".into(),
            plate: None,
            lever_revision: None,
            personal_margin_percent: 7.,
            overrides: Overrides::default(),
        }
    }
}

fn evidence() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("drivetrain_lab_sources_v1.json"))
            .expect("checked drivetrain lab source snapshot")
    })
}

fn error(field: &str, message: &str) -> CoreError {
    CoreError::new(
        "validation_error",
        format!("/payload/study/{field}"),
        message,
    )
}

fn lookup(group: &str, value: &str, field: &str) -> CoreResult<&'static Value> {
    evidence()[group]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == value)
        .ok_or_else(|| error(field, "Unknown study equipment"))
}

fn bounded(value: f64, lo: f64, hi: f64, field: &str) -> CoreResult<()> {
    if (lo..=hi).contains(&value) {
        Ok(())
    } else {
        Err(error(field, "Value outside the study input range"))
    }
}

fn ordered(values: Positions, min: f64, max: f64, field: &str) -> CoreResult<()> {
    for number in values.into_iter().flatten() {
        bounded(number, min, max, field)?;
    }
    let ordered: Vec<_> = values.into_iter().flatten().collect();
    if ordered.windows(2).any(|pair| pair[0] <= pair[1]) {
        return Err(error(
            field,
            "Take-up positions must decrease from gear 1 to gear 11",
        ));
    }
    Ok(())
}

impl Study {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if self.format != FORMAT || self.evidence_version != 1 {
            return Err(error(
                "format",
                "Unsupported drivetrain lab study or evidence version",
            ));
        }
        if self
            .baseline
            .as_ref()
            .and_then(|b| b.internal_drive_id.as_ref())
            .is_some_and(|id| id.len() > 150)
        {
            return Err(error("baseline", "Installed component ID is too long"));
        }
        lookup("hubs", &self.hub, "hub")?;
        lookup("shifters", &self.shifter, "shifter")?;
        lookup("drums", &self.drum, "drum")?;
        if let Some(plate) = &self.plate {
            lookup("plates", plate, "plate")?;
        }
        if self
            .lever_revision
            .as_ref()
            .is_some_and(|s| s.len() != 4 || !s.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err(error(
                "lever_revision",
                "Enter the four-digit lever revision",
            ));
        }
        bounded(
            self.personal_margin_percent,
            0.,
            100.,
            "personal_margin_percent",
        )?;
        let o = &self.overrides;
        for (field, values) in [
            ("target_mm", target_positions(o)),
            ("take_up_mm", o.take_up_mm),
            ("release_mm", o.release_mm),
        ] {
            ordered(values, -250., 250., &format!("overrides/{field}"))?;
        }
        ordered(o.detent_deg, 0., 720., "overrides/detent_deg")?;
        for i in 0..GEARS {
            for number in [o.engagement_min_mm[i], o.engagement_max_mm[i]]
                .into_iter()
                .flatten()
            {
                bounded(
                    number,
                    -250.,
                    250.,
                    &format!("overrides/engagement_min_mm/{i}"),
                )?;
            }
            if matches!((o.engagement_min_mm[i], o.engagement_max_mm[i]), (Some(a), Some(b)) if a > b)
            {
                return Err(error(
                    &format!("overrides/engagement_min_mm/{i}"),
                    "Engagement minimum exceeds maximum",
                ));
            }
        }
        for (field, value, lo, hi) in [
            ("fixing_mm", o.fixing_mm, 0.1, 1000.),
            ("diameter_mm", o.diameter_mm, 0.1, 250.),
            ("effective_radius_mm", o.effective_radius_mm, 0.1, 125.),
            ("travel_mm", o.travel_mm, 0.1, 500.),
            ("reserve_mm", o.reserve_mm, 0., 250.),
            ("offset_mm", o.offset_mm, -250., 250.),
            ("adjustment_max_mm", o.adjustment_max_mm, -250., 250.),
            ("uncertainty_mm", o.uncertainty_mm, 0., 250.),
        ] {
            if let Some(value) = value {
                bounded(value, lo, hi, &format!("overrides/{field}"))?;
            }
        }
        for (field, value) in [
            ("alignment_gear", o.alignment_gear),
            ("datum_gear", o.datum_gear),
        ] {
            if let Some(value) = value {
                bounded(
                    value.into(),
                    1.,
                    GEARS as f64,
                    &format!("overrides/{field}"),
                )?;
            }
        }
        if o.adjustment_max_mm
            .is_some_and(|upper| upper < o.offset_mm.unwrap_or(0.))
        {
            return Err(error(
                "overrides/adjustment_max_mm",
                "Adjustment maximum precedes minimum",
            ));
        }
        if o.note.len() > 2000 {
            return Err(error("overrides/note", "Source note exceeds 2000 bytes"));
        }
        Ok(())
    }
}

fn target_positions(overrides: &Overrides) -> Positions {
    std::array::from_fn(|i| {
        overrides.target_mm[i].or(evidence()["reference"]["positions_mm"][i].as_f64())
    })
}

fn check(status: &str, reason: &str) -> Value {
    json!({"status":status,"reason":reason})
}

fn travel(required: f64, available: f64) -> Value {
    let shortage = (required - available).max(0.);
    let (status, reason) = if shortage <= EPS {
        ("green", "travel_within_range")
    } else {
        ("red", "travel_too_short")
    };
    json!({"status":status, "reason":reason, "required_mm":required, "available_mm":available,
        "headroom_mm":available-required, "overshoot_percent":100. * shortage / available})
}

fn engagement(o: &Overrides, detents: Option<&Positions>) -> (Value, f64) {
    let mut lo = o.offset_mm.unwrap_or(0.);
    let mut hi = o.adjustment_max_mm.unwrap_or(lo);
    let initial = lo;
    let Some(uncertainty) = o.uncertainty_mm else {
        return (check("unknown", "missing_windows"), initial);
    };
    // A modeled detent is a single position approached from either side.
    // When measured sweeps are provided, they must fit the same adjustment.
    let mut complete = true;
    for i in 0..GEARS {
        let direct = [o.take_up_mm[i], o.release_mm[i]];
        let angle_position = detents.and_then(|positions| positions[i]);
        let has_position = if detents.is_some() {
            angle_position.is_some()
        } else {
            direct.iter().all(Option::is_some)
        };
        match (o.engagement_min_mm[i], o.engagement_max_mm[i]) {
            (Some(min), Some(max)) => {
                for actual in direct.into_iter().chain([angle_position]).flatten() {
                    lo = lo.max(min - actual + uncertainty);
                    hi = hi.min(max - actual - uncertainty);
                }
                complete &= has_position;
            }
            _ => complete = false,
        }
    }
    if lo > hi + EPS {
        (check("red", "no_engagement_offset"), initial)
    } else if complete {
        (check("green", "modeled_windows"), lo)
    } else {
        (check("unknown", "missing_windows"), lo)
    }
}

fn solve(study: &Study) -> CoreResult<Value> {
    study.validate()?;
    let hub = lookup("hubs", &study.hub, "hub")?;
    let shifter = lookup("shifters", &study.shifter, "shifter")?;
    let drum = lookup("drums", &study.drum, "drum")?;
    let o = &study.overrides;
    let target = target_positions(o);
    let span = target[0].unwrap() - target[GEARS - 1].unwrap();
    let equal = study.shifter == "equal";
    let diameter = o
        .diameter_mm
        .unwrap_or(drum["diameter_mm"].as_f64().unwrap());
    let limit = o.travel_mm.unwrap_or(drum["travel_mm"].as_f64().unwrap());
    let effective_radius = o.effective_radius_mm.unwrap_or(diameter / 2.);
    let detents = (equal && o.detent_deg.iter().any(Option::is_some)).then(|| {
        o.detent_deg
            .map(|angle| angle.map(|deg| effective_radius * deg.to_radians()))
    });
    let (mut indexing, offset) = engagement(o, detents.as_ref());
    // Angles use the fully released pulley stop as their zero. A cable
    // adjustment can align the hub but cannot move a detent past a lever stop.
    if detents
        .iter()
        .flatten()
        .flatten()
        .any(|position| *position > limit + EPS)
    {
        indexing = check("red", "detent_beyond_stop");
    }
    let rows: Vec<_> = (0..GEARS).map(|i| {
        let residual = |position: Option<f64>| position.map(|s| s + offset - target[i].unwrap());
        let detent_mm = detents.and_then(|positions| positions[i]);
        json!({"gear":i+1,"target_mm":target[i],"signed_step_mm":target.get(i+1).map(|next| next.unwrap() - target[i].unwrap()),
            "take_up_mm":o.take_up_mm[i],"release_mm":o.release_mm[i],
            "take_up_error_mm":residual(o.take_up_mm[i]),"release_error_mm":residual(o.release_mm[i]),
            "detent_deg":if equal { o.detent_deg[i] } else { None },
            "detent_mm":detent_mm,"detent_error_mm":residual(detent_mm),
            "engagement_min_mm":o.engagement_min_mm[i],"engagement_max_mm":o.engagement_max_mm[i]})
    }).collect();
    let drums: Vec<_> = evidence()["drums"].as_array().unwrap().iter().map(|row| {
        let selected = row["id"] == drum["id"];
        json!({"drum": row, "selected":selected,
            "diameter_mm":if selected { diameter } else { row["diameter_mm"].as_f64().unwrap() },
            "check": travel(span, if selected { limit } else { row["travel_mm"].as_f64().unwrap() })})
    }).collect();
    let support = if shifter["hubs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|id| id == &hub["id"])
    {
        check("green", "listed_shifter")
    } else {
        check("unknown", "shifter_unconfirmed")
    };
    let plate = study
        .plate
        .as_ref()
        .map(|id| lookup("plates", id, "plate"))
        .transpose()?;
    let plate_check = if !equal {
        None
    } else if plate.is_some() {
        Some(check("unknown", "plate_outside_lineup"))
    } else {
        Some(check("unknown", "no_alfine_plate"))
    };
    let selected_travel = travel(span, limit);
    let combined = if equal && selected_travel["status"] == "red" {
        selected_travel.clone()
    } else {
        indexing.clone()
    };
    Ok(
        json!({"study":study, "engine_version":env!("CARGO_PKG_VERSION"), "hub":hub, "shifter":shifter,
        "source_data":evidence(),
        "fixing_mm":o.fixing_mm.or(hub["fixing_mm"].as_f64()),
        "alignment_gear":o.alignment_gear.or(hub["alignment_gear"].as_u64().map(|n| n as u32)),
        "datum_gear":o.datum_gear.or(hub["datum_gear"].as_u64().map(|n| n as u32)),
        "rows":rows,"target_span_mm":span,"required_mm":span,"offset_mm":offset,
        "effective_radius_mm":if equal { Some(effective_radius) } else { None },
        "requested_reserve_met":o.reserve_mm.map(|reserve| limit - span + EPS >= reserve),
        "selected_travel":selected_travel,
        "support":support,"engagement":indexing,"plate":plate,"plate_check":plate_check,"drums":drums,
        "verdict":combined}),
    )
}

fn parse(value: &Value) -> CoreResult<Study> {
    serde_json::from_value(value.clone()).map_err(|e| error("", &e.to_string()))
}

pub(crate) fn analyze(payload: &Value) -> CoreResult<Value> {
    let study = if let Some(value) = payload.get("study") {
        parse(value)?
    } else {
        let doc = &payload["document"];
        if let Some(study) = doc.get("drivetrain_lab") {
            parse(study)?
        } else {
            let mut study = Study::default();
            let id = doc["drivetrain"]["catalog"]["internal_drive"]["id"].as_str();
            if id == Some("shimano-sg-s700") {
                study.hub = "s700".into();
            } else if id == Some("shimano-sg-s7001-11")
                && doc["drivetrain"]["sizing"]["mode"] == "belt"
            {
                study.hub = "s7001_belt".into();
            }
            study
        }
    };
    let mut result = solve(&study)?;
    let changed = payload
        .get("document")
        .zip(study.baseline.as_ref())
        .is_some_and(|(document, baseline)| Baseline::from_document(document) != *baseline);
    result["baseline_changed"] = json!(changed);
    Ok(result)
}

pub(crate) fn save(payload: &Value) -> CoreResult<Value> {
    let document = crate::object_member(payload, "document")?;
    if document.get("assembly_version").is_none() {
        return Err(CoreError::validation(
            "Use the portable lab file for a frame-only project",
        ));
    }
    let mut study = parse(crate::object_member(payload, "study")?)?;
    study.baseline = Some(Baseline::from_document(document));
    study.validate()?;
    let mut updated = document.clone();
    updated["drivetrain_lab"] = json!(study);
    Ok(json!({"document":assembly::normalize(&updated)?}))
}

pub(crate) fn export(payload: &Value) -> CoreResult<Value> {
    let result = analyze(payload)?;
    let format = payload["format"].as_str().unwrap_or("json");
    let (content, media_type, filename) = match format {
        "json" => (
            serde_json::to_string_pretty(&result).unwrap(),
            "application/json",
            "bikecraft-drivetrain-lab-report.json",
        ),
        "study" => (
            serde_json::to_string_pretty(&result["study"]).unwrap(),
            "application/json",
            "bikecraft-drivetrain-lab.json",
        ),
        "csv" => {
            let fields = [
                "gear",
                "target_mm",
                "signed_step_mm",
                "take_up_mm",
                "release_mm",
                "take_up_error_mm",
                "release_error_mm",
                "detent_deg",
                "detent_mm",
                "detent_error_mm",
                "engagement_min_mm",
                "engagement_max_mm",
            ];
            let mut csv = fields.join(",") + ",status,reason,reference_url,user_override\r\n";
            for row in result["rows"].as_array().unwrap() {
                let numbers: Vec<_> = fields
                    .iter()
                    .map(|key| {
                        row[key]
                            .as_f64()
                            .map_or_else(String::new, |n| format!("{n:.9}"))
                    })
                    .collect();
                let i = row["gear"].as_u64().unwrap() as usize - 1;
                let is_override = [
                    "target_mm",
                    "take_up_mm",
                    "release_mm",
                    "detent_deg",
                    "engagement_min_mm",
                    "engagement_max_mm",
                ]
                .iter()
                .any(|key| !result["study"]["overrides"][key][i].is_null());
                let url = result["source_data"]["sources"]["allen"]["url"]
                    .as_str()
                    .unwrap();
                csv.push_str(&format!(
                    "{},{},{},{},{}\r\n",
                    numbers.join(","),
                    result["verdict"]["status"].as_str().unwrap(),
                    result["verdict"]["reason"].as_str().unwrap(),
                    url,
                    is_override
                ));
            }
            (
                csv,
                "text/csv;charset=utf-8",
                "bikecraft-drivetrain-lab.csv",
            )
        }
        _ => {
            return Err(CoreError::new(
                "validation_error",
                "/payload/format",
                "Expected study, json or csv",
            ))
        }
    };
    Ok(
        json!({"content":content + if format == "csv" {""} else {"\n"},"media_type":media_type,"filename":filename}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulley_requires_the_full_sequence_and_accepts_unused_travel() {
        assert_eq!(travel(52.9, 50.)["reason"], "travel_too_short");
        assert_eq!(travel(52.9, 52.89999)["status"], "red");
        assert_eq!(travel(52.9, 52.9)["status"], "green");
        assert_eq!(travel(52.9, 55.)["status"], "green");
    }
}
