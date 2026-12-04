import {cableError} from "./cables.js";
import {CoreUnavailableError} from "./core-client.js";
import {bindMessage, localizedOption, number, plural, text} from "./i18n.js";

const storageKey = "bikecraft:component-library:v1";
const libraryVersion = 1;

const families = new Set(["bb_shell", "wheel", "fork", "suspension_fork", "headset", "stem", "handlebar", "seatpost", "saddle", "crankset", "crank_arms", "chainring_set", "cassette", "pedals", "wheel_front", "wheel_rear", "disc_brake", "disc_rotor", "rotor_front", "rotor_rear", "brake_front", "brake_rear", "disc_caliper", "caliper_front", "caliper_rear", "frame_pump", "frame_bag", "rear_dropout", "stay_bridge", "chain_bridge", "seat_bridge", "seat_sleeve", "seat_sleeve_lower", "fender", "fender_front", "fender_rear", "rear_rack", "rack_load", "rim_brake_pad", "rim_pad_front", "rim_pad_rear", "pannier", "pannier_left", "pannier_right", "rear_derailleur", "front_derailleur", "bottle", "bottle_cage", "accessory_boss", "battery", "power_housing", "tire", "tire_front", "tire_rear", "rim", "rim_front", "rim_rear", "hub", "hub_front", "hub_rear", "cable_guide", "cable_port", "cable_stop", "cable_clip"]);
const fields = new Set([
  "bb_width", "bb_od", "bb_bore", "assembly", "geometry", "wheels", "front", "rear", "front_end", "seating",
  "drivetrain", "component_presets", "tire_label", "tire_bsd_mm", "rim_bsd_mm", "tire_width_mm", "tire_height_mm",
  "hub_old_mm", "axle_diameter_mm", "tire_basis", "measurement_reference", "rim_internal_width_mm", "rim_width_mm", "rim_depth_mm",
  "hub_diameter_mm", "suspension", "suspension_travel_mm", "fork_length", "fork_offset", "steerer_diameter_mm", "fork_blade_diameter_mm", "fork_hub_old_mm", "fork_axle_diameter_mm",
  "lower_headset_stack", "upper_headset_stack_mm", "stem_steerer_clamp_diameter_mm", "stem_clamp_height_mm", "stem_length_mm", "stem_angle_deg", "stem_bar_clamp_diameter_mm",
  "handlebar_clamp_diameter_mm", "handlebar_kind", "drop_width_mm", "drop_reach_mm", "drop_depth_mm", "drop_flare_deg", "drop_tail_mm",
  "handlebar_width_mm", "handlebar_sweep_deg", "handlebar_rise_mm", "post_kind", "post_diameter_mm", "minimum_insertion_mm", "dropper_travel_mm",
  "post_setback_mm", "saddle_length_mm", "saddle_width_mm", "saddle_thickness_mm", "rail_to_top_mm", "crank_length_mm", "q_factor_mm",
  "crank_arm_width_mm", "crank_arm_thickness_mm", "spindle_diameter_mm", "chain_pitch_mm", "chainrings", "chainring_shapes", "cassette", "teeth",
  "chainline_mm", "thickness_mm", "outer_diameter_mm", "bolt_heads", "bolt_circle_mm", "head_diameter_mm", "inward_projection_mm",
  "phase_offset_deg", "pedal_length_mm", "pedal_width_mm", "pedal_thickness_mm", "front_bsd", "rear_bsd", "front_tire_height",
  "rear_tire_height", "rear_tire_width", "brakes", "pad_height_mm", "pad_length_mm", "rotor_diameter_mm", "rotor_thickness_mm", "track_width_mm", "caliper_envelope", "radial_length_mm", "cheek_thickness_mm", "tangential_width_mm",
  "rotor_inset_mm", "caliper_angle_deg", "mount_family", "mount_radius_mm", "mount_inset_mm", "adapter", "reach", "stack", "head_angle", "head_length", "seat_angle",
  "seat_length", "chainstay", "rear_old", "bb_drop", "revision",
  "front_derailleur", "cage_width_mm", "rear_derailleur", "cage_length_mm", "guide_teeth", "tension_teeth",
  "seat_sleeve", "seat_sleeve_lower", "rear_triangle", "bridges", "diameter_mm", "wall_mm", "dropouts", "plate_length_mm", "plate_height_mm", "plate_thickness_mm", "cargo", "frame_bag", "gap_mm", "pannier_left", "pannier_right", "length_mm", "width_mm", "height_mm",
  "rack", "deck_length_mm", "deck_width_mm", "deck_thickness_mm", "rod_diameter_mm",
  "opening_mm", "fenders", "sweep_deg", "inner_width_mm", "lip_depth_mm",
  "accessories", "boss_diameter_mm", "boss_height_mm", "bottle_diameter_mm", "bottle_height_mm", "pump", "extended_length_mm", "travel_mm", "barrel_diameter_mm", "compression_mm",
]);
const familyName = id => families.has(id) ? text("library.family." + id) : id;
const slotName = id => id.startsWith("accessory_boss:") ? id.slice("accessory_boss:".length) : id.startsWith("accessory_cage:") ? id.slice("accessory_cage:".length) : /^cable_(stop|port|guide|clip):/.test(id) ? id.split(":")[1] : id.startsWith("accessory_mount:") ? id.slice("accessory_mount:".length) : id === "seat_sleeve" ? text("library.slot.seatSleeveUpper") : familyName(id);
const fieldName = id => fields.has(id) ? text("library.field." + id) : id.replace(/_(mm|deg|rpm)$/, "").replaceAll("_", " ");
const warningsByMessage = new Map([
  ["Added generic rack load position assumptions; review the load placement.", "library.warning.rackLoadDefaults"],
  ["Generic rack load envelope only; restraint, capacity and compatibility are not verified.", "library.warning.rackLoad"],
  ["Generic cable housing stop envelope; mounting and compatibility are not verified.", "library.warning.cableStop"],
  ["Generic cable port envelope; mounting and compatibility are not verified.", "library.warning.cablePort"],
  ["Rear dropout axle hole is checked only when declared; axle standards and endcaps are not certified.", "library.warning.hubRear"],
  ["The previous rotor preset binding will be replaced.", "library.warning.rotorBinding"],
  ["The overlapping wheel or component preset bindings will be replaced.", "library.warning.hubBinding"],
  ["Generic hub envelope only; axle interface, endcaps and compatibility are not certified.", "library.warning.hub"],
  ["The overlapping wheel, tire or rim preset bindings will be replaced.", "library.warning.rimBinding"],
  ["Generic rim envelope only; tire and hub compatibility are not certified.", "library.warning.rim"],
  ["Generic bottom bracket shell envelope only; thread, interface and compatibility are not verified.", "library.bbShell.warning"],
  ["Generic cable guide envelope only; mounting and compatibility are not verified.", "library.warning.cableGuide"],
  ["Generic chainring study dimensions; mounting, bolt pattern and compatibility are not verified.", "library.warning.chainringSet"],
  ["The existing overlapping drivetrain preset bindings will be replaced.", "library.warning.driveBinding"],
  ["Generic crank envelope only; spindle interface, mounting and compatibility are not verified.", "library.warning.crankArms"],
  ["The existing crank or crankset preset binding will be replaced.", "library.warning.crankBinding"],
  ["Generic caliper envelope only; shape, mounting and compatibility are not verified.", "library.warning.discCaliper"],
  ["Generic boss envelope with nominal 5 mm bore; thread, mounting and compatibility are not verified.", "library.warning.accessoryBoss"],
  ["Generic cage based on nominal bottle dimensions; shape, mounting and compatibility are not verified.", "library.warning.bottleCage"],
  ["The previous bottle or cage preset binding will be replaced.", "library.bottleCage.binding"],
  ["Generic bottle envelope only; mounting and compatibility are not verified.", "library.warning.bottle"],
  ["The overlapping wheel or tire preset binding will be replaced.", "library.warning.wheelBinding"],
  ["Nominal tire envelope only; installed fit and clearance require separate checks.", "library.warning.tire"],
  ["The existing fork preset binding will be replaced.", "library.warning.forkBinding"],
  ["Generic suspension fork envelope only; mounting, damping and compatibility are not verified.", "library.warning.suspensionFork"],
  ["Added generic front derailleur pose assumptions; mounting dimensions require review.", "library.warning.frontDerailleurDefaults"],
  ["Generic front derailleur cage envelope only; shifting, mounting and compatibility are not verified.", "library.warning.frontDerailleur"],
  ["The front derailleur cage remains hidden in this project.", "library.warning.frontDerailleurHidden"],
  ["The front derailleur cage requires multiple chainrings to appear.", "library.warning.frontDerailleurRings"],
  ["Added generic rear derailleur pose assumptions; mounting dimensions require review.", "library.warning.derailleurDefaults"],
  ["Generic rear derailleur envelope only; shifting, mounting and compatibility are not verified.", "library.warning.derailleur"],
  ["Added generic pannier installation assumptions; mounting dimensions require review.", "library.warning.pannierDefaults"],
  ["Generic pannier envelope only; mounting, load capacity and compatibility are not verified.", "library.warning.pannier"],
  ["Added generic rim brake installation assumptions; mounting dimensions require review.", "library.warning.rimPadDefaults"],
  ["Generic rim brake pad envelopes only; mounting and compatibility are not verified.", "library.warning.rimPad"],
  ["Added generic rack installation assumptions; mounting dimensions require review.", "library.warning.rackDefaults"],
  ["Generic rack envelope only; mounting, load capacity and compatibility are not verified.", "library.warning.rack"],
  ["Added generic fender installation assumptions; mounting dimensions require review.", "library.warning.fenderDefaults"],
  ["Generic fender shell only; mounting and compatibility are not verified.", "library.warning.fender"],
  ["Added generic pump installation assumptions; mounting dimensions require review.", "library.warning.pumpDefaults"],
  ["Generic seat sleeve only; assembly, manufacturing and compatibility are not verified.", "library.warning.seatSleeve"],
  ["Generic stay bridge section only; mounting, manufacturing and compatibility are not verified.", "library.warning.stayBridge"],
  ["Generic paired dropout plate envelopes only; axle interface, mounting and compatibility are not verified.", "library.warning.rearDropout"],
  ["Generic frame bag envelope only; mounting and compatibility are not verified.", "library.warning.frameBag"],
  ["Generic pump envelope only; mounting and compatibility are not verified.", "library.warning.pump"],
  ["Added generic brake installation assumptions; mounting dimensions require review.", "library.warning.discBrakeDefaults"],
  ["Generic rotor envelope only; rotor mounting, caliper and frame compatibility are not verified.", "library.warning.discBrake"],
  ["Promoted frame to assembly with generic wheel assumptions.", "library.warning.0"],
  ["Added generic front_end assumptions.", "library.warning.1"],
  ["Added generic seating assumptions.", "library.warning.2"],
  ["Added generic drivetrain assumptions.", "library.warning.3"],
  ["Chain pitch is shared by chainrings and cassette; chain compatibility is not verified.", "library.warning.4"],
  ["Front hub fit is not evaluated without a fork.", "library.warning.5"],
  ["Front hub fit checks OLD only; fork axle diameter is unknown.", "library.warning.6"],
  ["Rear hub fit checks OLD only; dropout and axle standards are not evaluated.", "library.warning.7"],
]);
const errorMessages = new Map([
  ["Configure a drivetrain before applying a chainring set.", "library.error.crankArmsTarget"],
  ["The chainring count must match the installed drivetrain.", "library.error.chainringCount"],
  ["Configure a drivetrain before applying crank arms.", "library.error.crankArmsTarget"],
  ["Rack load must remain within the rack deck. Adjust the load position or dimensions.", "library.error.rackLoadSupport"],
  ["Configure the selected cable clip before applying a preset.", "library.cableClip.noTarget"],
  ["Configure the selected cable stop before applying a preset.", "library.cableStop.noTarget"],
  ["Configure the selected cable port before applying a preset.", "library.cablePort.noTarget"],
  ["Front hub OLD differs from fork hub OLD", "library.error.hubFrontOld"],
  ["Front axle diameter differs from fork axle diameter", "library.error.hubFrontAxle"],
  ["Rear hub OLD differs from the frame rear OLD", "library.error.hubRearOld"],
  ["Rear hub axle diameter exceeds the declared dropout hole.", "library.error.hubRearAxle"],
  ["Tire BSD differs from rim BSD", "library.error.tireBsd"],
  ["Rim internal width must fit within the rim and tire widths", "library.error.rimWidth"],
  ["Seat sleeve dimensions are out of bounds", "sleeve.dimensions"],
  ["Seat sleeve requires a circular seat tube section", "sleeve.roundOnly"],
  ["Seat sleeve must stay on the upper straight segment", "sleeve.upperFit"],
  ["Seat sleeve must stay on the lower straight segment", "sleeve.lowerFit"],
  ["Seat sleeves overlap on the straight seat tube", "sleeve.overlap"],
  ["Configure the selected cable guide before applying a preset.", "library.cableGuide.noTarget"],
  ["Configure the selected accessory mount before applying a boss preset.", "library.accessoryBoss.noTarget"],
  ["Configure the selected accessory mount as a cage.", "library.bottleCage.noTarget"],
  ["Configure aligned cage bosses before applying the preset.", "library.bottleCage.unaligned"],
  ["Configure the selected accessory mount as a bottle.", "library.bottle.noTarget"],
  ["Configure the selected seat sleeve before applying a preset.", "library.error.seatSleeve"],
  ["Configure the selected stay bridge before applying a preset.", "library.error.stayBridge"],
  ["Configure the rear triangle before applying a dropout plate preset.", "library.error.rearDropout"],
  ["An open frame requires a custom frame bag outline.", "topology.customBagRequired"],
  ["Rear derailleur pulley pitch circles overlap or touch at the installed chain pitch.", "library.error.derailleurPulleys"],
  ["Rack cargo requires a configured rear rack.", "library.error.pannierRack"],
  ["Remove the existing disc brake before applying a rim brake pad preset.", "library.error.rimPadDisc"],
  ["Component slot is not a suspension fork", "library.error.suspensionFork"],
  ["Fork travel must be positive and compression must be within the declared travel", "geometry.error.forkCompression"],
  ["Fork travel exceeds the supported crown-to-axle length at full compression", "geometry.error.forkTravel"],
  ["Component slot is not a rim brake", "library.error.rimPadSlot"],
  ["Rear rack support needs a nonzero length.", "library.error.rackSupport"],
  ["front fender stay must meet the shell within its angular span.", "library.error.fenderStay"],
  ["rear fender stay must meet the shell within its angular span.", "library.error.fenderStay"],
  ["Pump compression must fit its travel and leave at least 80 mm of length.", "pump.strokeError"],
  ["Remove the existing rim brake before applying a disc brake preset.", "library.error.discBrakeRim"],
  ["Component slot is not a disc brake", "library.error.discBrakeSlot"],
  ["Component slot is not present", "library.error.0"],
  ["Component id cannot change family across revisions", "library.error.1"],
  ["Measured tire dimensions require matching measured evidence and reference", "library.error.2"],
  ["Component chain pitch differs from the existing drivetrain.", "library.error.3"],
]);
const projectMetadata = new Set(["/assembly_version", "/constraints", "/conventions", "/evidence", "/frame",
  "/geometry", "/origin_format", "/schema_version", "/units"]);

