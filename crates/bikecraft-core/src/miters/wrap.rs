//! Workshop-only stock. Neither a study proxy nor a tangent projection is
//! a replacement for a declared CAD body or a CNC cutter.
use super::*;

pub(crate) fn proxy_rear(frame: &Value) -> Value {
    let mut rear = json!({"proxy":true});
    for (side, key) in [("drive", "Drive"), ("left", "Left")] {
        let seat = &frame["study_proxies"]["seatstays"][key];
        let axle = decode_point(&seat["end"]);
        // A proxy frame has no purchased hood or bridge. These nominal
        // dimensions are identified as assumptions on the paper.
        rear["dropouts"]["hood_envelopes"][side] = json!({
            "start_mm":sub(axle,[0.,16.,0.]),"end_mm":add(axle,[0.,16.,0.]),"diameter_mm":30.
        });
        for family in ["seat", "chain"] {
            let (points, stock) = if family == "seat" {
                (vec![decode_point(&seat["start"]), axle], seat)
            } else {
                (
                    frame["chainstay_paths"][key]["samples"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode_point)
                        .collect(),
                    &frame["study_proxies"]["chainstay"],
                )
            };
            let mut length = 0.;
            let segments: Vec<_> = points
                .windows(2)
                .map(|p| {
                    length += norm(sub(p[1], p[0]));
                    json!({"kind":"line","start_mm":p[0],"end_mm":p[1]})
                })
                .collect();
            rear["stays"][format!("{family}_{side}")] = json!({"start_mm":points[0],"end_mm":axle,"segments":segments,
                "length_mm":length,"diameter_mm":stock["od"],"wall_mm":stock["wall"]});
        }
    }
    for family in ["seat", "chain"] {
        let [a, b] = ["drive", "left"].map(|side| {
            let line = &rear["stays"][format!("{family}_{side}")]["segments"][0];
            let a = decode_point(&line["start_mm"]);
            let v = sub(decode_point(&line["end_mm"]), a);
            add(a, scale(v, (70. / norm(v)).min(0.7)))
        });
        rear["bridges"][format!("{family}_bridge")] = json!({"segments":[{"kind":"line","start_mm":a,"end_mm":b}],"start_mm":a,"end_mm":b,"length_mm":norm(sub(b,a)),"diameter_mm":12.,"wall_mm":0.8});
    }
    rear
}

/// Stock and end hosts of the generated family study members (CAD study dimensions).
pub const TANDEM_STOCK: [(&str, f64, f64, &str, &str); 5] = [
    ("boom", 38., 1., "bb_shell", "stoker-bb-shell"),
    ("stoker-seat", 28.6, 0.8, "stoker-bb-shell", ""),
    ("stoker-top", 31.8, 0.9, "seat_tube", "stoker-seat"),
    ("seat-stay", 16., 0.8, "stoker-seat", "chain-stay"),
    ("chain-stay", 19., 0.9, "stoker-bb-shell", "seat-stay"),
];

// The applied family study uses the captain's BB as origin. Its stoker
// members are separate from the reference frame's topology.
pub(crate) fn tandem(frame: &mut Value, study: &Value, spec: &FrameSpec) {
    let mut tubes = study["resolved_extra_tubes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for (id, d, w, start, end) in TANDEM_STOCK {
        if let Some(path) = study["members"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["id"] == id))
        {
            let p = &path["points"];
            tubes.push(json!({"id":id,"start":p[0],"end":p[1],"diameter_mm":d,"wall_mm":w,"start_host":start,"end_host":end}));
        }
    }
    for tube in study["generated_tubes"].as_array().into_iter().flatten() {
        let mut tube = tube.clone();
        let rear = tube["id"].as_str().unwrap().ends_with("-rear");
        tube["start_host"] = json!(if rear { "stoker-seat" } else { "seat_tube" });
        tube["end_host"] = json!(if rear { "seat-stay" } else { "stoker-seat" });
        tubes.push(tube);
    }
    let bb = decode_point(&study["stoker"]["bb_mm"]);
    let offset = [0., spec.bb_width / 2., 0.];
    tubes.push(json!({"id":"stoker-bb-shell","start":sub(bb,offset),"end":add(bb,offset),"diameter_mm":spec.bb_od}));
    for tube in &mut tubes {
        tube["length_mm"] = json!(norm(sub(
            decode_point(&tube["end"]),
            decode_point(&tube["start"])
        )));
    }
    frame["extra_tubes"] = Value::Array(tubes);
}

pub(super) fn bend_distance(frame: &Value, role: &str, stay: &Value, reverse: bool) -> Option<f64> {
    let custom = &frame["tubing"][role];
    if role == "seat_tube" && custom.is_null() && frame["seat_curve"]["radius"].is_number() {
        let samples = &frame["seat_curve"]["samples"];
        return Some(norm(sub(
            decode_point(&samples[1]),
            decode_point(&samples[0]),
        )));
    }
    let rows = stay["segments"]
        .as_array()
        .or_else(|| custom["path"]["segments"].as_array())?;
    let end = if reverse { rows.last()? } else { rows.first()? };
    if end["kind"] == "arc" {
        Some(0.)
    } else if rows.len() > 1 {
        Some(norm(sub(
            decode_point(&end["end_mm"]),
            decode_point(&end["start_mm"]),
        )))
    } else {
        None
    }
}

// Clip a generator between consecutive resolved section planes. Interpolate
// their local ellipse coordinates, then bisect wall crossings. The solver's
// section samples include every material knot and the ends of each bend.
pub(super) struct Plane {
    center: Point,
    tangent: Point,
    axes: [Point; 2],
    radii: [f64; 2],
}

