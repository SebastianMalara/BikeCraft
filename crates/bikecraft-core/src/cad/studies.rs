use super::{
    array, bb, catalog_tube, datum, dispatch, documents, extra_tube, frame_plan, head, new_plan,
    number, present, read, rear, rejected, revolution, straight, text, Body, CoreError, CoreResult,
    Plan, Resources, Shape, Space, Value, Vector,
};
use crate::{
    geometry::{add, cross, dot, norm, scale, sub, unit},
    interfaces::vector,
};
use bikecraft_cad::PlateHole;
use serde_json::json;
use std::collections::BTreeSet;

fn study_config(document: &Value, report: &Value) -> CoreResult<()> {
    let keys = |value: &Value| -> BTreeSet<String> {
        value
            .as_object()
            .into_iter()
            .flat_map(|obj| obj.keys().cloned())
            .collect()
    };
    if keys(&document["configuration"]) != keys(&report["configuration"]) {
        return Err(rejected(
            "Saved CAD study must contain every resolved configuration field.",
        ));
    }
    Ok(())
}

fn saved_study(document: &Value, fields: &[&str]) -> CoreResult<()> {
    let common = [
        "study_document_version",
        "kind",
        "document",
        "configuration",
    ];
    if document["study_document_version"].as_u64() != Some(1)
        || document
            .as_object()
            .into_iter()
            .flatten()
            .any(|(key, _)| !common.contains(&key.as_str()) && !fields.contains(&key.as_str()))
        || !document["document"].is_object()
        || !document["configuration"].is_object()
    {
        return Err(rejected("Invalid saved CAD study document."));
    }
    Ok(())
}

fn study_frame(document: &Value) -> CoreResult<Value> {
    let source = &document["document"];
    if source.get("assembly_version").is_some() || source["kind"] == "assembly" {
        return Err(rejected("This CAD study requires a frame document."));
    }
    Ok(crate::special_frames::bare(source))
}

fn interface_axis(object: &Value, key: &str, default: Vector) -> CoreResult<Vector> {
    let axis = object.get(key).map(vector).transpose()?.unwrap_or(default);
    if norm(axis) <= 1e-9 {
        return Err(rejected(format!("{key} must be non-degenerate.")));
    }
    unit(axis)
}

fn positive(value: &Value, key: &str) -> CoreResult<f64> {
    let n = number(value, key)?;
    if n <= 0. {
        return Err(rejected(format!("{key} must be positive.")));
    }
    Ok(n)
}

fn plane_x(axis: Vector, fallback: Vector) -> CoreResult<Vector> {
    let seed = if axis[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        fallback
    };
    unit(sub(seed, scale(axis, dot(axis, seed))))
}

fn annular_sizes(value: &Value) -> CoreResult<(f64, f64, f64)> {
    let width = positive(value, "width_mm")?;
    let od = positive(value, "outer_diameter_mm")?;
    let bore = positive(value, "bore_diameter_mm")?;
    if bore >= od {
        return Err(rejected(
            "Interface bore must be smaller than its outer diameter.",
        ));
    }
    Ok((width, od, bore))
}

fn endpoints(center: Vector, axis: Vector, width: f64) -> (Vector, Vector) {
    (
        sub(center, scale(axis, width / 2.)),
        add(center, scale(axis, width / 2.)),
    )
}

fn annulus(name: &str, start: Vector, end: Vector, width: f64, od: f64, bore: f64) -> Body {
    revolution(
        name,
        start,
        end,
        vec![
            [0., od / 2.],
            [width, od / 2.],
            [width, bore / 2.],
            [0., bore / 2.],
        ],
    )
}

fn graph_member(graph: &Value, name: &str) -> CoreResult<(Vector, Vector)> {
    let nodes = graph["members"][name]
        .as_array()
        .ok_or_else(|| CoreError::geometry(format!("Missing connectivity member {name}")))?;
    let [start, end, ..] = nodes.as_slice() else {
        return Err(CoreError::geometry(format!("Missing endpoints for {name}")));
    };
    let anchor = |node: &Value| {
        let id = node
            .as_str()
            .ok_or_else(|| CoreError::geometry("Expected a connectivity anchor"))?;
        vector(&graph["anchors_mm"][id])
    };
    Ok((anchor(start)?, anchor(end)?))
}

