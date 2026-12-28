use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::{
    documents,
    drivetrain::{self, Drivetrain},
    frontend::{self, FrontEnd},
    geometry,
    interfaces::{vector, Vector},
    mass_properties::{self, MassProperties},
    models::{coerce_number, frame_spec, FrameSpec},
    projects,
    seating::{self, Seating},
    CoreError, CoreResult, Resources,
};

const WHEEL_DRIVEN: [&str; 5] = [
    "front_bsd",
    "rear_bsd",
    "front_tire_height",
    "rear_tire_height",
    "rear_tire_width",
];
const TIRE_DIMENSIONS: [&str; 3] = ["tire_bsd_mm", "tire_height_mm", "tire_width_mm"];
const ASSEMBLY_VERSION: u8 = 1;

#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum TireBasis {
    #[default]
    Assumed,
    Measured,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wheel {
    tire_label: String,
    tire_bsd_mm: f64,
    tire_height_mm: f64,
    pub(crate) tire_width_mm: f64,
    #[serde(default)]
    tire_basis: TireBasis,
    measurement_reference: Option<String>,
    pub(crate) rim_bsd_mm: f64,
    rim_internal_width_mm: f64,
    pub(crate) rim_width_mm: f64,
    pub(crate) rim_depth_mm: f64,
    pub(crate) hub_old_mm: f64,
    hub_diameter_mm: f64,
    axle_diameter_mm: f64,
}

impl Wheel {
    pub(crate) fn assumed(bsd: f64, height: f64, width: f64, old: f64) -> Self {
        let internal = 19_f64.min(width * 0.6);
        Self {
            tire_label: "Generic assumed tire".into(),
            tire_bsd_mm: bsd,
            tire_height_mm: height,
            tire_width_mm: width,
            tire_basis: TireBasis::Assumed,
            measurement_reference: None,
            rim_bsd_mm: bsd,
            rim_internal_width_mm: internal,
            rim_width_mm: internal + 4.,
            rim_depth_mm: 10.,
            hub_old_mm: old,
            hub_diameter_mm: 25.,
            axle_diameter_mm: 10.,
        }
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        let exclusive = [
            ("tire_bsd_mm", self.tire_bsd_mm, 100., 900.),
            ("rim_bsd_mm", self.rim_bsd_mm, 100., 900.),
            ("tire_height_mm", self.tire_height_mm, 10., 150.),
            ("tire_width_mm", self.tire_width_mm, 10., 150.),
        ];
        let positive = [
            ("rim_internal_width_mm", self.rim_internal_width_mm),
            ("rim_width_mm", self.rim_width_mm),
            ("rim_depth_mm", self.rim_depth_mm),
            ("hub_old_mm", self.hub_old_mm),
            ("hub_diameter_mm", self.hub_diameter_mm),
            ("axle_diameter_mm", self.axle_diameter_mm),
        ];
        let out = || CoreError::validation("Wheel label or dimensions are out of bounds");
        if !(1..=80).contains(&self.tire_label.chars().count()) {
            return Err(out());
        }
        for (field, value, min, max) in exclusive {
            if !(min < value && value < max) {
                return Err(out().range(field, min, max, false));
            }
        }
        for (field, value) in positive {
            if !value.is_finite() || value <= 0. {
                return Err(out().limit("above", field, 0.));
            }
        }
        if self.tire_bsd_mm != self.rim_bsd_mm {
            return Err(
                CoreError::validation("Tire BSD differs from rim BSD").mismatch(
                    "tire_bsd",
                    self.tire_bsd_mm,
                    "rim_bsd",
                    self.rim_bsd_mm,
                ),
            );
        }
        if self.rim_internal_width_mm >= self.rim_width_mm.min(self.tire_width_mm) {
            return Err(CoreError::validation(
                "Rim internal width must fit within the rim and tire widths",
            ));
        }
        if self.axle_diameter_mm >= self.hub_diameter_mm
            || self.hub_diameter_mm >= self.rim_bsd_mm - 2. * self.rim_depth_mm
        {
            return Err(CoreError::validation(
                "Hub, axle and rim dimensions leave no valid radial section",
            ));
        }
        if self.tire_basis == TireBasis::Measured
            && self
                .measurement_reference
                .as_deref()
                .unwrap_or("")
                .trim()
                .is_empty()
        {
            return Err(CoreError::validation(
                "Measured tire dimensions require a measurement reference",
            ));
        }
        Ok(())
    }

    fn radius(&self) -> f64 {
        self.rim_bsd_mm / 2. + self.tire_height_mm
    }

