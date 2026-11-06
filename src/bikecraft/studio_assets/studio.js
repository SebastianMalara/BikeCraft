"use strict";

const $ = (selector) => document.querySelector(selector);
const drawing = $("#drawing");
const fields = $("#fields");
const groups = [
  ["Posizione", [["reach", "Reach"], ["stack", "Stack"], ["head_angle", "Angolo sterzo"], ["head_length", "Tubo sterzo"], ["seat_angle", "Angolo sella (corda)"], ["seat_length", "Lunghezza piantone"]]],
  ["Carro e movimento", [["chainstay", "Carro"], ["bb_drop", "BB drop"], ["rear_old", "OLD"], ["rear_tire_width", "Larghezza gomma"], ["bb_width", "Larghezza BB"], ["bb_bore", "Foro BB"], ["bb_od", "Ø esterno BB"], ["chainstay_layout", "Tipo di carro"]]],
  ["Piantone", [["seat_bend_height", "Altezza piega"], ["seat_bend_offset", "Offset piega"], ["seat_od", "Ø esterno"], ["seat_wall", "Parete"]]],
  ["Ruote e forcella", [["front_bsd", "BSD anteriore"], ["rear_bsd", "BSD posteriore"], ["front_tire_height", "Gomma ant. (h)"], ["rear_tire_height", "Gomma post. (h)"], ["fork_length", "Asse-corona"], ["fork_offset", "Offset forcella"]]],
  ["Catalogo tubi", [["top_tube", "Orizzontale"], ["down_tube", "Obliquo"]]],
];
let documentState, token, drag;
let view = "side";
let revision = 0;
let timer;
let busy = false;
const inputs = new Map();
const tubeFields = new Set(["top_tube", "down_tube"]);
const wheelDriven = new Set(["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"]);
const wheelPanel = document.createElement("section");
wheelPanel.className = "group wheel-panel";
wheelPanel.hidden = true;
const wheelInputs = {};
const wheelVisibility = {};
let selectedWheel = "rear";

for (const [position, title] of [["front", "Ruota anteriore"], ["rear", "Ruota posteriore"]]) {
  const select = document.createElement("button");
  select.type = "button";
  select.dataset.selectWheel = position;
  select.textContent = title;
  select.addEventListener("click", () => {
    selectedWheel = position;
    applyWheelView();
  });
  wheelPanel.append(select);
}
for (const position of ["front", "rear"]) {
  const details = document.createElement("div");
  details.dataset.wheelDetails = position;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  wheelInputs[position] = {};
  for (const [key, title] of [
    ["tire_bsd_mm", "BSD gomma"], ["rim_bsd_mm", "BSD cerchio"],
    ["tire_height_mm", "Altezza gomma"], ["tire_width_mm", "Larghezza gomma"],
    ["rim_internal_width_mm", "Canale cerchio"], ["rim_width_mm", "Larghezza cerchio"],
    ["rim_depth_mm", "Altezza profilo cerchio"], ["hub_old_mm", "OLD mozzo"],
    ["hub_diameter_mm", "Diametro mozzo"], ["axle_diameter_mm", "Diametro asse"],
  ]) {
    const label = document.createElement("label");
    label.textContent = title;
    const control = document.createElement("input");
    control.type = "number";
    control.step = "any";
    control.required = true;
    wheelInputs[position][key] = control;
    label.append(control);
    grid.append(label);
  }
  const visibility = document.createElement("label");
  const checkbox = document.createElement("input");
  checkbox.type = "checkbox";
  checkbox.checked = true;
  checkbox.addEventListener("input", applyWheelView);
  wheelVisibility[position] = checkbox;
  visibility.append(checkbox, " Mostra nel disegno");
  details.append(visibility, grid);
  wheelPanel.append(details);
}
const groundInfo = document.createElement("p");
wheelPanel.append(groundInfo);
fields.append(wheelPanel);

