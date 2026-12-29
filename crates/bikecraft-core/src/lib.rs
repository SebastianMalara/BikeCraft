//! Pure core: callers supply documents and validated catalog resources in memory.
//! File access, transport, CSV import and CAD execution belong to host adapters.
mod accessories;
pub mod annotations;
pub mod anthropometry;
pub mod appearance;
pub mod assembly;
mod bakfiets;
mod bb_shell;
mod beam;
pub mod bench;
mod bikegeocalc;
mod boss_access;
#[cfg(any(test, feature = "brake-evidence"))]
pub mod brake_evidence;
mod brakes;
mod cables;
pub mod cad;
mod cargo;
pub mod catalog;
pub mod catalog_stay;
mod cnc_drill;
pub mod component_catalog;
mod component_library;
pub mod connectivity;
mod crank_sweep;
pub mod documents;
pub mod drive_config;
mod drivetrain;
pub use drivetrain::{BELT_PITCH_MM, CHAINRING_BOLTS, CHAIN_PITCH_MM, DRIVE_CHECK_KEYS, EXTRA_PAIRS};
mod drivetrain_lab;
pub mod dropout_plate;
mod family_names;
mod fenders;
pub mod fillet;
mod fit;
mod fork_travel;
#[cfg(not(target_family = "wasm"))]
mod frame_graph;
mod frame_type;
mod front_cargo;
pub mod frontend;
mod general_graph;
pub mod geometry;
pub mod ground;
#[cfg(not(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
)))]
pub use family_names::{family_ids, fitting_words};
pub use hole_wrap::{plain, short_terms, tube_name};
pub use family_names::{
    family_name, generated_number, guide_named, linked_name, name_families_with,
    numbered_name, part_name, row_name,
    record_name, unique, FamilyTubes, Named,
    NameLookup,
};
pub use family_names::{guide_end, guide_names, row_names, told_apart, with_ends};
mod hole_wrap;
pub mod inspection;
pub mod interfaces;
pub mod joining;
mod joint_sheet;
pub mod json;
pub mod kickstand_plate;
pub mod kinematics;
mod lean;
mod longtail;
mod longtail_project;
mod mass_properties;
pub mod member_mass;
mod miter_cnc;
mod miter_exports;
mod wrap_captions;
#[cfg(feature = "shop-sheet-data")]
pub use miter_exports::encode_template_file;
pub use wrap_captions::tile;
pub use hole_wrap::no_negative_zero;
pub use miters::joint_title;
pub use miter_exports::prepared_template_file;
mod miters;
pub mod parts;
pub use bb_shell::standards as bb_standards;
pub use cables::schedule_clock;

/// The holes the workshop drills (#228/#230) from resolved `accessories` and
/// `cables`, for the drawing's hole table.
pub fn drill_rows(solved: &Value) -> Vec<Value> {
    bb_shell::drill_rows(solved)
}
#[cfg(feature = "shop-sheet-data")]
pub use miters::bench_profile;
pub use miters::{extra_host_envelope, resolved_miter_profile, wrap::TANDEM_STOCK};
#[cfg(test)]
mod feature_tests;
pub mod gusset;
pub mod models;
mod placement;
mod power_unit;
pub mod projects;
mod pump;
mod rack;
pub mod rear_clearance;
pub mod rear_gap;
pub mod rear_triangle;
mod rider;
pub mod seat_sleeve;
pub mod seat_slot;
mod seating;
pub mod size_run;
mod solidcraft_plan;
pub mod special_frames;
pub mod stay_deformation;
pub mod stay_section;
mod steering;
mod study_document;
pub use steering::first_toe_overlap;
mod tandem;
mod tandem_project;
pub mod templates;
mod topology;
pub mod tubing;
mod uci;
mod venting;
mod workshop;
pub use rider::study as rider_study;
pub use venting::report as venting_report;
#[cfg(feature = "shop-sheet-data")]
pub use workshop::resolved_workshop_members;
pub use workshop::write_csv_row;

use serde::Serialize;
use serde_json::{json, Value};

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Clone, Serialize)]
pub struct CoreError {
    pub code: String,
    pub path: String,
    pub message: String,
    /// The refused rule and its values, for a UI that words it in its own
    /// language. Hosts keep `message`; only a caption refusal also serialises
    /// its rule, as `subcode`: the same in every language.
    #[serde(rename = "subcode", skip_serializing_if = "no_subcode", serialize_with = "subcode")]
    pub refusal: Option<Box<Refusal>>,
}

impl CoreError {
    /// The stable machine value of a refusal that has one.
    pub fn subcode(&self) -> Option<&'static str> {
        self.refusal.as_ref().map(|r| r.rule).filter(|rule| rule.starts_with("caption_"))
    }
}

fn no_subcode(refusal: &Option<Box<Refusal>>) -> bool {
    !refusal.as_ref().is_some_and(|r| r.rule.starts_with("caption_"))
}

fn subcode<S: serde::Serializer>(refusal: &Option<Box<Refusal>>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(refusal.as_ref().map_or("", |r| r.rule))
}

/// Kept this flat on purpose: every rule builds one, and the startup module pays
/// for each line of it at every call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refusal {
    pub rule: &'static str,
    /// The refused field with the other inputs its limit reads, or the two parts
    /// that disagree. Unused places are empty.
    pub names: [&'static str; 3],
    /// `min` and `max`, the limit, or the two parts' measures.
    pub nums: [Option<f64>; 2],
    /// What the two parts declare when it is a word, or the field when only the request names it.
    pub words: Option<Box<[String; 2]>>,
    /// What the numbers count: "mm", "deg", "rpm", "pct" (0 to 100), "fraction" (0 to 1,
    /// typed as a percentage), "count", or "" for a bare number.
    pub unit: &'static str,
    /// Only whole numbers are accepted.
    pub whole: bool,
    /// The sprocket a gear rule is about: on the cassette, and its row.
    pub sprocket: Option<(bool, usize)>,
}

impl Eq for Refusal {}

impl CoreError {
    #[cold]
    #[inline(never)]
    pub fn refused(
        mut self,
        rule: &'static str,
        first: &'static str,
        second: &'static str,
        a: Option<f64>,
        b: Option<f64>,
    ) -> Self {
        self.refusal = Some(Box::new(Refusal {
            rule,
            names: [first, second, ""],
            nums: [a, b],
            words: None,
            unit: "mm",
            whole: false,
            sprocket: None,
        }));
        self
    }
    /// Which ring or cog the rule refused.
    pub(crate) fn sprocket(mut self, cassette: bool, row: usize) -> Self {
        if let Some(refusal) = &mut self.refusal {
            refusal.sprocket = Some((cassette, row));
        }
        self
    }
    /// A measure outside `min`..`max`; `closed` when the bounds are allowed.
    pub fn range(self, field: &'static str, min: f64, max: f64, closed: bool) -> Self {
        let rule = if closed { "closed" } else { "open" };
        self.refused(rule, field, "", Some(min), Some(max))
    }
    /// A range with one end allowed: "from" `min`, or up to and with `max`.
    pub(crate) fn half_open(mut self, min_allowed: bool) -> Self {
        if let Some(refusal) = &mut self.refusal {
            refusal.rule = if min_allowed { "from" } else { "after" };
        }
        self
    }
    /// The refused numbers are not millimetres: say what they are.
    pub(crate) fn unit(mut self, unit: &'static str) -> Self {
        if let Some(refusal) = &mut self.refusal {
            refusal.unit = unit;
        }
        self
    }
    /// A number of things: no unit, whole numbers only.
    pub(crate) fn count(mut self) -> Self {
        if let Some(refusal) = &mut self.refusal {
            refusal.unit = "count";
            refusal.whole = true;
        }
        self
    }
    /// [`range`](Self::range) with its bounds allowed, for a field only the request names.
    #[cold]
    #[inline(never)]
    pub(crate) fn range_of(self, field: &str, min: f64, max: f64) -> Self {
        let mut error = self.range("", min, max, true);
        if let Some(refusal) = &mut error.refusal {
            refusal.words = Some(Box::new([field.into(), String::new()]));
        }
        error
    }
    /// A measure that has to stay below, or above, `limit`.
    pub fn limit(self, rule: &'static str, field: &'static str, limit: f64) -> Self {
        self.refused(rule, field, "", Some(limit), None)
    }
    /// Another input the refused rule reads: changing it may mend the refusal.
    /// A rule can name two.
    pub(crate) fn against(mut self, other: &'static str) -> Self {
        if let Some(refusal) = &mut self.refusal {
            let free = refusal.names[1..].iter_mut().find(|name| name.is_empty());
            debug_assert!(free.is_some(), "no place left for {other}");
            if let Some(name) = free {
                *name = other;
            }
        }
        self
    }
    /// Ground dimensions that cannot be met: `field` is the first one asked for.
    pub(crate) fn unreachable(self, field: Option<&String>) -> Self {
        let mut error = self.refused("unreachable", "", "", None, None);
        if let Some(refusal) = &mut error.refusal {
            refusal.words = field.map(|field| Box::new([field.clone(), String::new()]));
        }
        error
    }
    /// Two measures that have to agree and do not.
    pub fn mismatch(
        self,
        first: &'static str,
        a: impl Into<Option<f64>>,
        second: &'static str,
        b: impl Into<Option<f64>>,
    ) -> Self {
        self.refused("mismatch", first, second, a.into(), b.into())
    }
    /// [`mismatch`](Self::mismatch) for parts that declare a word.
    #[cold]
    #[inline(never)]
    pub fn mismatch_words(
        self,
        first: &'static str,
        a: &str,
        second: &'static str,
        b: &str,
    ) -> Self {
        let mut error = self.refused("mismatch", first, second, None, None);
        if let Some(refusal) = &mut error.refusal {
            refusal.words = Some(Box::new([a.into(), b.into()]));
        }
        error
    }

    pub fn new(
        code: impl Into<String>,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            refusal: None,
        }
    }
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("validation_error", "/payload", message)
    }
    pub fn geometry(message: impl Into<String>) -> Self {
        Self::new("geometry_error", "/payload", message)
    }
}
impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}: {}", self.code, self.path, self.message)
    }
}
impl std::error::Error for CoreError {}

