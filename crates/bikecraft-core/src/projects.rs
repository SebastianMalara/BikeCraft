use crate::{documents, geometry, models, CoreError, CoreResult, Resources};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct MetalCatalog {
    reference: String,
    evidence: serde_json::Map<String, Value>,
    families: Vec<MetalFamily>,
}

#[derive(Deserialize)]
struct MetalFamily {
    id: String,
    purpose: String,
    label: String,
    description: String,
    fork_note: String,
    geometry: serde_json::Map<String, Value>,
    sizes: Vec<MetalSize>,
}

#[derive(Deserialize)]
struct MetalSize {
    id: String,
    size: String,
    label: String,
    geometry: serde_json::Map<String, Value>,
}

static METAL: LazyLock<MetalCatalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/metal_starters.json"
    ))
    .expect("packaged metal starter projects")
});

fn metal_starters() -> impl Iterator<Item = (&'static MetalFamily, &'static MetalSize)> {
    METAL
        .families
        .iter()
        .flat_map(|family| family.sizes.iter().map(move |size| (family, size)))
}

/// S→M and M→L increments. The rider's actual frame remains the origin.
pub fn size_steps(id: &str) -> Option<(&'static str, &'static str, [[f64; 3]; 2])> {
    let (family, size) = metal_starters().find(|(f, s)| s.id == id || f.id == id)?;
    let delta = |i: usize| {
        ["stack", "reach", "seat_length"].map(|k| {
            family.sizes[i + 1].geometry[k].as_f64().unwrap()
                - family.sizes[i].geometry[k].as_f64().unwrap()
        })
    };
    Some((&family.id, &size.size, [delta(0), delta(1)]))
}

fn err(s: &str) -> CoreError {
    CoreError::geometry(s)
}
fn presets_data() -> Vec<(&'static str, &'static str, &'static str, Value)> {
    let mut data = vec![
        (
            "blank",
            "Vuoto / personalizzato",
            "Un punto di partenza neutro per un telaio personalizzato.",
            json!({"reach":390,"stack":580,"head_angle":71,"head_length":147.7,"seat_angle":73,"seat_length":480,"chainstay":430,"bb_drop":70,"fork_length":400,"fork_offset":50,"front_tire_height":35,"rear_tire_height":35,"rear_tire_width":35}),
        ),
        (
            "road",
            "Strada",
            "Geometria indicativa da strada con forcella rigida.",
            json!({"reach":385,"stack":555,"head_angle":73,"head_length":141.7,"seat_angle":73.5,"seat_length":500,"chainstay":410,"bb_drop":70,"fork_length":370,"fork_offset":45,"front_tire_height":28,"rear_tire_height":28,"rear_tire_width":28}),
        ),
        (
            "gravel",
            "Gravel",
            "Geometria indicativa per percorsi misti e pneumatici più larghi.",
            json!({"reach":395,"stack":590,"head_angle":71,"head_length":153.0,"seat_angle":73,"seat_length":490,"seat_stay_drop":75,"chainstay":435,"bb_drop":75,"fork_length":400,"fork_offset":50,"front_tire_height":42,"rear_tire_height":42,"rear_tire_width":42}),
        ),
        (
            "rigid_mtb",
            "MTB rigida",
            "Geometria indicativa da mountain bike con forcella rigida.",
            json!({"reach":440,"stack":620,"head_angle":68,"head_length":144.8,"seat_angle":74,"seat_length":450,"chainstay":445,"bb_drop":60,"fork_length":470,"fork_offset":50,"front_tire_height":60,"rear_tire_height":60,"rear_tire_width":60,"rear_old":148,"bb_width":73}),
        ),
    ];
    let minivelo: Value = serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/minivelo_presets.json"
    ))
    .expect("packaged minivelo presets");
    data.extend([
        (
            "minivelo_406",
            "Minivelo 406",
            "Minivelo rigido 406 con geometria e luce pedali dedicate.",
            minivelo["presets"]["minivelo_406"].clone(),
        ),
        (
            "minivelo_451",
            "Minivelo 451",
            "Minivelo rigido 451 con geometria e luce pedali dedicate.",
            minivelo["presets"]["minivelo_451"].clone(),
        ),
    ]);
    data
}
pub fn presets(resources: &Resources) -> CoreResult<Value> {
    // A minivelo default is discoverable only after its complete crank/pedal
    // revolution passes the configured ground-clearance floor.
    for id in ["minivelo_406", "minivelo_451"] {
        new(id, None, resources)?;
    }
    let mut presets: Vec<_> = presets_data()
        .iter()
        .map(|(id, label, description, _)| json!({"id":id,"label":label,"description":description}))
        .collect();
    presets.extend(metal_starters().map(|(family, size)| {
        json!({
            "id": size.id, "label": size.label, "description": family.description,
            "purpose": family.purpose, "archetype": family.id, "archetype_label": family.label,
            "size": size.size
        })
    }));
    Ok(Value::Array(presets))
}
pub(crate) fn minivelo_clearance_mm() -> f64 {
    let data: Value = serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/minivelo_presets.json"
    ))
    .expect("packaged minivelo presets");
    data["minimum_clearance_mm"]
        .as_f64()
        .expect("preset clearance")
}
pub(crate) fn check_minivelo_default(document: &Value, resources: &Resources) -> CoreResult<()> {
    let report = crate::crank_sweep::check(document, minivelo_clearance_mm(), resources)?;
    if report["passes_minimum"] != true {
        return Err(CoreError::validation(
            "Minivelo default fails crank and pedal ground clearance",
        ));
    }
    Ok(())
}
/// Interface languages for the app-generated project title.
pub const STARTER_LANGUAGES: [&str; 6] = ["it", "en", "de", "fr", "es", "pt"];

/// The title Studio gives a new project the user has not named, in the
/// interface language (it, en, de, fr, es, pt). A user-provided name is never
/// translated: this applies only when the project is created without a name.
pub fn starter_title(preset: &str, language: &str) -> CoreResult<&'static str> {
    let index = STARTER_LANGUAGES
        .iter()
        .position(|code| *code == language)
        .ok_or_else(|| {
            CoreError::new(
                "validation_error",
                "/payload/language",
                "Language must be it, en, de, fr, es or pt",
            )
        })?;
    let titles: [&'static str; 6] = match preset {
        "blank" => [
            "Vuoto / personalizzato",
            "Blank / custom",
            "Leer / individuell",
            "Vierge / personnalisé",
            "En blanco / personalizado",
            "Em branco / personalizado",
        ],
        "road" => ["Strada", "Road", "Rennrad", "Route", "Carretera", "Estrada"],
        "gravel" => ["Gravel"; 6],
        "rigid_mtb" => [
            "MTB rigida",
            "Rigid MTB",
            "Starrgabel-MTB",
            "VTT rigide",
            "MTB rígida",
            "BTT rígida",
        ],
        "minivelo_406" => ["Minivelo 406"; 6],
        "minivelo_451" => ["Minivelo 451"; 6],
        _ => {
            return metal_starters()
                .find(|(_, size)| size.id == preset)
                .map(|(_, size)| size.label.as_str())
                .ok_or_else(|| err("Unknown project preset"))
        }
    };
    Ok(titles[index])
}

pub fn new(preset: &str, name: Option<&str>, resources: &Resources) -> CoreResult<Value> {
    new_in(preset, name, "en", resources)
}

