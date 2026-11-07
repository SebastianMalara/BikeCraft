import {hull} from "./steering.js";

const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const labels = {
  crank_left: "Pedivella sinistra", crank_right: "Pedivella destra",
  pedal_left: "Pedale sinistro", pedal_right: "Pedale destro",
};
const ns = "http://www.w3.org/2000/svg";
const nearGroundMm = 0.001;

function draw(svg, result) {
  const outlines = [
    ...Object.entries(result.tire_sections_yz_mm).map(([id, rows]) => [id, rows.map(([y, z]) => [y, -z])]),
    ...Object.entries(result.part_vertices_yz_mm).map(([id, rows]) => [id, hull(rows)]),
  ];
  const [bbY, bbZ] = result.bb_point_yz_mm;
  const all = [...outlines.flatMap(([, points]) => points), [bbY, -bbZ]];
  const xs = all.map(([x]) => x);
  const ys = all.map(([, y]) => y);
  const left = Math.min(...xs) - 18;
  const right = Math.max(...xs) + 18;
  const top = Math.min(0, ...ys) - 14;
  const bottom = Math.max(0, ...ys) + 14;
  svg.replaceChildren();
  svg.setAttribute("viewBox", [left, top, right - left, bottom - top].join(" "));
  for (const [id, points] of outlines) {
    const polygon = document.createElementNS(ns, "polygon");
    polygon.dataset.leanPart = id;
    polygon.setAttribute("points", points.map((point) => point.join(",")).join(" "));
    if (result.part_clearances_mm[id] < -nearGroundMm) polygon.classList.add("below-ground");
    svg.append(polygon);
  }
  const floor = document.createElementNS(ns, "line");
  floor.setAttribute("x1", left);
  floor.setAttribute("x2", right);
  const bb = document.createElementNS(ns, "circle");
  bb.setAttribute("cx", bbY);
  bb.setAttribute("cy", -bbZ);
  bb.setAttribute("r", 3);
  svg.append(floor, bb);
}

export function bindLean({entry, dialog, currentDocument, request, openDrivetrain}) {
  const get = (name) => dialog.querySelector("#lean-" + name);
  const angle = get("angle");
  const side = get("side");
  const phase = get("phase");
  const slider = get("slider");
  const status = get("status");
  const resultPanel = get("result");
  const retry = get("retry");
  const jump = get("jump");
  let ticket = 0;
  let timer;
  let snapshot;
  let contactAngle;

  function show(result) {
    draw(get("plot"), result);
    const contact = result.first_contact;
    contactAngle = contact?.angle_deg;
    jump.hidden = !contact;
    jump.disabled = false;
    get("missing").hidden = result.has_drivetrain;
    get("contact").textContent = contact
      ? `Primo contatto · ${labels[contact.part]} a ${format.format(contact.angle_deg)}°.`
      : result.has_drivetrain ? `Nessun contatto fino a ${result.limit_deg}° per pedivelle e pedali.` : "";
    const rows = [["Movimento centrale", result.bb_height_mm],
      ...Object.entries(result.part_clearances_mm).map(([id, distance]) => [labels[id], distance])];
    get("clearances").replaceChildren(...rows.flatMap(([label, distance]) => {
      const term = document.createElement("dt");
      term.textContent = label;
      const value = document.createElement("dd");
      value.textContent = `${format.format(Math.abs(distance) < nearGroundMm ? 0 : distance)} mm`;
      if (distance < -nearGroundMm) value.textContent += " · sotto il piano";
      return [term, value];
    }));
    const below = Object.values(result.part_clearances_mm).some((d) => d < -nearGroundMm);
    const touching = Object.values(result.part_clearances_mm).some((d) => Math.abs(d) <= nearGroundMm);
    status.textContent = `Posa a ${format.format(result.angle_deg)}°.`
      + (below ? " Un componente supera il piano del suolo." : touching ? " Contatto con il suolo." : "");
    resultPanel.hidden = false;
  }

  function schedule() {
    const current = ++ticket;
    clearTimeout(timer);
    retry.hidden = true;
    jump.disabled = true;
    if (!angle.checkValidity()) {
      angle.setAttribute("aria-invalid", "true");
      status.textContent = "Scegli un angolo da 0° a 80°.";
      resultPanel.hidden = true;
      return;
    }
    angle.removeAttribute("aria-invalid");
    status.textContent = "Calcolo della posa…";
    timer = setTimeout(async () => {
      try {
        const result = await request({
          document: snapshot, side: side.value, phase: phase.value, angle_deg: angle.valueAsNumber,
        });
        if (current === ticket && dialog.open) show(result);
      } catch (error) {
        if (current !== ticket || !dialog.open) return;
        resultPanel.hidden = true;
        status.textContent = error.message;
        retry.hidden = false;
      }
    }, 90);
  }

  entry.addEventListener("click", () => {
    snapshot = currentDocument();
    angle.value = slider.value = 0;
    resultPanel.hidden = true;
    dialog.showModal();
    schedule();
  });
  dialog.addEventListener("close", () => {
    clearTimeout(timer);
    ticket++;
  });
  angle.addEventListener("input", () => {
    if (angle.checkValidity()) slider.value = angle.value;
    schedule();
  });
  slider.addEventListener("input", () => {
    angle.value = slider.value;
    schedule();
  });
  for (const select of [side, phase]) select.addEventListener("change", schedule);
  jump.addEventListener("click", () => {
    angle.value = slider.value = Number(contactAngle.toFixed(6));
    angle.focus();
    schedule();
  });
  get("drivetrain").addEventListener("click", () => {
    dialog.close();
    openDrivetrain();
  });
  get("close").addEventListener("click", () => dialog.close());
  retry.addEventListener("click", schedule);
  return {setReady: (ready) => { entry.disabled = !ready; }};
}
