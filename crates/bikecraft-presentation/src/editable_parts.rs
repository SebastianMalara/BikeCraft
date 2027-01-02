//! Drawing selection uses workshop member IDs and stable attachment IDs. The
//! document is authoritative for drivers; this index is rebuilt on every preview.
use serde_json::{json, Value};

fn part(panel: &str, field: &str, source: &Value, keys: &[&str], context: &[&str]) -> Value {
    let primary: Vec<_> = keys
        .iter()
        .filter_map(|k| Some(json!({"key":k,"value":source.get(*k)?.as_f64()?})))
        .collect();
    json!({"nodes":[], "primary":primary, "context":context,
        "destination":{"panel":panel,"field":field}})
}

fn link(parts: &mut Value, nodes: &Value, member: &str, node: &str) {
    if nodes.get(node).is_some() {
        if let Some(ids) = parts
            .get_mut(member)
            .and_then(|p| p["nodes"].as_array_mut())
        {
            if !ids.iter().any(|v| v == node) {
                ids.push(json!(node));
            }
        }
    }
}

pub(super) fn index(doc: &Value, nodes: &Value) -> Value {
    let g = &doc.get("frame").unwrap_or(doc)["geometry"];
    let topology = &g["topology"];
    let mut parts = json!({});
    for (id, panel, field, keys, ends) in [
        (
            "head_tube",
            "geometry",
            "field-head_length",
            &["head_length", "head_angle"][..],
            &["head", "head_bottom", "top_head_joint", "down_head_joint"][..],
        ),
        (
            "bb_shell",
            "tubes",
            "field-bb_width",
            &["bb_width", "bb_od"],
            &["bb", "bb:left", "bb:drive"],
        ),
        (
            "seat_tube",
            "tubes",
            "edit-tube",
            &["seat_angle", "seat_length", "seat_od"],
            &["bb", "seat_top", "top_seat_joint", "seat_stay_joint"],
        ),
        (
            "top_tube",
            "tubes",
            "edit-tube",
            &["top_joint_inset", "seat_joint_inset"],
            &["top_head_joint", "top_seat_joint"],
        ),
        (
            "down_tube",
            "tubes",
            "edit-tube",
            &["down_joint_inset"],
            &["bb", "down_head_joint"],
        ),
    ] {
        if topology[format!("omit_{id}")] == true {
            continue;
        }
        parts[id] = part(
            panel,
            field,
            g,
            keys,
            &["adjacent_angle", "attachment_distance"],
        );
        for end in ends {
            link(&mut parts, nodes, id, end);
        }
    }
    for (id, field) in [
        ("seat_sleeve", "seat-sleeve-edit"),
        ("seat_sleeve_lower", "seat-sleeve-edit-lower"),
    ] {
        if g[id].is_object() {
            parts[id] = part(
                "tubes",
                field,
                &g[id],
                &["length_mm", "wall_mm", "setback_mm"],
                &["tire_clearance"],
            );
        }
    }
    let rear = &g["rear_triangle"];
    for side in ["left", "drive"] {
        for family in ["seat", "chain"] {
            let role = format!("{family}_{side}");
            let id = format!("{family}stay_{side}");
            let panel = format!("{family}-stays");
            parts[&id] = part(
                &panel,
                &format!("{family}-stay-side"),
                &rear["stays"][&role],
                &["diameter_mm", "wall_mm"],
                &["tire_clearance", "crank_clearance"],
            );
            if family == "seat" && topology["omit_seat_tube"] != true {
                parts[&id]["primary"].as_array_mut().unwrap().push(json!({
                    "key":"seat_stay_drop", "value":g["seat_stay_drop"].as_f64().unwrap_or(0.)
                }));
                link(&mut parts, nodes, &id, "seat_stay_joint");
            }
            if rear.is_object() {
                for end in ["start", "end"] {
                    link(&mut parts, nodes, &id, &format!("stay:{role}:{end}"));
                }
            } else {
                for node in [
                    if family == "seat" {
                        "seat_stay_joint"
                    } else {
                        "bb"
                    },
                    "rear",
                    &format!("axle:{side}"),
                ] {
                    link(&mut parts, nodes, &id, node);
                }
                if family == "chain" {
                    let own = format!("proxy:chain_{side}:start");
                    link(
                        &mut parts,
                        nodes,
                        &id,
                        if nodes.get(&own).is_some() {
                            &own
                        } else {
                            "proxy:chain_drive:start"
                        },
                    );
                    link(&mut parts, nodes, &id, &format!("bb:{side}"));
                }
            }
        }
        if rear.is_object() {
            let id = format!("dropout_{side}");
            parts[&id] = part(
                "chain-stays",
                "chain-stay-side",
                &rear["dropouts"],
                &["plate_length_mm", "plate_height_mm"],
                &["reference_spacing"],
            );
            link(&mut parts, nodes, &id, &format!("dropout:{side}"));
        }
    }
    for (id, bridge) in rear["bridges"].as_object().into_iter().flatten() {
        let family = id.split('_').next().unwrap();
        parts[id] = part(
            &format!("{family}-stays"),
            &format!("{family}-stay-bridge"),
            bridge,
            &["diameter_mm", "wall_mm", "rise_mm"],
            &["tire_clearance"],
        );
        for end in ["start", "end"] {
            link(&mut parts, nodes, id, &format!("bridge:{id}:{end}"));
        }
    }
    for tube in topology["extra_tubes"].as_array().into_iter().flatten() {
        let id = tube["id"].as_str().unwrap();
        let member = format!("extra_tube_{id}");
        parts[&member] = part(
            "topology",
            "open-topology",
            tube,
            &["diameter_mm", "wall_mm"],
            &["adjacent_angle", "attachment_distance"],
        );
    }
    components(&mut parts, doc, g);
    let host_part = |tube: &str| match tube {
        "rear_axle" => "wheel.rear".into(),
        "head_tube" | "seat_tube" | "top_tube" | "down_tube" | "bb_shell" => tube.to_string(),
        s if s.starts_with("rear_chain_") || s.starts_with("rear_seat_") => {
            s[5..].replacen('_', "stay_", 1)
        }
        s => format!("extra_tube_{s}"),
    };
    for tube in topology["extra_tubes"].as_array().into_iter().flatten() {
        let id = tube["id"].as_str().unwrap();
        for end in ["start", "end"] {
            let host = tube[end]["tube"].as_str().unwrap();
            let extra = format!("extra:{id}:{end}");
            let node = if host == "seat_tube"
                && matches!(id, "stoker-upper" | "rider-upper")
                && nodes.get(&extra).is_none()
                && nodes.get("top_seat_joint").is_some()
            {
                "top_seat_joint".into()
            } else if host.starts_with("joint:") {
                host.to_owned()
            } else {
                extra
            };
            link(&mut parts, nodes, &format!("extra_tube_{id}"), &node);
            link(&mut parts, nodes, &host_part(host), &node);
        }
    }
    for joint in topology["joints"].as_array().into_iter().flatten() {
        let id = format!("joint:{}", joint["id"].as_str().unwrap());
        parts[&id] = part(
            "topology",
            "open-topology",
            &joint["host"],
            &["fraction"],
            &["attachment_distance", "adjacent_angle"],
        );
        link(&mut parts, nodes, &id, &id);
        if let Some(host) = joint["host"]["tube"].as_str() {
            link(&mut parts, nodes, &host_part(host), &id);
        }
    }
    for (id, stay) in rear["stays"].as_object().into_iter().flatten() {
        if let Some(host) = stay["start_host"]["tube"].as_str() {
            link(
                &mut parts,
                nodes,
                &host_part(host),
                &format!("stay:{id}:start"),
            );
        }
    }
    for node in nodes.as_object().into_iter().flatten().map(|(id, _)| id) {
        if let Some(member) = node
            .strip_prefix("bend:")
            .and_then(|s| s.split_once(':'))
            .map(|(m, _)| m)
        {
            link(&mut parts, nodes, member, node);
        }
    }
    for (id, node) in [
        ("fork", "fork_crown"),
        ("fork", "front_axle"),
        ("headset", "fork_crown"),
        ("wheel.front", "front_axle"),
        ("wheel.rear", "rear"),
    ] {
        link(&mut parts, nodes, id, node);
    }
    for item in parts.as_object_mut().unwrap().values_mut() {
        let dimensions: std::collections::BTreeSet<_> = item["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|id| nodes[id.as_str().unwrap()]["drivers"].as_array().unwrap())
            .filter_map(Value::as_str)
            .collect();
        item["dimensions"] = json!(dimensions);
    }
    parts
}

fn components(parts: &mut Value, doc: &Value, g: &Value) {
    let mut add =
        |id: &str, panel: &str, prefix: &str, source: &Value, keys: &[&str], context: &[&str]| {
            if source.is_object() {
                parts[id] = part(
                    panel,
                    &format!("{prefix}{}", keys[0]),
                    source,
                    keys,
                    context,
                );
                parts[id]["component"] = json!(true);
                for row in parts[id]["primary"].as_array_mut().unwrap() {
                    row["control"] = json!(format!("{prefix}{}", row["key"].as_str().unwrap()));
                }
            }
        };
    add(
        "fork",
        "fork",
        "field-",
        g,
        &["fork_length", "fork_offset"],
        &["trail", "tire_clearance"],
    );
    add(
        "headset",
        "headset",
        "field-",
        g,
        &["lower_headset_stack"],
        &["fork_crown"],
    );
    let front = &doc["front_end"];
    add(
        "stem",
        "stem",
        "front-end-",
        front,
        &["stem_length_mm", "stem_angle_deg"],
        &["handlebar_center"],
    );
    let bar: &[&str] = if front["handlebar_kind"] == "drop" {
        &["drop_width_mm", "drop_reach_mm", "drop_depth_mm"]
    } else {
        &[
            "handlebar_width_mm",
            "handlebar_rise_mm",
            "handlebar_sweep_deg",
        ]
    };
    add(
        "handlebar",
        "cockpit",
        "front-end-",
        front,
        bar,
        &["hand_position"],
    );
    add(
        "saddle",
        "seating",
        "seating-",
        &doc["seating"],
        &["saddle_fore_aft_mm", "exposed_length_mm", "saddle_tilt_deg"],
        &["saddle_height"],
    );
    add(
        "post",
        "seatpost",
        "seating-",
        &doc["seating"],
        &["exposed_length_mm", "post_setback_mm"],
        &["insertion"],
    );
    for side in ["front", "rear"] {
        let wheel = &doc["wheels"][side];
        let id = format!("wheel.{side}");
        if wheel.is_object() {
            add(
                &id,
                "wheels",
                &format!("wheel-{side}-"),
                wheel,
                &["rim_bsd_mm", "tire_height_mm", "tire_width_mm"],
                &["tire_clearance"],
            );
        } else {
            add(
                &id,
                "wheels",
                "field-",
                g,
                &[&format!("{side}_bsd"), &format!("{side}_tire_height")],
                &["tire_clearance"],
            );
        }
        let brake = &doc["brakes"][side];
        if brake["kind"] == "rim" {
            let fields: &[&str] = if brake["bridge_mount"].is_null() {
                &["mount_radius_mm", "pad_drop_mm"]
            } else {
                &["pad_drop_mm"]
            };
            add(
                &format!("brake:{side}"),
                "brakes",
                &format!("brake-{side}-rim-"),
                brake,
                fields,
                &["pad_gap"],
            );
        } else {
            add(
                &format!("brake:{side}"),
                "brakes",
                &format!("brake-{side}-"),
                brake,
                &[
                    "rotor_diameter_mm",
                    "caliper_angle_deg",
                    "rotor_thickness_mm",
                ],
                &["rotor_inset"],
            );
        }
        add(
            &format!("fender:{side}"),
            "accessories",
            "fender-",
            &doc["fenders"][side],
            if doc["fenders"][side]["fixed_inner_radius_mm"].is_number() {
                &["fixed_inner_radius_mm", "inner_width_mm", "sweep_deg"]
            } else {
                &["gap_mm", "inner_width_mm", "sweep_deg"]
            },
            &["tire_clearance"],
        );
    }
    let drive = &doc["drivetrain"];
    add(
        "crankset",
        "drivetrain",
        "drivetrain-",
        drive,
        &["crank_length_mm", "q_factor_mm", "crank_phase_deg"],
        &["crank_clearance"],
    );
    add(
        "pedals",
        "drivetrain",
        "drivetrain-",
        drive,
        &["pedal_length_mm", "pedal_width_mm"],
        &["ground_clearance", "toe_clearance"],
    );
    for side in ["front", "rear"] {
        let id = format!("{side}-derailleur");
        add(
            &id,
            "drivetrain",
            &format!("{id}-"),
            &drive[format!("{side}_derailleur")],
            if side == "front" {
                &["mount_height_mm", "pitch_gap_mm", "cage_length_mm"]
            } else {
                &["pitch_gap_mm", "cage_length_mm"]
            },
            &["chainline"],
        );
    }
    add(
        "chain",
        "drivetrain",
        "drivetrain-",
        drive,
        &["chain_pitch_mm"],
        &["chainline"],
    );
    for (id, source, prefix, keys) in [
        (
            "rack",
            &doc["rack"],
            "rack-",
            &["deck_height_mm", "deck_offset_mm", "deck_length_mm"][..],
        ),
        (
            "pump",
            &doc["pump"],
            "pump-",
            &["distance_mm", "extended_length_mm", "compression_mm"],
        ),
        (
            "frame_bag",
            &doc["cargo"]["frame_bag"],
            "frame-bag-",
            &["offset_x_mm", "offset_z_mm", "width_mm"],
        ),
        (
            "rack_load",
            &doc["cargo"]["rack_load"],
            "rack-load-",
            &["length_mm", "height_mm", "width_mm"],
        ),
        (
            "pannier_left",
            &doc["cargo"]["pannier_left"],
            "pannier-left-",
            &["length_mm", "height_mm", "width_mm"],
        ),
        (
            "pannier_right",
            &doc["cargo"]["pannier_right"],
            "pannier-right-",
            &["length_mm", "height_mm", "width_mm"],
        ),
    ] {
        add(id, "accessories", prefix, source, keys, &["clearance"]);
    }
    for (group, items, prefix, keys) in [
        (
            "accessory",
            &doc["accessories"],
            "accessory-",
            &["distance_mm", "spacing_mm", "bottle_height_mm"][..],
        ),
        (
            "guide",
            &doc["cables"]["guides"],
            "cable-guide-",
            &["distance_mm", "length_mm", "stand_off_mm"],
        ),
        (
            "route",
            &doc["cables"]["routes"],
            "cable-route-",
            &["diameter_mm", "bend_radius_mm"],
        ),
    ] {
        for item in items.as_array().into_iter().flatten() {
            let id = format!("{group}:{}", item["id"].as_str().unwrap());
            add(
                &id,
                "accessories",
                prefix,
                item,
                keys,
                &["attachment_distance"],
            );
        }
    }
    add(
        "rider",
        "rider",
        "rider-avatar-",
        &doc["rider"],
        &["torso_deg", "torso_mm", "hip_z_mm"],
        &["hand_position"],
    );
    for side in ["left", "right"] {
        add(
            &format!("shoe_{side}"),
            "rider",
            &format!("shoe-{side}-"),
            &drive["pedal_fit"][side],
            &["length_mm", "width_mm", "fore_aft_mm"],
            &["toe_clearance"],
        );
    }
    for (kind, group) in [("chainring", "chainrings"), ("cassette", "cassette")] {
        for (index, gear) in drive[group].as_array().into_iter().flatten().enumerate() {
            add(
                &format!("{kind}:{index}"),
                "drivetrain",
                &format!("drivetrain-{group}-{index}-"),
                gear,
                &["teeth", "chainline_mm", "thickness_mm"],
                &["chainline"],
            );
        }
    }
    for (part_id, key) in [
        ("headset", "spacer_stack_mm"),
        ("headset", "upper_headset_stack_mm"),
        ("stem", "spacer_stack_mm"),
    ] {
        if let Some(value) = front[key].as_f64() {
            parts[part_id]["primary"]
                .as_array_mut()
                .unwrap()
                .push(json!({"key":key,"value":value,"control":format!("front-end-{key}")}));
        }
    }
}
