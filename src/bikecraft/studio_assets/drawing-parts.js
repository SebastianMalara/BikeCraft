const gridSelector = 'rect[fill="url(#bike-grid)"]';
const partGroups = [
  ["Telaio", [
    ["top-tube", "Tubo orizzontale", '[data-tube="top_tube"], [data-artwork-tube="top_tube"]'],
    ["down-tube", "Tubo obliquo", '[data-tube="down_tube"], [data-artwork-tube="down_tube"]'],
    ["seat-tube", "Piantone", '[data-tube="seat_tube"], [data-artwork-tube="seat_tube"]'],
    ["head-tube", "Tubo sterzo", '[data-view-part="head_tube"], [data-artwork-tube="head_tube"]'],
    ["bb-shell", "Scatola movimento", '[data-view-part="bb_shell"]'],
    ["seat-stays", "Foderi alti", '[data-view-part="seat_stays"]'],
    ["chain-stays", "Foderi bassi", '[data-view-part="chain_stays"]'],
    ["seat-left", "Fodero alto sinistro", '[data-rear-part="seat_left"]'],
    ["seat-drive", "Fodero alto destro", '[data-rear-part="seat_drive"]'],
    ["chain-left", "Fodero basso sinistro", '[data-rear-part="chain_left"]'],
    ["chain-drive", "Fodero basso destro", '[data-rear-part="chain_drive"]'],
    ["dropout-left", "Forcellino sinistro", '[data-rear-part="dropout_left"]'],
    ["dropout-drive", "Forcellino destro", '[data-rear-part="dropout_drive"]'],
    ["bridges", "Ponticelli", '[data-rear-part="seat_bridge"], [data-rear-part="chain_bridge"]'],
    ["extra-tubes", "Tubi aggiuntivi", "[data-extra-tube]"],
  ]],
  ["Ruote", [
    ["front-wheel", "Ruota anteriore", '[data-wheel="wheel.front"]', "front"],
    ["rear-wheel", "Ruota posteriore", '[data-wheel="wheel.rear"]', "rear"],
  ]],
  ["Avantreno e seduta", [
    ["fork", "Forcella", '[data-component="fork"], [data-view-part="fork"]'],
    ["headset", "Serie sterzo", '[data-component="headset"]'],
    ["stem", "Attacco manubrio", '[data-component="stem"]'],
    ["handlebar", "Manubrio", '[data-component="handlebar"]'],
    ["saddle", "Sella", '[data-seating="saddle"]'],
    ["seatpost", "Reggisella", '[data-seating="post"]'],
  ]],
  ["Trasmissione e freni", [
    ["crankset", "Guarnitura", '[data-drivetrain="crankset"]'],
    ["cassette", "Cassetta", '[data-drivetrain="cassette"]'],
    ["front-derailleur", "Deragliatore", '[data-drivetrain="front-derailleur"]'],
    ["rear-derailleur", "Cambio", '[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])'],
    ["chain", "Catena", '[data-drivetrain-part="chain_route"]'],
    ["pedals", "Pedali", '[data-drivetrain="pedals"]'],
    ["front-brake", "Freno anteriore", '[data-brake="front"]'],
    ["rear-brake", "Freno posteriore", '[data-brake="rear"]'],
  ]],
  ["Accessori", [
    ["accessories", "Attacchi e accessori", "[data-accessory]"],
    ["front-fender", "Parafango anteriore", '[data-fender="front"]'],
    ["rear-fender", "Parafango posteriore", '[data-fender="rear"]'],
    ["rack", "Portapacchi", "[data-rack]"],
    ["pump", "Pompa", "[data-pump]"],
    ["cargo", "Carico", "[data-cargo]"],
    ["cables", "Cavi e guide", "[data-cable-guide], [data-cable-route]"],
  ]],
  ["Riferimenti", [
    ["grid", "Griglia", gridSelector],
    ["dimensions", "Quote geometriche", '[data-view-part="dimensions"], [data-rear-measure]'],
    ["annotations", "Quote e note aggiunte", "[data-drawing-annotations]"],
    ["handles", "Maniglie", "[data-drag]"],
  ]],
];

