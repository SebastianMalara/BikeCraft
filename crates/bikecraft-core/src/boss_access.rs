//! A declared tool capsule against modeled obstructions at the saved pose.
use crate::{
    interfaces::{add, distance, scale, vector, Vector},
    steering::{
        capsule_distance,
        front_clearance::{box_distance, cylinder_distance, FixedTube},
        status,
    },
    CoreError, CoreResult,
};
use serde::Deserialize;
use serde_json::{json, Value};

struct CageRing<'a> {
    id: &'a str,
    mount: &'a str,
    center: [f64; 3],
    axis: [f64; 3],
    inner: f64,
    outer: f64,
    half: f64,
}

impl CageRing<'_> {
    fn signed_distance(&self, point: [f64; 3]) -> f64 {
        let relative = add(point, scale(self.center, -1.));
        let axial: f64 = relative.iter().zip(self.axis).map(|(a, b)| a * b).sum();
        let radial = distance(relative, scale(self.axis, axial));
        let r = (self.inner - radial).max(radial - self.outer);
        let z = axial.abs() - self.half;
        r.max(0.).hypot(z.max(0.)) + r.max(z).min(0.)
    }
}

enum RackPart {
    Deck {
        center: Vector,
        axes: [Vector; 3],
        dimensions: Vector,
    },
    Rod {
        start: Vector,
        axis: Vector,
        length: f64,
        radius: f64,
    },
}

impl RackPart {
    fn parse(part: &Value) -> CoreResult<Self> {
        match part["kind"].as_str() {
            Some("oriented_box") => Ok(Self::Deck {
                center: vector(&part["center_mm"])?,
                axes: [
                    vector(&part["x_axis"])?,
                    vector(&part["y_axis"])?,
                    vector(&part["z_axis"])?,
                ],
                dimensions: vector(&part["dimensions_mm"])?,
            }),
            Some("cylinder") => {
                let start = vector(&part["start_mm"])?;
                let delta = add(vector(&part["end_mm"])?, scale(start, -1.));
                let length = distance(delta, [0.; 3]);
                let diameter = part["diameter_mm"]
                    .as_f64()
                    .ok_or_else(|| CoreError::geometry("Missing rack rod diameter"))?;
                Ok(Self::Rod {
                    start,
                    axis: scale(delta, 1. / length),
                    length,
                    radius: diameter / 2.,
                })
            }
            _ => Err(CoreError::geometry(
                "Unsupported rear rack obstruction primitive",
            )),
        }
    }

