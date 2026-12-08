import {bindMessage, localizedOption, number} from "./i18n.js";
import {sectionSegments} from "./cad-section.js";

const maxFaces = 450_000;
const material = {
  frame: [0.22, 0.47, 0.39],
  tire: [0.15, 0.19, 0.18],
  metal: [0.56, 0.65, 0.61],
};

function bodyColor(name) {
  if (/tire|tyre/.test(name)) return material.tire;
  if (/tube|rear_|stay|dropout|shell|bridge|fork/.test(name)) return material.frame;
  return material.metal;
}

function extendExtrema(extrema, buffer, offset) {
  for (let axis = 0; axis < 3; axis++) {
    const value = buffer[offset + axis];
    for (let side = 0; side < 2; side++) {
      const index = axis * 2 + side, previous = extrema[index];
      if (!previous || (side ? value > previous[axis] : value < previous[axis])) {
        extrema[index] = [buffer[offset], buffer[offset + 1], buffer[offset + 2]];
      }
    }
  }
}

export function parseCadMesh(source) {
  const faces = [...source.matchAll(/^f[ \t]/gm)].length;
  if (!faces || faces > maxFaces) throw new Error("Invalid CAD mesh face count");
  const vertices = [], normals = [];
  const first = [Infinity, Infinity, Infinity];
  const last = [-Infinity, -Infinity, -Infinity];
  const buffer = new Float32Array(faces * 27);
  const extrema = Array(6).fill(null), bodies = [];
  let body = {name:"", extrema:Array(6).fill(null)};
  let cursor = 0, color = material.metal;
  for (const line of source.split(/\r?\n/)) {
    if (line.startsWith("o ")) {
      const name = line.slice(2).trim();
      body = {name, extrema:Array(6).fill(null)};
      color = bodyColor(name.toLowerCase());
    } else if (/^v[n]?[ \t]/.test(line)) {
      const [kind, ...coordinates] = line.trim().split(/\s+/);
      const values = coordinates.map(Number);
      if (values.length !== 3 || !values.every(value => Number.isFinite(value) && Math.abs(value) <= 1e7)) {
        throw new Error("Invalid CAD mesh vertex");
      }
      if (kind === "vn") normals.push(values);
      else {
        vertices.push(values);
        values.forEach((value, axis) => {
          first[axis] = Math.min(first[axis], value);
          last[axis] = Math.max(last[axis], value);
        });
      }
    } else if (/^f[ \t]/.test(line)) {
      const indices = line.trim().split(/\s+/).slice(1);
      if (indices.length !== 3) throw new Error("Invalid CAD mesh triangle");
      if (!body.extrema[0]) bodies.push(body);
      for (const index of indices) {
        const [vertex, , normal] = index.split("/");
        const v = vertices[Number(vertex) - 1], n = normals[Number(normal) - 1];
        if (!v || !n) throw new Error("Invalid CAD mesh index");
        buffer.set(v, cursor);
        buffer.set(n, cursor + 3);
        buffer.set(color, cursor + 6);
        // Ties keep the first referenced vertex in the coordinates sent to WebGL.
        extendExtrema(extrema, buffer, cursor);
        extendExtrema(body.extrema, buffer, cursor);
        cursor += 9;
      }
    }
  }
  const center = first.map((value, axis) => (value + last[axis]) / 2);
  const radius = Math.hypot(...last.map((value, axis) => value - center[axis]));
  if (!(radius > 0 && Number.isFinite(radius))) throw new Error("Invalid CAD mesh bounds");
  return {buffer, center, radius, first, last, extrema, bodies};
}

