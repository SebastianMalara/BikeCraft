//! Tube-relative cable fittings and explicit centerlines with circular bends.
use crate::{
    accessories::Host,
    interfaces::{add, cross, distance, scale, unit, vector, Vector},
    models::FrameSpec,
    placement::{migrated, Basis, Placement, Surface},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::f64::consts::PI;

const EPSILON: f64 = 1e-7;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CableLayout {
    guides: Vec<Guide>,
    routes: Vec<Route>,
    /// The user's marks (#229): a tube sealed (true) or open (false) for
    /// venting, overriding the inference; absent tubes are inferred.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    sealed_tubes: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Guide {
    id: String,
    tube: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    distance_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clock_deg: Option<f64>,
    /// The shared placement (#225); replaces reference, distance and clock.
    #[serde(skip_serializing_if = "Option::is_none")]
    placement: Option<Placement>,
    kind: String,
    length_mm: f64,
    width_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    opening_mm: Option<f64>,
    channels: u8,
    stand_off_mm: f64,
    /// What a port is for: cable (default), grommet, electronic, vent or drain (#226).
    #[serde(skip_serializing_if = "Option::is_none")]
    fitting: Option<String>,
    /// The catalogue feature preset this fitting started from.
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<String>,
    /// A port's drilling tool (#227): axis, tilts and slot shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<PortTool>,
}

/// How a port is drilled or milled (#227). The tool starts from the surface
/// normal (or the radial direction), leans by `tilt_along_deg` toward the
/// member end and by `tilt_side_deg` in the positive angular sense; the slot
/// (`length_mm` × `width_mm` of the port) turns by `slot_angle_deg` from the
/// member direction about the tool axis, with `end_radius_mm` corners (half
/// the width, a full round end, by default).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct PortTool {
    axis: String,
    tilt_along_deg: f64,
    tilt_side_deg: f64,
    slot_angle_deg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_radius_mm: Option<f64>,
}

impl Default for PortTool {
    fn default() -> Self {
        Self {
            axis: "normal".into(),
            tilt_along_deg: 0.,
            tilt_side_deg: 0.,
            slot_angle_deg: 0.,
            end_radius_mm: None,
        }
    }
}

