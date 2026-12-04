//! Convert user-created Bike Geometry Calculator exports without network access.
use crate::{assembly, projects, CoreError, CoreResult, Resources};
use serde::Serialize;
use serde_json::{json, Map, Value};

const MAX_BYTES: usize = 64_000;
const LINK_FIELDS: [&str; 34] = [
    "offsetX",
    "offsetY",
    "bottomBracketX",
    "bottomBracketY",
    "seatTubeTopCenterX",
    "seatTubeTopCenterY",
    "saddleTopY",
    "saddleBackX",
    "hubY",
    "backHubX",
    "frontHubX",
    "headTubeTopCenterY",
    "headTubeTopCenterX",
    "headTubeBottomCenterY",
    "headTubeBottomCenterX",
    "handlebarTopY",
    "handlebarBackX",
    "hoodsRestTopX",
    "hoodsRestTopY",
    "handlebarDiameter",
    "stemStack",
    "stemAngle",
    "headsetBottomStack",
    "headsetTopStack",
    "saddleLength",
    "saddleStack",
    "saddleAngle",
    "saddleFrontToCenter",
    "seatpostSetback",
    "forkLength",
    "forkRake",
    "crankLength",
    "seatTubeTopToTopTubeCenter",
    "headTubeTopToTopTubeCenter",
];
const LINK_KEYS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGH";

fn bad_file() -> CoreError {
    CoreError::new(
        "bikegeocalc_file",
        "/payload/source",
        "Expected a geometry calculator JSON export with frame coordinates.",
    )
}
fn bad_link() -> CoreError {
    CoreError::new(
        "bikegeocalc_link",
        "/payload/source",
        "The geometry calculator share link is invalid or uses an unsupported format.",
    )
}
fn no_state() -> CoreError {
    CoreError::new(
        "bikegeocalc_no_state",
        "/payload/source",
        "This link contains no measurements. Copy the full share link or use a JSON export.",
    )
}

// Use the share link's five decimal places for the base measurements in both
// formats. JSON also includes measurements that the site calculates from them.
fn source_number(n: f64) -> Option<f64> {
    (n.is_finite() && n.abs() <= 1_000_000.).then(|| {
        let rounded = (n * 100_000.).round() / 100_000.;
        if rounded == 0. {
            0.
        } else {
            rounded
        }
    })
}

fn decode_name(encoded: &str) -> Option<String> {
    let mut name = Vec::new();
    let mut bytes = encoded.bytes();
    while let Some(b) = bytes.next() {
        name.push(match b {
            b'+' => b' ',
            b'%' => {
                let hi = (bytes.next()? as char).to_digit(16)?;
                let lo = (bytes.next()? as char).to_digit(16)?;
                (16 * hi + lo) as u8
            }
            _ => b,
        });
    }
    String::from_utf8(name).ok()
}

fn link_number(raw: &str) -> Option<f64> {
    if !raw
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    source_number(raw.parse().ok()?)
}

fn link_record(fragment: &str) -> Option<(Map<String, Value>, &str)> {
    // The decimal prefix counts ASCII bytes in the URL-encoded name. A name
    // can start with digits, so try prefix widths and check the whole record.
    for width in 1..=4 {
        let Some(prefix) = fragment.get(..width) else {
            break;
        };
        if !prefix.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        let length: usize = prefix.parse().ok()?;
        let Some((encoded, rest)) = fragment.get(width..)?.split_at_checked(length) else {
            continue;
        };
        let Some(name) = decode_name(encoded) else {
            continue;
        };
        if let Some((fields, tail)) = link_measurements(rest) {
            let mut record = fields;
            record.insert("name".into(), json!(name));
            return Some((record, tail));
        }
    }
    None
}

fn link_measurements(mut rest: &str) -> Option<(Map<String, Value>, &str)> {
    let mut record = Map::new();
    for (&key, field) in LINK_KEYS.iter().zip(LINK_FIELDS) {
        rest = rest.strip_prefix(key as char)?;
        let end = rest.find(|c: char| c.is_ascii_alphabetic())?;
        record.insert(field.into(), json!(link_number(&rest[..end])?));
        rest = &rest[end..];
    }
    Some((record, rest.strip_prefix('Z')?))
}

