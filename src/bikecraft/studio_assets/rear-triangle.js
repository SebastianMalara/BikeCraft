import {CoreUnavailableError} from "./core-client.js";
import {bindAriaLabel, bindMessage, localizedOption, number, text} from "./i18n.js";

const stayNames = {
  chain_left: "rear.part.chain_left", chain_drive: "rear.part.chain_drive",
  seat_left: "rear.part.seat_left", seat_drive: "rear.part.seat_drive",
};
const bridgeNames = {chain_bridge: "rear.part.chain_bridge", seat_bridge: "rear.part.seat_bridge"};
const partNames = {...stayNames, dropout_left: "rear.part.dropout_left", dropout_drive: "rear.part.dropout_drive", ...bridgeNames};
const bridgeDefaults = {from_dropout_mm: 340, axle_to_center_xz_mm: 340, axle_to_hole_face_xz_mm: 340,
  diameter_mm: 14, normal_diameter_mm: 12, brake_hole_diameter_mm: 6, wall_mm: 1, drive_offset_mm: 0, rise_mm: 0};
const dropoutFields = [
  ["left_reference_y_mm", "rear.field.leftY", 0, 200],
  ["drive_reference_y_mm", "rear.field.driveY", -200, 0],
  ["plate_length_mm", "rear.field.plateLength", 5, 200],
  ["plate_height_mm", "rear.field.plateHeight", 5, 200],
  ["plate_thickness_mm", "rear.field.plateThickness", 0, 40],
  ["axle_diameter_mm", "rear.field.axleHole", 1, 40],
  ["hub_seat_diameter_mm", "rear.field.hubSeat", 1, 100, false],
];
const limitFields = [["slider_min_mm", "rear.field.forwardLimit", -100, 100],
  ["slider_max_mm", "rear.field.rearwardLimit", -100, 100]];
const hoodFields = [
  ["diameter_mm", "rear.field.hoodDiameter", 2, 160, false],
  ["center_x_mm", "rear.field.centerX", -100, 100],
  ["center_z_mm", "rear.field.centerZ", -100, 100],
  ["inward_limit_mm", "rear.field.inward", -100, 100],
  ["outward_limit_mm", "rear.field.outward", -100, 100],
];
const clearanceStates = {
  clear: "rear.state.clear", overlap: "rear.state.overlap",
  inconclusive: "rear.state.inconclusive", unknown: "rear.state.unknown",
};
const dropoutLinkError = "Declared dropout endpoint requires a fixed plate without a hub recess and an endpoint on the plate";
const errors = new Map([
  [dropoutLinkError, "rear.error.dropoutLink"],
  ["Slider position must lie within its travel", "rear.error.sliderTravel"],
  ["Axle slot must remain inside the plate", "rear.error.axleSlot"],
  ["Invalid dropout hood cylinder", "rear.error.hood"],
  ["Invalid dropout flange dimensions or sector", "rear.error.flange"],
  ["Dropout flange wall must be below its radius", "rear.error.flangeWall"],
  ["Stay endpoint must lie within the dropout plate or declared hood", "rear.error.stayEndpoint"],
  ["Hub seat recess exceeds dropout thickness", "rear.error.hubDepth"],
  ["Hub seat diameter must exceed axle diameter", "rear.error.hubDiameter"],
  ["Stay endpoint falls within the declared hub seat recess", "rear.error.stayHubRecess"],
  ["Stay bend radius is too small for its section", "rear.error.bendRadius"],
  ["Stay bends overlap or leave no tangent length", "rear.error.bendOverlap"],
  ["Stay bend has no definable angle", "rear.error.bendOffset"],
  ["Stay bends must be ordered", "rear.error.bendOrder"],
  ["Stay wall must be below its radius", "rear.error.stayWall"],
  ["Invalid bridge dimensions", "rear.error.bridgeDimensions"],
  ["Bridge attachment lies outside the stay", "rear.error.bridgeAttachment"],
  ["Bridge needs separated left and drive attachment points", "rear.error.bridgeSpacing"],
  ["Bridge rise must be less than half its span", "rear.error.bridgeRise"],
  ["Bridge axle distance is unreachable on these stays", "rear.error.bridgeUnreachable"],
  ["Bridge brake hole is too large for the radial bore", "rear.error.bridgeHole"],
  ["Bridge nut recess requires a through hole", "rear.error.bridgeNutThrough"],
  ["Bridge nut recess diameter must exceed the hole and fit the bridge", "rear.error.bridgeNutDiameter"],
  ["Bridge nut recess needs a complete seat within one wall", "rear.error.bridgeNutWall"],
  ["Invalid dropout dimensions", "rear.error.dropoutDimensions"],
  ["Fixed dropout cannot have slider travel", "rear.error.fixedTravel"],
  ["Invalid stay dimensions", "rear.error.stayDimensions"],
  ["Invalid or unordered stay bends", "rear.error.bendDimensions"],
  ["Stay endpoint must lie on the dropout plate", "rear.error.stayOnPlate"],
  ["Stay endpoint must lie within the dropout thickness", "rear.error.stayInPlate"],
  ["Stay endpoint must not lie in the axle slot", "rear.error.stayAxleSlot"],
  ["Invalid stay bend angle", "rear.error.bendAngle"],
  ["Degenerate stay path", "rear.error.stayPath"],
  ["Stay needs too many section planes", "rear.error.staySections"],
]);

const mm = (value) => number(value) + " mm";

