//! A single pair, always measured from the DT/HT joint towards the BB.
use super::*;
use crate::{
    cables,
    geometry::norm,
    placement::project_outline,
    steering::{
        front_clearance::{box_distance, cylinder_distance},
        rotation, tire_distance,
    },
};
use std::f64::consts::TAU;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Pair {
    style: String,
    flat_deg: f64,
    hardware: String,
    routing: String,
    right_stop: String,
    left_stop: String,
    bar_shifters: bool,
    lever_length_mm: f64,
    lever_width_mm: f64,
    start_deg: f64,
    end_deg: f64,
    lock_deg: f64,
}
impl Default for Pair {
    fn default() -> Self {
        Self {
            style: "flats".into(),
            flat_deg: 0.,
            hardware: String::new(),
            routing: "exposed".into(),
            right_stop: String::new(),
            left_stop: String::new(),
            bar_shifters: false,
            lever_length_mm: 0.,
            lever_width_mm: 0.,
            start_deg: 0.,
            end_deg: 0.,
            lock_deg: 0.,
        }
    }
}

impl Pair {
    pub(super) fn validate(&self, m: &Mount) -> CoreResult<()> {
        if m.tube != "down_tube"
            || m.count != 2
            || m.equipment != "bosses"
            || !matches!(m.thread.as_deref(), None | Some("M5"))
            || !m.placement.as_ref().is_some_and(|p| {
                p.reference == "joint"
                    && p.joint.as_deref() == Some("down_head_joint")
                    && p.offset_mm < 0.
                    && p.around == "angle"
                    && matches!(p.angle_deg, Some(1.0..=179.))
            })
            || !matches!(self.style.as_str(), "flats" | "square")
            || !matches!(
                self.routing.as_str(),
                "exposed" | "stops" | "adapters" | "continuous"
            )
            || self.hardware.len() > 64
            || self.hardware.contains(char::is_control)
            || self.right_stop.len() > 32
            || self.left_stop.len() > 32
            || !(-180. ..=180.).contains(&self.flat_deg)
            || !(0. ..=150.).contains(&self.lever_length_mm)
            || !(0. ..=50.).contains(&self.lever_width_mm)
            || !(0. ..=110.).contains(&self.lock_deg)
            || [self.start_deg, self.end_deg]
                .iter()
                .any(|a| !(-180. ..=180.).contains(a))
        {
            return Err(CoreError::validation(
                "Invalid down tube shifter pair, joint placement or lever dimensions",
            ));
        }
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        m: &Mount,
        host: &Host,
        geometry: &Value,
        spec: &FrameSpec,
    ) -> CoreResult<Value> {
        let mut p = m.placement().0;
        let (s, _, reference) = p.station(host, &m.tube, Basis::Top, geometry, spec)?;
        let r = m.boss_diameter_mm / 2.;
        if s < r || s > host.length() - r {
            return Err(CoreError::geometry("Shifter pair exceeds the down tube"));
        }
        let local = host.sample(s)?;
        let mut bosses = vec![];
        let mut primitives = vec![];
        let mut supported = true;
        let mut axes = vec![];
        for side in ["right", "left"] {
            let at = p.surface(host, s, Basis::Top)?;
            let id = format!("{}_{}", m.id, side);
            let axis = at.normal;
            let face = add(at.point, scale(axis, m.boss_height_mm));
            let along = unit(sub(at.tangent, scale(axis, dot(axis, at.tangent))))?;
            // Positive rotation is CCW viewed from outside on each face.
            let x = rotation([0.; 3], axis, self.flat_deg)(along);
            let y = cross(axis, x);
            let mut edge = p.clone();
            edge.reference = "miter_end".into();
            edge.offset_mm = 0.;
            let cut = edge.station(host, &m.tube, Basis::Top, geometry, spec).ok();
            let gap = cut.as_ref().map(|(edge, _, _)| edge - s);
            let mut boss = json!({"side":side,"station_mm":s,"base_mm":at.point,"face_mm":face,"axis":axis,
                "edge_mm":gap,"cut":cut.map(|c|c.2),"flat_axis":x,
                "placement":at.report(&m.tube,&id,axis,&reference)});
            let square = self.style == "square";
            let mut outline = Vec::new();
            let mut bore = Vec::new();
            for i in 0..48 {
                let (sn, cs) = (TAU * f64::from(i) / 48.).sin_cos();
                let radius = if square {
                    r / cs.abs().max(sn.abs())
                } else {
                    r.min(0.8 * r / sn.abs())
                };
                outline.push([radius * cs, radius * sn]);
                bore.push([2.5 * cs, 2.5 * sn]);
            }
            let project = |points: &[[f64; 2]]| {
                project_outline(host, &at, axis, [x, y], points.iter().copied())
            };
            if let (Ok((outer, developed)), Ok((inner, _))) = (project(&outline), project(&bore)) {
                let tip = |[a, b]: [f64; 2]| add(face, add(scale(x, a), scale(y, b)));
                let sections: Vec<_> = (0..outline.len())
                    .map(|i| [outer[i], tip(outline[i]), tip(bore[i]), inner[i]])
                    .collect();
                boss["developed_mm"] = json!(developed);
                primitives.push(json!({"kind":"trunnion","id":id,"axis":axis,"center_mm":at.point,
                    "x_axis":x,"y_axis":y,"radius_mm":r,"height_mm":m.boss_height_mm,"square":square,"saddle_sections":sections,
                    "origin_mm":local.origin,"tangent":at.tangent,"axis_u":local.section.as_ref().map(|q|&q["axis_u"]),
                    "profile":local.section.as_ref().map(|q|&q["section"]),"tube_radius_mm":distance(local.origin,at.point)}));
                // A flat face must support the whole foot. A profile corner
                // leaves part of the footprint on a different face.
                if !matches!(at.section_kind(), "round" | "oval")
                    && outer
                        .iter()
                        .any(|q| dot(sub(*q, at.point), axis).abs() > 0.05)
                {
                    supported = false;
                }
            } else {
                supported = false;
            }
            if gap.is_none_or(|d| d < r) {
                supported = false;
            }
            axes.push((at.point, axis));
            bosses.push(boss);
            p.angle_deg = p.angle_deg.map(|a| -a);
        }
        let [(a, u), (b, v)] = [axes[0], axes[1]];
        let error = angle(u, scale(v, -1.)).to_degrees();
        let offset = norm(cross(sub(a, b), u));
        Ok(
            json!({"id":m.id,"tube_length_mm":host.length(),"thread":"M5","bore_mm":5.,"preset":m.preset,
            "equipment_status":"bosses_only","max_axis_error_deg":error,"max_center_error_mm":offset,
            "coaxial":error<1e-5 && offset<1e-5 && (p.angle_deg.unwrap()-90.).abs()<1e-5,
            "supported":supported, "trunnions":self,"diameter_mm":2.*r,"height_mm":m.boss_height_mm,
            "placement":bosses[0]["placement"],"bosses":bosses,"primitives":primitives}),
        )
    }

