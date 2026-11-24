import {bindAriaLabel, bindMessage, localizedOption, number, text} from "./i18n.js";

const options = [
  ["flat_mount", "Flat mount"], ["flat_thru", "Flat thru-bolt"],
  ["post_mount", "Post mount"], ["is_mount", "International Standard"],
];
const primary = [
  ["rotor_diameter_mm", "brake.rotorDiameter", 120, 240],
  ["caliper_angle_deg", "brake.caliperAngle", -180, 180],
];
const advanced = [
  ["rotor_thickness_mm", "brake.rotorThickness", 1, 4],
  ["track_width_mm", "brake.trackWidth", 5, 30],
  ["rotor_inset_mm", "brake.rotorInset", 2, 40],
  ["mount_inset_mm", "brake.mountInset", 0, 40],
  ["mount_radius_mm", "brake.mountRadius", 25, 180],
];

const rimPrimary = [
  ["mount_radius_mm", "brake.rimRadius", 120, 450],
  ["pad_drop_mm", "brake.padDrop", 0, 35],
];
const rimAdvanced = [
  ["angle_deg", "brake.rimAngle", -180, 180],
  ["mount_setback_mm", "brake.rimSetback", -60, 60],
  ["pad_gap_mm", "brake.padGap", 0, 12],
  ["pad_height_mm", "brake.padHeight", 3, 16],
  ["pad_length_mm", "brake.padLength", 20, 70],
];

function disclosure(title) {
  const details = document.createElement("details");
  details.className = "advanced-controls";
  const summary = document.createElement("summary");
  bindMessage(summary, title);
  details.append(summary);
  return details;
}

const caliperDimensions = [
  ["stud_diameter_mm", "brake.studDiameter", 30],
  ["stud_length_mm", "brake.studLength", 100],
  ["stud_threaded_length_mm", "brake.studThread", 100],
  ["nut_head_diameter_mm", "brake.nutHead", 60],
  ["nut_barrel_diameter_mm", "brake.nutBarrel", 60],
  ["nut_barrel_length_mm", "brake.nutLength", 100],
  ["nut_thread_depth_mm", "brake.nutThread", 100],
  ["min_engagement_mm", "brake.minEngagement", 100],
];
const attachmentLabels = {
  missing_bridge: "brake.noBridge",
  missing_hole: "brake.noHole",
  undefined_orientation: "brake.noOrientation",
};
const fitLabels = {
  missing_nut_seat: "brake.noNutSeat",
  nut_seat_on_brake_face: "brake.sameFace",
  hardware_unknown: "brake.hardwareUnknown",
  interference: "brake.interference",
  no_bearing_overlap: "brake.noOverlap",
  no_radial_thread_overlap: "brake.noThreadOverlap",
  insufficient_engagement: "brake.insufficient",
  within_declared_dimensions: "brake.fit",
};

