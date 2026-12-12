//! Published ANSUR II anthropometric estimator for rider body measurements and avatar segments.
//!
//! Primary source:
//! Gordon, C. C., Blackwell, C. L., Bradtmiller, B., Parham, J. L., Barrientos, P., Paquette, S. P.,
//! Corner, B. D., Carson, J. M., Venezia, J. C., Rockwell, B. M., Mucher, M., & Kristensen, S.
//! (December 2014). *2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*
//! (Technical Report NATICK/TR-15/007). U.S. Army Natick Soldier Research, Development and Engineering
//! Center (NSRDEC).
//! - Landing page: <https://www.openlab.psu.edu/datasets/ansur2/>
//! - Report PDF: <https://tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf>
//! - DACOWITS copy: <https://dacowits.defense.gov/LinkClick.aspx?fileticket=EbsKcm6A10U%3D&portalid=48>
//! - Public working database CSVs:
//!   - Male (n = 4,082): <https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv>
//!   - Female (n = 1,986): <https://tools.openlab.psu.edu/publicData/ANSUR_II_FEMALE_Public.csv>
//!
//! Body prefill (`ansur2-height-quantile-p50-v1`) uses a linear conditional median fit
//! (minimum sum of absolute residuals) for each measurement and reference group. Height is
//! Stature (75); the target columns are Crotch Height (27), Suprasternale Height (76) minus
//! Crotch Height, Acromion-Radiale (3) plus Radiale-Stylion (67) plus half Palm Length (65),
//! and Foot Length (36). See `field_citations` in the bundled table for landmark differences.
//! Fits are limited to the observed sample range (1491–1993 mm M, 1409–1829 mm F).
//! The separate avatar mapping uses OLS to estimate sagittal segments. Both paths round
//! with `floor(x + 0.5)` to whole millimetres.

use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const PREFILL_METHOD: &str = "ansur2-height-quantile-p50-v1";
pub const AVATAR_MAPPING_METHOD: &str = "ansur2-body-to-avatar-v1";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceGroup {
    Male,
    Female,
}

impl ReferenceGroup {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct LinearModel {
    pub intercept_mm: f64,
    pub slope: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BodyToAvatarModel {
    pub source_field: String,
    pub intercept_mm: f64,
    pub slope: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GroupData {
    pub code: String,
    pub n: usize,
    pub stature_min_mm: f64,
    pub stature_max_mm: f64,
    pub from_height: BTreeMap<String, LinearModel>,
    pub avatar_from_body: BTreeMap<String, BodyToAvatarModel>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Groups {
    pub male: GroupData,
    pub female: GroupData,
    pub unspecified: GroupData,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Dataset {
    pub dataset_id: String,
    pub prefill_method: String,
    pub avatar_mapping_method: String,
    pub groups: Groups,
}

static DATASET: OnceLock<Dataset> = OnceLock::new();

pub fn dataset() -> &'static Dataset {
    DATASET.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../src/bikecraft/data/rider_anthropometry.json"
        ))
        .expect("valid bundled ANSUR II anthropometry table")
    })
}

