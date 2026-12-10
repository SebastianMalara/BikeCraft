// Studio's reading of the P5 mesh fixture, for app/tests/modello.rs.
//
// Runs Studio's own code on the OBJ: `cad-preview.js: parseCadMesh` (body count,
// names, box, extremes), `cad-section.js: sectionSegments` on three planes
// (segment count and a 64-bit FNV-1a hash of the Float32Array bytes) and the
// measurement of `updateMeasurement` for three pairs of extremes.
//
// Usage (from the repository root):
//   node apps/bikecraft-egui/app/tests/fixtures/mesh/studio-golden.mjs \
//     apps/bikecraft-egui/app/tests/fixtures/mesh/albarda-custom-m.obj \
//     apps/bikecraft-egui/app/tests/fixtures/mesh/albarda-custom-m.studio.json
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import {fileURLToPath, pathToFileURL} from "node:url";

const [objPath, outPath] = process.argv.slice(2);
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../../../..");
const assets = path.join(repo, "src/bikecraft/studio_assets");

// parseCadMesh imports Studio's i18n module for the dialog; take only the parser.
const preview = fs.readFileSync(path.join(assets, "cad-preview.js"), "utf8");
const parser = preview.slice(preview.indexOf("const maxFaces"), preview.indexOf("const vertexSource"));
const context = {};
vm.createContext(context);
vm.runInContext(parser.replace("export function parseCadMesh", "function parseCadMesh") + "\nthis.parseCadMesh = parseCadMesh;", context);
const {sectionSegments} = await import(pathToFileURL(path.join(assets, "cad-section.js")));

const mesh = context.parseCadMesh(fs.readFileSync(objPath, "utf8"));
// The parser ran in its own realm: copy the buffer into this one for sectionSegments.
const buffer = new Float32Array(mesh.buffer);

function fnv64(floats) {
  let h = 0xcbf29ce484222325n;
  for (const byte of new Uint8Array(floats.buffer, floats.byteOffset, floats.byteLength)) {
    h ^= BigInt(byte);
    h = (h * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return h.toString(16).padStart(16, "0");
}

const mid = axis => (mesh.first[axis] + mesh.last[axis]) / 2;
const planes = [
  {axis: 2, position: mid(2)},
  {axis: 0, position: mesh.first[0] + 0.3 * (mesh.last[0] - mesh.first[0])},
  {axis: 1, position: 0},
];
const sections = planes.map(({axis, position}) => {
  const segments = sectionSegments(buffer, axis, position);
  return {axis, position, floats: segments.length, fnv64: fnv64(segments)};
});

// updateMeasurement: (body, vertex) choices for both points; body "" is the whole mesh.
const point = (vertex, body) => (mesh.bodies[body]?.extrema ?? mesh.extrema)[vertex];
const last = mesh.bodies.length - 1;
const pairs = [[0, "", 1, ""], [4, "0", 5, String(last)], [3, "2", 2, "5"]];
const measurements = pairs.map(([va, ba, vb, bb]) => {
  const a = point(va, ba), b = point(vb, bb);
  const differences = b.map((value, i) => value - a[i]);
  return {a: {vertex: va, body: ba}, b: {vertex: vb, body: bb}, pa: a, pb: b, differences, distance: Math.hypot(...differences)};
});

const golden = {
  source: path.basename(objPath),
  triangles: buffer.length / 27,
  bodies: mesh.bodies.map(b => ({name: b.name, extrema: b.extrema})),
  first: mesh.first,
  last: mesh.last,
  extrema: mesh.extrema,
  sections,
  measurements,
};
fs.writeFileSync(outPath, JSON.stringify(golden, null, 1) + "\n");
console.log(`${golden.bodies.length} bodies, ${golden.triangles} triangles, sections ${sections.map(s => s.floats / 6).join(", ")}`);
