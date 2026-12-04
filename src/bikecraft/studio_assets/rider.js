import {bindDrawingView} from "./drawing-view.js";
import {bindMessage, number, text} from "./i18n.js";
import {avatarNotice} from "./rider-profile.js";

const ns = "http://www.w3.org/2000/svg";
const revolutionMs = 5000;
const degrees = value => number(value, 1) + "°";
const bodyFields = [
  ["thigh_mm", "fit.axis.thigh_mm", 100, 800],
  ["shank_mm", "fit.axis.shank_mm", 100, 800],
  ["torso_mm", "fit.axis.torso_mm", 120, 950],
  ["upper_arm_mm", "fit.axis.upper_arm_mm", 80, 650],
  ["forearm_mm", "fit.axis.forearm_mm", 80, 650],
  ["hip_x_mm", "fit.axis.hip_x_mm", -150, 150],
  ["hip_z_mm", "fit.axis.hip_z_mm", 0, 250],
];
const footFields = [
  ["ankle_from_heel_mm", "fit.axis.ankle_from_heel_mm", 0, 400],
  ["ankle_above_sole_mm", "fit.axis.ankle_above_sole_mm", 0, 150],
  ["nominal_foot_mm", "rider.nominal_foot_mm", 120, 400],
  ["nominal_heel_to_pedal_mm", "rider.nominal_heel_to_pedal_mm", 1, 399],
];
const pitchFields = [
  ["phase_a_deg", "rider.phase_a_deg", 0, 359.999999],
  ["pitch_a_deg", "rider.pitch_a_deg", -45, 45],
  ["phase_b_deg", "rider.phase_b_deg", 0, 359.999999],
  ["pitch_b_deg", "rider.pitch_b_deg", -45, 45],
];
const initialPitch = {phase_a_deg:90, pitch_a_deg:10, phase_b_deg:270, pitch_b_deg:-10};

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
  const figure=element("g",{role:"button",tabindex:"0","aria-label":text("rider.title"),"data-rider-figure":""});
  const bicycle=[];
  for (const {style,points,center,radius} of shapes) {
    const shape=points
    ? element("polyline", {class:style, points:points.map(([x,z]) => x + "," + -z).join(" ")})
    : element("circle", {class:style, cx:center[0], cy:-center[1], r:radius});
    if (style==="rider-bike") bicycle.push(shape);
    else figure.append(shape);
  }
  svg.setAttribute("role","group");
  svg.replaceChildren(...bicycle,figure);
}

function fieldGroup(container, definitions) {
  return Object.fromEntries(definitions.map(([id, title, min, max]) => {
    const label = document.createElement("label");
    bindMessage(label, "rider.input", () => ({label:text(title), unit:id.endsWith("_mm") ? "mm" : "°"}));
    const input = document.createElement("input");
    input.type = "number";
    input.id = "rider-avatar-" + id;
    input.min = min;
    input.max = max;
    input.step = "any";
    input.required = true;
    label.append(input);
    container.append(label);
    return [id,input];
  }));
}