const collection = (presets) => ({library_version: libraryVersion, presets});
const keyOf = ({id, revision}) => JSON.stringify([id, revision]);

function canonical(value) {
  if (Array.isArray(value)) return "[" + value.map(canonical).join(",") + "]";
  if (value && typeof value === "object") {
    return "{" + Object.keys(value).sort().map((key) => JSON.stringify(key) + ":" + canonical(value[key])).join(",") + "}";
  }
  return JSON.stringify(value);
}

function shortCode(name) {
  return name.normalize("NFKD").replace(/\p{Mark}/gu, "").toLowerCase().replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "").slice(0, 64).replace(/-$/g, "") || "parte";
}

function describeChange(path) {
  const names = path.split("/").filter(Boolean).map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
  const index = names.findIndex((part) => /^\d+$/.test(part));
  if (index > 0 && ["chainrings", "chainring_shapes", "cassette"].includes(names[index - 1])) {
    const key = names[index - 1] !== "cassette" ? "library.chainring" : "library.sprocket";
    return [text(key, {index:number(Number(names[index]) + 1, 0)}), fieldName(names.at(-1))].join(" · ");
  }
  if (names[0] === "parameters") names.shift();
  return names.slice(-2).map(fieldName).join(" · ");
}

function showValue(value, path) {
  if (value === null || value === undefined) return "—";
  if (typeof value === "boolean") return text(value ? "library.yes" : "library.no");
  if (typeof value === "number") {
    const frameGeometry = path.startsWith("/frame/geometry/");
    const unit = path.endsWith("_deg") || (frameGeometry && path.endsWith("_angle")) ? "°"
      : path.endsWith("_rpm") ? " rpm"
      : path.endsWith("_mm") || frameGeometry || /\/(fork_length|fork_offset|lower_headset_stack|bb_width|bb_od|bb_bore)$/.test(path) ? " mm" : "";
    return number(value, 3) + unit;
  }
  if (Array.isArray(value)) {
    if (value.every((item) => typeof item !== "object" || Number.isFinite(item?.teeth))) {
      return value.map((item) => typeof item === "object" ? text("library.teeth", {count:number(item.teeth, 0)}) : showValue(item, path)).join(", ");
    }
    return plural("library.items", value.length);
  }
  if (typeof value === "object") return value.name && value.revision
    ? text("library.itemRevision", {name:value.name, revision:number(value.revision, 0)})
    : text("library.present");
  if (path.endsWith("/tire_basis")) return ["assumed", "declared", "measured", "imported"].includes(value) ? text("library.basis." + value) : String(value);
  if (path.endsWith("/handlebar_kind")) return ["flat", "drop"].includes(value) ? text("library.kind." + value) : String(value);
  if (path.endsWith("/post_kind")) return ["rigid", "dropper"].includes(value) ? text("library.kind." + value) : String(value);
  return String(value);
}

