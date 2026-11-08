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
    ["Ponticelli", '[data-rear-part="seat_bridge"], [data-rear-part="chain_bridge"]'],
    ["Tubi aggiuntivi", "[data-extra-tube]"],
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
  const shared = {hidden: new Set(), wheelDetails: new Map()};
  const separateProfiles = new Map();
  const separatedViews = new Set();
  let view;
  const separateRow = panel.querySelector("#drawing-parts-separate-row");
  const separate = separateRow.querySelector("input");
  const separateName = panel.querySelector("#drawing-parts-separate-name");
  const bareFrame = panel.querySelector("#drawing-parts-frame");
  const reset = panel.querySelector("#drawing-parts-reset");
  const status = panel.querySelector("#drawing-parts-status");
  const groups = panel.querySelector(".drawing-part-groups");
  const overlayHint = panel.querySelector("#drawing-parts-overlay-hint");
  const fieldsets = [];
  let ready = false;
  let defaultGrid = drawing.dataset.grid !== "hide";
  for (const [groupName, entries] of partGroups) {
    const fieldset = document.createElement("fieldset");
    const legend = document.createElement("legend");
    legend.textContent = groupName;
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
      const part = {selector, wheel, input, label, nodes: [],
        reference: groupName === "Riferimenti", keepForFrame: groupName === "Telaio" || name === "Forcella"};
      parts.push(part);
      if (wheel) {
        const detailLabel = document.createElement("label");
        detailLabel.className = "wheel-drawing-detail";
        detailLabel.textContent = wheel === "front" ? "Dettaglio anteriore" : "Dettaglio posteriore";
        const detail = document.createElement("select");
        for (const [value, text] of [
          ["complete", "Completa"],
          ["rim", "Gomma e cerchio"],
          ["tire", "Solo pneumatico"],
        ]) {
          detail.add(new Option(text, value));
        }
        detailLabel.append(detail);
        fieldset.append(detailLabel);
        Object.assign(part, {detail, detailLabel, segments: []});
        wheels.set(wheel, part);
        detail.addEventListener("change", () => {
          status.textContent = "";
          activeProfile().wheelDetails.set(wheel, detail.value);
          applyWheelDetail(part);
        });
      }
      input.addEventListener("change", () => setPartVisible(part, input.checked));
    }
  }

  function activeProfile() {
    return separatedViews.has(view) ? separateProfiles.get(view) : shared;
  }

  function apply({selector, input, nodes}) {
    input.checked = !activeProfile().hidden.has(selector);
    for (const node of nodes) {
      if (input.checked) node.removeAttribute("display");
      else node.setAttribute("display", "none");
    }
  }

  function applyWheelDetail({detail, wheel, segments, input}) {
    detail.value = activeProfile().wheelDetails.get(wheel) ?? "complete";
    detail.disabled = !ready || !input.checked;
    for (const node of segments) {
      const role = node.dataset.wheelPart;
      const visible = detail.value === "complete" || role === "tire" ||
        (detail.value === "rim" && role === "rim");
      if (visible) node.removeAttribute("display");
      else node.setAttribute("display", "none");
    }
  }

  function syncVisibility() {
    const visibility = {};
    for (const [position, part] of wheels) {
      part.input.checked = !activeProfile().hidden.has(part.selector);
      visibility[position] = part.input.checked;
      applyWheelDetail(part);
    }
    applyWheels(visibility);
  }

  function setPartVisible(part, visible) {
    status.textContent = "";
    if (visible) activeProfile().hidden.delete(part.selector);
    else activeProfile().hidden.add(part.selector);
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
    if (separate.checked) {
      if (!separateProfiles.has(view)) {
        separateProfiles.set(view, {hidden: new Set(shared.hidden), wheelDetails: new Map(shared.wheelDetails)});
      }
      separatedViews.add(view);
    } else {
      separatedViews.delete(view);
    }
    status.textContent = "";
    applyAll();
  });

  function setReady(next) {
    ready = next;
    const clearPlan = drawing.dataset.rearClearPlan === "true";
    let showHint = false;
    for (const {nodes, input, label, detail} of parts) {
      const suppressed = clearPlan && nodes.some(node => node.matches("[data-seating], [data-drivetrain]"));
      input.disabled = !ready || suppressed;
      if (detail) detail.disabled = !ready || !input.checked;
      if (suppressed && !label.hidden) showHint = true;
    }
    overlayHint.hidden = !showHint;
    separate.disabled = !ready;
    reset.disabled = !ready;
    bareFrame.disabled = !ready;
  }

  function applyDefaultGrid(filters) {
    if (defaultGrid) filters.delete(gridSelector);
    else filters.add(gridSelector);
  }

  function render(nextView, resetInputs) {
    view = nextView;
    if (resetInputs) {
      resetProfile(shared);
      separateProfiles.clear();
      separatedViews.clear();
    }
    status.textContent = "";
    separateRow.hidden = view === "side";
    separateName.textContent = view === "cockpit" ? "Filtri separati per il cockpit" : "Filtri separati per la pianta";
    separate.checked = separatedViews.has(view);
    for (const part of parts) {
      part.nodes = Array.from(drawing.querySelectorAll(part.selector));
      part.label.hidden = !part.nodes.length;
      if (part.wheel) {
        part.segments = part.nodes.flatMap(node => [...node.querySelectorAll("[data-wheel-part]")]);
        part.detailLabel.hidden = !part.segments.some(node => node.dataset.wheelPart !== "tire");
      }
    }
    for (const fieldset of fieldsets) fieldset.hidden = !fieldset.querySelector("label:not([hidden])");
    panel.hidden = fieldsets.every(fieldset => fieldset.hidden);
    bareFrame.hidden = !parts.some(part => part.keepForFrame && part.nodes.length);
    applyAll();
    setReady(ready);
  }

  function resetProfile(profile) {
    profile.hidden.clear();
    profile.wheelDetails.clear();
    applyDefaultGrid(profile.hidden);
  }

  bareFrame.addEventListener("click", () => {
    const {hidden} = activeProfile();
    for (const {selector, reference, keepForFrame} of parts) {
      if (reference) continue;
      if (keepForFrame) hidden.delete(selector);
      else hidden.add(selector);
    }
    applyAll();
    status.textContent = "Preset Telaio e forcella applicato.";
  });

  reset.addEventListener("click", () => {
    resetProfile(shared);
    for (const profile of separateProfiles.values()) resetProfile(profile);
    applyAll();
    status.textContent = "Visibilità predefinita ripristinata in tutte le viste.";
  });

  return {
    render,
    setReady,
    setDefaultGrid(visible) {
      if (defaultGrid === visible) return;
      defaultGrid = visible;
      applyDefaultGrid(shared.hidden);
      for (const profile of separateProfiles.values()) applyDefaultGrid(profile.hidden);
      applyAll();
    },
    setWheelVisible: (position, visible) => setPartVisible(wheels.get(position), visible),
  };
}
