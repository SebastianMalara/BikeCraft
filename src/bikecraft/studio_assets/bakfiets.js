const ns = "http://www.w3.org/2000/svg";
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 1});

const geometryFields = [
  ["front_offset_x_mm", "Distanza tra basi sterzo (mm)", 300, 1300],
  ["front_offset_z_mm", "Dislivello basi sterzo (mm)", -300, 200],
];
const detailFields = [
  ["front_head_angle_deg", "Angolo sterzo anteriore (°)", 55, 90],
  ["front_head_length_mm", "Lunghezza sterzo anteriore (mm)", 50, 250],
  ["fork_length_mm", "Lunghezza forcella (mm)", 170, 550],
  ["fork_offset_mm", "Offset forcella (mm)", 0, 100],
  ["front_tire_radius_mm", "Raggio ruota anteriore (mm)", 170, 410],
  ["handlebar_arm_mm", "Leva manubrio (mm)", 25, 150],
  ["fork_arm_mm", "Leva forcella (mm)", 25, 150],
  ["bucket_offset_x_mm", "Distanza cassone dalla base centrale (mm)", -150, 1200],
  ["bucket_offset_z_mm", "Dislivello cassone (mm)", -400, 250],
  ["bucket_length_mm", "Lunghezza cassone (mm)", 200, 1200],
  ["bucket_width_mm", "Larghezza cassone (mm)", 200, 1000],
  ["bucket_height_mm", "Altezza cassone (mm)", 50, 650],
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
  svg.setAttribute("aria-label", plan ? "Pianta della cinematica cargo" : "Profilo laterale dello studio cargo");
  svg.replaceChildren(...rows.map(([kind,points,closed]) => {
    const node = document.createElementNS(ns, closed ? "polygon" : "polyline");
    node.setAttribute("class", kind);
    node.setAttribute("points", points.map(point => point.join(",")).join(" "));
    return node;
  }));
}

export function bindBakfiets({entry, dialog, currentDocument, request, download}) {
  const get = name => dialog.querySelector("#bakfiets-" + name);
  const form = dialog.querySelector("form");
  const fields = new Map();
  for (const [group, definitions] of [["geometry", geometryFields], ["details-grid", detailFields]]) {
    for (const [name, title, min, max] of definitions) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input, {type:"number", step:"any", min, max, required:true});
      label.append(title,input);
      get(group).append(label);
      fields.set(name,input);
    }
  }
  const angle = get("angle");
  const view = get("view");
  let ticket = 0;
  let ready = false;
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
    get("status").textContent = pending ? "Calcolo della posa…" : !ready ? "Motore in attesa." : "";
  }

  function show() {
    draw(get("plot"), result, view.value === "top");
    get("result").hidden = false;
    const forkAngle = result.pose?.fork_deg;
    get("fork-angle").textContent = forkAngle === undefined ? "—"
      : number.format(Math.abs(forkAngle) < 1e-9 ? 0 : forkAngle) + "°";
    get("rod").textContent = number.format(result.tie_rod_length_mm) + " mm";
    get("wheelbase").textContent = number.format(result.neutral.wheelbase_ground_mm) + " mm";
    get("pose-state").textContent = {
      solved:"Posa risolta.",
      singular:"Posa al limite geometrico. Le due soluzioni coincidono.",
      unreachable:"Posa irraggiungibile. La ruota anteriore è mostrata in posizione neutra.",
    }[result.state];
  }

  async function calculate(defaults = false) {
    const mine = ++ticket;
    const handlebar_deg = angle.valueAsNumber;
    pending = true;
    get("error").textContent = "";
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
      if (mine === ticket && dialog.open) get("error").textContent = error.message;
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }

  form.addEventListener("submit", event => { event.preventDefault(); calculate(!configured); });
  form.addEventListener("input", event => {
    if (event.target === view) return;
    dirty = true;
    get("error").textContent = "";
    get("pose-state").textContent = result ? "Risultato precedente. Calcola per applicare i valori correnti." : "";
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
    entry.focus();
  });
  get("export").addEventListener("click", () =>
    download(JSON.stringify(result.configuration,null,2) + "\n","application/json","studio-bakfiets.json"));
  return {setReady(value) { ready = value; sync(); }};
}