    pub(super) fn equip(
        &self,
        m: &mut Value,
        others: &[Value],
        scene: &Value,
        spec: &FrameSpec,
    ) -> CoreResult<()> {
        let geometry = &scene["geometry"];
        let guides = scene["cables"]["guides"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut routes = vec![];
        let mut fittings = vec![];
        let mut gap = f64::INFINITY;
        let mut obstacles = vec![];
        let mut neighbours = vec![];
        for other in others
            .iter()
            .filter(|o| o["placement"]["host"] == "down_tube")
        {
            // Accessory primitives start with one fitting per boss, followed
            // by the rail, cage rings and optional bottle.
            let parts = other["primitives"].as_array().unwrap();
            let bosses = other["bosses"].as_array().unwrap();
            for (boss, part) in bosses.iter().zip(parts) {
                let radius = part["outer_radius_mm"]
                    .as_f64()
                    .or(part["radius_mm"].as_f64());
                if let Some(radius) = radius {
                    neighbours.push((vector(&boss["base_mm"])?, radius));
                }
            }
            obstacles.extend(parts.iter().skip(bosses.len()));
        }
        for g in guides
            .iter()
            .filter(|g| g["kind"] == "stop" && g["tube"] == "down_tube")
        {
            neighbours.push((vector(&g["surface_mm"])?, number(&g["length_mm"])? / 2.));
        }
        let mut check = Check::default();
        for (i, link) in [&self.right_stop, &self.left_stop].into_iter().enumerate() {
            let b = &m["bosses"][i];
            let id = b["placement"]["feature_id"].as_str().unwrap();
            let s = number(&b["station_mm"])?;
            let clock = number(&b["placement"]["angle_deg"])?;
            let axis = vector(&b["axis"])?;
            let face = vector(&b["face_mm"])?;
            let tangent = vector(&b["placement"]["tangent"])?;
            let base = vector(&b["base_mm"])?;
            let r = number(&m["diameter_mm"])? / 2.;
            for &(point, radius) in &neighbours {
                gap = gap.min(distance(base, point) - r - radius);
            }
            let mut start = face;
            if self.routing == "stops" {
                let auto;
                let g = if link.is_empty() {
                    let placement = Placement {
                        offset_mm: s - 45.,
                        angle_deg: Some(clock),
                        ..Placement::default()
                    };
                    auto = cables::shifter_stop(format!("{id}_linked"), placement, geometry, spec)?;
                    let seat = vector(&auto["surface_mm"])?;
                    if let Some(existing) = guides.iter().find(|g| {
                        g["kind"] == "stop"
                            && g["tube"] == "down_tube"
                            && vector(&g["surface_mm"]).is_ok_and(|q| distance(q, seat) < 0.1)
                    }) {
                        existing
                    } else {
                        fittings.extend_from_slice(auto["primitives"].as_array().unwrap());
                        &auto
                    }
                } else {
                    guides
                        .iter()
                        .find(|g| {
                            g["id"] == *link && g["kind"] == "stop" && g["tube"] == "down_tube"
                        })
                        .ok_or_else(|| {
                            CoreError::validation("Missing linked down tube cable stop")
                        })?
                };
                if number(&g["station_mm"])? >= s || vector(&g["surface_mm"])?[1] * base[1] <= 0. {
                    return Err(CoreError::validation(
                        "Choose a stop below the lever on the same side",
                    ));
                }
                let center = vector(&g["channels"][0]["center_mm"])?;
                let mut run = cables::shifter_run(format!("{id}_housing"), face, center, true)?;
                run["fittings"] = json!([g["id"]]);
                run["entry_deg"] =
                    json!(angle(unit(sub(face, center))?, vector(&g["tangent"])?).to_degrees());
                routes.push(run);
                start = center;
                gap = gap.min(
                    distance(base, vector(&g["surface_mm"])?) - r - number(&g["length_mm"])? / 2.,
                );
            } else if self.routing == "adapters" {
                start = add(face, scale(axis, 4.));
                fittings.push(json!({"id":format!("{id}_adapter"),"kind":"annulus","center_mm":start,"axis":tangent,"inner_radius_mm":2.5,"outer_radius_mm":4.,"thickness_mm":10.}));
                routes.push(cables::shifter_run(
                    format!("{id}_entry"),
                    add(start, scale(tangent, 30.)),
                    start,
                    true,
                )?);
            }
            // Use an installed guide on this side under the shell. Otherwise
            // show the conventional guide position as an assumed endpoint.
            let guide = guides
                .iter()
                .filter(|g| g["tube"] == "bb_shell" && g["kind"] == "guide")
                .flat_map(|g| {
                    g["channels"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(move |c| (g, c))
                })
                .find_map(|(g, c)| {
                    let end = vector(&c["center_mm"]).ok()?;
                    (end[1] * base[1] > 0. && end[2] < 0.).then_some((&g["id"], end))
                });
            let end = guide.map_or(
                [0., -clock.signum() * 10., -spec.bb_od / 2. - 3.],
                |(_, point)| point,
            );
            let mut run =
                cables::shifter_run(format!("{id}_bb"), start, end, self.routing == "continuous")?;
            run["bb_guide"] = json!(guide.map(|(id, _)| id));
            run["direction"] = json!(unit(sub(end, start))?);
            routes.push(run);
            if self.routing != "adapters"
                && self.lever_length_mm > 0.
                && self.lever_width_mm > 0.
                && self.start_deg != self.end_deg
            {
                check.sweep(self, b, scene, &obstacles)?;
            }
        }
        m["primitives"].as_array_mut().unwrap().extend(fittings);
        let owner = m["id"].clone();
        for part in m["primitives"].as_array_mut().unwrap() {
            part["mount_id"] = owner.clone();
        }
        m["spacing_mm"] = json!(gap);
        m["routes"] = json!(routes);
        m["clearance"] = check.report(self, scene);
        Ok(())
    }
}

#[derive(Default)]
struct Check {
    witness: Value,
    lower: Option<f64>,
}

// A capsule along the lever, from pivot to tip. Bound the unsampled space by
// half a step along the lever plus both angular arc lengths. A near miss
// within this bound is never reported as clear.
impl Check {
    fn sweep(&mut self, p: &Pair, b: &Value, scene: &Value, fixed: &[&Value]) -> CoreResult<()> {
        let pivot = vector(&b["face_mm"])?;
        let axis = vector(&b["axis"])?;
        let along = unit(cross(
            cross(axis, vector(&b["placement"]["tangent"])?),
            axis,
        ))?;
        let up = scale(
            cross(axis, along),
            if b["side"] == "right" { 1. } else { -1. },
        );
        let geo = &scene["geometry"];
        let origin = vector(&geo["points"]["fork_crown"])?;
        let steer = vector(&geo["steering_axis"])?;
        let front = &scene["wheels"]["front"];
        let wheel = vector(&front["center_mm"])?;
        let profile: Vec<[f64; 2]> = serde_json::from_value(front["profiles"]["tire"].clone())
            .map_err(|_| CoreError::geometry("Missing front tyre profile"))?;
        let crown = scene["front_end"]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|g| g["id"] == "fork_crown");
        type Distance = Box<dyn Fn(Vector) -> f64>;
        let mut obstacles: Vec<(&str, Distance)> = Vec::new();
        for part in fixed.iter().copied().chain(crown) {
            let v = |k: &str| vector(&part[k]);
            let n = |k: &str| number(&part[k]);
            let id = part["id"].as_str().unwrap_or("");
            match part["kind"].as_str() {
                Some("cylinder") => {
                    let a = v("start_mm")?;
                    let d = sub(v("end_mm")?, a);
                    let u = unit(d)?;
                    let (l, r) = (norm(d), n("diameter_mm")? / 2.);
                    obstacles.push((id, Box::new(move |q| cylinder_distance(q, a, u, l, r))));
                }
                Some("oriented_box") => {
                    let (c, size) = (v("center_mm")?, v("dimensions_mm")?);
                    let axes = [v("x_axis")?, v("y_axis")?, v("z_axis")?];
                    obstacles.push((id, Box::new(move |q| box_distance(q, c, axes, size))));
                }
                Some("annulus") => {
                    let (c, u) = (v("center_mm")?, v("axis")?);
                    let (outer, inner, h) = (
                        n("outer_radius_mm")?,
                        n("inner_radius_mm")?,
                        n("thickness_mm")? / 2.,
                    );
                    obstacles.push((
                        id,
                        Box::new(move |q| {
                            let d = sub(q, c);
                            let r = norm(cross(d, u));
                            let a = (r - outer).max(inner - r);
                            let z = dot(d, u).abs() - h;
                            a.max(0.).hypot(z.max(0.)) + a.max(z).min(0.)
                        }),
                    ));
                }
                _ => {}
            }
        }
        let length = p.lever_length_mm;
        let span = p.end_deg - p.start_deg;
        let count = (length / 2.).ceil();
        let turns = (span.abs() / 3.).ceil();
        let locks = (p.lock_deg / 2.).ceil() as i32;
        let poses: Vec<_> = (-locks..=locks)
            .map(|k| {
                let deg = p.lock_deg * f64::from(k) / f64::from(locks.max(1));
                (deg, rotation(origin, steer, -deg))
            })
            .collect();
        let mut best = self.witness["gap_mm"].as_f64().unwrap_or(f64::INFINITY);
        for i in 0..=turns as i32 {
            let lever = p.start_deg + span * f64::from(i) / turns;
            let (sn, cs) = lever.to_radians().sin_cos();
            let dir = add(scale(along, cs), scale(up, sn));
            for j in 0..=count as i32 {
                let t = length * f64::from(j) / count;
                let q = add(pivot, scale(dir, t));
                let error = (length / count + length * (span / turns).to_radians().abs()) / 2.;
                let mut test = |id: &str, d: f64, deg: f64, moving: bool| {
                    let gap = d - p.lever_width_mm / 2.;
                    let arc = if moving {
                        norm(cross(sub(q, origin), steer)) * 1_f64.to_radians()
                    } else {
                        0.
                    };
                    self.lower = Some(self.lower.unwrap_or(f64::INFINITY).min(gap - error - arc));
                    if gap < best {
                        best = gap;
                        self.witness = json!({"obstacle":id,"side":b["side"],"gap_mm":gap,"lever_deg":lever,"steering_deg":deg,"point_mm":q,"pivot_mm":pivot,"tip_mm":add(pivot,scale(dir,length))});
                    }
                };
                for (id, distance) in &obstacles {
                    if *id == "fork_crown" {
                        for (deg, rotate) in &poses {
                            test(id, distance(rotate(q)), *deg, true);
                        }
                    } else {
                        test(id, distance(q), 0., false);
                    }
                }
                for (deg, rotate) in &poses {
                    test(
                        "front_tyre",
                        tire_distance(rotate(q), wheel, &profile),
                        *deg,
                        true,
                    );
                }
            }
        }
        Ok(())
    }

    fn report(mut self, p: &Pair, scene: &Value) -> Value {
        let contact = self.witness["gap_mm"].as_f64().is_some_and(|g| g <= 0.);
        let status = if p.routing == "adapters" {
            "adapters"
        } else if self.lower.is_none() {
            "missing_lever"
        } else if p.lock_deg == 0. {
            "missing_lock"
        } else if scene["front_end"].is_null() {
            "missing_fork"
        } else if contact {
            "contact"
        } else if self.lower.is_some_and(|g| g <= 0.) {
            "uncertain"
        } else {
            "clear"
        };
        self.witness["status"] = json!(status);
        self.witness["contact"] = json!(contact);
        self.witness["lower_mm"] = json!(self.lower);
        self.witness
    }
}
