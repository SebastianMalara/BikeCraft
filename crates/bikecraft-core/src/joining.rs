//! How each joint is made (#232): one frame default and per-joint overrides,
//! keyed by the stable joint ids the miter studies use. Inheritance is resolved
//! here only; the rest of the core reads [`Effective`] rows. Spec:
//! `docs/specs/joining.md`.
use crate::{models::FrameSpec, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Tig,
    FilletBrazed,
    LuggedBrazed,
    Bonded,
    Sleeved,
}
use Method::*;

pub const METHODS: [Method; 5] = [Tig, FilletBrazed, LuggedBrazed, Bonded, Sleeved];

impl Method {
    pub fn id(self) -> &'static str {
        match self {
            Tig => "tig",
            FilletBrazed => "fillet_brazed",
            LuggedBrazed => "lugged_brazed",
            Bonded => "bonded",
            Sleeved => "sleeved",
        }
    }
    /// The tube materials the method can join (see the spec for the sources).
    pub fn materials(self) -> &'static [&'static str] {
        match self {
            Tig | Sleeved => &["steel", "aluminium", "titanium"],
            FilletBrazed | LuggedBrazed => &["steel"],
            Bonded => &["steel", "aluminium", "titanium", "carbon"],
        }
    }
}

/// One setting: the frame default or a joint's override. Every field is
/// optional; a missing one is inherited.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Setting {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<Method>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fillet_radius_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socket_depth_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adhesive_gap_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overlap_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filler_alloy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lug_material: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub socket_cut: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Joining {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Setting>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub joints: BTreeMap<String, Setting>,
}

/// Numeric parameters: (method, key, default, min, max), millimetres, inclusive.
pub const NUMBERS: &[(Method, &str, f64, f64, f64)] = &[
    (Tig, "gap_mm", 0., 0., 0.5),
    (Tig, "fillet_radius_mm", 2., 0., 6.),
    (FilletBrazed, "gap_mm", 0., 0., 0.5),
    (FilletBrazed, "fillet_radius_mm", 6., 0., 15.),
    (LuggedBrazed, "gap_mm", 0.05, 0.02, 0.15),
    (LuggedBrazed, "socket_depth_mm", 20., 5., 60.),
    (Bonded, "adhesive_gap_mm", 0.15, 0.05, 0.5),
    (Bonded, "socket_depth_mm", 30., 10., 80.),
    (Sleeved, "gap_mm", 0.1, 0., 1.),
    (Sleeved, "overlap_mm", 40., 10., 150.),
];

/// Filler alloys: (id, classification, methods, base material).
pub const FILLERS: &[(&str, &str, &[Method], &str)] = &[
    ("er70s_2", "AWS A5.18 ER70S-2", &[Tig], "steel"),
    ("er4043", "AWS A5.10 ER4043", &[Tig], "aluminium"),
    ("er5356", "AWS A5.10 ER5356", &[Tig], "aluminium"),
    ("erti_2", "AWS A5.16 ERTi-2", &[Tig], "titanium"),
    (
        "brass",
        "AWS A5.27 RBCuZn-C",
        &[FilletBrazed, LuggedBrazed],
        "steel",
    ),
    (
        "nickel_silver",
        "AWS A5.27 RBCuZn-D",
        &[FilletBrazed],
        "steel",
    ),
    (
        "silver_56",
        "AWS A5.8 BAg-7",
        &[FilletBrazed, LuggedBrazed],
        "steel",
    ),
];

pub const LUG_MATERIALS: [&str; 2] = ["aluminium", "carbon"];

/// How a lugged or bonded tube end is cut (#233): square through the socket, or
/// a partial miter against a tube that meets it inside the lug.
pub const SOCKET_CUTS: [&str; 2] = ["square", "partial"];

fn socketed(method: Method) -> bool {
    matches!(method, LuggedBrazed | Bonded)
}

/// The stable ids of the main-triangle and rear joints.
pub const JOINTS: &[&str] = &[
    "seat_bb",
    "top_head",
    "top_seat",
    "down_head",
    "down_bb_seat",
    "seat_left_seat",
    "seat_drive_seat",
    "chain_left_bb",
    "chain_drive_bb",
    "seat_left_dropout",
    "seat_drive_dropout",
    "chain_left_dropout",
    "chain_drive_dropout",
    "chain_bridge_drive",
    "chain_bridge_left",
    "seat_bridge_drive",
    "seat_bridge_left",
];

/// The sentence also travels as refusal data, for a UI that words the joint,
/// method and material in its own language.
fn invalid(message: impl Into<String>) -> CoreError {
    let message = message.into();
    CoreError::new("validation_error", "/geometry/joining", message.clone())
        .mismatch_words("joining", &message, "", "")
}