// The rider study lives in the Ciclista category panel. The dialog element is shown non-modally
// inside that panel, so opening the panel opens the study and closing the panel closes it.
export function bindRider({
  panel, viewEntry, dialog, current, language, request, requestAnimation, save, download, openPalette, openComponent,
}) {
  const get = id => dialog.querySelector("#rider-" + id);
  const summary = panel.querySelector(":scope > summary");
  let opener = summary;
  let focusTorso = false;
  const plotView = bindDrawingView(get("plot"));
  const phase = get("phase");
  const torso = get("torso");
  for (const type of ["click","keydown"]) get("plot").addEventListener(type,event=>{
    if (!event.target.closest("[data-rider-figure]") ||
        (event.type==="keydown" && !["Enter"," "].includes(event.key))) return;
    event.preventDefault();
    torso.focus();
  });
  const variable = get("variable-pitch");
  const fields = {...fieldGroup(get("body-fields"), bodyFields), ...fieldGroup(get("foot-fields"), footFields)};
  const pitch = fieldGroup(get("pitch-fields"), pitchFields);
  // The study sits inside the project form's fieldset; its inputs belong to their own form so that an empty
  // or invalid rider field can never make the frame geometry look invalid.
  for (const control of dialog.querySelectorAll("input, select")) {
    if (!control.closest("form")) control.setAttribute("form", "rider-fields");
  }
  for (const control of Object.values({...fields, ...pitch})) control.setAttribute("form", "rider-fields");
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
    viewEntry.disabled = !ready || exporting;
    panel.toggleAttribute("data-busy", saving || exporting);
    get("controls").disabled = saving || exporting;
    get("close").disabled = saving;
    const usable = ready && report?.status === "ready" && !saving && !loading && !exporting;
    const playing = playback?.running ?? false;
    get("save").disabled = !usable || playing || cycleLoading;
    get("remove").hidden = !saved;
    get("remove").disabled = saving || exporting || !ready || playing || cycleLoading;
    get("download").disabled = !usable || playing;
    get("play").disabled = !usable || cycleLoading;
    bindMessage(get("play"), playing ? "rider.pause" : "rider.play");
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
    term.textContent = text(label);
    value.textContent = joint.angle_deg === null
      ? text("rider.diagnosis." + joint.status) + (joint.reach_gap_mm > 0 ? " · " + number(joint.reach_gap_mm, 1) + " mm" : "")
      : degrees(joint.angle_deg);
    return [term, value];
  }

  function showPose(data, fixedViewBox) {
    draw(get("plot"), data, fixedViewBox);
    plotView.render("rider");
    const {arm, left, right} = data.pose;
    get("metrics").replaceChildren(...[
      measure("rider.kneeRight", right.knee),
      measure("rider.kneeLeft", left.knee),
      measure("rider.elbow", arm),
    ].flat());
  }

  function showPhaseStatus(data) {
    get("status").textContent = text("rider.phaseStatus", {
      basis:text(saved ? "rider.savedBasis" : "rider.studyBasis"), phase:degrees(data.phase_deg),
    });
  }

  function show(data) {
    get("study").hidden = data.status !== "ready";
    const basisNote = get("basis-note");
    if (basisNote) avatarNotice(basisNote, data.saved ? data.configuration : null);
    const missingActions = get("missing-actions");
    if (missingActions) missingActions.replaceChildren();
    if (data.status !== "ready") {
      get("status").textContent = text("rider.missing", {parts:data.missing.map(id => text("rider.part." + id)).join(", ")});
      if (missingActions) {
        for (const part of data.missing) {
          const button = document.createElement("button");
          button.type = "button";
          button.dataset.riderRoute = part;
          bindMessage(button, "riderProfile.drawing.openPart." + part);
          button.addEventListener("click", () => openComponent?.(part));
          missingActions.append(button);
        }
      }
      return;
    }
    showPose(data);
    const summarize = side => {
      const {knee_range_deg:range, unreachable_samples:missed} = data.cycle[side];
      return (range ? range.map(degrees).join("–") : text("rider.unreachable"))
        + (missed ? " · " + text("rider.samples", {missed, total:data.cycle.samples_per_leg}) : "");
    };
    get("cycle").textContent = text("rider.cycle", {
      step:degrees(data.cycle.step_deg), right:summarize("right"), left:summarize("left"),
    }) + ([data.pose.left,data.pose.right].some(leg => leg.foot_basis === "nominal_foot") ? " " + text("rider.nominal") : "");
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
    get("status").textContent = text("rider.preparing");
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
    get("status").textContent = text("rider.playing");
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
      // Move focus into the study only when the user just opened the panel; another control may own it.
      const active = document.activeElement;
      if (first && opener === viewEntry && data.status === "ready" && (active === document.body || active === summary || active === viewEntry)) phase.focus();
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
        if (focusTorso && dialog.open) {
          focusTorso = false;
          const active = document.activeElement;
          if (!get("study").hidden && !torso.disabled &&
              [document.body, summary, get("close")].includes(active)) torso.focus();
        }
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
      message(text("rider.invalid", {label:invalid.parentElement.firstChild.textContent}));
      get("status").textContent = "";
      sync();
      return;
    }
    const values = inputs => Object.fromEntries(Object.entries(inputs).map(([key,input]) => [key,input.valueAsNumber]));
    const configuration = {...values(fields), torso_deg:torso.valueAsNumber,
      foot_motion:variable.checked ? values(pitch) : null};
    loading = true;
    get("status").textContent = text("analysis.calculatingPose");
    sync();
    timer = setTimeout(() => calculate({configuration,phase_deg:phase.valueAsNumber}, revision), 100);
  }

  function open() {
    initialized = false;
    saved = false;
    report = undefined;
    loading = true;
    get("study").hidden = true;
    get("result").hidden = true;
    for (const details of dialog.querySelectorAll("details")) details.open = false;
    message();
    get("gif-status").textContent = "";
    // show() would move focus to the first button; keep it where the user (or another control) put it.
    const previous = document.activeElement;
    const content = panel.querySelector(":scope > .section-content");
    const scroll = content.scrollTop;
    const panelScroll = panel.scrollTop;
    dialog.show();
    if (!dialog.contains(previous)) {
      if (previous instanceof HTMLElement && previous !== document.body) previous.focus({preventScroll: true});
      panel.scrollTop = panelScroll;
      content.scrollTop = scroll;
    }
    if (!ready) {
      loading = false;
      get("status").textContent = text("core.loading");
      sync();
      return;
    }
    get("status").textContent = text("rider.reading");
    sync();
    void calculate({}, ++ticket);
  }
  // Re-read the saved rider after another route (the rider survey) changed it.
  function refresh() {
    if (dialog.open && ready && !saving && !exporting) open();
  }
  function closeStudy() {
    dialog.close();
    ticket++;
    clearTimeout(timer);
    clearPlayback();
    const previous = opener;
    opener = summary;
    focusTorso = false;
    panel.returnFocusTo = undefined;
    return previous;
  }
  panel.addEventListener("toggle", () => {
    if (panel.open && !dialog.open) {
      open();
    } else if (!panel.open && dialog.open) {
      const previous = closeStudy();
      if (!previous.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
        previous.focus();
      }
    }
  });
  viewEntry.addEventListener("click", () => {
    opener = viewEntry;
    panel.returnFocusTo = viewEntry;
    openPalette();
    summary.focus();
    if (dialog.open) refresh();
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
    const payload = {document:current(), configuration:report.configuration, language:language(),
      phase_deg:report.phase_deg, frame_count:get("gif-frames").valueAsNumber};
    const settings = {width_px:get("gif-width").valueAsNumber, delay_ms:get("gif-delay").valueAsNumber,
      repeat:get("gif-repeat").checked};
    exporting = true;
    get("gif-status").textContent = text("rider.gifFrames");
    sync();
    try {
      const scene = await requestAnimation("studio.rider_animation",payload);
      if (!active()) return;
      get("gif-status").textContent = text("steering.gifEncoding");
      const gif = await requestAnimation("studio.gif",{frames:scene.frames, settings});
      if (!active()) return;
      download(gif,"image/gif","pedalata-bikecraft.gif");
      get("gif-status").textContent = text("rider.gifReady");
    } catch (error) {
      if (active()) get("gif-status").textContent = error.message;
    } finally {
      exporting = false;
      sync();
      if (active() && (document.activeElement === dialog || !dialog.contains(document.activeElement))) {
        get("gif-download").focus();
      }
      if (!dialog.open && document.activeElement === document.body && !opener.disabled) opener.focus();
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
        get("status").textContent = text(saved ? "rider.saved" : "rider.removed");
      }
    } finally {
      saving = false;
      sync();
    }
  }
  get("save").addEventListener("click", () => { if (report?.status === "ready") void persist(report.configuration); });
  get("remove").addEventListener("click", () => void persist(null));
  // Finish closing in this task. A deferred dialog close event could reach a reopened palette.
  get("close").addEventListener("click", () => {
    const previous = closeStudy();
    if (panel.open) panel.open = false;
    if (!previous.disabled) previous.focus();
  });
  return {
    dialog, refresh,
    openFromDrawing() {
      openPalette();
      if (dialog.open && !get("study").hidden && !torso.disabled) {
        torso.focus();
      } else {
        focusTorso = true;
        summary.focus({preventScroll:true});
      }
    },
    setReady(value) {
      ready = value;
      sync();
      if (ready && dialog.open && !initialized && !loading) open();
    },
  };
}
