//! Nominal member graph, not a physical-joint or structural assessment.
use crate::{models::FrameSpec, CoreError, CoreResult};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Links = BTreeSet<(String, String, String)>;

pub(crate) fn link(links: &mut Links, a: &str, b: &str, basis: &str) {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    links.insert((a.into(), b.into(), basis.into()));
}

pub(crate) fn adjacency(links: &Links) -> BTreeMap<String, BTreeSet<String>> {
    let mut adjacency = BTreeMap::<String, BTreeSet<String>>::new();
    for (a, b, _) in links {
        adjacency.entry(a.clone()).or_default().insert(b.clone());
        adjacency.entry(b.clone()).or_default().insert(a.clone());
    }
    adjacency
}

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
    let mut links = Links::new();
    let mut anchors = Vec::<Value>::new();
    let mut non_material = Vec::<Value>::new();
    fn add(members: &mut BTreeMap<String, Value>, id: &str, body: &str, basis: &str) {
        members.insert(id.into(), json!({"id":id,"cad_body":body,"basis":basis}));
    }
    add(&mut members, "bb_shell", "BB_shell_PROXY", "study_proxy");
    add(&mut members, "head_tube", "Head_tube_PROXY", "study_proxy");
    let omit_seat_tube = spec
        .topology
        .as_ref()
        .is_some_and(|topology| topology.omit_seat_tube);
    if !omit_seat_tube {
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
    }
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
        if !omit_seat_tube && field.is_some() {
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
            if let Some(start_host) = &stay.start_host {
                // Explicit, validated attachment: the start is on this member's axis.
                let target = if matches!(
                    start_host.tube.as_str(),
                    "head_tube" | "bb_shell" | "down_tube" | "seat_tube"
                ) {
                    start_host.tube.clone()
                } else {
                    format!("extra_tube_{}", start_host.tube)
                };
                let mut anchor = json!({"member":id,"endpoint":"start","host":target,
                    "host_kind":"modeled_member","fraction":start_host.fraction});
                if stay.start_at_seat_stay_joint {
                    anchor["fraction"] = Value::Null;
                    anchor["distance_below_seat_top_mm"] =
                        json!(spec.seat_joint_inset + spec.seat_stay_drop);
                } else if start_host.tube == "seat_tube" && spec.seat_stay_drop > 0. {
                    anchor["seat_stay_drop_mm"] = json!(spec.seat_stay_drop);
                }
                anchors.push(anchor);
                link(&mut links, &id, &target, "declared_stay_start_host");
            } else {
                anchors.push(json!({"member":id,"endpoint":"start","host":host,
                    "host_kind":"abstract_datum","offset_mm":stay.start_offset_mm}));
            }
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
            if !(omit_seat_tube && id.starts_with("seat_"))
                && (id != "chain_drive" || spec.chainstay_layout != "legacy_yoke")
            {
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

/// Common nominal graph: resolved members, connections and anchors of the
/// supported topologies. It merges only CAD bodies explicitly declared shared
/// and keeps abstract datums out of the material connections.
pub fn common(kind: &str, graph: &Value) -> CoreResult<Value> {
    if graph.is_null() {
        return Ok(Value::Null);
    }
    let mut out = Common::default();
    match kind {
        "frame" => out.add_frame("frame", graph),
        "tandem" => {
            let front = graph
                .get("front_frame")
                .filter(|value| !value.is_null())
                .ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/result/frame_connectivity",
                        "Tandem graph has no resolved front frame",
                    )
                })?;
            out.shared = json_strings(graph.get("front_frame_shared_cad_bodies"));
            out.add_frame("tandem_front", front);
            let abstract_anchors = json_strings(graph.get("abstract_anchors"));
            out.add_fixed("tandem_stations", graph, &abstract_anchors);
        }
        "bakfiets" => {
            let base = graph
                .get("base_frame")
                .filter(|value| !value.is_null())
                .ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/result/frame_connectivity",
                        "Bakfiets graph has no resolved base frame",
                    )
                })?;
            out.shared = json_strings(graph.get("base_frame_shared_cad_bodies"));
            out.add_frame("bakfiets_base", base);
            out.add_fixed("bakfiets_fixed", graph, &BTreeSet::new());
        }
        "power_unit" => out.add_power_unit(graph),
        _ => return Ok(Value::Null),
    }
    Ok(out.finish(kind))
}