/// Only the records used by geometry cross the core boundary. The host owns
/// the complete catalog and its provenance/fingerprint.
#[derive(Debug, Clone)]
pub struct Resources {
    pub tubes: Vec<models::Tube>,
    drivetrain_components: std::collections::BTreeMap<String, Value>,
}
impl Resources {
    pub fn from_catalog(catalog: &Value) -> CoreResult<Self> {
        let tubes: Vec<models::Tube> = serde_json::from_value(
            catalog
                .get("tubes")
                .cloned()
                .ok_or_else(|| CoreError::validation("Catalog requires tubes"))?,
        )
        .map_err(|e| CoreError::validation(e.to_string()))?;
        let mut record_ids = std::collections::HashSet::new();
        // Same separator rule as the CLI catalog validator: ':' is reserved
        // for user: and catalog: references (#310 review).
        let reserved = |id: &str| catalog::reserved_separator(id).map_err(CoreError::validation);
        for tube in &tubes {
            tube.validate()?;
            reserved(&tube.code)?;
            if !record_ids.insert(tube.code.as_str()) {
                return Err(CoreError::validation("Duplicate tube code"));
            }
        }
        let mut unofficial_sources = std::collections::BTreeMap::new();
        if let Some(sources) = catalog.get("sources").filter(|v| !v.is_null()) {
            let sources = sources
                .as_array()
                .ok_or_else(|| CoreError::validation("Catalog sources must be an array"))?;
            let mut source_ids = std::collections::HashSet::new();
            for source in sources {
                let id = source["id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::validation("Catalog source requires an id"))?;
                if !source_ids.insert(id) {
                    return Err(CoreError::validation(format!("Duplicate source ID: {id}")));
                }
                if source["official"] == false {
                    unofficial_sources.insert(id, source);
                }
            }
        }
        let mut drivetrain_components = std::collections::BTreeMap::new();
        if let Some(components) = catalog.get("components").filter(|v| !v.is_null()) {
            let components = components
                .as_array()
                .ok_or_else(|| CoreError::validation("Catalog components must be an array"))?;
            for record in components {
                let id = record["id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::validation("Catalog component requires an id"))?;
                reserved(id)?;
                if !record_ids.insert(id) {
                    return Err(CoreError::validation(format!(
                        "Duplicate catalog record ID: {id}"
                    )));
                }
                if !(record["drivetrain"].is_object()
                    || matches!(record["kind"].as_str(), Some("cassette" | "crankset")))
                {
                    continue;
                }
                let mut record = record.clone();
                if let Some(fields) = record
                    .get_mut("unofficial_values")
                    .and_then(Value::as_object_mut)
                {
                    for (field, evidence) in fields.iter_mut() {
                        let citations = evidence["citations"].as_array_mut().ok_or_else(|| {
                            CoreError::validation(format!(
                                "Invalid unofficial citations for {id}: {field}"
                            ))
                        })?;
                        if citations.is_empty() {
                            return Err(CoreError::validation(format!(
                                "Invalid unofficial citations for {id}: {field}"
                            )));
                        }
                        for citation in citations {
                            let source_id = citation["source_id"].as_str().ok_or_else(|| {
                                CoreError::validation(format!(
                                    "Invalid unofficial citation source for {id}: {field}"
                                ))
                            })?;
                            let source = unofficial_sources.get(source_id).ok_or_else(|| {
                                CoreError::validation(format!(
                                    "Unknown or official citation source {source_id} for {id}: {field}"
                                ))
                            })?;
                            citation["source"] = (*source).clone();
                        }
                    }
                }
                drivetrain_components.insert(id.to_owned(), record);
            }
        }
        Ok(Self {
            tubes,
            drivetrain_components,
        })
    }
    pub(crate) fn drivetrain_component(&self, id: &str, kind: &str) -> CoreResult<&Value> {
        self.drivetrain_components
            .get(id)
            .filter(|component| component["kind"] == kind)
            .ok_or_else(|| CoreError::validation(format!("Unknown {kind} catalog reference: {id}")))
    }
    pub fn tube(&self, code: &str) -> CoreResult<&models::Tube> {
        self.tubes
            .iter()
            .find(|t| t.code == code)
            .ok_or_else(|| CoreError::geometry(format!("Unknown tube code: {code}")))
    }
}

pub const OPERATIONS: &[&str] = &[
    "project.new",
    "import.bikegeocalc",
    "project.use_variant",
    "project.special_frame.catalog",
    "project.special_frame.apply",
    "project.special_frame.resolve",
    "project.presets",
    "document.normalize",
    "document.compare",
    "frame.solve",
    "frame.interfaces",
    "frame.connectivity",
    "frame.connectivity_geometry",
    #[cfg(not(target_family = "wasm"))]
    "frame.to_graph",
    "project.connectivity",
    "frame.miter",
    "frame.miter_cnc",
    "frame.workshop",
    "project.cad_plan",
    "project.cad_mesh",
    #[cfg(all(feature = "step", not(target_family = "wasm")))]
    "project.cad_step",
    "project.geometry",
    "project.annotations",
    "project.appearance",
    "project.joining",
    "project.evidence",
    "project.template.extract",
    "project.template.apply",
    "project.rear_triangle",
    "project.steering",
    "project.cable_steering",
    "project.boss_access",
    "project.fork_travel",
    "project.fork_steering_envelope",
    "project.lean",
    "project.crank_sweep",
    "project.rider",
    "assembly.rider",
    "project.uci",
    "project.fit",
    "project.fit.apply",
    "project.bakfiets",
    "project.longtail",
    "project.longtail.apply",
    "project.tandem",
    "project.power_unit",
    "beam.document.create",
    "beam.document.load",
    "beam.compile",
    #[cfg(not(target_family = "wasm"))]
    "study.document.create",
    #[cfg(not(target_family = "wasm"))]
    "study.document.load",
    #[cfg(not(target_family = "wasm"))]
    "study.document.solve",
    #[cfg(not(target_family = "wasm"))]
    "study.document.apply_preset",
    "kinematics.solve",
    "kinematics.pose",
    "project.kinematics.apply",
    "drivetrain.lab.analyze",
    "drivetrain.lab.export",
    "project.drivetrain_lab.save",
    "assembly.solve",
    "assembly.front_end",
    "assembly.seating",
    "assembly.drivetrain",
    "drivetrain.picker",
    "assembly.brakes",
    "assembly.accessories",
    "assembly.fenders",
    "assembly.pump",
    "assembly.rack",
    "assembly.cables",
    "assembly.cargo",
    "project.frame_bag_template",
    "assembly.mass_properties",
    "component.place",
    "component.library",
    "component.validate",
    "component.validate_library",
    "component.extract",
    "component.apply",
    "component.catalog_apply",
    "component.inspect",
    "part.validate",
    "part.kinds",
    "part.apply",
    "tube.cut",
];

pub fn capabilities() -> Value {
    json!({"contract_version":1,"engine":{"id":"rust-native","version":env!("CARGO_PKG_VERSION")},
           "operations":OPERATIONS,"host_operations":["import.csv","import.bcad"],"catalog":"injected validated tube records",
           "generator_versions":{"geometry":"rust-0.4.0","tubes":"rust-0.1.0","miters":"rust-0.1.0","wheels":"rust-0.1.0","front_end":"rust-0.2.0","seating":"rust-0.3.0","drivetrain":"rust-0.1.0","brakes":"rust-0.2.0","accessories":"rust-0.1.0","fenders":"rust-0.1.0","pump":"rust-0.1.0","rack":"rust-0.1.0","cables":"rust-0.1.0","cargo":"rust-0.2.0","mass_properties":"rust-0.1.0","component_library":"rust-0.1.0"}})
}

fn ground_space(payload: &Value) -> CoreResult<bool> {
    match payload.get("space").and_then(Value::as_str) {
        Some("ground") => Ok(true),
        None if payload.get("space").is_none() => Ok(false),
        Some("frame") => Ok(false),
        _ => Err(CoreError::validation(
            "Coordinate space must be frame or ground",
        )),
    }
}

/// The CAD operations' `cope_tube_ends` switch (#265), off when absent.
fn cope_tube_ends(payload: &Value) -> CoreResult<bool> {
    switch(payload, "cope_tube_ends")
}

/// The CAD plan switches of `project.cad_plan` and `project.cad_step`, all off when
/// absent: `omit_attached_sections` leaves out and lists the assembly sections the
/// plan does not model instead of refusing the document; `python_build` names the
/// build as Python's SolidCraft build does (body names, `warnings`, `miter_joints`).
fn cad_options(payload: &Value, cope_tube_ends: bool) -> CoreResult<cad::Options> {
    Ok(cad::Options {
        cope_tube_ends,
        omit_attached_sections: switch(payload, "omit_attached_sections")?,
        python_build: switch(payload, "python_build")?,
    })
}

fn switch(payload: &Value, key: &str) -> CoreResult<bool> {
    match payload.get(key) {
        None => Ok(false),
        Some(value) => value.as_bool().ok_or_else(|| {
            CoreError::new(
                "validation_error",
                format!("/payload/{key}"),
                "Expected true or false",
            )
        }),
    }
}

fn member<'a>(payload: &'a Value, name: &str) -> CoreResult<&'a Value> {
    payload.get(name).ok_or_else(|| {
        CoreError::new(
            "validation_error",
            format!("/payload/{name}"),
            "Field required",
        )
    })
}
fn object_member<'a>(payload: &'a Value, name: &str) -> CoreResult<&'a Value> {
    let value = member(payload, name)?;
    if !value.is_object() {
        return Err(CoreError::new(
            "validation_error",
            format!("/payload/{name}"),
            "Expected object",
        ));
    }
    Ok(value)
}
fn check_payload(payload: &Value, fields: &[&str]) -> CoreResult<()> {
    for key in payload.as_object().expect("validated payload").keys() {
        if !fields.contains(&key.as_str()) {
            return Err(CoreError::new(
                "validation_error",
                format!("/payload/{}", pointer(key)),
                "Unknown field",
            ));
        }
    }
    Ok(())
}
fn pointer(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}
// Only the Online shell defers templates and 3D geometry to the worker. The lazy export module
// and standalone core WASM both retain the same template API as native.
const STARTUP: bool = cfg!(all(
    target_family = "wasm",
    feature = "defer-template-files",
    not(feature = "shop-sheet-data")
));

/// `(name_room, label_room)`: the most letters of the name and of the size label.
fn member_mark(document: &Value, name: &str, room: (usize, usize)) -> Option<String> {
    // Workshop CSVs and every loose template must stay identifiable
    // when separated from the family, even after a sibling is edited.
    bench::member_stamp(document, room.1).map(|stamp| {
        let name = name
            .chars()
            .filter(|c| !c.is_control())
            .take(room.0)
            .collect::<String>();
        format!("{name} / {stamp}")
    })
}

/// The web export worker links this operation independently of the shell.
pub fn template_request(p: &Value, resources: &Resources) -> CoreResult<Value> {
    let document = object_member(p, "document")?;
    let geometry = if document.get("assembly_version").is_some() {
        assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&geometry)?;
    if spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube) {
        return Err(CoreError::new("validation_error","/payload/document/geometry/topology/omit_seat_tube","Seat-tube-less topology is supported only by frame.connectivity and project.connectivity"));
    }
    let mut solved = geometry::solve(&spec, resources)?;
    if document["special_frame"]["family"] == "tandem" {
        let study = special_frames::resolve(document, resources)?;
        miters::wrap::tandem(&mut solved, &study["geometry"], &spec);
    } else if document["special_frame"].is_object() {
        return Err(CoreError::validation(
            "Use the applied special frame controls",
        ));
    } else if solved["rear_triangle"].is_null() {
        solved["rear_triangle"] = miters::wrap::proxy_rear(&solved);
    }
    if let Some(ids) = p["joints"].as_array() {
        return Ok(miters::unavailable_joints(&spec, &solved, ids));
    }
    let joint = member(p, "joint")?
        .as_str()
        .ok_or_else(|| CoreError::validation("Expected a joint identifier"))?;
    let diameters = p
        .get("head_diameters_mm")
        .map(|v| {
            serde_json::from_value(v.clone())
                .map_err(|_| CoreError::validation("Expected two head diameters in mm"))
        })
        .transpose()?;
    let measure_volume = match p.get("measure_volume") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| CoreError::validation("Expected a boolean volume flag"))?,
    };
    let geometry = match p.get("include_template_geometry") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| CoreError::validation("Expected a boolean geometry flag"))?,
    };
    let member = member_mark(document, &spec.name, (usize::MAX, usize::MAX));
    let date = p["print_date"].as_str().unwrap_or_default();
    let project = match &member {
        Some(mark) if date.is_empty() => mark.clone(),
        Some(mark) => format!("{mark}\n{date}"),
        None => format!("{}\n{}", spec.name, bench::stamp(document, date)),
    };
    let mut output = miter_exports::Options {
        member,
        project,
        format: miter_exports::Export::parse(
            p.get("template_format"),
            p.get("paper"),
            p.get("template_palette"),
        )?,
        language: miter_exports::Language::parse(p.get("template_language"))?,
        holes: Vec::new(),
        geometry,
    };
    if p["prepare_template"] == true {
        output.format = Some(miter_exports::Export::Prepared);
    }
    // #244: a gusset's flat 1:1 pattern.
    if let Some(id) = joint.strip_prefix("gusset:") {
        return gusset::flat_study(id, &solved["gussets"], &output);
    }
    // #230: the holes to drill go on the member's templates, and on a
    // drill-only wrap for a host without one.
    let drill = joint.strip_prefix("drill:");
    let assembly = document.get("assembly_version").is_some();
    if (assembly
        && ["accessories", "cables"]
            .iter()
            .any(|key| document.get(*key).is_some_and(|v| !v.is_null())))
        || spec.seat_slot.is_some()
    {
        let solved = if assembly {
            assembly::solve(document, resources)
        } else {
            geometry::solve(&spec, resources).map(|g| json!({ "geometry": g }))
        };
        if let Some(host) = drill {
            let solved = solved?;
            let rows = hole_wrap::rows(&solved, &spec.name, p);
            let tubes = FamilyTubes::of_spec(&spec);
            return hole_wrap::drill_study(host, &rows, &solved["geometry"], &tubes, &output);
        }
        output.holes = solved
            .map(|s| hole_wrap::rows(&s, &spec.name, p))
            .unwrap_or_default();
    }
    if drill.is_some() {
        return Err(CoreError::validation("This host has no holes to drill"));
    }
    let mut report = miters::study_resolved(
        &spec,
        &solved,
        joint,
        diameters,
        measure_volume,
        output,
        true,
    )?;
    if ground_space(p)? {
        let pose = ground::GroundPose::for_geometry(&solved);
        if joint.starts_with("extra:") {
            for sample in report["samples"].as_array_mut().into_iter().flatten() {
                for skin in ["outer", "inner"] {
                    if let Ok(point) =
                        serde_json::from_value::<[f64; 3]>(sample[skin]["point_mm"].clone())
                    {
                        sample[skin]["point_mm"] = json!(pose.place(point));
                    }
                }
            }
        }
        for key in ["source", "target", "additional_target"] {
            if let Some(item) = report.get_mut(key) {
                pose.spatial_fields(item);
            }
        }
        if let Some(cutters) = report.pointer_mut("/cut_profile/cutters") {
            pose.spatial_fields(cutters);
        }
    }
    Ok(report)
}

