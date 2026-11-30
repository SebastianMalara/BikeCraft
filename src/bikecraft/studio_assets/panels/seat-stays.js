import {bindMessage, localizedOption} from "../i18n.js";
import {measureField} from "./diagram.js";

import {populateBendFields} from "../rear-triangle.js";
import {catalogStayControls} from "./catalog-stay.js";

function bendControls(context, side, family) {
  const {content, rearTriangle, applyBends} = context;
  const details = document.createElement("details");
  details.className = "advanced-controls";
  details.id = family + "-stay-bends";
  const title = document.createElement("summary");
  bindMessage(title, "rear.stay.bends");
  const apply = document.createElement("button");
  apply.type = "button";
  bindMessage(apply, "rear.apply");
  const error = document.createElement("p");
  error.setAttribute("role", "alert");
  const rows = document.createElement("div");
  details.append(title, rows, apply, error);
  content.append(details);
  // Keep unfinished numeric edits when switching between the two sides.
  const drafts = new Map();
  let current, ready, activeDraft;
  function sync() {
    if (!current) return;
    const role = side.value;
    const bends = current.effective_geometry.rear_triangle?.stays[role].bends ?? [];
    details.hidden = !bends.length;
    const basis = JSON.stringify(bends);
    let draft = drafts.get(role);
    if (!draft || draft.basis !== basis) {
      const groups = bends.map((bend, index) => {
        const group = document.createElement("fieldset");
        const legend = document.createElement("legend");
        bindMessage(legend, "rear.stay.bend", {index:index+1});
        const grid = document.createElement("div");
        grid.className = "input-grid";
        group.append(legend, grid);
        return {group, fields:populateBendFields(grid, bend)};
      });
      draft = {basis, groups};
      drafts.set(role, draft);
    }
    if (activeDraft !== draft) {
      rows.replaceChildren(...draft.groups.map(row => row.group));
      activeDraft = draft;
      error.textContent = "";
    }
    const locked = !ready || current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
    apply.disabled = locked;
    for (const {group} of draft.groups) group.disabled = locked;
  }
  for (const event of ["input", "change"]) rows.addEventListener(event, e => e.stopPropagation());
  apply.addEventListener("click", async () => {
    const role = side.value;
    const bends = structuredClone(current.effective_geometry.rear_triangle.stays[role].bends);
    for (const [i,{fields}] of activeDraft.groups.entries()) {
      for (const [key, field] of fields) {
        if (!field.reportValidity()) return;
        const v = field.valueAsNumber;
        if (key !== "fraction") bends[i][key] = v;
        else if (v !== bends[i].fraction * 100) bends[i].fraction = v / 100;
      }
    }
    error.textContent = "";
    await applyBends(role.replace("_", "stay_"), {set_bends:bends}, failure => {
      error.textContent = rearTriangle.errorMessage(failure);
    }, current.document);
  });
  side.addEventListener("change", sync);
  return {
    update(value, reset) { current = value; if (reset) drafts.clear(); sync(); },
    setReady(value) { ready = value; sync(); },
    sync,
  };
}