function bridgeEditor(parent, edit) {
  const details = disclosure("brake.bridge");
  const grid = document.createElement("div");
  grid.className = "input-grid";
  function label(container, title, input) {
    const element = document.createElement("label");
    bindMessage(element, title);
    element.append(input);
    if (input instanceof HTMLSelectElement) bindAriaLabel(input, title);
    container.append(element);
    return element;
  }
  const bridge = document.createElement("select");
  for (const [value, text] of [["", "brake.free"], ["seat_bridge", "brake.seatBridge"], ["chain_bridge", "brake.chainBridge"]]) {
    bridge.add(localizedOption(text, value));
  }
  label(grid, "brake.rearReference", bridge);
  const side = document.createElement("select");
  side.add(localizedOption("brake.positive", "positive"));
  side.add(localizedOption("brake.negative", "negative"));
  const sideField = label(grid, "brake.face", side);
  const faceHelp = document.createElement("p");
  bindMessage(faceHelp, "brake.faceHelp");
  const metric = document.createElement("p");
  metric.setAttribute("role", "status");
  const hardware = disclosure("brake.hardware");
  hardware.id = "brake-hardware";
  const hardwareGrid = document.createElement("div");
  hardwareGrid.className = "input-grid";
  const inputs = new Map();
  for (const [key, title, max] of caliperDimensions) {
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.min = .01;
    input.max = max;
    input.id = "brake-" + key;
    label(hardwareGrid, title, input);
    inputs.set(key, input);
  }
  const boreDepth = document.createElement("input");
  boreDepth.type = "number";
  boreDepth.step = "any";
  boreDepth.min = .01;
  boreDepth.max = 100;
  boreDepth.id = "brake-nut_bore_depth_mm";
  const boreDepthField = label(hardwareGrid, "brake.blindDepth", boreDepth);
  const shape = disclosure("brake.nutShape");
  shape.id = "brake-nut-shape";
  const shapeGrid = document.createElement("div");
  shapeGrid.className = "input-grid";
  const shapeKind = document.createElement("select");
  for (const [value,text] of [["","brake.noShape"],["through","brake.through"],["blind","brake.blind"]]) {
    shapeKind.add(localizedOption(text,value));
  }
  label(shapeGrid, "brake.boreType", shapeKind);
  const shapeFields = new Map();
  for (const [key,title] of [["head_height_mm","brake.headHeight"],["bore_diameter_mm","brake.boreDiameter"]]) {
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.min = .01;
    input.max = 60;
    input.id = "brake-" + key;
    label(shapeGrid,title,input);
    shapeFields.set(key,input);
  }
  const shapeHelp = document.createElement("p");
  bindMessage(shapeHelp, "brake.shapeHelp");
  shape.append(shapeGrid,shapeHelp);
  const help = document.createElement("p");
  bindMessage(help, "brake.hardwareHelp");
  const values = document.createElement("p");
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  const actions = document.createElement("div");
  actions.className = "actions";
  const apply = document.createElement("button");
  apply.type = "button";
  bindMessage(apply, "brake.applyHardware");
  const clear = document.createElement("button");
  clear.type = "button";
  bindMessage(clear, "brake.clearHardware");
  actions.append(apply, clear);
  hardware.append(help, hardwareGrid, shape, values, error, actions);
  details.append(grid, faceHelp, metric, hardware);
  parent.append(details);

  let saved;
  let hardwareKey;
  let available = false;
  let ready = false;
  function syncControls() {
    bridge.disabled = !available || !ready;
    side.disabled = bridge.disabled || !saved;
    for (const input of [...inputs.values(), shapeKind, apply]) input.disabled = side.disabled;
    boreDepthField.hidden = shapeKind.value === "through";
    boreDepth.disabled = side.disabled || boreDepthField.hidden;
    for (const input of shapeFields.values()) {
      input.parentElement.hidden = !shapeKind.value;
      input.disabled = side.disabled || !shapeKind.value;
    }
    clear.disabled = side.disabled || !saved?.hardware;
  }
  const config = () => ({bridge:bridge.value, body_side:side.value});
  for (const input of [bridge, side]) {
    input.addEventListener("input", (event) => {
      event.stopPropagation();
      edit({bridge_mount:bridge.value ? {...config(), ...(saved?.hardware && {hardware:saved.hardware})} : null});
    });
  }
  for (const input of [...inputs.values(), boreDepth, ...shapeFields.values()]) {
    input.addEventListener("input", (event) => event.stopPropagation());
  }
  shapeKind.addEventListener("input", (event) => {
    event.stopPropagation();
    syncControls();
  });
  apply.addEventListener("click", () => {
    const checked = [...inputs.values()];
    if (!boreDepth.disabled && (boreDepth.value || boreDepth.validity.badInput || shapeKind.value === "blind")) {
      checked.push(boreDepth);
    }
    if (shapeKind.value) checked.push(...shapeFields.values());
    const invalid = checked.find(input => !Number.isFinite(input.valueAsNumber) || !input.validity.valid);
    if (invalid) {
      bindMessage(error, "brake.positiveValues");
      error.hidden = false;
      invalid.focus();
      return;
    }
    const measured = Object.fromEntries([...inputs].map(([key,input]) => [key,input.valueAsNumber]));
    if (measured.stud_threaded_length_mm > measured.stud_length_mm
        || measured.nut_barrel_diameter_mm > measured.nut_head_diameter_mm
        || !boreDepth.disabled && boreDepth.valueAsNumber < measured.nut_thread_depth_mm) {
      bindMessage(error, "brake.invalidThreads");
      error.hidden = false;
      return;
    }
    error.hidden = true;
    if (!boreDepth.disabled && boreDepth.value) measured.nut_bore_depth_mm = boreDepth.valueAsNumber;
    if (shapeKind.value) {
      const dimensions = Object.fromEntries([...shapeFields].map(([key,input]) => [key,input.valueAsNumber]));
      const length = dimensions.head_height_mm + measured.nut_barrel_length_mm;
      if (dimensions.bore_diameter_mm >= measured.nut_barrel_diameter_mm - .02
          || measured.nut_head_diameter_mm <= measured.nut_barrel_diameter_mm + .02
          || (shapeKind.value === "blind" ? measured.nut_bore_depth_mm >= length - .01
            : measured.nut_thread_depth_mm > length)) {
        bindMessage(error, "brake.invalidBore");
        error.hidden = false;
        return;
      }
      measured.nut_shape = {...dimensions, bore_kind:shapeKind.value};
    }
    edit({bridge_mount:{...config(), hardware:measured}});
  });
  clear.addEventListener("click", () => {
    error.hidden = true;
    edit({bridge_mount:config()});
  });

  return {
    sync(current, report, visible, reset) {
      saved = current;
      available = visible;
      details.hidden = !available;
      if (!available || reset) details.open = hardware.open = shape.open = false;
      bridge.value = current?.bridge ?? "";
      side.value = current?.body_side ?? "positive";
      sideField.hidden = faceHelp.hidden = hardware.hidden = !current;
      syncControls();
      const key = JSON.stringify(current?.hardware);
      if (reset || key !== hardwareKey) {
        hardwareKey = key;
        for (const [name,input] of inputs) input.value = current?.hardware?.[name] ?? "";
        boreDepth.value = current?.hardware?.nut_bore_depth_mm ?? "";
        shapeKind.value = current?.hardware?.nut_shape?.bore_kind ?? "";
        for (const [name,input] of shapeFields) input.value = current?.hardware?.nut_shape?.[name] ?? "";
        syncControls();
        error.hidden = true;
      }
      const fit = report?.hardware_fit;
      if (report?.status === "attached") {
        const fitCopy = fitLabels[fit?.status];
        bindMessage(metric, fitCopy ? "brake.axleToFaceFit" : "brake.axleToFace", () => ({
          distance:number(report.axle_to_body_face_xz_mm), fit:fitCopy ? text(fitCopy) : "",
        }));
      } else {
        bindMessage(metric, attachmentLabels[report?.status]);
      }
      bindMessage(values, Number.isFinite(fit?.engagement_mm) && "brake.fitValues", () => ({
        engagement:number(fit.engagement_mm), minimum:number(fit.min_engagement_mm),
        stud:number(fit.stud_radial_clearance_mm), barrel:number(fit.nut_barrel_radial_clearance_mm),
        head:number(fit.nut_head_radial_clearance_mm),
        bottom:Number.isFinite(fit.blind_bottom_clearance_mm)
          ? text("brake.bottom", {value:number(fit.blind_bottom_clearance_mm)}) : "",
      }));
    },
    setReady(value) {
      ready = value;
      syncControls();
    },
  };
}

