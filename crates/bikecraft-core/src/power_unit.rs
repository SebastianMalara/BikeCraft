//! Parametric crank-referenced drive housing and battery packaging study.
use crate::{
    accessories::Host,
    assembly,
    cargo::{box_prism, shape_distance, tube_clearance, RackDeck},
    documents,
    geometry::{self, add, norm, scale, sub, unit},
    interfaces::{cross, vector, Vector},
    models::{self, FrameSpec},
    steering::{prism_clearance, Prism},
    CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub(crate) const BATTERY_DIMENSIONS: [(&str, f64, f64); 3] = [
    ("battery_length_mm", 80., 650.),
    ("battery_width_mm", 25., 200.),
    ("battery_height_mm", 25., 250.),
];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DriveKind {
    MidDrive,
    Gearbox,
    MotorGearbox,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum BatteryMount {
    None,
    DowntubeInner,
    DowntubeOuter,
    RearRack,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MountPair {
    unit_mm: Vector,
    frame_mm: Vector,
}

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Configuration {
    kind: DriveKind,
    housing_length_mm: f64,
    housing_width_mm: f64,
    housing_height_mm: f64,
    housing_center_x_mm: f64,
    housing_center_z_mm: f64,
    rotation_deg: f64,
    output_x_mm: f64,
    output_z_mm: f64,
    output_chainline_mm: f64,
    battery_mount: BatteryMount,
    battery_length_mm: f64,
    battery_width_mm: f64,
    battery_height_mm: f64,
    battery_station_pct: f64,
    battery_gap_mm: f64,
    mount_tolerance_mm: f64,
    mount_pairs: Vec<MountPair>,
    source: String,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            kind: DriveKind::MidDrive,
            housing_length_mm: 225.,
            housing_width_mm: 118.,
            housing_height_mm: 136.,
            housing_center_x_mm: 18.,
            housing_center_z_mm: -24.,
            rotation_deg: 0.,
            output_x_mm: 0.,
            output_z_mm: 0.,
            output_chainline_mm: 52.,
            battery_mount: BatteryMount::DowntubeInner,
            battery_length_mm: 310.,
            battery_width_mm: 72.,
            battery_height_mm: 78.,
            battery_station_pct: 55.,
            battery_gap_mm: 8.,
            mount_tolerance_mm: 0.5,
            mount_pairs: Vec::new(),
            source: String::new(),
        }
    }
}

/// Validate the optional project row without requiring its host to exist yet.
/// A later frame edit must leave the saved values repairable in the panel.
pub(crate) fn validate_saved(value: &Value) -> CoreResult<()> {
    if value.as_object().is_none_or(|row| row.len() != 1) || !value["configuration"].is_object() {
        return Err(CoreError::validation("Invalid saved power-unit study"));
    }
    let config: Configuration = serde_json::from_value(value["configuration"].clone())
        .map_err(|error| CoreError::validation(error.to_string()))?;
    config.validate()
}

impl Configuration {
    fn validate(&self) -> CoreResult<()> {
        let battery = !matches!(self.battery_mount, BatteryMount::None);
        for (key, value, lo, hi) in [
            ("housing_length_mm", self.housing_length_mm, 60., 500.),
            ("housing_width_mm", self.housing_width_mm, 40., 250.),
            ("housing_height_mm", self.housing_height_mm, 50., 320.),
            ("housing_center_x_mm", self.housing_center_x_mm, -150., 150.),
            ("housing_center_z_mm", self.housing_center_z_mm, -150., 150.),
            ("rotation_deg", self.rotation_deg, -90., 90.),
            ("output_x_mm", self.output_x_mm, -180., 180.),
            ("output_z_mm", self.output_z_mm, -180., 180.),
            ("output_chainline_mm", self.output_chainline_mm, 15., 120.),
            ("mount_tolerance_mm", self.mount_tolerance_mm, 0.05, 5.),
        ]
        .into_iter()
        .chain(
            battery
                .then_some([
                    ("battery_station_pct", self.battery_station_pct, 0., 100.),
                    ("battery_gap_mm", self.battery_gap_mm, 0., 120.),
                ])
                .into_iter()
                .flatten(),
        )
        .chain(
            battery
                .then(|| {
                    BATTERY_DIMENSIONS
                        .into_iter()
                        .zip([
                            self.battery_length_mm,
                            self.battery_width_mm,
                            self.battery_height_mm,
                        ])
                        .map(|((key, lo, hi), value)| (key, value, lo, hi))
                })
                .into_iter()
                .flatten(),
        ) {
            if !(lo..=hi).contains(&value) {
                let unit = match key {
                    "rotation_deg" => "deg",
                    "battery_station_pct" => "pct",
                    _ => "mm",
                };
                return Err(CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{key}"),
                    format!("{key} must be between {lo} and {hi}"),
                )
                .range(key, lo, hi, true)
                .unit(unit));
            }
        }
        if self.source.chars().count() > 300 {
            return Err(CoreError::validation(
                "Study source must be at most 300 characters",
            ));
        }
        if !matches!(self.mount_pairs.len(), 0 | 2..=8) {
            return Err(CoreError::validation(
                "Declare two to eight mounting point pairs",
            ));
        }
        for (index, pair) in self.mount_pairs.iter().enumerate() {
            if pair
                .unit_mm
                .iter()
                .chain(pair.frame_mm.iter())
                .any(|n| !(-1000. ..=1000.).contains(n))
                || self.mount_pairs[..index].iter().any(|earlier| {
                    norm(sub(earlier.unit_mm, pair.unit_mm)) < 0.1
                        || norm(sub(earlier.frame_mm, pair.frame_mm)) < 0.1
                })
            {
                return Err(CoreError::validation(
                    "Mounting points must be bounded and distinct",
                ));
            }
        }
        Ok(())
    }
}

