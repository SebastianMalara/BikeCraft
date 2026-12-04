// Published ANSUR II anthropometric estimator shared by Studio (Self-hosted and Online).
//
// Primary source:
// Gordon, C. C., Blackwell, C. L., Bradtmiller, B., Parham, J. L., Barrientos, P., Paquette, S. P.,
// Corner, B. D., Carson, J. M., Venezia, J. C., Rockwell, B. M., Mucher, M., & Kristensen, S.
// (December 2014). 2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics
// (Technical Report NATICK/TR-15/007). U.S. Army NSRDEC.
// Landing page: https://www.openlab.psu.edu/datasets/ansur2/
// Report PDF:   https://tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf
// DACOWITS PDF: https://dacowits.defense.gov/LinkClick.aspx?fileticket=EbsKcm6A10U%3D&portalid=48
// Male CSV (n=4082):   https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv
// Female CSV (n=1986): https://tools.openlab.psu.edu/publicData/ANSUR_II_FEMALE_Public.csv
//
// Keep DATA identical to src/bikecraft/data/rider_anthropometry.json (verified by automated parity tests).

export const RIDER_ANTHROPOMETRY = {
  "dataset_id": "ansur2-2012-working",
  "prefill_method": "ansur2-height-ols-p50-v1",
  "avatar_mapping_method": "ansur2-body-to-avatar-v1",
  "point_estimate": "height-conditioned 50th percentile (OLS conditional expectation E[Y | stature, sex], verified symmetric within +-1.0 mm residual median)",
  "precision_mm": 1,
  "rounding": "half_up_positive_mm (floor(x + 0.5))",
  "source": {
    "title": "2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics",
    "authors": "Gordon, C. C., Blackwell, C. L., Bradtmiller, B., Parham, J. L., Barrientos, P., Paquette, S. P., Corner, B. D., Carson, J. M., Venezia, J. C., Rockwell, B. M., Mucher, M., & Kristensen, S.",
    "report_number": "NATICK/TR-15/007",
    "year": 2014,
    "month": "December",
    "publisher": "U.S. Army Natick Soldier Research, Development and Engineering Center (NSRDEC)",
    "landing_url": "https://www.openlab.psu.edu/datasets/ansur2/",
    "report_pdf_url": "https://tools.openlab.psu.edu/publicData/ANSURII-TR15-007.pdf",
    "male_csv_url": "https://tools.openlab.psu.edu/publicData/ANSUR_II_MALE_Public.csv",
    "female_csv_url": "https://tools.openlab.psu.edu/publicData/ANSUR_II_FEMALE_Public.csv",
    "dacowits_report_url": "https://dacowits.defense.gov/LinkClick.aspx?fileticket=EbsKcm6A10U%3D&portalid=48",
    "population": "U.S. Army adult active-duty, Reserve, and National Guard personnel (2012 ANSUR II working database)"
  },
  "groups": {
    "male": {
      "code": "M",
      "n": 4082,
      "stature_min_mm": 1491,
      "stature_max_mm": 1993,
      "stature_p1_mm": 1600,
      "stature_p50_mm": 1755,
      "stature_p99_mm": 1927,
      "stature_mean_mm": 1756.21,
      "stature_sd_mm": 68.55,
      "from_height": {
        "inseam_mm": {
          "intercept_mm": -176.319031,
          "slope": 0.582075,
          "r2": 0.7364,
          "see_mm": 23.88
        },
        "torso_mm": {
          "intercept_mm": 74.869998,
          "slope": 0.294834,
          "r2": 0.4117,
          "see_mm": 24.16
        },
        "arm_mm": {
          "intercept_mm": -24.073647,
          "slope": 0.390288,
          "r2": 0.676,
          "see_mm": 18.52
        },
        "foot_mm": {
          "intercept_mm": 30.133685,
          "slope": 0.137252,
          "r2": 0.5156,
          "see_mm": 9.12
        },
        "avatar_thigh_mm": {
          "intercept_mm": -76.790144,
          "slope": 0.276767,
          "r2": 0.4458,
          "see_mm": 21.16
        },
        "avatar_shank_mm": {
          "intercept_mm": -98.125324,
          "slope": 0.294314,
          "r2": 0.6743,
          "see_mm": 14.02
        },
        "avatar_torso_mm": {
          "intercept_mm": 43.047819,
          "slope": 0.282857,
          "r2": 0.337,
          "see_mm": 27.2
        },
        "avatar_upper_arm_mm": {
          "intercept_mm": -20.945256,
          "slope": 0.202817,
          "r2": 0.6324,
          "see_mm": 10.6
        },
        "avatar_forearm_mm": {
          "intercept_mm": -3.128391,
          "slope": 0.187471,
          "r2": 0.5397,
          "see_mm": 11.87
        },
        "nominal_foot_mm": {
          "intercept_mm": 30.133685,
          "slope": 0.137252,
          "r2": 0.5156,
          "see_mm": 9.12
        },
        "nominal_heel_to_pedal_mm": {
          "intercept_mm": 22.336082,
          "slope": 0.101695,
          "r2": 0.4433,
          "see_mm": 7.81
        },
        "ankle_above_sole_mm": {
          "intercept_mm": 4.982609,
          "slope": 0.038675,
          "r2": 0.2189,
          "see_mm": 5.01
        }
      },
      "avatar_from_body": {
        "thigh_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 27.675019,
          "slope": 0.451098,
          "r2": 0.5449,
          "see_mm": 19.17
        },
        "shank_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 16.330645,
          "slope": 0.475717,
          "r2": 0.8106,
          "see_mm": 10.7
        },
        "torso_mm": {
          "source_field": "torso_mm",
          "intercept_mm": 81.509793,
          "slope": 0.773284,
          "r2": 0.5319,
          "see_mm": 22.85
        },
        "upper_arm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": 4.678267,
          "slope": 0.499832,
          "r2": 0.8655,
          "see_mm": 6.41
        },
        "forearm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": -4.678267,
          "slope": 0.500168,
          "r2": 0.8657,
          "see_mm": 6.41
        },
        "nominal_heel_to_pedal_mm": {
          "source_field": "foot_mm",
          "intercept_mm": 0.459414,
          "slope": 0.739276,
          "r2": 0.8558,
          "see_mm": 3.98
        },
        "ankle_above_sole_mm": {
          "source_field": "foot_mm",
          "intercept_mm": 33.887856,
          "slope": 0.143878,
          "r2": 0.1107,
          "see_mm": 5.34
        }
      }
    },
    "female": {
      "code": "F",
      "n": 1986,
      "stature_min_mm": 1409,
      "stature_max_mm": 1829,
      "stature_p1_mm": 1480,
      "stature_p50_mm": 1626,
      "stature_p99_mm": 1781,
      "stature_mean_mm": 1628.47,
      "stature_sd_mm": 64.2,
      "from_height": {
        "inseam_mm": {
          "intercept_mm": -179.095593,
          "slope": 0.590377,
          "r2": 0.721,
          "see_mm": 23.58
        },
        "torso_mm": {
          "intercept_mm": 85.511251,
          "slope": 0.283616,
          "r2": 0.4167,
          "see_mm": 21.55
        },
        "arm_mm": {
          "intercept_mm": -48.957623,
          "slope": 0.40273,
          "r2": 0.661,
          "see_mm": 18.52
        },
        "foot_mm": {
          "intercept_mm": 18.497638,
          "slope": 0.139883,
          "r2": 0.5215,
          "see_mm": 8.6
        },
        "avatar_thigh_mm": {
          "intercept_mm": -42.512401,
          "slope": 0.259093,
          "r2": 0.4784,
          "see_mm": 17.37
        },
        "avatar_shank_mm": {
          "intercept_mm": -90.395082,
          "slope": 0.303096,
          "r2": 0.564,
          "see_mm": 17.11
        },
        "avatar_torso_mm": {
          "intercept_mm": 30.046361,
          "slope": 0.282288,
          "r2": 0.3815,
          "see_mm": 23.08
        },
        "avatar_upper_arm_mm": {
          "intercept_mm": -34.013934,
          "slope": 0.211985,
          "r2": 0.6286,
          "see_mm": 10.46
        },
        "avatar_forearm_mm": {
          "intercept_mm": -14.943689,
          "slope": 0.190745,
          "r2": 0.4989,
          "see_mm": 12.28
        },
        "nominal_foot_mm": {
          "intercept_mm": 18.497638,
          "slope": 0.139883,
          "r2": 0.5215,
          "see_mm": 8.6
        },
        "nominal_heel_to_pedal_mm": {
          "intercept_mm": 13.747418,
          "slope": 0.103351,
          "r2": 0.4735,
          "see_mm": 7.0
        },
        "ankle_above_sole_mm": {
          "intercept_mm": 6.00624,
          "slope": 0.034844,
          "r2": 0.1918,
          "see_mm": 4.59
        }
      },
      "avatar_from_body": {
        "thigh_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 79.496785,
          "slope": 0.383371,
          "r2": 0.5063,
          "see_mm": 16.9
        },
        "shank_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 1.768908,
          "slope": 0.513116,
          "r2": 0.7814,
          "see_mm": 12.12
        },
        "torso_mm": {
          "source_field": "torso_mm",
          "intercept_mm": 62.170313,
          "slope": 0.78114,
          "r2": 0.564,
          "see_mm": 19.38
        },
        "upper_arm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": 9.546635,
          "slope": 0.497056,
          "r2": 0.848,
          "see_mm": 6.69
        },
        "forearm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": -9.546635,
          "slope": 0.502944,
          "r2": 0.851,
          "see_mm": 6.69
        },
        "nominal_heel_to_pedal_mm": {
          "source_field": "foot_mm",
          "intercept_mm": 2.608592,
          "slope": 0.728574,
          "r2": 0.883,
          "see_mm": 3.3
        },
        "ankle_above_sole_mm": {
          "source_field": "foot_mm",
          "intercept_mm": 31.419343,
          "slope": 0.127202,
          "r2": 0.0959,
          "see_mm": 4.86
        }
      }
    },
    "unspecified": {
      "code": "M+F",
      "n": 6068,
      "weighting": "Equal 50/50 sex weighting of ANSUR II male (n=4082) and female (n=1986) subjects",
      "stature_min_mm": 1409,
      "stature_max_mm": 1993,
      "from_height": {
        "inseam_mm": {
          "intercept_mm": -105.959496,
          "slope": 0.543674,
          "r2": 0.8124,
          "see_mm": 24.07
        },
        "torso_mm": {
          "intercept_mm": 27.094307,
          "slope": 0.320811,
          "r2": 0.6212,
          "see_mm": 23.08
        },
        "arm_mm": {
          "intercept_mm": -60.922139,
          "slope": 0.410696,
          "r2": 0.8059,
          "see_mm": 18.57
        },
        "foot_mm": {
          "intercept_mm": -21.436913,
          "slope": 0.165553,
          "r2": 0.7318,
          "see_mm": 9.23
        },
        "avatar_thigh_mm": {
          "intercept_mm": -31.788085,
          "slope": 0.2518,
          "r2": 0.5878,
          "see_mm": 19.43
        },
        "avatar_shank_mm": {
          "intercept_mm": 49.556576,
          "slope": 0.213558,
          "r2": 0.5548,
          "see_mm": 17.63
        },
        "avatar_torso_mm": {
          "intercept_mm": -52.373128,
          "slope": 0.335126,
          "r2": 0.5905,
          "see_mm": 25.71
        },
        "avatar_upper_arm_mm": {
          "intercept_mm": -11.924041,
          "slope": 0.198036,
          "r2": 0.7488,
          "see_mm": 10.57
        },
        "avatar_forearm_mm": {
          "intercept_mm": -48.998098,
          "slope": 0.212659,
          "r2": 0.7179,
          "see_mm": 12.28
        },
        "nominal_foot_mm": {
          "intercept_mm": -21.436913,
          "slope": 0.165553,
          "r2": 0.7318,
          "see_mm": 9.23
        },
        "nominal_heel_to_pedal_mm": {
          "intercept_mm": -18.811683,
          "slope": 0.124268,
          "r2": 0.6884,
          "see_mm": 7.7
        },
        "ankle_above_sole_mm": {
          "intercept_mm": -29.261475,
          "slope": 0.057369,
          "r2": 0.509,
          "see_mm": 5.19
        }
      },
      "avatar_from_body": {
        "thigh_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 39.997477,
          "slope": 0.435248,
          "r2": 0.639,
          "see_mm": 18.18
        },
        "shank_mm": {
          "source_field": "inseam_mm",
          "intercept_mm": 75.476013,
          "slope": 0.412093,
          "r2": 0.7515,
          "see_mm": 13.17
        },
        "torso_mm": {
          "source_field": "torso_mm",
          "intercept_mm": 3.706338,
          "slope": 0.896586,
          "r2": 0.7003,
          "see_mm": 22.0
        },
        "upper_arm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": 22.246318,
          "slope": 0.474637,
          "r2": 0.9003,
          "see_mm": 6.66
        },
        "forearm_mm": {
          "source_field": "arm_mm",
          "intercept_mm": -22.246318,
          "slope": 0.525363,
          "r2": 0.9171,
          "see_mm": 6.66
        },
        "nominal_heel_to_pedal_mm": {
          "source_field": "foot_mm",
          "intercept_mm": -1.574628,
          "slope": 0.746197,
          "r2": 0.9297,
          "see_mm": 3.66
        },
        "ankle_above_sole_mm": {
          "source_field": "foot_mm",
          "intercept_mm": -1.645357,
          "slope": 0.268505,
          "r2": 0.4176,
          "see_mm": 5.65
        }
      }
    }
  },
  "field_citations": {
    "height_mm": {
      "tables": [
        "(75) Stature, pp. 193-194"
      ],
      "columns": [
        "stature"
      ],
      "formula": "stature",
      "landmark_notes": "Floor to top of head (vertex) with head in Frankfurt plane; matches BikeCraft height_mm barefoot standing height."
    },
    "inseam_mm": {
      "tables": [
        "(27) Crotch Height, pp. 97-98"
      ],
      "columns": [
        "crotchheight"
      ],
      "formula": "crotchheight",
      "landmark_notes": "ANSUR II measures standing floor to crotch with an anthropometer and heels together; BikeCraft bikecraft-body-v1 uses a firmly pressed level/book with feet 15-20 cm apart, which may read slightly higher or lower depending on upward pressure."
    },
    "torso_mm": {
      "tables": [
        "(76) Suprasternale Height, pp. 195-196",
        "(27) Crotch Height, pp. 97-98"
      ],
      "columns": [
        "suprasternaleheight",
        "crotchheight"
      ],
      "formula": "suprasternaleheight - crotchheight",
      "landmark_notes": "Derived per subject as standing suprasternale (sternal/jugular notch) height minus crotch height; matches BikeCraft torso_mm (crotch reference to sternal notch)."
    },
    "arm_mm": {
      "tables": [
        "(3) Acromion-Radiale Length, pp. 49-50",
        "(67) Radiale-Stylion Length, pp. 177-178",
        "(65) Palm Length, pp. 173-174"
      ],
      "columns": [
        "acromionradialelength",
        "radialestylionlength",
        "palmlength"
      ],
      "formula": "acromionradialelength + radialestylionlength + 0.5 * palmlength",
      "landmark_notes": "Derived per subject from shoulder-to-elbow (acromion-radiale) plus elbow-to-wrist (radiale-stylion) plus half palm length (wrist crease to digit III base) as a grip-centre proxy for BikeCraft arm_mm (acromion to centre of closed fist)."
    },
    "foot_mm": {
      "tables": [
        "(36) Foot Length, pp. 115-116"
      ],
      "columns": [
        "footlength"
      ],
      "formula": "footlength",
      "landmark_notes": "Standing weight-bearing maximum length from back of heel to tip of longest toe in a Brannock device; matches BikeCraft foot_mm."
    },
    "avatar_thigh_mm": {
      "tables": [
        "(83) Trochanterion Height, pp. 209-210",
        "(58) Lateral Femoral Epicondyle Height, pp. 159-160"
      ],
      "columns": [
        "trochanterionheight",
        "lateralfemoralepicondyleheight"
      ],
      "formula": "trochanterionheight - lateralfemoralepicondyleheight",
      "landmark_notes": "Surface skeletal proxy for hip-to-knee joint centre (greater trochanter to lateral femoral epicondyle); estimated from inseam_mm when available, else height_mm."
    },
    "avatar_shank_mm": {
      "tables": [
        "(58) Lateral Femoral Epicondyle Height, pp. 159-160",
        "(59) Lateral Malleolus Height, pp. 161-162"
      ],
      "columns": [
        "lateralfemoralepicondyleheight",
        "lateralmalleolusheight"
      ],
      "formula": "lateralfemoralepicondyleheight - lateralmalleolusheight",
      "landmark_notes": "Surface skeletal proxy for knee-to-ankle joint centre (lateral femoral epicondyle to lateral malleolus); estimated from inseam_mm when available, else height_mm."
    },
    "avatar_torso_mm": {
      "tables": [
        "(2) Acromial Height, pp. 47-48",
        "(83) Trochanterion Height, pp. 209-210"
      ],
      "columns": [
        "acromialheight",
        "trochanterionheight"
      ],
      "formula": "acromialheight - trochanterionheight",
      "landmark_notes": "Standing acromion to trochanterion proxy for sagittal hip-to-shoulder avatar link; estimated from torso_mm when available, else height_mm. Seated pelvic tilt and spinal flexion are not modelled."
    },
    "avatar_upper_arm_mm": {
      "tables": [
        "(3) Acromion-Radiale Length, pp. 49-50"
      ],
      "columns": [
        "acromionradialelength"
      ],
      "formula": "acromionradialelength",
      "landmark_notes": "Acromion to radiale elbow landmark; estimated from arm_mm when available, else height_mm."
    },
    "avatar_forearm_mm": {
      "tables": [
        "(67) Radiale-Stylion Length, pp. 177-178",
        "(65) Palm Length, pp. 173-174"
      ],
      "columns": [
        "radialestylionlength",
        "palmlength"
      ],
      "formula": "radialestylionlength + 0.5 * palmlength",
      "landmark_notes": "Radiale to stylion plus half palm length (grip-centre proxy); when estimated from arm_mm, forearm_mm = arm_mm - upper_arm_mm so upper_arm_mm + forearm_mm = arm_mm."
    },
    "nominal_foot_mm": {
      "tables": [
        "(36) Foot Length, pp. 115-116"
      ],
      "columns": [
        "footlength"
      ],
      "formula": "footlength",
      "landmark_notes": "Direct copy of foot_mm when present, else estimated from height_mm; overridden by mounted shoe length when a shoe is fitted."
    },
    "nominal_heel_to_pedal_mm": {
      "tables": [
        "(7) Ball of Foot Length, pp. 57-58"
      ],
      "columns": [
        "balloffootlength"
      ],
      "formula": "balloffootlength",
      "landmark_notes": "Back of heel to first metatarsophalangeal protrusion (ball of foot / nominal pedal spindle contact); estimated from foot_mm when available, else height_mm."
    },
    "ankle_above_sole_mm": {
      "tables": [
        "(59) Lateral Malleolus Height, pp. 161-162"
      ],
      "columns": [
        "lateralmalleolusheight"
      ],
      "formula": "lateralmalleolusheight",
      "landmark_notes": "Standing surface to lateral malleolus; estimated from foot_mm when available, else height_mm."
    }
  },
  "unmapped_avatar_fields": {
    "hip_x_mm": "Saddle-to-hip horizontal offset depends on saddle shape and rider seating position, not standing anthropometry.",
    "hip_z_mm": "Saddle-to-hip vertical offset depends on saddle padding, pelvis posture and soft tissue, not standing anthropometry.",
    "ankle_from_heel_mm": "Horizontal distance from back of heel to lateral malleolus is not directly tabulated in ANSUR II.",
    "torso_deg": "Riding torso inclination is a posture/fit choice, not an anthropometric body length.",
    "foot_motion": "Dynamic pedalling ankle pitch profile is a cycling kinematics input, not a standing body dimension."
  }
};

