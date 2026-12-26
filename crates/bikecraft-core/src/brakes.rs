use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{
    assembly::Wheel,
    interfaces::{add, cross, scale, unit, vector, Vector},
    models::coerce_number,
    CoreError, CoreResult,
};

#[path = "caliper_bridge.rs"]
mod caliper_bridge;
#[path = "rim_brakes.rs"]
mod rim_brakes;

const SLIDER_HOST: &str = "slider_insert_left";
const PATTERN_SOURCE: &str = "SRAM GEN.0000000005232 Rev V, pp. 6–7";

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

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
    caliper_angle_deg: Option<f64>,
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
            caliper_angle_deg: None,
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

fn disc_bounds(measures: &[(&'static str, f64, f64, f64)]) -> CoreResult<()> {
    for &(field, value, min, max) in measures {
        if !(min..=max).contains(&value) {
            return Err(
                CoreError::validation("Disc brake dimensions are out of bounds")
                    .range(field, min, max, true),
            );
        }
    }
    Ok(())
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
    pub(crate) fn rear_summary(&self) -> (Option<&'static str>, Option<&'static str>) {
        match &self.rear {
            Some(Brake::Disc(disc)) => (
                Some("disc"),
                Some(match disc.mount_family {
                    MountFamily::FlatMount => "flat_mount",
                    MountFamily::FlatThru => "flat_thru",
                    MountFamily::PostMount => "post_mount",
                    MountFamily::IsMount => "is_mount",
                }),
            ),
            Some(Brake::Tagged(TaggedBrake::Rim(_))) => (Some("rim"), None),
            None => (None, None),
        }
    }

    pub(crate) fn validate_slider(&self, binding: &Value) -> CoreResult<()> {
        let (Some(kind), mount) = self.rear_summary() else {
            return Ok(());
        };
        let expected = &binding["interfaces"]["brake_mount"];
        if kind != "disc" || mount != expected.as_str() {
            return Err(CoreError::geometry(format!(
                "Change the rear brake or sliding dropout (insert {}, brake {})",
                expected,
                mount.unwrap_or(kind)
            ))
            .mismatch_words(
                "dropout_insert",
                expected.as_str().unwrap_or_default(),
                "brake",
                mount.unwrap_or(kind),
            ));
        }
        if let Some(Brake::Disc(disc)) = &self.rear {
            if let Some(diameter) = binding["parameters"]["rotor_diameter_mm"].as_f64() {
                if diameter != disc.rotor_diameter_mm {
                    return Err(CoreError::geometry(format!(
                        "Choose a {diameter} mm rear rotor for this insert (current {} mm)",
                        disc.rotor_diameter_mm
                    )));
                }
            }
        }
        Ok(())
    }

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
                disc_bounds(&[
                    ("radial_length_mm", c.radial_length_mm, 10., 50.),
                    ("cheek_thickness_mm", c.cheek_thickness_mm, 2., 20.),
                    ("tangential_width_mm", c.tangential_width_mm, 10., 100.),
                ])?;
            }
            disc_bounds(&[
                ("rotor_diameter_mm", b.rotor_diameter_mm, 120., 240.),
                ("rotor_thickness_mm", b.rotor_thickness_mm, 1., 4.),
                ("track_width_mm", b.track_width_mm, 5., 30.),
                ("rotor_inset_mm", b.rotor_inset_mm, 2., 40.),
                ("mount_radius_mm", b.mount_radius_mm, 25., 180.),
                ("mount_inset_mm", b.mount_inset_mm, 0., 40.),
                (
                    "caliper_angle_deg",
                    b.caliper_angle_deg.unwrap_or(0.),
                    -180.,
                    180.,
                ),
            ])?;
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
        front_end: &Value,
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
            let (host, mut host_center, host_axis) =
                disc_mount_host(side, b, geometry, axle, front_end)?;
            if side == "front" {
                host_center[1] = old / 2.;
            }
            let angle = b.caliper_angle_deg.unwrap_or_else(|| {
                (host_axis[2].atan2(host_axis[0]).to_degrees() + 240.).rem_euclid(360.) - 180.
            });
            let (sin, cos) = angle.to_radians().sin_cos();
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
            let mut envelope = |role: &str,
                                center: Vector,
                                dimensions: Vector,
                                x_axis: Vector,
                                z_axis: Vector| {
                primitives.push(json!({"id":format!("{side}_{role}"),"kind":"oriented_box",
                    "center_mm":center,"x_axis":x_axis,"y_axis":lateral,"z_axis":z_axis,"dimensions_mm":dimensions}));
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
                radial,
                tangent,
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
                radial,
                tangent,
            );
            envelope(
                "caliper_bridge",
                point(radius + 5., rotor_y),
                [6., gap, caliper.tangential_width_mm],
                radial,
                tangent,
            );

            // The insert is located, but the maker's bolt datums are unknown.
            // Keep the rotor and schematic caliper only, never inferred bosses.
            if host == SLIDER_HOST {
                sides.insert(
                    side.into(),
                    json!({
                        "rotor_center_mm":rotor, "mount_host":host, "mount_axis":host_axis,
                        "host_center_mm":host_center, "fit":"not_evaluated",
                        "caliper_angle_deg":angle, "placement":"schematic"
                    }),
                );
                continue;
            }

            let pitch = match b.mount_family {
                MountFamily::FlatMount if side == "front" => 70.,
                MountFamily::FlatMount | MountFamily::FlatThru => 34.,
                MountFamily::PostMount => 74.,
                MountFamily::IsMount => 51.,
            };
            let mount = [host_center[0], mount_y, host_center[2]];
            let bolt_centers =
                [-1., 1.].map(|sign| add(mount, scale(host_axis, sign * pitch / 2.)));
            let normal = [host_axis[2], 0., -host_axis[0]];
            envelope("mount", mount, [8., 6., pitch + 12.], normal, host_axis);
            let cheek_y =
                rotor_y + (gap / 2. + caliper.cheek_thickness_mm / 2.).copysign(mount_y - rotor_y);
            let cheek_center = point(radius + 5. - caliper.radial_length_mm / 2., cheek_y);
            let order = if host_axis
                .iter()
                .zip(tangent)
                .map(|(a, b)| a * b)
                .sum::<f64>()
                >= 0.
            {
                1.
            } else {
                -1.
            };
            for (index, (sign, bolt)) in [-1., 1.].into_iter().zip(bolt_centers).enumerate() {
                let end = add(
                    cheek_center,
                    scale(
                        tangent,
                        sign * order * (caliper.tangential_width_mm / 2. - 3.),
                    ),
                );
                let delta = [end[0] - bolt[0], 0., end[2] - bolt[2]];
                let length = delta[0].hypot(delta[2]);
                let axis = if length > 1e-9 {
                    scale(delta, 1. / length)
                } else {
                    radial
                };
                envelope(
                    &format!("caliper_ear_{index}"),
                    scale(add(bolt, end), 0.5),
                    [length + 6., (cheek_y - mount_y).abs() + 6., 6.],
                    axis,
                    [-axis[2], 0., axis[0]],
                );
            }
            if b.adapter {
                envelope(
                    "adapter",
                    add(mount, scale(normal, -8.)),
                    [8., (cheek_y - mount_y).abs() + 6., pitch + 12.],
                    normal,
                    host_axis,
                );
            }
            sides.insert(side.into(), json!({"rotor_center_mm":rotor,"mount_center_mm":mount,
                "bolt_centers_mm":bolt_centers,"bolt_spacing_mm":pitch,"pattern_source":PATTERN_SOURCE,"fit":"not_evaluated",
                "mount_host":host,"mount_axis":host_axis,"host_center_mm":host_center,
                "caliper_angle_deg":angle,"placement":if b.caliper_angle_deg.is_none() {"automatic"} else {"manual"}}));
        }
        Ok(json!({"sides":sides,"primitives":primitives}))
    }
}

