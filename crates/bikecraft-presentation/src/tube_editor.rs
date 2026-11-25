//! Drawing commands operate on a copy and commit through the ordinary geometry solver.
use super::{project, solve_drawing, FrameSpec};
use bikecraft_core::{
    assembly, extra_host_envelope, ground::GroundPose, CoreError, CoreResult, Resources,
};
use serde_json::{json, Value};

fn rows<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value[key].as_array().into_iter().flatten()
}

pub(super) fn guides(spec: &FrameSpec, local: &Value, geometry: &Value, view: &str) -> Value {
    if view == "cockpit" || spec.front_cargo.is_some() {
        return json!({});
    }
    let pose = super::stay_plane::family(view)
        .map(|family| super::stay_plane::pose(local, family))
        .unwrap_or_else(|| GroundPose::for_geometry(local));
    let xy = |p| project(pose.place(p), view == "side");
    let mut hosts = json!({});
    for host in [
        "top_tube",
        "down_tube",
        "seat_tube",
        "bb_shell",
        "head_tube",
        "rear_chain_left",
        "rear_chain_drive",
        "rear_seat_left",
        "rear_seat_drive",
    ]
    .into_iter()
    .chain(rows(local, "extra_tubes").filter_map(|tube| tube["id"].as_str()))
    {
        if let Some((start, end, _)) = extra_host_envelope(spec, local, host) {
            hosts[host] = json!([xy(start), xy(end)]);
        }
    }
    let mut nodes = json!({});
    for (id, tube, fraction) in [
        ("head", "head_tube", 1.),
        ("head_bottom", "head_tube", 0.),
        ("bb", "bb_shell", 0.5),
        ("bb:drive", "bb_shell", 0.),
        ("bb:left", "bb_shell", 1.),
        ("seat_top", "seat_tube", 1.),
        ("top_head_joint", "top_tube", 1.),
        ("down_head_joint", "down_tube", 1.),
        ("top_seat_joint", "top_tube", 0.),
    ] {
        if !hosts[tube].is_null() {
            nodes[id] = json!({"tube":tube,"fraction":fraction});
        }
    }
    let topology = &geometry["topology"];
    for joint in rows(topology, "joints") {
        let id = format!("joint:{}", joint["id"].as_str().unwrap());
        let hosted = joint["host"]["tube"]
            .as_str()
            .is_some_and(|host| !hosts[host].is_null());
        let incident = rows(topology, "extra_tubes").any(|t| {
            t["material"].is_null() && ["start", "end"].iter().any(|e| t[e]["tube"] == id)
        });
        if hosted || incident {
            nodes[&id] = json!({"tube":id,"fraction":0.});
        }
    }
    for tube in rows(topology, "extra_tubes") {
        for (end, fraction) in [("start", 0.), ("end", 1.)] {
            let id = tube["id"].as_str().unwrap();
            let node = format!("extra:{id}:{end}");
            // Bind to the incident tube end so the connection follows subsequent edits.
            nodes[node] = json!({"tube":id,"fraction":fraction});
        }
    }
    for (role, _) in local["rear_triangle"]["stays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let host = format!("rear_{role}");
        if !hosts[&host].is_null() {
            for (end, fraction) in [("start", 0.), ("end", 1.)] {
                nodes[format!("stay:{role}:{end}")] = json!({"tube":host,"fraction":fraction});
            }
        }
    }
    json!({"hosts":hosts,"nodes":nodes})
}