    fn signed_distance(&self, point: Vector) -> f64 {
        match *self {
            Self::Deck {
                center,
                axes,
                dimensions,
            } => box_distance(point, center, axes, dimensions),
            Self::Rod {
                start,
                axis,
                length,
                radius,
            } => cylinder_distance(point, start, axis, length, radius),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolApproach {
    mount_id: String,
    boss_index: usize,
    outward_direction: Vector,
}

impl ToolApproach {
    fn parse(configuration: &Value) -> CoreResult<Option<Self>> {
        let error = |message: &str| {
            CoreError::new(
                "validation_error",
                "/payload/configuration/tool_approach",
                message,
            )
        };
        let Some(value) = configuration
            .get("tool_approach")
            .filter(|value| !value.is_null())
        else {
            return Ok(None);
        };
        let mut approach: Self =
            serde_json::from_value(value.clone()).map_err(|err| error(&err.to_string()))?;
        let mut chars = approach.mount_id.bytes();
        if approach.mount_id.len() > 32
            || !chars.next().is_some_and(|c| c.is_ascii_lowercase())
            || !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || !(1..=3).contains(&approach.boss_index)
        {
            return Err(error("Invalid tool approach boss target"));
        }
        let length = distance(approach.outward_direction, [0.; 3]);
        if !length.is_finite() || (length - 1.).abs() > 1e-6 {
            return Err(error("Tool approach direction must be a unit vector"));
        }
        approach.outward_direction = scale(approach.outward_direction, 1. / length);
        Ok(Some(approach))
    }
}

pub(crate) fn analyze(
    solved: &Value,
    configuration: &Value,
    accessories: &Value,
    head_diameters: Option<[f64; 2]>,
    seat_diameter: Option<f64>,
) -> CoreResult<Value> {
    let field_error = |field, message| {
        CoreError::new(
            "validation_error",
            format!("/payload/configuration/{field}"),
            message,
        )
    };
    let dimension = |field, min, max, message| {
        configuration[field]
            .as_f64()
            .filter(|value| (min..=max).contains(value))
            .ok_or_else(|| field_error(field, message))
    };
    let tool_radius_mm = dimension("tool_radius_mm", 1., 30., "Tool radius must be 1–30 mm")?;
    let approach_length_mm = dimension(
        "approach_length_mm",
        5.,
        300.,
        "Approach length must be 5–300 mm",
    )?;
    let flag = |field| {
        configuration
            .get(field)
            .map(|value| {
                value
                    .as_bool()
                    .ok_or_else(|| field_error(field, "Expected true or false"))
            })
            .transpose()
            .map(|value| value.unwrap_or(false))
    };
    let include_frame_tubes = flag("include_frame_tubes")?;
    let include_seat_tube = flag("include_seat_tube")?;
    let include_cage_rings = flag("include_cage_rings")?;
    let include_rear_rack = flag("include_rear_rack")?;
    let approach = ToolApproach::parse(configuration)?;
    let seat = match seat_diameter {
        Some(diameter) => FixedTube::seat(&solved["geometry"], diameter)?,
        None => None,
    };
    let tubes = match head_diameters {
        Some(diameters) => FixedTube::frame(&solved["geometry"], diameters)?,
        None => Vec::new(),
    };
    if let Some(field) = configuration
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.keys())
        .find(|key| {
            !matches!(
                key.as_str(),
                "tool_radius_mm"
                    | "approach_length_mm"
                    | "include_frame_tubes"
                    | "include_seat_tube"
                    | "include_cage_rings"
                    | "include_rear_rack"
                    | "tool_approach"
            )
        })
    {
        return Err(field_error(field, "Unknown boss access field"));
    }
    let bottles = solved["accessories"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["kind"] == "cylinder")
        .map(|part| {
            let start = vector(&part["start_mm"])?;
            let delta = add(vector(&part["end_mm"])?, scale(start, -1.));
            let length = distance(delta, [0.; 3]);
            Ok((
                part["id"].as_str().unwrap_or("").to_owned(),
                start,
                scale(delta, 1. / length),
                length,
                part["diameter_mm"].as_f64().unwrap_or(0.) / 2.,
            ))
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let mut rings = Vec::new();
    let mut rails = Vec::new();
    if include_cage_rings {
        for part in solved["accessories"]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let id = part["id"].as_str().unwrap_or("");
            let mount = part["mount_id"].as_str().unwrap_or("");
            let role = id.strip_prefix(mount).unwrap_or("");
            match (part["kind"].as_str(), role) {
                (Some("annulus"), "_cage_1" | "_cage_2") => rings.push(CageRing {
                    id,
                    mount,
                    center: vector(&part["center_mm"])?,
                    axis: vector(&part["axis"])?,
                    inner: part["inner_radius_mm"].as_f64().unwrap_or(0.),
                    outer: part["outer_radius_mm"].as_f64().unwrap_or(0.),
                    half: part["thickness_mm"].as_f64().unwrap_or(0.) / 2.,
                }),
                (Some("oriented_box"), "_rail") => rails.push(json!({
                    "rail_id": id, "mount_id": mount, "status": "not_evaluated",
                    "reason": "rail_fastener_openings_not_modeled"
                })),
                _ => {}
            }
        }
    }
    let rack_parts = if include_rear_rack {
        solved["rack"]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|part| Ok((&part["id"], RackPart::parse(part)?)))
            .collect::<CoreResult<Vec<_>>>()?
    } else {
        Vec::new()
    };
    let mut rows = Vec::new();
    let mut matched_approach = false;
    for mount in solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let host = accessories
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["id"] == mount["id"])
            .and_then(|entry| entry["tube"].as_str());
        for (index, boss) in mount["bosses"].as_array().into_iter().flatten().enumerate() {
            let face = vector(&boss["face_mm"])?;
            let axis = vector(&boss["axis"])?;
            let mut tool_axis = axis;
            let mut angle = None;
            if let Some(approach) = &approach {
                if mount["id"] == approach.mount_id && index + 1 == approach.boss_index {
                    let projection: f64 = axis
                        .iter()
                        .zip(approach.outward_direction)
                        .map(|(a, b)| a * b)
                        .sum();
                    if projection <= 1e-6 {
                        return Err(field_error(
                            "tool_approach",
                            "Tool approach direction must point outward from the boss face",
                        ));
                    }
                    angle = Some(projection.min(1.).acos().to_degrees());
                    tool_axis = approach.outward_direction;
                    matched_approach = true;
                }
            }
            let end = add(face, scale(tool_axis, approach_length_mm));
            const SEGMENTS: u32 = 128;
            const NUMERIC_MARGIN_MM: f64 = 1e-7;
            let points: Vec<_> = (0..=SEGMENTS)
                .map(|i| {
                    add(
                        face,
                        scale(
                            tool_axis,
                            approach_length_mm * f64::from(i) / f64::from(SEGMENTS),
                        ),
                    )
                })
                .collect();
            let bounds = |samples: &[f64]| {
                let best = samples.iter().copied().fold(f64::INFINITY, f64::min);
                let index = samples
                    .iter()
                    .position(|&value| value <= best + NUMERIC_MARGIN_MM)
                    .ok_or_else(|| CoreError::geometry("Missing finite boss access witness"))?;
                let lower =
                    best - approach_length_mm / (2. * f64::from(SEGMENTS)) - NUMERIC_MARGIN_MM;
                Ok::<_, CoreError>((lower, samples[index] + NUMERIC_MARGIN_MM, points[index]))
            };
            let mut pairs = Vec::new();
            for (id, start, direction, length, radius) in &bottles {
                let samples: Vec<_> = points
                    .iter()
                    .map(|&point| {
                        cylinder_distance(point, *start, *direction, *length, *radius)
                            - tool_radius_mm
                    })
                    .collect();
                let (lower, upper, witness) = bounds(&samples)?;
                pairs.push(json!({"bottle_id":id,"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),"witness_center_mm":witness}));
            }
            let mut row = json!({"mount_id":mount["id"],"boss_index":index+1,"face_mm":face,
                "insertion_direction":scale(axis,-1.), "corridor":{"kind":"capsule","start_mm":face,"end_mm":end,"radius_mm":tool_radius_mm,"end_caps":"hemispherical","inward_cap_depth_mm":tool_radius_mm},
                "bottle_status":if pairs.is_empty() {"not_evaluated"} else {"pairs_evaluated"},"bottle_pairs":pairs});
            if let Some(angle) = angle {
                row["tool_approach"] = json!({"outward_direction":tool_axis,
                    "angle_from_boss_axis_deg":angle, "basis":"declared_world_direction"});
            }
            if include_frame_tubes || include_seat_tube {
                let mut frame_pairs: Vec<_> = tubes
                    .iter()
                    .filter(|(id, _)| Some(*id) != host)
                    .map(|(id, tube)| {
                        let mut clearance =
                            tube.clearance(capsule_distance(face, end, tool_radius_mm), 1.);
                        clearance["tube_id"] = json!(id);
                        clearance["tube_basis"] = json!(tube.basis());
                        clearance
                    })
                    .collect();
                if include_seat_tube && host != Some("seat_tube") {
                    let entry = if let Some(tube) = &seat {
                        let mut value =
                            tube.clearance(capsule_distance(face, end, tool_radius_mm), 1.);
                        value["tube_id"] = json!("seat_tube");
                        value["tube_basis"] = json!(tube.basis());
                        value
                    } else {
                        json!({"tube_id":"seat_tube", "status":"not_evaluated",
                            "reason":"standard_bent_seat_not_supported"})
                    };
                    frame_pairs.push(entry);
                }
                row["frame_tube_pairs"] = json!(frame_pairs);
            }
            if include_cage_rings {
                let mut ring_pairs = Vec::new();
                for ring in &rings {
                    let samples: Vec<_> = points
                        .iter()
                        .map(|&point| ring.signed_distance(point) - tool_radius_mm)
                        .collect();
                    let (lower, upper, witness) = bounds(&samples)?;
                    ring_pairs.push(json!({"ring_id":ring.id, "mount_id":ring.mount,
                        "lower_mm":lower, "upper_mm":upper, "status":status(lower,upper),
                        "witness_center_mm":witness}));
                }
                row["cage_ring_pairs"] = json!(ring_pairs);
                row["cage_rail_pairs"] = json!(rails);
            }
            if include_rear_rack {
                let mut rack_pairs = Vec::new();
                for (id, part) in &rack_parts {
                    let samples: Vec<_> = points
                        .iter()
                        .map(|&point| part.signed_distance(point) - tool_radius_mm)
                        .collect();
                    let (lower, upper, witness) = bounds(&samples)?;
                    rack_pairs.push(json!({"part_id":id, "lower_mm":lower, "upper_mm":upper,
                        "status":status(lower,upper), "witness_center_mm":witness}));
                }
                row["rear_rack_status"] = json!(if rack_pairs.is_empty() {
                    "not_evaluated"
                } else {
                    "pairs_evaluated"
                });
                row["rear_rack_pairs"] = json!(rack_pairs);
            }
            rows.push(row);
        }
    }
    if approach.is_some() && !matched_approach {
        return Err(field_error(
            "tool_approach",
            "Tool approach target boss does not exist",
        ));
    }
    let scope = match (include_frame_tubes || include_seat_tube, include_cage_rings) {
        (true, true) => "modeled_bottle_frame_tube_and_cage_ring_pairs",
        (true, false) => "modeled_bottle_and_frame_tube_pairs",
        (false, true) => "modeled_bottle_and_cage_ring_pairs",
        (false, false) => "modeled_bottle_pairs_only",
    };
    let scope = if include_rear_rack {
        format!(
            "{}_and_rear_rack_pairs",
            scope.trim_end_matches("_only").trim_end_matches("_pairs")
        )
    } else {
        scope.to_owned()
    };
    Ok(json!({"scope":scope, "rows":rows}))
}