/// Positive half-up rounding to whole mm matching JS `Math.floor(x + 0.5)` and Python `math.floor(x + 0.5)`.
pub fn round_mm(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn eval_linear(model: &LinearModel, x: f64) -> f64 {
    round_mm(model.intercept_mm + model.slope * x)
}

fn eval_body_model(model: &BodyToAvatarModel, x: f64) -> f64 {
    round_mm(model.intercept_mm + model.slope * x)
}

pub fn group_data(group: Option<ReferenceGroup>) -> &'static GroupData {
    let groups = &dataset().groups;
    match group {
        Some(ReferenceGroup::Male) => &groups.male,
        Some(ReferenceGroup::Female) => &groups.female,
        None => &groups.unspecified,
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BodyPrefill {
    pub reference_group: ReferenceGroup,
    pub prefill_method: &'static str,
    pub height_mm: f64,
    pub inseam_mm: f64,
    pub torso_mm: f64,
    pub arm_mm: f64,
    pub foot_mm: f64,
}

/// Estimate BikeCraft body measurements (`bikecraft-body-v1`) from stature and ANSUR II M/F group.
/// Refuses statures outside the group's observed ANSUR II sample range.
pub fn estimate_body_from_height(height_mm: f64, group: ReferenceGroup) -> CoreResult<BodyPrefill> {
    let g = group_data(Some(group));
    if !height_mm.is_finite() || height_mm < g.stature_min_mm || height_mm > g.stature_max_mm {
        return Err(CoreError::new(
            "validation_error",
            "/payload/height_mm",
            format!(
                "Stature must be within the ANSUR II {} reference range ({:.0}–{:.0} mm).",
                g.code, g.stature_min_mm, g.stature_max_mm
            ),
        ));
    }
    Ok(BodyPrefill {
        reference_group: group,
        prefill_method: PREFILL_METHOD,
        height_mm,
        inseam_mm: eval_linear(&g.from_height["inseam_mm"], height_mm),
        torso_mm: eval_linear(&g.from_height["torso_mm"], height_mm),
        arm_mm: eval_linear(&g.from_height["arm_mm"], height_mm),
        foot_mm: eval_linear(&g.from_height["foot_mm"], height_mm),
    })
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct AvatarEstimate {
    pub method: &'static str,
    pub reference_group: Option<ReferenceGroup>,
    pub thigh_mm: Option<f64>,
    pub shank_mm: Option<f64>,
    pub torso_mm: Option<f64>,
    pub upper_arm_mm: Option<f64>,
    pub forearm_mm: Option<f64>,
    pub nominal_foot_mm: Option<f64>,
    pub nominal_heel_to_pedal_mm: Option<f64>,
    pub ankle_above_sole_mm: Option<f64>,
    /// Maps each derived avatar field name to the body measurement field that drove it.
    pub derived_fields: BTreeMap<String, String>,
    /// Mappable avatar fields that had no applicable body measurement (or out-of-range stature).
    pub example_fields: Vec<String>,
    /// True when `height_mm` was present but fell outside the ANSUR II adult stature range.
    pub height_out_of_range: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BodyInputs {
    pub height_mm: Option<f64>,
    pub inseam_mm: Option<f64>,
    pub torso_mm: Option<f64>,
    pub arm_mm: Option<f64>,
    pub foot_mm: Option<f64>,
    pub reference_group: Option<ReferenceGroup>,
}

/// Derive sagittal avatar segment lengths from saved BikeCraft body measurements using the
/// documented ANSUR II (NATICK/TR-15/007, Dec 2014) regression mappings.
///
/// Priority per segment:
/// 1. Direct body measurement (`inseam_mm`, `torso_mm`, `arm_mm`, `foot_mm`) when present.
/// 2. Height-conditioned ANSUR II fallback when `height_mm` is present and within the group's
///    observed ANSUR II stature range.
/// 3. Otherwise left `None` (caller retains mannequin example values and labels them as such).
pub fn estimate_avatar_from_body(inputs: BodyInputs) -> AvatarEstimate {
    estimate_with_legs(inputs, None)
}

/// The measured pair is atomic. Never infer one link from the other.
pub fn estimate_with_legs(inputs: BodyInputs, legs: Option<(f64, f64)>) -> AvatarEstimate {
    let g = group_data(inputs.reference_group);
    let valid_height = inputs
        .height_mm
        .filter(|h| h.is_finite() && *h >= g.stature_min_mm && *h <= g.stature_max_mm);
    let height_out_of_range = inputs.height_mm.is_some() && valid_height.is_none();

    let mut est = AvatarEstimate {
        method: AVATAR_MAPPING_METHOD,
        reference_group: inputs.reference_group,
        height_out_of_range,
        ..AvatarEstimate::default()
    };

    if let Some((thigh, shank)) = legs {
        est.thigh_mm = Some(thigh);
        est.shank_mm = Some(shank);
        for key in ["thigh_mm", "shank_mm"] {
            est.derived_fields.insert(key.into(), key.into());
        }
    } else if let Some(inseam) = inputs.inseam_mm {
        est.thigh_mm = Some(eval_body_model(&g.avatar_from_body["thigh_mm"], inseam));
        est.shank_mm = Some(eval_body_model(&g.avatar_from_body["shank_mm"], inseam));
        est.derived_fields
            .insert("thigh_mm".into(), "inseam_mm".into());
        est.derived_fields
            .insert("shank_mm".into(), "inseam_mm".into());
    } else if let Some(h) = valid_height {
        est.thigh_mm = Some(eval_linear(&g.from_height["avatar_thigh_mm"], h));
        est.shank_mm = Some(eval_linear(&g.from_height["avatar_shank_mm"], h));
        est.derived_fields
            .insert("thigh_mm".into(), "height_mm".into());
        est.derived_fields
            .insert("shank_mm".into(), "height_mm".into());
    } else {
        est.example_fields.push("thigh_mm".into());
        est.example_fields.push("shank_mm".into());
    }

    // Torso (hip-to-shoulder): prefer body torso_mm, fallback to height_mm.
    if let Some(torso) = inputs.torso_mm {
        est.torso_mm = Some(eval_body_model(&g.avatar_from_body["torso_mm"], torso));
        est.derived_fields
            .insert("torso_mm".into(), "torso_mm".into());
    } else if let Some(h) = valid_height {
        est.torso_mm = Some(eval_linear(&g.from_height["avatar_torso_mm"], h));
        est.derived_fields
            .insert("torso_mm".into(), "height_mm".into());
    } else {
        est.example_fields.push("torso_mm".into());
    }

    // Upper arm and forearm-to-grip: prefer arm_mm (preserving upper_arm + forearm == arm_mm),
    // fallback to height_mm.
    if let Some(arm) = inputs.arm_mm {
        let upper = eval_body_model(&g.avatar_from_body["upper_arm_mm"], arm);
        let forearm = round_mm(arm - upper);
        est.upper_arm_mm = Some(upper);
        est.forearm_mm = Some(forearm);
        est.derived_fields
            .insert("upper_arm_mm".into(), "arm_mm".into());
        est.derived_fields
            .insert("forearm_mm".into(), "arm_mm".into());
    } else if let Some(h) = valid_height {
        est.upper_arm_mm = Some(eval_linear(&g.from_height["avatar_upper_arm_mm"], h));
        est.forearm_mm = Some(eval_linear(&g.from_height["avatar_forearm_mm"], h));
        est.derived_fields
            .insert("upper_arm_mm".into(), "height_mm".into());
        est.derived_fields
            .insert("forearm_mm".into(), "height_mm".into());
    } else {
        est.example_fields.push("upper_arm_mm".into());
        est.example_fields.push("forearm_mm".into());
    }

    // Foot landmarks: prefer foot_mm, fallback to height_mm.
    if let Some(foot) = inputs.foot_mm {
        let foot_rounded = round_mm(foot);
        let heel_to_pedal = eval_body_model(&g.avatar_from_body["nominal_heel_to_pedal_mm"], foot)
            .min(foot_rounded - 1.)
            .max(1.);
        let ankle_z = eval_body_model(&g.avatar_from_body["ankle_above_sole_mm"], foot);
        est.nominal_foot_mm = Some(foot_rounded);
        est.nominal_heel_to_pedal_mm = Some(heel_to_pedal);
        est.ankle_above_sole_mm = Some(ankle_z);
        est.derived_fields
            .insert("nominal_foot_mm".into(), "foot_mm".into());
        est.derived_fields
            .insert("nominal_heel_to_pedal_mm".into(), "foot_mm".into());
        est.derived_fields
            .insert("ankle_above_sole_mm".into(), "foot_mm".into());
    } else if let Some(h) = valid_height {
        let foot_est = eval_linear(&g.from_height["nominal_foot_mm"], h);
        let heel_to_pedal = eval_linear(&g.from_height["nominal_heel_to_pedal_mm"], h)
            .min(foot_est - 1.)
            .max(1.);
        let ankle_z = eval_linear(&g.from_height["ankle_above_sole_mm"], h);
        est.nominal_foot_mm = Some(foot_est);
        est.nominal_heel_to_pedal_mm = Some(heel_to_pedal);
        est.ankle_above_sole_mm = Some(ankle_z);
        est.derived_fields
            .insert("nominal_foot_mm".into(), "height_mm".into());
        est.derived_fields
            .insert("nominal_heel_to_pedal_mm".into(), "height_mm".into());
        est.derived_fields
            .insert("ankle_above_sole_mm".into(), "height_mm".into());
    } else {
        est.example_fields.push("nominal_foot_mm".into());
        est.example_fields.push("nominal_heel_to_pedal_mm".into());
        est.example_fields.push("ankle_above_sole_mm".into());
    }

    est
}

/// Only pass a measured inseam. Thresholds are advisory and independent.
#[derive(Debug, Serialize)]
pub struct LegWarning {
    pub field: &'static str,
    pub entered_mm: f64,
    pub expected_mm: f64,
}

pub fn leg_warnings(
    group: Option<ReferenceGroup>,
    measured_inseam: Option<f64>,
    legs: Option<(f64, f64)>,
) -> Vec<LegWarning> {
    let mut warnings = Vec::new();
    if let (Some(inseam), Some((thigh, shank))) = (measured_inseam, legs) {
        let models = &group_data(group).avatar_from_body;
        let t = eval_body_model(&models["thigh_mm"], inseam);
        let s = eval_body_model(&models["shank_mm"], inseam);
        for (field, entered_mm, expected_mm, limit) in [
            ("thigh_mm", thigh, t, 45.),
            ("shank_mm", shank, s, 30.),
            ("leg_sum_mm", thigh + shank, t + s, 45.),
        ] {
            if (entered_mm - expected_mm).abs() > limit {
                warnings.push(LegWarning {
                    field,
                    entered_mm,
                    expected_mm,
                });
            }
        }
    }
    warnings
}

/// Nominal 20 mm steps at the hood centres, before flare.
#[derive(Serialize)]
pub struct HoodSpacing {
    pub shoulder_width_mm: f64,
    pub current_mm: f64,
    pub try_mm: Vec<f64>,
}

pub fn hood_spacing(front: &serde_json::Value, shoulders: Option<f64>) -> Option<HoodSpacing> {
    if front["handlebar_kind"] != "drop" {
        return None;
    }
    let width = shoulders?;
    let mut sizes = vec![(width / 20.).floor() * 20., (width / 20.).ceil() * 20.];
    sizes.dedup();
    Some(HoodSpacing {
        shoulder_width_mm: width,
        current_mm: front["drop_width_mm"].as_f64()?,
        try_mm: sizes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansur2_body_prefill_matches_source_medians_and_boundaries() {
        // Conditional medians independently fitted to the public CSVs cited above.
        let m = estimate_body_from_height(1756., ReferenceGroup::Male).unwrap();
        assert_eq!(
            [m.inseam_mm, m.torso_mm, m.arm_mm, m.foot_mm],
            [845., 593., 660., 271.]
        );
        let f = estimate_body_from_height(1628., ReferenceGroup::Female).unwrap();
        assert_eq!(
            [f.inseam_mm, f.torso_mm, f.arm_mm, f.foot_mm],
            [781., 547., 606., 246.]
        );

        // Boundaries succeed; out-of-range statures are refused.
        assert!(estimate_body_from_height(1491., ReferenceGroup::Male).is_ok());
        assert!(estimate_body_from_height(1993., ReferenceGroup::Male).is_ok());
        assert!(estimate_body_from_height(1490., ReferenceGroup::Male).is_err());
        assert!(estimate_body_from_height(1994., ReferenceGroup::Male).is_err());
        assert!(estimate_body_from_height(1409., ReferenceGroup::Female).is_ok());
        assert!(estimate_body_from_height(1829., ReferenceGroup::Female).is_ok());
        assert!(estimate_body_from_height(1408., ReferenceGroup::Female).is_err());
        assert!(estimate_body_from_height(1830., ReferenceGroup::Female).is_err());
    }

    #[test]
    fn body_to_avatar_mapping_prefers_direct_measurements_and_preserves_arm_sum() {
        let est = estimate_avatar_from_body(BodyInputs {
            height_mm: Some(1780.),
            inseam_mm: Some(842.),
            torso_mm: Some(610.),
            arm_mm: Some(640.),
            foot_mm: Some(271.),
            reference_group: None,
        });
        assert!(est.example_fields.is_empty());
        assert_eq!(est.derived_fields["thigh_mm"], "inseam_mm");
        assert_eq!(est.derived_fields["torso_mm"], "torso_mm");
        assert_eq!(est.derived_fields["upper_arm_mm"], "arm_mm");
        assert_eq!(est.derived_fields["nominal_foot_mm"], "foot_mm");
        assert_eq!(
            est.upper_arm_mm.unwrap() + est.forearm_mm.unwrap(),
            640.,
            "upper arm + forearm must sum exactly to arm_mm"
        );
        assert_eq!(est.nominal_foot_mm, Some(271.));

        // Partial profile without height leaves unmapped segments as example_fields.
        let partial = estimate_avatar_from_body(BodyInputs {
            inseam_mm: Some(842.),
            foot_mm: Some(271.),
            ..BodyInputs::default()
        });
        assert!(partial.thigh_mm.is_some());
        assert!(partial.shank_mm.is_some());
        assert!(partial.torso_mm.is_none());
        assert!(partial.upper_arm_mm.is_none());
        assert!(partial.example_fields.contains(&"torso_mm".to_string()));
        assert!(partial.example_fields.contains(&"upper_arm_mm".to_string()));
    }
}
