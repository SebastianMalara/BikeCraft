//! Additional straight circular members attached to resolved frame centerlines.
use crate::{accessories::Host, geometry, models::FrameSpec, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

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
            if !(1..=24).contains(&tube.id.len())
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
                if !["seat_tube", "head_tube", "top_tube", "down_tube"]
                    .contains(&anchor.tube.as_str())
                    || !(0. ..=1.).contains(&anchor.fraction)
                    || (self.omit_top_tube && anchor.tube == "top_tube")
                {
                    return Err(CoreError::validation(
                        "Extra tube requires an available host and a fraction from 0 to 1",
                    ));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn resolve(&self, frame: &Value, spec: &FrameSpec) -> CoreResult<Vec<Value>> {
        let position = |anchor: &Attachment| {
            let host = Host::for_tube(&anchor.tube, frame, spec, &Value::Null)?;
            Ok::<_, CoreError>(host.sample(host.length() * anchor.fraction)?.origin)
        };
        self.extra_tubes.iter().map(|tube| {
            let start = position(&tube.start)?;
            let end = position(&tube.end)?;
            let length = geometry::norm(geometry::sub(end, start));
            if length < 1. {
                return Err(CoreError::geometry(format!("Extra tube {} has coincident or nearly coincident ends", tube.id)));
            }
            Ok(json!({"id":tube.id,"start":start,"end":end,"length_mm":length,
                "diameter_mm":tube.diameter_mm,"wall_mm":tube.wall_mm,
                "volume_mm3":std::f64::consts::PI * tube.wall_mm * (tube.diameter_mm - tube.wall_mm) * length}))
        }).collect()
    }
}
