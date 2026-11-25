//! Compact display data from the same paths and trimmed stock used by the drawing.
use super::{p, FrameSpec};
use serde_json::{json, Value};

fn inclination(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let [x, y, z] = std::array::from_fn(|i| b[i] - a[i]);
    (x.hypot(y).hypot(z) > 1e-9).then(|| z.atan2(x.hypot(y)).to_degrees())
}

fn ends(points: &Value) -> Value {
    let Some(pts) = points.as_array().filter(|p| p.len() >= 2) else {
        return Value::Null;
    };
    let last = pts.len() - 1;
    json!([
        inclination(p(&pts[0]), p(&pts[1])),
        inclination(p(&pts[last - 1]), p(&pts[last]))
    ])
}

pub(super) fn details(spec: &FrameSpec, g: &Value) -> Value {
    let pts = &g["points"];
    let mut data = json!({});
    for (id, tube) in g["tubes"].as_object().into_iter().flatten() {
        data[id] = json!({"diameters":[tube["stock"]["od"]], "profile":tube["profile"],
            "angles":ends(&json!([tube["start"],tube["end"]]))});
    }
    data["seat_tube"] = json!({"diameters":[spec.seat_od],"wall":spec.seat_wall,
        "joint_inset_mm":spec.seat_joint_inset,"clamp_clearance_mm":g["seat_clamp"]["clearance_mm"],
        "angles":ends(&g["seat_curve"]["samples"]), "radius":g["seat_curve"]["radius"]});
    data["head_tube"] = json!({"diameters":spec.head_diameters(),"bore":spec.head_id,
        "angles":ends(&json!([pts["head_bottom"],pts["head_top"]]))});
    data["bb_shell"] = json!({"diameters":[spec.bb_od],"bore":spec.bb_bore,"angles":[0,0]});
    for (role, tube) in g["tubing"].as_object().into_iter().flatten() {
        data[role]["angles"] = ends(&tube["path"]["points"]);
    }
    for (role, path) in g["chainstay_paths"].as_object().into_iter().flatten() {
        let id = format!("chainstay_{}", role.to_lowercase());
        data[id] = json!({"angles":ends(&path["points"]), "radius":path["radius"],
            "diameters":[g["study_proxies"]["chainstay"]["od"]], "wall":g["study_proxies"]["chainstay"]["wall"]});
    }
    for (role, path) in g["study_proxies"]["seatstays"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let id = format!("seatstay_{}", role.to_lowercase());
        data[id] = json!({"angles":ends(&json!([path["start"],path["end"]])),"diameters":[path["od"]],"wall":path["wall"]});
    }
    for bucket in ["stays", "bridges"] {
        for (role, tube) in g["rear_triangle"][bucket].as_object().into_iter().flatten() {
            let id = if bucket == "stays" {
                role.replacen('_', "stay_", 1)
            } else {
                role.clone()
            };
            let sections = tube["sections"].as_array().unwrap();
            let angles: Vec<_> = [sections.first(), sections.last()]
                .into_iter()
                .flatten()
                .map(|s| inclination([0.; 3], p(&s["tangent"])))
                .collect();
            data[id] = json!({"angles":angles,"diameters":[tube["diameter_mm"],tube["normal_diameter_mm"]],
                "wall":tube["wall_mm"]});
        }
    }
    for tube in g["extra_tubes"].as_array().into_iter().flatten() {
        data[format!("extra_tube_{}", tube["id"].as_str().unwrap())] = json!({
            "diameters":[tube["diameter_mm"]],"wall":tube["wall_mm"],"angles":ends(&json!([tube["start"],tube["end"]]))});
        if !tube["material"].is_null() {
            let entry = &mut data[format!("extra_tube_{}", tube["id"].as_str().unwrap())];
            for field in ["material", "fabrication", "clearances", "member_clearances"] {
                if let Some(value) = tube.get(field) {
                    entry[field] = value.clone();
                }
            }
        }
    }
    data
}
