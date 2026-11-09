import {formatClearanceRange, hull} from "./steering.js";
import {bindMessage, number, text} from "./i18n.js";

const ns = "http://www.w3.org/2000/svg";

function shape(tag, attributes) {
  const element = document.createElementNS(ns, tag);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

function scene(svg, report) {
  const outline = hull(report.down_tube.vertices_mm.map(([x, , z]) => [x, z]));
  const radius = report.tire_radius_mm;
  const ends = [report.samples[0], report.samples.at(-1)];
  const tireOutline = report.tire_outline_offsets_mm
    ? hull(report.tire_outline_offsets_mm.map(([x, , z]) => [x, z])) : null;
  const tireBounds = tireOutline ?? [[-radius, -radius], [radius, radius]];
  const bounds = [...outline, ...ends.flatMap(({front_axle_mm: [x, , z], fork_path_mm}) => [
    ...tireBounds.map(([dx, dy]) => [x + dx, -z + dy]),
    ...fork_path_mm.map(([fx, , fz]) => [fx, -fz]),
  ])];
  const left = Math.min(...bounds.map(p => p[0])) - 16;
  const top = Math.min(...bounds.map(p => p[1])) - 16;
  const right = Math.max(...bounds.map(p => p[0])) + 16;
  const bottom = Math.max(...bounds.map(p => p[1])) + 16;
  svg.setAttribute("viewBox", [left, top, right - left, bottom - top].join(" "));
  const tube = shape("polygon", {points: outline.map(p => p.join(",")).join(" ")});
  const tire = tireOutline
    ? shape("polygon", {points:tireOutline.map(p => p.join(",")).join(" "), class:"travel-tire"})
    : shape("circle", {r:radius, class:"travel-tire"});
  const fork = ["travel-stanchion", "travel-slider", "travel-slider"].map(role => shape("line", {class: role}));
  const markers = Object.fromEntries(Object.keys(report.clearances).map(pair =>
    [pair, shape("circle", {r: 7, class: "travel-witness"})]));
  svg.replaceChildren(tube, tire, ...fork, ...Object.values(markers));
  const position = (element, [x, , z]) => {
    element.setAttribute("cx", x);
    element.setAttribute("cy", -z);
  };
  return sample => {
    if (tireOutline) {
      const [x, , z] = sample.front_axle_mm;
      tire.setAttribute("transform", `translate(${x},${-z})`);
    } else {
      position(tire, sample.front_axle_mm);
    }
    for (const [i, line] of fork.entries()) {
      const [ax, , az] = sample.fork_path_mm[i];
      const [bx, , bz] = sample.fork_path_mm[i + 1];
      for (const [key, value] of Object.entries({x1: ax, y1: -az, x2: bx, y2: -bz})) line.setAttribute(key, value);
    }
    for (const [pair, marker] of Object.entries(markers)) position(marker, sample.clearances[pair].witness_mm);
  };
}

export function bindForkTravel({entry, dialog, current, request, requestDomain}) {
  const unavailable = document.createElement("p");
  unavailable.id = "fork-travel-unavailable";
  bindMessage(unavailable, "topology.requiresDown");
  const get = (name) => dialog.querySelector("#fork-travel-" + name);
  const slider = get("slider");
  const play = get("play");
  const form = get("form");
  const status = get("status");
  const retry = get("retry");
  const domain = id => dialog.querySelector("#fork-domain-" + id);
  const domainForm = domain("form"), domainStatus = domain("status"), domainResult = domain("result");
  let report, drawPose, playback, paused = false, sequence = 0, domainSequence = 0;
  let busy = false, queuedFixed = false, domainSnapshot, fixedSnapshot;
  function syncBusy() {
    get("run").disabled = busy;
    domain("run").disabled = busy;
    retry.disabled = busy;
  }
  function invalidateDomain(message = "") {
    domainSequence++;
    domainResult.hidden = true;
    domainStatus.textContent = message ? text(message) : "";
    domainSnapshot = undefined;
  }

  function select(index) {
    slider.value = index;
    const sample = report.samples[index];
    const position = text("fork-travel.position", {compression:number(sample.compression_mm), travel:number(report.travel_mm)});
    get("position").textContent = position;
    slider.setAttribute("aria-valuetext", position);
    get("pose").replaceChildren(...Object.entries(sample.clearances).flatMap(([pair, row]) => {
      const label = document.createElement("dt");
      label.textContent = text("steering.part." + pair);
      const value = document.createElement("dd");
      value.textContent = formatClearanceRange(row);
      return [label, value];
    }));
    drawPose(sample);
  }

  function stop(keepPosition = false) {
    clearInterval(playback);
    playback = undefined;
    paused = keepPosition;
    play.textContent = text(paused ? "fork-travel.resume" : "fork-travel.play");
  }

  async function run() {
    if (busy) { queuedFixed = true; return; }
    stop();
    const previous = report?.samples[slider.valueAsNumber]?.compression_mm;
    const ticket = ++sequence;
    fixedSnapshot = JSON.stringify(current());
    busy = true;
    syncBusy();
    retry.hidden = true;
    get("result").hidden = true;
    status.textContent = text("fork-travel.calculating");
    try {
      const next = await request({document: current(), max_step_mm: get("step").valueAsNumber,
        tolerance_mm: get("tolerance").valueAsNumber, steering_angle_deg:get("angle").valueAsNumber});
      if (ticket !== sequence || !dialog.open || fixedSnapshot !== JSON.stringify(current())) return;
      report = next;
      drawPose = scene(get("plot"), report);
      get("profile").hidden = report.down_tube.basis === "straight_ellipse";
      slider.max = report.samples.length - 1;
      const summary = Object.entries(report.clearances).map(([pair, row]) => {
        const item = document.createElement("li");
        const description = document.createElement("div");
        const part = text("steering.part." + pair);
        description.textContent = text("steering.poseRow", {part, range:formatClearanceRange(row)});
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = text("fork-travel.sample", {compression:number(row.worst_sample_mm)});
        button.setAttribute("aria-label", text("fork-travel.sampleLabel", {action:button.textContent, part}));
        button.addEventListener("click", () => {
          stop();
          select(row.worst_sample_index);
          slider.focus();
        });
        item.append(description, button);
        return item;
      });
      get("summary").replaceChildren(...summary);
      get("angle-result").textContent = text("fork-travel.steeringPose", {angle:number(report.steering_angle_deg ?? 0)});
      let selected = report.configured_sample_index;
      if (previous !== undefined) {
        const nearest = report.samples.reduce((best, sample, index) =>
          Math.abs(sample.compression_mm - previous) < Math.abs(report.samples[best].compression_mm - previous)
            ? index : best, selected);
        selected = nearest;
      }
      select(selected);
      get("result").hidden = false;
      status.textContent = text("fork-travel.complete", {count:number(report.samples.length, 0)});
    } catch (error) {
      if (ticket !== sequence || !dialog.open) return;
      status.textContent = error.message;
      retry.hidden = false;
    } finally {
      busy = false;
      syncBusy();
      if (queuedFixed && dialog.open) { queuedFixed = false; run(); }
    }
  }

  async function runDomain() {
    if (busy || !domainForm.reportValidity()) return;
    const from = domain("from").valueAsNumber, to = domain("to").valueAsNumber;
    if (from >= to) {
      domainStatus.textContent = text("forkDomain.badRange");
      domain("from").focus();
      return;
    }
    invalidateDomain();
    const ticket = ++domainSequence;
    const project = structuredClone(current());
    domainSnapshot = JSON.stringify(project);
    busy = true;
    syncBusy();
    domainStatus.textContent = text("forkDomain.calculating");
    try {
      const result = await requestDomain({document:project, from_deg:from, to_deg:to,
        max_step_deg:domain("angle-step").valueAsNumber, max_step_mm:domain("travel-step").valueAsNumber,
        tolerance_mm:domain("tolerance").valueAsNumber});
      if (ticket !== domainSequence || !dialog.open || domainSnapshot !== JSON.stringify(current())) return;
      domain("interval").textContent = text("forkDomain.interval", {from:number(result.from_deg),
        to:number(result.to_deg), travel:number(result.travel_mm)});
      const rows = [["tire_to_down_tube", result.tire_to_down_tube], ["crown_to_tire", result.crown_to_tire]];
      domain("summary").replaceChildren(...rows.map(([pair, row]) => {
        const item = document.createElement("li");
        item.textContent = text("steering.poseRow", {part:text("steering.part." + pair), range:formatClearanceRange(row)});
        return item;
      }));
      const worst = result.tire_to_down_tube;
      domain("worst").textContent = text("forkDomain.worst", {angle:number(worst.worst_angle_deg),
        compression:number(worst.worst_compression_mm)});
      domainResult.hidden = false;
      domainStatus.textContent = text("forkDomain.complete", {count:number(result.angles.length * result.compression_samples_mm.length, 0)});
    } catch (error) {
      if (ticket !== domainSequence || !dialog.open) return;
      domainStatus.textContent = error.message?.includes("exceeds 256 poses")
        ? text("forkDomain.tooMany") : text("forkDomain.failed");
    } finally {
      busy = false;
      syncBusy();
      if (queuedFixed && dialog.open) { queuedFixed = false; run(); }
    }
  }
  domainForm.addEventListener("submit", event => { event.preventDefault(); runDomain(); });
  domainForm.addEventListener("input", () => invalidateDomain("forkDomain.changed"));
  form.addEventListener("input", () => {
    sequence++;
    stop();
    status.textContent = text("forkDomain.changed");
  });

  slider.addEventListener("input", () => {
    stop();
    select(slider.valueAsNumber);
  });
  play.addEventListener("click", () => {
    if (playback !== undefined) {
      stop(true);
      return;
    }
    if (!paused) select(0);
    play.textContent = text("fork-travel.pause");
    playback = setInterval(() => {
      const next = slider.valueAsNumber + 1;
      select(next);
      if (next === report.samples.length - 1) stop();
    }, Math.max(32, 1700 / (report.samples.length - 1)));
  });
  entry.addEventListener("click", () => {
    report = undefined;
    get("result").hidden = true;
    retry.hidden = true;
    get("settings").open = false;
    get("domain").open = false;
    invalidateDomain();
    dialog.showModal();
    get("title").focus();
    if (form.checkValidity()) run();
    else {
      get("settings").open = true;
      form.reportValidity();
    }
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    run();
  });
  retry.addEventListener("click", () => {
    if (form.reportValidity()) run();
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    sequence++;
    invalidateDomain();
    queuedFixed = false;
    fixedSnapshot = undefined;
    stop();
    if (!entry.disabled) entry.focus();
  });
  return {
    unavailable,
    setReady(ready) {
      if (dialog.open && domainSnapshot && domainSnapshot !== JSON.stringify(current())) invalidateDomain("forkDomain.projectChanged");
      if (dialog.open && fixedSnapshot && fixedSnapshot !== JSON.stringify(current())) {
        sequence++;
        fixedSnapshot = undefined;
        stop();
        status.textContent = text("forkDomain.projectChanged");
      }
      entry.hidden = !current()?.front_end?.suspension;
      const missingDown = Boolean(current()?.frame?.geometry?.topology?.omit_down_tube);
      unavailable.hidden = entry.hidden || !missingDown;
      if (!unavailable.hidden) entry.setAttribute("aria-describedby", unavailable.id);
      else entry.removeAttribute("aria-describedby");
      entry.disabled = !ready || entry.hidden || missingDown;
    },
  };
}
