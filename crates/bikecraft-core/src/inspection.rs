//! Finished-frame inspection (#242): readings taken on a welded frame, kept in the
//! frame document under `inspection` and compared with the design.
//!
//! Each record is bound to the revision it measured (`revision`, the project
//! revision without its `inspection` field) and keeps that revision's design value
//! and unit for every reading, so later design edits never change an old record's
//! deviation. Datum: the frame datum the geometry is drawn in (BB origin, X
//! forward, Z up); seat angle is the BB-to-seat-top chord; rear alignment is the
//! distance from the frame centre plane to each dropout face. See
//! `docs/specs/frame-inspection.md`.
use crate::{
    interfaces::vector, models::FrameSpec, workshop::write_csv_row, CoreError, CoreResult,
};
use serde_json::{json, Map, Value};

/// The readings, in report order, with their unit.
pub const READINGS: [(&str, &str); 8] = [
    ("head_angle", "deg"),
    ("seat_angle", "deg"),
    ("reach", "mm"),
    ("stack", "mm"),
    ("chainstay", "mm"),
    ("bb_drop", "mm"),
    ("rear_left", "mm"),
    ("rear_right", "mm"),
];
const MAX_RECORDS: usize = 50;
const TEXT_MAX: usize = 120;

fn invalid(message: &str) -> CoreError {
    CoreError::new("validation_error", "/payload/document/inspection", message)
}

fn unit(id: &str) -> Option<&'static str> {
    READINGS.iter().find(|(r, _)| *r == id).map(|(_, u)| *u)
}

/// The design value of every reading on the solved frame `solved`, in mm or degrees.
pub(crate) fn design(
    spec: &FrameSpec,
    solved: &Value,
) -> CoreResult<Vec<(&'static str, &'static str, f64)>> {
    let point = |id: &str| vector(&solved["points"][id]);
    let [bx, _, bz] = point("bb")?;
    let [hx, _, hz] = point("head_top")?;
    let [sx, _, sz] = point("seat_top")?;
    let [rx, _, rz] = point("rear_axle")?;
    let [ux, _, uz] = vector(&solved["steering_axis"])?;
    let values = [
        uz.atan2(-ux).to_degrees(),
        (sz - bz).atan2(bx - sx).to_degrees(),
        hx - bx,
        hz - bz,
        (rx - bx).hypot(rz - bz),
        rz - bz,
        spec.rear_old / 2.,
        spec.rear_old / 2.,
    ];
    Ok(READINGS
        .iter()
        .zip(values)
        .map(|((id, unit), v)| (*id, *unit, v))
        .collect())
}

fn text(m: &Map<String, Value>, key: &str) -> CoreResult<()> {
    match m.get(key) {
        None => Ok(()),
        Some(Value::String(s))
            if s.chars().count() <= TEXT_MAX && !s.chars().any(char::is_control) =>
        {
            Ok(())
        }
        _ => Err(invalid(
            "Inspection dates and notes are single lines up to 120 characters",
        )),
    }
}

fn finite(m: &Map<String, Value>, key: &str) -> CoreResult<f64> {
    m.get(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| invalid("Readings need finite numbers"))
}

/// Check an `inspection` value as the document loader accepts it: `{"records":[…]}`.
pub fn read(value: &Value) -> CoreResult<Value> {
    let root = value
        .as_object()
        .ok_or_else(|| invalid("Inspection must be an object"))?;
    if root.keys().any(|k| k != "records") {
        return Err(invalid("Unknown inspection fields"));
    }
    let records = match root.get("records") {
        None => return Ok(json!({"records":[]})),
        Some(Value::Array(rows)) if rows.len() <= MAX_RECORDS => rows,
        _ => return Err(invalid("Inspection records must be a list of at most 50")),
    };
    let mut ids = Vec::new();
    for record in records {
        let m = record
            .as_object()
            .ok_or_else(|| invalid("An inspection record must be an object"))?;
        if m.keys()
            .any(|k| !["id", "revision", "measured_on", "note", "readings"].contains(&k.as_str()))
        {
            return Err(invalid("Unknown inspection record fields"));
        }
        let id = m.get("id").and_then(Value::as_str).unwrap_or_default();
        if id.is_empty()
            || id.len() > 32
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || ids.contains(&id)
        {
            return Err(invalid(
                "Inspection record ids are unique words of up to 32 letters, digits or _",
            ));
        }
        ids.push(id);
        let revision = m
            .get("revision")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if revision.len() != 64
            || !revision
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(invalid(
                "An inspection record names the measured revision (64 lowercase hex digits)",
            ));
        }
        text(m, "measured_on")?;
        text(m, "note")?;
        let readings = m
            .get("readings")
            .and_then(Value::as_array)
            .filter(|r| !r.is_empty());
        let readings =
            readings.ok_or_else(|| invalid("An inspection record needs at least one reading"))?;
        let mut seen = Vec::new();
        for reading in readings {
            let r = reading
                .as_object()
                .ok_or_else(|| invalid("A reading must be an object"))?;
            if r.len() != 5 {
                return Err(invalid(
                    "A reading has id, unit, design, measured and tolerance",
                ));
            }
            let id = r.get("id").and_then(Value::as_str).unwrap_or_default();
            if unit(id).is_none()
                || seen.contains(&id)
                || r.get("unit").and_then(Value::as_str) != unit(id)
            {
                return Err(invalid(
                    "Unknown, repeated or mis-united inspection reading",
                ));
            }
            seen.push(id);
            finite(r, "design")?;
            finite(r, "measured")?;
            if !(0. ..=100.).contains(&finite(r, "tolerance")?) {
                return Err(invalid("Tolerances range from 0 to 100"));
            }
        }
    }
    Ok(value.clone())
}

