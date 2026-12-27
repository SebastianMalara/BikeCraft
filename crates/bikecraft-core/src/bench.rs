//! Bench conventions shared by the cut list, the shop drawings and the paper wraps.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PAPER_MM: f64 = 0.10;

pub fn paper_wrap_mm(nominal: f64) -> f64 {
    nominal + std::f64::consts::TAU * PAPER_MM
}

/// The key is the order in the pack. End 1 is always cut first.
pub fn order(joint: &str) -> (u8, u8) {
    match joint {
        "seat_bb" => (0, 1),
        "down_head" => (1, 1),
        "down_bb_seat" | "down_bb" => (1, 2),
        "top_head" => (2, 1),
        "top_seat" => (2, 2),
        "chain_left_bb" => (3, 1),
        "chain_left_dropout" => (3, 2),
        "chain_drive_bb" => (4, 1),
        "chain_drive_dropout" => (4, 2),
        "seat_left_dropout" => (5, 1),
        "seat_left_seat" => (5, 2),
        "seat_drive_dropout" => (6, 1),
        "seat_drive_seat" => (6, 2),
        "chain_bridge_drive" => (7, 1),
        "chain_bridge_left" => (7, 2),
        "seat_bridge_drive" => (8, 1),
        "seat_bridge_left" => (8, 2),
        _ if joint.starts_with("extra:") => (9, if joint.ends_with(":end") { 2 } else { 1 }),
        _ if joint.starts_with("drill:") => (10, 0),
        _ => (11, 0),
    }
}

pub fn delta(first: f64, second: f64) -> f64 {
    (second - first + 90.).rem_euclid(180.) - 90.
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct EndView {
    /// Positive angles go from the seam toward the LEFT generator.
    pub centre_deg: Option<f64>,
    pub first_deg: Option<f64>,
    pub asymmetric: bool,
    /// The rider's left can appear on the right when looking into the end.
    pub left_on_right: bool,
}

impl EndView {
    pub(crate) fn from_depths(depths: &[f64], left_on_right: bool) -> Self {
        // Exclude the repeated seam. The first harmonic measures the slope,
        // the second finds the saddle axis (a plane repeating every 180°).
        let mut first = [0.; 2];
        let mut second = [0.; 2];
        for (i, d) in depths.iter().enumerate() {
            let (s, c) = (std::f64::consts::TAU * i as f64 / depths.len() as f64).sin_cos();
            first[0] += d * c;
            first[1] += d * s;
            second[0] += d * (c * c - s * s);
            second[1] += d * 2. * s * c;
        }
        let amplitude = second[0].hypot(second[1]);
        Self {
            centre_deg: (amplitude > 1e-6).then(|| second[1].atan2(second[0]).to_degrees() / 2.),
            first_deg: None,
            asymmetric: first[0].hypot(first[1]) > (0.5 * amplitude).max(1e-6),
            left_on_right,
        }
    }

    /// End-on diagram in page mm, y down. Dashed lines show End 1.
    pub fn lines(&self, x: f64, y: f64) -> Vec<(Vec<[f64; 2]>, bool)> {
        let sign = if self.left_on_right { 1. } else { -1. };
        let polar = |angle: f64, radius: f64| {
            let (s, c) = angle.to_radians().sin_cos();
            [x + sign * radius * s, y - radius * c]
        };
        let mut lines = vec![(
            (0..=48).map(|i| polar(7.5 * i as f64, 10.)).collect(),
            false,
        )];
        if let Some(angle) = self.centre_deg {
            let bar = |a| vec![polar(a, -9.), polar(a, 9.)];
            if let Some(first) = self.first_deg {
                let d = delta(first, angle);
                if d.abs() >= 0.25 {
                    lines.push((bar(first), true));
                    let end = first + d;
                    let mut arc: Vec<_> = (0..=24)
                        .map(|i| polar(first + d * i as f64 / 24., 6.))
                        .collect();
                    let back = end - d.signum() * d.abs().min(12.);
                    arc.extend([polar(back, 5.5), polar(end, 6.), polar(back, 6.5)]);
                    lines.push((arc, false));
                }
            }
            lines.push((bar(angle), false));
        }
        lines
    }
}

/// Wall at the joint and distance to the thin middle, in mm. The cut
/// list and the drawing must agree on where the reinforcement stops.
pub fn butt(report: &Value) -> Option<[f64; 2]> {
    let profile: Vec<[f64; 2]> =
        serde_json::from_value(report["source"]["wall_stations_from_joint_mm"].clone()).ok()?;
    let thin = profile.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let thick = profile.iter().map(|p| p[1]).fold(0., f64::max);
    if thick - thin < 0.01 {
        return None;
    }
    let start = profile.iter().find(|p| p[1] <= thin + 1e-9)?[0];
    Some([profile.first()?[1], start])
}

// Workshop pages and loose wraps must refer to the same size, even
// after another size in the project has been edited.
/// `room` is the most letters of the size label: paper takes it whole, the
/// workshop CSVs keep their short cell.
pub(crate) fn member_stamp(document: &Value, room: usize) -> Option<String> {
    use crate::{json, size_run};
    size_run::active(document).map(|row| {
        let label = row["label"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(room)
            .collect::<String>();
        let hash = json::revision(&size_run::single(document));
        format!("{label} ({}) / r{}", row["id"], &hash[..12])
    })
}

pub fn stamp(document: &Value, date: &str) -> String {
    let mut stamp = member_stamp(document, usize::MAX)
        .unwrap_or_else(|| format!("rev {}", &crate::json::revision(document)[..8]));
    if !date.is_empty() {
        stamp.push_str(" · ");
        stamp.push_str(date);
    }
    stamp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workshop_stamp_identifies_only_the_printed_size() {
        let mut doc = serde_json::json!({"size_family":{"active":1, "members":[
            {"id":0, "label":"S"}, {"id":1, "label":"M"}
        ]}});
        let stamp_m = stamp(&doc, "2026-01-01");
        assert!(stamp_m.starts_with("M (1) / r") && stamp_m.ends_with("2026-01-01"));
        doc["size_family"]["members"][0]["label"] = serde_json::json!("XS");
        assert_eq!(stamp_m, stamp(&doc, "2026-01-01"));
        doc["geometry"] = serde_json::json!({"stack":566});
        assert_ne!(stamp_m, stamp(&doc, "2026-01-01"));
    }

    #[test]
    fn saddle_phase_is_signed_and_wraps_at_a_half_turn() {
        for phase in [-12_f64, 12.] {
            let depths: Vec<_> = (0..360)
                .map(|i| 20. + (2. * (i as f64 - phase)).to_radians().cos())
                .collect();
            let view = EndView::from_depths(&depths, false);
            assert!((view.centre_deg.unwrap() - phase).abs() < 1e-8);
            assert!(!view.asymmetric);
        }
        assert_eq!(delta(86., -82.), 12.);
        assert_eq!(delta(-86., 82.), -12.);
    }
}