    pub(crate) fn resolve(&self, position: &str, center_mm: Vector) -> Value {
        let bead = self.rim_bsd_mm / 2.;
        let seat = self.rim_internal_width_mm / 2.;
        let width = self.tire_width_mm / 2.;
        let height = self.tire_height_mm;
        let rectangle = |half: f64, inner, outer| {
            [[-half, inner], [-half, outer], [half, outer], [half, inner]]
        };
        json!({
            "id": format!("wheel.{position}"),
            "center_mm": center_mm,
            "axis": [0, 1, 0],
            "parameters": self,
            "profiles": {
                "tire": [
                    [-seat, bead],
                    [-width, bead + height * 0.5],
                    [-width * 0.6, bead + height],
                    [width * 0.6, bead + height],
                    [width, bead + height * 0.5],
                    [seat, bead],
                ],
                "rim": rectangle(self.rim_width_mm / 2., bead - self.rim_depth_mm, bead),
                "hub": rectangle(self.hub_old_mm / 2., self.axle_diameter_mm / 2., self.hub_diameter_mm / 2.),
            },
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WheelPair {
    front: Wheel,
    rear: Wheel,
}

impl WheelPair {
    fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
        if !value.is_object() || !value["front"].is_object() || !value["rear"].is_object() {
            return Err(CoreError::validation(
                "Wheels require front and rear wheel objects",
            ));
        }
        for position in ["front", "rear"] {
            if let Some(wheel) = value[position].as_object_mut() {
                for (field, parameter) in wheel {
                    if !["tire_label", "tire_basis", "measurement_reference"]
                        .contains(&field.as_str())
                    {
                        coerce_number(parameter);
                    }
                }
            }
        }
        Ok(())
    }

    fn apply(&self, changes: &Map<String, Value>) -> CoreResult<Self> {
        let mut wheels = json!(self);
        for (position, changes) in changes {
            if !["front", "rear"].contains(&position.as_str()) {
                return Err(CoreError::geometry(format!(
                    "Unknown wheel position: {position}"
                )));
            }
            let changes = changes
                .as_object()
                .ok_or_else(|| CoreError::geometry("Wheel edits must be an object"))?;
            let wheel = wheels[position]
                .as_object_mut()
                .ok_or_else(|| CoreError::validation("Missing wheel parameters"))?;
            let dimensions_changed = TIRE_DIMENSIONS.iter().any(|field| {
                changes.get(*field).is_some_and(|value| {
                    value != &wheel[*field]
                        && (value.as_f64().is_none() || value.as_f64() != wheel[*field].as_f64())
                })
            });
            wheel.extend(changes.clone());
            if dimensions_changed {
                wheel.insert("tire_basis".into(), json!("assumed"));
                wheel.insert("measurement_reference".into(), Value::Null);
            }
        }
        Self::coerce_numbers(&mut wheels)?;
        let wheels: Self = parse(wheels)?;
        wheels.front.validate()?;
        wheels.rear.validate()?;
        Ok(wheels)
    }

    fn mounted_spec(&self, geometry: &Value) -> CoreResult<FrameSpec> {
        let mut spec = frame_spec(geometry)?;
        spec.front_bsd = self.front.tire_bsd_mm;
        spec.rear_bsd = self.rear.tire_bsd_mm;
        spec.front_tire_height = self.front.tire_height_mm;
        spec.rear_tire_height = self.rear.tire_height_mm;
        spec.rear_tire_width = Some(self.rear.tire_width_mm);
        spec.validate()?;
        Ok(spec)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assembly {
    assembly_version: u8,
    frame: Value,
    wheels: WheelPair,
    front_end: Option<FrontEnd>,
    seating: Option<Seating>,
    drivetrain: Option<Drivetrain>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rider: Option<crate::rider::Configuration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    brakes: Option<crate::brakes::Brakes>,
    mass_properties: Option<MassProperties>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    accessories: Vec<crate::accessories::Mount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fenders: Option<crate::fenders::Fenders>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pump: Option<crate::pump::FramePump>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rack: Option<crate::rack::RearRack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cables: Option<crate::cables::CableLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cargo: Option<crate::cargo::Cargo>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    component_presets: std::collections::BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_drivetrain: Option<PreviousDrivetrain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drivetrain_lab: Option<crate::drivetrain_lab::Study>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suspension_kinematics: Option<crate::kinematics::Study>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviousDrivetrain {
    drivetrain: Drivetrain,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    component_presets: std::collections::BTreeMap<String, Value>,
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> CoreResult<T> {
    serde_json::from_value(value).map_err(|error| CoreError::validation(error.to_string()))
}

impl Assembly {
    fn parse(value: &Value) -> CoreResult<Self> {
        if !value.is_object() {
            return Err(CoreError::validation("Assembly must be an object"));
        }
        // The Python Literal[1] accepts the JSON numbers 1 and 1.0 and true.
        if value.get("assembly_version").is_some_and(|version| {
            version.as_f64() != Some(f64::from(ASSEMBLY_VERSION)) && version.as_bool() != Some(true)
        }) {
            return Err(CoreError::validation(
                "Unsupported assembly_version; expected version 1",
            ));
        }
        if value["frame"].get("schema_version").is_none() {
            return Err(CoreError::validation(
                "Assembly requires a versioned frame document",
            ));
        }
        let mut value = value.clone();
        value["assembly_version"] = json!(ASSEMBLY_VERSION);
        WheelPair::coerce_numbers(&mut value["wheels"])?;
        if !value["front_end"].is_null() {
            frontend::coerce_numbers(&mut value["front_end"])?;
        }
        if !value["seating"].is_null() {
            seating::coerce_numbers(&mut value["seating"])?;
        }
        if !value["drivetrain"].is_null() {
            drivetrain::coerce_numbers(&mut value["drivetrain"])?;
        }
        if !value["brakes"].is_null() {
            crate::brakes::Brakes::coerce(&mut value["brakes"]);
        }
        if !value["mass_properties"].is_null() {
            mass_properties::coerce_numbers(&mut value["mass_properties"])?;
        }
        let mut assembly: Self = parse(value)?;
        if let Some(rider) = &mut assembly.rider {
            rider.resolve_profile();
        }
        assembly.frame = documents::load_document(&assembly.frame)?;
        assembly.settle_placements()?;
        assembly.validate()?;
        Ok(assembly)
    }

    /// Features saved with the shared placement drop their legacy fields.
    fn settle_placements(&mut self) -> CoreResult<()> {
        self.accessories
            .iter_mut()
            .try_for_each(crate::accessories::Mount::settle)?;
        self.cables
            .as_mut()
            .map_or(Ok(()), crate::cables::CableLayout::settle)
    }

    fn promote(frame: Value) -> CoreResult<Self> {
        let spec = frame_spec(&frame["geometry"])?;
        let width = spec.rear_tire_width.unwrap_or(35.);
        let assembly = Self {
            assembly_version: ASSEMBLY_VERSION,
            frame,
            wheels: WheelPair {
                front: Wheel::assumed(spec.front_bsd, spec.front_tire_height, width, 100.),
                rear: Wheel::assumed(spec.rear_bsd, spec.rear_tire_height, width, spec.rear_old),
            },
            front_end: None,
            seating: None,
            drivetrain: None,
            rider: None,
            brakes: None,
            mass_properties: None,
            accessories: vec![],
            fenders: None,
            pump: None,
            rack: None,
            cables: None,
            cargo: None,
            component_presets: Default::default(),
            previous_drivetrain: None,
            drivetrain_lab: None,
            suspension_kinematics: None,
        };
        assembly.validate()?;
        Ok(assembly)
    }

    fn slider(&self) -> Option<&Value> {
        self.component_presets
            .get("rear_dropout")
            .filter(|binding| crate::component_catalog::is_snapshot(binding))
    }

    /// Check the saved interface on every assembly edit, including later wheel,
    /// brake and drivetrain changes. The rear wheel defines weld-on spacing.
    fn validate_slider(&self, binding: &Value, spec: &FrameSpec) -> CoreResult<()> {
        crate::parts::validate_slider(binding)?;
        let parameters = &binding["parameters"];
        let interfaces = &binding["interfaces"];
        let d = &spec
            .rear_triangle
            .as_ref()
            .ok_or_else(|| {
                CoreError::geometry("Configure a rear triangle for the sliding dropout")
            })?
            .dropouts;
        if d.mode != "slider"
            || d.hub_seat_diameter_mm.is_some()
            || !d.hoods.is_empty()
            || parameters["slider_min_mm"].as_f64() != Some(d.slider_min_mm)
            || parameters["slider_max_mm"].as_f64() != Some(d.slider_max_mm)
            || parameters["axle_diameter_mm"].as_f64() != Some(d.axle_diameter_mm)
        {
            return Err(CoreError::geometry(
                "Convert the sliding dropout to custom before changing the interface or limits",
            ));
        }
        let hub = &self.wheels.rear;
        if d.axle_diameter_mm != hub.axle_diameter_mm {
            return Err(CoreError::geometry(format!(
                "Choose a rear wheel with a {} mm axle for this slider (current {} mm)",
                d.axle_diameter_mm, hub.axle_diameter_mm
            )));
        }
        if interfaces["spacing"] == "fixed"
            && parameters["hub_old_mm"].as_f64() != Some(hub.hub_old_mm)
        {
            return Err(CoreError::geometry(format!(
                "Choose a rear wheel with {} mm OLD for this slider (current {} mm)",
                parameters["hub_old_mm"], hub.hub_old_mm
            )));
        }
        if interfaces["derailleur_mount"] == "none"
            && self
                .drivetrain
                .as_ref()
                .is_some_and(Drivetrain::has_rear_derailleur)
        {
            return Err(CoreError::geometry(
                "Choose a slider with a hanger or remove the rear derailleur",
            ));
        }
        if let Some(brakes) = &self.brakes {
            brakes.validate_slider(binding)?;
        }
        Ok(())
    }

    fn validate(&self) -> CoreResult<()> {
        if self.frame["special_frame"].is_object() {
            return Err(CoreError::geometry(
                "Applied special frames cannot use ordinary assembly components",
            ));
        }

        if let Some(study) = &self.drivetrain_lab {
            study.validate()?;
        }
        if let Some(study) = &self.suspension_kinematics {
            study.validate()?;
        }
        if let Some(rider) = &self.rider {
            rider.validate()?;
        }
        if self.frame["constraints"]["mode"] == "handlebar_distances"
            && (self.front_end.is_none() || self.seating.is_none())
        {
            return Err(CoreError::geometry(
                "Handlebar distances require a mounted cockpit and saddle",
            ));
        }
        if ["handlebar_xy", "hand_polar"]
            .iter()
            .any(|mode| self.frame["constraints"]["mode"] == *mode)
            && self.front_end.is_none()
        {
            return Err(CoreError::geometry(
                "Handlebar coordinates require a mounted cockpit",
            ));
        }
        if self.frame["constraints"]["bb_mode"] == "pedal_axle_height" && self.drivetrain.is_none()
        {
            return Err(CoreError::geometry(
                "Pedal axle height requires a mounted drivetrain",
            ));
        }
        if self.component_presets.values().any(|v| !v.is_object()) {
            return Err(CoreError::validation("Component bindings must be objects"));
        }
        crate::parts::check_bindings(
            self.frame["geometry"]
                .get("parts_used")
                .and_then(Value::as_object),
            &self.component_presets,
        )?;
        self.wheels.front.validate()?;
        self.wheels.rear.validate()?;
        crate::accessories::validate(&self.accessories)?;
        if let Some(cargo) = &self.cargo {
            cargo.validate()?;
            if cargo.requires_rack() && self.rack.is_none() {
                return Err(CoreError::geometry(
                    "Rack cargo requires a configured rear rack.",
                ));
            }
        }
        if let Some(cables) = &self.cables {
            cables.validate()?;
        }
        if let Some(rack) = &self.rack {
            rack.validate()?;
        }
        if let Some(pump) = &self.pump {
            pump.validate()?;
        }
        if let Some(fenders) = &self.fenders {
            fenders.validate()?;
        }
        if let Some(brakes) = &self.brakes {
            brakes.validate()?;
            brakes.validate_hubs(self.wheels.front.hub_old_mm, self.wheels.rear.hub_old_mm)?;
        }
        let spec = frame_spec(&self.frame["geometry"])?;
        if let Some(binding) = self.slider() {
            self.validate_slider(binding, &spec)?;
        }
        if self.wheels.rear.hub_old_mm != spec.rear_old {
            return Err(
                CoreError::validation("Rear hub OLD differs from the frame rear OLD").mismatch(
                    "frame_rear_old",
                    spec.rear_old,
                    "rear_hub_old",
                    self.wheels.rear.hub_old_mm,
                ),
            );
        }
        if let Some(front) = &self.front_end {
            front.validate()?;
            if let Some(suspension) = &front.suspension {
                suspension.mounted_length(&spec)?;
            }
            if front.steerer_diameter_mm >= spec.head_id {
                return Err(CoreError::validation(
                    "Steerer diameter must be less than frame head bore",
                )
                .limit("below", "steerer_diameter_mm", spec.head_id)
                .against("head_id"));
            }
            if !frontend::matching_dimensions(front.fork_hub_old_mm, self.wheels.front.hub_old_mm) {
                return Err(
                    CoreError::validation("Front hub OLD differs from fork hub OLD").mismatch(
                        "fork_hub_old",
                        front.fork_hub_old_mm,
                        "front_hub_old",
                        self.wheels.front.hub_old_mm,
                    ),
                );
            }
            if front.fork_axle_diameter_mm.is_some_and(|diameter| {
                !frontend::matching_dimensions(diameter, self.wheels.front.axle_diameter_mm)
            }) {
                return Err(CoreError::validation(
                    "Front axle diameter differs from fork axle diameter",
                )
                .mismatch(
                    "fork_axle",
                    front.fork_axle_diameter_mm,
                    "front_axle",
                    self.wheels.front.axle_diameter_mm,
                ));
            }
        }
        if let Some(seating) = &self.seating {
            seating.validate()?;
        }
        if let Some(drivetrain) = &self.drivetrain {
            drivetrain.validate()?;
        }
        if let Some(properties) = &self.mass_properties {
            properties.validate()?;
        }
        Ok(())
    }

    fn posed_spec(&self) -> CoreResult<FrameSpec> {
        let mut spec = self.wheels.mounted_spec(&self.frame["geometry"])?;
        if let Some(suspension) = self.front_end.as_ref().and_then(|f| f.suspension.as_ref()) {
            spec.fork_length = suspension.mounted_length(&spec)?;
        }
        Ok(spec)
    }
}

pub fn normalize(document: &Value) -> CoreResult<Value> {
    Ok(json!(Assembly::parse(document)?))
}

/// Prepare a frame with its default wheels for an explicit component proposal.
pub fn promote_document(document: &Value) -> CoreResult<Value> {
    let assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    Ok(json!(assembly))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum VariantUse {
    Gravel,
    Touring,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantOptions {
    target: VariantUse,
    #[serde(default)]
    gravel_tires: bool,
    #[serde(default)]
    front_fender: bool,
    #[serde(default)]
    rear_fender: bool,
    #[serde(default)]
    rear_rack: bool,
}

fn variant_readings(assembly: &Value, solved: &Value) -> CoreResult<Value> {
    let geometry = &solved["geometry"];
    let rear_clearance = [
        &geometry["rear_triangle"]["clearance"]["rows"],
        &geometry["proxy_seat_stays"]["clearance"]["rows"],
    ]
    .into_iter()
    .filter_map(Value::as_array)
    .flatten()
    .filter(|row| row["target_id"] == "rear_tire")
    .filter_map(|row| row["lower_mm"].as_f64())
    .reduce(f64::min);
    let tire = |side: &str| {
        let w = &assembly["wheels"][side];
        json!({"width_mm":w["tire_width_mm"],"height_mm":w["tire_height_mm"]})
    };
    let spec = frame_spec(&effective_geometry(assembly)?)?;
    let wheel_gap = crate::rear_gap::measure(&spec);
    Ok(json!({
        "front_tire":tire("front"),"rear_tire":tire("rear"),
        "bb_height_mm":solved["ground"]["bb_height_mm"],"rear_clearance_mm":rear_clearance,
        "rear_wheel_gap_mm":wheel_gap["rear_wheel_gap_mm"],
        "front_fender":assembly["fenders"]["front"].is_object(),
        "rear_fender":assembly["fenders"]["rear"].is_object(),
        "rear_rack":assembly["rack"].is_object(),
        "front_fender_gap_mm":solved["fenders"]["sides"]["front"]["shell_clearance"]["minimum_mm"],
        "rear_fender_gap_mm":solved["fenders"]["sides"]["rear"]["shell_clearance"]["minimum_mm"],
        "rack_tire_gap_mm":solved["rack"]["clearance"]["tire"]["lower_mm"],
        "rack_fender_gap_mm":solved["rack"]["clearance"]["fender"]["lower_mm"],
    }))
}

/// Prepare an independent variant, retaining the structural frame and existing equipment.
pub fn use_variant(document: &Value, options: &Value, resources: &Resources) -> CoreResult<Value> {
    let options: VariantOptions = parse(options.clone())?;
    let frame = document.get("frame").unwrap_or(document);
    let geometry = &frame["geometry"];
    if frame["special_frame"].is_object()
        || ["longtail", "tandem_variant", "front_cargo"]
            .iter()
            .any(|key| !geometry[*key].is_null())
    {
        return Err(CoreError::validation(
            "Use variants require an ordinary frame",
        ));
    }
    if matches!(options.target, VariantUse::Gravel)
        && (options.front_fender || options.rear_fender || options.rear_rack)
    {
        return Err(CoreError::validation(
            "Choose Touring for mudguards and a rear rack",
        ));
    }
    let original = promote_document(document)?;
    let mut assembly = Assembly::parse(&original)?;
    let mut replaced_presets = Vec::new();
    if options.gravel_tires {
        let gravel = projects::new("gravel", None, resources)?;
        let spec = frame_spec(&gravel["geometry"])?;
        let width = spec
            .rear_tire_width
            .expect("Gravel preset defines tire width");
        let mut edits = Map::new();
        for (side, wheel, bsd, height) in [
            (
                "front",
                &assembly.wheels.front,
                spec.front_bsd,
                spec.front_tire_height,
            ),
            (
                "rear",
                &assembly.wheels.rear,
                spec.rear_bsd,
                spec.rear_tire_height,
            ),
        ] {
            if wheel.rim_bsd_mm != bsd {
                return Err(CoreError::new(
                    "validation_error",
                    "/payload/options/gravel_tires",
                    "Gravel preset tires require matching rim diameters",
                ));
            }
            if wheel.tire_height_mm != height || wheel.tire_width_mm != width {
                edits.insert(
                    side.into(),
                    json!({
                        "tire_height_mm":height,"tire_width_mm":width,
                        "tire_label":"Generic assumed tire",
                    }),
                );
                for slot in [format!("wheel_{side}"), format!("tire_{side}")] {
                    if assembly.component_presets.remove(&slot).is_some() {
                        replaced_presets.push(slot);
                    }
                }
            }
        }
        assembly.wheels = assembly.wheels.apply(&edits)?;
    }
    let mut fenders = Map::new();
    for (side, selected) in [
        ("front", options.front_fender),
        ("rear", options.rear_fender),
    ] {
        if selected && original["fenders"][side].is_null() {
            fenders.insert(side.into(), json!({}));
        }
    }
    if !fenders.is_empty() {
        assembly.fenders =
            crate::fenders::Fenders::apply(assembly.fenders.as_ref(), &Value::Object(fenders))?;
    }
    if options.rear_rack && assembly.rack.is_none() {
        assembly.rack = Some(crate::rack::RearRack::default());
    }
    let candidate = json!(assembly);
    let changed = candidate != original;
    let before = solve(&original, resources)?;
    let after = if changed {
        solve(&candidate, resources)?
    } else {
        before.clone()
    };
    Ok(json!({
        "document": if changed { &candidate } else { document },
        "changed":changed,
        "before":variant_readings(&original, &before)?,
        "after":variant_readings(&candidate, &after)?,
        "replaced_presets":replaced_presets,
    }))
}

/// Canonical mounted dimensions at the selected pose for presentation adapters.
pub fn effective_geometry(document: &Value) -> CoreResult<Value> {
    Ok(json!(Assembly::parse(document)?.posed_spec()?))
}

pub(crate) fn cnc_mounts(
    document: &Value,
    geometry: &Value,
    spec: &FrameSpec,
    tube: &str,
) -> CoreResult<Vec<Value>> {
    if document.get("assembly_version").is_none() {
        return Ok(Vec::new());
    }
    crate::accessories::cnc_mounts(
        &Assembly::parse(document)?.accessories,
        geometry,
        spec,
        tube,
    )
}

pub fn solve(document: &Value, resources: &Resources) -> CoreResult<Value> {
    let assembly = Assembly::parse(document)?;
    let spec = assembly.posed_spec()?;
    let mut geometry = geometry::solve(&spec, resources)?;
    let front_axle = vector(&geometry["points"]["front_axle"])?;
    let rear_axle = vector(&geometry["points"]["rear_axle"])?;
    let pitch = geometry["ground_pitch_deg"]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| CoreError::geometry("Expected a finite ground pitch"))?;
    let pose = crate::ground::GroundPose::for_geometry(&geometry);
    let contact = |point: Vector, radius| {
        let [x, _, z] = pose.place(point);
        [x, z - radius]
    };
    let front_contact = contact(front_axle, assembly.wheels.front.radius());
    let rear_contact = contact(rear_axle, assembly.wheels.rear.radius());
    let ground_z = rear_contact[1];
    let wheelbase = front_contact[0] - rear_contact[0];
    let front_ground = front_contact[1] - ground_z;
    if [
        front_contact[0],
        rear_contact[0],
        ground_z,
        wheelbase,
        front_ground,
    ]
    .iter()
    .any(|value| !value.is_finite())
    {
        return Err(CoreError::geometry(
            "Assembly ground coordinates must be finite",
        ));
    }
    let (front_end, front_hub_fit) = if let Some(front_end) = &assembly.front_end {
        let mut resolved = frontend::resolve(front_end, &geometry)?;
        if let Some(warnings) = resolved["warnings"].as_array_mut() {
            warnings.push(json!("Generic promoted wheels use assumed tire, rim, hub and axle dimensions; verify wheel dimensions before use."));
        }
        (
            resolved,
            if front_end.fork_axle_diameter_mm.is_some() {
                "matched_old_and_axle"
            } else {
                "matched_old_only"
            },
        )
    } else {
        (Value::Null, "not_evaluated")
    };
    let mut ground = geometry["ground_metrics"].clone();
    let ground_fields = ground.as_object_mut().expect("ground metrics object");
    ground_fields.insert("pitch_deg".into(), json!(pitch));
    ground_fields.insert("wheelbase_mm".into(), json!(wheelbase));
    ground_fields.insert(
        "contacts_xz_mm".into(),
        json!({"front": [front_contact[0], front_ground], "rear": [rear_contact[0], 0.]}),
    );
    if let Some(binding) = assembly.slider() {
        let d = &mut geometry["rear_triangle"]["dropouts"];
        d["binding"] = binding.clone();
        let mut evidence = json!({
            "plate_length_mm": "assumed", "plate_height_mm": "assumed", "plate_thickness_mm": "assumed",
            "left_reference_y_mm": "assumed", "drive_reference_y_mm": "assumed",
            "brake_placement": "schematic", "hanger_placement": "schematic",
            "old_mm": "rear_wheel", "slider_position_mm": "declared",
            "slider_min_mm": "derived", "slider_max_mm": "derived",
        });
        evidence["field_sources"] = binding["field_sources"].clone();
        d["evidence"] = evidence;
    }
    let rear_wheel = assembly.wheels.rear.resolve("rear", rear_axle);
    let drivetrain = if let Some(d) = &assembly.drivetrain {
        ground["pedal_axle_height_mm"] =
            json!(ground["bb_height_mm"].as_f64().unwrap() - d.crank_length_mm);
        let (rear_brake_kind, rear_brake_mount) = assembly
            .brakes
            .as_ref()
            .map_or((None, None), |b| b.rear_summary());
        let fit_ctx = drivetrain::DriveFitContext {
            component_presets: &assembly.component_presets,
            rear_hub_old_mm: Some(assembly.wheels.rear.hub_old_mm),
            rear_axle_diameter_mm: Some(assembly.wheels.rear.axle_diameter_mm),
            rear_brake_kind,
            rear_brake_mount,
        };
        drivetrain::resolve(d, &geometry, &spec, resources, Some(&fit_ctx))?
    } else {
        Value::Null
    };
    if !geometry["rear_triangle"].is_null() {
        geometry["rear_triangle"]["clearance"] = crate::rear_clearance::analyze(
            &geometry["rear_triangle"],
            Some(&rear_wheel),
            if drivetrain.is_null() {
                None
            } else {
                Some(&drivetrain)
            },
        );
        let hole = geometry["rear_triangle"]["dropouts"]["axle_diameter_mm"]
            .as_f64()
            .unwrap();
        let axle = rear_wheel["parameters"]["axle_diameter_mm"]
            .as_f64()
            .unwrap();
        geometry["rear_triangle"]["dropouts"]["interface_check"] =
            crate::rear_triangle::interface_check(hole, Some(axle));
    }
    if geometry["proxy_seat_stays"].is_object() {
        geometry["proxy_seat_stays"]["clearance"] =
            crate::rear_clearance::seat_tire(&geometry["proxy_seat_stays"]["stays"], &rear_wheel);
    }
    let resolved_seating = if let Some(s) = &assembly.seating {
        let resolved = seating::resolve(s, &geometry, &spec)?;
        seating::verify_control(s, &resolved)?;
        resolved
    } else {
        Value::Null
    };
    let brakes = assembly
        .brakes
        .as_ref()
        .map(|brakes| {
            brakes.resolve(
                &geometry,
                &assembly.wheels.front,
                &assembly.wheels.rear,
                &front_end,
            )
        })
        .transpose()?;
    let wheels =
        json!({"front":assembly.wheels.front.resolve("front", front_axle),"rear":rear_wheel});
    crate::rear_clearance::fitted_clearances(&mut geometry, &wheels, &drivetrain);
    // get_mut, not IndexMut: indexing would insert a null rear_triangle.
    if let Some(plate) = geometry
        .get_mut("rear_triangle")
        .and_then(|rear| rear.get_mut("kickstand_plate"))
    {
        plate["clearance"] = crate::rear_clearance::kickstand(
            plate,
            Some(&wheels["rear"]),
            Some(&drivetrain).filter(|d| !d.is_null()),
            brakes.as_ref(),
        );
    }
    let mut result = json!({
        "brakes": brakes,
        "front_end": front_end,
        "seating": resolved_seating,
        "drivetrain": drivetrain,
        "mass_properties": mass_properties::resolve(&json!(assembly), &geometry, [assembly.wheels.front.radius(), assembly.wheels.rear.radius()])?,
        "geometry": geometry,
        "wheels": wheels,
        "ground": ground,
        "front_hub_fit": front_hub_fit,
    });
    if let Some(pump) = &assembly.pump {
        result["pump"] = crate::pump::resolve(pump, &geometry, &spec)?;
    }
    if let Some(fenders) = &assembly.fenders {
        result["fenders"] = fenders.resolve(&wheels)?;
    }
    if let Some(rack) = &assembly.rack {
        result["rack"] =
            crate::rack::resolve(rack, &geometry, &wheels["rear"], &result["fenders"])?;
    }
    if let Some(cables) = &assembly.cables {
        let solved = cables.resolve(&geometry, &spec)?;
        crate::cables::annotate_inventory(
            &mut result["mass_properties"]["inventory"],
            &json!(assembly.component_presets),
            &solved,
        );
        result["cables"] = solved;
    }
    if !assembly.accessories.is_empty() {
        result["accessories"] =
            crate::accessories::resolve(&assembly.accessories, &geometry, &spec, &result)?;
    }
    if let Some(cargo) = &assembly.cargo {
        result["cargo"] = cargo.resolve(&geometry, &spec, &result)?;
    }
    Ok(result)
}

pub fn add_front_end(
    document: &Value,
    changes: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    if assembly.front_end.is_none() {
        assembly.front_end = Some(FrontEnd::new(assembly.wheels.front.hub_old_mm));
        assembly.validate()?;
    }
    let edits = changes
        .as_object()
        .ok_or_else(|| CoreError::validation("Front-end changes must be an object"))?;
    if edits.is_empty() {
        return Ok(json!(assembly));
    }
    apply_assembly_changes(assembly, &json!({"front_end_changes": changes}), resources)
}

pub fn add_seating(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    if assembly.seating.is_none() {
        assembly.seating = Some(Seating::default());
    }
    let edits = changes
        .as_object()
        .ok_or_else(|| CoreError::validation("Seating changes must be an object"))?;
    if edits.is_empty() {
        assembly.validate()?;
        return Ok(json!(assembly));
    }
    apply_assembly_changes(assembly, &json!({"seating_changes": changes}), resources)
}

pub fn add_drivetrain(
    document: &Value,
    changes: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    if assembly.drivetrain.is_none() {
        assembly.drivetrain = Some(Drivetrain::default());
    }
    let edits = changes
        .as_object()
        .ok_or_else(|| CoreError::validation("Drivetrain changes must be an object"))?;
    if edits.is_empty() {
        assembly.validate()?;
        return Ok(json!(assembly));
    }
    apply_assembly_changes(assembly, &json!({"drivetrain_changes": changes}), resources)
}

pub fn set_rider(document: &Value, configuration: &Value) -> CoreResult<Value> {
    Ok(save_rider(document, configuration)?["document"].take())
}

pub(crate) fn save_rider(document: &Value, configuration: &Value) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        let frame = documents::load_document(document)?;
        if configuration.is_null() {
            return Ok(json!({"document":frame}));
        }
        Assembly::promote(frame)?
    };
    assembly.rider = (!configuration.is_null())
        .then(|| crate::rider::Configuration::read(configuration))
        .transpose()?;
    let mut result = json!({"document":assembly});
    if let Some(rider) = &assembly.rider {
        if result["document"]["rider"]["body_measurements"]["protocol"] == "bikecraft-body-v2" {
            rider.describe(&result["document"]["front_end"].clone(), &mut result);
        }
    }
    Ok(result)
}

pub(crate) fn set_kinematics(document: &Value, study: &Value) -> CoreResult<Value> {
    let study = (!study.is_null())
        .then(|| crate::kinematics::Study::read(study))
        .transpose()?;
    if let Some(study) = &study {
        study.validate()?;
    }
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        let frame = documents::load_document(document)?;
        if study.is_none() {
            return Ok(frame);
        }
        Assembly::promote(frame)?
    };
    assembly.suspension_kinematics = study;
    Ok(json!(assembly))
}

pub fn set_cargo(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.cargo = crate::cargo::Cargo::apply(assembly.cargo.as_ref(), changes)?;
    let updated = json!(assembly);
    if assembly.cargo.is_some() {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn set_cables(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.cables = crate::cables::CableLayout::apply(assembly.cables.as_ref(), changes)?;
    let mut updated = json!(assembly);
    let ids: std::collections::BTreeSet<String> = updated["cables"]["guides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["id"].as_str().map(str::to_owned))
        .collect();
    if let Some(bindings) = updated
        .get_mut("component_presets")
        .and_then(Value::as_object_mut)
    {
        bindings.retain(|slot, _| {
            slot.strip_prefix("cable_guide:")
                .or_else(|| slot.strip_prefix("cable_port:"))
                .or_else(|| slot.strip_prefix("cable_stop:"))
                .or_else(|| slot.strip_prefix("cable_clip:"))
                .is_none_or(|id| ids.contains(id))
        });
    }
    if updated
        .get("component_presets")
        .and_then(Value::as_object)
        .is_some_and(|bindings| bindings.is_empty())
    {
        updated.as_object_mut().unwrap().remove("component_presets");
    }
    if assembly.cables.is_some() {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn set_rack(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.rack = crate::rack::RearRack::apply(assembly.rack.as_ref(), changes)?;
    assembly.validate()?;
    let updated = json!(assembly);
    if assembly.rack.is_some() {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn set_pump(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.pump = crate::pump::FramePump::apply(assembly.pump.as_ref(), changes)?;
    let updated = json!(assembly);
    if assembly.pump.is_some() {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn set_fenders(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.fenders = crate::fenders::Fenders::apply(assembly.fenders.as_ref(), changes)?;
    let updated = json!(assembly);
    if assembly.fenders.is_some() {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn set_accessories(
    document: &Value,
    mounts: &[Value],
    resources: &Resources,
) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    assembly.accessories = mounts
        .iter()
        .cloned()
        .map(parse)
        .collect::<CoreResult<_>>()?;
    assembly.settle_placements()?;
    let ids: std::collections::BTreeSet<String> = mounts
        .iter()
        .filter_map(|m| m["id"].as_str().map(str::to_owned))
        .collect();
    assembly.component_presets.retain(|slot, _| {
        slot.strip_prefix("accessory_mount:")
            .or_else(|| slot.strip_prefix("accessory_cage:"))
            .or_else(|| slot.strip_prefix("accessory_boss:"))
            .is_none_or(|id| ids.contains(id))
    });
    assembly.validate()?;
    let updated = json!(assembly);
    if !assembly.accessories.is_empty()
        || assembly.fenders.is_some()
        || assembly.pump.is_some()
        || assembly.rack.is_some()
        || assembly.cables.is_some()
        || assembly.cargo.is_some()
    {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

pub fn add_brakes(document: &Value, changes: &Value, resources: &Resources) -> CoreResult<Value> {
    let assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    let edits = changes
        .as_object()
        .ok_or_else(|| CoreError::validation("Brake changes must be an object"))?;
    if edits.is_empty() {
        if assembly.brakes.is_some() {
            return Ok(json!(assembly));
        }
        return apply_assembly_changes(
            assembly,
            &json!({"brake_changes":{"front":{},"rear":{}}}),
            resources,
        );
    }
    apply_assembly_changes(assembly, &json!({"brake_changes":changes}), resources)
}

pub fn add_mass_properties(
    document: &Value,
    changes: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let mut assembly = if document.get("assembly_version").is_some() {
        Assembly::parse(document)?
    } else {
        Assembly::promote(documents::load_document(document)?)?
    };
    if assembly.mass_properties.is_none() {
        assembly.mass_properties = Some(MassProperties::default());
    }
    let edits = changes
        .as_object()
        .ok_or_else(|| CoreError::validation("Mass changes must be an object"))?;
    if edits.is_empty() {
        assembly.validate()?;
        return Ok(json!(assembly));
    }
    apply_assembly_changes(
        assembly,
        &json!({"mass_properties_changes":changes}),
        resources,
    )
}

fn optional_edits(payload: &Value, field: &str) -> CoreResult<Map<String, Value>> {
    match payload.get(field) {
        None => Ok(Map::new()),
        Some(value) => value
            .as_object()
            .cloned()
            .ok_or_else(|| CoreError::validation(format!("{field} must be an object"))),
    }
}

pub fn apply_geometry(
    document: &Value,
    payload: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let next = edit_geometry(document, payload, resources)?;
    crate::models::check_member_materials(payload, &next)?;
    // A map-only edit reports newly exposed joining incompatibilities without
    // blocking (`joining::newly_exposed`); a mixed edit guards the geometry
    // against the original choices inside `projects::apply_geometry_with_components`
    // before applying the map.
    if payload.get("member_materials").is_none_or(Value::is_null) {
        crate::joining::guard_documents(document, &next, resources)?;
    }
    Ok(next)
}

fn edit_geometry(document: &Value, payload: &Value, resources: &Resources) -> CoreResult<Value> {
    if payload.get("ground_targets").is_some_and(|v| !v.is_null()) {
        return crate::ground::edit(document, payload, resources);
    }
    if document.get("assembly_version").is_some() {
        return apply_assembly_changes(Assembly::parse(document)?, payload, resources);
    }
    let frame = documents::load_document(document)?;
    if !optional_edits(payload, "wheel_changes")?.is_empty()
        || !optional_edits(payload, "front_end_changes")?.is_empty()
        || !optional_edits(payload, "seating_changes")?.is_empty()
        || !optional_edits(payload, "drivetrain_changes")?.is_empty()
        || !optional_edits(payload, "brake_changes")?.is_empty()
        || !optional_edits(payload, "mass_properties_changes")?.is_empty()
    {
        return Err(CoreError::geometry("Component edits require an assembly"));
    }
    projects::apply_geometry(&frame, payload, resources)
}

fn apply_assembly_changes(
    mut assembly: Assembly,
    payload: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let bound_slider = assembly.slider().is_some();
    let original_constraints = assembly.frame["constraints"].clone();
    let wheel_changes = optional_edits(payload, "wheel_changes")?;
    let front_end_changes = optional_edits(payload, "front_end_changes")?;
    let seating_changes = optional_edits(payload, "seating_changes")?;
    let drivetrain_changes = optional_edits(payload, "drivetrain_changes")?;
    let mass_changes = optional_edits(payload, "mass_properties_changes")?;
    let brake_changes = optional_edits(payload, "brake_changes")?;
    if !brake_changes.is_empty() {
        assembly.brakes = assembly
            .brakes
            .take()
            .unwrap_or_default()
            .apply(brake_changes)?;
    }
    let old_front = assembly.front_end.clone();
    if !front_end_changes.is_empty() {
        let front_end = assembly
            .front_end
            .as_ref()
            .ok_or_else(|| CoreError::geometry("Aggiungi prima forcella e cockpit."))?;
        let mut revised = json!(front_end);
        if let Some(parameters) = revised.as_object_mut() {
            parameters.extend(front_end_changes);
        }
        frontend::coerce_numbers(&mut revised)?;
        assembly.front_end = Some(parse(revised)?);
    }
    let old_crank = assembly.drivetrain.as_ref().map(|d| d.crank_length_mm);
    if !drivetrain_changes.is_empty() {
        let current = assembly
            .drivetrain
            .as_ref()
            .ok_or_else(|| CoreError::geometry("Add drivetrain before editing it"))?;
        let mut revised = json!(current);
        revised
            .as_object_mut()
            .expect("serialized drivetrain object")
            .extend(drivetrain_changes);
        drivetrain::coerce_numbers(&mut revised)?;
        let updated: Drivetrain = parse(revised)?;
        updated.validate()?;
        assembly.drivetrain = Some(updated);
    }
    let crank = assembly.drivetrain.as_ref().map(|d| d.crank_length_mm);
    let mut changes = match payload.get("changes") {
        None | Some(Value::Null) => Map::new(),
        Some(value) => value
            .as_object()
            .cloned()
            .ok_or_else(|| CoreError::validation("Geometry changes must be an object"))?,
    };
    if let Some(field) = WHEEL_DRIVEN
        .iter()
        .find(|field| changes.contains_key(**field))
    {
        let width = (*field == "rear_tire_width").then_some(assembly.wheels.rear.tire_width_mm);
        return Err(
            CoreError::geometry("Edit the mounted wheel to change tire dimensions")
                .refused("mounted", field, "", width, None),
        );
    }
    let wheels = assembly.wheels.apply(&wheel_changes)?;
    let original_geometry = &assembly.frame["geometry"];
    let before = json!(assembly.wheels.mounted_spec(original_geometry)?);
    let after = json!(wheels.mounted_spec(original_geometry)?);
    for field in WHEEL_DRIVEN {
        if before[field] != after[field] {
            changes.insert(field.into(), after[field].clone());
        }
    }

    let old_seating = assembly.seating.clone();
    if !seating_changes.is_empty() {
        let current = assembly
            .seating
            .as_ref()
            .ok_or_else(|| CoreError::geometry("Add seating before editing it"))?;
        let mut revised = json!(current);
        revised
            .as_object_mut()
            .expect("serialized seating object")
            .extend(seating_changes.clone());
        seating::coerce_numbers(&mut revised)?;
        assembly.seating = Some(parse(revised)?);
    }
    if let Some(seating) = assembly.seating.as_ref() {
        if let Some(control) = &seating.position_control {
            if seating_changes.contains_key("exposed_length_mm") {
                return Err(CoreError::geometry(
                    "Cannot edit exposed length while saddle position control is active",
                ));
            }
            if matches!(
                control,
                seating::PositionControl::SaddleXy { .. }
                    | seating::PositionControl::ClampXy { .. }
            ) && payload
                .get("changes")
                .and_then(Value::as_object)
                .is_some_and(|v| v.contains_key("seat_angle"))
            {
                return Err(CoreError::geometry(
                    "Cannot edit seat angle while saddle XY control is active",
                ));
            }
        }
    }
    let next_mode = payload
        .get("mode")
        .filter(|v| !v.is_null())
        .or_else(|| payload["constraints"].get("mode"))
        .unwrap_or(&original_constraints["mode"]);
    let saddle_references = if next_mode == "handlebar_distances" && assembly.front_end.is_some() {
        match old_seating.as_ref().zip(assembly.seating.as_mut()) {
            Some((old, seating)) => {
                let old_frame = frame_spec(&before)?;
                let mut pending = before.clone();
                for key in [
                    "seat_angle",
                    "seat_length",
                    "seat_bend_height",
                    "seat_bend_offset",
                    "tube_overrides",
                ] {
                    if let Some(value) = changes.get(key) {
                        pending[key] = value.clone();
                    }
                }
                let mut frame = frame_spec(&pending)?;
                if let Some(angle) = seating::drive(seating, &frame)? {
                    frame.seat_angle = angle;
                    changes.insert("seat_angle".into(), json!(angle));
                }
                Some((
                    seating::extended_saddle_reference(old, &old_frame)?,
                    seating::extended_saddle_reference(seating, &frame)?,
                ))
            }
            None => None,
        }
    } else {
        None
    };
    let mut effective = assembly.frame.clone();
    effective["geometry"] = before;
    let mut transaction = payload.clone();
    transaction["changes"] = Value::Object(changes);
    let mut updated = projects::apply_geometry_with_components(
        &effective,
        &transaction,
        resources,
        old_crank.zip(crank),
        old_front.as_ref().zip(assembly.front_end.as_ref()),
        saddle_references,
        assembly.seating.as_mut(),
        bound_slider,
        true,
    )?;
    // Preserve the standalone frame values and evidence even when its mounted tires change.
    for field in WHEEL_DRIVEN {
        updated["geometry"][field] = assembly.frame["geometry"][field].clone();
        updated["evidence"][field] = assembly.frame["evidence"][field].clone();
    }
    assembly.frame = updated;
    assembly.wheels = wheels;
    let coupled_xy = projects::axle_seat_mode(&assembly.frame["constraints"]["rear_mode"])
        && matches!(
            assembly
                .seating
                .as_ref()
                .and_then(|s| s.position_control.as_ref()),
            Some(
                seating::PositionControl::SaddleXy { .. }
                    | seating::PositionControl::ClampXy { .. }
            )
        );
    if let Some(seating) = assembly
        .seating
        .as_mut()
        .filter(|_| saddle_references.is_none() && !coupled_xy)
    {
        if seating.position_control.is_some() {
            let spec = assembly.wheels.mounted_spec(&assembly.frame["geometry"])?;
            let geom = geometry::solve(&spec, resources)?;
            if let Some(angle) = seating::drive(seating, &spec)? {
                if (angle - spec.seat_angle).abs() > 1e-9 {
                    let mode = assembly.frame["constraints"]["mode"].as_str().unwrap();
                    let sa = spec.seat_angle.to_radians();
                    let ha = spec.head_angle.to_radians();
                    let ett = spec.reach + spec.stack / sa.tan();
                    let [sx, _, sz] = geometry::top_seat_joint(&spec)?;
                    let jx = spec.reach + spec.top_joint_inset * ha.cos();
                    let jz = spec.stack - spec.top_joint_inset * ha.sin();
                    let mut values = match mode {
                        "reach_stack" => json!({"reach":spec.reach,"stack":spec.stack}),
                        "effective_top_tube_stack" => {
                            json!({"effective_top_tube":ett,"stack":spec.stack})
                        }
                        "effective_top_tube_angle" => {
                            json!({"effective_top_tube":ett,"top_tube_angle":(jz-sz).atan2(jx-sx).to_degrees()})
                        }
                        "handlebar_xy" | "hand_polar" => {
                            let front = assembly.front_end.as_ref().ok_or_else(|| {
                                CoreError::geometry(
                                    "Handlebar coordinates require a mounted cockpit",
                                )
                            })?;
                            let offset =
                                frontend::handlebar_offset(front, [-ha.cos(), 0., ha.sin()]);
                            let (x, z) = (spec.reach + offset[0], spec.stack + offset[2]);
                            if mode == "hand_polar" {
                                let contact = frontend::hand_offset(front);
                                let (distance, angle) =
                                    frontend::hand_polar([x + contact[0], 0., z + contact[2]]);
                                json!({"bb_to_hands":distance,"bb_to_hands_angle":angle})
                            } else {
                                json!({"handlebar_x":x,"handlebar_z":z})
                            }
                        }
                        "front_center_head_length" => {
                            json!({"front_center":geom["points"]["front_axle"][0],"head_length":spec.head_length})
                        }
                        _ => return Err(CoreError::geometry("Unknown geometry control mode")),
                    };
                    let rear = assembly.frame["constraints"]["rear_mode"].as_str().unwrap();
                    values[rear] = match rear {
                        "chainstay" => json!(spec.chainstay),
                        "rear_horizontal" => json!((spec.chainstay * spec.chainstay
                            - spec.bb_drop * spec.bb_drop)
                            .sqrt()),
                        "rear_wheel_gap" => {
                            crate::rear_gap::measure(&spec)["rear_wheel_gap_mm"].clone()
                        }
                        _ => return Err(CoreError::geometry("Unknown rear control mode")),
                    };
                    let bb = assembly.frame["constraints"]["bb_mode"].as_str().unwrap();
                    values[bb] = match bb {
                        "bb_drop" => json!(spec.bb_drop),
                        "bb_height" => geom["ground_metrics"]["bb_height_mm"].clone(),
                        "pedal_axle_height" => json!(
                            geom["ground_metrics"]["bb_height_mm"].as_f64().unwrap()
                                - crank.ok_or_else(|| CoreError::geometry(
                                    "Pedal axle height requires a mounted drivetrain"
                                ))?
                        ),
                        _ => return Err(CoreError::geometry("Unknown BB control mode")),
                    };
                    let mut effective = assembly.frame.clone();
                    effective["geometry"] = json!(spec);
                    let desired_constraints = effective["constraints"].clone();
                    effective["constraints"]["locked_fields"] =
                        original_constraints["locked_fields"].clone();
                    effective["constraints"]["frame_locked"] =
                        original_constraints["frame_locked"].clone();
                    let mut adjusted = projects::apply_geometry_with_components(
                        &effective,
                        &json!({"changes":{"seat_angle":angle},"mode":mode,"values":values}),
                        resources,
                        crank.zip(crank),
                        assembly.front_end.as_ref().zip(assembly.front_end.as_ref()),
                        None,
                        None,
                        bound_slider,
                        true,
                    )?;
                    adjusted["constraints"] = desired_constraints;
                    for field in WHEEL_DRIVEN {
                        adjusted["geometry"][field] = assembly.frame["geometry"][field].clone();
                        adjusted["evidence"][field] = assembly.frame["evidence"][field].clone();
                    }
                    assembly.frame = adjusted;
                }
            }
        }
    }
    if !mass_changes.is_empty() {
        assembly.mass_properties = Some(mass_properties::apply_changes(
            &json!(assembly),
            &Value::Object(mass_changes),
        )?);
    }
    assembly.validate()?;
    let updated = json!(assembly);
    if !assembly.accessories.is_empty()
        || assembly.fenders.is_some()
        || assembly.pump.is_some()
        || assembly.rack.is_some()
        || assembly.cables.is_some()
        || assembly.cargo.is_some()
        || assembly
            .front_end
            .as_ref()
            .is_some_and(|f| f.suspension.is_some())
    {
        solve(&updated, resources)?;
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mounted_slider(id: &str) -> (Value, Resources) {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let res = Resources::from_catalog(&catalog).unwrap();
        let mut frame = projects::new("gravel", None, &res).unwrap();
        let spec = frame_spec(&frame["geometry"]).unwrap();
        let mut rear = json!(crate::rear_triangle::defaults(&spec).unwrap());
        rear["bridges"] = json!({"seat_bridge": {
            "axle_to_center_xz_mm":290., "diameter_mm":14., "wall_mm":1.
        }});
        frame["geometry"]["rear_triangle"] = rear;
        let mut doc = promote_document(&frame).unwrap();
        let shard = crate::parts::slider_catalog();
        let rows = shard["components"].as_array().unwrap();
        let row = rows.iter().find(|r| r["id"] == id).unwrap();
        let sources = shard["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (s["id"].as_str().unwrap(), s))
            .collect();
        let snapshot = crate::parts::reference_snapshots(row, &sources).remove(0);
        doc["wheels"]["rear"]["axle_diameter_mm"] =
            snapshot["parameters"]["axle_diameter_mm"].clone();
        let mut result =
            crate::component_catalog::apply(&doc, "rear_dropout", &snapshot, &Value::Null, &res)
                .unwrap();
        (result["document"].take(), res)
    }

    fn slide(doc: &Value, position: f64, res: &Resources) -> CoreResult<Value> {
        let mut rear = doc["frame"]["geometry"]["rear_triangle"].clone();
        rear["dropouts"]["slider_position_mm"] = json!(position);
        apply_geometry(doc, &json!({"changes":{"rear_triangle":rear}}), res)
    }

    #[test]
    fn bound_slider_moves_wheel_and_insert_with_stationary_stays_and_bridge() {
        let (doc, res) = mounted_slider("alternator-fm-142-ss");
        let doc = add_brakes(&doc, &json!({}), &res).unwrap();
        let before = solve(&doc, &res).unwrap();
        let moved = slide(&doc, 7.5, &res).unwrap();
        let after = solve(&moved, &res).unwrap();
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-7, "{a} vs {b}");
        let at = |v: &Value, path: &str| v.pointer(path).unwrap().as_f64().unwrap();
        for path in [
            "/geometry/rear_triangle/dropouts/carrier_origin_mm/0",
            "/geometry/rear_triangle/bridges/seat_bridge/center_mm/0",
            "/geometry/rear_triangle/stays/chain_drive/end_mm/0",
            "/geometry/rear_triangle/stays/seat_left/end_mm/0",
        ] {
            close(at(&before, path), at(&after, path));
        }
        for path in [
            "/geometry/points/rear_axle/0",
            "/brakes/sides/rear/rotor_center_mm/0",
            "/brakes/sides/rear/host_center_mm/0",
        ] {
            close(at(&before, path) - 7.5, at(&after, path));
        }
        close(
            at(&before, "/ground/wheelbase_mm") + 7.5,
            at(&after, "/ground/wheelbase_mm"),
        );
        let brake = &after["brakes"]["sides"]["rear"];
        assert_eq!(brake["mount_host"], "slider_insert_left");
        assert_eq!(brake["mount_axis"], json!([1., 0., 0.]));
        assert!(brake.get("bolt_centers_mm").is_none());
        assert!(brake.get("mount_center_mm").is_none());
        assert_eq!(
            before["brakes"]["sides"]["front"],
            after["brakes"]["sides"]["front"]
        );

        let redesigned =
            apply_geometry(&moved, &json!({"changes":{"chainstay":450.}}), &res).unwrap();
        assert_eq!(
            redesigned["frame"]["geometry"]["rear_triangle"]["bridges"]["seat_bridge"]
                ["locked_slider_reference_mm"],
            7.5
        );
        let back = slide(&redesigned, -7.5, &res).unwrap();
        let bridge = "/geometry/rear_triangle/bridges/seat_bridge/center_mm/0";
        close(
            at(&solve(&redesigned, &res).unwrap(), bridge),
            at(&solve(&back, &res).unwrap(), bridge),
        );
    }

    #[test]
    fn bound_slider_refuses_conflicting_equipment_and_locks() {
        let (mut doc, res) = mounted_slider("alternator-fm-142-ss");
        assert!(add_drivetrain(&doc, &json!({"rear_derailleur":{}}), &res).is_err());
        assert!(add_brakes(&doc, &json!({"rear":{"mount_family":"post_mount"}}), &res).is_err());
        assert!(apply_geometry(
            &doc,
            &json!({"wheel_changes":{"rear":{"axle_diameter_mm":10.}}}),
            &res
        )
        .is_err());
        assert!(slide(&doc, 7.51, &res).is_err());
        doc["frame"]["constraints"]["frame_locked"] = json!(true);
        let locked = slide(&doc, 3., &res).unwrap();
        assert_eq!(locked["frame"]["constraints"]["frame_locked"], true);
        doc["frame"]["constraints"]["locked_fields"] = json!(["chainstay"]);
        assert!(slide(&doc, 3., &res).is_err());
    }

    #[test]
    fn qr_slider_preserves_fractional_limits_and_fixture_spacing() {
        let (doc, res) = mounted_slider("pmw-ds1004-dr4009-dr4006");
        let moved = slide(&doc, 10.16, &res).unwrap();
        let loaded =
            normalize(&serde_json::from_slice(&serde_json::to_vec(&moved).unwrap()).unwrap())
                .unwrap();
        let back = slide(&loaded, -10.16, &res).unwrap();
        let solved = solve(&back, &res).unwrap();
        let d = &solved["geometry"]["rear_triangle"]["dropouts"];
        assert_eq!(d["slider_position_mm"], -10.16);
        assert_eq!(d["slider_max_mm"], 10.16);
        assert_eq!(d["old_mm"], doc["wheels"]["rear"]["hub_old_mm"]);
        assert_eq!(d["binding"]["interfaces"]["axle_standard"], "qr");
        assert_eq!(d["evidence"]["plate_length_mm"], "assumed");
    }

    #[test]
    fn assembly_aliases_and_legacy_numeric_fields_normalize_canonically() {
        let frame = documents::load_document(&json!({})).unwrap();
        let resources = Resources::from_catalog(&json!({"tubes": []})).unwrap();
        let original = add_front_end(&frame, &json!({}), &resources).unwrap();
        assert_eq!(original["frame"], frame);
        assert_eq!(
            add_front_end(&original, &json!({}), &resources).unwrap(),
            original
        );

        let mut legacy = original.clone();
        legacy["assembly_version"] = json!(true);
        legacy["front_end"]["stem_length_mm"] = json!("80");
        legacy["wheels"]["front"]["tire_bsd_mm"] = json!("622");
        assert_eq!(normalize(&legacy).unwrap(), original);
        legacy["assembly_version"] = json!(1.);
        assert_eq!(normalize(&legacy).unwrap(), original);
        legacy["assembly_version"] = json!("1");
        assert!(normalize(&legacy).is_err());
    }

    #[test]
    fn saddle_drivers_preserve_extended_target_and_locks() {
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let frame = documents::load_document(&json!({})).unwrap();
        let base = add_seating(&frame, &json!({}), &resources).unwrap();
        let with_height = add_seating(
            &base,
            &json!({"position_control":{"mode":"height","height_mm":750.}}),
            &resources,
        )
        .unwrap();
        let changed = add_seating(
            &with_height,
            &json!({"post_setback_mm":30.,"saddle_fore_aft_mm":15.}),
            &resources,
        )
        .unwrap();
        let solved = solve(&changed, &resources).unwrap();
        assert!(
            (solved["seating"]["metrics"]["saddle_height_mm"]
                .as_f64()
                .unwrap()
                - 750.)
                .abs()
                < 1e-6
        );
        let p = &solved["seating"]["datums"]["extended_saddle_reference"];
        let xy = add_seating(
            &changed,
            &json!({"position_control":{"mode":"saddle_xy","x_mm":p[0],"z_mm":p[2]}}),
            &resources,
        )
        .unwrap();
        let moved = add_seating(&xy, &json!({"post_setback_mm":40.}), &resources).unwrap();
        let after = solve(&moved, &resources).unwrap();
        let q = &after["seating"]["datums"]["extended_saddle_reference"];
        assert!((q[0].as_f64().unwrap() - p[0].as_f64().unwrap()).abs() < 1e-6);
        assert!((q[2].as_f64().unwrap() - p[2].as_f64().unwrap()).abs() < 1e-6);
        assert!(add_seating(&moved, &json!({"exposed_length_mm":300.}), &resources).is_err());
        let cleared = add_seating(
            &moved,
            &json!({"position_control":null,"exposed_length_mm":300.}),
            &resources,
        )
        .unwrap();
        assert!(cleared["seating"].get("position_control").is_none());
        let locked = apply_geometry(
            &moved,
            &json!({"constraints":{"locked_fields":["seat_angle"]}}),
            &resources,
        )
        .unwrap();
        let attempted = apply_geometry(
            &locked,
            &json!({"constraints":{"locked_fields":[]},"seating_changes":{"post_setback_mm":50.}}),
            &resources,
        );
        assert!(attempted.is_err());
        let expanded = add_seating(&with_height, &json!({"post_kind":"dropper", "dropper_travel_mm":250., "position_control":{"mode":"height","height_mm":900.}}), &resources).unwrap();
        let expanded_result = solve(&expanded, &resources).unwrap();
        assert!(
            (expanded_result["seating"]["metrics"]["saddle_height_mm"]
                .as_f64()
                .unwrap()
                - 900.)
                .abs()
                < 1e-6
        );
        let mut stale = moved.clone();
        stale["seating"]["exposed_length_mm"] = json!(350.);
        assert!(solve(&stale, &resources).is_err());
    }

    #[test]
    fn tire_profile_tracks_bead_and_section_radius() {
        let wheel = Wheel::assumed(622., 46., 42., 142.);
        let resolved = wheel.resolve("rear", [-420., 0., 80.]);
        let tire = resolved["profiles"]["tire"].as_array().unwrap();
        assert_eq!(tire[0], json!([-9.5, 311.]));
        assert_eq!(tire[2], json!([-12.6, 357.]));
        assert_eq!(tire[3], json!([12.6, 357.]));
        assert_eq!(wheel.radius(), 357.);
        assert_eq!(resolved["id"], "wheel.rear");
        assert_eq!(resolved["center_mm"], json!([-420., 0., 80.]));
    }

    #[test]
    fn wheel_dimension_change_invalidates_measurements_but_equivalent_number_does_not() {
        let mut rear = Wheel::assumed(622., 46., 42., 142.);
        rear.tire_basis = TireBasis::Measured;
        rear.measurement_reference = Some("test measurement".into());
        let wheels = WheelPair {
            front: Wheel::assumed(622., 46., 42., 100.),
            rear,
        };
        let unchanged = wheels
            .apply(json!({"rear": {"tire_height_mm": 46}}).as_object().unwrap())
            .unwrap();
        assert!(unchanged.rear.tire_basis == TireBasis::Measured);
        let changed = wheels.apply(json!({"rear": {"tire_height_mm": 49, "tire_basis":"measured", "measurement_reference":"stale"}}).as_object().unwrap()).unwrap();
        assert!(changed.rear.tire_basis == TireBasis::Assumed);
        assert!(changed.rear.measurement_reference.is_none());
    }
}
