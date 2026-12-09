import {bindMessage, number, text} from "./i18n.js";

// User-authored tube sections (#181): the shape presets, how stations are
// named, and the two drawings the inspector and the editor's preview share,
// a dimensioned cross-section and a longitudinal section with the inner
// profile. Both draw the core's resolved outlines; nothing here re-derives
// geometry.

const SVG = "http://www.w3.org/2000/svg";
export const SECTION_PRESETS = ["round", "square", "rectangular", "oval", "aero"];
export const TUBE_MATERIALS = ["steel", "aluminium", "titanium", "carbon"];

/** The preset a stored station shows: a rectangle with equal sides is a square. */
export function presetOf(station) {
  return station.kind === "rectangular" && Math.abs(station.width_mm - station.height_mm) < 1e-9 ? "square" : station.kind;
}

/** The stored kind and sizes for a preset. */
export function storedSection(preset, width_mm, height_mm, wall_mm, corner_radius_mm) {
  const kind = preset === "square" ? "rectangular" : preset;
  return {
    kind, width_mm,
    height_mm: preset === "round" || preset === "square" ? width_mm : height_mm,
    wall_mm,
    corner_radius_mm: kind === "rectangular" ? corner_radius_mm : 0,
  };
}

export function overrideStations(override) {
  return override?.centreline_stations?.length ? override.centreline_stations : override?.stations ?? [];
}

/** "Round → Oval → Teardrop" for a profile's shapes in order, repeated shapes once. */
export function shapesLabel(override) {
  const shapes = overrideStations(override).map(presetOf)
    .filter((shape, index, list) => index === 0 || shape !== list[index - 1]);
  return shapes.map((shape) => text("tube.kind." + shape)).join(" → ");
}

/** A resolved station's name: start, middle or end node, or a numbered station. */
export function stationName(station, index) {
  if (station.node === "start") return text("tube.authored.nodeStart");
  if (station.node === "middle") return text("tube.authored.nodeMiddle");
  if (station.node === "end") return text("tube.authored.nodeEnd");
  return text("tube.authored.nodeStation", {index: index + 1});
}

const mm = (value) => number(value, 1) + " mm";

function element(name, attributes = {}, content) {
  const node = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  if (content !== undefined) node.textContent = content;
  return node;
}

function extent(points, axis) {
  return [Math.min(...points.map((p) => p[axis])), Math.max(...points.map((p) => p[axis]))];
}

/**
 * The cross-section in the tube's local axes (u across, v up), outer and
 * inner contours, with the outer width and height dimensioned and the axes
 * marked so the orientation reads at a glance.
 */
export function drawCrossSection(svg, section) {
  const [u0, u1] = extent(section.outer, 0);
  const [v0, v1] = extent(section.outer, 1);
  const size = Math.max(u1 - u0, v1 - v0);
  const gap = size * 0.12;
  const font = size * 0.085;
  const left = u0 - gap * 2.2, top = -v1 - gap, width = u1 - u0 + gap * 5.2, height = v1 - v0 + gap * 3.4;
  svg.setAttribute("viewBox", [left, top, width, height].join(" "));
  const path = (outline) => "M " + outline.map(([u, v]) => u + " " + (-v)).join(" L ") + " Z";
  const stroke = size / 160;
  const parts = [
    element("path", {d: path(section.outer) + " " + path(section.inner), "fill-rule": "evenodd", fill: "#395e4d"}),
    element("path", {d: path(section.inner), fill: "none", stroke: "#9fc2b1", "stroke-width": stroke}),
  ];
  // Outer width below the section, height on its right.
  const below = -v0 + gap * 1.2, right = u1 + gap * 1.2, tick = gap * 0.35;
  const dims = element("g", {class: "section-dimensions", stroke: "currentColor", "stroke-width": stroke, fill: "none"});
  dims.append(
    element("path", {d: `M${u0} ${below}H${u1}M${u0} ${below - tick}v${2 * tick}M${u1} ${below - tick}v${2 * tick}`}),
    element("path", {d: `M${right} ${-v1}V${-v0}M${right - tick} ${-v1}h${2 * tick}M${right - tick} ${-v0}h${2 * tick}`}),
  );
  const labels = element("g", {fill: "currentColor", "font-size": font, "font-family": "system-ui, sans-serif"});
  labels.append(
    element("text", {x: (u0 + u1) / 2, y: below + font * 1.15, "text-anchor": "middle"}, mm(u1 - u0)),
    element("text", {x: right + font * 0.4, y: -(v0 + v1) / 2 + font * 0.35}, mm(v1 - v0)),
  );
  // Local axes from the tube axis: u to the right, v up.
  const axis = size * 0.22;
  const axes = element("g", {class: "section-axes", stroke: "#c4572a", "stroke-width": stroke * 1.5, fill: "none"});
  axes.append(element("path", {d: `M0 0H${axis}M0 0V${-axis}`}), element("circle", {cx: 0, cy: 0, r: stroke * 3, fill: "#c4572a"}));
  const axisLabels = element("g", {fill: "#c4572a", "font-size": font, "font-family": "system-ui, sans-serif"});
  axisLabels.append(element("text", {x: axis + font * 0.2, y: font * 0.35}, "u"), element("text", {x: font * 0.3, y: -axis}, "v"));
  svg.replaceChildren(...parts, dims, labels, axes, axisLabels);
}

