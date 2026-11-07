const gridSelector = 'rect[fill="url(#bike-grid)"]';
const partGroups = [
  ["Telaio", [
    ["Tubo orizzontale", '[data-tube="top_tube"], [data-artwork-tube="top_tube"]'],
    ["Tubo obliquo", '[data-tube="down_tube"], [data-artwork-tube="down_tube"]'],
    ["Piantone", '[data-tube="seat_tube"], [data-artwork-tube="seat_tube"]'],
    ["Tubo sterzo", '[data-view-part="head_tube"], [data-artwork-tube="head_tube"]'],
    ["Scatola movimento", '[data-view-part="bb_shell"]'],
    ["Foderi alti", '[data-view-part="seat_stays"]'],
    ["Foderi bassi", '[data-view-part="chain_stays"]'],
    ["Fodero alto sinistro", '[data-rear-part="seat_left"]'],
    ["Fodero alto destro", '[data-rear-part="seat_drive"]'],
    ["Fodero basso sinistro", '[data-rear-part="chain_left"]'],
    ["Fodero basso destro", '[data-rear-part="chain_drive"]'],
    ["Forcellino sinistro", '[data-rear-part="dropout_left"]'],
    ["Forcellino destro", '[data-rear-part="dropout_drive"]'],
  ]],
  ["Ruote", [
    ["Ruota anteriore", '[data-wheel="wheel.front"]', "front"],
    ["Ruota posteriore", '[data-wheel="wheel.rear"]', "rear"],
  ]],
  ["Avantreno e seduta", [
    ["Forcella", '[data-component="fork"], [data-view-part="fork"]'],
    ["Serie sterzo", '[data-component="headset"]'],
    ["Attacco manubrio", '[data-component="stem"]'],
    ["Manubrio", '[data-component="handlebar"]'],
    ["Sella", '[data-seating="saddle"]'],
    ["Reggisella", '[data-seating="post"]'],
  ]],
  ["Trasmissione e freni", [
    ["Guarnitura", '[data-drivetrain="crankset"]'],
    ["Cassetta", '[data-drivetrain="cassette"]'],
    ["Deragliatore", '[data-drivetrain="front-derailleur"]'],
    ["Cambio", '[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])'],
    ["Catena", '[data-drivetrain-part="chain_route"]'],
    ["Pedali", '[data-drivetrain="pedals"]'],
    ["Freno anteriore", '[data-brake="front"]'],
    ["Freno posteriore", '[data-brake="rear"]'],
  ]],
  ["Accessori", [
    ["Attacchi e accessori", "[data-accessory]"],
    ["Parafango anteriore", '[data-fender="front"]'],
    ["Parafango posteriore", '[data-fender="rear"]'],
    ["Portapacchi", "[data-rack]"],
    ["Pompa", "[data-pump]"],
    ["Carico", "[data-cargo]"],
    ["Cavi e guide", "[data-cable-guide], [data-cable-route]"],
  ]],
  ["Riferimenti", [
    ["Griglia", gridSelector],
    ["Quote geometriche", '[data-view-part="dimensions"], [data-rear-measure]'],
    ["Quote e note aggiunte", "[data-drawing-annotations]"],
    ["Maniglie", "[data-drag]"],
  ]],
];

export function bindDrawingParts(drawing, panel, applyWheels) {
  const parts = [];
  const wheels = new Map();
  const sharedHidden = new Set();
  let rearHidden;
  let view;
  const separateRow = panel.querySelector("#drawing-parts-separate-row");
  const separate = separateRow.querySelector("input");
  const reset = panel.querySelector("button");
  const groups = panel.querySelector(".drawing-part-groups");
  const overlayHint = panel.querySelector("#drawing-parts-overlay-hint");
  const fieldsets = [];
  let ready = false;
  let defaultGrid = drawing.dataset.grid !== "hide";
  for (const [name, entries] of partGroups) {
    const fieldset = document.createElement("fieldset");
    const legend = document.createElement("legend");
    legend.textContent = name;
    fieldset.append(legend);
    groups.append(fieldset);
    fieldsets.push(fieldset);
    for (const [name, selector, wheel] of entries) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      label.append(input, name);
      fieldset.append(label);
      const part = {selector, wheel, input, label, nodes: []};
      parts.push(part);
      if (wheel) wheels.set(wheel, part);
      input.addEventListener("change", () => setPartVisible(part, input.checked));
    }
  }

  function hiddenParts() {
    return view === "top" && separate.checked ? rearHidden : sharedHidden;
  }

  function apply({selector, input, nodes}) {
    input.checked = !hiddenParts().has(selector);
    for (const node of nodes) {
      if (input.checked) node.removeAttribute("display");
      else node.setAttribute("display", "none");
    }
  }

  function syncVisibility() {
    const visibility = {};
    for (const [position, {input, selector}] of wheels) {
      input.checked = !hiddenParts().has(selector);
      visibility[position] = input.checked;
    }
    applyWheels(visibility);
  }

  function setPartVisible(part, visible) {
    if (visible) hiddenParts().delete(part.selector);
    else hiddenParts().add(part.selector);
    if (part.wheel) syncVisibility();
    else apply(part);
  }

  function applyAll() {
    for (const part of parts) {
      if (!part.wheel) apply(part);
    }
    syncVisibility();
  }

  separate.addEventListener("change", () => {
    if (separate.checked && !rearHidden) rearHidden = new Set(sharedHidden);
    applyAll();
  });

  function setReady(next) {
    ready = next;
    const clearPlan = drawing.dataset.rearClearPlan === "true";
    let showHint = false;
    for (const {nodes, input, label} of parts) {
      const suppressed = clearPlan && nodes.some(node => node.matches("[data-seating], [data-drivetrain]"));
      input.disabled = !ready || suppressed;
      if (suppressed && !label.hidden) showHint = true;
    }
    overlayHint.hidden = !showHint;
    separate.disabled = !ready;
    reset.disabled = !ready;
  }

  function applyDefaultGrid(filters) {
    if (defaultGrid) filters.delete(gridSelector);
    else filters.add(gridSelector);
  }

  function render(nextView, resetInputs) {
    view = nextView;
    separateRow.hidden = view !== "top";
    if (resetInputs) {
      sharedHidden.clear();
      applyDefaultGrid(sharedHidden);
      rearHidden = undefined;
      separate.checked = false;
    }
    for (const part of parts) {
      part.nodes = Array.from(drawing.querySelectorAll(part.selector));
      part.label.hidden = !part.nodes.length;
    }
    for (const fieldset of fieldsets) fieldset.hidden = !fieldset.querySelector("label:not([hidden])");
    panel.hidden = fieldsets.every(fieldset => fieldset.hidden);
    applyAll();
    setReady(ready);
  }

  reset.addEventListener("click", () => {
    sharedHidden.clear();
    rearHidden?.clear();
    applyDefaultGrid(sharedHidden);
    if (rearHidden) applyDefaultGrid(rearHidden);
    applyAll();
  });

  return {
    render,
    setReady,
    setDefaultGrid(visible) {
      if (defaultGrid === visible) return;
      defaultGrid = visible;
      applyDefaultGrid(sharedHidden);
      if (rearHidden) applyDefaultGrid(rearHidden);
      applyAll();
    },
    setWheelVisible: (position, visible) => setPartVisible(wheels.get(position), visible),
  };
}