fn dispatch(operation: &str, p: &Value, resources: &Resources) -> CoreResult<Value> {
    let empty = json!({});
    let fields: &[&str] = match operation {
        "project.new" => &["preset", "name", "language"],
        "import.bikegeocalc" => &["kind", "source"],
        "project.use_variant" => &["document", "options"],
        "project.presets" | "project.special_frame.catalog" => &[],
        "project.special_frame.apply" => &[
            "document",
            "family",
            "change_type",
            "variant",
            "configuration",
            "geometry",
            "name",
        ],
        "project.special_frame.resolve" => &["document"],
        "document.normalize"
        | "frame.connectivity"
        | "frame.connectivity_geometry"
        | "project.frame_bag_template" => &["document"],
        #[cfg(not(target_family = "wasm"))]
        "frame.to_graph" => &["document"],
        "frame.solve" | "assembly.solve" | "frame.interfaces" => &["document", "space"],
        "project.connectivity" => &["kind", "document", "configuration", "handlebar_deg"],
        "document.compare" => &["before", "after"],
        "drivetrain.lab.analyze" | "project.drivetrain_lab.save" => &["document", "study"],
        "drivetrain.lab.export" => &["document", "study", "format"],
        "project.annotations" => &["document", "annotations"],
        "project.appearance" => &["document", "appearance"],
        "project.joining" => &["document", "changes"],
        "project.cad_mesh" => &["document", "space", "cope_tube_ends"],
        "project.cad_plan" => &[
            "document",
            "space",
            "cope_tube_ends",
            "omit_attached_sections",
            "python_build",
        ],
        #[cfg(all(feature = "step", not(target_family = "wasm")))]
        "project.cad_step" => &[
            "document",
            "space",
            "body_name",
            "cope_tube_ends",
            "omit_attached_sections",
            "python_build",
        ],
        "project.evidence" => &["document", "changes"],
        "project.template.extract" => &["document", "kind"],
        "project.template.apply" => &["document", "template"],
        "project.geometry" => &[
            "ground_targets",
            "document",
            "changes",
            "mode",
            "values",
            "constraints",
            "wheel_changes",
            "front_end_changes",
            "seating_changes",
            "drivetrain_changes",
            "brake_changes",
            "mass_properties_changes",
            "member_materials",
        ],
        "project.rear_triangle" => &["document", "configuration"],
        "project.rider" => &["document", "configuration", "phase_deg", "include_frames"],
        "assembly.rider" => &["document", "configuration"],
        "project.lean" => &["document", "side", "angle_deg", "phase"],
        "project.crank_sweep" => &["document", "min_clearance_mm"],
        "project.fit" => &["document", "scheme", "measurements"],
        "project.fit.apply" => &["document", "scheme", "measurements", "target"],
        "project.uci" => &["document", "profile", "measurements"],
        "project.bakfiets" => &["document", "configuration", "handlebar_deg"],
        "project.longtail.apply" => &["document", "configuration", "geometry", "topology"],
        "project.longtail" | "project.tandem" | "project.power_unit" => {
            &["document", "configuration"]
        }
        "beam.document.create" => &["document", "rear_support"],
        "beam.document.load" | "beam.compile" => &["study"],
        #[cfg(not(target_family = "wasm"))]
        "study.document.create" => &[
            "kind",
            "document",
            "configuration",
            "rear_bb",
            "handlebar_deg",
            "bucket_wall_mm",
            "tie_rod_interfaces",
            "battery_preset",
            "housing_preset",
            "mounting_support",
        ],
        #[cfg(not(target_family = "wasm"))]
        "study.document.load" | "study.document.solve" => &["kind", "study"],
        #[cfg(not(target_family = "wasm"))]
        "study.document.apply_preset" => &["study", "slot", "preset"],
        "kinematics.solve" => &["study", "sample_count"],
        "kinematics.pose" => &["study", "fraction"],
        "project.kinematics.apply" => &["document", "study"],
        "project.steering" => &[
            "document",
            "angle_deg",
            "step_deg",
            "tolerance_mm",
            "analysis",
            "mounted_clearance",
        ],
        "project.fork_steering_envelope" => &[
            "document",
            "from_deg",
            "to_deg",
            "max_step_deg",
            "max_step_mm",
            "tolerance_mm",
        ],
        "project.fork_travel" => &[
            "document",
            "max_step_mm",
            "tolerance_mm",
            "steering_angle_deg",
        ],
        "project.cable_steering" | "project.boss_access" => &["document", "configuration"],
        "assembly.accessories" => &["document", "mounts"],
        "assembly.fenders" | "assembly.pump" | "assembly.rack" | "assembly.cables"
        | "assembly.cargo" => &["document", "changes"],
        "assembly.front_end"
        | "assembly.seating"
        | "assembly.drivetrain"
        | "assembly.brakes"
        | "assembly.mass_properties" => &["document", "changes"],
        "drivetrain.picker" => &["selection", "slot", "candidates"],
        "component.place" => &["request"],
        "component.library" => &[],
        "component.validate" => &["preset"],
        "component.validate_library" => &["library"],
        "component.extract" => &["document", "slot", "id", "name", "revision"],
        "component.apply" => &["document", "slot", "preset"],
        "component.catalog_apply" => &["document", "slot", "snapshot", "gear_rows"],
        "component.inspect" => &["document"],
        "part.validate" => &["part", "bundle", "profile"],
        "part.kinds" => &["kind"],
        "part.apply" => &[
            "document",
            "slot",
            "part",
            "origin",
            "trim_start",
            "reverse",
            "gear_rows",
        ],
        "tube.cut" => &["code", "length", "trim_start", "reverse"],
        "frame.workshop" => &["document", "setup", "fillers", "stock"],
        "frame.miter_cnc" => &[
            "document",
            "joint",
            "end_joint",
            "head_diameters_mm",
            "machine",
        ],
        "frame.miter" => &[
            "space",
            "document",
            "joint",
            "head_diameters_mm",
            "measure_volume",
            "template_format",
            "paper",
            "template_language",
            "template_revision",
            "template_palette",
            "include_template_geometry",
            "print_date",
        ],
        #[cfg(target_family = "wasm")]
        "frame.to_graph"
        | "study.document.create"
        | "study.document.load"
        | "study.document.solve"
        | "study.document.apply_preset" => {
            return Err(CoreError::new(
                "host_operation",
                "/operation",
                "This operation is provided by the native MCP host.",
            ));
        }
        // The pure core validates normalized documents. File decoding is a host operation.
        "import.csv" | "import.bcad" => {
            let format = if operation == "import.csv" {
                "CSV"
            } else {
                ".bcad"
            };
            return Err(CoreError::new(
                "host_operation",
                "/operation",
                format!("{format} import is provided by the host adapter"),
            ));
        }
        _ => {
            return Err(CoreError::new(
                "unknown_operation",
                "/operation",
                "Unknown operation",
            ))
        }
    };
    if operation == "beam.document.load"
        && (p.get("study").is_none() || p.as_object().expect("validated payload").len() != 1)
    {
        return Err(CoreError::validation("Documento beam non valido."));
    }
    check_payload(p, fields)?;
    if operation == "project.geometry" && p["document"]["special_frame"].is_object() {
        let no_edits = p
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.as_str() != "document")
            .all(|(_, v)| v.is_null() || v.as_object().is_some_and(|o| o.is_empty()));
        // The allowlist: a material-only edit, or `seat_joint_inset` alone,
        // with or without materials.
        if crate::projects::is_map_only_edit(p)
            || p["changes"]
                .as_object()
                .is_some_and(|c| c.len() == 1 && c.contains_key("seat_joint_inset"))
                && p.as_object().unwrap().iter().all(|(key, value)| {
                    matches!(key.as_str(), "changes" | "document" | "member_materials")
                        || value.is_null()
                })
        {
            let mut updated =
                projects::apply_geometry(&special_frames::bare(&p["document"]), p, resources)?;
            updated["special_frame"] = p["document"]["special_frame"].clone();
            // The bare frame does not show a legacy Long John's steering column.
            if p["member_materials"].is_null() {
                let source = documents::load_document(&p["document"])?;
                models::retain_member_materials(&source, &mut updated);
            }
            models::check_member_materials(p, &updated)?;
            special_frames::resolve(&updated, resources)?;
            let mut out = json!({"document": updated});
            if p.get("member_materials").is_some_and(|v| !v.is_null()) {
                let diags = joining::newly_exposed(&p["document"], &out["document"], resources);
                if !diags.is_empty() {
                    out["joining_diagnostics"] = json!(diags);
                }
            }
            return Ok(out);
        }
        if no_edits {
            special_frames::resolve(&p["document"], resources)?;
            return Ok(json!({"document":documents::load_document(&p["document"])?}));
        }
    }
    if p["document"]["special_frame"].is_object()
        && ((operation == "project.tandem" && p["document"]["special_frame"]["family"] != "tandem")
            || (operation == "project.bakfiets"
                && p["document"]["special_frame"]["family"] != "long_john"))
    {
        return Err(CoreError::validation(
            "Apply this special family before opening its controls",
        ));
    }
    if p["document"]["special_frame"].is_object()
        && !(operation == "frame.miter" && p["document"]["special_frame"]["family"] == "tandem")
        && !matches!(
            operation,
            "project.special_frame.apply"
                | "project.special_frame.resolve"
                | "document.normalize"
                | "frame.to_graph"
                | "document.compare"
                | "project.tandem"
                | "project.bakfiets"
                | "beam.document.create"
                | "study.document.create"
                | "project.evidence"
                | "drivetrain.lab.analyze"
                | "drivetrain.lab.export"
        )
    {
        return Err(CoreError::validation("Use the applied special frame controls or its family study; ordinary frame tools would operate only on its reference frame"));
    }
    match operation {
        "project.special_frame.catalog" => Ok(special_frames::catalog()),
        "project.special_frame.apply" if p.get("change_type").is_some() => {
            if p["change_type"] != true {
                return Err(CoreError::validation("change_type must be true"));
            }
            frame_type::change(p, resources)
        }
        "project.special_frame.apply" => special_frames::apply(p, resources),
        "project.special_frame.resolve" => {
            special_frames::resolve(object_member(p, "document")?, resources)
        }
        "project.bakfiets" => bakfiets::study(p, resources),
        "project.longtail" => longtail::study(p, resources),
        "project.longtail.apply" => longtail_project::apply(p, resources),
        "project.tandem" => tandem::study(p, resources),
        "project.power_unit" => power_unit::study(p, resources),
        "beam.document.create" => {
            beam::create(member(p, "document")?, &p["rear_support"], resources)
        }
        "beam.document.load" => beam::load(member(p, "study")?, resources),
        "beam.compile" => beam::compile(member(p, "study")?, resources),
        #[cfg(not(target_family = "wasm"))]
        "study.document.create" => study_document::create(p, resources),
        #[cfg(not(target_family = "wasm"))]
        "study.document.load" | "study.document.solve" => {
            let (study, report) =
                study_document::resolve(object_member(p, "study")?, p.get("kind"), resources)?;
            Ok(if operation == "study.document.load" {
                study
            } else {
                report
            })
        }
        #[cfg(not(target_family = "wasm"))]
        "study.document.apply_preset" => study_document::apply_preset(p, resources),
        "kinematics.solve" => kinematics::solve_request(p),
        "kinematics.pose" => kinematics::pose_request(p),
        "project.kinematics.apply" => Ok(json!({
            "document": assembly::set_kinematics(object_member(p, "document")?, member(p, "study")?)?,
        })),
        "drivetrain.lab.analyze" => drivetrain_lab::analyze(p),
        "drivetrain.lab.export" => drivetrain_lab::export(p),
        "project.drivetrain_lab.save" => drivetrain_lab::save(p),
        "import.bikegeocalc" => bikegeocalc::import(p, resources),
        "project.presets" => Ok(json!({"presets": projects::presets(resources)?})),
        "project.use_variant" => assembly::use_variant(
            object_member(p, "document")?,
            object_member(p, "options")?,
            resources,
        ),
        "project.new" => {
            let preset = p.get("preset").unwrap_or(&Value::Null);
            let preset = if p.get("preset").is_none() {
                "blank"
            } else {
                preset.as_str().ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/preset", "Expected string")
                })?
            };
            let name = match p.get("name") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_str().ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/name", "Expected string")
                })?),
            };
            let language = match p.get("language") {
                None | Some(Value::Null) => "en",
                Some(v) => v.as_str().ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/language", "Expected string")
                })?,
            };
            Ok(json!({"document": projects::new_in(preset, name, language, resources)?}))
        }
        "document.normalize" => {
            let document = object_member(p, "document")?;
            if document["special_frame"].is_object() {
                special_frames::resolve(document, resources)?;
            }
            if document.get("assembly_version").is_some() {
                let doc = assembly::normalize(document)?;
                let mut assumed: Vec<String> = doc["frame"]["evidence"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter_map(|(k, v)| (v["basis"] == "assumed").then_some(k.clone()))
                    .collect();
                assumed.sort();
                Ok(
                    json!({"document":doc,"migrated":false,"assumed_fields":assumed,"warnings":["Migration preserves the legacy BB-to-seat-top chord interpretation of seat_angle.","Evidence is a recorded claim; references are not independently verified by normalization."]}),
                )
            } else {
                documents::normalize(document)
            }
        }
        "project.template.extract" => {
            templates::extract(object_member(p, "document")?, member(p, "kind")?)
        }
        "project.template.apply" => templates::apply(
            object_member(p, "document")?,
            object_member(p, "template")?,
            resources,
        ),
        "project.evidence" => Ok(json!({"document":documents::update_evidence(
            object_member(p, "document")?, object_member(p, "changes")?)?})),
        "project.appearance" => appearance::apply(
            object_member(p, "document")?,
            object_member(p, "appearance")?,
        ),
        "project.joining" => {
            joining::apply(object_member(p, "document")?, p.get("changes"), resources)
        }
        "project.annotations" => {
            annotations::apply(object_member(p, "document")?, member(p, "annotations")?)
        }
        "document.compare" => {
            documents::compare(object_member(p, "before")?, object_member(p, "after")?)
        }
        "project.connectivity" => {
            let kind = member(p, "kind")?;
            let source = match kind.as_str() {
                Some("frame") => "frame.connectivity",
                Some("bakfiets") => "project.bakfiets",
                Some("tandem") => "project.tandem",
                Some("power_unit") => "project.power_unit",
                Some("graph") => {
                    let document = object_member(p, "document")?;
                    if p.get("configuration").is_some() || p.get("handlebar_deg").is_some() {
                        return Err(CoreError::new(
                            "validation_error",
                            "/payload",
                            "Saved graphs do not accept configuration or handlebar overrides",
                        ));
                    }
                    let graph = general_graph::connectivity(document)?;
                    return Ok(json!({"kind":"graph", "state":"available",
                                     "graph":graph, "nominal_graph":graph}));
                }
                _ => {
                    return Err(CoreError::new(
                        "validation_error",
                        "/payload/kind",
                        "Expected frame, bakfiets, tandem, power_unit or graph",
                    ))
                }
            };
            let mut options = p.clone();
            options
                .as_object_mut()
                .expect("validated payload")
                .remove("kind");
            let study = dispatch(source, &options, resources)?;
            let graph = if source == "frame.connectivity" {
                study
            } else {
                study
                    .get("frame_connectivity")
                    .expect("study graph field")
                    .clone()
            };
            let state = if graph.is_null() {
                "unavailable"
            } else {
                "available"
            };
            let kind_name = kind.as_str().unwrap_or("");
            let nominal = if matches!(kind_name, "frame" | "tandem" | "bakfiets" | "power_unit") {
                connectivity::common(kind_name, &graph)?
            } else {
                Value::Null
            };
            let mut result = json!({"kind":kind,"state":state,"graph":graph});
            if matches!(kind_name, "frame" | "tandem" | "bakfiets" | "power_unit") {
                result["nominal_graph"] = nominal;
            }
            Ok(result)
        }
        "frame.connectivity" => {
            let document = object_member(p, "document")?;
            let geometry = if document.get("assembly_version").is_some() {
                assembly::effective_geometry(document)?
            } else {
                documents::load_document(document)?["geometry"].clone()
            };
            let spec = models::frame_spec(&geometry)?;
            geometry::solve_connectivity(&spec, resources)?;
            connectivity::report(&spec)
        }
        #[cfg(not(target_family = "wasm"))]
        "frame.to_graph" => frame_graph::convert(object_member(p, "document")?, resources),
        "frame.connectivity_geometry" => {
            let document = object_member(p, "document")?;
            let geometry = if document.get("assembly_version").is_some() {
                assembly::effective_geometry(document)?
            } else {
                documents::load_document(document)?["geometry"].clone()
            };
            let spec = models::frame_spec(&geometry)?;
            if !spec
                .topology
                .as_ref()
                .is_some_and(|topology| topology.omit_seat_tube)
            {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload/document/geometry/topology/omit_seat_tube",
                    "Connectivity geometry is available only for a seat-tube-less topology",
                ));
            }
            geometry::solve_connectivity(&spec, resources)
        }
        "project.cad_plan" | "project.cad_mesh" => {
            if STARTUP {
                return Err(CoreError::validation(
                    "Use the export worker for CAD geometry",
                ));
            }
            let space = if p.get("space").is_none() || ground_space(p)? {
                cad::Space::Ground
            } else {
                cad::Space::Frame
            };
            let document = object_member(p, "document")?;
            let cope = cope_tube_ends(p)?;
            if operation == "project.cad_mesh" {
                serde_json::to_value(cad::preview_mesh_with(document, space, cope, resources)?)
            } else {
                let options = cad_options(p, cope)?;
                serde_json::to_value(cad::plan_options(document, space, options, resources)?)
            }
            .map_err(|e| CoreError::geometry(e.to_string()))
        }
        #[cfg(all(feature = "step", not(target_family = "wasm")))]
        "project.cad_step" => {
            let space = if p.get("space").is_none() || ground_space(p)? {
                cad::Space::Ground
            } else {
                cad::Space::Frame
            };
            let body_name = p
                .get("body_name")
                .map(|name| {
                    name.as_str()
                        .filter(|name| !name.trim().is_empty())
                        .ok_or_else(|| {
                            CoreError::new(
                                "validation_error",
                                "/payload/body_name",
                                "Expected a non-empty body name",
                            )
                        })
                })
                .transpose()?;
            let document = object_member(p, "document")?;
            let cope = cope_tube_ends(p)?;
            let options = cad_options(p, cope)?;
            let output = cad::export_step_options(document, space, body_name, options, resources)?;
            serde_json::to_value(output).map_err(|e| CoreError::geometry(e.to_string()))
        }
        "frame.solve" | "frame.interfaces" => {
            let doc = documents::load_document(object_member(p, "document")?)?;
            let spec = models::frame_spec(&doc["geometry"])?;
            if spec
                .topology
                .as_ref()
                .is_some_and(|topology| topology.omit_seat_tube)
            {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload/document/geometry/topology/omit_seat_tube",
                    "Seat-tube-less topology is supported only by frame.connectivity and project.connectivity",
                ));
            }
            let solved = geometry::solve(&spec, resources)?;
            let pose = ground::GroundPose::for_geometry(&solved);
            let placed = ground_space(p)?;
            if operation == "frame.solve" {
                Ok(if placed {
                    pose.geometry(solved)
                } else {
                    solved
                })
            } else {
                let datums = interfaces::frame_resolved(&spec, &solved)?;
                Ok(if placed {
                    pose.interfaces(datums)
                } else {
                    datums
                })
            }
        }
        "frame.miter" => {
            if STARTUP {
                return Err(CoreError::validation(
                    "Use the export worker for wrap templates",
                ));
            }
            template_request(p, resources)
        }
        "frame.miter_cnc" | "frame.workshop" => {
            let document = object_member(p, "document")?;
            let geometry = if document.get("assembly_version").is_some() {
                assembly::effective_geometry(document)?
            } else {
                documents::load_document(document)?["geometry"].clone()
            };
            let mut spec = models::frame_spec(&geometry)?;
            let member_mark = member_mark(document, &spec.name, (24, 18));
            if spec
                .topology
                .as_ref()
                .is_some_and(|topology| topology.omit_seat_tube)
            {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload/document/geometry/topology/omit_seat_tube",
                    "Seat-tube-less topology is supported only by frame.connectivity and project.connectivity",
                ));
            }
            if operation == "frame.workshop" {
                let family = member_mark.is_some();
                if let Some(name) = member_mark {
                    spec.name = name;
                }
                let setup = match p.get("setup") {
                    None => workshop::Setup::default(),
                    Some(value) => serde_json::from_value(value.clone()).map_err(|_| {
                        CoreError::new(
                            "validation_error",
                            "/payload/setup",
                            "Invalid fixture setup",
                        )
                    })?,
                };
                let frame = document
                    .get("frame")
                    .filter(|_| document.get("assembly_version").is_some());
                let inspection = match frame.unwrap_or(document).get("inspection") {
                    Some(value) => Some(inspection::read(value)?),
                    None => None,
                };
                let stock = p.get("stock").unwrap_or(&Value::Null);
                let mut report =
                    workshop::analyze(&spec, resources, setup, inspection.as_ref(), stock)?;
                if family {
                    size_run::cut_checks(&mut report, document, &spec, resources);
                }
                // #234: the filler of each fillet or bead, on request (about a
                // second per frame, so not on every edit). Native only (Q170).
                let fillers = match p.get("fillers") {
                    None => false,
                    Some(value) => value.as_bool().ok_or_else(|| {
                        CoreError::new("validation_error", "/payload/fillers", "Expected a boolean")
                    })?,
                };
                #[cfg(not(target_family = "wasm"))]
                if fillers && spec.joining.is_some() {
                    report["fillers"] = fillet::fillers(&spec, resources);
                }
                #[cfg(target_family = "wasm")]
                let _ = fillers;
                // The shell's standard and the feature holes to drill (#228).
                report["bb_shell"] = bb_shell::report(&spec);
                let solved = if document.get("assembly_version").is_some() {
                    Some(assembly::solve(document, resources)?)
                } else if spec.seat_slot.is_some() {
                    Some(json!({ "geometry": geometry::solve(&spec, resources)? }))
                } else {
                    None
                };
                let rows = solved
                    .as_ref()
                    .map(bb_shell::drill_rows)
                    .unwrap_or_default();
                // Sealed tubes, their vents and the heat advisory (#229).
                report["venting"] = match &solved {
                    Some(solved) => venting::report(
                        &spec,
                        &solved["geometry"],
                        solved,
                        &document["cables"],
                        resources,
                    ),
                    None => {
                        let frame = geometry::solve(&spec, resources)?;
                        venting::report(&spec, &frame, &Value::Null, &Value::Null, resources)
                    }
                };
                if let Some(solved) = &solved {
                    let pairs:Vec<_>=hole_wrap::pairs(solved).map(|m|json!({
                        "id":m["id"],"hardware":m["trunnions"],"diameter_mm":m["diameter_mm"],"height_mm":m["height_mm"],
                        "station_mm":m["placement"]["station_mm"],"coaxial":m["coaxial"],"supported":m["supported"],
                        "edges_mm":[m["bosses"][0]["edge_mm"],m["bosses"][1]["edge_mm"]],
                        "routes":m["routes"],"clearance":m["clearance"],"spacing_mm":m["spacing_mm"],
                        "instruction":"Brazing position only. Do not drill the tube."
                    })).collect();
                    if !pairs.is_empty() {
                        report["trunnions"] = json!(pairs);
                    }
                }
                report["drilling_csv"] = json!(bb_shell::drill_csv(&spec.name, &rows));
                report["drilling"] = json!({ "holes": rows });
                return Ok(report);
            }
            let joint = member(p, "joint")?
                .as_str()
                .ok_or_else(|| CoreError::validation("Expected a joint identifier"))?;
            let diameters = p
                .get("head_diameters_mm")
                .map(|value| {
                    serde_json::from_value(value.clone())
                        .map_err(|_| CoreError::validation("Expected two head diameters in mm"))
                })
                .transpose()?;

            let machine = object_member(p, "machine")?;
            let mut profile = machine.clone();
            let drill = profile.as_object_mut().unwrap().remove("drill");
            if drill.is_some() && p.get("end_joint").is_none() {
                return Err(CoreError::validation(
                    "Per la foratura scegli entrambe le estremità del tubo.",
                ));
            }
            if let Some(value) = p.get("end_joint") {
                let end = value
                    .as_str()
                    .ok_or_else(|| CoreError::validation("Expected a second joint identifier"))?;
                if diameters.is_some() && ![joint, end].iter().any(|id| id.ends_with("_head")) {
                    return Err(CoreError::validation(
                        "Head diameters apply only to head joints",
                    ));
                }
                let frame = geometry::solve(&spec, resources)?;
                let study = |id: &str| {
                    miters::study_resolved(
                        &spec,
                        &frame,
                        id,
                        if id.ends_with("_head") {
                            diameters
                        } else {
                            None
                        },
                        false,
                        Default::default(),
                        false,
                    )
                };
                let mut pair = miter_cnc::postprocess_pair(&study(joint)?, &study(end)?, &profile)?;
                if let Some(settings) = drill {
                    let tube = pair["programs"][0]["source"]["role"].as_str().unwrap();
                    let mounts = assembly::cnc_mounts(document, &frame, &spec, tube)?;
                    pair["drill"] = cnc_drill::postprocess(&pair, &mounts, &settings)?;
                }
                return Ok(pair);
            }
            let frame = geometry::solve(&spec, resources)?;
            let study = miters::study_resolved(
                &spec,
                &frame,
                joint,
                diameters,
                false,
                Default::default(),
                false,
            )?;
            miter_cnc::postprocess(&study, machine)
        }
        "assembly.solve" => {
            let mut solved = assembly::solve(object_member(p, "document")?, resources)?;
            if ground_space(p)? {
                let pose = ground::GroundPose::for_geometry(&solved["geometry"]);
                pose.components(&mut solved);
                solved["geometry"] = pose.geometry(solved["geometry"].take());
            }
            Ok(solved)
        }
        "project.fit" | "project.fit.apply" => fit::study(
            object_member(p, "document")?,
            p,
            operation == "project.fit.apply",
            resources,
        ),
        "project.uci" => uci::check(
            object_member(p, "document")?,
            p.get("profile"),
            p.get("measurements"),
            resources,
        ),
        "project.rider" => {
            let include_frames = p
                .get("include_frames")
                .map(|value| {
                    value.as_bool().ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            "/payload/include_frames",
                            "Indica se includere le pose del giro.",
                        )
                    })
                })
                .transpose()?
                .unwrap_or(false);
            rider::study(
                object_member(p, "document")?,
                p.get("configuration"),
                p.get("phase_deg"),
                include_frames.then_some(rider::CYCLE_SAMPLES),
                resources,
            )
        }
        "assembly.rider" => {
            let configuration = p.get("configuration").ok_or_else(|| {
                CoreError::new(
                    "validation_error",
                    "/payload/configuration",
                    "Serve una configurazione o null per rimuoverla.",
                )
            })?;
            assembly::save_rider(object_member(p, "document")?, configuration)
        }
        "project.crank_sweep" => {
            let minimum = match p.get("min_clearance_mm") {
                None => projects::minivelo_clearance_mm(),
                Some(value) => value
                    .as_f64()
                    .filter(|v| (0. ..=200.).contains(v))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            "/payload/min_clearance_mm",
                            "min_clearance_mm must be between 0 and 200",
                        )
                    })?,
            };
            crank_sweep::check(object_member(p, "document")?, minimum, resources)
        }
        "project.lean" => {
            let choice = |key: &str, default: &'static str, allowed: &[&str]| match p.get(key) {
                None => Ok(default),
                Some(value) => value
                    .as_str()
                    .filter(|v| allowed.contains(v))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            format!("/payload/{key}"),
                            format!("{key} must be {}", allowed.join(" or ")),
                        )
                    }),
            };
            let side = choice("side", "right", &["left", "right"])?;
            let phase = choice("phase", "lowest", &["lowest", "current"])?;
            let angle = match p.get("angle_deg") {
                None => 0.,
                Some(value) => value
                    .as_f64()
                    .filter(|v| (0. ..=lean::LIMIT_DEG).contains(v))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            "/payload/angle_deg",
                            "angle_deg must be between 0 and 80",
                        )
                        .range("angle_deg", 0., lean::LIMIT_DEG, true)
                        .unit("deg")
                    })?,
            };
            let document = assembly::promote_document(object_member(p, "document")?)?;
            lean::analyze(&assembly::solve(&document, resources)?, side, angle, phase)
        }
        "project.fork_steering_envelope" => {
            let number = |key: &'static str, min: f64, max: f64, default: f64| match p.get(key) {
                None => Ok(default),
                Some(value) => value
                    .as_f64()
                    .filter(|v| (min..=max).contains(v))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            format!("/payload/{key}"),
                            format!("{key} must be between {min} and {max}"),
                        )
                        .range(key, min, max, true)
                        .unit(study_unit(key))
                    }),
            };
            let from = number("from_deg", -110., 110., -30.)?;
            let to = number("to_deg", -110., 110., 30.)?;
            if from >= to {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload",
                    "from_deg must be less than to_deg",
                )
                .limit("below", "from_deg", to)
                .against("to_deg")
                .unit("deg"));
            }
            fork_travel::steering_domain(
                &solve_steering_document(object_member(p, "document")?, resources)?,
                number("max_step_mm", 2.5, 25., 10.)?,
                number("tolerance_mm", 0.2, 5., 1.)?,
                from,
                to,
                number("max_step_deg", 5., 35., 15.)?,
            )
        }
        "project.fork_travel" => {
            let number = |key: &'static str, min: f64, max: f64, default: f64| match p.get(key) {
                None => Ok(default),
                Some(value) => value
                    .as_f64()
                    .filter(|value| (min..=max).contains(value))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            format!("/payload/{key}"),
                            format!("{key} must be between {min} and {max}"),
                        )
                        .range(key, min, max, true)
                        .unit(study_unit(key))
                    }),
            };
            let step = number("max_step_mm", 2.5, 25., 5.)?;
            let tolerance = number("tolerance_mm", 0.2, 5., 1.)?;
            let angle = number("steering_angle_deg", -110., 110., 0.)?;
            fork_travel::analyze(
                &solve_steering_document(object_member(p, "document")?, resources)?,
                step,
                tolerance,
                angle,
            )
        }
        "project.boss_access" => {
            let document = assembly::promote_document(object_member(p, "document")?)?;
            let configuration = object_member(p, "configuration")?;
            let head_diameters = if configuration["include_frame_tubes"] == true {
                let frame = assembly::effective_geometry(&document)?;
                let lower = frame["head_od"]
                    .as_f64()
                    .ok_or_else(|| CoreError::geometry("Missing head tube diameter"))?;
                Some([lower, frame["head_upper_od"].as_f64().unwrap_or(lower)])
            } else {
                None
            };
            let seat_diameter = if configuration["include_seat_tube"] == true {
                let frame = assembly::effective_geometry(&document)?;
                Some(
                    frame["seat_od"]
                        .as_f64()
                        .ok_or_else(|| CoreError::geometry("Missing seat tube diameter"))?,
                )
            } else {
                None
            };
            boss_access::analyze(
                &assembly::solve(&document, resources)?,
                configuration,
                &document["accessories"],
                head_diameters,
                seat_diameter,
            )
        }
        "project.cable_steering" => {
            let document = object_member(p, "document")?;
            let configuration = object_member(p, "configuration")?;
            let solved = solve_steering_document(document, resources)?;
            cables::steering_sweep(document, &solved, configuration)
        }
        "project.steering" => {
            let mounted = p.get("analysis").is_some_and(|v| v == "mounted");
            let front = match p.get("analysis") {
                None => false,
                Some(v) if v == "toe" || v == "mounted" => false,
                Some(v) if v == "front" => true,
                _ => {
                    return Err(CoreError::new(
                        "validation_error",
                        "/payload/analysis",
                        "Analysis must be toe, front or mounted",
                    ))
                }
            };
            let limit = if front { 110. } else { 70. };
            let number = |key: &'static str, min: f64, max: f64| {
                p[key]
                    .as_f64()
                    .filter(|value| (min..=max).contains(value))
                    .ok_or_else(|| {
                        CoreError::new(
                            "validation_error",
                            format!("/payload/{key}"),
                            format!("{key} must be between {min} and {max}"),
                        )
                        .range(key, min, max, true)
                        .unit(study_unit(key))
                    })
            };
            let angle = if p.get("angle_deg").is_some() {
                number("angle_deg", -limit, limit)?
            } else {
                0.
            };
            let tolerance = if p.get("tolerance_mm").is_some() {
                number("tolerance_mm", 0.2, 5.)?
            } else {
                1.
            };
            let step = if p["step_deg"].is_null() {
                None
            } else {
                Some(number("step_deg", 1., 35.)?)
            };
            if !mounted && p.get("mounted_clearance").is_some() {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload/mounted_clearance",
                    "Mounted clearance inputs require mounted analysis",
                ));
            }
            let document = object_member(p, "document")?;
            let solved = solve_steering_document(document, resources)?;
            if mounted {
                let frame = assembly::effective_geometry(&assembly::promote_document(document)?)?;
                let lower = frame["head_od"]
                    .as_f64()
                    .ok_or_else(|| CoreError::geometry("Missing head tube diameter"))?;
                let upper = frame["head_upper_od"].as_f64().unwrap_or(lower);
                steering::mounted::analyze(
                    &solved,
                    document,
                    angle,
                    step,
                    tolerance,
                    &p["mounted_clearance"],
                    [lower, upper],
                )
            } else {
                steering::analyze(&solved, angle, step, tolerance, front)
            }
        }

        "project.rear_triangle" => {
            let document = object_member(p, "document")?;
            let geometry = if document.get("assembly_version").is_some() {
                assembly::effective_geometry(document)?
            } else {
                documents::load_document(document)?["geometry"].clone()
            };
            let spec = models::frame_spec(&geometry)?;
            let configuration = match p.get("configuration") {
                None | Some(Value::Null) => json!(rear_triangle::defaults(&spec)?),
                Some(v) if v.is_object() => v.clone(),
                _ => {
                    return Err(CoreError::new(
                        "validation_error",
                        "/payload/configuration",
                        "Expected object or null",
                    ))
                }
            };
            Ok(
                json!({"document":assembly::apply_geometry(document,&json!({"changes":{"rear_triangle":configuration}}),resources)?}),
            )
        }
        "project.geometry" => {
            for name in ["changes", "values", "constraints"] {
                if let Some(v) = p.get(name) {
                    if !v.is_null() && !v.is_object() {
                        return Err(CoreError::new(
                            "validation_error",
                            format!("/payload/{name}"),
                            "Expected object or null",
                        ));
                    }
                }
            }
            for name in [
                "wheel_changes",
                "front_end_changes",
                "seating_changes",
                "drivetrain_changes",
                "brake_changes",
                "mass_properties_changes",
            ] {
                if p.get(name).is_some() {
                    object_member(p, name)?;
                }
            }
            if let Some(v) = p.get("mode") {
                if !v.is_null() && !v.is_string() {
                    return Err(CoreError::new(
                        "validation_error",
                        "/payload/mode",
                        "Expected string or null",
                    ));
                }
            }
            let original = object_member(p, "document")?;
            let updated = assembly::apply_geometry(original, p, resources)?;
            let mut out = json!({"document": updated});
            if p.get("member_materials").is_some_and(|v| !v.is_null()) {
                let diags = joining::newly_exposed(original, &out["document"], resources);
                if !diags.is_empty() {
                    out["joining_diagnostics"] = json!(diags);
                }
            }
            Ok(out)
        }
        "project.frame_bag_template" => {
            cargo::frame_bag_template(object_member(p, "document")?, resources)
        }
        "assembly.cargo" => Ok(
            json!({"document":assembly::set_cargo(object_member(p,"document")?, member(p,"changes")?, resources)?}),
        ),
        "assembly.cables" => {
            let changes = member(p, "changes")?;
            Ok(
                json!({"document":assembly::set_cables(object_member(p,"document")?, changes, resources)?}),
            )
        }
        "assembly.rack" => {
            let changes = p
                .get("changes")
                .filter(|v| v.is_null() || v.is_object())
                .ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/payload/changes",
                        "Expected rack changes or null",
                    )
                })?;
            Ok(
                json!({"document":assembly::set_rack(object_member(p,"document")?, changes, resources)?}),
            )
        }
        "assembly.pump" => {
            let changes = p
                .get("changes")
                .filter(|v| v.is_null() || v.is_object())
                .ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/payload/changes",
                        "Expected pump changes or null",
                    )
                })?;
            Ok(
                json!({"document":assembly::set_pump(object_member(p,"document")?, changes, resources)?}),
            )
        }
        "assembly.fenders" => Ok(
            json!({"document":assembly::set_fenders(object_member(p,"document")?,
                object_member(p,"changes")?, resources)?}),
        ),
        "assembly.accessories" => {
            let mounts = p.get("mounts").and_then(Value::as_array).ok_or_else(|| {
                CoreError::new(
                    "validation_error",
                    "/payload/mounts",
                    "Expected a list of mounts",
                )
            })?;
            Ok(
                json!({"document":assembly::set_accessories(object_member(p,"document")?, mounts, resources)?}),
            )
        }
        "assembly.front_end"
        | "assembly.seating"
        | "assembly.drivetrain"
        | "assembly.brakes"
        | "assembly.mass_properties" => {
            let changes = if p.get("changes").is_some() {
                object_member(p, "changes")?
            } else {
                &empty
            };
            let document = object_member(p, "document")?;
            let apply = match operation {
                "assembly.mass_properties" => assembly::add_mass_properties,
                "assembly.seating" => assembly::add_seating,
                "assembly.drivetrain" => assembly::add_drivetrain,
                "assembly.brakes" => assembly::add_brakes,
                _ => assembly::add_front_end,
            };
            Ok(json!({"document": apply(document, changes, resources)?}))
        }
        "drivetrain.picker" => drivetrain::drivetrain_catalog::picker(p, resources),
        "component.place" => interfaces::place(object_member(p, "request")?),
        "component.library" => Ok(component_library::library()),
        "component.validate" => {
            Ok(json!({"preset":component_library::validate(object_member(p,"preset")?,false)?}))
        }
        "component.validate_library" => {
            Ok(json!({"library":component_library::validate_library(object_member(p,"library")?)?}))
        }
        "component.inspect" => component_library::inspect(object_member(p, "document")?),
        "component.extract" | "component.apply" | "component.catalog_apply" => {
            let string = |field: &str| -> CoreResult<&str> {
                member(p, field)?.as_str().ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        format!("/payload/{field}"),
                        "Expected string",
                    )
                })
            };
            let document = object_member(p, "document")?;
            let slot = string("slot")?;
            if operation == "component.catalog_apply" {
                let result = component_catalog::apply(
                    document,
                    slot,
                    object_member(p, "snapshot")?,
                    &p["gear_rows"],
                    resources,
                )?;
                // A snapshot naming a pinned part needs that copy in this
                // project: refuse it here rather than return a project that
                // no longer opens. `part.apply` adds the copy itself.
                let presets = result["document"]["component_presets"]
                    .as_object()
                    .map(|m| m.clone().into_iter().collect())
                    .unwrap_or_default();
                parts::check_bindings(parts::parts_used(&result["document"]), &presets).map_err(
                    |e| CoreError::new("validation_error", "/payload/snapshot", e.message),
                )?;
                Ok(result)
            } else if operation == "component.apply" {
                component_library::apply(document, slot, object_member(p, "preset")?, resources)
            } else {
                let revision = match p.get("revision") {
                    None => 1,
                    Some(v) if v.as_i64().is_some_and(|n| n < 0) => {
                        return Err(CoreError::geometry("Invalid component version"))
                    }
                    Some(v) => v.as_u64().ok_or_else(|| {
                        CoreError::new("validation_error", "/payload/revision", "Expected integer")
                    })?,
                };
                Ok(
                    json!({"preset":component_library::extract(document,slot,string("id")?,string("name")?,revision)?}),
                )
            }
        }
        "part.validate" => {
            let profile = match p.get("profile") {
                None => parts::Profile::Local,
                Some(v) => v.as_str().and_then(parts::Profile::parse).ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/payload/profile",
                        "Expected draft, local or contribution",
                    )
                })?,
            };
            match (p.get("part"), p.get("bundle")) {
                (Some(part), None) => Ok(serde_json::to_value(parts::validate(part, profile))
                    .expect("serializable report")),
                (None, Some(bundle)) => Ok(parts::validate_bundle(bundle, profile)),
                _ => Err(CoreError::new(
                    "validation_error",
                    "/payload",
                    "Give either part or bundle",
                )),
            }
        }
        "part.kinds" => {
            let kind = match p.get("kind") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_str().ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/kind", "Expected string")
                })?),
            };
            parts::kinds_json(kind)
        }
        "part.apply" => {
            let slot = member(p, "slot")?.as_str().ok_or_else(|| {
                CoreError::new("validation_error", "/payload/slot", "Expected string")
            })?;
            let origin = match p.get("origin") {
                None => parts::Origin::User,
                Some(v) => v.as_str().and_then(parts::Origin::parse).ok_or_else(|| {
                    CoreError::new(
                        "validation_error",
                        "/payload/origin",
                        "Expected user or community",
                    )
                })?,
            };
            parts::apply(
                object_member(p, "document")?,
                slot,
                object_member(p, "part")?,
                origin,
                p,
                resources,
            )
        }
        "tube.cut" => {
            let code = member(p, "code")?.as_str().ok_or_else(|| {
                CoreError::new("validation_error", "/payload/code", "Expected string")
            })?;
            let length = member(p, "length")?.as_f64().ok_or_else(|| {
                CoreError::new("validation_error", "/payload/length", "Expected number")
            })?;
            let trim = p
                .get("trim_start")
                .unwrap_or(&Value::from(0))
                .as_f64()
                .ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/trim_start", "Expected number")
                })?;
            let reverse = p
                .get("reverse")
                .unwrap_or(&Value::Bool(false))
                .as_bool()
                .ok_or_else(|| {
                    CoreError::new("validation_error", "/payload/reverse", "Expected boolean")
                })?;
            catalog::cut(code, length, trim, reverse, resources)
        }
        _ => unreachable!(),
    }
}

