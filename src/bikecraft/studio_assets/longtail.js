import {bindMessage, number, text} from "./i18n.js";

// Longtail (rear cargo) study. It works on its own frame document and deck envelope, never on the open
// project: opening, editing, calculating, saving or reopening the study leaves the project unchanged.
// The result is the core's project.longtail geometry (native or WASM); no CAD or structural check.
export const LONGTAIL_STUDY_VERSION = 1;
export const GEOMETRY_FIELDS = [
  ["reach", 300, 650], ["stack", 450, 800], ["head_angle", 60, 75], ["chainstay", 400, 699],
  ["bb_drop", -100, 150], ["fork_length", 300, 600], ["fork_offset", 0, 99],
];
export const WHEEL_SIZES = [406, 451, 507, 559, 584, 622];
export const TIRE_FIELDS = [["front_tire_height", 20, 80], ["rear_tire_height", 20, 80]];
export const DECK_FIELDS = [
  ["deck_front_from_axle_mm", -300, 900], ["deck_length_mm", 200, 1500], ["deck_width_mm", 80, 700],
  ["deck_thickness_mm", 5, 100], ["deck_top_from_axle_mm", 50, 700], ["min_tire_clearance_mm", 0, 200],
];
const LOAD_FIELDS = [["load_height_mm", 0, 1500], ["load_width_mm", 50, 700]];
const NS = "http://www.w3.org/2000/svg";

/** A saved study: its own frame document plus the deck envelope. */
export function studyDocument(frame, configuration) {
  return {longtail_study_version: LONGTAIL_STUDY_VERSION, document: frame, configuration};
}

/** Shape check before the core validates values; throws on anything that is not a longtail study. */
export function readStudy(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)
      || value.longtail_study_version !== LONGTAIL_STUDY_VERSION
      || Object.keys(value).some(key => !["longtail_study_version", "document", "configuration"].includes(key))
      || !value.document || typeof value.document !== "object" || value.document.assembly_version !== undefined
      || !value.configuration || typeof value.configuration !== "object") {
    throw new Error("invalid");
  }
  return value;
}

function draw(svg, result) {
  const {bounds_mm: bounds, polylines} = result.drawing;
  const margin = 60;
  const minX = bounds.min_x_mm - margin, maxX = bounds.max_x_mm + margin;
  const maxZ = bounds.max_z_mm + margin, minZ = Math.min(0, bounds.min_z_mm) - 190;
  svg.setAttribute("viewBox", `${minX} ${-maxZ} ${maxX - minX} ${maxZ - minZ}`);
  const shapes = [];
  const add = (tag, attributes, label) => {
    const node = document.createElementNS(NS, tag);
    for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
    if (label) node.textContent = label;
    shapes.push(node);
    return node;
  };
  add("line", {x1: minX, y1: 0, x2: maxX, y2: 0, class: "longtail-ground"});
  for (const line of polylines) {
    if (line.points.length < 2) continue;
    add(line.closed ? "polygon" : "polyline", {
      points: line.points.map(([x, z]) => `${x},${-z}`).join(" "),
      class: `longtail-${line.role}${line.name === "load_envelope" ? " longtail-load" : ""}`,
      "data-name": line.name,
    });
  }
  // Dimensions: wheelbase on the ground, deck top above the rear axle, rear overhang.
  const front = result.wheels.front.ground.x_mm, rear = result.wheels.rear.ground.x_mm;
  const deckTop = result.deck.ground.top_at_axle_mm;
  const y = 60;
  add("line", {x1: rear, y1: y, x2: front, y2: y, class: "longtail-dimension"});
  add("text", {x: (rear + front) / 2, y: y + 34, class: "longtail-label", "text-anchor": "middle"},
    text("longtail.dimension.wheelbase", {value: number(result.ground.wheelbase_mm, 1)}));
  add("line", {x1: rear - 30, y1: 0, x2: rear - 30, y2: -deckTop, class: "longtail-dimension"});
  add("text", {x: rear - 30, y: -deckTop - 50, class: "longtail-label", "text-anchor": "middle"},
    text("longtail.dimension.deck", {value: number(deckTop, 1)}));
  const tail = rear - result.deck.ground.rear_overhang_mm;
  add("line", {x1: tail, y1: y + 60, x2: rear, y2: y + 60, class: "longtail-dimension"});
  add("text", {x: (tail + rear) / 2, y: y + 94, class: "longtail-label", "text-anchor": "middle"},
    text("longtail.dimension.overhang", {value: number(result.deck.ground.rear_overhang_mm, 1)}));
  svg.replaceChildren(...shapes);
}

