//! A direct port of topology-presets.js and frame-topology.js's draft rules.
use super::construction::{bounded, frame};
use crate::i18n::I18n;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HOSTS: [&str; 10] = [
    "seat_tube",
    "down_tube",
    "head_tube",
    "top_tube",
    "rear_axle",
    "bb_shell",
    "rear_chain_left",
    "rear_chain_drive",
    "rear_seat_left",
    "rear_seat_drive",
];
pub const REFERENCES: [&str; 5] = ["bb", "head_bottom", "head_top", "seat_top", "rear_axle"];
pub const PRESETS: [(&str, &str); 4] =
    [("diamond", "diamond"), ("step-through", "stepThrough"), ("mixte", "mixte"), ("branched", "branched")];

pub fn extra_count(tr: &I18n, count: usize) -> String {
    let singular = count == 1 || (tr.language() == "fr" && count == 0);
    tr.f(if singular { "topology.extra.one" } else { "topology.extra.other" }, &[("count", &count.to_string())])
}

pub fn reference_label(id: &str, tr: &I18n) -> String {
    tr.t(match id {
        "bb" => "shop.pointLabels.bb_center",
        "head_bottom" => "shop.pointLabels.head_lower",
        "head_top" => "shop.pointLabels.head_upper",
        "seat_top" => "shop.pointLabels.seat_top",
        "rear_axle" => "shop.pointLabels.rear_axle",
        _ => return id.into(),
    })
}