fn read_link(source: &str) -> CoreResult<(Map<String, Value>, bool)> {
    let (scheme, address) = source.split_once("://").ok_or_else(bad_link)?;
    let (page, fragment) = address.split_once('#').unwrap_or((address, ""));
    let page = page.split_once('?').map_or(page, |(page, _)| page);
    let host = page.strip_suffix('/').unwrap_or(page);
    if !["https", "http"]
        .iter()
        .any(|item| scheme.eq_ignore_ascii_case(item))
        || !["www.bikegeocalc.com", "bikegeocalc.com"]
            .iter()
            .any(|item| host.eq_ignore_ascii_case(item))
    {
        return Err(bad_link());
    }
    if !fragment.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return Err(no_state());
    }
    let (record, tail) = link_record(fragment).ok_or_else(bad_link)?;
    if !tail.is_empty() && !link_record(tail).is_some_and(|(_, extra)| extra.is_empty()) {
        return Err(bad_link());
    }
    Ok((record, !tail.is_empty()))
}

fn read_file(source: &str) -> CoreResult<Map<String, Value>> {
    let record: Map<String, Value> =
        serde_json::from_str(source.trim_start_matches('\u{feff}')).map_err(|_| bad_file())?;
    let mut fields = Map::new();
    for field in LINK_FIELDS {
        if let Some(raw) = record.get(field) {
            let value = raw.as_f64().and_then(source_number).ok_or_else(bad_file)?;
            fields.insert(field.into(), json!(value));
        }
    }
    if let Some(name) = record.get("name") {
        fields.insert("name".into(), json!(name.as_str().ok_or_else(bad_file)?));
    }
    Ok(fields)
}

type Point = [f64; 2];

struct Measurements(Map<String, Value>);
impl Measurements {
    fn get(&self, name: &str) -> Option<f64> {
        self.0.get(name).and_then(Value::as_f64)
    }