pub(super) fn planes(frame: &Value, host: &str, spec: &FrameSpec) -> CoreResult<Vec<Plane>> {
    let tube = if let Some(role) = host.strip_prefix("rear_") {
        &frame["rear_triangle"]["stays"][role]
    } else {
        &frame["tubing"][host]
    };
    if host == "seat_tube" && tube.is_null() {
        let host = crate::accessories::Host::for_tube(host, frame, spec, &Value::Null)?;
        return (0..=96)
            .map(|i| {
                let p = host.sample(host.length() * i as f64 / 96.)?;
                let u = [0., 1., 0.];
                Ok(Plane {
                    center: p.origin,
                    tangent: p.tangent,
                    axes: [u, cross(p.tangent, u)],
                    radii: [spec.seat_od / 2.; 2],
                })
            })
            .collect();
    }
    let rows = tube
        .pointer("/section_profile/loft/sections")
        .unwrap_or(&tube["sections"])
        .as_array()
        .filter(|v| v.len() >= 2)
        .ok_or_else(|| CoreError::geometry("No finite mating surface at this end"))?;
    rows.iter()
        .map(|p| {
            let s = &p["section"];
            if s["kind"]
                .as_str()
                .is_some_and(|k| !matches!(k, "round" | "oval"))
            {
                return Err(CoreError::geometry("Unsupported mating section"));
            }
            let d = tube["diameter_mm"].as_f64().unwrap_or(0.);
            let radii = [
                s["width_mm"].as_f64().unwrap_or(d) / 2.,
                s["height_mm"].as_f64().unwrap_or(d) / 2.,
            ];
            Ok(Plane {
                center: decode_point(&p["origin_mm"]),
                tangent: decode_point(&p["tangent"]),
                axes: [decode_point(&p["axis_u"]), decode_point(&p["axis_v"])],
                radii,
            })
        })
        .collect()
}

impl Plane {
    pub(super) fn envelope(planes: &[Self]) -> (Point, Point, [f64; 2]) {
        let a = &planes[0];
        let b = planes.last().unwrap();
        (a.center, b.center, [a.radii[0] * 2., b.radii[0] * 2.])
    }
    pub(super) fn shape(planes: &[Self]) -> &'static str {
        if planes.iter().any(|p| (p.radii[0] - p.radii[1]).abs() > EPS) {
            "oval"
        } else if planes
            .iter()
            .any(|p| (p.radii[0] - planes[0].radii[0]).abs() > EPS)
        {
            "tapered"
        } else {
            "round"
        }
    }
    pub(super) fn on_end(planes: &[Self], p: Point) -> bool {
        [&planes[0], planes.last().unwrap()]
            .iter()
            .any(|q| dot(sub(p, q.center), q.tangent).abs() < EPS)
    }
    pub(super) fn intersect(
        planes: &[Self],
        gap: f64,
        origin: Point,
        dir: Point,
        range: Range<f64>,
        hits: &mut Vec<Range<f64>>,
    ) {
        for pair in planes.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let (mut lo, mut hi) = (range.start, range.end);
            for (p, sign) in [(a, 1.), (b, -1.)] {
                let base = sign * dot(sub(origin, p.center), p.tangent);
                let rate = sign * dot(dir, p.tangent);
                if rate > EPS {
                    lo = lo.max(-base / rate)
                } else if rate < -EPS {
                    hi = hi.min(-base / rate)
                } else if base < -EPS {
                    hi = lo;
                }
            }
            if hi - lo <= EPS {
                continue;
            }
            // Limit the scan to the neighbourhood of the host axis.
            let delta = sub(b.center, a.center);
            let normal = cross(delta, dir);
            let n2 = dot(normal, normal);
            if n2 > EPS {
                let t = dot(cross(delta, sub(a.center, origin)), normal) / n2;
                let bound = (a.radii.into_iter().chain(b.radii).fold(0., f64::max) + gap)
                    * norm(delta)
                    / n2.sqrt()
                    * 1.1;
                lo = lo.max(t - bound);
                hi = hi.min(t + bound);
            }
            if hi - lo <= EPS {
                continue;
            }
            let inside = |t| {
                let p = add(origin, scale(dir, t));
                let da = dot(sub(p, a.center), a.tangent);
                let db = dot(sub(b.center, p), b.tangent);
                let f = (da / (da + db)).clamp(0., 1.);
                let offset = sub(p, add(a.center, scale(delta, f)));
                let mut sum = 0.;
                for i in 0..2 {
                    let axis = add(scale(a.axes[i], 1. - f), scale(b.axes[i], f));
                    let r = gap + a.radii[i] * (1. - f) + b.radii[i] * f;
                    sum += dot(offset, axis).powi(2) / (dot(axis, axis) * r * r);
                }
                sum <= 1.
            };
            let mut prev = lo;
            let mut start = inside(lo).then_some(lo);
            for i in 1..=16 {
                let t = lo + (hi - lo) * i as f64 / 16.;
                if inside(t) != start.is_some() {
                    let (mut l, mut r) = (prev, t);
                    for _ in 0..40 {
                        let m = (l + r) / 2.;
                        if inside(m) == start.is_some() {
                            l = m
                        } else {
                            r = m
                        }
                    }
                    if let Some(s) = start.take() {
                        hits.push(s..r)
                    } else {
                        start = Some(r)
                    }
                }
                prev = t;
            }
            if let Some(s) = start {
                hits.push(s..hi)
            }
        }
    }
}
