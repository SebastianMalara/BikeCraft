import {bindMessage, number, text} from "./i18n.js";

const svgNS = "http://www.w3.org/2000/svg";
const preference = "bikecraft.drawing.standardDimensions";
const field = "geometry.field.";
const labels = {
  effective_top_tube: ["ETT", "drawing.standardDimensions.virtualTop"],
  top_tube: ["TT", "drawing.standardDimensions.topChord"],
  stack: ["Stack", field + "stack"],
  reach: ["Reach", field + "reach"],
  seat_length: ["ST", field + "seat_length"],
  head_length: ["HT", field + "head_length"],
  lower_headset_stack: ["LHS", field + "lower_headset_stack"],
  fork_length: ["A-C", field + "fork_length"],
  fork_offset: ["Rake", field + "fork_offset"],
  bb_drop: ["BBD", field + "bb_drop", "drop"],
  chainstay: ["CS", field + "chainstay", "stay"],
  wheelbase: ["WB", "drawing.standardDimensions.wheelbase", "wheelbase"],
  front_center: ["FC", field + "front_center", "front-center"],
  trail: ["Trail", "metrics.trail", "ground-trail"],
  seat_angle: ["SA", field + "seat_angle"],
  head_angle: ["HA", field + "head_angle", "ground-head-angle"],
};
const groups = {
  fit: ["stack", "reach", "effective_top_tube", "seat_angle"],
  frame: ["top_tube", "seat_length", "bb_drop", "chainstay", "wheelbase"],
  frontEnd: ["head_length", "head_angle", "lower_headset_stack", "fork_length", "fork_offset", "front_center", "trail"],
};
const memberEdits = {
  top_tube: {length:"top_tube"},
  seat_tube: {length:"seat_length", angle:"seat_angle"},
  head_tube: {length:"head_length", angle:"head_angle"},
  fork: {fork_length:"fork_length", fork_offset:"fork_offset"},
  headset: {lower_headset_stack:"lower_headset_stack"},
};
const phoneKeys = new Set(["stack", "reach", "bb_drop", "wheelbase", "seat_angle", "head_angle"]);
const measureContext = document.createElement("canvas").getContext("2d");
// Readings follow the "Larger editor text" preference (12 → 15 CSS px); the model
// scale is unchanged and the placement below keeps them clear of each other.
const readingSize = () => document.documentElement.dataset.largeText === "true"
  ? {font:15, height:23, baseline:16.5} : {font:12, height:19, baseline:13.5};

export const standardCode = id => labels[id][0];

export function standardDimensionEdit(member, key, fallback) {
  const id = memberEdits[member]?.[key];
  return {id, label:id ? text(labels[id][1]) : fallback};
}

function codeLabel(id, code) {
  const label = document.createElement("span");
  label.dataset.standardDimensionCode = id;
  label.textContent = code;
  return label;
}

function svgElement(tag, attributes = {}) {
  const node = document.createElementNS(svgNS, tag);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  return node;
}

function datumPair(kind, a, b) {
  return {kind, anchors:[{kind:"datum", datum:a}, {kind:"datum", datum:b}]};
}