fn numbers(s: &Setting) -> [(&'static str, Option<f64>); 5] {
    [
        ("gap_mm", s.gap_mm),
        ("fillet_radius_mm", s.fillet_radius_mm),
        ("socket_depth_mm", s.socket_depth_mm),
        ("adhesive_gap_mm", s.adhesive_gap_mm),
        ("overlap_mm", s.overlap_mm),
    ]
}

fn limit(method: Method, key: &str) -> Option<(f64, f64, f64)> {
    NUMBERS
        .iter()
        .find(|(m, k, ..)| *m == method && *k == key)
        .map(|&(_, _, d, lo, hi)| (d, lo, hi))
}

fn uses_filler(method: Method) -> bool {
    matches!(method, Tig | FilletBrazed | LuggedBrazed)
}

fn known_joint(id: &str) -> bool {
    JOINTS.contains(&id)
        || id.strip_prefix("extra:").is_some_and(|rest| {
            rest.rsplit_once(':').is_some_and(|(tube, end)| {
                crate::topology::valid_member_id(tube) && matches!(end, "start" | "end")
            })
        })
}

impl Setting {
    pub fn is_empty(&self) -> bool {
        *self == Setting::default()
    }

    /// Every field this setting carries must apply to `method` and lie within
    /// its documented limits.
    fn check(&self, method: Method, at: &str) -> CoreResult<()> {
        for (key, value) in numbers(self) {
            let Some(value) = value else { continue };
            let (_, lo, hi) = limit(method, key)
                .ok_or_else(|| invalid(format!("{at}: {key} does not apply to {}", method.id())))?;
            if !value.is_finite() || value < lo || value > hi {
                return Err(invalid(format!(
                    "{at}: {key} must be {lo}–{hi} mm for {}",
                    method.id()
                ))
                .range_of(&format!("{at}.{key}"), lo, hi));
            }
        }
        if let Some(alloy) = &self.filler_alloy {
            if !FILLERS
                .iter()
                .any(|(id, _, methods, _)| id == alloy && methods.contains(&method))
            {
                return Err(invalid(format!(
                    "{at}: filler alloy {alloy} is not available for {}",
                    method.id()
                )));
            }
        }
        if let Some(cut) = &self.socket_cut {
            if !socketed(method) || !SOCKET_CUTS.contains(&cut.as_str()) {
                return Err(invalid(format!(
                    "{at}: socket cut {cut} does not apply to {}",
                    method.id()
                )));
            }
        }
        if let Some(lug) = &self.lug_material {
            if method != Bonded || !LUG_MATERIALS.contains(&lug.as_str()) {
                return Err(invalid(format!(
                    "{at}: lug material {lug} does not apply to {}",
                    method.id()
                )));
            }
        }
        Ok(())
    }
}

impl Joining {
    pub fn validate(&self) -> CoreResult<()> {
        let inherited = self.default.as_ref().and_then(|d| d.method);
        if let Some(default) = &self.default {
            match default.method {
                Some(method) => default.check(method, "default")?,
                None if !default.is_empty() => {
                    return Err(invalid("default: choose a method before its parameters"))
                }
                None => {}
            }
        }
        for (id, setting) in &self.joints {
            if !known_joint(id) {
                return Err(invalid(format!("Unknown joint id {id}")));
            }
            match setting.method.or(inherited) {
                Some(method) => setting.check(method, id)?,
                None if !setting.is_empty() => {
                    return Err(invalid(format!(
                        "{id}: choose a method before its parameters"
                    )))
                }
                None => {}
            }
        }
        Ok(())
    }

    /// Without empty settings, or `None` when nothing is left (the document
    /// then omits `joining`, as before #232).
    pub fn normalized(mut self) -> Option<Self> {
        self.default = self.default.filter(|d| !d.is_empty());
        self.joints.retain(|_, s| !s.is_empty());
        (self.default.is_some() || !self.joints.is_empty()).then_some(self)
    }
}

/// Where an effective value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Unset,
    Method,
    Frame,
    Joint,
}

/// A joint's resolved method and parameters: the contract #229, #233–#236 read.
#[derive(Clone, Debug, Serialize)]
pub struct Effective {
    pub id: String,
    pub members: Vec<String>,
    pub materials: Vec<&'static str>,
    pub source: Source,
    pub method: Option<Method>,
    /// Every parameter that applies to the method: key → {value, source}.
    pub parameters: BTreeMap<&'static str, Value>,
    pub diagnostics: Vec<Value>,
    /// Never serialised: hosts keep `code` and `message`.
    #[serde(skip)]
    pub cause: Cause,
}

/// Why a joint's diagnostics say what they say, for a UI that words them in its
/// own language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cause {
    /// One per diagnostic, in order: the material that does not suit, the member
    /// with no known material, or the base metal the filler misses.
    pub subjects: Vec<String>,
    /// Why no filler was chosen automatically: `incompatible`, `dissimilar`
    /// or `unknown`.
    pub withheld: Option<&'static str>,
}

impl Effective {
    pub fn number(&self, key: &str) -> Option<f64> {
        self.parameters.get(key).and_then(|p| p["value"].as_f64())
    }
}

/// The joints the frame has, with their members, in the miter dialog's order.
pub fn joints(spec: &FrameSpec) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut add = |id: &str, members: &[&str]| {
        out.push((id.into(), members.iter().map(|m| m.to_string()).collect()))
    };
    let seat = !spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube);
    // #295: the seat tube's own bottom-bracket cope, first in the list.
    if seat {
        add("seat_bb", &["seat_tube", "bb_shell"]);
    }
    if spec.has_top_tube() {
        add("top_head", &["top_tube", "head_tube"]);
        if seat {
            add("top_seat", &["top_tube", "seat_tube"]);
        }
    }
    if spec.has_down_tube() {
        add("down_head", &["down_tube", "head_tube"]);
        add("down_bb_seat", &["down_tube", "bb_shell", "seat_tube"]);
    }
    if let Some(rear) = &spec.rear_triangle {
        for side in ["left", "drive"] {
            add(
                &format!("seat_{side}_seat"),
                &[&format!("seat_{side}"), "seat_tube"],
            );
        }
        for side in ["left", "drive"] {
            add(
                &format!("chain_{side}_bb"),
                &[&format!("chain_{side}"), "bb_shell"],
            );
        }
        for family in ["seat", "chain"] {
            for side in ["left", "drive"] {
                let stay = format!("{family}_{side}");
                if rear
                    .stays
                    .get(&stay)
                    .is_some_and(|s| s.dropout_flange.is_some())
                    || rear.dropouts.hoods.contains_key(side)
                {
                    add(
                        &format!("{stay}_dropout"),
                        &[&stay, &format!("dropout_{side}")],
                    );
                }
            }
        }
        for bridge in ["chain_bridge", "seat_bridge"] {
            if rear.bridges.contains_key(bridge) {
                let family = &bridge[..bridge.len() - 7];
                for side in ["drive", "left"] {
                    add(
                        &format!("{bridge}_{side}"),
                        &[bridge, &format!("{family}_{side}")],
                    );
                }
            }
        }
    }
    for tube in extra_tubes(spec) {
        if tube["material"].is_string() {
            let id = tube["id"].as_str().unwrap_or_default();
            for end in ["start", "end"] {
                add(&format!("extra:{id}:{end}"), &[&format!("extra_tube_{id}")]);
            }
        }
    }
    out
}

