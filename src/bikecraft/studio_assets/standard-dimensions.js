import {bindMessage, number, text} from "./i18n.js";

const svgNS = "http://www.w3.org/2000/svg";
const preference = "bikecraft.drawing.standardDimensions";
const field = "geometry.field.";
const labels = {
  effective_top_tube: "drawing.standardDimensions.virtualTop",
  top_tube: "drawing.standardDimensions.topChord",
  stack: field + "stack",
  reach: field + "reach",
  seat_length: field + "seat_length",
  head_length: field + "head_length",
  lower_headset_stack: field + "lower_headset_stack",
  fork_length: field + "fork_length",
  fork_offset: field + "fork_offset",
  bb_drop: field + "bb_drop",
  chainstay: field + "chainstay",
  wheelbase: "drawing.standardDimensions.wheelbase",
  front_center: field + "front_center",
  trail: "metrics.trail",
  seat_angle: field + "seat_angle",
  head_angle: field + "head_angle",
};
const phoneKeys = new Set(["stack", "reach", "bb_drop", "wheelbase"]);
const measureContext = document.createElement("canvas").getContext("2d");
measureContext.font = "600 12px system-ui";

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
const midpoint = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
const overlaps = (a, b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;

function dimensionLine(row, a, b, distance) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  if (row.kind === "angle") {
    const radius = 26;
    const length = Math.hypot(dx, dy) || 1;
    const tip = [a[0] + dx / length * radius, a[1] + dy / length * radius];
    const start = [a[0] - radius, a[1]];
    const sweep = dy < 0 ? 1 : 0;
    return {path:`M ${start} A ${radius},${radius} 0 0 ${sweep} ${tip}`,
      center:[a[0] + distance, a[1] - 22], connection:midpoint(start,tip)};
  }
  let start, end, normal;
  if (row.kind === "horizontal") {
    const y = (distance < 0 ? Math.min(a[1], b[1]) : Math.max(a[1], b[1])) + distance;
    start = [a[0], y];
    end = [b[0], y];
    normal = [0, 1];
  } else if (row.kind === "vertical") {
    const x = (distance < 0 ? Math.min(a[0], b[0]) : Math.max(a[0], b[0])) + distance;
    start = [x, a[1]];
    end = [x, b[1]];
    normal = [1, 0];
  } else {
    const length = Math.hypot(dx, dy) || 1;
    normal = [-dy / length, dx / length];
    start = offset(a, normal, distance);
    end = offset(b, normal, distance);
  }
  const tick = p => `M ${offset(p, normal, -3)} L ${offset(p, normal, 3)}`;
  return {path:`M ${a} L ${start} L ${end} L ${b} ${tick(start)} ${tick(end)}`, center:midpoint(start,end), connection:midpoint(start,end)};
}