impl Default for Guide {
    fn default() -> Self {
        Self {
            id: String::new(),
            tube: "down_tube".into(),
            reference: Some("start".into()),
            distance_mm: Some(130.),
            clock_deg: Some(0.),
            placement: None,
            kind: "guide".into(),
            length_mm: 12.,
            width_mm: 5.,
            opening_mm: None,
            channels: 1,
            stand_off_mm: 1.,
            fitting: None,
            preset: None,
            tool: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Route {
    id: String,
    #[serde(default = "other")]
    purpose: String,
    #[serde(default = "unspecified", skip_serializing_if = "is_unspecified")]
    routing: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    internal_spans: Vec<InternalSpan>,
    #[serde(default = "default_diameter")]
    diameter_mm: f64,
    #[serde(default = "default_radius")]
    bend_radius_mm: f64,
    waypoints: Vec<Waypoint>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct InternalSpan {
    entry: String,
    exit: String,
}

fn unspecified() -> String {
    "unspecified".into()
}
fn is_unspecified(mode: &str) -> bool {
    mode == "unspecified"
}

fn span_indices(route: &Route, ports: &HashSet<&str>) -> CoreResult<Vec<(usize, usize)>> {
    if route.routing != "mixed"
        || route.internal_spans.is_empty()
        || route.internal_spans.len() > 15
    {
        return Err(CoreError::validation(
            "Only mixed routing requires internal spans.",
        ));
    }
    let index = |id: &str| {
        let mut indices = route
            .waypoints
            .iter()
            .enumerate()
            .filter_map(|(i, w)| matches!(w, Waypoint::Guide(g) if g.guide == id).then_some(i));
        let first = indices.next();
        first
            .filter(|_| ports.contains(id) && indices.next().is_none())
            .ok_or_else(|| {
                CoreError::validation("Each transition must reference one unique port waypoint.")
            })
    };
    let mut result = Vec::new();
    for span in &route.internal_spans {
        let start = index(&span.entry)?;
        let end = index(&span.exit)?;
        if start >= end || result.last().is_some_and(|&(_, prior)| start <= prior) {
            return Err(CoreError::validation(
                "Internal spans must be ordered, separate and nonempty.",
            ));
        }
        result.push((start, end));
    }
    if result == [(0, route.waypoints.len() - 1)] {
        return Err(CoreError::validation(
            "Mixed routing needs an external section.",
        ));
    }
    Ok(result)
}

fn other() -> String {
    "other".into()
}

fn default_diameter() -> f64 {
    4.
}

fn default_radius() -> f64 {
    30.
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
enum Waypoint {
    Position(Vector),
    Guide(GuidePoint),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct GuidePoint {
    guide: String,
    #[serde(default = "first_channel")]
    channel: u8,
}

impl Guide {
    /// The effective placement and the basis its angle is measured in.
    fn placement(&self) -> (Placement, Basis) {
        match &self.placement {
            Some(placement) => (placement.clone(), Basis::Top),
            None => (
                Placement::legacy(
                    self.reference.as_deref().unwrap_or("start"),
                    self.distance_mm.unwrap_or(130.),
                    self.clock_deg.unwrap_or(0.),
                ),
                Basis::LegacyGuide,
            ),
        }
    }

    fn settle(&mut self) -> CoreResult<()> {
        if self.placement.is_some() {
            let base = Self::default();
            if (self.reference.is_some() && self.reference != base.reference)
                || (self.distance_mm.is_some() && self.distance_mm != base.distance_mm)
                || (self.clock_deg.is_some() && self.clock_deg != base.clock_deg)
            {
                return Err(CoreError::validation(
                    "Use either placement or reference, distance_mm and clock_deg.",
                ));
            }
            (self.reference, self.distance_mm, self.clock_deg) = (None, None, None);
        }
        Ok(())
    }
}

/// A resolved guide's angle in the port schedule's legacy clock: 0 on the
/// drive side, positive towards the top (`Basis::LegacyGuide`), so the column
/// never mixes it with a placement's angle from the top.
pub fn schedule_clock(placement: &Value) -> Option<f64> {
    use crate::geometry::{dot, sub};
    let (t, r) = (
        vector(&placement["tangent"]).ok()?,
        vector(&placement["radial"]).ok()?,
    );
    let drive = unit(sub([0., -1., 0.], scale(t, dot(t, [0., -1., 0.])))).ok()?;
    let upper = cross(t, drive);
    let upper = if upper[2] < 0. {
        scale(upper, -1.)
    } else {
        upper
    };
    Some(dot(r, upper).atan2(dot(r, drive)).to_degrees())
}

fn first_channel() -> u8 {
    1
}

fn vent_or_drain(g: &Guide) -> bool {
    matches!(g.fitting.as_deref(), Some("vent" | "drain"))
}

/// Where a guide record would sit, checked like a saved one but without its
/// solids or port opening: station, surface point and, on the shell, the
/// tube footprints. The venting proposals (#229) need no more.
pub(crate) fn place_one(record: &Value, geometry: &Value, spec: &FrameSpec) -> CoreResult<Value> {
    let guide: Guide = serde_json::from_value(record.clone())
        .map_err(|err| CoreError::validation(err.to_string()))?;
    let layout = CableLayout {
        guides: vec![guide],
        ..CableLayout::default()
    };
    layout.validate()?;
    let g = &layout.guides[0];
    let host = Host::for_member(&g.tube, geometry, spec, &Value::Null)?;
    let (placement, basis) = g.placement();
    let (station, _, _) = placement.station(&host, &g.tube, basis, geometry, spec)?;
    let half = g.length_mm / 2.;
    if station < half || station > host.length() - half {
        return Err(CoreError::geometry(
            "The hole exceeds the usable tube length.",
        ));
    }
    let at = placement.surface(&host, station, basis)?;
    let mut out = json!({"tube":g.tube,"station_mm":station,"surface_mm":at.point});
    if g.tube == "bb_shell" {
        out["shell_footprints"] =
            crate::bb_shell::footprints(at.point, half.max(g.width_mm / 2.), geometry, spec);
    }
    Ok(out)
}

fn valid_id(id: &str) -> bool {
    let mut chars = id.bytes();
    id.len() <= 32
        && chars.next().is_some_and(|b| b.is_ascii_lowercase())
        && chars.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn within(values: &[(f64, f64, f64)]) -> bool {
    values.iter().all(|&(v, lo, hi)| (lo..=hi).contains(&v))
}

impl CableLayout {
    pub(crate) fn apply(current: Option<&Self>, changes: &Value) -> CoreResult<Option<Self>> {
        if changes.is_null() {
            return Ok(None);
        }
        let mut values = json!(current.cloned().unwrap_or_default());
        for (name, value) in changes
            .as_object()
            .ok_or_else(|| CoreError::validation("Expected cable layout changes or null"))?
        {
            values[name] = value.clone();
        }
        let mut layout: Self =
            serde_json::from_value(values).map_err(|err| CoreError::validation(err.to_string()))?;
        layout.settle()?;
        layout.validate()?;
        Ok(Some(layout))
    }

    /// Drop legacy guide fields where a placement replaces them.
    pub(crate) fn settle(&mut self) -> CoreResult<()> {
        self.guides.iter_mut().try_for_each(Guide::settle)
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        let mut ids = HashSet::new();
        if self.guides.len() > 32 || self.guides.iter().any(|g| !ids.insert(&g.id)) {
            return Err(CoreError::validation(
                "Cable guides require unique IDs and at most 32 entries.",
            ));
        }
        if self
            .sealed_tubes
            .keys()
            .any(|tube| !crate::venting::markable(tube))
        {
            return Err(CoreError::validation(
                "Only the frame tubes and stays can be marked sealed or open.",
            ));
        }
        ids.clear();
        if self.routes.len() > 12 || self.routes.iter().any(|r| !ids.insert(&r.id)) {
            return Err(CoreError::validation(
                "Cable routes require unique IDs and at most 12 entries.",
            ));
        }
        for g in &self.guides {
            if !valid_id(&g.id)
                || !matches!(
                    g.tube.as_str(),
                    "down_tube"
                        | "top_tube"
                        | "seat_tube"
                        | "head_tube"
                        | "chain_left"
                        | "chain_drive"
                        | "seat_left"
                        | "seat_drive"
                        | "bb_shell"
                )
                || !matches!(g.reference.as_deref(), None | Some("start" | "end"))
                || !matches!(g.kind.as_str(), "guide" | "stop" | "port" | "clip")
                || !(1..=4).contains(&g.channels)
                || !within(&[
                    (g.distance_mm.unwrap_or(0.), 0., 2000.),
                    (g.clock_deg.unwrap_or(0.), -180., 180.),
                    // A vent or drain is a small round hole, 2 mm and up (#229).
                    (g.length_mm, if vent_or_drain(g) { 2. } else { 3. }, 60.),
                    (g.width_mm, 2., 15.),
                    (g.stand_off_mm, 0., 20.),
                ])
            {
                return Err(CoreError::validation("Invalid cable guide parameters."));
            }
            if (g.kind == "clip") != g.opening_mm.is_some()
                || g.opening_mm.is_some_and(|v| !(v > 0. && v < g.width_mm))
            {
                return Err(CoreError::validation(
                    "A clip needs an opening smaller than its bore; only clips have openings.",
                ));
            }
            if g.kind == "port" && (g.channels != 1 || g.length_mm < g.width_mm) {
                return Err(CoreError::validation(
                    "A cable port needs one channel and a length at least its width.",
                ));
            }
            if let Some(placement) = &g.placement {
                placement.validate()?;
            } else if g.tube == "bb_shell" {
                return Err(CoreError::validation(crate::accessories::SHELL_PLACEMENT));
            }
            if let Some(t) = &g.tool {
                if g.kind != "port"
                    || !matches!(t.axis.as_str(), "normal" | "radial")
                    || !within(&[
                        (t.tilt_along_deg, -60., 60.),
                        (t.tilt_side_deg, -60., 60.),
                        (t.slot_angle_deg, -90., 90.),
                        (
                            t.end_radius_mm.unwrap_or(g.width_mm / 2.),
                            0.,
                            g.width_mm / 2.,
                        ),
                    ])
                {
                    return Err(CoreError::validation(
                        "Only ports take a tool: normal or radial axis, tilts within ±60°, slot angle within ±90° and an end radius up to half the width.",
                    ));
                }
            }
            if !matches!(
                (g.kind.as_str(), g.fitting.as_deref()),
                (_, None | Some("cable"))
                    | ("port", Some("grommet" | "electronic" | "vent" | "drain"))
            ) || g
                .preset
                .as_ref()
                .is_some_and(|p| !crate::accessories::valid_preset(p))
            {
                return Err(CoreError::validation(
                    "Only ports take a grommet, electronic, vent or drain fitting.",
                ));
            }
        }
        let ports = self
            .guides
            .iter()
            .filter(|g| g.kind == "port")
            .map(|g| g.id.as_str())
            .collect();
        let holes: HashSet<&str> = self
            .guides
            .iter()
            .filter(|g| matches!(g.fitting.as_deref(), Some("vent" | "drain")))
            .map(|g| g.id.as_str())
            .collect();
        if self.routes.iter().any(|r| {
            r.waypoints
                .iter()
                .any(|w| matches!(w, Waypoint::Guide(p) if holes.contains(p.guide.as_str())))
        }) {
            return Err(CoreError::validation(
                "A cable route cannot pass through a vent or drain hole.",
            ));
        }
        for r in &self.routes {
            if !valid_id(&r.id)
                || !matches!(
                    r.purpose.as_str(),
                    "front_shift"
                        | "rear_shift"
                        | "dropper"
                        | "rear_brake"
                        | "front_brake"
                        | "motor"
                        | "other"
                )
                || !matches!(
                    r.routing.as_str(),
                    "unspecified" | "external" | "internal" | "mixed" | "clip_on"
                )
                || !within(&[(r.diameter_mm, 1., 12.), (r.bend_radius_mm, 5., 200.)])
                || !(2..=32).contains(&r.waypoints.len())
                || r.waypoints.iter().any(|p| match p {
                    Waypoint::Position(point) => {
                        point.iter().any(|x| !(-2000. ..=2000.).contains(x))
                    }
                    Waypoint::Guide(point) => {
                        !valid_id(&point.guide) || !(1..=4).contains(&point.channel)
                    }
                })
            {
                return Err(CoreError::validation("Invalid cable route parameters."));
            }
            if r.routing == "mixed" || !r.internal_spans.is_empty() {
                span_indices(r, &ports)?;
            }
            // A clip-on line runs outside the tubes on bolt-on clips: no port, no brazed fitting.
            if r.routing == "clip_on"
                && r.waypoints.iter().any(|w| {
                    matches!(w, Waypoint::Guide(p) if self.guides.iter().any(|g| g.id == p.guide && g.kind != "clip"))
                })
            {
                return Err(CoreError::validation(
                    "A clip-on line can reference only clips.",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn resolve(&self, geometry: &Value, spec: &FrameSpec) -> CoreResult<Value> {
        let guides: Vec<_> = self
            .guides
            .iter()
            .map(|g| resolve_guide(g, geometry, spec, false))
            .collect::<CoreResult<_>>()?;
        let routes: Vec<_> = self
            .routes
            .iter()
            .map(|r| resolve_route(r, &guides))
            .collect::<CoreResult<_>>()?;
        let primitives: Vec<_> = guides
            .iter()
            .flat_map(|g| g["primitives"].as_array().unwrap())
            .collect();
        let drillings: Vec<_> = self.guides.iter().zip(&guides).filter(|(g, _)| g.kind == "port").map(|(port, g)| {
            let routes: Vec<_> = self.routes.iter().filter(|r| r.waypoints.iter().any(|w| matches!(w, Waypoint::Guide(p) if p.guide == port.id)))
                .map(|r| json!({"id":r.id, "purpose":r.purpose, "routing":r.routing})).collect();
            json!({"id":port.id, "tube":port.tube, "station_mm":g["station_mm"], "width_mm":port.width_mm,
                "length_mm":port.length_mm, "port_status":g["port_status"], "clock_deg":port.clock_deg,
                "angle_deg":g["placement"]["angle_deg"], "fitting":port.fitting.as_deref().unwrap_or("cable"),
                "preset":port.preset, "routes":routes, "tool":g["tool"]})
        }).collect();
        Ok(
            json!({"drillings":drillings, "guides":guides, "routes":routes, "primitives":primitives}),
        )
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sweep {
    moving_waypoints: BTreeMap<String, Vec<usize>>,
    from_deg: f64,
    to_deg: f64,
    step_deg: f64,
    include_frame_bottles: bool,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            moving_waypoints: BTreeMap::new(),
            from_deg: -70.,
            to_deg: 70.,
            step_deg: 10.,
            include_frame_bottles: false,
        }
    }
}

pub(crate) fn steering_sweep(
    document: &Value,
    solved: &Value,
    configuration: &Value,
) -> CoreResult<Value> {
    let invalid =
        |message: String| CoreError::new("validation_error", "/payload/configuration", message);
    let layout: CableLayout = serde_json::from_value(document["cables"].clone())
        .map_err(|_| CoreError::geometry("Cable steering requires a declared cable layout."))?;
    let study: Sweep = serde_json::from_value(configuration.clone())
        .map_err(|_| invalid("Invalid cable steering configuration.".into()))?;
    if !within(&[
        (study.from_deg, -70., 70.),
        (study.to_deg, -70., 70.),
        (study.step_deg, 1., 35.),
    ]) || study.from_deg >= study.to_deg
        || study.moving_waypoints.is_empty()
    {
        return Err(invalid(
            "Cable steering requires an increasing interval in ±70°, a 1–35° step and moving waypoints.".into(),
        ));
    }
    for (id, indices) in &study.moving_waypoints {
        let route = layout
            .routes
            .iter()
            .find(|route| &route.id == id)
            .ok_or_else(|| invalid(format!("Unknown moving cable route {id}.")))?;
        let unique: HashSet<_> = indices.iter().collect();
        if indices.is_empty()
            || unique.len() != indices.len()
            || indices.iter().any(|index| {
                !matches!(
                    index.checked_sub(1).and_then(|i| route.waypoints.get(i)),
                    Some(Waypoint::Position(_))
                )
            })
        {
            return Err(invalid(format!(
                "Cable route {id} requires distinct one-based indices of free waypoints."
            )));
        }
    }

    let geometry = &solved["geometry"];
    let origin = vector(&geometry["points"]["head_top"])?;
    let axis = vector(&geometry["steering_axis"])?;
    let guides = solved["cables"]["guides"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Missing resolved cable guides."))?;
    let span = study.to_deg - study.from_deg;
    let count = (span / study.step_deg).ceil().max(1.) as u32;
    let spacing = span / f64::from(count);
    let angles: Vec<_> = (0..count)
        .map(|i| study.from_deg + f64::from(i) * spacing)
        .chain(std::iter::once(study.to_deg))
        .collect();
    let bottles = if study.include_frame_bottles {
        fixed_bottles(document, solved)?
    } else {
        Vec::new()
    };
    let workload: usize = layout
        .routes
        .iter()
        .filter(|route| study.moving_waypoints.contains_key(&route.id))
        .map(|route| route.waypoints.len() * 2 * 33)
        .sum::<usize>()
        * angles.len()
        * bottles.len();
    if workload > 1_000_000 {
        return Err(invalid("Bottle clearance study exceeds 1000000 distance evaluations; reduce routes, poses or bottles.".into()));
    }
    let mut routes = Vec::new();
    for route in &layout.routes {
        let Some(indices) = study.moving_waypoints.get(&route.id) else {
            continue;
        };
        let mut bounds: Option<[[f64; 3]; 2]> = None;
        let mut poses = Vec::new();
        let mut feasible = 0;
        for &angle in &angles {
            let rotate = crate::steering::rotation(origin, axis, angle);
            let mut posed = route.clone();
            for &index in indices {
                if let Waypoint::Position(point) = &mut posed.waypoints[index - 1] {
                    *point = rotate(*point);
                }
            }
            match resolve_route(&posed, guides) {
                Ok(result) => {
                    if result["status"] == "feasible" {
                        let current = housing_bounds(&result, route)?;
                        bounds = Some(bounds.map_or(current, |prior| {
                            [
                                std::array::from_fn(|i| prior[0][i].min(current[0][i])),
                                std::array::from_fn(|i| prior[1][i].max(current[1][i])),
                            ]
                        }));
                        feasible += 1;
                    }
                    let mut pose = json!({"angle_deg":angle,"status":result["status"],
                        "length_mm":result["length_mm"],"available_radius_mm":result["available_radius_mm"],
                        "sharp_waypoints":result["sharp_waypoints"]});
                    if study.include_frame_bottles {
                        pose["bottle_clearances"] = if result["status"] == "feasible" {
                            bottle_clearances(&result, route, &bottles)?
                        } else {
                            Value::Null
                        };
                    }
                    poses.push(pose);
                }
                Err(error) => {
                    let mut pose =
                        json!({"angle_deg":angle,"status":"unresolved","error":error.message});
                    if study.include_frame_bottles {
                        pose["bottle_clearances"] = Value::Null;
                    }
                    poses.push(pose);
                }
            }
        }
        let continuous = continuous_outer_envelope(
            route,
            indices,
            guides,
            origin,
            axis,
            study.from_deg,
            study.to_deg,
        )?;
        routes.push(
            json!({"id":route.id,"diameter_mm":route.diameter_mm,"moving_waypoints":indices,
            "feasible_pose_count":feasible,"failed_pose_count":poses.len() - feasible,
            "sampled_envelope_mm":bounds.map(|[min,max]| json!({"min":min,"max":max})),
            "continuous_outer_envelope_mm":continuous.map(|[min,max]| json!({"min":min,"max":max})),
            "poses":poses}),
        );
    }
    Ok(
        json!({"axis_origin_mm":origin,"axis":axis,"step_deg":spacing,
        "coverage":"sampled_poses_only","routes":routes}),
    )
}

/// Every feasible tangent arc lies in the triangle of its corner and two
/// tangent points, hence in the convex hull of the original waypoints. The
/// coordinate extrema of each rotated waypoint are exact sinusoidal extrema.
fn continuous_outer_envelope(
    route: &Route,
    indices: &[usize],
    guides: &[Value],
    origin: Vector,
    axis: Vector,
    from_deg: f64,
    to_deg: f64,
) -> CoreResult<Option<[[f64; 3]; 2]>> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let (from, to) = (from_deg.to_radians(), to_deg.to_radians());
    let mut points = Vec::new();
    let mut axes = Vec::new();
    for waypoint in &route.waypoints {
        points.push(match waypoint {
            Waypoint::Position(point) => *point,
            Waypoint::Guide(reference) => {
                let guide = guides.iter().find(|g| g["id"] == reference.guide);
                let Some(point) = guide
                    .and_then(|g| g["channels"].get(usize::from(reference.channel - 1)))
                    .map(|channel| &channel["center_mm"])
                else {
                    return Ok(None);
                };
                axes.extend(
                    guide
                        .and_then(|g| vector(&g["housing_axis"]).ok())
                        .map(|a| (points.len(), a)),
                );
                vector(point)?
            }
        });
    }
    // A port's bend corners lie on its tool axis within |W − P| of the port,
    // and rotation about the steering axis keeps every distance to `origin`.
    let reach = points
        .iter()
        .map(|&p| distance(p, origin))
        .fold(0., f64::max);
    for (i, a) in axes {
        let p = points[i];
        let k = reach + distance(p, origin);
        points.extend([add(p, scale(a, k)), sub(p, scale(a, k))]);
    }
    for (index, point) in points.into_iter().enumerate() {
        if indices.contains(&(index + 1)) {
            let delta = sub(point, origin);
            let axial = scale(axis, dot(axis, delta));
            let cos_coeff = sub(delta, axial);
            let sin_coeff = cross(axis, delta);
            let center = add(origin, axial);
            for dimension in 0..3 {
                let (a, b, c) = (
                    cos_coeff[dimension],
                    sin_coeff[dimension],
                    center[dimension],
                );
                let value = |theta: f64| c + a * theta.cos() + b * theta.sin();
                for theta in std::iter::once(from).chain(std::iter::once(to)).chain(
                    (-2..=2)
                        .map(|k| b.atan2(a) + f64::from(k) * PI)
                        .filter(|theta| *theta >= from && *theta <= to),
                ) {
                    lo[dimension] = lo[dimension].min(value(theta));
                    hi[dimension] = hi[dimension].max(value(theta));
                }
            }
        } else {
            for dimension in 0..3 {
                lo[dimension] = lo[dimension].min(point[dimension]);
                hi[dimension] = hi[dimension].max(point[dimension]);
            }
        }
    }
    // The solver accepts radius up to EPSILON above the exact available
    // radius. Bound any tangent overrun by EPSILON * max waypoint span /
    // (requested radius - EPSILON), even near a very sharp turn.
    let span = distance(lo, hi);
    let margin =
        route.diameter_mm / 2. + EPSILON + 2. * EPSILON * span / (route.bend_radius_mm - EPSILON);
    Ok(Some([lo.map(|v| v - margin), hi.map(|v| v + margin)]))
}

struct FixedBottle {
    id: String,
    start: Vector,
    axis: Vector,
    length: f64,
    radius: f64,
}

fn fixed_bottles(document: &Value, solved: &Value) -> CoreResult<Vec<FixedBottle>> {
    let ids: HashSet<_> = document["accessories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            matches!(
                m["tube"].as_str().unwrap_or("down_tube"),
                "down_tube" | "top_tube" | "seat_tube" | "head_tube"
            )
        })
        .filter_map(|m| m["id"].as_str())
        .collect();
    solved["accessories"]["primitives"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| {
            p["kind"] == "cylinder" && p["mount_id"].as_str().is_some_and(|id| ids.contains(id))
        })
        .map(|p| {
            let start = vector(&p["start_mm"])?;
            let delta = sub(vector(&p["end_mm"])?, start);
            let length = distance(delta, [0.; 3]);
            let radius = p["diameter_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Invalid bottle radius"))?
                / 2.;
            Ok(FixedBottle {
                id: p["id"].as_str().unwrap().into(),
                start,
                axis: scale(delta, 1. / length),
                length,
                radius,
            })
        })
        .collect()
}

fn bottle_clearances(result: &Value, route: &Route, bottles: &[FixedBottle]) -> CoreResult<Value> {
    use crate::steering::{front_clearance::cylinder_distance, rotation, status};
    let mut rows = serde_json::Map::new();
    for bottle in bottles {
        let mut lower = f64::INFINITY;
        let mut upper = f64::INFINITY;
        let mut witness = [0.; 3];
        for segment in result["segments"].as_array().unwrap() {
            let start = vector(&segment["start_mm"])?;
            let end = vector(&segment["end_mm"])?;
            let arc = segment["kind"] == "arc";
            let length = if arc {
                number(&segment["radius_mm"])? * number(&segment["angle_rad"])?
            } else {
                distance(start, end)
            };
            let count = (length / 5.).ceil().clamp(1., 32.) as u32;
            let mut best = f64::INFINITY;
            for index in 0..=count {
                let fraction = f64::from(index) / f64::from(count);
                let point = if arc {
                    let center = vector(&segment["center_mm"])?;
                    let normal = vector(&segment["normal"])?;
                    rotation(
                        center,
                        normal,
                        number(&segment["angle_rad"])?.to_degrees() * fraction,
                    )(start)
                } else {
                    add(start, scale(sub(end, start), fraction))
                };
                let d = cylinder_distance(
                    point,
                    bottle.start,
                    bottle.axis,
                    bottle.length,
                    bottle.radius,
                ) - route.diameter_mm / 2.;
                best = best.min(d);
                if d < upper {
                    upper = d;
                    witness = point;
                }
            }
            lower = lower.min(best - length / (2. * f64::from(count)));
        }
        lower -= EPSILON;
        upper += EPSILON;
        rows.insert(
            bottle.id.clone(),
            json!({"lower_mm":lower,"upper_mm":upper,
            "status":status(lower,upper), "witness_center_mm":witness,
            "witness_radius_mm":route.diameter_mm/2., "fixed_basis":"cylinder"}),
        );
    }
    Ok(Value::Object(rows))
}

fn housing_bounds(result: &Value, route: &Route) -> CoreResult<[[f64; 3]; 2]> {
    // The existing route samples each arc at no more than about 10°. Using
    // an 11° chord sagitta covers the exact arc between centerline samples.
    let has_arc = result["segments"]
        .as_array()
        .unwrap()
        .iter()
        .any(|segment| segment["kind"] == "arc");
    let padding = route.diameter_mm / 2.
        + if has_arc {
            route.bend_radius_mm * (1. - 5.5_f64.to_radians().cos())
        } else {
            0.
        };
    let points = result["points_mm"].as_array().unwrap();
    let mut min = vector(&points[0])?;
    let mut max = min;
    for point in points {
        let p = vector(point)?;
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    Ok([min.map(|v| v - padding), max.map(|v| v + padding)])
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}

fn number(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved cable host dimension"))
}

fn resolve_guide(
    g: &Guide,
    geometry: &Value,
    spec: &FrameSpec,
    stop_at_start: bool,
) -> CoreResult<Value> {
    let host = Host::for_member(&g.tube, geometry, spec, &Value::Null).map_err(|error| {
        if g.tube.ends_with("_tube") || g.tube == "bb_shell" {
            error
        } else {
            CoreError::geometry(format!(
                "Cable guide {} requires a modeled rear triangle.",
                g.id
            ))
        }
    })?;
    let length = host.length();
    let (placement, basis) = g.placement();
    let (station, _, reference) = placement.station(&host, &g.tube, basis, geometry, spec)?;
    let half = g.length_mm / 2.;
    if station < half || station > length - half {
        return Err(CoreError::geometry(format!(
            "Cable guide {} exceeds the usable tube length.",
            g.id
        )));
    }
    let sample = host.sample(station)?;
    let resolved = placement.surface(&host, station, basis)?;
    // Legacy guides keep their radial facing; new placements face the
    // true surface normal.
    let outward = if basis == Basis::Top {
        resolved.normal
    } else {
        resolved.radial
    };
    let surface = resolved.point;
    let port = (g.kind == "port")
        .then(|| port_tool(g, &host, &resolved, outward))
        .transpose()?;
    let across = cross(outward, sample.tangent);
    let bore = g.width_mm / 2.;
    let mut channels = Vec::new();
    let mut primitives = Vec::new();
    for i in 0..g.channels {
        let shift = (f64::from(i) - f64::from(g.channels - 1) / 2.) * (g.width_mm + 3.);
        let (axis, center) = if let Some((axis, _)) = &port {
            (*axis, surface)
        } else {
            (
                sample.tangent,
                add(
                    add(surface, scale(outward, bore + 1. + g.stand_off_mm)),
                    scale(across, shift),
                ),
            )
        };
        let channel = i + 1;
        channels
            .push(json!({"channel":channel,"center_mm":center,"axis":axis,"width_mm":g.width_mm}));
        if g.kind == "clip" {
            let gap = (g.opening_mm.unwrap() / g.width_mm).asin();
            let angles: Vec<_> = (0..=48)
                .map(|i| gap + (2. * PI - 2. * gap) * f64::from(i) / 48.)
                .collect();
            let vertex = |r: f64, a: f64| [r * a.cos(), r * a.sin()];
            let corner = bore / ((angles[1] - angles[0]) / 2.).cos();
            let mut outline: Vec<_> = angles.iter().map(|&a| vertex(bore + 1., a)).collect();
            outline.push(vertex(bore, *angles.last().unwrap()));
            outline.extend(
                angles
                    .windows(2)
                    .rev()
                    .map(|w| vertex(corner, (w[0] + w[1]) / 2.)),
            );
            outline.push(vertex(bore, angles[0]));
            primitives.push(json!({"id":format!("{}_{channel}_clip",g.id), "guide_id":g.id, "kind":"extruded_outline",
                "outline_mm":outline, "height_mm":g.length_mm, "origin_mm":sub(center,scale(axis,g.length_mm/2.)),
                "x_axis":outward,"y_axis":cross(axis,outward),"z_axis":axis}));
        } else if g.kind != "port" {
            primitives.push(json!({"id":format!("{}_{channel}_sleeve",g.id),"guide_id":g.id,"kind":"annulus",
                "center_mm":center,"axis":axis,"inner_radius_mm":bore,"outer_radius_mm":bore+1.,"thickness_mm":g.length_mm}));
            if g.kind == "stop" {
                let thickness = (g.length_mm / 3.).min(1.);
                let sign = if stop_at_start { -1. } else { 1. };
                primitives.push(
                    json!({"id":format!("{}_{channel}_stop",g.id),"guide_id":g.id,"kind":"annulus",
                    "center_mm":add(center,scale(axis,sign*(g.length_mm+thickness)/2.)),"axis":axis,
                    "inner_radius_mm":0.8,"outer_radius_mm":bore+1.,"thickness_mm":thickness}),
                );
            }
        }
    }
    if g.kind != "port" {
        let thickness = g.stand_off_mm + 0.8;
        primitives.push(json!({"id":format!("{}_base",g.id),"guide_id":g.id,"kind":"oriented_box",
            "center_mm":add(surface,scale(outward,thickness/2.-0.6)),"x_axis":sample.tangent,"y_axis":across,
            "z_axis":outward,"dimensions_mm":[g.length_mm,f64::from(g.channels)*(g.width_mm+3.)-1.,thickness]}));
    }
    // The CAD cut through one wall (#231), or a marker whose
    // `tool.cut_limits` says why.
    let port_status = port.as_ref().map(|(_, tool)| {
        if tool["cut_limits"].as_array().is_some_and(Vec::is_empty) {
            "cad_cut"
        } else {
            "marker_only"
        }
    });
    Ok(
        json!({"id":g.id,"kind":g.kind,"tube":g.tube,"station_mm":station,"tube_length_mm":length,
        "axis_origin_mm":sample.origin,"surface_mm":surface,"tangent":sample.tangent,"outward":outward,
        "length_mm":g.length_mm,"width_mm":g.width_mm,"channels":channels,"port_status":port_status,
        "fitting":g.fitting.as_deref().unwrap_or("cable"),"preset":g.preset,"primitives":primitives}),
    )
    .map(|mut out: Value| {
        out["placement"] = resolved.report(&g.tube, &g.id, outward, &reference);
        if g.tube == "bb_shell" {
            let radius = g.length_mm.max(g.width_mm) / 2.;
            out["shell_footprints"] = crate::bb_shell::footprints(surface, radius, geometry, spec);
        }
        if let Some((axis, tool)) = port {
            out["tool"] = tool;
            if g.tool.is_some() {
                out["housing_axis"] = json!(axis);
            }
        }
        if basis != Basis::Top {
            out["placement"]["legacy_basis"] = json!("guide_drive_clock");
            out["migrated_placement"] = migrated(&placement.reference, placement.offset_mm, &resolved);
        }
        out
    })
}

/// A port's tool axis and its report: the tool, the slot, the opening it
/// cuts in the outer wall (points and developed outline) and the limits that
/// keep it from the existing CAD cut (#227).
fn port_tool(g: &Guide, host: &Host, at: &Surface, outward: Vector) -> CoreResult<(Vector, Value)> {
    let tool = g.tool.clone().unwrap_or_default();
    let base = match (&g.tool, tool.axis.as_str()) {
        (None, _) => outward,
        (_, "radial") => at.radial,
        _ => at.normal,
    };
    let along = unit(sub(at.tangent, scale(base, dot(at.tangent, base))))?;
    let (sa, ca) = tool.tilt_along_deg.to_radians().sin_cos();
    let (sb, cb) = tool.tilt_side_deg.to_radians().sin_cos();
    let leaned = add(scale(base, ca), scale(along, sa));
    let axis = unit(add(scale(leaned, cb), scale(cross(along, base), sb)))?;
    let flat = unit(sub(along, scale(axis, dot(along, axis))))?;
    let (sg, cg) = tool.slot_angle_deg.to_radians().sin_cos();
    let long = add(scale(flat, cg), scale(cross(flat, axis), sg));
    let radius = tool.end_radius_mm.unwrap_or(g.width_mm / 2.);
    let (points, developed) = crate::placement::opening(
        host,
        at,
        axis,
        [long, cross(long, axis)],
        [g.length_mm / 2., g.width_mm / 2.],
        radius,
    )?;
    let extent = |i: usize| {
        let values = developed.iter().map(|p| p[i]);
        values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
    };
    let angle = |a: Vector, b: Vector| dot(a, b).clamp(-1., 1.).acos().to_degrees();
    // The CAD adapter (#231) cuts any tool and slot through one wall of a
    // round or oval frame tube or the BB shell; other hosts stay markers.
    let mut limits = Vec::new();
    if !(matches!(
        g.tube.as_str(),
        "top_tube" | "down_tube" | "seat_tube" | "head_tube" | "bb_shell"
    ) && matches!(at.section_kind(), "round" | "oval"))
    {
        limits.push("host");
    }
    Ok((
        axis,
        json!({"axis":tool.axis,"tilt_along_deg":tool.tilt_along_deg,"tilt_side_deg":tool.tilt_side_deg,
            "tool_axis":axis,"tool_angle_deg":angle(axis, at.normal),"slot_angle_deg":tool.slot_angle_deg,
            "slot_axis":long,"end_radius_mm":radius,"section_kind":at.section_kind(),"cut_limits":limits,
            "opening":{"points_mm":points,"developed_mm":developed,"along_mm":extent(0),"around_mm":extent(1)}}),
    ))
}

fn resolve_route(r: &Route, guides: &[Value]) -> CoreResult<Value> {
    let mut result = route_geometry(r, guides)?;
    if r.routing != "unspecified" {
        result["routing"] = json!(r.routing);
        // The fittings a classified line passes through, once each, in waypoint order.
        let mut fittings: Vec<&str> = Vec::new();
        for w in &r.waypoints {
            if let Waypoint::Guide(p) = w {
                if !fittings.contains(&p.guide.as_str()) {
                    fittings.push(&p.guide);
                }
            }
        }
        result["fittings"] = json!(fittings);
    }
    if r.routing == "mixed" && result["status"] == "feasible" {
        let ports = guides
            .iter()
            .filter(|g| g["kind"] == "port")
            .filter_map(|g| g["id"].as_str())
            .collect();
        let mut sections = Vec::new();
        let mut section = |start, end, mode| -> CoreResult<()> {
            if start < end {
                let mut part = r.clone();
                part.waypoints = r.waypoints[start..=end].to_vec();
                sections.push(
                    json!({"routing":mode,"points_mm":route_geometry(&part,guides)?["points_mm"]}),
                );
            }
            Ok(())
        };
        let mut cursor = 0;
        for (start, end) in span_indices(r, &ports)? {
            section(cursor, start, "external")?;
            section(start, end, "internal")?;
            cursor = end;
        }
        section(cursor, r.waypoints.len() - 1, "external")?;
        result["sections"] = json!(sections);
    }
    Ok(result)
}

/// The bend before or after a port with a tool axis (#227): the corner
/// C = P + e·k on the axis line, where a tangent arc of `radius` from the
/// segment to `w` ends exactly at the port P. Solves k = R·tan(θ(k)/2) for
/// the nearest k up to |w − P|; None when the line already runs along the
/// axis or no corner fits (the port is then a sharp waypoint).
fn port_corner(w: Vector, p: Vector, e: Vector, radius: f64) -> Option<(Vector, f64)> {
    let turn = |k: f64| {
        let toward = sub(w, add(p, scale(e, k)));
        distance(cross(e, toward), [0.; 3]).atan2(dot(e, toward))
    };
    let f = |k: f64| k - radius * (turn(k) / 2.).tan();
    let reach = distance(w, p);
    if turn(0.) < 1e-9 {
        return None;
    }
    let mut lo = 0.;
    let hi = (1..=64).map(|i| reach * f64::from(i) / 64.).find(|&k| {
        let found = turn(k) < PI - 1e-9 && f(k) >= 0.;
        if !found {
            lo = k;
        }
        found
    })?;
    let mut hi = hi;
    for _ in 0..60 {
        let mid = (lo + hi) / 2.;
        if f(mid) >= 0. {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (hi > 1e-6).then(|| (add(p, scale(e, hi)), turn(hi).to_degrees()))
}

fn route_geometry(r: &Route, guides: &[Value]) -> CoreResult<Value> {
    let mut raw = Vec::new();
    let mut axes = Vec::new();
    for (i, waypoint) in r.waypoints.iter().enumerate() {
        axes.push(None);
        let point = match waypoint {
            Waypoint::Position(point) => *point,
            Waypoint::Guide(reference) => {
                let guide = guides.iter().find(|g| g["id"] == reference.guide);
                let channel = guide
                    .and_then(|g| g["channels"].get(usize::from(reference.channel - 1)))
                    .ok_or_else(|| {
                        CoreError::geometry(format!(
                            "Cable route {} references a missing guide or channel.",
                            r.id
                        ))
                    })?;
                let mut width = number(&channel["width_mm"])?;
                if guide.is_some_and(|g| g["kind"] == "stop") && i > 0 && i + 1 < r.waypoints.len()
                {
                    width = 1.6;
                }
                if r.diameter_mm > width {
                    return Err(CoreError::geometry(format!(
                        "Cable route {} is wider than its guide channel.",
                        r.id
                    )));
                }
                axes[i] = guide.and_then(|g| vector(&g["housing_axis"]).ok());
                vector(&channel["center_mm"])?
            }
        };
        raw.push(point);
    }
    // (point, waypoint index, fixed fitting, corner of port P along e): a
    // port with a tool adds a bend corner on each side, so the housing passes
    // it along the tool axis. Corners that share a segment are solved again
    // against each other until they settle.
    type Node = (Vector, usize, bool, Option<(Vector, Vector)>);
    let mut nodes: Vec<Node> = Vec::new();
    let mut entries = Vec::new();
    for (i, &p) in raw.iter().enumerate() {
        let Some(a) = axes[i] else {
            nodes.push((p, i, matches!(r.waypoints[i], Waypoint::Guide(_)), None));
            continue;
        };
        let outside = |q: Vector| dot(sub(q, p), a) > 0.;
        let inward = if i > 0 {
            outside(raw[i - 1])
        } else {
            !outside(raw[1])
        };
        let d = if inward { scale(a, -1.) } else { a };
        let side = |j: Option<usize>, e: Vector| {
            j.and_then(|j| raw.get(j))
                .and_then(|&w| port_corner(w, p, e, r.bend_radius_mm))
                .map(|(c, _)| (c, i, false, Some((p, e))))
        };
        nodes.extend(side(i.checked_sub(1), scale(d, -1.)));
        nodes.push((p, i, true, None));
        nodes.extend(side(Some(i + 1), d));
        entries.push((i, inward));
    }
    let mut bends = vec![None; nodes.len()];
    for _ in 0..8 {
        for k in 0..nodes.len() {
            let Some((p, e)) = nodes[k].3 else { continue };
            let far = if distance(nodes[k.saturating_sub(1)].0, p) < EPSILON {
                k + 1
            } else {
                k - 1
            };
            if let Some((c, angle)) = port_corner(nodes[far].0, p, e, r.bend_radius_mm) {
                (nodes[k].0, bends[k]) = (c, Some(angle));
            }
        }
    }
    let entries: Vec<_> = entries
        .into_iter()
        .map(|(i, inward)| {
            let bend = |before: bool| {
                (0..nodes.len())
                    .find(|&k| {
                        let next = nodes.get(k + 1).is_some_and(|n| n.2 && n.1 == i);
                        nodes[k].1 == i && nodes[k].3.is_some() && next == before
                    })
                    .and_then(|k| bends[k])
            };
            json!({"waypoint":i + 1,"direction":if inward {"in"} else {"out"},
                "bend_before_deg":bend(true),"bend_after_deg":bend(false)})
        })
        .collect();
    let points: Vec<Vector> = nodes.iter().map(|n| n.0).collect();
    let lengths: Vec<_> = points.windows(2).map(|w| distance(w[0], w[1])).collect();
    if lengths.iter().any(|&length| length < EPSILON) {
        return Err(CoreError::geometry(format!(
            "Cable route {} has coincident consecutive waypoints.",
            r.id
        )));
    }
    let tangents: Vec<_> = points
        .windows(2)
        .zip(&lengths)
        .map(|(w, l)| scale(sub(w[1], w[0]), 1. / l))
        .collect();
    let mut blocked = Vec::new();
    let mut bends = Vec::new();
    for (i, w) in tangents.windows(2).enumerate() {
        let normal = cross(w[0], w[1]);
        let angle = distance(normal, [0.; 3]).atan2(dot(w[0], w[1]));
        let bend = if angle < EPSILON {
            None
        } else if nodes[i + 1].2 || PI - angle < EPSILON {
            blocked.push(nodes[i + 1].1 + 1);
            None
        } else {
            Some((unit(normal)?, angle, (angle / 2.).tan()))
        };
        bends.push(bend);
    }
    let factors: Vec<_> = std::iter::once(0.)
        .chain(bends.iter().map(|bend| bend.map_or(0., |b| b.2)))
        .chain(std::iter::once(0.))
        .collect();
    let capacity = lengths
        .iter()
        .zip(factors.windows(2))
        .filter_map(|(length, f)| {
            let factor = f[0] + f[1];
            (factor > 0.).then(|| length / factor)
        })
        .reduce(f64::min);
    let radius = r.bend_radius_mm;
    let status = if !blocked.is_empty() {
        "sharp_waypoint"
    } else if capacity.is_some_and(|cap| radius > cap + EPSILON) {
        "insufficient_length"
    } else {
        "feasible"
    };
    let mut segments = Vec::new();
    let mut samples = vec![points[0]];
    let mut length = 0.;
    if status == "feasible" {
        let mut current = points[0];
        for (i, bend) in bends.into_iter().enumerate() {
            let Some((normal, angle, factor)) = bend else {
                continue;
            };
            let incoming = tangents[i];
            let outgoing = tangents[i + 1];
            let entry = sub(points[i + 1], scale(incoming, factor * radius));
            let exit = add(points[i + 1], scale(outgoing, factor * radius));
            let straight = distance(current, entry);
            if straight > EPSILON {
                segments.push(json!({"kind":"line","start_mm":current,"end_mm":entry}));
                samples.push(entry);
                length += straight;
            }
            let center = add(entry, scale(cross(normal, incoming), radius));
            let radial = sub(entry, center);
            let count = (((angle.to_degrees() / 10. * 1e8).round() / 1e8).ceil() as u32).max(2);
            for step in 1..count {
                let (sin, cos) = (angle * f64::from(step) / f64::from(count)).sin_cos();
                samples.push(add(
                    center,
                    add(scale(radial, cos), scale(cross(normal, radial), sin)),
                ));
            }
            samples.push(exit);
            segments.push(
                json!({"kind":"arc","start_mm":entry,"end_mm":exit,"center_mm":center,
                "normal":normal,"radius_mm":radius,"angle_rad":angle}),
            );
            length += radius * angle;
            current = exit;
        }
        let end = *points.last().unwrap();
        let straight = distance(current, end);
        if straight > EPSILON {
            segments.push(json!({"kind":"line","start_mm":current,"end_mm":end}));
            samples.push(end);
            length += straight;
        }
    }
    let feasible = status == "feasible";
    let mut out = json!({"id":r.id,"purpose":r.purpose,"diameter_mm":r.diameter_mm,"status":status,
        "requested_radius_mm":radius,"available_radius_mm":capacity,"sharp_waypoints":blocked,
        "length_mm":feasible.then_some(length),"segments":segments,"points_mm":if feasible {samples} else {points}});
    if !entries.is_empty() {
        out["port_entries"] = json!(entries);
    }
    Ok(out)
}

pub(crate) fn inventory_parts(doc: &Value) -> impl Iterator<Item = (String, &Value)> {
    let guides = doc["cables"]["guides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["kind"] != "port")
        .map(|g| {
            (
                format!(
                    "cable_{}:{}",
                    g["kind"].as_str().unwrap(),
                    g["id"].as_str().unwrap()
                ),
                g,
            )
        });
    let routes = doc["cables"]["routes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| (format!("cable_route:{}", r["id"].as_str().unwrap()), r));
    guides.chain(routes)
}

pub(crate) fn mass_snapshot(doc: &Value, id: &str) -> Option<Value> {
    let (_, part) = inventory_parts(doc).find(|(key, _)| key == id)?;
    let refs: HashSet<_> = part["waypoints"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w.get("guide")?.as_str())
        .collect();
    let guides: Vec<_> = doc["cables"]["guides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| refs.contains(g["id"].as_str().unwrap()))
        .collect();
    Some(json!({"part":part,"guides":guides,"preset":doc["component_presets"][id]}))
}

pub(crate) fn annotate_inventory(rows: &mut Value, presets: &Value, cables: &Value) {
    for row in rows.as_array_mut().unwrap() {
        let Some((family, key)) = row["id"].as_str().unwrap().split_once(':') else {
            continue;
        };
        let preset = &presets[row["id"].as_str().unwrap()];
        let mut label = row["label"].as_str().unwrap().to_owned();
        if let (Some(id), Some(revision)) = (preset["id"].as_str(), preset["revision"].as_u64()) {
            label.push_str(&format!(" · {id} r{revision}"));
        }
        if family == "cable_route" {
            let route = cables["routes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == key)
                .unwrap();
            let length = route["length_mm"]
                .as_f64()
                .map(|v| format!("{v:.1} mm"))
                .unwrap_or_else(|| "—".into());
            label.push_str(&format!(
                " · {length} · {}",
                route["status"].as_str().unwrap()
            ));
            row["nominal_length_mm"] = route["length_mm"].clone();
            row["route_status"] = route["status"].clone();
            row["routing"] = route
                .get("routing")
                .cloned()
                .unwrap_or_else(|| json!("unspecified"));
        }
        row["label"] = json!(label);
        row["preset_id"] = preset["id"].clone();
        row["preset_revision"] = preset["revision"].clone();
    }
}

/// Owned by a shifter pair. Rebuild on every solve so undo/removal never
/// leaves an orphan stop or route in the editable cable layout.
pub(crate) fn shifter_stop(
    id: String,
    placement: Placement,
    geometry: &Value,
    spec: &FrameSpec,
) -> CoreResult<Value> {
    resolve_guide(
        &Guide {
            id,
            kind: "stop".into(),
            placement: Some(placement),
            ..Default::default()
        },
        geometry,
        spec,
        true, // Housing enters from the head end, inner wire leaves towards the BB.
    )
}

pub(crate) fn shifter_run(
    id: String,
    start: Vector,
    end: Vector,
    housing: bool,
) -> CoreResult<Value> {
    resolve_route(
        &Route {
            id,
            purpose: "shift".into(),
            routing: "external".into(),
            internal_spans: vec![],
            diameter_mm: if housing { 4. } else { 1.2 },
            bend_radius_mm: 30.,
            waypoints: vec![Waypoint::Position(start), Waypoint::Position(end)],
        },
        &[],
    )
}

#[cfg(test)]
mod routing_tests {
    use super::*;

    #[test]
    fn transitions_follow_unique_ports_in_waypoint_order() {
        let mut input = json!({"guides":[{"id":"in","kind":"port"},{"id":"out","kind":"port"}],
            "routes":[{"id":"wire","purpose":"motor","routing":"mixed","internal_spans":[{"entry":"in","exit":"out"}],
            "waypoints":[[0,0,0],{"guide":"in"},{"guide":"out"}]}]});
        let layout: CableLayout = serde_json::from_value(input.clone()).unwrap();
        layout.validate().unwrap();
        input["routes"][0]["waypoints"] = json!([[0,0,0],{"guide":"out"},{"guide":"in"}]);
        let reordered: CableLayout = serde_json::from_value(input).unwrap();
        assert!(reordered.validate().is_err());
    }

    #[test]
    fn clip_on_lines_reference_only_clips() {
        let layout = |kind: &str| -> CableLayout {
            let mut guide = json!({"id":"g","kind":kind});
            if kind == "clip" {
                guide["opening_mm"] = json!(2.);
            }
            serde_json::from_value(json!({"guides":[guide],
                "routes":[{"id":"hose","routing":"clip_on","waypoints":[[0,0,0],{"guide":"g"}]}]}))
            .unwrap()
        };
        layout("clip").validate().unwrap();
        for kind in ["guide", "stop", "port"] {
            let error = layout(kind).validate().unwrap_err();
            assert!(format!("{error:?}").contains("only clips"), "{kind}");
        }
        let free: CableLayout = serde_json::from_value(
            json!({"routes":[{"id":"hose","routing":"clip_on","waypoints":[[0,0,0],[1,0,0]]}]}),
        )
        .unwrap();
        free.validate().unwrap();
        assert_eq!(json!(free)["routes"][0]["routing"], "clip_on");
    }

    #[test]
    fn legacy_defaults_and_open_clip() {
        let old: CableLayout =
            serde_json::from_value(json!({"routes":[{"id":"hose","waypoints":[[0,0,0],[1,0,0]]}]}))
                .unwrap();
        assert!(json!(old)["routes"][0].get("routing").is_none());
        for (width, accepted) in [(2., true), (0., false), (5., false)] {
            let clip: CableLayout = serde_json::from_value(
                json!({"guides":[{"id":"clip","kind":"clip","opening_mm":width}]}),
            )
            .unwrap();
            assert_eq!(clip.validate().is_ok(), accepted);
        }
    }
}
