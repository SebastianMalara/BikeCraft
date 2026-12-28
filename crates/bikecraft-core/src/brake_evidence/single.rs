//! Checks of single declared readings against a published range or nominal value.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::input::{
    BoltProjection, Clocking, Dimension, FrontFlatThruSlots, Hub, IsLug, Mount, Reading,
    RearIsRequest, ThreadDepth,
};
use super::num::Dec;
use super::{
    classification, dec_range, flat_mount_source, floats, front_post_mount_source,
    front_thru_slots_source, interval_json, is_fork_source, measurement_interval, overall_status,
    paul_racer_source, post_mount_source, rear_is_source, shorty_source, statuses_of, zipp_source,
    Arguments, Check, Interval, REAR_IS_URL,
};

const FLAT_MOUNT_CONFIGURATION: &str = "sram_rear_flat_mount_fd0";
const POST_MOUNT_CONFIGURATION: &str = "sram_rear_post_mount";
const FRONT_POST_MOUNT_CONFIGURATION: &str = "sram_front_post_mount";
const IS_FORK_CONFIGURATION: &str = "sram_is_fork_mount";
const ZIPP_CONFIGURATION: &str = "zipp_rear_iso_6_bolt";
const POST_MOUNT_HUBS: [(&str, &str); 4] = [
    ("10x135_qr", "5.7"),
    ("12x142", "9.2"),
    ("12x148_boost", "9.2"),
    ("12x157_super_boost", "9.2"),
];
const ZIPP_HUBS: [(&str, &str); 4] = [
    ("10x135_qr", "15.5"),
    ("12x135_thru_axle", "15.5"),
    ("12x142", "19.0"),
    ("10x135_thru_bolt", "15.5"),
];

/// A declared reading echoed back with its interval.
struct Measured {
    echo: Value,
    interval: Option<Interval>,
    has_evidence: bool,
}

impl Measured {
    fn status(&self, minimum: &Dec, maximum: Option<&Dec>) -> &'static str {
        classification(&self.interval, self.has_evidence, minimum, maximum)
    }
}

fn measured<T: Reading + Serialize + Default + Clone>(
    reading: &Option<T>,
    field: &str,
    signed: bool,
    allow_zero: bool,
) -> Result<Measured, String> {
    let missing = T::default();
    let reading = reading.as_ref().unwrap_or(&missing);
    let (value, uncertainty, evidence) = reading.parts();
    let interval = measurement_interval(field, value, uncertainty, evidence, signed, allow_zero)?;
    let mut echo = serde_json::to_value(reading).unwrap_or_default();
    echo["interval_mm"] = interval_json(&interval);
    Ok(Measured {
        echo,
        interval,
        has_evidence: evidence.is_some(),
    })
}

macro_rules! scalar_args {
    ($name:ident, $value:ident) => {
        #[derive(Deserialize)]
        pub struct $name {
            $value: Option<f64>,
            uncertainty_mm: Option<f64>,
            evidence: Option<String>,
        }

        impl Arguments for $name {}
    };
}

scalar_args!(SpacingArgs, spacing_mm);
scalar_args!(ReachArgs, reach_mm);

/// The fields shared by the two product-page range checks.
fn scalar_check(
    field: &str,
    (value, uncertainty, evidence): (Option<f64>, Option<f64>, Option<String>),
    range: (&str, &str),
) -> Result<(Value, &'static str), String> {
    let interval =
        measurement_interval(field, value, uncertainty, evidence.as_deref(), false, false)?;
    let status = classification(
        &interval,
        evidence.is_some(),
        &Dec::lit(range.0),
        Some(&Dec::lit(range.1)),
    );
    let echo = json!({ field: value, "uncertainty_mm": uncertainty, "evidence": evidence, "interval_mm": interval_json(&interval) });
    Ok((echo, status))
}

pub fn boss_spacing(args: SpacingArgs) -> Check {
    let (measurement, status) = scalar_check(
        "spacing_mm",
        (args.spacing_mm, args.uncertainty_mm, args.evidence),
        ("79", "82"),
    )?;
    Ok(json!({
        "check": "sram_shorty_ultimate_boss_spacing",
        "source": shorty_source(),
        "applicability": "SRAM Shorty Ultimate brake; boss centre-to-centre spacing only.",
        "published_range_mm": [79.0, 82.0],
        "measurement": measurement,
        "status": status,
        "scope": "Comparison of user-declared spacing interval only; not verification of the measurement, mounting, rim, pads, cable, mechanical function or product compatibility.",
    }))
}