pub(super) fn graph(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    let connectivity = dispatch(
        "project.connectivity",
        &json!({"kind":"graph", "document":document}),
        resources,
    )?;
    let graph = &connectivity["graph"];
    let mut plan = new_plan(
        &document["name"],
        "explicit-general-graph-v1",
        &json!({}),
        Vec::new(),
    )?;
    for member in array(graph, "members")? {
        plan.bodies.push(straight(
            text(member, "id")?,
            vector(&member["start_mm"])?,
            vector(&member["end_mm"])?,
            number(member, "diameter_mm")?,
            number(member, "wall_mm")?,
        ));
    }
    for entry in array(graph, "datums")? {
        plan.datums.insert(
            text(entry, "id")?.into(),
            datum(
                vector(&entry["origin_mm"])?,
                unit(vector(&entry["x_axis"])?)?,
                unit(vector(&entry["z_axis"])?)?,
            ),
        );
    }
    plan.study
        .insert("joints".into(), graph["declared_joints"].clone());
    plan.limitations = [
        "General graph study: only declared circular straight members are modeled.",
        "Datums and joints are references; members are separate bodies.",
        "A coaxial_butt joint has matching annular faces but no weld, fusion, pressure, fabrication or strength model.",
    ].map(str::to_owned).into();
    Ok(plan)
}

pub(super) fn beam(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    let loaded = crate::beam::load(document, resources)?;
    let beam = &loaded["beam"];
    let frame = &loaded["study"]["reference_assembly"]["frame"];
    let geometry = &frame["geometry"];
    let interfaces = dispatch("frame.interfaces", &json!({"document":frame}), resources)?;
    let start = vector(&beam["head_bottom_mm"])?;
    let end = vector(&beam["head_top_mm"])?;
    let mut bodies = vec![
        head(
            "Head_tube_PROXY",
            geometry,
            start,
            end,
            norm(sub(end, start)),
        )?,
        bb("BB_shell_PROXY", geometry, 2.)?,
    ];
    for member in array(beam, "members")? {
        let name = format!("extra_tube_{}", text(member, "id")?.replace('-', "_"));
        bodies.push(extra_tube(&name, member)?);
    }
    let dropouts = &beam["rear_support"]["dropouts"];
    let profile = if present(dropouts) {
        if !rear::fixed_plates(dropouts) {
            return Err(rejected(
                "CAD beam profiles require fixed dropout plates without a hub seat recess.",
            ));
        }
        bodies.extend(rear::plates(dropouts, true)?);
        "explicit-beam-graph-rear-v1"
    } else {
        "explicit-beam-graph-v1"
    };
    let expected: BTreeSet<_> = array(beam, "modeled_bodies")?
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| *name != "beam_rear_axle")
        .collect();
    if expected != bodies.iter().map(|b| b.name.as_str()).collect() {
        return Err(CoreError::geometry(
            "Beam body inventory differs from the solver report.",
        ));
    }
    let mut plan = new_plan(&geometry["name"], profile, &interfaces["datums"], bodies)?;
    plan.limitations = read(&beam["limitations"], "beam limitations")?;
    Ok(plan)
}

