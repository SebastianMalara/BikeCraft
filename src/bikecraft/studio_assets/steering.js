const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const labels = {
  left: "Piede sinistro", right: "Piede destro",
  crown_to_down_tube: "Corona–obliquo",
  tire_to_down_tube: "Pneumatico–obliquo",
  crown_to_tire: "Corona–pneumatico",
};
const states = {separated: "Separati", overlap: "Sovrapposizione", indeterminate: "Indeterminato"};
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
    ? "Pianta della forcella, dello pneumatico e del tubo obliquo"
    : "Pianta dello pneumatico sterzato e delle scarpe";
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

function metric(row) {
  return `${states[row.status]} · da ${mm.format(row.lower_mm)} a ${mm.format(row.upper_mm)} mm`;
}

export function bindSteering({entry, dialog, currentDocument, request, requestAnimation, download, onCoreError, openShoes}) {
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

  function resetMode() {
    const front = analysis.value === "front";
    const limit = front ? 110 : 70;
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
    get("help").textContent = front
      ? "Scegli una posa o analizza l’intervallo da −110° a +110°. La scansione copre le pose di studio, anche oltre un eventuale fine corsa."
      : "Scegli una posa o analizza l’intervallo da −70° a +70°. Il controllo usa gli ingombri 3D della gomma e delle scarpe alla fase pedivella del progetto.";
    get("legend").textContent = front
      ? "Contorno continuo per il pneumatico, tratteggiato per il tubo obliquo e puntinato per la corona. I punti indicano i campioni più vicini."
      : "Contorno continuo per il pneumatico e tratteggiato per le scarpe. I punti indicano il campione più vicino in ciascuna scarpa.";
    get("scope").textContent = front
      ? "La compressione resta fissa durante la sterzata. Parafango e sporgenze della forcella richiedono verifiche dedicate."
      : "I limiti valgono per la geometria di studio. Parafango, manovelle in movimento e interferenze con altri componenti richiedono un’analisi separata.";
    summary.replaceChildren();
    pose.replaceChildren();
    plot.setAttribute("hidden", "");
    for (const name of ["legend", "no-shoes", "no-crown", "profile-note", "retry"]) get(name).hidden = true;
  }

  function showPose(result) {
    draw(plot, result);
    plot.removeAttribute("hidden");
    const items = Object.entries(result.front_clearances ?? result.feet);
    const front = Boolean(result.front_clearances);
    get("legend").hidden = false;
    get("no-shoes").hidden = front || items.length > 0;
    get("no-crown").hidden = !front || Boolean(result.front_clearances.crown_to_tire);
    get("profile-note").hidden = result.down_tube_basis !== "bounded_profile_envelope";
    pose.replaceChildren(...items.map(([side, row]) => {
      const item = document.createElement("li");
      item.textContent = `${labels[side]} · ${metric(row)}`;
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
    const {samples, front_clearances: front, feet, step_deg: actual} = result.sweep;
    if (!samples.length) {
      summary.textContent = "Aggiungi almeno una scarpa per calcolare la scansione.";
      return;
    }
    const caption = document.createElement("p");
    caption.textContent = `${samples.length} pose da −${angle.max}° a +${angle.max}° · passo effettivo ${mm.format(actual)}°.`;
    const list = document.createElement("ul");
    for (const [side, row] of Object.entries(front ?? feet)) {
      const item = document.createElement("li");
      const text = document.createElement("span");
      text.textContent = `${labels[side]} · ${metric(row)} sull’intervallo. `;
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = `Vai alla posa peggiore di studio (${mm.format(row.worst_sample_deg)}°)`;
      button.setAttribute("aria-label", button.textContent + " · " + labels[side]);
      button.addEventListener("click", () => selectAngle(row.worst_sample_deg));
      item.append(text, button);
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
      status.textContent = invalid === angle ? `Scegli un angolo da −${angle.max}° a +${angle.max}°.` : "Scegli un passo da 1° a 35°.";
      return;
    }
    sweep.disabled = withSweep;
    status.textContent = withSweep ? "Scansione in corso…" : "Calcolo della posa…";
    const payload = {document: snapshot, angle_deg: angle.valueAsNumber, analysis: analysis.value};
    if (withSweep) payload.step_deg = step.valueAsNumber;
    try {
      const result = await request(payload);
      if (ticket !== sequence || !dialog.open) return;
      showPose(result);
      if (withSweep && step.valueAsNumber === payload.step_deg) showSweep(result);
      status.textContent = `Posa a ${mm.format(result.angle_deg)}°.`;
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
    animation.open = false;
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
      document:snapshot, analysis:analysis.value, from_deg:gifFrom.valueAsNumber,
      to_deg:gifTo.valueAsNumber, frame_count:get("gif-frames").valueAsNumber,
    };
    const settings = {
      width_px:get("gif-width").valueAsNumber, delay_ms:get("gif-delay").valueAsNumber,
      repeat:get("gif-repeat").checked, boomerang:get("gif-boomerang").checked,
    };
    exporting = true;
    for (const control of animationControls) control.disabled = true;
    animationStatus.textContent = "Calcolo delle pose…";
    try {
      const scene = await requestAnimation("studio.steering_animation",payload);
      if (!active()) return;
      animationStatus.textContent = "Codifica del GIF…";
      const gif = await requestAnimation("studio.gif",{frames:scene.frames, settings});
      if (!active()) return;
      download(gif,"image/gif","sterzo-bikecraft.gif");
      animationStatus.textContent = "GIF dello sterzo pronto.";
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