function standardReadings(result, svg) {
  const g = result.ground_controls;
  const spec = result.effective_geometry;
  const metrics = result.metrics;
  const points = result.ground_points;
  const xy = key => points?.[key] && [points[key][0], -points[key][2]];
  const bb = xy("bb"), head = xy("head_top"), lower = xy("head_bottom"), seat = xy("seat_top");
  let rear = xy("rear_axle"), front = xy("front_axle");
  const crown = xy("fork_crown");
  const row = (id, value, a, b, kind, lane, pair) => ({id, value, a, b, kind, lane, pair});
  if (result.reference_frame_controls) {
    // The old study draws its own coordinates and exposes a wheelbase. Its
    // ordinary preview controls belong to the reference frame.
    const hubs = [...svg.querySelectorAll("[data-special-wheel]")]
      .map(wheel => [Number(wheel.getAttribute("cx")), Number(wheel.getAttribute("cy"))])
      .sort((a, b) => a[0] - b[0]);
    [rear, front] = [hubs.at(0), hubs.at(-1)];
    return [row("wheelbase", metrics.wheelbase, rear, front, "horizontal", 75)];
  }
  if (![bb, head, lower, seat, rear, front, crown].every(Boolean)) return [];
  const chord = result.editable_parts?.top_tube?.side;
  const ground = metrics.bb_height_mm;
  const rakeLength = Math.hypot(head[0] - lower[0], head[1] - lower[1]);
  // Draw the witness perpendicular to the steering axis using the solved rake.
  const rake = [front[0] - (lower[1] - head[1]) / rakeLength * spec.fork_offset,
    front[1] + (lower[0] - head[0]) / rakeLength * spec.fork_offset];
  const cargo = Boolean(spec.front_cargo);
  const tandem = Boolean(spec.tandem_variant);
  return [
    row("wheelbase", metrics.wheelbase, rear, front, "horizontal", 155, datumPair("horizontal","rear_axle","front_axle")),
    row("stack", cargo || tandem ? null : g.stack, bb, head, "vertical", -115, datumPair("vertical","bb","head_top")),
    row("reach", cargo || tandem ? null : g.reach, bb, head, "horizontal", -62, datumPair("horizontal","bb","head_top")),
    row("bb_drop", g.bb_drop, bb, rear, "vertical", 18, datumPair("vertical","bb","rear_axle")),
    row("front_center", g.front_center, bb, front, "horizontal", 48, datumPair("horizontal","bb","front_axle")),
    row("chainstay", tandem ? null : spec.chainstay, rear, bb, "aligned", 26, datumPair("aligned","rear_axle","bb")),
    row("effective_top_tube", cargo || tandem ? null : g.effective_top_tube,
      [head[0] - g.effective_top_tube, head[1]], head, "horizontal", -38),
    row("top_tube", cargo || tandem ? null : chord?.length, chord?.points[0], chord?.points[1],
      "aligned", -32, datumPair("aligned","top_seat_joint","top_head_joint")),
    row("seat_length", spec.seat_length, bb, seat, "aligned", -93, datumPair("aligned","bb","seat_top")),
    row("head_length", spec.head_length, head, lower, "aligned", -46, datumPair("aligned","head_top","head_bottom")),
    row("lower_headset_stack", spec.lower_headset_stack, lower, crown, "aligned", -87, datumPair("aligned","head_bottom","fork_crown")),
    row("fork_length", spec.fork_length, crown, front, "aligned", -52, datumPair("aligned","fork_crown","front_axle")),
    row("fork_offset", spec.fork_offset, rake, front, "aligned", 29),
    row("trail", metrics.trail_mm, [front[0], ground], [front[0] + metrics.trail_mm, ground], "horizontal", -30),
    row("seat_angle", g.seat_angle, bb, seat, "angle", -65),
    row("head_angle", g.head_angle, lower, head, "angle", 78, datumPair("inclination","head_bottom","head_top")),
  ];
}

function sameReading(row, annotation) {
  const pair = row.pair;
  if (!pair || annotation.kind !== pair.kind || annotation.anchors.length !== 2) return false;
  const keys = annotation.anchors.map(a => a.kind === "datum" && a.datum);
  const [a, b] = pair.anchors.map(a => a.datum);
  return keys[0] === a && keys[1] === b || keys[0] === b && keys[1] === a;
}

const offset = ([x, y], [dx, dy], amount) => [x + dx * amount, y + dy * amount];
const gridStep = 22;
const sheetStep = 30;
const layoutLimit = 20;
const clamp = (value, min, max) => Math.max(min, Math.min(max, value));
const projectLayout = doc => (doc.frame ?? doc).dimension_layout ?? {};
const midpoint = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
const overlaps = (a, b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

function dimensionAxis(row, a, b) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const length = Math.hypot(dx, dy) || 1;
  if (row.kind === "horizontal") return [0, 1];
  if (row.kind === "vertical") return [1, 0];
  if (row.kind === "angle") {
    const bisector = [dx / length - 1, dy / length];
    const radius = Math.hypot(...bisector) || 1;
    return bisector.map(component => component / radius);
  }
  return [-dy / length, dx / length];
}