/**
 * The longitudinal section through the axis and v: outer and inner profile
 * extents along v against the developed length, the wall shaded, the stations
 * ticked and named. Lengths are to scale along the tube; the height is
 * enlarged by the stated factor so the wall stays readable.
 */
export function drawLongitudinal(svg, tube, caption) {
  const planes = tube.sections;
  const length = tube.path.length_mm;
  const rows = planes.map((plane) => {
    const [o0, o1] = extent(plane.section.outer, 1);
    const [i0, i1] = extent(plane.section.inner, 1);
    return {s: plane.s_mm, o0, o1, i0, i1};
  });
  const low = Math.min(...rows.map((r) => r.o0)), high = Math.max(...rows.map((r) => r.o1));
  const W = 320, H = 132, pad = 10, labelRoom = 18;
  const xs = (W - 2 * pad) / length;
  const ys = (H - 2 * pad - labelRoom) / (high - low);
  const scale = ys / xs;
  const x = (s) => pad + s * xs;
  const y = (v) => pad + (high - v) * ys;
  svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
  const line = (key) => rows.map((r) => `${x(r.s)} ${y(r[key])}`);
  const band = (outer, inner) => "M " + line(outer).join(" L ") + " L " + line(inner).reverse().join(" L ") + " Z";
  const parts = [
    element("path", {d: band("o1", "i1") + " " + band("i0", "o0"), fill: "#9fc2b1", class: "long-wall"}),
    element("path", {d: "M " + line("o1").join(" L ") + " M " + line("o0").join(" L "), fill: "none", stroke: "#24382e", "stroke-width": 1.2, class: "long-outer"}),
    element("path", {d: "M " + line("i1").join(" L ") + " M " + line("i0").join(" L "), fill: "none", stroke: "#2f6fb0", "stroke-width": 1.2, "stroke-dasharray": "4 2", class: "long-inner"}),
    element("path", {d: `M${pad} ${y(0)}H${W - pad}`, stroke: "#c4572a", "stroke-width": 0.8, "stroke-dasharray": "6 3 1 3", fill: "none"}),
  ];
  const ticks = element("g", {class: "long-stations", "font-size": 9, "font-family": "system-ui, sans-serif", fill: "currentColor"});
  tube.stations.forEach((station, index) => {
    const at = x(station.s_mm);
    const mark = station.node === "start" ? "S" : station.node === "middle" ? "M" : station.node === "end" ? "E" : String(index + 1);
    ticks.append(
      element("path", {d: `M${at} ${pad - 2}V${H - labelRoom - pad + 4}`, stroke: "#c4572a", "stroke-width": 0.8}),
      element("text", {x: at, y: H - pad + 2, "text-anchor": index === 0 ? "start" : index === tube.stations.length - 1 ? "end" : "middle"}, mark),
    );
  });
  svg.replaceChildren(...parts, ticks);
  svg.removeAttribute("hidden"); // SVG elements have no hidden property
  if (caption) {
    caption.hidden = false;
    const names = tube.stations.map((station, index) => stationName(station, index) + " " + mm(station.s_mm));
    bindMessage(caption, "tube.authored.longCaption", () => ({
      length: mm(length), scale: number(scale, 1), stations: names.join(", "),
    }));
  }
}

/** One sentence for the join and one item per transition between stations. */
export function describeJoin(summary, list, tube) {
  const join = tube.join;
  if (!join) {
    summary.textContent = "";
    list?.replaceChildren();
    return;
  }
  bindMessage(summary, join.mode === "sweep" ? "tube.authored.joinSweep" : "tube.authored.joinLoft", () => ({
    count: tube.stations.length, length: mm(tube.path.length_mm),
  }));
  if (!list) return;
  const at = (value) => Number.isFinite(value) ? mm(value) : text("tube.authored.outsideCut");
  list.replaceChildren(...join.transitions.map((transition) => {
    const item = document.createElement("li");
    bindMessage(item, "tube.authored.transition", () => ({
      from: text("tube.kind." + transition.from_shape), to: text("tube.kind." + transition.to_shape),
      kind: text("tube.authored.join." + transition.kind),
      start: at(transition.from_s_mm), end: at(transition.to_s_mm),
    }));
    return item;
  }));
}

/** The editor's own wording for the core's actionable authored-section errors. */
export function sectionErrorMessage(message) {
  let match = /The shape change between stations (\d+) and (\d+) moves the outline ([\d.]+) mm over ([\d.]+) mm; place them at least ([\d.]+) mm apart/.exec(message);
  if (match) return text("tube.authored.slopeError", {from: match[1], to: match[2], move: match[3], over: match[4], needed: match[5]});
  match = /Invalid tube section at station (\d+): an? ([\d.]+) mm wall leaves no bore in a ([\d.]+) mm section; keep it under ([\d.]+) mm/.exec(message);
  if (match) return text("tube.authored.boreError", {station: match[1], wall: match[2], size: match[3], limit: match[4]});
  if (/bore no longer surrounds the tube axis/.test(message)) return text("tube.authored.aeroBoreError");
  if (/Centreline stations need the start, middle and end nodes/.test(message)) return text("tube.authored.orderError");
  return null;
}