export function sourceLink(reference, title) {
  let url;
  try { url = new URL(reference); } catch {}
  if (url?.protocol !== "https:" || url.username || url.password) {
    return document.createTextNode(title || reference);
  }
  const link = document.createElement("a");
  link.href = url.href;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  link.textContent = title || url.hostname;
  return link;
}

export function unofficialMark(parent, evidence, sources) {
  parent.querySelector(":scope > .catalog-unofficial")?.remove();
  if (!evidence) return;
  const mark = document.createElement("small");
  mark.className = "catalog-unofficial";
  mark.title = evidence.citations.map(({source, source_id, printed}) => {
    const ref = source ?? sources?.get(source_id);
    return ref ? `${ref.publisher} · ${ref.title} · ${ref.published_on ?? ref.reviewed_on} · ${printed}` : printed;
  }).join("\n");
  bindMessage(mark, "catalogEvidence.unofficial");
  parent.append(mark);
}

const evidenceLabels = {
  "drivetrain.ratios": "catalogEvidence.ratios",
  "drivetrain.first_gear_ratio": "catalogEvidence.first",
  "drivetrain.last_gear_ratio": "catalogEvidence.last",
  "drivetrain.gear_step_percent": "catalogEvidence.step",
  "dimensions_mm.old": "catalogEvidence.old",
  "dimensions_mm.axle_length": "catalogEvidence.axle",
  "dimensions_mm.pulley_axle_spacing": "catalogEvidence.pulley",
};

