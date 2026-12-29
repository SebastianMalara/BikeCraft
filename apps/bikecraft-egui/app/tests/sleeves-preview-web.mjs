// Run with Node after build-web.sh. No browser or preview server is needed.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const root = new URL('../../../../', import.meta.url);
const app = new URL('../../', import.meta.url);
const exportDir = new URL('target/web-dist/export/', app);
const bindings = readFileSync(new URL('bikecraft_export.js', exportDir)).toString('base64');
const worker = await import(`data:text/javascript;base64,${bindings}`);
worker.initSync({ module: readFileSync(new URL('bikecraft_export_bg.wasm', exportDir)) });

const read = path => JSON.parse(readFileSync(new URL(path, root), 'utf8'));
const document = read('tests/fixtures/core_contract/v1/assembly_flat.json');
const catalog = read('src/bikecraft/data/catalog.json');
const sleeves = ['seat_sleeve', 'seat_sleeve_lower'];
for (const key of sleeves) {
    document.frame.geometry[key] = { length_mm: 60, wall_mm: 1.5, setback_mm: 8, radial_gap_mm: 0.2 };
}
const job = { kind: 'cad_mesh', document, catalog: { tubes: catalog.tubes }, cope: false };
const mesh = JSON.parse(new TextDecoder().decode(worker.run(JSON.stringify({ version: 9, job }))));
assert.deepEqual(mesh.omitted, sleeves);
assert.ok(mesh.bodies.some(body => body.id === 'seat_tube'));
for (const key of sleeves) {
    assert.ok(mesh.bodies.every(body => body.id !== key));
}
console.log('Online CAD worker reports both sleeves as omitted.');
