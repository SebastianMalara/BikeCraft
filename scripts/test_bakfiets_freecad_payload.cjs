// Run: node scripts/test_bakfiets_freecad_payload.cjs
// Pure payload regression for the Studio cargo FreeCAD action; no browser.
const assert = require('node:assert/strict');
const path = require('node:path');

(async () => {
  const module = await import('file://' + path.join(__dirname, '../src/bikecraft/studio_assets/bakfiets.js'));
  const candidate = module.bakfietsFreecadCandidate;
  const snapshot = {geometry: {name: 'cargo'}};
  const result = {state: 'solved', configuration: {front_offset_x_mm: 720}, handlebar_deg: 32};
  const base = {ready: true, result, snapshot, currentAtOpen: snapshot, current: snapshot,
                dirty: false, studyWall: null, pending: false};
  const plain = candidate(base);
  assert.ok(plain);
  assert.equal(plain.payload.bucket_wall_mm, undefined);
  const bucket = candidate({...base, studyWall: 5});
  assert.equal(bucket.payload.bucket_wall_mm, 5);
  assert.equal(bucket.payload.handlebar_deg, 32);
  assert.equal(bucket.payload.configuration.front_offset_x_mm, 720);
  assert.equal(candidate({...base, studyWall: 5, dirty: true}), null);
  assert.equal(candidate({...base, result: {...result, state: 'unreachable'}}), null);
  assert.equal(candidate({...base, snapshot: {assembly_version: 1}}), null);
  assert.equal(candidate({...base, current: {geometry: {name: 'other'}}}), null);
  assert.equal(candidate({...base, ready: false}), null);
  assert.equal(candidate({...base, pending: true}).blocked, true);
  console.log('bakfiets FreeCAD payload ok');
})().catch(error => { console.error(error); process.exit(1); });