fn rotated(local: Vector, axes: [Vector; 3]) -> Vector {
    add(
        add(scale(axes[0], local[0]), scale(axes[1], local[1])),
        scale(axes[2], local[2]),
    )
}

fn mounts(config: &Configuration, axes: [Vector; 3]) -> Value {
    let rows: Vec<_> = config
        .mount_pairs
        .iter()
        .enumerate()
        .map(|(i, pair)| {
            let world = rotated(pair.unit_mm, axes);
            let [dx, dy, dz] = sub(world, pair.frame_mm);
            let offset = dx.hypot(dz);
            json!({"index":i+1,"unit_mm":world,"frame_mm":pair.frame_mm,
            "radial_offset_mm":offset,"axial_offset_mm":dy,
            "within_tolerance":offset.hypot(dy) <= config.mount_tolerance_mm})
        })
        .collect();
    let status = if rows.is_empty() {
        "undeclared"
    } else if rows.iter().all(|row| row["within_tolerance"] == true) {
        "aligned"
    } else {
        "mismatch"
    };
    json!({"status":status,"tolerance_mm":config.mount_tolerance_mm,"pairs":rows})
}

fn battery(
    config: &Configuration,
    frame: &Value,
    spec: &FrameSpec,
    document: &Value,
    resources: &Resources,
) -> CoreResult<Option<(Value, Prism, Value)>> {
    let dimensions = [
        config.battery_length_mm,
        config.battery_width_mm,
        config.battery_height_mm,
    ];
    let station = config.battery_station_pct / 100.;
    let (base, axes, host_datum, outward, host, host_kind, face) = match config.battery_mount {
        BatteryMount::None => return Ok(None),
        BatteryMount::DowntubeInner | BatteryMount::DowntubeOuter => {
            let host = Host::for_tube("down_tube", frame, spec, &Value::Null)?;
            let sample = host.sample(host.length() * station)?;
            let x = sample.tangent;
            let y = [0., 1., 0.];
            let z = unit(cross(x, y))?;
            let inner = matches!(config.battery_mount, BatteryMount::DowntubeInner);
            let outward = if inner { z } else { scale(z, -1.) };
            let surface = sample.surface_radius(outward)?;
            let gap = config.battery_gap_mm + if inner { 0. } else { dimensions[2] };
            (
                add(sample.origin, scale(outward, surface + gap)),
                [x, y, z],
                add(sample.origin, scale(outward, surface)),
                outward,
                "down_tube",
                "frame_member",
                if inner {
                    "negative_local_z"
                } else {
                    "positive_local_z"
                },
            )
        }
        BatteryMount::RearRack => {
            if document.get("assembly_version").is_none() || document["rack"].is_null() {
                return Err(CoreError::geometry(
                    "A rear-rack battery requires a configured rear rack",
                ));
            }
            let solved = assembly::solve(document, resources)?;
            let deck = RackDeck::parse(&solved["rack"])?;
            let station_origin = add(
                deck.center,
                scale(deck.axes[0], (station - 0.5) * deck.dimensions[0]),
            );
            let base = add(
                station_origin,
                scale(
                    deck.axes[2],
                    deck.dimensions[2] / 2. + config.battery_gap_mm,
                ),
            );
            let surface = add(station_origin, scale(deck.axes[2], deck.dimensions[2] / 2.));
            (
                base,
                deck.axes,
                surface,
                deck.axes[2],
                "rear_rack",
                "assembly_reference",
                "negative_local_z",
            )
        }
    };
    let (body, prism) = box_prism("battery", base, axes, dimensions);
    let envelope_datum = if face == "positive_local_z" {
        add(base, scale(axes[2], dimensions[2]))
    } else {
        base
    };
    let link = json!({
        "member":"battery","host":host,"host_kind":host_kind,"basis":"nominal_surface_offset",
        "station_pct":config.battery_station_pct,"gap_mm":config.battery_gap_mm,
        "host_datum_mm":host_datum,"outward_axis":outward,
        "member_face":face,"member_datum_mm":envelope_datum,
    });
    Ok(Some((body, prism, link)))
}

