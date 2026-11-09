import {bindMessage, bindAriaLabel, number} from "./i18n.js";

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

export function bindBakfiets({entry, dialog, currentDocument, request, download, build}) {
  const get = name => dialog.querySelector("#bakfiets-" + name);
  const form = dialog.querySelector("form");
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
  let result;
  let dirty = false;
  let configured = false;

  function sync() {
    entry.disabled = !ready;
    angle.disabled = !configured && pending;
    for (const input of fields.values()) input.disabled = !configured;
    get("calculate").disabled = pending || !ready;
    get("export").disabled = pending || !result || dirty;
    const frameOnly = Boolean(snapshot?.assembly_version);
    get("build-frame-only").hidden = !frameOnly;
    get("build").disabled = !buildReady || frameOnly || snapshot !== currentDocument()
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
    if (event.target === view) return;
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
    snapshot = currentDocument();
    get("details").open = false;
    get("result").hidden = true;
    result = undefined;
    dialog.showModal();
    angle.focus();
    if (!configured || form.checkValidity()) calculate(!configured);
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    ticket++;
    pending = false;
    if (!dialog.open && (document.activeElement === document.body || dialog.contains(document.activeElement))) entry.focus();
  });
  get("export").addEventListener("click", () =>
    download(JSON.stringify(result.configuration,null,2) + "\n","application/json","studio-bakfiets.json"));
  get("build").addEventListener("click", () => {
    dialog.close();
    build({configuration:result.configuration, handlebar_deg:result.handlebar_deg});
  });
  return {
    setReady(value) { ready = value; sync(); },
    setBuildReady(value) { buildReady = value; sync(); },
  };
}
