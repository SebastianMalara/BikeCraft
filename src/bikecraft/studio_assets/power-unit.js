import {bindMessage, localizedOption, number, text} from "./i18n.js";

const ns = "http://www.w3.org/2000/svg";
const dimensions = [
  ["housing_length_mm", "special.power-unit.housing_length_mm", 60, 500],
  ["housing_width_mm", "special.power-unit.housing_width_mm", 40, 250],
  ["housing_height_mm", "special.power-unit.housing_height_mm", 50, 320],
  ["housing_center_x_mm", "special.power-unit.housing_center_x_mm", -150, 150],
  ["housing_center_z_mm", "special.power-unit.housing_center_z_mm", -150, 150],
  ["output_x_mm", "special.power-unit.output_x_mm", -180, 180],
  ["output_z_mm", "special.power-unit.output_z_mm", -180, 180],
  ["output_chainline_mm", "special.power-unit.output_chainline_mm", 15, 120],
];
const battery = [
  ["battery_length_mm", "special.power-unit.battery_length_mm", 80, 650],
  ["battery_width_mm", "special.power-unit.battery_width_mm", 25, 200],
  ["battery_height_mm", "special.power-unit.battery_height_mm", 25, 250],
  ["battery_station_pct", "special.power-unit.battery_station_pct", 0, 100],
  ["battery_gap_mm", "special.power-unit.battery_gap_mm", 0, 120],
];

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