/// The workshop report section and its CSV: each record's readings with the
/// signed deviation (measured − design) and whether it is within tolerance.
pub(crate) fn report(
    project: &str,
    design: &[(&str, &str, f64)],
    inspection: Option<&Value>,
) -> (Value, String) {
    let mut csv = "project,record,revision,measured_on,reading,unit,design,measured,deviation,tolerance,within\r\n".to_owned();
    let number = |v: f64| format!("{:.6}", if v.abs() < 5e-7 { 0. } else { v });
    let mut records = Vec::new();
    for record in inspection
        .and_then(|i| i["records"].as_array())
        .into_iter()
        .flatten()
    {
        let mut rows = Vec::new();
        for (id, _) in READINGS {
            let Some(r) = record["readings"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| r["id"] == id)
            else {
                continue;
            };
            let (design, measured, tolerance) = (
                r["design"].as_f64().unwrap_or(0.),
                r["measured"].as_f64().unwrap_or(0.),
                r["tolerance"].as_f64().unwrap_or(0.),
            );
            let deviation = measured - design;
            let within = deviation.abs() <= tolerance + 1e-9;
            let s = |key: &str| record[key].as_str().unwrap_or_default().to_string();
            write_csv_row(
                &mut csv,
                [
                    project.into(),
                    s("id"),
                    s("revision"),
                    s("measured_on"),
                    id.into(),
                    r["unit"].as_str().unwrap_or_default().into(),
                    number(design),
                    number(measured),
                    number(deviation),
                    number(tolerance),
                    within.to_string(),
                ],
            );
            rows.push(
                json!({"id":id,"unit":r["unit"],"design":design,"measured":measured,
                "deviation":deviation,"tolerance":tolerance,"within":within}),
            );
        }
        let mut row = record.clone();
        row["readings"] = json!(rows);
        records.push(row);
    }
    let design: Vec<_> = design
        .iter()
        .map(|(id, unit, value)| json!({"id":id,"unit":unit,"value":value}))
        .collect();
    (json!({"design":design,"records":records}), csv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{execute, projects, Resources};

    fn resources() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }

    fn run(op: &str, payload: Value, resources: &Resources) -> Result<Value, Value> {
        let reply = execute(
            &json!({"contract_version":1,"operation":op,"payload":payload}),
            resources,
        );
        if reply["ok"] == true {
            Ok(reply["result"].clone())
        } else {
            Err(reply["errors"].clone())
        }
    }

    fn reading(id: &str, unit: &str, design: f64, measured: f64, tolerance: f64) -> Value {
        json!({"id":id,"unit":unit,"design":design,"measured":measured,"tolerance":tolerance})
    }

    fn record(readings: Vec<Value>) -> Value {
        json!({"id":"m1","revision":"a".repeat(64),"measured_on":"2026-12-10","note":"After welding","readings":readings})
    }

    #[test]
    fn design_readings_come_from_the_solved_frame_datum() {
        let resources = resources();
        let document = projects::new("road", Some("Inspected"), &resources).unwrap();
        let g = &document["geometry"];
        let report = run("frame.workshop", json!({"document":document}), &resources).unwrap();
        let design = report["inspection"]["design"].as_array().unwrap();
        let value = |id: &str| {
            design.iter().find(|r| r["id"] == id).unwrap()["value"]
                .as_f64()
                .unwrap()
        };
        for (id, field) in [
            ("head_angle", "head_angle"),
            ("seat_angle", "seat_angle"),
            ("reach", "reach"),
            ("stack", "stack"),
        ]
        .into_iter()
        .chain([("chainstay", "chainstay"), ("bb_drop", "bb_drop")])
        {
            assert!(
                (value(id) - g[field].as_f64().unwrap()).abs() < 1e-9,
                "{id}"
            );
        }
        let half = g["rear_old"].as_f64().unwrap() / 2.;
        assert_eq!((value("rear_left"), value("rear_right")), (half, half));
        assert_eq!(
            design
                .iter()
                .map(|r| r["unit"].as_str().unwrap())
                .collect::<Vec<_>>(),
            READINGS.map(|r| r.1)
        );
        assert_eq!(report["inspection"]["records"], json!([]));
        assert!(report["inspection_csv"]
            .as_str()
            .unwrap()
            .starts_with("project,record,revision"));
    }

    #[test]
    fn records_keep_their_design_and_report_signed_deviation_at_the_tolerance() {
        let resources = resources();
        let mut document = projects::new("road", Some("Inspected"), &resources).unwrap();
        document["inspection"] = json!({"records":[record(vec![
            reading("head_angle", "deg", 72., 71.5, 0.5),
            reading("seat_angle", "deg", 73., 73.2, 0.19),
            reading("rear_left", "mm", 65., 64.6, 0.5),
            reading("rear_right", "mm", 65., 65.9, 0.5),
        ])]});
        let normalized = run(
            "document.normalize",
            json!({"document":document}),
            &resources,
        )
        .unwrap()["document"]
            .clone();
        assert_eq!(normalized["inspection"], document["inspection"]);
        let report = run("frame.workshop", json!({"document":normalized}), &resources).unwrap();
        let rows = report["inspection"]["records"][0]["readings"]
            .as_array()
            .unwrap();
        let row = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap().clone();
        assert_eq!(row("head_angle")["deviation"], json!(-0.5));
        assert_eq!(
            row("head_angle")["within"],
            true,
            "the tolerance boundary is inside"
        );
        assert!((row("seat_angle")["deviation"].as_f64().unwrap() - 0.2).abs() < 1e-9);
        assert_eq!(row("seat_angle")["within"], false);
        assert!((row("rear_left")["deviation"].as_f64().unwrap() + 0.4).abs() < 1e-9);
        assert_eq!(row("rear_left")["within"], true);
        assert!((row("rear_right")["deviation"].as_f64().unwrap() - 0.9).abs() < 1e-9);
        assert_eq!(row("rear_right")["within"], false);
        let csv = report["inspection_csv"].as_str().unwrap();
        assert_eq!(csv.lines().count(), 5);
        assert!(csv.contains(&format!("\"Inspected\",\"m1\",\"{}\",\"2026-12-10\",\"rear_right\",\"mm\",\"65.000000\",\"65.900000\",\"0.900000\",\"0.500000\",\"false\"", "a".repeat(64))));

        // A design edit leaves the record's design values and deviations as measured.
        let mut edited = normalized.clone();
        edited["geometry"]["head_angle"] = json!(70.5);
        let edited = run("document.normalize", json!({"document":edited}), &resources).unwrap()
            ["document"]
            .clone();
        let after = run("frame.workshop", json!({"document":edited}), &resources).unwrap();
        assert_eq!(
            after["inspection"]["records"],
            report["inspection"]["records"]
        );
        assert_eq!(after["inspection"]["design"][0]["value"], json!(70.5));
        let compare = run(
            "document.compare",
            json!({"before":normalized,"after":edited}),
            &resources,
        )
        .unwrap();
        assert!(compare.get("inspection_changed").is_none());
        let mut cleared = edited.clone();
        cleared.as_object_mut().unwrap().remove("inspection");
        let compare = run(
            "document.compare",
            json!({"before":edited,"after":cleared}),
            &resources,
        )
        .unwrap();
        assert_eq!(compare["inspection_changed"], true);
    }

    #[test]
    fn assembly_workshop_reads_the_frame_inspection() {
        let resources = resources();
        let mut document: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-mass.json")).unwrap();
        document["frame"]["inspection"] =
            json!({"records":[record(vec![reading("bb_drop", "mm", 70., 71.25, 1.)])]});
        let report = run("frame.workshop", json!({"document":document}), &resources).unwrap();
        assert_eq!(
            report["inspection"]["records"][0]["readings"][0]["deviation"],
            json!(1.25)
        );
        document["frame"]["inspection"]["records"][0]["readings"][0]["unit"] = json!("deg");
        assert!(run("frame.workshop", json!({"document":document}), &resources).is_err());
    }

    #[test]
    fn the_loader_rejects_malformed_records_and_drops_an_empty_list() {
        let ok = reading("reach", "mm", 380., 381., 1.);
        let bad = [
            json!({"records":[record(vec![ok.clone()])],"extra":1}),
            json!({"records":[{"id":"m1","revision":"A".repeat(64),"readings":[ok]}]}),
            json!({"records":[record(vec![])]}),
            json!({"records":[record(vec![reading("reach", "deg", 380., 381., 1.)])]}),
            json!({"records":[record(vec![reading("wheelbase", "mm", 1., 1., 1.)])]}),
            json!({"records":[record(vec![reading("reach", "mm", 1., 1., -0.1)])]}),
            json!({"records":[record(vec![reading("reach", "mm", 1., 1., 1.), reading("reach", "mm", 1., 1., 1.)])]}),
            json!({"records":[record(vec![reading("reach", "mm", 1., 1., 1.)]), record(vec![reading("stack", "mm", 1., 1., 1.)])]}),
            json!({"records":[{"id":"m1","revision":"a".repeat(64),"note":"two\nlines","readings":[reading("reach", "mm", 1., 1., 1.)]}]}),
        ];
        for value in bad {
            assert!(read(&value).is_err(), "{value}");
        }
        let resources = resources();
        let mut document = projects::new("road", None, &resources).unwrap();
        document["inspection"] = json!({"records":[]});
        let normalized = run(
            "document.normalize",
            json!({"document":document}),
            &resources,
        )
        .unwrap();
        assert!(normalized["document"].get("inspection").is_none());
    }
}