function numericField(key, title, min, max, required = true, values) {
  const label = document.createElement("label");
  bindMessage(label, title, values);
  const input = document.createElement("input");
  input.type = "number";
  input.step = "any";
  input.min = min;
  input.max = max;
  input.required = required;
  input.dataset.rearValue = key;
  label.append(input);
  return {label, input};
}

function fieldsFor(scope, definitions) {
  const fields = new Map();
  for (const definition of definitions) {
    const {label, input} = numericField(...definition);
    fields.set(definition[0], input);
    scope.append(label);
  }
  return fields;
}

export function populateBendFields(grid, bend) {
  const fields = fieldsFor(grid, [
    ["fraction", "rear.field.bendPosition", 0, 100], ["offset_y_mm", "rear.field.bendY", -200, 200],
    ["offset_z_mm", "rear.field.bendZ", -200, 200], ["radius_mm", "rear.field.bendRadius", 0, 2000],
  ]);
  for (const [key, input] of fields) input.value = key === "fraction" ? bend.fraction * 100 : (bend[key] ?? 0);
  return fields;
}

function bridgeEditor(container, role, title) {
  const fieldset = document.createElement("fieldset");
  fieldset.id = "rear-editor-" + role;
  fieldset.className = "tube-row";
  const label = document.createElement("label");
  label.className = "rear-toggle";
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  enabled.id = "rear-" + role;
  label.append(enabled, text(title));
  bindMessage(label, title);
  const grid = document.createElement("div");
  grid.className = "input-grid rear-grid";
  const referenceLabel = document.createElement("label");
  bindMessage(referenceLabel, "rear.field.bridgeReference");
  const reference = document.createElement("select");
  reference.add(localizedOption("rear.bridge.along", "from_dropout_mm"));
  reference.add(localizedOption("rear.bridge.axle", "axle_to_center_xz_mm"));
  const faceReference = localizedOption("rear.bridge.face", "axle_to_hole_face_xz_mm");
  reference.add(faceReference);
  referenceLabel.append(reference);
  grid.append(referenceLabel);
  const fields = fieldsFor(grid, [
    ["from_dropout_mm", "rear.field.along", .01, 1000],
    ["axle_to_center_xz_mm", "rear.field.axleCenter", .01, 1000],
    ["axle_to_hole_face_xz_mm", "rear.field.axleFace", .01, 1000],
    ["diameter_mm", "rear.field.bridgeDiameter", 4, 60],
    ["wall_mm", "rear.field.bridgeWall", .01, 30],
  ]);
  const profile = document.createElement("details");
  profile.className = "advanced-controls";
  const profileSummary = document.createElement("summary");
  const ovalLabel = document.createElement("label");
  ovalLabel.className = "rear-toggle";
  const oval = document.createElement("input");
  oval.type = "checkbox";
  ovalLabel.append(oval, text("rear.bridge.useOval"));
  bindMessage(ovalLabel, "rear.bridge.useOval");
  const {label: normalLabel, input: normal} = numericField("normal_diameter_mm", "rear.field.normalDiameter", 4, 60);
  const normalRow = document.createElement("div");
  normalRow.className = "input-grid rear-grid";
  normalRow.append(normalLabel);
  const profileHelp = document.createElement("p");
  bindMessage(profileHelp, "rear.bridge.profileHelp");
  profile.append(profileSummary, ovalLabel, normalRow, profileHelp);
  const drilling = document.createElement("details");
  drilling.className = "advanced-controls";
  const drillingSummary = document.createElement("summary");
  bindMessage(drillingSummary, "rear.bridge.drilling");
  const drillLabel = document.createElement("label");
  drillLabel.className = "rear-toggle";
  const drill = document.createElement("input");
  drill.type = "checkbox";
  drillLabel.append(drill, text("rear.bridge.addHole"));
  bindMessage(drillLabel, "rear.bridge.addHole");
  const drillRow = document.createElement("div");
  drillRow.className = "input-grid rear-grid";
  const drillFields = fieldsFor(drillRow, [["brake_hole_diameter_mm", "rear.field.holeDiameter", 1, 30]]);
  const nutSeat = document.createElement("details");
  nutSeat.className = "advanced-controls";
  const nutSummary = document.createElement("summary");
  bindMessage(nutSummary, "rear.bridge.nutSeat");
  const nutLabel = document.createElement("label");
  nutLabel.className = "rear-toggle";
  const nut = document.createElement("input");
  nut.type = "checkbox";
  nutLabel.append(nut, text("rear.bridge.addNutSeat"));
  bindMessage(nutLabel, "rear.bridge.addNutSeat");
  const nutRow = document.createElement("div");
  nutRow.className = "input-grid rear-grid";
  const sideLabel = document.createElement("label");
  bindMessage(sideLabel, "rear.bridge.nutFace");
  const nutSide = document.createElement("select");
  nutSide.add(localizedOption("rear.bridge.opposite", "negative"));
  nutSide.add(localizedOption("rear.bridge.referenceSide", "positive"));
  sideLabel.append(nutSide);
  nutRow.append(sideLabel);
  const nutFields = fieldsFor(nutRow, [
    ["diameter_mm", "rear.field.seatDiameter", .01, 60],
    ["depth_mm", "rear.field.seatDepth", .01, 30],
  ]);
  const nutHelp = document.createElement("p");
  bindMessage(nutHelp, "rear.bridge.nutHelp");
  nutSeat.append(nutSummary, nutLabel, nutRow, nutHelp);
  drilling.append(drillingSummary, drillLabel, drillRow, nutSeat);
  const options = document.createElement("details");
  options.className = "advanced-controls";
  const summary = document.createElement("summary");
  bindMessage(summary, "rear.bridge.curvature");
  const help = document.createElement("p");
  bindMessage(help, "rear.bridge.curvatureHelp");
  const advanced = document.createElement("div");
  advanced.className = "input-grid rear-grid";
  const other = fieldsFor(advanced, [
    ["rise_mm", "rear.field.rise", -100, 100],
    ["drive_offset_mm", "rear.field.driveCorrection", -500, 500],
  ]);
  options.append(summary, help, advanced);
  const inputs = new Map([...fields, ["normal_diameter_mm", normal], ...drillFields, ...other]);
  const sync = () => {
    grid.hidden = profile.hidden = drilling.hidden = options.hidden = !enabled.checked;
    reference.disabled = !enabled.checked;
    for (const input of inputs.values()) input.disabled = !enabled.checked;
    oval.disabled = !enabled.checked;
    normalRow.hidden = profileHelp.hidden = !oval.checked;
    normal.disabled ||= !oval.checked;
    drill.disabled = !enabled.checked;
    faceReference.disabled = faceReference.hidden = !drill.checked;
    drillRow.hidden = !drill.checked;
    drillFields.get("brake_hole_diameter_mm").disabled ||= !drill.checked;
    nutSeat.hidden = !drill.checked;
    nut.disabled = !enabled.checked || !drill.checked;
    nutRow.hidden = nutHelp.hidden = nut.disabled || !nut.checked;
    nutSide.disabled = nutRow.hidden;
    for (const input of nutFields.values()) input.disabled = nutRow.hidden;
    bindMessage(drillingSummary, drill.checked ? "rear.bridge.through" : "rear.bridge.drilling");
    if (!drill.checked && reference.value === faceReference.value) reference.value = "axle_to_center_xz_mm";
    bindMessage(profileSummary, oval.checked ? "rear.bridge.oval" : "rear.bridge.round");
    for (const key of ["from_dropout_mm", "axle_to_center_xz_mm", "axle_to_hole_face_xz_mm"]) {
      const input = inputs.get(key);
      input.parentElement.hidden = key !== reference.value;
      input.disabled ||= input.parentElement.hidden;
    }
  };
  enabled.addEventListener("change", sync);
  oval.addEventListener("change", sync);
  drill.addEventListener("change", sync);
  nut.addEventListener("change", sync);
  reference.addEventListener("change", sync);
  fieldset.append(label, grid, profile, drilling, options);
  container.append(fieldset);
  return {enabled, inputs, oval, drill, drilling, nut, nutSeat, nutSide, nutFields, reference, sync};
}

