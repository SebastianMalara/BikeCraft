const ns = "http://www.w3.org/2000/svg";
const revolutionMs = 5000;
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

const line = (style, points) => ({style, points});
const dot = (style, center, radius) => ({style, center, radius});

function staticShapes({pose, contacts, bicycle}) {
  const {hip_xz_mm:hip, shoulder_xz_mm:shoulder, arm} = pose;
  return [
    ...bicycle.wheels.map(wheel => dot("rider-bike", wheel.center_xz_mm, wheel.radius_mm)),
    ...bicycle.paths_xz_mm.map(path => line("rider-bike", path)),
    line("rider-body", [hip, shoulder]),
    ...(arm.joint_xz_mm ? [line("rider-body", [shoulder, arm.joint_xz_mm, contacts.hand_xz_mm])] : []),
    ...[hip, shoulder, contacts.saddle_xz_mm, contacts.hand_xz_mm]
      .map(point => dot("rider-datum", point, 9)),
  ];
}

function legShapes(hip, pose) {
  const shapes = [];
  for (const side of ["left", "right"]) {
    const leg = pose[side];
    const style = "rider-" + side;
    shapes.push(line("rider-bike", [[0,0], leg.pedal_axis_xz_mm]));
    if (leg.knee.joint_xz_mm) {
      shapes.push(line(style, [hip, leg.knee.joint_xz_mm, leg.ankle_xz_mm]));
    }
    shapes.push(line(style, [leg.heel_xz_mm, leg.toe_xz_mm]),
      dot("rider-datum", leg.pedal_contact_xz_mm, 9));
  }
  return shapes;
}

function viewBox(shapes) {
  const points = shapes.flatMap(({points, center, radius}) => points ?? [
    [center[0] - radius, center[1] - radius],
    [center[0] + radius, center[1] + radius],
  ]);
  const xs = points.map(([x]) => x);
  const ys = points.map(([,z]) => -z);
  const minX = Math.min(...xs) - 35;
  const minY = Math.min(...ys) - 35;
  return [minX, minY, Math.max(...xs) - minX + 35, Math.max(...ys) - minY + 35].join(" ");
}