pub fn paul_racer_reach(args: ReachArgs) -> Check {
    let (measurement, status) = scalar_check(
        "reach_mm",
        (args.reach_mm, args.uncertainty_mm, args.evidence),
        ("57", "72"),
    )?;
    Ok(json!({
        "check": "paul_racer_center_mount_reach",
        "source": paul_racer_source(),
        "datum": "Diagonal from the centre of the mounting bolt to the top edge of the pad.",
        "published_range_mm": [57.0, 72.0],
        "measurement": measurement,
        "status": status,
        "scope": "The current Racer Center Mount product page only. The older instruction drawing gives a different reach range. This checks neither that drawing nor Braze-On, Racer Medium, radial reach, clearance, fit or safe installation.",
    }))
}

#[derive(Deserialize)]
pub struct BoltArgs {
    configuration: Option<String>,
    bolt_1: Option<BoltProjection>,
    bolt_2: Option<BoltProjection>,
}

impl Arguments for BoltArgs {
    const MODELS: &'static [&'static str] = &["bolt_1", "bolt_2"];
}

pub fn bolt_projection(args: BoltArgs) -> Check {
    let applicable = args.configuration.as_deref() == Some(FLAT_MOUNT_CONFIGURATION);
    let mut bolts = Map::new();
    for (name, reading) in [("bolt_1", &args.bolt_1), ("bolt_2", &args.bolt_2)] {
        let m = measured(reading, "projection_mm", true, false)?;
        let status = if applicable {
            m.status(&Dec::int(5), Some(&Dec::int(7)))
        } else {
            "unknown"
        };
        bolts.insert(
            name.into(),
            json!({ "measurement": m.echo, "status": status }),
        );
    }
    let status = overall_status(statuses_of(&bolts));
    Ok(json!({
        "check": "sram_rear_flat_mount_bolt_projection",
        "source": flat_mount_source(),
        "configuration": args.configuration,
        "supported_configuration": FLAT_MOUNT_CONFIGURATION,
        "applicable": applicable,
        "datum": "Along each bolt axis, from the caliper-side mating face of the rear frame boss to the threaded bolt tip, positive toward the caliper, with the bolt seated in the declared FD0 hardware stack.",
        "published_range_mm": [5.0, 7.0],
        "bolts": bolts,
        "status": status,
        "scope": "Comparison of user-declared projection intervals only. Usable thread engagement, bottoming, clamping, compatibility and installation safety are outside this check.",
    }))
}

/// `_complete_thread_depth`: one declared depth against a published minimum.
fn thread_depth(
    reading: &Option<ThreadDepth>,
    minimum: &Dec,
    applicable: bool,
) -> Result<Value, String> {
    let m = measured(reading, "depth_mm", false, true)?;
    let status = if applicable {
        m.status(minimum, None)
    } else {
        "unknown"
    };
    Ok(json!({ "measurement": m.echo, "status": status }))
}

pub(super) fn thread_depths(
    upper: &Option<ThreadDepth>,
    lower: &Option<ThreadDepth>,
    minimum: &Dec,
) -> Result<Map<String, Value>, String> {
    let mut bores = Map::new();
    bores.insert("upper_bore".into(), thread_depth(upper, minimum, true)?);
    bores.insert("lower_bore".into(), thread_depth(lower, minimum, true)?);
    Ok(bores)
}

#[derive(Deserialize)]
pub struct ThreadArgs {
    configuration: Option<String>,
    boss_1: Option<ThreadDepth>,
    boss_2: Option<ThreadDepth>,
}

impl Arguments for ThreadArgs {
    const MODELS: &'static [&'static str] = &["boss_1", "boss_2"];
}