/// Axle-relative station on the actual host. Flat rear mounts use the chainstay;
/// the generic post/IS arrangement uses the seatstay. No OEM fit is implied.
fn disc_mount_host(
    side: &str,
    brake: &DiscBrake,
    geometry: &Value,
    axle: Vector,
    front_end: &Value,
) -> CoreResult<(&'static str, Vector, Vector)> {
    let dropout = &geometry["rear_triangle"]["dropouts"];
    if side == "rear" && dropout["binding"]["interfaces"]["motion"] == "horizontal" {
        let y = dropout["left_reference_y_mm"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing slider reference plane"))?;
        let axis = dropout
            .get("plate_x_axis")
            .map(vector)
            .transpose()?
            .unwrap_or([1., 0., 0.]);
        return Ok((SLIDER_HOST, add(axle, [0., y, 0.]), axis));
    }
    let host = if side == "front" {
        "fork_left"
    } else if matches!(brake.mount_family, MountFamily::FlatMount) {
        "chain_left"
    } else {
        "seat_left"
    };
    let stay = &geometry["rear_triangle"]["stays"][host];
    let blade = front_end["primitives"]
        .as_array()
        .and_then(|parts| parts.iter().find(|p| p["id"] == "fork_blade_left"));
    let (center, direction) = if let ("front", Some(blade)) = (side, blade) {
        let base = vector(&blade["end_mm"])?;
        let direction = unit(sub(vector(&blade["start_mm"])?, base))?;
        let delta = sub(axle, base);
        let station =
            delta.iter().zip(direction).map(|(a, b)| a * b).sum::<f64>() + brake.mount_radius_mm;
        (add(base, scale(direction, station)), direction)
    } else if side == "rear" && !stay.is_null() {
        let pieces = stay["segments"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing rear stay segments"))?;
        let n = |v: &Value| {
            v.as_f64()
                .ok_or_else(|| CoreError::geometry("Missing rear stay station"))
        };
        let last = pieces
            .last()
            .ok_or_else(|| CoreError::geometry("Missing rear stay segments"))?;
        let station = (n(&last["s1_mm"])? - brake.mount_radius_mm).max(0.);
        let piece = pieces
            .iter()
            .find(|p| p["s1_mm"].as_f64().is_some_and(|s| station <= s + 1e-9))
            .unwrap_or(last);
        let f = ((station - n(&piece["s0_mm"])?) / (n(&piece["s1_mm"])? - n(&piece["s0_mm"])?))
            .clamp(0., 1.);
        let start = vector(&piece["start_mm"])?;
        if piece["kind"] == "arc" {
            let center = vector(&piece["center_mm"])?;
            let radial = sub(start, center);
            let normal = vector(&piece["normal"])?;
            let (sin, cos) = (f * n(&piece["angle_rad"])?).sin_cos();
            let rotated = add(scale(radial, cos), scale(cross(normal, radial), sin));
            (
                add(center, rotated),
                scale(unit(cross(normal, rotated))?, -1.),
            )
        } else {
            let delta = sub(vector(&piece["end_mm"])?, start);
            (add(start, scale(delta, f)), scale(unit(delta)?, -1.))
        }
    } else {
        let target = if side == "front" {
            "fork_crown"
        } else if host == "chain_left" {
            "bb"
        } else {
            "seat_top"
        };
        let direction = unit(sub(vector(&geometry["points"][target])?, axle))?;
        (
            add(axle, scale(direction, brake.mount_radius_mm)),
            direction,
        )
    };
    Ok((host, center, unit([direction[0], 0., direction[2]])?))
}

#[cfg(test)]
mod placement_tests {
    use super::*;

    #[test]
    fn all_mounts_and_integer_rotors_have_attached_patterns_and_straddle_the_track() {
        let geometry = json!({"points":{
            "front_axle":[400.,0.,70.], "fork_crown":[240.,0.,450.],
            "rear_axle":[-420.,0.,70.], "bb":[0.,0.,0.], "seat_top":[-140.,0.,500.]
        }});
        let wheel = Wheel::assumed(622., 35., 35., 100.);
        for family in [
            MountFamily::FlatMount,
            MountFamily::FlatThru,
            MountFamily::PostMount,
            MountFamily::IsMount,
        ] {
            for diameter in 120..=240 {
                let settings = Brakes {
                    front: Some(Brake::Disc(DiscBrake {
                        mount_family: family,
                        rotor_diameter_mm: diameter as f64,
                        ..DiscBrake::default()
                    })),
                    rear: if matches!(family, MountFamily::FlatThru) {
                        None
                    } else {
                        Some(Brake::Disc(DiscBrake {
                            mount_family: family,
                            rotor_diameter_mm: diameter as f64,
                            ..DiscBrake::default()
                        }))
                    },
                };
                let solved = settings
                    .resolve(&geometry, &wheel, &wheel, &Value::Null)
                    .unwrap();
                for (side, mount) in solved["sides"].as_object().unwrap() {
                    let axle = vector(&geometry["points"][format!("{side}_axle")]).unwrap();
                    let host = vector(&mount["mount_axis"]).unwrap();
                    let bolts = mount["bolt_centers_mm"].as_array().unwrap();
                    let axis =
                        unit(sub(vector(&bolts[1]).unwrap(), vector(&bolts[0]).unwrap())).unwrap();
                    assert!(axis.iter().zip(host).all(|(a, b)| (a - b).abs() < 1e-9));
                    let body = solved["primitives"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|p| p["id"] == format!("{side}_caliper_outboard"))
                        .unwrap();
                    let tangent = vector(&body["z_axis"]).unwrap();
                    assert!(
                        host.iter()
                            .zip(tangent)
                            .map(|(a, b)| a * b)
                            .sum::<f64>()
                            .abs()
                            > 35_f64.to_radians().cos()
                    );
                    let delta = sub(vector(&body["center_mm"]).unwrap(), axle);
                    let radius = delta[0].hypot(delta[2]);
                    assert!(
                        radius - 8. < diameter as f64 / 2. && radius + 8. > diameter as f64 / 2.
                    );
                    assert_eq!(mount["placement"], "automatic");
                }
                for p in solved["primitives"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["kind"] == "oriented_box")
                {
                    let x = vector(&p["x_axis"]).unwrap();
                    let y = vector(&p["y_axis"]).unwrap();
                    let z = vector(&p["z_axis"]).unwrap();
                    assert!(cross(x, y).iter().zip(z).all(|(a, b)| (a - b).abs() < 1e-9));
                }
            }
        }
    }
}
