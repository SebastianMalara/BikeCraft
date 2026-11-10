//! Declared member/joint graph, independent from bicycle frame roles.
use crate::{CoreError, CoreResult};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Vector = [f64; 3];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    graph_version: u32,
    kind: String,
    name: String,
    #[serde(default)]
    datums: Vec<Datum>,
    #[serde(default)]
    joints: Vec<Joint>,
    members: Vec<Member>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datum {
    id: String,
    #[serde(default = "origin")]
    origin_mm: Vector,
    #[serde(default = "x_axis")]
    x_axis: Vector,
    #[serde(default = "z_axis")]
    z_axis: Vector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Joint {
    id: String,
    #[serde(rename = "type", default = "nominal")]
    kind: String,
    #[serde(default)]
    members: Vec<String>,
    position_mm: Option<Vector>,
    datum: Option<String>,
    offset_mm: Option<Vector>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    datum: Option<String>,
    joint: Option<String>,
    /// Another member of the document, attached at `fraction` along its axis.
    #[serde(default)]
    member: Option<String>,
    #[serde(default)]
    fraction: Option<f64>,
    #[serde(default = "origin")]
    offset_mm: Vector,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    id: String,
    start: Anchor,
    end: Anchor,
    diameter_mm: f64,
    wall_mm: f64,
}

fn origin() -> Vector {
    [0., 0., 0.]
}
fn x_axis() -> Vector {
    [1., 0., 0.]
}
fn z_axis() -> Vector {
    [0., 0., 1.]
}
fn nominal() -> String {
    "nominal".into()
}

fn fail(message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", "/payload/document", message.into())
}

fn finite(vector: Vector, label: &str) -> CoreResult<Vector> {
    if vector.iter().any(|value| !value.is_finite()) {
        return Err(fail(format!("{label} must contain finite coordinates")));
    }
    Ok(vector)
}

fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: Vector, factor: f64) -> Vector {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}
fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: Vector) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: Vector) -> CoreResult<Vector> {
    let length = norm(a);
    if !length.is_finite() || length < 1e-9 {
        return Err(fail("Graph axes and directions must be non-degenerate"));
    }
    Ok(scale(a, 1. / length))
}

fn slug(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('a'..='z'))
        && value.len() <= 24
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn unique_ids(document: &Document) -> CoreResult<()> {
    let mut ids = BTreeSet::new();
    for id in document
        .datums
        .iter()
        .map(|row| &row.id)
        .chain(document.joints.iter().map(|row| &row.id))
        .chain(document.members.iter().map(|row| &row.id))
    {
        if !slug(id) {
            return Err(fail(format!("Graph ID is invalid: {id}")));
        }
        if !ids.insert(id.clone()) {
            return Err(fail(format!("Graph IDs must be unique: {id}")));
        }
    }
    Ok(())
}

fn axes(datum: &Datum) -> CoreResult<(Vector, Vector, Vector)> {
    let x = unit(finite(datum.x_axis, "Datum x axis")?)?;
    let z = unit(finite(datum.z_axis, "Datum z axis")?)?;
    if dot(x, z).abs() > 1e-9 {
        return Err(fail(format!("Datum {} axes must be orthogonal", datum.id)));
    }
    Ok((x, cross(z, x), z))
}

fn datum_position(datum: &Datum, offset: Vector) -> CoreResult<Vector> {
    let origin = finite(datum.origin_mm, "Datum origin")?;
    let offset = finite(offset, "Datum anchor offset")?;
    let (x, y, z) = axes(datum)?;
    let position = add(
        add(add(origin, scale(x, offset[0])), scale(y, offset[1])),
        scale(z, offset[2]),
    );
    finite(position, "Datum resolved position")
}

/// Structural checks that do not need other members resolved.
fn check_anchor(
    owner: &str,
    anchor: &Anchor,
    members: &HashMap<String, &Member>,
) -> CoreResult<()> {
    let targets = [
        anchor.datum.is_some(),
        anchor.joint.is_some(),
        anchor.member.is_some(),
    ];
    if targets.iter().filter(|present| **present).count() != 1 {
        return Err(fail(
            "Member endpoint requires exactly one datum, joint or member",
        ));
    }
    match (&anchor.member, anchor.fraction) {
        (Some(id), Some(fraction)) => {
            if id == owner {
                return Err(fail(format!("Member {owner} cannot attach to itself")));
            }
            if !members.contains_key(id) {
                return Err(fail(format!(
                    "Member {owner} attaches to missing member {id}"
                )));
            }
            if !fraction.is_finite() || !(0. ..=1.).contains(&fraction) {
                return Err(fail(format!(
                    "Member {owner} attachment fraction must be from 0 to 1"
                )));
            }
            if anchor.offset_mm.iter().any(|component| *component != 0.) {
                return Err(fail("Member attachment cannot carry an offset"));
            }
        }
        (Some(_), None) => {
            return Err(fail("Member attachment requires a fraction"));
        }
        (None, Some(_)) => {
            return Err(fail("A fraction is valid only on a member attachment"));
        }
        (None, None) => {}
    }
    Ok(())
}