pub fn post_mount_thread_depth(args: ThreadArgs) -> Check {
    let front = args.configuration.as_deref() == Some(FRONT_POST_MOUNT_CONFIGURATION);
    let (profile, source, support) = if front {
        (
            FRONT_POST_MOUNT_CONFIGURATION,
            front_post_mount_source(),
            "front fork boss",
        )
    } else {
        (
            POST_MOUNT_CONFIGURATION,
            post_mount_source(),
            "rear frame boss",
        )
    };
    let applicable = args.configuration.as_deref() == Some(profile);
    let minimum = Dec::int(12);
    let mut bosses = Map::new();
    for (name, reading) in [("boss_1", &args.boss_1), ("boss_2", &args.boss_2)] {
        bosses.insert(name.into(), thread_depth(reading, &minimum, applicable)?);
    }
    let status = overall_status(statuses_of(&bosses));
    Ok(json!({
        "check": format!("{profile}_complete_thread_depth"),
        "source": source,
        "configuration": args.configuration,
        "supported_configuration": profile,
        "applicable": applicable,
        "published_thread_designation": "M6×1–6H",
        "published_minimum_mm": 12.0,
        "datum": format!("Axial span of continuous complete internal thread in each {support}, excluding chamfer and incomplete thread runout."),
        "bosses": bosses,
        "status": status,
        "scope": "Comparison of user-declared complete thread depth intervals only. Drilled hole depth, thread form, bolt engagement, bottoming, torque, geometry, compatibility and installation safety are outside this check.",
    }))
}

#[derive(Deserialize)]
pub struct HoleArgs {
    configuration: Option<String>,
    spacing: Option<Dimension>,
    upper_bore: Option<Dimension>,
    lower_bore: Option<Dimension>,
}

impl Arguments for HoleArgs {
    const MODELS: &'static [&'static str] = &["spacing", "upper_bore", "lower_bore"];
}

pub fn is_fork_hole(args: HoleArgs) -> Check {
    let applicable = args.configuration.as_deref() == Some(IS_FORK_CONFIGURATION);
    let bore_range = dec_range("6.05", "6.35");
    let mut dimensions = Map::new();
    for (name, reading, bounds, datum) in [
        ("spacing", &args.spacing, dec_range("50.90", "51.10"), "Centre-to-centre spacing of the upper and lower bolt holes in the fork-side mounting view."),
        ("upper_bore", &args.upper_bore, bore_range.clone(), "Diameter across the upper bolt bore normal to its axis."),
        ("lower_bore", &args.lower_bore, bore_range, "Diameter across the lower bolt bore normal to its axis."),
    ] {
        let m = measured(reading, "value_mm", false, false)?;
        let status = if applicable { m.status(&bounds.0, Some(&bounds.1)) } else { "unknown" };
        dimensions.insert(name.into(), json!({
            "datum": datum, "published_range_mm": floats(&[&bounds.0, &bounds.1]),
            "measurement": m.echo, "status": status,
        }));
    }
    let status = overall_status(statuses_of(&dimensions));
    Ok(json!({
        "check": "sram_is_fork_hole_dimensions",
        "source": is_fork_source(),
        "configuration": args.configuration,
        "supported_configuration": IS_FORK_CONFIGURATION,
        "applicable": applicable,
        "dimensions": dimensions,
        "status": status,
        "scope": "Comparison of declared hole spacing and bore diameters only. Axle-relative position, axes, mount faces, adapter, rotor and caliper clearance, and installation safety are outside this check.",
    }))
}

#[derive(Deserialize)]
pub struct LugArgs {
    configuration: Option<String>,
    upper_lug: Option<Dimension>,
    lower_lug: Option<Dimension>,
}

impl Arguments for LugArgs {
    const MODELS: &'static [&'static str] = &["upper_lug", "lower_lug"];
}