fn extra_tubes(spec: &FrameSpec) -> Vec<Value> {
    spec.topology
        .as_ref()
        .and_then(|t| serde_json::to_value(&t.extra_tubes).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// A catalogue tube's material, from its catalogue source.
fn catalog_material(source: &str) -> Option<&'static str> {
    if source.contains("aluminium") {
        Some("aluminium")
    } else if source.contains("titanium") {
        Some("titanium")
    } else if source.contains("nominal") {
        None
    } else {
        Some("steel")
    }
}

fn stock_code<'a>(spec: &'a FrameSpec, member: &str) -> &'a str {
    if member == "top_tube" {
        &spec.top_tube.code
    } else {
        &spec.down_tube.code
    }
}

/// The record of the pinned part a top or down tube uses as stock.
fn pinned_record<'a>(spec: &'a FrameSpec, member: &str) -> Option<&'a Value> {
    if !matches!(member, "top_tube" | "down_tube") {
        return None;
    }
    spec.parts_used
        .get(stock_code(spec, member))
        .map(|pin| &pin["part"]["record"])
}

/// The declared material of a member, when the project records one.
pub fn material(spec: &FrameSpec, member: &str, resources: &Resources) -> Option<&'static str> {
    member_material(spec, member, resources, false)
}

/// A numeric parameter of `method`: the joint's value, else the frame default's
/// when it has the same method, else the table default.
fn effective_number(
    own: &Setting,
    frame: Option<&Setting>,
    method: Method,
    key: &str,
) -> Option<(f64, Source)> {
    let (fallback, ..) = limit(method, key)?;
    let get = |s: &Setting| {
        numbers(s)
            .into_iter()
            .find(|n| n.0 == key)
            .and_then(|n| n.1)
    };
    Some(
        get(own)
            .map(|v| (v, Source::Joint))
            .or_else(|| frame.and_then(get).map(|v| (v, Source::Frame)))
            .unwrap_or((fallback, Source::Method)),
    )
}

/// How one joint's tube end is cut (#233), without its materials.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutRule {
    pub method: Method,
    /// TIG/fillet fit-up gap, lug or sleeve radial clearance, or bondline.
    pub gap_mm: f64,
    /// Lug socket depth or sleeve overlap; 0 for a mitered end.
    pub depth_mm: f64,
    /// A partial miter against a tube inside the lug.
    pub partial: bool,
}

/// The cut rule of joint `id` (the miter variant `down_bb` reads
/// `down_bb_seat`), or `None` while its method is not set.
pub fn cut_rule(spec: &FrameSpec, id: &str) -> Option<CutRule> {
    let id = if id == "down_bb" { "down_bb_seat" } else { id };
    let joining = spec.joining.as_ref()?;
    let none = Setting::default();
    let own = joining.joints.get(id).unwrap_or(&none);
    let default = joining.default.as_ref().unwrap_or(&none);
    let method = own.method.or(default.method)?;
    let frame = (default.method == Some(method)).then_some(default);
    let number = |key| effective_number(own, frame, method, key).map_or(0., |n| n.0);
    let cut = own
        .socket_cut
        .as_ref()
        .or(frame.and_then(|f| f.socket_cut.as_ref()));
    Some(CutRule {
        method,
        gap_mm: number("gap_mm") + number("adhesive_gap_mm"),
        depth_mm: number("socket_depth_mm") + number("overlap_mm"),
        partial: socketed(method) && cut.is_some_and(|c| c == "partial"),
    })
}

/// One effective parameter: `{value, source}`.
fn param(value: Value, source: Source) -> Value {
    json!({"value": value, "source": source})
}

/// Whether any participant of a joint has an explicit entry in `member_materials`.
pub(crate) fn is_affected(spec: &FrameSpec, members: &[String]) -> bool {
    !spec.member_materials.is_empty()
        && members.iter().any(|m| {
            let role = crate::member_mass::member_role_id_for(spec, m);
            spec.member_materials.contains_key(role)
        })
}

/// Effective material of a member for affected joints, joint-sheet member
/// thresholds, and tube sheets: respects `member_materials`, `tube_overrides`,
/// pinned part material, and the closed stock-alloy table (no "else steel").
pub fn effective_member_material(
    spec: &FrameSpec,
    member: &str,
    resources: &Resources,
) -> Option<&'static str> {
    let role = crate::member_mass::member_role_id_for(spec, member);
    if let Some(chosen) = spec.member_materials.get(role) {
        return Some(crate::member_mass::material_name(*chosen));
    }
    member_material(spec, member, resources, true)
}

fn member_material(
    spec: &FrameSpec,
    member: &str,
    resources: &Resources,
    strict: bool,
) -> Option<&'static str> {
    if let Some(custom) = spec.tube_overrides.get(member) {
        return custom.material.map(crate::member_mass::material_name);
    }
    match member {
        "top_tube" | "down_tube" => match pinned_record(spec, member) {
            // A pinned part states its material; its source id says nothing.
            Some(record) => crate::parts::tube_material(record),
            None if strict => crate::member_mass::stock_alloy(resources, stock_code(spec, member)),
            None => resources
                .tube(stock_code(spec, member))
                .ok()
                .and_then(|t| catalog_material(&t.source_id)),
        },
        _ if member.starts_with("extra_tube_") => extra_tubes(spec)
            .iter()
            .find(|t| t["id"] == member["extra_tube_".len()..])
            .and_then(|t| t["material"].as_str())
            .and_then(crate::member_mass::parse_material)
            .map(crate::member_mass::material_name),
        _ => spec
            .rear_triangle
            .as_ref()
            .and_then(|r| r.stays.get(member))
            .and_then(|s| s.catalog_tube.as_ref())
            .and_then(|c| {
                if strict {
                    crate::member_mass::bent_stay_source_alloy(&c.source)
                } else {
                    catalog_material(&c.source)
                }
            }),
    }
}