function laneDistance(row, a, b, lane) {
  // Linear distances are relative to the midpoint. The automatic lanes
  // start at the outermost anchor in the direction of their offset.
  if (row.kind === "horizontal") return lane + Math.sign(lane) * Math.abs(b[1] - a[1]) / 2;
  if (row.kind === "vertical") return lane + Math.sign(lane) * Math.abs(b[0] - a[0]) / 2;
  return lane;
}

function dimensionLine(row, a, b, distance, axis, step = 0) {
  const middle = midpoint(a, b);
  if (row.kind === "angle") {
    const radius = 26 + step * gridStep / 2;
    const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    const tip = offset(a, [(b[0] - a[0]) / length, (b[1] - a[1]) / length], radius);
    const start = [a[0] - radius, a[1]];
    const sweep = b[1] < a[1] ? 1 : 0;
    const grip = `M ${start} A ${radius},${radius} 0 0 ${sweep} ${tip}`;
    const connection = offset(a, axis, radius);
    return {path:grip, grip, connection,
      center:offset([a[0] + distance, a[1] - 22], axis, step * gridStep / 2)};
  }
  const actual = offset(middle, axis, distance);
  const start = row.kind === "horizontal" ? [a[0], actual[1]] :
    row.kind === "vertical" ? [actual[0], a[1]] : offset(a, axis, distance);
  const end = row.kind === "horizontal" ? [b[0], actual[1]] :
    row.kind === "vertical" ? [actual[0], b[1]] : offset(b, axis, distance);
  const tick = p => `M ${offset(p, axis, -3)} L ${offset(p, axis, 3)}`;
  return {path:`M ${a} L ${start} L ${end} L ${b} ${tick(start)} ${tick(end)}`,
    grip:`M ${start} L ${end}`, center:actual, connection:actual};
}