function drawStandards(svg, rows, narrow) {
  svg.querySelectorAll("[data-standard-dimension-layer]").forEach(el => el.remove());
  if (!rows.length) return;
  const matrix = svg.getScreenCTM();
  if (!matrix || !matrix.a) return;
  const canvas = svg.getBoundingClientRect();
  const scale = matrix.a;
  // Use CSS pixels for consistent text and spacing at fit, zoom and reflow.
  const point = ([x,y]) => [x * scale + matrix.e - canvas.left, y * scale + matrix.f - canvas.top];
  const transform = `translate(${(canvas.left - matrix.e) / scale} ${(canvas.top - matrix.f) / scale}) scale(${1 / scale})`;
  const layer = () => svgElement("g", {"data-standard-dimension-layer":"", "pointer-events":"none", transform});
  const lines = layer(), readings = layer();
  lines.setAttribute("aria-hidden","true");
  const grid = svg.querySelector('rect[fill="url(#bike-grid)"]');
  if (grid) grid.after(lines);
  else {
    const background = [...svg.children].find(el => el.matches("rect"));
    if (background) background.after(lines);
    else svg.prepend(lines);
  }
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
  for (const row of rows) {
    const value = number(row.value, 1) + (row.kind === "angle" ? "°" : " mm");
    const caption = text(labels[row.id]);
    const label = caption + " " + value;
    const width = Math.ceil(measureContext.measureText(label).width) + 10, height = 19;
    const boxAt = ([x, y]) => ({left:x - width / 2, right:x + width / 2, top:y - height / 2, bottom:y + height / 2});
    const a = point(row.a), b = point(row.b);
    const lane = row.lane * (narrow ? .45 : 1);
    const distances = [lane, ...[22, -22, 44, -44, 66, -66, 88, -88].map(delta => lane + delta),
      -lane, -lane + 22, -lane - 22];
    let witness, box;
    for (const distance of distances) {
      witness = dimensionLine(row, a, b, distance);
      for (const dx of [0, -35, 35, -75, 75]) {
        box = boxAt(offset(witness.center, [1, 0], dx));
        if (fit(box)) break;
        box = null;
      }
      if (box) break;
    }
    if (!box) {
      // Offset a callout near its witness when the material occupies all the
      // natural dimension lanes. The leader still connects it to the measure.
      witness = dimensionLine(row, a, b, lane);
      const [x, y] = witness.center;
      const clamp = (value, min, max) => Math.max(min, Math.min(max, value));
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
      if (!box) continue;
    }
    blockers.push({left:box.left - 4, right:box.right + 4, top:box.top - 4, bottom:box.bottom + 4});
    const location = [box.left + width / 2, box.top + height / 2];
    const leader = Math.hypot(location[0] - witness.center[0], location[1] - witness.center[1]) > 12 || row.kind === "angle"
      ? ` M ${witness.connection} L ${location}` : "";
    lines.append(svgElement("path", {d:witness.path + leader}));
    const group = svgElement("g", {"data-standard-dimension":row.id, "data-value":row.value,
      "aria-label":caption + " " + value});
    const title = svgElement("title");
    title.textContent = caption + " " + value;
    const reading = svgElement("text", {x:box.left + width / 2, y:box.top + 13.5});
    reading.textContent = label;
    group.append(title, svgElement("rect", {x:box.left, y:box.top, width, height, rx:4}), reading);
    readings.append(group);
  }
}

export function bindStandardDimensions(drawing, toggle, details, list) {
  let preferences;
  try { preferences = JSON.parse(localStorage.getItem(preference)); } catch {}
  const hidden = new Set(Array.isArray(preferences?.hidden) ? preferences.hidden : []);
  toggle.checked = preferences?.active !== false;
  let scene, queued = false;
  const inputs = new Map();
  const phone = matchMedia("(max-width: 600px)");

  function refresh() {
    queued = false;
    if (!scene) return;
    const svg = drawing.querySelector("svg");
    if (!svg) return;
    const standard = drawing.dataset.projection === "side" ? standardReadings(scene, svg)
      .filter(row => Number.isFinite(row.value) && row.a && row.b) : [];
    const frame = scene.document.frame ?? scene.document;
    const annotationsVisible = svg.querySelector("[data-drawing-annotations]")?.getAttribute("display") !== "none";
    const custom = annotationsVisible ? (frame.drawing_annotations ?? []).filter(annotation =>
      scene.drawing?.annotations.some(row => row.id === annotation.id && row.status === "resolved")) : [];
    for (const [id, input] of inputs) input.disabled = !standard.some(row => row.id === id);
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
    drawStandards(svg, rows, phone.matches);
  }
  function schedule() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(refresh);
  }
  function changed() {
    details.hidden = !toggle.checked;
    try { localStorage.setItem(preference, JSON.stringify({active:toggle.checked, hidden:[...hidden]})); } catch {}
    schedule();
  }
  for (const [id, message] of Object.entries(labels)) {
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
    label.append(input, name);
    list.append(label);
    inputs.set(id, input);
  }
  toggle.addEventListener("change", changed);
  details.hidden = !toggle.checked;
  phone.addEventListener("change", schedule);
  new ResizeObserver(schedule).observe(drawing);
  new MutationObserver(schedule).observe(drawing, {attributes:true, subtree:true, attributeFilter:["viewBox", "display"]});
  return {render(result) { scene = result; schedule(); }, refresh:schedule};
}
