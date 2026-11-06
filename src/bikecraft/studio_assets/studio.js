"use strict";

const $ = (selector) => document.querySelector(selector);
const drawing = $("#drawing");
const fields = $("#fields");
const nameInput = $("#field-name");
const newDialog = $("#new-project");
const newForm = $("#new-project-form");
const newName = $("#new-name");
const newPreset = $("#new-preset");
const presetCopy = {
  blank: ["Personalizzato", "Una base neutra da adattare al tuo telaio."],
  road: ["Strada", "Geometria indicativa per un telaio da strada con forcella rigida."],
  gravel: ["Gravel", "Geometria indicativa per pneumatici più larghi."],
  rigid_mtb: ["MTB rigida", "Geometria indicativa da mountain bike con forcella rigida."],
};
const groups = [
  ["Posizione", [["reach", "Reach"], ["stack", "Stack"], ["effective_top_tube", "Orizzontale effettivo"], ["head_angle", "Angolo sterzo"], ["head_length", "Tubo sterzo"], ["seat_angle", "Angolo sella (corda)"], ["seat_length", "Lunghezza piantone"]]],
  ["Carro e movimento", [["chainstay", "Carro"], ["bb_drop", "BB drop"], ["rear_old", "OLD"], ["rear_tire_width", "Larghezza gomma"], ["bb_width", "Larghezza BB"], ["bb_bore", "Foro BB"], ["bb_od", "Ø esterno BB"], ["chainstay_layout", "Tipo di carro"]]],
  ["Piantone", [["seat_bend_height", "Altezza piega"], ["seat_bend_offset", "Offset piega"], ["seat_od", "Ø esterno"], ["seat_wall", "Parete"]]],
  ["Ruote e forcella", [["front_bsd", "BSD anteriore"], ["rear_bsd", "BSD posteriore"], ["front_tire_height", "Gomma ant. (h)"], ["rear_tire_height", "Gomma post. (h)"], ["fork_length", "Asse-corona"], ["fork_offset", "Offset forcella"]]],
  ["Catalogo tubi", [["top_tube", "Orizzontale"], ["down_tube", "Obliquo"]]],
];
let documentState, token, drag, geometryControls;
let view = "side";
let renderedView = view;
let revision = 0;
let timer;
let busy = false;
let replacing = false;
let dirty = false;
let previewState = "loading";
const inputs = new Map();
const positionKeys = new Set(["reach", "stack", "effective_top_tube"]);
const controlMode = document.createElement("select");
controlMode.id = "control-mode";
controlMode.setAttribute("aria-describedby", "control-help");
controlMode.add(new Option("Reach + stack", "reach_stack"));
controlMode.add(new Option("Orizzontale effettivo + stack", "effective_top_tube_stack"));
const controlHelp = document.createElement("p");
controlHelp.id = "control-help";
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
  if (title === "Posizione") {
    const selector = document.createElement("div");
    selector.className = "control-mode";
    const label = document.createElement("label");
    label.className = "editor-label";
    label.htmlFor = controlMode.id;
    label.textContent = "Quote di riferimento";
    selector.append(label, controlMode, controlHelp);
    section.append(selector);
  }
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
    if (key === "effective_top_tube") label.className = "wide";
    control.id = "field-" + key;
    control.setAttribute("aria-labelledby", caption.id);
    inputs.set(key, control);
    label.append(caption, control);
    grid.append(label);
  }
  section.append(grid);
  fields.append(section);
}

function status(message, error = false) {
  $("#status").textContent = message;
  $("#status").classList.toggle("error", error);
}

function syncControls() {
  const locked = busy || replacing || !documentState;
  const ready = !locked && !drag && previewState === "ready";
  fields.disabled = locked || Boolean(drag);
  controlMode.disabled = !ready;
  $("#new").disabled = locked || Boolean(drag);
  $("#open").disabled = locked || Boolean(drag);
  for (const id of ["save", "build", "export-svg"]) {
    $("#" + id).disabled = !ready;
  }
  for (const tab of document.querySelectorAll("[data-view]")) {
    tab.disabled = locked || Boolean(drag);
    tab.setAttribute("aria-pressed", String(tab.dataset.view === renderedView));
  }
  $("#project-state").hidden = !dirty;
  $("#caption").textContent = {
    pending: "Aggiornamento in corso. Il disegno mostra l’ultima geometria valida.",
    invalid: "Il disegno mostra l’ultima geometria valida. Correggi le quote per aggiornare la vista.",
  }[previewState] ?? (renderedView === "side"
    ? "Trascina i punti verdi per spostare sterzo o asse posteriore."
    : "Proiezione del carro. L’inviluppo nominale della gomma serve a orientare il progetto.");
}

