import {bindAriaLabel, bindMessage, localizedOption, text} from "./i18n.js";
import {positionHeadsetTarget} from "./component-inspector.js";

const gridSelector = 'rect[fill="url(#bike-grid)"]';
const partGroups = [
  ["frame", [
    ["top-tube", '[data-tube="top_tube"], [data-artwork-tube="top_tube"]'],
    ["down-tube", '[data-tube="down_tube"], [data-artwork-tube="down_tube"]'],
    ["seat-tube", '[data-tube="seat_tube"], [data-artwork-tube="seat_tube"]'],
    ["head-tube", '[data-view-part="head_tube"], [data-artwork-tube="head_tube"]'],
    ["bb-shell", '[data-view-part="bb_shell"]'],
    ["seat-stays", '[data-view-part="seat_stays"]'],
    ["chain-stays", '[data-view-part="chain_stays"]'],
    ["seat-left", '[data-rear-part="seat_left"], [data-proxy-stay="seatstay_left"]'],
    ["seat-drive", '[data-rear-part="seat_drive"], [data-proxy-stay="seatstay_drive"]'],
    ["chain-left", '[data-rear-part="chain_left"], [data-proxy-stay="chainstay_left"]'],
    ["chain-drive", '[data-rear-part="chain_drive"], [data-proxy-stay="chainstay_drive"]'],
    ["dropout-left", '[data-rear-part="dropout_left"]'],
    ["dropout-drive", '[data-rear-part="dropout_drive"]'],
    ["bridges", '[data-rear-part="seat_bridge"], [data-rear-part="chain_bridge"]'],
    ["extra-tubes", "[data-extra-tube]"],
  ]],
  ["wheels", [
    ["front-wheel", '[data-wheel="wheel.front"]', "front"],
    ["rear-wheel", '[data-wheel="wheel.rear"]', "rear"],
  ]],
  ["front", [
    ["fork", '[data-component="fork"], [data-view-part="fork"]'],
    ["headset", '[data-component="headset"]'],
    ["stem", '[data-component="stem"]'],
    ["handlebar", '[data-component="handlebar"]'],
    ["saddle", '[data-seating="saddle"]'],
    ["seatpost", '[data-seating="post"]'],
  ]],
  ["drive", [
    ["crankset", '[data-drivetrain="crankset"]'],
    ["cassette", '[data-drivetrain="cassette"]'],
    ["front-derailleur", '[data-drivetrain="front-derailleur"]'],
    ["rear-derailleur", '[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])'],
    ["chain", '[data-drivetrain-part="chain_route"]'],
    ["pedals", '[data-drivetrain="pedals"]'],
    ["front-brake", '[data-brake="front"]'],
    ["rear-brake", '[data-brake="rear"]'],
  ]],
  ["accessories", [
    ["accessories", "[data-accessory]"],
    ["front-fender", '[data-fender="front"]'],
    ["rear-fender", '[data-fender="rear"]'],
    ["rack", "[data-rack]"],
    ["pump", "[data-pump]"],
    ["cargo", "[data-cargo]"],
    ["cables", "[data-cable-guide], [data-cable-route]"],
  ]],
  ["references", [
    ["rider", "[data-rider]"],
    ["grid", gridSelector],
    ["dimensions", '[data-view-part="dimensions"], [data-rear-measure]'],
    ["annotations", "[data-drawing-annotations]"],
    ["handles", "[data-drag], [data-handle-leader]"],
  ]],
];

const wheelModes = ["complete", "rim", "tire"];
const partIds = new Set(partGroups.flatMap(([, entries]) => entries.map(([id]) => id)));
const planViews = ["top", "seat_plan", "cockpit"];
const defaultsKey = "bikecraft:visibility-defaults:v1";

function snapshotProfile(profile) {
  return {hidden: [...profile.hidden].sort(), wheels: Object.fromEntries(profile.wheelDetails)};
}

function readProfile(data, separate = false) {
  const allowed = separate ? ["hidden", "wheels", "enabled"] : ["hidden", "wheels"];
  if (!hasOnlyKeys(data, allowed) ||
      !Array.isArray(data.hidden) || data.hidden.some(id => !partIds.has(id)) ||
      new Set(data.hidden).size !== data.hidden.length ||
      !hasOnlyKeys(data.wheels, ["front", "rear"]) ||
      Object.values(data.wheels).some(value => !wheelModes.includes(value)) ||
      (separate && typeof data.enabled !== "boolean")) {
    throw new Error(text("drawingLayers.invalidProfile"));
  }
  return {hidden: new Set(data.hidden), wheelDetails: new Map(Object.entries(data.wheels))};
}

function hasOnlyKeys(value, keys) {
  return value !== null && typeof value === "object" && !Array.isArray(value) &&
    Object.keys(value).every(key => keys.includes(key));
}

