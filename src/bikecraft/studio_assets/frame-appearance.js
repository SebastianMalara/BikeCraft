const paintParts = [
  ["top_tube","Orizzontale"],["down_tube","Obliquo"],["seat_tube","Piantone"],
  ["head_tube","Sterzo"],["seat_stays","Foderi alti"],["chain_stays","Foderi bassi"],
  ["bb_shell","Movimento"],["fork","Forcella"],
];
const markNumbers = [
  ["station_pct","Posizione sul tubo (%)",0,100],
  ["offset_mm","Scostamento trasversale (mm)",-60,60],
  ["size_mm","Dimensione (mm)",4,120],
  ["rotation_deg","Rotazione aggiuntiva (°)",-180,180],
];

function field(text,input) {
  const label = document.createElement("label");
  label.append(text,input);
  return label;
}

function input(type,value,options = {}) {
  const control = document.createElement("input");
  Object.assign(control,{type,value,...options});
  return control;
}

export function bindFrameAppearance({entry, dialog, current, apply}) {
  const get = id => dialog.querySelector("#appearance-" + id);
  const form = dialog.querySelector("form");
  const colorRows = new Map();
  const marks = get("marks");
  const drafts = new Map();
  let ready = false;
  let pending = false;
  let generation = 0;

  for (const [key,name] of paintParts) {
    const enabled = input("checkbox","");
    const color = input("color","#24392d",{disabled:true});
    const line = document.createElement("div");
    line.className = "appearance-color";
    const checkLabel = document.createElement("label");
    checkLabel.append(enabled,name);
    color.setAttribute("aria-label","Colore " + name.toLowerCase());
    line.append(checkLabel,color);
    get("colors").append(line);
    colorRows.set(key,{enabled,color});
    enabled.addEventListener("change",()=>{color.disabled=!enabled.checked;});
  }

  function error(text = "") {
    get("error").textContent = text;
    get("error").hidden = !text;
  }

  function sync() {
    entry.disabled = !ready;
    get("apply").disabled = !ready || pending;
    get("cancel").disabled = pending;
    get("controls").disabled = pending;
    get("add-text").disabled = drafts.size >= 12;
    get("import").disabled = drafts.size >= 12;
  }

  function append(mark) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    const legend = document.createElement("legend");
    legend.textContent = mark.art.kind === "text" ? "Scritta " + mark.id : "Logo " + mark.id;
    const grid = document.createElement("div");
    grid.className = "input-grid tube-edit-grid";
    const tube = document.createElement("select");
    for (const [key,name] of paintParts.slice(0,4)) tube.add(new Option(name,key));
    tube.value = mark.tube;
    const color = input("color",mark.color);
    grid.append(field("Tubo",tube),field("Colore decal",color));
    const advanced = document.createElement("details");
    advanced.className = "advanced-controls";
    const summary = document.createElement("summary");
    summary.textContent = "Rotazione e scostamento";
    const advancedGrid = document.createElement("div");
    advancedGrid.className = grid.className;
    advanced.append(summary,advancedGrid);
    const values = new Map();
    for (const [key,text,min,max] of markNumbers) {
      const control = input("number",mark[key],{min,max,step:"any",required:true});
      values.set(key,control);
      const group = key === "rotation_deg" || key === "offset_mm" ? advancedGrid : grid;
      group.append(field(text,control));
    }
    const text = mark.art.kind === "text" ? input("text",mark.art.text,{required:true,maxLength:40}) : null;
    if (text) grid.prepend(field("Testo decal",text));
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Rimuovi decal";
    remove.addEventListener("click",()=>{
      drafts.delete(mark.id);
      row.remove();
      error();
      sync();
      get("add-text").focus();
    });
    row.append(legend,grid,advanced,remove);
    marks.append(row);
    drafts.set(mark.id,()=>({
      id:mark.id,tube:tube.value,color:color.value,
      ...Object.fromEntries([...values].map(([key,control])=>[key,control.valueAsNumber])),
      art:text ? {kind:"text",text:text.value} : mark.art,
    }));
    return text ?? tube;
  }

  function nextMark(art) {
    const id = Array.from({length:12},(_,i)=>"decal-"+(i+1)).find(id=>!drafts.has(id));
    if (!id) return;
    const logo = art.kind === "vector";
    append({id,tube:logo ? "head_tube" : "down_tube",station_pct:50,offset_mm:0,
      size_mm:logo ? 16 : 20,rotation_deg:0,color:"#ffffff",art}).focus();
    sync();
  }

  function open() {
    if (!ready) return;
    const look = current() ?? {};
    get("base-on").checked = Boolean(look.base);
    get("base").value = look.base ?? "#375d49";
    get("base").disabled = !look.base;
    for (const [key,{enabled,color}] of colorRows) {
      const value = look.colors?.[key];
      enabled.checked = Boolean(value);
      color.value = value ?? look.base ?? "#24392d";
      color.disabled = !value;
    }
    marks.replaceChildren();
    drafts.clear();
    for (const mark of look.marks ?? []) append(mark);
    get("mark-controls").open = drafts.size > 0;
    get("tube-colors").open = false;
    error();
    sync();
    dialog.showModal();
    get("base-on").focus();
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  get("base-on").addEventListener("change",()=>{get("base").disabled=!get("base-on").checked;});
  get("add-text").addEventListener("click",()=>nextMark({kind:"text",text:"BikeCraft"}));
  get("import").addEventListener("change",async event=>{
    const file = event.target.files[0];
    event.target.value = "";
    if (!file) return;
    const ticket = generation;
    try {
      if (file.size > 64*1024) throw new Error();
      const polygons = JSON.parse(await file.text()).polygons;
      if (!Array.isArray(polygons) || polygons.length < 1 || polygons.length > 24 ||
          polygons.some(poly=>!Array.isArray(poly) || poly.length < 3 || poly.length > 64 ||
            poly.some(point=>!Array.isArray(point) || point.length !== 2 ||
              point.some(value=>!Number.isFinite(value) || Math.abs(value) > .5)))) throw new Error();
      if (generation === ticket && dialog.open && !pending) { error(); nextMark({kind:"vector",polygons}); }
    } catch {
      if (generation === ticket && dialog.open) error("Apri un logo JSON con poligoni normalizzati. Le coordinate devono essere tra −0,5 e 0,5.");
    }
  });
  form.addEventListener("submit",async event=>{
    event.preventDefault();
    generation++;
    pending = true;
    error();
    sync();
    const colors = Object.fromEntries([...colorRows].filter(([,row])=>row.enabled.checked).map(([key,row])=>[key,row.color.value]));
    await apply({
      ...(get("base-on").checked ? {base:get("base").value} : {}),
      colors, marks:[...drafts.values()].map(read=>read()),
    },close,failure=>{ error(failure.message); get("error").focus(); });
    pending = false;
    sync();
  });
  form.addEventListener("input",event=>{ if (event.target.type !== "file") { generation++; error(); } });
  form.addEventListener("invalid",event=>{
    for (const group of dialog.querySelectorAll("details")) {
      if (group.contains(event.target)) group.open = true;
    }
  },true);
  entry.addEventListener("click",open);
  get("cancel").addEventListener("click",close);
  dialog.addEventListener("cancel",event=>{event.preventDefault(); if (!pending) close();});
  dialog.addEventListener("close",()=>{generation++;});
  return {dialog, setReady(value) { ready = value; sync(); }};
}
