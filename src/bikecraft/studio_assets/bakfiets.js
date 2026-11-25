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

const origin = [0, 0, 0];

const finite = value => typeof value === "number" && Number.isFinite(value);
const asPoint = value => Array.isArray(value) && value.length === 3 && value.every(finite) ? value : null;
const numeric = (value, fallback = 0) => finite(value) ? value : fallback;
const add = (a, b) => a.map((value, axis) => value + b[axis]);
const subtract = (a, b) => a.map((value, axis) => value - b[axis]);
const scale = (vector, factor) => vector.map(value => value * factor);
const distance = vector => Math.hypot(...vector);
const lerp = (a, b, fraction) => a.map((value, axis) => value + (b[axis] - value) * fraction);

// Samples a rounded or straight centerline by arc length, matching the
// fraction convention the core uses for declared tube attachments.
function samplePath(points, fraction) {
  if (!points?.length) return null;
  if (points.length === 1) return points[0];
  const spans = [];
  let total = 0;
  for (let index = 1; index < points.length; index++) {
    const span = distance(subtract(points[index], points[index - 1]));
    spans.push(span);
    total += span;
  }
  if (!(total > 0)) return points[0];
  let remaining = Math.max(0, Math.min(1, numeric(fraction))) * total;
  for (let index = 0; index < spans.length; index++) {
    const span = spans[index];
    if (remaining <= span || index === spans.length - 1) {
      return span > 0 ? lerp(points[index], points[index + 1], Math.min(1, remaining / span)) : points[index];
    }
    remaining -= span;
  }
  return points[points.length - 1];
}