function targetName(row) {
  if (row.target_kind === "tire") return text("rear.target.tyre");
  if (row.target_kind === "chainring_pitch_proxy") {
    const index = /_(\d+)$/.exec(row.target_id)?.[1];
    return index === undefined ? text("rear.target.ringsPitch") : text("rear.target.ringPitch", {index:Number(index) + 1});
  }
  if (row.target_kind === "sprocket_outer_envelope") {
    const match = /^(chainring|cog)_(\d+)_outer$/.exec(row.target_id);
    if (!match) return text("rear.target.outer");
    const [, type, index] = match;
    return text(type === "chainring" ? "rear.target.chainringOuter" : "rear.target.cogOuter", {index:Number(index) + 1});
  }
  if (row.target_kind === "chainring_bolt_sweep") {
    const index = /^chainring_(\d+)_bolt_sweep$/.exec(row.target_id)?.[1];
    return index === undefined ? text("rear.target.bolts") : text("rear.target.ringBolts", {index:Number(index) + 1});
  }
  if (row.target_kind === "crank_proxy" || row.target_kind === "crank_sweep") {
    const name = row.target_id.startsWith("cranks") ? "rear.target.cranks"
      : row.target_id.startsWith("crank_left") ? "rear.target.crankLeft" : "rear.target.crankDrive";
    return text(row.target_kind === "crank_sweep" ? "rear.target.full" : "rear.target.current", {part:text(name)});
  }
  return row.target_id;
}