async function api(path, payload) {
  const options = payload === undefined ? {} : {
    method: "POST",
    headers: {"Content-Type": "application/json", "X-BikeCraft-Token": token},
    body: JSON.stringify(payload),
  };
  const response = await fetch(path, options);
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || "La richiesta non è riuscita.");
  return result;
}

function drivingPosition() {
  return controlMode.value === "reach_stack" ? "reach" : "effective_top_tube";
}

function syncPosition(reset) {
  const driving = drivingPosition();
  for (const [key, label] of [["reach", "Reach"], ["effective_top_tube", "Orizzontale effettivo"]]) {
    const input = inputs.get(key);
    const derived = key !== driving;
    input.readOnly = derived;
    $("#label-" + key).textContent = derived ? label + " (calcolato)" : label;
    if (derived || reset) input.value = derived ? Number(geometryControls[key].toFixed(2)) : geometryControls[key];
  }
  if (reset) inputs.get("stack").value = geometryControls.stack;
  controlHelp.textContent = driving === "reach"
    ? "L’orizzontale effettivo è misurato alla sommità dello sterzo, fino alla proiezione della corda del piantone."
    : "Il reach è calcolato dall’orizzontale effettivo, dallo stack e dall’angolo sella.";
}

function render(result, resetInputs) {
  documentState = result.document;
  geometryControls = result.controls;
  renderedView = view;
  const spec = result.effective_geometry;
  const wheels = documentState.wheels;
  wheelPanel.hidden = !wheels;
  if (resetInputs) {
    nameInput.value = spec.name;
    for (const [key, input] of inputs) {
      if (!positionKeys.has(key)) input.value = tubeFields.has(key) ? spec[key].code : spec[key] ?? "";
    }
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
  syncPosition(resetInputs);
}

function previewPayload() {
  if (!$("#geometry").checkValidity()) throw new Error("Completa le quote richieste.");
  const frame = (documentState.frame ?? documentState).geometry;
  const changes = {};
  if (nameInput.value !== frame.name) {
    const name = nameInput.value.trim();
    if (!name) throw new Error("Inserisci un nome per il progetto.");
    changes.name = name;
  }
  for (const [key, input] of inputs) {
    if (input.disabled || positionKeys.has(key)) continue;
    if (tubeFields.has(key)) {
      const current = frame[key];
      changes[key] = input.value === current.code ? current : {code: input.value, trim_start: 0, reverse: false};
    } else {
      changes[key] = input.type === "number" ? (input.value === "" ? null : input.valueAsNumber) : input.value;
    }
  }
  const driving = drivingPosition();
  return {
    document: documentState,
    changes,
    control_mode: controlMode.value,
    controls: {[driving]: inputs.get(driving).valueAsNumber, stack: inputs.get("stack").valueAsNumber},
    wheel_changes: documentState.wheels ? Object.fromEntries(
      Object.entries(wheelInputs).map(([position, controls]) => [
        position, Object.fromEntries(Object.entries(controls).map(([key, input]) => [key, input.valueAsNumber])),
      ]),
    ) : {},
    view,
  };
}

function clearDownloads() {
  $("#downloads").hidden = true;
  $("#native").removeAttribute("href");
  $("#step").removeAttribute("href");
}

function invalidPreview(error) {
  previewState = "invalid";
  view = renderedView;
  syncControls();
  status(error.message, true);
}

async function update(ticket, payload) {
  try {
    const result = await api("/api/preview", payload);
    if (ticket !== revision) return;
    render(result, false);
    previewState = "ready";
    syncControls();
    status("Progetto aggiornato.");
  } catch (error) {
    if (ticket !== revision) return;
    invalidPreview(error);
  }
}

function scheduleUpdate(changed) {
  clearTimeout(timer);
  const ticket = ++revision;
  if (changed) {
    dirty = true;
    clearDownloads();
  }
  try {
    const payload = previewPayload();
    previewState = "pending";
    syncControls();
    status("Aggiornamento delle quote…");
    timer = setTimeout(() => update(ticket, payload), 100);
  } catch (error) {
    invalidPreview(error);
  }
}

$("#geometry").addEventListener("submit", (event) => event.preventDefault());
fields.addEventListener("input", event => {
  if (event.target !== controlMode && event.target.type !== "checkbox") scheduleUpdate(true);
});
controlMode.addEventListener("change", () => syncPosition(true));
drawing.addEventListener("click", event => {
  const wheel = event.target.closest("[data-wheel]");
  if (!wheel) return;
  selectedWheel = wheel.dataset.wheel.split(".")[1];
  applyWheelView();
});
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => {
    view = button.dataset.view;
    scheduleUpdate(false);
  });
}

