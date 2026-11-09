import {bindMessage, bindAriaLabel, number} from "./i18n.js";

import {bindStudyConnectivity} from "./frame-connectivity.js";

const ns = "http://www.w3.org/2000/svg";

const geometryFields = [
  ["front_offset_x_mm", "special.bakfiets.front_offset_x_mm", 300, 1300],
  ["front_offset_z_mm", "special.bakfiets.front_offset_z_mm", -300, 200],
];
const detailFields = [
  ["front_head_angle_deg", "special.bakfiets.front_head_angle_deg", 55, 90],
  ["front_head_length_mm", "special.bakfiets.front_head_length_mm", 50, 250],
  ["fork_length_mm", "special.bakfiets.fork_length_mm", 170, 550],
  ["fork_offset_mm", "special.bakfiets.fork_offset_mm", 0, 100],
  ["front_tire_radius_mm", "special.bakfiets.front_tire_radius_mm", 170, 410],
  ["handlebar_arm_mm", "special.bakfiets.handlebar_arm_mm", 25, 150],
  ["fork_arm_mm", "special.bakfiets.fork_arm_mm", 25, 150],
  ["bucket_offset_x_mm", "special.bakfiets.bucket_offset_x_mm", -150, 1200],
  ["bucket_offset_z_mm", "special.bakfiets.bucket_offset_z_mm", -400, 250],
  ["bucket_length_mm", "special.bakfiets.bucket_length_mm", 200, 1200],
  ["bucket_width_mm", "special.bakfiets.bucket_width_mm", 200, 1000],
  ["bucket_height_mm", "special.bakfiets.bucket_height_mm", 50, 650],
];

function ring(center, radius, forward, up) {
  return Array.from({length: 64}, (_, i) => {
    const angle = i * Math.PI / 32;
    return center.map((value, axis) => value + radius * (Math.cos(angle) * forward[axis] + Math.sin(angle) * up[axis]));
  });
}

function draw(svg, result, plan) {
  const n = result.neutral;
  const actual = result.pose;
  const pin = actual?.fork_pin_mm ?? n.fork_pin_mm;
  const axle = actual?.front_axle_mm ?? n.front_axle_mm;
  const rad = n.ground_pitch_deg * Math.PI / 180;
  const cos = Math.cos(rad), sin = Math.sin(rad);
  const project = ([x,y,z]) => plan ? [x, -y] : [x*cos-z*sin, n.ground_z_mm-x*sin-z*cos];
  const [x,y,z] = n.bucket_min_mm;
  const [X,Y,Z] = n.bucket_max_mm;
  const strokes = [
    ["rear", [n.rear_axle_mm,n.bb_mm,n.seat_top_mm,n.rear_axle_mm], false],
    ["beam", [n.bb_mm,n.middle_bottom_mm,n.front_bottom_mm], false],
    ["axis", [n.middle_bottom_mm,n.middle_top_mm], false],
    ["axis", [n.front_bottom_mm,n.front_top_mm], false],
    ["fork", [n.fork_crown_mm,axle], false],
    ["bucket", plan ? [[x,y,z],[X,y,z],[X,Y,z],[x,Y,z]] : [[x,y,z],[X,y,z],[X,y,Z],[x,y,Z]], true],
    ["tire", ring(n.rear_axle_mm,n.rear_tire_radius_mm,[1,0,0],[0,0,1]), true],
    ["tire front", ring(axle,result.configuration.front_tire_radius_mm,actual?.wheel_forward ?? [1,0,0],actual?.wheel_up ?? [0,0,1]), true],
    ["lever", [n.middle_bottom_mm,result.input_pin_mm], false],
    ["lever", [n.front_bottom_mm,pin], false],
  ];
  if (actual) strokes.push(["tie-rod", [result.input_pin_mm,pin], false]);
  const rows = strokes.map(([kind, points, closed]) => [kind, points.map(project), closed]);
  const all = rows.flatMap(([,points]) => points);
  const xs = all.map(([x]) => x), ys = all.map(([,y]) => y);
  const left = Math.min(...xs)-35, right = Math.max(...xs)+35;
  const top = Math.min(0,...ys)-35, bottom = Math.max(0,...ys)+35;
  if (!plan) rows.unshift(["ground", [[left,0],[right,0]], false]);
  svg.setAttribute("viewBox", [left,top,right-left,bottom-top].join(" "));
  svg.dataset.projection = plan ? "top" : "side";
  bindAriaLabel(svg, plan ? "special.bakfiets.top" : "special.bakfiets.side");
  svg.replaceChildren(...rows.map(([kind,points,closed]) => {
    const node = document.createElementNS(ns, closed ? "polygon" : "polyline");
    node.setAttribute("class", kind);
    node.setAttribute("points", points.map(point => point.join(",")).join(" "));
    return node;
  }));
}