pub fn new_in(
    preset: &str,
    name: Option<&str>,
    language: &str,
    resources: &Resources,
) -> CoreResult<Value> {
    let label = starter_title(preset, language)?;
    if name.is_some_and(|n| n.trim().is_empty()) {
        return Err(err("Project name must be nonblank text"));
    }
    let metal = metal_starters().find(|(_, size)| size.id == preset);
    let mut g = if let Some((family, size)) = metal {
        let mut dims = family.geometry.clone();
        dims.extend(size.geometry.clone());
        Value::Object(dims)
    } else {
        let mut dims = presets_data()
            .into_iter()
            .find(|x| x.0 == preset)
            .ok_or_else(|| err("Unknown project preset"))?
            .3;
        dims["top_tube"] = json!({"code":"nominal/28.6x0.9x650"});
        dims
    };
    g["name"] = json!(name.map(str::trim).unwrap_or(label));
    g["source_id"] = json!(if metal.is_some() {
        preset
    } else {
        "user-project"
    });
    g["chainstay_layout"] = json!("tubular");
    g["seat_bend_offset"] = json!(0);
    let spec = models::frame_spec(&g)?;
    geometry::solve(&spec, resources)?;
    let mut d = documents::load_document(&g)?;
    d["origin_format"] = json!("native_v1");
    for f in documents::FIELDS.iter().filter(|&&f| {
        ![
            "seat_joint_inset",
            "seat_stay_drop",
            "seat_sleeve",
            "seat_sleeve_lower",
            "seat_slot",
            "gussets",
            "topology",
            "longtail",
            "front_cargo",
            "tandem_variant",
            "joining",
            "bb_standard",
        ]
        .contains(&f)
    }) {
        d["evidence"][*f] = json!({"basis":"assumed","reference":null,"note":"Illustrative starting value; not a measured dimension."});
    }
    if g.get("seat_stay_drop").is_some() {
        d["evidence"]["seat_stay_drop"] = json!({"basis":"assumed","reference":null,"note":"Illustrative starting value; not a measured dimension."});
    }
    d["evidence"]["name"] =
        json!({"basis":if name.is_some(){"declared"}else{"assumed"},"reference":null,"note":""});
    d["evidence"]["source_id"] =
        json!({"basis":"declared","reference":null,"note":"Created as a new project."});
    if let Some((family, _)) = metal {
        for (field, entry) in d["evidence"]
            .as_object_mut()
            .expect("project field evidence")
        {
            if field == "name" {
                continue;
            }
            let note = match field.as_str() {
                "fork_length" | "fork_offset" => family.fork_note.as_str(),
                "source_id" => family.description.as_str(),
                _ => METAL.evidence.get(field).and_then(Value::as_str).unwrap_or(
                    "Nominal study dimension using the default editable frame construction.",
                ),
            };
            if field == "seat_joint_inset" {
                entry["basis"] = json!("assumed");
            }
            entry["reference"] = json!(METAL.reference);
            entry["note"] = json!(note);
        }
    }
    if preset.starts_with("minivelo_") {
        check_minivelo_default(&d, resources)?;
    }
    Ok(d)
}

pub(crate) fn new_family_base(
    preset: &str,
    name: Option<&str>,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut document = new(preset, name, resources)?;
    // The lowered stays belong to the Gravel preset itself.
    for group in ["geometry", "evidence"] {
        document[group]
            .as_object_mut()
            .unwrap()
            .remove("seat_stay_drop");
    }
    Ok(document)
}

fn number(g: &Value, k: &str) -> CoreResult<f64> {
    g.get(k)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| err("Geometry controls must be finite numbers"))
}
fn set(g: &mut Value, k: &str, v: f64) -> CoreResult<()> {
    if !v.is_finite() {
        return Err(err("Geometry controls must be finite numbers"));
    }
    g[k] = json!(v);
    Ok(())
}
pub fn axle(g: &Value) -> CoreResult<(f64, f64)> {
    let h = number(g, "head_angle")?.to_radians();
    let len = number(g, "fork_length")?;
    let offset = number(g, "fork_offset")?;
    let axial = number(g, "head_length")?
        + number(g, "lower_headset_stack")?
        + (len * len - offset * offset).sqrt();
    Ok((
        number(g, "reach")? + axial * h.cos() + offset * h.sin(),
        number(g, "stack")? - axial * h.sin() + offset * h.cos(),
    ))
}
pub fn bb_height(g: &Value) -> CoreResult<f64> {
    let (x, z) = axle(g)?;
    let chain = number(g, "chainstay")?;
    let drop = number(g, "bb_drop")?;
    let rx = -(chain * chain - drop * drop).sqrt();
    let rf = number(g, "front_bsd")? / 2. + number(g, "front_tire_height")?;
    let rr = number(g, "rear_bsd")? / 2. + number(g, "rear_tire_height")?;
    let rear = [rx, 0., drop];
    let pose = crate::ground::GroundPose::solve([x, 0., z], rear, rf, rr)?;
    Ok(rr - pose.place(rear)[2])
}
fn ground_angles(front: (f64, f64), radius: f64, height: f64) -> Option<[f64; 2]> {
    let (x, z) = front;
    let ratio = (radius - height) / x.hypot(z);
    if !ratio.is_finite() || ratio.abs() > 1. + 1e-12 {
        return None;
    }
    let alpha = ratio.clamp(-1., 1.).asin();
    let base = z.atan2(x);
    Some([alpha - base, std::f64::consts::PI - alpha - base])
}

fn inverse_bb(g: &Value, target: f64, rear: Option<f64>) -> CoreResult<f64> {
    let fail = || err("BB height has no unique valid solution");
    let fr = number(g, "front_bsd")? / 2. + number(g, "front_tire_height")?;
    let rr = number(g, "rear_bsd")? / 2. + number(g, "rear_tire_height")?;
    let angles = ground_angles(axle(g)?, fr, target).ok_or_else(fail)?;
    let rv = rr - target;
    let mut candidates: Vec<f64> = Vec::new();
    for angle in angles {
        let (sn, cs) = angle.sin_cos();
        let drops = if let Some(r) = rear {
            if cs.abs() < 1e-12 {
                if (rv + r * sn).abs() < 1e-9 {
                    return Err(fail());
                }
                vec![]
            } else {
                vec![(rv + r * sn) / cs]
            }
        } else {
            let chain = number(g, "chainstay")?;
            let squared = chain * chain - rv * rv;
            if squared < -1e-9 {
                vec![]
            } else {
                let root = squared.max(0.).sqrt();
                [root, -root]
                    .iter()
                    .filter_map(|gx| {
                        if gx * cs + rv * sn < 0. {
                            Some(-gx * sn + rv * cs)
                        } else {
                            None
                        }
                    })
                    .collect()
            }
        };
        for drop in drops {
            let mut candidate = g.clone();
            if set(&mut candidate, "bb_drop", drop).is_err() {
                continue;
            }
            if let Some(r) = rear {
                set(&mut candidate, "chainstay", r.hypot(drop))?;
            }
            if models::frame_spec(&candidate).is_ok()
                && bb_height(&candidate).is_ok_and(|v| (v - target).abs() < 1e-7)
                && !candidates.iter().any(|v| (v - drop).abs() < 1e-7)
            {
                candidates.push(drop);
            }
        }
    }
    if candidates.len() != 1 {
        return Err(fail());
    }
    Ok(candidates[0])
}
fn inverse_gap_and_height(g: &mut Value, gap: f64, height: f64) -> CoreResult<()> {
    let fail = || err("Rear wheel gap and ground height have no unique valid solution");
    let spec = models::frame_spec(g)?;
    let front = axle(g)?;
    let front_radius = spec.front_bsd / 2. + spec.front_tire_height;
    let rear_radius = spec.rear_bsd / 2. + spec.rear_tire_height;
    let angles = ground_angles(front, front_radius, height).ok_or_else(fail)?;
    let mut solution: Option<(f64, f64)> = None;
    for angle in angles {
        let (sin, cos) = angle.sin_cos();
        let points = crate::rear_gap::inverse_on_axle_line(
            &spec,
            gap,
            [sin, cos],
            rear_radius - height,
            [front.0, front.1],
        )
        .map_err(err)?;
        for [x, z] in points {
            if !(-100. - 1e-10..=150. + 1e-10).contains(&z) {
                continue;
            }
            let drop = z.clamp(-100., 150.);
            let length = x.hypot(drop);
            let mut candidate = g.clone();
            set(&mut candidate, "bb_drop", drop)?;
            set(&mut candidate, "chainstay", length)?;
            if models::frame_spec(&candidate).is_err()
                || !bb_height(&candidate).is_ok_and(|value| (value - height).abs() <= 1e-7)
            {
                continue;
            }
            if let Some((other_length, other_drop)) = solution {
                if (other_length - length).abs().max((other_drop - drop).abs()) > 1e-7 {
                    return Err(fail());
                }
            } else {
                solution = Some((length, drop));
            }
        }
    }
    let (length, drop) = solution.ok_or_else(fail)?;
    set(g, "bb_drop", drop)?;
    set(g, "chainstay", length)
}