export function bindLongtail({entry, dialog, request, geometry, currentDocument, download, preset}) {
  const get = id => dialog.querySelector("#longtail-" + id);
  const form = get("form");
  const inputs = new Map();
  function field(container, [key, min, max], prefix) {
    const label = document.createElement("label");
    const caption = document.createElement("span");
    bindMessage(caption, prefix + key);
    const input = Object.assign(document.createElement("input"), {type: "number", step: "any", min, max, required: true});
    input.id = "longtail-field-" + key;
    input.dataset.key = key;
    label.append(caption, input);
    container.append(label);
    inputs.set(key, input);
  }
  for (const item of GEOMETRY_FIELDS) field(get("geometry"), item, "longtail.field.");
  for (const position of ["front", "rear"]) {
    const label = document.createElement("label");
    const caption = document.createElement("span");
    bindMessage(caption, "longtail.field." + position + "_bsd");
    const select = document.createElement("select");
    select.id = "longtail-field-" + position + "_bsd";
    select.dataset.key = position + "_bsd";
    for (const size of WHEEL_SIZES) select.add(new Option(text("longtail.bsd." + size), String(size)));
    label.append(caption, select);
    get("wheels").append(label);
    inputs.set(position + "_bsd", select);
  }
  for (const item of TIRE_FIELDS) field(get("wheels"), item, "longtail.field.");
  for (const item of DECK_FIELDS) field(get(["deck_thickness_mm","min_tire_clearance_mm"].includes(item[0])?"deck-advanced":"deck"), item, "longtail.field.");
  for (const item of LOAD_FIELDS) {
    field(get("load"), item, "longtail.field.");
    inputs.get(item[0]).required = false;
  }

  let ready = false, pending = false, ticket = 0, frame, result, stale = true, source = "preset";

  function sync() {
    entry.disabled = !ready;
    for (const control of form.querySelectorAll("input, select, button")) {
      if (control.id !== "longtail-close") control.disabled = !ready || (pending && !control.matches("input[type=number], select"));
    }
    get("save").disabled = !ready || pending || !result || stale;
    get("export-svg").disabled = !ready || pending || !result || stale;
  }
  function error(key = "", values) {
    if (key) bindMessage(get("error"), key, values); else get("error").textContent = "";
    get("error").hidden = !key;
  }
  function fill(document, configuration) {
    const geometryValues = document.geometry;
    for (const [key, input] of inputs) {
      const value = key.startsWith("deck_") || key.startsWith("load_") || key === "min_tire_clearance_mm"
        ? configuration[key] : geometryValues[key];
      if (input.tagName === "SELECT" && value !== undefined && ![...input.options].some(option => option.value === String(value))) {
        input.add(new Option(text("longtail.bsd.other", {value: number(value, 0)}), String(value)));
      }
      input.value = value ?? "";
    }
  }
  function readConfiguration() {
    const configuration = {};
    for (const [key] of [...DECK_FIELDS, ...LOAD_FIELDS]) {
      const input = inputs.get(key);
      if (input.value !== "") configuration[key] = input.valueAsNumber;
    }
    return configuration;
  }
  function geometryChanges() {
    const changes = {};
    for (const [key] of [...GEOMETRY_FIELDS, ...TIRE_FIELDS]) {
      const value = inputs.get(key).valueAsNumber;
      if (value !== frame.geometry[key]) changes[key] = value;
    }
    for (const key of ["front_bsd", "rear_bsd"]) {
      const value = Number(inputs.get(key).value);
      if (value !== frame.geometry[key]) changes[key] = value;
    }
    // Keep the rear tire section matching its declared height, as the fixture does.
    if (changes.rear_tire_height !== undefined) changes.rear_tire_width = changes.rear_tire_height;
    return changes;
  }
  function present(solved) {
    result = solved;
    stale = false;
    get("result").hidden = false;
    draw(get("plot"), solved);
    const metrics = [
      ["wheelbase", solved.ground.wheelbase_mm], ["length", solved.ground.overall_length_envelope_mm],
      ["deckTop", solved.deck.ground.top_at_axle_mm], ["overhang", solved.deck.ground.rear_overhang_mm],
      ["bb", solved.ground.bb_height_mm], ["trail", solved.ground.trail_mm],
    ];
    for (const [key, value] of metrics) get("metric-" + key).textContent = number(value, 1) + " mm";
    get("metric-pitch").textContent = number(solved.ground.pitch_deg, 2) + "°";
    const state = solved.checks.state;
    const clearance = solved.checks.tire_deck_clearance_mm;
    get("metric-clearance").textContent = clearance === null ? text("longtail.state.not_overlapping")
      : number(clearance, 1) + " mm · " + text("longtail.state." + state);
    get("metric-clearance").dataset.state = state;
    get("wheels-summary").textContent = text("longtail.wheelsSummary", {
      front: number(solved.wheels.front.bsd_mm, 0), rear: number(solved.wheels.rear.bsd_mm, 0)});
    bindMessage(get("freshness"), "longtail.fresh");
    get("conflict").hidden = state !== "overlap";
    sync();
  }
  function explain(failure) {
    const path = failure.details?.[0]?.path ?? "";
    const message = failure.details?.[0]?.message ?? failure.message ?? "";
    const key = path.split("/").pop();
    if (/long-john|bakfiets/i.test(message)) return ["longtail.error.longJohn"];
    if (/behind the rear axle/i.test(message)) return ["longtail.error.deckBehind", undefined, "deck_length_mm"];
    if (inputs.has(key)) return ["longtail.error.field", {label: text("longtail.field." + key)}, key];
    if (failure.stage === "geometry") return ["longtail.error.geometry"];
    return ["longtail.error.core", {message}];
  }
  let refreshTimer;
  async function calculate({focusResult = false, background = false} = {}) {
    clearTimeout(refreshTimer);
    if (!form.reportValidity()) return;
    const mine = ++ticket;
    pending = true; error(); sync();
    try {
      const changes = geometryChanges();
      const configuration = readConfiguration();
      let candidate = frame;
      if (Object.keys(changes).length) {
        try {
          candidate = (await geometry({document: frame, changes})).document;
        } catch (failure) {
          throw Object.assign(failure, {stage: "geometry"});
        }
      }
      if (mine !== ticket || !dialog.open) return;
      const solved = await request({document: candidate, configuration});
      if (mine !== ticket || !dialog.open) return;
      frame = candidate;
      present(solved);
      if (focusResult) get("result-heading").focus();
    } catch (failure) {
      if (mine !== ticket || !dialog.open) return;
      const [key, values, focus] = explain(failure);
      error(key, values);
      bindMessage(get("freshness"), result ? "longtail.lastValid" : "");
      // Re-enable fields before moving focus to the rejected control.
      pending = false; sync();
      if (background) return;
      if (focus) {
        const input = inputs.get(focus);
        const group = input?.closest("details");
        if (group) group.open = true;
        input?.focus();
      } else get("error").focus();
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  }
  function start(kind) {
    ticket++;
    source = kind;
    const base = kind === "project" ? currentDocument() : preset().document;
    frame = structuredClone(base.assembly_version !== undefined ? base.frame : base);
    const configuration = preset().configuration;
    fill(frame, configuration);
    result = undefined; stale = true;
    get("result").hidden = true;
    bindMessage(get("source"), kind === "project" ? "longtail.source.project" : "longtail.source.preset",
      {name: frame.geometry.name});
    calculate();
  }

  form.addEventListener("submit", event => { event.preventDefault(); calculate({focusResult: true}); });
  form.addEventListener("input", event => {
    if (event.target === get("file")) return;
    ++ticket;pending=false;clearTimeout(refreshTimer);
    stale = true; error();
    if (form.checkValidity()) refreshTimer=setTimeout(()=>{
      if(dialog.open)calculate({background:true});
    },180);
    if (result) bindMessage(get("freshness"), "longtail.stale");
    sync();
  });
  form.addEventListener("invalid", event => {
    const group = event.target.closest("details");
    if (group) group.open = true;
  }, true);
  get("use-preset").addEventListener("click", () => start("preset"));
  get("use-project").addEventListener("click", () => start("project"));
  entry.addEventListener("click", () => {
    if (!ready) return;
    error();
    for (const group of dialog.querySelectorAll("details")) group.open = false;
    dialog.showModal();
    get("title").focus();
    if (!frame) start("preset");
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    ticket++; pending = false; sync();
    if (document.activeElement === document.body || dialog.contains(document.activeElement)) entry.focus();
  });
  get("save").addEventListener("click", () => {
    if (!result || stale) return;
    const study = studyDocument(frame, readConfiguration());
    download(JSON.stringify(study, null, 2) + "\n", "application/json", "bikecraft-longtail-study.json");
    bindMessage(get("status"), "longtail.saved");
  });
  get("export-svg").addEventListener("click", () => {
    if (!result || stale) return;
    const svg = get("plot").cloneNode(true);
    svg.setAttribute("xmlns", NS);
    download(new XMLSerializer().serializeToString(svg) + "\n", "image/svg+xml", "bikecraft-longtail.svg");
  });
  get("file").addEventListener("change", async event => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file || pending) return;
    const mine = ++ticket;
    pending = true; error(); sync();
    try {
      if (file.size > 512_000) throw new Error("size");
      const study = readStudy(JSON.parse(await file.text()));
      const solved = await request({document: study.document, configuration: study.configuration});
      if (mine !== ticket || !dialog.open) return;
      frame = study.document; source = "file";
      fill(frame, study.configuration);
      bindMessage(get("source"), "longtail.source.file", {name: frame.geometry.name});
      present(solved);
      bindMessage(get("status"), "longtail.opened");
    } catch {
      if (mine === ticket && dialog.open) { error("longtail.error.file"); get("error").focus(); }
    } finally {
      if (mine === ticket) { pending = false; sync(); }
    }
  });
  return {
    setReady(value) { ready = value; sync(); },
    // The study keeps its own frame; a project change never edits it.
    state: () => ({frame, result, source, stale}),
  };
}