    fn point(&self, x: &str, y: &str) -> Option<Point> {
        Some([self.get(x)?, self.get(y)?])
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[derive(Default)]
struct Review {
    read: Vec<Dimension>,
    derived: Vec<Dimension>,
}

#[derive(Serialize)]
struct Dimension {
    field: &'static str,
    value: f64,
    unit: &'static str,
}

impl Review {
    fn direct(
        &mut self,
        data: &Measurements,
        from: &'static str,
        field: &'static str,
        unit: &'static str,
        changes: &mut Value,
    ) {
        if let Some(value) = data.get(from) {
            self.read.push(Dimension { field, value, unit });
            changes[field] = json!(value);
        }
    }

    fn derive(&mut self, field: &'static str, value: f64, unit: &'static str, changes: &mut Value) {
        self.derived.push(Dimension { field, value, unit });
        changes[field] = json!(value);
    }
}

fn frame_changes(data: &Measurements, review: &mut Review) -> Option<(Value, f64)> {
    let bb = data.point("bottomBracketX", "bottomBracketY")?;
    let top = data.point("headTubeTopCenterX", "headTubeTopCenterY")?;
    let bottom = data.point("headTubeBottomCenterX", "headTubeBottomCenterY")?;
    let seat = data.point("seatTubeTopCenterX", "seatTubeTopCenterY")?;
    let rear = data.point("backHubX", "hubY")?;
    let [reach, stack] = sub(top, bb);
    let [hx, hz] = sub(top, bottom);
    let [sx, sz] = sub(seat, bb);
    let [rx, drop] = sub(rear, bb);
    let radius = rear[0] - data.get("offsetX").unwrap_or(0.);
    let head_angle = hz.atan2(-hx);
    let mut changes = json!({});
    for (field, value, unit) in [
        ("reach", reach, "mm"),
        ("stack", stack, "mm"),
        ("head_angle", head_angle.to_degrees(), "deg"),
        ("head_length", hx.hypot(hz), "mm"),
        ("seat_angle", sz.atan2(-sx).to_degrees(), "deg"),
        ("seat_length", sx.hypot(sz), "mm"),
        ("chainstay", rx.hypot(drop), "mm"),
        ("bb_drop", drop, "mm"),
    ] {
        review.derive(field, value, unit, &mut changes);
    }
    review.derived.push(Dimension {
        field: "wheel_radius",
        value: radius,
        unit: "mm",
    });
    for (source, field) in [
        ("headsetBottomStack", "lower_headset_stack"),
        ("forkRake", "fork_offset"),
        ("headTubeTopToTopTubeCenter", "top_joint_inset"),
        ("seatTubeTopToTopTubeCenter", "seat_joint_inset"),
    ] {
        review.direct(data, source, field, "mm", &mut changes);
    }
    if let Some((axial, rake)) = data.get("forkLength").zip(data.get("forkRake")) {
        // Bike Geometry Calculator measures along the steerer before applying
        // rake. BikeCraft stores the straight crown-to-axle distance.
        review.read.push(Dimension {
            field: "fork_axial_length",
            value: axial,
            unit: "mm",
        });
        review.derive("fork_length", axial.hypot(rake), "mm", &mut changes);
    }
    // The export describes the outside of the tire. Use the largest common
    // drop-bar/compact rim with enough room for BikeCraft's tire envelope.
    let bsd = [
        622., 584., 559., 507., 451., 406., 349., 305., 254., 203., 152.,
    ]
    .into_iter()
    .find(|bsd| {
        let tire_height = radius - bsd / 2.;
        tire_height > 10. && tire_height < 150.
    })?;
    for side in ["front", "rear"] {
        changes[format!("{side}_bsd")] = json!(bsd);
        changes[format!("{side}_tire_height")] = json!(radius - bsd / 2.);
    }

    Some((changes, head_angle))
}

fn cockpit_changes(data: &Measurements, head_angle: f64, review: &mut Review) -> Value {
    let mut changes = json!({});
    for (source, field) in [
        ("handlebarDiameter", "handlebar_clamp_diameter_mm"),
        ("stemStack", "stem_clamp_height_mm"),
        ("headsetTopStack", "upper_headset_stack_mm"),
    ] {
        review.direct(data, source, field, "mm", &mut changes);
    }
    if let Some(angle) = data.get("stemAngle") {
        review.derive("stem_angle_deg", -angle, "deg", &mut changes);
    }
    if let Some(diameter) = changes["handlebar_clamp_diameter_mm"].as_f64() {
        changes["stem_bar_clamp_diameter_mm"] = json!(diameter);
    }
    let bar = data.point("handlebarBackX", "handlebarTopY");
    let hoods = data.point("hoodsRestTopX", "hoodsRestTopY");
    if let Some((bar, diameter)) = bar.zip(data.get("handlebarDiameter")) {
        let center = [bar[0] + diameter / 2., bar[1] - diameter / 2.];
        let head = data
            .point("headTubeTopCenterX", "headTubeTopCenterY")
            .expect("validated head position");
        if let Some(angle) = changes["stem_angle_deg"].as_f64().map(f64::to_radians) {
            let (sin, cos) = head_angle.sin_cos();
            let delta = sub(center, head);
            let stem = dot(delta, [sin, cos]) / angle.cos();
            review.derive("stem_length_mm", stem, "mm", &mut changes);
            if let Some((clamp, upper)) = data.get("stemStack").zip(data.get("headsetTopStack")) {
                let spacers = dot(delta, [-cos, sin]) - stem * angle.sin() - clamp / 2. - upper;
                // Rounded source coordinates put some nominal zero spacers just below zero.
                let spacers = if spacers.abs() < 0.0001 { 0. } else { spacers };
                review.derive("spacer_stack_mm", spacers, "mm", &mut changes);
            }
        }
        if let Some(hoods) = hoods {
            let [x, z] = sub(hoods, center);
            changes["handlebar_kind"] = json!("drop");
            // BikeCraft's generic hood proxy is at 80% of modeled bar reach.
            // Retain the source contact point by offsetting that proxy.
            let drop_reach = crate::frontend::FrontEnd::default().drop_reach_mm;
            let hood_offset = x - 0.8 * drop_reach;
            changes["hand_offset_x_mm"] = json!(hood_offset);
            changes["hand_offset_z_mm"] = json!(z);
            review.derived.extend([
                Dimension {
                    field: "hood_reach",
                    value: x,
                    unit: "mm",
                },
                Dimension {
                    field: "hood_rise",
                    value: z,
                    unit: "mm",
                },
            ]);
        }
    }
    changes
}

fn seating_changes(data: &Measurements, review: &mut Review) -> Value {
    let mut changes = json!({});
    for (source, field) in [
        ("saddleLength", "saddle_length_mm"),
        ("saddleStack", "rail_to_top_mm"),
        ("seatpostSetback", "post_setback_mm"),
    ] {
        review.direct(data, source, field, "mm", &mut changes);
    }
    let tilt = data.get("saddleAngle").map(|angle| -angle);
    if let Some(tilt) = tilt {
        review.derive("saddle_tilt_deg", tilt, "deg", &mut changes);
    }
    let saddle = data.point("saddleBackX", "saddleTopY");
    let lengths = data
        .get("saddleLength")
        .zip(data.get("saddleFrontToCenter"));
    if let Some((saddle, (length, front))) = saddle.zip(lengths) {
        let bb = data
            .point("bottomBracketX", "bottomBracketY")
            .expect("validated BB position");
        let seat = data
            .point("seatTubeTopCenterX", "seatTubeTopCenterY")
            .expect("validated seat position");
        let [sx, sz] = sub(seat, bb);
        let seat_length = sx.hypot(sz);
        let axis = [sx / seat_length, sz / seat_length];
        let angle = tilt.unwrap_or(0.).to_radians();
        let (sin, cos) = angle.sin_cos();
        let defaults = crate::seating::Seating::default();
        let setback = changes["post_setback_mm"]
            .as_f64()
            .unwrap_or(defaults.post_setback_mm);
        let rail_stack = changes["rail_to_top_mm"]
            .as_f64()
            .unwrap_or(defaults.rail_to_top_mm);
        let reference = [saddle[0] + (length - front) * cos, saddle[1]];
        let [x, z] = sub(reference, seat);
        let dx = x + setback + rail_stack * sin;
        let dz = z - rail_stack * cos;
        // Solve post exposure and rail slide independently of the frame angle.
        let exposure = (dz * cos - dx * sin) / (axis[1] * cos - axis[0] * sin);
        review.derive("exposed_length_mm", exposure, "mm", &mut changes);
        review.derive(
            "saddle_fore_aft_mm",
            (dx - axis[0] * exposure) / cos,
            "mm",
            &mut changes,
        );
        let [x, z] = sub(reference, bb);
        review.derived.extend([
            Dimension {
                field: "saddle_reference_x",
                value: x,
                unit: "mm",
            },
            Dimension {
                field: "saddle_reference_z",
                value: z,
                unit: "mm",
            },
        ]);
    }
    changes
}

pub(crate) fn import(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let kind = payload["kind"]
        .as_str()
        .ok_or_else(|| CoreError::validation("Expected file or link"))?;
    let input = payload["source"]
        .as_str()
        .ok_or_else(|| CoreError::validation("Expected source text"))?;
    let invalid = match kind {
        "file" => bad_file,
        "link" => bad_link,
        _ => return Err(CoreError::validation("Expected file or link")),
    };
    if input.len() > MAX_BYTES {
        return Err(CoreError::new(
            "bikegeocalc_size",
            "/payload/source",
            "The import exceeds 64 kB.",
        ));
    }
    let input = input.trim();
    let (fields, shadow) = if kind == "file" {
        (read_file(input)?, false)
    } else {
        read_link(input)?
    };
    let data = Measurements(fields);
    let source_name = data
        .0
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let name = source_name.unwrap_or("Imported geometry");
    if name.chars().count() > 200 || name.chars().any(char::is_control) {
        return Err(invalid());
    }

    let mut review = Review::default();
    let (mut changes, head_angle) = frame_changes(&data, &mut review).ok_or_else(invalid)?;
    let mut frame = projects::new("road", Some(name), resources)?;
    changes["source_id"] = json!("user-bikegeocalc");
    frame = projects::apply_geometry(&frame, &json!({ "changes": changes }), resources)?;
    for item in review.read.iter().chain(&review.derived) {
        if changes.get(item.field).is_some() {
            frame["evidence"][item.field] =
                json!({"basis":"imported","reference":"bikegeocalc.com","note":""});
        }
    }
    frame["evidence"]["source_id"] =
        json!({"basis":"imported","reference":"bikegeocalc.com","note":""});
    frame["evidence"]["name"] = if source_name.is_some() {
        json!({"basis":"imported","reference":"bikegeocalc.com","note":""})
    } else {
        json!({"basis":"assumed","reference":null,"note":"No project name in the source."})
    };
    for field in [
        "front_bsd",
        "rear_bsd",
        "front_tire_height",
        "rear_tire_height",
    ] {
        frame["evidence"][field] = json!({"basis":"assumed","reference":"bikegeocalc.com","note":
            "Tire height combines the imported outer wheel radius with an assumed rim diameter."});
    }
    let assumed_fields: Vec<_> = frame["evidence"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(field, item)| (item["basis"] == "assumed").then_some(field.clone()))
        .collect();
    let bsd = frame["geometry"]["front_bsd"].clone();
    let front = cockpit_changes(&data, head_angle, &mut review);
    let seating = seating_changes(&data, &mut review);
    let mut drive = json!({});
    review.direct(&data, "crankLength", "crank_length_mm", "mm", &mut drive);
    let mut document = frame;
    if front != json!({}) {
        document = assembly::add_front_end(&document, &front, resources)?;
    }
    if seating != json!({}) {
        document = assembly::add_seating(&document, &seating, resources)?;
    }
    if drive != json!({}) {
        document = assembly::add_drivetrain(&document, &drive, resources)?;
    }
    Ok(json!({
        "document": document, "read": review.read, "derived": review.derived,
        "assumed_fields": assumed_fields, "assumed_bsd_mm": bsd, "shadow": shadow,
    }))
}
