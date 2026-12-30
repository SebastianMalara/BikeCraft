//! Read-only setup coordinates and stock/cut lengths for the workshop.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    geometry::{self, add, dot, norm, scale, sub, unit},
    interfaces::{frame_resolved, vector},
    miters,
    models::FrameSpec,
    CoreError, CoreResult, Resources,
};

type Point = [f64; 3];
const EPS: f64 = 1e-7;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    #[default]
    Bb,
    RearAxle,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Setup {
    origin: Origin,
    tilt_deg: f64,
    head_lower_extension_mm: f64,
    head_upper_extension_mm: f64,
    /// #245: facing and reaming stock left on each head tube end and BB shell side.
    head_top_allowance_mm: f64,
    head_bottom_allowance_mm: f64,
    bb_left_allowance_mm: f64,
    bb_drive_allowance_mm: f64,
}

impl Setup {
    fn validate(self, head_length: f64) -> CoreResult<()> {
        if [
            self.head_top_allowance_mm,
            self.head_bottom_allowance_mm,
            self.bb_left_allowance_mm,
            self.bb_drive_allowance_mm,
        ]
        .iter()
        .any(|a| !(0. ..=50.).contains(a))
        {
            return Err(CoreError::new(
                "validation_error",
                "/payload/setup",
                "Invalid facing or reaming allowance",
            ));
        }
        if !(-45. ..=45.).contains(&self.tilt_deg)
            || !(-100. ..=100.).contains(&self.head_lower_extension_mm)
            || !(-100. ..=100.).contains(&self.head_upper_extension_mm)
            || head_length + self.head_lower_extension_mm + self.head_upper_extension_mm <= EPS
        {
            return Err(CoreError::new(
                "validation_error",
                "/payload/setup",
                "Invalid fixture tilt, extension or support spacing",
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct Datum {
    id: String,
    point_mm: Point,
    basis: &'static str,
}

#[derive(Serialize)]
struct Setting {
    id: &'static str,
    value: f64,
    unit: &'static str,
}

fn fixture(
    spec: &FrameSpec,
    frame: &Value,
    setup: Setup,
) -> CoreResult<(Vec<Datum>, Vec<Setting>)> {
    let interfaces = frame_resolved(spec, frame)?;
    let datums = &interfaces["datums"];
    let point = |key: &str| vector(&datums[key]["origin_mm"]);
    let bb = point("bb_axis")?;
    let rear = point("rear_axle")?;
    let lower = point("head_bottom")?;
    let upper = point("head_top")?;
    let seat = point("seatpost_axis")?;
    let steering = vector(&datums["head_top"]["z_axis"])?;
    let tangent = vector(&datums["seatpost_axis"]["z_axis"])?;
    let origin = match setup.origin {
        Origin::Bb => bb,
        Origin::RearAxle => rear,
    };
    let (sin, cos) = setup.tilt_deg.to_radians().sin_cos();
    let rotate = |[x, y, z]: Point| [cos * x - sin * z, y, sin * x + cos * z];
    let project = |p| rotate(sub(p, origin));
    let datum = |id: &str, p, basis| Datum {
        id: id.into(),
        point_mm: project(p),
        basis,
    };
    let center_face = |center, width| add(center, [0., width / 2., 0.]);
    let dropouts = &frame["rear_triangle"]["dropouts"];
    let faces = [
        datum("bb_center", bb, "frame_axis"),
        datum(
            "bb_left",
            center_face(bb, spec.bb_width),
            "nominal_shell_face",
        ),
        datum(
            "bb_drive",
            center_face(bb, -spec.bb_width),
            "nominal_shell_face",
        ),
        datum("rear_axle", rear, "frame_axis"),
        datum(
            "rear_left",
            center_face(rear, spec.rear_old),
            "nominal_old_plane",
        ),
        datum(
            "rear_drive",
            center_face(rear, -spec.rear_old),
            "nominal_old_plane",
        ),
        datum("head_lower", lower, "tube_face_center"),
        datum("head_upper", upper, "tube_face_center"),
        datum(
            "head_lower_support",
            add(lower, scale(steering, -setup.head_lower_extension_mm)),
            "setup_offset",
        ),
        datum(
            "head_upper_support",
            add(upper, scale(steering, setup.head_upper_extension_mm)),
            "setup_offset",
        ),
        datum("seat_top", seat, "tube_end_center"),
    ];
    let mut positions = faces.into_iter().collect::<Vec<_>>();
    if spec.has_top_tube() {
        for (id, end) in [("top_seat_joint", "start"), ("top_head_joint", "end")] {
            positions.push(datum(
                id,
                vector(&frame["tubes"]["top_tube"][end])?,
                "tube_centerline_joint",
            ));
        }
    }
    for (id, key) in [
        ("dropout_left_reference", "left_reference_y_mm"),
        ("dropout_drive_reference", "drive_reference_y_mm"),
    ] {
        if let Some(y) = dropouts[key].as_f64() {
            let carrier = vector(&dropouts["carrier_origin_mm"])?;
            positions.push(datum(
                id,
                add(carrier, [0., y, 0.]),
                "declared_dropout_plane",
            ));
        }
    }
    // Tail fixture datums use the same resolved centreline endpoints as CAD and
    // the drawing, including the support attachments on the declared stays.
    if spec.longtail.is_some() || spec.front_cargo.is_some() || spec.tandem_variant.is_some() {
        for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
            let id = tube["id"].as_str().expect("resolved member id");
            if spec.front_cargo.is_none()
                && spec.tandem_variant.is_none()
                && !id.starts_with("longtail-")
            {
                continue;
            }
            for end in ["start", "end"] {
                positions.push(datum(
                    &format!("extra_tube_{id}_{end}"),
                    vector(&tube[end])?,
                    "tube_centerline_joint",
                ));
            }
        }
    }
    let angle = |v| {
        let [x, _, z] = rotate(v);
        z.atan2(-x).to_degrees()
    };
    let setting = |id, value, unit| Setting { id, value, unit };
    let values = vec![
        setting("bb_drop_frame", spec.bb_drop, "mm"),
        setting("rear_horizontal_frame", bb[0] - rear[0], "mm"),
        setting("rear_old", spec.rear_old, "mm"),
        setting("bb_width", spec.bb_width, "mm"),
        setting("head_angle_frame", spec.head_angle, "deg"),
        setting("seat_chord_frame", spec.seat_angle, "deg"),
        setting(
            "seat_upper_tangent_frame",
            tangent[2].atan2(-tangent[0]).to_degrees(),
            "deg",
        ),
        setting("head_axis_fixture", angle(steering), "deg"),
        setting("seat_chord_fixture", angle(sub(seat, bb)), "deg"),
        setting("seat_upper_tangent_fixture", angle(tangent), "deg"),
    ];
    Ok((positions, values))
}

#[derive(Serialize, Deserialize)]
struct Cut {
    joint: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    flange_status: Option<String>,
    outer_depth_mm: Option<[f64; 2]>,
    inner_depth_mm: Option<[f64; 2]>,
    max_entry_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    centre_deg: Option<f64>,
    /// #235: the joint method's cut (#233): method, `miter`/`square`/`partial`,
    /// gap and the socket depth or sleeve overlap that the cut length adds.
    #[serde(default)]
    method: Option<String>,
    #[serde(default = "miter")]
    kind: String,
    #[serde(default)]
    gap_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth_kind: Option<String>,
    /// The lug mouth or sleeve end of a square socket cut, from the joint centre.
    #[serde(skip)]
    socket_mark_mm: Option<f64>,
    /// #236: the acute angle between the tube and the mating axis, and the
    /// tube wall at the joint, for the joint sheet's torch and wall notes.
    #[serde(skip)]
    angle_deg: Option<f64>,
    #[serde(skip)]
    wall_mm: Option<f64>,
}

fn miter() -> String {
    "miter".into()
}

impl Cut {
    fn modeled(joint: &str, report: &Value) -> CoreResult<Self> {
        let max_entry_mm = report["samples"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing miter samples"))?
            .iter()
            .flat_map(|v| {
                [
                    v["outer"]["entry_mm"].as_f64(),
                    v["inner"]["entry_mm"].as_f64(),
                ]
            })
            .flatten()
            .reduce(f64::max);
        let decode = |key| {
            serde_json::from_value(report[key].clone())
                .map_err(|_| CoreError::geometry("Invalid miter depth range"))
        };
        let profile = &report["cut_profile"];
        let text = |key: &str| profile[key].as_str().map(str::to_owned);
        let target = &report["target"];
        let angle_deg = vector(&report["source"]["inward_axis"])
            .and_then(|a| {
                let t = unit(sub(
                    vector(&target["end_mm"])?,
                    vector(&target["start_mm"])?,
                ))?;
                Ok(dot(a, t).abs().min(1.).acos().to_degrees())
            })
            .ok();
        Ok(Self {
            joint: joint.into(),
            status: report["status"].as_str().unwrap_or("incomplete").into(),
            flange_status: report["target"]["flange_sector"]["status"]
                .as_str()
                .map(str::to_owned),
            outer_depth_mm: decode("outer_depth_range_mm")?,
            inner_depth_mm: decode("inner_depth_range_mm")?,
            max_entry_mm,
            centre_deg: report["end_view"]["centre_deg"].as_f64(),
            method: text("method"),
            kind: text("kind").unwrap_or_else(miter),
            gap_mm: profile["gap_mm"].as_f64().unwrap_or(0.),
            depth_mm: profile["depth_mm"].as_f64(),
            depth_kind: text("depth_kind"),
            socket_mark_mm: profile["socket_mark_mm"].as_f64(),
            angle_deg,
            wall_mm: report["source"]["wall_stations_from_joint_mm"][0][1].as_f64(),
        })
    }

    /// How far the joint reaches along the tube from the joint centre: the
    /// lug mouth or sleeve end of a socket, else the deepest point of the cut.
    /// A partial cut's seat-tube miter reaches past its square station, so the
    /// socket mark, not the deepest point, is where the lug ends.
    fn extent(&self) -> Option<f64> {
        if self.socket_mark_mm.is_some() {
            return self.socket_mark_mm;
        }
        let deepest = self.outer_depth_mm?[1].max(self.inner_depth_mm?[1]);
        Some(deepest + self.depth_mm.unwrap_or(0.))
    }

    fn unsupported(joint: &'static str) -> Self {
        Self {
            joint: joint.into(),
            status: "unsupported_profile".into(),
            flange_status: None,
            outer_depth_mm: None,
            inner_depth_mm: None,
            max_entry_mm: None,
            centre_deg: None,
            method: None,
            kind: miter(),
            gap_mm: 0.,
            depth_mm: None,
            depth_kind: None,
            socket_mark_mm: None,
            angle_deg: None,
            wall_mm: None,
        }
    }
}

/// #235: the length contract for allowances, stock and labels (G4).
#[derive(Serialize)]
struct Lengths {
    center_to_center_mm: f64,
    /// Visible tube between the joint faces: long point to long point of a
    /// miter, the lug mouth or sleeve end of a socket.
    finished_mm: f64,
    /// Stock to cut: the finished length plus each end's socket depth or overlap.
    cut_mm: f64,
    /// Per end, in the member's start/end order: socket depth or overlap (0 for a miter).
    end_depths_mm: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    rough_cut_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filing_allowance_mm: Option<f64>,
    /// #245: facing or reaming stock per end (head tube top/bottom, BB shell left/drive).
    #[serde(skip_serializing_if = "Option::is_none")]
    allowance_mm: Option<[f64; 2]>,
}

fn lengths(chord: f64, cuts: &[Cut], finished: &Finished) -> Lengths {
    let depth = |i: usize| cuts.get(i).and_then(|c| c.depth_mm).unwrap_or(0.);
    let end_depths_mm = [depth(0), depth(1)];
    let allowance = cuts.iter().filter(|c| c.kind != "square").count() as f64 * 5.;
    Lengths {
        rough_cut_mm: Some((finished.axial_envelope_mm + allowance).ceil()),
        filing_allowance_mm: Some(allowance),
        center_to_center_mm: chord,
        finished_mm: finished.axial_envelope_mm - end_depths_mm[0] - end_depths_mm[1],
        cut_mm: finished.axial_envelope_mm,
        end_depths_mm,
        allowance_mm: None,
    }
}

/// #295: a seat tube with its bottom-bracket end, cut from the top of the tube
/// to the cope's long point (the shallowest cut), where the tube stays longest:
/// the stock length the builder cuts to. A lug socket's depth is hidden in the
/// lug, as on the other tubes (`lengths`).
fn coped(length: f64, chord: f64, cut: &Cut) -> Option<Lengths> {
    if cut.status == "incomplete" || cut.max_entry_mm.unwrap_or(f64::INFINITY) > EPS {
        return None;
    }
    let cut_mm = length - cut.outer_depth_mm?[0].min(cut.inner_depth_mm?[0]);
    let socket = cut.depth_mm.unwrap_or(0.);
    let allowance = if cut.kind == "square" { 0. } else { 5. };
    (cut_mm - socket > EPS).then_some(Lengths {
        rough_cut_mm: Some((cut_mm + allowance).ceil()),
        filing_allowance_mm: Some(allowance),
        center_to_center_mm: chord,
        finished_mm: cut_mm - socket,
        cut_mm,
        end_depths_mm: [socket, 0.],
        allowance_mm: None,
    })
}

/// #245: a faced head tube or BB shell, cut long by its allowance at each end;
/// the finished length stays the declared dimension the drawing shows.
fn faced(length: f64, allowance: [f64; 2]) -> Lengths {
    Lengths {
        center_to_center_mm: length,
        finished_mm: length,
        cut_mm: length + allowance[0] + allowance[1],
        end_depths_mm: [0.; 2],
        rough_cut_mm: None,
        filing_allowance_mm: None,
        allowance_mm: Some(allowance),
    }
}

/// #235: where the thin middle of a butted wall reaches a joint. The wall
/// stations run from the joint centre (`wall_stations_from_joint_mm`); the thin
/// middle starts where the wall first reaches its minimum. The joint needs the
/// butt up to its extent (deepest cut point, or the lug mouth / sleeve end).
fn butt_short(member: &str, cut: &Cut, report: &Value) -> Option<Value> {
    let [_, start] = crate::bench::butt(report)?;
    // The thin end of a single-butted tube has no butt to fall short.
    if start == 0. {
        return None;
    }
    let extent = cut.extent()?;
    (extent > start + EPS).then(|| {
        let short = extent - start;
        json!({"code":"butt_short", "member":member, "joint":cut.joint,
            "thin_wall_from_joint_mm":start, "joint_extent_mm":extent, "shortfall_mm":short,
            "message":format!("{member}: the thin middle reaches the {} joint; the butt is {short:.1} mm short", cut.joint)})
    })
}

#[derive(Serialize, Deserialize)]
struct Finished {
    pointwise_span_mm: [f64; 2],
    axial_envelope_mm: f64,
    outer_top_span_mm: f64,
    outer_bottom_span_mm: f64,
    sample_step_deg: Option<f64>,
}

fn finished(length: f64, cuts: &[Cut], start: &Value, end: &Value) -> Option<Finished> {
    let [a, b] = cuts else { return None };
    if [a, b]
        .iter()
        .any(|cut| cut.status == "incomplete" || cut.max_entry_mm.unwrap_or(f64::INFINITY) > EPS)
    {
        return None;
    }
    if norm(sub(
        vector(&start["source"]["seam_direction"]).ok()?,
        vector(&end["source"]["seam_direction"]).ok()?,
    )) > EPS
        || norm(sub(
            vector(&start["source"]["quarter_turn_direction"]).ok()?,
            vector(&end["source"]["quarter_turn_direction"]).ok()?,
        )) > EPS
    {
        return None;
    }
    let left = start["samples"].as_array()?;
    let right = end["samples"].as_array()?;
    if left.len() != right.len() || left.is_empty() {
        return None;
    }
    let span = |a: &Value, b: &Value, key| {
        Some(length - a[key]["axial_mm"].as_f64()? - b[key]["axial_mm"].as_f64()?)
    };
    let taper = start["source"]["outside_section"]["kind"] == "round_taper";
    let angular_scale = |report: &Value| {
        if taper {
            report["wrap_mm"].as_f64()
        } else {
            Some(1.)
        }
    };
    let (start_scale, end_scale) = (angular_scale(start)?, angular_scale(end)?);
    let mut min = f64::INFINITY;
    let mut max: f64 = 0.;
    for (a, b) in left.iter().zip(right) {
        if (a["wrap_mm"].as_f64()? / start_scale - b["wrap_mm"].as_f64()? / end_scale).abs() > EPS {
            return None;
        }
        for key in ["outer", "inner"] {
            let span = span(a, b, key)?;
            if span <= EPS {
                return None;
            }
            min = min.min(span);
            max = max.max(span);
        }
    }
    let shallowest = |cut: &Cut| Some(cut.outer_depth_mm?[0].min(cut.inner_depth_mm?[0]));
    Some(Finished {
        pointwise_span_mm: [min, max],
        axial_envelope_mm: length - shallowest(a)? - shallowest(b)?,
        outer_top_span_mm: span(&left[0], &right[0], "outer")?,
        outer_bottom_span_mm: span(&left[left.len() / 2], &right[right.len() / 2], "outer")?,
        sample_step_deg: start["sample_step_deg"].as_f64(),
    })
}

#[derive(Default, Serialize)]
struct Stock {
    code: Option<String>,
    source: Option<String>,
    length_mm: Option<f64>,
    trim_start_mm: Option<f64>,
    trim_end_mm: Option<f64>,
    reversed: Option<bool>,
    /// #240: butted, tapered or bent stock: a part keeps its declared trims
    /// and orientation, alone on its piece.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    fixed_layout: bool,
}

#[derive(Serialize)]
struct Member {
    id: String,
    basis: &'static str,
    center_to_center_mm: f64,
    developed_length_mm: f64,
    stock: Stock,
    cuts: Vec<Cut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outer_edges_mm: Option<[f64; 2]>,
    finished: Option<Finished>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lengths: Option<Lengths>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    diagnostics: Vec<Value>,
}

impl Member {
    fn new(id: impl Into<String>, basis: &'static str, chord: f64, developed: f64) -> Self {
        Self {
            id: id.into(),
            basis,
            center_to_center_mm: chord,
            developed_length_mm: developed,
            stock: Stock::default(),
            cuts: Vec::new(),
            phase_deg: None,
            outer_edges_mm: None,
            finished: None,
            lengths: None,
            diagnostics: Vec::new(),
        }
    }

    /// Lengths and butting diagnostics from the member's cuts and their studies.
    fn conclude(&mut self, reports: &[Value]) {
        if let [a, b] = self.cuts.as_slice() {
            let (first, second) = if crate::bench::order(&a.joint).1 == 1 {
                (a, b)
            } else {
                (b, a)
            };
            self.phase_deg = first
                .centre_deg
                .zip(second.centre_deg)
                .map(|(a, b)| crate::bench::delta(a, b));
        }
        self.outer_edges_mm = self
            .finished
            .as_ref()
            .map(|f| [f.outer_top_span_mm, f.outer_bottom_span_mm]);
        self.lengths = self
            .finished
            .as_ref()
            .map(|f| lengths(self.center_to_center_mm, &self.cuts, f));
        // Socket depths longer than the tube leave no visible tube between the joints.
        if let Some(l) = self
            .lengths
            .as_ref()
            .filter(|l| l.finished_mm <= EPS && l.end_depths_mm.iter().any(|d| *d > 0.))
        {
            self.diagnostics.push(json!({"code":"sockets_overlap", "member":self.id,
                "finished_mm":l.finished_mm, "end_depths_mm":l.end_depths_mm,
                "message":format!("{}: the socket depths at both ends leave no visible tube ({:.1} mm finished)",
                    self.id, l.finished_mm)}));
        }
        for report in reports {
            let joint = report["joint"].as_str().unwrap_or_default();
            let joint = if joint == "down_bb" {
                "down_bb_seat"
            } else {
                joint
            };
            if let Some(cut) = self.cuts.iter().find(|c| c.joint == joint) {
                self.diagnostics.extend(butt_short(&self.id, cut, report));
            }
        }
    }
}

// Legacy proxy paths store the vertex and fillet radius, not the arc length.
fn rounded_length(path: &Value, skip: usize) -> CoreResult<(f64, f64)> {
    let points = path["points"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Missing tube path"))?;
    let points = points
        .iter()
        .skip(skip)
        .map(vector)
        .collect::<CoreResult<Vec<_>>>()?;
    let start = points
        .first()
        .ok_or_else(|| CoreError::geometry("Empty tube path"))?;
    let end = points.last().unwrap();
    let chord = norm(sub(*end, *start));
    let mut developed = points
        .windows(2)
        .map(|p| norm(sub(p[1], p[0])))
        .sum::<f64>();
    if let ([a, b, c], Some(radius)) = (points.as_slice(), path["radius"].as_f64()) {
        let turn = dot(unit(sub(*b, *a))?, unit(sub(*c, *b))?)
            .clamp(-1., 1.)
            .acos();
        developed += radius * (turn - 2. * (turn / 2.).tan());
    }
    Ok((chord, developed))
}

fn custom_stock(spec: &FrameSpec, role: &str, tube: &Value) -> Stock {
    let override_ = &spec.tube_overrides[role];
    Stock {
        code: Some("CUSTOM".into()),
        source: Some(override_.source.clone()),
        // Centreline stations (#181) describe the tube itself: no longer stock.
        length_mm: if override_.on_centreline() {
            tube["path"]["length_mm"].as_f64()
        } else {
            Some(override_.stock_length_mm)
        },
        trim_start_mm: tube["trim_start_mm"].as_f64(),
        trim_end_mm: tube["trim_end_mm"].as_f64(),
        reversed: Some(override_.reverse),
        fixed_layout: override_.on_centreline()
            || !override_.bends.is_empty()
            || override_.stations.windows(2).any(|w| {
                (
                    w[0].kind.as_str(),
                    w[0].width_mm,
                    w[0].height_mm,
                    w[0].wall_mm,
                ) != (
                    w[1].kind.as_str(),
                    w[1].width_mm,
                    w[1].height_mm,
                    w[1].wall_mm,
                )
            }),
    }
}

fn front_members(spec: &FrameSpec, frame: &Value) -> CoreResult<Vec<Member>> {
    let mut members = Vec::new();
    for (role, joints, reversed) in [
        (
            "top_tube",
            &["top_seat", "top_head"][..],
            spec.top_tube.reverse,
        ),
        (
            "down_tube",
            &["down_bb_seat", "down_head"][..],
            spec.down_tube.reverse,
        ),
    ] {
        let tube = &frame["tubes"][role];
        if tube.is_null() {
            continue;
        }
        let chord = tube["length"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing resolved tube length"))?;
        let custom = &frame["tubing"][role];
        let is_custom = spec.tube_overrides.contains_key(role);
        let length = custom["path"]["length_mm"].as_f64().unwrap_or(chord);
        let mut row = Member::new(
            role,
            if is_custom {
                "custom_stock"
            } else {
                "catalog_stock"
            },
            chord,
            length,
        );
        row.stock = if is_custom {
            custom_stock(spec, role, custom)
        } else {
            let text = |field| tube["stock"][field].as_str().map(str::to_owned);
            Stock {
                code: text("code"),
                source: text("source_id"),
                length_mm: tube["stock"]["length"].as_f64(),
                trim_start_mm: tube["trim_start"].as_f64(),
                trim_end_mm: tube["trim_end"].as_f64(),
                reversed: Some(reversed),
                fixed_layout: tube["stock"]["thickness"]
                    .as_array()
                    .is_some_and(|t| t.windows(2).any(|w| w[0] != w[1])),
            }
        };
        let mut reports = Vec::new();
        for &joint in joints {
            match miters::study_resolved(spec, frame, joint, None, false, Default::default(), false)
            {
                Ok(report) => {
                    row.cuts.push(Cut::modeled(joint, &report)?);
                    reports.push(report);
                }
                Err(e) if e.message.starts_with("Miter development requires") => {
                    row.cuts.push(Cut::unsupported(joint))
                }
                Err(e) => return Err(e),
            }
        }
        if let [start, end] = reports.as_slice() {
            row.finished = finished(length, &row.cuts, start, end);
        }
        row.conclude(&reports);
        members.push(row);
    }
    Ok(members)
}

fn fitted_ends(
    spec: &FrameSpec,
    frame: &Value,
    id: &str,
    length: f64,
) -> CoreResult<(Vec<Cut>, Finished, f64)> {
    let mut cuts = Vec::new();
    let mut reports = Vec::new();
    for end in ["start", "end"] {
        let joint = format!("extra:{id}:{end}");
        let report =
            miters::study_resolved(spec, frame, &joint, None, false, Default::default(), false)?;
        cuts.push(Cut::modeled(&joint, &report)?);
        reports.push(report);
    }
    let span = finished(length, &cuts, &reports[0], &reports[1]).ok_or_else(|| {
        CoreError::geometry(format!(
            "{id}: incomplete or intersecting miters; move the attachment farther inside the host"
        ))
    })?;
    // Independent end cuts must leave an intact cross-section between them.
    if cuts
        .iter()
        .map(|c| c.outer_depth_mm.unwrap()[1].max(c.inner_depth_mm.unwrap()[1]))
        .sum::<f64>()
        >= length
    {
        return Err(CoreError::geometry(format!("{id}: overlapping end cuts")));
    }
    let removed = reports
        .iter()
        .map(|r| r["estimated_removed_mm3"].as_f64().unwrap())
        .sum();
    Ok((cuts, span, removed))
}

/// Lower clearance bound from the straight stock to other modeled straight members.
fn member_clearances(spec: &FrameSpec, frame: &Value, tube: &Value) -> Vec<Value> {
    let a = vector(&tube["start"]).expect("resolved start");
    let v = sub(vector(&tube["end"]).expect("resolved end"), a);
    let radius = tube["diameter_mm"].as_f64().unwrap() / 2.;
    let mut rows = vec![];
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
    .chain(
        frame["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["id"].as_str()),
    ) {
        if ["id", "start_host", "end_host"]
            .iter()
            .any(|key| tube[key] == host)
        {
            continue;
        }
        let Some((b, end, diameters)) = miters::extra_host_envelope(spec, frame, host) else {
            continue;
        };
        let w = sub(end, b);
        // Closest points on two finite segments are either at an endpoint or at the
        // common perpendicular of their infinite lines when both stations lie inside.
        let to_segment = |point, start, direction| {
            let delta = sub(point, start);
            norm(sub(
                delta,
                scale(
                    direction,
                    (dot(delta, direction) / dot(direction, direction)).clamp(0., 1.),
                ),
            ))
        };
        let mut distance = to_segment(a, b, w)
            .min(to_segment(add(a, v), b, w))
            .min(to_segment(b, a, v))
            .min(to_segment(end, a, v));
        let normal = geometry::cross(v, w);
        let denom = dot(normal, normal);
        if denom > 1e-12 {
            let delta = sub(b, a);
            let s = dot(geometry::cross(delta, w), normal) / denom;
            let t = dot(geometry::cross(delta, v), normal) / denom;
            if (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t) {
                distance = distance.min(norm(sub(add(a, scale(v, s)), add(b, scale(w, t)))));
            }
        }
        let clearance = distance - radius - diameters[0].max(diameters[1]) / 2.;
        rows.push(json!({"target_id":host,"lower_mm":clearance,"status":if clearance>EPS {"clear"}else{"possible_contact"}}));
    }
    rows
}

pub(crate) fn finish_members(spec: &FrameSpec, frame: &mut Value) -> CoreResult<()> {
    for i in 0..frame["extra_tubes"].as_array().map_or(0, Vec::len) {
        let t = &frame["extra_tubes"][i];
        let density = match t["material"].as_str() {
            Some("steel") => 7.85,
            Some("aluminium") => 2.70,
            Some("titanium") => 4.51,
            _ => continue,
        };
        let (cuts, span, removed) = fitted_ends(
            spec,
            frame,
            t["id"].as_str().unwrap(),
            t["length_mm"].as_f64().unwrap(),
        )?;
        let volume = t["volume_mm3"].as_f64().unwrap() - removed;
        let clearances = member_clearances(spec, frame, t);
        frame["extra_tubes"][i]["member_clearances"] = json!(clearances);
        frame["extra_tubes"][i]["fabrication"] = json!({"cuts":cuts,"finished":span,
            "estimated_removed_mm3":removed,
            "estimated_mass_g":volume*density/1000., "assumed_density_g_cm3":density});
    }
    // A previously fitted host has no complete cylindrical surface inside its end cuts.
    // Bound the new joint footprint on that host before accepting either tube.
    let tubes = frame["extra_tubes"].as_array().expect("resolved members");
    for tube in tubes.iter().filter(|t| t["fabrication"].is_object()) {
        let axis = unit(sub(vector(&tube["end"])?, vector(&tube["start"])?))?;
        for end in ["start", "end"] {
            let host_id = &tube[format!("{end}_host")];
            let Some(host) = tubes
                .iter()
                .find(|h| h["id"] == *host_id && h["fabrication"].is_object())
            else {
                continue;
            };
            let origin = vector(&host["start"])?;
            let host_axis = unit(sub(vector(&host["end"])?, origin))?;
            let sine = norm(geometry::cross(axis, host_axis));
            let radius_sum = (tube["diameter_mm"].as_f64().unwrap()
                + host["diameter_mm"].as_f64().unwrap())
                / 2.;
            let margin = radius_sum / sine;
            let station = dot(sub(vector(&tube[end])?, origin), host_axis);
            let depth = |i: usize| {
                let c = &host["fabrication"]["cuts"][i];
                c["outer_depth_mm"][1]
                    .as_f64()
                    .unwrap()
                    .max(c["inner_depth_mm"][1].as_f64().unwrap())
            };
            if station - margin <= depth(0)
                || station + margin >= host["length_mm"].as_f64().unwrap() - depth(1)
            {
                return Err(CoreError::geometry(format!(
                    "Attachment overlaps the fitted end of {host_id}"
                )));
            }
        }
    }
    Ok(())
}

/// The same cut-list rows as the workshop report, from geometry already solved.
#[cfg(feature = "shop-sheet-data")]
pub fn resolved_workshop_members(spec: &FrameSpec, frame: &Value) -> CoreResult<Value> {
    Ok(json!(members(spec, frame, Setup::default())?))
}

fn members(spec: &FrameSpec, frame: &Value, setup: Setup) -> CoreResult<Vec<Member>> {
    let mut rows = front_members(spec, frame)?;
    for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
        let length = tube["length_mm"].as_f64().unwrap();
        let id = tube["id"].as_str().unwrap();
        let mut row = Member::new(format!("extra_tube_{id}"), "study_geometry", length, length);
        if !tube["material"].is_null() {
            row.stock.code = tube["material"].as_str().map(str::to_owned);
            row.cuts =
                serde_json::from_value(tube["fabrication"]["cuts"].clone()).expect("resolved cuts");
            row.finished = Some(
                serde_json::from_value(tube["fabrication"]["finished"].clone())
                    .expect("resolved finished length"),
            );
            row.conclude(&[]);
        }
        rows.push(row);
    }
    let seat = &frame["tubing"]["seat_tube"];
    let mut seat_row = if spec.tube_overrides.contains_key("seat_tube") {
        let length = seat["path"]["length_mm"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing custom seat tube length"))?;
        let mut row = Member::new("seat_tube", "custom_stock", spec.seat_length, length);
        row.stock = custom_stock(spec, "seat_tube", seat);
        row
    } else {
        let (chord, length) = rounded_length(&frame["seat_curve"], 0)?;
        Member::new("seat_tube", "study_geometry", chord, length)
    };
    // #295: the BB end is a cope; the cut list measures to its long point.
    if !spec
        .topology
        .as_ref()
        .is_some_and(|topology| topology.omit_seat_tube)
    {
        match miters::study_resolved(
            spec,
            frame,
            "seat_bb",
            None,
            false,
            Default::default(),
            false,
        ) {
            Ok(report) => {
                let cut = Cut::modeled("seat_bb", &report)?;
                seat_row.cuts.push(cut);
                seat_row.conclude(std::slice::from_ref(&report));
                seat_row.lengths = coped(
                    seat_row.developed_length_mm,
                    seat_row.center_to_center_mm,
                    seat_row.cuts.last().unwrap(),
                );
                if seat_row.lengths.is_some()
                    && (seat_row.center_to_center_mm - seat_row.developed_length_mm).abs() < EPS
                {
                    if let Some(samples) = report["samples"].as_array() {
                        seat_row.outer_edges_mm = Some([0, samples.len() / 2].map(|i| {
                            seat_row.developed_length_mm
                                - samples[i]["outer"]["axial_mm"].as_f64().unwrap()
                        }));
                    }
                }
            }
            // The seat tube listed before #295 without this cope: a joint the
            // study refuses must not take the whole cut list down.
            Err(_) => seat_row.cuts.push(Cut::unsupported("seat_bb")),
        }
    }
    rows.push(seat_row);
    for (id, length, allowance) in [
        (
            "head_tube",
            spec.head_length,
            [setup.head_top_allowance_mm, setup.head_bottom_allowance_mm],
        ),
        (
            "bb_shell",
            spec.bb_width,
            [setup.bb_left_allowance_mm, setup.bb_drive_allowance_mm],
        ),
    ] {
        let mut row = Member::new(id, "declared_dimension", length, length);
        row.lengths = Some(faced(length, allowance));
        rows.push(row);
    }
    let explicit = frame["rear_triangle"]["stays"].as_object();
    for (id, key, side, chain, joint, rear_joint) in [
        (
            "chainstay_left",
            "chain_left",
            "Left",
            true,
            "chain_left_bb",
            "chain_left_dropout",
        ),
        (
            "chainstay_drive",
            "chain_drive",
            "Drive",
            true,
            "chain_drive_bb",
            "chain_drive_dropout",
        ),
        (
            "seatstay_left",
            "seat_left",
            "Left",
            false,
            "seat_left_seat",
            "seat_left_dropout",
        ),
        (
            "seatstay_drive",
            "seat_drive",
            "Drive",
            false,
            "seat_drive_seat",
            "seat_drive_dropout",
        ),
    ] {
        let row = if let Some(stays) = explicit {
            let stay = &stays[key];
            let chord = norm(sub(vector(&stay["end_mm"])?, vector(&stay["start_mm"])?));
            let length = stay["length_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Missing resolved stay length"))?;
            let mut row = Member::new(id, "declared_path", chord, length);
            // A catalogue stay is cut from its printed stock: the tip (stock
            // origin) sits at the dropout end, which is this member's end.
            let catalog = &stay["catalog_tube"];
            if catalog.is_object() {
                row.stock = Stock {
                    code: catalog["code"].as_str().map(str::to_owned),
                    source: catalog["source"].as_str().map(str::to_owned),
                    length_mm: catalog["stock_length_mm"].as_f64(),
                    trim_start_mm: catalog["tip_cut_mm"].as_f64(),
                    trim_end_mm: catalog["far_cut_mm"].as_f64(),
                    reversed: Some(true),
                    fixed_layout: true,
                };
            }
            let hoods = &frame["rear_triangle"]["dropouts"]["hood_envelopes"];
            let has_hood = !stay["dropout_flange"].is_null()
                || !hoods[if side == "Left" { "left" } else { "drive" }].is_null();
            let mut reports = Vec::new();
            for joint in [Some(joint), has_hood.then_some(rear_joint)]
                .into_iter()
                .flatten()
            {
                match miters::study_resolved(
                    spec,
                    frame,
                    joint,
                    None,
                    false,
                    Default::default(),
                    false,
                ) {
                    Ok(report) => {
                        row.cuts.push(Cut::modeled(joint, &report)?);
                        reports.push(report);
                    }
                    Err(e) if e.code == "geometry_error" => row.cuts.push(Cut::unsupported(joint)),
                    Err(e) => return Err(e),
                }
            }
            if let [start, end] = reports.as_slice() {
                if stay["segments"].as_array().unwrap().len() == 1 {
                    row.finished = finished(length, &row.cuts, start, end);
                }
            }
            row.conclude(&reports);
            row
        } else if chain {
            let skip = usize::from(side == "Drive" && spec.chainstay_layout == "legacy_yoke");
            let (chord, length) = rounded_length(&frame["chainstay_paths"][side], skip)?;
            Member::new(
                id,
                if skip == 1 {
                    "study_geometry_from_yoke"
                } else {
                    "study_geometry"
                },
                chord,
                length,
            )
        } else {
            let stay = &frame["study_proxies"]["seatstays"][side];
            let length = norm(sub(vector(&stay["end"])?, vector(&stay["start"])?));
            Member::new(id, "study_geometry", length, length)
        };
        rows.push(row);
    }
    for (role, start_joint, end_joint) in [
        ("chain_bridge", "chain_bridge_drive", "chain_bridge_left"),
        ("seat_bridge", "seat_bridge_drive", "seat_bridge_left"),
    ] {
        let bridge = &frame["rear_triangle"]["bridges"][role];
        if bridge.is_null() {
            continue;
        }
        let chord = norm(sub(
            vector(&bridge["end_mm"])?,
            vector(&bridge["start_mm"])?,
        ));
        let length = bridge["length_mm"].as_f64().unwrap();
        let mut row = Member::new(role, "declared_path", chord, length);
        let mut reports = Vec::new();
        for joint in [start_joint, end_joint] {
            match miters::study_resolved(spec, frame, joint, None, false, Default::default(), false)
            {
                Ok(report) => {
                    row.cuts.push(Cut::modeled(joint, &report)?);
                    reports.push(report);
                }
                Err(e) if e.code == "geometry_error" => row.cuts.push(Cut::unsupported(joint)),
                Err(e) => return Err(e),
            }
        }
        if let [start, end] = reports.as_slice() {
            row.finished = finished(length, &row.cuts, start, end);
        }
        row.conclude(&reports);
        rows.push(row);
    }
    Ok(rows)
}

fn number(value: f64) -> String {
    format!("{:.6}", if value.abs() < 0.0000005 { 0. } else { value })
}

fn maybe(value: Option<f64>) -> String {
    value.map(number).unwrap_or_default()
}

fn csv_cell(value: &str) -> String {
    let leading = value.trim_start();
    let prefix = if leading.starts_with(['=', '+', '-', '@']) && value.parse::<f64>().is_err()
        || value.starts_with(['\r', '\n', '\t'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{}{}\"", prefix, value.replace('"', "\"\""))
}

pub fn write_csv_row(out: &mut String, row: impl IntoIterator<Item = String>) {
    out.push_str(
        &row.into_iter()
            .map(|v| csv_cell(&v))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
}

fn fixture_csv(project: &str, setup: Setup, points: &[Datum], settings: &[Setting]) -> String {
    let mut out = "project,origin,tilt_deg,head_lower_extension_mm,head_upper_extension_mm,id,basis,x_mm,y_mm,z_mm,value,unit\r\n".to_owned();
    let base = || {
        vec![
            project.into(),
            match setup.origin {
                Origin::Bb => "bb",
                Origin::RearAxle => "rear_axle",
            }
            .into(),
            number(setup.tilt_deg),
            number(setup.head_lower_extension_mm),
            number(setup.head_upper_extension_mm),
        ]
    };
    for p in points {
        let [x, y, z] = p.point_mm;
        let mut row = base();
        row.extend([
            p.id.clone(),
            p.basis.into(),
            number(x),
            number(y),
            number(z),
            String::new(),
            String::new(),
        ]);
        write_csv_row(&mut out, row);
    }
    for s in settings {
        let mut row = base();
        row.extend([
            s.id.into(),
            "dimension".into(),
            String::new(),
            String::new(),
            String::new(),
            number(s.value),
            s.unit.into(),
        ]);
        write_csv_row(&mut out, row);
    }
    out
}

fn cutlist_csv(spec: &FrameSpec, resources: &Resources, members: &[Member]) -> String {
    let mut out = concat!(
        "project,member,basis,center_to_center_mm,developed_mm,stock_code,stock_source,stock_mm,",
        "trim_start_mm,trim_end_mm,reversed,",
        "cut_start_status,cut_start_outer_min_mm,cut_start_outer_max_mm,cut_start_inner_min_mm,cut_start_inner_max_mm,",
        "cut_end_status,cut_end_outer_min_mm,cut_end_outer_max_mm,cut_end_inner_min_mm,cut_end_inner_max_mm,",
        "span_min_mm,span_max_mm,axial_envelope_mm,outer_top_span_mm,outer_bottom_span_mm,",
        "finished_mm,cut_mm,cut_start_method,cut_start_kind,cut_start_depth_mm,",
        "cut_end_method,cut_end_kind,cut_end_depth_mm,butt_short_mm,rough_cut_mm,filing_allowance_mm,phase_deg,",
        "chosen_material,stock_alloy,material_conflict\r\n"
    ).to_owned();
    for m in members {
        let cut = |id: &str| {
            let model = m.cuts.iter().find(|c| c.joint == id);
            let range =
                |r: Option<[f64; 2]>| r.map(|[a, b]| [number(a), number(b)]).unwrap_or_default();
            let [outer_min, outer_max] = range(model.and_then(|c| c.outer_depth_mm));
            let [inner_min, inner_max] = range(model.and_then(|c| c.inner_depth_mm));
            [
                model
                    .map(|c| c.status.clone())
                    .unwrap_or_else(|| "not_modeled".into()),
                outer_min,
                outer_max,
                inner_min,
                inner_max,
            ]
        };
        let end = match m.id.as_str() {
            "top_tube" => "top_head",
            "down_tube" => "down_head",
            "chainstay_left" => "chain_left_dropout",
            "chainstay_drive" => "chain_drive_dropout",
            "seatstay_left" => "seat_left_dropout",
            "seatstay_drive" => "seat_drive_dropout",
            "chain_bridge" => "chain_bridge_left",
            "seat_bridge" => "seat_bridge_left",
            _ => "",
        };
        let start = match m.id.as_str() {
            "top_tube" => "top_seat",
            "seat_tube" => "seat_bb",
            "down_tube" => "down_bb_seat",
            "chainstay_left" => "chain_left_bb",
            "chainstay_drive" => "chain_drive_bb",
            "seatstay_left" => "seat_left_seat",
            "seatstay_drive" => "seat_drive_seat",
            "chain_bridge" => "chain_bridge_drive",
            "seat_bridge" => "seat_bridge_drive",
            _ => "",
        };
        // The chosen material beside the catalogue's alloy, as the purchase list has it.
        // A tube with its own profile no longer uses the catalogue stock.
        let role = crate::member_mass::member_role_id_for(spec, &m.id);
        let info = crate::member_mass::member_material_info(spec, role, resources);
        let own = spec.tube_overrides.get(&m.id);
        let chosen = info.chosen.or_else(|| own.and_then(|tube| tube.material));
        let alloy = info.stock_alloy.filter(|_| own.is_none());
        let conflict = chosen.zip(alloy).is_some_and(|(chosen, alloy)| chosen != alloy);
        let name = |m: Option<crate::tubing::TubeMaterial>| {
            m.map_or("", crate::member_mass::material_name).to_owned()
        };
        let materials = [
            name(chosen),
            name(alloy),
            if conflict { "material_conflict" } else { "" }.into(),
        ];
        let fields = [
            spec.name.clone(),
            m.id.clone(),
            m.basis.into(),
            number(m.center_to_center_mm),
            number(m.developed_length_mm),
            m.stock.code.clone().unwrap_or_default(),
            m.stock.source.clone().unwrap_or_default(),
            maybe(m.stock.length_mm),
            maybe(m.stock.trim_start_mm),
            maybe(m.stock.trim_end_mm),
            m.stock.reversed.map(|v| v.to_string()).unwrap_or_default(),
        ];
        let finished = [
            maybe(m.finished.as_ref().map(|f| f.pointwise_span_mm[0])),
            maybe(m.finished.as_ref().map(|f| f.pointwise_span_mm[1])),
            maybe(m.finished.as_ref().map(|f| f.axial_envelope_mm)),
            maybe(m.outer_edges_mm.map(|e| e[0])),
            maybe(m.outer_edges_mm.map(|e| e[1])),
        ];
        let method = |id: &str| {
            let model = m.cuts.iter().find(|c| c.joint == id);
            [
                model.and_then(|c| c.method.clone()).unwrap_or_default(),
                model.map(|c| c.kind.clone()).unwrap_or_default(),
                maybe(model.and_then(|c| c.depth_mm)),
            ]
        };
        let lengths = m.lengths.as_ref();
        let short = m
            .diagnostics
            .iter()
            .filter_map(|d| d["shortfall_mm"].as_f64())
            .reduce(f64::max);
        let joining = [
            maybe(lengths.map(|l| l.finished_mm)),
            maybe(lengths.map(|l| l.cut_mm)),
        ]
        .into_iter()
        .chain(method(start))
        .chain(method(end))
        .chain([
            maybe(short),
            maybe(lengths.and_then(|l| l.rough_cut_mm)),
            maybe(lengths.and_then(|l| l.filing_allowance_mm)),
            maybe(m.phase_deg),
        ]);
        write_csv_row(
            &mut out,
            fields
                .into_iter()
                .chain(cut(start))
                .chain(cut(end))
                .chain(finished)
                .chain(joining)
                .chain(materials),
        );
    }
    out
}

/// #240: the cutting stock plan of the report's cut list for a `stock` request.
#[cfg(feature = "stock-plan")]
fn with_stock_plan(mut report: Value, project: &str, stock: &Value) -> CoreResult<Value> {
    let (plan, csv) = bikecraft_stock::plan(project, &report["cutlist"]["members"], stock)
        .map_err(|e| CoreError::new("validation_error", "/payload/stock", e))?;
    report["stock_plan"] = plan;
    report["stock_csv"] = json!(csv);
    Ok(report)
}

/// `inspection`: the document's finished-frame readings (#242), carried in at the
/// dispatch boundary so the report and its CSV list them with the cut list.
pub(crate) fn analyze(
    spec: &FrameSpec,
    resources: &Resources,
    setup: Setup,
    inspection: Option<&Value>,
    stock: &Value,
) -> CoreResult<Value> {
    setup.validate(spec.head_length)?;
    let frame = geometry::solve(spec, resources)?;
    let design = crate::inspection::design(spec, &frame)?;
    let (inspection, inspection_csv) = crate::inspection::report(&spec.name, &design, inspection);
    let (points, settings) = fixture(spec, &frame, setup)?;
    let members = members(spec, &frame, setup)?;
    let diagnostics: Vec<&Value> = members.iter().flat_map(|m| &m.diagnostics).collect();
    let fixture_csv = fixture_csv(&spec.name, setup, &points, &settings);
    let cutlist_csv = cutlist_csv(spec, resources, &members);
    let readings: Vec<_> = members
        .iter()
        .flat_map(|m| {
            let role = crate::member_mass::member_role_id_for(spec, &m.id);
            m.cuts
                .iter()
                .map(move |c| (c.joint.as_str(), Some(role), c.angle_deg, c.wall_mm))
        })
        .collect();
    let joints = crate::joint_sheet::report_with_members(spec, resources, &readings);
    let report = json!({
        "joints":joints,
        "schema_version":1, "project":spec.name, "source_id":spec.source_id,
        "units":{"length":"mm","angle":"deg"}, "setup":setup,
        "coordinate_system":"X forward, Y rider-left, Z up before fixture tilt; positive tilt raises the forward direction",
        "fixture":{"points":points,"settings":settings},
        "cutlist":{"members":members, "diagnostics":diagnostics},
        "fixture_csv":fixture_csv, "cutlist_csv":cutlist_csv,
        "inspection":inspection, "inspection_csv":inspection_csv,
        "limitations":["Generic fixture datums and nominal bearing faces; validate real tools and support surfaces.",
            "Developed centreline and stock trim are distinct from the sampled post-cut axial envelope.",
            "Finished values require two usable sampled cuts. The secondary seat tube relief and welding allowance are not included.",
            "Cut length = finished length + each end's lug socket depth or sleeve overlap; a fit-up gap shortens both. Butting is checked against the resolved wall stations of catalogue and custom stock.",
            "Head tube and BB shell cut lengths add the facing and reaming allowance; their finished lengths stay the declared dimensions."]
    });
    // Canonical eight-member mass report, from the same solve as the lengths.
    // Native only, so the WASM startup module and Disegno tree cannot reach it.
    #[cfg(not(target_family = "wasm"))]
    let report = {
        let mut report = report;
        report["member_masses"] = crate::member_mass::report(spec, &frame, None, resources);
        report
    };
    #[cfg(feature = "stock-plan")]
    let report = with_stock_plan(report, &spec.name, stock)?;
    #[cfg(not(feature = "stock-plan"))]
    let _ = stock;
    Ok(report)
}

#[cfg(test)]
mod tests {
    //! #235: cut lengths follow each end's joint method (#233 cut profiles).
    use super::*;

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    /// The tapered top tube fixture: both top tube cuts pair up.
    fn road(edit: impl FnOnce(&mut Value)) -> FrameSpec {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/round_taper_miter.json"
        ))
        .unwrap();
        let mut doc = crate::documents::load_document(&raw).unwrap();
        edit(&mut doc["geometry"]);
        crate::models::frame_spec(&doc["geometry"]).unwrap()
    }

    fn report(spec: &FrameSpec) -> Value {
        analyze(spec, &resources(), Setup::default(), None, &Value::Null).unwrap()
    }

    fn member<'a>(report: &'a Value, id: &str) -> &'a Value {
        report["cutlist"]["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
    }

    fn number(v: &Value) -> f64 {
        v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
    }

    /// The square cut stations from the #233 cut profiles of the two ends.
    fn stations(spec: &FrameSpec, joints: [&str; 2]) -> [f64; 2] {
        let frame = geometry::solve(spec, &resources()).unwrap();
        joints.map(|joint| {
            let study =
                miters::study_resolved(spec, &frame, joint, None, false, Default::default(), false)
                    .unwrap();
            number(&study["cut_profile"]["end_station_mm"])
        })
    }

    #[test]
    fn the_cut_list_csv_ends_with_the_chosen_and_catalogue_alloys() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let mut doc = crate::documents::load_document(&raw).unwrap();
        doc["geometry"]["rear_triangle"]["stays"]["chain_left"]["catalog_tube"] = json!({
            "code": "ZON114V10425", "source": "columbus-2023-bent-stays p. 28", "stock_length_mm": 425.0,
            "bends": [{"from_tip_mm": 100.0, "radius_mm": 60.0, "angle_deg": 5.0, "turn": 1}]
        });
        doc["geometry"]["member_materials"] = json!({"chain_left": "carbon", "seat_left": "titanium"});
        let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
        // Every cell is quoted and none here holds a comma.
        let csv = report(&spec)["cutlist_csv"].as_str().unwrap().replace('"', "");
        let lines: Vec<&str> = csv.lines().collect();
        assert!(lines[0].ends_with(",phase_deg,chosen_material,stock_alloy,material_conflict"), "{}", lines[0]);
        let tail = |member: &str| {
            let line = lines.iter().find(|l| l.split(',').nth(1) == Some(member)).unwrap();
            line.rsplitn(4, ',').take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(",")
        };
        assert_eq!(tail("chainstay_left"), "carbon,steel,material_conflict");
        assert_eq!(tail("seatstay_left"), "titanium,,");
        assert_eq!(tail("seatstay_drive"), ",,");
    }

    #[test]
    fn a_lugged_top_tube_is_cut_longer_by_both_socket_depths() {
        let legacy = report(&road(|_| {}));
        let spec = road(|g| {
            g["joining"] = json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 22}})
        });
        let lugged = report(&spec);
        let top = member(&lugged, "top_tube");
        let lengths = &top["lengths"];
        assert_eq!(lengths["end_depths_mm"], json!([22., 22.]));
        let [cut, finished] = [number(&lengths["cut_mm"]), number(&lengths["finished_mm"])];
        assert!((cut - finished - 44.).abs() < 1e-9);
        // The cut length is the span between the two square cuts of the profiles.
        let [a, b] = stations(&spec, ["top_seat", "top_head"]);
        let developed = number(&top["developed_length_mm"]);
        assert!(
            (cut - (developed - a - b)).abs() < 1e-9,
            "{cut} vs {}",
            developed - a - b
        );
        assert!(top["cuts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["kind"] == "square"));
        // A square cut clears the host at the long point: the tube is shorter
        // than the mitered one, which reaches into the host at its short side.
        let mitered = number(&member(&legacy, "top_tube")["lengths"]["cut_mm"]);
        assert!(cut < mitered);
        let csv = &lugged["cutlist_csv"].as_str().unwrap();
        assert!(
            csv.contains(r#","lugged_brazed","square","22.000000","#),
            "{csv}"
        );
    }

    #[test]
    fn a_sleeved_seat_tube_joint_adds_its_overlap() {
        let spec = road(|g| {
            g["joining"] = json!({"joints": {"top_seat": {"method": "sleeved", "overlap_mm": 40}}})
        });
        let top = member(&report(&spec), "top_tube").clone();
        let lengths = &top["lengths"];
        assert_eq!(lengths["end_depths_mm"], json!([40., 0.]));
        let [cut, finished] = [number(&lengths["cut_mm"]), number(&lengths["finished_mm"])];
        assert!((cut - finished - 40.).abs() < 1e-9);
        assert_eq!(top["cuts"][0]["depth_kind"], "overlap");
        assert_eq!(top["cuts"][1]["kind"], "miter");
    }

    #[test]
    fn a_mixed_frame_keeps_zero_gap_tig_and_shortens_gapped_ends() {
        let legacy = report(&road(|_| {}));
        let tig = report(&road(|g| {
            g["joining"] = json!({"default": {"method": "tig"}})
        }));
        let mixed = report(&road(|g| {
            g["joining"] = json!({"default": {"method": "tig"}, "joints": {
                "top_head": {"method": "lugged_brazed"},
                "down_head": {"method": "fillet_brazed", "gap_mm": 0.3},
            }})
        }));
        for id in ["top_tube", "down_tube"] {
            // TIG with a zero gap: the same lengths as no method.
            assert_eq!(
                member(&tig, id)["lengths"],
                member(&legacy, id)["lengths"],
                "{id}"
            );
            assert_eq!(
                member(&tig, id)["finished"],
                member(&legacy, id)["finished"],
                "{id}"
            );
        }
        let down = member(&mixed, "down_tube");
        assert_eq!(down["cuts"][1]["method"], "fillet_brazed");
        assert_eq!(down["cuts"][1]["gap_mm"], 0.3);
        let shorter = number(&member(&legacy, "down_tube")["lengths"]["cut_mm"])
            - number(&down["lengths"]["cut_mm"]);
        assert!(shorter > 0.3 - 1e-9, "{shorter}");
        assert_eq!(down["lengths"]["cut_mm"], down["lengths"]["finished_mm"]);
        let top = member(&mixed, "top_tube");
        assert_eq!(top["cuts"][0]["kind"], "miter");
        assert_eq!(top["cuts"][1]["kind"], "square");
        assert_eq!(top["lengths"]["end_depths_mm"], json!([0., 20.]));
    }

    #[test]
    fn a_butt_short_of_the_lug_mouth_names_tube_end_and_shortfall() {
        // Butted custom top tube: 0.9 mm butts, 0.6 mm thin middle.
        let stations: Vec<Value> = [[0., 0.9], [45., 0.9], [60., 0.6], [470., 0.6], [485., 0.9], [620., 0.9]]
            .iter()
            .map(|[s, w]| json!({"s_mm": s, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": w}))
            .collect();
        let butted = |g: &mut Value| {
            g["tube_overrides"] = json!({"top_tube": {"source": "butted witness", "stock_length_mm": 620,
                "stations": stations.clone()}});
        };
        let tig = report(&road(|g| {
            butted(g);
            g["joining"] = json!({"default": {"method": "tig"}});
        }));
        assert!(
            member(&tig, "top_tube").get("diagnostics").is_none(),
            "{}",
            member(&tig, "top_tube")
        );
        let lugged = report(&road(|g| {
            butted(g);
            g["joining"] = json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 60}});
        }));
        let top = member(&lugged, "top_tube");
        let diagnostics = top["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 2, "both ends: {top}");
        for d in diagnostics {
            assert_eq!(d["member"], "top_tube");
            let cut = top["cuts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["joint"] == d["joint"])
                .unwrap();
            let extent =
                number(&cut["outer_depth_mm"][1]).max(number(&cut["inner_depth_mm"][1])) + 60.;
            assert!((number(&d["joint_extent_mm"]) - extent).abs() < 1e-9);
            let short = number(&d["shortfall_mm"]);
            assert!((short - (extent - number(&d["thin_wall_from_joint_mm"]))).abs() < 1e-9);
            let text = d["message"].as_str().unwrap();
            assert!(
                text.contains("top_tube") && text.contains(d["joint"].as_str().unwrap()),
                "{text}"
            );
            assert!(text.contains(&format!("{short:.1} mm short")), "{text}");
        }
        // The report lists every member's diagnostics (the catalogue down tube's too).
        let all = lugged["cutlist"]["diagnostics"].as_array().unwrap();
        assert!(diagnostics.iter().all(|d| all.contains(d)));
    }

    #[test]
    fn a_plain_gauge_end_has_no_butt_to_fall_short() {
        // Single-butted custom top tube: plain 0.6 mm at the seat end, a 0.9 mm
        // butt at the head end, which the 60 mm socket outreaches once trimmed.
        let stations: Vec<Value> = [[0., 0.6], [470., 0.6], [485., 0.9], [620., 0.9]]
            .iter()
            .map(|[s, w]| json!({"s_mm": s, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": w}))
            .collect();
        let lugged = report(&road(|g| {
            g["tube_overrides"] = json!({"top_tube": {"source": "single-butted witness",
                "stock_length_mm": 620, "stations": stations.clone()}});
            g["joining"] = json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 60}});
        }));
        // The butted end warns; the plain end has no butt to fall short.
        let top = member(&lugged, "top_tube");
        let joints: Vec<&Value> = top["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| &d["joint"])
            .collect();
        assert_eq!(joints, [&json!("top_head")], "{top}");
    }

    /// #245: the `allowance-245.json` fixture: asymmetric head tube and BB shell
    /// allowance lengthen only their cut; finished lengths and every other row stay.
    #[test]
    fn facing_allowance_lengthens_the_cut_and_keeps_the_finished_length() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let doc = crate::documents::load_document(&raw).unwrap();
        let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
        let plain = report(&spec);
        let setup: Setup = serde_json::from_value(json!({"head_top_allowance_mm": 1.0,
            "head_bottom_allowance_mm": 2.5, "bb_left_allowance_mm": 0.5, "bb_drive_allowance_mm": 1.5}))
        .unwrap();
        let faced = analyze(&spec, &resources(), setup, None, &Value::Null).unwrap();
        for (id, finished, cut, allowance) in [
            ("head_tube", 140., 143.5, [1., 2.5]),
            ("bb_shell", 68., 70., [0.5, 1.5]),
        ] {
            let lengths = &member(&faced, id)["lengths"];
            assert_eq!(number(&lengths["finished_mm"]), finished, "{id}");
            assert!((number(&lengths["cut_mm"]) - cut).abs() < 1e-9, "{id}");
            assert_eq!(lengths["allowance_mm"], json!(allowance), "{id}");
            // Without an allowance the cut equals the finished length.
            assert_eq!(
                member(&plain, id)["lengths"]["cut_mm"],
                json!(finished),
                "{id}"
            );
            // The declared (drawing) dimension and the #208 developed length stay.
            assert_eq!(member(&faced, id)["developed_length_mm"], json!(finished));
        }
        let others = |r: &Value| {
            r["cutlist"]["members"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|m| m["id"] != "head_tube" && m["id"] != "bb_shell")
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(others(&faced), others(&plain));
        let csv = faced["cutlist_csv"].as_str().unwrap();
        assert!(csv.contains(r#""140.000000","143.500000""#), "{csv}");
        let negative: Setup = serde_json::from_value(json!({"bb_left_allowance_mm": -1})).unwrap();
        let error = analyze(&spec, &resources(), negative, None, &Value::Null)
            .err()
            .unwrap();
        assert_eq!(error.message, "Invalid facing or reaming allowance");
    }

    /// #240 on the road frame: the butted catalogue tubes keep their trims
    /// and orientation; a piece in hand of another length is not used for a
    /// butted layout even though it is long enough; tubes without stock stay out.
    #[cfg(feature = "stock-plan")]
    #[test]
    fn the_stock_plan_keeps_butt_layout_orientation_and_kerf() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/road.json"
        ))
        .unwrap();
        let mut doc = crate::documents::load_document(&raw).unwrap();
        doc["geometry"]["top_tube"]["reverse"] = json!(true);
        let spec = crate::models::frame_spec(&doc["geometry"]).unwrap();
        let request = json!({"kerf_mm": 3,
            "pieces": [{"spec": "ZONA12750", "length_mm": 760, "location": "rack A"},
                       {"spec": "ZONL12670", "length_mm": 670, "quantity": 2}]});
        let report = analyze(&spec, &resources(), Setup::default(), None, &request).unwrap();
        let plan = &report["stock_plan"];
        let pieces = plan["pieces"].as_array().unwrap();
        let piece = |id: &str| pieces.iter().find(|p| p["id"] == id).unwrap();
        let (top, down) = (member(&report, "top_tube"), member(&report, "down_tube"));
        assert_eq!(top["stock"]["fixed_layout"], true);
        // The 760 mm ZONA piece would hold the down tube by length, not by its butts.
        assert_eq!(piece("H1")["cuts"], json!([]));
        assert_eq!(piece("H1")["offcut_mm"], json!(760.));
        let bought = pieces.iter().find(|p| p["source"] == "buy").unwrap();
        assert_eq!(
            (&bought["spec"], &bought["length_mm"]),
            (&json!("ZONA12750"), &json!(750.))
        );
        // The miter lead counts only where the two cuts pair into lengths.
        let shallow = |m: &Value, i: usize| {
            let c = &m["cuts"][i];
            match m["lengths"].is_object() {
                true => number(&c["outer_depth_mm"][0]).min(number(&c["inner_depth_mm"][0])),
                false => 0.,
            }
        };
        let cut = &bought["cuts"][0];
        let from = number(&down["stock"]["trim_start_mm"]) + shallow(down, 0);
        assert!((number(&cut["finished_mm"][0]) - from).abs() < 1e-9);
        assert!(
            (number(&cut["finished_mm"][1]) - from - number(&down["lengths"]["cut_mm"])).abs()
                < 1e-9
        );
        assert!((number(&bought["offcut_mm"]) - (750. - number(&cut["to_mm"]) - 3.)).abs() < 1e-9);
        assert!((number(&cut["from_mm"]) - (from - 5.)).abs() < 1e-9);
        assert_eq!(
            number(&cut["to_mm"]) - number(&cut["from_mm"]),
            number(&down["lengths"]["rough_cut_mm"])
        );
        // The reversed top tube runs from the stock end: its end trim comes first.
        let cut = &piece("H2.1")["cuts"][0];
        assert_eq!(cut["reversed"], true);
        let from = number(&top["stock"]["trim_end_mm"]) + shallow(top, 1);
        assert!(
            (number(&cut["from_mm"]) - from).abs() < 1e-9,
            "{cut} vs {from}"
        );
        // It ends where the start trim begins, counted from the stock end.
        let to = 670. - number(&top["stock"]["trim_start_mm"]) - shallow(top, 0);
        assert!((number(&cut["to_mm"]) - to).abs() < 1e-9, "{cut} vs {to}");
        assert_eq!(
            piece("H2.2")["cuts"],
            json!([]),
            "one butted tube per piece"
        );
        let unplanned: Vec<&Value> = plan["unplanned"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| &u["cuts"][0]["member"])
            .collect();
        assert!(
            unplanned.contains(&&json!("head_tube")) && unplanned.contains(&&json!("seat_tube"))
        );
        let csv = report["stock_csv"].as_str().unwrap();
        assert!(
            csv.contains(r#""H1","ZONA12750","hand","rack A","760.00","","3.00","760.00""#),
            "{csv}"
        );
        assert!(csv.contains(" reversed"), "{csv}");
    }

    /// #295: the seat tube's BB end is a cope; its cut length runs to the long
    /// point (the shallowest sampled cut), and the CSV names the joint.
    #[test]
    fn the_seat_tube_bb_end_is_a_cope_measured_to_its_long_point() {
        let sheet = report(&road(|_| {}));
        let seat = member(&sheet, "seat_tube");
        let cut = &seat["cuts"][0];
        assert_eq!(cut["joint"], "seat_bb");
        assert_eq!(cut["kind"], "miter");
        let long = number(&cut["outer_depth_mm"][0]);
        assert!(long > 0.5, "{cut}");
        let lengths = &seat["lengths"];
        let expected = number(&seat["developed_length_mm"]) - long;
        assert!(
            (number(&lengths["cut_mm"]) - expected).abs() < 1e-9,
            "{lengths}"
        );
        assert_eq!(lengths["finished_mm"], lengths["cut_mm"]);
        let csv = sheet["cutlist_csv"].as_str().unwrap();
        let row = csv.lines().find(|l| l.contains("\"seat_tube\"")).unwrap();
        let cut = format!("\"{:.6}\"", number(&lengths["cut_mm"]));
        assert!(row.contains(&cut) && row.contains("\"miter\""), "{row}");
    }

    /// #295: in a lugged bottom bracket the seat tube's end is a square cut at
    /// the socket station, and the socket depth is hidden in the lug.
    #[test]
    fn a_lugged_seat_tube_hides_its_socket_depth() {
        let spec = road(|g| {
            g["joining"] = json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 22}})
        });
        let sheet = report(&spec);
        let seat = member(&sheet, "seat_tube");
        assert_eq!(seat["cuts"][0]["kind"], "square");
        let lengths = &seat["lengths"];
        assert_eq!(lengths["end_depths_mm"], json!([22., 0.]));
        let [cut, finished] = [number(&lengths["cut_mm"]), number(&lengths["finished_mm"])];
        assert!((cut - finished - 22.).abs() < 1e-9, "{lengths}");
        let [station, _] = stations(&spec, ["seat_bb", "seat_bb"]);
        let developed = number(&seat["developed_length_mm"]);
        assert!(
            (cut - (developed - station)).abs() < 1e-9,
            "{cut} vs {}",
            developed - station
        );
    }

    #[test]
    fn sockets_deeper_than_the_tube_leave_no_finished_length() {
        let mut bridge = Member::new("seat_bridge", "test", 60., 60.);
        bridge.cuts = vec![Cut::unsupported("a"), Cut::unsupported("b")];
        for cut in &mut bridge.cuts {
            cut.depth_mm = Some(30.);
        }
        bridge.finished = Some(Finished {
            pointwise_span_mm: [55., 55.],
            axial_envelope_mm: 55.,
            outer_top_span_mm: 55.,
            outer_bottom_span_mm: 55.,
            sample_step_deg: None,
        });
        bridge.conclude(&[]);
        assert_eq!(bridge.lengths.as_ref().unwrap().finished_mm, -5.);
        assert_eq!(bridge.diagnostics.len(), 1);
        assert_eq!(bridge.diagnostics[0]["code"], "sockets_overlap");
    }
}
