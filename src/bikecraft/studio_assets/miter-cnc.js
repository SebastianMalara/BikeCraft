const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits:2});
const namespace = "http://www.w3.org/2000/svg";
const mainPairs = {
  top_head: ["top_seat"], top_seat: ["top_head"],
  down_head: ["down_bb", "down_bb_seat"], down_bb: ["down_head"], down_bb_seat: ["down_head"],
};
const stayRole = joint => joint.replace(/_(bb|seat|dropout)$/, "");

function svgElement(tag, attributes) {
  const element = document.createElementNS(namespace, tag);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

export function bindMiterCnc({entry, dialog, current, rearTriangle, request, download}) {
  const get = id => dialog.querySelector("#cnc-" + id);
  const form = dialog.querySelector("form");
  let ready = false;
  let pending = false;
  let machine;
  let report;
  let generation = 0;
  const rearJoints = [...get("rear-joints").querySelectorAll("option")];
  const jointLabel = id => [...get("joint").options].find(option => option.value === id).text;
  const selectedProgram = () => report?.programs ? report.programs[Number(get("program").value)] : report;

  function syncPairOptions() {
    const id = get("joint").value;
    const stay = rearTriangle()?.stays[stayRole(id)];
    const allowed = mainPairs[id] ?? (stay?.segments.length === 1 ? rearJoints
      .filter(option => !option.disabled && option.value !== id && stayRole(option.value) === stayRole(id))
      .map(option => option.value) : []);
    const end = get("end-joint");
    const previous = end.value;
    end.replaceChildren(new Option("Una sola estremità", ""),
      ...allowed.map(joint => new Option(jointLabel(joint), joint)));
    end.value = allowed.includes(previous) ? previous : "";
    get("pair").hidden = !allowed.length;
  }

  function syncJoints() {
    const rear = rearTriangle();
    get("rear-joints").disabled = get("rear-joints").hidden = !rear;
    for (const option of rearJoints) {
      const role = stayRole(option.value);
      const dropout = role.endsWith("_left") ? "left" : "drive";
      const eligible = rear?.stays[role] && (!option.value.endsWith("_dropout") ||
        rear.stays[role].dropout_flange || rear.dropouts.hood_envelopes?.[dropout]);
      option.hidden = option.disabled = !eligible;
    }
    if (get("joint").selectedOptions[0]?.disabled) get("joint").value = "top_head";
    syncPairOptions();
  }

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = pending;
    get("calculate").disabled = pending || !ready || !machine;
    get("close").disabled = pending;
    for (const id of ["gcode", "report"]) get(id).disabled = !report || pending;
    get("drill-gcode").disabled = get("drill-gcode").hidden = !report?.drill || pending;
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
    const setup = get("setup");
    const scope = result.source.study_scope;
    setup.textContent = report.programs
      ? `Zero X/A comune · ${number.format(report.datum_span_mm)} mm tra i riferimenti delle due estremità.`
      : scope ? `Allinea a X il tratto diritto lato ${scope === "end_segment" ? "forcellino" : "telaio"} (${number.format(result.source.straight_span_mm)} mm).` : "";
    setup.hidden = !setup.textContent;
    get("result").hidden = false;
  }

  function showDrill(drill) {
    const details = get("drill-info");
    details.open = false;
    details.hidden = !drill;
    if (!drill) return;
    const {surface_z_mm,depth_mm,retract_z_mm} = drill.settings;
    get("drill-depth").textContent = `Z superficie ${number.format(surface_z_mm)} mm · fondo ${number.format(surface_z_mm-depth_mm)} mm · rientro ${number.format(retract_z_mm)} mm`;
    get("drill-points").replaceChildren(...drill.holes.map(hole => {
      const row = document.createElement("li");
      row.textContent = `${hole.mount_id} · foro ${hole.boss} · X ${number.format(hole.x_mm)} mm · A ${number.format(hole.a_deg)}°`;
      return row;
    }));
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
  get("joint").addEventListener("change", () => { syncPairOptions(); invalidate(); });
  get("end-joint").addEventListener("change", invalidate);
  get("program").addEventListener("change", () => show(selectedProgram()));
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!ready || pending || !machine) return;
    invalidate();
    pending = true;
    get("status").textContent = "Verifica del profilo e delle corse…";
    sync();
    try {
      const end = get("end-joint").value;
      report = await request({document:current(), joint:get("joint").value, machine, ...(end && {end_joint:end})});
      get("program-row").hidden = !report.programs;
      get("program").replaceChildren(...(report.programs ?? []).map((program,index) =>
        new Option(jointLabel(program.joint), index)));
      show(selectedProgram());
      showDrill(report.drill);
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
    const program = selectedProgram();
    if (program) download(program.gcode, "text/plain", program.filename);
  });
  get("drill-gcode").addEventListener("click", () => {
    if (report?.drill) download(report.drill.gcode,"text/plain",report.drill.filename);
  });
  get("report").addEventListener("click", () => {
    if (report) download(JSON.stringify(report,null,2) + "\n", "application/json", "bikecraft-cnc-simulation.json");
  });
  entry.addEventListener("click", () => {
    get("pair").open = false;
    get("end-joint").value = "";
    syncJoints();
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