function draw(svg, data, fixedViewBox) {
  const shapes = [...staticShapes(data), ...legShapes(data.pose.hip_xz_mm, data.pose)];
  svg.setAttribute("viewBox", fixedViewBox ?? viewBox(shapes));
  svg.replaceChildren(...shapes.map(({style, points, center, radius}) => points
    ? element("polyline", {class:style, points:points.map(([x,z]) => x + "," + -z).join(" ")})
    : element("circle", {class:style, cx:center[0], cy:-center[1], r:radius})));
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

export function bindRider({entry, dialog, current, request, requestAnimation, save, download}) {
  const get = id => dialog.querySelector("#rider-" + id);
  const phase = get("phase");
  const torso = get("torso");
  const variable = get("variable-pitch");
  const fields = {...fieldGroup(get("body-fields"), bodyFields), ...fieldGroup(get("foot-fields"), footFields)};
  const pitch = fieldGroup(get("pitch-fields"), pitchFields);
  let ready = false;
  let saving = false;
  let exporting = false;
  let loading = false;
  let saved = false;
  let initialized = false;
  let report;
  let playback;
  let cycleLoading = false;
  let ticket = 0;
  let timer;

  function sync() {
    entry.disabled = !ready || exporting;
    get("controls").disabled = saving || exporting;
    get("close").disabled = saving;
    const usable = ready && report?.status === "ready" && !saving && !loading && !exporting;
    const playing = playback?.running ?? false;
    get("save").disabled = !usable || playing || cycleLoading;
    get("remove").hidden = !saved;
    get("remove").disabled = saving || exporting || !ready || playing || cycleLoading;
    get("download").disabled = !usable || playing;
    get("play").disabled = !usable || cycleLoading;
    get("play").textContent = playing ? "Pausa" : "Riproduci un giro";
    get("cycle-export").disabled = !usable || cycleLoading;
    get("gif-controls").disabled = !usable || cycleLoading;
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

  function showPose(data, fixedViewBox) {
    draw(get("plot"), data, fixedViewBox);
    const {arm, left, right} = data.pose;
    get("metrics").replaceChildren(...[
      measure("Ginocchio destro", right.knee),
      measure("Ginocchio sinistro", left.knee),
      measure("Gomito", arm),
    ].flat());
  }

  function showPhaseStatus(data) {
    get("status").textContent = (saved ? "Impostazioni presenti nel progetto. " : "Posa di studio. ")
      + "Destra a " + degrees(data.phase_deg) + ".";
  }

  function show(data) {
    get("study").hidden = data.status !== "ready";
    if (data.status !== "ready") {
      get("status").textContent = "Aggiungi nel progetto: " + data.missing.map(id => componentNames[id]).join(", ") + ".";
      return;
    }
    showPose(data);
    const summarize = side => {
      const {knee_range_deg:range, unreachable_samples:missed} = data.cycle[side];
      return (range ? range.map(degrees).join("–") : "nessuna posa raggiungibile")
        + (missed ? " · " + missed + "/" + data.cycle.samples_per_leg + " campioni fuori portata" : "");
    };
    get("cycle").textContent = "Giro campionato ogni " + degrees(data.cycle.step_deg) + ". Destra "
      + summarize("right") + ". Sinistra " + summarize("left") + "."
      + ([data.pose.left,data.pose.right].some(leg => leg.foot_basis === "nominal_foot") ? " Piede nominale dove manca la scarpa." : "");
    get("result").hidden = false;
    showPhaseStatus(data);
  }

  function pausePlayback() {
    if (!playback?.running) return;
    cancelAnimationFrame(playback.request);
    playback.running = false;
    if (dialog.open) showPhaseStatus(report);
    sync();
  }

  function clearPlayback() {
    pausePlayback();
    playback = undefined;
    cycleLoading = false;
  }

  async function preparePlayback() {
    if (playback) return playback;
    if (cycleLoading || report?.status !== "ready") return;
    const revision = ++ticket;
    cycleLoading = true;
    message();
    get("status").textContent = "Preparazione del giro…";
    sync();
    try {
      const data = await request({document:current(), configuration:report.configuration,
        phase_deg:report.phase_deg, include_frames:true});
      if (revision !== ticket || !dialog.open) return;
      const frames = data.cycle.frames;
      const box = viewBox([...staticShapes(data),
        ...frames.flatMap(frame => legShapes(data.pose.hip_xz_mm, frame))]);
      playback = {data, frames, box, index:0, running:false};
      showPhaseStatus(report);
      return playback;
    } catch (error) {
      if (revision === ticket && dialog.open) {
        showPhaseStatus(report);
        message(error.message, true);
      }
    } finally {
      if (revision === ticket) {
        cycleLoading = false;
        sync();
      }
    }
  }

  function showFrame(active, index) {
    active.index = index;
    const frame = active.frames[index];
    phase.value = frame.phase_deg;
    get("phase-value").textContent = degrees(frame.phase_deg);
    report = {...report, phase_deg:frame.phase_deg,
      pose:{...report.pose, left:frame.left, right:frame.right}};
    showPose(report, active.box);
  }

  function play(active) {
    active.running = true;
    showFrame(active, active.index);
    const delay = revolutionMs / active.frames.length;
    const start = performance.now() - active.index * delay;
    get("status").textContent = "Riproduzione della pedalata. Un giro in cinque secondi.";
    function tick(now) {
      if (playback !== active || !active.running || !dialog.open) return;
      const index = Math.max(0, Math.floor((now - start) / delay));
      if (index >= active.frames.length) {
        showFrame(active, 0);
        pausePlayback();
        return;
      }
      if (index !== active.index) showFrame(active, index);
      active.request = requestAnimationFrame(tick);
    }
    active.request = requestAnimationFrame(tick);
    sync();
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
    if (!initialized || saving || exporting) return;
    get("gif-status").textContent = "";
    clearPlayback();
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
    get("gif-status").textContent = "";
    dialog.showModal();
    sync();
    void calculate({}, ++ticket);
  });
  get("controls").addEventListener("input", schedule);
  get("play").addEventListener("click", async () => {
    if (playback?.running) {
      pausePlayback();
      return;
    }
    const active = await preparePlayback();
    if (active && active === playback && dialog.open && !document.hidden) {
      play(active);
      if (document.activeElement === document.body) get("play").focus();
    }
  });
  get("cycle-export").addEventListener("click", async () => {
    const active = await preparePlayback();
    if (active && active === playback && dialog.open) {
      download(JSON.stringify({...active.data,saved},null,2) + "\n", "application/json", "giro-pedalata.json");
      if (document.activeElement === document.body) get("cycle-export").focus();
    }
  });
  document.addEventListener("visibilitychange", () => { if (document.hidden) pausePlayback(); });
  get("gif-form").addEventListener("input", () => { get("gif-status").textContent = ""; });
  get("gif-form").addEventListener("submit", async event => {
    event.preventDefault();
    if (exporting || get("gif-controls").disabled) return;
    pausePlayback();
    const revision = ++ticket;
    const active = () => revision === ticket && dialog.open;
    const payload = {document:current(), configuration:report.configuration,
      phase_deg:report.phase_deg, frame_count:get("gif-frames").valueAsNumber};
    const settings = {width_px:get("gif-width").valueAsNumber, delay_ms:get("gif-delay").valueAsNumber,
      repeat:get("gif-repeat").checked};
    exporting = true;
    get("gif-status").textContent = "Calcolo dei fotogrammi…";
    sync();
    try {
      const scene = await requestAnimation("studio.rider_animation",payload);
      if (!active()) return;
      get("gif-status").textContent = "Codifica del GIF…";
      const gif = await requestAnimation("studio.gif",{frames:scene.frames, settings});
      if (!active()) return;
      download(gif,"image/gif","pedalata-bikecraft.gif");
      get("gif-status").textContent = "GIF della pedalata pronto.";
    } catch (error) {
      if (active()) get("gif-status").textContent = error.message;
    } finally {
      exporting = false;
      sync();
      if (active() && (document.activeElement === dialog || !dialog.contains(document.activeElement))) {
        get("gif-download").focus();
      }
      if (!dialog.open && document.activeElement === document.body && !entry.disabled) entry.focus();
    }
  });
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
    clearPlayback();
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
