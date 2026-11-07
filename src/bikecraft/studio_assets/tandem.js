const ns = "http://www.w3.org/2000/svg";
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

const groups = {
  layout: [
    ["boom_x_mm", "Distanza orizzontale movimenti (mm)", 420, 1050],
    ["stoker_bb_z_mm", "Dislivello movimento posteriore (mm)", -120, 120],
  ],
  fit: [
    ["stoker_seat_length_mm", "Lunghezza piantone posteriore (mm)", 280, 700],
    ["stoker_seat_angle_deg", "Angolo piantone posteriore (°)", 60, 88],
    ["captain_saddle_rise_mm", "Sella anteriore dal piantone (mm)", 40, 350],
    ["stoker_saddle_rise_mm", "Sella posteriore dal piantone (mm)", 40, 350],
    ["stoker_bar_back_mm", "Arretramento manubrio posteriore (mm)", 30, 400],
    ["stoker_bar_rise_mm", "Dislivello manubrio posteriore (mm)", -180, 240],
  ],
  chains: [
    ["timing_captain_teeth", "Denti sincronizzazione anteriore", 12, 100, 1],
    ["timing_stoker_teeth", "Denti sincronizzazione posteriore", 12, 100, 1],
    ["drive_ring_teeth", "Denti corona finale", 12, 100, 1],
    ["rear_cog_teeth", "Denti pignone ruota", 9, 60, 1],
    ["timing_captain_line_mm", "Linea sincronizzazione anteriore (mm)", 20, 95],
    ["timing_stoker_line_mm", "Linea sincronizzazione posteriore (mm)", 20, 95],
    ["drive_ring_line_mm", "Linea corona finale (mm)", 20, 95],
    ["rear_cog_line_mm", "Linea pignone ruota (mm)", 20, 95],
    ["chain_pitch_mm", "Passo catene (mm)", 6, 25.4],
  ],
};

function draw(svg, result) {
  const rad = result.ground.pitch_deg * Math.PI / 180;
  const cos = Math.cos(rad), sin = Math.sin(rad);
  const project = ([x,,z]) => [x*cos-z*sin, result.ground.z_mm-x*sin-z*cos];
  const nodes = [];
  const bounds = [];
  function shape(tag, kind, attributes) {
    const node = document.createElementNS(ns, tag);
    node.setAttribute("class", kind);
    for (const [key,value] of Object.entries(attributes)) node.setAttribute(key,value);
    nodes.push(node);
  }
  function path(kind, points, closed = false) {
    const projected = points.map(project);
    bounds.push(...projected);
    shape(closed ? "polygon" : "polyline",kind,{points:projected.map(p=>p.join(",")).join(" ")});
  }
  function circle(kind, point, r) {
    const [cx,cy] = project(point);
    bounds.push([cx-r,cy-r],[cx+r,cy+r]);
    shape("circle",kind,{cx,cy,r});
  }
  for (const wheel of Object.values(result.wheels)) circle("wheel",wheel.center_mm,wheel.radius_mm);
  for (const member of result.members) path("member " + member.id,member.points);
  for (const [name,circuit] of [["timing",result.timing],["final-drive",result.final_drive]]) {
    circuit.centers_mm.forEach((center,i) => circle("sprocket " + name,center,circuit.pitch_radii_mm[i]));
    if (circuit.outline_mm.length) path("chain " + name,circuit.outline_mm,true);
  }
  for (const station of [result.captain,result.stoker]) {
    path("post",[station.seat_top_mm,station.saddle_mm]);
    const [x,y,z] = station.saddle_mm;
    path("saddle",[[x-35,y,z],[x+35,y,z]]);
    circle("bb",station.bb_mm,9);
    if (station.handlebar_mm) circle("bar",station.handlebar_mm,12);
  }
  const xs = bounds.map(p=>p[0]), ys = bounds.map(p=>p[1]);
  const left = Math.min(...xs)-35, right = Math.max(...xs)+35;
  const top = Math.min(...ys)-35, bottom = Math.max(0,...ys)+35;
  shape("line","ground",{x1:left,y1:0,x2:right,y2:0});
  svg.setAttribute("viewBox",[left,top,right-left,bottom-top].join(" "));
  svg.replaceChildren(nodes.pop(),...nodes);
}