fn json_strings(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

#[derive(Default)]
struct Common {
    members: BTreeMap<String, Value>,
    canonical: BTreeMap<(String, String), String>,
    shared: BTreeSet<String>,
    shared_ids: BTreeMap<String, String>,
    connections: Links,
    anchors: Vec<Value>,
    groups: BTreeMap<String, BTreeSet<String>>,
    positions: BTreeMap<String, Value>,
    abstracts: BTreeSet<String>,
    non_material: Vec<Value>,
    declared_joints: BTreeMap<String, Value>,
}

impl Common {
    fn insert_member(&mut self, source: &str, id: &str, cad_body: &str, basis: &str) -> String {
        if let Some(existing) = self.canonical.get(&(source.to_string(), id.to_string())) {
            return existing.clone();
        }
        let shared_body = self.shared.contains(cad_body);
        let canonical = if shared_body {
            if let Some(existing) = self.shared_ids.get(cad_body) {
                existing.clone()
            } else {
                let mut candidate = cad_body.to_string();
                if self.members.contains_key(&candidate) {
                    candidate = format!("shared:{cad_body}");
                }
                let base = candidate.clone();
                let mut suffix = 2;
                while self.members.contains_key(&candidate) {
                    candidate = format!("{base}#{suffix}");
                    suffix += 1;
                }
                self.shared_ids
                    .insert(cad_body.to_string(), candidate.clone());
                candidate
            }
        } else {
            let mut candidate = id.to_string();
            if self.members.contains_key(&candidate) {
                candidate = format!("{source}:{id}");
            }
            let base = candidate.clone();
            let mut suffix = 2;
            while self.members.contains_key(&candidate) {
                candidate = format!("{base}#{suffix}");
                suffix += 1;
            }
            candidate
        };
        let source_entry = json!({"graph": source, "id": id, "basis": basis});
        if shared_body {
            if let Some(existing) = self.members.get_mut(&canonical) {
                if existing["basis"].as_str() != Some(basis) {
                    existing["basis"] = json!("shared_cad_body");
                }
                existing["sources"]
                    .as_array_mut()
                    .expect("sources array")
                    .push(source_entry);
            } else {
                self.members.insert(
                    canonical.clone(),
                    json!({
                        "id": canonical.clone(),
                        "cad_body": cad_body,
                        "kind": "physical",
                        "basis": basis,
                        "sources": [source_entry],
                    }),
                );
            }
        } else {
            self.members.insert(
                canonical.clone(),
                json!({
                    "id": canonical.clone(),
                    "cad_body": cad_body,
                    "kind": "physical",
                    "basis": basis,
                    "sources": [source_entry],
                }),
            );
        }
        self.canonical
            .insert((source.to_string(), id.to_string()), canonical.clone());
        canonical
    }

    fn mapped(&self, source: &str, id: &str) -> String {
        self.canonical
            .get(&(source.to_string(), id.to_string()))
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }

    fn resolve_material_host(&self, source: &str, host: &str) -> Option<String> {
        if let Some(canonical) = self.canonical.get(&(source.to_string(), host.to_string())) {
            return Some(canonical.clone());
        }
        if host.starts_with("joint:") {
            return None;
        }
        let prefixed = format!("extra_tube_{host}");
        if let Some(canonical) = self.canonical.get(&(source.to_string(), prefixed.clone())) {
            return Some(canonical.clone());
        }
        if let Some(stripped) = host.strip_prefix("extra_tube_") {
            if let Some(canonical) = self
                .canonical
                .get(&(source.to_string(), stripped.to_string()))
            {
                return Some(canonical.clone());
            }
        }
        None
    }

    fn remap_anchor(&self, source: &str, anchor: &Value, value: &mut Value) {
        if let Some(member) = anchor["member"].as_str() {
            value["member"] = json!(self.mapped(source, member));
        }
        if anchor["host_kind"].as_str() != Some("abstract_datum") {
            if let Some(host) = anchor["host"].as_str() {
                if let Some(canonical) = self.resolve_material_host(source, host) {
                    value["host"] = json!(canonical);
                }
            }
            if let Some(joint_host) = value.get_mut("joint_host") {
                if let Some(tube) = joint_host["tube"].as_str().map(str::to_string) {
                    if let Some(canonical) = self.resolve_material_host(source, &tube) {
                        joint_host["tube"] = json!(canonical);
                    }
                }
            }
        }
    }

    fn add_frame(&mut self, source: &str, graph: &Value) {
        for member in graph["members"].as_array().into_iter().flatten() {
            let id = member["id"].as_str().unwrap_or("");
            if id.is_empty() {
                continue;
            }
            let cad_body = member["cad_body"].as_str().unwrap_or(id);
            let basis = member["basis"].as_str().unwrap_or("");
            self.insert_member(source, id, cad_body, basis);
        }
        for connection in graph["connections"].as_array().into_iter().flatten() {
            let a = self.mapped(source, connection["a"].as_str().unwrap_or(""));
            let b = self.mapped(source, connection["b"].as_str().unwrap_or(""));
            if a.is_empty() || b.is_empty() || a == b {
                continue;
            }
            let (a, b) = if a < b { (a, b) } else { (b, a) };
            let basis = connection["basis"].as_str().unwrap_or("");
            if let Some(joint) = basis
                .strip_prefix("declared_hosted_joint:")
                .or_else(|| basis.strip_prefix("declared_nominal_joint:"))
            {
                let entry = self
                    .declared_joints
                    .entry(joint.to_string())
                    .or_insert_with(|| {
                        json!({
                            "id": joint,
                            "basis": "declared_joint",
                            "members": [],
                        })
                    });
                let members = entry["members"].as_array_mut().expect("joint members");
                for member in [&a, &b] {
                    if !members.iter().any(|existing| existing == member) {
                        members.push(json!(member));
                    }
                }
            }
            self.connections.insert((a, b, basis.to_string()));
        }
        for anchor in graph["anchors"].as_array().into_iter().flatten() {
            let mut value = anchor.clone();
            self.remap_anchor(source, anchor, &mut value);
            if let Some(joint) = anchor["host"]
                .as_str()
                .and_then(|host| host.strip_prefix("joint:"))
            {
                let reference = anchor["joint_reference"].clone();
                let offset = anchor["joint_offset_mm"].clone();
                let key = format!("joint:{joint}");
                let entry = self.declared_joints.entry(key).or_insert_with(|| {
                    json!({
                        "id": format!("joint:{joint}"),
                        "basis": "declared_joint",
                        "members": [],
                    })
                });
                if let Some(member) = value["member"].as_str() {
                    let members = entry["members"].as_array_mut().expect("joint members");
                    if !members.iter().any(|existing| existing == member) {
                        members.push(json!(member));
                    }
                }
                if let Some(host) = value["joint_host"].as_object() {
                    if let Some(tube) = host["tube"].as_str() {
                        entry["host"] = json!({
                            "member": tube,
                            "fraction": host["fraction"].clone(),
                        });
                    }
                }
                if !reference.is_null() {
                    entry["reference"] = reference;
                }
                if !offset.is_null() {
                    if let Some(offset) = offset.as_array() {
                        let mut mapped = Vec::new();
                        for component in offset {
                            mapped.push(component.clone());
                        }
                        entry["position_offset_mm"] = json!(mapped);
                    }
                }
            }
            self.anchors.push(value);
        }
        for datum in json_strings(graph.get("abstract_datums")) {
            self.abstracts.insert(datum);
        }
        for proxy in graph["non_material_proxies"]
            .as_array()
            .into_iter()
            .flatten()
        {
            self.non_material.push(proxy.clone());
        }
    }

    fn add_power_unit(&mut self, graph: &Value) {
        let Some(members) = graph["members"].as_object() else {
            return;
        };
        for (id, body) in members {
            let Some(body) = body.as_str() else {
                continue;
            };
            self.insert_member("power_unit", id, body, "nominal_placement_reference");
        }
        for link in graph["links"].as_array().into_iter().flatten() {
            let mut value = link.clone();
            if let Some(member) = link["member"].as_str() {
                value["member"] = json!(self.mapped("power_unit", member));
            }
            if link["host_kind"].as_str() == Some("abstract_datum") {
                if let Some(host) = link["host"].as_str() {
                    self.abstracts.insert(host.to_string());
                }
            }
            self.anchors.push(value);
        }
    }

    fn add_fixed(&mut self, source: &str, graph: &Value, abstract_anchors: &BTreeSet<String>) {
        let Some(members) = graph["members"].as_object() else {
            return;
        };
        for (id, anchors) in members {
            let canonical = self.insert_member(source, id, id, "shared_nominal_centerline_datum");
            let interior = graph["interior_anchors"][id]
                .as_array()
                .into_iter()
                .flatten();
            for anchor in anchors.as_array().into_iter().flatten().chain(interior) {
                let Some(name) = anchor.as_str() else {
                    continue;
                };
                if abstract_anchors.contains(name) {
                    self.abstracts.insert(name.to_string());
                    self.anchors.push(json!({
                        "member": canonical,
                        "host": name,
                        "host_kind": "abstract_datum",
                    }));
                } else {
                    self.groups
                        .entry(name.to_string())
                        .or_default()
                        .insert(canonical.clone());
                }
            }
        }
        if let Some(positions) = graph["anchors_mm"].as_object() {
            for (name, value) in positions {
                self.positions.insert(name.clone(), value.clone());
            }
        }
    }

    fn finish(mut self, topology: &str) -> Value {
        for (anchor, members) in &self.groups {
            let members: Vec<&String> = members.iter().collect();
            for (index, a) in members.iter().enumerate() {
                for b in &members[index + 1..] {
                    let (a, b) = if a < b { (a, b) } else { (b, a) };
                    self.connections.insert((
                        (*a).clone(),
                        (*b).clone(),
                        format!("shared_nominal_anchor:{anchor}"),
                    ));
                }
            }
        }
        for member in self.members.values_mut() {
            let mut sources = member["sources"].as_array().cloned().unwrap_or_default();
            sources.sort_by_key(|source| {
                (
                    source["graph"].as_str().unwrap_or("").to_string(),
                    source["id"].as_str().unwrap_or("").to_string(),
                )
            });
            member["sources"] = Value::Array(sources);
        }
        let adjacency = adjacency(&self.connections);
        let mut todo: BTreeSet<String> = self.members.keys().cloned().collect();
        let mut components = Vec::<Vec<String>>::new();
        while let Some(first) = todo.iter().next().cloned() {
            todo.remove(&first);
            let mut stack = vec![first];
            let mut component = BTreeSet::new();
            while let Some(node) = stack.pop() {
                component.insert(node.clone());
                if let Some(neighbours) = adjacency.get(&node) {
                    for other in neighbours {
                        if todo.remove(other) {
                            stack.push(other.clone());
                        }
                    }
                }
            }
            components.push(component.into_iter().collect());
        }
        self.anchors.sort_by_key(|anchor| {
            (
                anchor["member"].as_str().unwrap_or("").to_string(),
                anchor["endpoint"].as_str().unwrap_or("").to_string(),
                anchor["host"].as_str().unwrap_or("").to_string(),
            )
        });
        let mut groups = Vec::<Value>::new();
        for (anchor, members) in &self.groups {
            let mut value = json!({
                "anchor": anchor,
                "members": members.iter().cloned().collect::<Vec<_>>(),
                "basis": "shared_nominal_centerline_datum",
            });
            if let Some(position) = self.positions.get(anchor) {
                value["position_mm"] = position.clone();
            }
            groups.push(value);
        }
        let connections = self
            .connections
            .iter()
            .map(|(a, b, basis)| {
                let mut value = json!({"a": a, "b": b, "basis": basis});
                if let Some(anchor) = basis.strip_prefix("shared_nominal_anchor:") {
                    value["anchor"] = json!(anchor);
                }
                value
            })
            .collect::<Vec<_>>();
        let status = if topology == "power_unit" {
            "nominal_placement_only"
        } else if components.len() == 1 {
            "nominal_connected"
        } else {
            "nominal_disconnected"
        };
        let scope = if topology == "power_unit" {
            "Nominal placement references only. Housing and battery are not connected to the crank axis or frame; the declared surface gap is not a mount. No physical joint, contact or strength is verified."
        } else {
            "Nominal union of the resolved topology subgraphs. Duplicate CAD bodies are merged only when the topology declares them shared. Shared anchors are nominal meeting points, not physical joints. Abstract datums never connect material. No physical contact, welding, interference, fabrication or strength is verified."
        };
        json!({
            "schema_version": 1,
            "topology": topology,
            "members": self.members.into_values().collect::<Vec<_>>(),
            "connections": connections,
            "anchors": self.anchors,
            "anchor_groups": groups,
            "abstract_datums": self.abstracts.into_iter().collect::<Vec<_>>(),
            "shared_cad_bodies": self.shared.into_iter().collect::<Vec<_>>(),
            "non_material_proxies": self.non_material,
            "declared_joints": self.declared_joints.into_values().collect::<Vec<_>>(),
            "paths": Vec::<Value>::new(),
            "components": components,
            "status": status,
            "scope": scope
        })
    }
}

#[cfg(test)]
mod common_tests {
    use super::common;
    use serde_json::json;

    fn front(members: serde_json::Value) -> serde_json::Value {
        json!({"members": members, "connections": [], "anchors": [], "abstract_datums": []})
    }

    #[test]
    fn merges_only_declared_shared_cad_bodies() {
        let graph = json!({
            "front_frame": front(json!([
                {"id": "bb_shell", "cad_body": "BB_shell_PROXY", "basis": "study_proxy"}
            ])),
            "front_frame_shared_cad_bodies": ["BB_shell_PROXY"],
            "members": {"BB_shell_PROXY": ["captain_bb"]},
            "abstract_anchors": []
        });
        let merged = common("tandem", &graph).expect("common graph");
        assert_eq!(merged["members"].as_array().expect("members").len(), 1);
        assert_eq!(merged["members"][0]["id"], "BB_shell_PROXY");
        assert_eq!(
            merged["members"][0]["sources"]
                .as_array()
                .expect("sources")
                .len(),
            2
        );

        let graph = json!({
            "front_frame": front(json!([
                {"id": "bb_shell", "cad_body": "BB_shell_PROXY", "basis": "study_proxy"}
            ])),
            "front_frame_shared_cad_bodies": [],
            "members": {"BB_shell_PROXY": ["captain_bb"]},
            "abstract_anchors": []
        });
        let separate = common("tandem", &graph).expect("common graph");
        assert_eq!(separate["members"].as_array().expect("members").len(), 2);
    }

    #[test]
    fn shared_anchors_are_nominal_connections_and_abstract_datums_are_not() {
        let graph = json!({
            "front_frame": front(json!([])),
            "front_frame_shared_cad_bodies": [],
            "members": {"left": ["shared"], "right": ["shared"], "stay": ["rear_axle"]},
            "abstract_anchors": ["rear_axle"]
        });
        let common = common("tandem", &graph).expect("common graph");
        let connections = common["connections"].as_array().expect("connections");
        assert!(connections.iter().any(|row| {
            row["basis"] == "shared_nominal_anchor:shared" && row["anchor"] == "shared"
        }));
        assert!(!connections
            .iter()
            .any(|row| { row["a"] == "rear_axle" || row["b"] == "rear_axle" }));
        assert!(common["anchors"]
            .as_array()
            .expect("anchors")
            .iter()
            .any(|row| {
                row["member"] == "stay"
                    && row["host"] == "rear_axle"
                    && row["host_kind"] == "abstract_datum"
            }));
        assert_eq!(common["status"], "nominal_disconnected");
        assert_eq!(
            common["components"].as_array().expect("components").len(),
            2
        );
    }
    #[test]
    fn same_id_and_cad_body_stay_separate_unless_declared_shared() {
        let graph = json!({
            "front_frame": front(json!([
                {"id": "dup", "cad_body": "dup", "basis": "study_proxy"}
            ])),
            "front_frame_shared_cad_bodies": [],
            "members": {"dup": ["anchored"]},
            "abstract_anchors": []
        });
        let separate = common("tandem", &graph).expect("common graph");
        let ids = separate["members"]
            .as_array()
            .expect("members")
            .iter()
            .map(|member| member["id"].as_str().expect("id"))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains("dup"));
        assert!(ids.contains("tandem_stations:dup"));

        let graph = json!({
            "front_frame": front(json!([
                {"id": "dup", "cad_body": "dup", "basis": "study_proxy"}
            ])),
            "front_frame_shared_cad_bodies": ["dup"],
            "members": {"dup": ["anchored"]},
            "abstract_anchors": []
        });
        let merged = common("tandem", &graph).expect("common graph");
        assert_eq!(merged["members"].as_array().expect("members").len(), 1);
        assert_eq!(
            merged["members"][0]["sources"]
                .as_array()
                .expect("sources")
                .len(),
            2
        );
    }

    #[test]
    fn material_anchor_hosts_are_remapped_but_abstract_hosts_are_not() {
        let graph = json!({
            "front_frame": {
                "members": [
                    {"id": "seat_tube", "cad_body": "Bent_seat_tube_PROXY", "basis": "study_proxy"},
                    {"id": "extra", "cad_body": "extra", "basis": "declared_extra_tube"}
                ],
                "connections": [
                    {"a": "extra", "b": "seat_tube", "basis": "declared_attachment"}
                ],
                "anchors": [
                    {"member": "extra", "endpoint": "start", "host": "seat_tube",
                     "host_kind": "modeled_member", "fraction": 0.5,
                     "joint_host": {"tube": "seat_tube", "fraction": 0.25}},
                    {"member": "extra", "endpoint": "end", "host": "rear_axle",
                     "host_kind": "abstract_datum", "fraction": null}
                ],
                "abstract_datums": ["rear_axle"]
            },
            "front_frame_shared_cad_bodies": ["Bent_seat_tube_PROXY"],
            "members": {"Bent_seat_tube_PROXY": ["captain_bb"]},
            "abstract_anchors": ["rear_axle"]
        });
        let common = common("tandem", &graph).expect("common graph");
        let anchors = common["anchors"].as_array().expect("anchors");
        let material = anchors
            .iter()
            .find(|anchor| anchor["endpoint"] == "start")
            .expect("material anchor");
        assert_eq!(material["member"], "extra");
        assert_eq!(material["host"], "Bent_seat_tube_PROXY");
        assert_eq!(material["joint_host"]["tube"], "Bent_seat_tube_PROXY");
        let abstract_anchor = anchors
            .iter()
            .find(|anchor| anchor["endpoint"] == "end")
            .expect("abstract anchor");
        assert_eq!(abstract_anchor["host"], "rear_axle");
        assert_eq!(common["abstract_datums"], json!(["rear_axle"]));
        for connection in common["connections"].as_array().expect("connections") {
            assert!(common["members"]
                .as_array()
                .expect("members")
                .iter()
                .any(|member| member["id"] == connection["a"]));
            assert!(common["members"]
                .as_array()
                .expect("members")
                .iter()
                .any(|member| member["id"] == connection["b"]));
        }
    }
    #[test]
    fn prefixed_extra_tube_hosts_resolve_without_renaming_abstract_hosts() {
        let graph = json!({
            "members": [
                {"id": "extra_tube_trave-principale", "cad_body": "extra_tube_trave_principale",
                 "basis": "declared_extra_tube"},
                {"id": "extra_tube_montante-ramo", "cad_body": "extra_tube_montante_ramo",
                 "basis": "declared_extra_tube"}
            ],
            "connections": [
                {"a": "extra_tube_montante-ramo", "b": "extra_tube_trave-principale",
                 "basis": "declared_attachment"}
            ],
            "anchors": [
                {"member": "extra_tube_montante-ramo", "endpoint": "end",
                 "host": "trave-principale", "host_kind": "modeled_member",
                 "fraction": 0.45,
                 "joint_host": {"tube": "trave-principale", "fraction": 0.45}},
                {"member": "extra_tube_montante-ramo", "endpoint": "start",
                 "host": "rear_axle", "host_kind": "abstract_datum", "fraction": null}
            ],
            "abstract_datums": ["rear_axle"]
        });
        let common = common("frame", &graph).expect("common graph");
        let anchors = common["anchors"].as_array().expect("anchors");
        let material = anchors
            .iter()
            .find(|anchor| anchor["endpoint"] == "end")
            .expect("material anchor");
        assert_eq!(material["host"], "extra_tube_trave-principale");
        assert_eq!(
            material["joint_host"]["tube"],
            "extra_tube_trave-principale"
        );
        let abstract_anchor = anchors
            .iter()
            .find(|anchor| anchor["endpoint"] == "start")
            .expect("abstract anchor");
        assert_eq!(abstract_anchor["host"], "rear_axle");
        let ids = common["members"]
            .as_array()
            .expect("members")
            .iter()
            .map(|member| member["id"].as_str().expect("id"))
            .collect::<std::collections::BTreeSet<_>>();
        assert!(ids.contains("extra_tube_trave-principale"));
        assert!(ids.contains("extra_tube_montante-ramo"));
        assert!(!ids.contains("rear_axle"));
    }
    #[test]
    fn power_unit_remains_a_placement_report_without_connections() {
        let graph = json!({
            "members": {"housing": "power_unit_housing", "battery": "power_unit_battery"},
            "links": [
                {"member": "housing", "host": "crank_axis", "host_kind": "abstract_datum",
                 "basis": "crank_referenced_pose"},
                {"member": "battery", "host": "down_tube", "host_kind": "frame_member",
                 "basis": "nominal_surface_offset", "gap_mm": 8.0}
            ]
        });
        let common = common("power_unit", &graph).expect("common graph");
        assert_eq!(common["status"], "nominal_placement_only");
        assert_eq!(common["connections"], json!([]));
        assert_eq!(common["abstract_datums"], json!(["crank_axis"]));
        assert_eq!(common["members"].as_array().expect("members").len(), 2);
        assert!(common["members"]
            .as_array()
            .expect("members")
            .iter()
            .all(|member| member["kind"] == "physical"));
        assert!(!common["members"]
            .as_array()
            .expect("members")
            .iter()
            .any(|member| member["id"] == "down_tube"));
    }
    #[test]
    fn declared_joints_are_explicit_and_keep_their_host() {
        let graph = json!({
            "members": [
                {"id": "extra_tube_beam-base", "cad_body": "extra_tube_beam_base",
                 "basis": "declared_extra_tube"},
                {"id": "extra_tube_brace", "cad_body": "extra_tube_brace",
                 "basis": "declared_extra_tube"}
            ],
            "connections": [
                {"a": "extra_tube_beam-base", "b": "extra_tube_brace",
                 "basis": "declared_hosted_joint:joint:knee"}
            ],
            "anchors": [
                {"member": "extra_tube_brace", "endpoint": "end", "host": "joint:knee",
                 "host_kind": "nominal_joint", "fraction": 0.0,
                 "joint_host": {"tube": "extra_tube_beam-base", "fraction": 0.5}}
            ],
            "abstract_datums": []
        });
        let common = common("frame", &graph).expect("common graph");
        let joint = &common["declared_joints"][0];
        assert_eq!(joint["id"], "joint:knee");
        assert_eq!(joint["basis"], "declared_joint");
        assert_eq!(
            joint["members"],
            json!(["extra_tube_beam-base", "extra_tube_brace"])
        );
        assert_eq!(joint["host"]["member"], "extra_tube_beam-base");
        assert_eq!(joint["host"]["fraction"], 0.5);
    }
}