/// `None` when the attached member has not been resolved yet.
fn anchor_point(
    anchor: &Anchor,
    datums: &HashMap<String, Datum>,
    joints: &HashMap<String, Vector>,
    positions: &BTreeMap<String, (Vector, Vector)>,
) -> CoreResult<Option<Vector>> {
    if let (Some(id), Some(fraction)) = (&anchor.member, anchor.fraction) {
        return Ok(positions
            .get(id)
            .map(|(start, end)| add(*start, scale(sub(*end, *start), fraction))));
    }
    match (&anchor.datum, &anchor.joint) {
        (Some(_), Some(_)) | (None, None) => Err(fail(
            "Member endpoint requires exactly one datum, joint or member",
        )),
        (Some(id), None) => datum_position(
            datums
                .get(id)
                .ok_or_else(|| fail(format!("Missing datum {id}")))?,
            anchor.offset_mm,
        )
        .map(Some),
        (None, Some(id)) => {
            if anchor.offset_mm.iter().any(|component| *component != 0.) {
                return Err(fail("Joint anchor cannot carry an offset"));
            }
            joints
                .get(id)
                .copied()
                .map(Some)
                .ok_or_else(|| fail(format!("Missing joint {id}")))
        }
    }
}

pub fn connectivity(document: &Value) -> CoreResult<Value> {
    let parsed: Document = serde_json::from_value(document.clone())
        .map_err(|error| fail(format!("Invalid general graph: {error}")))?;
    if parsed.graph_version != 1 || parsed.kind != "graph" {
        return Err(fail(
            "General graph requires graph_version 1 and kind graph",
        ));
    }
    if parsed.name.is_empty() || parsed.name.len() > 120 {
        return Err(fail("Graph name must contain 1 to 120 characters"));
    }
    if parsed.datums.len() > 32
        || parsed.joints.len() > 64
        || parsed.members.is_empty()
        || parsed.members.len() > 128
    {
        return Err(fail("General graph exceeds its declared collection limits"));
    }
    unique_ids(&parsed)?;
    let datums: HashMap<String, Datum> = parsed
        .datums
        .iter()
        .map(|row| {
            (
                row.id.clone(),
                Datum {
                    id: row.id.clone(),
                    origin_mm: row.origin_mm,
                    x_axis: row.x_axis,
                    z_axis: row.z_axis,
                },
            )
        })
        .collect();
    for datum in parsed.datums.iter() {
        finite(datum.origin_mm, "Datum origin")?;
        finite(datum.x_axis, "Datum x axis")?;
        finite(datum.z_axis, "Datum z axis")?;
        axes(datum)?;
    }
    let mut joints = HashMap::new();
    for joint in &parsed.joints {
        let absolute = joint.position_mm.is_some();
        if absolute == joint.datum.is_some() {
            return Err(fail("Joint requires exactly one of position_mm or datum"));
        }
        if absolute {
            if joint.offset_mm.is_some() {
                return Err(fail("Absolute joint position cannot carry an offset"));
            }
            joints.insert(
                joint.id.clone(),
                finite(joint.position_mm.unwrap(), "Joint position")?,
            );
        } else {
            let datum = datums
                .get(joint.datum.as_ref().unwrap())
                .ok_or_else(|| fail(format!("Joint {} references missing datum", joint.id)))?;
            joints.insert(
                joint.id.clone(),
                datum_position(datum, joint.offset_mm.unwrap_or(origin()))?,
            );
        }
    }
    let mut positions: BTreeMap<String, (Vector, Vector)> = BTreeMap::new();
    let members_by_id: HashMap<String, &Member> = parsed
        .members
        .iter()
        .map(|row| (row.id.clone(), row))
        .collect();
    for member in &parsed.members {
        if !member.diameter_mm.is_finite()
            || !(6. ..=90.).contains(&member.diameter_mm)
            || !member.wall_mm.is_finite()
            || !(0.2..=5.).contains(&member.wall_mm)
            || member.wall_mm * 2. >= member.diameter_mm
        {
            return Err(fail(format!("Member {} has an invalid section", member.id)));
        }
        check_anchor(&member.id, &member.start, &members_by_id)?;
        check_anchor(&member.id, &member.end, &members_by_id)?;
    }
    // Member attachments depend on the attached member's resolved axis, so
    // resolve in passes. A pass without progress means a cycle.
    let mut pending: Vec<&Member> = parsed.members.iter().collect();
    while !pending.is_empty() {
        let before = pending.len();
        let mut unresolved = Vec::new();
        for member in pending {
            let start = anchor_point(&member.start, &datums, &joints, &positions)?;
            let end = anchor_point(&member.end, &datums, &joints, &positions)?;
            let (Some(start), Some(end)) = (start, end) else {
                unresolved.push(member);
                continue;
            };
            if start == end {
                return Err(fail(format!(
                    "Member {} has identical endpoints",
                    member.id
                )));
            }
            let length = norm(sub(end, start));
            if !length.is_finite() || length <= 0. {
                return Err(fail(format!(
                    "Member {} resolved length must be finite and positive",
                    member.id
                )));
            }
            positions.insert(member.id.clone(), (start, end));
        }
        if unresolved.len() == before {
            return Err(fail("Member attachments contain a cycle"));
        }
        pending = unresolved;
    }
    let mut contacts = BTreeMap::new();
    let mut joint_types = BTreeMap::new();
    for joint in &parsed.joints {
        if joint.kind == "nominal" {
            if !joint.members.is_empty() {
                return Err(fail("Nominal joint cannot declare a member pair"));
            }
            joint_types.insert(joint.id.clone(), "nominal".to_string());
            continue;
        }
        if joint.kind != "coaxial_butt" {
            return Err(fail(format!("Unsupported joint type {}", joint.kind)));
        }
        if joint.members.len() != 2 || joint.members[0] == joint.members[1] {
            return Err(fail(
                "Coaxial butt joint requires exactly two distinct members",
            ));
        }
        let mut selected = Vec::new();
        let mut directions = Vec::new();
        for id in &joint.members {
            let member = members_by_id.get(id).ok_or_else(|| {
                fail(format!("Joint {} references missing member {id}", joint.id))
            })?;
            let ends: Vec<usize> = [&member.start, &member.end]
                .iter()
                .enumerate()
                .filter(|(_, anchor)| anchor.joint.as_deref() == Some(joint.id.as_str()))
                .map(|(index, _)| index)
                .collect();
            if ends.len() != 1 {
                return Err(fail(format!(
                    "Coaxial butt joint {} requires one endpoint of {id}",
                    joint.id
                )));
            }
            selected.push(*member);
            let origin = joints[&joint.id];
            let point = if ends[0] == 0 {
                positions[id].1
            } else {
                positions[id].0
            };
            directions.push(unit(sub(point, origin))?);
        }
        if (dot(directions[0], directions[1]) + 1.).abs() > 1e-7 {
            return Err(fail(format!(
                "Coaxial butt joint {} members must leave the joint in opposite directions",
                joint.id
            )));
        }
        let first = selected[0];
        let second = selected[1];
        if (first.diameter_mm - second.diameter_mm).abs() > 1e-9
            || (first.wall_mm - second.wall_mm).abs() > 1e-9
        {
            return Err(fail(format!(
                "Coaxial butt joint {} requires matching outer and inner diameters",
                joint.id
            )));
        }
        let inner = first.diameter_mm - 2. * first.wall_mm;
        contacts.insert(joint.id.clone(), json!({
            "kind":"annular_butt", "status":"declared_nominal_contact", "basis":"coaxial_butt",
            "outer_diameter_mm":first.diameter_mm, "inner_diameter_mm":inner,
            "annular_area_mm2":std::f64::consts::PI * ((first.diameter_mm / 2.).powi(2) - (inner / 2.).powi(2)),
            "axis":directions[1], "position_mm":joints[&joint.id], "members":joint.members,
            "note":"Matching annular end faces only; no weld, fusion, pressure or strength is asserted."
        }));
        joint_types.insert(joint.id.clone(), "coaxial_butt".to_string());
    }
    let mut by_joint: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut attachments = BTreeSet::<(String, String)>::new();
    let mut anchors = Vec::new();
    for member in &parsed.members {
        for (endpoint, anchor) in [("start", &member.start), ("end", &member.end)] {
            let host = anchor
                .datum
                .clone()
                .or_else(|| anchor.joint.clone())
                .or_else(|| anchor.member.clone())
                .unwrap();
            let host_kind = if anchor.datum.is_some() {
                "datum"
            } else if anchor.joint.is_some() {
                "joint"
            } else {
                "member"
            };
            let mut row = json!({
                "member":member.id, "endpoint":endpoint, "host":host,
                "host_kind":host_kind, "offset_mm":anchor.offset_mm,
                "position_mm":if endpoint == "start" {positions[&member.id].0} else {positions[&member.id].1}
            });
            if let Some(fraction) = anchor.fraction {
                row["fraction"] = json!(fraction);
                attachments.insert((member.id.clone(), host.clone()));
            }
            anchors.push(row);
            if let Some(joint) = &anchor.joint {
                by_joint
                    .entry(joint.clone())
                    .or_default()
                    .insert(member.id.clone());
            }
        }
    }
    anchors.sort_by_key(|row| {
        (
            row["member"].as_str().unwrap_or("").to_string(),
            row["endpoint"].as_str().unwrap_or("").to_string(),
        )
    });
    let mut connections = Vec::new();
    let mut declared_joints = Vec::new();
    for joint in &parsed.joints {
        let attached: Vec<String> = by_joint
            .get(&joint.id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        declared_joints.push(json!({
            "id":joint.id, "type":joint_types[&joint.id], "members":attached,
            "basis":"declared_joint", "position_mm":joints[&joint.id],
            "contact":contacts.get(&joint.id).cloned().unwrap_or(Value::Null)
        }));
        for index in 0..attached.len() {
            for other in &attached[index + 1..] {
                connections.push(json!({"a":attached[index], "b":other,
                    "basis":format!("declared_joint:{}", joint.id)}));
            }
        }
    }
    declared_joints.sort_by_key(|row| row["id"].as_str().unwrap_or("").to_string());
    // A declared attachment of one member to another member's axis, nothing inferred.
    for (member, host) in &attachments {
        let (a, b) = if member < host {
            (member, host)
        } else {
            (host, member)
        };
        connections.push(json!({"a":a, "b":b, "basis":"declared_member_attachment"}));
    }
    connections.sort_by_key(|row| {
        (
            row["a"].as_str().unwrap_or("").to_string(),
            row["b"].as_str().unwrap_or("").to_string(),
            row["basis"].as_str().unwrap_or("").to_string(),
        )
    });
    let mut members = Vec::new();
    for member in &parsed.members {
        members.push(json!({
            "id":member.id, "cad_body":Value::Null, "kind":"declared_member",
            "basis":"declared_member", "sources":[{"graph":"general_graph", "id":member.id,
                "basis":"declared_member"}],
            "start_mm":positions[&member.id].0, "end_mm":positions[&member.id].1,
            "diameter_mm":member.diameter_mm, "wall_mm":member.wall_mm
        }));
    }
    members.sort_by_key(|row| row["id"].as_str().unwrap_or("").to_string());
    let mut adjacency: HashMap<String, BTreeSet<String>> = HashMap::new();
    for edge in &connections {
        let a = edge["a"].as_str().unwrap();
        let b = edge["b"].as_str().unwrap();
        adjacency.entry(a.into()).or_default().insert(b.into());
        adjacency.entry(b.into()).or_default().insert(a.into());
    }
    let mut todo: BTreeSet<String> = parsed.members.iter().map(|row| row.id.clone()).collect();
    let mut components = Vec::new();
    while let Some(first) = todo.iter().next().cloned() {
        todo.remove(&first);
        let mut stack = vec![first];
        let mut component = BTreeSet::new();
        while let Some(node) = stack.pop() {
            component.insert(node.clone());
            if let Some(other) = adjacency.get(&node) {
                for value in other {
                    if todo.remove(value) {
                        stack.push(value.clone());
                    }
                }
            }
        }
        components.push(component.into_iter().collect::<Vec<_>>());
    }
    let status = if components.len() == 1 {
        "nominal_connected"
    } else {
        "nominal_disconnected"
    };
    Ok(json!({
        "schema_version":1, "topology":"graph", "members":members,
        "connections":connections, "anchors":anchors, "declared_joints":declared_joints,
        "datums":parsed.datums.iter().map(|row| json!({"id":row.id, "origin_mm":row.origin_mm,
            "x_axis":row.x_axis, "z_axis":row.z_axis})).collect::<Vec<_>>(),
        "abstract_datums":[], "shared_cad_bodies":[], "non_material_proxies":[],
        "paths":[], "components":components, "status":status,
        "scope":"Declared nominal graph only. Datums are coordinate references and joints are declared meeting points. A coaxial_butt joint records matching annular end faces as nominal geometry; no weld, fusion, contact pressure, fabrication or strength is certified."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member_graph() -> Value {
        json!({"graph_version":1, "kind":"graph", "name":"Member anchors",
            "datums":[{"id":"origin"}],
            "members":[
                {"id":"host", "start":{"datum":"origin"},
                 "end":{"datum":"origin", "offset_mm":[400., 0., 0.]},
                 "diameter_mm":30., "wall_mm":1.},
                {"id":"branch", "start":{"member":"host", "fraction":0.25},
                 "end":{"datum":"origin", "offset_mm":[100., 0., 300.]},
                 "diameter_mm":20., "wall_mm":1.}]})
    }

    #[test]
    fn member_anchor_resolves_on_the_host_axis_without_splitting_it() {
        let report = connectivity(&member_graph()).unwrap();
        assert_eq!(report["members"].as_array().unwrap().len(), 2);
        let branch = report["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "branch")
            .unwrap();
        assert_eq!(branch["start_mm"], json!([100., 0., 0.]));
        assert_eq!(
            report["connections"][0]["basis"],
            "declared_member_attachment"
        );
        assert_eq!(report["status"], "nominal_connected");
    }

    #[test]
    fn member_anchor_rejects_cycles_missing_hosts_and_bad_fractions() {
        let mut cycle = member_graph();
        cycle["members"][0]["end"] = json!({"member":"branch", "fraction":0.5});
        assert!(connectivity(&cycle).unwrap_err().message.contains("cycle"));
        let mut missing = member_graph();
        missing["members"][1]["start"]["member"] = json!("ghost");
        assert!(connectivity(&missing)
            .unwrap_err()
            .message
            .contains("missing member"));
        let mut range = member_graph();
        range["members"][1]["start"]["fraction"] = json!(1.5);
        assert!(connectivity(&range)
            .unwrap_err()
            .message
            .contains("from 0 to 1"));
        let mut bare = member_graph();
        bare["members"][1]["start"] = json!({"datum":"origin", "fraction":0.5});
        assert!(connectivity(&bare)
            .unwrap_err()
            .message
            .contains("only on a member"));
    }

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../examples/general-graph-study.json")).unwrap()
    }

    #[test]
    fn graph_report_has_separate_datums_and_members() {
        let report = connectivity(&fixture()).unwrap();
        assert_eq!(report["topology"], "graph");
        assert_eq!(report["status"], "nominal_connected");
        assert_eq!(report["members"].as_array().unwrap().len(), 6);
        assert_eq!(report["datums"].as_array().unwrap().len(), 3);
        assert!(report["members"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["cad_body"].is_null()));
    }

    #[test]
    fn graph_rejects_duplicate_ids_and_overflow() {
        let mut duplicate = fixture();
        duplicate["members"][0]["id"] = json!("bb");
        assert!(connectivity(&duplicate).is_err());
        let mut overflow = fixture();
        overflow["datums"][0]["origin_mm"] = json!([1e308, 0, 0]);
        overflow["members"][0]["start"]["offset_mm"] = json!([1e308, 0, 0]);
        assert!(connectivity(&overflow).is_err());
    }

    #[test]
    fn coaxial_joint_reports_contact_and_rejects_mismatch() {
        let mut coaxial: Value = serde_json::from_str(include_str!(
            "../../../examples/general-graph-coaxial-joint-study.json"
        ))
        .unwrap();
        let report = connectivity(&coaxial).unwrap();
        let splice = report["declared_joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "splice")
            .unwrap();
        assert_eq!(splice["type"], "coaxial_butt");
        assert_eq!(splice["contact"]["kind"], "annular_butt");
        assert_eq!(splice["contact"]["outer_diameter_mm"].as_f64(), Some(40.0));
        coaxial["members"][1]["diameter_mm"] = json!(42);
        assert!(connectivity(&coaxial).is_err());
    }
}