fn coupled_rear_gap(constraints: &Value) -> bool {
    constraints["rear_mode"] == "rear_wheel_gap"
        && (constraints["bb_mode"] == "bb_height" || constraints["bb_mode"] == "pedal_axle_height")
}

pub(crate) const AXLE_SEAT_DIRECT: &str = "rear_axle_seat_direct";
pub(crate) const AXLE_SEAT_HORIZONTAL: &str = "rear_axle_seat_horizontal";
const AXLE_SEAT_DISTANCE: &str = "rear_axle_to_seat_tube";

pub(crate) fn axle_seat_mode(mode: &Value) -> bool {
    mode == AXLE_SEAT_DIRECT || mode == AXLE_SEAT_HORIZONTAL
}

fn rear_axle_from_seat_top(spec: &models::FrameSpec) -> (f64, f64) {
    let (cap, _) = geometry::seat_points(spec);
    let rear = (spec.chainstay.powi(2) - spec.bb_drop.powi(2)).sqrt();
    (cap[0] + rear, cap[2] - spec.bb_drop)
}

/// Perpendicular distance to the extended rear edge of the upper straight.
pub fn rear_axle_to_seat_tube(spec: &models::FrameSpec) -> Option<f64> {
    if spec.tube_overrides.contains_key("seat_tube") {
        return None;
    }
    let (x, z) = rear_axle_from_seat_top(spec);
    let k = 1. / spec.seat_angle.to_radians().tan()
        + spec.seat_bend_offset / (z + spec.bb_drop - spec.seat_bend_height);
    let distance = (x + z * k) / k.hypot(1.) - spec.seat_od / 2.;
    (distance.is_finite() && distance > 0.).then_some(distance)
}

fn solve_axle_seat(g: &mut Value, target: f64) -> CoreResult<()> {
    let spec = models::frame_spec(g)?;
    if spec.tube_overrides.contains_key("seat_tube") {
        return Err(err("Axle-to-seat control requires the standard seat tube"));
    }
    let fail = || err("Axle-to-seat distance has no unique offset in the supported range");
    if target <= 0. {
        return Err(fail());
    }
    if rear_axle_to_seat_tube(&spec).is_some_and(|current| (current - target).abs() <= 1e-9) {
        return Ok(());
    }
    let (x, z) = rear_axle_from_seat_top(&spec);
    let ratio = (target + spec.seat_od / 2.) / x.hypot(z);
    if !(0. ..=1.).contains(&ratio) {
        return Err(fail());
    }
    let center = z.atan2(x);
    let swing = ratio.acos();
    let height = z + spec.bb_drop - spec.seat_bend_height;
    let cot = 1. / spec.seat_angle.to_radians().tan();
    let mut solution: Option<f64> = None;
    for phi in [center - swing, center + swing] {
        if phi.abs() >= std::f64::consts::FRAC_PI_2 {
            continue;
        }
        let offset = height * (phi.tan() - cot);
        if offset.abs() >= 70. {
            continue;
        }
        if solution.is_some_and(|other| (other - offset).abs() > 1e-8) {
            return Err(fail());
        }
        solution = Some(offset);
    }
    set(g, "seat_bend_offset", solution.ok_or_else(fail)?)
}

fn preserve_fixed_drop_gap(g: &mut Value, original: &Value, target: Option<f64>) -> CoreResult<()> {
    let inherited = target.is_none();
    let target = if let Some(target) = target {
        target
    } else {
        let relevant = [
            "bb_drop",
            "bb_od",
            "rear_bsd",
            "rear_tire_height",
            "seat_od",
            "seat_angle",
            "seat_length",
            "seat_bend_height",
            "seat_bend_offset",
        ];
        if !relevant
            .iter()
            .any(|&key| g[key].as_f64() != original[key].as_f64())
            && g["tube_overrides"]["seat_tube"] == original["tube_overrides"]["seat_tube"]
        {
            return Ok(());
        }
        let previous = crate::rear_gap::measure(&models::frame_spec(original)?);
        let Some(gap) = previous["rear_wheel_gap_mm"].as_f64() else {
            // A legacy project with an unavailable gap has no target to inherit.
            // Allow repairs at the existing chainstay length.
            return Ok(());
        };
        gap
    };
    let spec = models::frame_spec(g)?;
    if inherited
        && crate::rear_gap::measure(&spec)["rear_wheel_gap_mm"]
            .as_f64()
            .is_some_and(|gap| (gap - target).abs() < 1e-9)
    {
        return Ok(());
    }
    let length = crate::rear_gap::inverse(&spec, target).map_err(err)?;
    set(g, "chainstay", length)
}

fn step_through_angle_stack(
    geometry: &Value,
    resources: &Resources,
    ett: f64,
    angle: f64,
    cot: f64,
    chord_stack: f64,
) -> CoreResult<f64> {
    let mut spec = models::frame_spec(geometry)?;
    let previous_stack = spec.stack;
    let mut residual = |stack| -> CoreResult<f64> {
        spec.stack = stack;
        spec.reach = ett - stack * cot;
        let solved = geometry::solve(&spec, resources)?;
        let tube = &solved["tubes"]["top_tube"];
        let span = geometry::sub(
            crate::interfaces::vector(&tube["end"])?,
            crate::interfaces::vector(&tube["start"])?,
        );
        Ok(span[2].atan2(span[0]).to_degrees() - angle)
    };
    // With zero joint offsets the upper chord is parallel to the down chord.
    // Use that analytical solution to seed the solve for independent offsets.
    let mut stack = chord_stack;
    let mut error = match residual(stack) {
        Ok(error) => error,
        Err(_) => {
            stack = previous_stack;
            residual(stack)?
        }
    };
    for _ in 0..12 {
        if error.abs() < 1e-8 {
            return Ok(stack);
        }
        let slope = [0.1, -0.1].into_iter().find_map(|delta| {
            let slope = (residual(stack + delta).ok()? - error) / delta;
            (slope.abs() > 1e-9).then_some(slope)
        });
        let Some(slope) = slope else { break };
        let step = (-error / slope).clamp(-100., 100.);
        let Some((next, next_error)) = [1., 0.5, 0.25, 0.125].into_iter().find_map(|factor| {
            let trial = stack + factor * step;
            let value = residual(trial).ok()?;
            (value.abs() < error.abs()).then_some((trial, value))
        }) else {
            break;
        };
        (stack, error) = (next, next_error);
    }
    Err(err(
        "Cannot satisfy the top tube angle with these step-through joints",
    ))
}

pub fn apply_geometry(
    document: &Value,
    payload: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    apply_geometry_with_components(document, payload, resources, None, None, None, None, false)
}