// The study response carries the resolved member graph (`base_frame`) and the
// cargo booms, but not their polylines. Rebuild the centerlines from the graph
// anchors and the study document's declared joint geometry. No member is
// invented: strokes exist only for members the resolved graph lists.
export function bakfietsFrameStrokes(result, frameDocument) {
  const neutral = result?.neutral ?? {};
  const connectivity = result?.frame_connectivity ?? {};
  const base = connectivity.base_frame ?? {};
  const geometry = frameDocument?.geometry ?? frameDocument?.frame?.geometry ?? {};
  const bb = asPoint(neutral.bb_mm) ?? origin;
  const seatTop = asPoint(neutral.seat_top_mm);
  const rearAxle = asPoint(neutral.rear_axle_mm);
  const headBottom = asPoint(neutral.middle_bottom_mm) ?? asPoint(connectivity.anchors_mm?.middle_bottom);
  const headTop = asPoint(neutral.middle_top_mm) ?? asPoint(connectivity.anchors_mm?.middle_top);
  const headVector = headBottom && headTop ? subtract(headTop, headBottom) : null;
  const headLength = headVector ? distance(headVector) : 0;
  const headAxis = headLength > 0 ? scale(headVector, 1 / headLength) : null;
  const topJoint = headAxis ? subtract(headTop, scale(headAxis, numeric(geometry.top_joint_inset))) : headTop;
  const downJoint = headAxis ? add(headBottom, scale(headAxis, numeric(geometry.down_joint_inset))) : headBottom;
  const seatInset = numeric(geometry.seat_joint_inset ?? 40);
  const seatBendHeight = numeric(geometry.seat_bend_height);
  const seatAngle = numeric(geometry.seat_angle) * Math.PI / 180;
  const seatBend = seatTop && seatBendHeight > 0 && seatAngle > 0 && seatAngle < Math.PI
    ? [-seatBendHeight / Math.tan(seatAngle) + numeric(geometry.seat_bend_offset), 0, seatBendHeight] : null;
  const seatPath = seatTop
    ? [bb, ...(seatBend && seatBend[2] > 0 && seatBend[2] < seatTop[2] ? [seatBend] : []), seatTop]
    : [];
  const seatLeg = seatTop ? subtract(seatTop, seatPath[seatPath.length - 2]) : null;
  const seatLegLength = seatLeg ? distance(seatLeg) : 0;
  const seatJoint = seatTop && seatInset > 0 && seatLegLength > 0
    ? subtract(seatTop, scale(seatLeg, seatInset / seatLegLength)) : seatTop;
  const bbWidth = numeric(geometry.bb_width);
  const rearOld = numeric(geometry.rear_old);
  const seatOd = numeric(geometry.seat_od);
  const members = new Set((base.members ?? []).map(member => member.id).filter(id => typeof id === "string"));
  const anchors = new Map();
  for (const anchor of base.anchors ?? []) {
    if (!anchor?.member || (anchor.endpoint !== "start" && anchor.endpoint !== "end")) continue;
    const row = anchors.get(anchor.member) ?? {};
    row[anchor.endpoint] = anchor;
    anchors.set(anchor.member, row);
  }
  const extraIds = new Set([...members]
    .filter(id => id.startsWith("extra_tube_"))
    .map(id => id.slice("extra_tube_".length)));
  const rearDropout = side => rearAxle && [rearAxle[0], side * rearOld / 2, rearAxle[2]];
  const stayStart = (kind, side) => {
    if (kind === "chain") return [bb[0] - 15, side * (bbWidth / 2 - 8), bb[2]];
    if (!seatTop) return null;
    return [seatJoint[0], side * seatOd / 2, seatJoint[2]];
  };
  const hostPaths = new Map();
  if (seatPath.length > 1) hostPaths.set("seat_tube", seatPath);
  if (headBottom && headTop) hostPaths.set("head_tube", [headBottom, headTop]);
  if (seatJoint && topJoint) hostPaths.set("top_tube", [seatJoint, topJoint]);
  if (downJoint) hostPaths.set("down_tube", [bb, downJoint]);
  for (const [stay, kind] of [["chain", "chain"], ["seat", "seat"]]) {
    for (const [side, sign] of [["left", 1], ["drive", -1]]) {
      const start = stayStart(kind, sign), end = rearDropout(sign);
      if (start && end) hostPaths.set(`${stay}_${side}`, [start, end]);
    }
  }
  const extraPaths = new Map();
  const resolving = new Set();
  function hostPoint(host, fraction) {
    if (typeof host !== "string") return null;
    const at = numeric(fraction);
    if (host === "bb_shell") return [bb[0], bbWidth * (at - 0.5), bb[2]];
    if (host === "rear_axle") return rearAxle && [rearAxle[0], rearOld * (at - 0.5), rearAxle[2]];
    if (host === "bb") return bb;
    if (host === "seat_top") return seatTop;
    if (host === "top_head_joint") return topJoint;
    if (host === "down_head_joint") return downJoint;
    const path = hostPaths.get(host);
    if (path) return samplePath(path, at);
    const id = host.startsWith("extra_tube_") ? host.slice("extra_tube_".length) : host;
    if (extraIds.has(id)) {
      const extra = resolveExtra(id);
      if (extra) return samplePath(extra, at);
    }
    return null;
  }
  function resolveExtra(id) {
    if (extraPaths.has(id)) return extraPaths.get(id);
    if (resolving.has(id)) return null;
    const attached = anchors.get(`extra_tube_${id}`) ?? anchors.get(id);
    if (!attached?.start || !attached?.end) return null;
    resolving.add(id);
    const start = hostPoint(attached.start.host, attached.start.fraction);
    const end = hostPoint(attached.end.host, attached.end.fraction);
    resolving.delete(id);
    const path = start && end ? [start, end] : null;
    extraPaths.set(id, path);
    return path;
  }
  const strokes = [];
  const push = (member, kind, points, closed = false) => {
    const clean = (points ?? []).filter(Boolean);
    if (clean.length > 1) strokes.push({member, kind, points:clean, closed});
  };
  if (members.has("seat_tube") && seatPath.length > 1) push("seat_tube", "frame", seatPath);
  if (members.has("top_tube") && seatTop && topJoint) push("top_tube", "frame", [seatJoint ?? seatTop, topJoint]);
  if (members.has("down_tube") && downJoint) push("down_tube", "frame", [bb, downJoint]);
  for (const [id, kind, sign] of [
    ["chain_left", "chain", 1], ["chain_drive", "chain", -1],
    ["seat_left", "seat", 1], ["seat_drive", "seat", -1],
  ]) {
    if (!members.has(id)) continue;
    const start = stayStart(kind, sign), end = rearDropout(sign);
    if (start && end) push(id, "rear", [start, end]);
  }
  for (const id of [...extraIds].sort()) {
    const path = resolveExtra(id);
    if (path) push(`extra_tube_${id}`, "frame", path);
  }
  const cargo = connectivity.members && typeof connectivity.members === "object" ? connectivity.members : {};
  const cargoAnchors = connectivity.anchors_mm ?? {};
  for (const [id, ends] of Object.entries(cargo)) {
    if (!Array.isArray(ends) || ends.length !== 2) continue;
    const points = ends.map(anchor => asPoint(cargoAnchors[anchor]));
    if (points.every(Boolean)) push(id, id.includes("head") ? "axis" : "beam", points);
  }
  if (members.has("head_tube") && !Object.hasOwn(cargo, "Head_tube_PROXY") && headBottom && headTop) {
    push("head_tube", "axis", [headBottom, headTop]);
  }
  return strokes;
}

