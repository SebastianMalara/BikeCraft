//! Convert the straight, uniform round members of a solved frame to a nominal graph.
use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Value};

use crate::{
    dispatch, documents, general_graph,
    geometry::{add, dot, norm, scale, sub},
    interfaces::vector,
    CoreError, CoreResult, Resources,
};

type Point = [f64; 3];

const ORIGIN: &str = "frame-origin";
const TOLERANCE: f64 = 1e-6;
const STANDARD: [(&str, &str); 5] = [
    ("bb_shell", "bb-shell"),
    ("head_tube", "head-tube"),
    ("seat_tube", "seat-tube"),
    ("top_tube", "top-tube"),
    ("down_tube", "down-tube"),
];

struct Member<'a> {
    id: &'a str,
    source: String,
    ends: [Point; 2],
    diameter: f64,
    wall: f64,
}

fn refused(reasons: Vec<String>) -> CoreResult<()> {
    if reasons.is_empty() {
        return Ok(());
    }
    Err(CoreError::new(
        "frame_graph_refused",
        "/payload/document",
        format!(
            "Frame cannot be converted to a general graph: {}",
            reasons.join("; ")
        ),
    ))
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn present(value: &Value) -> bool {
    !value.is_null() && !value.as_object().is_some_and(serde_json::Map::is_empty)
}

fn check_frame(geometry: &Value) -> CoreResult<()> {
    let rules = [
        (present(&geometry["rear_triangle"]), "a declared rear_triangle has dropout plates, flanges and arcs that are not graph members"),
        (present(&geometry["seat_sleeve"]) || present(&geometry["seat_sleeve_lower"]), "seat sleeves are not graph members"),
        (present(&geometry["tube_overrides"]), "custom tube overrides have profiles a uniform graph member cannot carry"),
        (geometry["head_upper_od"].as_f64().is_some() && geometry["head_upper_od"].as_f64() != geometry["head_od"].as_f64(), "a tapered head tube cannot be a uniform tube"),
        (geometry["chainstay_layout"] != "tubular", "only tubular chainstay layouts are supported"),
        (!array(&geometry["topology"]["joints"]).is_empty(), "nominal topology joints are not converted"),
    ];
    refused(
        rules
            .into_iter()
            .filter(|(applies, _)| *applies)
            .map(|(_, reason)| reason.into())
            .collect(),
    )
}

fn lerp(start: Point, end: Point, fraction: f64) -> Point {
    add(start, scale(sub(end, start), fraction))
}

fn fraction_on([start, end]: [Point; 2], point: Point) -> Option<f64> {
    let axis = sub(end, start);
    let fraction = dot(sub(point, start), axis) / dot(axis, axis);
    ((-1e-9..=1. + 1e-9).contains(&fraction)
        && norm(sub(point, lerp(start, end, fraction))) <= TOLERANCE)
        .then_some(fraction)
}

fn number(value: &Value) -> CoreResult<f64> {
    value
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Expected a resolved tube dimension"))
}

fn members<'a>(
    geometry: &Value,
    resolved: &'a Value,
    seatless: bool,
) -> CoreResult<Vec<Member<'a>>> {
    let points = &resolved["points"];
    let [x, _, z] = vector(&points["bb"])?;
    let half_bb = number(&geometry["bb_width"])? / 2.;
    let bb_od = number(&geometry["bb_od"])?;
    let bb_wall = match geometry["bb_bore"].as_f64() {
        Some(bore) => (bb_od - bore) / 2.,
        None => number(&resolved["study_proxies"]["bb_default_wall"])?,
    };
    let head_od = number(&geometry["head_od"])?;
    let mut members = vec![
        Member {
            id: "bb-shell",
            source: "bb_shell".into(),
            ends: [[x, -half_bb, z], [x, half_bb, z]],
            diameter: bb_od,
            wall: bb_wall,
        },
        Member {
            id: "head-tube",
            source: "head_tube".into(),
            ends: [
                vector(&points["head_bottom"])?,
                vector(&points["head_top"])?,
            ],
            diameter: head_od,
            wall: (head_od - number(&geometry["head_id"])?) / 2.,
        },
    ];
    let mut reasons = Vec::new();
    if !seatless {
        let curve = &resolved["seat_curve"];
        let ends = [vector(&curve["points"][0])?, vector(&curve["points"][2])?];
        if !curve["radius"].is_null() || fraction_on(ends, vector(&curve["points"][1])?).is_none() {
            reasons.push("a bent seat tube is not a straight graph member".into());
        } else {
            members.push(Member {
                id: "seat-tube",
                source: "seat_tube".into(),
                ends,
                diameter: number(&geometry["seat_od"])?,
                wall: number(&geometry["seat_wall"])?,
            });
        }
    }
    for (role, id) in &STANDARD[3..] {
        let tube = &resolved["tubes"][role];
        if tube.is_null() {
            continue;
        }
        let mut walls = array(&tube["profile"]).iter().map(|row| number(&row[1]));
        let first = walls
            .next()
            .ok_or_else(|| CoreError::geometry("Resolved tube lacks a wall profile"))??;
        let (min, max) = walls.try_fold((first, first), |(min, max), value| {
            let value = value?;
            Ok::<_, CoreError>((min.min(value), max.max(value)))
        })?;
        if max - min > 1e-9 {
            reasons.push(format!(
                "{role} is a butted catalog tube (walls {min}-{max} mm), not a uniform wall"
            ));
        } else {
            members.push(Member {
                id,
                source: (*role).into(),
                ends: [vector(&tube["start"])?, vector(&tube["end"])?],
                diameter: number(&tube["stock"]["od"])?,
                wall: min,
            });
        }
    }
    for tube in array(&resolved["extra_tubes"]) {
        let id = tube["id"]
            .as_str()
            .ok_or_else(|| CoreError::geometry("Expected a resolved extra tube ID"))?;
        if members.iter().any(|member| member.id == id) {
            reasons.push(format!(
                "extra tube id {id} collides with a frame member id"
            ));
        }
        members.push(Member {
            id,
            source: format!("extra_tube:{id}"),
            ends: [vector(&tube["start"])?, vector(&tube["end"])?],
            diameter: number(&tube["diameter_mm"])?,
            wall: number(&tube["wall_mm"])?,
        });
    }
    refused(reasons)?;
    Ok(members)
}

