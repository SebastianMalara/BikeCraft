//! Narrow, user-evidenced checks against published brake mount drawings.
//!
//! One entry point, [`brake_mount_check`], serves the sixteen checks that the
//! Python MCP server exposed as separate `brake_*` tools (decision U4). The
//! maths and the JSON it returns are the same, including the decimal-exact
//! interval comparisons. "Same" means equal JSON values (types, numbers and text, with the same
//! refusals): object key order is not kept, as no JSON client depends on it. Pure: no files, no network.

mod flat;
mod input;
mod num;
mod single;

use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

use num::Dec;

/// The message a client got from the Python tools when the arguments did not validate.
pub const INVALID_ARGUMENTS: &str =
    "BikeCraft tool failed. Check the inputs or local server log and retry.";

/// The `check` values of [`brake_mount_check`]: the old tool names.
pub const CHECKS: [&str; 16] = [
    "brake_boss_spacing_check",
    "brake_paul_racer_reach_check",
    "brake_bolt_projection_check",
    "brake_post_mount_thread_check",
    "brake_rear_flat_mount_height",
    "brake_rear_flat_mount_thickness",
    "brake_rear_flat_mount_lateral",
    "brake_front_flat_thru_slots",
    "brake_front_flat_mount_bracket",
    "brake_rear_flat_mount_report",
    "brake_is_rear_mount_report",
    "brake_is_fork_hole_check",
    "brake_is_fork_thickness_check",
    "brake_is_fork_axle_check",
    "brake_post_mount_lateral_check",
    "brake_zipp_rotor_seat_check",
];

/// Runs one brake check on the arguments the old tool took.
///
/// `Err` carries a message that is safe to show: either the specific refusal of
/// a measurement (as the Python tool worded it) or [`INVALID_ARGUMENTS`].
pub fn brake_mount_check(check: &str, inputs: &Value) -> Result<Value, String> {
    match check {
        "brake_boss_spacing_check" => single::boss_spacing(arguments(inputs)?),
        "brake_paul_racer_reach_check" => single::paul_racer_reach(arguments(inputs)?),
        "brake_bolt_projection_check" => single::bolt_projection(arguments(inputs)?),
        "brake_post_mount_thread_check" => single::post_mount_thread_depth(arguments(inputs)?),
        "brake_rear_flat_mount_height" => flat::height(arguments(inputs)?),
        "brake_rear_flat_mount_thickness" => flat::thickness(arguments(inputs)?),
        "brake_rear_flat_mount_lateral" => flat::lateral(arguments(inputs)?),
        "brake_front_flat_thru_slots" => single::front_flat_thru_slots(arguments(inputs)?),
        "brake_front_flat_mount_bracket" => flat::front_bracket(arguments(inputs)?),
        "brake_rear_flat_mount_report" => flat::rear_report(arguments(inputs)?),
        "brake_is_rear_mount_report" => single::rear_is_report(arguments(inputs)?),
        "brake_is_fork_hole_check" => single::is_fork_hole(arguments(inputs)?),
        "brake_is_fork_thickness_check" => single::is_fork_lug_thickness(arguments(inputs)?),
        "brake_is_fork_axle_check" => flat::is_fork_axle(arguments(inputs)?),
        "brake_post_mount_lateral_check" => single::post_mount_lateral(arguments(inputs)?),
        "brake_zipp_rotor_seat_check" => single::zipp_rotor_seat(arguments(inputs)?),
        _ => Err("Unknown BikeCraft tool. Check the tool list and retry.".to_owned()),
    }
}

/// The arguments of one check, read the way pydantic read the Python tool's parameters.
trait Arguments: DeserializeOwned {
    /// The parameters that hold a model (an object): a positional array is refused there. An argument
    /// the check does not have is ignored, whatever it holds.
    const MODELS: &'static [&'static str] = &[];
}

/// The tool arguments as one object (or null for none), already decoded by the MCP side: core takes
/// structured values only, so a string that holds JSON stays a string (FastMCP's decoding of such
/// strings is `bikecraft-core-cli`'s `fastmcp` module, which the registration step calls first).
fn arguments<T: Arguments>(inputs: &Value) -> Result<T, String> {
    let object = match inputs {
        Value::Null => Map::new(),
        Value::Object(map) => map.clone(),
        _ => return Err(INVALID_ARGUMENTS.to_owned()),
    };
    if T::MODELS.iter().any(|name| {
        object
            .get(*name)
            .is_some_and(|value| !arrays_are_coordinates(value, name))
    }) {
        return Err(INVALID_ARGUMENTS.to_owned());
    }
    T::deserialize(Value::Object(object)).map_err(|_| INVALID_ARGUMENTS.to_owned())
}

