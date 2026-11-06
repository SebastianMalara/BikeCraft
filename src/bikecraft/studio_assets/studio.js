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
  ["Posizione", [["reach", "Reach"], ["stack", "Stack"], ["effective_top_tube", "Orizzontale effettivo"], ["top_tube_angle", "Inclinazione orizzontale"], ["front_center", "Avancentro orizzontale"], ["head_angle", "Angolo sterzo"], ["head_length", "Tubo sterzo"], ["seat_angle", "Angolo sella (corda)"], ["seat_length", "Lunghezza piantone"]]],
  ["Carro e movimento", [["chainstay", "Carro diretto"], ["rear_horizontal", "Carro orizzontale"], ["bb_drop", "BB drop"], ["bb_height", "Altezza BB da terra"], ["rear_old", "OLD"], ["rear_tire_width", "Larghezza gomma"], ["bb_width", "Larghezza BB"], ["bb_bore", "Foro BB"], ["bb_od", "Ø esterno BB"], ["chainstay_layout", "Tipo di carro"]]],
  ["Piantone", [["seat_bend_height", "Altezza piega"], ["seat_bend_offset", "Offset piega"], ["seat_od", "Ø esterno"], ["seat_wall", "Parete"]]],
  ["Ruote e forcella", [["front_bsd", "BSD anteriore"], ["rear_bsd", "BSD posteriore"], ["front_tire_height", "Gomma ant. (h)"], ["rear_tire_height", "Gomma post. (h)"], ["fork_length", "Asse-corona"], ["fork_offset", "Offset forcella"], ["lower_headset_stack", "Stack serie sterzo inferiore"]]],
  ["Sterzo e giunzioni", [["head_od", "Ø esterno sterzo"], ["head_id", "Ø interno sterzo"], ["top_joint_inset", "Arretramento giunzione alta"], ["down_joint_inset", "Arretramento giunzione bassa"]]],
  ["Catalogo tubi", [["top_tube", "Orizzontale"], ["down_tube", "Obliquo"]]],
];
const fieldLabels = new Map(groups.flatMap(([, entries]) => entries));
const angleFields = new Set(["head_angle", "seat_angle", "top_tube_angle"]);
const derivedFields = new Set(["effective_top_tube", "top_tube_angle", "front_center", "rear_horizontal", "bb_height"]);
const pairedFields = new Set(["reach", "stack", "chainstay", "bb_drop", ...derivedFields]);
const modeOptions = {
  reach_stack: ["Reach + stack", ["reach", "stack"], "Coordinate orizzontale e verticale dal BB alla sommità dello sterzo."],
  effective_top_tube_stack: ["Orizzontale effettivo + stack", ["effective_top_tube", "stack"], "L’orizzontale effettivo va dalla sommità dello sterzo alla proiezione della corda del piantone."],
  effective_top_tube_angle: ["Orizzontale effettivo + inclinazione", ["effective_top_tube", "top_tube_angle"], "L’inclinazione segue la linea fra la sommità del piantone e la giunzione alta sullo sterzo."],
  front_center_head_length: ["Avancentro + lunghezza sterzo", ["front_center", "head_length"], "Distanza orizzontale dal BB all’asse anteriore nelle coordinate del telaio, a stack fisso."],
};
const defaultConstraints = {mode: "reach_stack", rear_mode: "chainstay", bb_mode: "bb_drop", locked_fields: [], frame_locked: false};
let documentState, token, drag, geometryControls, lastResult;
let constraints = defaultConstraints;
let view = "side";
let renderedView = view;
let revision = 0;
let timer;
let busy = false;
let replacing = false;
let dirty = false;
let lastValidDirty = false;
let previewState = "loading";
const inputs = new Map();
const displayedGeometryValues = new Map();
const lockButtons = new Map();
const modeSelectors = new Map();
const tubeFields = new Set(["top_tube", "down_tube"]);
const wheelDriven = new Set(["front_bsd", "rear_bsd", "front_tire_height", "rear_tire_height", "rear_tire_width"]);
const frameLockExceptions = new Set([...wheelDriven, "fork_length", "fork_offset", "lower_headset_stack"]);