export const PREFILL_METHOD = RIDER_ANTHROPOMETRY.prefill_method;
export const AVATAR_MAPPING_METHOD = RIDER_ANTHROPOMETRY.avatar_mapping_method;
export const PREFILL_TARGET_FIELDS = ["inseam_mm", "torso_mm", "arm_mm", "foot_mm"];
export const AVATAR_ESTIMATE_FIELDS = [
  "thigh_mm", "shank_mm", "torso_mm", "upper_arm_mm", "forearm_mm",
  "nominal_foot_mm", "nominal_heel_to_pedal_mm", "ankle_above_sole_mm",
];

/** Positive half-up rounding to whole mm matching Rust (x + 0.5).floor() and Python math.floor(x + 0.5). */
export function roundMm(value) {
  return Math.floor(value + 0.5);
}

export function groupData(group) {
  if (group === "male") return RIDER_ANTHROPOMETRY.groups.male;
  if (group === "female") return RIDER_ANTHROPOMETRY.groups.female;
  return RIDER_ANTHROPOMETRY.groups.unspecified;
}

export function statureRange(group) {
  const g = groupData(group);
  return [g.stature_min_mm, g.stature_max_mm];
}

function evalLinear(model, x) {
  return roundMm(model.intercept_mm + model.slope * x);
}

