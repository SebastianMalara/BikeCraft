//! Sagittal linkage study using resolved bicycle contact points.
use crate::{anthropometry, assembly, interfaces::vector, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;

type Point = [f64; 2];
pub(crate) const CYCLE_SAMPLES: u16 = 72;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FootMotion {
    phase_a_deg: f64,
    pitch_a_deg: f64,
    phase_b_deg: f64,
    pitch_b_deg: f64,
}

impl FootMotion {
    fn pitch(self, phase: f64) -> f64 {
        let span = (self.phase_b_deg - self.phase_a_deg).rem_euclid(360.);
        let elapsed = (phase - self.phase_a_deg).rem_euclid(360.);
        let (start, end, fraction) = if elapsed <= span {
            (self.pitch_a_deg, self.pitch_b_deg, elapsed / span)
        } else {
            (
                self.pitch_b_deg,
                self.pitch_a_deg,
                (elapsed - span) / (360. - span),
            )
        };
        start + (end - start) * (1. - (PI * fraction).cos()) / 2.
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Configuration {
    thigh_mm: f64,
    shank_mm: f64,
    torso_mm: f64,
    upper_arm_mm: f64,
    forearm_mm: f64,
    hip_x_mm: f64,
    hip_z_mm: f64,
    torso_deg: f64,
    ankle_from_heel_mm: f64,
    ankle_above_sole_mm: f64,
    nominal_foot_mm: f64,
    nominal_heel_to_pedal_mm: f64,
    foot_motion: Option<FootMotion>,
    /// Whether the avatar lengths above are the mannequin example, derived from the saved body
    /// profile via ANSUR II (`profile_estimated`), or values someone entered directly (`entered`).
    /// Absent in documents saved before the body profile existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    avatar_basis: Option<AvatarBasis>,
    /// Body measurements of the person (not avatar joint centres). Can be mapped to
    /// `profile_estimated` avatar segments via `anthropometry::estimate_avatar_from_body`.
    #[serde(skip_serializing_if = "Option::is_none")]
    body_measurements: Option<BodyMeasurements>,
    /// Declared riding-posture preference. It records intent only and drives no angle or geometry.
    #[serde(skip_serializing_if = "Option::is_none")]
    posture_preference: Option<PosturePreference>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AvatarBasis {
    Example,
    ProfileEstimated,
    Entered,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum PosturePreference {
    Aero,
    Sport,
    Endurance,
    Upright,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Provenance {
    SelfMeasured,
    Assisted,
    Fitter,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
enum EstimatedBodyField {
    #[serde(rename = "inseam_mm")]
    Inseam,
    #[serde(rename = "torso_mm")]
    Torso,
    #[serde(rename = "arm_mm")]
    Arm,
    #[serde(rename = "foot_mm")]
    Foot,
}

// New fields may be omitted, but explicit null must not slip through strict v1.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// Optional body measurements in mm, each taken with the method named by `protocol`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BodyMeasurements {
    protocol: String,
    provenance: Provenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inseam_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    torso_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arm_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    foot_mm: Option<f64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    thigh_mm: Option<f64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    shank_mm: Option<f64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    shoulder_width_mm: Option<f64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    leg_provenance: Option<Provenance>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    shoulder_provenance: Option<Provenance>,
    /// Optional ANSUR II M/F reference group used when prefilling from stature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference_group: Option<crate::anthropometry::ReferenceGroup>,
    /// Versioned anthropometric prefill method identifier (when prefill was used).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prefill_method: Option<String>,
    /// Subset of body fields currently holding estimates from `prefill_method` (not manual edits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    estimated_fields: Option<Vec<EstimatedBodyField>>,
}

pub(crate) const BODY_PROTOCOL: &str = "bikecraft-body-v1";

const V2: &str = "bikecraft-body-v2";

impl BodyMeasurements {
    fn estimate(&self) -> anthropometry::AvatarEstimate {
        anthropometry::estimate_with_legs(
            anthropometry::BodyInputs {
                height_mm: self.height_mm,
                inseam_mm: self.inseam_mm,
                torso_mm: self.torso_mm,
                arm_mm: self.arm_mm,
                foot_mm: self.foot_mm,
                reference_group: self.reference_group,
            },
            self.thigh_mm.zip(self.shank_mm),
        )
    }

    fn validate(&self) -> CoreResult<()> {
        let invalid = |message: &str| {
            Err(CoreError::new(
                "validation_error",
                "/payload/configuration/body_measurements",
                message,
            ))
        };
        let error = |field: &str, message: &str| {
            CoreError::new(
                "validation_error",
                format!("/payload/configuration/body_measurements/{field}"),
                message,
            )
        };
        if !matches!(self.protocol.as_str(), BODY_PROTOCOL | V2) {
            return Err(error(
                "protocol",
                "Use bikecraft-body-v1 or bikecraft-body-v2.",
            ));
        }
        if self.protocol == BODY_PROTOCOL
            && (self.thigh_mm.is_some()
                || self.shank_mm.is_some()
                || self.shoulder_width_mm.is_some()
                || self.leg_provenance.is_some()
                || self.shoulder_provenance.is_some())
        {
            return Err(error(
                "protocol",
                "Use bikecraft-body-v2 for leg and shoulder measurements.",
            ));
        }
        if self.thigh_mm.is_some() != self.shank_mm.is_some() {
            return Err(error(
                if self.thigh_mm.is_none() {
                    "thigh_mm"
                } else {
                    "shank_mm"
                },
                "Enter both leg segments or clear both.",
            ));
        }
        if self.leg_provenance.is_some() && self.thigh_mm.is_none() {
            return Err(error(
                "leg_provenance",
                "Enter both leg segments or remove leg_provenance.",
            ));
        }
        if self.shoulder_provenance.is_some() && self.shoulder_width_mm.is_none() {
            return Err(error(
                "shoulder_provenance",
                "Enter shoulder_width_mm or remove shoulder_provenance.",
            ));
        }
        let values = [
            ("height_mm", self.height_mm, 900., 2300.),
            ("inseam_mm", self.inseam_mm, 450., 1100.),
            ("torso_mm", self.torso_mm, 350., 850.),
            ("arm_mm", self.arm_mm, 450., 950.),
            ("foot_mm", self.foot_mm, 150., 350.),
            ("thigh_mm", self.thigh_mm, 150., 700.),
            ("shank_mm", self.shank_mm, 150., 700.),
            ("shoulder_width_mm", self.shoulder_width_mm, 200., 600.),
        ];
        if values.iter().all(|(_, value, _, _)| value.is_none()) {
            return invalid("Inserisci almeno una misura del corpo o rimuovi il profilo.");
        }
        for (key, value, min, max) in values {
            if value.is_some_and(|v| !(min..=max).contains(&v)) {
                return Err(error(
                    key,
                    &format!("Enter {key} between {min} and {max} mm."),
                ));
            }
        }
        if let Some(method) = &self.prefill_method {
            if method != crate::anthropometry::PREFILL_METHOD {
                return invalid("Metodo di precompilazione antropometrica non riconosciuto.");
            }
        }
        if let Some(fields) = &self.estimated_fields {
            for (i, field) in fields.iter().enumerate() {
                if fields[..i].contains(field) {
                    return invalid("Campi stimati duplicati nel profilo del ciclista.");
                }
            }
            if !fields.is_empty() {
                if self.reference_group.is_none()
                    || self.prefill_method.as_deref() != Some(crate::anthropometry::PREFILL_METHOD)
                    || self.height_mm.is_none()
                {
                    return invalid(
                        "I campi stimati richiedono altezza, gruppo M/F e metodo ANSUR II.",
                    );
                }
                for field in fields {
                    let present = match field {
                        EstimatedBodyField::Inseam => self.inseam_mm.is_some(),
                        EstimatedBodyField::Torso => self.torso_mm.is_some(),
                        EstimatedBodyField::Arm => self.arm_mm.is_some(),
                        EstimatedBodyField::Foot => self.foot_mm.is_some(),
                    };
                    if !present {
                        return invalid(
                            "Ogni campo stimato deve avere un valore numerico salvato.",
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            thigh_mm: 450.,
            shank_mm: 430.,
            torso_mm: 490.,
            upper_arm_mm: 310.,
            forearm_mm: 295.,
            hip_x_mm: -18.,
            hip_z_mm: 90.,
            torso_deg: 40.,
            ankle_from_heel_mm: 65.,
            ankle_above_sole_mm: 65.,
            nominal_foot_mm: 270.,
            nominal_heel_to_pedal_mm: 170.,
            foot_motion: None,
            avatar_basis: None,
            body_measurements: None,
            posture_preference: None,
        }
    }
}

impl Configuration {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        let ranges = [
            ("thigh_mm", self.thigh_mm, 100., 800.),
            ("shank_mm", self.shank_mm, 100., 800.),
            ("torso_mm", self.torso_mm, 120., 950.),
            ("upper_arm_mm", self.upper_arm_mm, 80., 650.),
            ("forearm_mm", self.forearm_mm, 80., 650.),
            ("hip_x_mm", self.hip_x_mm, -150., 150.),
            ("hip_z_mm", self.hip_z_mm, 0., 250.),
            ("torso_deg", self.torso_deg, 0., 100.),
            ("nominal_foot_mm", self.nominal_foot_mm, 120., 400.),
            (
                "nominal_heel_to_pedal_mm",
                self.nominal_heel_to_pedal_mm,
                1.,
                self.nominal_foot_mm - 1.,
            ),
            (
                "ankle_from_heel_mm",
                self.ankle_from_heel_mm,
                0.,
                self.nominal_foot_mm,
            ),
            ("ankle_above_sole_mm", self.ankle_above_sole_mm, 0., 150.),
        ];
        for (field, value, min, max) in ranges {
            if !(min..=max).contains(&value) {
                let unit = if field == "torso_deg" { "deg" } else { "mm" };
                let error = CoreError::new(
                    "validation_error",
                    "/payload/configuration",
                    "Controlla misure del manichino, inclinazione del busto e riferimenti del piede.",
                )
                .range(field, min, max, true)
                .unit(unit);
                // These two ceilings are the foot's length.
                return Err(match field {
                    "nominal_heel_to_pedal_mm" | "ankle_from_heel_mm" => {
                        error.against("nominal_foot_mm")
                    }
                    _ => error,
                });
            }
        }
        if self.foot_motion.is_some_and(|m| {
            !(0. ..360.).contains(&m.phase_a_deg)
                || !(0. ..360.).contains(&m.phase_b_deg)
                || m.phase_a_deg == m.phase_b_deg
                || !(-45. ..=45.).contains(&m.pitch_a_deg)
                || !(-45. ..=45.).contains(&m.pitch_b_deg)
        }) {
            let error = CoreError::new(
                "validation_error",
                "/payload/configuration/foot_motion",
                "Scegli due fasi distinte da 0° a meno di 360°, con inclinazioni fra −45° e 45°.",
            );
            let Some(m) = self.foot_motion else {
                return Err(error);
            };
            for (field, value, min, max) in [
                ("phase_a_deg", m.phase_a_deg, 0., 359.9),
                ("phase_b_deg", m.phase_b_deg, 0., 359.9),
                ("pitch_a_deg", m.pitch_a_deg, -45., 45.),
                ("pitch_b_deg", m.pitch_b_deg, -45., 45.),
            ] {
                if !((min..=max).contains(&value)
                    || field.starts_with("phase") && value < 360. && value > 0.)
                {
                    // A phase stops short of a full turn: 359.95° passes.
                    let error = if field.starts_with("phase") {
                        error.range(field, min, 360., false).half_open(true)
                    } else {
                        error.range(field, min, max, true)
                    };
                    return Err(error.unit("deg"));
                }
            }
            return Err(error);
        }
        if let Some(body) = &self.body_measurements {
            body.validate()?;
        }
        Ok(())
    }

    pub(crate) fn avatar_source(&self) -> Value {
        let basis = match self.avatar_basis {
            Some(AvatarBasis::Example) => "example",
            Some(AvatarBasis::ProfileEstimated) => "profile_estimated",
            Some(AvatarBasis::Entered) => "entered",
            None => "unknown",
        };
        if self.avatar_basis == Some(AvatarBasis::ProfileEstimated) {
            if let Some(body) = &self.body_measurements {
                let estimate = body.estimate();
                return json!({
                    "basis": basis,
                    "method": estimate.method,
                    "derived_fields": estimate.derived_fields,
                    "example_fields": estimate.example_fields,
                    "height_out_of_range": estimate.height_out_of_range,
                });
            }
        }
        json!({"basis": basis})
    }

    // A v1 file already contains its resolved links. Only remap v2 profile-owned
    // avatars. Manual and legacy configurations keep every length until Apply.
    pub(crate) fn resolve_profile(&mut self) {
        let Some(body) = &self.body_measurements else {
            return;
        };
        if body.protocol != V2
            || !matches!(
                self.avatar_basis,
                Some(AvatarBasis::Example | AvatarBasis::ProfileEstimated)
            )
        {
            return;
        }
        let estimate = body.estimate();
        if estimate.derived_fields.is_empty() && self.avatar_basis == Some(AvatarBasis::Example) {
            // A shoulder-only profile must not reset the side-view links.
            return;
        }
        let defaults = Self::default();
        self.avatar_basis = Some(if estimate.derived_fields.is_empty() {
            AvatarBasis::Example
        } else {
            AvatarBasis::ProfileEstimated
        });
        self.thigh_mm = estimate.thigh_mm.unwrap_or(defaults.thigh_mm);
        self.shank_mm = estimate.shank_mm.unwrap_or(defaults.shank_mm);
        self.torso_mm = estimate.torso_mm.unwrap_or(defaults.torso_mm);
        self.upper_arm_mm = estimate.upper_arm_mm.unwrap_or(defaults.upper_arm_mm);
        self.forearm_mm = estimate.forearm_mm.unwrap_or(defaults.forearm_mm);
        self.nominal_foot_mm = estimate.nominal_foot_mm.unwrap_or(defaults.nominal_foot_mm);
        self.nominal_heel_to_pedal_mm = estimate
            .nominal_heel_to_pedal_mm
            .unwrap_or(defaults.nominal_heel_to_pedal_mm);
        self.ankle_above_sole_mm = estimate
            .ankle_above_sole_mm
            .unwrap_or(defaults.ankle_above_sole_mm);
    }

    pub(crate) fn describe(&self, front: &Value, report: &mut Value) {
        report["avatar_source"] = self.avatar_source();
        let Some(body) = self.body_measurements.as_ref().filter(|b| b.protocol == V2) else {
            return;
        };
        let estimated = body.estimated_fields.as_deref().unwrap_or_default();
        let inseam = body
            .inseam_mm
            .filter(|_| !estimated.contains(&EstimatedBodyField::Inseam));
        let legs = body.thigh_mm.zip(body.shank_mm);
        report["warnings"] = json!(anthropometry::leg_warnings(
            body.reference_group,
            inseam,
            legs
        ));
        if legs.is_some() {
            report["leg_provenance"] = json!(body.leg_provenance.unwrap_or(body.provenance));
            if self.avatar_basis == Some(AvatarBasis::ProfileEstimated) {
                report["avatar_source"]["direct_fields"] = json!(["thigh_mm", "shank_mm"]);
            }
        }
        if body.shoulder_width_mm.is_some() {
            report["shoulder_provenance"] =
                json!(body.shoulder_provenance.unwrap_or(body.provenance));
        }
        if let Some(hint) = anthropometry::hood_spacing(front, body.shoulder_width_mm) {
            report["hood_spacing"] = json!(hint);
        }
    }

    pub(crate) fn read(value: &Value) -> CoreResult<Self> {
        let mut config: Self = serde_json::from_value(value.clone()).map_err(|error| {
            let body = &value["body_measurements"];
            for key in ["thigh_mm", "shank_mm", "shoulder_width_mm"] {
                if body.get(key).is_some_and(|v| !v.is_number()) {
                    return CoreError::new(
                        "validation_error",
                        format!("/payload/configuration/body_measurements/{key}"),
                        format!("Enter {key} as a number in mm or omit it."),
                    );
                }
            }
            for key in ["leg_provenance", "shoulder_provenance", "provenance"] {
                if body.get(key).is_some_and(|v| {
                    !matches!(v.as_str(), Some("assisted" | "self_measured" | "fitter"))
                }) {
                    return CoreError::new(
                        "validation_error",
                        format!("/payload/configuration/body_measurements/{key}"),
                        format!("Use assisted, self_measured or fitter for {key}."),
                    );
                }
            }
            CoreError::new(
                "validation_error",
                "/payload/configuration",
                format!("Misure del manichino non valide. {error}"),
            )
        })?;
        config.resolve_profile();
        config.validate()?;
        Ok(config)
    }
}

fn xz(value: &Value) -> CoreResult<Point> {
    vector(value).map(|[x, _, z]| [x, z])
}

fn number(value: &Value) -> CoreResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Riferimento del manichino non risolto."))
}

fn add([x, z]: Point, [dx, dz]: Point) -> Point {
    [x + dx, z + dz]
}
fn sub([x, z]: Point, [x0, z0]: Point) -> Point {
    [x - x0, z - z0]
}
fn scale([x, z]: Point, s: f64) -> Point {
    [x * s, z * s]
}

#[derive(Serialize)]
struct Link {
    status: &'static str,
    joint_xz_mm: Option<Point>,
    angle_deg: Option<f64>,
    reach_gap_mm: f64,
}

fn link(start: Point, end: Point, proximal: f64, distal: f64, knee: bool) -> Link {
    let [dx, dz] = sub(end, start);
    let distance = dx.hypot(dz);
    let min = (proximal - distal).abs();
    let max = proximal + distal;
    if distance < min - 1e-8 || distance > max + 1e-8 || distance <= 1e-8 {
        let status = if distance > max {
            "too_far"
        } else if distance < min {
            "too_close"
        } else {
            "coincident"
        };
        return Link {
            status,
            joint_xz_mm: None,
            angle_deg: None,
            reach_gap_mm: (distance - max).max(min - distance).max(0.),
        };
    }
    let u = [dx / distance, dz / distance];
    let d = distance.clamp(min, max);
    let axial = (proximal * proximal - distal * distal + d * d) / (2. * d);
    let offset = (proximal * proximal - axial * axial).max(0.).sqrt();
    let base = add(start, scale(u, axial));
    let normal = [-u[1], u[0]];
    let sign = if knee {
        normal[0] >= 0.
    } else {
        normal[1] <= 0.
    };
    let joint = add(base, scale(normal, if sign { offset } else { -offset }));
    let cosine = (proximal * proximal + distal * distal - d * d) / (2. * proximal * distal);
    Link {
        status: "reachable",
        joint_xz_mm: Some(joint),
        angle_deg: Some(cosine.clamp(-1., 1.).acos().to_degrees()),
        reach_gap_mm: 0.,
    }
}

struct Foot {
    length: f64,
    heel_to_contact: f64,
    stack: f64,
    yaw_cos: f64,
    pitch: f64,
    pedal_top: f64,
    mounted: bool,
}

#[derive(Serialize)]
struct Leg {
    pedal_axis_xz_mm: Point,
    pedal_contact_xz_mm: Point,
    heel_xz_mm: Point,
    toe_xz_mm: Point,
    ankle_xz_mm: Point,
    foot_pitch_deg: f64,
    foot_basis: &'static str,
    knee: Link,
}

impl Foot {
    fn read(drive: &Value, side: &str, config: &Configuration) -> CoreResult<Self> {
        let pedal_top = number(&drive["parameters"]["pedal_thickness_mm"])? / 2.;
        let shoe = &drive["parameters"]["pedal_fit"][side];
        let foot = &drive["pedal_fit"]["feet"][side];
        if foot.is_null() {
            return Ok(Self {
                length: config.nominal_foot_mm,
                heel_to_contact: config.nominal_heel_to_pedal_mm,
                stack: 0.,
                yaw_cos: 1.,
                pitch: 0.,
                pedal_top,
                mounted: false,
            });
        }
        let length = number(&shoe["length_mm"])?;
        if config.ankle_from_heel_mm > length {
            return Err(CoreError::new(
                "validation_error",
                "/payload/configuration/ankle_from_heel_mm",
                "La caviglia supera la lunghezza di una scarpa montata.",
            ));
        }
        Ok(Self {
            length,
            heel_to_contact: number(&foot["axle_to_heel_mm"])?,
            stack: if shoe["mounting"] == "clipless" {
                number(&shoe["cleat_stack_mm"])?
            } else {
                0.
            },
            yaw_cos: number(&shoe["yaw_deg"])?.to_radians().cos(),
            pitch: number(&shoe["pitch_deg"])?,
            pedal_top,
            mounted: true,
        })
    }

    fn leg(&self, phase: f64, crank: f64, hip: Point, config: &Configuration) -> Leg {
        let (sin, cos) = phase.to_radians().sin_cos();
        let pedal_axis = [crank * cos, crank * sin];
        let contact = add(pedal_axis, [0., self.pedal_top]);
        let pitch = config
            .foot_motion
            .map_or(self.pitch, |motion| motion.pitch(phase));
        let (sin, cos) = pitch.to_radians().sin_cos();
        let tangent = [cos * self.yaw_cos, sin];
        let normal = [-sin * self.yaw_cos, cos];
        let sole = add(contact, scale(normal, self.stack));
        let heel = add(sole, scale(tangent, -self.heel_to_contact));
        let toe = add(heel, scale(tangent, self.length));
        let ankle = add(
            add(heel, scale(tangent, config.ankle_from_heel_mm)),
            scale(normal, config.ankle_above_sole_mm),
        );
        Leg {
            pedal_axis_xz_mm: pedal_axis,
            pedal_contact_xz_mm: contact,
            heel_xz_mm: heel,
            toe_xz_mm: toe,
            ankle_xz_mm: ankle,
            foot_pitch_deg: pitch,
            foot_basis: if self.mounted {
                "mounted_shoe"
            } else {
                "nominal_foot"
            },
            knee: link(hip, ankle, config.thigh_mm, config.shank_mm, true),
        }
    }
}

fn cycle(foot: &Foot, offset: f64, crank: f64, hip: Point, config: &Configuration) -> Value {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut unreachable = 0;
    for i in 0..CYCLE_SAMPLES {
        let phase = f64::from(i) * 360. / f64::from(CYCLE_SAMPLES);
        let leg = foot.leg(phase + offset, crank, hip, config);
        if let Some(angle) = leg.knee.angle_deg {
            min = min.min(angle);
            max = max.max(angle);
        } else {
            unreachable += 1;
        }
    }
    json!({"knee_range_deg":(unreachable < CYCLE_SAMPLES).then_some([min,max]),
        "unreachable_samples":unreachable})
}

fn bicycle(solved: &Value, omit_top_tube: bool, step_through: bool) -> CoreResult<Value> {
    let geometry = &solved["geometry"];
    let points = &geometry["points"];
    let path = |names: &[&str]| {
        names
            .iter()
            .map(|name| xz(&points[*name]))
            .collect::<CoreResult<Vec<_>>>()
    };
    let mut paths = if !step_through && geometry["tubes"]["down_tube"].is_object() {
        vec![path(&[
            "head_top",
            "head_bottom",
            "bb",
            "rear_axle",
            "seat_top",
        ])?]
    } else {
        vec![
            path(&["head_top", "head_bottom"])?,
            path(&["bb", "rear_axle", "seat_top"])?,
        ]
    };
    paths.push(path(&["head_bottom", "fork_crown", "front_axle"])?);
    if step_through {
        for tube in ["top_tube", "down_tube"] {
            if let Some(path) = geometry["tubing"][tube]["sections"].as_array() {
                paths.push(
                    path.iter()
                        .map(|section| xz(&section["origin_mm"]))
                        .collect::<CoreResult<_>>()?,
                );
            } else if let Some(member) = geometry["tubes"].get(tube) {
                paths.push(vec![xz(&member["start"])?, xz(&member["end"])?]);
            }
        }
        if let Some(members) = geometry["extra_tubes"].as_array() {
            for member in members {
                paths.push(vec![xz(&member["start"])?, xz(&member["end"])?]);
            }
        }
    } else if !omit_top_tube {
        paths.push(path(&["top_head_joint", "seat_top"])?);
    }
    let seat = geometry["seat_curve"]["samples"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Piantone non risolto."))?;
    paths.push(seat.iter().map(xz).collect::<CoreResult<_>>()?);
    let mut wheels = Vec::new();
    for side in ["rear", "front"] {
        let wheel = &solved["wheels"][side];
        let params = &wheel["parameters"];
        wheels.push(json!({"center_xz_mm":xz(&wheel["center_mm"])?,
            "radius_mm":number(&params["tire_bsd_mm"])? / 2. + number(&params["tire_height_mm"])?}));
    }
    Ok(json!({"paths_xz_mm":paths,"wheels":wheels}))
}

pub fn study(
    document: &Value,
    config: Option<&Value>,
    phase: Option<&Value>,
    frame_count: Option<u16>,
    resources: &Resources,
) -> CoreResult<Value> {
    if frame_count.is_some_and(|count| !(2..=CYCLE_SAMPLES).contains(&count)) {
        return Err(CoreError::new(
            "validation_error",
            "/payload/frame_count",
            "Scegli da 2 a 72 pose del giro.",
        ));
    }
    let doc = assembly::promote_document(document)?;
    let config = config
        .or_else(|| doc.get("rider"))
        .map(Configuration::read)
        .transpose()?
        .unwrap_or_default();
    let requested_phase = phase
        .map(|value| {
            value
                .as_f64()
                .filter(|v| (0. ..=360.).contains(v))
                .ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/payload/phase_deg",
                        "La fase deve essere fra 0° e 360°.",
                    )
                    .range("phase_deg", 0., 360., true)
                    .unit("deg")
                })
        })
        .transpose()?;
    let missing: Vec<_> = ["seating", "front_end", "drivetrain"]
        .into_iter()
        .filter(|name| doc[*name].is_null())
        .collect();
    if !missing.is_empty() {
        let mut report = json!({"status":"missing_components","missing":missing,"configuration":config,"saved":doc.get("rider").is_some()});
        config.describe(&doc["front_end"], &mut report);
        return Ok(report);
    }
    let solved = assembly::solve(&doc, resources)?;
    let drive = &solved["drivetrain"];
    let phase = requested_phase
        .unwrap_or(number(&drive["parameters"]["crank_phase_deg"])?)
        .rem_euclid(360.);
    let crank = number(&drive["parameters"]["crank_length_mm"])?;
    let saddle = xz(&solved["seating"]["datums"]["saddle_reference"])?;
    let hip = add(saddle, [config.hip_x_mm, config.hip_z_mm]);
    let (sin, cos) = config.torso_deg.to_radians().sin_cos();
    let shoulder = add(hip, [config.torso_mm * cos, config.torso_mm * sin]);
    let hand = xz(&solved["front_end"]["datums"]["hand_left"])?;
    let arm = link(
        shoulder,
        hand,
        config.upper_arm_mm,
        config.forearm_mm,
        false,
    );
    let left = Foot::read(drive, "left", &config)?;
    let right = Foot::read(drive, "right", &config)?;
    let step = 360. / f64::from(CYCLE_SAMPLES);
    let omit_top_tube = doc["frame"]["geometry"]["topology"]["omit_top_tube"]
        .as_bool()
        .unwrap_or(false);
    let mut report = json!({"status":"ready","configuration":config,"saved":doc.get("rider").is_some(),
        "phase_deg":phase,"contacts":{"saddle_xz_mm":saddle,"hand_xz_mm":hand},
        "pose":{"hip_xz_mm":hip,"shoulder_xz_mm":shoulder,"arm":arm,
            "left":left.leg(phase + 180., crank, hip, &config),
            "right":right.leg(phase, crank, hip, &config)},
        "cycle":{"samples_per_leg":CYCLE_SAMPLES,"step_deg":step,
            "left":cycle(&left,180.,crank,hip,&config),"right":cycle(&right,0.,crank,hip,&config)},
        "bicycle":bicycle(&solved, omit_top_tube,
            doc["frame"]["geometry"]["topology"]["step_through"].is_object())?});
    config.describe(&doc["front_end"], &mut report);
    if let Some(count) = frame_count {
        let step = 360. / f64::from(count);
        let frames: Vec<_> = (0..count)
            .map(|index| {
                let phase = (phase - step * f64::from(index)).rem_euclid(360.);
                json!({"phase_deg":phase,"left":left.leg(phase + 180.,crank,hip,&config),
                "right":right.leg(phase,crank,hip,&config)})
            })
            .collect();
        report["cycle"]["direction"] = json!("decreasing_phase");
        report["cycle"]["frame_step_deg"] = json!(step);
        report["cycle"]["frames"] = json!(frames);
    }
    // The linkage is defined in bicycle coordinates. Place the finished
    // linkage and every bicycle path together, retaining its joint angles.
    let placement = crate::ground::GroundPose::for_geometry(&solved["geometry"]);
    let point = |value: &mut Value| {
        if let (Some(x), Some(z)) = (value[0].as_f64(), value[1].as_f64()) {
            let [x, _, z] = placement.place([x, 0., z]);
            *value = json!([x, z]);
        }
    };
    let leg = |value: &mut Value| {
        for key in [
            "pedal_axis_xz_mm",
            "pedal_contact_xz_mm",
            "heel_xz_mm",
            "toe_xz_mm",
            "ankle_xz_mm",
        ] {
            point(&mut value[key]);
        }
        point(&mut value["knee"]["joint_xz_mm"]);
    };
    for key in ["saddle_xz_mm", "hand_xz_mm"] {
        point(&mut report["contacts"][key]);
    }
    for key in ["hip_xz_mm", "shoulder_xz_mm"] {
        point(&mut report["pose"][key]);
    }
    point(&mut report["pose"]["arm"]["joint_xz_mm"]);
    for wheel in report["bicycle"]["wheels"].as_array_mut().unwrap() {
        point(&mut wheel["center_xz_mm"]);
    }
    for path in report["bicycle"]["paths_xz_mm"].as_array_mut().unwrap() {
        for p in path.as_array_mut().unwrap() {
            point(p);
        }
    }
    for side in ["left", "right"] {
        leg(&mut report["pose"][side]);
        if let Some(frames) = report["cycle"].get_mut("frames") {
            for frame in frames.as_array_mut().unwrap() {
                leg(&mut frame[side]);
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_segments_reject_non_finite_values() {
        let mut body: BodyMeasurements = serde_json::from_value(json!({
            "protocol": V2, "provenance": "assisted", "thigh_mm": 426., "shank_mm": 402.
        }))
        .unwrap();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            body.thigh_mm = Some(bad);
            assert!(body.validate().unwrap_err().path.ends_with("/thigh_mm"));
        }
    }

    #[test]
    fn link_closes_and_reports_unreachable_distance() {
        let result = link([0., 0.], [0., -8.], 5., 5., true);
        assert_eq!(result.joint_xz_mm, Some([3., -4.]));
        assert_eq!(link([0., 0.], [0., -11.], 5., 5., true).reach_gap_mm, 1.);
        assert_eq!(link([0., 0.], [0., -1.], 5., 3., true).status, "too_close");
        assert_eq!(link([0., 0.], [0., 0.], 5., 5., true).status, "coincident");
    }

    #[test]
    fn pitch_interpolates_across_the_phase_seam() {
        let profile = FootMotion {
            phase_a_deg: 330.,
            pitch_a_deg: -10.,
            phase_b_deg: 30.,
            pitch_b_deg: 20.,
        };
        assert_eq!(profile.pitch(330.), -10.);
        assert_eq!(profile.pitch(30.), 20.);
        assert!((profile.pitch(0.) - 5.).abs() < 1e-12);
        assert_eq!(profile.pitch(0.), profile.pitch(360.));
    }

    #[test]
    fn prefill_provenance_validates_overrides_and_refuses_inconsistent_metadata() {
        let valid = Configuration::read(&json!({
            "avatar_basis": "profile_estimated",
            "body_measurements": {
                "protocol": "bikecraft-body-v1",
                "provenance": "self_measured",
                "height_mm": 1756.,
                "inseam_mm": 855.,
                "torso_mm": 593.,
                "arm_mm": 660.,
                "foot_mm": 271.,
                "reference_group": "male",
                "prefill_method": "ansur2-height-quantile-p50-v1",
                "estimated_fields": ["torso_mm", "arm_mm", "foot_mm"]
            }
        }))
        .unwrap();
        assert_eq!(valid.avatar_source()["basis"], "profile_estimated");

        // Unknown method rejected.
        assert!(Configuration::read(&json!({
            "body_measurements": {
                "protocol": "bikecraft-body-v1",
                "provenance": "self_measured",
                "height_mm": 1756.,
                "prefill_method": "unknown-v0"
            }
        }))
        .is_err());

        // Estimated field missing numeric value or missing reference group rejected.
        assert!(Configuration::read(&json!({
            "body_measurements": {
                "protocol": "bikecraft-body-v1",
                "provenance": "self_measured",
                "height_mm": 1756.,
                "reference_group": "male",
                "prefill_method": "ansur2-height-quantile-p50-v1",
                "estimated_fields": ["inseam_mm"]
            }
        }))
        .is_err());

        assert!(Configuration::read(&json!({
            "body_measurements": {
                "protocol": "bikecraft-body-v1",
                "provenance": "self_measured",
                "height_mm": 1756.,
                "inseam_mm": 845.,
                "prefill_method": "ansur2-height-quantile-p50-v1",
                "estimated_fields": ["inseam_mm"]
            }
        }))
        .is_err());
    }
}