/// Every resolved joint of the frame, with inheritance applied.
pub fn resolve(spec: &FrameSpec, resources: &Resources) -> Vec<Effective> {
    let joining = spec.joining.clone().unwrap_or_default();
    let default = joining.default.unwrap_or_default();
    joints(spec)
        .into_iter()
        .map(|(id, members)| {
            let own = joining.joints.get(&id).cloned().unwrap_or_default();
            let affected = is_affected(spec, &members);
            let participant_mats: Vec<Option<&'static str>> = members
                .iter()
                .map(|m| {
                    if affected {
                        effective_member_material(spec, m, resources)
                    } else {
                        material(spec, m, resources)
                    }
                })
                .collect();
            let has_unknown = affected && participant_mats.iter().any(Option::is_none);
            let found: Vec<&'static str> = participant_mats.iter().copied().flatten().collect();
            // Sorted and unique, without a sort: the materials in name order.
            let materials = ["aluminium", "carbon", "steel", "titanium"]
                .into_iter()
                .filter(|m| found.contains(m))
                .collect();
            let method = own.method.or(default.method);
            let source = match (own.method, default.method) {
                (Some(_), _) => Source::Joint,
                (None, Some(_)) => Source::Frame,
                _ => Source::Unset,
            };
            let mut row = Effective {
                id,
                members,
                materials,
                source,
                method,
                parameters: BTreeMap::new(),
                diagnostics: Vec::new(),
                cause: Cause::default(),
            };
            if let Some(method) = method {
                let frame = (default.method == Some(method)).then_some(&default);
                let pick = |get: fn(&Setting) -> Option<Value>| {
                    get(&own)
                        .map(|v| (v, Source::Joint))
                        .or_else(|| frame.and_then(get).map(|v| (v, Source::Frame)))
                };
                for &(m, key, ..) in NUMBERS.iter().filter(|n| n.0 == method) {
                    if let Some((value, from)) = effective_number(&own, frame, m, key) {
                        row.parameters.insert(key, param(value.into(), from));
                    }
                }
                if uses_filler(method) {
                    if let Some((value, from)) = pick(|s| s.filler_alloy.clone().map(Value::from)) {
                        row.parameters.insert("filler_alloy", param(value, from));
                    }
                }
                if method == Bonded {
                    let (value, from) = pick(|s| s.lug_material.clone().map(Value::from))
                        .unwrap_or(("aluminium".into(), Source::Method));
                    row.parameters.insert("lug_material", param(value, from));
                }
                if socketed(method) {
                    let (value, from) = pick(|s| s.socket_cut.clone().map(Value::from))
                        .unwrap_or(("square".into(), Source::Method));
                    row.parameters.insert("socket_cut", param(value, from));
                }
                if affected {
                    diagnose(method, &mut row);
                }
                if uses_filler(method) && !row.parameters.contains_key("filler_alloy") {
                    // Unaffected joints preserve the 62d6dc7f behavior: always
                    // insert the automatic filler before checking diagnostics.
                    // No filler method joins carbon, so it is always a diagnostic.
                    let suppress_auto = affected && (has_unknown || !row.diagnostics.is_empty());
                    if suppress_auto {
                        let has = |code| row.diagnostics.iter().any(|d| d["code"] == code);
                        row.cause.withheld = Some(if has("incompatible_material") {
                            "incompatible"
                        } else if has("dissimilar_metals") {
                            "dissimilar"
                        } else {
                            "unknown"
                        });
                    } else {
                        let base = row.materials.first().copied().unwrap_or("steel");
                        // Brazing has one documented default; TIG follows the tube metal.
                        let fallback = match method {
                            FilletBrazed => "brass",
                            LuggedBrazed => "silver_56",
                            _ => FILLERS
                                .iter()
                                .find(|(_, _, methods, metal)| {
                                    methods.contains(&method) && *metal == base
                                })
                                .map_or("er70s_2", |f| f.0),
                        };
                        row.parameters
                            .insert("filler_alloy", param(fallback.into(), Source::Method));
                    }
                }
                if !affected {
                    diagnose(method, &mut row);
                }
                for (member, mat) in row.members.iter().zip(participant_mats) {
                    // Affected joints report every unknown participant;
                    // unaffected joints preserve the legacy pinned-only check.
                    let unknown = if affected {
                        mat.is_none()
                    } else {
                        pinned_record(spec, member).is_some() && mat.is_none()
                    };
                    if unknown {
                        row.diagnostics.push(json!({"joint": row.id, "code": UNKNOWN_MATERIAL,
                            "message": format!("{}: the {member} has no known material, so its compatibility is not checked", row.id)}));
                        row.cause.subjects.push(member.clone());
                    }
                }
            }
            row
        })
        .collect()
}

/// Documented incompatible combinations of method, tube materials and filler.
fn diagnose(method: Method, row: &mut Effective) {
    let mut out = Vec::new();
    let mut add = |code: &str, subject: &str, message: String| {
        out.push((
            json!({"joint": row.id, "code": code, "message": message}),
            subject.to_owned(),
        ))
    };
    for material in &row.materials {
        if !method.materials().contains(material) {
            add(
                "incompatible_material",
                material,
                format!("{}: {} cannot join {material} tubes", row.id, method.id()),
            );
        }
    }
    let metals = row.materials.iter().filter(|m| **m != "carbon").count();
    if method == Tig && metals > 1 {
        add(
            "dissimilar_metals",
            "",
            format!(
                "{}: TIG cannot fuse {} to each other",
                row.id,
                row.materials.join(" and ")
            ),
        );
    }
    if let (Tig, Some(alloy), [base]) = (
        method,
        row.parameters
            .get("filler_alloy")
            .and_then(|p| p["value"].as_str()),
        row.materials.as_slice(),
    ) {
        if FILLERS
            .iter()
            .any(|(id, _, _, metal)| *id == alloy && metal != base)
        {
            add(
                "filler_mismatch",
                base,
                format!("{}: filler {alloy} does not match {base} tubes", row.id),
            );
        }
    }
    (row.diagnostics, row.cause.subjects) = out.into_iter().unzip();
}