function drawStandards(svg, rows, narrow, activeDrag) {
  const readingsById = new Map();
  const focused = document.activeElement?.dataset.standardDimension;
  svg.querySelectorAll("[data-standard-dimension-layer]").forEach(el => el.remove());
  if (!rows.length) return readingsById;
  const matrix = svg.getScreenCTM();
  if (!matrix || !matrix.a) return readingsById;
  const canvas = svg.getBoundingClientRect();
  const scale = matrix.a;
  // Use CSS pixels for consistent text and spacing at fit, zoom and reflow.
  const point = ([x,y]) => [x * scale + matrix.e - canvas.left, y * scale + matrix.f - canvas.top];
  const transform = `translate(${(canvas.left - matrix.e) / scale} ${(canvas.top - matrix.f) / scale}) scale(${1 / scale})`;
  const layer = () => svgElement("g", {"data-standard-dimension-layer":"", "pointer-events":"none", transform});
  const lines = layer(), hitAreas = layer(), readings = layer();
  hitAreas.setAttribute("aria-hidden", "true");
  lines.setAttribute("aria-hidden","true");
  const grid = svg.querySelector('rect[fill="url(#bike-grid)"]');
  if (grid) grid.after(lines);
  else {
    const background = [...svg.children].find(el => el.matches("rect"));
    if (background) background.after(lines);
    else svg.prepend(lines);
  }
  const handle = svg.querySelector(":scope > [data-drag]");
  if (handle) handle.before(hitAreas);
  else svg.append(hitAreas);
  svg.append(readings);
  const blockers = [...svg.querySelectorAll("[data-studio-shade], [data-drag], [data-annotation] text, [data-view-part=dimensions] text, [data-special-part=load-envelope]")]
    .filter(el => el.getClientRects().length)
    .map(el => {
      const r = el.getBoundingClientRect();
      // Include tube stroke and the clearance needed to read a neighbouring label.
      const gap = el.matches('[data-studio-shade="stroke"]') ? Number(el.getAttribute("stroke-width")) * scale / 2 + 3 : 3;
      return {left:r.left - canvas.left - gap, right:r.right - canvas.left + gap,
        top:r.top - canvas.top - gap, bottom:r.bottom - canvas.top + gap};
    });
  const fit = box => box.left >= 5 && box.top >= 5 && box.right <= canvas.width - 5 &&
    box.bottom <= canvas.height - 5 && blockers.every(blocker => !overlaps(box, blocker));
  const size = readingSize();
  measureContext.font = `600 ${size.font}px system-ui`;
  for (const row of rows) {
    const angle = row.kind === "angle";
    const value = number(row.value, 1) + (angle ? "°" : "");
    const [code, message] = labels[row.id];
    const label = code + " " + value;
    const description = text(message) + " " + value + (angle ? "" : " mm");
    const width = Math.ceil(measureContext.measureText(label).width) + 10, height = size.height;
    const boxAt = ([x, y]) => ({left:x - width / 2, right:x + width / 2, top:y - height / 2, bottom:y + height / 2});
    const a = point(row.a), b = point(row.b);
    const lane = row.lane * (narrow ? .45 : 1);
    const distances = [0, 1, -1, 2, -2, 3, -3, 4, -4].map(step => lane + step * gridStep);
    distances.push(-lane, -lane + gridStep, -lane - gridStep);
    const axis = dimensionAxis(row, a, b);
    const base = laneDistance(row, a, b, lane);
    const spacing = angle ? gridStep / 2 : gridStep;
    const atStep = step => dimensionLine(row, a, b, angle ? lane : base + spacing * step, axis, step);
    const requested = activeDrag?.id === row.id ? activeDrag.step : row.step;
    let min = angle ? -1 : -layoutLimit, max = layoutLimit;
    // Keep at least the center of the grip reachable while moving it.
    const reachable = step => {
      const [x, y] = atStep(step).connection;
      return x >= 5 && x <= canvas.width - 5 && y >= 5 && y <= canvas.height - 5;
    };
    const visible = [];
    for (let step = min; step <= max; step++) {
      if (reachable(step)) visible.push(step);
    }
    if (visible.length) [min, max] = [visible[0], visible.at(-1)];
    const pinned = Number.isInteger(requested);
    const fixedStep = pinned ? clamp(requested, min, max) : 0;
    const candidates = pinned ? [[fixedStep, atStep(fixedStep)]] : distances.map(distance => {
      const actual = laneDistance(row, a, b, distance);
      return [angle ? 0 : Math.round((actual - base) / spacing), dimensionLine(row, a, b, actual, axis)];
    });
    let witness, step, box;
    for ([step, witness] of candidates) {
      for (const dx of [0, -35, 35, -75, 75]) {
        box = boxAt(offset(witness.center, [1, 0], dx));
        if (fit(box)) break;
        box = null;
      }
      if (box) break;
    }
    if (!box) {
      // Preserve the selected lane and put its value in the closest clear space.
      step = fixedStep;
      witness = atStep(step);
      const [x, y] = witness.center;
      const xs = new Set([x, width / 2 + 6, canvas.width - width / 2 - 6]);
      const ys = new Set([y, height / 2 + 6, canvas.height - height / 2 - 6]);
      for (const obstacle of blockers) {
        xs.add(clamp(obstacle.left - width / 2 - 1, width / 2 + 6, canvas.width - width / 2 - 6));
        xs.add(clamp(obstacle.right + width / 2 + 1, width / 2 + 6, canvas.width - width / 2 - 6));
        ys.add(clamp(obstacle.top - height / 2 - 1, height / 2 + 6, canvas.height - height / 2 - 6));
        ys.add(clamp(obstacle.bottom + height / 2 + 1, height / 2 + 6, canvas.height - height / 2 - 6));
      }
      let best = Infinity;
      for (const px of xs) {
        for (const py of ys) {
          const gap = (px - x) ** 2 + (py - y) ** 2;
          if (gap >= best) continue;
          const candidate = boxAt([px, py]);
          if (!fit(candidate)) continue;
          best = gap;
          box = candidate;
        }
      }
      if (!box && pinned) {
        box = boxAt([clamp(x, width / 2 + 5, canvas.width - width / 2 - 5),
          clamp(y, height / 2 + 5, canvas.height - height / 2 - 5)]);
      }
      if (!box) continue;
    }
    blockers.push({left:box.left - 4, right:box.right + 4, top:box.top - 4, bottom:box.bottom + 4});
    const location = [box.left + width / 2, box.top + height / 2];
    const leader = Math.hypot(location[0] - witness.center[0], location[1] - witness.center[1]) > 12 || row.kind === "angle"
      ? ` M ${witness.connection} L ${location}` : "";
    const line = svgElement("path", {d:witness.path + leader, "data-standard-dimension-line":row.id});
    lines.append(line);
    const group = svgElement("g", {"data-standard-dimension":row.id, "data-value":row.value,
      role:"slider", tabindex:"0", "aria-label":description, "aria-describedby":"dimension-layout-instructions",
      "aria-valuemin":Math.min(min, step), "aria-valuemax":Math.max(max, step), "aria-valuenow":step,
      ...(row.kind === "horizontal" ? {"aria-orientation":"vertical"} : {})});
    const hit = svgElement("path", {d:witness.grip, "data-dimension-grip":row.id});
    hitAreas.append(hit);
    const title = svgElement("title");
    title.textContent = description;
    const reading = svgElement("text", {x:box.left + width / 2, y:box.top + size.baseline});
    reading.textContent = label;
    group.append(title, svgElement("rect", {x:box.left, y:box.top, width, height, rx:4}), reading);
    readings.append(group);
    readingsById.set(row.id, {group,line,hit,axis,step,spacing,min,max});
  }
  readingsById.get(focused)?.group.focus({preventScroll:true});
  return readingsById;
}