fn dependencies(doc: &Value, host: &str) -> Vec<String> {
    fn scan(value: &Value, path: &str, host: &str, out: &mut Vec<String>) {
        if let Some(object) = value.as_object() {
            if value["tube"] == host {
                out.push(path.into());
            }
            for (key, child) in object {
                scan(child, &format!("{path}/{key}"), host, out);
            }
        } else if let Some(list) = value.as_array() {
            for (i, child) in list.iter().enumerate() {
                let id = child["id"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| i.to_string());
                scan(child, &format!("{path}/{id}"), host, out);
            }
        }
    }
    let frame = doc.get("frame").unwrap_or(doc);
    let g = &frame["geometry"];
    let mut found = vec![];
    for key in ["topology", "rear_triangle"] {
        scan(&g[key], key, host, &mut found);
    }
    for key in ["cables", "accessories", "pump", "rack", "cargo"] {
        scan(&doc[key], key, host, &mut found);
    }
    for (member, support) in [
        ("top_tube", "seat_tube"),
        ("top_tube", "head_tube"),
        ("down_tube", "bb_shell"),
        ("down_tube", "head_tube"),
        ("seat_tube", "bb_shell"),
    ] {
        if host == support && g["topology"][format!("omit_{member}")] != true {
            found.push(member.into());
        }
    }
    for family in ["seat", "chain"] {
        let support = if family == "seat" {
            "seat_tube"
        } else {
            "bb_shell"
        };
        if host != support {
            continue;
        }
        for side in ["left", "drive"] {
            let stay = format!("{family}_{side}");
            if g["rear_triangle"]["stays"][&stay]["start_host"].is_null() {
                found.push(format!("rear_triangle/{stay}"));
            }
        }
    }
    if matches!(host, "down_tube" | "top_tube")
        && doc["cargo"]["frame_bag"].is_object()
        && !doc["cargo"]["frame_bag"]["outline_mm"].is_array()
    {
        found.push("cargo/frame_bag".into());
    }
    found
}

pub(super) fn removal(doc: &Value, member: &str) -> Value {
    let g = &doc.get("frame").unwrap_or(doc)["geometry"];
    let host = member.strip_prefix("extra_tube_").unwrap_or(member);
    let extra = rows(&g["topology"], "extra_tubes").find(|t| t["id"] == host);
    let generated = g["longtail"].is_object() && host.starts_with("longtail-");
    let support = if host.starts_with("chainstay_") || host.starts_with("seatstay_") {
        format!("rear_{}", host.replace("stay_", "_"))
    } else {
        host.into()
    };
    let deps = dependencies(doc, &support);
    let structural = extra.is_none()
        || generated
        || !deps.is_empty()
        || (g["topology"]["omit_top_tube"] == true
            && extra.is_some_and(|t| t["material"].is_null()));
    let required = generated || (extra.is_none() && !matches!(member, "top_tube" | "down_tube"));
    json!({"structural":structural,"required":required,"dependencies":deps})
}

