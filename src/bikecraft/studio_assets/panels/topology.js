import {bindMessage} from "../i18n.js";
import {measureField} from "./diagram.js";

const mount = "#panel-topology > .section-content";
const frameGuides = "M129 119 V14 M230 34 V14 M230 34 H274 M129 119 H274";
const axle = [43, 97], bb = [129, 119], seat = [103, 44], head = [230, 34], lower = [242, 66];

function member(a, b, width) {
  const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
  if (!length) return "";
  const dx = -(b[1] - a[1]) * width / (2 * length);
  const dy = (b[0] - a[0]) * width / (2 * length);
  return `M${a[0]+dx} ${a[1]+dy} L${b[0]+dx} ${b[1]+dy} L${b[0]-dx} ${b[1]-dy} L${a[0]-dx} ${a[1]-dy} Z`;
}

const node = ([x, y]) => `M${x-6} ${y} a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 Z`;
const interpolate = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);

function frameParts(topology = {}, bounds = [0, 0, 306, 152], joints = {}) {
  const upper = [joints.seat ?? seat, joints.head ?? head];
  const down = joints.down ?? lower;
  const members = new Map(Object.entries({seat_tube:[bb, seat], head_tube:[lower, head], rear_axle:[axle, axle], bb_shell:[bb, bb],
    top_tube:upper, down_tube:[bb, down], rear_chain_left:[bb, axle], rear_chain_drive:[bb, axle],
    rear_seat_left:[seat, axle], rear_seat_drive:[seat, axle]}));
  const parts = [member(axle, seat, 6), member(axle, bb, 8), member(lower, head, 13)];
  if (!topology.omit_seat_tube) parts.push(member(bb, seat, 10));
  if (!topology.omit_top_tube) parts.push(member(...upper, 9));
  if (!topology.omit_down_tube) parts.push(member(bb, down, 12));
  // Resolve member-on-member anchors without depending on their order in the document.
  const pending = new Map((topology.extra_tubes ?? []).map(tube => [tube.id, tube]));
  function anchor(ref) {
    if (ref.tube.startsWith("joint:")) {
      const joint = topology.joints?.find(joint => joint.id === ref.tube.slice(6));
      if (!joint) return;
      if (joint.host) return anchor(joint.host);
      const datum = {bb, head_top:head, head_bottom:lower, seat_top:seat, rear_axle:axle}[joint.reference ?? "bb"];
      return [datum[0] + joint.position_mm[0] * 0.2, datum[1] - joint.position_mm[2] * 0.16];
    }
    const pair = members.get(ref.tube);
    return pair?.[0].map((v, i) => v + (pair[1][i] - v) * ref.fraction);
  }
  while (pending.size) {
    const before = pending.size;
    for (const [id, tube] of pending) {
      const a = anchor(tube.start), b = anchor(tube.end);
      if (!a || !b) continue;
      for (const [x, y] of [a, b]) {
        bounds[0] = Math.min(bounds[0], x - 8);
        bounds[1] = Math.min(bounds[1], y - 8);
        bounds[2] = Math.max(bounds[2], x + 8);
        bounds[3] = Math.max(bounds[3], y + 8);
      }
      members.set(id, [a, b]);
      parts.push(member(a, b, 6), node(a), node(b));
      pending.delete(id);
    }
    if (before === pending.size) break;
  }
  return [...parts, ...[axle, bb, head, lower, ...(!topology.omit_seat_tube ? [seat] : [])].map(node)];
}