fn graph_id(role: &str) -> &str {
    STANDARD
        .iter()
        .find_map(|&(key, id)| (key == role).then_some(id))
        .unwrap_or(role)
}

fn graph_members(geometry: &Value, members: &[Member<'_>]) -> CoreResult<Vec<Value>> {
    let by_id: HashMap<_, _> = members.iter().map(|member| (member.id, member)).collect();
    let declared: HashMap<_, _> = array(&geometry["topology"]["extra_tubes"])
        .iter()
        .filter_map(|tube| Some((tube["id"].as_str()?, tube)))
        .collect();
    let mut graph = Vec::new();
    let mut reasons = Vec::new();
    for member in members {
        let mut anchor = |index: usize, endpoint: &str| -> CoreResult<Value> {
            let point = member.ends[index];
            if let Some(tube) = declared.get(member.id) {
                let attachment = &tube[endpoint];
                let role = attachment["tube"]
                    .as_str()
                    .ok_or_else(|| CoreError::geometry("Expected a declared attachment host"))?;
                let host = graph_id(role);
                if host.starts_with("rear_")
                    || host.starts_with("joint:")
                    || !by_id.contains_key(host)
                {
                    reasons.push(format!("extra tube {} {endpoint} is attached to {role}, which the graph does not represent", member.id));
                    return Ok(Value::Null);
                }
                let fraction = number(&attachment["fraction"])?;
                let [start, end] = by_id[host].ends;
                if norm(sub(lerp(start, end, fraction), point)) > TOLERANCE {
                    reasons.push(format!(
                        "extra tube {} {endpoint} does not lie on {role} at {fraction}",
                        member.id
                    ));
                }
                return Ok(json!({"member":host, "fraction":fraction}));
            }
            let junction = match (member.id, endpoint) {
                ("seat-tube" | "down-tube", "start") => Some("bb-shell"),
                ("down-tube" | "top-tube", "end") => Some("head-tube"),
                ("top-tube", "start") => Some("seat-tube"),
                _ => None,
            };
            if let Some(host) = junction.and_then(|id| by_id.get(id)) {
                if let Some(fraction) = fraction_on(host.ends, point) {
                    return Ok(json!({"member":host.id, "fraction":fraction}));
                }
            }
            Ok(json!({"datum":ORIGIN,"offset_mm":point}))
        };
        graph.push(
            json!({"id":member.id,"start":anchor(0,"start")?,"end":anchor(1,"end")?,
            "diameter_mm":member.diameter,"wall_mm":member.wall}),
        );
    }
    refused(reasons)?;
    Ok(graph)
}

fn links<'a>(
    report: &'a Value,
    map: impl Fn(&'a str) -> Option<&'a str>,
) -> BTreeSet<[&'a str; 2]> {
    array(&report["connections"])
        .iter()
        .filter_map(|link| {
            let mut pair = [map(link["a"].as_str()?)?, map(link["b"].as_str()?)?];
            pair.sort_unstable();
            Some(pair)
        })
        .collect()
}

pub(crate) fn convert(document: &Value, resources: &Resources) -> CoreResult<Value> {
    if [
        "assembly_version",
        "study_document_version",
        "graph_version",
    ]
    .iter()
    .any(|field| document.get(field).is_some())
        || matches!(
            document["kind"].as_str(),
            Some("assembly" | "tandem" | "bakfiets" | "beam" | "power_unit" | "graph")
        )
    {
        refused(vec!["only a saved frame document is converted".into()])?;
    }
    let frame = documents::load_document(document)?;
    let geometry = &frame["geometry"];
    check_frame(geometry)?;
    let seatless = geometry["topology"]["omit_seat_tube"] == true;
    let operation = if seatless {
        "frame.connectivity_geometry"
    } else {
        "frame.solve"
    };
    let resolved = dispatch(operation, &json!({"document":frame}), resources)?;
    let members = members(geometry, &resolved, seatless)?;
    let graph = json!({
        "graph_version":1,"kind":"graph","name":geometry["name"],"joints":[],
        "datums":[{"id":ORIGIN,"origin_mm":[0.,0.,0.]}],"members":graph_members(geometry,&members)?,
    });
    let report = general_graph::connectivity(&graph).map_err(|error| {
        CoreError::new(
            "frame_graph_refused",
            "/payload/document",
            format!("The derived graph was rejected by the graph validator: {error}"),
        )
    })?;
    let by_id: HashMap<_, _> = members.iter().map(|member| (member.id, member)).collect();
    for row in array(&report["members"]) {
        let id = row["id"].as_str().unwrap_or_default();
        let original = by_id[id];
        if norm(sub(vector(&row["start_mm"])?, original.ends[0])) > TOLERANCE
            || norm(sub(vector(&row["end_mm"])?, original.ends[1])) > TOLERANCE
        {
            refused(vec![format!(
                "member {id} does not reproduce the frame geometry"
            )])?;
        }
    }
    let nominal = dispatch("frame.connectivity", &json!({"document":frame}), resources)?;
    let original = links(&nominal, |id| {
        let converted = id
            .strip_prefix("extra_tube_")
            .unwrap_or_else(|| graph_id(id));
        by_id.contains_key(converted).then_some(converted)
    });
    let derived = links(&report, Some);
    if original != derived {
        refused(vec![format!(
            "the derived links differ from the frame links: {:?}",
            original.symmetric_difference(&derived).collect::<Vec<_>>()
        )])?;
    }
    let represented: Vec<_> = members
        .iter()
        .map(|member| json!({"graph_id":member.id,"source":member.source}))
        .collect();
    let excluded: Vec<_> = ["chain_left","chain_drive","seat_left","seat_drive"].into_iter()
        .map(|id| json!({"id":id,"reason":"undeclared simplified rear-stay proxy, not a declared member"})).collect();
    let mut limitations = vec![
        "Nominal graph: no weld, joint shaping, contact, strength or fabrication is asserted.",
        "Members are straight circular tubes of uniform wall; the bottom bracket shell and head tube are reduced to their outer diameter and bore.",
        "Fork, wheels, rear triangle and every other assembly part are outside the converted subset.",
    ];
    if present(&geometry["member_materials"]) {
        limitations.push("The graph does not carry the frame's member material selections.");
    }
    Ok(json!({
        "graph":graph,
        "conversion":{"represented":represented,"excluded":excluded,"status":report["status"],"limitations":limitations}
    }))
}