export function bindDrawingParts(drawing, panel, applyWheels, onVisibilityChange) {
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
  const saveDefaults = panel.querySelector("#drawing-parts-save-defaults");
  const removeDefaults = panel.querySelector("#drawing-parts-remove-defaults");
  const status = panel.querySelector("#drawing-parts-status");
  const groups = panel.querySelector(".drawing-part-groups");
  const overlayHint = panel.querySelector("#drawing-parts-overlay-hint");
  const fieldsets = [];
  let ready = false;
  let hasDefaults = false;
  let defaultGrid = drawing.dataset.grid !== "hide";
  for (const [group, entries] of partGroups) {
    const fieldset = document.createElement("fieldset");
    const legend = document.createElement("legend");
    bindMessage(legend, "drawingLayers.group." + group);
    fieldset.append(legend);
    groups.append(fieldset);
    fieldsets.push(fieldset);
    for (const [id, selector, wheel] of entries) {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      const labelKey = id === "rider" ? "rider.title" : "drawingLayers.part." + id;
      label.append(input, text(labelKey));
      bindMessage(label, labelKey);
      fieldset.append(label);
      const part = {id, selector, wheel, input, label, nodes: [],
        reference: group === "references", keepForFrame: group === "frame" || id === "fork"};
      parts.push(part);
      if (wheel) {
        const detailLabel = document.createElement("label");
        detailLabel.className = "wheel-drawing-detail";
        const key = "drawingLayers.detail." + wheel;
        bindMessage(detailLabel, key);
        const detail = document.createElement("select");
        bindAriaLabel(detail, key);
        for (const mode of wheelModes) detail.add(localizedOption("drawingLayers.wheel." + mode, mode));
        detailLabel.append(detail);
        fieldset.append(detailLabel);
        Object.assign(part, {detail, detailLabel, segments: []});
        wheels.set(wheel, part);
        detail.addEventListener("change", () => {
          bindMessage(status, null);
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
    if (id === "headset" && input.checked) {
      const svg = drawing.querySelector("svg");
      if (svg) positionHeadsetTarget(svg);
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
    bindMessage(status, null);
    if (visible) activeProfile().hidden.delete(part.id);
    else activeProfile().hidden.add(part.id);
    if (part.wheel) syncVisibility();
    else apply(part);
    onVisibilityChange?.();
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
    bindMessage(status, null);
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
    saveDefaults.disabled = !ready;
    removeDefaults.disabled = !ready || !hasDefaults;
  }

  function applyDefaultGrid(filters) {
    if (defaultGrid) filters.delete("grid");
    else filters.add("grid");
  }

  function render(nextView, resetInputs) {
    view = nextView;
    bindMessage(status, null);
    if (resetInputs) {
      resetProfile(shared);
      separateProfiles.clear();
      separatedViews.clear();
      loadDefaults();
    }
    separateRow.hidden = view === "side";
    bindMessage(separateName, view === "cockpit" ? "drawingLayers.separateCockpit" : "drawing.partsSeparate");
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
    bindMessage(status, "drawingLayers.frameApplied");
    onVisibilityChange?.();
  });

  reset.addEventListener("click", () => {
    resetProfile(shared);
    for (const profile of separateProfiles.values()) resetProfile(profile);
    applyAll();
    bindMessage(status, "drawingLayers.reset");
    onVisibilityChange?.();
  });

  function snapshot() {
    const data = {shared: snapshotProfile(shared)};
    for (const [name, profile] of separateProfiles) {
      data[name] = {...snapshotProfile(profile), enabled: separatedViews.has(name)};
    }
    return data;
  }

  function restoreProfiles(data) {
    if (!hasOnlyKeys(data, ["shared", ...planViews])) {
      throw new Error(text("drawingLayers.invalidView"));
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
  }

  function restore(data) {
    restoreProfiles(data);
    separate.checked = separatedViews.has(view);
    applyAll();
  }

  function loadDefaults() {
    hasDefaults = false;
    try {
      const saved = localStorage.getItem(defaultsKey);
      if (saved === null) return;
      hasDefaults = true;
      const template = JSON.parse(saved);
      if (template?.template_version !== 1 || template.kind !== "visibility") {
        throw new Error(text("drawingLayers.invalidView"));
      }
      restoreProfiles(template.data);
    } catch {
      bindMessage(status, "drawingLayers.defaults.unreadable");
    }
  }

  saveDefaults.addEventListener("click", () => {
    try {
      localStorage.setItem(defaultsKey, JSON.stringify({template_version:1, kind:"visibility", data:snapshot()}));
      hasDefaults = true;
      removeDefaults.disabled = false;
      bindMessage(status, "drawingLayers.defaults.saved");
    } catch {
      bindMessage(status, "drawingLayers.defaults.saveError");
    }
  });

  removeDefaults.addEventListener("click", () => {
    try {
      localStorage.removeItem(defaultsKey);
      hasDefaults = false;
      saveDefaults.focus();
      removeDefaults.disabled = true;
      bindMessage(status, "drawingLayers.defaults.removed");
    } catch {
      bindMessage(status, "drawingLayers.defaults.removeError");
    }
  });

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
    isPartHidden: id => activeProfile().hidden.has(id),
    setPartVisibleById: (id, visible) => {
      const part = parts.find(entry => entry.id === id);
      if (part) setPartVisible(part, visible);
    },
  };
}