fn clearances(
    prism: &Prism,
    frame: &Value,
    spec: &FrameSpec,
    include_top: bool,
) -> CoreResult<Map<String, Value>> {
    let mut rows = Map::new();
    for (role, radius) in [
        (
            "down_tube",
            frame["tubes"]["down_tube"]["stock"]["od"]
                .as_f64()
                .unwrap_or(0.)
                / 2.,
        ),
        ("seat_tube", spec.seat_od / 2.),
    ] {
        if role == "down_tube" && !spec.has_down_tube() {
            continue;
        }
        rows.insert(
            role.into(),
            tube_clearance(prism, role, radius, frame, spec)?,
        );
    }
    if include_top {
        if let Some(od) = frame["tubes"]["top_tube"]["stock"]["od"].as_f64() {
            rows.insert(
                "top_tube".into(),
                tube_clearance(prism, "top_tube", od / 2., frame, spec)?,
            );
        }
    }
    Ok(rows)
}

pub(crate) fn study(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let document = crate::object_member(payload, "document")?;
    let effective = if document.get("assembly_version").is_some() {
        assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&effective)?;
    let config: Configuration = match payload.get("configuration") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| {
            CoreError::new("validation_error", "/payload/configuration", e.to_string())
        })?,
        None => Configuration::default(),
    };
    config.validate()?;
    let frame = geometry::solve(&spec, resources)?;
    let (sin, cos) = config.rotation_deg.to_radians().sin_cos();
    let axes = [[cos, 0., sin], [0., 1., 0.], [-sin, 0., cos]];
    let center = rotated(
        [config.housing_center_x_mm, 0., config.housing_center_z_mm],
        axes,
    );
    let dims = [
        config.housing_length_mm,
        config.housing_width_mm,
        config.housing_height_mm,
    ];
    let (housing, housing_prism) = box_prism(
        "housing",
        sub(center, scale(axes[2], dims[2] / 2.)),
        axes,
        dims,
    );
    let housing_rows = clearances(&housing_prism, &frame, &spec, false)?;
    let mut primitives = vec![housing];
    let mut battery_rows = Map::new();
    let crank_axis = json!({"origin_mm":[0.,0.,0.],"axis":[0.,1.,0.]});
    let mut members = json!({"housing":"power_unit_housing"});
    let mut links = vec![json!({
        "member":"housing","host":"crank_axis","host_kind":"abstract_datum",
        "basis":"crank_referenced_pose","host_datum_mm":crank_axis["origin_mm"],
        "axis":crank_axis["axis"],
    })];
    if let Some((body, prism, link)) = battery(&config, &frame, &spec, document, resources)? {
        members["battery"] = json!("power_unit_battery");
        links.push(link);
        battery_rows = clearances(&prism, &frame, &spec, true)?;
        let mut distance =
            prism_clearance(&prism, |point| shape_distance(point, &housing_prism), 0.5);
        distance["basis"] = json!("oriented_boxes");
        battery_rows.insert("housing".into(), distance);
        primitives.push(body);
    }
    let axle = vector(&frame["points"]["rear_axle"])?;
    let output = rotated(
        [
            config.output_x_mm,
            -config.output_chainline_mm,
            config.output_z_mm,
        ],
        axes,
    );
    Ok(json!({
        "configuration":config, "effective_geometry":effective, "frame_geometry":frame,
        "primitives":primitives, "mounting":mounts(&config,axes),
        "crank_axis":crank_axis,
        "frame_connectivity":{"basis":"nominal_placement_references","members":members,"links":links},
        "output_mm":output,
        "output_to_rear_center_distance_mm":(axle[0]-output[0]).hypot(axle[2]-output[2]),
        "clearance":{"housing":housing_rows,"battery":battery_rows},
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_battery_ignores_disabled_battery_dimensions() {
        let mut config = Configuration {
            battery_mount: BatteryMount::None,
            battery_length_mm: 5000.,
            battery_width_mm: 5000.,
            battery_height_mm: 5000.,
            battery_station_pct: 500.,
            battery_gap_mm: 500.,
            ..Configuration::default()
        };
        assert!(config.validate().is_ok());
        config.battery_mount = BatteryMount::DowntubeInner;
        assert!(config.validate().is_err());
    }
}
