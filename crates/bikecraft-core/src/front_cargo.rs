//! Starting layouts. After creation the ordinary frame and its topology own every dimension.
use crate::{documents, geometry, models, projects, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

pub fn is_family(id: &str) -> bool {
    matches!(id, "long_john" | "wheel_deck")
}

const DECK_TUBE_RADIUS_MM: f64 = 15.;

/// Recover the launch controls from the material frame, including projects saved
/// before those controls were exposed again after applying the family.
pub fn configuration(geometry: &Value) -> Option<Value> {
    let joints = geometry["topology"]["joints"].as_array()?;
    let deck = |id| {
        joints
            .iter()
            .find(|joint| joint["id"] == id)
            .map(|joint| &joint["position_mm"])
    };
    let back = deck("deck-back-left")?;
    let nose = deck("deck-nose-left")?;
    let bb_height = geometry["rear_bsd"].as_f64()? / 2. + geometry["rear_tire_height"].as_f64()?
        - geometry["bb_drop"].as_f64()?;
    Some(json!({
        "deck_length_mm": nose[0].as_f64()? - back[0].as_f64()? + 2. * DECK_TUBE_RADIUS_MM,
        "deck_height_mm": back[2].as_f64()? + bb_height + DECK_TUBE_RADIUS_MM,
        "front_bsd": geometry["front_bsd"].as_f64()?,
        "head_angle": geometry["head_angle"].as_f64()?
    }))
}

fn attachment(id: &str, fraction: f64) -> Value {
    json!({"tube":id,"fraction":fraction})
}

#[derive(Default)]
struct Layout {
    joints: Vec<Value>,
    tubes: Vec<Value>,
}

impl Layout {
    fn joint(&mut self, id: &str, x: f64, y: f64, z: f64) -> Value {
        self.joints.push(json!({"id":id,"position_mm":[x,y,z]}));
        attachment(&format!("joint:{id}"), 0.)
    }
    fn tube(&mut self, id: &str, start: &Value, end: &Value, diameter: f64, wall: f64) {
        self.tubes
            .push(json!({"id":id,"start":start,"end":end,"diameter_mm":diameter,"wall_mm":wall}));
    }
}

pub fn apply(
    payload: &Value,
    family: &Value,
    variant: &str,
    resources: &Resources,
) -> CoreResult<Value> {
    let high = family["id"] == "wheel_deck";
    let mut inputs = family["cargo_presets"][0]["inputs"].clone();
    if let Some(config) = payload.get("configuration") {
        for (k, v) in config
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected cargo dimensions"))?
        {
            if inputs.get(k).is_none() || !v.is_number() {
                return Err(CoreError::validation(format!(
                    "Invalid cargo dimension: {k}"
                )));
            }
            inputs[k] = v.clone();
        }
    }
    let dim = |key: &str, min: f64, max: f64| -> CoreResult<f64> {
        inputs[key]
            .as_f64()
            .filter(|v| (min..=max).contains(v))
            .ok_or_else(|| {
                CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{key}"),
                    "Outside cargo layout range",
                )
            })
    };
    let length = dim("deck_length_mm", 450., 1050.)?;
    let height = dim(
        "deck_height_mm",
        if high { 555. } else { 210. },
        if high { 720. } else { 390. },
    )?;
    let bsd = dim("front_bsd", 349., 451.)?;
    let angle = dim("head_angle", 65., 79.)?;
    let a = angle.to_radians();
    let tyre = if high { 55. } else { 45. };
    let radius = bsd / 2. + tyre;
    if high && height - 55. < 2. * radius + 15. {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_height_mm",
            "Insufficient tyre clearance below the rack",
        ));
    }
    let bb_height = if high { 288. } else { 282. };
    let deck_z = height - bb_height;
    let rear_x = if high { 484. } else { 443. };
    let front_x = rear_x + length;
    let head_length = if high { 45. } else { 78. };
    let fork_length: f64 = if high { 298.5 } else { 310. };
    let offset: f64 = if high { 45. } else { 40. };
    let along = (fork_length.powi(2) - offset.powi(2)).sqrt() + 8. + head_length;
    let axle_x = if high {
        rear_x + 0.81 * length
    } else {
        // Tangent to the front tyre plus the riser radius and 15 mm free space.
        // Intersect that tangent with the horizontal beam to locate the front axle.
        let joint_along = along - 0.45 * head_length;
        let hx = -joint_along * a.cos() - offset * a.sin();
        let hz = joint_along * a.sin() - offset * a.cos();
        let d2 = hx * hx + hz * hz;
        let clearance_radius = radius + 27. + 15.;
        let tangent = (d2 - clearance_radius * clearance_radius).sqrt();
        let nx = (hx * clearance_radius - hz * tangent) / d2;
        let nz = (hz * clearance_radius + hx * tangent) / d2;
        front_x + ((clearance_radius - nz * (height - 58. - radius)) / -nx).max(radius + 20.)
    };
    let reach = axle_x - along * a.cos() - offset * a.sin();
    let stack = radius - bb_height + along * a.sin() - offset * a.cos();

    let mut l = Layout::default();
    let bb = attachment("bb_shell", 0.5);
    let head = attachment("head_tube", 0.55);
    let base_z = if high { 110. } else { deck_z - 64. };
    let column_x = if high { 493. } else { 425. };
    let column_top_x = if high { 375. } else { 410. };
    let base = l.joint("column-base", column_x, 0., base_z);
    let top = l.joint(
        "column-top",
        column_top_x,
        0.,
        if high { 581. } else { 495. },
    );
    l.tube("steering-column", &base, &top, 40., 1.6);
    l.tube("rider-lower", &bb, &base, 48., 1.8);
    let upper = attachment("steering-column", if high { 0.96 } else { 0.98 });
    let seat = attachment(
        "seat_tube",
        match variant {
            "step-through" => 0.55,
            "mixte" => 0.68,
            _ => 0.98,
        },
    );
    if variant == "branched" {
        l.tube(
            "rider-beam",
            &seat,
            // The low steering column needs a higher joint to clear the collar
            // above the 44 mm beam at its rider end.
            &attachment("steering-column", if high { 0.66 } else { 0.74 }),
            44.,
            1.5,
        );
        l.tube("beam-brace", &bb, &attachment("rider-beam", 0.52), 30., 1.2);
    } else if variant == "mixte" {
        for (id, y) in [("left", 22.), ("right", -22.)] {
            let mid = l.joint(&format!("mixte-{id}"), 130., y, 320.);
            l.tube(&format!("mixte-{id}-rear"), &seat, &mid, 22., 1.);
            l.tube(&format!("mixte-{id}-front"), &mid, &upper, 22., 1.);
        }
    } else {
        l.tube("rider-upper", &seat, &upper, 36., 1.3);
    }

    // The platform is an open tubular rack. Both crossbars have real width in plan.
    let half_width = if high { 250. } else { 230. } - DECK_TUBE_RADIUS_MM;
    let mut cross = Vec::new();
    let cross_back_x = rear_x + DECK_TUBE_RADIUS_MM;
    let cross_nose_x = front_x - DECK_TUBE_RADIUS_MM;
    for (id, x) in [("back", cross_back_x), ("nose", cross_nose_x)] {
        let left = l.joint(
            &format!("deck-{id}-left"),
            x,
            half_width,
            deck_z - DECK_TUBE_RADIUS_MM,
        );
        let right = l.joint(
            &format!("deck-{id}-right"),
            x,
            -half_width,
            deck_z - DECK_TUBE_RADIUS_MM,
        );
        l.tube(&format!("cross-{id}"), &left, &right, 30., 1.5);
        cross.push([left, right]);
    }
    for (i, side) in ["left", "right"].iter().enumerate() {
        l.tube(
            &format!("deck-rail-{side}"),
            &cross[0][i],
            &cross[1][i],
            30.,
            1.5,
        );
    }
    if high {
        // Triangulated spine rises from the rider's steering housing to the fork head.
        l.tube("cargo-spine", &base, &head, 48., 1.8);
        l.tube(
            "rack-back-support",
            &attachment("steering-column", 0.50),
            &attachment("cross-back", 0.5),
            28.,
            1.3,
        );
        l.tube(
            "rack-diagonal",
            &attachment("cross-back", 0.5),
            &attachment("cargo-spine", 0.56),
            28.,
            1.3,
        );
        for side in ["left", "right"] {
            l.tube(
                &format!("rack-stay-{side}"),
                &attachment("head_tube", 0.85),
                &attachment(&format!("deck-rail-{side}"), 0.72),
                24.,
                1.2,
            );
        }
    } else {
        // Straight, low beam. End bolsters carry the rack directly above it.
        let back = l.joint("beam-back", cross_back_x, 0., deck_z - 58.);
        let nose = l.joint("beam-nose", cross_nose_x, 0., deck_z - 58.);
        l.tube("heel", &base, &back, 54., 2.);
        l.tube("cargo-spine", &back, &nose, 54., 2.);
        l.tube("head-riser", &nose, &head, 54., 2.);
        l.tube(
            "bolster-back",
            &back,
            &attachment("cross-back", 0.5),
            30.,
            1.5,
        );
        l.tube(
            "bolster-nose",
            &nose,
            &attachment("cross-nose", 0.5),
            30.,
            1.5,
        );
    }
    // Neutral steering linkage offset to the left of the tyre; the rod is a separate member.
    let pivot = l.joint("steering-output", column_x + 5., 76., base_z - 42.);
    l.tube("output-arm", &base, &pivot, 20., 1.5);
    // Fork-mounted lever follows the actual crown, including after a head-position edit.
    let fraction = if high { 0.86 } else { 0.28 };
    let fork_axial = (fork_length.powi(2) - offset.powi(2)).sqrt();
    let fork_dx = fork_axial * a.cos() + offset * a.sin();
    let fork_dz = -fork_axial * a.sin() + offset * a.cos();
    let mut pin = |id: &str, lateral: f64, arm_offset: f64| {
        l.joints.push(json!({"id":id,"reference":"head_bottom",
            "position_mm":[8.*a.cos()+(1.-fraction)*fork_dx+arm_offset,lateral,-8.*a.sin()+(1.-fraction)*fork_dz]}));
        attachment(&format!("joint:{id}"), 0.)
    };
    let fork_mount = pin("fork-arm-mount", 47., 0.);
    let fork_pin = pin("fork-lever-pin", 76., -26.);
    l.tube("fork-arm", &fork_mount, &fork_pin, 18., 1.5);
    if high {
        l.tube("steering-rod", &pivot, &fork_pin, 16., 1.2);
    } else {
        let bend = l.joint("rod-bend", front_x + 102., 76., base_z - 42.);
        l.tube("steering-rod", &pivot, &bend, 20., 1.5);
        l.tube("rod-tip", &bend, &fork_pin, 20., 1.5);
    }

    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(if high {
            "Cargo · over-wheel"
        } else {
            "Cargo · low bed"
        });
    let mut document = projects::new_family_base("gravel", Some(name), resources)?;
    let g = &mut document["geometry"];
    let rear_bsd = if high { 622. } else { 559. };
    let values = json!({"front_cargo":{"family":family["id"],"variant":variant},"reach":reach,"stack":stack,
        "head_angle":angle,"head_length":head_length,"fork_length":fork_length,"fork_offset":offset,"lower_headset_stack":8.,
        "top_joint_inset":12.,"down_joint_inset":12.,"rear_bsd":rear_bsd,"front_bsd":bsd,"front_tire_height":tyre,
        "rear_tire_height":tyre,"rear_tire_width":tyre,"chainstay":if high {462.} else {432.},"bb_drop":rear_bsd/2.+tyre-bb_height,
        "seat_angle":if high {74.} else {73.},"seat_length":if high {545.} else {482.},
        "topology":{"omit_top_tube":true,"omit_down_tube":true,"joints":l.joints,"extra_tubes":l.tubes}});
    g.as_object_mut()
        .unwrap()
        .extend(values.as_object().unwrap().clone());
    crate::longtail_project::material_rear(g.as_object_mut().unwrap());
    geometry::follow_cargo_clamp(g, None);
    document = documents::load_document(&document)?;
    let solved = geometry::solve(&models::frame_spec(&document["geometry"])?, resources)?;
    Ok(
        json!({"document":document,"family":family["id"],"variant":variant,"front_cargo":{"points":solved["points"],"members":solved["extra_tubes"],"seat_stay":solved["rear_triangle"]["stays"]["seat_drive"],"inputs":inputs,"wheelbase_mm":solved["ground_metrics"]["wheelbase_mm"]}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_presets_ground_both_wheels_and_put_the_deck_on_the_correct_side_of_the_axle() {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let families = crate::special_frames::catalog();
        for family in families["families"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["cargo_presets"].is_array())
        {
            for preset in family["cargo_presets"].as_array().unwrap() {
                let result = apply(
                    &json!({"configuration":preset["inputs"]}),
                    family,
                    "diamond",
                    &resources,
                )
                .unwrap();
                let spec = models::frame_spec(&result["document"]["geometry"]).unwrap();
                let solved = geometry::solve(&spec, &resources).unwrap();
                let points = &solved["ground_points"];
                let z = |p: &Value| p[2].as_f64().unwrap();
                let bb_height = solved["ground_metrics"]["bb_height_mm"].as_f64().unwrap();
                assert!(
                    (z(&points["front_axle"]) + bb_height
                        - spec.front_bsd / 2.
                        - spec.front_tire_height)
                        .abs()
                        < 1e-8
                );
                assert!(
                    (z(&points["rear_axle"]) + bb_height
                        - spec.rear_bsd / 2.
                        - spec.rear_tire_height)
                        .abs()
                        < 1e-8
                );
                assert!(solved["ground_pitch_deg"].as_f64().unwrap().abs() < 1e-8);
                let members = solved["extra_tubes"].as_array().unwrap();
                let member = |name: &str| members.iter().find(|m| m["id"] == name).unwrap();
                let deck = member("deck-rail-left");
                let axle_x = solved["points"]["front_axle"][0].as_f64().unwrap();
                let end = deck["end"][0].as_f64().unwrap();
                let height = z(&deck["start"]) + bb_height + 15.;
                assert!(
                    (height - preset["inputs"]["deck_height_mm"].as_f64().unwrap()).abs() < 1e-8
                );
                let deck_length = deck["length_mm"].as_f64().unwrap() + 30.;
                assert_eq!(
                    deck_length,
                    preset["inputs"]["deck_length_mm"].as_f64().unwrap()
                );
                assert_eq!(z(&deck["start"]), z(&deck["end"]));
                if family["id"] == "long_john" {
                    assert!(end < axle_x - spec.front_bsd / 2. - spec.front_tire_height);
                    assert_eq!(
                        z(&member("cargo-spine")["start"]),
                        z(&member("cargo-spine")["end"])
                    );
                    assert!(
                        z(&member("steering-rod")["start"]) < z(&member("cargo-spine")["start"])
                    );
                } else {
                    assert!(end > axle_x && deck["start"][0].as_f64().unwrap() < axle_x);
                    assert!(height - 30. > spec.front_bsd + 2. * spec.front_tire_height);
                    assert!(z(&member("cargo-spine")["start"]) < z(&member("cargo-spine")["end"]));
                }
                for t in members {
                    let start = serde_json::from_value(t["start"].clone()).unwrap();
                    let end = serde_json::from_value(t["end"].clone()).unwrap();
                    assert!(
                        (t["length_mm"].as_f64().unwrap()
                            - geometry::norm(geometry::sub(end, start)))
                        .abs()
                            < 1e-8
                    );
                }
            }
        }
    }
}
