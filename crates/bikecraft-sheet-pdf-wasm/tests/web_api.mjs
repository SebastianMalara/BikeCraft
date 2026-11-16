// Compare generated web adapters, including encoded bytes and thrown messages.
// Usage: node web_api.mjs <new wasm-bindgen output dir> <reference output dir>
import {readFile} from 'node:fs/promises';
import {resolve, join} from 'node:path';
import assert from 'node:assert/strict';

async function load(directory) {
  const path = resolve(directory);
  const source = await readFile(join(path, 'bikecraft_sheet_pdf.js'));
  const api = await import('data:text/javascript;base64,' + source.toString('base64') + '#' + encodeURIComponent(path));
  api.initSync({module: await readFile(join(path, 'bikecraft_sheet_pdf_bg.wasm'))});
  return api;
}
const [current, reference] = await Promise.all(process.argv.slice(2).map(load));
assert.ok(current && reference, 'Pass the generated output and a reference output directory');
assert.deepEqual(Object.keys(current).sort(), Object.keys(reference).sort());
for (const name of Object.keys(current)) {
  assert.equal(current[name].length, reference[name].length, name + ' signature changed');
}
const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="200mm" height="200mm" viewBox="0 0 200 200"><path d="M 10 10 h 80" stroke="black"/><text x="20" y="40" font-family="DejaVu Sans">Bici · 385 mm</text></svg>';
const sheet = {svg, page_mm:[200,200]};
const batch = [{label:'Strada', svg, sheet:{view:'side',page_mm:[200,200]}}];
const cases = [
  ['encode_pdf', JSON.stringify([sheet])],
  ['encode_bag_pdf', JSON.stringify(sheet), false],
  ['encode_bag_pdf', JSON.stringify(sheet), true],
  ['encode_dxf', svg.replaceAll('200mm', '200'), 'side', 'a'.repeat(64)],
  ['encode_gif', JSON.stringify([svg,svg]), JSON.stringify({width_px:160,boomerang:true})],
  ...['svg','pdf'].map(format=>['encode_batch',JSON.stringify(batch),format]),
  ...['png','jpg','bmp'].map(format=>['encode_raster',svg,JSON.stringify({format,size:{kind:'width',width_px:160}})]),
  ['encode_raster',svg,JSON.stringify({format:'png',size:{kind:'paper',page_mm:[200,200],dpi:72}})],
];
for (const [name,...args] of cases) {
  assert.deepEqual(current[name](...args),reference[name](...args), name + ' encoded bytes changed');
}
const invalid = [
  ['encode_pdf','{}'], ['encode_pdf','[]'], ['encode_bag_pdf','{}',false],
  ['encode_dxf',svg,'side','bad'], ['encode_gif','{}','{}'],
  ['encode_gif',JSON.stringify([svg,svg]),'{"extra":true}'],
  ['encode_raster',svg,'{}'], ['encode_raster',svg,'{"format":"png","size":{"kind":"width","width_px":6001}}'],
  ['encode_batch','{}','pdf'], ['encode_batch','[]','bmp'],
];
function error(api,name,args) {
  try { api[name](...args); }
  catch (message) { return String(message); }
  assert.fail(name + ' unexpectedly succeeded');
}
for (const [name,...args] of invalid) {
  assert.equal(error(current,name,args),error(reference,name,args),name + ' error changed');
}
console.log(JSON.stringify({ok:true,exports:Object.keys(current),outputs:cases.length,errors:invalid.length}));
