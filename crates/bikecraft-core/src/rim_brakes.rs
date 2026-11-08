use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::caliper_bridge::BridgeMount;

use crate::{
    assembly::Wheel,
    geometry::{dot, sub},
    interfaces::{add, cross, distance, scale, Vector},
    CoreError, CoreResult,
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mount {
    Central,
    Cantilever,
}

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct RimSpec {
    mount_family: Mount,
    angle_deg: f64,
    mount_radius_mm: f64,
    mount_setback_mm: f64,
    boss_spacing_mm: f64,
    pad_drop_mm: f64,
    pad_gap_mm: f64,
    pad_height_mm: f64,
    pad_length_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) bridge_mount: Option<BridgeMount>,
}

impl Default for RimSpec {
    fn default() -> Self {
        Self {
            mount_family: Mount::Central,
            angle_deg: 90.,
            mount_radius_mm: 366.,
            mount_setback_mm: 0.,
            boss_spacing_mm: 80.,
            pad_drop_mm: 5.,
            pad_gap_mm: 1.5,
            pad_height_mm: 7.,
            pad_length_mm: 42.,
            bridge_mount: None,
        }
    }
}

impl RimSpec {
    pub(super) fn for_side(side: &str) -> Self {
        Self {
            angle_deg: if side == "front" { 110. } else { 55. },
            ..Self::default()
        }
    }

    pub(super) fn validate(&self) -> CoreResult<()> {
        let dimensions = [
            (self.angle_deg, -180., 180.),
            (self.mount_radius_mm, 120., 450.),
            (self.mount_setback_mm, -60., 60.),
            (self.boss_spacing_mm, 40., 130.),
            (self.pad_drop_mm, 0., 35.),
            (self.pad_gap_mm, 0., 12.),
            (self.pad_height_mm, 3., 16.),
            (self.pad_length_mm, 20., 70.),
        ];
        if dimensions
            .iter()
            .any(|&(v, min, max)| !(min..=max).contains(&v))
        {
            return Err(CoreError::validation(
                "Rim brake dimensions are out of bounds",
            ));
        }
        if let Some(mount) = &self.bridge_mount {
            if !matches!(self.mount_family, Mount::Central) {
                return Err(CoreError::validation(
                    "Bridge mounting is only available on a rear central rim brake",
                ));
            }
            mount.validate()?;
        }
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        side: &str,
        axle: Vector,
        wheel: &Wheel,
        geometry: &Value,
        primitives: &mut Vec<Value>,
    ) -> Value {
        let (sn, cs) = self.angle_deg.to_radians().sin_cos();
        let mut radial = [cs, 0., sn];
        let lateral = [0., 1., 0.];
        let (attachment, bridge_report) =
            self.bridge_mount.as_ref().map_or((None, None), |config| {
                let (attachment, report) = config.resolve(geometry, axle, primitives);
                (attachment, Some(report))
            });
        if let Some(mount) = &attachment {
            let [x, _, z] = mount.radial;
            let length = x.hypot(z);
            if length > 1e-8 {
                radial = [x / length, 0., z / length];
            }
        }
        let tangent = cross(radial, lateral);
        let bead = wheel.rim_bsd_mm / 2.;
        let pad_r = bead - self.pad_drop_mm;
        let pad_y = wheel.rim_width_mm / 2. + self.pad_gap_mm + 2.5;
        let point = |r, y, t| {
            add(
                add(add(axle, scale(radial, r)), [0., y, 0.]),
                scale(tangent, t),
            )
        };
        let paired = matches!(self.mount_family, Mount::Cantilever);
        let arm_y = if paired {
            self.boss_spacing_mm / 2.
        } else {
            (wheel.tire_width_mm / 2. + 6.).max(pad_y + 4.)
        };
        let free_mount = point(self.mount_radius_mm, 0., self.mount_setback_mm);
        let mount = attachment.as_ref().map_or(free_mount, |a| a.face);
        let mount_axis = attachment.as_ref().map_or(tangent, |a| a.outward);
        let (body_radial, body_lateral, body_tangent) =
            attachment.as_ref().map_or((radial, lateral, tangent), |a| {
                let y = cross(a.outward, a.radial);
                let sign = if dot(y, lateral) < 0. { -1. } else { 1. };
                (a.radial, scale(y, sign), scale(a.outward, sign))
            });
        let reach = attachment
            .as_ref()
            .map_or(self.mount_radius_mm, |_| dot(sub(mount, axle), radial))
            - pad_r;
        let mut mounts = Vec::new();
        let mut pads = Vec::new();
        for (sign, name) in [(1., "left"), (-1., "right")] {
            let pad = point(pad_r, sign * pad_y, 0.);
            pads.push(pad);
            primitives.push(envelope(
                format!("{side}_rim_pad_{name}"),
                pad,
                [self.pad_height_mm, 5., self.pad_length_mm],
                [radial, lateral, tangent],
            ));
            let start = add(mount, scale(body_lateral, sign * arm_y));
            let length = distance(pad, start);
            if length > 1e-8 {
                let x = scale(add(pad, scale(start, -1.)), 1. / length);
                let mut normal = cross(x, tangent);
                if distance(normal, [0.; 3]) <= 1e-8 {
                    normal = cross(x, lateral);
                }
                let y = scale(normal, 1. / distance(normal, [0.; 3]));
                primitives.push(envelope(
                    format!("{side}_rim_arm_{name}"),
                    scale(add(start, pad), 0.5),
                    [length, 6., 10.],
                    [x, y, cross(x, y)],
                ));
            }
            if paired {
                mounts.push(start);
                primitives.push(
                    json!({"id":format!("{side}_rim_boss_{name}"),"kind":"cylinder",
                    "start_mm":add(start,scale(tangent,-6.)),"end_mm":add(start,scale(tangent,6.)),
                    "diameter_mm":8}),
                );
            }
        }
        if !paired {
            mounts.push(mount);
            primitives.push(envelope(
                format!("{side}_rim_bridge"),
                attachment
                    .as_ref()
                    .map_or(mount, |a| add(mount, scale(a.outward, 7.))),
                [8., 2. * arm_y + 6., 14.],
                [body_radial, body_lateral, body_tangent],
            ));
        }
        let track_inner = bead - wheel.rim_depth_mm;
        let pad_inner = pad_r - self.pad_height_mm / 2.;
        let pad_outer = (pad_r + self.pad_height_mm / 2.).hypot(self.pad_length_mm / 2.);
        let alignment = if track_inner <= pad_inner + 1e-8 && pad_outer <= bead + 1e-8 {
            "within_envelope"
        } else {
            "overhang"
        };
        let mut result = json!({
            "kind":"rim","mount_center_mm":mount,"bolt_centers_mm":mounts,"mount_axis":mount_axis,
            "bolt_spacing_mm":paired.then_some(self.boss_spacing_mm),
            "pad_centers_mm":pads,"pad_radius_mm":pad_r,"rim_radial_band_mm":[track_inner,bead],
            "signed_radial_reach_mm":reach,"pad_rim_alignment":alignment,
            "fit":"not_evaluated"
        });
        if let Some(report) = bridge_report {
            result["bridge_mount"] = report;
        }
        result
    }
}

fn envelope(id: String, center: Vector, dimensions: Vector, axes: [Vector; 3]) -> Value {
    json!({"id":id,"kind":"oriented_box","center_mm":center,"x_axis":axes[0],"y_axis":axes[1],
        "z_axis":axes[2],"dimensions_mm":dimensions})
}