const vertexSource = `
attribute vec3 position;
attribute vec3 normal;
attribute vec3 color;
uniform vec3 center;
uniform vec2 orbit;
uniform vec3 fit;
uniform float radius;
uniform float depthOffset;
varying vec3 shaded;
varying vec3 localPosition;

vec3 camera(vec3 point) {
  float yaw = orbit.x, pitch = orbit.y;
  vec3 z = vec3(cos(yaw)*point.x - sin(yaw)*point.y, sin(yaw)*point.x + cos(yaw)*point.y, point.z);
  return vec3(z.x, cos(pitch)*z.z - sin(pitch)*z.y, sin(pitch)*z.z + cos(pitch)*z.y);
}
void main() {
  vec3 direction = normalize(camera(normal));
  float light = max(0.0, dot(direction, normalize(vec3(-0.45, 0.7, -1.0))));
  shaded = color * (0.52 + 0.55 * light);
  localPosition = (position - center) / radius;
  vec3 projected = camera(position - center) * fit;
  gl_Position = vec4(projected.xy, projected.z - depthOffset, 1.0);
}`;
const fragmentSource = `
precision mediump float;
varying vec3 shaded;
varying vec3 localPosition;
uniform vec4 sectionPlane;
void main() {
  if (dot(localPosition, sectionPlane.xyz) > sectionPlane.w) discard;
  gl_FragColor = vec4(shaded, 1.0);
}`;

function createRenderer(canvas) {
  const gl = canvas.getContext("webgl", {alpha: false, antialias: true});
  if (!gl) throw new Error("WebGL unavailable");
  const program = gl.createProgram();
  for (const [type, code] of [[gl.VERTEX_SHADER, vertexSource], [gl.FRAGMENT_SHADER, fragmentSource]]) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, code);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error("CAD shader failed");
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error("CAD program failed");
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  gl.clearColor(0.943, 0.963, 0.950, 1);
  const attributes = ["position", "normal", "color"].map(name => gl.getAttribLocation(program, name));
  const center = gl.getUniformLocation(program, "center");
  const orbit = gl.getUniformLocation(program, "orbit");
  const fit = gl.getUniformLocation(program, "fit");
  const modelRadius = gl.getUniformLocation(program, "radius");
  const sectionPlane = gl.getUniformLocation(program, "sectionPlane");
  const depthOffset = gl.getUniformLocation(program, "depthOffset");
  const openPlane = [0, 0, 0, 1];
  let buffer, mesh, lineBuffer, lineCount = 0, plane = openPlane;

  function clearLines() {
    if (lineBuffer) gl.deleteBuffer(lineBuffer);
    lineBuffer = undefined;
    lineCount = 0;
  }

  function clear() {
    if (buffer) gl.deleteBuffer(buffer);
    buffer = mesh = undefined;
    plane = openPlane;
    clearLines();
  }

  return {
    clear,
    load(model) {
      clear();
      mesh = model;
      buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, model.buffer, gl.STATIC_DRAW);
      gl.uniform3fv(center, model.center);
      gl.uniform1f(modelRadius, model.radius);
    },
    section(axis, position, reversed, outline) {
      const direction = reversed ? -1 : 1;
      plane = [0, 0, 0, direction * (position - mesh.center[axis]) / mesh.radius];
      plane[axis] = direction;
      if (outline === undefined) return;
      clearLines();
      if (!outline.length) return;
      lineBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, lineBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, outline, gl.STATIC_DRAW);
      lineCount = outline.length / 3;
    },
    resetSection() {
      clearLines();
      plane = openPlane;
    },
    draw(yaw, pitch, zoom) {
      if (!mesh) return;
      const ratio = Math.min(window.devicePixelRatio, 2);
      const width = Math.round(canvas.clientWidth * ratio);
      const height = Math.round(canvas.clientHeight * ratio);
      if (!width || !height) return;
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      gl.viewport(0, 0, width, height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const scale = 0.94 * zoom / mesh.radius;
      gl.uniform2f(orbit, yaw, pitch);
      gl.uniform3f(fit, scale * Math.min(1, height / width), scale * Math.min(1, width / height), 0.94 / mesh.radius);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      for (const [index, location] of attributes.entries()) {
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, 3, gl.FLOAT, false, 36, index * 12);
      }
      gl.uniform4fv(sectionPlane, plane);
      gl.uniform1f(depthOffset, 0);
      gl.drawArrays(gl.TRIANGLES, 0, mesh.buffer.length / 9);
      if (lineCount) {
        const [position, normal, color] = attributes;
        gl.bindBuffer(gl.ARRAY_BUFFER, lineBuffer);
        gl.vertexAttribPointer(position, 3, gl.FLOAT, false, 12, 0);
        gl.disableVertexAttribArray(normal);
        gl.disableVertexAttribArray(color);
        gl.vertexAttrib3f(normal, 0, -1, 0);
        gl.vertexAttrib3f(color, 0.08, 0.21, 0.16);
        gl.uniform4fv(sectionPlane, openPlane);
        gl.uniform1f(depthOffset, 0.0005);
        gl.drawArrays(gl.LINES, 0, lineCount);
      }
    },
  };
}