export function bakfietsFreecadCandidate({ready, result, snapshot, currentAtOpen, current, dirty, studyWall, pending}) {
  if (!ready || !result || snapshot?.assembly_version || currentAtOpen !== current
      || dirty || result.state !== "solved") return null;
  return {
    result,
    blocked: pending,
    payload: {
      document: snapshot,
      configuration: result.configuration,
      handlebar_deg: result.handlebar_deg,
      ...(studyWall == null ? {} : {bucket_wall_mm: studyWall}),
    },
  };
}

export function bindBakfiets({entry, dialog, currentDocument, request, download, build, validateStudy, bindFreecad}) {
  const get = name => dialog.querySelector("#bakfiets-" + name);
  const form = dialog.querySelector("form");
  const connectivity = bindStudyConnectivity(get, "bakfiets.connectivity");
  const fields = new Map();
  for (const [group, definitions] of [["geometry", geometryFields], ["details-grid", detailFields]]) {
    for (const [name, title, min, max] of definitions) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input, {type:"number", step:"any", min, max, required:true});
      const caption = document.createElement("span");
      bindMessage(caption, title);
      label.append(caption,input);
      get(group).append(label);
      fields.set(name,input);
    }
  }
  const angle = get("angle");
  const view = get("view");
  let ticket = 0;
  let ready = false;
  let buildReady = false;
  let pending = false;
  let snapshot;
  let studyWall;
  let currentAtOpen;
  let result;
  let dirty = false;
  let configured = false;

  const syncFreecad = bindFreecad({dialog, get, validateStudy, current: () =>
    bakfietsFreecadCandidate({ready, result, snapshot, currentAtOpen,
      current: currentDocument(), dirty, studyWall, pending})});

  function sync() {
    syncFreecad();
    entry.disabled = !ready;
    angle.disabled = !configured && pending;
    for (const input of fields.values()) input.disabled = !configured;
    const changed = Boolean(currentAtOpen && currentAtOpen !== currentDocument());
    get("calculate").disabled = pending || !ready || changed;
    if (changed && dialog.open) bindMessage(get("error"), "bakfiets.study.changed");
    connectivity.sync(result?.frame_connectivity, dirty || changed);
    get("export").disabled = pending || !result || dirty;
    get("study-file").disabled = !ready || pending;
    get("study-save").disabled = !ready || pending || !result || dirty || result.state !== "solved" || Boolean(snapshot?.assembly_version) || currentAtOpen !== currentDocument();
    const frameOnly = Boolean(snapshot?.assembly_version);
    get("build-frame-only").hidden = !frameOnly;
    get("build").disabled = !buildReady || frameOnly || currentAtOpen !== currentDocument()
      || pending || !result || dirty || result.state !== "solved";
    bindMessage(get("status"), pending ? "special.bakfiets.pending" : !ready ? "special.waiting" : "");
  }

  function show() {
    draw(get("plot"), result, view.value === "top");
    get("result").hidden = false;
    const forkAngle = result.pose?.fork_deg;
    bindMessage(get("fork-angle"), forkAngle === undefined ? "" : "special.numberDegrees", () => ({value:number(Math.abs(forkAngle) < 1e-9 ? 0 : forkAngle, 1)}));
    if (forkAngle === undefined) get("fork-angle").textContent = "—";
    bindMessage(get("rod"), "special.numberMm", () => ({value:number(result.tie_rod_length_mm, 1)}));
    bindMessage(get("wheelbase"), "special.numberMm", () => ({value:number(result.neutral.wheelbase_ground_mm, 1)}));
    bindMessage(get("pose-state"), "special.bakfiets." + result.state);
    connectivity.render(result.frame_connectivity);
  }

  async function calculate(defaults = false) {
    const mine = ++ticket;
    const handlebar_deg = angle.valueAsNumber;
    pending = true;
    bindMessage(get("error"), "");
    sync();
    const payload = {document:snapshot, handlebar_deg};
    if (!defaults) payload.configuration = Object.fromEntries([...fields].map(([key,input]) => [key,input.valueAsNumber]));
    try {
      const solved = await request(payload);
      if (mine !== ticket || !dialog.open) return;
      result = solved;
      if (defaults) {
        for (const [key,input] of fields) input.value = solved.configuration[key];
        configured = true;
        angle.disabled = false;
        if (document.activeElement === dialog || document.activeElement === document.body) angle.focus();
      }
      dirty = false;
      show();
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), "special.failure");
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }

  form.addEventListener("submit", event => { event.preventDefault(); calculate(!configured); });
  form.addEventListener("input", event => {
    if (event.target === view || event.target === get("study-file") || event.target === get("freecad-format")) return;
    dirty = true;
    bindMessage(get("error"), "");
    bindMessage(get("pose-state"), result ? "special.stale" : "");
    // Edits can be made during a calculation. Ignore the superseded result.
    if (pending) { ticket++; pending = false; }
    sync();
  });
  form.addEventListener("invalid", event => {
    const group = event.target.closest("details");
    if (group) group.open = true;
  }, true);
  view.addEventListener("change", () => { if (result) draw(get("plot"),result,view.value === "top"); });
  entry.addEventListener("click", () => {
    if (!ready) return;
    ticket++; pending = false;
    studyWall = undefined;
    bindMessage(get("bucket-profile"), "bakfiets.study.noBucket");
    snapshot = currentDocument();
    currentAtOpen = snapshot;
    bindMessage(get("study-source"), "bakfiets.study.current");
    get("details").open = false;
    get("connectivity").open = false;
    get("freecad").open = false;
    get("result").hidden = true;
    result = undefined;
    dialog.showModal();
    angle.focus();
    if (!configured || form.checkValidity()) calculate(!configured);
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    ticket++;
    pending = false;
    if (!dialog.open && (document.activeElement === document.body || dialog.contains(document.activeElement))) entry.focus();
  });
  get("study-file").addEventListener("change", async event => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file || pending || !ready) return;
    const mine = ++ticket, main = currentDocument();
    pending = true; bindMessage(get("error"), ""); sync();
    try {
      if (file.size > 512_000) throw new Error("too large");
      const payload = JSON.parse(await file.text());
      if (mine !== ticket || !dialog.open || main !== currentDocument()) return;
      const {study} = await validateStudy({study:payload});
      if (mine !== ticket || !dialog.open || main !== currentDocument()) return;
      const solved = await request({document:study.document, configuration:study.configuration, handlebar_deg:study.handlebar_deg});
      if (mine !== ticket || !dialog.open || main !== currentDocument()) return;
      studyWall = study.bucket_wall_mm;
      bindMessage(get("bucket-profile"), studyWall == null ? "bakfiets.study.noBucket" : "bakfiets.study.bucket", {wall:studyWall});
      snapshot = study.document; currentAtOpen = main; result = solved; configured = true; dirty = false;
      angle.value = solved.handlebar_deg;
      for (const [key,input] of fields) input.value = solved.configuration[key];
      bindMessage(get("study-source"), "bakfiets.study.loaded", {name:snapshot.geometry.name});
      show();
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError" ? "bakfiets.study.unavailable" : "bakfiets.study.invalid");
    } finally { if (mine === ticket) { pending = false; sync(); } }
  });
  get("study-save").addEventListener("click", async () => {
    if (pending || !result || dirty || result.state !== "solved" || snapshot?.assembly_version || currentAtOpen !== currentDocument()) return;
    const mine = ++ticket, frame = snapshot, main = currentDocument();
    pending = true; bindMessage(get("error"), ""); sync();
    try {
      const {study} = await validateStudy({document:frame, configuration:result.configuration, handlebar_deg:result.handlebar_deg, ...(studyWall == null ? {} : {bucket_wall_mm:studyWall})});
      if (mine !== ticket || !dialog.open || frame !== snapshot || main !== currentDocument()) return;
      download(JSON.stringify(study,null,2)+"\n", "application/json", "bikecraft-cargo-study.json");
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError" ? "bakfiets.study.unavailable" : "bakfiets.study.invalid");
    } finally { if (mine === ticket) { pending = false; sync(); } }
  });
  get("export").addEventListener("click", () =>
    download(JSON.stringify(result.configuration,null,2) + "\n","application/json","studio-bakfiets.json"));
  get("build").addEventListener("click", () => {
    dialog.close();
    build({configuration:result.configuration, handlebar_deg:result.handlebar_deg, ...(studyWall == null ? {} : {bucket_wall_mm:studyWall})}, snapshot);
  });
  return {
    setReady(value) { ready = value; sync(); },
    setBuildReady(value) { buildReady = value; sync(); },
  };
}
