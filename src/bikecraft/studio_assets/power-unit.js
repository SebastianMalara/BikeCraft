const ns = "http://www.w3.org/2000/svg";
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const dimensions = [
  ["housing_length_mm", "Lunghezza corpo (mm)", 60, 500],
  ["housing_width_mm", "Larghezza corpo (mm)", 40, 250],
  ["housing_height_mm", "Altezza corpo (mm)", 50, 320],
  ["housing_center_x_mm", "Centro corpo dal perno · X (mm)", -150, 150],
  ["housing_center_z_mm", "Centro corpo dal perno · Z (mm)", -150, 150],
  ["output_x_mm", "Uscita locale · X (mm)", -180, 180],
  ["output_z_mm", "Uscita locale · Z (mm)", -180, 180],
  ["output_chainline_mm", "Linea catena lato trasmissione (mm)", 15, 120],
];
const battery = [
  ["battery_length_mm", "Lunghezza batteria (mm)", 80, 650],
  ["battery_width_mm", "Larghezza batteria (mm)", 25, 200],
  ["battery_height_mm", "Altezza batteria (mm)", 25, 250],
  ["battery_station_pct", "Posizione lungo il supporto (%)", 0, 100],
  ["battery_gap_mm", "Distanza dalla superficie (mm)", 0, 120],
];
const partLabels = {
  housing:"Gruppo", battery:"Batteria", down_tube:"Obliquo", seat_tube:"Piantone", top_tube:"Orizzontale",
};
const states = {separated:"Separati", overlap:"Sovrapposti", indeterminate:"Contatto indeterminato"};

function draw(svg, result) {
  const frame = result.frame_geometry;
  const rear = frame.rear_triangle
    ? Object.values(frame.rear_triangle.stays).map(stay=>stay.sections.map(section=>section.origin_mm))
    : [
        ...Object.values(frame.chainstay_paths).map(path=>path.samples),
        ...Object.values(frame.study_proxies.seatstays).map(stay=>[stay.start,stay.end]),
      ];
  const paths = [
    [frame.points.head_bottom,frame.points.head_top],
    frame.seat_curve.samples,
    ...rear,
    ...(frame.extra_tubes ?? []).map(tube=>[tube.start,tube.end]),
    ...Object.entries(frame.tubes).map(([key,tube]) =>
      frame.tubing?.[key]?.sections.map(section=>section.origin_mm) ?? [tube.start,tube.end]),
  ];
  const bounds = [];
  const nodes = [];
  function path(tag, style, points) {
    bounds.push(...points);
    const node = document.createElementNS(ns,tag);
    node.setAttribute("class",style);
    node.setAttribute("points",points.map(([x,,z])=>[x,-z].join(",")).join(" "));
    nodes.push(node);
  }
  function dot(style, point, radius) {
    const [cx,,z] = point;
    bounds.push(point);
    const node = document.createElementNS(ns,"circle");
    for (const [key,value] of Object.entries({cx,cy:-z,r:radius,class:style})) node.setAttribute(key,value);
    nodes.push(node);
  }
  for (const points of paths) path("polyline","frame",points);
  for (const body of result.primitives) {
    const [length,,height] = body.dimensions_mm;
    const corners = [[-1,-1],[1,-1],[1,1],[-1,1]].map(([a,b]) =>
      body.center_mm.map((c,i)=>c+a*body.x_axis[i]*length/2+b*body.z_axis[i]*height/2));
    path("polygon",body.id,corners);
  }
  dot("crank",result.crank_axis.origin_mm,11);
  dot("output",result.output_mm,5);
  for (const pair of result.mounting.pairs) {
    path("polyline","mount-offset",[pair.unit_mm,pair.frame_mm]);
    dot("mount",pair.unit_mm,4);
  }
  const xs = bounds.map(p=>p[0]), ys = bounds.map(p=>-p[2]);
  const left = Math.min(...xs)-25, right = Math.max(...xs)+25;
  const top = Math.min(...ys)-25, bottom = Math.max(...ys)+25;
  svg.setAttribute("viewBox",[left,top,right-left,bottom-top].join(" "));
  svg.replaceChildren(...nodes);
}