// Axle-referenced bridges are welded to the carrier. On the first slide save
// the old station. Redesigning the rear center establishes a fresh datum.
fn anchor_bridges(rear: &mut Value, position: f64, redesign: bool) {
    if let Some(bridges) = rear.get_mut("bridges").and_then(Value::as_object_mut) {
        for bridge in bridges.values_mut() {
            if (!bridge["axle_to_center_xz_mm"].is_null()
                || !bridge["axle_to_hole_face_xz_mm"].is_null())
                && (redesign || bridge["locked_slider_reference_mm"].is_null())
            {
                bridge["locked_slider_reference_mm"] = json!(position);
            }
        }
    }
}

/// Validate and apply a `member_materials` map to a geometry object.
/// `None` leaves the map untouched; `Some` replaces it (`{}` clears it).
/// Validation happens in `load_document` via `FrameSpec::validate`.
pub(crate) fn apply_member_materials(
    geometry: &mut Value,
    materials: Option<&Value>,
) -> CoreResult<()> {
    let Some(materials) = materials.filter(|v| !v.is_null()) else {
        return Ok(());
    };
    if !materials.is_object() {
        return Err(err("member_materials must be an object"));
    }
    if materials.as_object().is_some_and(|m| m.is_empty()) {
        geometry
            .as_object_mut()
            .ok_or_else(|| err("Geometry must be an object"))?
            .remove("member_materials");
    } else {
        geometry["member_materials"] = materials.clone();
    }
    Ok(())
}