export function renderCatalogEvidence(details, rows, sources) {
  const entries = rows.flatMap(row => Object.entries(row?.unofficial_values ?? {}).map(([field, evidence]) => ({row, field, evidence})));
  details.hidden = entries.length === 0;
  const content = details.querySelector("ul");
  const signature = JSON.stringify(entries.map(({row, field, evidence}) => [row.id, field, evidence]));
  if (content.dataset.evidence === signature) return;
  content.dataset.evidence = signature;
  content.replaceChildren(...entries.map(({row, field, evidence}) => {
    const item = document.createElement("li");
    const heading = document.createElement("span");
    const label = document.createElement("span");
    if (evidenceLabels[field]) bindMessage(label, evidenceLabels[field]);
    else label.textContent = field;
    if (rows.length > 1) heading.append(`${row.name} · `);
    heading.append(label, ` · ${evidence.citations[0].printed}`);
    unofficialMark(heading, evidence, sources);
    if (evidence.note_only) {
      const note = document.createElement("span");
      bindMessage(note, "catalogEvidence.referenceOnly");
      heading.append(" · ", note);
    }
    const citations = document.createElement("ul");
    for (const {source, source_id, printed} of evidence.citations) {
      const ref = source ?? sources?.get(source_id);
      if (!ref) continue;
      const line = document.createElement("li");
      line.append(sourceLink(ref.url, ref.title), ` · ${ref.publisher} · ${ref.published_on ?? ref.reviewed_on} · ${printed}`);
      citations.append(line);
    }
    item.append(heading, citations);
    return item;
  }));
}

function reviewRow(path, description, evidence) {
  const row = document.createElement("div");
  const label = document.createElement("dt");
  label.textContent = describeChange(path);
  const value = document.createElement("dd");
  value.textContent = description;
  if (evidence) {
    const source = document.createElement("small");
    const note = evidence.note === "Nominal open clip dimensions." ? text("library.clip.nominal") : evidence.note === "Generic chainring study dimensions; mounting, bolt pattern and compatibility are not verified." ? text("library.warning.chainringSet") : evidence.note === "Generic crank envelope only; spindle interface, mounting and compatibility are not verified." ? text("library.warning.crankArms") : evidence.note === "Generic caliper envelope only; shape, mounting and compatibility are not verified." ? text("library.warning.discCaliper") : evidence.note === "Generic boss envelope with nominal 5 mm bore; thread, mounting and compatibility are not verified." ? text("library.warning.accessoryBoss") : evidence.note === "Generic cage based on nominal bottle dimensions; shape, mounting and compatibility are not verified." ? text("library.warning.bottleCage") : evidence.note === "Generic rack load envelope; restraint, capacity and compatibility are not verified." ? text("library.warning.rackLoad") : evidence.note === "Generic cable housing stop envelope; mounting and compatibility are not verified." ? text("library.warning.cableStop") : evidence.note === "Generic cable port envelope; mounting and compatibility are not verified." ? text("library.warning.cablePort") : evidence.note === "Generic hub envelope only; axle interface, endcaps and compatibility are not certified." ? text("library.warning.hub") : evidence.note === "Generic rim envelope; tire and hub compatibility are not certified." ? text("library.warning.rim") : evidence.note === "Extracted from project; not independently verified."
      ? text("library.evidenceExtracted")
      : evidence.note === "Generic unthreaded shell envelope; automatic bore is OD minus 4 mm when omitted. Interface and compatibility are not verified."
        ? text("library.bbShell.note") : evidence.note;
    source.textContent = [text("library.basis." + evidence.basis), evidence.reference, note].filter(Boolean).join(" · ");
    value.append(source);
  }
  row.append(label, value);
  return row;
}

function parameterRows(value, evidence, path = "/parameters") {
  if (value !== null && typeof value === "object") {
    return Object.entries(value).flatMap(([key, item]) =>
      parameterRows(item, evidence, path + "/" + key.replaceAll("~", "~0").replaceAll("/", "~1")));
  }
  return [reviewRow(path, showValue(value, path), evidence[path])];
}

function promotedGeometryChanges(before, after) {
  if (before.frame || !after.frame) return [];
  const original = before.geometry;
  const updated = after.frame.geometry;
  return Object.entries(original).filter(([key, value]) =>
    typeof value === "number" && Number.isFinite(updated[key]) && value !== updated[key]
  ).map(([key, value]) => ({path: "/frame/geometry/" + key, before: value, after: updated[key]}));
}

const referenceFields = new Set([
  "drop_width", "spoke_hole_pcd_lhs_nds", "spoke_hole_pcd_rhs_ds", "flange_offset_lhs_nds", "flange_offset_rhs_ds", "spoke_offset_lhs_nds", "spoke_offset_rhs_ds",
  "mount_hole_spacing", "brake_reach", "rim_width_min", "rim_width_max", "axle_diameter",
  "axle_to_crown", "bb_drop", "bb_width", "bridge_thickness", "chainstay",
  "clamp_diameter", "crown_race_seat", "crown_width", "design_fork_length", "design_fork_offset",
  "drop", "effective_top_tube", "handlebar_mount_outer_diameter", "head_length", "hub_spacing",
  "nominal_width", "offset", "plate_thickness", "reach", "rear_old",
  "supplied_width", "body_od", "relief_id", "thread_length", "thread_minor_diameter",
  "reference_bb_od", "reference_bb_width", "rotor_diameter", "rotor_thickness", "seat_length",
  "seatpost", "stack", "stay_od", "stay_wall", "steerer_upper",
  "uncut_steerer", "wheelbase", "backsweep", "flare", "flare_out",
  "head", "plate_bend", "seat", "upper_frame_bore_nominal", "lower_frame_bore_nominal",
  "upper_steerer_nominal", "crown_race_seat_nominal", "upper_bearing_od_nominal", "lower_bearing_od_nominal", "upper_stack_height",
  "lower_stack_height", "lower_insertion_bore_depth_required", "upper_shis", "lower_shis",
  "chainline", "q_factor", "chainring_pcd_listed_first", "chainring_pcd_listed_second", "chainring_combination", "crank_arm_lengths", "spider_gear_arms", "chainring_offset", "bottom_bracket", "chainring_mount", "drivetrain_configuration",
]);
const referenceQualities = new Set(["metadata", "envelope", "dimensioned", "exact_asset"]);
const referenceDimensionGroups = [["dimensions_mm", "mm"], ["angles_deg", "°"]];
const referenceFieldName = field => referenceFields.has(field)
  ? text("vendor.field." + field) : text("vendor.fieldOther", {field});