export function bindPowerUnit({entry, dialog, currentDocument, request, download, validateStudy, batteryPresets, housingPresets}) {
  const get = id => dialog.querySelector("#power-unit-" + id);
  const form = dialog.querySelector("form");
  const presetSelect = get("preset");
  const presets = new Map();
  const housingSelect = get("housing-preset"), housingChoices = new Map();
  const presetKey = ({id, revision}) => JSON.stringify([id, revision]);
  const fields = new Map([...form.querySelectorAll("[data-power-field]")].map(input=>[input.dataset.powerField,input]));
  for (const [group,items] of [["housing",dimensions],["battery",battery]]) {
    for (const [key,text,min,max] of items) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      Object.assign(input,{type:"number",step:"any",min,max,required:true,disabled:true});
      const caption = document.createElement("span");
      bindMessage(caption, text);
      label.append(caption,input);
      get(group).append(label);
      fields.set(key,input);
    }
  }
  let ready = false;
  let pending = false;
  let ticket = 0;
  let snapshot, projectAtOpen;
  let portable = false;
  let configuration, batteryPreset, housingPreset;
  let stale = true;
  let placementAvailable = false;

  function sync() {
    entry.disabled = !ready;
    get("calculate").disabled = !ready || pending;
    get("export").disabled = !configuration || pending || stale;
    get("study-save").disabled = get("export").disabled;
    const placementStale = stale || projectAtOpen !== currentDocument();
    get("placement-content").hidden = placementStale || !placementAvailable;
    bindMessage(get("placement-state"), placementStale ? "special.stale"
      : placementAvailable ? "" : "power.placement.unavailable");

    presetSelect.disabled = pending || !presets.size;
    housingSelect.disabled = pending || !housingChoices.size;
    get("housing-preset-apply").disabled = !configuration || stale || pending || !housingChoices.has(housingSelect.value);
    get("preset-apply").disabled = !configuration || stale || pending || !presets.has(presetSelect.value)
      || configuration.battery_mount === "none";
    bindMessage(get("status"), pending ? "special.power.pending" : !ready ? "special.waiting" : "");
  }

  function show(result) {
    draw(get("plot"),result);
    get("result").hidden = false;
    bindMessage(get("freshness"), "");
    bindMessage(get("mounting"), "special.power." + result.mounting.status);
    bindMessage(get("source"), result.configuration.source ? "special.power.source" : "special.power.generic", () => ({source:result.configuration.source}));
    bindMessage(get("offset"), "special.numberMm", () => ({value:number(result.output_to_rear_center_distance_mm, 2)}));
    const links = result.frame_connectivity?.links ?? [];
    placementAvailable = links.some(link => link.basis === "crank_referenced_pose");
    const battery = links.find(link => link.member === "battery" && link.basis === "nominal_surface_offset");
    bindMessage(get("placement-battery"), battery ? "power.placement.surface" : "power.none", battery ? () => ({
      support: text(battery.host === "rear_rack" ? "power.placement.rack"
        : battery.member_face === "positive_local_z" ? "power.outer" : "power.inner"),
      station: number(battery.station_pct, 2),
      gap: number(battery.gap_mm, 2),
    }) : undefined);

    const mounts = get("mounts");
    mounts.replaceChildren();
    get("mount-details").hidden = !result.mounting.pairs.length;
    for (const pair of result.mounting.pairs) {
      const term = document.createElement("dt"), value = document.createElement("dd");
      bindMessage(term, "special.power.point", () => ({index:number(pair.index, 0)}));
      bindMessage(value, "special.power.pointOffsets", () => ({radial:number(pair.radial_offset_mm, 2), axial:number(pair.axial_offset_mm, 2)}));
      mounts.append(term,value);
    }
    const rows = get("clearances");
    rows.replaceChildren();
    for (const [part,checks] of Object.entries(result.clearance)) {
      for (const [target,row] of Object.entries(checks)) {
        const term = document.createElement("dt"), value = document.createElement("dd");
        bindMessage(term, "special.pair", () => ({first:text("special.power."+part), second:text("special.power."+target)}));
        bindMessage(value, "special.power.bounds", () => ({state:text("special.power."+row.status), lower:number(row.lower_mm, 2), upper:number(row.upper_mm, 2)}));
        rows.append(term,value);
      }
    }
  }

  function formConfiguration() {
    return {...configuration,...Object.fromEntries([...fields].map(([key,input])=>
      [key,input.type === "number" ? input.valueAsNumber : input.value]))};
  }

  function present(result, populate) {
    configuration = result.configuration;
    if (populate) for (const [key,input] of fields) { input.value = configuration[key]; input.disabled = false; }
    if (batteryPreset && (configuration.battery_mount === "none" ||
      Object.entries(batteryPreset.parameters).some(([key,value]) => configuration[key] !== value))) {
      batteryPreset = undefined;
    }
    if (housingPreset && Object.entries(housingPreset.parameters).some(([key,value]) => configuration[key] !== value)) housingPreset = undefined;
    bindMessage(get("housing-preset-status"), housingPreset ? "power.batteryPreset.bound" : "", () => ({
      name:housingPreset.name, revision:number(housingPreset.revision, 0),
    }));
    bindMessage(get("preset-status"), batteryPreset ? "power.batteryPreset.bound" : "", () => ({
      name:batteryPreset.name, revision:number(batteryPreset.revision, 0),
    }));
    stale = false;
    show(result);
  }

  function studyError(error) {
    bindMessage(get("error"), error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError"
      ? "tandem.study.unavailable" : "power.study.invalid");
  }

  async function calculate(options, populate = false, clearBatteryPreset = false) {
    const mine = ++ticket;
    pending = true;
    bindMessage(get("error"), "");
    sync();
    try {
      const result = await request({document:snapshot,...(options ? {configuration:options} : {})});
      if (mine !== ticket || !dialog.open) return;
      if (clearBatteryPreset) batteryPreset = housingPreset = undefined;
      present(result, populate);
      if (populate && [dialog,document.body,get("calculate")].includes(document.activeElement)) fields.get("kind").focus();
    } catch (error) {
      if (mine === ticket && dialog.open) {
        bindMessage(get("error"), error.message.includes("requires a configured rear rack") ? "special.power.rackError" : "special.failure");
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
    if (event.target.type === "file" || event.target === presetSelect || event.target === housingSelect) return;
    stale = true;
    bindMessage(get("error"), "");
    if (!get("result").hidden) bindMessage(get("freshness"), "special.stale");
    ticket++;
    pending = false;
    sync();
  });
  form.addEventListener("change",event=>{
    if (dialog.open && configuration && event.target.matches("[data-power-field]") && form.checkValidity()) {
      calculate(formConfiguration());
    }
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
      if (current === ticket && dialog.open) await calculate(parsed,true,true);
    } catch {
      if (current === ticket && dialog.open) bindMessage(get("error"), "special.power.importError");
    }
  });
  get("study-file").addEventListener("change", async event => {
    const file = event.target.files[0];
    event.target.value = "";
    if (!file || pending) return;
    const mine = ++ticket, main = currentDocument();
    const active = () => mine === ticket && dialog.open && main === currentDocument();
    pending = true;
    bindMessage(get("error"), "");
    sync();
    try {
      if (file.size > 512_000) throw new Error("Study file too large");
      const payload = JSON.parse(await file.text());
      if (!active()) return;
      const {study} = await validateStudy({study:payload});
      if (!active()) return;
      const result = await request({document:study.document, configuration:study.configuration});
      if (!active()) return;
      snapshot = study.document;
      projectAtOpen = main;
      portable = true;
      batteryPreset = study.battery_preset;
      housingPreset = study.housing_preset;
      const frame = snapshot.frame ?? snapshot;
      bindMessage(get("study-source"), "power.study.loaded", {name:frame.geometry.name});
      present(result, true);
    } catch (error) {
      if (active()) studyError(error);
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  });
  get("study-save").addEventListener("click", async () => {
    if (!configuration || pending || stale || projectAtOpen !== currentDocument()) return;
    const mine = ++ticket, main = projectAtOpen;
    const active = () => mine === ticket && dialog.open && main === currentDocument();
    pending = true;
    bindMessage(get("error"), "");
    sync();
    try {
      const {study} = await validateStudy({document:snapshot, configuration, battery_preset:batteryPreset, housing_preset:housingPreset});
      if (active()) download(JSON.stringify(study,null,2)+"\n","application/json","bikecraft-power-unit-study.json");
    } catch (error) {
      if (active()) studyError(error);
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  });
  get("housing-presets").addEventListener("toggle", async () => {
    if (!dialog.open || !get("housing-presets").open) return;
    try {
      const available = await housingPresets();
      if (!dialog.open || !get("housing-presets").open) return;
      const preferred = housingPreset ? presetKey(housingPreset) : housingSelect.value;
      housingChoices.clear();
      for (const preset of available) housingChoices.set(presetKey(preset), preset);
      housingSelect.replaceChildren(...available.map(preset => localizedOption("library.itemRevision", presetKey(preset), () => ({
        name:preset.id === "generic-power-housing" && preset.revision === 1 ? text("library.builtin.powerHousing") : preset.name,
        revision:number(preset.revision, 0),
      }))));
      if (housingChoices.has(preferred)) housingSelect.value = preferred;
      sync();
    } catch (error) {
      if (dialog.open && get("housing-presets").open) studyError(error);
    }
  });
  housingSelect.addEventListener("change", sync);
  get("housing-preset-apply").addEventListener("click", async () => {
    const preset = housingChoices.get(housingSelect.value);
    if (!preset || pending || stale || !configuration) return;
    const mine = ++ticket, main = currentDocument();
    const active = () => mine === ticket && dialog.open && main === currentDocument();
    pending = true;
    bindMessage(get("error"), "");
    sync();
    try {
      const {study} = await validateStudy({study:{study_document_version:1, kind:"power_unit", document:snapshot,
        configuration, battery_preset:batteryPreset, housing_preset:housingPreset}, housing_preset:preset});
      if (!active()) return;
      const result = await request({document:study.document, configuration:study.configuration});
      if (!active()) return;
      batteryPreset = study.battery_preset;
      housingPreset = study.housing_preset;
      present(result, true);
    } catch {
      if (active()) bindMessage(get("error"), "power.batteryPreset.invalid");
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  });
  get("presets").addEventListener("toggle", async () => {
    if (!dialog.open || !get("presets").open) return;
    try {
      const available = await batteryPresets();
      if (!dialog.open || !get("presets").open) return;
      const preferred = batteryPreset ? presetKey(batteryPreset) : presetSelect.value;
      presets.clear();
      for (const preset of available) presets.set(presetKey(preset), preset);
      presetSelect.replaceChildren(...available.map(preset => localizedOption("library.itemRevision", presetKey(preset), () => ({
        name:preset.id === "generic-battery" && preset.revision === 1 ? text("library.builtin.battery") : preset.name,
        revision:number(preset.revision, 0),
      }))));
      if (presets.has(preferred)) presetSelect.value = preferred;
      sync();
    } catch (error) {
      if (dialog.open && get("presets").open) studyError(error);
    }
  });
  presetSelect.addEventListener("change", sync);
  get("preset-apply").addEventListener("click", async () => {
    const preset = presets.get(presetSelect.value);
    if (!preset || pending || stale || !configuration || configuration.battery_mount === "none") return;
    const mine = ++ticket, main = currentDocument();
    const active = () => mine === ticket && dialog.open && main === currentDocument();
    pending = true;
    bindMessage(get("error"), "");
    sync();
    try {
      const {study} = await validateStudy({study:{
        study_document_version:1, kind:"power_unit", document:snapshot,
        configuration, battery_preset:batteryPreset, housing_preset:housingPreset,
      }, preset});
      if (!active()) return;
      const result = await request({document:study.document, configuration:study.configuration});
      if (!active()) return;
      batteryPreset = study.battery_preset;
      housingPreset = study.housing_preset;
      present(result, true);
    } catch {
      if (active()) bindMessage(get("error"), "power.batteryPreset.invalid");
    } finally {
      if (mine === ticket) {
        pending = false;
        sync();
        if (active() && document.activeElement === document.body) get("preset-apply").focus();
      }
    }
  });
  entry.addEventListener("click",()=>{
    if (!ready) return;
    ticket++;
    pending = false;
    const main = currentDocument();
    if (portable || snapshot !== main) {
      configuration = batteryPreset = housingPreset = undefined;
      for (const input of fields.values()) input.disabled = true;
    }
    snapshot = projectAtOpen = main;
    portable = false;
    bindMessage(get("study-source"), "power.study.current");
    bindMessage(get("preset-status"), "");
    stale = true;
    get("result").hidden = true;
    bindMessage(get("error"), "");
    for (const group of dialog.querySelectorAll("details")) group.open = false;
    dialog.showModal();
    sync();
    (configuration ? fields.get("kind") : get("calculate")).focus();
    if (!configuration || form.checkValidity()) calculate(configuration ? formConfiguration() : undefined,!configuration);
  });
  get("close").addEventListener("click",()=>dialog.close());
  dialog.addEventListener("close",()=>{
    if (dialog.open) return;
    ticket++;
    pending = false;
    if (document.activeElement === document.body || dialog.contains(document.activeElement)) entry.focus();
  });
  get("export").addEventListener("click",()=>download(JSON.stringify(configuration,null,2)+"\n","application/json","studio-gruppo-motore.json"));
  return {setReady(value) { ready = value; sync(); }};
}