fn validate_request(request: &Value) -> CoreResult<(&str, &Value)> {
    let fail = |path, message| CoreError::new("invalid_request", path, message);
    let r = request
        .as_object()
        .ok_or_else(|| fail("", "Expected object"))?;
    match r.get("contract_version") {
        Some(v) if v.is_u64() && v.as_u64() == Some(1) => (),
        Some(_) => {
            return Err(CoreError::new(
                "unsupported_version",
                "/contract_version",
                "Expected integer 1",
            ))
        }
        None => return Err(fail("/contract_version", "Field required")),
    }
    for key in r.keys() {
        if !["contract_version", "operation", "payload", "request_id"].contains(&key.as_str()) {
            return Err(fail(&format!("/{}", pointer(key)), "Unknown field"));
        }
    }
    if let Some(id) = r.get("request_id") {
        if !id.is_null() && !id.is_string() {
            return Err(fail("/request_id", "Expected string or null"));
        }
    }
    let operation = r
        .get("operation")
        .and_then(Value::as_str)
        .ok_or_else(|| fail("/operation", "Expected string"))?;
    let payload = r
        .get("payload")
        .filter(|v| v.is_object())
        .ok_or_else(|| fail("/payload", "Expected object"))?;
    Ok((operation, payload))
}

/// Run one immutable request. Resources are passed explicitly; no catalog I/O.
/// Prepare the common assembly geometry for one or more steering poses.
pub fn solve_steering_document(document: &Value, resources: &Resources) -> CoreResult<Value> {
    assembly::solve(&assembly::promote_document(document)?, resources)
}