// Both cards edit the same four-member rear-triangle transaction as the full editor.
export function prepareStayCard(context, family) {
  const {content, rearTriangle, applySection, advanced, refreshDiagrams} = context;
  const id = family + "-stay-";
  const grid = document.createElement("div");
  grid.className = "input-grid";
  const sideLabel = document.createElement("label");
  bindMessage(sideLabel, "rear.member");
  const side = document.createElement("select");
  side.id = id + "side";
  for (const suffix of ["drive", "left"]) {
    const role = family + "_" + suffix;
    side.append(localizedOption("rear.part." + role, role));
  }
  sideLabel.append(side);
  grid.append(sideLabel);
  const run = measureField(grid, id + "run", "frame.run");
  const rise = measureField(grid, id + "rise", "frame.rise");
  const spread = measureField(grid, id + "spread", "frame.spread");
  const diameter = measureField(grid, id + "diameter", "rear.field.stayDiameter", false);
  const wall = measureField(grid, id + "wall", "rear.field.stayWall", false);
  const drop = measureField(grid, id + "drop", "geometry.field.bb_drop");
  const spacing = family === "seat" ? measureField(grid, id + "spacing", "geometry.field.rear_old") : null;
  const apply = document.createElement("button"), edit = document.createElement("button");
  apply.type = edit.type = "button";
  bindMessage(apply, "frame.sectionEdit");
  bindMessage(edit, "rear.configure");
  edit.id = id + "edit";
  const bridge = document.createElement("button");
  bridge.type = "button";
  bindMessage(bridge, "rear.part." + family + "_bridge");
  bridge.id = id + "bridge";
  const alert = document.createElement("p");
  alert.className = "dialog-error";
  alert.setAttribute("role", "alert");
  alert.hidden = true;
  content.prepend(grid);
  content.append(apply, alert, edit, bridge);
  let clearance;
  if (family === "seat") {
    clearance = document.createElement("details");
    clearance.id = "seat-stay-clearance";
    clearance.className = "advanced-controls";
    const title = document.createElement("summary"), help = document.createElement("p");
    bindMessage(title, "rear.clearance.title");
    bindMessage(help, "rear.clearance.help");
    clearance.append(title, help, document.createElement("dl"));
    content.append(clearance);
  }
  let tire, ring;
  if (advanced) {
    const gaps = document.createElement("div");
    gaps.className = "input-grid";
    tire = measureField(gaps, id + "tire", "frame.tireGap");
    ring = measureField(gaps, id + "ring", "frame.ringGap");
    advanced.append(gaps);
  }
  function showBound(field, rows) {
    const bounds = rows.map(row => row.lower_mm).filter(Number.isFinite);
    field.hidden = field.parentElement.hidden = !bounds.length;
    field.value = bounds.length ? Math.floor(Math.min(...bounds) * 100) / 100 : "";
  }
  const drafts = new Map();
  let current, ready = false;
  function sync() {
    if (!current) return;
    const stay = current.rear_triangle?.stays[side.value];
    if (tire) {
      const rows = current.rear_triangle?.clearance?.rows.filter(row => row.stay_id === side.value) ?? [];
      showBound(tire, rows.filter(row => row.target_kind === "tire"));
      showBound(ring, rows.filter(row => row.target_kind === "sprocket_outer_envelope" && row.target_id.startsWith("chainring_")));
    }
    const locked = !ready || current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
    for (const field of [run, rise, spread, diameter, wall]) {
      field.parentElement.hidden = !stay;
      field.hidden = !stay;
    }
    apply.hidden = !stay;
    apply.disabled = diameter.readOnly = wall.readOnly = locked;
    bridge.disabled = edit.disabled = document.getElementById("configure-rear-triangle").disabled;
    drop.value = Number(current.ground_controls.bb_drop.toFixed(1));
    if (spacing) spacing.value = current.effective_geometry.rear_old;
    if (stay) {
      const projections = stay.end_mm.map((v, i) => Math.abs(v - stay.start_mm[i]));
      [run, spread, rise].forEach((field, i) => { field.value = Number(projections[i].toFixed(2)); });
      const draft = drafts.get(side.value);
      const valid = draft && draft.baseDiameter === stay.diameter_mm && draft.baseWall === stay.wall_mm;
      diameter.value = valid ? draft.diameter : stay.diameter_mm;
      wall.value = valid ? draft.wall : stay.wall_mm;
      if (!valid) drafts.delete(side.value);
    }
  }
  grid.addEventListener("input", event => {
    event.stopPropagation();
    if (event.target !== diameter && event.target !== wall) return;
    const stay = current.rear_triangle.stays[side.value];
    drafts.set(side.value, {baseDiameter:stay.diameter_mm, baseWall:stay.wall_mm, diameter:diameter.value, wall:wall.value});
    alert.hidden = true;
  });
  bridge.addEventListener("click", () => {
    rearTriangle.select(family + "_bridge");
    rearTriangle.open(bridge);
  });
  side.addEventListener("change", () => {
    alert.hidden = true;
    rearTriangle.select(side.value);
    if (clearance) rearTriangle.renderClearance(side.value, clearance);
    sync();
    refreshDiagrams();
  });
  edit.addEventListener("click", () => {
    rearTriangle.select(side.value);
    rearTriangle.open(edit);
  });
  apply.addEventListener("click", async () => {
    const d = diameter.valueAsNumber, w = wall.valueAsNumber;
    const input = !Number.isFinite(d) || d < 2 || d > 80 ? diameter
      : !Number.isFinite(w) || w <= 0 || w > 20 || w * 2 >= d ? wall : null;
    if (input) {
      alert.hidden = false;
      bindMessage(alert, input === wall ? "frame.sectionError" : "rear.error.stayDimensions");
      input.focus();
      return;
    }
    const snapshot = current.document;
    const config = structuredClone((snapshot.frame ?? snapshot).geometry.rear_triangle);
    Object.assign(config.stays[side.value], {diameter_mm:d, wall_mm:w});
    alert.removeAttribute("data-l10n");
    if (await applySection(snapshot, config, error => {
      alert.hidden = false;
      alert.textContent = rearTriangle.errorMessage(error);
      diameter.focus();
    })) {
      drafts.delete(side.value);
      alert.hidden = true;
    }
  });
  const catalog = catalogStayControls(context, side, family);
  const bends = bendControls(context, side, family);
  return {
    update(result, reset) {
      bends.update(result, reset);
      catalog.update(result, reset);
      current = result;
      if (reset) {
        drafts.clear();
        alert.hidden = true;
        side.selectedIndex = 0;
      }
      if (clearance) rearTriangle.renderClearance(side.value, clearance);
      sync();
    },
    refreshLanguage() {
      if (clearance) rearTriangle.renderClearance(side.value, clearance);
    },
    setReady(value) { ready = value; sync(); bends.setReady(value); catalog.setReady(value); },
    select(role) {
      if (role === family + "_left" || role === family + "_drive") side.value = role;
      if (clearance) rearTriangle.renderClearance(role, clearance);
      sync();
      bends.sync();
      catalog.sync();
      refreshDiagrams();
    },
  };
}