/// Serde would read an array as a model's fields in order; pydantic refuses that. Inside a model the
/// only arrays are coordinate triples, and a field the model does not know is refused anyway.
fn arrays_are_coordinates(value: &Value, key: &str) -> bool {
    match value {
        Value::Array(_) => matches!(key, "point_mm" | "direction" | "outward_normal"),
        Value::Object(map) => map
            .iter()
            .all(|(key, value)| arrays_are_coordinates(value, key)),
        _ => true,
    }
}

pub(crate) type Check = Result<Value, String>;
type Interval = (Dec, Dec);

// ---- sources ----------------------------------------------------------------------------------

const MTB_URL: &str =
    "https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/mtb/2024-mtb-frame-fit-specifications.pdf";
const ROAD_URL: &str =
    "https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/road/2024-road-frame-fit-specifications.pdf";

/// `{**base, **extra}`.
fn merged(base: Value, extra: Value) -> Value {
    let (Value::Object(mut map), Value::Object(more)) = (base, extra) else {
        unreachable!("sources are objects")
    };
    map.extend(more);
    Value::Object(map)
}

fn shorty_source() -> Value {
    json!({
        "manufacturer": "SRAM", "product": "Shorty Ultimate",
        "title": "2024 MTB Components Frame Fit Specifications", "document": "GEN.0000000007996",
        "revision": "C", "page": 137, "url": MTB_URL,
        "pdf_sha256": "3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b",
    })
}

fn flat_mount_source() -> Value {
    json!({
        "manufacturer": "SRAM", "title": "Disc Brake Caliper Mounting Specifications for Road and MTB",
        "document": "GEN.0000000005232", "revision": "V", "year": 2025, "page": 3,
        "figure": "Flat Mount Frame and Thru Bolt Fork",
        "url": "https://www.sram.com/globalassets/document-hierarchy/frame-fit-specifications/aftermarket/disc-brake-caliper-mounting-specifications-for-road-and-mtb.pdf#page=3",
        "pdf_sha256": "4d5e2aeaab3bb93364ba749e44006d961dbee9fc188479939fe2e379c5bee93e",
    })
}

fn post_mount_source() -> Value {
    json!({
        "manufacturer": "SRAM", "title": "2024 MTB Components Frame Fit Specifications",
        "document": "GEN.0000000007996", "revision": "C", "year": 2026, "page": 130,
        "figure": "Post Mount Frame Specification", "url": format!("{MTB_URL}#page=130"),
        "pdf_sha256": "3653acb46a065a70aba9cacfc12656fd6e75f6133ae5fb29519d55defac7fe8b",
    })
}

fn rear_flat_height_source() -> Value {
    merged(
        post_mount_source(),
        json!({
            "page": 131, "figure": "Flat Mount Thru Bolt Frame Specification", "dimension": "A",
            "url": format!("{MTB_URL}#page=131"),
        }),
    )
}

fn rear_flat_thickness_source() -> Value {
    merged(
        rear_flat_height_source(),
        json!({ "dimension": "Rear mount thickness, section Z–Z" }),
    )
}

fn rear_flat_lateral_source() -> Value {
    merged(rear_flat_height_source(), json!({ "dimension": "C" }))
}

fn slot_spacing_source() -> Value {
    merged(
        rear_flat_height_source(),
        json!({ "dimension": "Slot spacing (boxed basic dimension)" }),
    )
}

fn is_fork_source() -> Value {
    merged(
        post_mount_source(),
        json!({
            "page": 129, "figure": "International Standard Fork Mount", "url": format!("{MTB_URL}#page=129"),
        }),
    )
}

fn rear_is_source() -> Value {
    json!({
        "manufacturer": "Shimano", "title": "2020–2021 Technical Information",
        "revision": "3.4, 2020-08-19", "figure": "C-074",
        "host": "Alex Meade Bikeworks, archived manufacturer pages",
        "url": REAR_IS_URL,
        "pdf_sha256": "542278ea238c29f37b9176427b823b342e51ce943ffea2825d1736ee58784c58",
    })
}

const REAR_IS_URL: &str =
    "https://alexmeadetools.com/wp-content/uploads/2022/02/Website-Disc-Mount-Fixture-Instructions-with-Shimano-Drawings-2022-.pdf";

fn paul_racer_source() -> Value {
    json!({
        "manufacturer": "Paul Component Engineering", "product": "Racer Center Mount",
        "title": "Racer product specification", "revision": null, "accessed": "2026-11-09",
        "url": "https://www.paulcomp.com/shop/components/brakes/center-pull-brakes/racer/",
    })
}

fn front_bracket_source() -> Value {
    json!({
        "manufacturer": "SRAM", "title": "2024 Road Components Frame Fit Specifications",
        "document": "GEN.0000000007844", "revision": "J", "year": 2026, "page": 83,
        "figure": "Flat Mount Fork with Front Bracket Specification",
        "url": format!("{ROAD_URL}#page=83"),
        "pdf_sha256": "1a3b44a34032a82c6810bf60acc847e1814964a483197335f211b151d32da00a",
    })
}