/// Resolve one steering pose from an already solved assembly, at the default
/// clearance tolerance used by project.steering.
pub fn steering_pose(solved: &Value, angle_deg: f64, front: bool) -> CoreResult<Value> {
    let limit = if front { 110. } else { 70. };
    if !(-limit..=limit).contains(&angle_deg) {
        return Err(CoreError::new(
            "validation_error",
            "/payload/angle_deg",
            format!("angle_deg must be between -{limit} and {limit}"),
        )
        .range("angle_deg", -limit, limit, true)
        .unit("deg"));
    }
    steering::analyze(solved, angle_deg, None, 1., front)
}

/// What a study's refused input counts.
fn study_unit(key: &str) -> &'static str {
    match key {
        "from_deg" | "to_deg" | "max_step_deg" | "steering_angle_deg" | "angle_deg"
        | "step_deg" => "deg",
        _ => "mm",
    }
}

/// [`execute`] for a Rust caller: the result, or the error with its refusal data.
pub fn execute_typed(request: &Value, resources: &Resources) -> CoreResult<Value> {
    validate_request(request).and_then(|(op, p)| dispatch(op, p, resources))
}

pub fn execute(request: &Value, resources: &Resources) -> Value {
    let outcome = execute_typed(request, resources);
    response(
        request
            .get("request_id")
            .filter(|v| v.is_string())
            .cloned()
            .unwrap_or(Value::Null),
        outcome,
    )
}