export function bindPowerUnit({entry, dialog, currentDocument, request, download}) {
  const get = id => dialog.querySelector("#power-unit-" + id);
  const form = dialog.querySelector("form");
  const fields = new Map([...form.querySelectorAll("[data-power-field]")].map(input=>[input.dataset.powerField,input]));
  for (const [group,items] of [["housing",dimensions],["battery",battery]]) {
    for (const [key,text,min,max] of items) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input,{type:"number",step:"any",min,max,required:true,disabled:true});
      label.append(text,input);
      get(group).append(label);
      fields.set(key,input);
    }
  }
  let ready = false;
  let pending = false;
  let ticket = 0;
  let snapshot;
  let configuration;
  let stale = true;

  function sync() {
    entry.disabled = !ready;
    get("calculate").disabled = !ready || pending;
    get("export").disabled = !configuration || pending || stale;
    get("status").textContent = pending ? "Calcolo degli ingombri…" : !ready ? "Motore in attesa." : "";
  }

  function show(result) {
    draw(get("plot"),result);
    get("result").hidden = false;
    get("freshness").textContent = "";
    get("mounting").textContent = {
      undeclared:"Punti di attacco da dichiarare.",
      aligned:"Punti dichiarati entro la tolleranza impostata.",
      mismatch:"Almeno un punto dichiarato supera la tolleranza.",
    }[result.mounting.status];
    get("source").textContent = result.configuration.source ? "Fonte dichiarata " + result.configuration.source : "Ingombri generici di studio.";
    get("offset").textContent = format.format(result.output_to_rear_center_distance_mm) + " mm";
    const mounts = get("mounts");
    mounts.replaceChildren();
    get("mount-details").hidden = !result.mounting.pairs.length;
    for (const pair of result.mounting.pairs) {
      const term = document.createElement("dt"), value = document.createElement("dd");
      term.textContent = "Punto " + pair.index;
      value.textContent = "Radiale " + format.format(pair.radial_offset_mm) + " mm · assiale " + format.format(pair.axial_offset_mm) + " mm";
      mounts.append(term,value);
    }
    const rows = get("clearances");
    rows.replaceChildren();
    for (const [part,checks] of Object.entries(result.clearance)) {
      for (const [target,row] of Object.entries(checks)) {
        const term = document.createElement("dt"), value = document.createElement("dd");
        term.textContent = partLabels[part] + " · " + partLabels[target];
        value.textContent = states[row.status] + " · " + format.format(row.lower_mm) + "–" + format.format(row.upper_mm) + " mm";
        rows.append(term,value);
      }
    }
  }

  function formConfiguration() {
    return {...configuration,...Object.fromEntries([...fields].map(([key,input])=>
      [key,input.type === "number" ? input.valueAsNumber : input.value]))};
  }

  async function calculate(options, populate = false) {
    const mine = ++ticket;
    pending = true;
    get("error").textContent = "";
    sync();
    try {
      const result = await request({document:snapshot,...(options ? {configuration:options} : {})});
      if (mine !== ticket || !dialog.open) return;
      configuration = result.configuration;
      if (populate) for (const [key,input] of fields) { input.value = configuration[key]; input.disabled = false; }
      stale = false;
      show(result);
      if (populate && [dialog,document.body,get("calculate")].includes(document.activeElement)) fields.get("kind").focus();
    } catch (error) {
      if (mine === ticket && dialog.open) {
        get("error").textContent = error.message.includes("requires a configured rear rack")
          ? "Configura un portapacchi posteriore nel progetto oppure cambia supporto batteria."
          : error.message;
      }
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }

  form.addEventListener("submit",event=>{
    event.preventDefault();
    calculate(configuration ? formConfiguration() : undefined,!configuration);
  });
  form.addEventListener("input",event=>{
    if (event.target.type === "file") return;
    stale = true;
    get("error").textContent = "";
    if (!get("result").hidden) get("freshness").textContent = "Risultato precedente. Calcola per applicare i valori correnti.";
    ticket++;
    pending = false;
    sync();
  });
  form.addEventListener("invalid",event=>{
    const group = event.target.closest("details");
    if (group) group.open = true;
  },true);
  get("import").addEventListener("change",async event=>{
    const file = event.target.files[0];
    event.target.value = "";
    if (!file) return;
    const current = ticket;
    try {
      if (file.size > 64*1024) throw new Error();
      const parsed = JSON.parse(await file.text());
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) throw new Error();
      if (current === ticket && dialog.open) await calculate(parsed,true);
    } catch {
      if (current === ticket && dialog.open) get("error").textContent = "Apri un file JSON di configurazione fino a 64 KB.";
    }
  });
  entry.addEventListener("click",()=>{
    if (!ready) return;
    snapshot = currentDocument();
    stale = true;
    get("result").hidden = true;
    get("error").textContent = "";
    for (const group of dialog.querySelectorAll("details")) group.open = false;
    dialog.showModal();
    (configuration ? fields.get("kind") : get("calculate")).focus();
    if (form.checkValidity()) calculate(configuration ? formConfiguration() : undefined,!configuration);
  });
  get("close").addEventListener("click",()=>dialog.close());
  dialog.addEventListener("close",()=>{ ticket++; pending = false; entry.focus(); });
  get("export").addEventListener("click",()=>download(JSON.stringify(configuration,null,2)+"\n","application/json","studio-gruppo-motore.json"));
  return {setReady(value) { ready = value; sync(); }};
}
