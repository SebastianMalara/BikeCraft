const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits:2});
const namespace = "http://www.w3.org/2000/svg";

function svgElement(tag, attributes) {
  const element = document.createElementNS(namespace, tag);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

export function bindMiterCnc({entry, dialog, current, request, download}) {
  const get = id => dialog.querySelector("#cnc-" + id);
  const form = dialog.querySelector("form");
  let ready = false;
  let pending = false;
  let machine;
  let report;
  let generation = 0;

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = pending;
    get("calculate").disabled = pending || !ready || !machine;
    get("close").disabled = pending;
    for (const id of ["gcode", "report"]) get(id).disabled = !report || pending;
  }

  function error(message = "") {
    get("error").textContent = message;
    get("error").hidden = !message;
    if (message && dialog.open) get("error").focus();
  }

  function invalidate() {
    report = undefined;
    get("result").hidden = true;
    get("status").textContent = "";
    error();
    sync();
  }

  function show(result) {
    const values = result.points.flatMap(point => [point.cut_axial_mm, point.center_axial_mm]);
    const y0 = Math.min(...values);
    const span = Math.max(Math.max(...values) - y0, 1);
    const plot = get("plot");
    plot.replaceChildren();
    for (const [property, style] of [["cut_axial_mm","cnc-cut"],["center_axial_mm","cnc-center"]]) {
      const points = result.points.map(point =>
        `${12 + 476 * point.wrap_mm / result.wrap_mm},${150 - 132 * (point[property] - y0) / span}`).join(" ");
      plot.append(svgElement("polyline",{points,class:style}));
    }
    const xs = result.points.map(point => point.x_mm);
    const min = number.format(Math.min(...xs));
    const max = number.format(Math.max(...xs));
    const a0 = number.format(result.points[0].a_deg);
    const a1 = number.format(result.points.at(-1).a_deg);
    get("summary").textContent = `X ${min}…${max} mm · A ${a0}° → ${a1}° · ${number.format(result.contour_feed_minutes)} min di contorno`;
    get("result").hidden = false;
  }

  get("profile").addEventListener("change", async event => {
    const file = event.target.files[0];
    const ticket = ++generation;
    machine = undefined;
    invalidate();
    if (!file) return;
    try {
      if (file.size > 32_000) throw new Error("Il profilo supera 32 kB.");
      const parsed = JSON.parse(await file.text());
      if (ticket !== generation || !dialog.open) return;
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) throw new Error("Il profilo deve essere un oggetto JSON.");
      machine = parsed;
      get("status").textContent = "Profilo caricato. Calcola il percorso per verificarlo.";
    } catch (failure) {
      if (ticket !== generation || !dialog.open) return;
      get("profile").value = "";
      error(failure instanceof SyntaxError ? "Il profilo macchina non è un JSON valido." : failure.message);
    } finally {
      if (ticket === generation) sync();
    }
  });
  get("joint").addEventListener("change", invalidate);
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!ready || pending || !machine) return;
    invalidate();
    pending = true;
    get("status").textContent = "Verifica del profilo e delle corse…";
    sync();
    try {
      report = await request({document:current(), joint:get("joint").value, machine});
      show(report);
      get("status").textContent = "Percorso pronto per il backplot.";
      get("result-title").focus();
    } catch (failure) {
      get("status").textContent = "";
      error(failure.message);
    } finally {
      pending = false;
      sync();
    }
  });
  get("gcode").addEventListener("click", () => {
    if (report) download(report.gcode, "text/plain", report.filename);
  });
  get("report").addEventListener("click", () => {
    if (report) download(JSON.stringify(report,null,2) + "\n", "application/json", "bikecraft-cnc-simulation.json");
  });
  entry.addEventListener("click", () => {
    get("profile").value = "";
    machine = undefined;
    invalidate();
    dialog.showModal();
    get("joint").focus();
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (pending) event.preventDefault(); });
  dialog.addEventListener("close", () => { generation++; if (!entry.disabled) entry.focus(); });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