pub fn change(input: &Value, res: &Resources) -> CoreResult<Value> {
    let base = solve_drawing(&input["document"], res)?;
    let view = input["view"].as_str().unwrap_or("side");
    if base.spec.front_cargo.is_some() || view == "cockpit" {
        return Err(CoreError::geometry("No frame CAD editing in this view"));
    }
    let frame = base.doc.get("frame").unwrap_or(&base.doc);
    let mut topology = frame["geometry"]
        .get("topology")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({"omit_top_tube":false,"extra_tubes":[]}));
    let members = topology["extra_tubes"]
        .as_array_mut()
        .ok_or_else(|| CoreError::validation("Missing topology members"))?;
    match input["action"].as_str() {
        Some("add") => {
            let mut id = 1;
            while members
                .iter()
                .any(|tube| tube["id"] == format!("tube-{id}"))
            {
                id += 1;
            }
            let rear = ["start", "end"].iter().any(|end| {
                input[end]["tube"]
                    .as_str()
                    .is_some_and(|h| h.starts_with("rear_") || h.starts_with("longtail-"))
            });
            members.push(json!({"id":format!("tube-{id}"),"start":input["start"],"end":input["end"],
                "diameter_mm":if rear {12.} else {16.},"wall_mm":if rear {0.8} else {0.9},"material":"steel"}));
        }
        Some("remove") => {
            let member = input["member"]
                .as_str()
                .ok_or_else(|| CoreError::validation("Missing member ID"))?;
            let info = removal(&base.doc, member);
            if info["structural"] == true && input["confirmed"] != true {
                return Err(CoreError::geometry("Confirm structural tube removal"));
            }
            if info["required"] == true {
                return Err(CoreError::geometry(
                    "This frame requires the selected member",
                ));
            }
            if info["dependencies"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
            {
                return Err(CoreError::geometry(format!(
                    "Dependent members: {}",
                    info["dependencies"]
                )));
            }
            if let Some(id) = member.strip_prefix("extra_tube_") {
                let index = members
                    .iter()
                    .position(|t| t["id"] == id)
                    .ok_or_else(|| CoreError::validation("Unknown member"))?;
                members.remove(index);
            } else {
                topology[format!("omit_{member}")] = json!(true);
            }
        }
        _ => return Err(CoreError::validation("Unknown tube command")),
    }
    let updated = assembly::apply_geometry(
        &base.doc,
        &json!({"changes":{"topology":topology},"mode":frame["constraints"]["mode"],"values":input["values"]}),
        res,
    )?;
    super::preview_switchable(&updated, view, res)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resources() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }
    fn edit(doc: &Value, mut command: Value, r: &Resources) -> CoreResult<Value> {
        let preview = super::super::preview(doc, "side", r)?;
        command["document"] = preview["document"].clone();
        command["values"] = json!({"reach":preview["controls"]["reach"],"stack":preview["controls"]["stack"],
            "bb_drop":preview["controls"]["bb_drop"],"chainstay":preview["controls"]["chainstay"]});
        change(&command, r)
    }
    fn anchor(tube: &str, fraction: f64) -> Value {
        json!({"tube":tube,"fraction":fraction})
    }
    #[test]
    fn fitted_stations_nodes_and_shared_joints() {
        let r = resources();
        let doc = json!({"name":"Test","seat_bend_offset":0.,"chainstay_layout":"tubular"});
        let cmd =
            json!({"action":"add","start":anchor("top_tube",0.45),"end":anchor("down_tube",0.55)});
        let out = edit(&doc, cmd.clone(), &r).unwrap();
        let member = "extra_tube_tube-1";
        assert_eq!(
            out["editable_parts"][member]["nodes"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let stock = &out["tube_details"][member]["fabrication"];
        assert_eq!(stock["cuts"].as_array().unwrap().len(), 2);
        assert!(stock["finished"]["axial_envelope_mm"].as_f64().unwrap() > 1.);
        assert!(stock["estimated_mass_g"].as_f64().unwrap() > 0.);
        let saved = out["document"].clone();
        let removed = edit(&saved, json!({"action":"remove","member":member}), &r).unwrap();
        assert!(removed["tube_details"][member].is_null());
        // Undo/redo replay saved snapshots through the normal project loader.
        assert_eq!(
            super::super::preview(&saved, "side", &r).unwrap()["tube_details"][member],
            out["tube_details"][member]
        );
        let named = json!({"name":"Hosted","topology":{"joints":[{"id":"lug","host":anchor("down_tube",0.55)}],"extra_tubes":[]}});
        let result = edit(
            &named,
            json!({"action":"add","start":anchor("top_tube",0.45),"end":anchor("joint:lug",0.)}),
            &r,
        )
        .unwrap();
        assert!(result["editable_parts"][member]["nodes"]
            .as_array()
            .unwrap()
            .contains(&json!("joint:lug")));
        // The named head junction follows the end of the top tube and uses the head's mating surface.
        assert!(edit(
            &doc,
            json!({"action":"add","start":anchor("top_tube",1.),"end":anchor("seat_tube",0.4)}),
            &r
        )
        .is_ok());
        for end in [
            anchor("top_tube", 0.8),
            anchor("missing", 0.5),
            anchor("rear_axle", 0.5),
            anchor("down_tube", -0.1),
        ] {
            assert!(edit(
                &doc,
                json!({"action":"add","start":cmd["start"],"end":end}),
                &r
            )
            .is_err());
        }
        let mut locked = saved.clone();
        locked["constraints"]["frame_locked"] = json!(true);
        assert!(edit(&locked, json!({"action":"remove","member":member}), &r).is_err());
    }
    #[test]
    fn structural_confirmation_and_dependents() {
        let r = resources();
        let doc = json!({"name":"Structural"});
        let remove = json!({"action":"remove","member":"top_tube"});
        assert!(edit(&doc, remove.clone(), &r).is_err());
        let mut confirmed = remove;
        confirmed["confirmed"] = json!(true);
        assert!(
            edit(&doc, confirmed.clone(), &r).unwrap()["effective_geometry"]["topology"]
                ["omit_top_tube"]
                == true
        );
        let with = edit(
            &doc,
            json!({"action":"add","start":anchor("top_tube",0.45),"end":anchor("down_tube",0.55)}),
            &r,
        )
        .unwrap();
        assert!(edit(&with["document"], confirmed, &r)
            .unwrap_err()
            .message
            .contains("tube-1"));
        assert!(edit(
            &doc,
            json!({"action":"remove","member":"head_tube","confirmed":true}),
            &r
        )
        .is_err());
    }
}