/// The joining report: the stored settings, every joint's effective method and
/// parameters, the overrides whose joint this frame lacks, and the catalogue of
/// methods, limits and fillers.
pub fn report(spec: &FrameSpec, resources: &Resources) -> Value {
    let rows = resolve(spec, resources);
    let stored = spec.joining.clone().unwrap_or_default();
    let inactive: Vec<&String> = stored
        .joints
        .keys()
        .filter(|id| !rows.iter().any(|r| &r.id == *id))
        .collect();
    let diagnostics: Vec<&Value> = rows.iter().flat_map(|r| &r.diagnostics).collect();
    let methods: Vec<Value> = METHODS
        .iter()
        .map(|&m| {
            let parameters: Vec<Value> = NUMBERS
                .iter()
                .filter(|row| row.0 == m)
                .map(|&(_, key, default, min, max)| {
                    json!({"key": key, "default": default, "min": min, "max": max})
                })
                .collect();
            json!({"id": m, "materials": m.materials(), "parameters": parameters,
                   "filler_alloy": uses_filler(m), "lug_material": m == Bonded,
                   "socket_cut": socketed(m)})
        })
        .collect();
    let fillers: Vec<Value> = FILLERS
        .iter()
        .map(|(id, standard, methods, metal)| {
            json!({"id": id, "classification": standard, "methods": methods, "material": metal})
        })
        .collect();
    json!({"default": stored.default, "overrides": stored.joints, "joints": rows,
           "inactive_overrides": inactive, "diagnostics": diagnostics,
           "catalog": {"methods": methods, "fillers": fillers, "lug_materials": LUG_MATERIALS,
                       "socket_cuts": SOCKET_CUTS}})
}

/// A pinned tube whose material is missing or unrecognised: reported so the
/// user states it, never a reason to refuse an edit.
const UNKNOWN_MATERIAL: &str = "unknown_material";

fn incompatible(spec: &FrameSpec, resources: &Resources) -> Vec<Value> {
    resolve(spec, resources)
        .into_iter()
        .flat_map(|r| r.diagnostics)
        .filter(|d| d["code"] != UNKNOWN_MATERIAL)
        .collect()
}

/// Reject an edit that introduces an incompatible combination. Combinations
/// already present (old or imported projects) stay reported, not fatal.
pub(crate) fn guard(
    before: Option<&FrameSpec>,
    after: &FrameSpec,
    resources: &Resources,
) -> CoreResult<()> {
    if after.joining.is_none() {
        return Ok(());
    }
    let old = before
        .map(|b| incompatible(b, resources))
        .unwrap_or_default();
    match incompatible(after, resources)
        .into_iter()
        .find(|d| !old.contains(d))
    {
        Some(new) => Err(invalid(new["message"].as_str().unwrap_or_default())),
        None => Ok(()),
    }
}

/// The frame geometry of a project or assembly document, when it has joining
/// settings (others skip the guard without parsing).
fn joined_geometry(document: &Value) -> Option<&Value> {
    let geometry = if document.get("assembly_version").is_some() {
        &document["frame"]["geometry"]
    } else {
        &document["geometry"]
    };
    geometry.get("joining").map(|_| geometry)
}

/// Incompatibilities present in `after` that were not present in `before`.
/// Used to report problems newly exposed by a material-only edit without
/// rejecting the edit.
pub(crate) fn newly_exposed(before: &Value, after: &Value, resources: &Resources) -> Vec<Value> {
    let Some(next) = joined_geometry(after) else {
        return Vec::new();
    };
    let Ok(after_spec) = crate::models::frame_spec(next) else {
        return Vec::new();
    };
    let old = joined_geometry(before)
        .and_then(|g| crate::models::frame_spec(g).ok())
        .map(|s| incompatible(&s, resources))
        .unwrap_or_default();
    incompatible(&after_spec, resources)
        .into_iter()
        .filter(|d| !old.contains(d))
        .collect()
}

/// [`guard`] for a document edit: `before` and `after` are whole documents.
pub(crate) fn guard_documents(
    before: &Value,
    after: &Value,
    resources: &Resources,
) -> CoreResult<()> {
    let Some(next) = joined_geometry(after) else {
        return Ok(());
    };
    let previous = joined_geometry(before).and_then(|g| crate::models::frame_spec(g).ok());
    guard(
        previous.as_ref(),
        &crate::models::frame_spec(next)?,
        resources,
    )
}