export function bindTandem({entry, dialog, currentDocument, request, download}) {
  const get = name => dialog.querySelector("#tandem-" + name);
  const form = dialog.querySelector("form");
  const fields = new Map();
  for (const [group,items] of Object.entries(groups)) {
    for (const [key,text,min,max,step = "any"] of items) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input,{type:"number",step,min,max,required:true,disabled:true});
      label.append(text,input);
      get(group).append(label);
      fields.set(key,input);
    }
  }
  let ready = false;
  let ticket = 0;
  let pending = false;
  let snapshot;
  let configuration;
  let result;
  let stale = true;

  function sync() {
    entry.disabled = !ready;
    get("calculate").disabled = !ready || pending;
    get("export").disabled = pending || !result || stale;
    get("status").textContent = pending ? "Calcolo del tandem…" : !ready ? "Motore in attesa." : "";
  }

  function report(circuit) {
    if (circuit.state === "solved") return format.format(circuit.ideal_loop_length_mm) + " mm";
    if (circuit.state === "misaligned") return "Fuori piano di " + format.format(Math.abs(circuit.chainline_offset_mm)) + " mm";
    return "Ruote dentate sovrapposte";
  }

  async function calculate() {
    const mine = ++ticket;
    pending = true;
    get("error").textContent = "";
    sync();
    const payload = {document:snapshot};
    if (configuration) payload.configuration = Object.fromEntries([...fields].map(([key,input])=>[key,input.valueAsNumber]));
    try {
      const solved = await request(payload);
      if (mine !== ticket || !dialog.open) return;
      result = solved;
      if (!configuration) {
        for (const [key,input] of fields) {
          input.value = result.configuration[key];
          input.disabled = false;
        }
        if ([dialog, document.body, get("calculate")].includes(document.activeElement)) fields.get("boom_x_mm").focus();
      }
      configuration = result.configuration;
      stale = false;
      get("result").hidden = false;
      get("freshness").textContent = "";
      draw(get("plot"),result);
      get("wheelbase").textContent = format.format(result.ground.wheelbase_mm) + " mm";
      get("timing").textContent = report(result.timing);
      get("drive").textContent = report(result.final_drive);
      get("ratio").textContent = format.format(result.timing.speed_ratio) + " : 1";
    } catch (error) {
      if (mine === ticket && dialog.open) get("error").textContent = error.message;
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }

  form.addEventListener("submit",event=>{ event.preventDefault(); calculate(); });
  form.addEventListener("input",()=>{
    stale = true;
    get("error").textContent = "";
    if (result) get("freshness").textContent = "Risultato precedente. Calcola per applicare i valori correnti.";
    if (pending) { ticket++; pending = false; }
    sync();
  });
  form.addEventListener("invalid",event=>{
    const group = event.target.closest("details");
    if (group) group.open = true;
  },true);
  entry.addEventListener("click",()=>{
    if (!ready) return;
    snapshot = currentDocument();
    result = undefined;
    get("result").hidden = true;
    get("error").textContent = "";
    for (const group of dialog.querySelectorAll("details")) group.open = false;
    dialog.showModal();
    (configuration ? fields.get("boom_x_mm") : get("calculate")).focus();
    if (form.checkValidity()) calculate();
  });
  get("close").addEventListener("click",()=>dialog.close());
  dialog.addEventListener("close",()=>{ ticket++; pending = false; entry.focus(); });
  get("export").addEventListener("click",()=>download(JSON.stringify(configuration,null,2)+"\n","application/json","studio-tandem.json"));
  return {setReady(value) { ready = value; sync(); }};
}