pub fn is_fork_lug_thickness(args: LugArgs) -> Check {
    let applicable = args.configuration.as_deref() == Some(IS_FORK_CONFIGURATION);
    let bounds = dec_range("3.7", "5.3");
    let mut lugs = Map::new();
    for (name, reading) in [
        ("upper_lug", &args.upper_lug),
        ("lower_lug", &args.lower_lug),
    ] {
        let m = measured(reading, "value_mm", false, false)?;
        let status = if applicable {
            m.status(&bounds.0, Some(&bounds.1))
        } else {
            "unknown"
        };
        lugs.insert(
            name.into(),
            json!({ "measurement": m.echo, "status": status }),
        );
    }
    let status = overall_status(statuses_of(&lugs));
    Ok(json!({
        "check": "sram_is_fork_lug_thickness",
        "source": is_fork_source(),
        "configuration": args.configuration,
        "supported_configuration": IS_FORK_CONFIGURATION,
        "applicable": applicable,
        "datum": "Thickness of each fork mounting lug between its two opposed faces, measured parallel to the bolt-hole axis as shown in the end view.",
        "published_nominal_mm": 4.0,
        "published_tolerance_mm": { "minus": 0.3, "plus": 1.3 },
        "published_range_mm": floats(&[&bounds.0, &bounds.1]),
        "lugs": lugs,
        "status": status,
        "scope": "Comparison of the two user-declared lug thickness intervals only. Hole position, mounting face position and flatness, adapter, rotor, caliper, compatibility and installation safety remain outside this check.",
    }))
}

#[derive(Deserialize)]
pub struct SlotsArgs {
    datums: FrontFlatThruSlots,
}

impl Arguments for SlotsArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

pub fn front_flat_thru_slots(args: SlotsArgs) -> Check {
    let limits = [
        ("overall_width", dec_range("7.2", "8.7")),
        ("minor_dimension", dec_range("5.1", "5.3")),
    ];
    let mut slots = Map::new();
    for (role, slot) in [
        ("upper_slot", &args.datums.upper_slot),
        ("lower_slot", &args.datums.lower_slot),
    ] {
        let mut dimensions = Map::new();
        let readings = [
            slot.as_ref().and_then(|s| s.overall_width.clone()),
            slot.as_ref().and_then(|s| s.minor_dimension.clone()),
        ];
        for ((key, bounds), reading) in limits.iter().zip(&readings) {
            let m = measured(reading, "value_mm", false, false)?;
            dimensions.insert(
                (*key).into(),
                json!({
                    "published_range_mm": floats(&[&bounds.0, &bounds.1]),
                    "measurement": m.echo,
                    "status": m.status(&bounds.0, Some(&bounds.1)),
                }),
            );
        }
        let status = overall_status(statuses_of(&dimensions));
        slots.insert(
            role.into(),
            json!({ "dimensions": dimensions, "status": status }),
        );
    }
    let status = overall_status(statuses_of(&slots));
    Ok(json!({
        "check": "sram_front_flat_thru_slot_dimensions",
        "source": front_thru_slots_source(),
        "datums": args.datums,
        "slots": slots,
        "status": status,
        "scope": "Two rounded slot cross-section dimensions only. Overall width runs end to end, and minor dimension runs between the straight sidewalls. Through-depth, slot position and orientation, GD&T, fastener support, compatibility and safety are outside this check.",
    }))
}

macro_rules! offset_args {
    ($name:ident) => {
        #[derive(Deserialize)]
        pub struct $name {
            configuration: Option<String>,
            hub_standard: Option<String>,
            offset_mm: Option<f64>,
            uncertainty_mm: Option<f64>,
            evidence: Option<String>,
        }

        impl Arguments for $name {}
    };
}

offset_args!(PostLateralArgs);
offset_args!(ZippArgs);

fn hub_row(hubs: &[(&'static str, &'static str)], hub: &Option<String>) -> Option<Dec> {
    hubs.iter()
        .find(|(name, _)| Some(*name) == hub.as_deref())
        .map(|(_, nominal)| Dec::lit(nominal))
}

fn hub_names(hubs: &[(&str, &str)]) -> Value {
    json!(hubs.iter().map(|(name, _)| *name).collect::<Vec<_>>())
}

