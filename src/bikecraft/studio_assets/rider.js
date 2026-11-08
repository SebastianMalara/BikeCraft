const ns = "http://www.w3.org/2000/svg";
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits:1});
const degrees = value => number.format(value) + "°";
const bodyFields = [
  ["thigh_mm", "Anca–ginocchio (mm)", 100, 800],
  ["shank_mm", "Ginocchio–caviglia (mm)", 100, 800],
  ["torso_mm", "Anca–spalla (mm)", 120, 950],
  ["upper_arm_mm", "Spalla–gomito (mm)", 80, 650],
  ["forearm_mm", "Gomito–presa (mm)", 80, 650],
  ["hip_x_mm", "Anca X dalla sella (mm)", -150, 150],
  ["hip_z_mm", "Anca Z dalla sella (mm)", 0, 250],
];
const footFields = [
  ["ankle_from_heel_mm", "Caviglia dal tallone (mm)", 0, 400],
  ["ankle_above_sole_mm", "Caviglia dalla suola (mm)", 0, 150],
  ["nominal_foot_mm", "Lunghezza senza scarpa montata (mm)", 120, 400],
  ["nominal_heel_to_pedal_mm", "Tallone–pedale senza scarpa (mm)", 1, 399],
];
const pitchFields = [
  ["phase_a_deg", "Fase A (°)", 0, 359.999999],
  ["pitch_a_deg", "Inclinazione A (°)", -45, 45],
  ["phase_b_deg", "Fase B (°)", 0, 359.999999],
  ["pitch_b_deg", "Inclinazione B (°)", -45, 45],
];
const initialPitch = {phase_a_deg:90, pitch_a_deg:10, phase_b_deg:270, pitch_b_deg:-10};
const componentNames = {seating:"sella e reggisella", front_end:"forcella e cockpit", drivetrain:"trasmissione"};
const diagnoses = {too_far:"Appoggio troppo lontano", too_close:"Appoggio troppo vicino", coincident:"Appoggio coincidente"};

function element(tag, attributes) {
  const node = document.createElementNS(ns, tag);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  return node;
}

function draw(svg, {pose, contacts, bicycle}) {
  const parts = [];
  const bounds = [];
  const line = (name, points) => {
    bounds.push(...points);
    parts.push(element("polyline", {class:name, points:points.map(([x,z]) => x + "," + -z).join(" ")}));
  };
  const dot = (name, [x,z], radius) => {
    bounds.push([x - radius, z - radius], [x + radius, z + radius]);
    parts.push(element("circle", {class:name, cx:x, cy:-z, r:radius}));
  };
  for (const wheel of bicycle.wheels) dot("rider-bike", wheel.center_xz_mm, wheel.radius_mm);
  for (const path of bicycle.paths_xz_mm) line("rider-bike", path);
  const hip = pose.hip_xz_mm;
  const shoulder = pose.shoulder_xz_mm;
  line("rider-bike", [[0,0], pose.left.pedal_axis_xz_mm]);
  line("rider-bike", [[0,0], pose.right.pedal_axis_xz_mm]);
  for (const side of ["left", "right"]) {
    const leg = pose[side];
    const style = "rider-" + side;
    if (leg.knee.joint_xz_mm) line(style, [hip, leg.knee.joint_xz_mm, leg.ankle_xz_mm]);
    line(style, [leg.heel_xz_mm, leg.toe_xz_mm]);
    dot("rider-datum", leg.pedal_contact_xz_mm, 9);
  }
  line("rider-body", [hip, shoulder]);
  if (pose.arm.joint_xz_mm) line("rider-body", [shoulder, pose.arm.joint_xz_mm, contacts.hand_xz_mm]);
  for (const point of [hip, shoulder, contacts.saddle_xz_mm, contacts.hand_xz_mm]) dot("rider-datum", point, 9);
  const xs = bounds.map(([x]) => x);
  const ys = bounds.map(([,z]) => -z);
  const minX = Math.min(...xs) - 35;
  const minY = Math.min(...ys) - 35;
  svg.setAttribute("viewBox", [minX,minY,Math.max(...xs) - minX + 35,Math.max(...ys) - minY + 35].join(" "));
  svg.replaceChildren(...parts);
}

function fieldGroup(container, definitions) {
  return Object.fromEntries(definitions.map(([id, title, min, max]) => {
    const label = document.createElement("label");
    label.textContent = title;
    const input = document.createElement("input");
    input.type = "number";
    input.min = min;
    input.max = max;
    input.step = "any";
    input.required = true;
    label.append(input);
    container.append(label);
    return [id,input];
  }));
}