fn front_post_mount_source() -> Value {
    merged(
        front_bracket_source(),
        json!({
            "page": 89, "figure": "Post Mount Fork Specification", "url": format!("{ROAD_URL}#page=89"),
        }),
    )
}

fn front_thru_slots_source() -> Value {
    merged(
        front_bracket_source(),
        json!({
            "page": 84, "figure": "Flat Mount Thru Bolt Fork Specification", "url": format!("{ROAD_URL}#page=84"),
        }),
    )
}

fn zipp_source() -> Value {
    merged(
        front_bracket_source(),
        json!({
            "manufacturer": "SRAM / Zipp", "page": 121,
            "figure": "Zipp Hubs with ISO 6 Bolt Disc Brake Mount — Rear Hub Specifications",
            "dimension": "D", "url": format!("{ROAD_URL}#page=121"),
        }),
    )
}

// ---- shared measurement helpers -----------------------------------------------------------------

fn dec_range(low: &str, high: &str) -> (Dec, Dec) {
    (Dec::lit(low), Dec::lit(high))
}

fn floats(values: &[&Dec]) -> Value {
    Value::Array(values.iter().map(|d| json!(d.to_f64())).collect())
}

fn interval_json(interval: &Option<Interval>) -> Value {
    interval
        .as_ref()
        .map_or(Value::Null, |(low, high)| floats(&[low, high]))
}

/// A JSON number written as a Python literal: integer when it has no dot.
fn number(literal: &str) -> Value {
    literal.parse::<i64>().map_or_else(
        |_| json!(literal.parse::<f64>().unwrap_or(f64::NAN)),
        |n| json!(n),
    )
}

/// `_measurement_interval`: validates a declared reading and returns value ± uncertainty.
fn measurement_interval(
    field: &str,
    value: Option<f64>,
    uncertainty: Option<f64>,
    evidence: Option<&str>,
    signed: bool,
    allow_zero: bool,
) -> Result<Option<Interval>, String> {
    let minimum = if signed { -1000.0 } else { 0.0 };
    for (name, reading, lower) in [
        (field, value, minimum),
        ("uncertainty_mm", uncertainty, 0.0),
    ] {
        if reading.is_some_and(|v| !(lower..=1000.0).contains(&v)) {
            return Err(format!(
                "{name} must be a finite number between {lower} and 1000 mm"
            ));
        }
    }
    if !signed && !allow_zero && value == Some(0.0) {
        return Err(format!("{field} must be positive"));
    }
    if uncertainty.is_some() && value.is_none() {
        return Err(format!("uncertainty_mm requires {field}"));
    }
    if let (false, Some(v), Some(u)) = (signed, value, uncertainty) {
        if allow_zero && u > v {
            return Err("uncertainty interval must remain nonnegative".to_owned());
        }
        if !allow_zero && u >= v {
            return Err("uncertainty interval must remain positive".to_owned());
        }
    }
    if evidence
        .is_some_and(|e| e.trim_matches(input::is_py_space).is_empty() || e.chars().count() > 500)
    {
        return Err(
            "evidence must be a non-empty description of at most 500 characters".to_owned(),
        );
    }
    Ok(match (value, uncertainty) {
        (Some(v), Some(u)) => {
            let (v, u) = (Dec::from_f64(v), Dec::from_f64(u));
            Some((&v - &u, &v + &u))
        }
        _ => None,
    })
}

/// `_classification`: within, outside, or unknown when evidence or an interval is missing or straddles a bound.
fn classification(
    interval: &Option<Interval>,
    has_evidence: bool,
    minimum: &Dec,
    maximum: Option<&Dec>,
) -> &'static str {
    if let (Some((low, high)), true) = (interval, has_evidence) {
        if low >= minimum && maximum.is_none_or(|m| high <= m) {
            return "within";
        }
        if high < minimum || maximum.is_some_and(|m| low > m) {
            return "outside";
        }
    }
    "unknown"
}

/// `_overall_status`: any outside wins, all within is within, otherwise unknown.
fn overall_status<'a>(statuses: impl IntoIterator<Item = &'a str>) -> &'static str {
    let (mut any_outside, mut all_within, mut any) = (false, true, false);
    for status in statuses {
        any = true;
        any_outside |= status == "outside";
        all_within &= status == "within";
    }
    if any_outside {
        "outside"
    } else if any && all_within {
        "within"
    } else {
        "unknown"
    }
}

fn statuses_of(map: &Map<String, Value>) -> Vec<&str> {
    map.values()
        .map(|v| v["status"].as_str().unwrap_or("unknown"))
        .collect()
}

#[cfg(test)]
mod tests;