/**
 * Estimate BikeCraft body measurements from stature (mm) and ANSUR II M/F reference group.
 * Returns {ok: true, values, reference_group, prefill_method, range} or {ok: false, reason, range}.
 */
export function estimateBodyFromHeight(heightMm, referenceGroup) {
  if (referenceGroup !== "male" && referenceGroup !== "female") {
    return {ok: false, reason: "missing_group"};
  }
  const g = groupData(referenceGroup);
  const range = [g.stature_min_mm, g.stature_max_mm];
  if (typeof heightMm !== "number" || !Number.isFinite(heightMm)) {
    return {ok: false, reason: "missing_height", range};
  }
  if (heightMm < g.stature_min_mm || heightMm > g.stature_max_mm) {
    return {ok: false, reason: "out_of_range", range, code: g.code};
  }
  return {
    ok: true,
    reference_group: referenceGroup,
    prefill_method: PREFILL_METHOD,
    range,
    values: {
      height_mm: heightMm,
      inseam_mm: evalLinear(g.from_height.inseam_mm, heightMm),
      torso_mm: evalLinear(g.from_height.torso_mm, heightMm),
      arm_mm: evalLinear(g.from_height.arm_mm, heightMm),
      foot_mm: evalLinear(g.from_height.foot_mm, heightMm),
    },
  };
}