/// Also handles malformed JSON and non-finite JSON literals without unwinding.
pub fn execute_json(input: &str, resources: &Resources) -> Value {
    execute_json_bytes(input.as_bytes(), resources)
}

/// Decode UTF-8 JSON bytes; malformed encoding is a recoverable request error.
pub fn execute_json_bytes(input: &[u8], resources: &Resources) -> Value {
    match serde_json::from_slice(input) {
        Ok(request) => execute(&request, resources),
        Err(error) => response(
            Value::Null,
            Err(CoreError::new("invalid_request", "", error.to_string())),
        ),
    }
}

pub fn engine_metadata() -> Value {
    json!({"contract_version":1,"engine":{"id":"rust-native","version":env!("CARGO_PKG_VERSION")},
        "generator_versions":{"geometry":"rust-0.4.0","tubes":"rust-0.1.0","wheels":"rust-0.1.0","front_end":"rust-0.2.0","seating":"rust-0.3.0","drivetrain":"rust-0.1.0","brakes":"rust-0.2.0","accessories":"rust-0.1.0","fenders":"rust-0.1.0","pump":"rust-0.1.0","rack":"rust-0.1.0","cables":"rust-0.1.0","cargo":"rust-0.2.0","mass_properties":"rust-0.1.0","component_library":"rust-0.1.0"},
        "host_adapter":{}})
}