pub fn post_mount_lateral(args: PostLateralArgs) -> Check {
    let interval = measurement_interval(
        "offset_mm",
        args.offset_mm,
        args.uncertainty_mm,
        args.evidence.as_deref(),
        true,
        false,
    )?;
    let nominal = if args.configuration.as_deref() == Some(POST_MOUNT_CONFIGURATION) {
        hub_row(&POST_MOUNT_HUBS, &args.hub_standard)
    } else {
        None
    };
    let (mut deviation, mut status) = (None, "unknown");
    if let (Some(nominal), Some((low, high)), Some(offset), Some(_)) =
        (&nominal, &interval, args.offset_mm, &args.evidence)
    {
        deviation = Some((&Dec::from_f64(offset) - nominal).to_f64());
        status = if low <= nominal && nominal <= high {
            "nominal_in_interval"
        } else {
            "nominal_outside_interval"
        };
    }
    let mut source = post_mount_source();
    source["dimension"] = "X".into();
    source["section"] = "Y-Y".into();
    Ok(json!({
        "check": "sram_rear_post_mount_lateral_datum",
        "source": source,
        "configuration": args.configuration,
        "supported_configuration": POST_MOUNT_CONFIGURATION,
        "hub_standard": args.hub_standard,
        "supported_hub_standards": hub_names(&POST_MOUNT_HUBS),
        "applicable": nominal.is_some(),
        "datum": "Dimension X normal to the brake-side dropout face shown in section Y-Y, to the two-hole pattern centreline. Positive on the side shown by the drawing; negative on the opposite side.",
        "published_nominal_mm": nominal.as_ref().map(Dec::to_f64),
        "published_linear_tolerance_mm": null,
        "measurement": { "offset_mm": args.offset_mm, "uncertainty_mm": args.uncertainty_mm, "evidence": args.evidence, "interval_mm": interval_json(&interval) },
        "deviation_from_nominal_mm": deviation,
        "status": status,
        "scope": "Comparison with a published nominal location only. This does not evaluate the drawing’s geometric tolerances, rotor plane, hole axes, mounting faces, adapter or fit.",
    }))
}

pub fn zipp_rotor_seat(args: ZippArgs) -> Check {
    let interval = measurement_interval(
        "offset_mm",
        args.offset_mm,
        args.uncertainty_mm,
        args.evidence.as_deref(),
        true,
        false,
    )?;
    let nominal = if args.configuration.as_deref() == Some(ZIPP_CONFIGURATION) {
        hub_row(&ZIPP_HUBS, &args.hub_standard)
    } else {
        None
    };
    let tolerance = Dec::lit("0.2");
    let bounds = nominal.as_ref().map(|n| (n - &tolerance, n + &tolerance));
    let status = bounds.as_ref().map_or("unknown", |(low, high)| {
        classification(&interval, args.evidence.is_some(), low, Some(high))
    });
    Ok(json!({
        "check": "zipp_rear_iso_6_bolt_rotor_seat",
        "source": zipp_source(),
        "configuration": args.configuration,
        "supported_configuration": ZIPP_CONFIGURATION,
        "hub_standard": args.hub_standard,
        "supported_hub_standards": hub_names(&ZIPP_HUBS),
        "applicable": nominal.is_some(),
        "datum": "Axial distance D from the brake-side hub endcap dropout-contact plane to the six-bolt rotor seating face, positive toward the hub centre.",
        "published_nominal_mm": nominal.as_ref().map(Dec::to_f64),
        "published_range_mm": bounds.as_ref().map(|(low, high)| floats(&[low, high])),
        "measurement": { "offset_mm": args.offset_mm, "uncertainty_mm": args.uncertainty_mm, "evidence": args.evidence, "interval_mm": interval_json(&interval) },
        "status": status,
        "scope": "Comparison of the declared hub rotor seating face only. Rotor braking-track centre plane, caliper alignment, mounting tolerance stack-up and installation fit are outside this check.",
    }))
}

#[derive(Deserialize)]
pub struct RearIsArgs {
    request: RearIsRequest,
}

impl Arguments for RearIsArgs {
    const MODELS: &'static [&'static str] = &["request"];
}

fn is_row(
    reading: &Option<Dimension>,
    bounds: &(Dec, Dec),
    datum: &str,
    signed: bool,
) -> Result<Value, String> {
    let m = measured(reading, "value_mm", signed, false)?;
    Ok(json!({
        "datum": datum, "published_range_mm": floats(&[&bounds.0, &bounds.1]),
        "measurement": m.echo, "status": m.status(&bounds.0, Some(&bounds.1)),
    }))
}