export function bindRider({entry, dialog, current, request, save, download}) {
  const get = id => dialog.querySelector("#rider-" + id);
  const phase = get("phase");
  const torso = get("torso");
  const variable = get("variable-pitch");
  const fields = {...fieldGroup(get("body-fields"), bodyFields), ...fieldGroup(get("foot-fields"), footFields)};
  const pitch = fieldGroup(get("pitch-fields"), pitchFields);
  let ready = false;
  let saving = false;
  let loading = false;
  let saved = false;
  let initialized = false;
  let report;
  let ticket = 0;
  let timer;

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = saving;
    get("close").disabled = saving;
    get("save").disabled = saving || loading || !ready || report?.status !== "ready";
    get("remove").hidden = !saved;
    get("remove").disabled = saving || !ready;
    get("download").disabled = saving || loading || report?.status !== "ready";
  }

  function message(text = "", focus = false) {
    get("error").textContent = text;
    get("error").hidden = !text;
    if (text && focus && dialog.open) get("error").focus();
  }

  function labels() {
    get("phase-value").textContent = degrees(phase.valueAsNumber);
    get("torso-value").textContent = degrees(torso.valueAsNumber);
    get("pitch-fields").hidden = !variable.checked;
  }

  function populate(data) {
    const config = data.configuration;
    phase.value = data.phase_deg ?? 0;
    torso.value = config.torso_deg;
    for (const [key,input] of Object.entries(fields)) input.value = config[key];
    variable.checked = Boolean(config.foot_motion);
    for (const [key,input] of Object.entries(pitch)) input.value = (config.foot_motion ?? initialPitch)[key];
    labels();
  }

  function measure(label, joint) {
    const term = document.createElement("dt");
    const value = document.createElement("dd");
    term.textContent = label;
    value.textContent = joint.angle_deg === null
      ? diagnoses[joint.status] + (joint.reach_gap_mm > 0 ? " · " + number.format(joint.reach_gap_mm) + " mm" : "")
      : degrees(joint.angle_deg);
    return [term, value];
  }

  function show(data) {
    get("study").hidden = data.status !== "ready";
    if (data.status !== "ready") {
      get("status").textContent = "Aggiungi nel progetto: " + data.missing.map(id => componentNames[id]).join(", ") + ".";
      return;
    }
    draw(get("plot"), data);
    const {arm, left, right} = data.pose;
    get("metrics").replaceChildren(...[
      measure("Ginocchio destro", right.knee),
      measure("Ginocchio sinistro", left.knee),
      measure("Gomito", arm),
    ].flat());
    const summarize = side => {
      const {knee_range_deg:range, unreachable_samples:missed} = data.cycle[side];
      return (range ? range.map(degrees).join("–") : "nessuna posa raggiungibile")
        + (missed ? " · " + missed + "/" + data.cycle.samples_per_leg + " campioni fuori portata" : "");
    };
    get("cycle").textContent = "Giro campionato ogni " + degrees(data.cycle.step_deg) + ". Destra "
      + summarize("right") + ". Sinistra " + summarize("left") + "."
      + ([left,right].some(leg => leg.foot_basis === "nominal_foot") ? " Piede nominale dove manca la scarpa." : "");
    get("result").hidden = false;
    get("status").textContent = (saved ? "Impostazioni presenti nel progetto. " : "Posa di studio. ")
      + "Destra a " + degrees(data.phase_deg) + ".";
  }

  async function calculate(payload, revision) {
    try {
      const data = await request({document:current(), ...payload});
      if (revision !== ticket || !dialog.open) return;
      report = data;
      const first = !initialized;
      if (first) {
        saved = data.saved;
        populate(data);
        initialized = true;
      }
      show(data);
      if (first && data.status === "ready") phase.focus();
    } catch (error) {
      if (revision === ticket && dialog.open) {
        get("result").hidden = true;
        get("status").textContent = "";
        message(error.message);
      }
    } finally {
      if (revision === ticket) {
        loading = false;
        sync();
      }
    }
  }

  function schedule() {
    if (!initialized || saving) return;
    const revision = ++ticket;
    clearTimeout(timer);
    labels();
    report = undefined;
    message();
    const active = [...Object.values(fields), ...(variable.checked ? Object.values(pitch) : [])];
    const invalid = active.find(input => !input.validity.valid);
    if (invalid) {
      loading = false;
      get("result").hidden = true;
      message("Controlla il valore di «" + invalid.parentElement.firstChild.textContent + "».");
      get("status").textContent = "";
      sync();
      return;
    }
    const values = inputs => Object.fromEntries(Object.entries(inputs).map(([key,input]) => [key,input.valueAsNumber]));
    const configuration = {...values(fields), torso_deg:torso.valueAsNumber,
      foot_motion:variable.checked ? values(pitch) : null};
    loading = true;
    get("status").textContent = "Calcolo della posa…";
    sync();
    timer = setTimeout(() => calculate({configuration,phase_deg:phase.valueAsNumber}, revision), 100);
  }

  entry.addEventListener("click", () => {
    initialized = false;
    saved = false;
    report = undefined;
    loading = true;
    get("study").hidden = true;
    get("result").hidden = true;
    for (const details of dialog.querySelectorAll("details")) details.open = false;
    message();
    get("status").textContent = "Lettura degli appoggi…";
    dialog.showModal();
    sync();
    void calculate({}, ++ticket);
  });
  get("controls").addEventListener("input", schedule);
  get("download").addEventListener("click", () => {
    if (report?.status === "ready") download(JSON.stringify(report,null,2) + "\n", "application/json", "studio-postura.json");
  });
  async function persist(configuration) {
    if (saving || !ready) return;
    saving = true;
    message();
    sync();
    try {
      const applied = await save(configuration, error => message(error.message, true));
      if (applied && dialog.open) {
        saved = configuration !== null;
        if (report) report = {...report,saved};
        get("status").textContent = saved ? "Impostazioni salvate nel progetto." : "Impostazioni rimosse dal progetto.";
      }
    } finally {
      saving = false;
      sync();
    }
  }
  get("save").addEventListener("click", () => { if (report?.status === "ready") void persist(report.configuration); });
  get("remove").addEventListener("click", () => void persist(null));
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (saving) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    ticket++;
    clearTimeout(timer);
    if (!entry.disabled) entry.focus();
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