export const topology = {
  id: "panel-topology", copy: "frame.topology", icon: "topology", format: "wide",
  prepare({content}) {
    const refs = document.createElement("div");
    refs.className = "input-grid";
    const reach = measureField(refs, "topology-reach", "geometry.field.reach");
    const stack = measureField(refs, "topology-stack", "geometry.field.stack");
    const wheelbase = measureField(refs, "topology-wheelbase", "construction.field.wheelbase_ground_mm");
    content.prepend(refs);
    refs.after(document.getElementById("step-through-layout"));
    const details = document.createElement("details");
    details.id = "frame-topology-advanced";
    details.className = "advanced-controls";
    const summary = document.createElement("summary");
    bindMessage(summary, "diagram.advanced");
    details.append(summary);
    for (const id of ["topology-summary", "topology-studies", "open-beam-study", "connectivity-details"]) {
      details.append(document.getElementById(id));
    }
    content.append(document.getElementById("special-frames"), details);
    return {update(result) {
      const svg = content.querySelector(".component-diagram");
      const special = result.document.special_frame;
      const geometry = result.effective_geometry;
      for (const input of [reach, stack]) input.hidden = input.parentElement.hidden = Boolean(special);
      wheelbase.hidden = wheelbase.parentElement.hidden = !special;
      if (special) wheelbase.value = Number(result.metrics.wheelbase_ground_mm.toFixed(2));
      const bounds = [0, 0, 306, 152];
      const joints = {};
      if (geometry.topology?.step_through && !geometry.topology.omit_top_tube) {
        const points = result.ground_points;
        function along(a, b, joint, start, end) {
          const axis = b.map((v, i) => v - a[i]);
          const distance = axis.reduce((sum, v, i) => sum + v * (joint[i] - a[i]), 0);
          return interpolate(start, end, distance / axis.reduce((sum, v) => sum + v * v, 0));
        }
        joints.seat = along(points.bb, points.seat_top, points.top_seat_joint, bb, seat);
        joints.head = along(points.head_bottom, points.head_top, points.top_head_joint, lower, head);
        joints.down = along(points.head_bottom, points.head_top, points.down_head_joint, lower, head);
        const mid = interpolate(joints.seat, joints.head, .5);
        const low = interpolate(bb, joints.down, .53);
        for (const [field, a, b, label] of [
          ["spacing", mid, low, [mid[0], low[1] + 13]],
          ["head", joints.head, [joints.head[0] + 22, joints.head[1]], [joints.head[0] + 28, joints.head[1]]],
          ["seat", joints.seat, [joints.seat[0] - 22, joints.seat[1]], [joints.seat[0] - 28, joints.seat[1]]],
        ]) {
          const mark = svg.querySelector(`[data-for="step-through-${field}"]`);
          mark.querySelector("path").setAttribute("d", `M${a.join(" ")} L${b.join(" ")} L${label.join(" ")}`);
          for (const [tag, x, y] of [["circle", "cx", "cy"], ["text", "x", "y"]]) {
            const node = mark.querySelector(tag);
            node.setAttribute(x, label[0]);
            node.setAttribute(y, label[1]);
          }
        }
      }
      const parts = special ? specialParts(svg) : frameParts(geometry.topology ?? {}, bounds, joints);
      const [x, y, right, bottom] = bounds;
      svg.setAttribute("viewBox", `${x} ${y} ${right-x} ${bottom-y}`);
      if (!special) svg.querySelector(".diagram-guides").setAttribute("d", frameGuides);
      const paths = [...svg.querySelectorAll(".diagram-part")];
      parts.forEach((d, i) => {
        const path = paths[i] ?? document.createElementNS(svg.namespaceURI, "path");
        path.setAttribute("class", "diagram-part");
        path.setAttribute("d", d);
        if (!paths[i]) svg.insertBefore(path, svg.querySelector(".diagram-measure"));
      });
      for (const path of paths.slice(parts.length)) path.remove();
      reach.value = Number(result.ground_controls.reach.toFixed(1));
      stack.value = Number(result.ground_controls.stack.toFixed(1));
    }};
  },
  diagrams: [{mount, description:"frame.topology", parts:frameParts(),
    guides:frameGuides,
    fields:[
      ["topology-reach", "M129 15 H230 M129 11 v8 M230 11 v8", 177, 15],
      ["topology-wheelbase", "M20 139 H286", 153, 139],
      ["topology-stack", "M272 34 V119 M268 34 h8 M268 119 h8", 272, 77],
      ["step-through-spacing", "", 0, 0],
      ["step-through-head", "", 0, 0],
      ["step-through-seat", "", 0, 0],
    ],
  }],
};

function specialParts(svg) {
  // Special-frame previews already contain the solved family members, including the chosen variant.
  const lines = [...document.querySelectorAll("#drawing [data-special-member] > polyline:first-child")].map(line =>
    [...line.points].map(point => [point.x, point.y]));
  const axles = [...document.querySelectorAll("#drawing [data-special-wheel]")].map(wheel =>
    [wheel.cx.baseVal.value, wheel.cy.baseVal.value]).sort((a, b) => a[0] - b[0]);
  const points = lines.flat().concat(axles);
  if (!points.length) return [];
  const xs = points.map(p => p[0]), ys = points.map(p => p[1]);
  const x = Math.min(...xs), y = Math.min(...ys);
  const width = Math.max(...xs) - x, height = Math.max(...ys) - y;
  const scale = Math.min(270 / (width || 1), 96 / (height || 1));
  const project = ([px, py]) => [153 + (px - x - width / 2) * scale, 63 + (py - y - height / 2) * scale];
  const parts = lines.flatMap(line => line.slice(1).map((p, i) => member(project(line[i]), project(p), 5)));
  for (const line of lines.filter(line => line.length)) {
    for (const end of [line[0], line.at(-1)]) {
      const [nx, ny] = project(end);
      parts.push(`M${nx-3} ${ny} a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0 Z`);
    }
  }
  const [[left, ly], [right, ry]] = axles.map(project);
  svg.querySelector(".diagram-guides").setAttribute("d", `M${left} ${ly} V142 M${right} ${ry} V142`);
  const mark = svg.querySelector('[data-for="topology-wheelbase"]');
  mark.querySelector("path").setAttribute("d", `M${left} 139 H${right} M${left} 135 v8 M${right} 135 v8`);
  const mid = (left + right) / 2;
  mark.querySelector("text").setAttribute("x", mid);
  mark.querySelector("circle").setAttribute("cx", mid);
  return parts;
}
