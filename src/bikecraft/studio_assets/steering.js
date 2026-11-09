import {number, text} from "./i18n.js";

const ns = "http://www.w3.org/2000/svg";

export function hull(vertices) {
  const points = vertices.map(([x, y]) => [x, -y]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  function half(ordered) {
    const out = [];
    for (const p of ordered) {
      while (out.length > 1) {
        const [a, b] = out.slice(-2);
        if ((b[0] - a[0]) * (p[1] - a[1]) > (b[1] - a[1]) * (p[0] - a[0])) break;
        out.pop();
      }
      out.push(p);
    }
    return out.slice(0, -1);
  }
  return half(points).concat(half([...points].reverse()));
}

function draw(svg, result) {
  const title = document.createElementNS(ns, "title");
  title.textContent = result.front_vertices_mm
    ? text("steering.frontPlan")
    : text("steering.toePlan");
  svg.setAttribute("aria-label", title.textContent);
  svg.replaceChildren(title);
  const shapes = [["tire", result.tire_vertices_mm], ...Object.entries(result.front_vertices_mm ?? result.shoe_vertices_mm)];
  const points = [];
  for (const [name, vertices] of shapes) {
    const outline = hull(vertices);
    points.push(...outline);
    const polygon = document.createElementNS(ns, "polygon");
    polygon.setAttribute("points", outline.map((p) => p.join(",")).join(" "));
    polygon.dataset.steeringPart = name;
    svg.append(polygon);
  }
  const [ax, ay] = result.front_axle_mm;
  const [cx, cy] = result.fork_crown_mm;
  points.push([cx, -cy]);
  const fork = document.createElementNS(ns, "line");
  for (const [key, value] of Object.entries({x1: cx, y1: -cy, x2: ax, y2: -ay})) fork.setAttribute(key, value);
  svg.append(fork);
  for (const [side, row] of Object.entries(result.front_clearances ?? result.feet)) {
    const [x, y] = row.witness_mm;
    const marker = document.createElementNS(ns, "circle");
    for (const [key, value] of Object.entries({cx: x, cy: -y, r: 4})) marker.setAttribute(key, value);
    marker.dataset.steeringWitness = side;
    svg.append(marker);
  }
  const xs = points.map(([x]) => x);
  const ys = points.map(([, y]) => y);
  const left = Math.min(...xs) - 24;
  const top = Math.min(...ys) - 24;
  svg.setAttribute("viewBox", [left, top, Math.max(...xs) - left + 24, Math.max(...ys) - top + 24].join(" "));
}

export function formatClearanceRange(row) {
  return text("steering.range", {state:text("steering.state." + row.status), lower:number(row.lower_mm), upper:number(row.upper_mm)});
}

function bindMountedClearance(details, onInput) {
  const sides = [...details.querySelectorAll("[data-steering-side]")].map(group => ({
    side: group.dataset.steeringSide,
    hand: group.querySelector("[data-hand-radius]"),
    lever: group.querySelector("[data-lever]"),
    fields: group.querySelector("[data-lever-fields]"),
    radius: group.querySelector("[data-lever-radius]"),
    start: [...group.querySelectorAll("[data-start]")],
    end: [...group.querySelectorAll("[data-end]")],
  }));
  details.addEventListener("input", ({target}) => {
    const side = sides.find(({lever}) => lever === target);
    if (side) side.fields.hidden = !side.lever.checked;
    for (const input of details.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
    onInput();
  });

  function prepare(snapshot) {
    if (!snapshot.front_end) return {message:"steering.mountedNeedCockpit"};
    const payload = {};
    for (const {side, hand, lever, radius, start, end} of sides) {
      const model = {};
      if (!hand.checkValidity()) return {input:hand, message:"steering.handRadiusError"};
      if (hand.value !== "") model.hand_radius_mm = hand.valueAsNumber;
      if (lever.checked) {
        if (!radius.checkValidity()) return {input:radius, message:"steering.leverRadiusError"};
        const invalid = [...start, ...end].find(input => !input.checkValidity());
        if (invalid) return {input:invalid, message:"steering.leverOffsetError"};
        const from = start.map(input => input.valueAsNumber);
        const to = end.map(input => input.valueAsNumber);
        const length = Math.hypot(...to.map((value, i) => value - from[i]));
        if (length < 1 || length > 250) return {input:end[0], message:"steering.leverLengthError"};
        model.lever = {start_offset_mm:from, end_offset_mm:to, radius_mm:radius.valueAsNumber};
      }
      if (Object.keys(model).length) payload[side] = model;
    }
    if (!Object.keys(payload).length) return {input:sides[0].hand, message:"steering.mountedNeedShapes"};
    return {payload};
  }
  return {prepare};
}

function clearancePart(id, mounted) {
  if (!mounted) return text("steering.part." + id);
  const [moving, fixed] = id.split(":");
  const part = text("steering.part." + moving);
  if (fixed.endsWith("_bottle")) return text("steering.mountedPair", {part, id:fixed.replace(/_bottle$/, "")});
  return part + " · " + text(fixed === "frame_bag" ? "cargo.bag.title" : "steering.fixed." + fixed);
}

export function bindSteering({entry, dialog, currentDocument, language, request, requestAnimation, download, onCoreError, openShoes}) {
  const get = (name) => dialog.querySelector("#steering-" + name);
  const analysis = get("analysis");
  const angle = get("angle");
  const slider = get("slider");
  const step = get("step");
  const sweep = get("sweep");
  const summary = get("summary");
  const pose = get("pose");
  const plot = get("plot");
  const status = get("status");
  const mountedInputs = get("mounted-inputs");
  const retry = get("retry");
  const animation = get("animation");
  const form = get("animation-form");
  const animationStatus = get("gif-status");
  const gifFrom = get("gif-from");
  const gifTo = get("gif-to");
  const gifDownload = get("gif-download");
  const animationControls = [analysis, angle, slider, step, sweep, retry, get("shoes"),
    ...form.querySelectorAll("input, button")];
  let snapshot, timer, lastSweep = false;
  let sequence = 0;
  let exporting = false;
  const mounted = bindMountedClearance(mountedInputs, () => {
    pose.replaceChildren();
    summary.replaceChildren();
    schedule();
  });

  function resetMode() {
    const mode = analysis.value;
    const limit = mode === "front" ? 110 : 70;
    mountedInputs.hidden = mode !== "mounted";
    animation.hidden = mode === "mounted";
    angle.min = slider.min = -limit;
    angle.max = slider.max = limit;
    gifFrom.min = gifTo.min = -limit;
    gifFrom.max = gifTo.max = limit;
    if (!gifFrom.checkValidity()) gifFrom.value = -30;
    if (!gifTo.checkValidity()) gifTo.value = 30;
    animationStatus.textContent = "";
    if (!angle.checkValidity()) angle.value = 0;
    slider.value = angle.value;
    angle.removeAttribute("aria-invalid");
    get("help").textContent = text("steering." + mode + "Help");
    get("legend").textContent = mode === "mounted" ? "" : text("steering." + mode + "Legend");
    get("scope").textContent = text("steering." + mode + "Scope");
    summary.replaceChildren();
    pose.replaceChildren();
    plot.setAttribute("hidden", "");
    for (const name of ["legend", "no-shoes", "no-crown", "profile-note", "retry"]) get(name).hidden = true;
  }

  function showPose(result) {
    const isMounted = result.analysis === "mounted";
    const items = Object.entries(result.mounted_clearances ?? result.front_clearances ?? result.feet);
    if (!isMounted) {
      draw(plot, result);
      plot.removeAttribute("hidden");
      const front = Boolean(result.front_clearances);
      get("legend").hidden = false;
      get("no-shoes").hidden = front || items.length > 0;
      get("no-crown").hidden = !front || Boolean(result.front_clearances.crown_to_tire);
      get("profile-note").hidden = result.down_tube_basis !== "bounded_profile_envelope";
    }
    pose.replaceChildren(...items.map(([id, row]) => {
      const item = document.createElement("li");
      item.textContent = text("steering.poseRow", {part:clearancePart(id, isMounted), range:formatClearanceRange(row)});
      return item;
    }));
  }

  function selectAngle(value) {
    angle.removeAttribute("aria-invalid");
    angle.value = value;
    slider.value = value;
    schedule();
  }

  function showSweep(result) {
    const {samples, mounted_clearances: mountedRows, front_clearances: front, feet, step_deg: actual} = result.sweep;
    if (!samples.length) {
      summary.textContent = mountedRows ? "" : text("steering.needShoes");
      return;
    }
    const caption = document.createElement("p");
    caption.textContent = text("steering.samples", {count:number(samples.length, 0), limit:angle.max, step:number(actual)});
    const list = document.createElement("ul");
    for (const [side, row] of Object.entries(mountedRows ?? front ?? feet)) {
      const item = document.createElement("li");
      const description = document.createElement("span");
      const part = clearancePart(side, Boolean(mountedRows));
      description.textContent = text("steering.sweepRow", {part, range:formatClearanceRange(row)}) + " ";
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = text("steering.worst", {angle:number(row.worst_sample_deg)});
      button.setAttribute("aria-label", text("steering.worstLabel", {action:button.textContent, part}));
      button.addEventListener("click", () => selectAngle(row.worst_sample_deg));
      item.append(description, button);
      list.append(item);
    }
    summary.replaceChildren(caption, list);
  }

  async function run(ticket, withSweep) {
    lastSweep = withSweep;
    retry.hidden = true;
    const invalid = [angle, ...(withSweep ? [step] : [])].find((input) => !input.checkValidity());
    if (invalid) {
      invalid.setAttribute("aria-invalid", "true");
      if (withSweep) invalid.focus();
      status.textContent = invalid === angle ? text("steering.angleError", {limit:angle.max}) : text("steering.stepError");
      return;
    }
    const payload = {document: snapshot, angle_deg: angle.valueAsNumber, analysis: analysis.value};
    if (payload.analysis === "mounted") {
      const prepared = mounted.prepare(snapshot);
      if (prepared.message) {
        status.textContent = text(prepared.message);
        if (withSweep && prepared.input) {
          mountedInputs.open = true;
          if (prepared.message !== "steering.mountedNeedShapes") prepared.input.setAttribute("aria-invalid", "true");
          prepared.input.focus();
        }
        return;
      }
      payload.mounted_clearance = {...prepared.payload, include_frame_tubes:true, include_frame_bag:true, include_frame_pump:true};
    }
    if (withSweep) payload.step_deg = step.valueAsNumber;
    sweep.disabled = withSweep;
    status.textContent = withSweep ? text("steering.sweeping") : text("analysis.calculatingPose");
    try {
      const result = await request(payload);
      if (ticket !== sequence || !dialog.open) return;
      showPose(result);
      if (withSweep && step.valueAsNumber === payload.step_deg) showSweep(result);
      const poseMessage = text("analysis.pose", {angle:number(result.angle_deg)});
      const missingBottles = result.analysis === "mounted"
        && !Object.values(result.mounted_clearances).some(row => row.fixed_id.endsWith("_bottle"));
      status.textContent = missingBottles ? poseMessage + " " + text("steering.mountedNoBottles") : poseMessage;
    } catch (error) {
      if (ticket !== sequence || !dialog.open) return;
      status.textContent = error.message;
      retry.hidden = false;
    } finally {
      if (ticket === sequence) sweep.disabled = false;
    }
  }

  function schedule(withSweep = false) {
    if (exporting) return;
    clearTimeout(timer);
    sweep.disabled = false;
    const ticket = ++sequence;
    timer = setTimeout(() => run(ticket, withSweep), withSweep ? 0 : 90);
  }

  entry.addEventListener("click", () => {
    snapshot = currentDocument();
    const missingDown = Boolean((snapshot.frame?.geometry ?? snapshot.geometry)?.topology?.omit_down_tube);
    analysis.querySelector('option[value="front"]').disabled = missingDown;
    get("down-unavailable").hidden = !missingDown;
    if (missingDown && analysis.value === "front") analysis.value = "toe";
    animation.open = mountedInputs.open = false;
    angle.value = 0;
    angle.removeAttribute("aria-invalid");
    step.removeAttribute("aria-invalid");
    slider.value = 0;
    resetMode();
    status.textContent = "";
    dialog.showModal();
    schedule();
  });
  get("close").addEventListener("click", () => dialog.close());
  get("shoes").addEventListener("click", () => {
    dialog.close();
    openShoes();
  });
  dialog.addEventListener("close", () => {
    clearTimeout(timer);
    sequence++;
  });
  analysis.addEventListener("change", () => {
    resetMode();
    schedule();
  });
  slider.addEventListener("input", () => selectAngle(slider.value));
  angle.addEventListener("input", () => {
    angle.removeAttribute("aria-invalid");
    if (angle.checkValidity()) slider.value = angle.value;
    schedule();
  });
  step.addEventListener("input", () => {
    step.removeAttribute("aria-invalid");
    summary.replaceChildren();
  });
  sweep.addEventListener("click", () => schedule(true));
  retry.addEventListener("click", () => schedule(lastSweep));
  form.addEventListener("input", () => { animationStatus.textContent = ""; });
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (exporting) return;
    clearTimeout(timer);
    const ticket = ++sequence;
    const active = () => ticket === sequence && dialog.open;
    const payload = {
      document:snapshot, language:language(), analysis:analysis.value, from_deg:gifFrom.valueAsNumber,
      to_deg:gifTo.valueAsNumber, frame_count:get("gif-frames").valueAsNumber,
    };
    const settings = {
      width_px:get("gif-width").valueAsNumber, delay_ms:get("gif-delay").valueAsNumber,
      repeat:get("gif-repeat").checked, boomerang:get("gif-boomerang").checked,
    };
    exporting = true;
    for (const control of animationControls) control.disabled = true;
    animationStatus.textContent = text("steering.gifPoses");
    try {
      const scene = await requestAnimation("studio.steering_animation",payload);
      if (!active()) return;
      animationStatus.textContent = text("steering.gifEncoding");
      const gif = await requestAnimation("studio.gif",{frames:scene.frames, settings});
      if (!active()) return;
      download(gif,"image/gif","sterzo-bikecraft.gif");
      animationStatus.textContent = text("steering.gifReady");
    } catch (error) {
      if (active()) animationStatus.textContent = error.message;
      onCoreError(error);
    } finally {
      exporting = false;
      for (const control of animationControls) control.disabled = false;
      if (active() && document.activeElement === document.body) gifDownload.focus();
      if (!active() && dialog.open) schedule();
    }
  });
  return {setReady: (ready) => { entry.disabled = !ready; }};
}