// Native disclosures keep keyboard operation and expanded state in the browser.
// Opening a group never replaces controls or changes the project document.
const inspectorPanels = new Map();
function disclosure(id, title, hint, open = false) {
  const panel = document.createElement("details");
  panel.id = id;
  panel.className = "inspector-section";
  panel.name = "inspector";
  panel.open = open;
  const summary = document.createElement("summary");
  const label = document.createElement("span");
  label.textContent = title;
  const description = document.createElement("small");
  description.textContent = hint;
  summary.append(label, description);
  const content = document.createElement("div");
  content.className = "section-content";
  panel.append(summary, content);
  fields.append(panel);
  inspectorPanels.set(id, {panel, content, summary});
  return content;
}
const geometryPanel = disclosure("panel-geometry", "Geometria telaio", "Posizione, carro e altezza del movimento", true);
const tubesPanel = disclosure("panel-tubes", "Tubi e costruzione", "Catalogo, piantone, giunzioni e movimento");
const wheelsPanel = disclosure("panel-wheels", "Ruote", "Pneumatici, cerchi e mozzi");
const cockpitPanel = disclosure("panel-cockpit", "Forcella e cockpit", "Forcella, serie sterzo, attacco e manubrio");
const projectPanel = disclosure("panel-project", "Progetto", "Nome del progetto");
projectPanel.append($("label[for='field-name']"), nameInput);

function revealControl(control, focus = false) {
  if (!control) return;
  // Reveal outer panels first; an input may also belong to a component selector.
  const panels = [];
  for (let parent = control.parentElement; parent; parent = parent.parentElement) {
    if (parent.tagName === "DETAILS") panels.unshift(parent);
  }
  for (const panel of panels) panel.open = true;
  const component = control.closest("[data-front-end-details]");
  if (component) selectComponent(component.dataset.frontEndDetails);
  const wheel = control.closest("[data-wheel-details]");
  if (wheel) { selectedWheel = wheel.dataset.wheelDetails; applyWheelView(); }
  if (focus) control.focus();
}
function openInspector(id) {
  inspectorPanels.get(id).panel.open = true;
}

const frontEndPanel = $("#front-end-panel");
cockpitPanel.append(frontEndPanel);
const frontEndDetails = $("#front-end-details");
const attachFrontEnd = $("#attach-front-end");
const frontEndError = $("#front-end-error");
const frontEndInputs = new Map();
const handlebarType = document.createElement("select");
handlebarType.id = "front-end-handlebar_kind";
handlebarType.add(new Option("Piatto", "flat"));
handlebarType.add(new Option("Drop (da corsa)", "drop"));
const handlebarHelp = document.createElement("p");
handlebarHelp.className = "front-end-datum";
const handlebarKinds = new Map([
  ["handlebar_width_mm", "flat"], ["handlebar_sweep_deg", "flat"], ["handlebar_rise_mm", "flat"],
  ["drop_width_mm", "drop"], ["drop_reach_mm", "drop"], ["drop_depth_mm", "drop"],
  ["drop_flare_deg", "drop"], ["drop_tail_mm", "drop"],
]);
let selectedComponent = "stem";
const frontEndGroups = [
  ["fork", "Forcella", [
    ["steerer_diameter_mm", "Ø cannotto (mm)"], ["fork_blade_diameter_mm", "Ø steli (mm)"],
    ["fork_hub_old_mm", "Battuta mozzo (mm)"],
  ], "Asse-corona, offset e stack inferiore seguono le quote in Dimensioni forcella."],
  ["headset", "Serie sterzo", [
    ["upper_headset_stack_mm", "Stack superiore (mm)"], ["spacer_stack_mm", "Distanziali (mm)"],
  ], "Stack superiore e distanziali sono misurati lungo l’asse sterzo."],
  ["stem", "Attacco", [
    ["stem_length_mm", "Lunghezza centro-centro (mm)"], ["stem_angle_deg", "Angolo (°)"],
    ["stem_clamp_height_mm", "Altezza morsetto cannotto (mm)"], ["stem_steerer_clamp_diameter_mm", "Ø morsetto cannotto (mm)"],
    ["stem_bar_clamp_diameter_mm", "Ø morsetto manubrio (mm)"],
  ], "L’angolo parte dalla perpendicolare al cannotto ed è positivo verso l’alto."],
  ["handlebar", "Manubrio", [
    ["handlebar_width_mm", "Larghezza (mm)"], ["handlebar_sweep_deg", "Inclinazione all’indietro (°)"],
    ["handlebar_rise_mm", "Rialzo (mm)"], ["drop_width_mm", "Larghezza superiore (mm)"],
    ["drop_reach_mm", "Reach dal morsetto (mm)"], ["drop_depth_mm", "Drop dal morsetto (mm)"],
    ["drop_flare_deg", "Flare delle prese basse (°)"], ["drop_tail_mm", "Estensione posteriore (mm)"],
    ["handlebar_clamp_diameter_mm", "Ø zona di serraggio (mm)"],
  ]],
];
const wheelPanel = document.createElement("section");
wheelPanel.className = "group wheel-panel";
wheelPanel.hidden = true;
const wheelInputs = {};
const wheelVisibility = {};
let selectedWheel = "rear";

