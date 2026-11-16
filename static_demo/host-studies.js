/*
 * BikeCraft online: portable study documents without a host service.
 *
 * Browser ports of bikecraft.tandem_document, bikecraft.bakfiets_document,
 * bikecraft.power_unit_document and the inspection half of
 * bikecraft.beam_study. The envelope rules are checked here; the frame
 * document and every study parameter are validated and resolved by the
 * WebAssembly core (document.normalize, project.tandem, project.bakfiets,
 * project.power_unit, component.validate, assembly.solve).
 *
 * Scope: these files describe the inputs of a study. Generating CAD from them
 * is not part of the online edition; the self-hosted and desktop editions
 * re-validate a study when they open it and run their own CAD preflight.
 */

export class StudyError extends Error {
  constructor(message) {
    super(message);
    this.status = 422;
  }
}

function fail(message) {
  throw new StudyError(message);
}

function plain(value) {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function has(record, key) {
  return Object.prototype.hasOwnProperty.call(record, key);
}

function sameKeys(record, expected) {
  const keys = Object.keys(record);
  return keys.length === expected.length && expected.every((key) => has(record, key));
}

function number(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function positive(record, key, label) {
  if (!number(record[key]) || record[key] <= 0) fail(`${label}: ${key} must be a positive number`);
  return record[key];
}

function axis(value, label) {
  if (value === undefined) return null;
  if (!Array.isArray(value) || value.length !== 3 || !value.every(number)) fail(`${label} axis must be finite`);
  if (!(Math.hypot(...value) > 1e-9)) fail(`${label} axis must be non-degenerate`);
  return [...value];
}

function envelope(payload, kind, label, required, optional) {
  if (!plain(payload)) fail(`Invalid ${label} study document`);
  for (const key of Object.keys(payload)) {
    if (!required.includes(key) && !optional.includes(key)) fail(`Invalid ${label} study document: unexpected field ${key}`);
  }
  for (const key of required) {
    if (!has(payload, key)) fail(`Invalid ${label} study document: missing field ${key}`);
  }
  if (!Number.isInteger(payload.study_document_version) || payload.study_document_version !== 1) {
    fail(`Unsupported ${label} study document version`);
  }
  if (payload.kind !== kind) fail(`Invalid ${label} study document: wrong kind`);
  if (!plain(payload.configuration)) fail(`Invalid ${label} study document: configuration must be an object`);
}

async function normalize(document, run) {
  return (await run("document.normalize", { document })).document;
}

// A study envelope stores an explicit frame document: no assembly, no legacy
// bare geometry.
async function storedFrame(document, label, run) {
  if (!plain(document) || has(document, "assembly_version") || !has(document, "schema_version")) {
    fail(`Invalid ${label} study document: a frame document is required`);
  }
  return normalize(document, run);
}

async function openFrame(document, message, run) {
  if (plain(document) && has(document, "assembly_version")) fail(message);
  return normalize(document, run);
}

function completeConfiguration(stored, resolved, message) {
  if (!sameKeys(stored, Object.keys(resolved))) fail(message);
}

// --- Tandem -------------------------------------------------------------------

const TANDEM_PROFILES = ["nominal-planar-v1", "nominal-planar-tandem-rear-bb-v1"];

async function solveTandem(document, configuration, run) {
  const result = await run("project.tandem", {
    document,
    ...(configuration === null || configuration === undefined ? {} : { configuration }),
  });
  if (!has(result, "frame_connectivity")) fail("Tandem CAD requires a native core with frame connectivity support");
  if (result.frame_connectivity === null) {
    fail("Tandem CAD study supports a straight diamond or supported step-through front without custom tubes, sleeves, rear triangle or unsupported hosts");
  }
  return result;
}

function tandemRearBb(value) {
  if (value === undefined || value === null) return null;
  if (!plain(value) || !sameKeys(value, ["width_mm", "outer_diameter_mm", "bore_diameter_mm"])) {
    fail("Invalid tandem rear bottom-bracket shell");
  }
  const shell = {
    width_mm: positive(value, "width_mm", "Rear bottom-bracket"),
    outer_diameter_mm: positive(value, "outer_diameter_mm", "Rear bottom-bracket"),
    bore_diameter_mm: positive(value, "bore_diameter_mm", "Rear bottom-bracket"),
  };
  if (shell.bore_diameter_mm >= shell.outer_diameter_mm) {
    fail("Rear bottom-bracket bore must be smaller than its outer diameter");
  }
  return shell;
}

/** POST /api/tandem-document */
export async function tandemDocument(payload, run) {
  if (sameKeys(payload, ["study"])) {
    const source = payload.study;
    envelope(source, "tandem", "tandem",
      ["study_document_version", "kind", "cad_profile", "document", "configuration"], ["rear_bb"]);
    if (!TANDEM_PROFILES.includes(source.cad_profile)) fail("Invalid tandem study document: unknown CAD profile");
    const rearBb = tandemRearBb(source.rear_bb);
    if ((source.cad_profile === TANDEM_PROFILES[1]) !== (rearBb !== null)) {
      fail("Rear bottom-bracket profile and dimensions must be specified together");
    }
    const document = await storedFrame(source.document, "tandem", run);
    const result = await solveTandem(document, source.configuration, run);
    completeConfiguration(source.configuration, result.configuration,
      "Tandem study configuration must contain every resolved field");
    return {
      study: {
        study_document_version: 1,
        kind: "tandem",
        cad_profile: source.cad_profile,
        document,
        configuration: result.configuration,
        ...(rearBb ? { rear_bb: rearBb } : {}),
      },
    };
  }
  if (sameKeys(payload, ["document", "configuration"])) {
    const document = await openFrame(payload.document,
      "Tandem CAD study requires a frame document, not an assembly", run);
    const result = await solveTandem(document, payload.configuration, run);
    return {
      study: {
        study_document_version: 1,
        kind: "tandem",
        cad_profile: TANDEM_PROFILES[0],
        document,
        configuration: result.configuration,
      },
    };
  }
  fail("Documento tandem non valido.");
}

// --- Long john (bakfiets) -----------------------------------------------------

const BAKFIETS_PROFILES = ["nominal-long-john-v1", "nominal-long-john-bucket-v1", "nominal-long-john-tie-v1"];

function bucketWall(value) {
  if (value === undefined || value === null) return null;
  if (!number(value) || value < 0.5 || value > 30) fail("Invalid bucket wall thickness");
  return value;
}

async function solveBakfiets(document, configuration, handlebarDeg, wall, run) {
  const result = await run("project.bakfiets", {
    document,
    handlebar_deg: handlebarDeg,
    ...(configuration === null || configuration === undefined ? {} : { configuration }),
  });
  if (result.state !== "solved" || result.pose === null || result.pose === undefined) {
    fail("Cargo steering pose is unreachable or singular");
  }
  if (result.frame_connectivity === null || result.frame_connectivity === undefined) {
    fail("Cargo CAD requires a native core with frame connectivity support");
  }
  if (wall !== null) {
    // Same interior check the CAD compiler applies to the open bucket.
    const lower = result.neutral.bucket_min_mm;
    const upper = result.neutral.bucket_max_mm;
    const [length, width, height] = upper.map((value, index) => value - lower[index]);
    if (2 * wall >= Math.min(length, width) || wall >= height) fail("Cargo bucket wall leaves no interior");
  }
  return result;
}

function tieRodInterfaces(value) {
  if (value === undefined || value === null) return null;
  if (!plain(value)) fail("Invalid tie-rod interface parameters");
  const allowed = ["pin_axis", "outer_diameter_mm", "bore_diameter_mm", "width_mm"];
  if (Object.keys(value).some((key) => !allowed.includes(key))) fail("Invalid tie-rod interface parameters");
  const eye = {
    pin_axis: axis(value.pin_axis, "Tie-rod pin") ?? [0, 0, 1],
    outer_diameter_mm: positive(value, "outer_diameter_mm", "Tie-rod eye"),
    bore_diameter_mm: positive(value, "bore_diameter_mm", "Tie-rod eye"),
    width_mm: positive(value, "width_mm", "Tie-rod eye"),
  };
  if (eye.bore_diameter_mm >= eye.outer_diameter_mm) fail("Tie-rod eye bore must be smaller than the outer diameter");
  return eye;
}

function bakfietsStudy(profile, wall, eye, document, result) {
  return {
    study: {
      study_document_version: 1,
      kind: "bakfiets",
      cad_profile: profile,
      ...(wall === null ? {} : { bucket_wall_mm: wall }),
      ...(eye === null ? {} : { tie_rod_interfaces: eye }),
      document,
      configuration: result.configuration,
      handlebar_deg: result.handlebar_deg,
    },
  };
}

/** POST /api/bakfiets-document */
export async function bakfietsDocument(payload, run) {
  if (sameKeys(payload, ["study"])) {
    const source = payload.study;
    envelope(source, "bakfiets", "cargo",
      ["study_document_version", "kind", "cad_profile", "document", "configuration", "handlebar_deg"],
      ["bucket_wall_mm", "tie_rod_interfaces"]);
    if (!BAKFIETS_PROFILES.includes(source.cad_profile)) fail("Invalid cargo study document: unknown CAD profile");
    if (!number(source.handlebar_deg)) fail("Cargo handlebar angle must be a finite number");
    const wall = bucketWall(source.bucket_wall_mm);
    const eye = tieRodInterfaces(source.tie_rod_interfaces);
    if ((source.cad_profile === BAKFIETS_PROFILES[1]) !== (wall !== null)) {
      fail("Cargo profile and bucket wall must be specified together");
    }
    if (source.cad_profile === BAKFIETS_PROFILES[2]) {
      if (eye === null) fail("Tie-rod interface profile requires explicit eye parameters");
      if (wall !== null) fail("Tie-rod interface profile does not support a cargo bucket");
    } else if (eye !== null) fail("Tie-rod interface parameters require the tie-rod profile");
    const document = await storedFrame(source.document, "cargo", run);
    const result = await solveBakfiets(document, source.configuration, source.handlebar_deg, wall, run);
    completeConfiguration(source.configuration, result.configuration,
      "Cargo study configuration must contain every resolved field");
    return bakfietsStudy(source.cad_profile, wall, eye, document, result);
  }
  if (sameKeys(payload, ["document", "configuration", "handlebar_deg"])
      || sameKeys(payload, ["document", "configuration", "handlebar_deg", "bucket_wall_mm"])) {
    const document = await openFrame(payload.document,
      "Cargo CAD study requires a frame document, not an assembly", run);
    const wall = bucketWall(payload.bucket_wall_mm);
    const result = await solveBakfiets(document, payload.configuration, payload.handlebar_deg, wall, run);
    return bakfietsStudy(wall === null ? BAKFIETS_PROFILES[0] : BAKFIETS_PROFILES[1], wall, null, document, result);
  }
  fail("Documento cargo non valido.");
}

// --- Motor, gearbox and battery -------------------------------------------------

async function validatedPreset(preset, family, message, run) {
  const checked = (await run("component.validate", { preset })).preset;
  if (checked.family !== family) fail(message);
  return checked;
}

function battery(preset, run) {
  return validatedPreset(preset, "battery", "Expected a battery envelope preset", run);
}

function housing(preset, run) {
  return validatedPreset(preset, "power_housing", "Expected a power-unit housing envelope preset", run);
}

function differs(configuration, preset) {
  return Object.entries(preset.parameters).some(([key, value]) => configuration[key] !== value);
}

function checkBattery(configuration, preset) {
  if (configuration.battery_mount === "none") fail("A battery preset requires an active battery mount");
  if (differs(configuration, preset)) {
    fail("Battery dimensions differ from the preset; remove the binding or reapply the preset");
  }
}

function checkHousing(configuration, preset) {
  if (differs(configuration, preset)) {
    fail("Housing dimensions differ from the preset; remove the binding or reapply the preset");
  }
}

function mountingSupport(value) {
  if (value === undefined || value === null) return null;
  if (!plain(value)) fail("Invalid mounting support");
  const allowed = ["plate_length_mm", "plate_height_mm", "plate_thickness_mm", "hole_diameter_mm", "hole_axis"];
  if (Object.keys(value).some((key) => !allowed.includes(key))) fail("Invalid mounting support");
  const support = {
    plate_length_mm: positive(value, "plate_length_mm", "Mounting support"),
    plate_height_mm: positive(value, "plate_height_mm", "Mounting support"),
    plate_thickness_mm: positive(value, "plate_thickness_mm", "Mounting support"),
    hole_diameter_mm: positive(value, "hole_diameter_mm", "Mounting support"),
    hole_axis: axis(value.hole_axis, "Mounting hole") ?? [0, 1, 0],
  };
  if (support.hole_diameter_mm >= Math.min(support.plate_length_mm, support.plate_height_mm)) {
    fail("Mounting hole diameter does not fit the plate");
  }
  return support;
}

function optionalPreset(value, label) {
  if (value === undefined || value === null) return null;
  if (!plain(value)) fail(`Invalid power-unit study document: ${label} must be an object`);
  return value;
}

function powerStudy(document, configuration, batteryPreset, housingPreset, support) {
  return {
    study_document_version: 1,
    kind: "power_unit",
    document,
    configuration,
    ...(batteryPreset ? { battery_preset: batteryPreset } : {}),
    ...(housingPreset ? { housing_preset: housingPreset } : {}),
    ...(support ? { mounting_support: support } : {}),
  };
}

async function loadPowerUnit(source, run) {
  envelope(source, "power_unit", "power-unit",
    ["study_document_version", "kind", "document", "configuration"],
    ["battery_preset", "housing_preset", "mounting_support"]);
  let batteryPreset = optionalPreset(source.battery_preset, "battery_preset");
  let housingPreset = optionalPreset(source.housing_preset, "housing_preset");
  const support = mountingSupport(source.mounting_support);
  if (!plain(source.document) || (!has(source.document, "assembly_version") && !has(source.document, "schema_version"))) {
    fail("Invalid power-unit study document: a frame or assembly document is required");
  }
  const document = await normalize(source.document, run);
  const result = await run("project.power_unit", { document, configuration: source.configuration });
  completeConfiguration(source.configuration, result.configuration,
    "Power-unit study configuration must contain every resolved field");
  if (batteryPreset) {
    batteryPreset = await battery(batteryPreset, run);
    checkBattery(result.configuration, batteryPreset);
  }
  if (housingPreset) {
    housingPreset = await housing(housingPreset, run);
    checkHousing(result.configuration, housingPreset);
  }
  return { document, configuration: result.configuration, batteryPreset, housingPreset, support };
}

/** POST /api/power-unit-document */
export async function powerUnitDocument(payload, run) {
  if (sameKeys(payload, ["study"])) {
    const study = await loadPowerUnit(payload.study, run);
    return { study: powerStudy(study.document, study.configuration, study.batteryPreset, study.housingPreset, study.support) };
  }
  if (sameKeys(payload, ["study", "preset"])) {
    const study = await loadPowerUnit(payload.study, run);
    const preset = await battery(payload.preset, run);
    const configuration = { ...study.configuration, ...preset.parameters };
    checkBattery(configuration, preset);
    const result = await run("project.power_unit", { document: study.document, configuration });
    return { study: powerStudy(study.document, result.configuration, preset, study.housingPreset, study.support) };
  }
  if (sameKeys(payload, ["study", "housing_preset"])) {
    const study = await loadPowerUnit(payload.study, run);
    const preset = await housing(payload.housing_preset, run);
    const configuration = { ...study.configuration, ...preset.parameters };
    const result = await run("project.power_unit", { document: study.document, configuration });
    return { study: powerStudy(study.document, result.configuration, study.batteryPreset, preset, study.support) };
  }
  const allowed = ["document", "configuration", "battery_preset", "housing_preset"];
  if (has(payload, "document") && has(payload, "configuration") && Object.keys(payload).every((key) => allowed.includes(key))) {
    const document = await normalize(payload.document, run);
    const request = { document };
    if (payload.configuration !== null) request.configuration = payload.configuration;
    const result = await run("project.power_unit", request);
    let batteryPreset = payload.battery_preset ?? null;
    let housingPreset = payload.housing_preset ?? null;
    if (batteryPreset !== null) {
      batteryPreset = await battery(batteryPreset, run);
      checkBattery(result.configuration, batteryPreset);
    }
    if (housingPreset !== null) {
      housingPreset = await housing(housingPreset, run);
      checkHousing(result.configuration, housingPreset);
    }
    return { study: powerStudy(document, result.configuration, batteryPreset, housingPreset, null) };
  }
  fail("Documento motore e batteria non valido.");
}

// --- Beam ----------------------------------------------------------------------
// Opening a beam study validates its reference assembly and reports what the
// study declares: members, datums, nominal connections and, when declared, the
// rear plates and axle. Building the CAD model is a separate request
// (/api/beam-build) that this edition does not serve.

const BEAM_PROFILES = ["explicit-tube-graph-v1", "explicit-tube-graph-rear-v1"];
const BEAM_MOUNTED = ["front_end", "drivetrain", "rider", "brakes", "mass_properties", "cargo", "cables", "rack", "pump", "fenders"];
const BEAM_LIMITS = [
  "Only the declared head shell, BB shell, extra tubes and optional rear support are modeled; no standard seat tube, top/down tube, standard rear stays, seatpost or wheel bodies.",
  null,
  "No fit, collision, weld, miter or construction qualification is modeled.",
  "Separate hollow tubes may overlap; nominal graph links do not certify physical contact or strength.",
];

function between(record, key, minimum, maximum, label, inclusiveMaximum = false) {
  const value = record[key];
  if (!number(value) || value <= minimum || (inclusiveMaximum ? value > maximum : value >= maximum)) {
    fail(`${label}: ${key} is out of range`);
  }
  return value;
}

function empty(value) {
  return value === undefined || value === null
    || (Array.isArray(value) ? value.length === 0 : plain(value) && Object.keys(value).length === 0);
}

function beamRearSupport(value) {
  if (value === undefined || value === null) return null;
  if (!plain(value) || !sameKeys(value, ["dropouts", "axle_diameter_mm", "axle_length_mm", "connections"])) {
    fail("Invalid beam rear support");
  }
  const plates = value.dropouts;
  const plateKeys = ["left_reference_y_mm", "drive_reference_y_mm", "plate_length_mm", "plate_height_mm",
    "plate_thickness_mm", "hole_diameter_mm"];
  if (!plain(plates) || !sameKeys(plates, plateKeys)) fail("Invalid beam dropouts");
  const dropouts = {
    left_reference_y_mm: between(plates, "left_reference_y_mm", 0, 200, "Beam dropouts"),
    drive_reference_y_mm: between(plates, "drive_reference_y_mm", -200, 0, "Beam dropouts"),
    plate_length_mm: between(plates, "plate_length_mm", 5, 200, "Beam dropouts"),
    plate_height_mm: between(plates, "plate_height_mm", 5, 200, "Beam dropouts"),
    plate_thickness_mm: between(plates, "plate_thickness_mm", 0, 40, "Beam dropouts"),
    hole_diameter_mm: between(plates, "hole_diameter_mm", 1, 40, "Beam dropouts"),
  };
  if (!Array.isArray(value.connections) || value.connections.length < 2 || value.connections.length > 16) {
    fail("Beam rear support needs 2 to 16 connections");
  }
  const connections = value.connections.map((connection) => {
    if (!plain(connection) || !sameKeys(connection, ["member", "endpoint", "side"])
        || typeof connection.member !== "string" || !/^[a-z][a-z0-9-]{0,23}$/.test(connection.member)
        || !["start", "end"].includes(connection.endpoint) || !["left", "drive"].includes(connection.side)) {
      fail("Invalid beam rear connection");
    }
    return { member: connection.member, endpoint: connection.endpoint, side: connection.side };
  });
  return {
    dropouts,
    axle_diameter_mm: between(value, "axle_diameter_mm", 1, 40, "Beam rear support"),
    axle_length_mm: between(value, "axle_length_mm", 0, 500, "Beam rear support", true),
    connections,
  };
}

function beamReference(assembly) {
  if (empty(assembly.seating) || empty(assembly.seating.independent_fit_datum)) {
    fail("Beam study requires an independent saddle reference");
  }
  if (BEAM_MOUNTED.some((key) => assembly[key] !== undefined && assembly[key] !== null)
      || !empty(assembly.accessories) || !empty(assembly.component_presets)) {
    fail("Beam study does not support mounted components other than the independent saddle reference");
  }
  const spec = assembly.frame.geometry;
  const topology = spec.topology;
  if (empty(topology) || !topology.omit_top_tube || !topology.omit_down_tube || (topology.extra_tubes ?? []).length < 2) {
    fail("Beam study requires omitted standard top/down tubes and at least two declared extra tubes");
  }
  if (!empty(spec.rear_triangle) || !empty(spec.seat_sleeve) || !empty(spec.seat_sleeve_lower) || !empty(spec.tube_overrides)) {
    fail("Beam study does not support rear triangle, sleeves or custom standard tubes");
  }
  if (!empty(assembly.frame.appearance)) fail("Beam study does not support frame appearance or decals");
  const joints = topology.joints ?? [];
  const members = new Set(topology.extra_tubes.map((tube) => tube.id));
  const allowed = new Set(["head_tube", "bb_shell", "rear_axle", ...members, ...joints.map((joint) => `joint:${joint.id}`)]);
  for (const tube of topology.extra_tubes) {
    for (const endpoint of [tube.start, tube.end]) {
      if (!allowed.has(endpoint.tube)) fail(`Beam study does not support host ${endpoint.tube}`);
    }
  }
  for (const joint of joints) {
    if (!empty(joint.host) && !members.has(joint.host.tube) && !["head_tube", "bb_shell"].includes(joint.host.tube)) {
      fail(`Beam study does not support joint host ${joint.host.tube}`);
    }
  }
  return spec;
}

function beamRearGeometry(support, spec, rearAxle, extras) {
  const plates = support.dropouts;
  const half = spec.rear_old / 2;
  if (Math.abs(plates.left_reference_y_mm - half) > 1e-7 || Math.abs(plates.drive_reference_y_mm + half) > 1e-7) {
    fail("Beam dropout inner faces must match the declared rear OLD");
  }
  if (plates.hole_diameter_mm - support.axle_diameter_mm < 0.2 - 1e-9) {
    fail("Beam axle requires at least 0.2 mm diametral clearance in the holes");
  }
  if (support.axle_length_mm < spec.rear_old + 2 * plates.plate_thickness_mm) fail("Beam axle must span both dropout plates");
  if (plates.hole_diameter_mm >= plates.plate_height_mm || plates.hole_diameter_mm >= plates.plate_length_mm) {
    fail("Axle slot must remain inside the plate");
  }
  const depths = { left: half - plates.left_reference_y_mm, drive: half + plates.drive_reference_y_mm };
  const dropouts = {
    carrier_origin_mm: [rearAxle[0], 0, rearAxle[2]],
    rear_axle_mm: rearAxle,
    old_mm: spec.rear_old,
    left_reference_y_mm: plates.left_reference_y_mm,
    drive_reference_y_mm: plates.drive_reference_y_mm,
    reference_spacing_mm: plates.left_reference_y_mm - plates.drive_reference_y_mm,
    slider_position_mm: 0,
    slider_min_mm: 0,
    slider_max_mm: 0,
    mode: "fixed",
    plate_length_mm: plates.plate_length_mm,
    plate_height_mm: plates.plate_height_mm,
    plate_thickness_mm: plates.plate_thickness_mm,
    axle_diameter_mm: plates.hole_diameter_mm,
    hub_seat_diameter_mm: null,
    hub_seat_status: "unknown",
    hub_seat_recess_depth_mm: { left: null, drive: null },
    hub_seat_plane_gap_mm: { left: Math.max(0, -depths.left), drive: Math.max(0, -depths.drive) },
    interface_check: {
      axle_hole_diameter_mm: plates.hole_diameter_mm,
      wheel_axle_diameter_mm: null,
      axle_status: "unknown",
      hub_seat_fit: "unknown",
      note: "Diameter comparison only; axle standard, threads and hub endcap fit are not certified.",
    },
  };
  const members = new Map(extras.map((tube) => [tube.id, tube]));
  const seen = new Set();
  const sides = new Set();
  const connections = support.connections.map((connection) => {
    const key = `${connection.member} ${connection.endpoint}`;
    if (seen.has(key) || !members.has(connection.member)) {
      fail("Beam rear connections must reference distinct existing tube endpoints");
    }
    seen.add(key);
    sides.add(connection.side);
    const tube = members.get(connection.member);
    const point = tube[connection.endpoint];
    const radius = tube.diameter_mm / 2;
    const face = connection.side === "left" ? plates.left_reference_y_mm : plates.drive_reference_y_mm;
    const x = point[0] - rearAxle[0];
    const z = point[2] - rearAxle[2];
    if (Math.abs(point[1] - face) > 1e-6 || Math.abs(x) + radius >= plates.plate_length_mm / 2
        || Math.abs(z) + radius >= plates.plate_height_mm / 2 || Math.hypot(x, z) - radius <= plates.hole_diameter_mm / 2) {
      fail("Beam rear connection center and tube radius must lie on plate material outside the axle hole");
    }
    return { ...connection, point_mm: point, tube_radius_mm: radius };
  });
  if (sides.size !== 2) fail("Beam rear support requires a declared tube endpoint on each plate");
  return {
    dropouts,
    axle: {
      start_mm: [rearAxle[0], -support.axle_length_mm / 2, rearAxle[2]],
      end_mm: [rearAxle[0], support.axle_length_mm / 2, rearAxle[2]],
      diameter_mm: support.axle_diameter_mm,
      length_mm: support.axle_length_mm,
      diametral_clearance_mm: plates.hole_diameter_mm - support.axle_diameter_mm,
    },
    connections,
  };
}

// One declared nominal path from the head tube to the BB shell, breadth first.
function beamConnectivity(spec, rear) {
  const topology = spec.topology;
  const graph = new Map([["head_tube", new Set()], ["bb_shell", new Set()]]);
  const links = new Map();
  const node = (name) => {
    if (!graph.has(name)) graph.set(name, new Set());
    return graph.get(name);
  };
  const connect = (a, b, basis) => {
    node(a).add(b);
    node(b).add(a);
    const [left, right] = [a, b].sort();
    links.set(`${left}\0${right}\0${basis}`, { a: left, b: right, basis });
  };
  const hostNode = (host) => (["head_tube", "bb_shell"].includes(host) || host.startsWith("joint:") ? host : `tube:${host}`);
  for (const tube of topology.extra_tubes) {
    const member = `tube:${tube.id}`;
    node(member);
    for (const endpoint of [tube.start, tube.end]) {
      if (endpoint.tube === "rear_axle") continue;
      connect(member, hostNode(endpoint.tube),
        endpoint.tube.startsWith("joint:") ? "shared_nominal_joint" : "declared_member_host");
    }
  }
  for (const joint of topology.joints ?? []) {
    if (!empty(joint.host)) connect(`joint:${joint.id}`, hostNode(joint.host.tube), "declared_hosted_joint");
  }
  if (rear) {
    for (const connection of rear.connections) {
      connect(`tube:${connection.member}`, `dropout:${connection.side}`, `validated_declared_${connection.endpoint}_on_plate`);
    }
  }
  const todo = [["head_tube", ["head_tube"]]];
  const visited = new Set();
  while (todo.length) {
    const [current, path] = todo.shift();
    if (current === "bb_shell") {
      return {
        head_to_bb_path: path,
        connections: [...links.keys()].sort().map((key) => links.get(key)),
        scope: "Declared nominal links only; no physical joint, contact or strength is certified. The axle does not connect the plates.",
      };
    }
    if (visited.has(current)) continue;
    visited.add(current);
    for (const other of [...graph.get(current)].sort()) {
      if (!visited.has(other)) todo.push([other, [...path, other]]);
    }
  }
  fail("Beam study requires a declared nominal path between head tube and BB shell");
}

/** POST /api/beam-document */
export async function beamDocument(payload, run) {
  if (!sameKeys(payload, ["study"])) fail("Documento beam non valido.");
  const source = payload.study;
  if (!plain(source)) fail("Invalid beam study document");
  const allowed = ["study_document_version", "kind", "cad_profile", "reference_assembly", "rear_support"];
  if (Object.keys(source).some((key) => !allowed.includes(key)) || allowed.slice(0, 4).some((key) => !has(source, key))) {
    fail("Invalid beam study document");
  }
  if (!Number.isInteger(source.study_document_version) || source.study_document_version !== 1) {
    fail("Unsupported beam study document version");
  }
  if (source.kind !== "beam" || !BEAM_PROFILES.includes(source.cad_profile)) fail("Invalid beam study document");
  const support = beamRearSupport(source.rear_support);
  if ((source.cad_profile === BEAM_PROFILES[1]) !== (support !== null)) {
    fail("Beam CAD profile must match the declared rear support");
  }
  if (!plain(source.reference_assembly) || !has(source.reference_assembly, "assembly_version")) {
    fail("Beam study requires a reference assembly");
  }
  const assembly = await normalize(source.reference_assembly, run);
  const spec = beamReference(assembly);
  const result = await run("assembly.solve", { document: assembly });
  const frame = result.geometry;
  const points = frame.points;
  const extras = frame.extra_tubes ?? [];
  if (extras.length !== spec.topology.extra_tubes.length) fail("Beam study could not resolve every declared tube");
  const rear = support ? beamRearGeometry(support, spec, points.rear_axle, extras) : null;
  const connectivity = beamConnectivity(spec, rear);
  const limitations = [...BEAM_LIMITS];
  limitations[1] = rear
    ? "Declared generic dropout plates and a simple axle are study solids, not a hub, wheel or certified mounting."
    : "Rear axle and rider reference are abstract datums. No dropout or axle hardware is modeled.";
  const beam = {
    coordinates: frame.coordinates,
    head_bottom_mm: points.head_bottom,
    head_top_mm: points.head_top,
    bb_mm: points.bb,
    rear_axle_datum_mm: points.rear_axle,
    seat_fit: result.seating.datums,
    members: extras,
    // Names of the solids the CAD editions build from this document.
    modeled_bodies: ["Head_tube_PROXY", "BB_shell_PROXY",
      ...extras.map((tube) => `extra_tube_${tube.id.replaceAll("-", "_")}`),
      ...(rear ? ["rear_dropout_left", "rear_dropout_drive", "beam_rear_axle"] : [])],
    limitations,
    connectivity,
    ...(rear ? { rear_support: rear } : {}),
  };
  return {
    study: {
      study_document_version: 1,
      kind: "beam",
      cad_profile: source.cad_profile,
      reference_assembly: assembly,
      ...(support ? { rear_support: support } : {}),
    },
    beam,
  };
}