/// `project.joining`: read the report, or replace the frame default and/or some
/// joints' overrides (`null` clears one) and return the document with it.
pub fn apply(
    document: &Value,
    changes: Option<&Value>,
    resources: &Resources,
) -> CoreResult<Value> {
    let is_assembly = document.get("assembly_version").is_some();
    let mut normalized = if is_assembly {
        crate::assembly::normalize(document)?
    } else {
        crate::documents::load_document(document)?
    };
    let frame = if is_assembly {
        &mut normalized["frame"]
    } else {
        &mut normalized
    };
    let before = crate::models::frame_spec(&frame["geometry"])?;
    let Some(changes) = changes.filter(|c| !c.is_null()) else {
        let report = report(&before, resources);
        return Ok(json!({"document": normalized, "joining": report}));
    };
    let changes = changes
        .as_object()
        .ok_or_else(|| invalid("Joining changes must be an object"))?;
    let mut joining = before.joining.clone().unwrap_or_default();
    for (key, value) in changes {
        match key.as_str() {
            "default" => {
                joining.default = serde_json::from_value(value.clone())
                    .map_err(|e| invalid(format!("default: {e}")))?
            }
            "joints" => {
                let rows = value
                    .as_object()
                    .ok_or_else(|| invalid("joints must be an object"))?;
                for (id, row) in rows {
                    let setting: Option<Setting> = serde_json::from_value(row.clone())
                        .map_err(|e| invalid(format!("{id}: {e}")))?;
                    match setting {
                        Some(s) => joining.joints.insert(id.clone(), s),
                        None => joining.joints.remove(id),
                    };
                }
            }
            _ => return Err(invalid(format!("Unknown joining change {key}"))),
        }
    }
    let mut geometry = frame["geometry"].clone();
    match joining.normalized() {
        Some(j) => geometry["joining"] = json!(j),
        None => {
            if let Some(g) = geometry.as_object_mut() {
                g.remove("joining");
            }
        }
    }
    let after = crate::models::frame_spec(&geometry)?;
    guard(Some(&before), &after, resources)?;
    frame["geometry"] = geometry;
    if after.joining.is_some() && frame["evidence"].get("joining").is_none() {
        frame["evidence"]["joining"] = json!({"basis":"declared","reference":null,
            "note":"Provided value; not independently verified."});
    } else if let (None, Some(e)) = (&after.joining, frame["evidence"].as_object_mut()) {
        e.remove("joining");
    }
    let report = report(&after, resources);
    Ok(json!({"document": normalized, "joining": report}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::frame_spec;

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn document(joining: Value) -> Value {
        let mut doc = crate::documents::load_document(&json!({})).unwrap();
        if !joining.is_null() {
            doc["geometry"]["joining"] = joining;
        }
        doc
    }

    fn row<'a>(rows: &'a [Effective], id: &str) -> &'a Effective {
        rows.iter().find(|r| r.id == id).unwrap()
    }

    #[test]
    fn projects_without_joining_are_unset_and_keep_their_geometry() {
        let r = resources();
        let legacy = frame_spec(&json!({})).unwrap();
        assert!(legacy.joining.is_none());
        let rows = resolve(&legacy, &r);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "seat_bb",
                "top_head",
                "top_seat",
                "down_head",
                "down_bb_seat"
            ]
        );
        assert!(rows
            .iter()
            .all(|r| r.source == Source::Unset && r.method.is_none() && r.parameters.is_empty()));
        // A read leaves the document as it was and adds no `joining` field.
        let read = apply(&document(Value::Null), None, &r).unwrap();
        assert!(read["document"]["geometry"].get("joining").is_none());
        assert!(read["document"]["evidence"].get("joining").is_none());
        // The method does not move any geometry (cuts follow in #233).
        let joined = frame_spec(
            &json!({"joining": {"default": {"method": "fillet_brazed", "gap_mm": 0.3}}}),
        )
        .unwrap();
        let mut a = crate::geometry::solve(&legacy, &r).unwrap();
        let mut b = crate::geometry::solve(&joined, &r).unwrap();
        for solved in [&mut a, &mut b] {
            solved
                .as_object_mut()
                .unwrap()
                .retain(|k, _| k != "spec" && k != "geometry");
        }
        assert_eq!(a, b);
    }

    #[test]
    fn overrides_inherit_from_the_frame_default_and_method_defaults() {
        let r = resources();
        let spec = frame_spec(&json!({"joining": {
            "default": {"method": "tig", "gap_mm": 0.1},
            "joints": {
                "top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8},
                "down_head": {"gap_mm": 0.2}
            }
        }}))
        .unwrap();
        let rows = resolve(&spec, &r);
        let top = row(&rows, "top_head");
        assert_eq!(
            (top.source, top.method),
            (Source::Joint, Some(FilletBrazed))
        );
        assert_eq!(
            top.parameters["fillet_radius_mm"],
            json!({"value": 8.0, "source": "joint"})
        );
        // The frame's TIG gap does not leak into a different method.
        assert_eq!(
            top.parameters["gap_mm"],
            json!({"value": 0.0, "source": "method"})
        );
        assert_eq!(
            top.parameters["filler_alloy"],
            json!({"value": "brass", "source": "method"})
        );
        let down = row(&rows, "down_head");
        assert_eq!((down.source, down.method), (Source::Frame, Some(Tig)));
        assert_eq!(down.number("gap_mm"), Some(0.2));
        assert_eq!(down.parameters["fillet_radius_mm"]["source"], "method");
        let seat = row(&rows, "top_seat");
        assert_eq!(
            seat.parameters["gap_mm"],
            json!({"value": 0.1, "source": "frame"})
        );
        // The default catalogue tubes are Columbus steel: TIG takes the steel wire.
        assert_eq!(seat.materials, ["steel"]);
        assert_eq!(seat.parameters["filler_alloy"]["value"], "er70s_2");
        assert!(rows.iter().all(|r| r.diagnostics.is_empty()));
        let lugged =
            frame_spec(&json!({"joining": {"default": {"method": "lugged_brazed"}}})).unwrap();
        let top = &resolve(&lugged, &r)[0];
        assert_eq!(top.parameters["filler_alloy"]["value"], "silver_56");
        assert_eq!(top.number("socket_depth_mm"), Some(20.));
    }

    #[test]
    fn out_of_limit_and_inapplicable_values_are_rejected() {
        for joining in [
            json!({"default": {"method": "tig", "gap_mm": 0.6}}),
            json!({"default": {"method": "tig", "adhesive_gap_mm": 0.1}}),
            json!({"default": {"gap_mm": 0.1}}),
            json!({"joints": {"top_head": {"fillet_radius_mm": 3}}}),
            json!({"joints": {"head_top": {"method": "tig"}}}),
            json!({"joints": {"extra:Bad Id:start": {"method": "tig"}}}),
            json!({"default": {"method": "fillet_brazed", "filler_alloy": "er4043"}}),
            json!({"default": {"method": "tig", "lug_material": "carbon"}}),
            json!({"default": {"method": "bonded", "lug_material": "steel"}}),
            json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 61}}),
            json!({"default": {"method": "welded"}}),
            json!({"default": {"method": "tig", "gap_mm": "wide"}}),
        ] {
            assert!(
                frame_spec(&json!({"joining": joining})).is_err(),
                "{joining}"
            );
        }
        // Changing the default to a method its overrides' parameters do not fit fails too.
        let ok = json!({"default": {"method": "bonded"}, "joints": {"top_head": {"adhesive_gap_mm": 0.2}}});
        assert!(frame_spec(&json!({"joining": ok})).is_ok());
        let r = resources();
        let doc = document(ok);
        let err = apply(&doc, Some(&json!({"default": {"method": "tig"}})), &r).unwrap_err();
        assert!(
            err.message
                .contains("top_head: adhesive_gap_mm does not apply to tig"),
            "{}",
            err.message
        );
    }

    #[test]
    fn edits_round_trip_and_clear() {
        let r = resources();
        let changes = json!({"default": {"method": "tig"},
                             "joints": {"top_head": {"method": "fillet_brazed", "fillet_radius_mm": 7.5},
                                        "seat_left_seat": {"method": "lugged_brazed"}}});
        let out = apply(&document(Value::Null), Some(&changes), &r).unwrap();
        let geometry = &out["document"]["geometry"];
        assert_eq!(geometry["joining"]["default"], json!({"method": "tig"}));
        assert_eq!(
            geometry["joining"]["joints"]["top_head"]["fillet_radius_mm"],
            7.5
        );
        // An override for a joint this frame lacks (no rear triangle) is kept, inactive.
        assert_eq!(
            out["joining"]["inactive_overrides"],
            json!(["seat_left_seat"])
        );
        assert_eq!(out["document"]["evidence"]["joining"]["basis"], "declared");
        assert_eq!(
            out["joining"]["catalog"]["methods"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        // The saved document reads back the same report.
        let again = apply(&out["document"], None, &r).unwrap();
        assert_eq!(again["joining"], out["joining"]);
        // Clearing everything removes the field and its evidence.
        let clear = json!({"default": null, "joints": {"top_head": null, "seat_left_seat": null}});
        let cleared = apply(&out["document"], Some(&clear), &r).unwrap();
        assert!(cleared["document"]["geometry"].get("joining").is_none());
        assert!(cleared["document"]["evidence"].get("joining").is_none());
        assert!(apply(&out["document"], Some(&json!({"frame": {}})), &r).is_err());
    }

    #[test]
    fn incompatible_pairs_are_rejected_on_edit_and_reported_when_present() {
        let r = resources();
        // K-19 titanium (Dedacciai) top tube.
        let mut doc = document(Value::Null);
        doc["geometry"]["top_tube"]["code"] = json!("MTO317T101");
        let brazed = json!({"default": {"method": "fillet_brazed"}});
        let err = apply(&doc, Some(&brazed), &r).unwrap_err();
        assert!(
            err.message
                .contains("top_head: fillet_brazed cannot join titanium"),
            "{}",
            err.message
        );
        // TIG with the matching wire is fine…
        let tig = apply(&doc, Some(&json!({"default": {"method": "tig"}})), &r).unwrap();
        let top = tig["joining"]["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "top_head")
            .unwrap();
        assert_eq!(top["parameters"]["filler_alloy"]["value"], "erti_2");
        // …but a steel wire on the titanium tube is a mismatch.
        let wire = json!({"joints": {"top_head": {"filler_alloy": "er70s_2"}}});
        let err = apply(&tig["document"], Some(&wire), &r).unwrap_err();
        assert!(
            err.message.contains("er70s_2 does not match titanium"),
            "{}",
            err.message
        );
        // An existing (imported) incompatible project still opens and reports it.
        let mut imported = doc.clone();
        imported["geometry"]["joining"] = brazed.clone();
        let report = apply(&imported, None, &r).unwrap();
        let codes: Vec<&str> = report["joining"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["code"].as_str().unwrap())
            .collect();
        assert_eq!(codes, ["incompatible_material", "incompatible_material"]);
        // A geometry edit that brings a new incompatibility is refused; one that keeps it is not.
        let mut steel = document(brazed.clone());
        steel["geometry"]["top_tube"]["code"] = json!("ZONL12670");
        assert!(guard_documents(&steel, &imported, &r).is_err());
        assert!(guard_documents(&imported, &imported, &r).is_ok());
        assert!(guard_documents(&steel, &steel, &r).is_ok());
    }

    fn road_with_rear(edit: impl FnOnce(&mut Value)) -> Value {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let mut doc = crate::documents::load_document(&raw).unwrap();
        edit(&mut doc["geometry"]);
        doc
    }

    #[test]
    fn unaffected_joints_stay_byte_identical_when_nothing_is_chosen() {
        let r = resources();
        let doc = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
        });
        let spec = frame_spec(&doc["geometry"]).unwrap();
        assert!(spec.member_materials.is_empty());
        let rows = resolve(&spec, &r);
        let head = row(&rows, "top_head");
        // Default catalogue tubes are steel -> unchanged er70s_2 filler, no diagnostics.
        assert_eq!(head.materials, ["steel"]);
        assert_eq!(head.parameters["filler_alloy"]["value"], "er70s_2");
        assert!(head.diagnostics.is_empty());
        // With nothing chosen, chain_left_bb keeps the legacy steel fallback behavior.
        let cs = row(&rows, "chain_left_bb");
        assert_eq!(cs.parameters["filler_alloy"]["value"], "er70s_2");
        assert!(cs.diagnostics.is_empty());
    }

    #[test]
    fn affected_joints_suppress_automatic_filler_for_unknown_incompatible_dissimilar_and_carbon() {
        let r = resources();

        // 1. Chosen stay (steel) vs unknown bb_shell -> unknown_material, NO auto filler.
        let unknown_bb = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
            g["member_materials"] = json!({"chain_left": "steel"});
        });
        let spec_unknown = frame_spec(&unknown_bb["geometry"]).unwrap();
        let rows_unknown = resolve(&spec_unknown, &r);
        let cs_bb = row(&rows_unknown, "chain_left_bb");
        assert!(
            cs_bb
                .diagnostics
                .iter()
                .any(|d| d["code"] == UNKNOWN_MATERIAL),
            "expected unknown_material for bb_shell: {:?}",
            cs_bb.diagnostics
        );
        assert!(
            !cs_bb.parameters.contains_key("filler_alloy"),
            "automatic filler must be suppressed when a participant is unknown: {:?}",
            cs_bb.parameters
        );
        let filler_rep = crate::fillet::fillers(&spec_unknown, &r);
        let cs_filler = filler_rep["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["joint"] == "chain_left_bb")
            .expect("suppressed bead keeps an unavailable filler row");
        assert!(cs_filler["filler"].is_null(), "{cs_filler}");
        assert!(
            cs_filler["filler_unavailable_reason"].is_string(),
            "{cs_filler}"
        );
        assert!(
            filler_rep["missing_count"].as_u64().unwrap_or(0) >= 1,
            "{filler_rep}"
        );

        // 2. Carbon head tube with TIG -> incompatible_material, NO auto filler.
        let carbon = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
            g["member_materials"] = json!({"head_tube": "carbon"});
        });
        let spec_carbon = frame_spec(&carbon["geometry"]).unwrap();
        let rows_carbon = resolve(&spec_carbon, &r);
        let top_head = row(&rows_carbon, "top_head");
        assert!(top_head
            .diagnostics
            .iter()
            .any(|d| d["code"] == "incompatible_material"));
        assert!(
            !top_head.parameters.contains_key("filler_alloy"),
            "automatic filler must be suppressed when carbon is present"
        );
        let carbon_fillers = crate::fillet::fillers(&spec_carbon, &r);
        for jid in ["top_head", "down_head"] {
            let row = carbon_fillers["joints"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["joint"] == jid)
                .expect("suppressed carbon bead keeps an unavailable filler row");
            assert!(row["filler"].is_null(), "{row}");
            assert!(row["filler_unavailable_reason"].is_string(), "{row}");
        }

        // 3. Dissimilar metals (steel top tube + aluminium head tube) with TIG -> NO auto filler.
        let dissimilar = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
            g["member_materials"] = json!({"head_tube": "aluminium"});
        });
        let spec_dis = frame_spec(&dissimilar["geometry"]).unwrap();
        let rows_dis = resolve(&spec_dis, &r);
        let th_dis = row(&rows_dis, "top_head");
        assert!(th_dis
            .diagnostics
            .iter()
            .any(|d| d["code"] == "dissimilar_metals"));
        assert!(
            !th_dis.parameters.contains_key("filler_alloy"),
            "automatic filler must be suppressed for dissimilar metals"
        );
        let dis_fillers = crate::fillet::fillers(&spec_dis, &r);
        let th_filler = dis_fillers["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["joint"] == "top_head")
            .expect("suppressed dissimilar bead keeps an unavailable filler row");
        assert!(th_filler["filler"].is_null(), "{th_filler}");
        assert!(
            th_filler["filler_unavailable_reason"].is_string(),
            "{th_filler}"
        );

        // 4. Homogeneous metals (steel top tube + steel head tube) -> keeps er70s_2 filler.
        let homo = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
            g["member_materials"] = json!({"head_tube": "steel"});
        });
        let spec_homo = frame_spec(&homo["geometry"]).unwrap();
        let rows_homo = resolve(&spec_homo, &r);
        let th_homo = row(&rows_homo, "top_head");
        assert_eq!(th_homo.parameters["filler_alloy"]["value"], "er70s_2");
        assert!(th_homo.diagnostics.is_empty());
    }

    #[test]
    fn map_only_edit_reports_newly_exposed_diagnostics_without_blocking() {
        let r = resources();
        let doc = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
        });
        let res = crate::dispatch(
            "project.geometry",
            &json!({"document": doc, "member_materials": {"head_tube": "carbon"}}),
            &r,
        )
        .expect("map-only edit must never block on joining incompatibility");
        assert_eq!(
            res["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        let diags = res["joining_diagnostics"]
            .as_array()
            .expect("expected joining_diagnostics on newly exposed incompatibility");
        assert!(
            diags
                .iter()
                .any(|d| d["code"] == "incompatible_material" && d["joint"] == "top_head"),
            "{diags:?}"
        );
    }

    #[test]
    fn mixed_edit_guards_geometry_first_and_reports_newly_exposed_map_diagnostics() {
        let r = resources();
        let doc = road_with_rear(|g| {
            g["joining"] = json!({"default": {"method": "tig"}});
        });
        // Refused geometry change (titanium top tube with fillet_brazed) leaves doc untouched even with map.
        let mut brazed = doc.clone();
        brazed["geometry"]["joining"] = json!({"default": {"method": "fillet_brazed"}});
        let refused = crate::dispatch(
            "project.geometry",
            &json!({
                "document": brazed,
                "changes": {"top_tube": {"code": "MTO317T101", "trim_start": 0.0, "reverse": false}},
                "member_materials": {"head_tube": "steel"}
            }),
            &r,
        );
        assert!(
            refused.is_err(),
            "incompatible geometry change must be refused even in a mixed edit"
        );

        // Valid geometry change + incompatible material map succeeds once and reports diagnostics.
        let ok = crate::dispatch(
            "project.geometry",
            &json!({
                "document": doc,
                "changes": {"reach": 395.0},
                "member_materials": {"head_tube": "carbon"}
            }),
            &r,
        )
        .expect("valid geometry + carbon map must commit");
        assert_eq!(ok["document"]["geometry"]["reach"], 395.0);
        assert_eq!(
            ok["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        let diags = ok["joining_diagnostics"]
            .as_array()
            .expect("expected joining_diagnostics");
        assert!(diags.iter().any(|d| d["code"] == "incompatible_material"));
    }
}