for (const [component, title, entries, helpText] of frontEndGroups) {
  const select = document.createElement("button");
  select.type = "button";
  select.dataset.selectFrontEnd = component;
  select.setAttribute("aria-controls", "front-end-" + component);
  select.textContent = title;
  select.addEventListener("click", () => selectComponent(component));
  $("#front-end-components").append(select);

  const details = document.createElement("div");
  details.id = "front-end-" + component;
  details.dataset.frontEndDetails = component;
  details.hidden = true;
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (component === "handlebar") {
    const label = document.createElement("label");
    label.className = "wide";
    label.textContent = "Tipo di manubrio";
    label.append(handlebarType);
    grid.append(label);
    frontEndInputs.set("handlebar_kind", handlebarType);
  }
  for (const [key, title] of entries) {
    const label = document.createElement("label");
    label.textContent = title;
    const input = document.createElement("input");
    input.id = "front-end-" + key;
    input.type = "number";
    input.step = "any";
    input.required = true;
    input.disabled = true;
    frontEndInputs.set(key, input);
    label.append(input);
    grid.append(label);
  }
  const help = component === "handlebar" ? handlebarHelp : document.createElement("p");
  help.className = "front-end-datum";
  if (helpText) help.textContent = helpText;
  const datum = document.createElement("p");
  datum.className = "front-end-datum";
  datum.dataset.frontEndDatum = component;
  datum.hidden = true;
  details.append(grid, help, datum);
  frontEndDetails.append(details);
}

function selectComponent(component) {
  selectedComponent = component;
  for (const button of frontEndDetails.querySelectorAll("[data-select-front-end]")) {
    button.setAttribute("aria-pressed", String(button.dataset.selectFrontEnd === component));
  }
  for (const details of frontEndDetails.querySelectorAll("[data-front-end-details]")) {
    details.hidden = details.dataset.frontEndDetails !== component;
  }
  for (const element of drawing.querySelectorAll("[data-component]")) {
    element.classList.toggle("selected-component", element.dataset.component === component);
  }
}

function setFrontEndError(message = "") {
  frontEndError.textContent = message;
  frontEndError.hidden = !message;
}

function syncHandlebarKind(mounted) {
  const kind = handlebarType.value;
  for (const [key, activeKind] of handlebarKinds) {
    const input = frontEndInputs.get(key);
    const active = mounted && kind === activeKind;
    input.disabled = !active;
    input.parentElement.hidden = !active;
  }
  handlebarHelp.textContent = kind === "drop"
    ? "Larghezza tra le spalle superiori. Reach e drop seguono gli assi del telaio, dal centro del morsetto."
    : "Manubrio piatto simmetrico con punti di presa di studio.";
}

function syncFrontEnd(resolved) {
  const frontEnd = documentState.front_end;
  attachFrontEnd.hidden = Boolean(frontEnd);
  frontEndDetails.hidden = !frontEnd;
  for (const [key, input] of frontEndInputs) {
    input.disabled = !frontEnd;
    const value = key === "handlebar_kind" ? frontEnd?.[key] ?? "flat" : frontEnd?.[key];
    const current = input.type === "number" ? input.valueAsNumber : input.value;
    if (current !== value || input.validity.badInput) input.value = value ?? "";
  }
  syncHandlebarKind(Boolean(frontEnd));
  const datums = {
    fork: ["Sede corona", resolved?.datums.fork_crown],
    stem: ["Centro morsetto manubrio", resolved?.datums.handlebar_center],
    handlebar: ["Presa sinistra", resolved?.datums.handlebar_left],
  };
  for (const output of frontEndDetails.querySelectorAll("[data-front-end-datum]")) {
    const [label, point] = datums[output.dataset.frontEndDatum] ?? [];
    output.hidden = !point;
    output.textContent = point ? `${label} · X ${point[0].toFixed(1)}, Y ${point[1].toFixed(1)}, Z ${point[2].toFixed(1)} mm` : "";
  }
  setFrontEndError();
  selectComponent(selectedComponent);
}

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
wheelsPanel.append(wheelPanel);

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

function addModeSelector(section, key, id, labelText, choices, helpText) {
  const container = document.createElement("div");
  container.className = "control-mode";
  const label = document.createElement("label");
  label.className = "editor-label";
  label.htmlFor = id;
  label.textContent = labelText;
  const select = document.createElement("select");
  select.id = id;
  const help = document.createElement("p");
  help.id = id + "-help";
  select.setAttribute("aria-describedby", help.id);
  for (const [value, text] of choices) select.add(new Option(text, value));
  select.addEventListener("change", () => {
    const value = select.value;
    select.value = constraints[key];
    editConstraints({[key]: value});
  });
  modeSelectors.set(key, {select, help, helpText});
  container.append(label, select, help);
  section.append(container);
}