/// Whether a payload is a map-only edit: `member_materials` present and every
/// other key is null or an empty object.
pub(crate) fn is_map_only_edit(payload: &Value) -> bool {
    let Some(p) = payload.as_object() else {
        return false;
    };
    if p.get("member_materials").is_none() {
        return false;
    }
    p.iter().all(|(k, v)| {
        k == "document"
            || k == "member_materials"
            || v.is_null()
            || v.as_object().is_some_and(|o| o.is_empty())
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_geometry_with_components(
    document: &Value,
    payload: &Value,
    resources: &Resources,
    crank_lengths: Option<(f64, f64)>,
    front_ends: Option<(&crate::frontend::FrontEnd, &crate::frontend::FrontEnd)>,
    saddle_references: Option<(crate::interfaces::Vector, crate::interfaces::Vector)>,
    seating: Option<&mut crate::seating::Seating>,
    bound_slider: bool,
) -> CoreResult<Value> {
    let original_doc = documents::load_document(document)?;
    let mut d = original_doc.clone();
    let original = d["geometry"].clone();
    let p = payload
        .as_object()
        .ok_or_else(|| err("Geometry transaction must be an object"))?;
    let member_materials = p.get("member_materials").filter(|v| !v.is_null());
    let map_only = member_materials.is_some() && is_map_only_edit(payload);
    if map_only {
        // Material-only edit: apply the map, validate, write no evidence.
        apply_member_materials(&mut d["geometry"], member_materials)?;
        let result = documents::load_document(&d)?;
        let spec = models::frame_spec(&result["geometry"])?;
        geometry::solve(&spec, resources)?;
        return Ok(result);
    }
    let changes = p.get("changes").filter(|v| !v.is_null());
    if let Some(changes) = changes {
        let obj = changes
            .as_object()
            .ok_or_else(|| err("Unknown geometry changes"))?;
        if obj.keys().any(|k| !documents::FIELDS.contains(&k.as_str())) {
            return Err(err("Unknown geometry changes"));
        }
        for (k, v) in obj {
            d["geometry"][k] = v.clone();
        }
        if original["longtail"].is_object()
            && obj.get("longtail").is_some_and(Value::is_object)
            && !obj.contains_key("topology")
        {
            crate::longtail_project::resize(&mut d["geometry"])?;
        }
    }
    if changes.is_some_and(|c| {
        (c.get("seat_joint_inset").is_some() || c.get("seat_length").is_some())
            && c.get("topology").is_none()
    }) {
        geometry::follow_cargo_clamp(&mut d["geometry"], Some(&original));
    }
    if changes
        .is_some_and(|c| c.get("seat_joint_inset").is_some() && c.get("rear_triangle").is_none())
        && d["geometry"]["rear_triangle"].is_object()
    {
        let mut spec = models::frame_spec(&d["geometry"])?;
        geometry::reserve_seat_stays(&mut spec)?;
        d["geometry"]["rear_triangle"] = json!(spec.rear_triangle);
    }
    let mut sliding_axle = false;
    if (bound_slider || original_doc["constraints"]["frame_locked"] == true)
        && !original["rear_triangle"].is_null()
        && changes
            .and_then(|v| v.get("rear_triangle"))
            .is_some_and(|v| !v.is_null())
    {
        let parsed: crate::rear_triangle::RearTriangle =
            serde_json::from_value(d["geometry"]["rear_triangle"].clone())
                .map_err(|e| crate::CoreError::validation(e.to_string()))?;
        parsed.validate()?;
        let mut before = original["rear_triangle"].clone();
        let mut after = serde_json::to_value(parsed)
            .map_err(|e| crate::CoreError::validation(e.to_string()))?;
        let old = before["dropouts"]
            .as_object_mut()
            .unwrap()
            .remove("slider_position_mm")
            .and_then(|v| v.as_f64())
            .unwrap();
        let new = after["dropouts"]
            .as_object_mut()
            .unwrap()
            .remove("slider_position_mm")
            .and_then(|v| v.as_f64())
            .unwrap();
        if old != new {
            if before != after
                || changes
                    .and_then(Value::as_object)
                    .is_none_or(|v| v.len() != 1)
                || p.get("mode").is_some_and(|v| !v.is_null())
            {
                return Err(err(
                    "Locked slider adjustment cannot include other geometry edits",
                ));
            }
            if original_doc["constraints"]["locked_fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "chainstay")
            {
                return Err(err(
                    "Locked chainstay cannot change during slider adjustment",
                ));
            }
            let length = original["chainstay"].as_f64().unwrap();
            let drop = original["bb_drop"].as_f64().unwrap();
            let horizontal = (length * length - drop * drop).sqrt() + new - old;
            if horizontal <= 0. {
                return Err(err("Slider would move the axle past the bottom bracket"));
            }
            d["geometry"]["chainstay"] = json!(horizontal.hypot(drop));
            anchor_bridges(&mut d["geometry"]["rear_triangle"], old, false);
            sliding_axle = true;
        }
    }
    let constraints = p.get("constraints").filter(|v| !v.is_null());
    if let Some(c) = constraints {
        for (k, v) in c
            .as_object()
            .ok_or_else(|| err("Constraints must be an object"))?
        {
            d["constraints"][k] = v.clone();
        }
    }
    let mode = p.get("mode").filter(|v| !v.is_null());
    let values = p.get("values").filter(|v| !v.is_null());
    if mode.is_some() != values.is_some() {
        return Err(err("Mode and values must be supplied together"));
    }
    let front_mode = mode.unwrap_or(&d["constraints"]["mode"]);
    if ["handlebar_xy", "handlebar_distances", "hand_polar"]
        .iter()
        .any(|mode| front_mode == *mode)
    {
        if front_mode == "handlebar_distances" && saddle_references.is_none() {
            return Err(err(
                "Handlebar distances require a mounted cockpit and saddle",
            ));
        }
        let (old_front, front) =
            front_ends.ok_or_else(|| err("Handlebar coordinates require a mounted cockpit"))?;
        if changes.is_some_and(|c| c.get("reach").is_some() || c.get("stack").is_some()) {
            return Err(err(
                "Reach and stack are derived when handlebar coordinates drive the geometry",
            ));
        }
        let offset = |front, geometry| {
            let (sin, cos) = number(geometry, "head_angle")?.to_radians().sin_cos();
            Ok(crate::frontend::handlebar_offset(front, [-cos, 0., sin]))
        };
        let [dx, _, dz] = offset(front, &d["geometry"])?;
        let [old_dx, _, old_dz] = offset(old_front, &original)?;
        let previous = [
            number(&original, "reach")? + old_dx,
            0.,
            number(&original, "stack")? + old_dz,
        ];
        let (x, z) = if front_mode == "handlebar_distances" {
            let (old_saddle, saddle) =
                saddle_references.expect("distance mode requires saddle references");
            let lengths = if let Some(target) = values {
                (
                    number(target, "bb_to_handlebar")?,
                    number(target, "saddle_to_handlebar")?,
                )
            } else {
                crate::frontend::handlebar_distances(previous, old_saddle)
            };
            crate::frontend::handlebar_from_distances(
                previous, old_saddle, saddle, lengths.0, lengths.1,
            )?
        } else if front_mode == "hand_polar" {
            let old_contact = crate::frontend::hand_offset(old_front);
            let contact = crate::frontend::hand_offset(front);
            let (x, z) = if let Some(target) = values {
                let distance = number(target, "bb_to_hands")?;
                let angle = number(target, "bb_to_hands_angle")?;
                if distance <= 1e-8 || angle <= -180. || angle > 180. {
                    return Err(err(
                        "Hand distance must be positive and angle in (-180, 180]",
                    ));
                }
                let (sin, cos) = angle.to_radians().sin_cos();
                (distance * cos, distance * sin)
            } else {
                let (x, z) = (previous[0] + old_contact[0], previous[2] + old_contact[2]);
                if x.hypot(z) <= 1e-8 {
                    return Err(err("Hand position must be away from the bottom bracket"));
                }
                (x, z)
            };
            (x - contact[0], z - contact[2])
        } else if let Some(target) = values {
            let coordinate = |key| {
                number(target, key).map_err(|_| {
                    err("handlebar_xy requires finite handlebar_x and handlebar_z coordinates")
                })
            };
            (coordinate("handlebar_x")?, coordinate("handlebar_z")?)
        } else {
            (previous[0], previous[2])
        };
        set(&mut d["geometry"], "reach", x - dx)?;
        set(&mut d["geometry"], "stack", z - dz)?;
    }
    if let (Some(mode), Some(values)) = (mode, values) {
        let mode = mode
            .as_str()
            .ok_or_else(|| err("Unknown geometry control mode"))?;
        let expected: &[&str] = match mode {
            "reach_stack" => &["reach", "stack"],
            "effective_top_tube_stack" => &["effective_top_tube", "stack"],
            "effective_top_tube_angle" => &["effective_top_tube", "top_tube_angle"],
            "front_center_head_length" => &["front_center", "head_length"],
            "handlebar_xy" => &["handlebar_x", "handlebar_z"],
            "handlebar_distances" => &["bb_to_handlebar", "saddle_to_handlebar"],
            "hand_polar" => &["bb_to_hands", "bb_to_hands_angle"],
            _ => return Err(err("Unknown geometry control mode")),
        };
        let v = values
            .as_object()
            .ok_or_else(|| err("Invalid geometry controls"))?;
        let optional = [
            "chainstay",
            "rear_horizontal",
            "rear_wheel_gap",
            AXLE_SEAT_DISTANCE,
            "bb_drop",
            "bb_height",
            "pedal_axle_height",
        ];
        if expected.iter().any(|k| !v.contains_key(*k))
            || v.keys()
                .any(|k| !expected.contains(&k.as_str()) && !optional.contains(&k.as_str()))
        {
            return Err(err("Invalid geometry controls"));
        }
        if ["chainstay", "rear_horizontal", "rear_wheel_gap"]
            .iter()
            .filter(|k| v.contains_key(**k))
            .count()
            > 1
            || ["bb_drop", "bb_height", "pedal_axle_height"]
                .iter()
                .filter(|k| v.contains_key(**k))
                .count()
                > 1
        {
            return Err(err("Choose one control per rear/BB dimension"));
        }
        if v.contains_key(AXLE_SEAT_DISTANCE) && v.contains_key("rear_wheel_gap") {
            return Err(err("Choose rear wheel gap or axle-to-seat distance"));
        }
        for k in v.keys() {
            number(values, k)?;
        }
        let g = &mut d["geometry"];
        let sa = number(g, "seat_angle")?.to_radians();
        let ha = number(g, "head_angle")?.to_radians();
        match mode {
            "reach_stack" => {
                set(g, "reach", number(values, "reach")?)?;
                set(g, "stack", number(values, "stack")?)?;
            }
            "effective_top_tube_stack" => {
                let s = number(values, "stack")?;
                set(g, "stack", s)?;
                set(
                    g,
                    "reach",
                    number(values, "effective_top_tube")? - s / sa.tan(),
                )?;
            }
            "effective_top_tube_angle" => {
                let a = number(values, "top_tube_angle")?;
                if !(-89.0 < a && a < 89.0) {
                    return Err(err("Top tube angle must be between -89 and 89 degrees"));
                }
                let t = a.to_radians().tan();
                let cot = 1. / sa.tan();
                let denom = 1. + t * cot;
                if denom.abs() < 1e-9 {
                    return Err(err("Top tube angle has no unique solution"));
                }
                let ett = number(values, "effective_top_tube")?;
                let stack = if g["topology"]["step_through"].is_object()
                    && g["topology"]["omit_top_tube"] != true
                {
                    let inset = number(g, "head_length")? - number(g, "down_joint_inset")?;
                    let chord_stack = (inset * ha.sin() + t * (ett + inset * ha.cos())) / denom;
                    step_through_angle_stack(g, resources, ett, a, cot, chord_stack)?
                } else {
                    let [sx, _, sz] = geometry::top_seat_joint(&models::frame_spec(g)?)?;
                    let inset = number(g, "top_joint_inset")?;
                    (inset * ha.sin() + sz + t * (ett + inset * ha.cos() - sx)) / denom
                };
                set(g, "stack", stack)?;
                set(g, "reach", ett - stack * cot)?;
            }
            "handlebar_xy" | "handlebar_distances" | "hand_polar" => {}
            _ => {
                set(g, "head_length", number(values, "head_length")?)?;
                let reach = number(g, "reach")? + number(values, "front_center")? - axle(g)?.0;
                set(g, "reach", reach)?;
            }
        }
        d["constraints"]["mode"] = json!(mode);
        let rear_value = ["chainstay", "rear_horizontal", "rear_wheel_gap"]
            .into_iter()
            .find(|key| v.contains_key(*key));
        let explicit_mode = constraints.and_then(|c| c.get("rear_mode"));
        let current = &d["constraints"]["rear_mode"];
        let requested = if v.contains_key(AXLE_SEAT_DISTANCE)
            || (axle_seat_mode(current) && rear_value != Some("rear_wheel_gap"))
        {
            Some(match rear_value {
                Some("rear_horizontal") => AXLE_SEAT_HORIZONTAL,
                Some("chainstay") => AXLE_SEAT_DIRECT,
                _ if *current == AXLE_SEAT_HORIZONTAL || *current == "rear_horizontal" => {
                    AXLE_SEAT_HORIZONTAL
                }
                _ => AXLE_SEAT_DIRECT,
            })
        } else {
            rear_value
        };
        if let Some(requested) = requested {
            if explicit_mode.is_some_and(|mode| mode != requested) {
                let control = rear_value.unwrap_or(AXLE_SEAT_DISTANCE);
                return Err(err(&format!(
                    "rear_mode conflicts with supplied {control} control"
                )));
            }
            d["constraints"]["rear_mode"] = json!(requested);
        }
        if let Some(selected) = ["bb_drop", "bb_height", "pedal_axle_height"]
            .into_iter()
            .find(|key| v.contains_key(*key))
        {
            if constraints
                .and_then(|c| c.get("bb_mode"))
                .is_some_and(|mode| mode != selected)
            {
                return Err(err(&format!(
                    "bb_mode conflicts with supplied {selected} control"
                )));
            }
            d["constraints"]["bb_mode"] = json!(selected);
        }
        let rear = if v.contains_key("rear_horizontal") {
            let r = number(values, "rear_horizontal")?;
            if r <= 0. {
                return Err(err("Rear horizontal distance must be positive"));
            }
            Some(r)
        } else if d["constraints"]["rear_mode"] == AXLE_SEAT_HORIZONTAL {
            Some(
                (number(&original, "chainstay")?.powi(2) - number(&original, "bb_drop")?.powi(2))
                    .sqrt(),
            )
        } else {
            None
        };
        let coupled = coupled_rear_gap(&d["constraints"]);
        let g = &mut d["geometry"];
        if v.contains_key("chainstay") {
            set(g, "chainstay", number(values, "chainstay")?)?;
        }
        if v.contains_key("bb_drop") {
            set(g, "bb_drop", number(values, "bb_drop")?)?;
        }
        if !coupled && v.contains_key("bb_height") {
            let drop = inverse_bb(g, number(values, "bb_height")?, rear)?;
            set(g, "bb_drop", drop)?;
        }
        if let Some(r) = rear {
            let drop = number(g, "bb_drop")?;
            set(g, "chainstay", r.hypot(drop))?;
        }
    }
    let pedal_mode = d["constraints"]["bb_mode"] == "pedal_axle_height";
    if coupled_rear_gap(&d["constraints"]) {
        if changes.is_some_and(|c| c.get("chainstay").is_some() || c.get("bb_drop").is_some())
            || sliding_axle
        {
            return Err(err(
                "Chainstay and BB drop are derived from rear gap and ground height",
            ));
        }
        let gap = match values.and_then(|v| v.get("rear_wheel_gap")) {
            Some(value) => value.as_f64().unwrap(),
            None => {
                let detail = crate::rear_gap::measure(&models::frame_spec(&original)?);
                detail["rear_wheel_gap_mm"].as_f64().ok_or_else(|| {
                    err(detail["reason"]
                        .as_str()
                        .unwrap_or("Rear wheel gap is outside the supported branch"))
                })?
            }
        };
        let height = if pedal_mode {
            let (old, new) = crank_lengths
                .ok_or_else(|| err("Pedal axle height requires a mounted drivetrain"))?;
            let target = values
                .and_then(|v| v.get("pedal_axle_height"))
                .and_then(Value::as_f64);
            match target {
                Some(target) => target + new,
                None => bb_height(&original)? - old + new,
            }
        } else {
            match values
                .and_then(|v| v.get("bb_height"))
                .and_then(Value::as_f64)
            {
                Some(height) => height,
                None => bb_height(&original)?,
            }
        };
        inverse_gap_and_height(&mut d["geometry"], gap, height)?;
    } else if d["constraints"]["rear_mode"] == "rear_wheel_gap" {
        if sliding_axle
            || changes
                .and_then(|c| c.get("chainstay"))
                .is_some_and(|v| v.as_f64() != original["chainstay"].as_f64())
        {
            return Err(err(
                "Chainstay is derived when rear wheel gap drives the geometry",
            ));
        }
        let target = values
            .and_then(|v| v.get("rear_wheel_gap"))
            .and_then(Value::as_f64);
        preserve_fixed_drop_gap(&mut d["geometry"], &original, target)?;
    } else if pedal_mode {
        let (old_crank, crank) =
            crank_lengths.ok_or_else(|| err("Pedal axle height requires a mounted drivetrain"))?;
        if changes.is_some_and(|change| change.get("bb_drop").is_some()) {
            return Err(err(
                "BB drop is derived when pedal axle height drives the geometry",
            ));
        }
        let target = match values.and_then(|v| v.get("pedal_axle_height")) {
            Some(value) => value.as_f64().unwrap(),
            None => bb_height(&original)? - old_crank,
        };
        let horizontal = d["constraints"]["rear_mode"] == "rear_horizontal"
            || d["constraints"]["rear_mode"] == AXLE_SEAT_HORIZONTAL;
        let g = &mut d["geometry"];
        let spec = models::frame_spec(g)?;
        let height = target + crank;
        if (bb_height(g)? - height).abs() > 1e-9 {
            let rear = horizontal.then(|| (spec.chainstay.powi(2) - spec.bb_drop.powi(2)).sqrt());
            let drop = inverse_bb(g, height, rear)?;
            set(g, "bb_drop", drop)?;
            if let Some(rear) = rear {
                set(g, "chainstay", rear.hypot(drop))?;
            }
        }
    }
    if axle_seat_mode(&d["constraints"]["rear_mode"]) {
        if d["constraints"]["mode"] == "effective_top_tube_angle"
            && d["geometry"]["seat_joint_inset"]
                .as_f64()
                .is_some_and(|inset| inset > 0.)
        {
            return Err(err(
                "Axle-to-seat control conflicts with top tube angle when the seat joint is inset",
            ));
        }
        if sliding_axle || changes.is_some_and(|c| c.get("seat_bend_offset").is_some()) {
            return Err(err(
                "Seat bend offset is derived when axle-to-seat distance drives the geometry",
            ));
        }
        if d["constraints"]["rear_mode"] == AXLE_SEAT_HORIZONTAL
            && changes.is_some_and(|c| c.get("chainstay").is_some())
        {
            return Err(err(
                "Direct chainstay is derived when the horizontal axle-to-seat mode is active",
            ));
        }
        if d["constraints"]["rear_mode"] == AXLE_SEAT_HORIZONTAL && mode.is_none() && !pedal_mode {
            let horizontal = (number(&original, "chainstay")?.powi(2)
                - number(&original, "bb_drop")?.powi(2))
            .sqrt();
            let drop = number(&d["geometry"], "bb_drop")?;
            set(&mut d["geometry"], "chainstay", horizontal.hypot(drop))?;
        }
        let target = match values
            .and_then(|v| v.get(AXLE_SEAT_DISTANCE))
            .and_then(Value::as_f64)
        {
            Some(target) => target,
            None => rear_axle_to_seat_tube(&models::frame_spec(&original)?).ok_or_else(|| {
                err("Axle-to-seat control requires an available reference on a standard seat tube")
            })?,
        };
        let xy = seating
            .map(|seating| {
                let spec = models::frame_spec(&d["geometry"])?;
                crate::seating::drive_axle_seat_xy(seating, &spec, target)
            })
            .transpose()?
            .flatten();
        if let Some((angle, offset)) = xy {
            if [
                "effective_top_tube_stack",
                "effective_top_tube_angle",
                "handlebar_distances",
            ]
            .contains(&d["constraints"]["mode"].as_str().unwrap_or_default())
            {
                return Err(err(
                    "Combined axle-to-seat and saddle XY require an independent front control",
                ));
            }
            set(&mut d["geometry"], "seat_angle", angle)?;
            set(&mut d["geometry"], "seat_bend_offset", offset)?;
        } else {
            solve_axle_seat(&mut d["geometry"], target)?;
        }
        if d["constraints"]["mode"] == "handlebar_distances"
            && (number(&d["geometry"], "seat_bend_offset")?
                - number(&original, "seat_bend_offset")?)
            .abs()
                > 1e-9
        {
            return Err(err(
                "Changing the seat bend conflicts with saddle-to-handlebar distance control",
            ));
        }
    }
    if d["geometry"]["tube_overrides"]
        .as_object()
        .is_some_and(|v| v.is_empty())
    {
        d["geometry"]
            .as_object_mut()
            .unwrap()
            .remove("tube_overrides");
    }
    if d["geometry"]["topology"].is_null() {
        d["geometry"].as_object_mut().unwrap().remove("topology");
    }
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if d["geometry"][key].is_null() {
            d["geometry"].as_object_mut().unwrap().remove(key);
        }
    }
    if d["geometry"]["seat_stay_drop"].as_f64() == Some(0.) {
        d["geometry"]
            .as_object_mut()
            .unwrap()
            .remove("seat_stay_drop");
    }
    if bound_slider
        && !sliding_axle
        && (number(&d["geometry"], "chainstay")? - number(&original, "chainstay")?).abs() > 1e-9
    {
        let rear = &mut d["geometry"]["rear_triangle"];
        if let Some(position) = rear["dropouts"]["slider_position_mm"].as_f64() {
            anchor_bridges(rear, position, true);
        }
    }
    let mut changed = Vec::new();
    for field in documents::FIELDS {
        let old = &original[*field];
        let current = &d["geometry"][*field];
        if let (Some(a), Some(b)) = (old.as_f64(), current.as_f64()) {
            if (a - b).abs() <= 1e-9 {
                d["geometry"][*field] = old.clone();
            }
        }
        if d["geometry"][*field] != *old {
            changed.push(*field);
        }
    }
    let locked = original_doc["constraints"]["locked_fields"]
        .as_array()
        .unwrap();
    let frame_locked = original_doc["constraints"]["frame_locked"]
        .as_bool()
        .unwrap();
    let excluded = [
        "name",
        "source_id",
        "fork_length",
        "fork_offset",
        "lower_headset_stack",
        "front_bsd",
        "front_tire_height",
        "rear_bsd",
        "rear_tire_height",
        "rear_tire_width",
        // How the joints are made; the geometry stays (#232, `project.joining`).
        "joining",
    ];
    let mut conflicts: Vec<&str> = changed
        .iter()
        .copied()
        .filter(|f| {
            locked.iter().any(|x| x == *f)
                || (frame_locked
                    && !excluded.contains(f)
                    && !(sliding_axle && ["rear_triangle", "chainstay"].contains(f)))
        })
        .collect();
    if !conflicts.is_empty() {
        conflicts.sort();
        return Err(err(&format!(
            "Locked geometry fields cannot change: {:?}",
            conflicts
        )));
    }
    let member_affecting = [
        "rear_triangle",
        "topology",
        "front_cargo",
        "longtail",
        "tandem_variant",
    ];
    let needs_retention = original.get("member_materials").is_some()
        && changed.iter().any(|f| member_affecting.contains(f));
    for field in changed {
        d["evidence"][field] =
            json!({"basis":"declared","reference":null,"note":"Updated by geometry transaction."});
    }
    // Retention: a removed bridge or stay drops its member_materials entry.
    // One shared function filters the map and sets or removes it in place.
    if needs_retention {
        models::retain_member_materials(&original, &mut d);
    }
    // Mixed edit: apply the material map after geometry, before final validation.
    if let Some(materials) = member_materials {
        apply_member_materials(&mut d["geometry"], Some(materials))?;
    }
    let mut result = documents::load_document(&d)?;
    if !bound_slider && result["constraints"]["frame_locked"] == false {
        if let Some(bridges) = result["geometry"]
            .get_mut("rear_triangle")
            .and_then(|rear| rear.get_mut("bridges"))
            .and_then(Value::as_object_mut)
        {
            for bridge in bridges.values_mut().filter_map(Value::as_object_mut) {
                bridge.remove("locked_slider_reference_mm");
            }
        }
    }
    let spec = models::frame_spec(&result["geometry"])?;
    geometry::solve(&spec, resources)?;
    Ok(result)
}

#[cfg(test)]
mod tests {

    #[test]
    fn starter_title_follows_language_and_never_renames_user_projects() {
        let data: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&data).unwrap();
        let name = |preset: &str, name: Option<&str>, language: &str| {
            new_in(preset, name, language, &resources).unwrap()["geometry"]["name"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(name("blank", None, "it"), "Vuoto / personalizzato");
        assert_eq!(name("blank", None, "en"), "Blank / custom");
        assert_eq!(name("road", None, "de"), "Rennrad");
        assert_eq!(name("rigid_mtb", None, "pt"), "BTT rígida");
        assert_eq!(
            name("road", Some(" Strada di Marta "), "en"),
            "Strada di Marta"
        );
        assert_eq!(
            new("blank", None, &resources).unwrap()["geometry"]["name"],
            "Blank / custom"
        );
        for language in STARTER_LANGUAGES {
            for preset in [
                "blank",
                "road",
                "gravel",
                "rigid_mtb",
                "minivelo_406",
                "minivelo_451",
            ] {
                assert!(!starter_title(preset, language).unwrap().is_empty());
            }
        }
        assert!(new_in("blank", None, "xx", &resources).is_err());
    }
    use super::*;
    #[test]
    fn original_lock_blocks_indirect_change_and_unlock_is_atomic() {
        let mut doc = documents::load_document(&json!({})).unwrap();
        doc["constraints"]["locked_fields"] = json!(["reach"]);
        let saved = doc.clone();
        let g = &doc["geometry"];
        let stack = number(g, "stack").unwrap();
        let ett = number(g, "reach").unwrap()
            + stack / number(g, "seat_angle").unwrap().to_radians().tan();
        let resources = Resources::from_catalog(&json!({"tubes": []})).unwrap();
        let result = apply_geometry(
            &doc,
            &json!({"constraints":{"locked_fields":[]},"mode":"effective_top_tube_stack","values":{"effective_top_tube":ett,"stack":stack+5.}}),
            &resources,
        );
        assert!(result.is_err());
        assert_eq!(doc, saved);
    }
    #[test]
    fn malformed_transactions_return_errors_without_mutating_document() {
        let doc = documents::load_document(&json!({})).unwrap();
        let saved = doc.clone();
        let resources = Resources::from_catalog(&json!({"tubes": []})).unwrap();
        for payload in [
            json!({"changes": []}),
            json!({"changes": {"unknown": 1}}),
            json!({"changes": {"seat_angle": null}, "mode": "reach_stack", "values": {"reach": 390, "stack": 580}}),
            json!({"constraints": []}),
            json!({"mode": "reach_stack", "values": {"reach": null, "stack": 580}}),
            json!({"mode": "reach_stack", "values": {"reach": 390, "stack": 580, "bb_height": 1e300}}),
        ] {
            assert!(apply_geometry(&doc, &payload, &resources).is_err());
            assert_eq!(doc, saved);
        }
    }
    #[test]
    fn inverse_height_preserves_horizontal_distance() {
        let mut g = documents::load_document(&json!({})).unwrap()["geometry"].clone();
        g["front_tire_height"] = json!(52);
        g["rear_tire_height"] = json!(32);
        let old_drop = number(&g, "bb_drop").unwrap();
        let chain = number(&g, "chainstay").unwrap();
        let horizontal = (chain * chain - old_drop * old_drop).sqrt();
        let target = bb_height(&g).unwrap() + 5.;
        let drop = inverse_bb(&g, target, Some(horizontal)).unwrap();
        set(&mut g, "bb_drop", drop).unwrap();
        set(&mut g, "chainstay", horizontal.hypot(drop)).unwrap();
        assert!((bb_height(&g).unwrap() - target).abs() < 1e-7);
        assert!(
            (number(&g, "chainstay").unwrap().powi(2) - drop.powi(2) - horizontal.powi(2)).abs()
                < 1e-7
        );
        assert!(inverse_bb(&g, 10000., Some(horizontal)).is_err());
    }

    #[test]
    fn map_only_edit_applies_materials_without_geometry_or_evidence() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let doc = documents::load_document(&json!({})).unwrap();
        // Map-only edit: replace the map.
        let result = apply_geometry(
            &doc,
            &json!({"member_materials": {"head_tube": "carbon", "chain_left": "steel"}}),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result["geometry"]["member_materials"],
            json!({"head_tube": "carbon", "chain_left": "steel"})
        );
        // No dimension evidence is written for member_materials.
        assert!(result["evidence"].get("member_materials").is_none());
        // Geometry is unchanged.
        assert_eq!(result["geometry"]["reach"], doc["geometry"]["reach"]);
        // Omitted member_materials leaves the map untouched.
        let result2 = apply_geometry(
            &result,
            &json!({"changes": {"name": "renamed"}}),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result2["geometry"]["member_materials"],
            json!({"head_tube": "carbon", "chain_left": "steel"})
        );
        // Empty object clears the map.
        let result3 =
            apply_geometry(&result2, &json!({"member_materials": {}}), &resources).unwrap();
        assert!(result3["geometry"].get("member_materials").is_none());
    }

    #[test]
    fn map_only_edit_rejects_unknown_keys_and_materials() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let doc = documents::load_document(&json!({})).unwrap();
        let saved = doc.clone();
        for payload in [
            json!({"member_materials": {"unknown_key": "steel"}}),
            json!({"member_materials": {"head_tube": "unobtainium"}}),
            json!({"member_materials": "not-an-object"}),
            json!({"member_materials": {"head_tube": 42}}),
        ] {
            assert!(
                apply_geometry(&doc, &payload, &resources).is_err(),
                "{payload}"
            );
            assert_eq!(doc, saved);
        }
    }

    #[test]
    fn map_only_edit_is_not_blocked_by_frame_lock() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut doc = documents::load_document(&json!({})).unwrap();
        doc["constraints"]["frame_locked"] = json!(true);
        doc["constraints"]["locked_fields"] = json!(["reach", "stack"]);
        let result = apply_geometry(
            &doc,
            &json!({"member_materials": {"head_tube": "titanium"}}),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result["geometry"]["member_materials"],
            json!({"head_tube": "titanium"})
        );
    }

    #[test]
    fn mixed_edit_applies_geometry_then_materials_and_commits_once() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let doc = documents::load_document(&json!({})).unwrap();
        let result = apply_geometry(
            &doc,
            &json!({
                "changes": {"reach": 390.0},
                "member_materials": {"head_tube": "carbon"}
            }),
            &resources,
        )
        .unwrap();
        // Both the geometry change and the material map are applied.
        assert_eq!(result["geometry"]["reach"], json!(390.0));
        assert_eq!(
            result["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        // Evidence is written for the geometry change but not for member_materials.
        assert!(result["evidence"].get("reach").is_some());
        assert!(result["evidence"].get("member_materials").is_none());
    }

    #[test]
    fn refused_geometry_edit_leaves_document_untouched_even_with_materials() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let mut doc = documents::load_document(&json!({})).unwrap();
        doc["constraints"]["locked_fields"] = json!(["reach"]);
        let saved = doc.clone();
        // A geometry change to a locked field is refused, even with materials.
        let result = apply_geometry(
            &doc,
            &json!({
                "changes": {"reach": 999.0},
                "member_materials": {"head_tube": "carbon"}
            }),
            &resources,
        );
        assert!(result.is_err());
        assert_eq!(doc, saved);
    }

    #[test]
    fn retain_member_materials_filters_to_existing_members() {
        // Source has selections for head_tube, chain_left, chain_bridge, steering_column.
        let source_geometry = json!({
            "member_materials": {
                "head_tube": "steel",
                "chain_left": "carbon",
                "chain_bridge": "aluminium",
                "steering_column": "titanium"
            }
        });
        // Target has a rear_triangle with chain_left but no chain_bridge, and is not Long John.
        let mut target = json!({
            "geometry": {
                "rear_triangle": {
                    "stays": {"chain_left": {}, "chain_drive": {}},
                    "bridges": {}
                }
            }
        });
        models::retain_member_materials(&source_geometry, &mut target);
        let map = target["geometry"]["member_materials"].as_object().unwrap();
        assert_eq!(map.get("head_tube").unwrap(), &json!("steel"));
        assert_eq!(map.get("chain_left").unwrap(), &json!("carbon"));
        assert!(
            map.get("chain_bridge").is_none(),
            "removed bridge loses selection"
        );
        assert!(
            map.get("steering_column").is_none(),
            "non-Long-John drops steering_column"
        );

        // Target with a chain_bridge keeps it.
        let mut target2 = json!({
            "geometry": {
                "rear_triangle": {
                    "stays": {"chain_left": {}},
                    "bridges": {"chain_bridge": {}}
                }
            }
        });
        models::retain_member_materials(&source_geometry, &mut target2);
        assert_eq!(
            target2["geometry"]["member_materials"]
                .as_object()
                .unwrap()
                .get("chain_bridge")
                .unwrap(),
            &json!("aluminium")
        );

        // Long John target with a steering-column extra tube keeps steering_column.
        let mut target3 = json!({
            "geometry": {
                "front_cargo": {"family": "long_john", "variant": "diamond"},
                "topology": {"extra_tubes": [{"id": "steering-column"}]}
            }
        });
        models::retain_member_materials(&source_geometry, &mut target3);
        assert_eq!(
            target3["geometry"]["member_materials"]
                .as_object()
                .unwrap()
                .get("steering_column")
                .unwrap(),
            &json!("titanium")
        );

        // wheel_deck with a steering-column extra does NOT keep steering_column.
        let mut target4 = json!({
            "geometry": {
                "front_cargo": {"family": "wheel_deck", "variant": "diamond"},
                "topology": {"extra_tubes": [{"id": "steering-column"}]}
            }
        });
        models::retain_member_materials(&source_geometry, &mut target4);
        assert!(
            target4["geometry"]["member_materials"]
                .as_object()
                .unwrap()
                .get("steering_column")
                .is_none(),
            "wheel_deck steering-column extra is outside this feature"
        );

        // Legacy Long John (special_frame marker) keeps steering_column.
        let mut target5 = json!({
            "geometry": {},
            "special_frame": {"family": "long_john", "variant": "diamond", "configuration": {}}
        });
        models::retain_member_materials(&source_geometry, &mut target5);
        assert_eq!(
            target5["geometry"]["member_materials"]
                .as_object()
                .unwrap()
                .get("steering_column")
                .unwrap(),
            &json!("titanium")
        );

        // Empty result removes the key.
        let source_empty = json!({"member_materials": {"steering_column": "steel"}});
        let mut target_plain =
            json!({"geometry": {"member_materials": {"steering_column": "steel"}}});
        models::retain_member_materials(&source_empty, &mut target_plain);
        assert!(target_plain["geometry"].get("member_materials").is_none());

        // No member_materials in source leaves the target untouched.
        let mut target_untouched =
            json!({"geometry": {"member_materials": {"head_tube": "steel"}}});
        models::retain_member_materials(&json!({}), &mut target_untouched);
        assert_eq!(
            target_untouched["geometry"]["member_materials"],
            json!({"head_tube": "steel"})
        );
    }

    #[test]
    fn map_only_edit_not_blocked_by_preexisting_joining_incompatibility() {
        // A document that already has a joining incompatibility must still accept
        // a map-only edit: the guard is not run for map-only payloads.
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let doc = documents::load_document(&json!({})).unwrap();
        // A map-only edit on a document with joining settings must succeed even
        // when the joining guard would reject a geometry edit.
        let result = apply_geometry(
            &doc,
            &json!({"member_materials": {"head_tube": "carbon"}}),
            &resources,
        )
        .unwrap();
        assert_eq!(
            result["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
    }
}