fn response(request_id: Value, outcome: CoreResult<Value>) -> Value {
    let mut result = engine_metadata();
    result["request_id"] = request_id;
    result["ok"] = json!(outcome.is_ok());
    result["errors"] = json!([]);
    match outcome {
        Ok(value) => {
            result["result"] = value;
        }
        Err(error) => {
            result["errors"] = json!([error]);
        }
    }
    result
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn from_catalog_rejects_duplicate_component_id_and_unknown_unofficial_citation() {
        let base: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        assert!(Resources::from_catalog(&base).is_ok());

        let mut dup = base.clone();
        let drivetrain = dup["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["drivetrain"].is_object())
            .unwrap()
            .clone();
        dup["components"].as_array_mut().unwrap().push(drivetrain);
        assert!(Resources::from_catalog(&dup).is_err());

        let mut bad_citation = base;
        let row = bad_citation["components"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| {
                row["unofficial_values"]
                    .as_object()
                    .is_some_and(|map| !map.is_empty())
            })
            .unwrap();
        let (_, evidence) = row["unofficial_values"]
            .as_object_mut()
            .unwrap()
            .iter_mut()
            .next()
            .unwrap();
        evidence["citations"][0]["source_id"] = json!("missing-source");
        assert!(Resources::from_catalog(&bad_citation).is_err());
    }
}

#[cfg(test)]
mod member_materials_tests {
    use super::*;
    use serde_json::json;

    fn resources() -> Resources {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }

    fn call(operation: &str, payload: Value, resources: &Resources) -> Value {
        let response = execute(
            &json!({"contract_version": 1, "operation": operation, "payload": payload}),
            resources,
        );
        assert_eq!(response["ok"], true, "{operation}: {response}");
        response["result"].clone()
    }

    fn call_err(operation: &str, payload: Value, resources: &Resources) -> Value {
        let response = execute(
            &json!({"contract_version": 1, "operation": operation, "payload": payload}),
            resources,
        );
        assert_eq!(response["ok"], false, "{operation} should fail: {response}");
        response
    }

    /// Build a legacy special_frame document (long_john) for dispatch tests.
    /// Legacy Long John requires `front_offset_x_mm` in the configuration;
    /// without it, the apply route creates a material Long John instead.
    fn legacy_long_john(resources: &Resources) -> Value {
        let created = call("project.new", json!({"preset": "gravel"}), resources);
        let doc = created["document"].clone();
        let applied = call(
            "project.special_frame.apply",
            json!({
                "document": doc,
                "family": "long_john",
                "variant": "diamond",
                "configuration": {"front_offset_x_mm": 500.0}
            }),
            resources,
        );
        applied["document"].clone()
    }

    #[test]
    fn special_frame_map_only_edit_keeps_marker_unchanged() {
        let res = resources();
        let doc = legacy_long_john(&res);
        let marker_before = doc["special_frame"].clone();
        assert!(marker_before.is_object());

        // Map-only edit on a legacy special frame.
        let result = call(
            "project.geometry",
            json!({
                "document": doc,
                "member_materials": {"head_tube": "carbon", "steering_column": "steel"}
            }),
            &res,
        );
        let updated = &result["document"];
        assert_eq!(
            updated["geometry"]["member_materials"],
            json!({"head_tube": "carbon", "steering_column": "steel"})
        );
        assert_eq!(
            updated["special_frame"], marker_before,
            "marker must be unchanged"
        );
    }

    #[test]
    fn special_frame_seat_joint_inset_plus_map_keeps_marker() {
        let res = resources();
        let doc = legacy_long_john(&res);
        let marker_before = doc["special_frame"].clone();

        // The existing allowlist: seat_joint_inset alone, now also with a map.
        let result = call(
            "project.geometry",
            json!({
                "document": doc,
                "changes": {"seat_joint_inset": 35.0},
                "member_materials": {"head_tube": "aluminium"}
            }),
            &res,
        );
        let updated = &result["document"];
        assert_eq!(updated["geometry"]["seat_joint_inset"], json!(35.0));
        assert_eq!(
            updated["geometry"]["member_materials"],
            json!({"head_tube": "aluminium"})
        );
        assert_eq!(updated["special_frame"], marker_before);
    }

    #[test]
    fn special_frame_other_geometry_field_plus_map_is_refused() {
        let res = resources();
        let doc = legacy_long_john(&res);

        // A geometry field outside the allowlist is still refused, even with a map.
        call_err(
            "project.geometry",
            json!({
                "document": doc,
                "changes": {"reach": 500.0},
                "member_materials": {"head_tube": "carbon"}
            }),
            &res,
        );
    }

    #[test]
    fn special_frame_apply_without_change_type_retains_materials() {
        let res = resources();
        // A material Long John (no front_offset_x_mm) has a steering-column tube.
        let cargo = call(
            "project.special_frame.apply",
            json!({"document": road(&res), "family": "long_john", "variant": "diamond"}),
            &res,
        );
        let chosen = with_map(
            "project.geometry",
            json!({"document": cargo["document"]}),
            json!({"head_tube": "carbon", "steering_column": "steel"}),
            &res,
        );

        // Regenerating it without change_type keeps both choices.
        let result = call(
            "project.special_frame.apply",
            json!({"document": chosen, "family": "long_john", "variant": "diamond"}),
            &res,
        );
        let updated = &result["document"];
        assert_eq!(
            updated["geometry"]["member_materials"],
            json!({"head_tube": "carbon", "steering_column": "steel"})
        );

        // Apply wheel_deck without change_type: steering_column must be dropped.
        let result2 = call(
            "project.special_frame.apply",
            json!({"document": updated.clone(), "family": "wheel_deck", "variant": "diamond"}),
            &res,
        );
        let updated2 = &result2["document"];
        assert_eq!(
            updated2["geometry"]["member_materials"],
            json!({"head_tube": "carbon"}),
            "wheel_deck drops steering_column only"
        );
    }

    #[test]
    fn rear_triangle_bridge_removal_drops_material_and_readd_starts_unset() {
        let res = resources();

        // Create a road document and build a rear_triangle configuration
        // with a chain_bridge (pattern from assembly.rs mounted_slider).
        let created = call("project.new", json!({"preset": "road"}), &res);
        let doc = created["document"].clone();
        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        let mut rear_with_bridge = json!(crate::rear_triangle::defaults(&spec).unwrap());
        rear_with_bridge["bridges"] = json!({"chain_bridge": {
            "axle_to_center_xz_mm": 290.0, "diameter_mm": 14.0, "wall_mm": 1.0
        }});
        let rear_no_bridge = json!(crate::rear_triangle::defaults(&spec).unwrap());

        // Apply the rear_triangle with the bridge via the public operation.
        let with_bridge = call(
            "project.rear_triangle",
            json!({"document": doc, "configuration": rear_with_bridge}),
            &res,
        )["document"]
            .clone();
        assert!(
            with_bridge["geometry"]["rear_triangle"]["bridges"]["chain_bridge"].is_object(),
            "bridge must be present"
        );

        // Set materials via a map-only edit.
        let with_materials = call(
            "project.geometry",
            json!({
                "document": with_bridge,
                "member_materials": {
                    "head_tube": "steel",
                    "chain_left": "aluminium",
                    "chain_bridge": "carbon"
                }
            }),
            &res,
        )["document"]
            .clone();
        let map = with_materials["geometry"]["member_materials"]
            .as_object()
            .unwrap();
        assert_eq!(map.get("chain_bridge").unwrap(), &json!("carbon"));

        // Remove the bridge: rear_triangle without bridges.
        let without_bridge = call(
            "project.rear_triangle",
            json!({"document": with_materials, "configuration": rear_no_bridge}),
            &res,
        )["document"]
            .clone();
        let map2 = without_bridge["geometry"]["member_materials"]
            .as_object()
            .unwrap();
        assert!(
            map2.get("chain_bridge").is_none(),
            "removed bridge drops its material"
        );
        assert_eq!(map2.get("head_tube").unwrap(), &json!("steel"));
        assert_eq!(map2.get("chain_left").unwrap(), &json!("aluminium"));

        // Add the bridge back: it starts unset.
        let readded = call(
            "project.rear_triangle",
            json!({"document": without_bridge, "configuration": rear_with_bridge}),
            &res,
        )["document"]
            .clone();
        assert!(
            readded["geometry"]["rear_triangle"]["bridges"]["chain_bridge"].is_object(),
            "bridge must be back"
        );
        let map3 = readded["geometry"]["member_materials"].as_object().unwrap();
        assert!(
            map3.get("chain_bridge").is_none(),
            "re-added bridge starts unset"
        );
        assert_eq!(map3.get("head_tube").unwrap(), &json!("steel"));
        assert_eq!(map3.get("chain_left").unwrap(), &json!("aluminium"));
    }

    fn with_map(operation: &str, mut payload: Value, map: Value, res: &Resources) -> Value {
        payload["document"]["geometry"]["member_materials"] = map;
        call(operation, payload, res)["document"].clone()
    }

    fn road(resources: &Resources) -> Value {
        call("project.new", json!({"preset": "road"}), resources)["document"].clone()
    }

    /// A Long-tail with a brace station, a wall and a rear stay changed by hand.
    fn hand_edited_longtail(res: &Resources, wall: f64) -> Value {
        let mut doc = call("project.longtail.apply", json!({}), res)["document"].clone();
        for tube in doc["geometry"]["topology"]["extra_tubes"]
            .as_array_mut()
            .unwrap()
        {
            match tube["id"].as_str().unwrap() {
                "longtail-brace-drive" => tube["start"]["fraction"] = json!(0.7),
                "longtail-rail-left" => tube["wall_mm"] = json!(wall),
                _ => {}
            }
        }
        doc["geometry"]["rear_triangle"]["stays"]["chain_drive"]["diameter_mm"] = json!(22.0);
        doc
    }

    #[test]
    fn longtail_apply_keeps_the_hand_edits_of_a_longtail_frame() {
        let res = resources();
        let doc = hand_edited_longtail(&res, 1.4);
        let next = call(
            "project.longtail.apply",
            json!({"document": doc, "configuration": {"deck_width_mm": 165.0}}),
            &res,
        )["document"]
            .clone();
        assert_eq!(next["geometry"]["longtail"]["deck_width_mm"], 165.0);
        assert_eq!(
            next["geometry"]["rear_triangle"],
            doc["geometry"]["rear_triangle"]
        );
        for id in ["longtail-brace-drive", "longtail-rail-left"] {
            let tube = |d: &Value| {
                let list = d["geometry"]["topology"]["extra_tubes"].as_array().unwrap();
                list.iter().find(|t| t["id"] == id).unwrap().clone()
            };
            assert_eq!(tube(&next), tube(&doc), "{id}");
        }
    }

    #[test]
    fn longtail_apply_refuses_a_kept_wall_the_new_deck_cannot_hold() {
        let res = resources();
        let doc = hand_edited_longtail(&res, 4.0);
        call_err(
            "project.longtail.apply",
            json!({"document": doc, "configuration": {"deck_thickness_mm": 7.0}}),
            &res,
        );
    }

    #[test]
    fn longtail_apply_keeps_a_hand_made_member_with_the_longtail_prefix() {
        let res = resources();
        let mut doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let brace = json!({"id": "longtail-bench-brace", "diameter_mm": 19.0, "wall_mm": 1.0,
            "start": {"tube": "seat_tube", "fraction": 0.48},
            "end": {"tube": "down_tube", "fraction": 0.72}});
        doc["geometry"]["topology"]["extra_tubes"]
            .as_array_mut()
            .unwrap()
            .push(brace);
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        let next = call(
            "project.longtail.apply",
            json!({"document": doc, "configuration": {"deck_width_mm": 165.0}}),
            &res,
        )["document"]
            .clone();
        let tubes = |d: &Value| {
            d["geometry"]["topology"]["extra_tubes"]
                .as_array()
                .unwrap()
                .clone()
        };
        let ids = |d: &Value| tubes(d).iter().map(|t| t["id"].clone()).collect::<Vec<_>>();
        assert_eq!(ids(&next), ids(&doc), "members and their order");
        assert_eq!(tubes(&next).last(), tubes(&doc).last());
    }

    #[test]
    fn longtail_apply_leaves_a_hand_made_end_above_the_collar_station() {
        let res = resources();
        let mut doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let brace = json!({"id": "bench-brace", "diameter_mm": 19.0, "wall_mm": 1.0,
            "start": {"tube": "down_tube", "fraction": 0.72},
            "end": {"tube": "seat_tube", "fraction": 0.99}});
        doc["geometry"]["topology"]["extra_tubes"]
            .as_array_mut()
            .unwrap()
            .push(brace);
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        let next = call(
            "project.longtail.apply",
            json!({"document": doc, "configuration": {"deck_width_mm": 165.0}}),
            &res,
        )["document"]
            .clone();
        let last = |d: &Value| {
            let list = d["geometry"]["topology"]["extra_tubes"].as_array().unwrap();
            list.last().unwrap().clone()
        };
        assert_eq!(last(&next), last(&doc));
    }

    #[test]
    fn a_resent_seat_tube_length_leaves_a_hand_made_end_where_it_is() {
        let res = resources();
        let mut doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let brace = json!({"id": "bench-brace", "diameter_mm": 19.0, "wall_mm": 1.0,
            "start": {"tube": "down_tube", "fraction": 0.72},
            "end": {"tube": "seat_tube", "fraction": 0.99}});
        doc["geometry"]["topology"]["extra_tubes"]
            .as_array_mut()
            .unwrap()
            .push(brace);
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        let length = doc["geometry"]["seat_length"].as_f64().unwrap();
        let inset = doc["geometry"]["seat_joint_inset"].as_f64().unwrap();
        let end = |changes: Value| {
            let next = call(
                "project.geometry",
                json!({"document": doc, "changes": changes}),
                &res,
            )["document"]
                .clone();
            let list = next["geometry"]["topology"]["extra_tubes"]
                .as_array()
                .unwrap();
            list.last().unwrap()["end"]["fraction"].as_f64().unwrap()
        };
        // A size run sends the length it keeps, with the numbers it changes.
        assert_eq!(end(json!({"seat_length": length, "reach": 482.0})), 0.99);
        assert_eq!(end(json!({"seat_joint_inset": inset})), 0.99);
        let shorter = length - 30.0;
        assert_eq!(end(json!({"seat_length": shorter})), 1.0 - inset / shorter);
    }

    #[test]
    fn longtail_apply_keeps_the_rules_of_a_driven_frame() {
        let res = resources();
        let doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        for (constraint, mode, field, said) in [
            ("mode", "handlebar_xy", "reach", "require a mounted cockpit"),
            ("mode", "hand_polar", "stack", "require a mounted cockpit"),
            (
                "mode",
                "handlebar_distances",
                "reach",
                "mounted cockpit and saddle",
            ),
            (
                "rear_mode",
                "rear_wheel_gap",
                "chainstay",
                "Chainstay is derived",
            ),
        ] {
            let mut driven = doc.clone();
            driven["constraints"][constraint] = json!(mode);
            let driven =
                call("document.normalize", json!({"document": driven}), &res)["document"].clone();
            let next = driven["geometry"][field].as_f64().unwrap() - 5.0;
            let error = call_err(
                "project.longtail.apply",
                json!({"document": driven, "geometry": {field: next}}),
                &res,
            );
            let message = error["errors"][0]["message"].as_str().unwrap();
            assert!(message.contains(said), "{mode}: {message}");
            // The deck alone is no edit of the frame's numbers.
            call(
                "project.longtail.apply",
                json!({"document": driven, "configuration": {"deck_width_mm": 165.0}}),
                &res,
            );
        }
    }

    #[test]
    fn longtail_apply_judges_a_strut_on_the_new_deck() {
        let res = resources();
        let mut doc: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-wizard-project.json"
        ))
        .unwrap();
        // About 30 mm long on the 150 mm deck with the old axle, 50 mm on the 250 mm one.
        let topology = &mut doc["geometry"]["topology"];
        topology["joints"].as_array_mut().unwrap().push(
            json!({"id": "mine-end", "reference": "bb", "position_mm": [-103.36, 75.0, 329.5]}),
        );
        topology["extra_tubes"].as_array_mut().unwrap().push(
            json!({"id": "mine", "start": {"tube": "joint:longtail-front-left", "fraction": 0.0},
                "end": {"tube": "joint:mine-end", "fraction": 0.0}, "diameter_mm": 16.0, "wall_mm": 1.0}),
        );
        call(
            "project.longtail.apply",
            json!({"document": doc, "geometry": {"chainstay": 620.0},
                "configuration": {"deck_width_mm": 250.0}}),
            &res,
        );
    }

    #[test]
    fn longtail_apply_keeps_what_the_frame_edit_says_of_a_number() {
        let res = resources();
        let doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let reach = doc["geometry"]["reach"].as_f64().unwrap();
        // A change too small to count is not one, as in the frame edit.
        let next = call(
            "project.longtail.apply",
            json!({"document": doc, "geometry": {"reach": reach + 5e-10}}),
            &res,
        )["document"]
            .clone();
        assert_eq!(next["geometry"]["reach"].as_f64(), Some(reach));
        // A value the frame derives comes with its evidence.
        let mut driven = doc.clone();
        driven["constraints"]["rear_mode"] = json!("rear_axle_seat_horizontal");
        let driven =
            call("document.normalize", json!({"document": driven}), &res)["document"].clone();
        let next = call(
            "project.longtail.apply",
            json!({"document": driven, "geometry": {"bb_drop": 50.0}}),
            &res,
        )["document"]
            .clone();
        assert_ne!(
            next["geometry"]["chainstay"],
            driven["geometry"]["chainstay"]
        );
        assert_eq!(
            next["evidence"]["chainstay"]["note"],
            "Updated by geometry transaction."
        );
    }

    #[test]
    fn a_resent_seat_joint_inset_leaves_a_hosted_stay_where_it_is() {
        let res = resources();
        let mut doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let stay = |d: &Value| {
            d["geometry"]["rear_triangle"]["stays"]["seat_left"]["start_host"]["fraction"]
                .as_f64()
                .unwrap()
        };
        doc["geometry"]["rear_triangle"]["stays"]["seat_left"]["start_host"]["fraction"] =
            json!(0.99);
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        let inset = doc["geometry"]["seat_joint_inset"].as_f64().unwrap();
        let next = call(
            "project.geometry",
            json!({"document": doc, "changes": {"seat_joint_inset": inset}}),
            &res,
        )["document"]
            .clone();
        assert_eq!(stay(&next), 0.99);
    }

    #[test]
    fn longtail_apply_refuses_a_kept_member_the_new_deck_leaves_no_length() {
        let res = resources();
        let mut doc = call("project.longtail.apply", json!({}), &res)["document"].clone();
        let topology = &mut doc["geometry"]["topology"];
        // A joint where the deck's back left corner will be at 750 mm long.
        let corner = topology["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["id"] == "longtail-back-left")
            .unwrap()["position_mm"]
            .clone();
        let at = json!([corner[0].as_f64().unwrap() + 50.0, corner[1], corner[2]]);
        topology["joints"].as_array_mut().unwrap().push(
            json!({"id": "longtail-bench-stop", "reference": "rear_axle", "position_mm": at}),
        );
        topology["extra_tubes"].as_array_mut().unwrap().push(
            json!({"id": "longtail-bench-strut", "diameter_mm": 12.0, "wall_mm": 1.0,
            "start": {"tube": "joint:longtail-bench-stop", "fraction": 0.0},
            "end": {"tube": "joint:longtail-back-left", "fraction": 0.0}}),
        );
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        call_err(
            "project.longtail.apply",
            json!({"document": doc, "configuration": {"deck_length_mm": 750.0}}),
            &res,
        );
    }

    #[test]
    fn long_john_apply_without_a_full_configuration_keeps_the_frame() {
        let res = resources();
        let configuration: Value = serde_json::from_str(include_str!(
            "../../../examples/bakfiets-long-john-study.json"
        ))
        .unwrap();
        let mut doc = call(
            "project.special_frame.apply",
            json!({"family": "long_john", "variant": "diamond", "configuration": configuration}),
            &res,
        )["document"]
            .clone();
        let geometry = doc["geometry"].as_object_mut().unwrap();
        geometry.insert("head_od".into(), json!(56.0));
        crate::longtail_project::material_rear(geometry);
        for stay in geometry["rear_triangle"]["stays"]
            .as_object_mut()
            .unwrap()
            .values_mut()
        {
            stay.as_object_mut().unwrap().remove("start_host");
        }
        geometry["rear_triangle"]["stays"]["chain_drive"]["diameter_mm"] = json!(22.0);
        let doc = call("document.normalize", json!({"document": doc}), &res)["document"].clone();
        let request = |extra: Value| {
            let mut p = json!({"document": doc, "family": "long_john", "variant": "diamond"});
            p.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            call("project.special_frame.apply", p, &res)["document"].clone()
        };
        for extra in [json!({}), json!({"configuration": null})] {
            let next = request(extra);
            assert_eq!(next["geometry"], doc["geometry"]);
            assert_eq!(next["special_frame"], doc["special_frame"]);
        }
        let next = request(json!({"configuration": {"bucket_length_mm": 700.0}}));
        assert_eq!(next["geometry"], doc["geometry"]);
        assert_eq!(
            next["special_frame"]["configuration"]["bucket_length_mm"],
            700.0
        );
        // The material route is asked for with one of its own dimensions.
        let material = request(json!({"configuration": {"deck_length_mm": 750.0}}));
        assert!(material["special_frame"].is_null());
        assert_eq!(material["geometry"]["front_cargo"]["family"], "long_john");
    }

    /// An omitted variant is the loaded frame's, so hand edits stay; a material
    /// dimension or another variant still builds the frame anew.
    #[test]
    fn special_frame_apply_without_a_variant_keeps_a_marked_frame() {
        let res = resources();
        for (family, fixture, key, value) in [
            (
                "tandem",
                include_str!("../../../examples/tandem-two-station-study.json"),
                "boom_x_mm",
                745.0,
            ),
            (
                "long_john",
                include_str!("../../../examples/bakfiets-long-john-study.json"),
                "bucket_length_mm",
                700.0,
            ),
        ] {
            let configuration: Value = serde_json::from_str(fixture).unwrap();
            let mut doc = call(
                "project.special_frame.apply",
                json!({"family": family, "variant": "mixte", "configuration": configuration}),
                &res,
            )["document"]
                .clone();
            assert_eq!(doc["special_frame"]["variant"], "mixte", "{family}");
            doc["geometry"]["head_od"] = json!(56.0);
            doc["geometry"]["down_tube"]["trim_start"] = json!(9.0);
            let doc =
                call("document.normalize", json!({"document": doc}), &res)["document"].clone();
            let request = |extra: &Value| {
                let mut p = json!({"document": doc, "family": family});
                p.as_object_mut()
                    .unwrap()
                    .extend(extra.as_object().unwrap().clone());
                call("project.special_frame.apply", p, &res)["document"].clone()
            };
            for configuration in [
                json!({}),
                json!({"configuration": null}),
                json!({"configuration": {key: value}}),
            ] {
                for variant in [
                    json!({}),
                    json!({"variant": null}),
                    json!({"variant": "mixte"}),
                ] {
                    let mut extra = configuration.clone();
                    extra
                        .as_object_mut()
                        .unwrap()
                        .extend(variant.as_object().unwrap().clone());
                    let next = request(&extra);
                    assert_eq!(next["geometry"], doc["geometry"], "{family} {extra}");
                    assert_eq!(
                        next["special_frame"]["variant"], "mixte",
                        "{family} {extra}"
                    );
                }
            }
            let other = request(&json!({"variant": "step-through"}));
            // Without a configuration a long john is rebuilt on the material deck, unmarked.
            let built = if other["special_frame"].is_null() {
                &other["geometry"]["front_cargo"]
            } else {
                &other["special_frame"]
            };
            assert_eq!(built["variant"], "step-through", "{family}");
            assert_ne!(other["geometry"]["head_od"], 56.0, "{family}");
            if family == "long_john" {
                let material = request(&json!({"configuration": {"deck_length_mm": 750.0}}));
                assert_eq!(material["geometry"]["front_cargo"]["variant"], "mixte");
            }
        }
    }

    #[test]
    fn special_frame_apply_on_its_own_frame_changes_only_what_is_given() {
        let res = resources();
        for (family, fixture, key, value) in [
            (
                "tandem",
                include_str!("../../../examples/tandem-two-station-study.json"),
                "boom_x_mm",
                745.0,
            ),
            (
                "long_john",
                include_str!("../../../examples/bakfiets-long-john-study.json"),
                "bucket_length_mm",
                700.0,
            ),
        ] {
            let mut configuration: Value = serde_json::from_str(fixture).unwrap();
            let mut doc = call(
                "project.special_frame.apply",
                json!({"family": family, "variant": "diamond", "configuration": configuration}),
                &res,
            )["document"]
                .clone();
            doc["geometry"]["down_tube"]["trim_start"] = json!(9.0);
            // A Tandem cannot hold a custom rear triangle: its study then has no member graph.
            if family == "long_john" {
                let geometry = doc["geometry"].as_object_mut().unwrap();
                crate::longtail_project::material_rear(geometry);
                for stay in geometry["rear_triangle"]["stays"]
                    .as_object_mut()
                    .unwrap()
                    .values_mut()
                {
                    stay.as_object_mut().unwrap().remove("start_host");
                }
                geometry["rear_triangle"]["stays"]["chain_drive"]["diameter_mm"] = json!(22.0);
            }
            let doc =
                call("document.normalize", json!({"document": doc}), &res)["document"].clone();
            configuration[key] = json!(value);
            let request = |doc: &Value| {
                json!({"document": doc, "family": family, "variant": "diamond",
                       "name": doc["geometry"]["name"], "configuration": configuration,
                       "geometry": {"reach": doc["geometry"]["reach"]}})
            };
            let next = call("project.special_frame.apply", request(&doc), &res)["document"].clone();
            assert_eq!(next["geometry"], doc["geometry"], "{family}");
            assert_eq!(
                next["special_frame"]["configuration"][key], value,
                "{family}"
            );

            // A tube the variant does not have cannot be resolved: refused, not dropped.
            let mut extra = doc.clone();
            extra["geometry"]["topology"] = json!({"omit_top_tube": true});
            call_err("project.special_frame.apply", request(&extra), &res);
        }
    }

    fn frame_and_stays() -> Value {
        json!({"head_tube": "steel", "chain_left": "carbon", "chain_drive": "titanium",
               "seat_left": "aluminium", "seat_drive": "steel"})
    }

    /// Every saved project in a JSON value: a frame, the frame of an assembly,
    /// or a bare specification.
    fn projects_in(value: &Value, found: &mut Vec<Value>) {
        if value["schema_version"].is_number() && value["geometry"].is_object()
            || value["reach"].is_number() && value["head_angle"].is_number()
        {
            found.push(value.clone());
        } else if let Some(object) = value.as_object() {
            object.values().for_each(|v| projects_in(v, found));
        }
    }

    #[test]
    fn retention_keeps_the_stays_of_every_example_frame() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        let mut checked = 0;
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            // Subdirectories and non-JSON files hold no project.
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let Ok(value) = serde_json::from_str(&text) else {
                continue;
            };
            let mut found = Vec::new();
            projects_in(&value, &mut found);
            for project in found {
                let project = documents::load_document(&project).unwrap();
                let spec = models::frame_spec(&project["geometry"]).unwrap();
                // The frame as resolved says which stays it has.
                let graph = crate::connectivity::report(&spec).unwrap();
                let mut source = project.clone();
                source["geometry"]["member_materials"] = frame_and_stays();
                let mut target = project.clone();
                models::retain_member_materials(&source, &mut target);
                for member in graph["members"].as_array().unwrap() {
                    let id = member["id"].as_str().unwrap();
                    if let Some(material) = source["geometry"]["member_materials"].get(id) {
                        assert_eq!(
                            &target["geometry"]["member_materials"][id],
                            material,
                            "{}: {id}",
                            path.display()
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked >= 150, "only {checked} members checked");
    }

    #[test]
    fn topology_edits_on_an_ordinary_frame_keep_the_stays() {
        let res = resources();
        let doc = road(&res);
        assert!(doc["geometry"].get("rear_triangle").is_none());
        let changed = with_map(
            "project.special_frame.apply",
            json!({"document": doc, "family": "ordinary", "variant": "step-through",
                   "change_type": true}),
            frame_and_stays(),
            &res,
        );
        assert_eq!(changed["geometry"]["member_materials"], frame_and_stays());
        let edited = with_map(
            "project.geometry",
            json!({"document": doc, "changes": {"topology": changed["geometry"]["topology"]}}),
            frame_and_stays(),
            &res,
        );
        assert_eq!(edited["geometry"]["member_materials"], frame_and_stays());
    }

    #[test]
    fn longtail_apply_drops_a_removed_bridge() {
        let res = resources();
        let doc: Value = serde_json::from_str(include_str!(
            "../../../examples/longtail-559-406-frame.json"
        ))
        .unwrap();
        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        let mut rear = json!(crate::rear_triangle::defaults(&spec).unwrap());
        rear["bridges"] = json!({"chain_bridge": {
            "axle_to_center_xz_mm": 290.0, "diameter_mm": 14.0, "wall_mm": 1.0
        }});
        let doc = call(
            "project.rear_triangle",
            json!({"document": doc, "configuration": rear}),
            &res,
        )["document"]
            .clone();
        let mut map = frame_and_stays();
        map["chain_bridge"] = json!("carbon");
        let applied = with_map(
            "project.longtail.apply",
            json!({"document": doc}),
            map,
            &res,
        );
        assert!(applied["geometry"]["rear_triangle"]
            .get("bridges")
            .is_none());
        assert_eq!(applied["geometry"]["member_materials"], frame_and_stays());
    }

    #[test]
    fn long_john_frame_type_changes_follow_the_steering_member() {
        let res = resources();
        let change = |doc: &Value, family: &str, variant: &str| {
            call(
                "project.special_frame.apply",
                json!({"document": doc, "family": family, "variant": variant,
                       "change_type": true}),
                &res,
            )["document"]
                .clone()
        };
        let long_john = with_map(
            "project.geometry",
            json!({"document": change(&road(&res), "long_john", "diamond")}),
            json!({"head_tube": "carbon", "steering_column": "steel"}),
            &res,
        );
        let both = json!({"head_tube": "carbon", "steering_column": "steel"});
        let regenerated = change(&long_john, "long_john", "step-through");
        assert_eq!(regenerated["geometry"]["member_materials"], both);
        for (family, variant) in [("ordinary", "diamond"), ("wheel_deck", "diamond")] {
            let left = change(&long_john, family, variant);
            assert_eq!(
                left["geometry"]["member_materials"],
                json!({"head_tube": "carbon"}),
                "{family}"
            );
            let back = change(&left, "long_john", "diamond");
            assert_eq!(
                back["geometry"]["member_materials"],
                json!({"head_tube": "carbon"}),
                "back from {family}: the column starts unset"
            );
        }
    }

    #[test]
    fn legacy_long_john_seat_joint_edit_keeps_the_column() {
        let res = resources();
        let mut doc = legacy_long_john(&res);
        let spec = models::frame_spec(&doc["geometry"]).unwrap();
        doc["geometry"]["rear_triangle"] = json!(crate::rear_triangle::defaults(&spec).unwrap());
        doc["geometry"]["member_materials"] =
            json!({"head_tube": "carbon", "steering_column": "steel"});
        let updated = call(
            "project.geometry",
            json!({"document": doc, "changes": {"seat_joint_inset": 70.0}}),
            &res,
        )["document"]
            .clone();
        assert_ne!(
            updated["geometry"]["rear_triangle"], doc["geometry"]["rear_triangle"],
            "the edit must move a seat stay, or nothing is exercised"
        );
        assert_eq!(
            updated["geometry"]["member_materials"],
            doc["geometry"]["member_materials"]
        );
    }

    #[test]
    fn legacy_special_frame_reports_newly_exposed_joining_diagnostics_without_blocking() {
        let res = resources();
        let mut doc = legacy_long_john(&res);
        doc["geometry"]["joining"] = json!({"default": {"method": "tig"}});
        // Map-only edit on a legacy Long John reports newly exposed incompatibilities.
        let map_only = call(
            "project.geometry",
            json!({"document": doc, "member_materials": {"head_tube": "carbon"}}),
            &res,
        );
        assert_eq!(
            map_only["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        let diags = map_only["joining_diagnostics"]
            .as_array()
            .expect("expected joining_diagnostics on legacy special frame map-only edit");
        assert!(
            diags
                .iter()
                .any(|d| d["code"] == "incompatible_material" && d["joint"] == "top_head"),
            "{diags:?}"
        );
        // Mixed edit (`seat_joint_inset` + map) also commits and reports newly exposed diagnostics.
        let mixed = call(
            "project.geometry",
            json!({
                "document": doc,
                "changes": {"seat_joint_inset": 70.0},
                "member_materials": {"head_tube": "carbon"}
            }),
            &res,
        );
        assert_eq!(mixed["document"]["geometry"]["seat_joint_inset"], 70.0);
        assert_eq!(
            mixed["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        let mixed_diags = mixed["joining_diagnostics"]
            .as_array()
            .expect("expected joining_diagnostics on legacy special frame mixed edit");
        assert!(
            mixed_diags
                .iter()
                .any(|d| d["code"] == "incompatible_material" && d["joint"] == "top_head"),
            "{mixed_diags:?}"
        );
    }

    #[test]
    fn locked_frame_takes_a_template_that_differs_only_in_materials() {
        let res = resources();
        let mut doc = road(&res);
        let mut template = call(
            "project.template.extract",
            json!({"document": doc, "kind": "geometry"}),
            &res,
        )["template"]
            .clone();
        template["data"]["geometry"]["member_materials"] = json!({"head_tube": "carbon"});
        doc["constraints"]["frame_locked"] = json!(true);
        let applied = call(
            "project.template.apply",
            json!({"document": doc, "template": template}),
            &res,
        );
        assert_eq!(
            applied["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
        // A dimension that differs is still refused.
        template["data"]["geometry"]["reach"] = json!(399.0);
        call_err(
            "project.template.apply",
            json!({"document": doc, "template": template}),
            &res,
        );
    }

    #[test]
    fn mixed_edit_is_refused_whole() {
        let res = resources();
        let mut doc = road(&res);
        doc["constraints"]["locked_fields"] = json!(["reach"]);
        let refused = |changes: Value, map: Value| {
            call_err(
                "project.geometry",
                json!({"document": doc, "changes": changes, "member_materials": map}),
                &res,
            )["errors"][0]["message"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        // A refused geometry change is not dropped in favour of the map.
        let message = refused(json!({"reach": 999.0}), json!({"head_tube": "carbon"}));
        assert!(message.contains("reach"), "{message}");
        // A refused map does not let the accepted geometry change through.
        let map_message = refused(json!({"seat_od": 31.8}), json!({"top_tube": "carbon"}));
        assert!(
            map_message.contains("Unknown member material key: top_tube"),
            "{map_message}"
        );
    }

    #[test]
    fn a_saved_null_map_is_refused() {
        let res = resources();
        let mut doc = road(&res);
        doc["geometry"]["member_materials"] = Value::Null;
        assert!(documents::load_document(&doc).is_err());
    }

    #[test]
    fn the_old_bare_form_keeps_its_materials_through_a_special_frame() {
        let res = resources();
        let mut bare = road(&res)["geometry"].clone();
        bare["member_materials"] = json!({"head_tube": "carbon"});
        let applied = call(
            "project.special_frame.apply",
            json!({"document": bare, "family": "wheel_deck", "variant": "diamond"}),
            &res,
        );
        assert_eq!(
            applied["document"]["geometry"]["member_materials"],
            json!({"head_tube": "carbon"})
        );
    }

    fn with_bridge(document: &Value) -> Value {
        let spec = models::frame_spec(&document["geometry"]).unwrap();
        let mut rear = json!(crate::rear_triangle::defaults(&spec).unwrap());
        rear["bridges"] = json!({"chain_bridge": {
            "axle_to_center_xz_mm": 290.0, "diameter_mm": 14.0, "wall_mm": 1.0
        }});
        rear
    }

    #[test]
    fn an_edit_naming_an_absent_tube_is_refused() {
        let res = resources();
        let doc = road(&res);
        for changes in [json!({}), json!({"seat_od": 31.8})] {
            for key in ["chain_bridge", "steering_column"] {
                let refused = call_err(
                    "project.geometry",
                    json!({"document": doc, "changes": changes, "member_materials": {key: "carbon"}}),
                    &res,
                );
                assert_eq!(
                    refused["errors"][0]["message"],
                    format!("This frame has no {key} tube: leave it out of member_materials.")
                );
            }
        }
        // A legacy special frame goes through its own branch: same rule.
        let legacy_refused = call_err(
            "project.geometry",
            json!({"document": legacy_long_john(&res),
                   "member_materials": {"chain_bridge": "carbon"}}),
            &res,
        );
        assert_eq!(
            legacy_refused["errors"][0]["message"],
            "This frame has no chain_bridge tube: leave it out of member_materials."
        );
        // An assembly goes through the assembly edit path: same rule.
        let asm: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        ))
        .unwrap();
        for key in ["chain_bridge", "steering_column"] {
            let asm_refused = call_err(
                "project.geometry",
                json!({"document": asm, "member_materials": {key: "carbon"}}),
                &res,
            );
            assert_eq!(
                asm_refused["errors"][0]["message"],
                format!("This frame has no {key} tube: leave it out of member_materials.")
            );
        }
        // The edit that adds the tube may give its material.
        let added = call(
            "project.geometry",
            json!({"document": doc, "changes": {"rear_triangle": with_bridge(&doc)},
                   "member_materials": {"chain_bridge": "carbon"}}),
            &res,
        );
        assert_eq!(
            added["document"]["geometry"]["member_materials"],
            json!({"chain_bridge": "carbon"})
        );
        // Removing a bridge while naming it in the same edit is refused.
        let mut without_bridge = with_bridge(&doc);
        without_bridge["bridges"] = json!({});
        let removed_refused = call_err(
            "project.geometry",
            json!({"document": added["document"],
                   "changes": {"rear_triangle": without_bridge},
                   "member_materials": {"chain_bridge": "carbon"}}),
            &res,
        );
        assert_eq!(
            removed_refused["errors"][0]["message"],
            "This frame has no chain_bridge tube: leave it out of member_materials."
        );
    }

    #[test]
    fn an_entry_for_an_absent_tube_does_not_wake_up() {
        let res = resources();
        let mut doc = road(&res);
        doc["geometry"]["member_materials"] =
            json!({"head_tube": "steel", "chain_bridge": "carbon", "steering_column": "carbon"});
        let doc = documents::load_document(&doc).expect("a hand-made file still opens");
        let added = call(
            "project.rear_triangle",
            json!({"document": doc, "configuration": with_bridge(&doc)}),
            &res,
        );
        let cargo = call(
            "project.special_frame.apply",
            json!({"document": doc, "family": "long_john", "variant": "diamond"}),
            &res,
        );
        for applied in [added, cargo] {
            assert_eq!(
                applied["document"]["geometry"]["member_materials"],
                json!({"head_tube": "steel"})
            );
        }
    }

    #[test]
    fn a_null_ground_target_is_an_omitted_one() {
        let res = resources();
        let edit = |extra: Value| {
            let mut payload = json!({"document": road(&res), "changes": {"seat_od": 31.8}});
            payload
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            call("project.geometry", payload, &res)
        };
        assert_eq!(edit(json!({"ground_targets": null})), edit(json!({})));
    }

    #[test]
    fn joining_incompatibility_blocks_only_the_edit_that_introduces_it() {
        let res = resources();
        let mut doc = road(&res);
        // A titanium (Dedacciai) top tube cannot be brazed.
        doc["geometry"]["top_tube"]["code"] = json!("MTO317T101");
        let mut lugged = doc.clone();
        lugged["geometry"]["joining"] = json!({"default": {"method": "fillet_brazed"}});
        let lugged = documents::load_document(&lugged).unwrap();
        let report = call("project.joining", json!({"document": lugged}), &res);
        assert!(
            report.to_string().contains("incompatible_material"),
            "{report}"
        );
        // Already there: neither a map-only nor a mixed edit is blocked.
        for changes in [json!({}), json!({"name": "renamed"})] {
            call(
                "project.geometry",
                json!({"document": lugged, "changes": changes,
                       "member_materials": {"head_tube": "carbon"}}),
                &res,
            );
        }
        // Newly introduced by the geometry half: the whole edit is refused.
        call_err(
            "project.geometry",
            json!({"document": documents::load_document(&doc).unwrap(),
                   "changes": {"joining": {"default": {"method": "fillet_brazed"}}},
                   "member_materials": {"head_tube": "carbon"}}),
            &res,
        );
    }
}