const geometrySections = new Map();
for (const [title, entries] of groups) {
  const section = document.createElement("section");
  section.className = "group";
  const heading = document.createElement("h3");
  heading.textContent = title;
  section.append(heading);
  if (title === "Posizione") {
    addModeSelector(section, "mode", "control-mode", "Quote di riferimento anteriori",
      Object.entries(modeOptions).map(([key, [label]]) => [key, label]), (value) => modeOptions[value][2]);
  }
  if (title === "Carro e movimento") {
    addModeSelector(section, "rear_mode", "rear-mode", "Quota di riferimento del carro",
      [["chainstay", "Carro diretto"], ["rear_horizontal", "Carro orizzontale"]],
      () => "Distanza dal BB all’asse posteriore, diretta o proiettata in orizzontale sul telaio.");
    addModeSelector(section, "bb_mode", "bb-mode", "Quota di riferimento del BB",
      [["bb_drop", "BB drop"], ["bb_height", "Altezza da terra"]],
      () => "Il drop è riferito all’asse posteriore. L’altezza da terra considera i raggi delle ruote e l’assetto.");
  }
  const advanced = document.createElement("details");
  advanced.className = "advanced-controls";
  const advancedSummary = document.createElement("summary");
  advancedSummary.textContent = "Modalità e quote calcolate";
  advanced.append(advancedSummary);
  for (const mode of [...section.querySelectorAll(".control-mode")]) advanced.append(mode);
  const derivedGrid = document.createElement("div");
  derivedGrid.className = "input-grid";
  advanced.append(derivedGrid);
  const grid = document.createElement("div");
  grid.className = "input-grid";
  if (["Posizione", "Carro e movimento"].includes(title)) geometrySections.set(title, {grid, derivedGrid});
  for (const [key, title] of entries) {
    const field = document.createElement("div");
    field.className = "geometry-field";
    const label = document.createElement("label");
    label.id = "label-" + key;
    label.htmlFor = "field-" + key;
    label.textContent = title;
    let control;
    if (tubeFields.has(key)) {
      field.classList.add("wide");
      control = document.createElement("select");
    } else if (key === "chainstay_layout") {
      field.classList.add("wide");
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
    inputs.set(key, control);
    field.append(label);
    if (control.type === "number" && !derivedFields.has(key)) {
      const row = document.createElement("div");
      row.className = "dimension-control";
      const button = document.createElement("button");
      button.type = "button";
      button.className = "dimension-lock";
      button.dataset.lockField = key;
      button.setAttribute("aria-label", "Blocca " + title);
      const icon = document.createElement("span");
      icon.className = "lock-icon";
      icon.setAttribute("aria-hidden", "true");
      button.append(icon);
      button.addEventListener("click", () => {
        const locked = constraints.locked_fields;
        editConstraints({locked_fields: locked.includes(key) ? locked.filter((field) => field !== key) : [...locked, key]});
      });
      lockButtons.set(key, button);
      row.append(control, button);
      field.append(row);
    } else {
      field.append(control);
    }
    grid.append(field);
  }
  section.append(grid);
  if (geometrySections.has(title)) {
    section.append(advanced);
    geometryPanel.append(section);
  } else if (title === "Ruote e forcella") {
    heading.textContent = "Dimensioni forcella";
    cockpitPanel.append(section);
  } else tubesPanel.append(section);
}
// Construction and wheel dimensions have one canonical home in the inspector.
const construction = document.createElement("section");
construction.className = "group";
construction.innerHTML = '<h3>Movimento e carro</h3><div class="input-grid"></div>';
for (const key of ["rear_old", "bb_width", "bb_bore", "bb_od", "chainstay_layout"]) {
  construction.lastChild.append(inputs.get(key).closest(".geometry-field"));
}
tubesPanel.append(construction);
const frameWheels = document.createElement("div");
frameWheels.className = "input-grid";
for (const key of wheelDriven) frameWheels.append(inputs.get(key).closest(".geometry-field"));
wheelsPanel.prepend(frameWheels);
const mountedWheelHint = document.createElement("p");
mountedWheelHint.textContent = "Modifica le gomme montate scegliendo la ruota qui sotto.";
wheelsPanel.prepend(mountedWheelHint);


function status(message, error = false) {
  $("#status").textContent = message;
  $("#status").classList.toggle("error", error);
}

function frameFieldLocked(key) {
  return constraints.frame_locked && !frameLockExceptions.has(key);
}

function canDrag(handle) {
  const keys = handle === "head" ? ["reach", "stack"] : ["chainstay", "bb_drop"];
  const supported = handle === "head"
    ? ["reach_stack", "effective_top_tube_stack"].includes(constraints.mode)
    : constraints.bb_mode === "bb_drop";
  return supported && !keys.some((key) => frameFieldLocked(key) || constraints.locked_fields.includes(key));
}

function syncControls() {
  const locked = busy || replacing || !documentState;
  const ready = !locked && !drag && previewState === "ready";
  fields.disabled = locked || Boolean(drag);
  attachFrontEnd.disabled = !ready;
  for (const {select} of modeSelectors.values()) select.disabled = !ready;
  const frameLock = $("#lock-frame");
  frameLock.disabled = !ready;
  frameLock.setAttribute("aria-pressed", String(constraints.frame_locked));
  frameLock.title = constraints.frame_locked ? "Sblocca telaio" : "Blocca telaio";
  $("#frame-lock-label").textContent = frameLock.title;
  for (const [key, button] of lockButtons) {
    const pressed = constraints.locked_fields.includes(key);
    button.disabled = !ready || frameFieldLocked(key);
    button.setAttribute("aria-pressed", String(pressed));
    button.title = (pressed ? "Sblocca " : "Blocca ") + fieldLabels.get(key);
  }
  $("#restore-geometry").hidden = previewState !== "invalid";
  $("#restore-geometry").disabled = locked;
  $("#new").disabled = locked || Boolean(drag);
  $("#open").disabled = locked || Boolean(drag);
  $("#open-csv").disabled = locked || Boolean(drag);
  for (const id of ["save", "build", "export-svg"]) {
    $("#" + id).disabled = !ready;
  }
  for (const tab of document.querySelectorAll("[data-view]")) {
    tab.disabled = locked || Boolean(drag) || (tab.dataset.view === "cockpit" && !documentState?.front_end);
    tab.setAttribute("aria-pressed", String(tab.dataset.view === renderedView));
  }
  const handles = [...drawing.querySelectorAll("[data-drag]")];
  for (const handle of handles) handle.setAttribute("aria-disabled", String(!canDrag(handle.dataset.drag)));
  const sideCaption = handles.every((handle) => canDrag(handle.dataset.drag))
    ? "Trascina i punti verdi per spostare sterzo o asse posteriore."
    : "Le maniglie disponibili seguono le quote di riferimento e i blocchi attivi.";
  $("#project-state").hidden = !dirty;
  $("#caption").textContent = {
    pending: "Aggiornamento in corso. Il disegno mostra l’ultima geometria valida.",
    invalid: "Il disegno mostra l’ultima geometria valida. Correggi le quote per aggiornare la vista.",
  }[previewState] ?? {
    side: sideCaption,
    top: "Proiezione del carro. L’inviluppo nominale della gomma serve a orientare il progetto.",
    cockpit: "Pianta nominale del cockpit nelle coordinate del telaio. X verso l’anteriore, Y verso sinistra.",
  }[renderedView];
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

function activeControls() {
  return new Set([...modeOptions[constraints.mode][1], constraints.rear_mode, constraints.bb_mode]);
}

function syncGeometry(spec, wheels) {
  const active = activeControls();
  for (const [key, {select, help, helpText}] of modeSelectors) {
    select.value = constraints[key];
    help.textContent = helpText(constraints[key]);
  }
  for (const [key, input] of inputs) {
    const mountedWheel = Boolean(wheels) && wheelDriven.has(key);
    const locked = frameFieldLocked(key) || constraints.locked_fields.includes(key);
    if (input.type !== "number") {
      input.value = tubeFields.has(key) ? spec[key].code : spec[key];
      input.disabled = locked;
      continue;
    }
    const derived = pairedFields.has(key) && !active.has(key);
    if (pairedFields.has(key)) {
      const target = geometrySections.get(["chainstay", "rear_horizontal", "bb_drop", "bb_height"].includes(key) ? "Carro e movimento" : "Posizione");
      const parent = derived ? target.derivedGrid : target.grid;
      const field = input.closest(".geometry-field");
      if (field.parentElement !== parent) parent.append(field);
    }
    const fixedStack = derived && key === "stack" && constraints.mode === "front_center_head_length";
    const unit = angleFields.has(key) ? "°" : "mm";
    const indicator = locked ? " · bloccato" : mountedWheel ? " · ruota" : fixedStack ? " · fisso" : derived ? " · calcolato" : "";
    $("#label-" + key).textContent = `${fieldLabels.get(key)} (${unit})${indicator}`;
    input.readOnly = locked || derived || mountedWheel;
    const value = geometryControls[key] ?? spec[key];
    const displayed = value != null && (input.readOnly || derivedFields.has(key)) ? Number(value.toFixed(3)) : value;
    displayedGeometryValues.set(key, displayed);
    input.title = displayed !== value && value != null ? `Valore completo: ${value}` : "";
    if (input.valueAsNumber !== displayed || input.validity.badInput) input.value = displayed ?? "";
  }
}

function render(result, resetInputs) {
  for (const input of fields.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
  documentState = result.document;
  lastResult = result;
  constraints = result.constraints ?? (documentState.frame ?? documentState).constraints ?? defaultConstraints;
  geometryControls = result.controls;
  renderedView = view;
  const spec = result.effective_geometry;
  const wheels = documentState.wheels;
  wheelPanel.hidden = !wheels;
  frameWheels.hidden = Boolean(wheels);
  mountedWheelHint.hidden = !wheels;
  if (resetInputs) nameInput.value = spec.name;
  for (const [position, controls] of Object.entries(wheelInputs)) {
    if (resetInputs) wheelVisibility[position].checked = true;
    for (const [key, input] of Object.entries(controls)) {
      input.disabled = !wheels;
      const value = wheels?.[position][key];
      if (input.valueAsNumber !== value || input.validity.badInput) input.value = value ?? "";
    }
    if (wheels) wheelPanel.querySelector(`[data-select-wheel="${position}"]`).title =
      wheels[position].tire_label + (wheels[position].tire_basis === "measured" ? " · misurata" : " · studio");
  }
  groundInfo.textContent = result.ground ? `Altezza BB a terra ${result.ground.bb_height_mm.toFixed(1)} mm` : "";
  drawing.innerHTML = result.svg; // Produced by the local SVG renderer, which escapes document text.
  applyWheelView();
  syncFrontEnd(result.front_end);
  $("#project-name").textContent = spec.name;
  $("#wheelbase").textContent = result.metrics.wheelbase.toFixed(1) + " mm";
  $("#drop").textContent = spec.bb_drop.toFixed(1) + " mm";
  $("#stay").textContent = spec.chainstay.toFixed(1) + " mm";
  for (const [id, key] of [["front-center", "front_center"], ["rear-horizontal", "rear_horizontal"], ["bb-height", "bb_height"]]) {
    $("#" + id).textContent = geometryControls[key].toFixed(1) + " mm";
  }
  syncGeometry(spec, wheels);
}

function inputChanges(controls, current) {
  return Object.fromEntries([...controls]
    .filter(([, input]) => !input.disabled)
    .map(([key, input]) => [key, input.type === "number" ? input.valueAsNumber : input.value])
    .filter(([key, value]) => value !== current[key]));
}

function previewPayload() {
  const invalid = [...$("#geometry").elements].find((input) => input.willValidate && !input.validity.valid);
  if (invalid) {
    revealControl(invalid);
    invalid.setAttribute("aria-invalid", "true");
    const error = new Error("Completa la quota evidenziata oppure ripristina le ultime quote valide.");
    error.control = invalid;
    throw error;
  }
  const frame = (documentState.frame ?? documentState).geometry;
  const changes = {};
  if (nameInput.value !== frame.name) {
    const name = nameInput.value.trim();
    if (!name) throw new Error("Inserisci un nome per il progetto.");
    changes.name = name;
  }
  const active = activeControls();
  for (const [key, input] of inputs) {
    if (input.disabled || input.readOnly || active.has(key)) continue;
    if (tubeFields.has(key)) {
      if (input.value !== frame[key].code) changes[key] = {code: input.value, trim_start: 0, reverse: false};
    } else {
      const value = input.type === "number" ? (input.value === "" ? null : input.valueAsNumber) : input.value;
      if (value !== frame[key]) changes[key] = value;
    }
  }
  const controls = Object.fromEntries([...active].map((key) => {
    const input = inputs.get(key);
    const unchanged = input.valueAsNumber === displayedGeometryValues.get(key);
    return [key, input.readOnly || unchanged ? geometryControls[key] : input.valueAsNumber];
  }));
  const wheelChanges = {};
  if (documentState.wheels) {
    for (const [position, inputs] of Object.entries(wheelInputs)) {
      const edits = inputChanges(Object.entries(inputs), documentState.wheels[position]);
      if (Object.keys(edits).length) wheelChanges[position] = edits;
    }
  }
  const solveControls = !constraints.frame_locked && (
    Object.keys(changes).some((key) => key !== "name") || Object.keys(wheelChanges).length ||
    Object.entries(controls).some(([key, value]) => value !== geometryControls[key])
  );
  return {
    document: documentState,
    changes,
    ...(solveControls && {control_mode: constraints.mode, controls}),
    wheel_changes: wheelChanges,
    ...(documentState.front_end && {
      front_end_changes: inputChanges(frontEndInputs, documentState.front_end),
    }),
    view,
  };
}

function clearDownloads() {
  $("#downloads").hidden = true;
  $("#native").removeAttribute("href");
  $("#step").removeAttribute("href");
}

function invalidPreview(error, frontEndEdit, control) {
  control = error.control ?? control;
  revealControl(control);
  if (control?.matches("input, select")) control.setAttribute("aria-invalid", "true");
  previewState = "invalid";
  view = renderedView;
  syncControls();
  status(error.message, true);
  if (frontEndEdit) setFrontEndError(error.message);
}

async function update(ticket, payload, frontEndEdit, control) {
  try {
    const result = await api("/api/preview", payload);
    if (ticket !== revision) return;
    render(result, false);
    previewState = "ready";
    lastValidDirty = dirty;
    syncControls();
    status("Progetto aggiornato.");
  } catch (error) {
    if (ticket !== revision) return;
    invalidPreview(error, frontEndEdit, control);
  }
}

function scheduleUpdate(changed, frontEndEdit = false, control = null) {
  clearTimeout(timer);
  const ticket = ++revision;
  if (changed) {
    dirty = true;
    clearDownloads();
  }
  setFrontEndError();
  for (const input of fields.querySelectorAll("[aria-invalid]")) input.removeAttribute("aria-invalid");
  try {
    const payload = !changed && previewState === "ready" ? {document: documentState, view} : previewPayload();
    const hasFrontEndChanges = Object.keys(payload.front_end_changes ?? {}).length > 0;
    previewState = "pending";
    syncControls();
    status("Aggiornamento delle quote…");
    timer = setTimeout(() => update(ticket, payload, frontEndEdit || hasFrontEndChanges, control), 100);
  } catch (error) {
    invalidPreview(error, frontEndEdit, control);
  }
}

async function commitProjectEdit(path, changes, message) {
  replacing = true;
  syncControls();
  try {
    const result = await api(path, {document: documentState, ...changes, view});
    render(result, false);
    dirty = lastValidDirty = true;
    clearDownloads();
    status(message);
    return true;
  } catch (error) {
    status(error.message, true);
    if (path === "/api/front-end") setFrontEndError(error.message);
    return false;
  } finally {
    replacing = false;
    syncControls();
  }
}

function editConstraints(changes) {
  return commitProjectEdit("/api/preview", {constraints: changes}, "Vincoli geometrici aggiornati.");
}

attachFrontEnd.addEventListener("click", async () => {
  setFrontEndError();
  const mounted = await commitProjectEdit("/api/front-end", {}, "Forcella e cockpit aggiunti al progetto.");
  if (mounted) { openInspector("panel-cockpit"); $("[data-select-front-end='stem']").focus(); }
});
$("#lock-frame").addEventListener("click", () => editConstraints({frame_locked: !constraints.frame_locked}));
$("#restore-geometry").addEventListener("click", () => {
  nameInput.value = lastResult.effective_geometry.name;
  render(lastResult, false);
  previewState = "ready";
  dirty = lastValidDirty;
  syncControls();
  status("Ultime quote valide ripristinate.");
});
$("#geometry").addEventListener("submit", (event) => event.preventDefault());
fields.addEventListener("input", event => {
  if (event.target === handlebarType) syncHandlebarKind(true);
  if (!event.target.closest(".control-mode") && event.target.type !== "checkbox") {
    scheduleUpdate(true, frontEndPanel.contains(event.target), event.target);
  }
});
drawing.addEventListener("click", event => {
  const component = event.target.closest("[data-component]");
  if (component) {
    selectComponent(component.dataset.component);
    openInspector("panel-cockpit");
    return;
  }
  const wheel = event.target.closest("[data-wheel]");
  if (!wheel) return;
  openInspector("panel-wheels");
  selectedWheel = wheel.dataset.wheel.split(".")[1];
  applyWheelView();
});
for (const button of document.querySelectorAll("[data-view]")) {
  button.addEventListener("click", () => {
    view = button.dataset.view;
    scheduleUpdate(false);
  });
}

function viewForProject(requestedView, document) {
  return requestedView === "cockpit" && !document?.front_end ? "side" : requestedView;
}

async function replaceProject(load, unsaved, message, projectView = renderedView) {
  replacing = true;
  syncControls();
  try {
    const result = await load(projectView);
    clearTimeout(timer);
    ++revision;
    view = viewForProject(projectView, result.document);
    selectedWheel = "rear";
    selectedComponent = "stem";
    openInspector("panel-geometry");
    render(result, true);
    previewState = "ready";
    dirty = lastValidDirty = unsaved;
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
      (view) => api("/api/new", {preset, name, view: viewForProject(view)}), true, "Nuovo progetto creato.",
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
      return api("/api/preview", {document: imported, view: viewForProject(view, imported)});
    }, false, "Progetto aperto.");
  } catch (error) {
    status(error.message, true);
  }
});

