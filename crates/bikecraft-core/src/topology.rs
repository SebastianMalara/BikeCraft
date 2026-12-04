//! Additional straight circular members attached to resolved frame centerlines.
use crate::{accessories::Host, geometry, models::FrameSpec, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_HOSTS: [&str; 10] = [
    "seat_tube",
    "head_tube",
    "top_tube",
    "down_tube",
    "rear_axle",
    "bb_shell",
    "rear_chain_left",
    "rear_chain_drive",
    "rear_seat_left",
    "rear_seat_drive",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    tube: String,
    fraction: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraTube {
    id: String,
    start: Attachment,
    end: Attachment,
    diameter_mm: f64,
    wall_mm: f64,
    /// A declared stock material opts this member into fitted ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    material: Option<TubeMaterial>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TubeMaterial {
    Steel,
    Aluminium,
    Titanium,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NominalJoint {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    position_mm: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<Attachment>,
    #[serde(default, skip_serializing_if = "JointReference::is_bb")]
    reference: JointReference,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum JointReference {
    #[default]
    Bb,
    HeadBottom,
    HeadTop,
    SeatTop,
    RearAxle,
}
impl JointReference {
    fn is_bb(&self) -> bool {
        matches!(self, Self::Bb)
    }
    fn point_name(&self) -> &'static str {
        match self {
            Self::Bb => "bb",
            Self::HeadBottom => "head_bottom",
            Self::HeadTop => "head_top",
            Self::SeatTop => "seat_top",
            Self::RearAxle => "rear_axle",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StepThrough {
    pub spacing_diameters: f64,
    pub head_offset_mm: f64,
    pub seat_offset_mm: f64,
}

impl Default for StepThrough {
    fn default() -> Self {
        Self {
            spacing_diameters: 1.5,
            head_offset_mm: 0.,
            seat_offset_mm: 0.,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FrameTopology {
    pub omit_top_tube: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_through: Option<StepThrough>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub omit_down_tube: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub omit_seat_tube: bool,
    pub extra_tubes: Vec<ExtraTube>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<NominalJoint>,
}

impl FrameTopology {
    pub(crate) fn seat_connections(
        &self,
    ) -> impl Iterator<Item = (usize, &'static str, &'static str)> + '_ {
        self.extra_tubes.iter().enumerate().flat_map(|(i, tube)| {
            [(&tube.start, "start", "end"), (&tube.end, "end", "start")]
                .into_iter()
                .filter(|(a, _, _)| a.tube == "seat_tube")
                .map(move |(_, a, b)| (i, a, b))
        })
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        if let Some(layout) = &self.step_through {
            if self.omit_down_tube || self.omit_seat_tube {
                return Err(CoreError::validation(
                    "Step-through requires down and seat tubes",
                ));
            }
            if !(0.1..=10.).contains(&layout.spacing_diameters)
                || !(-500. ..=500.).contains(&layout.head_offset_mm)
                || !(-500. ..=500.).contains(&layout.seat_offset_mm)
            {
                return Err(CoreError::validation(
                    "Invalid step-through spacing or joint offset",
                ));
            }
        }
        if self.omit_seat_tube && !self.omit_top_tube {
            return Err(CoreError::validation(
                "A seat-tube-less topology requires omitting the top tube",
            ));
        }
        if self.extra_tubes.len() > 32 {
            return Err(CoreError::validation(
                "At most 32 extra tubes are supported",
            ));
        }
        if self.joints.len() > 32 {
            return Err(CoreError::validation(
                "At most 32 nominal joints are supported",
            ));
        }
        let mut joint_ids = BTreeSet::new();
        for joint in &self.joints {
            if !(1..=24).contains(&joint.id.len())
                || !joint.id.as_bytes()[0].is_ascii_lowercase()
                || !joint
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || joint.position_mm.is_some() == joint.host.is_some()
                || joint.position_mm.is_some_and(|position| {
                    !position.iter().all(|x| x.is_finite() && x.abs() <= 10000.)
                })
                || joint.host.as_ref().is_some_and(|host| {
                    !joint.reference.is_bb()
                        || host.tube == "rear_axle"
                        || host.tube.starts_with("joint:")
                        || !(0. ..=1.).contains(&host.fraction)
                        || (self.omit_top_tube && host.tube == "top_tube")
                        || (self.omit_down_tube && host.tube == "down_tube")
                        || (self.omit_seat_tube && host.tube == "seat_tube")
                })
                || !joint_ids.insert(joint.id.as_str())
            {
                return Err(CoreError::validation(
                    "Nominal joint IDs and coordinates must be valid and unique",
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for tube in &self.extra_tubes {
            if STANDARD_HOSTS.contains(&tube.id.as_str())
                || !(1..=24).contains(&tube.id.len())
                || !tube.id.as_bytes()[0].is_ascii_lowercase()
                || !tube
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || !ids.insert(&tube.id)
            {
                return Err(CoreError::validation(
                    "Extra tube IDs must be unique lowercase slugs",
                ));
            }
            if !(6. ..=90.).contains(&tube.diameter_mm)
                || !(0.2..=5.).contains(&tube.wall_mm)
                || tube.wall_mm * 2. >= tube.diameter_mm
                || tube.start.tube == tube.end.tube
            {
                return Err(CoreError::validation(
                    "Invalid extra tube section or identical host tubes",
                ));
            }
            for anchor in [&tube.start, &tube.end] {
                if !(0. ..=1.).contains(&anchor.fraction)
                    || (self.omit_top_tube && anchor.tube == "top_tube")
                    || (self.omit_down_tube && anchor.tube == "down_tube")
                    || (self.omit_seat_tube
                        && matches!(
                            anchor.tube.as_str(),
                            "seat_tube" | "rear_seat_left" | "rear_seat_drive"
                        ))
                {
                    return Err(CoreError::validation(
                        "Extra tube requires an available host and a fraction from 0 to 1",
                    ));
                }
            }
        }
        for joint in &self.joints {
            if let Some(host) = &joint.host {
                if !STANDARD_HOSTS.contains(&host.tube.as_str()) && !ids.contains(&host.tube) {
                    return Err(CoreError::validation(
                        "Hosted joint requires an available modeled member",
                    ));
                }
            }
        }
        self.resolution_order().map(|_| ())
    }

    fn resolution_order(&self) -> CoreResult<Vec<usize>> {
        for tube in &self.extra_tubes {
            for anchor in [&tube.start, &tube.end] {
                if let Some(id) = anchor.tube.strip_prefix("joint:") {
                    if anchor.fraction == 0. && self.joints.iter().any(|joint| joint.id == id) {
                        continue;
                    }
                    return Err(CoreError::validation(format!(
                        "Extra tube {} references missing or invalid joint {}",
                        tube.id, anchor.tube
                    )));
                }
                if !STANDARD_HOSTS.contains(&anchor.tube.as_str())
                    && !self
                        .extra_tubes
                        .iter()
                        .any(|member| member.id == anchor.tube)
                {
                    return Err(CoreError::validation(format!(
                        "Extra tube {} references missing host {}",
                        tube.id, anchor.tube
                    )));
                }
            }
        }
        let joint_hosts: Vec<String> = self
            .joints
            .iter()
            .map(|joint| format!("joint:{}", joint.id))
            .collect();
        let mut ready = BTreeSet::from(STANDARD_HOSTS);
        let mut order = Vec::with_capacity(self.extra_tubes.len());
        while order.len() < self.extra_tubes.len() {
            let resolved_joints: Vec<&str> = self
                .joints
                .iter()
                .zip(&joint_hosts)
                .filter(|(joint, _)| {
                    joint
                        .host
                        .as_ref()
                        .is_none_or(|host| ready.contains(host.tube.as_str()))
                })
                .map(|(_, name)| name.as_str())
                .collect();
            ready.extend(resolved_joints);
            let Some((index, tube)) = self.extra_tubes.iter().enumerate().find(|(_, tube)| {
                !ready.contains(tube.id.as_str())
                    && ready.contains(tube.start.tube.as_str())
                    && ready.contains(tube.end.tube.as_str())
            }) else {
                return Err(CoreError::validation(
                    "Extra tube attachments contain a cycle",
                ));
            };
            ready.insert(&tube.id);
            order.push(index);
        }
        Ok(order)
    }

    /// Whether an extra tube is attached, directly or through joints and other
    /// extra tubes, to a declared rear stay. Such a member cannot host a stay start.
    pub(crate) fn depends_on_rear(&self, id: &str) -> bool {
        fn tube_depends(topology: &FrameTopology, name: &str, seen: &mut BTreeSet<String>) -> bool {
            if let Some(joint_id) = name.strip_prefix("joint:") {
                return topology
                    .joints
                    .iter()
                    .find(|joint| joint.id == joint_id)
                    .and_then(|joint| joint.host.as_ref())
                    .is_some_and(|host| tube_depends(topology, &host.tube, seen));
            }
            if name.starts_with("rear_") && name != "rear_axle" {
                return true;
            }
            let Some(tube) = topology.extra_tubes.iter().find(|tube| tube.id == name) else {
                return false;
            };
            if !seen.insert(name.to_string()) {
                return false;
            }
            tube_depends(topology, &tube.start.tube, seen)
                || tube_depends(topology, &tube.end.tube, seen)
        }
        tube_depends(self, id, &mut BTreeSet::new())
    }

    pub(crate) fn has_extra_tube(&self, id: &str) -> bool {
        self.extra_tubes.iter().any(|tube| tube.id == id)
    }

    /// Axes of the extra tubes that do not depend on the rear triangle, so a stay
    /// start can be hosted on one of them before the rear triangle is resolved.
    pub(crate) fn independent_axes(&self, frame: &Value, spec: &FrameSpec) -> CoreResult<Axes> {
        Ok(self.resolve_members(frame, spec, true)?.1)
    }

    pub(crate) fn resolve(&self, frame: &Value, spec: &FrameSpec) -> CoreResult<Vec<Value>> {
        Ok(self.resolve_members(frame, spec, false)?.0)
    }

    fn resolve_members(
        &self,
        frame: &Value,
        spec: &FrameSpec,
        independent_only: bool,
    ) -> CoreResult<(Vec<Value>, Axes)> {
        let mut axes = Axes::new();
        let mut members = vec![Value::Null; self.extra_tubes.len()];
        for index in self.resolution_order()? {
            let tube = &self.extra_tubes[index];
            if independent_only && self.depends_on_rear(&tube.id) {
                continue;
            }
            let position = |anchor: &Attachment| {
                let anchor = if let Some(id) = anchor.tube.strip_prefix("joint:") {
                    let joint = self
                        .joints
                        .iter()
                        .find(|joint| joint.id == id)
                        .ok_or_else(|| CoreError::geometry("Missing nominal joint"))?;
                    if let Some(host) = &joint.host {
                        host
                    } else {
                        let origin = crate::interfaces::vector(
                            &frame["points"][joint.reference.point_name()],
                        )?;
                        let offset = joint
                            .position_mm
                            .ok_or_else(|| CoreError::geometry("Missing joint coordinates"))?;
                        return Ok(std::array::from_fn(|i| origin[i] + offset[i]));
                    }
                } else {
                    anchor
                };
                host_point(&anchor.tube, anchor.fraction, frame, spec, &axes)
            };
            let start = position(&tube.start)?;
            let end = position(&tube.end)?;
            let length = geometry::norm(geometry::sub(end, start));
            if length < 1. {
                return Err(CoreError::geometry(format!(
                    "Extra tube {} has coincident or nearly coincident ends",
                    tube.id
                )));
            }
            axes.insert(tube.id.clone(), (start, end));
            members[index] = json!({"id":tube.id,"start":start,"end":end,"length_mm":length,
                "diameter_mm":tube.diameter_mm,"wall_mm":tube.wall_mm,
                "volume_mm3":std::f64::consts::PI * tube.wall_mm * (tube.diameter_mm - tube.wall_mm) * length});
            if let Some(material) = tube.material {
                members[index]["material"] = json!(material);
                for (end, anchor) in [("start_host", &tube.start), ("end_host", &tube.end)] {
                    let host = anchor
                        .tube
                        .strip_prefix("joint:")
                        .and_then(|id| self.joints.iter().find(|j| j.id == id))
                        .and_then(|j| j.host.as_ref())
                        .unwrap_or(anchor);
                    let surface = match (host.tube.as_str(), host.fraction) {
                        ("top_tube" | "down_tube", 1.) => "head_tube",
                        ("top_tube", 0.) => "seat_tube",
                        ("down_tube", 0.) => "bb_shell",
                        (id, _) if id.starts_with("joint:") => self
                            .extra_tubes
                            .iter()
                            .find(|t| {
                                t.material.is_none() && (t.start.tube == id || t.end.tube == id)
                            })
                            .map_or(id, |t| t.id.as_str()),
                        (id, _) => id,
                    };
                    members[index][end] = json!(surface);
                }
            }
        }
        Ok((members, axes))
    }
}

pub(crate) type Axes = BTreeMap<String, ([f64; 3], [f64; 3])>;

/// Point at `fraction` along a modeled member: a declared rear stay, the bottom
/// bracket shell, the rear axle line, a resolved extra tube or a standard tube.
pub(crate) fn host_point(
    tube: &str,
    fraction: f64,
    frame: &Value,
    spec: &FrameSpec,
    axes: &Axes,
) -> CoreResult<[f64; 3]> {
    if matches!(
        tube,
        "rear_chain_left" | "rear_chain_drive" | "rear_seat_left" | "rear_seat_drive"
    ) {
        let stay = tube.strip_prefix("rear_").expect("known host");
        let resolved = &frame["rear_triangle"]["stays"][stay];
        if resolved.is_null() {
            return Err(CoreError::geometry(format!(
                "{tube} requires a declared stay"
            )));
        }
        return crate::rear_triangle::centerline_point(resolved, fraction);
    }
    if tube == "bb_shell" {
        let bb = frame["points"]["bb"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing bottom bracket"))?;
        return Ok([
            bb[0]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid bottom bracket"))?,
            spec.bb_width * (fraction - 0.5),
            bb[2]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid bottom bracket"))?,
        ]);
    }
    if tube == "rear_axle" {
        let rear = frame["points"]["rear_axle"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing rear axle"))?;
        return Ok([
            rear[0]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid rear axle"))?,
            spec.rear_old * (fraction - 0.5),
            rear[2]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid rear axle"))?,
        ]);
    }
    if let Some(&(start, end)) = axes.get(tube) {
        return Ok(std::array::from_fn(|i| {
            start[i] + (end[i] - start[i]) * fraction
        }));
    }
    let host = Host::for_tube(tube, frame, spec, &Value::Null)?;
    Ok(host.sample(host.length() * fraction)?.origin)
}

impl FrameTopology {
    /// Resolved nominal datums, including joints which have no attached member yet.
    pub fn drawing_joints(
        &self,
        frame: &Value,
        spec: &FrameSpec,
    ) -> CoreResult<BTreeMap<String, [f64; 3]>> {
        let axes = frame["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                Ok((
                    t["id"].as_str().unwrap().to_owned(),
                    (
                        crate::interfaces::vector(&t["start"])?,
                        crate::interfaces::vector(&t["end"])?,
                    ),
                ))
            })
            .collect::<CoreResult<Axes>>()?;
        self.joints
            .iter()
            .map(|joint| {
                let point = match &joint.host {
                    Some(host) => host_point(&host.tube, host.fraction, frame, spec, &axes)?,
                    None => geometry::add(
                        crate::interfaces::vector(&frame["points"][joint.reference.point_name()])?,
                        joint.position_mm.unwrap(),
                    ),
                };
                Ok((joint.id.clone(), point))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_dependencies_resolve_before_children() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../examples/chained-reinforcement-study.json"
        ))
        .unwrap();
        let mut topology: FrameTopology =
            serde_json::from_value(document["topology"].clone()).unwrap();
        assert!(topology.validate().is_ok());
        assert_eq!(topology.resolution_order().unwrap(), [1, 0]);

        topology.extra_tubes[1].start.tube = "rinforzo".into();
        assert!(topology.validate().unwrap_err().message.contains("cycle"));
        topology.extra_tubes[1].start.tube = "missing".into();
        assert!(topology
            .validate()
            .unwrap_err()
            .message
            .contains("missing host"));
        topology.extra_tubes[1].id = "head_tube".into();
        assert!(topology.validate().is_err());
    }
}