function draw(svg, result, plan, frameDocument) {
  const n = result.neutral;
  const actual = result.pose;
  const pin = actual?.fork_pin_mm ?? n.fork_pin_mm;
  const axle = actual?.front_axle_mm ?? n.front_axle_mm;
  const rad = n.ground_pitch_deg * Math.PI / 180;
  const cos = Math.cos(rad), sin = Math.sin(rad);
  const project = ([x,y,z]) => plan ? [x, -y] : [x*cos-z*sin, n.ground_z_mm-x*sin-z*cos];
  const [x,y,z] = n.bucket_min_mm;
  const [X,Y,Z] = n.bucket_max_mm;
  const frameStrokes = bakfietsFrameStrokes(result, frameDocument);
  // The cargo booms run inside the declared bucket envelope. Draw them above
  // the filled bucket so the resolved topology stays readable; the base frame
  // stays below it as before.
  const baseStrokes = frameStrokes.filter(({kind}) => kind !== "axis" && kind !== "beam");
  const cargoStrokes = frameStrokes.filter(({kind}) => kind === "axis" || kind === "beam");
  const strokes = [
    ...baseStrokes,
    {kind:"fork", points:[n.fork_crown_mm,axle]},
    {kind:"bucket", points:plan ? [[x,y,z],[X,y,z],[X,Y,z],[x,Y,z]] : [[x,y,z],[X,y,z],[X,y,Z],[x,y,Z]], closed:true},
    ...cargoStrokes,
    {kind:"tire", points:ring(n.rear_axle_mm,n.rear_tire_radius_mm,[1,0,0],[0,0,1]), closed:true},
    {kind:"tire front", points:ring(axle,result.configuration.front_tire_radius_mm,actual?.wheel_forward ?? [1,0,0],actual?.wheel_up ?? [0,0,1]), closed:true},
    {kind:"lever", points:[n.middle_bottom_mm,result.input_pin_mm]},
    {kind:"lever", points:[n.front_bottom_mm,pin]},
  ];
  if (actual) strokes.push({kind:"tie-rod", points:[result.input_pin_mm,pin]});
  const rows = strokes.map(({kind, points, closed, member}) => ({kind, member, closed, points: points.map(project)}));
  const all = rows.flatMap(({points}) => points);
  const xs = all.map(([x]) => x), ys = all.map(([,y]) => y);
  const left = Math.min(...xs)-35, right = Math.max(...xs)+35;
  const top = Math.min(0,...ys)-35, bottom = Math.max(0,...ys)+35;
  if (!plan) rows.unshift({kind:"ground", points:[[left,0],[right,0]]});
  svg.setAttribute("viewBox", [left,top,right-left,bottom-top].join(" "));
  svg.dataset.projection = plan ? "top" : "side";
  bindAriaLabel(svg, plan ? "special.bakfiets.top" : "special.bakfiets.side");
  svg.replaceChildren(...rows.map(({kind,points,closed,member}) => {
    const node = document.createElementNS(ns, closed ? "polygon" : "polyline");
    node.setAttribute("class", kind);
    if (member) node.setAttribute("data-member", member);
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

export function bindBakfiets({entry, dialog, currentDocument, request, download, build, validateStudy, bindFreecad, applyProject}) {
  const get = name => dialog.querySelector("#bakfiets-" + name);
  const form = dialog.querySelector("form");
  const connectivity = bindStudyConnectivity(get, "bakfiets.connectivity");
  const fields = new Map();
  for (const [group, definitions] of [["geometry", geometryFields], ["details-grid", detailFields]]) {
    for (const [name, title, min, max] of definitions) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input, {id:"bakfiets-"+name,type:"number", step:"any", min, max, required:true});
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
    get("apply-project").hidden=!snapshot?.special_frame || snapshot!==currentAtOpen;
    get("apply-project").disabled=get("study-save").disabled;
    const frameOnly = Boolean(snapshot?.assembly_version);
    get("build-frame-only").hidden = !frameOnly;
    get("build").disabled = !buildReady || frameOnly || currentAtOpen !== currentDocument()
      || pending || !result || dirty || result.state !== "solved";
    bindMessage(get("status"), pending ? "special.bakfiets.pending" : !ready ? "special.waiting" : "");
  }

  function show() {
    draw(get("plot"), result, view.value === "top", snapshot);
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
  form.addEventListener("change",event=>{
    if (dialog.open && event.target.type === "number" && form.checkValidity()) calculate(!configured);
  });
  form.addEventListener("invalid", event => {
    const group = event.target.closest("details");
    if (group) group.open = true;
  }, true);
  view.addEventListener("change", () => { if (result) draw(get("plot"),result,view.value === "top",snapshot); });
  entry.addEventListener("click", () => {
    if (!ready) return;
    ticket++; pending = false;
    studyWall = undefined;
    bindMessage(get("bucket-profile"), "bakfiets.study.noBucket");
    snapshot = currentDocument();
    currentAtOpen = snapshot;
    if(snapshot?.special_frame?.family==="long_john") {
      configured=true;
      for(const [key,input] of fields){input.value=snapshot.special_frame.configuration[key];input.disabled=false;}
      angle.value=0;
    }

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
  get("apply-project").addEventListener("click",async()=>{
    if(!get("apply-project").disabled && applyProject && await applyProject(snapshot,result.configuration)) dialog.close();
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