pub(super) fn seatless(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    if document.get("assembly_version").is_some() || document["kind"] == "assembly" {
        return Err(rejected("Seat-tube-less CAD requires a frame document."));
    }
    let normalized = documents::load_document(document)?;
    let geometry = &normalized["geometry"];
    let solved = dispatch(
        "frame.connectivity_geometry",
        &json!({"document":normalized}),
        resources,
    )?;
    let points = &solved["points"];
    let bb_origin = vector(&points["bb"])?;
    if norm(bb_origin) > 1e-9 {
        return Err(rejected(
            "Seat-tube-less CAD requires the bottom bracket at the origin.",
        ));
    }
    let start = vector(&points["head_bottom"])?;
    let end = vector(&points["head_top"])?;
    if present(&solved["tubing"]["down_tube"]) || present(&geometry["tube_overrides"]["down_tube"])
    {
        return Err(rejected(
            "Seat-tube-less CAD supports only a straight round down_tube.",
        ));
    }
    let mut bodies = vec![
        head("head_tube", geometry, start, end, norm(sub(end, start)))?,
        bb("bb_shell", geometry, 2.)?,
        catalog_tube("down_tube", &solved["tubes"]["down_tube"])?,
    ];
    for tube in solved["extra_tubes"].as_array().into_iter().flatten() {
        let name = format!("extra_{}", text(tube, "id")?.replace('-', "_"));
        bodies.push(extra_tube(&name, tube)?);
    }
    let rear = present(&solved["rear_triangle"]);
    let profile = if rear {
        bodies.extend(rear::bodies(&solved["rear_triangle"], None)?);
        "seat-tube-less-frame-explicit-rear-v1"
    } else {
        "seat-tube-less-frame-members-v1"
    };
    let head_axis = unit(sub(end, start))?;
    let x = plane_x(head_axis, [0., 0., 1.])?;
    let mut plan = new_plan(&geometry["name"], profile, &json!({}), bodies)?;
    plan.datums.extend([
        (
            "bb_axis".into(),
            datum(bb_origin, [1., 0., 0.], [0., 1., 0.]),
        ),
        ("head_bottom".into(), datum(start, x, head_axis)),
        ("head_top".into(), datum(end, x, head_axis)),
        (
            "rear_axle".into(),
            datum(vector(&points["rear_axle"])?, [1., 0., 0.], [0., 0., 1.]),
        ),
        (
            "seat_top".into(),
            datum(vector(&points["seat_top"])?, [1., 0., 0.], [0., 0., 1.]),
        ),
    ]);
    plan.limitations = [
        "Seat-tube-less frame profile exports only material members that the connectivity policy resolves.",
        "Seat tube, simplified rear-stay proxies and abstract axle are not exported; no proxy seat tube is created.",
        if rear {
            "The declared rear triangle is exported as declared: seat stays start at offsets from the abstract seat_top datum and have no material host, so no joint to a seat tube or to the other members is modeled."
        } else {
            "No rear triangle is exported because the document declares none."
        },
        "No fit, preview, workshop, miter, strength, weld or fabrication operation is covered by this profile.",
    ].map(str::to_owned).into();
    Ok(plan)
}