const csvDialog = $("#csv-dialog");
const csvForm = $("#csv-form");
const csvFile = $("#csv-file");
const csvPreset = $("#csv-preset");
const csvRow = $("#csv-row");
const csvReview = $("#csv-review");
const csvAccept = $("#accept-csv");
const csvError = $("#csv-error");
let csvCandidate;
let csvLoading = false;

function clearCsvReview() {
  csvCandidate = undefined;
  csvReview.hidden = true;
  csvAccept.hidden = true;
  csvError.hidden = true;
  csvError.textContent = "";
}

function showCsvReview(result, preset) {
  const report = result.import_report;
  const source = preset.layout === "vertical" ? "Modello" : "Riga";
  $("#csv-project-name").textContent = `${source} ${report.row + 1} · ${result.effective_geometry.name}`;
  const mapped = $("#csv-mapped-fields");
  mapped.replaceChildren();
  for (const [column, binding] of Object.entries(preset.columns)) {
    const key = binding.field;
    const title = document.createElement("dt");
    title.textContent = `${fieldLabels.get(key) ?? key} · ${column}`;
    const value = document.createElement("dd");
    value.textContent = `${result.effective_geometry[key]} ${angleFields.has(key) ? "°" : "mm"}`;
    mapped.append(title, value);
  }
  const notes = $("#csv-notes");
  const translatedWarnings = {
    "Tabular import only; this is not a BCAD parser.": "L’importazione legge le quote tabellari del CSV.",
    "Vertical CSV import only; this is not a BCAD parser.": "L’export verticale contiene le quote di un solo modello.",
    "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.": "L’angolo sella è riferito alla corda dal movimento centrale alla sommità del piantone.",
    "Assumed fields remain demonstration defaults and require review.": "Verifica i valori di esempio usati per le quote mancanti.",
  };
  const warnings = report.warnings.map((warning) => translatedWarnings[warning] ?? warning);
  if (report.ignored_columns.length) warnings.push("Colonne ignorate · " + report.ignored_columns.join(", "));
  if (report.assumed_fields.length) {
    const labels = report.assumed_fields.map((key) => fieldLabels.get(key) ?? (key === "name" ? "Nome" : key));
    warnings.push("Valori di esempio · " + labels.join(", "));
  }
  notes.replaceChildren(...warnings.map((warning) => {
    const item = document.createElement("li");
    item.textContent = warning;
    return item;
  }));
  $("#csv-discard-notice").hidden = !dirty;
  csvAccept.textContent = dirty ? "Scarta e importa" : "Usa progetto importato";
  csvReview.hidden = false;
  csvAccept.hidden = false;
  $("#csv-review-title").focus();
}

