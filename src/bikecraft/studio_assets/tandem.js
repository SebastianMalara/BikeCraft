import {bindStudyConnectivity} from "./frame-connectivity.js";
import {bindMessage, number} from "./i18n.js";

const ns = "http://www.w3.org/2000/svg";

const groups = {
  layout: [
    ["boom_x_mm", "special.tandem.boom_x_mm", 420, 1050],
    ["stoker_bb_z_mm", "special.tandem.stoker_bb_z_mm", -120, 120],
  ],
  fit: [
    ["stoker_seat_length_mm", "special.tandem.stoker_seat_length_mm", 280, 700],
    ["stoker_seat_angle_deg", "special.tandem.stoker_seat_angle_deg", 60, 88],
    ["captain_saddle_rise_mm", "special.tandem.captain_saddle_rise_mm", 40, 350],
    ["stoker_saddle_rise_mm", "special.tandem.stoker_saddle_rise_mm", 40, 350],
    ["stoker_bar_back_mm", "special.tandem.stoker_bar_back_mm", 30, 400],
    ["stoker_bar_rise_mm", "special.tandem.stoker_bar_rise_mm", -180, 240],
  ],
  chains: [
    ["timing_captain_teeth", "special.tandem.timing_captain_teeth", 12, 100, 1],
    ["timing_stoker_teeth", "special.tandem.timing_stoker_teeth", 12, 100, 1],
    ["drive_ring_teeth", "special.tandem.drive_ring_teeth", 12, 100, 1],
    ["rear_cog_teeth", "special.tandem.rear_cog_teeth", 9, 60, 1],
    ["timing_captain_line_mm", "special.tandem.timing_captain_line_mm", 20, 95],
    ["timing_stoker_line_mm", "special.tandem.timing_stoker_line_mm", 20, 95],
    ["drive_ring_line_mm", "special.tandem.drive_ring_line_mm", 20, 95],
    ["rear_cog_line_mm", "special.tandem.rear_cog_line_mm", 20, 95],
    ["chain_pitch_mm", "special.tandem.chain_pitch_mm", 6, 25.4],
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

export function bindTandem({entry, dialog, currentDocument, request, download, build, validateStudy, bindFreecad, applyProject}) {
  const get = name => dialog.querySelector("#tandem-" + name);
  const form = dialog.querySelector("form");
  const connectivity = bindStudyConnectivity(get, "tandem.connectivity");
  const fields = new Map();
  for (const [group,items] of Object.entries(groups)) {
    for (const [key,text,min,max,step = "any"] of items) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input,{type:"number",step,min,max,required:true,disabled:true});
      const caption = document.createElement("span");
      bindMessage(caption, text);
      label.append(caption,input);
      get(group).append(label);
      fields.set(key,input);
    }
  }
  let ready = false;
  let buildReady = false;
  let ticket = 0;
  let pending = false;
  let snapshot;
  let currentAtOpen;
  let configuration;
  let result;
  let stale = true;

  // The core reports connectivity only for geometry accepted by the tandem
  // compiler. Saving a study preflights that same compiler, so every action
  // must use this result rather than the presence of a drawing alone.
  const supported = () => ready && Boolean(result?.frame_connectivity)
    && !snapshot?.assembly_version && currentAtOpen === currentDocument() && !stale;

  const syncFreecad = bindFreecad({dialog, get, validateStudy, current: () => {
    if (!supported()) return null;
    return {result, blocked:pending, payload:{document:snapshot, configuration:result.configuration}};
  }});

  function sync() {
    syncFreecad();
    entry.disabled = !ready;
    const changed = Boolean(currentAtOpen && currentAtOpen !== currentDocument());
    get("calculate").disabled = !ready || !snapshot || pending || changed;
    if (changed && dialog.open) bindMessage(get("error"), "tandem.study.changed");
    connectivity.sync(result?.frame_connectivity, stale || changed);
    get("export").disabled = pending || !result || stale;
    get("study-file").disabled = !ready || pending;
    get("study-save").disabled = pending || !supported();
    get("apply-project").hidden=!snapshot?.special_frame || snapshot!==currentAtOpen;
    get("apply-project").disabled=get("study-save").disabled;

    const frameOnly = Boolean(snapshot?.assembly_version);
    get("build-frame-only").hidden = !frameOnly;
    get("build").disabled = !buildReady || pending || !supported();
    bindMessage(get("status"), pending ? "special.tandem.pending" : !ready ? "special.waiting" : "");
  }

  function report(node, circuit) {
    const id = circuit.state === "solved" ? "special.numberMm" : circuit.state === "misaligned" ? "special.tandem.misaligned" : "special.tandem.overlap";
    bindMessage(node, id, () => ({value:number(circuit.state === "solved" ? circuit.ideal_loop_length_mm : Math.abs(circuit.chainline_offset_mm), 2)}));
  }

  function present(solved) {
    result = solved;
    configuration = solved.configuration;
    stale = false;
    get("result").hidden = false;
    bindMessage(get("freshness"), "");
    draw(get("plot"), solved);
    connectivity.render(solved.frame_connectivity);
    bindMessage(get("wheelbase"), "special.numberMm", () => ({value:number(solved.ground.wheelbase_mm, 2)}));
    report(get("timing"), solved.timing);
    report(get("drive"), solved.final_drive);
    bindMessage(get("ratio"), "special.ratio", () => ({value:number(solved.timing.speed_ratio, 2)}));
  }

  async function calculate() {
    const mine = ++ticket;
    pending = true;
    bindMessage(get("error"), "");
    sync();
    const payload = {document:snapshot};
    if (configuration) payload.configuration = Object.fromEntries([...fields].map(([key,input])=>[key,input.valueAsNumber]));
    try {
      const solved = await request(payload);
      if (mine !== ticket || !dialog.open) return;
      if (!configuration) {
        for (const [key,input] of fields) {
          input.value = solved.configuration[key];
          input.disabled = false;
        }
        if ([dialog, document.body, get("calculate")].includes(document.activeElement)) fields.get("boom_x_mm").focus();
      }
      present(solved);
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), "special.failure");
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }

  form.addEventListener("submit",event=>{ event.preventDefault(); calculate(); });
  form.addEventListener("input",event=>{
    if (event.target === get("study-file") || event.target === get("freecad-format")) return;
    stale = true;
    bindMessage(get("error"), "");
    if (result) bindMessage(get("freshness"), "special.stale");
    if (pending) { ticket++; pending = false; }
    sync();
  });
  form.addEventListener("change",event=>{
    if (dialog.open && event.target.type === "number" && form.checkValidity()) calculate();
  });
  form.addEventListener("invalid",event=>{
    const group = event.target.closest("details");
    if (group) group.open = true;
  },true);
  entry.addEventListener("click",()=>{
    if (!ready) return;
    ticket++; pending = false;
    snapshot = currentDocument();
    currentAtOpen = snapshot;
    if ((snapshot?.frame??snapshot)?.geometry?.tandem_variant) {
      // A material two-station frame is already complete. An independent
      // drivetrain study needs its own single-station reference document.
      snapshot = undefined;configuration = undefined;
      for(const input of fields.values()){input.value="";input.disabled=true;}
    }
    if(snapshot?.special_frame?.family==="tandem") {
      configuration=snapshot.special_frame.configuration;
      for(const [key,input] of fields){input.value=configuration[key];input.disabled=false;}
    }

    bindMessage(get("study-source"), "tandem.study.current");
    result = undefined;
    get("result").hidden = true;
    bindMessage(get("error"), "");
    for (const group of dialog.querySelectorAll("details")) group.open = false;
    dialog.showModal();
    (configuration ? fields.get("boom_x_mm") : get("calculate")).focus();
    if(!snapshot){
      get("study-details").open=true;
      bindMessage(get("study-source"),"tandem.study.help");
      get("study-file").focus();
      sync();
    } else if (form.checkValidity()) calculate();
  });
  get("apply-project").addEventListener("click",async()=>{
    if(!get("apply-project").disabled && applyProject && await applyProject(snapshot,result.configuration)) dialog.close();
  });
  get("close").addEventListener("click",()=>dialog.close());
  dialog.addEventListener("close",()=>{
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
      const solved = await request({document:study.document, configuration:study.configuration});
      if (mine !== ticket || !dialog.open || main !== currentDocument()) return;
      snapshot = study.document; currentAtOpen = main;
      for (const [key,input] of fields) { input.value = solved.configuration[key]; input.disabled = false; }
      bindMessage(get("study-source"), "tandem.study.loaded", {name:snapshot.geometry.name});
      present(solved);
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError" ? "tandem.study.unavailable" : "tandem.study.invalid");
    } finally { if (mine === ticket) { pending = false; sync(); } }
  });
  get("study-save").addEventListener("click", async () => {
    if (pending || !supported()) return;
    const mine = ++ticket, frame = snapshot, main = currentDocument(), config = result.configuration;
    pending = true; bindMessage(get("error"), ""); sync();
    try {
      const {study} = await validateStudy({document:frame, configuration:config});
      if (mine !== ticket || !dialog.open || frame !== snapshot || main !== currentDocument()) return;
      download(JSON.stringify(study,null,2)+"\n", "application/json", "bikecraft-tandem-study.json");
    } catch (error) {
      if (mine === ticket && dialog.open) bindMessage(get("error"), error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError" ? "tandem.study.unavailable" : "tandem.study.invalid");
    } finally { if (mine === ticket) { pending = false; sync(); } }
  });
  get("export").addEventListener("click",()=>download(JSON.stringify(configuration,null,2)+"\n","application/json","studio-tandem.json"));
  get("build").addEventListener("click", () => {
    if (!buildReady || pending || !supported()) return;
    dialog.close();
    build({configuration:result.configuration}, snapshot);
  });
  return {
    setReady(value) { ready = value; sync(); },
    setBuildReady(value) { buildReady = value; sync(); },
  };
}