export function bindCadPreview({entry, dialog, current, download}) {
  const byId = id => dialog.querySelector("#cad-preview-" + id);
  const canvas = byId("canvas");
  const controls = byId("controls");
  const status = byId("status");
  const retry = byId("retry");
  const save = byId("download");
  let payload;
  const sectionPanel = byId("section");
  const sectionEnabled = byId("section-enabled");
  const sectionFields = byId("section-fields");
  const axisInput = byId("section-axis");
  const positionInput = byId("section-position");
  const positionLabel = byId("section-value");
  const reversedInput = byId("section-reverse");
  const measurePanel = byId("measure");
  const pointA = byId("measure-a"), pointB = byId("measure-b");
  const bodiesPanel = byId("measure-bodies"), bodyA = byId("measure-body-a"), bodyB = byId("measure-body-b");
  const coordsA = byId("measure-coords-a"), coordsB = byId("measure-coords-b");
  const distance = byId("measure-distance"), delta = byId("measure-delta");
  let renderer, controller, source, drag, mesh;
  let yaw, pitch, zoom;
  const draw = () => renderer?.draw(yaw, pitch, zoom);

  function reset() {
    yaw = -0.45;
    pitch = 0.32;
    zoom = 1;
    draw();
  }

  function rotate(dx, dy) {
    yaw += dx;
    pitch = Math.max(-1.5, Math.min(1.5, pitch + dy));
    draw();
  }

  function scaleBy(value) {
    zoom = Math.max(0.5, Math.min(3, zoom * value));
    draw();
  }

  function updateSection({outline = true, keep = false} = {}) {
    if (!mesh) return;
    sectionFields.hidden = !sectionEnabled.checked;
    if (!sectionEnabled.checked) renderer.resetSection();
    else {
      const axis = Number(axisInput.value), position = positionInput.valueAsNumber;
      const segments = keep ? undefined : outline ? sectionSegments(mesh.buffer, axis, position) : [];
      renderer.section(axis, position, reversedInput.checked, segments);
      bindMessage(positionLabel, "cadPreview.section.value", {position: number(position, 2)});
    }
    draw();
  }

  function setSectionAxis() {
    const axis = Number(axisInput.value);
    const min = mesh.first[axis], max = mesh.last[axis];
    positionInput.min = min;
    positionInput.max = max;
    positionInput.disabled = min === max;
    positionInput.value = (min + max) / 2;
    updateSection();
  }

  function updateMeasurement() {
    if (!mesh) return;
    const point = (vertex, body) => (mesh.bodies[body.value]?.extrema ?? mesh.extrema)[Number(vertex.value)];
    const a = point(pointA, bodyA), b = point(pointB, bodyB);
    const differences = b.map((value, i) => value - a[i]);
    const coords = point => () => ({x:number(point[0], 2), y:number(point[1], 2), z:number(point[2], 2)});
    bindMessage(coordsA, "cadPreview.measure.coordsA", coords(a));
    bindMessage(coordsB, "cadPreview.measure.coordsB", coords(b));
    bindMessage(delta, "cadPreview.measure.delta", coords(differences));
    bindMessage(distance, "cadPreview.measure.distance", () => ({distance:number(Math.hypot(...differences), 2)}));
  }

  function resetMeasurement() {
    const labels = new Set();
    const duplicates = new Set();
    for (const {name} of mesh.bodies) {
      if (labels.has(name)) duplicates.add(name);
      labels.add(name);
    }
    for (const control of [bodyA, bodyB]) {
      const options = document.createDocumentFragment();
      options.append(localizedOption("cadPreview.measure.whole", ""));
      mesh.bodies.forEach(({name}, index) => {
        if (!name) {
          options.append(localizedOption("cadPreview.measure.unnamed", String(index), {index:index + 1}));
        } else {
          const option = document.createElement("option");
          option.value = String(index);
          option.textContent = duplicates.has(name) ? name + " · " + (index + 1) : name;
          options.append(option);
        }
      });
      control.replaceChildren(options);
      control.value = "";
    }
    measurePanel.open = bodiesPanel.open = false;
    bodiesPanel.hidden = mesh.bodies.length <= 1;
    pointA.value = "0";
    pointB.value = "1";
    updateMeasurement();
  }

  async function load() {
    const request = new AbortController();
    controller = request;
    payload = undefined;
    save.hidden = canvas.hidden = controls.hidden = retry.hidden = sectionPanel.hidden = measurePanel.hidden = true;
    bindMessage(status, "cadPreview.loading");
    try {
      const url = new URL(source.mesh, location.href);
      if (url.origin !== location.origin) throw new Error("Invalid CAD mesh origin");
      const response = await fetch(url, {signal: request.signal});
      if (!response.ok) throw new Error("CAD mesh unavailable");
      const bytes = await response.arrayBuffer();
      if (controller !== request) return;
      mesh = parseCadMesh(new TextDecoder().decode(bytes));
      renderer ??= createRenderer(canvas);
      renderer.load(mesh);
      canvas.hidden = controls.hidden = sectionPanel.hidden = measurePanel.hidden = false;
      resetMeasurement();
      sectionPanel.open = sectionEnabled.checked = reversedInput.checked = false;
      axisInput.value = "2";
      reset();
      setSectionAxis();
      payload = bytes;
      save.hidden = false;
      bindMessage(status, "cadPreview.ready");
    } catch {
      if (controller !== request) return;
      retry.hidden = false;
      bindMessage(status, "cadPreview.failed");
    }
  }

  entry.addEventListener("click", () => {
    source = current();
    if (!source?.mesh) return;
    byId("revision").textContent = [source.name, source.revision].filter(Boolean).join(" · ");
    bindMessage(byId("stale"), source.stale ? "build.staleResults" : null);
    dialog.showModal();
    load();
  });
  save.addEventListener("click", () => {
    if (payload && dialog.open) download(payload, "model/obj", "bikecraft-preview-" + source.revision + ".obj");
  });
  retry.addEventListener("click", () => {
    status.focus();
    load();
  });
  byId("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    controller?.abort();
    controller = drag = mesh = payload = undefined;
    save.hidden = true;
    renderer?.clear();
  });
  byId("reset").addEventListener("click", reset);
  byId("in").addEventListener("click", () => scaleBy(1.2));
  byId("out").addEventListener("click", () => scaleBy(1 / 1.2));
  for (const control of [pointA, pointB, bodyA, bodyB]) {
    control.addEventListener("change", updateMeasurement);
  }
  sectionEnabled.addEventListener("change", () => updateSection());
  axisInput.addEventListener("change", setSectionAxis);
  positionInput.addEventListener("input", () => updateSection({outline: false}));
  positionInput.addEventListener("change", () => updateSection());
  reversedInput.addEventListener("change", () => updateSection({keep: true}));

  new ResizeObserver(draw).observe(canvas);
  canvas.addEventListener("keydown", event => {
    const moves = {ArrowLeft: [-0.14, 0], ArrowRight: [0.14, 0], ArrowUp: [0, 0.14], ArrowDown: [0, -0.14]};
    if (Object.hasOwn(moves, event.key)) rotate(...moves[event.key]);
    else if (event.key === "+" || event.key === "=") scaleBy(1.2);
    else if (event.key === "-") scaleBy(1 / 1.2);
    else if (event.key === "0") reset();
    else return;
    event.preventDefault();
  });
  canvas.addEventListener("pointerdown", event => {
    if (event.button !== 0 || drag) return;
    canvas.setPointerCapture(event.pointerId);
    drag = {id: event.pointerId, x: event.clientX, y: event.clientY};
  });
  canvas.addEventListener("pointermove", event => {
    if (event.pointerId !== drag?.id) return;
    rotate((event.clientX - drag.x) * 0.009, (event.clientY - drag.y) * 0.009);
    drag.x = event.clientX;
    drag.y = event.clientY;
  });
  canvas.addEventListener("lostpointercapture", () => { drag = undefined; });
}