export function sectionDiagram(mount, family) {
  return {mount, description:"frame.section",
    parts:["M121 76 a39 39 0 1 0 78 0 a39 39 0 1 0 -78 0 Z M132 76 a28 28 0 1 0 56 0 a28 28 0 1 0 -56 0 Z"],
    guides:"M121 76 V22 M199 76 V22",
    fields:[
      [family + "-stay-diameter", "M121 24 H199 M121 20 v8 M199 20 v8", 160, 24],
      [family + "-stay-wall", "M182 94 l8 7 l22 16 H226", 238, 117],
    ]};
}
const mount = "#panel-seat-stays > .section-content";
export const seatStays = {
  id:"panel-seat-stays", copy:"frame.seatStays", icon:"seat-stays", format:"wide", diagramSelector:true,
  prepare: context => prepareStayCard(context, "seat"),
  diagrams:[{mount, description:"frame.side",
    parts:[
      "M49 101 L143 116 L144 122 L48 107 Z", "M146 117 L124 42 L133 39 L157 119 Z",
      "M46 99 L127 60 L131 66 L49 110 Z", "M127 43 H236 V50 H129 Z",
      "M58 103 a10 10 0 1 1 -20 0 a10 10 0 1 1 20 0 Z M51 103 a3 3 0 1 1 -6 0 a3 3 0 1 1 6 0 Z",
    ], guides:"M48 99 V23 M129 63 V23 M129 63 H189 M48 103 H239 M150 119 H239",
    fields:[
      ["field-seat_stay_drop","M111 47 l5 17 M107 48 l8 -2 M112 65 l8 -2",101,55],
      ["seat-stay-run","M48 24 H129 M48 20 v8 M129 20 v8",86,24],
      ["seat-stay-rise","M183 63 V103 M179 63 h8 M179 103 h8",183,81],
      ["seat-stay-drop","M237 103 V119 M233 103 h8 M233 119 h8",251,111],
    ]}, {mount, description:"frame.plan",
    parts:["M60 30 L220 67 L218 76 L57 39 Z","M57 112 L218 77 L220 86 L60 121 Z",
      "M55 26 h11 v17 H55 Z M55 108 h11 v17 H55 Z","M230 76 a12 12 0 1 1 -24 0 a12 12 0 1 1 24 0 Z"],
    guides:"M47 76 H250 M59 35 H251 M62 116 H33 M62 35 H33 M220 70 H251",
    fields:[
      ["seat-stay-spacing","M35 35 V116 M31 35 h8 M31 116 h8",35,74],
      ["seat-stay-spread","M248 35 V70 M244 35 h8 M244 70 h8",248,52],
    ]}, sectionDiagram(mount, "seat")],
};

export function bridgeDiagram(role) {
  const value = (key, path, x, y) => ['[data-rear-value="' + key + '"]', path, x, y];
  return {id:"rear-editor-" + role, diagrams:[{
    description:"rear.part." + role,
    parts:["M42 102 L127 39 L133 45 L46 110 Z", "M47 104 L158 65 L161 71 L49 113 Z",
      "M104 59 Q108 51 117 55 L138 65 Q141 66 140 73 L132 77 L109 65 Z",
      "M199 75 a27 21 0 1 0 54 0 a27 21 0 1 0 -54 0 Z M207 75 a19 14 0 1 0 38 0 a19 14 0 1 0 -38 0 Z"],
    fields:[
      value("from_dropout_mm","M39 93 L108 40 M36 90 l6 6 M105 37 l6 6",71,67),
      value("axle_to_center_xz_mm","M45 106 L110 59 M42 103 l6 6 M107 56 l6 6",72,78),
      value("axle_to_hole_face_xz_mm","M45 106 L114 55 M42 103 l6 6 M111 52 l6 6",74,77),
      value("diameter_mm","M199 41 H253 M199 37 v8 M253 37 v8",226,41),
      value("wall_mm","M207 79 l-8 3 l-13 17",182,108),
      value("normal_diameter_mm","M272 54 V96 M268 54 h8 M268 96 h8",272,75),
      value("rise_mm","M122 50 V59 M118 50 h8 M118 59 h8 l16 -18",150,36),
      value("drive_offset_mm","M127 87 L140 83 M126 83 l2 8 M139 79 l2 8 l14 10",155,107),
    ],
  }]};
}
seatStays.editorDiagrams = [bridgeDiagram("seat_bridge")];
