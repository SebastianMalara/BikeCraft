//! Additional straight circular members attached to resolved frame centerlines.
use crate::{accessories::Host, geometry, models::FrameSpec, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_HOSTS: [&str; 7] = [
    "seat_tube",
    "head_tube",
    "top_tube",
    "down_tube",
    "rear_axle",
    "bb_shell",
    "rear_chain_left",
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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FrameTopology {
    pub omit_top_tube: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub omit_down_tube: bool,
    pub extra_tubes: Vec<ExtraTube>,
}

impl FrameTopology {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if self.extra_tubes.len() > 8 {
            return Err(CoreError::validation(
                "At most eight extra tubes are supported",
            ));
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
                {
                    return Err(CoreError::validation(
                        "Extra tube requires an available host and a fraction from 0 to 1",
                    ));
                }
            }
        }
        self.resolution_order().map(|_| ())
    }

    fn resolution_order(&self) -> CoreResult<Vec<usize>> {
        for tube in &self.extra_tubes {
            for anchor in [&tube.start, &tube.end] {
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
        let mut ready = BTreeSet::from(STANDARD_HOSTS);
        let mut order = Vec::with_capacity(self.extra_tubes.len());
        while order.len() < self.extra_tubes.len() {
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

    pub(crate) fn resolve(&self, frame: &Value, spec: &FrameSpec) -> CoreResult<Vec<Value>> {
        let mut axes = BTreeMap::<&str, ([f64; 3], [f64; 3])>::new();
        let mut members = vec![Value::Null; self.extra_tubes.len()];
        for index in self.resolution_order()? {
            let tube = &self.extra_tubes[index];
            let position = |anchor: &Attachment| {
                if anchor.tube == "rear_chain_left" {
                    let segments = frame["rear_triangle"]["stays"]["chain_left"]["segments"]
                        .as_array()
                        .filter(|s| s.len() == 1 && s[0]["kind"] == "line")
                        .ok_or_else(|| {
                            CoreError::geometry(
                                "rear_chain_left requires a declared straight left chainstay",
                            )
                        })?;
                    let point = |key: &str| -> CoreResult<[f64; 3]> {
                        let values = segments[0][key]
                            .as_array()
                            .filter(|v| v.len() == 3)
                            .ok_or_else(|| {
                                CoreError::geometry("Invalid left chainstay centerline")
                            })?;
                        Ok([
                            values[0].as_f64().ok_or_else(|| {
                                CoreError::geometry("Invalid left chainstay centerline")
                            })?,
                            values[1].as_f64().ok_or_else(|| {
                                CoreError::geometry("Invalid left chainstay centerline")
                            })?,
                            values[2].as_f64().ok_or_else(|| {
                                CoreError::geometry("Invalid left chainstay centerline")
                            })?,
                        ])
                    };
                    let start = point("start_mm")?;
                    let end = point("end_mm")?;
                    return Ok(std::array::from_fn(|i| {
                        start[i] + (end[i] - start[i]) * anchor.fraction
                    }));
                }
                if anchor.tube == "bb_shell" {
                    let bb = frame["points"]["bb"]
                        .as_array()
                        .ok_or_else(|| CoreError::geometry("Missing bottom bracket"))?;
                    return Ok([
                        bb[0]
                            .as_f64()
                            .ok_or_else(|| CoreError::geometry("Invalid bottom bracket"))?,
                        spec.bb_width * (anchor.fraction - 0.5),
                        bb[2]
                            .as_f64()
                            .ok_or_else(|| CoreError::geometry("Invalid bottom bracket"))?,
                    ]);
                }
                if anchor.tube == "rear_axle" {
                    let rear = frame["points"]["rear_axle"]
                        .as_array()
                        .ok_or_else(|| CoreError::geometry("Missing rear axle"))?;
                    return Ok([
                        rear[0]
                            .as_f64()
                            .ok_or_else(|| CoreError::geometry("Invalid rear axle"))?,
                        spec.rear_old * (anchor.fraction - 0.5),
                        rear[2]
                            .as_f64()
                            .ok_or_else(|| CoreError::geometry("Invalid rear axle"))?,
                    ]);
                }
                if let Some(&(start, end)) = axes.get(anchor.tube.as_str()) {
                    return Ok(std::array::from_fn(|i| {
                        start[i] + (end[i] - start[i]) * anchor.fraction
                    }));
                }
                let host = Host::for_tube(&anchor.tube, frame, spec, &Value::Null)?;
                Ok::<_, CoreError>(host.sample(host.length() * anchor.fraction)?.origin)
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
            axes.insert(&tube.id, (start, end));
            members[index] = json!({"id":tube.id,"start":start,"end":end,"length_mm":length,
                "diameter_mm":tube.diameter_mm,"wall_mm":tube.wall_mm,
                "volume_mm3":std::f64::consts::PI * tube.wall_mm * (tube.diameter_mm - tube.wall_mm) * length});
        }
        Ok(members)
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