pub(super) fn bakfiets(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    saved_study(
        document,
        &[
            "cad_profile",
            "bucket_wall_mm",
            "tie_rod_interfaces",
            "handlebar_deg",
        ],
    )?;
    let profile = text(document, "cad_profile")?;
    let bucket = &document["bucket_wall_mm"];
    let eyes = &document["tie_rod_interfaces"];
    if !matches!(
        profile,
        "nominal-long-john-v1" | "nominal-long-john-bucket-v1" | "nominal-long-john-tie-v1"
    ) || (profile == "nominal-long-john-bucket-v1") == bucket.is_null()
        || (profile == "nominal-long-john-tie-v1") == eyes.is_null()
    {
        return Err(rejected(
            "Unsupported CAD long-john profile or mismatched options.",
        ));
    }
    let frame = study_frame(document)?;
    let report = dispatch(
        "project.bakfiets",
        &json!({
            "document":frame, "configuration":document["configuration"],
            "handlebar_deg":number(document,"handlebar_deg")?,
        }),
        resources,
    )?;
    study_config(document, &report)?;
    if report["state"] != "solved" || report["pose"].is_null() {
        return Err(rejected("Cargo steering pose is unreachable or singular."));
    }
    let graph = &report["frame_connectivity"];
    let anchors = &graph["anchors_mm"];
    let pose = &report["pose"];
    let neutral = &report["neutral"];
    let input_pin = vector(&report["input_pin_mm"])?;
    let output_pin = vector(&pose["fork_pin_mm"])?;
    let mut plan = frame_plan(&frame, Space::Frame, false, resources)?;
    for (role, diameter, wall) in [
        ("bakfiets_front_head", 44., 2.),
        ("bakfiets_upper_boom", 38., 1.2),
        ("bakfiets_lower_boom", 44., 1.5),
    ] {
        let (start, end) = graph_member(graph, role)?;
        plan.bodies
            .push(study_tube(role, start, end, diameter, wall)?);
    }
    for (role, start, end, diameter, wall) in [
        (
            "bakfiets_input_arm",
            vector(&anchors["middle_bottom"])?,
            input_pin,
            14.,
            1.5,
        ),
        (
            "bakfiets_output_arm",
            vector(&anchors["front_bottom"])?,
            output_pin,
            14.,
            1.5,
        ),
        ("bakfiets_tie_rod", input_pin, output_pin, 12., 1.),
        (
            "bakfiets_fork_proxy",
            vector(&neutral["fork_crown_mm"])?,
            vector(&pose["front_axle_mm"])?,
            28.6,
            1.2,
        ),
    ] {
        plan.bodies
            .push(study_tube(role, start, end, diameter, wall)?);
    }
    if !bucket.is_null() {
        let wall_mm = bucket
            .as_f64()
            .filter(|w| (0.5..=30.).contains(w))
            .ok_or_else(|| rejected("Cargo bucket wall must be between 0.5 and 30 mm."))?;
        let min_mm = vector(&neutral["bucket_min_mm"])?;
        let max_mm = vector(&neutral["bucket_max_mm"])?;
        let [length, width, height] = sub(max_mm, min_mm);
        if wall_mm * 2. >= length.min(width) || wall_mm >= height {
            return Err(rejected("Cargo bucket wall leaves no interior."));
        }
        plan.bodies.push(Body::new(
            "bakfiets_bucket",
            Shape::OpenBucket {
                min_mm,
                max_mm,
                wall_mm,
            },
        ));
    }
    plan.profile = profile.into();
    plan.limitations = [
        "Unmitered intersecting tubes; no welds, threads, structural qualification or manufacturing drawings.",
        "Legacy top/down tube assignments use catalogued stock. Custom sections use user-declared stock and piecewise lofts; unmodeled remaining parts are proxies.",
        "Frame geometry is parametric in BikeCraft JSON; CAD revisions edit the native study model. Native fixed profiles are not a fully associative CAD frame.",
        if present(&frame["geometry"]["rear_triangle"]) {
            "Explicit rear triangle uses exact circular line/arc pipes and generic slotted plates; seats are modeled only when declared. No UDH, brake interface or structural qualification."
        } else {
            "Tubular rear triangle uses circular swept study sections; dropout solids, accessories and clearance checks remain to be designed."
        },
        "Nominal long-john study: front head, connecting tubes, linkage arms, tie rod and central fork proxy are assumed hollow circular sections at the chosen solved pose.",
    ].map(str::to_owned).into();
    let bucket_scope = if bucket.is_null() {
        "No bucket is modeled."
    } else {
        "The open bucket is a nominal separate solid with no mounts."
    };
    plan.limitations.push(format!("The input and output pivot axes are distinct. No bearings, pins, rod ends, stops, wheels, structural joints or manufacturing qualification are modeled. {bucket_scope}"));
    plan.limitations.push("Unmitered bodies overlap without welds; fork proxy is a single central tube, not a complete fork. Steering motion, loaded clearances and fabrication are not certified.".into());
    if !eyes.is_null() {
        let (width, od, bore) = annular_sizes(eyes)?;
        let axis = interface_axis(eyes, "pin_axis", [0., 0., 1.])?;
        let x = plane_x(axis, [0., 1., 0.])?;
        for (role, center) in [("input", input_pin), ("output", output_pin)] {
            let (start, end) = endpoints(center, axis, width);
            plan.bodies.push(annulus(
                &format!("bakfiets_tie_eye_{role}"),
                start,
                end,
                width,
                od,
                bore,
            ));
            plan.datums
                .insert(format!("tie_rod_{role}_center"), datum(center, x, axis));
        }
        plan.study.insert(
            "tie_rod_interfaces".into(),
            json!({
                "profile":"annular_eye","pin_axis":axis,"outer_diameter_mm":od,
                "bore_diameter_mm":bore,"width_mm":width,"input_center_mm":input_pin,
                "output_center_mm":output_pin,"centres_are_solver_values":true
            }),
        );
        plan.limitations.push("Tie-rod eyes are simplified annular articulation references, not bearings, ball joints or a full steering-travel validation.".into());
    }
    Ok(plan)
}