/**
 * Derive sagittal avatar segment lengths from saved BikeCraft body measurements using the
 * documented ANSUR II (NATICK/TR-15/007, Dec 2014) regression mappings.
 * Matches crates/bikecraft-core/src/anthropometry.rs and bikecraft.rider bit-for-bit.
 */
export function estimateAvatarFromBody(body) {
  const referenceGroup = body?.reference_group === "male" || body?.reference_group === "female"
    ? body.reference_group : null;
  const g = groupData(referenceGroup);
  const height = typeof body?.height_mm === "number" && Number.isFinite(body.height_mm) ? body.height_mm : null;
  const validHeight = height !== null && height >= g.stature_min_mm && height <= g.stature_max_mm ? height : null;
  const heightOutOfRange = height !== null && validHeight === null;

  const values = {};
  const derivedFields = {};
  const exampleFields = [];

  if (typeof body?.inseam_mm === "number" && Number.isFinite(body.inseam_mm)) {
    values.thigh_mm = evalLinear(g.avatar_from_body.thigh_mm, body.inseam_mm);
    values.shank_mm = evalLinear(g.avatar_from_body.shank_mm, body.inseam_mm);
    derivedFields.thigh_mm = "inseam_mm";
    derivedFields.shank_mm = "inseam_mm";
  } else if (validHeight !== null) {
    values.thigh_mm = evalLinear(g.from_height.avatar_thigh_mm, validHeight);
    values.shank_mm = evalLinear(g.from_height.avatar_shank_mm, validHeight);
    derivedFields.thigh_mm = "height_mm";
    derivedFields.shank_mm = "height_mm";
  } else {
    exampleFields.push("thigh_mm", "shank_mm");
  }

  if (typeof body?.torso_mm === "number" && Number.isFinite(body.torso_mm)) {
    values.torso_mm = evalLinear(g.avatar_from_body.torso_mm, body.torso_mm);
    derivedFields.torso_mm = "torso_mm";
  } else if (validHeight !== null) {
    values.torso_mm = evalLinear(g.from_height.avatar_torso_mm, validHeight);
    derivedFields.torso_mm = "height_mm";
  } else {
    exampleFields.push("torso_mm");
  }

  if (typeof body?.arm_mm === "number" && Number.isFinite(body.arm_mm)) {
    const upper = evalLinear(g.avatar_from_body.upper_arm_mm, body.arm_mm);
    values.upper_arm_mm = upper;
    values.forearm_mm = roundMm(body.arm_mm - upper);
    derivedFields.upper_arm_mm = "arm_mm";
    derivedFields.forearm_mm = "arm_mm";
  } else if (validHeight !== null) {
    values.upper_arm_mm = evalLinear(g.from_height.avatar_upper_arm_mm, validHeight);
    values.forearm_mm = evalLinear(g.from_height.avatar_forearm_mm, validHeight);
    derivedFields.upper_arm_mm = "height_mm";
    derivedFields.forearm_mm = "height_mm";
  } else {
    exampleFields.push("upper_arm_mm", "forearm_mm");
  }

  if (typeof body?.foot_mm === "number" && Number.isFinite(body.foot_mm)) {
    const footRounded = roundMm(body.foot_mm);
    values.nominal_foot_mm = footRounded;
    values.nominal_heel_to_pedal_mm = Math.max(1, Math.min(footRounded - 1, evalLinear(g.avatar_from_body.nominal_heel_to_pedal_mm, body.foot_mm)));
    values.ankle_above_sole_mm = evalLinear(g.avatar_from_body.ankle_above_sole_mm, body.foot_mm);
    derivedFields.nominal_foot_mm = "foot_mm";
    derivedFields.nominal_heel_to_pedal_mm = "foot_mm";
    derivedFields.ankle_above_sole_mm = "foot_mm";
  } else if (validHeight !== null) {
    const footEst = evalLinear(g.from_height.nominal_foot_mm, validHeight);
    values.nominal_foot_mm = footEst;
    values.nominal_heel_to_pedal_mm = Math.max(1, Math.min(footEst - 1, evalLinear(g.from_height.nominal_heel_to_pedal_mm, validHeight)));
    values.ankle_above_sole_mm = evalLinear(g.from_height.ankle_above_sole_mm, validHeight);
    derivedFields.nominal_foot_mm = "height_mm";
    derivedFields.nominal_heel_to_pedal_mm = "height_mm";
    derivedFields.ankle_above_sole_mm = "height_mm";
  } else {
    exampleFields.push("nominal_foot_mm", "nominal_heel_to_pedal_mm", "ankle_above_sole_mm");
  }

  return {
    method: AVATAR_MAPPING_METHOD,
    reference_group: referenceGroup,
    values,
    derived_fields: derivedFields,
    example_fields: exampleFields,
    height_out_of_range: heightOutOfRange,
  };
}