function bindVendorReferences(reload) {
  const input = document.getElementById("vendor-search");
  const status = document.getElementById("vendor-status");
  const list = document.getElementById("vendor-results");
  const retry = document.getElementById("vendor-retry");
  const filters = document.getElementById("vendor-filters");
  const filterSummary = filters.querySelector("summary");
  const interfaceFilter = document.getElementById("vendor-interface");
  const dimension = document.getElementById("vendor-dimension");
  const minimum = document.getElementById("vendor-min");
  const maximum = document.getElementById("vendor-max");
  const filterError = document.getElementById("vendor-filter-error");
  const availableDimensions = new Map();
  let data;

  function syncDimensions() {
    const previous = dimension.value;
    availableDimensions.clear();
    for (const [group, unit] of referenceDimensionGroups) {
      const fields = new Set((data?.components ?? []).flatMap(row => Object.keys(row[group] ?? {})));
      for (const field of [...fields].sort()) availableDimensions.set(group + "." + field, {group, unit, field});
    }
    dimension.replaceChildren(localizedOption("vendor.anyDimension", ""), ...[...availableDimensions].map(([key, {field, unit}]) =>
      localizedOption("vendor.dimensionUnit", key, () => ({name:referenceFieldName(field), unit}))));
    if (availableDimensions.has(previous)) dimension.value = previous;
    else minimum.value = maximum.value = "";
  }

  function render() {
    list.replaceChildren();
    retry.hidden = Boolean(data);
    filters.hidden = !data;
    const selected = availableDimensions.get(dimension.value);
    bindMessage(filterSummary, selected || interfaceFilter.value.trim()
      ? "vendor.filtersActive" : "vendor.filters");
    minimum.disabled = maximum.disabled = !selected;
    const low = minimum.valueAsNumber, high = maximum.valueAsNumber;
    const invalid = Boolean(selected && (minimum.validity.badInput || maximum.validity.badInput || low > high));
    filterError.hidden = !invalid;
    bindMessage(filterError, invalid ? "vendor.invalidRange" : null);
    for (const control of [minimum, maximum]) {
      if (invalid) control.setAttribute("aria-invalid", "true");
      else control.removeAttribute("aria-invalid");
    }
    if (!data) { bindMessage(status, "vendor.unavailable"); return; }
    if (invalid) { bindMessage(status, null); return; }
    const normalized = value => value.trim().toLocaleLowerCase(document.documentElement.lang);
    const term = normalized(input.value), interfaceTerm = normalized(interfaceFilter.value);
    const matches = data.components.filter(row => {
      if (!normalized(row.brand + " " + row.name).includes(term)) return false;
      if (interfaceTerm && !Object.values(row.interfaces ?? {}).some(value => normalized(value).includes(interfaceTerm))) return false;
      if (!selected) return true;
      const value = row[selected.group]?.[selected.field];
      return Number.isFinite(value) && (!Number.isFinite(low) || value >= low) && (!Number.isFinite(high) || value <= high);
    });
    bindMessage(status, matches.length ? "vendor.count" : "vendor.empty", () => ({count:number(matches.length, 0)}));
    const sourceById = new Map(data.sources.map(source => [source.id, source]));
    for (const row of matches) {
      const item = document.createElement("li");
      const heading = document.createElement("h4");
      heading.textContent = row.brand + " · " + row.name;
      const quality = document.createElement("p");
      const qualityLabel = document.createElement("span");
      bindMessage(qualityLabel, "vendor.quality." + (referenceQualities.has(row.geometry_quality) ? row.geometry_quality : "unspecified"));
      quality.append(qualityLabel);
      const dimensions = document.createElement("dl");
      for (const [group, unit] of referenceDimensionGroups) {
        for (const [field, value] of Object.entries(row[group] ?? {})) {
          const dt = document.createElement("dt");
          if (referenceFields.has(field)) bindMessage(dt, "vendor.field." + field);
          else bindMessage(dt, "vendor.fieldOther", () => ({field}));
          const dd = document.createElement("dd");
          dd.textContent = number(value, 3) + " " + unit;
          const evidence = row.unofficial_values?.[group + "." + field];
          if (evidence?.note_only === false) unofficialMark(dd, evidence, sourceById);
          const refs = row.field_sources?.[group + "." + field];
          if (Array.isArray(refs) && refs.length) {
            const note = document.createElement("small");
            const titles = refs.map(id => sourceById.get(id)?.title).filter(Boolean).join(", ");
            if (titles) { bindMessage(note, "vendor.fieldSource", () => ({source:titles})); dd.append(document.createTextNode(" "), note); }
          }
          dimensions.append(dt, dd);
        }
      }
      if (Number.isFinite(row.mass_g)) {
        const dt = document.createElement("dt"), dd = document.createElement("dd");
        bindMessage(dt, "vendor.mass"); dd.textContent = number(row.mass_g, 3) + " g"; dimensions.append(dt, dd);
      }
      if (Array.isArray(row.envelope_mm)) {
        const dt = document.createElement("dt"), dd = document.createElement("dd");
        bindMessage(dt, "vendor.envelope"); dd.textContent = row.envelope_mm.map(value => number(value, 3)).join(" × ") + " mm"; dimensions.append(dt, dd);
      }
      for (const [field, value] of Object.entries(row.interfaces ?? {})) {
        const dt = document.createElement("dt"), dd = document.createElement("dd");
        if (field === "rotor_mount") bindMessage(dt, "vendor.rotorMount");
        else if (referenceFields.has(field)) bindMessage(dt, "vendor.field." + field);
        else bindMessage(dt, "vendor.fieldOther", () => ({field}));
        dd.textContent = value; dimensions.append(dt, dd);
      }
      const sources = document.createElement("p");
      const label = document.createElement("span"); bindMessage(label, "vendor.sources"); sources.append(label, document.createTextNode(" "));
      row.source_ids.forEach((id,index) => {
        const source = sourceById.get(id); if (!source) return;
        if (index) sources.append(document.createTextNode(" · "));
        sources.append(sourceLink(source.url, source.title));
      });
      item.append(heading,quality,dimensions,sources);
      if (row.unofficial_values) {
        const details = document.createElement("details");
        const summary = document.createElement("summary");
        bindMessage(summary, "catalogEvidence.details");
        details.append(summary, document.createElement("ul"));
        renderCatalogEvidence(details, [row], sourceById);
        item.append(details);
      }
      list.append(item);
    }
  }
  for (const control of [input, interfaceFilter, minimum, maximum]) control.addEventListener("input", render);
  dimension.addEventListener("change", () => {
    minimum.value = maximum.value = "";
    render();
  });
  retry.addEventListener("click", async () => {
    retry.disabled = true;
    try { set(await reload()); } catch { set(undefined); }
    finally { retry.disabled = false; (data ? input : retry).focus(); }
  });
  function set(value) {
    const ids = Array.isArray(value?.sources) ? new Set(value.sources.map(source => source?.id)) : new Set();
    const valid = value && Array.isArray(value.components) && Array.isArray(value.sources)
      && ids.size === value.sources.length
      && value.sources.every(s => s && typeof s.id === "string" && typeof s.title === "string" && (s.url == null || typeof s.url === "string"))
      && value.components.every(row => row && typeof row.brand === "string" && typeof row.name === "string" && Array.isArray(row.source_ids)
        && (row.geometry_quality == null || referenceQualities.has(row.geometry_quality))
        && (row.mass_g == null || Number.isFinite(row.mass_g))
        && (row.envelope_mm == null || (Array.isArray(row.envelope_mm) && row.envelope_mm.length === 3 && row.envelope_mm.every(Number.isFinite)))
        && (row.interfaces == null || (typeof row.interfaces === "object" && !Array.isArray(row.interfaces) && Object.values(row.interfaces).every(v => typeof v === "string")))
        && row.source_ids.every(id => typeof id === "string" && ids.has(id)) && ["dimensions_mm","angles_deg"].every(group =>
          row[group] == null || (typeof row[group] === "object" && !Array.isArray(row[group]) && Object.values(row[group]).every(Number.isFinite))));
    data = valid ? value : undefined;
    syncDimensions();
    render();
  }
  return set;
}