fn is_lug(lug: &Option<IsLug>, radius: (Dec, Dec), hub: &(Dec, Dec)) -> Result<Value, String> {
    let lug = lug.clone().unwrap_or_default();
    let mut dimensions = Map::new();
    dimensions.insert(
        "bore".into(),
        is_row(
            &lug.bore,
            &dec_range("6.1", "6.3"),
            "Through-bore diameter normal to its axis.",
            false,
        )?,
    );
    dimensions.insert(
        "axle_radius".into(),
        is_row(
            &lug.axle_radius,
            &radius,
            "Bore centre to rear axle centre in the mounting side view.",
            false,
        )?,
    );
    dimensions.insert(
        "thickness".into(),
        is_row(
            &lug.thickness,
            &dec_range("7", "8"),
            "Lug thickness along the bore axis.",
            false,
        )?,
    );
    dimensions.insert("hub_face_offset".into(), is_row(&lug.hub_face_offset, hub, "Signed distance from hub-side datum K to caliper face J, in the direction shown by C-074.", true)?);
    let status = overall_status(statuses_of(&dimensions));
    Ok(json!({ "dimensions": dimensions, "status": status }))
}

fn clocking_report(mount: Mount, clocking: &Clocking) -> Value {
    let (minimum, maximum) = if mount == Mount::Chainstay {
        (Some(Dec::int(56)), None)
    } else {
        (None, Some(Dec::int(201)))
    };
    let supported = (140.0..=203.0).contains(&clocking.rotor_diameter_mm.0);
    let mut interval = None;
    let mut status = "unknown";
    if let Some(uncertainty) = clocking.uncertainty_deg {
        let (angle, uncertainty) = (
            Dec::from_f64(clocking.angle_i_deg.0),
            Dec::from_f64(uncertainty.0),
        );
        let bounds = (&angle - &uncertainty, &angle + &uncertainty);
        if supported && Dec::int(0) <= bounds.0 && bounds.0 <= bounds.1 && bounds.1 <= Dec::int(360)
        {
            // The Python check passes the stripped note, which is never None here.
            let floor = minimum.clone().unwrap_or_else(|| Dec::int(0));
            status = classification(&Some(bounds.clone()), true, &floor, maximum.as_ref());
        }
        interval = Some(bounds);
    }
    let mut measurement = serde_json::to_value(clocking).unwrap_or_default();
    measurement["interval_deg"] = interval
        .as_ref()
        .map_or(Value::Null, |(low, high)| floats(&[low, high]));
    let mut source = rear_is_source();
    source["figure"] = "C-077".into();
    source["page"] = 10.into();
    source["url"] = format!("{REAR_IS_URL}#page=10").into();
    json!({
        "source": source,
        "datum": "Angle I, as drawn for the selected C-074 mount type.",
        "published_rotor_range_mm": [140, 203],
        "published_minimum_deg": minimum.as_ref().map(Dec::to_f64),
        "published_maximum_deg": maximum.as_ref().map(Dec::to_f64),
        "measurement": measurement,
        "status": status,
    })
}

pub fn rear_is_report(args: RearIsArgs) -> Check {
    let request = args.request;
    let hub = if matches!(request.hub, Hub::Qr135) {
        dec_range("-0.3", "1.3")
    } else {
        dec_range("2.2", "3.8")
    };
    let mut dimensions = Map::new();
    dimensions.insert(
        "spacing".into(),
        is_row(
            &request.spacing,
            &dec_range("50.9", "51.1"),
            "Centre spacing between holes M and N in the mounting side view.",
            false,
        )?,
    );
    dimensions.insert(
        "lug_m".into(),
        is_lug(&request.lug_m, dec_range("78.0", "78.2"), &hub)?,
    );
    dimensions.insert(
        "lug_n".into(),
        is_lug(&request.lug_n, dec_range("39.8", "40.0"), &hub)?,
    );
    let status = overall_status(statuses_of(&dimensions));
    let page = if request.mount == Mount::SeatStay {
        7
    } else {
        8
    };
    let mut source = rear_is_source();
    source["page"] = page.into();
    source["url"] = format!("{REAR_IS_URL}#page={page}").into();
    Ok(json!({
        "check": "shimano_rear_is_mount_dimensions",
        "source": source,
        "mount": request.mount.as_str(),
        "hub": request.hub.as_str(),
        "dimensions": dimensions,
        "status": status,
        "clocking": request.clocking.as_ref().map(|c| clocking_report(request.mount, c)),
        "scope": "Selected archived drawing dimensions and optional angle I with declared uncertainty. Face flatness, caliper envelope, rotor compatibility, adapter and safe installation require separate checks.",
    }))
}
