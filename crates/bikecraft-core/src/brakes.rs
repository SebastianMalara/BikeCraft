use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{
    assembly::Wheel,
    interfaces::{add, scale, vector, Vector},
    models::coerce_number,
    CoreError, CoreResult,
};

#[path = "caliper_bridge.rs"]
mod caliper_bridge;
#[path = "rim_brakes.rs"]
mod rim_brakes;

const PATTERN_SOURCE: &str = "SRAM GEN.0000000005232 Rev V, pp. 6–7";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MountFamily {
    FlatMount,
    FlatThru,
    PostMount,
    IsMount,
}

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CaliperEnvelope {
    radial_length_mm: f64,
    cheek_thickness_mm: f64,
    tangential_width_mm: f64,
}
impl Default for CaliperEnvelope {
    fn default() -> Self {
        Self {
            radial_length_mm: 16.,
            cheek_thickness_mm: 6.,
            tangential_width_mm: 34.,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct DiscBrake {
    rotor_diameter_mm: f64,
    rotor_thickness_mm: f64,
    track_width_mm: f64,
    rotor_inset_mm: f64,
    caliper_angle_deg: f64,
    mount_family: MountFamily,
    mount_radius_mm: f64,
    mount_inset_mm: f64,
    adapter: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    caliper_envelope: Option<CaliperEnvelope>,
}

impl Default for DiscBrake {
    fn default() -> Self {
        Self {
            rotor_diameter_mm: 160.,
            rotor_thickness_mm: 1.8,
            track_width_mm: 14.,
            rotor_inset_mm: 13.,
            caliper_angle_deg: 55.,
            mount_family: MountFamily::FlatMount,
            mount_radius_mm: 65.,
            mount_inset_mm: 8.,
            adapter: false,
            caliper_envelope: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum TaggedBrake {
    Rim(rim_brakes::RimSpec),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Brake {
    Disc(DiscBrake),
    Tagged(TaggedBrake),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Brakes {
    front: Option<Brake>,
    rear: Option<Brake>,
}

fn coerce_side(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        if fields.get("kind").is_some_and(|k| k == "rim")
            && fields
                .get("mount_family")
                .is_some_and(|m| m == "cantilever")
        {
            fields.entry("mount_radius_mm").or_insert(json!(280));
        }
        if let Some(hardware) = fields
            .get_mut("bridge_mount")
            .and_then(|mount| mount.get_mut("hardware"))
            .and_then(Value::as_object_mut)
        {
            if let Some(shape) = hardware.get_mut("nut_shape").and_then(Value::as_object_mut) {
                for key in ["head_height_mm", "bore_diameter_mm"] {
                    if let Some(value) = shape.get_mut(key) {
                        coerce_number(value);
                    }
                }
            }
            for (key, value) in hardware {
                if key != "nut_shape" {
                    coerce_number(value);
                }
            }
        }
        for (name, value) in fields {
            if !["adapter", "mount_family", "kind", "bridge_mount"].contains(&name.as_str()) {
                coerce_number(value);
            }
        }
    }
}

impl Brakes {
    pub(crate) fn coerce(value: &mut Value) {
        if let Some(sides) = value.as_object_mut() {
            for side in sides.values_mut() {
                coerce_side(side);
            }
        }
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        if matches!(&self.front, Some(Brake::Tagged(TaggedBrake::Rim(b))) if b.bridge_mount.is_some())
        {
            return Err(CoreError::validation(
                "Bridge mounting is only available on a rear central rim brake",
            ));
        }
        if matches!(&self.rear, Some(Brake::Disc(b)) if matches!(b.mount_family, MountFamily::FlatThru))
        {
            return Err(CoreError::validation(
                "Flat thru-bolt is a fork mounting pattern",
            ));
        }
        for brake in [&self.front, &self.rear].into_iter().flatten() {
            let b = match brake {
                Brake::Disc(b) => b,
                Brake::Tagged(TaggedBrake::Rim(b)) => {
                    b.validate()?;
                    continue;
                }
            };
            if let Some(c) = &b.caliper_envelope {
                if !(10. ..=50.).contains(&c.radial_length_mm)
                    || !(2. ..=20.).contains(&c.cheek_thickness_mm)
                    || !(10. ..=100.).contains(&c.tangential_width_mm)
                {
                    return Err(CoreError::validation(
                        "Disc brake dimensions are out of bounds",
                    ));
                }
            }
            if [
                (b.rotor_diameter_mm, 120., 240.),
                (b.rotor_thickness_mm, 1., 4.),
                (b.track_width_mm, 5., 30.),
                (b.rotor_inset_mm, 2., 40.),
                (b.caliper_angle_deg, -180., 180.),
                (b.mount_radius_mm, 25., 180.),
                (b.mount_inset_mm, 0., 40.),
            ]
            .iter()
            .any(|&(v, min, max)| !(min..=max).contains(&v))
            {
                return Err(CoreError::validation(
                    "Disc brake dimensions are out of bounds",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn validate_hubs(&self, front_old: f64, rear_old: f64) -> CoreResult<()> {
        for (brake, old) in [(&self.front, front_old), (&self.rear, rear_old)] {
            if matches!(brake, Some(Brake::Disc(b)) if
                b.rotor_inset_mm + b.rotor_thickness_mm / 2. >= old / 2.
                    || b.mount_inset_mm >= old / 2.)
            {
                return Err(CoreError::validation(
                    "Brake rotor and mount must remain left of the wheel center",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn apply(self, edits: Map<String, Value>) -> CoreResult<Option<Self>> {
        let mut result = self;
        for (side, changes) in edits {
            let target = match side.as_str() {
                "front" => &mut result.front,
                "rear" => &mut result.rear,
                _ => return Err(CoreError::validation("Brake changes require front or rear")),
            };
            if changes.is_null() {
                *target = None;
                continue;
            }
            let changes = changes
                .as_object()
                .ok_or_else(|| CoreError::validation("Brake side must be an object or null"))?;
            let current = json!(target);
            let current_kind = current["kind"].as_str().unwrap_or("disc");
            let kind = match changes.get("kind") {
                None => current_kind,
                Some(value) => value.as_str().unwrap_or_default(),
            };
            let mut pending = if !current.is_null() && current_kind == kind {
                current.clone()
            } else if kind == "rim" {
                json!(TaggedBrake::Rim(rim_brakes::RimSpec::for_side(&side)))
            } else if kind == "disc" {
                json!(DiscBrake {
                    caliper_angle_deg: if side == "front" { 125. } else { 55. },
                    adapter: side == "front",
                    ..DiscBrake::default()
                })
            } else {
                return Err(CoreError::validation("Brake kind must be disc or rim"));
            };
            let mut edits = changes.clone();
            if kind == "disc" {
                edits.remove("kind");
            }
            if kind == "rim"
                && edits
                    .get("mount_family")
                    .is_some_and(|family| *family != pending["mount_family"])
            {
                if edits["mount_family"] == "cantilever" {
                    pending.as_object_mut().unwrap().remove("bridge_mount");
                }
                pending["mount_radius_mm"] = if edits["mount_family"] == "cantilever" {
                    json!(280)
                } else {
                    json!(366)
                };
            }
            pending.as_object_mut().unwrap().extend(edits);
            coerce_side(&mut pending);
            *target = Some(
                serde_json::from_value(pending)
                    .map_err(|e| CoreError::validation(e.to_string()))?,
            );
        }
        result.validate()?;
        Ok((result.front.is_some() || result.rear.is_some()).then_some(result))
    }

    pub(crate) fn resolve(
        &self,
        geometry: &Value,
        front_wheel: &Wheel,
        rear_wheel: &Wheel,
    ) -> CoreResult<Value> {
        let mut primitives = Vec::new();
        let mut sides = Map::new();
        for (side, brake, wheel) in [
            ("front", &self.front, front_wheel),
            ("rear", &self.rear, rear_wheel),
        ] {
            let Some(brake) = brake else { continue };
            let axle = vector(&geometry["points"][format!("{side}_axle")])?;
            let b = match brake {
                Brake::Disc(b) => b,
                Brake::Tagged(TaggedBrake::Rim(b)) => {
                    sides.insert(
                        side.into(),
                        b.resolve(side, axle, wheel, geometry, &mut primitives),
                    );
                    continue;
                }
            };
            let old = wheel.hub_old_mm;
            let rotor_y = old / 2. - b.rotor_inset_mm;
            let mount_y = old / 2. - b.mount_inset_mm;
            let radius = b.rotor_diameter_mm / 2.;
            let (sin, cos) = b.caliper_angle_deg.to_radians().sin_cos();
            let radial = [cos, 0., sin];
            let lateral = [0., 1., 0.];
            let tangent = [-sin, 0., cos];
            let point = |r, y| add(add(axle, scale(radial, r)), [0., y, 0.]);
            let rotor = point(0., rotor_y);
            primitives.push(
                json!({"id":format!("{side}_rotor"),"kind":"annulus","center_mm":rotor,
                "axis":lateral,"outer_radius_mm":radius,"inner_radius_mm":radius-b.track_width_mm,
                "thickness_mm":b.rotor_thickness_mm}),
            );
            let mut envelope = |role, center: Vector, dimensions: Vector| {
                primitives.push(json!({"id":format!("{side}_{role}"),"kind":"oriented_box",
                    "center_mm":center,"x_axis":radial,"y_axis":lateral,"z_axis":tangent,"dimensions_mm":dimensions}));
            };
            let gap = b.rotor_thickness_mm + 2.;
            let default_caliper = CaliperEnvelope::default();
            let caliper = b.caliper_envelope.as_ref().unwrap_or(&default_caliper);
            envelope(
                "caliper_outboard",
                point(
                    radius + 5. - caliper.radial_length_mm / 2.,
                    rotor_y + gap / 2. + caliper.cheek_thickness_mm / 2.,
                ),
                [
                    caliper.radial_length_mm,
                    caliper.cheek_thickness_mm,
                    caliper.tangential_width_mm,
                ],
            );
            envelope(
                "caliper_inboard",
                point(
                    radius + 5. - caliper.radial_length_mm / 2.,
                    rotor_y - gap / 2. - caliper.cheek_thickness_mm / 2.,
                ),
                [
                    caliper.radial_length_mm,
                    caliper.cheek_thickness_mm,
                    caliper.tangential_width_mm,
                ],
            );
            envelope(
                "caliper_bridge",
                point(radius + 5., rotor_y),
                [6., gap, caliper.tangential_width_mm],
            );

            let pitch = match b.mount_family {
                MountFamily::FlatMount if side == "front" => 70.,
                MountFamily::FlatMount | MountFamily::FlatThru => 34.,
                MountFamily::PostMount => 74.,
                MountFamily::IsMount => 51.,
            };
            let mount = point(b.mount_radius_mm, mount_y);
            let bolt_centers = [-1., 1.].map(|sign| add(mount, scale(tangent, sign * pitch / 2.)));
            envelope("mount", mount, [8., 6., pitch + 12.]);
            if b.adapter {
                let cheek_y = rotor_y
                    + (gap / 2. + caliper.cheek_thickness_mm / 2.).copysign(mount_y - rotor_y);
                envelope(
                    "adapter",
                    point(
                        (radius + 5. + b.mount_radius_mm) / 2.,
                        (cheek_y + mount_y) / 2.,
                    ),
                    [
                        (radius + 5. - b.mount_radius_mm).abs() + 6.,
                        (cheek_y - mount_y).abs() + 4.,
                        30.,
                    ],
                );
            }
            sides.insert(side.into(), json!({"rotor_center_mm":rotor,"mount_center_mm":mount,
                "bolt_centers_mm":bolt_centers,"bolt_spacing_mm":pitch,"pattern_source":PATTERN_SOURCE,"fit":"not_evaluated"}));
        }
        Ok(json!({"sides":sides,"primitives":primitives}))
    }
}