const wheelModes = [
  ["complete", "Completa"],
  ["rim", "Gomma e cerchio"],
  ["tire", "Solo pneumatico"],
];
const partIds = new Set(partGroups.flatMap(([, entries]) => entries.map(([id]) => id)));
const planViews = ["top", "cockpit"];

function snapshotProfile(profile) {
  return {hidden: [...profile.hidden].sort(), wheels: Object.fromEntries(profile.wheelDetails)};
}

function readProfile(data, separate = false) {
  const allowed = separate ? ["hidden", "wheels", "enabled"] : ["hidden", "wheels"];
  if (!hasOnlyKeys(data, allowed) ||
      !Array.isArray(data.hidden) || data.hidden.some(id => !partIds.has(id)) ||
      new Set(data.hidden).size !== data.hidden.length ||
      !hasOnlyKeys(data.wheels, ["front", "rear"]) ||
      Object.values(data.wheels).some(value => !wheelModes.some(([mode]) => mode === value)) ||
      (separate && typeof data.enabled !== "boolean")) {
    throw new Error("Il template contiene un profilo di visibilità non valido.");
  }
  return {hidden: new Set(data.hidden), wheelDetails: new Map(Object.entries(data.wheels))};
}

function hasOnlyKeys(value, keys) {
  return value !== null && typeof value === "object" && !Array.isArray(value) &&
    Object.keys(value).every(key => keys.includes(key));
}

export function bindDrawingParts(drawing, panel, applyWheels) {
  const parts = [];
  const wheels = new Map();
  let shared = {hidden: new Set(), wheelDetails: new Map()};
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
    for (const [id, name, selector, wheel] of entries) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      label.append(input, name);
      fieldset.append(label);
      const part = {id, selector, wheel, input, label, nodes: [],
        reference: groupName === "Riferimenti", keepForFrame: groupName === "Telaio" || id === "fork"};
      parts.push(part);
      if (wheel) {
        const detailLabel = document.createElement("label");
        detailLabel.className = "wheel-drawing-detail";
        detailLabel.textContent = wheel === "front" ? "Dettaglio anteriore" : "Dettaglio posteriore";
        const detail = document.createElement("select");
        for (const [value, text] of wheelModes) {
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

  function apply({id, input, nodes}) {
    input.checked = !activeProfile().hidden.has(id);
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
      part.input.checked = !activeProfile().hidden.has(part.id);
      visibility[position] = part.input.checked;
      applyWheelDetail(part);
    }
    applyWheels(visibility);
  }

  function setPartVisible(part, visible) {
    status.textContent = "";
    if (visible) activeProfile().hidden.delete(part.id);
    else activeProfile().hidden.add(part.id);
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
    if (defaultGrid) filters.delete("grid");
    else filters.add("grid");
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
    for (const {id, reference, keepForFrame} of parts) {
      if (reference) continue;
      if (keepForFrame) hidden.delete(id);
      else hidden.add(id);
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

  function snapshot() {
    const data = {shared: snapshotProfile(shared)};
    for (const [name, profile] of separateProfiles) {
      data[name] = {...snapshotProfile(profile), enabled: separatedViews.has(name)};
    }
    return data;
  }

  function restore(data) {
    if (!hasOnlyKeys(data, ["shared", ...planViews])) {
      throw new Error("Il template contiene una proiezione di visibilità non valida.");
    }
    const nextShared = readProfile(data.shared);
    const nextSeparate = planViews.filter(name => Object.hasOwn(data, name))
      .map(name => [name, readProfile(data[name], true)]);
    shared = nextShared;
    separateProfiles.clear();
    separatedViews.clear();
    for (const [name, profile] of nextSeparate) {
      separateProfiles.set(name, profile);
      if (data[name].enabled) separatedViews.add(name);
    }
    separate.checked = separatedViews.has(view);
    applyAll();
  }

  return {
    render,
    setReady,
    snapshot,
    restore,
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