pub fn preset(id: &str) -> Value {
    match id {
        "diamond" => Value::Null,
        "step-through" => json!({"omit_top_tube":true}),
        "mixte" => json!({"omit_top_tube":true,"extra_tubes":[
            {"id":"longherone-destro","start":{"tube":"head_tube","fraction":0.45},"end":{"tube":"rear_axle","fraction":0},"diameter_mm":16,"wall_mm":0.8},
            {"id":"longherone-sinistro","start":{"tube":"head_tube","fraction":0.45},"end":{"tube":"rear_axle","fraction":1},"diameter_mm":16,"wall_mm":0.8}]}),
        "branched" => json!({"omit_top_tube":true,"omit_down_tube":true,"extra_tubes":[
            {"id":"montante-ramo","start":{"tube":"bb_shell","fraction":0.5},"end":{"tube":"trave-principale","fraction":0.45},"diameter_mm":25.4,"wall_mm":1},
            {"id":"trave-principale","start":{"tube":"seat_tube","fraction":0.7},"end":{"tube":"head_tube","fraction":0.8},"diameter_mm":31.8,"wall_mm":1}]}),
        _ => Value::Null,
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Blockers are shown together, in Studio's order. Base blockers take precedence.
pub fn blockers(document: &Value, id: &str, tr: &I18n) -> Vec<String> {
    let f = frame(document);
    let g = f.get("geometry").unwrap_or(f);
    let unsupported = !document.is_object()
        || document.get("kind").and_then(Value::as_str).is_some_and(|kind| !["frame", "assembly"].contains(&kind))
        || document.get("graph_version").is_some()
        || g.get("reach").is_none()
        || g.get("stack").is_none()
        || (document.get("assembly_version").is_some() && !document["frame"]["geometry"].is_object());
    let text = |reason: &str| tr.t(&format!("topology.preset.error.{reason}"));
    if unsupported {
        return vec![text("unsupportedDocument")];
    }
    let constraints = f.get("constraints").or_else(|| document.get("constraints")).unwrap_or(&Value::Null);
    let mut reasons = Vec::new();
    if constraints["frame_locked"] == true {
        reasons.push(text("frameLocked"));
    }
    if g["topology"]["omit_seat_tube"] == true {
        reasons.push(text("seatTubeLess"));
    }
    if g["rear_triangle"]["stays"]
        .as_object()
        .is_some_and(|stays| stays.values().any(|stay| !stay["start_host"].is_null()))
    {
        reasons.push(text("rearStayHost"));
    }
    if !reasons.is_empty() || id == "diamond" {
        return reasons;
    }
    let omitted = |tube: &str| tube == "top_tube" || (id == "branched" && tube == "down_tube");
    let get = |key: &str| document.get(key).or_else(|| f.get(key)).unwrap_or(&Value::Null);
    let tube_reason = |reason: &str, tube: &str| {
        tr.f(&format!("topology.preset.error.{reason}"), &[("tube", &tr.t(&format!("tube.role.{tube}")))])
    };
    if let Some(mount) =
        list(get("accessories")).iter().find(|mount| omitted(mount["tube"].as_str().unwrap_or("down_tube")))
    {
        reasons.push(tube_reason("accessoryHost", mount["tube"].as_str().unwrap_or("down_tube")));
    }
    let bag = &get("cargo")["frame_bag"];
    if bag.is_object() && bag["outline_mm"].is_null() {
        reasons.push(text("frameBagOutline"));
    }
    if let Some(mark) = list(&get("appearance")["marks"]).iter().find(|mark| mark["tube"].as_str().is_some_and(omitted))
    {
        reasons.push(tube_reason("appearanceMark", mark["tube"].as_str().unwrap()));
    }
    let pump = get("pump");
    if pump.is_object() && omitted(pump["tube"].as_str().unwrap_or("top_tube")) {
        reasons.push(tube_reason("pumpHost", pump["tube"].as_str().unwrap_or("top_tube")));
    }
    if let Some(guide) =
        list(&get("cables")["guides"]).iter().find(|guide| omitted(guide["tube"].as_str().unwrap_or("down_tube")))
    {
        reasons.push(tube_reason("cableGuideHost", guide["tube"].as_str().unwrap_or("down_tube")));
    }
    for tube in ["top_tube", "down_tube"] {
        if omitted(tube) && g["tube_overrides"].get(tube).is_some() {
            reasons.push(tube_reason("customTube", tube));
            break;
        }
    }
    reasons
}

/// Schema defaults do not make a different preset (topology-preset-ui.js).
pub fn same(a: &Value, b: &Value) -> bool {
    fn canonical(value: &Value) -> Value {
        match value {
            Value::Number(number) => number.as_f64().map_or_else(|| value.clone(), |number| json!(number)),
            Value::Object(object) => Value::Object(
                object
                    .iter()
                    .filter(|(_, v)| {
                        !v.is_null() && **v != Value::Bool(false) && !v.as_array().is_some_and(Vec::is_empty)
                    })
                    .map(|(k, v)| (k.clone(), canonical(v)))
                    .collect(),
            ),
            Value::Array(array) => Value::Array(array.iter().map(canonical).collect()),
            _ => value.clone(),
        }
    }
    let empty = json!({});
    canonical(if a.is_null() { &empty } else { a }) == canonical(if b.is_null() { &empty } else { b })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Anchor {
    pub tube: String,
    pub fraction: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extra {
    pub id: String,
    pub start: Anchor,
    pub end: Anchor,
    pub diameter_mm: f64,
    pub wall_mm: f64,
}
#[derive(Clone, Debug)]
pub struct Joint {
    pub id: String,
    pub reference: String,
    pub position: [f64; 3],
    pub fraction: f64,
}
#[derive(Clone, Default, Debug)]
pub struct Draft {
    pub omit_top: bool,
    pub omit_down: bool,
    pub tubes: Vec<Extra>,
    pub joints: Vec<Joint>,
}

impl Draft {
    pub fn read(value: &Value) -> Self {
        Self {
            omit_top: value["omit_top_tube"] == true,
            omit_down: value["omit_down_tube"] == true,
            tubes: list(&value["extra_tubes"])
                .iter()
                .filter_map(|tube| serde_json::from_value(tube.clone()).ok())
                .collect(),
            joints: list(&value["joints"])
                .iter()
                .map(|joint| Joint {
                    id: joint["id"].as_str().unwrap_or_default().into(),
                    reference: joint["host"]["tube"]
                        .as_str()
                        .map(|tube| format!("member:{tube}"))
                        .unwrap_or_else(|| joint["reference"].as_str().unwrap_or("bb").into()),
                    position: [0, 1, 2].map(|i| joint["position_mm"][i].as_f64().unwrap_or(0.0)),
                    fraction: joint["host"]["fraction"].as_f64().unwrap_or(0.5),
                })
                .collect(),
        }
    }
    pub fn add_tube(&mut self) {
        if self.tubes.len() >= 8 {
            return;
        }
        let mut index = 1;
        while self
            .tubes
            .iter()
            .any(|tube| [&tube.id, &tube.start.tube, &tube.end.tube].contains(&&format!("aggiuntivo-{index}")))
        {
            index += 1;
        }
        self.tubes.push(Extra {
            id: format!("aggiuntivo-{index}"),
            start: Anchor { tube: "seat_tube".into(), fraction: 0.48 },
            end: Anchor { tube: if self.omit_down { "head_tube" } else { "down_tube" }.into(), fraction: 0.72 },
            diameter_mm: 28.6,
            wall_mm: 1.0,
        });
    }
    pub fn add_joint(&mut self) {
        if self.joints.len() >= 8 {
            return;
        }
        let mut index = 1;
        while self.joints.iter().any(|joint| joint.id == format!("nodo-{index}")) {
            index += 1;
        }
        self.joints.push(Joint {
            id: format!("nodo-{index}"),
            reference: "bb".into(),
            position: [0.0; 3],
            fraction: 0.5,
        });
    }
    pub fn host_available(&self, host: &str, spec: &Value) -> bool {
        if (host == "top_tube" && self.omit_top) || (host == "down_tube" && self.omit_down) {
            return false;
        }
        if let Some(rear) = host.strip_prefix("rear_").filter(|_| host != "rear_axle" && HOSTS.contains(&host)) {
            return !spec["rear_triangle"]["stays"][rear].is_null();
        }
        HOSTS.contains(&host)
            || self.tubes.iter().any(|tube| tube.id == host)
            || host.strip_prefix("joint:").is_some_and(|id| self.joints.iter().any(|joint| joint.id == id))
    }
    pub fn value(&self, spec: &Value) -> Result<Value, &'static str> {
        for joint in &self.joints {
            if let Some(host) = joint.reference.strip_prefix("member:") {
                if !self.host_available(host, spec) {
                    return Err("topology.reassignHost");
                }
                if !bounded(joint.fraction, 0.0, 1.0) {
                    return Err("geometry.invalid");
                }
            } else if !REFERENCES.contains(&joint.reference.as_str()) {
                return Err("topology.reassignHost");
            } else if joint.position.iter().any(|v| !bounded(*v, -10000.0, 10000.0)) {
                return Err("geometry.invalid");
            }
        }
        for tube in &self.tubes {
            for anchor in [&tube.start, &tube.end] {
                if !self.host_available(&anchor.tube, spec) || anchor.tube == tube.id {
                    return Err(if HOSTS.contains(&anchor.tube.as_str()) {
                        "topology.invalidHosts"
                    } else {
                        "topology.reassignHost"
                    });
                }
                if !anchor.tube.starts_with("joint:") && !bounded(anchor.fraction, 0.0, 1.0) {
                    return Err("geometry.invalid");
                }
            }
            if tube.start.tube == tube.end.tube {
                return Err("topology.invalidHosts");
            }
            if !bounded(tube.diameter_mm, 6.0, 90.0) || !bounded(tube.wall_mm, 0.2, 5.0) {
                return Err("geometry.invalid");
            }
            if tube.wall_mm * 2.0 >= tube.diameter_mm {
                return Err("topology.invalidWall");
            }
        }
        if !self.omit_top && !self.omit_down && self.tubes.is_empty() && self.joints.is_empty() {
            return Ok(Value::Null);
        }
        let mut value = json!({"omit_top_tube":self.omit_top,"extra_tubes":self.tubes.iter().map(|tube| { let mut tube=serde_json::to_value(tube).unwrap(); for end in ["start","end"] {if tube[end]["tube"].as_str().is_some_and(|s| s.starts_with("joint:")) {tube[end]["fraction"]=json!(0);} } tube }).collect::<Vec<_>>()});
        if self.omit_down {
            value["omit_down_tube"] = json!(true);
        }
        if !self.joints.is_empty() {
            value["joints"] = json!(self
                .joints
                .iter()
                .map(|joint| {
                    if let Some(host) = joint.reference.strip_prefix("member:") {
                        json!({"id":joint.id,"host":{"tube":host,"fraction":joint.fraction}})
                    } else {
                        let mut item = json!({"id":joint.id,"position_mm":joint.position});
                        if joint.reference != "bb" {
                            item["reference"] = json!(joint.reference);
                        }
                        item
                    }
                })
                .collect::<Vec<_>>());
        }
        Ok(value)
    }
}