fn study_tube(
    name: &str,
    start: Vector,
    end: Vector,
    diameter: f64,
    wall: f64,
) -> CoreResult<Body> {
    if norm(sub(end, start)) <= 1e-6 {
        return Err(rejected(format!("Invalid {name} length.")));
    }
    Ok(straight(name, start, end, diameter, wall))
}

pub(super) fn tandem(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    saved_study(document, &["cad_profile", "rear_bb"])?;
    let profile = text(document, "cad_profile")?;
    let rear = &document["rear_bb"];
    let explicit_bb = !rear.is_null();
    if !matches!(
        profile,
        "nominal-planar-v1" | "nominal-planar-tandem-rear-bb-v1"
    ) || (profile == "nominal-planar-tandem-rear-bb-v1") != explicit_bb
    {
        return Err(rejected(
            "Unsupported CAD tandem profile or mismatched rear BB dimensions.",
        ));
    }
    let frame = study_frame(document)?;
    let report = dispatch(
        "project.tandem",
        &json!({
            "document":frame, "configuration":document["configuration"],
        }),
        resources,
    )?;
    study_config(document, &report)?;
    let graph = &report["frame_connectivity"];
    if graph.is_null() {
        return Err(rejected("Tandem CAD requires a spatially connected straight front without custom tubes, sleeves or rear triangle."));
    }
    let mut plan = frame_plan(&frame, Space::Frame, false, resources)?;
    plan.bodies.retain(|b| {
        !matches!(
            b.name.as_str(),
            "chainstay_left" | "chainstay_drive" | "seatstay_left" | "seatstay_drive"
        ) && !b.name.starts_with("extra_")
    });
    for tube in report["resolved_extra_tubes"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let name = format!("extra_tube_{}", text(tube, "id")?.replace('-', "_"));
        plan.bodies.push(extra_tube(&name, tube)?);
    }
    for (name, diameter, wall) in [
        ("tandem_boom", 38., 1.),
        ("tandem_stoker_seat", 28.6, 0.8),
        ("tandem_stoker_top", 31.8, 0.9),
        ("tandem_seat_stay", 16., 0.8),
        ("tandem_chain_stay", 19., 0.9),
    ] {
        let (start, end) = graph_member(graph, name)?;
        plan.bodies
            .push(study_tube(name, start, end, diameter, wall)?);
    }
    for tube in report["generated_tubes"].as_array().into_iter().flatten() {
        let name = text(tube, "body_name")?;
        graph_member(graph, name)?;
        plan.bodies.push(extra_tube(name, tube)?);
    }

    let anchors = &graph["anchors_mm"];
    let center = vector(&anchors["stoker_bb"])?;
    let rear_axle = vector(&anchors["rear_axle"])?;
    let rear_datum = plan
        .datums
        .get_mut("rear_axle")
        .ok_or_else(|| CoreError::geometry("Missing rear axle datum"))?;
    rear_datum.origin_mm = rear_axle;
    let mut stoker = plan.datums["bb_axis"].clone();
    stoker
        .evidence
        .insert("name".into(), json!("stoker_bb_axis"));
    stoker.origin_mm = center;
    let axis = stoker.z_axis;
    let x = stoker.x_axis;
    plan.datums.insert("stoker_bb_axis".into(), stoker);

    plan.profile = if explicit_bb {
        "nominal-planar-tandem-rear-bb-v1"
    } else {
        "nominal-planar-tandem-v1"
    }
    .into();
    plan.limitations = [
        "Nominal tandem study: stoker tubes and second BB dimensions are assumed circular sections; both stays are single centre-plane members.",
        "Separate unmitered intersecting bodies; no welds, joints, dropouts, fork, wheels, chain or construction/structural qualification.",
        "Native CAD is a fixed study; edit BikeCraft inputs and rebuild to change the geometry.",
    ].map(str::to_owned).into();
    if explicit_bb {
        let (width, od, bore) = annular_sizes(rear)?;
        let (start, end) = endpoints(center, axis, width);
        plan.bodies.push(annulus(
            "tandem_stoker_bb_shell",
            start,
            end,
            width,
            od,
            bore,
        ));
        for (name, point) in [
            ("stoker_bb_interface_left", start),
            ("stoker_bb_interface_drive", end),
        ] {
            let mut reference = datum(point, x, axis);
            reference.evidence.insert("name".into(), json!(name));
            plan.datums.insert(name.into(), reference);
        }
        plan.study.insert(
            "rear_bb_interface".into(),
            json!({
                "centre_mm":center,"axis":axis,"width_mm":width,"outer_diameter_mm":od,
                "bore_diameter_mm":bore,"interface_centres_mm":[start,end],
                "interface_separation_mm":width,"captain_to_stoker_mm":norm(center),
            }),
        );
        plan.limitations.extend([
            "Rear bottom-bracket shell is explicit nominal geometry; its bore is a through-hole, not a bearing, thread or commercial fit.",
            "The two side interfaces are planar section references separated by the declared width; no fastener or load path is modeled.",
        ].map(str::to_owned));
    } else {
        let g = &frame["geometry"];
        let width = number(g, "bb_width")?;
        let od = number(g, "bb_od")?;
        let Shape::BbShell { bore, .. } = plan
            .bodies
            .iter()
            .find(|body| body.name == "bb_shell")
            .ok_or_else(|| CoreError::geometry("Missing captain BB shell"))?
            .shape
        else {
            return Err(CoreError::geometry("Invalid captain BB shell"));
        };
        let (start, end) = endpoints(center, axis, width);
        // The nominal SolidCraft profile stores the declared BB width even when
        // subtraction of the world endpoints would round it differently.
        plan.bodies.push(revolution(
            "tandem_stoker_bb",
            start,
            end,
            super::round_profile(
                width,
                od,
                &[[0., (od - bore) / 2.], [width, (od - bore) / 2.]],
            ),
        ));
    }
    let names = plan
        .bodies
        .iter()
        .map(|b| b.name.as_str())
        .collect::<BTreeSet<_>>();
    if names.len() != plan.bodies.len() {
        return Err(CoreError::geometry("Duplicate body names in tandem plan."));
    }
    Ok(plan)
}