function applyWheelView() {
  for (const button of wheelPanel.querySelectorAll("[data-select-wheel]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectWheel === selectedWheel));
  }
  for (const details of wheelPanel.querySelectorAll("[data-wheel-details]")) {
    details.hidden = details.dataset.wheelDetails !== selectedWheel;
  }
  for (const element of drawing.querySelectorAll("[data-wheel]")) {
    const position = element.dataset.wheel.split(".")[1];
    element.setAttribute("visibility", wheelVisibility[position].checked ? "visible" : "hidden");
    element.classList.toggle("selected-wheel", position === selectedWheel);
  }
}

for (const [title, entries] of groups) {
  const section = document.createElement("section");
  section.className = "group";
  const heading = document.createElement("h3");
  heading.textContent = title;
  section.append(heading);
  const grid = document.createElement("div");
  grid.className = "input-grid";
  for (const [key, title] of entries) {
    const label = document.createElement("label");
    const caption = document.createElement("span");
    caption.id = "label-" + key;
    caption.textContent = title;
    let control;
    if (tubeFields.has(key)) {
      label.className = "wide";
      control = document.createElement("select");
    } else if (key === "chainstay_layout") {
      label.className = "wide";
      control = document.createElement("select");
      control.add(new Option("Due foderi tubolari", "tubular"));
      control.add(new Option("Yoke schematico", "legacy_yoke"));
    } else {
      control = document.createElement("input");
      control.type = "number";
      control.step = "any";
      control.required = !["rear_tire_width", "bb_bore"].includes(key);
    }
    control.id = "field-" + key;
    control.setAttribute("aria-labelledby", caption.id);
    inputs.set(key, control);
    label.append(caption, control);
    grid.append(label);
  }
  section.append(grid);
  fields.append(section);
}
fields.disabled = true;

function status(message, error = false) {
  $("#status").textContent = message;
  $("#status").classList.toggle("error", error);
}

function actions(enabled) {
  for (const id of ["save", "build", "export-svg"]) {
    $("#" + id).disabled = !enabled || busy;
  }
}

async function api(path, payload) {
  const options = payload === undefined ? {} : {
    method: "POST",
    headers: {"Content-Type": "application/json", "X-BikeCraft-Token": token},
    body: JSON.stringify(payload),
  };
  const response = await fetch(path, options);
  const result = await response.json();
  if (!response.ok) throw new Error(result.error);
  return result;
}

function render(result, resetInputs) {
  documentState = result.document;
  const spec = result.effective_geometry;
  const wheels = documentState.wheels;
  wheelPanel.hidden = !wheels;
  if (resetInputs) {
    for (const [key, input] of inputs) input.value = tubeFields.has(key) ? spec[key].code : spec[key] ?? "";
    for (const [position, controls] of Object.entries(wheelInputs)) {
      wheelVisibility[position].checked = true;
      for (const [key, input] of Object.entries(controls)) input.value = wheels?.[position][key] ?? "";
    }
  }
  for (const [position, controls] of Object.entries(wheelInputs)) {
    for (const input of Object.values(controls)) input.disabled = !wheels;
    if (wheels) wheelPanel.querySelector(`[data-select-wheel="${position}"]`).title =
      wheels[position].tire_label + (wheels[position].tire_basis === "measured" ? " · misurata" : " · studio");
  }
  for (const key of wheelDriven) {
    inputs.get(key).disabled = Boolean(wheels);
    if (wheels) inputs.get(key).value = spec[key];
  }
  groundInfo.textContent = result.ground ? `Altezza BB a terra ${result.ground.bb_height_mm.toFixed(1)} mm` : "";
  drawing.innerHTML = result.svg; // Produced by the local SVG renderer, which escapes document text.
  applyWheelView();
  $("#project-name").textContent = spec.name;
  $("#wheelbase").textContent = result.metrics.wheelbase.toFixed(1) + " mm";
  $("#drop").textContent = spec.bb_drop + " mm";
  $("#stay").textContent = spec.chainstay + " mm";
  $("#caption").textContent = view === "side"
    ? "Trascina i punti verdi per spostare sterzo o asse posteriore."
    : "Proiezione del carro. L’inviluppo nominale della gomma serve a orientare il progetto.";
  actions(true);
}

function edits() {
  if (!$("#geometry").checkValidity()) throw new Error("Completa le quote richieste.");
  const changes = {};
  for (const [key, input] of inputs) {
    if (input.disabled) continue;
    if (tubeFields.has(key)) {
      const current = (documentState.frame ?? documentState).geometry[key];
      changes[key] = input.value === current.code ? current : {code: input.value, trim_start: 0, reverse: false};
    } else {
      changes[key] = input.type === "number" ? (input.value === "" ? null : input.valueAsNumber) : input.value;
    }
  }
  return changes;
}

async function update(ticket, imported) {
  try {
    const result = await api("/api/preview", {
      document: imported ?? documentState,
      changes: imported ? {} : edits(),
      wheel_changes: imported || !documentState.wheels ? {} : Object.fromEntries(
        Object.entries(wheelInputs).map(([position, controls]) => [
          position, Object.fromEntries(Object.entries(controls).map(([key, input]) => [key, input.valueAsNumber])),
        ]),
      ),
      view,
    });
    if (ticket !== revision) return;
    render(result, Boolean(imported));
    status("Progetto aggiornato.");
  } catch (error) {
    if (ticket !== revision) return;
    actions(Boolean(imported));
    status(error.message, true);
  }
}

function scheduleUpdate(changed) {
  clearTimeout(timer);
  const ticket = ++revision;
  actions(false);
  if (changed) $("#downloads").hidden = true;
  timer = setTimeout(() => update(ticket), 100);
}

$("#geometry").addEventListener("submit", (event) => event.preventDefault());
fields.addEventListener("input", event => {
  if (event.target.type !== "checkbox") scheduleUpdate(true);
});
drawing.addEventListener("click", event => {
  const wheel = event.target.closest("[data-wheel]");
  if (!wheel) return;
  selectedWheel = wheel.dataset.wheel.split(".")[1];
  applyWheelView();
});
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => {
    if (!documentState || busy || drag) return;
    view = button.dataset.view;
    for (const tab of document.querySelectorAll("[data-view]")) {
      tab.setAttribute("aria-pressed", String(tab === button));
    }
    scheduleUpdate(false);
  });
}