// Exports carry the chosen readings as drawing annotations of a copy of the
// document, so the core draws them at sheet scale and in sheet units (#139).
// The readings are on the posed (ground) drawing, as on screen. Datum pairs
// follow the geometry; the other readings use the points of this revision.
const maxAnnotations = 40;
const angleVertex = {seat_angle:["bb", "seat_top", 110], head_angle:["head_bottom", "head_top", 85]};
// On a sheet there is no collision search: the lines sit in fixed lanes, in
// drawing units (mm, y down). Ground lanes stack below the tyres; the rest
// follow the screen lanes.
const sheetLines = {
  wheelbase:({ground}) => ({y:ground + 80}),
  front_center:({ground}) => ({y:ground + 45}),
  trail:({ground}) => ({y:ground + 15}),
  reach:({a, b}) => ({y:Math.min(a[1], b[1]) - 75}),
  effective_top_tube:({a, b}) => ({y:Math.min(a[1], b[1]) - 35}),
  stack:({a, b}) => ({x:Math.max(a[0], b[0]) + 200}),
  bb_drop:({a, b}) => ({x:Math.min(a[0], b[0]) - 35}),
  // Aligned readings: the signed distance to the left of the measured direction.
  fork_length:() => ({side:-60}),
  lower_headset_stack:() => ({side:130}),
};
const round = value => Math.round(value * 1000) / 1000;
const pointAnchor = ([x, y]) => ({kind:"point", x_mm:round(x), z_mm:round(-y)});

function readingAnnotation(row, ground) {
  const id = "standard-" + row.id.replaceAll("_", "-");
  const label = labels[row.id][0];
  const [a, b] = [row.a, row.b];
  if (row.kind === "angle") {
    const [vertex, end, radius] = angleVertex[row.id];
    // The angle opens from the horizontal behind the vertex, as BikeCraft reads it.
    return {id, kind:"angle", label, offset_mm:Math.max(10, radius + (row.step ?? 0) * sheetStep),
      anchors:[pointAnchor([a[0] - 100, a[1]]), {kind:"datum", datum:vertex}, {kind:"datum", datum:end}]};
  }
  const kind = row.pair?.kind ?? row.kind;
  const anchors = row.pair?.anchors ?? [pointAnchor(a), pointAnchor(b)];
  let offset;
  const lane = Number.isFinite(ground) ? sheetLines[row.id]?.({a, b, ground}) : undefined;
  if (kind === "horizontal") {
    const line = lane?.y ?? (row.lane < 0 ? Math.min(a[1], b[1]) : Math.max(a[1], b[1])) + row.lane;
    offset = (a[1] + b[1]) / 2 - line;
  } else if (kind === "vertical") {
    const line = lane?.x ?? (row.lane < 0 ? Math.min(a[0], b[0]) : Math.max(a[0], b[0])) + row.lane;
    offset = line - (a[0] + b[0]) / 2;
  } else {
    offset = lane?.side ?? -row.lane;
  }
  offset += (row.step ?? 0) * sheetStep * (kind === "vertical" ? 1 : -1);
  return {id, kind, label, anchors, offset_mm:round(Math.max(-2000, Math.min(2000, offset)))};
}