export function bindBrakes(parent, editSide) {
  const panel = document.createElement("section");
  panel.id = "brake-panel";
  const introduction = document.createElement("p");
  bindMessage(introduction, "brake.intro");

  const sides = {};
  for (const [side, name] of [["front", "brake.front"], ["rear", "brake.rear"]]) {
    const details = disclosure(name);
    details.className = "brake-side";
    details.id = "brake-" + side;
    details.name = "brake-sides";
    const button = document.createElement("button");
    button.type = "button";
    button.id = "brake-toggle-" + side;
    const editor = document.createElement("div");
    editor.id = `brake-${side}-disc-editor`;
    const grid = document.createElement("div");
    grid.className = "input-grid";
    const dimensions = disclosure("brake.discDimensions");
    const dimensionGrid = document.createElement("div");
    dimensionGrid.className = "input-grid";
    const inputs = new Map();
    const rimInputs = new Map();
    const caliperInputs = new Map();
    function field(container, key, title, input, target = inputs) {
      input.id = `brake-${side}-${target === rimInputs ? "rim-" : ""}${key}`;
      const label = document.createElement("label");
      label.htmlFor = input.id;
      const text = document.createElement("span");
      text.id = input.id + "-label";
      bindMessage(text, title);
      input.setAttribute("aria-labelledby", text.id);
      label.append(text, input);
      container.append(label);
      target?.set(key, input);
    }
    function numbers(container, definitions, target) {
      for (const [key, title, min, max] of definitions) {
        const input = document.createElement("input");
        input.type = "number";
        input.min = min;
        input.max = max;
        input.step = "any";
        input.required = true;
        field(container, key, title, input, target);
      }
    }
    numbers(grid, primary, inputs);
    const automatic = document.createElement("input");
    automatic.type = "checkbox";
    automatic.id = `brake-${side}-automatic`;
    const automaticLabel = document.createElement("label");
    automaticLabel.className = "choice";
    const automaticText = document.createElement("span");
    bindMessage(automaticText, "brake.automaticPlacement");
    automaticLabel.append(automatic, automaticText);
    grid.prepend(automaticLabel);
    const angleHelp = document.createElement("p");
    bindMessage(angleHelp, "brake.automaticHelp");
    grid.append(angleHelp);
    numbers(dimensionGrid, advanced, inputs);
    const caliperDetails = disclosure("brake.caliperEnvelope");
    caliperDetails.id = `brake-${side}-caliper`;
    const caliperGrid = document.createElement("div");
    caliperGrid.className = "input-grid";
    numbers(caliperGrid, [["radial_length_mm", "brake.caliperRadial", 10, 50], ["cheek_thickness_mm", "brake.caliperCheek", 2, 20], ["tangential_width_mm", "brake.caliperWidth", 10, 100]], caliperInputs);
    const caliperHelp = document.createElement("p");
    bindMessage(caliperHelp, "brake.caliperEnvelopeHelp");
    caliperDetails.append(caliperGrid, caliperHelp);
    dimensionGrid.append(caliperDetails);
    const mount = document.createElement("select");
    for (const [value, text] of options) {
      if (value !== "flat_thru" || side === "front") mount.add(new Option(text, value));
    }
    field(grid, "mount_family", "brake.mountFamily", mount);
    const adapter = document.createElement("select");
    adapter.add(localizedOption("common.absent", "false"));
    adapter.add(localizedOption("brake.generic", "true"));
    field(grid, "adapter", "brake.adapter", adapter);

    const metric = document.createElement("p");
    metric.id = "brake-metric-" + side;
    const help = document.createElement("p");
    bindMessage(help, "brake.discHelp");
    dimensionGrid.prepend(automaticLabel, inputs.get("caliper_angle_deg").parentElement, angleHelp, adapter.parentElement);
    dimensions.append(dimensionGrid, help);
    editor.append(grid, metric, dimensions);
    const kind = document.createElement("select");
    kind.add(localizedOption("brake.disc", "disc"));
    kind.add(localizedOption("brake.rim", "rim"));
    field(details, "kind", "brake.type", kind, null);
    const rimEditor = document.createElement("div");
    rimEditor.id = `brake-${side}-rim-editor`;
    const rimGrid = document.createElement("div");
    rimGrid.className = "input-grid";
    const rimMount = document.createElement("select");
    rimMount.add(localizedOption("brake.central", "central"));
    rimMount.add(localizedOption("brake.cantilever", "cantilever"));
    field(rimGrid, "mount_family", "brake.rimMount", rimMount, rimInputs);
    numbers(rimGrid, rimPrimary, rimInputs);
    numbers(rimGrid, [["boss_spacing_mm", "brake.bossSpacing", 40, 130]], rimInputs);
    const rimMetric = document.createElement("p");
    rimMetric.setAttribute("role", "status");
    const rimDimensions = disclosure("brake.padDimensions");
    const rimDimensionGrid = document.createElement("div");
    rimDimensionGrid.className = "input-grid";
    numbers(rimDimensionGrid, rimAdvanced, rimInputs);
    const rimHelp = document.createElement("p");
    bindMessage(rimHelp, "brake.rimHelp");
    rimDimensions.append(rimDimensionGrid);
    rimEditor.append(rimGrid, rimMetric, rimHelp, rimDimensions);
    const bridgeMount = side === "rear" ? bridgeEditor(rimEditor, changes => editSide(side,changes)) : null;

    const actions = document.createElement("div");
    actions.className = "actions brake-actions";
    actions.append(button);
    details.append(editor, rimEditor, actions);
    panel.append(details);
    const record = {details, dimensions, rimDimensions, button, kind, inputs, rimInputs, caliperInputs, metric, rimMetric, bridgeMount, automatic, current: null};
    const spacing = rimInputs.get("boss_spacing_mm");
    function availability() {
      const active = record.current && (record.current.kind ?? "disc") === kind.value;
      editor.hidden = !active || kind.value !== "disc";
      rimEditor.hidden = !active || kind.value !== "rim";
      for (const input of inputs.values()) input.disabled = editor.hidden;
      automatic.disabled = editor.hidden;
      inputs.get("caliper_angle_deg").disabled ||= automatic.checked;
      for (const input of rimInputs.values()) input.disabled = rimEditor.hidden;
      for (const input of caliperInputs.values()) input.disabled = editor.hidden;
      spacing.parentElement.hidden = rimMount.value !== "cantilever";
      spacing.disabled ||= spacing.parentElement.hidden;
      for (const key of ["mount_radius_mm","mount_setback_mm","angle_deg"]) {
        const input = rimInputs.get(key);
        input.parentElement.hidden = Boolean(record.current?.bridge_mount);
        input.disabled ||= input.parentElement.hidden;
      }
    }
    record.availability = availability;
    automatic.addEventListener("input", () => {
      availability();
      editSide(side, {caliper_angle_deg: automatic.checked ? null : inputs.get("caliper_angle_deg").valueAsNumber});
    });
    kind.addEventListener("input", (event) => {
      availability();
      if (!record.current) event.stopPropagation();
    });
    rimMount.addEventListener("input", availability);
    sides[side] = record;
    button.addEventListener("click", () => editSide(side, record.current ? null : kind.value === "rim" ? {kind: "rim"} : {}));
  }
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.hidden = true;
  const notes = disclosure("diagram.advanced");
  notes.append(introduction);
  panel.append(error, notes);
  parent.append(panel);
  return {
    panel,
    sync(settings, resolved, resetInputs) {
      for (const [side, record] of Object.entries(sides)) {
        const current = settings?.[side] ?? null;
        record.current = current;
        record.automatic.checked = current?.caliper_angle_deg == null;
        if (current || resetInputs) record.kind.value = current?.kind ?? "disc";
        const action = current ? "brake.remove" : "brake.add";
        bindMessage(record.button, action);
        bindAriaLabel(record.button, action + (side === "front" ? "Front" : "Rear"));
        if (resetInputs || !current || current.kind === "rim") record.dimensions.open = false;
        if (resetInputs || current?.kind !== "rim") record.rimDimensions.open = false;
        for (const [key, input] of [...record.inputs, ...record.rimInputs]) {
          const value = String((key === "caliper_angle_deg" ? current?.[key] ?? resolved?.sides[side]?.caliper_angle_deg : current?.[key]) ?? "");
          if (input.value !== value || input.validity.badInput) input.value = value;
        }
        const caliper = current?.caliper_envelope ?? {radial_length_mm:16, cheek_thickness_mm:6, tangential_width_mm:34};
        for (const [key, input] of record.caliperInputs) {
          const value = String(caliper[key]);
          if (input.value !== value || input.validity.badInput) input.value = value;
        }
        record.availability();
        const solved = resolved?.sides[side];
        record.bridgeMount?.sync(current?.bridge_mount, solved?.bridge_mount,
          current?.kind === "rim" && current.mount_family === "central", resetInputs);
        const pitch = solved?.bolt_spacing_mm;
        bindMessage(record.metric, solved?.kind !== "rim" && Number.isFinite(pitch) && "brake.pitch",
          () => ({value:number(pitch)}));
        bindMessage(record.rimMetric, solved?.kind === "rim" && "brake.radialReach", () => ({
          value:number(solved.signed_radial_reach_mm),
          alignment:text(solved.pad_rim_alignment === "overhang" ? "brake.overhang" : "brake.aligned"),
        }));
      }
      if (resetInputs) sides.front.details.open = true;
    },
    changes() {
      const changes = {};
      for (const [side, record] of Object.entries(sides)) {
        if (!record.current) continue;
        const currentKind = record.current.kind ?? "disc";
        if (record.kind.value !== currentKind) {
          changes[side] = {kind: record.kind.value};
          continue;
        }
        if (currentKind === "disc") {
          const angle = record.automatic.checked ? null : record.inputs.get("caliper_angle_deg").valueAsNumber;
          if (angle !== record.current.caliper_angle_deg) (changes[side] ??= {}).caliper_angle_deg = angle;
          const previous = record.current.caliper_envelope ?? {radial_length_mm:16, cheek_thickness_mm:6, tangential_width_mm:34};
          const next = Object.fromEntries([...record.caliperInputs].map(([key,input]) => [key,input.valueAsNumber]));
          if (Object.keys(next).some(key => next[key] !== previous[key])) (changes[side] ??= {}).caliper_envelope = next;
        }
        const active = currentKind === "rim" ? record.rimInputs : record.inputs;
        for (const [key, input] of active) {
          if (input.disabled) continue;
          const value = key === "adapter" ? input.value === "true"
            : input.type === "number" ? input.valueAsNumber : input.value;
          if (value !== record.current[key]) (changes[side] ??= {})[key] = value;
        }
      }
      return changes;
    },
    setReady(ready) {
      for (const record of Object.values(sides)) {
        record.button.disabled = !ready;
        record.bridgeMount?.setReady(ready);
      }
    },
    setError(message = "") {
      error.textContent = message;
      error.hidden = !message;
    },
    select(side) {
      sides[side].details.open = true;
    },
  };
}