export function bindRearTriangle({drawing, currentDocument, currentConstraints, seed, apply, setPerSide, reveal, cancel, active, activate, refresh, formatError, reportFailure}) {
  const byId = (id) => document.getElementById(id);
  const dialog = byId("rear-triangle-editor");
  const form = byId("rear-triangle-form");
  const edit = byId("configure-rear-triangle");
  const mode = byId("rear-dropout-mode");
  const position = byId("rear-slider-position");
  const overlays = byId("rear-plan-overlay");
  const member = byId("rear-member");
  const stayMember = byId("rear-stay-member");
  const dropoutLink = byId("rear-stay-dropout-link");
  const bendRows = byId("rear-bend-rows");
  const applyButton = byId("rear-apply");
  const cancelButton = byId("rear-cancel");
  const dropouts = fieldsFor(byId("rear-dropout-dimensions"), dropoutFields);
  const limits = fieldsFor(byId("rear-slider-limits"), limitFields);
  const bridgeFields = byId("rear-bridge-fields");
  const bridges = Object.entries(bridgeNames).map(([role, name]) => [role, bridgeEditor(bridgeFields, role, name)]);
  const hoods = ["left", "drive"].map(side => [side, fieldsFor(byId("rear-hood-" + side), hoodFields)]);
  const flange = fieldsFor(byId("rear-flange-fields"), [...hoodFields,
    ["center_angle_deg", "rear.field.flangeAngle", -180, 180],
    ["sweep_deg", "rear.field.flangeSweep", 0, 360],
    ["wall_mm", "rear.field.flangeWall", 0, 80, false],
  ]);
  const size = fieldsFor(byId("rear-stay-dimensions"), [
    ["diameter_mm", "rear.field.stayDiameter", 2, 80], ["wall_mm", "rear.field.stayWall", 0, 20],
  ]);
  const offsetFields = new Map();
  for (const [key, label] of [["start_offset_mm", "rear.stay.front"], ["end_offset_mm", "rear.stay.rear"]]) {
    const group = document.createElement("fieldset");
    group.className = "tube-row";
    const legend = document.createElement("legend");
    bindMessage(legend, label);
    const grid = document.createElement("div");
    grid.className = "input-grid rear-grid";
    const inputs = new Map();
    for (const axis of ["X", "Y", "Z"]) {
      const {label: control, input} = numericField(axis, "rear.field.attachmentOffset", -500, 500, true,
        () => ({attachment:text(label), axis}));
      inputs.set(axis, input);
      grid.append(control);
    }
    offsetFields.set(key, inputs);
    group.append(legend, grid);
    byId("rear-stay-offset-fields").append(group);
  }
  for (const [role, label] of Object.entries(partNames)) member.add(localizedOption(label, role));
  for (const [role, label] of Object.entries(stayNames)) stayMember.add(localizedOption(label, role));
  member.value = "chain_drive";
  let result;
  let plan = false;
  let ready = false;
  let busy = false;
  let opener = edit;
  let base;
  let draft;
  let existing = false;
  let draftStay;
  let positionOnly = false;

  function syncEnvelopeInputs(fields) {
    const enabled = fields.get("diameter_mm").value !== "" && !positionOnly;
    for (const [key, input] of fields) input.disabled = key === "diameter_mm" ? positionOnly : !enabled;
  }
  for (const fields of [...hoods.map(([, fields]) => fields), flange]) {
    fields.get("diameter_mm").addEventListener("input", () => syncEnvelopeInputs(fields));
  }

  function currentResolved() {
    return result?.rear_triangle;
  }

  function storedConfiguration(document) {
    return (document?.frame ?? document)?.geometry?.rear_triangle;
  }

  function sliderAllowed() {
    const {frame_locked, locked_fields} = currentConstraints();
    if (locked_fields.includes("rear_triangle")) return false;
    if (!frame_locked) return true;
    return currentResolved()?.dropouts.mode === "slider" && !locked_fields.includes("chainstay");
  }

  function syncAvailability() {
    edit.disabled = !ready || !sliderAllowed();
    planeConfigure.disabled = edit.disabled;
    perSide.disabled = !ready || !plan || !result?.rear_triangle || currentConstraints().frame_locked || currentConstraints().locked_fields.includes("rear_triangle");
    byId("rear-editor-controls").disabled = busy || !draft;
    applyButton.disabled = busy || !draft;
    cancelButton.disabled = busy;
    dialog.setAttribute("aria-busy", String(busy));
  }

  function message(id) {
    bindMessage(byId("rear-editor-status"), id);
  }

  function errorMessage(failure) {
    const match = /^([^:]+): (.+)$/.exec(failure.message);
    if (match && partNames[match[1]]) {
      const [, role, detail] = match;
      return text(partNames[role]) + " · " + (errors.has(detail) ? text(errors.get(detail)) : detail);
    }
    return errors.has(failure.message) ? text(errors.get(failure.message)) : formatError(failure);
  }

  function showError(message = "") {
    const element = byId("rear-editor-error");
    element.hidden = !message;
    element.textContent = message;
  }

  function syncSelection() {
    const rear = currentResolved();
    const role = member.value;
    const bridge = rear?.bridges?.[role];
    const stay = rear?.stays[role] ?? bridge;
    const nut = bridge?.brake_hole?.nut_recess;
    const spacing = rear?.dropouts;
    const showSelection = Boolean(rear && active() && byId(role.startsWith("seat_") ? "panel-seat-stays" : "panel-chain-stays").open);
    for (const element of drawing.querySelectorAll("[data-rear-part]")) {
      element.classList.toggle("selected-rear", showSelection && role === element.dataset.rearPart);
    }
    const dimension = (key, value) => text(key, {size:mm(value)});
    byId("rear-member-summary").textContent = stay
      ? [dimension("rear.summary.length", stay.length_mm),
          stay.normal_diameter_mm ? text("rear.summary.oval", {diameter:mm(stay.diameter_mm), normal:mm(stay.normal_diameter_mm)})
            : dimension("rear.summary.diameter", stay.diameter_mm),
          dimension("rear.summary.wall", stay.wall_mm),
          ...(bridge ? [dimension("rear.summary.bridgeAxle", bridge.axle_to_center_xz_mm)] : []),
          ...(bridge?.brake_hole ? [dimension("rear.summary.hole", bridge.brake_hole.diameter_mm),
            dimension("rear.summary.holeFace", bridge.brake_hole.axle_to_face_xz_mm)] : []),
          ...(nut ? [dimension("rear.summary.nut", nut.diameter_mm), dimension("rear.summary.depth", nut.depth_mm)] : [])].join(" · ")
      : spacing ? dimension("rear.summary.plane", role === "dropout_left" ? spacing.left_reference_y_mm : spacing.drive_reference_y_mm) : "";
    const envelope = stay?.continuous_envelope;
    const envelopeStatus = byId("rear-envelope-status");
    envelopeStatus.hidden = !envelope;
    envelopeStatus.textContent = text(envelope?.status === "separated" ? "rear.envelope.separated" : "rear.envelope.inconclusive");
    if (envelope?.intervals_mm) {
      const intervals = envelope.intervals_mm.map(([from, to]) => mm(from) + "–" + mm(to)).join(text("rear.envelope.and"));
      envelopeStatus.textContent += " " + text("rear.envelope.review", {intervals});
    }
    const witness = stay?.self_intersection_witness;
    const wallStatus = byId("rear-wall-witness");
    wallStatus.hidden = stay?.self_intersection_status !== "overlap" ||
      !Array.isArray(witness?.stations_mm) || witness.stations_mm.length !== 2 ||
      !witness.stations_mm.every(Number.isFinite);
    wallStatus.textContent = wallStatus.hidden ? "" : text("rear.wallOverlap", {
      first:mm(witness.stations_mm[0]), second:mm(witness.stations_mm[1]),
    });
    renderClearance(role, byId("rear-clearance-details"));
  }

  function renderClearance(role, details) {
    const report = currentResolved()?.clearance ?? result?.rear_clearance;
    const rows = report?.rows?.filter(row => row.stay_id === role) ?? [];
    details.hidden = !rows.length;
    details.querySelector("dl").replaceChildren(...rows.map((row) => {
      const group = document.createElement("div");
      group.dataset.status = row.status;
      const target = document.createElement("dt");
      target.textContent = targetName(row);
      const value = document.createElement("dd");
      const interval = Number.isFinite(row.lower_mm) && Number.isFinite(row.upper_mm)
        ? text("rear.clearance.interval", {lower:mm(row.lower_mm), upper:mm(row.upper_mm)}) : "";
      value.textContent = text(clearanceStates[row.status] ?? clearanceStates.unknown) + interval;
      if (row.witness_center_mm?.every(Number.isFinite)) {
        const witness = document.createElement("small");
        const point = row.witness_center_mm.map((coordinate, index) =>
          ["X", "Y", "Z"][index] + " " + mm(coordinate)).join(" · ");
        witness.textContent = text("rear.clearance.witness", {point});
        value.append(witness);
      }
      group.append(target, value);
      return group;
    }));
  }

  function syncPlanLayers() {
    const visible = Boolean(currentResolved() && plan && drawing.querySelector("[data-seating], [data-drivetrain]"));
    byId("rear-plan-overlay-row").hidden = !visible;
    drawing.dataset.rearClearPlan = String(visible && !overlays.checked);
  }

  // The plan views show the same "different stays per side" option as the
  // stay cards, for the family drawn in true size (#136/#137).
  const perSide = byId("plane-stays-per-side");
  const planeConfigure = byId("chain-plane-configure");
  planeConfigure.addEventListener("click", () => { member.value = family + "_drive"; open(planeConfigure); });
  let family = "chain";
  let perSidePending = false;
  perSide.addEventListener("change", async () => {
    const value = perSide.checked;
    perSidePending = true;
    const done = await setPerSide(family, value).finally(() => { perSidePending = false; });
    perSide.checked = done ? Boolean(result?.stay_sides?.[family]?.per_side) : !value;
  });
  function planeReadings(next, activeRole) {
    let activeGaps = "";
    const rear = next.rear_triangle ?? (family === "seat" ? next.proxy_seat_stays : null);
    const planLength = value => number(value,1) + " mm";
    const interval = (lower,upper) => number(Math.floor(lower*10)/10,1) + "…" + planLength(Math.ceil(upper*10)/10);
    byId("chain-plane-projection").hidden = !next[family + "_out_of_plane"];
    byId("chain-plane-readings").replaceChildren(...(rear ? [family + "_drive", family + "_left"] : []).map(role => {
      const line = document.createElement("div");
      line.dataset.stayReading = role;
      const rows = (rear.clearance?.rows ?? []).filter(row => row.stay_id === role);
      const outer = rows.filter(row => row.target_kind === "sprocket_outer_envelope" && row.target_id.startsWith("chainring_"));
      const gaps = rows.filter(row => row.target_kind === "tire" || outer.includes(row) ||
        (row.target_kind === "chainring_pitch_proxy" && !outer.some(o => o.target_id === row.target_id + "_outer")));
      const values = gaps.map(row => {
        if (!Number.isFinite(row.lower_mm)) return targetName(row) + " · " + text(clearanceStates.unknown);
        return targetName(row) + " " + interval(row.lower_mm,row.upper_mm);
      });
      const brake = (next.stay_brake_clearance ?? next.seat_brake_clearance)?.[role];
      if (brake) values.push(text("frame.rearBrake") + " " + interval(brake.lower_mm,brake.upper_mm));
      const envelope = values.length ? [text("rear.clearance.title"), ...values].join(" · ") : "";
      if (role === activeRole) activeGaps = envelope;
      line.textContent = [text("rear.part." + role), text("shop.developed") + " " + planLength(rear.stays[role].length_mm), envelope].filter(Boolean).join(" · ");
      return line;
    }));
    return activeGaps;
  }

  function sync(next, reset, view) {
    result = next;
    plan = view === "top" || view === "seat_plan";
    family = view === "seat_plan" ? "seat" : "chain";
    const legend = byId("projected-stay-legend");
    legend.hidden = !plan;
    if (!legend.hidden) bindMessage(legend, family === "seat" ? "frame.projectedChain" : "frame.projectedSeat");
    byId("chain-plane-controls").hidden = !plan;
    if (plan) {
      if (!perSidePending) perSide.checked = Boolean(next.stay_sides?.[family]?.per_side);
      perSide.parentElement.hidden = !next.rear_triangle;
      planeConfigure.hidden = Boolean(next.rear_triangle);
      planeReadings(next);
    }
    if (reset) {
      member.value = "chain_drive";
      byId("rear-clearance-details").open = false;
      overlays.checked = false;
    }
    const rear = currentResolved();
    for (const option of member.options) {
      if (bridgeNames[option.value]) option.hidden = !rear?.bridges?.[option.value];
    }
    if (bridgeNames[member.value] && !rear?.bridges?.[member.value]) member.value = "chain_drive";
    const hubWarning = byId("rear-hub-warning");
    hubWarning.hidden = true;
    byId("rear-triangle-selection").hidden = !rear;
    byId("rear-ds-field").hidden = !rear;
    if (!rear) {
      byId("rear-triangle-summary").textContent = text("rear.summary.standard");
      bindMessage(edit, "rear.configure");
    } else {
      const d = rear.dropouts;
      byId("rear-ds").textContent = mm(d.reference_spacing_mm);
      const slider = d.mode === "slider";
      const {frame_locked, locked_fields} = currentConstraints();
      const interfaceCheck = {
        unknown: "rear.hub.axleUnknown",
        diameter_mismatch: "rear.hub.axleMismatch",
        diameter_only: "rear.hub.axleOnly",
      }[d.interface_check?.axle_status];
      const gaps = d.hub_seat_plane_gap_mm;
      const gapNotes = [
        gaps?.left > 0 ? text("rear.hub.gapLeft", {size:mm(gaps.left)}) : null,
        gaps?.drive > 0 ? text("rear.hub.gapDrive", {size:mm(gaps.drive)}) : null,
      ].filter(Boolean);
      const needsRecess = d.old_mm / 2 > Math.min(d.left_reference_y_mm, -d.drive_reference_y_mm);
      if (d.hub_seat_status === "unknown" && needsRecess) gapNotes.push(text("rear.hub.verifyDepth"));
      if (gapNotes.length || (d.hub_seat_diameter_mm && d.interface_check?.hub_seat_fit === "unknown")) {
        gapNotes.push(text("rear.hub.verifyFit"));
        hubWarning.textContent = gapNotes.join(" · ");
        hubWarning.hidden = false;
      }
      byId("rear-triangle-summary").textContent = [
        slider ? text("rear.summary.slider", {size:mm(d.slider_position_mm)}) : text("rear.summary.fixed"),
        d.hub_seat_status === "unknown" ? text("rear.hub.seatUnknown") : text("rear.hub.declared", {size:mm(d.hub_seat_diameter_mm)}),
        interfaceCheck ? text(interfaceCheck) : null,
        slider && frame_locked && locked_fields.includes("chainstay") ? text("rear.summary.locked") : null,
      ].filter(Boolean).join(" · ");
      bindMessage(edit, frame_locked && slider ? "rear.adjust" : "rear.edit");
    }
    syncPlanLayers();
    syncSelection();
    syncAvailability();
  }

  function updateMode(seedLimits = false) {
    const slider = mode.value === "slider";
    byId("rear-slider-row").hidden = !slider;
    byId("rear-slider-limits").hidden = !slider;
    position.disabled = !slider;
    for (const input of limits.values()) input.disabled = !slider;
    if (slider && seedLimits && [...limits.values()].every((input) => input.valueAsNumber === 0)) {
      limits.get("slider_min_mm").value = -10;
      limits.get("slider_max_mm").value = 10;
    }
    const motion = text(positionOnly ? "rear.slider.locked" : "rear.slider.free");
    const minimum = limits.get("slider_min_mm").valueAsNumber;
    const maximum = limits.get("slider_max_mm").valueAsNumber;
    const travel = Number.isFinite(minimum) && Number.isFinite(maximum)
      ? text("rear.slider.travel", {min:mm(minimum), max:mm(maximum)}) : null;
    byId("rear-slider-help").textContent = [motion, text("rear.slider.sign"), travel].filter(Boolean).join(" ");
  }

  function syncBends() {
    [...bendRows.children].forEach((row, index) => {
      const values = {index:index + 1};
      bindMessage(row.querySelector("legend"), "rear.stay.bend", values);
      bindAriaLabel(row.querySelector("button"), "rear.stay.removeBend", values);
    });
    byId("rear-add-bend").disabled = bendRows.children.length >= 3;
  }

  function bendRow(bend) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    row.dataset.fraction = bend.fraction;
    const legend = document.createElement("legend");
    const grid = document.createElement("div");
    grid.className = "input-grid rear-grid";
    populateBendFields(grid, bend);
    const remove = document.createElement("button");
    remove.type = "button";
    bindMessage(remove, "rear.stay.remove");
    remove.addEventListener("click", () => {
      const neighbour = row.nextElementSibling ?? row.previousElementSibling;
      row.remove();
      syncBends();
      (neighbour?.querySelector("input") ?? byId("rear-add-bend")).focus();
    });
    row.append(legend, grid, remove);
    return row;
  }

  function setStay(role) {
    draftStay = role;
    stayMember.value = role;
    const stay = draft.stays[role];
    for (const [key, input] of size) input.value = stay[key];
    dropoutLink.checked = stay.end_on_dropout === true;
    const dimensions = {...stay.dropout_flange?.cylinder, ...stay.dropout_flange};
    for (const [key, input] of flange) input.value = dimensions[key] ?? "";
    syncEnvelopeInputs(flange);
    for (const [key, fields] of offsetFields) [...fields.values()].forEach((input, index) => { input.value = stay[key][index]; });
    bendRows.replaceChildren(...stay.bends.map(bendRow));
    syncBends();
    byId("rear-attachment-help").textContent =
      text(role.startsWith("chain") ? "rear.stay.chainStart" : "rear.stay.seatStart") + " " + text("rear.stay.rearHelp");
  }

  function draftFields() {
    draft.dropouts.mode = mode.value;
    const slider = mode.value === "slider";
    draft.dropouts.slider_position_mm = slider ? position.valueAsNumber : 0;
    if (positionOnly) return;
    for (const [key, input] of dropouts) draft.dropouts[key] = input.value === "" ? null : input.valueAsNumber;
    for (const [key, input] of limits) draft.dropouts[key] = slider ? input.valueAsNumber : 0;
    const enabledHoods = hoods.filter(([, fields]) => fields.get("diameter_mm").value !== "");
    if (enabledHoods.length) {
      draft.dropouts.hoods = Object.fromEntries(enabledHoods.map(([side, fields]) =>
        [side, Object.fromEntries([...fields].map(([key, input]) => [key, input.valueAsNumber]))]));
    } else delete draft.dropouts.hoods;
    const configuredBridges = Object.fromEntries(bridges.filter(([, editor]) => editor.enabled.checked)
      .map(([role, editor]) => {
        const values = Object.fromEntries([...editor.inputs].filter(([, input]) => !input.disabled)
          .map(([key, input]) => [key, input.valueAsNumber]));
        if (!editor.nut.disabled && editor.nut.checked) {
          values.brake_nut_recess = {side:editor.nutSide.value, ...Object.fromEntries(
            [...editor.nutFields].map(([key, input]) => [key, input.valueAsNumber]))};
        }
        return [role, values];
      }));
    if (Object.keys(configuredBridges).length) draft.bridges = configuredBridges;
    else delete draft.bridges;
    stashStay();
  }

  function stashStay() {
    const stay = draft.stays[draftStay];
    for (const [key, input] of size) stay[key] = input.valueAsNumber;
    if (dropoutLink.checked) stay.end_on_dropout = true;
    else delete stay.end_on_dropout;
    if (flange.get("diameter_mm").value !== "") {
      const {center_angle_deg, sweep_deg, wall_mm, ...cylinder} = Object.fromEntries(
        [...flange].map(([key, input]) => [key, input.valueAsNumber]));
      stay.dropout_flange = {cylinder, center_angle_deg, sweep_deg,
        ...(Number.isFinite(wall_mm) && {wall_mm})};
    } else delete stay.dropout_flange;
    for (const [key, fields] of offsetFields) stay[key] = [...fields.values()].map((input) => input.valueAsNumber);
    stay.bends = [...bendRows.children].map((row) => {
      const values = Object.fromEntries([...row.querySelectorAll("input")].map((input) =>
        [input.dataset.rearValue, input.valueAsNumber]));
      const originalFraction = Number(row.dataset.fraction);
      values.fraction = values.fraction === originalFraction * 100 ? originalFraction : values.fraction / 100;
      return values;
    });
  }

  async function loadDraft() {
    if (!dialog.open) dialog.showModal();
    busy = true;
    showError();
    message("rear.status.preparing");
    syncAvailability();
    try {
      const prior = storedConfiguration(base);
      draft = structuredClone(prior ?? storedConfiguration((await seed(base, loadDraft)).document));
      existing = Boolean(prior);
      positionOnly = currentConstraints().frame_locked;
      mode.value = draft.dropouts.mode;
      position.value = draft.dropouts.slider_position_mm;
      for (const [key, input] of [...dropouts, ...limits]) input.value = draft.dropouts[key] ?? "";
      for (const [side, fields] of hoods) {
        for (const [key, input] of fields) input.value = draft.dropouts.hoods?.[side]?.[key] ?? "";
        syncEnvelopeInputs(fields);
      }
      for (const [role, editor] of bridges) {
        const prior = draft.bridges?.[role];
        const resolved = currentResolved()?.bridges?.[role];
        editor.enabled.checked = Boolean(prior);
        editor.oval.checked = prior?.normal_diameter_mm != null;
        editor.drill.checked = prior?.brake_hole_diameter_mm != null;
        editor.nut.checked = prior?.brake_nut_recess != null;
        editor.nutSide.value = prior?.brake_nut_recess?.side ?? "negative";
        for (const [key, input] of editor.nutFields) input.value = prior?.brake_nut_recess?.[key] ?? "";
        editor.reference.value = prior?.axle_to_hole_face_xz_mm != null ? "axle_to_hole_face_xz_mm"
          : prior?.axle_to_center_xz_mm != null ? "axle_to_center_xz_mm" : "from_dropout_mm";
        for (const [key, input] of editor.inputs) input.value = prior?.[key] ?? resolved?.[key] ?? bridgeDefaults[key];
        if (prior?.axle_to_hole_face_xz_mm == null) {
          editor.inputs.get("axle_to_hole_face_xz_mm").value =
            resolved?.brake_hole?.axle_to_face_xz_mm ?? resolved?.axle_to_center_xz_mm ?? bridgeDefaults.axle_to_hole_face_xz_mm;
        }
        editor.sync();
      }
      byId("rear-mode-row").hidden = positionOnly;
      byId("rear-construction-fields").hidden = positionOnly;
      updateMode();
      setStay(stayNames[member.value] ? member.value : "chain_drive");
      for (const details of dialog.querySelectorAll("details")) details.open = false;
      if ((existing || opener !== edit) && !positionOnly) {
        const group = bridgeNames[member.value] ? "rear-bridge-details"
          : stayNames[member.value] ? "rear-stay-details" : "rear-dropout-details";
        byId(group).open = true;
      }
      message();
    } catch (failure) {
      message();
      if (!(failure instanceof CoreUnavailableError)) showError(errorMessage(failure));
    } finally {
      busy = false;
      syncAvailability();
    }
    if (dialog.open && draft) {
      const target = bridgeNames[member.value] ? byId("rear-" + member.value) : stayMember;
      (positionOnly ? position : opener === edit ? mode : target).focus();
    }
  }

  function open(trigger = edit) {
    if (!ready || !sliderAllowed()) return;
    activate();
    syncSelection();
    opener = trigger;
    base = currentDocument();
    draft = undefined;
    loadDraft();
  }
  edit.addEventListener("click", () => open());
  member.addEventListener("change", () => {
    activate();
    syncSelection();
  });
  overlays.addEventListener("change", () => {
    syncPlanLayers();
    refresh();
  });
  mode.addEventListener("change", () => updateMode(true));
  for (const input of limits.values()) input.addEventListener("input", () => updateMode());
  stayMember.addEventListener("change", () => {
    const invalid = [...byId("rear-stay-details").querySelectorAll("input")].find((input) => input.willValidate && !input.validity.valid);
    if (invalid) {
      stayMember.value = draftStay;
      reveal(invalid, true);
      invalid.reportValidity();
      return;
    }
    stashStay();
    setStay(stayMember.value);
  });
  byId("rear-add-bend").addEventListener("click", () => {
    const positions = [0, ...[...bendRows.children].map((row) => row.querySelector("input").valueAsNumber), 100];
    let best = {index: 0, gap: 0, middle: 0};
    positions.slice(1).forEach((value, index) => {
      const gap = value - positions[index];
      if (gap > best.gap) best = {index, gap, middle: (value + positions[index]) / 2};
    });
    if (!best.gap) return;
    const row = bendRow({fraction: best.middle / 100, offset_y_mm: draftStay.endsWith("_left") ? 12 : -12,
      offset_z_mm: 0, radius_mm: 60});
    bendRows.insertBefore(row, bendRows.children[best.index] ?? null);
    syncBends();
    row.querySelector("input").focus();
  });
  cancelButton.addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    if (ready && !byId("rear-editor-error").hidden) cancel();
  });
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (busy || !draft) return;
    if (!ready || base !== currentDocument()) {
      showError(text("rear.error.projectChanged"));
      byId("rear-editor-error").focus();
      return;
    }
    const invalid = [...form.elements].find((input) => input.willValidate && !input.validity.valid);
    if (invalid) {
      reveal(invalid, true);
      invalid.reportValidity();
      return;
    }
    draftFields();
    busy = true;
    showError();
    message("rear.status.checking");
    syncAvailability();
    try {
      await apply(draft, existing, () => {
        dialog.close();
        opener.focus();
      }, (failure) => {
        if (!dialog.open) dialog.showModal();
        const affectedStay = Object.keys(stayNames).find((role) => failure.message.includes(role));
        const bridgeError = /bridge/i.test(failure.message);
        if (affectedStay) setStay(affectedStay);
        if (bridgeError) {
          byId("rear-bridge-details").open = true;
          if (/nut recess/i.test(failure.message)) {
            for (const [role, editor] of bridges) {
              if (!editor.nut.disabled && editor.nut.checked
                  && (failure.message.includes(role) || !failure.message.includes("_bridge:"))) {
                editor.drilling.open = editor.nutSeat.open = true;
              }
            }
          }
        } else if (failure.message.endsWith(dropoutLinkError)) {
          byId("rear-stay-details").open = true;
          byId("rear-stay-offsets").open = true;
        } else if (/bend|stay.*radius/i.test(failure.message)) {
          byId("rear-stay-details").open = true;
          byId("rear-stay-bends").open = true;
        } else if (/flange/i.test(failure.message) || (affectedStay && draft.stays[affectedStay].dropout_flange && /hood/i.test(failure.message))) {
          byId("rear-stay-details").open = true;
          byId("rear-stay-flange").open = true;
        } else if (/recess|seat.*contain|plate|slot|hood/i.test(failure.message)) {
          byId("rear-dropout-details").open = true;
          if (/hood/i.test(failure.message)) byId("rear-hood-details").open = true;
        }
        message();
        const localized = errorMessage(failure);
        showError(localized);
        reportFailure(localized);
        byId("rear-editor-error").focus();
      });
    } finally {
      busy = false;
      syncAvailability();
    }
  });

  return {
    dialog, open, sync, syncSelection, errorMessage, renderClearance, planeReadings,
    refreshLanguage() { if (result) sync(result, false, plan ? (family === "seat" ? "seat_plan" : "top") : "side"); },
    setReady(value) { ready = value; syncAvailability(); },
    select(role) {
      if (!partNames[role]) return;
      activate();
      member.value = role;
      syncSelection();
    },
  };
}
