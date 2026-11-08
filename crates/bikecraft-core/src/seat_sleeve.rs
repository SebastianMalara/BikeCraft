//! Coaxial external reinforcement on the final straight seat-tube segment.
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
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if !(5. ..=300.).contains(&self.length_mm)
            || !(0.2..=10.).contains(&self.wall_mm)
            || !(0. ..=300.).contains(&self.setback_mm)
            || !(0. ..=5.).contains(&self.radial_gap_mm)
        {
            return Err(CoreError::validation(
                "Seat sleeve dimensions are out of bounds",
            ));
        }
        Ok(())
    }

    pub(crate) fn resolve(
        &self,
        top: Vector,
        seat: &Value,
        custom: Option<&Value>,
        standard_od: f64,
        rear: Vector,
        rear_radius: f64,
    ) -> CoreResult<Value> {
        let (terminal_start, stations) = if let Some(tube) = custom {
            let stations = tube["stations"].as_array().unwrap();
            if stations[0]["section"]["kind"] != "round" {
                return Err(CoreError::geometry(
                    "Seat sleeve requires a circular seat tube section",
                ));
            }
            let segment = tube["path"]["segments"].as_array().unwrap().last().unwrap();
            (
                vector(&segment["start_mm"])?,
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
            let start = if seat["radius"].is_null() {
                0
            } else {
                samples.len() - 2
            };
            let terminal = vector(&samples[start])?;
            (
                terminal,
                vec![[0., standard_od], [norm(sub(top, terminal)), standard_od]],
            )
        };
        let travel = sub(top, terminal_start);
        if self.setback_mm + self.length_mm > norm(travel) + 1e-8 {
            return Err(CoreError::geometry(
                "Seat sleeve must stay on the upper straight segment",
            ));
        }
        let axis = unit(travel)?;
        let radial = [axis[2], 0., -axis[0]];
        let end = sub(top, scale(axis, self.setback_mm));
        let start = sub(end, scale(axis, self.length_mm));
        let last = stations.last().unwrap()[0] - self.setback_mm;
        let first = (last - self.length_mm).max(0.);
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
