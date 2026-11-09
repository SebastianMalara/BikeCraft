//! Nominal member graph, not a physical-joint or structural assessment.
use crate::{models::FrameSpec, CoreResult};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub fn report(spec: &FrameSpec) -> CoreResult<Value> {
    build(spec, true)
}

/// The resolved front frame only: the same graph as `report`, without the
/// simplified rear-stay proxies that a tandem replaces with its own members.
pub fn front_report(spec: &FrameSpec) -> CoreResult<Value> {
    build(spec, false)
}

fn build(spec: &FrameSpec, rear_proxies: bool) -> CoreResult<Value> {
    spec.validate()?;
    let mut members = BTreeMap::<String, Value>::new();
    let mut links = BTreeSet::<(String, String, String)>::new();
    let mut anchors = Vec::<Value>::new();
    let mut non_material = Vec::<Value>::new();
    fn add(members: &mut BTreeMap<String, Value>, id: &str, body: &str, basis: &str) {
        members.insert(id.into(), json!({"id":id,"cad_body":body,"basis":basis}));
    }
    fn link(links: &mut BTreeSet<(String, String, String)>, a: &str, b: &str, basis: &str) {
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        links.insert((a.into(), b.into(), basis.into()));
    }
    add(&mut members, "bb_shell", "BB_shell_PROXY", "study_proxy");
    add(&mut members, "head_tube", "Head_tube_PROXY", "study_proxy");
    add(
        &mut members,
        "seat_tube",
        if spec.tube_overrides.contains_key("seat_tube") {
            "seat_tube_CUSTOM"
        } else {
            "Bent_seat_tube_PROXY"
        },
        if spec.tube_overrides.contains_key("seat_tube") {
            "custom_tube"
        } else {
            "study_proxy"
        },
    );
    link(
        &mut links,
        "bb_shell",
        "seat_tube",
        "nominal_frame_junction",
    );
    for (id, present, a, b) in [
        ("top_tube", spec.has_top_tube(), "seat_tube", "head_tube"),
        ("down_tube", spec.has_down_tube(), "bb_shell", "head_tube"),
    ] {
        if present {
            add(
                &mut members,
                id,
                id,
                if spec.tube_overrides.contains_key(id) {
                    "custom_tube"
                } else {
                    "catalog_tube"
                },
            );
            link(&mut links, id, a, "nominal_frame_junction");
            link(&mut links, id, b, "nominal_frame_junction");
        }
    }
    for (field, id) in [
        (&spec.seat_sleeve, "seat_sleeve"),
        (&spec.seat_sleeve_lower, "seat_sleeve_lower"),
    ] {
        if field.is_some() {
            add(&mut members, id, id, "modeled_sleeve");
            link(&mut links, id, "seat_tube", "nominal_host");
        }
    }
    if !rear_proxies {
        // Tandem rear end: stays are the tandem's own members, not proxies.
    } else if let Some(rear) = &spec.rear_triangle {
        for side in ["left", "drive"] {
            let id = format!("rear_dropout_{side}");
            add(&mut members, &id, &id, "declared_rear_geometry");
        }
        for (role, stay) in &rear.stays {
            let id = format!("rear_{role}");
            add(&mut members, &id, &id, "declared_rear_geometry");
            // Offsets always record their abstract coordinate reference.
            // Only the opt-in, validated endpoint adds a plate connection.
            let host = if role.starts_with("chain_") {
                "bb"
            } else {
                "seat_top"
            };
            let side = if role.ends_with("_left") {
                "left"
            } else {
                "drive"
            };
            anchors.push(json!({"member":id,"endpoint":"start","host":host,
                "host_kind":"abstract_datum","offset_mm":stay.start_offset_mm}));
            anchors.push(json!({"member":id,"endpoint":"end",
                "host":format!("rear_dropout_reference_{side}"),
                "host_kind":"abstract_datum","offset_mm":stay.end_offset_mm}));
            if stay.end_on_dropout {
                link(
                    &mut links,
                    &id,
                    &format!("rear_dropout_{side}"),
                    "declared_dropout_endpoint",
                );
            }
            if stay
                .dropout_flange
                .as_ref()
                .is_some_and(|flange| flange.wall_mm.is_some())
            {
                let flange = format!("rear_flange_{role}");
                add(&mut members, &flange, &flange, "declared_rear_geometry");
                link(&mut links, &flange, &id, "nominal_host");
            }
        }
        for role in rear.bridges.keys() {
            let id = format!("rear_{role}");
            add(&mut members, &id, &id, "declared_rear_geometry");
            let prefix = if role.starts_with("chain_") {
                "chain"
            } else {
                "seat"
            };
            for side in ["left", "drive"] {
                link(
                    &mut links,
                    &id,
                    &format!("rear_{prefix}_{side}"),
                    "declared_bridge_mount",
                );
            }
        }
    } else {
        for (id, body, host) in [
            ("chain_left", "Left_chainstay_PROXY", "bb_shell"),
            ("chain_drive", "Drive_chainstay_PROXY", "bb_shell"),
            ("seat_left", "Left_seatstay_PROXY", "seat_tube"),
            ("seat_drive", "Drive_seatstay_PROXY", "seat_tube"),
        ] {
            add(&mut members, id, body, "simplified_rear_stay_proxy");
            if id != "chain_drive" || spec.chainstay_layout != "legacy_yoke" {
                link(&mut links, id, host, "nominal_proxy_mount");
            }
            anchors.push(json!({"member":id,"endpoint":"rear","host":"rear_axle","host_kind":"abstract_datum","fraction":null}));
        }
        if spec.chainstay_layout == "legacy_yoke" {
            non_material.push(json!({"id":"Drive_yoke_ENVELOPE_ONLY","basis":"clearance_envelope_not_a_frame_member"}));
        }
    }
    if let Some(topology) = &spec.topology {
        let value = serde_json::to_value(topology).expect("valid topology serializes");
        let mut joint_members = BTreeMap::<String, BTreeSet<String>>::new();
        for tube in value["extra_tubes"].as_array().into_iter().flatten() {
            let slug = tube["id"].as_str().expect("validated tube id");
            let id = format!("extra_tube_{slug}");
            add(
                &mut members,
                &id,
                &format!("extra_tube_{}", slug.replace('-', "_")),
                "declared_extra_tube",
            );
        }
        for tube in value["extra_tubes"].as_array().into_iter().flatten() {
            let slug = tube["id"].as_str().unwrap();
            let id = format!("extra_tube_{slug}");
            for endpoint in ["start", "end"] {
                let anchor = &tube[endpoint];
                let host = anchor["tube"].as_str().unwrap();
                let target = if members.contains_key(host) {
                    host.to_string()
                } else {
                    format!("extra_tube_{host}")
                };
                let kind = if host.starts_with("joint:") {
                    joint_members
                        .entry(host.to_string())
                        .or_default()
                        .insert(id.clone());
                    "nominal_joint"
                } else if host == "rear_axle" {
                    "abstract_datum"
                } else {
                    "modeled_member"
                };
                let mut entry = json!({"member":id,"endpoint":endpoint,"host":host,"host_kind":kind,"fraction":anchor["fraction"]});
                if kind == "nominal_joint" {
                    if let Some(joint) = value["joints"].as_array().and_then(|joints| {
                        joints
                            .iter()
                            .find(|joint| joint["id"].as_str() == host.strip_prefix("joint:"))
                    }) {
                        if let Some(host) = joint.get("host") {
                            entry["joint_host"] = host.clone();
                        } else {
                            entry["joint_reference"] =
                                joint.get("reference").cloned().unwrap_or(json!("bb"));
                            entry["joint_offset_mm"] = joint["position_mm"].clone();
                        }
                    }
                }
                anchors.push(entry);
                if kind == "modeled_member" && members.contains_key(&target) {
                    link(&mut links, &id, &target, "declared_attachment");
                }
            }
        }
        for (joint, attached) in joint_members {
            if let Some(host) = value["joints"]
                .as_array()
                .and_then(|joints| {
                    joints
                        .iter()
                        .find(|node| node["id"].as_str() == joint.strip_prefix("joint:"))
                })
                .and_then(|node| node.get("host"))
                .and_then(|host| host["tube"].as_str())
            {
                let target = if members.contains_key(host) {
                    host.to_string()
                } else {
                    format!("extra_tube_{host}")
                };
                if members.contains_key(&target) {
                    for member in &attached {
                        link(
                            &mut links,
                            member,
                            &target,
                            &format!("declared_hosted_joint:{joint}"),
                        );
                    }
                }
            }
            let attached: Vec<_> = attached.iter().collect();
            for (i, a) in attached.iter().enumerate() {
                for b in &attached[i + 1..] {
                    link(&mut links, a, b, &format!("declared_nominal_joint:{joint}"));
                }
            }
        }
    }
    anchors.sort_by_key(|v| {
        (
            v["member"].as_str().unwrap().to_string(),
            v["endpoint"].as_str().unwrap().to_string(),
        )
    });
    let mut todo: BTreeSet<String> = members.keys().cloned().collect();
    let mut components = Vec::<Vec<String>>::new();
    while let Some(first) = todo.iter().next().cloned() {
        todo.remove(&first);
        let mut stack = vec![first];
        let mut component = BTreeSet::new();
        while let Some(node) = stack.pop() {
            component.insert(node.clone());
            for (a, b, _) in &links {
                let other = if a == &node {
                    Some(b)
                } else if b == &node {
                    Some(a)
                } else {
                    None
                };
                if let Some(other) = other {
                    if todo.remove(other) {
                        stack.push(other.clone());
                    }
                }
            }
        }
        components.push(component.into_iter().collect());
    }
    Ok(
        json!({"schema_version":1,"members":members.into_values().collect::<Vec<_>>(),
        "connections":links.into_iter().map(|(a,b,basis)|json!({"a":a,"b":b,"basis":basis})).collect::<Vec<_>>(),
        "anchors":anchors,"abstract_datums":["bb", "seat_top", "rear_axle", "front_axle", "top_head_joint", "down_head_joint", "top_seat_joint", "rear_dropout_reference_left", "rear_dropout_reference_drive"],"non_material_proxies":non_material,
        "components":components,"status":if components.len()==1 {"nominal_connected"} else {"nominal_disconnected"},
        "scope":"Nominal declared frame-member links only; abstract datums do not connect material. Proxy stays are simplified. Missing nominal links do not prove physical separation. No physical contact, joining, fabrication or strength is verified. Wheels, fork and non-frame assembly components are excluded."}),
    )
}