pub(super) fn power_unit(document: &Value, resources: &Resources) -> CoreResult<Plan> {
    saved_study(
        document,
        &["housing_preset", "battery_preset", "mounting_support"],
    )?;
    let support = &document["mounting_support"];
    if support.is_null() {
        return Err(rejected(
            "Power-unit CAD requires explicit mounting_support parameters.",
        ));
    }
    let length_mm = positive(support, "plate_length_mm")?;
    let height_mm = positive(support, "plate_height_mm")?;
    let thickness_mm = positive(support, "plate_thickness_mm")?;
    let diameter = positive(support, "hole_diameter_mm")?;
    if diameter >= length_mm.min(height_mm) {
        return Err(rejected("Mounting hole diameter does not fit the plate."));
    }
    let axis = interface_axis(support, "hole_axis", [0., 1., 0.])?;
    let report = dispatch(
        "project.power_unit",
        &json!({
            "document":document["document"], "configuration":document["configuration"],
        }),
        resources,
    )?;
    study_config(document, &report)?;
    let config = &report["configuration"];
    for (key, family) in [
        ("battery_preset", "battery"),
        ("housing_preset", "power_housing"),
    ] {
        if !document[key].is_null() {
            let preset = crate::component_library::validate(&document[key], false)?;
            if preset["family"] != family
                || (family == "battery" && config["battery_mount"] == "none")
                || preset["parameters"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .any(|(key, value)| {
                        config[key] != *value
                            && match (config[key].as_f64(), value.as_f64()) {
                                (Some(a), Some(b)) => a != b,
                                _ => true,
                            }
                    })
            {
                return Err(rejected(
                    "Power-unit configuration differs from the bound preset.",
                ));
            }
        }
    }

    let mounting = &report["mounting"];
    let pairs = array(mounting, "pairs")?;
    let [first, last] = pairs else {
        return Err(rejected(
            "Power-unit mounting interface requires exactly two aligned pairs.",
        ));
    };
    if mounting["status"] != "aligned" {
        return Err(rejected(
            "Power-unit mounting interface requires exactly two aligned pairs.",
        ));
    }
    let tolerance = number(mounting, "tolerance_mm")?;
    let frame_point = |pair: &Value| {
        let frame = vector(&pair["frame_mm"])?;
        if pair["within_tolerance"] != true
            || norm(sub(frame, vector(&pair["unit_mm"])?)) > tolerance + 1e-9
        {
            return Err(rejected(
                "Power-unit mounting references do not coincide within tolerance.",
            ));
        }
        Ok(frame)
    };
    let points = [frame_point(first)?, frame_point(last)?];
    let span = sub(points[1], points[0]);
    if (dot(points[1], axis) - dot(points[0], axis)).abs() > tolerance + 1e-9 {
        return Err(rejected(
            "Power-unit mounting holes are not coplanar on the declared hole axis.",
        ));
    }
    let origin = scale(add(points[0], points[1]), 0.5);
    let x = plane_x(axis, [0., 0., 1.])?;
    let y = cross(x, axis);
    let mut holes = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let x_mm = dot(sub(*point, origin), x);
        let y_mm = dot(sub(*point, origin), y);
        if x_mm.abs() + diameter / 2. > length_mm / 2. + 1e-9
            || y_mm.abs() + diameter / 2. > height_mm / 2. + 1e-9
        {
            return Err(rejected(format!(
                "Mounting hole {} does not fit inside the declared plate.",
                index + 1
            )));
        }
        holes.push(PlateHole {
            x_mm,
            y_mm,
            diameter_mm: diameter,
        });
    }
    if (holes[0].x_mm - holes[1].x_mm).hypot(holes[0].y_mm - holes[1].y_mm) <= diameter {
        return Err(rejected(
            "Mounting holes touch or overlap on the plate plane.",
        ));
    }
    let body = Body::new(
        "power_unit_mount_plate",
        Shape::MountingPlate {
            origin_mm: origin,
            x_axis: x,
            y_axis: y,
            normal_axis: axis,
            length_mm,
            height_mm,
            thickness_mm,
            holes,
        },
    );
    let mut plan = new_plan(
        &json!("Power-unit mounting interface"),
        "power-unit-mount-plate-v1",
        &json!({}),
        vec![body],
    )?;
    plan.datums.extend([
        ("mounting_plane".into(), datum(origin, x, axis)),
        ("mounting_hole_1".into(), datum(points[0], x, axis)),
        ("mounting_hole_2".into(), datum(points[1], x, axis)),
    ]);
    let crank = &report["crank_axis"];
    if present(crank) {
        let axis = unit(vector(&crank["axis"])?)?;
        plan.datums.insert(
            "crank_axis".into(),
            datum(
                vector(&crank["origin_mm"])?,
                plane_x(axis, [0., 0., 1.])?,
                axis,
            ),
        );
    }
    plan.study.insert("mounting_interface".into(),json!({
        "tolerance_mm":tolerance,"hole_axis":axis,"hole_centres_mm":points,"centre_distance_mm":norm(span),
        "plate_length_mm":length_mm,"plate_height_mm":height_mm,"plate_thickness_mm":thickness_mm,
        "hole_diameter_mm":diameter,
    }));
    plan.limitations = [
        "Simplified mounting plate at the solver mount pairs; no motor housing, fastener, thread, weld, resistance or fabrication is modeled.",
        "Hole positions and spacing are derived from the declared mount pairs, not vendor dimensions.",
    ].map(str::to_owned).into();
    Ok(plan)
}