export function bindComponentLibrary({currentDocument, request, applyDocument, download, reloadReferences, sharedStorage, sharedLabel}) {
  const byId = (id) => document.getElementById(id);
  const setReferences = bindVendorReferences(reloadReferences);
  const dialog = byId("component-library");
  const open = byId("open-component-library");
  const controls = byId("library-fields");
  const close = byId("close-component-library");
  const load = byId("library-load");
  const family = byId("library-family");
  const slot = byId("library-slot");
  const search = byId("library-search");
  const presetSelect = byId("library-preset");
  const preview = byId("library-preview");
  const confirm = byId("library-confirm");
  const review = byId("library-review");
  const saveName = byId("library-save-name");
  const saveId = byId("library-save-id");
  const saveRevision = byId("library-save-revision");
  const file = byId("library-file");
  const exportButton = byId("library-export");
  const exportOriginal = byId("library-export-original");
  const choices = new Map();
  const rememberedSlots = new Map();
  let catalog;
  let personal = [];
  let bindings = new Map();
  let proposal;
  let projectReady = false;
  let busy = false;
  let needsLoad = true;
  let savedLibraryLoaded = false;
  let storageReadable = true;
  let savedText, sharedVersion;
  let writable = !sharedStorage;
  let automaticCode = "";

  function status(message = "") {
    byId("library-status").textContent = message;
  }

  function error(message = "") {
    const box = byId("library-error");
    box.textContent = message;
    box.hidden = !message;
  }

  function storageNotice(message) {
    const note = byId("library-storage-note");
    note.textContent = message;
    note.hidden = !message;
  }

  function syncActions() {
    controls.disabled = busy || needsLoad;
    close.disabled = busy;
    load.hidden = busy || !needsLoad;
    preview.disabled = !choices.has(presetSelect.value) || !slot.value;
    byId("library-save").disabled = !slot.value;
    confirm.disabled = !proposal;
    exportButton.disabled = !personal.length;
    dialog.setAttribute("aria-busy", String(busy));
  }

  function invalidateReview() {
    proposal = undefined;
    review.hidden = true;
    syncActions();
  }

  async function run(action) {
    if (busy) return;
    busy = true;
    error();
    syncActions();
    let focus;
    try {
      focus = await action();
    } catch (failure) {
      status();
      const message = errorMessages.get(failure.message);
      const cable = cableError(failure.message);
      error(message ? text(message) : /^Accessory [a-z][a-z0-9-]{0,31} exceeds the usable tube length\.$/.test(failure.message || "") ? text("library.accessoryBoss.lengthError") : cable.key ? text(cable.key, cable.values) : failure.message?.startsWith("Locked geometry fields cannot change:") ? text("fit.locked") : failure.message);
      focus = byId("library-error");
    } finally {
      busy = false;
      syncActions();
    }
    if (dialog.open) focus?.focus();
  }

  function selectedPreset() {
    return choices.get(presetSelect.value);
  }

  function displayName(preset, personal) {
    if (!personal && preset.id === "generic-hub-front" && preset.revision === 1) return text("library.builtin.hubFront");
    if (!personal && preset.id === "generic-hub-rear" && preset.revision === 1) return text("library.builtin.hubRear");
    if (!personal && preset.id === "generic-rim-622" && preset.revision === 1) return text("library.builtin.rim");
    if (!personal && preset.id === "generic-tire-622" && preset.revision === 1) return text("library.builtin.tire");
    if (!personal && preset.id === "generic-bb-shell" && preset.revision === 1) return text("library.builtin.bbShell");
    if (!personal && preset.id === "generic-power-housing" && preset.revision === 1) return text("library.builtin.powerHousing");
    if (!personal && preset.id === "generic-battery" && preset.revision === 1) return text("library.builtin.battery");
    if (!personal && preset.id === "generic-rack-load" && preset.revision === 1) return text("library.builtin.rackLoad");
    if (!personal && preset.id === "generic-cable-clip" && preset.revision === 1) return text("library.family.cable_clip");
    if (!personal && preset.id === "generic-cable-stop" && preset.revision === 1) return text("library.builtin.cableStop");
    if (!personal && preset.id === "generic-cable-port" && preset.revision === 1) return text("library.builtin.cablePort");
    if (!personal && preset.id === "generic-cable-guide" && preset.revision === 1) return text("library.builtin.cableGuide");
    if (!personal && preset.id === "generic-chainring-set" && preset.revision === 1) return text("library.builtin.chainringSet");
    if (!personal && preset.id === "generic-crank-arms" && preset.revision === 1) return text("library.builtin.crankArms");
    if (!personal && preset.id === "generic-disc-caliper" && preset.revision === 1) return text("library.builtin.discCaliper");
    if (!personal && preset.id === "generic-accessory-boss" && preset.revision === 1) return text("library.builtin.accessoryBoss");
    if (!personal && preset.id === "generic-bottle-cage" && preset.revision === 1) return text("library.builtin.bottleCage");
    if (!personal && preset.id === "generic-bottle" && preset.revision === 1) return text("library.builtin.bottle");
    if (!personal && preset.id === "generic-seat-sleeve" && preset.revision === 1) return text("library.builtin.seatSleeve");
    if (!personal && preset.id === "generic-stay-bridge" && preset.revision === 1) return text("library.builtin.stayBridge");
    if (!personal && preset.id === "generic-rear-dropout-plate" && preset.revision === 1) return text("library.builtin.rearDropout");
    return !personal && preset.id === "generic-frame-bag" && preset.revision === 1
      ? text("library.builtin.frameBag") : preset.name;
  }

  function syncSelection() {
    const choice = selectedPreset();
    const note = byId("library-selection");
    note.textContent = choice
      ? [displayName(choice.preset, choice.personal), text("library.revisionDisplay", {revision:number(choice.preset.revision, 0)}),
        choice.personal && sharedStorage ? sharedLabel("partsScope") : text(choice.personal ? "library.personal" : "library.builtIn"),
        text("library.envelope")].join(" · ")
      : text("library.noMatches");
    const references = new Set(Object.values(choice?.preset.evidence ?? {}).map(item => item.reference).filter(Boolean));
    if (references.size) {
      note.append(document.createElement("br"), text("vendor.sources") + " ");
      [...references].forEach((reference, index) => {
        if (index) note.append(" · ");
        note.append(sourceLink(reference));
      });
    }
    const binding = bindings.get(slot.value);
    byId("library-save-target").textContent = (family.value === "battery" || family.value === "power_housing")
      ? text("library.battery.studyTarget") : text("library.saveTarget", {destination:slotName(slot.value)});
    const bound = byId("library-binding");
    bound.hidden = !binding;
    if (binding) {
      bound.textContent = [text("library.bound"), binding.preset.name,
        text("library.revisionDisplay", {revision:number(binding.preset.revision, 0)}),
        text("library.state." + binding.status)].join(" · ");
    }
    syncActions();
  }

  function updateChoices(preferred = presetSelect.value) {
    choices.clear();
    presetSelect.replaceChildren();
    const language = document.documentElement.lang;
    const term = search.value.trim().toLocaleLowerCase(language);
    for (const [items, isPersonal, label] of [[catalog.presets, false, "library.groupIncluded"], [personal, true, "library.groupPersonal"]]) {
      const group = document.createElement("optgroup");
      group.label = isPersonal && sharedStorage ? sharedLabel("partsScope") : text(label);
      for (const preset of items.filter((item) => item.family === family.value &&
        displayName(item, isPersonal).toLocaleLowerCase(language).includes(term)).sort((a, b) => a.name.localeCompare(b.name, language) || b.revision - a.revision)) {
        const key = keyOf(preset);
        group.append(localizedOption("library.itemRevision", key, () => ({name:displayName(preset, isPersonal), revision:number(preset.revision, 0)})));
        choices.set(key, {preset, personal: isPersonal});
      }
      if (group.children.length) presetSelect.append(group);
    }
    if (choices.has(preferred)) presetSelect.value = preferred;
    syncSelection();
  }

  function updateFamily() {
    const current = catalog.families.find((item) => item.family === family.value);
    const isGuide = current.family === "cable_guide", isPort = current.family === "cable_port", isStop = current.family === "cable_stop";
    const isClip = current.family === "cable_clip";
    const isCable = isGuide || isPort || isStop || isClip;
    const isCage = current.family === "bottle_cage", isBoss = current.family === "accessory_boss";
    const dynamic = current.family === "bottle" || isCage || isBoss || isCable;
    const mounts = isCable ? (currentDocument()?.cables?.guides || []).filter(g => g.kind === current.family.slice(6))
      : dynamic ? (currentDocument()?.accessories || []).filter(m => isBoss || m.equipment === (isCage ? "cage" : "bottle")) : [];
    const prefix = isCable ? current.family + ":" : isBoss ? "accessory_boss:" : isCage ? "accessory_cage:" : "accessory_mount:";
    const slots = dynamic ? mounts.map(m => prefix + m.id) : current.slots;
    slot.replaceChildren(...(dynamic
      ? mounts.map(m => new Option(m.id + " · " + m.tube.replaceAll("_", " "), prefix + m.id))
      : slots.map(id => id === "seat_sleeve" ? localizedOption("library.slot.seatSleeveUpper", id) : families.has(id) ? localizedOption("library.family." + id, id) : new Option(id, id))));
    if (current.study_slot) slot.append(new Option(text("library.battery.studyTarget"), ""));
    if (dynamic) {
      slot.prepend(new Option(text(mounts.length ? (isClip ? "library.cableClip.choose" : isStop ? "library.cableStop.choose" : isPort ? "library.cablePort.choose" : isGuide ? "library.cableGuide.choose" : isBoss ? "library.accessoryBoss.choose" : isCage ? "library.bottleCage.choose" : "library.bottle.choose") : (isClip ? "library.cableClip.noTarget" : isStop ? "library.cableStop.noTarget" : isPort ? "library.cablePort.noTarget" : isGuide ? "library.cableGuide.noTarget" : isBoss ? "library.accessoryBoss.noTarget" : isCage ? "library.bottleCage.noTarget" : "library.bottle.noTarget")), ""));
      slot.value = "";
    }
    if (slots.includes(rememberedSlots.get(current.family))) slot.value = rememberedSlots.get(current.family);
    byId("library-slot-label").hidden = !dynamic && slots.length === 1;
    family.parentElement.classList.toggle("wide", !dynamic && slots.length === 1);
    updateChoices();
  }

  function mergePresets(additions) {
    const known = new Map(catalog.presets.map((preset) => [keyOf(preset), preset]));
    const next = [...personal];
    for (const preset of personal) known.set(keyOf(preset), preset);
    for (const preset of additions) {
      const key = keyOf(preset);
      if (known.has(key)) {
        if (canonical(known.get(key)) !== canonical(preset)) {
          throw new Error(text("library.conflict", {id:preset.id, revision:number(preset.revision, 0)}));
        }
        continue;
      }
      known.set(key, preset);
      next.push(preset);
    }
    return next;
  }

  async function validateLibrary(library) {
    return (await request("component.validate_library", {library})).library;
  }

  async function validateMerged(presets) {
    await validateLibrary(collection([...catalog.presets, ...presets]));
  }

  async function readSavedLibrary() {
    if (sharedStorage) {
      const stored = await sharedStorage();
      sharedVersion = stored.version;
      personal = stored.library?.presets ?? [];
      return;
    }
    try {
      savedText = localStorage.getItem(storageKey);
      if (savedText !== null) {
        const saved = await validateLibrary(JSON.parse(savedText));
        const next = mergePresets(saved.presets);
        await validateMerged(next);
        personal = next;
      }
    } catch (failure) {
      if (failure instanceof CoreUnavailableError) throw failure;
      storageReadable = false;
      exportOriginal.hidden = typeof savedText !== "string";
      storageNotice(text("library.storageRead"));
    }
  }

  async function saveCollection(next) {
    await validateMerged(next);
    if (sharedStorage) {
      if (!writable) return false;
      const stored = await sharedStorage(collection(next), sharedVersion);
      sharedVersion = stored.version;
      personal = stored.library.presets;
      return true;
    }
    personal = next;
    const encoded = JSON.stringify(collection(next));
    try {
      const persist = () => {
        if (!storageReadable || localStorage.getItem(storageKey) !== savedText) throw new Error();
        localStorage.setItem(storageKey, encoded);
        savedText = encoded;
      };
      if (navigator.locks) await navigator.locks.request(storageKey, persist);
      else persist();
      storageNotice("");
      return true;
    } catch {
      storageNotice(text("library.storageWrite"));
      return false;
    }
  }

  async function ensurePresets() {
    if (!catalog) {
      catalog = await request("component.library", {});
      family.replaceChildren(...catalog.families.map(({family: id, label}) =>
        families.has(id) ? localizedOption("library.family." + id, id) : new Option(label ?? id, id)));
    }
    if (!savedLibraryLoaded || sharedStorage) {
      await readSavedLibrary();
      savedLibraryLoaded = true;
    }
  }

  function loadForProject() {
    return run(async () => {
      status(text("library.loading"));
      await ensurePresets();
      const inspection = await request("component.inspect", {document: currentDocument()});
      bindings = new Map(inspection.bindings.map((binding) => [binding.slot, binding]));
      needsLoad = false;
      updateFamily();
      status();
      return family;
    });
  }

  open.addEventListener("click", () => {
    invalidateReview();
    needsLoad = true;
    dialog.showModal();
    loadForProject();
  });
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
  load.addEventListener("click", loadForProject);
  family.addEventListener("change", () => {
    invalidateReview();
    updateFamily();
  });
  slot.addEventListener("change", () => {
    rememberedSlots.set(family.value, slot.value);
    invalidateReview();
    syncSelection();
  });
  search.addEventListener("input", () => {
    invalidateReview();
    updateChoices();
  });
  presetSelect.addEventListener("change", () => {
    invalidateReview();
    syncSelection();
  });

  preview.addEventListener("click", () => run(async () => {
    invalidateReview();
    status(text("library.checking"));
    const choice = selectedPreset();
    const base = currentDocument();
    const destination = slot.value;
    const result = await request("component.apply", {document: base, slot: destination, preset: choice.preset});
    proposal = result.changes.length ? {base, document: result.document} : undefined;
    byId("library-review-target").textContent =
      [slotName(destination), displayName(choice.preset, choice.personal),
        text("library.revisionDisplay", {revision:number(choice.preset.revision, 0)})].join(" · ");
    const warnings = byId("library-warnings");
    warnings.replaceChildren(...result.warnings.map((warning) => {
      const item = document.createElement("li");
      const message = typeof warning === "string" ? warning : warning.message;
      const key = warningsByMessage.get(message);
      item.textContent = key ? text(key) : message;
      return item;
    }));
    warnings.hidden = !warnings.children.length;
    const guideId = /^cable_(guide|port|stop|clip):/.test(destination) ? destination.split(":",2)[1] : null;
    const beforeGuide = guideId && base.cables?.guides?.find(guide => guide.id === guideId);
    const afterGuide = guideId && result.document.cables?.guides?.find(guide => guide.id === guideId);
    const guideChanges = beforeGuide && afterGuide ? ["length_mm", "width_mm", "opening_mm"]
      .filter(field => beforeGuide[field] !== afterGuide[field])
      .map(field => ({path:"/parameters/" + field, before:beforeGuide[field], after:afterGuide[field]})) : [];
    const visibleChanges = [
      ...promotedGeometryChanges(base, result.document), ...guideChanges,
      ...result.changes.filter(({path}) => !(guideId && path === "/cables/guides") && !projectMetadata.has(path) &&
        !path.startsWith("/component_presets") && !path.startsWith("/frame/evidence/")),
    ];
    const rows = visibleChanges.map(({path, before, after}) => {
      const description = before === null && after && typeof after === "object" && !Array.isArray(after)
        ? text("library.addedAssembly") : text("library.fromTo", {before:showValue(before, path), after:showValue(after, path)});
      return reviewRow(path, description);
    });
    if (result.changes.some(({path}) => path.startsWith("/component_presets"))) {
      rows.push(reviewRow("/component_presets", text("library.fromTo", {
        before:showValue(base.component_presets?.[destination], ""), after:showValue(choice.preset, ""),
      })));
    }
    byId("library-changes").replaceChildren(...rows);
    byId("library-parameters-details").open = false;
    byId("library-parameters").replaceChildren(...parameterRows(choice.preset.parameters, choice.preset.evidence));
    status(proposal ? "" : text("library.alreadyMatches"));
    review.hidden = false;
    return byId("library-review-title");
  }));

  confirm.addEventListener("click", async () => {
    if (busy || !proposal) return;
    if (!projectReady || proposal.base !== currentDocument()) {
      invalidateReview();
      error(text("library.projectChanged"));
      byId("library-error").focus();
      return;
    }
    busy = true;
    error();
    status(text("library.applying"));
    syncActions();
    try {
      await applyDocument(proposal.document, () => {
        invalidateReview();
        dialog.close();
        open.focus();
      }, (failure) => {
        if (!dialog.open) dialog.showModal();
        status();
        error(failure.message);
        byId("library-error").focus();
      });
    } finally {
      busy = false;
      syncActions();
    }
  });

  saveName.addEventListener("input", () => {
    if (!saveId.value || saveId.value === automaticCode) {
      automaticCode = shortCode(saveName.value);
      saveId.value = saveName.value.trim() ? automaticCode : "";
    }
  });
  byId("library-save-form").addEventListener("submit", (event) => {
    event.preventDefault();
    run(async () => {
      status(text("library.saving"));
      const {preset} = await request("component.extract", {
        document: currentDocument(), slot: slot.value, id: saveId.value.trim(), name: saveName.value.trim(),
        revision: saveRevision.valueAsNumber,
      });
      const next = mergePresets([preset]);
      const persisted = await saveCollection(next);
      invalidateReview();
      search.value = "";
      updateChoices(keyOf(preset));
      status(sharedStorage && persisted ? sharedLabel("partSaved")
        : persisted ? text("library.saved") : text("library.inTab"));
      return byId("library-status");
    });
  });
  byId("library-import").addEventListener("click", () => file.click());
  file.addEventListener("change", () => {
    const selected = file.files[0];
    file.value = "";
    if (!selected) return;
    run(async () => {
      let parsed;
      try {
        parsed = JSON.parse(await selected.text());
      } catch {
        throw new Error(text("library.invalidJson"));
      }
      status(text("library.checkingFile"));
      const incoming = await validateLibrary(parsed);
      const next = mergePresets(incoming.presets);
      const count = next.length - personal.length;
      const persisted = await saveCollection(next);
      invalidateReview();
      updateChoices();
      status(count === 0 ? text("library.alreadyInLibrary") : text("library.importedResult", {
        added:plural("library.imported", count), local:persisted ? "" : text("library.addedInTab"),
      }));
      return byId("library-status");
    });
  });
  exportButton.addEventListener("click", () => {
    download(JSON.stringify(collection(personal), null, 2) + "\n", "application/json", "bikecraft-libreria.json");
    status(text("library.exported"));
  });
  exportOriginal.addEventListener("click", () => {
    download(savedText, "application/json", "bikecraft-libreria-originale.json");
    status(text("library.exportedOriginal"));
  });

  return {
    dialog, setReferences,
    setWritable(value) {
      writable = value;
      byId("library-save-details").hidden = !value;
      byId("library-import").hidden = !value;
      if (sharedStorage) byId("library-file-details").querySelector("p").hidden = true;
    },
    async studyPresets(family) {
      await ensurePresets();
      return [...catalog.presets, ...personal].filter(preset => preset.family === family);
    },
    setReady(ready) {
      projectReady = ready;
      open.disabled = !ready;
    },
  };
}