$("#open-csv").addEventListener("click", () => {
  csvForm.reset();
  clearCsvReview();
  csvDialog.showModal();
});
$("#cancel-csv").addEventListener("click", () => csvDialog.close());
csvDialog.addEventListener("cancel", (event) => {
  if (csvLoading) event.preventDefault();
});
csvForm.addEventListener("input", clearCsvReview);
csvForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (csvLoading) return;
  clearCsvReview();
  const file = csvFile.files[0];
  const mapping = csvPreset.files[0];
  const row = csvRow.valueAsNumber - 1;
  const projectView = viewForProject(renderedView);
  const controls = [csvFile, csvPreset, csvRow, $("#preview-csv"), $("#cancel-csv")];
  csvLoading = true;
  for (const control of controls) control.disabled = true;
  try {
    if (file.size + mapping.size > 512_000) throw new Error("I file di importazione superano 512 kB.");
    const [csv_text, presetText] = await Promise.all([file.text(), mapping.text()]);
    let preset;
    try {
      preset = JSON.parse(presetText);
    } catch {
      throw new Error("Il preset di mappatura deve essere un file JSON valido.");
    }
    const result = await api("/api/import-csv", {csv_text, preset, row, view: projectView});
    showCsvReview(result, preset);
    csvCandidate = {result, projectView};
  } catch (error) {
    csvError.textContent = error.message;
    csvError.hidden = false;
  } finally {
    csvLoading = false;
    for (const control of controls) control.disabled = false;
  }
});
csvAccept.addEventListener("click", async () => {
  if (!csvCandidate || replacing) return;
  const {result, projectView} = csvCandidate;
  await replaceProject(() => result, true, "Progetto importato dal CSV.", projectView);
  csvDialog.close();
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
  dirty = lastValidDirty = false;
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
  if (!handle || !canDrag(handle.dataset.drag) || $("#build").disabled || event.button !== 0) return;
  event.preventDefault();
  openInspector("panel-geometry");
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
  const [driving] = modeOptions[constraints.mode][1];
  const stack = Number((-y).toFixed(1));
  const seatAngle = inputs.get("seat_angle").valueAsNumber * Math.PI / 180;
  const horizontal = driving === "reach" ? x : x + stack / Math.tan(seatAngle);
  const change = handle === "head"
    ? {[driving]: horizontal, stack}
    : {[constraints.rear_mode]: constraints.rear_mode === "chainstay" ? Math.hypot(x, y) : -x, bb_drop: -y};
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