async function replaceProject(load, unsaved, message) {
  replacing = true;
  syncControls();
  try {
    const projectView = renderedView;
    const result = await load(projectView);
    clearTimeout(timer);
    ++revision;
    view = projectView;
    controlMode.value = "reach_stack";
    selectedWheel = "rear";
    render(result, true);
    previewState = "ready";
    dirty = unsaved;
    clearDownloads();
    status(message);
  } finally {
    replacing = false;
    syncControls();
  }
}

function showPresetDescription() {
  $("#preset-description").textContent = newPreset.selectedOptions[0]?.dataset.description ?? "";
}

function newProjectError(message = "") {
  const error = $("#new-project-error");
  error.textContent = message;
  error.hidden = !message;
}

$("#new").addEventListener("click", () => {
  newForm.reset();
  showPresetDescription();
  newProjectError();
  $("#discard-notice").hidden = !dirty;
  $("#create-project").textContent = dirty ? "Scarta e crea" : "Crea progetto";
  newDialog.showModal();
  newName.select();
});
newPreset.addEventListener("change", showPresetDescription);
$("#cancel-new").addEventListener("click", () => newDialog.close());
newDialog.addEventListener("cancel", (event) => {
  if (replacing) event.preventDefault();
});
newForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (replacing) return;
  const name = newName.value.trim();
  if (!name) {
    newProjectError("Inserisci un nome per il progetto.");
    newName.focus();
    return;
  }
  const preset = newPreset.value;
  const controls = [newName, newPreset, $("#cancel-new"), $("#create-project")];
  for (const control of controls) control.disabled = true;
  newForm.setAttribute("aria-busy", "true");
  newProjectError();
  try {
    await replaceProject(
      (view) => api("/api/new", {preset, name, view}), true, "Nuovo progetto creato.",
    );
    newDialog.close();
  } catch (error) {
    newProjectError(error.message);
  } finally {
    for (const control of controls) control.disabled = false;
    newForm.removeAttribute("aria-busy");
    if (newDialog.open) newName.focus();
  }
});

$("#open").addEventListener("click", () => $("#file").click());
$("#file").addEventListener("change", async (event) => {
  const file = event.target.files[0];
  event.target.value = "";
  if (!file || !documentState || busy || replacing || drag) return;
  if (dirty && !window.confirm("Scartare le modifiche al progetto attuale e aprire il file JSON?")) return;
  try {
    await replaceProject(async (view) => {
      if (file.size > 512_000) throw new Error("Il file supera 512 kB.");
      const imported = JSON.parse(await file.text());
      if (!imported || typeof imported !== "object" || Array.isArray(imported)) {
        throw new Error("Il progetto deve essere un oggetto JSON.");
      }
      return api("/api/preview", {document: imported, view});
    }, false, "Progetto aperto.");
  } catch (error) {
    status(error.message, true);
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
  dirty = false;
  syncControls();
  status("File JSON pronto per il download.");
});
$("#export-svg").addEventListener("click", () => {
  download(drawing.querySelector("svg").outerHTML, "image/svg+xml", "bikecraft-" + renderedView + ".svg");
});
$("#build").addEventListener("click", async () => {
  busy = true;
  syncControls();
  clearDownloads();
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
    syncControls();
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
  syncControls();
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
  syncControls();
}
drawing.addEventListener("pointerup", (event) => {
  if (drag?.id !== event.pointerId) return;
  const {x, y} = position(event);
  const handle = drag.handle.dataset.drag;
  restoreHandle();
  const driving = drivingPosition();
  const stack = Number((-y).toFixed(1));
  const seatAngle = inputs.get("seat_angle").valueAsNumber * Math.PI / 180;
  const horizontal = driving === "reach" ? x : x + stack / Math.tan(seatAngle);
  const change = handle === "head"
    ? {[driving]: horizontal, stack}
    : {chainstay: Math.hypot(x, y), bb_drop: -y};
  if (handle === "rear" && x >= 0) return;
  for (const [key, value] of Object.entries(change)) inputs.get(key).value = value.toFixed(1);
  scheduleUpdate(true);
});
drawing.addEventListener("lostpointercapture", (event) => {
  if (drag?.id === event.pointerId) restoreHandle();
});

syncControls();
api("/api/project").then((result) => {
  token = result.token;
  for (const preset of result.presets) {
    const [label, description] = presetCopy[preset.id] ?? [preset.label, preset.description];
    const option = new Option(label, preset.id);
    option.dataset.description = description;
    newPreset.add(option);
  }
  for (const field of tubeFields) {
    for (const tube of result.tubes) {
      inputs.get(field).add(new Option(tube.code + " · " + tube.family + " · Ø" + tube.od, tube.code));
    }
  }
  render(result, true);
  previewState = "ready";
  syncControls();
  status("Quote di studio. Verifica gli ingombri con i componenti reali.");
}).catch((error) => status(error.message, true));