$("#open").addEventListener("click", () => $("#file").click());
$("#file").addEventListener("change", async (event) => {
  const file = event.target.files[0];
  if (!file || !documentState || busy) return;
  try {
    if (file.size > 512_000) throw new Error("Il file supera 512 kB.");
    const imported = JSON.parse(await file.text());
    if (!imported || typeof imported !== "object" || Array.isArray(imported)) {
      throw new Error("Il progetto deve essere un oggetto JSON.");
    }
    clearTimeout(timer);
    $("#downloads").hidden = true;
    await update(++revision, imported);
  } catch (error) {
    status(error.message, true);
  } finally {
    event.target.value = "";
  }
});

function download(contents, type, filename) {
  const href = URL.createObjectURL(new Blob([contents], {type}));
  const link = document.createElement("a");
  link.href = href;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}

$("#save").addEventListener("click", () => {
  download(JSON.stringify(documentState, null, 2) + "\n", "application/json", "bikecraft.json");
});
$("#export-svg").addEventListener("click", () => {
  download(drawing.querySelector("svg").outerHTML, "image/svg+xml", "bikecraft-" + view + ".svg");
});
$("#build").addEventListener("click", async () => {
  busy = true;
  fields.disabled = true;
  $("#open").disabled = true;
  actions(false);
  $("#downloads").hidden = true;
  status("SolidCraft sta generando il modello…");
  try {
    const result = await api("/api/build", {document: documentState});
    $("#native").href = result.download.native;
    $("#step").href = result.download.step;
    $("#downloads").hidden = false;
    status(result.body_count + " solidi verificati. Cartella: " + result.directory);
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    fields.disabled = false;
    $("#open").disabled = false;
    actions(true);
  }
});

function position(event) {
  return new DOMPoint(event.clientX, event.clientY).matrixTransform(drag.transform);
}

drawing.addEventListener("pointerdown", (event) => {
  const handle = event.target.closest("[data-drag]");
  if (!handle || busy || $("#build").disabled || event.button !== 0) return;
  event.preventDefault();
  drag = {id: event.pointerId, handle, transform: handle.ownerSVGElement.getScreenCTM().inverse(),
          x: handle.getAttribute("cx"), y: handle.getAttribute("cy")};
  drawing.setPointerCapture(event.pointerId);
});
drawing.addEventListener("pointermove", (event) => {
  if (drag?.id !== event.pointerId) return;
  const {x, y} = position(event);
  drag.handle.setAttribute("cx", x);
  drag.handle.setAttribute("cy", y);
});
function restoreHandle() {
  drag.handle.setAttribute("cx", drag.x);
  drag.handle.setAttribute("cy", drag.y);
  drag = undefined;
}
drawing.addEventListener("pointerup", (event) => {
  if (drag?.id !== event.pointerId) return;
  const {x, y} = position(event);
  const handle = drag.handle.dataset.drag;
  restoreHandle();
  const change = handle === "head"
    ? {reach: x, stack: -y}
    : {chainstay: Math.hypot(x, y), bb_drop: -y};
  if (handle === "rear" && x >= 0) return;
  for (const [key, value] of Object.entries(change)) inputs.get(key).value = value.toFixed(1);
  scheduleUpdate(true);
});
drawing.addEventListener("lostpointercapture", (event) => {
  if (drag?.id === event.pointerId) restoreHandle();
});

api("/api/project").then((result) => {
  token = result.token;
  for (const field of tubeFields) {
    for (const tube of result.tubes) {
      inputs.get(field).add(new Option(tube.code + " · " + tube.family + " · Ø" + tube.od, tube.code));
    }
  }
  render(result, true);
  fields.disabled = false;
  status("Quote di studio. Verifica gli ingombri con i componenti reali.");
}).catch((error) => status(error.message, true));