export function withStandardAnnotations(document, rows, ground) {
  const copy = structuredClone(document);
  const frame = copy.assembly_version ? copy.frame : copy;
  const existing = frame.drawing_annotations ?? [];
  const room = Math.max(0, maxAnnotations - existing.length);
  const included = rows.slice(0, room), excluded = rows.slice(room);
  if (included.length) frame.drawing_annotations = [...existing, ...included.map(row => readingAnnotation(row, ground))];
  return {document:copy, codes:included.map(row => labels[row.id][0]), excluded:excluded.map(row => labels[row.id][0])};
}

export function bindStandardDimensions(drawing, toggle, entry, settings, {apply, canEdit}) {
  let preferences;
  try { preferences = JSON.parse(localStorage.getItem(preference)); } catch {}
  const hidden = new Set(Array.isArray(preferences?.hidden) ? preferences.hidden : []);
  toggle.checked = preferences?.active !== false;
  let scene, queued = false, readings = new Map(), gesture, pending, restoreFocus;
  const reset = settings.querySelector("#reset-dimension-layout");
  const help = settings.querySelector("#dimension-layout-help");
  // The slider description must stay available outside the settings dialog.
  const instructions = help.cloneNode();
  instructions.id = "dimension-layout-instructions";
  instructions.hidden = true;
  bindMessage(instructions, "drawing.layout.help");
  drawing.after(instructions);
  const inputs = new Map(), table = new Map();
  const geometry = document.getElementById("standard-geometry-metrics");
  const phone = matchMedia("(max-width: 600px), (pointer: coarse) and (max-height: 600px)");

  function syncEmphasis() {
    const edit = document.activeElement?.closest("[data-standard-dimension-edit]")?.dataset.standardDimensionEdit;
    for (const [id, {group,line,hit}] of readings) {
      const emphasized = id === edit || gesture?.id === id || group.matches(":hover, :focus") || hit.matches(":hover");
      group.toggleAttribute("data-emphasized", emphasized);
      line.toggleAttribute("data-emphasized", emphasized);
    }
  }

  function refresh() {
    queued = false;
    if (!scene) return;
    const svg = drawing.querySelector("svg");
    if (!svg) return;
    const byId = new Map(standardReadings(scene, svg).filter(row => Number.isFinite(row.value) && row.a && row.b)
      .map(row => [row.id, row]));
    for (const [id, value] of table) {
      const row = byId.get(id);
      value.parentElement.hidden = !row;
      if (row) value.textContent = number(row.value, 1) + (row.kind === "angle" ? "°" : " mm");
    }
    const standard = drawing.dataset.projection === "side" ? [...byId.values()] : [];
    const frame = scene.document.frame ?? scene.document;
    const layout = projectLayout(scene.document);
    reset.disabled = Boolean(pending) || !Object.keys(layout).length;
    for (const row of standard) row.step = layout[row.id];
    const annotationsVisible = svg.querySelector("[data-drawing-annotations]")?.getAttribute("display") !== "none";
    const custom = annotationsVisible ? (frame.drawing_annotations ?? []).filter(annotation =>
      scene.drawing?.annotations.some(row => row.id === annotation.id && row.status === "resolved")) : [];
    for (const [id, input] of inputs) input.disabled = !standard.length || !byId.has(id);
    const drop = standard.length ? svg.querySelector("[data-view-part=dimensions]") : null;
    // Keep the original BB reading when the preset is off, with a single
    // owner for that reading when the preset or a custom dimension supplies it.
    const rows = toggle.checked && drop?.getAttribute("display") !== "none" ? standard.filter(row => !hidden.has(row.id) &&
      (!phone.matches || phoneKeys.has(row.id)) && !custom.some(annotation => sameReading(row, annotation))) : [];
    if (drop) {
      const legacyDrop = standard.find(row => row.id === "bb_drop");
      drop.toggleAttribute("data-standard-replaced", toggle.checked ||
        (legacyDrop && custom.some(annotation => sameReading(legacyDrop, annotation))));
    }
    readings = drawStandards(svg, rows, phone.matches, gesture?.step !== gesture?.start ? gesture : pending);
    if (restoreFocus && document.activeElement === document.body) {
      readings.get(restoreFocus)?.group.focus({preventScroll:true});
    }
    restoreFocus = undefined;
    syncEmphasis();
  }
  function schedule() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(refresh);
  }
  function changed() {
    try { localStorage.setItem(preference, JSON.stringify({active:toggle.checked, hidden:[...hidden]})); } catch {}
    schedule();
  }
  const destinations = new Map(Object.entries(groups).flatMap(([group, ids]) =>
    ids.map(id => [id, settings.querySelector(`[data-dimension-group="${group}"]`)])));
  for (const [id, [code, message, existing]] of Object.entries(labels)) {
    const label = document.createElement("label"), input = document.createElement("input"), name = document.createElement("span");
    input.type = "checkbox";
    input.checked = !hidden.has(id);
    input.dataset.standardDimensionOption = id;
    input.addEventListener("change", () => {
      if (input.checked) hidden.delete(id);
      else hidden.add(id);
      changed();
    });
    bindMessage(name, message);
    label.append(input, codeLabel(id, code), name);
    destinations.get(id).append(label);
    inputs.set(id, input);
    if (existing) {
      document.getElementById(existing).previousElementSibling.append(" ", codeLabel(id, code));
    } else {
      const entry = document.createElement("div"), term = document.createElement("dt"), value = document.createElement("dd");
      bindMessage(term, message);
      term.append(" ", codeLabel(id, code));
      entry.hidden = true;
      entry.append(term, value);
      geometry.append(entry);
      table.set(id, value);
    }
  }
  function targetId(target) {
    const {dataset} = target?.closest("[data-standard-dimension], [data-dimension-grip]") ?? {};
    return dataset?.standardDimension ?? dataset?.dimensionGrip;
  }

  async function commit(layout, preview) {
    pending = preview ?? {};
    schedule();
    const before = scene.document;
    const document = structuredClone(before);
    const frame = document.frame ?? document;
    if (Object.keys(layout).length) frame.dimension_layout = layout;
    else delete frame.dimension_layout;
    try {
      await apply(document, before);
    } finally {
      pending = undefined;
      schedule();
    }
  }

  function cancel() {
    if (!gesture) return;
    const {pointer} = gesture;
    gesture = undefined;
    delete drawing.dataset.dimensionDragging;
    if (drawing.hasPointerCapture(pointer)) drawing.releasePointerCapture(pointer);
    schedule();
  }

  drawing.addEventListener("pointerdown", event => {
    if (gesture || pending || event.button !== 0 || !event.isPrimary || !canEdit()) return;
    // Touch hit adjustment can send a press on a line to a nearby datum.
    const exact = event.pointerType === "touch" && document.elementFromPoint(event.clientX, event.clientY);
    const id = targetId(exact || event.target) ?? targetId(event.target);
    const reading = readings.get(id);
    if (!reading) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const {group, axis, step, spacing, min, max} = reading;
    group.focus({preventScroll:true});
    gesture = {id, pointer:event.pointerId, x:event.clientX, y:event.clientY, axis, spacing, min, max, start:step, step};
    drawing.dataset.dimensionDragging = "";
    drawing.setPointerCapture(event.pointerId);
    syncEmphasis();
  });
  const updateDrag = event => {
    const [x, y] = gesture.axis;
    const travel = (event.clientX - gesture.x) * x + (event.clientY - gesture.y) * y;
    const delta = Math.round(travel / gesture.spacing);
    gesture.step = delta ? clamp(gesture.start + delta, gesture.min, gesture.max) : gesture.start;
    schedule();
  };
  drawing.addEventListener("pointermove", event => {
    if (gesture?.pointer === event.pointerId) updateDrag(event);
  });
  drawing.addEventListener("pointerup", event => {
    if (gesture?.pointer !== event.pointerId) return;
    updateDrag(event);
    const {id, step, start} = gesture;
    cancel();
    if (step !== start && canEdit()) commit({...projectLayout(scene.document), [id]:step}, {id, step});
  });
  for (const type of ["pointercancel", "lostpointercapture"]) drawing.addEventListener(type, event => {
    if (gesture?.pointer === event.pointerId) cancel();
  });
  drawing.addEventListener("touchstart", event => {
    if (gesture && event.touches.length === 1) event.preventDefault();
  }, {passive:false});
  window.addEventListener("blur", cancel);
  window.addEventListener("keydown", event => {
    if (event.key !== "Escape" || !gesture) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    cancel();
  }, true);
  const directions = {ArrowLeft:[-1, 0], ArrowRight:[1, 0], ArrowUp:[0, -1], ArrowDown:[0, 1]};
  drawing.addEventListener("keydown", event => {
    const id = event.target.dataset.standardDimension;
    const direction = directions[event.key];
    if (!id || !direction || event.altKey || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    if (pending || gesture || !canEdit()) return;
    const {axis, step, min, max} = readings.get(id);
    const sign = Math.sign(axis[0] * direction[0] + axis[1] * direction[1] || direction[0] + direction[1]);
    const next = clamp(step + sign, min, max);
    if (next !== step) commit({...projectLayout(scene.document), [id]:next}, {id, step:next});
  });
  reset.addEventListener("click", async () => {
    if (pending || !canEdit() || !Object.keys(projectLayout(scene.document)).length) return;
    reset.nextElementSibling.focus();
    await commit({});
  });

  for (const type of ["pointerover", "pointerout"]) drawing.addEventListener(type, event => {
    if (targetId(event.target)) syncEmphasis();
  });
  for (const type of ["focusin", "focusout"]) document.addEventListener(type, event => {
    if (event.target.closest("[data-standard-dimension], [data-standard-dimension-edit]")) requestAnimationFrame(syncEmphasis);
  });
  toggle.addEventListener("change", changed);
  entry.addEventListener("click", () => settings.showModal());
  phone.addEventListener("change", schedule);
  new ResizeObserver(schedule).observe(drawing);
  new MutationObserver(schedule).observe(drawing, {attributes:true, subtree:true, attributeFilter:["viewBox", "display"]});
  // The readings the user chose for the side view, independent of the phone
  // subset and of the visible window: exports carry all of them.
  function chosen() {
    const svg = drawing.querySelector("svg");
    if (!scene || !svg || drawing.dataset.projection !== "side") return {active:toggle.checked, side:false, rows:[], hidden:[]};
    const all = standardReadings(scene, svg).filter(row => Number.isFinite(row.value) && row.a && row.b);
    const frame = scene.document.frame ?? scene.document;
    const custom = (frame.drawing_annotations ?? []).filter(annotation =>
      scene.drawing?.annotations.some(row => row.id === annotation.id && row.status === "resolved"));
    const rows = toggle.checked ? all.filter(row => !hidden.has(row.id) && !custom.some(annotation => sameReading(row, annotation))) : [];
    for (const row of rows) row.step = projectLayout(scene.document)[row.id];
    return {active:toggle.checked, side:true, rows, ground:scene.metrics?.bb_height_mm,
      hidden:all.filter(row => toggle.checked && hidden.has(row.id)).map(row => labels[row.id][0])};
  }
  // Draws every chosen reading on the live drawing for an export, with the
  // screen lanes, then restores the screen. A reading without room is left
  // out and reported; the callback receives the drawn ids.
  function withChosenReadings(callback) {
    const svg = drawing.querySelector("svg");
    const {rows} = chosen();
    const drawn = svg && rows.length ? [...drawStandards(svg, rows, phone.matches).keys()] : [];
    try {
      return callback(rows.filter(row => drawn.includes(row.id)));
    } finally {
      refresh();
    }
  }
  return {
    render(result, focused) {
      if (scene?.document !== result.document) cancel();
      scene = result;
      restoreFocus = focused;
      schedule();
    },
    refresh:schedule, chosen, withChosenReadings, cancel,
  };
}
