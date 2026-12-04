//! Generic crank, sprocket and pedal study envelopes and gearing metrics.
use crate::{
    interfaces::{vector, Vector},
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[path = "drive_sizing.rs"]
mod drive_sizing;
#[path = "drivetrain_catalog.rs"]
mod drivetrain_catalog;
#[path = "front_derailleur.rs"]
mod front_derailleur;
#[path = "pedal_fit.rs"]
mod pedal_fit;
#[path = "rear_derailleur.rs"]
mod rear_derailleur;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChainringBoltHeads {
    count: u32,
    bolt_circle_mm: f64,
    head_diameter_mm: f64,
    inward_projection_mm: f64,
    #[serde(default)]
    phase_offset_deg: f64,
}
impl ChainringBoltHeads {
    fn validate(&self) -> CoreResult<()> {
        let dimensions = [
            (self.bolt_circle_mm, 200.),
            (self.head_diameter_mm, 30.),
            (self.inward_projection_mm, 30.),
        ];
        if !(2..=8).contains(&self.count)
            || !(-360. ..=360.).contains(&self.phase_offset_deg)
            || dimensions
                .iter()
                .any(|&(value, max)| !(0.1 <= value && value <= max))
        {
            return Err(CoreError::validation(
                "Chainring bolt dimensions are out of bounds",
            ));
        }
        if self.head_diameter_mm + 1e-9
            >= self.bolt_circle_mm * (std::f64::consts::PI / f64::from(self.count)).sin()
        {
            return Err(CoreError::validation(
                "Adjacent chainring bolt heads overlap or touch",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sprocket {
    teeth: u32,
    chainline_mm: f64,
    thickness_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    outer_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bolt_heads: Option<ChainringBoltHeads>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InternalDrive {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gear_index: Option<usize>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CatalogSelection {
    #[serde(skip_serializing_if = "Option::is_none")]
    internal_drive: Option<InternalDrive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur_mount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_clamp_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frame_fit: Option<drivetrain_catalog::FrameFit>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Drivetrain {
    pub(crate) crank_length_mm: f64,
    q_factor_mm: f64,
    crank_arm_width_mm: f64,
    crank_arm_thickness_mm: f64,
    spindle_diameter_mm: f64,
    crank_phase_deg: f64,
    chain_pitch_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    sizing: Option<drive_sizing::DriveSizing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_derailleur: Option<rear_derailleur::RearDerailleur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_derailleur: Option<front_derailleur::FrontDerailleur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pedal_fit: Option<pedal_fit::PedalFit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalog: Option<CatalogSelection>,
    chainrings: Vec<Sprocket>,
    cassette: Vec<Sprocket>,
    selected_chainring: usize,
    selected_cog: usize,
    cadence_rpm: f64,
    pedal_length_mm: f64,
    pedal_width_mm: f64,
    pedal_thickness_mm: f64,
}
impl Default for Drivetrain {
    fn default() -> Self {
        Self {
            crank_length_mm: 170.,
            q_factor_mm: 150.,
            crank_arm_width_mm: 25.,
            crank_arm_thickness_mm: 15.,
            spindle_diameter_mm: 24.,
            crank_phase_deg: 0.,
            chain_pitch_mm: 12.7,
            sizing: None,
            rear_derailleur: None,
            front_derailleur: None,
            pedal_fit: None,
            catalog: None,
            chainrings: vec![
                Sprocket {
                    teeth: 40,
                    chainline_mm: 47.5,
                    thickness_mm: 3.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                },
                Sprocket {
                    teeth: 24,
                    chainline_mm: 42.5,
                    thickness_mm: 3.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                },
            ],
            cassette: [11, 13, 15, 17, 19, 21, 24, 28, 32, 36]
                .into_iter()
                .zip([58., 54., 50., 46., 42., 38., 34., 30., 26., 22.])
                .map(|(teeth, chainline_mm)| Sprocket {
                    teeth,
                    chainline_mm,
                    thickness_mm: 2.,
                    outer_diameter_mm: None,
                    bolt_heads: None,
                })
                .collect(),
            selected_chainring: 0,
            selected_cog: 4,
            cadence_rpm: 90.,
            pedal_length_mm: 90.,
            pedal_width_mm: 90.,
            pedal_thickness_mm: 18.,
        }
    }
}
pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let fields = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Drivetrain must be an object or null"))?;
    for (key, v) in fields {
        if key == "chainrings" || key == "cassette" {
            if let Some(items) = v.as_array_mut() {
                for item in items {
                    if let Some(fields) = item.as_object_mut() {
                        for (name, number) in fields {
                            if name == "bolt_heads" {
                                if let Some(fields) = number.as_object_mut() {
                                    for (field, value) in fields {
                                        if field == "count" {
                                            continue;
                                        }
                                        if value.is_boolean() {
                                            return Err(CoreError::validation(
                                                "Bolt head dimensions must not be boolean",
                                            ));
                                        }
                                        coerce_number(value);
                                    }
                                }
                            } else if name != "teeth" {
                                if number.is_boolean() {
                                    return Err(CoreError::validation(
                                        "Dimensions must not be boolean",
                                    ));
                                }
                                coerce_number(number);
                            }
                        }
                    }
                }
            }
        } else if key == "sizing" {
            if let Some(pitch) = v
                .as_object_mut()
                .and_then(|data| data.get_mut("belt_pitch_mm"))
            {
                if pitch.is_boolean() {
                    return Err(CoreError::validation("Belt pitch must be numeric"));
                }
                coerce_number(pitch);
            }
        } else if key == "pedal_fit" {
            pedal_fit::PedalFit::coerce(v)?;
        } else if key == "front_derailleur" {
            if let Some(pose) = v.as_object_mut() {
                for name in [
                    "mount_height_mm",
                    "direct_spacing_mm",
                    "pitch_gap_mm",
                    "cage_length_mm",
                    "cage_width_mm",
                    "cage_angle_deg",
                    "cage_yaw_deg",
                ] {
                    if let Some(number) = pose.get_mut(name) {
                        if number.is_boolean() {
                            return Err(CoreError::validation(
                                "Front derailleur dimensions must not be boolean",
                            ));
                        }
                        coerce_number(number);
                    }
                }
            }
        } else if key == "rear_derailleur" {
            if let Some(pose) = v.as_object_mut() {
                for (name, number) in pose {
                    if name == "guide_teeth" || name == "tension_teeth" {
                        continue;
                    }
                    if number.is_boolean() {
                        return Err(CoreError::validation(
                            "Derailleur dimensions must not be boolean",
                        ));
                    }
                    coerce_number(number);
                }
            }
        } else if !["catalog", "selected_chainring", "selected_cog"].contains(&key.as_str()) {
            if v.is_boolean() {
                return Err(CoreError::validation(
                    "Drivetrain numbers must not be boolean",
                ));
            }
            coerce_number(v);
        }
    }
    Ok(())
}
impl Drivetrain {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.front_clamp_diameter_mm)
            .is_some_and(|diameter| diameter <= 0.)
        {
            return Err(CoreError::validation(
                "Front derailleur clamp diameter must be positive",
            ));
        }
        if self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.frame_fit.as_ref())
            .and_then(|fit| fit.rear_axle_diameter_mm)
            .is_some_and(|diameter| diameter <= 0.)
        {
            return Err(CoreError::validation("Rear axle diameter must be positive"));
        }
        if let Some(sizing) = &self.sizing {
            sizing.validate()?;
        }
        if let Some(derailleur) = &self.rear_derailleur {
            derailleur.validate()?;
        }
        if let Some(derailleur) = &self.front_derailleur {
            derailleur.validate()?;
        }
        if let Some(fit) = &self.pedal_fit {
            fit.validate()?;
        }
        let exclusive = [
            (self.crank_length_mm, 50., 260.),
            (self.q_factor_mm, 40., 300.),
            (self.crank_arm_width_mm, 5., 80.),
            (self.crank_arm_thickness_mm, 2., 50.),
            (self.spindle_diameter_mm, 5., 50.),
            (self.chain_pitch_mm, 5., 30.),
            (self.pedal_length_mm, 20., 200.),
            (self.pedal_width_mm, 20., 200.),
            (self.pedal_thickness_mm, 5., 80.),
        ];
        if exclusive.iter().any(|&(x, a, b)| !(a < x && x < b))
            || !(-360. ..=360.).contains(&self.crank_phase_deg)
            || !(0. ..=300.).contains(&self.cadence_rpm)
            || !(1..=3).contains(&self.chainrings.len())
            || !(1..=14).contains(&self.cassette.len())
            || self.selected_chainring >= self.chainrings.len()
            || self.selected_cog >= self.cassette.len()
            || self.q_factor_mm <= 2. * self.crank_arm_thickness_mm
        {
            return Err(CoreError::validation(
                "Drivetrain dimensions or selection are out of bounds",
            ));
        }
        if self.cassette.iter().any(|cog| cog.bolt_heads.is_some()) {
            return Err(CoreError::validation(
                "Bolt heads are supported only on chainrings",
            ));
        }
        for list in [&self.chainrings, &self.cassette] {
            for (i, a) in list.iter().enumerate() {
                if let Some(heads) = &a.bolt_heads {
                    heads.validate()?;
                }
                if !((8..=100).contains(&a.teeth)
                    && (0. ..150.).contains(&a.chainline_mm)
                    && 0. < a.thickness_mm
                    && a.thickness_mm < 20.)
                {
                    return Err(CoreError::validation(
                        "Sprocket dimensions are out of bounds",
                    ));
                }
                if let Some(diameter) = a.outer_diameter_mm {
                    if !(0. < diameter && diameter <= 1200.) {
                        return Err(CoreError::validation(
                            "Sprocket dimensions are out of bounds",
                        ));
                    }
                    if diameter + 1e-9 < 2. * pitch_radius(self.chain_pitch_mm, a.teeth) {
                        return Err(CoreError::validation(
                            "Sprocket outer diameter must cover its pitch circle",
                        ));
                    }
                }
                if list.iter().skip(i + 1).any(|b| {
                    (a.chainline_mm - b.chainline_mm).abs() < (a.thickness_mm + b.thickness_mm) / 2.
                }) {
                    return Err(CoreError::validation("Sprocket envelopes overlap axially"));
                }
            }
        }
        Ok(())
    }
}
pub(crate) fn pitch_radius(pitch_mm: f64, teeth: u32) -> f64 {
    pitch_mm / (2. * (std::f64::consts::PI / f64::from(teeth)).sin())
}

pub(crate) fn open_loop_length(distance: f64, r1: f64, r2: f64) -> f64 {
    let diff = r1 - r2;
    2. * (distance * distance - diff * diff).sqrt()
        + std::f64::consts::PI * (r1 + r2)
        + 2. * diff * (diff / distance).asin()
}

pub(crate) fn resolve(
    s: &Drivetrain,
    geometry: &Value,
    frame: &FrameSpec,
    resources: &Resources,
) -> CoreResult<Value> {
    s.validate()?;
    let rear = vector(&geometry["points"]["rear_axle"])?;
    let radius = frame.rear_bsd / 2. + frame.rear_tire_height;
    let pitch_radius = |teeth: u32| pitch_radius(s.chain_pitch_mm, teeth);
    let rings: Vec<Vector> = s
        .chainrings
        .iter()
        .map(|part| [0., -part.chainline_mm, 0.])
        .collect();
    let cogs: Vec<Vector> = s
        .cassette
        .iter()
        .map(|part| [rear[0], -part.chainline_mm, rear[2]])
        .collect();
    let mut primitives = vec![
        json!({"id":"spindle","kind":"cylinder","start_mm":[0.,-(s.q_factor_mm-s.crank_arm_thickness_mm)/2.,0.],"end_mm":[0.,(s.q_factor_mm-s.crank_arm_thickness_mm)/2.,0.],"diameter_mm":s.spindle_diameter_mm}),
    ];
    let mut outer_envelopes = Vec::new();
    for (prefix, list, centers) in [
        ("chainring", &s.chainrings, &rings),
        ("cog", &s.cassette, &cogs),
    ] {
        for (i, (part, center)) in list.iter().zip(centers).enumerate() {
            let outer = pitch_radius(part.teeth);
            primitives.push(json!({"id":format!("{prefix}_{i}"),"kind":"annulus","center_mm":center,"axis":[0,1,0],"outer_radius_mm":outer,"inner_radius_mm":0.55*outer,"thickness_mm":part.thickness_mm}));
            if let Some(diameter) = part.outer_diameter_mm {
                outer_envelopes.push(
                    json!({"id":format!("{prefix}_{i}_outer"),"kind":"axial_cylinder",
                    "center_mm":center,"radius_mm":diameter/2.,"thickness_mm":part.thickness_mm}),
                );
            }
        }
    }
    let mut bolt_sweeps = Vec::new();
    for (index, ring) in s.chainrings.iter().enumerate() {
        let Some(heads) = &ring.bolt_heads else {
            continue;
        };
        let face_y = -ring.chainline_mm + ring.thickness_mm / 2.;
        let tip_y = face_y + heads.inward_projection_mm;
        let radius = heads.bolt_circle_mm / 2.;
        let head_radius = heads.head_diameter_mm / 2.;
        for bolt in 0..heads.count {
            let (sin, cos) = (s.crank_phase_deg
                + heads.phase_offset_deg
                + 360. * f64::from(bolt) / f64::from(heads.count))
            .to_radians()
            .sin_cos();
            let (x, z) = (radius * cos, radius * sin);
            primitives.push(
                json!({"id":format!("chainring_bolt_{index}_{bolt}"),"kind":"cylinder",
                "start_mm":[x,face_y,z],"end_mm":[x,tip_y,z],"diameter_mm":heads.head_diameter_mm}),
            );
        }
        bolt_sweeps.push(
            json!({"id":format!("chainring_{index}_bolt_sweep"),"kind":"annulus",
            "center_mm":[0.,(face_y+tip_y)/2.,0.],"inner_radius_mm":radius-head_radius,
            "outer_radius_mm":radius+head_radius,"thickness_mm":heads.inward_projection_mm}),
        );
    }
    let (sn, cs) = s.crank_phase_deg.to_radians().sin_cos();
    let mut mounts = Vec::new();
    for (side, sign, radial) in [("left", 1., [-cs, 0., -sn]), ("right", -1., [cs, 0., sn])] {
        let mount = [
            radial[0] * s.crank_length_mm,
            sign * s.q_factor_mm / 2.,
            radial[2] * s.crank_length_mm,
        ];
        mounts.push(mount);
        primitives.push(json!({"id":format!("crank_{side}"),"kind":"oriented_box","center_mm":[mount[0]/2.,sign*(s.q_factor_mm/2.-s.crank_arm_thickness_mm/2.),mount[2]/2.],"x_axis":radial,"y_axis":[0,1,0],"z_axis":[-radial[2],0.,radial[0]],"dimensions_mm":[s.crank_length_mm,s.crank_arm_thickness_mm,s.crank_arm_width_mm]}));
        primitives.push(json!({"id":format!("pedal_{side}"),"kind":"oriented_box","center_mm":[mount[0],mount[1]+sign*s.pedal_width_mm/2.,mount[2]],"x_axis":[1,0,0],"y_axis":[0,1,0],"z_axis":[0,0,1],"dimensions_mm":[s.pedal_length_mm,s.pedal_width_mm,s.pedal_thickness_mm]}));
    }
    let internal = s
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.internal_drive.as_ref());
    let internal_record = internal
        .map(|drive| resources.drivetrain_component(&drive.id, "internal_drive"))
        .transpose()?;
    let ratios = match internal_record {
        None => vec![1.],
        Some(record) => record["drivetrain"]["ratios"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| {
                value
                    .as_f64()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .ok_or_else(|| CoreError::validation("Invalid catalog internal gear ratio"))
            })
            .collect::<CoreResult<Vec<_>>>()?,
    };
    let gear = internal
        .and_then(|drive| drive.gear_index)
        .unwrap_or_default();
    if internal.and_then(|drive| drive.gear_index).is_some() && gear >= ratios.len() {
        return Err(CoreError::validation(
            "Selected internal gear index is out of range",
        ));
    }
    let internal = s
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.internal_drive.as_ref());
    let internal_record = internal
        .map(|drive| resources.drivetrain_component(&drive.id, "internal_drive"))
        .transpose()?;
    let ratios = match internal_record {
        None => vec![1.],
        Some(record) => record["drivetrain"]["ratios"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| {
                value
                    .as_f64()
                    .filter(|v| v.is_finite() && *v > 0.)
                    .ok_or_else(|| CoreError::validation("Invalid catalog internal gear ratio"))
            })
            .collect::<CoreResult<Vec<_>>>()?,
    };
    let gear = internal
        .and_then(|drive| drive.gear_index)
        .unwrap_or_default();
    if internal.and_then(|drive| drive.gear_index).is_some() && gear >= ratios.len() {
        return Err(CoreError::validation(
            "Selected internal gear index is out of range",
        ));
    }
    let input_over_output = internal_record
        .is_some_and(|record| record["drivetrain"]["ratio_convention"] == "input_over_output");
    let mut combinations = Vec::new();
    let mut selected = Value::Null;
    for (i, ring) in s.chainrings.iter().enumerate() {
        for (j, cog) in s.cassette.iter().enumerate() {
            for (g, &published_ratio) in ratios.iter().enumerate() {
                let internal_ratio = if input_over_output {
                    published_ratio.recip()
                } else {
                    published_ratio
                };
                let ratio = f64::from(ring.teeth) / f64::from(cog.teeth) * internal_ratio;
                let rollout = 2. * std::f64::consts::PI * radius * ratio;
                let mut combination = json!({"chainring_index":i,"cog_index":j,"ratio":ratio,"rollout_mm":rollout,"gear_inches":2.*radius/25.4*ratio,"gain_ratio":radius/s.crank_length_mm*ratio,"speed_kph":rollout*s.cadence_rpm*60./1e6});
                if internal.is_some() {
                    combination["internal_gear_index"] = json!(g);
                    combination["internal_ratio"] = json!(internal_ratio);
                    if internal_record.is_some_and(|record| {
                        drivetrain_catalog::unofficial(record, "drivetrain.ratios")
                    }) {
                        combination["internal_ratio_provenance"] = json!("third_party");
                    }
                }
                if (i, j, g) == (s.selected_chainring, s.selected_cog, gear) {
                    selected = combination.clone();
                }
                combinations.push(combination);
            }
        }
    }
    let ring = &s.chainrings[s.selected_chainring];
    let cog = &s.cassette[s.selected_cog];
    let offset = ring.chainline_mm - cog.chainline_mm;
    let distance = rear[0].hypot(rear[2]);
    let r1 = pitch_radius(ring.teeth);
    let r2 = pitch_radius(cog.teeth);
    let diff = r1 - r2;
    let ideal = if offset.abs() <= 1e-6 && distance > diff.abs() {
        Some(open_loop_length(distance, r1, r2))
    } else {
        None
    };
    let mean =
        |list: &Vec<Sprocket>| list.iter().map(|p| p.chainline_mm).sum::<f64>() / list.len() as f64;
    let pose = s.rear_derailleur.as_ref().map(|spec| {
        rear_derailleur::resolve(
            spec,
            rings[s.selected_chainring],
            cogs[s.selected_cog],
            r1,
            r2,
            pitch_radius,
            &mut primitives,
        )
    });
    let front = s
        .front_derailleur
        .as_ref()
        .map(|spec| {
            front_derailleur::resolve(
                spec,
                geometry,
                frame.seat_od,
                &s.chainrings,
                s.selected_chainring,
                pitch_radius,
                &mut primitives,
            )
        })
        .transpose()?;
    let fit = s.pedal_fit.as_ref().map(|spec| {
        spec.resolve(
            &mounts,
            s.pedal_width_mm,
            s.pedal_thickness_mm,
            &mut primitives,
        )
    });
    let mut result = json!({"parameters":s,"datums":{"bb_origin":[0,0,0],"spindle_axis":[0,1,0],"rear_axle":rear,"chainring_centers":rings,"cog_centers":cogs,"pedal_mount_left":mounts[0],"pedal_mount_right":mounts[1]},"primitives":primitives,
        "metrics":{"selected":selected,"combinations":combinations,"chainring_pitch_radii_mm":s.chainrings.iter().map(|x|pitch_radius(x.teeth)).collect::<Vec<_>>(),"cog_pitch_radii_mm":s.cassette.iter().map(|x|pitch_radius(x.teeth)).collect::<Vec<_>>(),"front_chainline_mean_mm":mean(&s.chainrings),"rear_chainline_mean_mm":mean(&s.cassette),"front_chainline_selected_mm":ring.chainline_mm,"rear_chainline_selected_mm":cog.chainline_mm,"chainline_offset_mm":offset,"ideal_loop_length_mm":ideal,"sizing":drive_sizing::resolve(s, frame, rear)},
        "warnings":["Generic drivetrain envelopes are study geometry, not manufacturer or compatibility data.","Ideal loop is a coplanar two-sprocket geometric estimate, not chain sizing, derailleur routing or belt specification.","Sprocket annuli show pitch circles, not toothed outer envelopes; spindle bearing fit is unknown."]});
    if let Some(catalog) = &s.catalog {
        let limits = |sprockets: &[Sprocket]| {
            let teeth = sprockets.iter().map(|s| s.teeth);
            (teeth.clone().min().unwrap(), teeth.max().unwrap())
        };
        let (smallest_ring, largest_ring) = limits(&s.chainrings);
        let (smallest_cog, largest_cog) = limits(&s.cassette);
        let mut lines: Vec<_> = s.chainrings.iter().map(|item| item.chainline_mm).collect();
        lines.sort_by(f64::total_cmp);
        let front_chainline_mm = match lines.as_slice() {
            [inner, outer] => (inner + outer) / 2.,
            _ => lines[lines.len() / 2],
        };
        let surroundings = drivetrain_catalog::SurroundingDrive {
            ring_count: s.chainrings.len(),
            cog_count: s.cassette.len(),
            smallest_ring,
            largest_ring,
            smallest_cog,
            largest_cog,
            front_chainline_mm,
        };
        if let Some(record) = internal_record {
            result["catalog"]["internal_drive"] = drivetrain_catalog::internal_drive(
                record,
                catalog.frame_fit.as_ref().unwrap_or(&Default::default()),
                frame,
                cog.chainline_mm,
                surroundings,
                !ratios.is_empty(),
            );
        }
        for (kind, id, mount, diameter) in [
            (
                "front_derailleur",
                &catalog.front_derailleur_id,
                &catalog.front_derailleur_mount,
                catalog.front_clamp_diameter_mm,
            ),
            (
                "rear_derailleur",
                &catalog.rear_derailleur_id,
                &catalog.rear_derailleur_mount,
                None,
            ),
        ] {
            if let Some(id) = id {
                let record = resources.drivetrain_component(id, kind)?;
                result["catalog"][kind] = drivetrain_catalog::derailleur(
                    record,
                    mount.as_deref(),
                    diameter,
                    surroundings,
                    kind == "front_derailleur",
                );
            }
        }
    }
    if !bolt_sweeps.is_empty() {
        result["chainring_bolt_sweeps"] = json!(bolt_sweeps);
    }
    if !outer_envelopes.is_empty() {
        result["sprocket_outer_envelopes"] = json!(outer_envelopes);
    }
    if let Some(pose) = pose {
        result["rear_derailleur"] = pose;
    }
    if let Some(front) = front {
        result["front_derailleur"] = front;
    }
    if let Some(fit) = fit {
        result["pedal_fit"] = fit;
    }
    Ok(result)
}
