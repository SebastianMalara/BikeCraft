//! Portable beam documents, nominal connectivity and SolidCraft plans.
use crate::{
    assembly, connectivity, documents,
    geometry::{cross, sub, unit},
    interfaces::{vector, Vector},
    models::{frame_spec, FrameSpec},
    rear_triangle::{resolve_dropouts, Dropouts},
    solidcraft_plan::{command, fixed_dropout, revolve_profile, round_tube},
    topology::{valid_member_id, FrameTopology},
    CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};

const KIND: &str = "beam";
const BEAM: &str = "explicit-tube-graph-v1";
const REAR_BEAM: &str = "explicit-tube-graph-rear-v1";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Study {
    study_document_version: u32,
    kind: String,
    cad_profile: String,
    reference_assembly: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    rear_support: Option<RearSupport>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RearSupport {
    dropouts: Plates,
    axle_diameter_mm: f64,
    axle_length_mm: f64,
    connections: Vec<Connection>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Plates {
    left_reference_y_mm: f64,
    drive_reference_y_mm: f64,
    plate_length_mm: f64,
    plate_height_mm: f64,
    plate_thickness_mm: f64,
    hole_diameter_mm: f64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    member: String,
    endpoint: Endpoint,
    side: Side,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Endpoint {
    Start,
    End,
}

impl Endpoint {
    fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Side {
    Left,
    Drive,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Drive => "drive",
        }
    }
}

// Studio gives schema failures one message and surfaces beam-specific errors verbatim.
fn invalid_input() -> CoreError {
    CoreError::new(
        "studio_invalid_input",
        "/payload",
        "Check the selected file and input values, then retry.",
    )
}

impl RearSupport {
    fn validate(&self) -> CoreResult<()> {
        let d = &self.dropouts;
        let open = |x: f64, lo: f64, hi: f64| x > lo && x < hi;
        if !open(d.left_reference_y_mm, 0., 200.)
            || !open(d.drive_reference_y_mm, -200., 0.)
            || !open(d.plate_length_mm, 5., 200.)
            || !open(d.plate_height_mm, 5., 200.)
            || !open(d.plate_thickness_mm, 0., 40.)
            || !open(d.hole_diameter_mm, 1., 40.)
            || !open(self.axle_diameter_mm, 1., 40.)
            || self.axle_length_mm <= 0.
            || self.axle_length_mm > 500.
            || !(2..=16).contains(&self.connections.len())
            || self.connections.iter().any(|c| !valid_member_id(&c.member))
        {
            return Err(invalid_input());
        }
        Ok(())
    }

    fn resolve(&self, old: f64, rear: Vector, extras: &[Value]) -> CoreResult<(Dropouts, Value)> {
        let d = &self.dropouts;
        if (d.left_reference_y_mm - old / 2.).abs() > 1e-7
            || (d.drive_reference_y_mm + old / 2.).abs() > 1e-7
        {
            return Err(CoreError::validation(
                "Beam dropout inner faces must match the declared rear OLD",
            ));
        }
        let clearance = d.hole_diameter_mm - self.axle_diameter_mm;
        if clearance < 0.2 - 1e-9 {
            return Err(CoreError::validation(
                "Beam axle requires at least 0.2 mm diametral clearance in the holes",
            ));
        }
        if self.axle_length_mm < old + 2. * d.plate_thickness_mm {
            return Err(CoreError::validation(
                "Beam axle must span both dropout plates",
            ));
        }

        let plates = Dropouts {
            left_reference_y_mm: d.left_reference_y_mm,
            drive_reference_y_mm: d.drive_reference_y_mm,
            plate_length_mm: d.plate_length_mm,
            plate_height_mm: d.plate_height_mm,
            plate_thickness_mm: d.plate_thickness_mm,
            axle_diameter_mm: d.hole_diameter_mm,
            ..Dropouts::default()
        };
        plates.validate().map_err(|_| invalid_input())?;
        let dropouts = resolve_dropouts(&plates, rear, old)?;

        let mut seen = BTreeSet::new();
        let mut sides = BTreeSet::new();
        let mut connections = Vec::new();
        for c in &self.connections {
            let member = extras.iter().find(|tube| tube["id"] == c.member);
            let Some(tube) = member.filter(|_| seen.insert((&c.member, c.endpoint))) else {
                return Err(CoreError::validation(
                    "Beam rear connections must reference distinct existing tube endpoints",
                ));
            };
            let point = vector(&tube[c.endpoint.name()])?;
            let radius = tube["diameter_mm"].as_f64().expect("resolved diameter") / 2.;
            let face = match c.side {
                Side::Left => d.left_reference_y_mm,
                Side::Drive => d.drive_reference_y_mm,
            };
            let [x, _, z] = sub(point, rear);
            if (point[1] - face).abs() > 1e-6
                || x.abs() + radius >= d.plate_length_mm / 2.
                || z.abs() + radius >= d.plate_height_mm / 2.
                || x.hypot(z) - radius <= d.hole_diameter_mm / 2.
            {
                return Err(CoreError::validation(
                    "Beam rear connection center and tube radius must lie on plate material outside the axle hole",
                ));
            }
            sides.insert(c.side);
            connections.push(json!({
                "member":c.member,"endpoint":c.endpoint,"side":c.side,"point_mm":point,"tube_radius_mm":radius
            }));
        }
        if sides.len() != 2 {
            return Err(CoreError::validation(
                "Beam rear support requires a declared tube endpoint on each plate",
            ));
        }
        let half = self.axle_length_mm / 2.;
        let axle = json!({
            "start_mm":[rear[0],-half,rear[2]],"end_mm":[rear[0],half,rear[2]],
            "diameter_mm":self.axle_diameter_mm,"length_mm":self.axle_length_mm,
            "diametral_clearance_mm":clearance
        });
        Ok((
            plates,
            json!({"dropouts":dropouts,"axle":axle,"connections":connections}),
        ))
    }
}

fn reference_spec(assembly: &Value) -> CoreResult<FrameSpec> {
    if assembly["seating"]["independent_fit_datum"].is_null() {
        return Err(CoreError::validation(
            "Beam study requires an independent saddle reference",
        ));
    }
    let mounted_fields = [
        "front_end",
        "drivetrain",
        "rider",
        "brakes",
        "mass_properties",
        "cargo",
        "cables",
        "rack",
        "pump",
        "fenders",
        "accessories",
        "component_presets",
    ];
    // Assembly normalization omits empty accessories and preset bindings.
    if mounted_fields
        .iter()
        .any(|field| !assembly[*field].is_null())
    {
        return Err(CoreError::validation(
            "Beam study does not support mounted components other than the independent saddle reference",
        ));
    }
    let spec = frame_spec(&assembly["frame"]["geometry"])?;
    let topology = spec
        .topology
        .as_ref()
        .filter(|topology| {
            topology.omit_top_tube && topology.omit_down_tube && topology.extra_tubes.len() >= 2
        })
        .ok_or_else(|| {
            CoreError::validation(
        "Beam study requires omitted standard top/down tubes and at least two declared extra tubes",
    )
        })?;
    if spec.rear_triangle.is_some()
        || spec.seat_sleeve.is_some()
        || spec.seat_sleeve_lower.is_some()
        || !spec.tube_overrides.is_empty()
    {
        return Err(CoreError::validation(
            "Beam study does not support rear triangle, sleeves or custom standard tubes",
        ));
    }
    if assembly["frame"]["appearance"]
        .as_object()
        .is_some_and(|look| !look.is_empty())
    {
        return Err(CoreError::validation(
            "Beam study does not support frame appearance or decals",
        ));
    }

    let members: BTreeSet<_> = topology
        .extra_tubes
        .iter()
        .map(|tube| tube.id.as_str())
        .collect();
    let joints: BTreeSet<_> = topology
        .joints
        .iter()
        .map(|joint| joint.id.as_str())
        .collect();
    for tube in &topology.extra_tubes {
        for endpoint in [&tube.start, &tube.end] {
            let host = endpoint.tube.as_str();
            if !matches!(host, "head_tube" | "bb_shell" | "rear_axle")
                && !members.contains(host)
                && !host
                    .strip_prefix("joint:")
                    .is_some_and(|id| joints.contains(id))
            {
                return Err(CoreError::validation(
                    "Beam study does not support the selected host tube.",
                ));
            }
        }
    }
    if topology
        .joints
        .iter()
        .filter_map(|joint| joint.host.as_ref())
        .any(|host| {
            !matches!(host.tube.as_str(), "head_tube" | "bb_shell")
                && !members.contains(host.tube.as_str())
        })
    {
        return Err(CoreError::validation(
            "Beam study does not support the selected joint host.",
        ));
    }
    Ok(spec)
}

fn nominal_node(host: &str) -> String {
    if matches!(host, "head_tube" | "bb_shell") || host.starts_with("joint:") {
        host.to_owned()
    } else {
        format!("tube:{host}")
    }
}

fn nominal_connectivity(topology: &FrameTopology, rear: Option<&RearSupport>) -> CoreResult<Value> {
    let mut links = connectivity::Links::new();
    for tube in &topology.extra_tubes {
        let member = nominal_node(&tube.id);
        for endpoint in [&tube.start, &tube.end] {
            let host = endpoint.tube.as_str();
            if host != "rear_axle" {
                let basis = if host.starts_with("joint:") {
                    "shared_nominal_joint"
                } else {
                    "declared_member_host"
                };
                connectivity::link(&mut links, &member, &nominal_node(host), basis);
            }
        }
    }
    for joint in &topology.joints {
        if let Some(host) = &joint.host {
            connectivity::link(
                &mut links,
                &format!("joint:{}", joint.id),
                &nominal_node(&host.tube),
                "declared_hosted_joint",
            );
        }
    }
    if let Some(rear) = rear {
        for c in &rear.connections {
            connectivity::link(
                &mut links,
                &nominal_node(&c.member),
                &format!("dropout:{}", c.side.name()),
                &format!("validated_declared_{}_on_plate", c.endpoint.name()),
            );
        }
    }

    let graph = connectivity::adjacency(&links);
    let mut todo = VecDeque::from([vec!["head_tube"]]);
    let mut visited = BTreeSet::from(["head_tube"]);
    while let Some(path) = todo.pop_front() {
        let node = *path.last().expect("nonempty path");
        if node == "bb_shell" {
            let connections: Vec<_> = links
                .iter()
                .map(|(a, b, basis)| json!({"a":a,"b":b,"basis":basis}))
                .collect();
            return Ok(json!({
                "head_to_bb_path":path,"connections":connections,
                "scope":"Declared nominal links only; no physical joint, contact or strength is certified. The axle does not connect the plates."
            }));
        }
        for other in graph.get(node).into_iter().flatten().map(String::as_str) {
            if visited.insert(other) {
                let mut next = path.clone();
                next.push(other);
                todo.push_back(next);
            }
        }
    }
    Err(CoreError::validation(
        "Beam study requires a declared nominal path between head tube and BB shell",
    ))
}

fn parse_study(payload: &Value) -> CoreResult<Study> {
    let mut study: Study = serde_json::from_value(payload.clone()).map_err(|_| invalid_input())?;
    if study.study_document_version != 1
        || study.kind != KIND
        || !matches!(study.cad_profile.as_str(), BEAM | REAR_BEAM)
        || (study.cad_profile == REAR_BEAM) != study.rear_support.is_some()
    {
        return Err(invalid_input());
    }
    study.reference_assembly =
        assembly::normalize(&study.reference_assembly).map_err(|_| invalid_input())?;
    if let Some(rear) = &study.rear_support {
        rear.validate()?;
    }
    Ok(study)
}

pub(crate) fn create(document: &Value, rear: &Value, resources: &Resources) -> CoreResult<Value> {
    if document.get("assembly_version").is_none() {
        documents::load_document(document).map_err(|_| invalid_input())?;
        return Err(CoreError::validation(
            "Beam study requires a reference assembly",
        ));
    }
    let reference_assembly = assembly::normalize(document).map_err(|_| invalid_input())?;
    let spec = reference_spec(&reference_assembly)?;
    let rear_support: Option<RearSupport> =
        serde_json::from_value(rear.clone()).map_err(|_| invalid_input())?;
    if let Some(rear) = &rear_support {
        rear.validate()?;
    }
    let study = Study {
        study_document_version: 1,
        kind: KIND.into(),
        cad_profile: if rear_support.is_some() {
            REAR_BEAM
        } else {
            BEAM
        }
        .into(),
        reference_assembly,
        rear_support,
    };
    compile_study(&study, &spec, resources)?;
    Ok(json!(study))
}

pub(crate) fn load(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let study = parse_study(payload)?;
    let spec = reference_spec(&study.reference_assembly)?;
    let mut plan = compile_study(&study, &spec, resources)?;
    Ok(json!({"study":study,"beam":plan["beam"].take()}))
}

pub(crate) fn compile(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let study = parse_study(payload)?;
    let spec = reference_spec(&study.reference_assembly)?;
    compile_study(&study, &spec, resources)
}

fn compile_study(study: &Study, spec: &FrameSpec, resources: &Resources) -> CoreResult<Value> {
    let topology = spec.topology.as_ref().expect("validated beam topology");
    let result = assembly::solve(&study.reference_assembly, resources)?;
    let frame = &result["geometry"];
    let points = &frame["points"];
    let extras = frame["extra_tubes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if extras.len() != topology.extra_tubes.len() {
        return Err(CoreError::validation(
            "Beam study could not resolve every declared tube",
        ));
    }
    let head_start = vector(&points["head_bottom"])?;
    let head_end = vector(&points["head_top"])?;
    let rear_axle = vector(&points["rear_axle"])?;
    let head_axis = unit(sub(head_end, head_start))?;
    let rear = study
        .rear_support
        .as_ref()
        .map(|support| support.resolve(spec.rear_old, rear_axle, extras))
        .transpose()?;
    let connectivity = nominal_connectivity(topology, study.rear_support.as_ref())?;

    let [lower, upper] = spec.head_diameters();
    let mut commands = Vec::from(revolve_profile(
        "Head_tube_PROXY",
        head_start,
        head_axis,
        unit(cross(head_axis, [0., 1., 0.]))?,
        &[
            [0., lower / 2.],
            [spec.head_length, upper / 2.],
            [spec.head_length, spec.head_id / 2.],
            [0., spec.head_id / 2.],
        ],
    ));
    let wall = spec.bb_bore.map_or(2., |bore| (spec.bb_od - bore) / 2.);
    commands.extend(round_tube(
        "BB_shell_PROXY",
        [0., -spec.bb_width / 2., 0.],
        [0., spec.bb_width / 2., 0.],
        spec.bb_od,
        &[[0., wall], [spec.bb_width, wall]],
    )?);
    for tube in extras {
        let id = tube["id"].as_str().expect("resolved tube id");
        let diameter = tube["diameter_mm"].as_f64().expect("resolved diameter");
        let wall = tube["wall_mm"].as_f64().expect("resolved wall");
        let length = tube["length_mm"].as_f64().expect("resolved length");
        commands.extend(round_tube(
            &format!("extra_tube_{}", id.replace('-', "_")),
            vector(&tube["start"])?,
            vector(&tube["end"])?,
            diameter,
            &[[0., wall], [length, wall]],
        )?);
    }
    if let Some((plates, rear)) = &rear {
        for side in [Side::Left, Side::Drive] {
            commands.extend(fixed_dropout(side.name(), rear_axle, plates));
        }
        let axle = &rear["axle"];
        commands.push(command("solid.cylinder", json!({
            "base":axle["start_mm"],"axis":[0,1,0],"diameter":axle["diameter_mm"],
            "height":axle["length_mm"],"operation":"new","body_name":"beam_rear_axle","name":"beam_rear_axle"
        })));
    }
    let bodies: Vec<_> = commands
        .iter()
        .filter_map(|c| c["params"].get("body_name").cloned())
        .collect();
    commands.extend([
        command(
            "browser.visibility",
            json!({"folder":"sketches","visible":false}),
        ),
        command(
            "material.assign",
            json!({"bodies":bodies,"material":"Steel"}),
        ),
        command(
            "appearance.assign",
            json!({"bodies":bodies,"color":"#b9c98e"}),
        ),
    ]);

    let limits = [
        "Only the declared head shell, BB shell, extra tubes and optional rear support are modeled; no standard seat tube, top/down tube, standard rear stays, seatpost or wheel bodies.",
        if rear.is_some() {
            "Declared generic dropout plates and a simple axle are study solids, not a hub, wheel or certified mounting."
        } else {
            "Rear axle and rider reference are abstract datums. No dropout or axle hardware is modeled."
        },
        "No fit, collision, weld, miter or construction qualification is modeled.",
        "Separate hollow tubes may overlap; nominal graph links do not certify physical contact or strength.",
    ];
    let mut beam = json!({
        "coordinates":frame["coordinates"],"head_bottom_mm":head_start,"head_top_mm":head_end,
        "bb_mm":points["bb"],"rear_axle_datum_mm":rear_axle,"seat_fit":result["seating"]["datums"],
        "members":extras,"modeled_bodies":bodies,"limitations":limits,"connectivity":connectivity
    });
    let mut geometry = json!({
        "coordinates":frame["coordinates"],"points":{"bb":points["bb"],"head_bottom":head_start,"head_top":head_end},
        "tubes":{},"extra_tubes":extras,"warnings":limits
    });
    if let Some((_, rear)) = rear {
        geometry["rear_triangle"] = json!({"dropouts":rear["dropouts"],"stays":{}});
        beam["rear_support"] = rear;
    }
    Ok(json!({
        "schema_version":1,"spec":spec,"geometry":geometry,"engine_metadata":crate::engine_metadata(),
        "commands":commands,"limitations":limits,"beam":beam
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../bikecraft-host/tests/fixtures/beam/explicit-beam-study.json"
        ))
        .unwrap()
    }

    fn resources() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }

    /// MUST 5 / D1: a manual headset declaration on the frame changes nothing
    /// in the Beam output, while a catalogue binding still refuses.
    #[test]
    fn manual_headset_declaration_leaves_beam_output_identical() {
        let resources = resources();
        let study = fixture()["study"].clone();
        let baseline = compile(&study, &resources).unwrap();
        let mut declared = study.clone();
        declared["reference_assembly"]["frame"]["headset_standard"] =
            json!({"upper": "ZS44/28.6", "lower": "EC44/30"});
        let with_declaration = compile(&declared, &resources).unwrap();
        assert_eq!(
            baseline, with_declaration,
            "identical Beam geometry and CAD commands"
        );
        // A mounted catalogue binding still refuses (the existing guard).
        let mut bound = study.clone();
        bound["reference_assembly"]["component_presets"] =
            json!({"headset": {"catalog_version": 1, "id": "test-headset"}});
        let err = compile(&bound, &resources).unwrap_err();
        assert!(
            err.message.contains("mounted components"),
            "catalogue refusal continued: {}",
            err.message
        );
    }
}
