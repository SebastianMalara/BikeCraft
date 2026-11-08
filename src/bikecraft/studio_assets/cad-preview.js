import {bindMessage} from "./i18n.js";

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

export function parseCadMesh(source) {
  const faces = [...source.matchAll(/^f[ \t]/gm)].length;
  if (!faces || faces > maxFaces) throw new Error("Invalid CAD mesh face count");
  const vertices = [], normals = [];
  const first = [Infinity, Infinity, Infinity];
  const last = [-Infinity, -Infinity, -Infinity];
  const buffer = new Float32Array(faces * 27);
  let cursor = 0, color = material.metal;
  for (const line of source.split(/\r?\n/)) {
    if (line.startsWith("o ")) {
      color = bodyColor(line.slice(2).toLowerCase());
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
      for (const index of indices) {
        const [vertex, , normal] = index.split("/");
        const v = vertices[Number(vertex) - 1], n = normals[Number(normal) - 1];
        if (!v || !n) throw new Error("Invalid CAD mesh index");
        buffer.set(v, cursor);
        buffer.set(n, cursor + 3);
        buffer.set(color, cursor + 6);
        cursor += 9;
      }
    }
  }
  const center = first.map((value, axis) => (value + last[axis]) / 2);
  const radius = Math.hypot(...last.map((value, axis) => value - center[axis]));
  if (!(radius > 0 && Number.isFinite(radius))) throw new Error("Invalid CAD mesh bounds");
  return {buffer, center, radius};
}

const vertexSource = `
attribute vec3 position;
attribute vec3 normal;
attribute vec3 color;
uniform vec3 center;
uniform vec2 orbit;
uniform vec3 fit;
varying vec3 shaded;

vec3 camera(vec3 point) {
  float yaw = orbit.x, pitch = orbit.y;
  vec3 z = vec3(cos(yaw)*point.x - sin(yaw)*point.y, sin(yaw)*point.x + cos(yaw)*point.y, point.z);
  return vec3(z.x, cos(pitch)*z.z - sin(pitch)*z.y, sin(pitch)*z.z + cos(pitch)*z.y);
}
void main() {
  vec3 direction = normalize(camera(normal));
  float light = max(0.0, dot(direction, normalize(vec3(-0.45, 0.7, -1.0))));
  shaded = color * (0.52 + 0.55 * light);
  gl_Position = vec4(camera(position - center) * fit, 1.0);
}`;
const fragmentSource = `
precision mediump float;
varying vec3 shaded;
void main() {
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
  let buffer, count = 0, radius = 1;

  function clear() {
    if (buffer) gl.deleteBuffer(buffer);
    buffer = undefined;
    count = 0;
  }

  return {
    clear,
    load(mesh) {
      clear();
      buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.buffer, gl.STATIC_DRAW);
      for (const [index, location] of attributes.entries()) {
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, 3, gl.FLOAT, false, 36, index * 12);
      }
      gl.uniform3fv(center, mesh.center);
      count = mesh.buffer.length / 9;
      radius = mesh.radius;
    },
    draw(yaw, pitch, zoom) {
      if (!count) return;
      const ratio = Math.min(window.devicePixelRatio, 2);
      const width = Math.round(canvas.clientWidth * ratio);
      const height = Math.round(canvas.clientHeight * ratio);
      if (!width || !height) return;
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      gl.viewport(0, 0, width, height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const scale = 0.94 * zoom / radius;
      gl.uniform2f(orbit, yaw, pitch);
      gl.uniform3f(fit, scale * Math.min(1, height / width), scale * Math.min(1, width / height), 0.94 / radius);
      gl.drawArrays(gl.TRIANGLES, 0, count);
    },
  };
}

export function bindCadPreview({entry, dialog, current}) {
  const byId = id => dialog.querySelector("#cad-preview-" + id);
  const canvas = byId("canvas");
  const controls = byId("controls");
  const status = byId("status");
  const retry = byId("retry");
  let renderer, controller, source, drag;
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

  async function load() {
    const request = new AbortController();
    controller = request;
    canvas.hidden = controls.hidden = retry.hidden = true;
    bindMessage(status, "cadPreview.loading");
    try {
      const url = new URL(source.mesh, location.href);
      if (url.origin !== location.origin) throw new Error("Invalid CAD mesh origin");
      const response = await fetch(url, {signal: request.signal});
      if (!response.ok) throw new Error("CAD mesh unavailable");
      const mesh = parseCadMesh(await response.text());
      if (controller !== request) return;
      renderer ??= createRenderer(canvas);
      renderer.load(mesh);
      canvas.hidden = controls.hidden = false;
      reset();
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
  retry.addEventListener("click", () => {
    status.focus();
    load();
  });
  byId("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    controller?.abort();
    controller = drag = undefined;
    renderer?.clear();
  });
  byId("reset").addEventListener("click", reset);
  byId("in").addEventListener("click", () => scaleBy(1.2));
  byId("out").addEventListener("click", () => scaleBy(1 / 1.2));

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
