//! Coaxial external reinforcement on the straight ends of the seat tube.
use crate::{
    geometry::{add, norm, scale, sub, unit},
    interfaces::{vector, Vector},
    steering::signed_section_distance,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatSleeve {
    pub length_mm: f64,
    pub wall_mm: f64,
    #[serde(default)]
    pub setback_mm: f64,
    #[serde(default)]
    pub radial_gap_mm: f64,
}

impl SeatSleeve {
    /// `name` is the frame field the sleeve is stored in.
    pub(crate) fn validate(&self, name: &str) -> CoreResult<()> {
        for (key, value, lo, hi) in [
            ("length_mm", self.length_mm, 5., 300.),
            ("wall_mm", self.wall_mm, 0.2, 10.),
            ("setback_mm", self.setback_mm, 0., 300.),
            ("radial_gap_mm", self.radial_gap_mm, 0., 5.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(
                    CoreError::validation("Seat sleeve dimensions are out of bounds")
                        .range_of(&format!("{name}.{key}"), lo, hi),
                );
            }
        }
        Ok(())
    }

    pub(crate) fn resolve(
        &self,
        seat: &Value,
        custom: Option<&Value>,
        standard_od: f64,
        (rear, rear_radius): (Vector, f64),
        lower: bool,
    ) -> CoreResult<Value> {
        let (line_start, line_end, stations) = if let Some(tube) = custom {
            let stations = tube["stations"].as_array().unwrap();
            if stations[0]["section"]["kind"] != "round" {
                return Err(CoreError::geometry(
                    "Seat sleeve requires a circular seat tube section",
                ));
            }
            let segments = tube["path"]["segments"].as_array().unwrap();
            let segment = if lower {
                &segments[0]
            } else {
                segments.last().unwrap()
            };
            (
                vector(&segment["start_mm"])?,
                vector(&segment["end_mm"])?,
                stations
                    .iter()
                    .map(|s| {
                        [
                            s["s_mm"].as_f64().unwrap(),
                            s["section"]["width_mm"].as_f64().unwrap(),
                        ]
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            let samples = seat["samples"].as_array().unwrap();
            let (first, last) = if seat["radius"].is_null() {
                (0, samples.len() - 1)
            } else if lower {
                (0, 1)
            } else {
                (samples.len() - 2, samples.len() - 1)
            };
            let start = vector(&samples[first])?;
            let end = vector(&samples[last])?;
            (
                start,
                end,
                vec![[0., standard_od], [norm(sub(end, start)), standard_od]],
            )
        };
        let travel = sub(line_end, line_start);
        if self.setback_mm + self.length_mm > norm(travel) + 1e-8 {
            let segment = if lower { "lower" } else { "upper" };
            return Err(CoreError::geometry(format!(
                "Seat sleeve must stay on the {segment} straight segment"
            )));
        }
        let axis = unit(travel)?;
        let radial = [axis[2], 0., -axis[0]];
        let (start, first) = if lower {
            (
                add(line_start, scale(axis, self.setback_mm)),
                self.setback_mm,
            )
        } else {
            let offset = self.setback_mm + self.length_mm;
            (
                sub(line_end, scale(axis, offset)),
                (stations.last().unwrap()[0] - offset).max(0.),
            )
        };
        let end = add(start, scale(axis, self.length_mm));
        let last = first + self.length_mm;
        let diameter_at = |s: f64| {
            let pair = stations
                .windows(2)
                .find(|pair| s <= pair[1][0])
                .unwrap_or_else(|| &stations[stations.len() - 2..]);
            let (a, b) = (pair[0], pair[1]);
            let t = ((s - a[0]) / (b[0] - a[0])).clamp(0., 1.);
            a[1] + (b[1] - a[1]) * t
        };
        let mut profile = vec![[0., diameter_at(first) / 2. + self.radial_gap_mm]];
        profile.extend(
            stations
                .iter()
                .filter(|s| first + 1e-8 < s[0] && s[0] < last - 1e-8)
                .map(|[s, diameter]| [s - first, diameter / 2. + self.radial_gap_mm]),
        );
        profile.push([self.length_mm, diameter_at(last) / 2. + self.radial_gap_mm]);
        let meridian = |[s, radius]: [f64; 2], side| {
            let [x, _, z] = add(
                add(start, scale(axis, s)),
                scale(radial, side * (radius + self.wall_mm)),
            );
            [x, z]
        };
        let outline: Vec<_> = profile
            .iter()
            .map(|&p| meridian(p, 1.))
            .chain(profile.iter().rev().map(|&p| meridian(p, -1.)))
            .collect();
        let volume = std::f64::consts::PI
            * self.wall_mm
            * profile
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]) * (w[0][1] + w[1][1] + self.wall_mm))
                .sum::<f64>();
        let gap = signed_section_distance([rear[0], rear[2]], &outline) - rear_radius;
        Ok(
            json!({"start_mm":start,"end_mm":end,"axis":axis,"bore_profile_mm":profile,
            "length_mm":self.length_mm,"wall_mm":self.wall_mm,"radial_gap_mm":self.radial_gap_mm,
            "outline_xz_mm":outline,"volume_mm3":volume,"rear_disk_gap_mm":gap}),
        )
    }
}
