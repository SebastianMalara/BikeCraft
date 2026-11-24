// The same serialized project is edited, reopened and solved by the shipped native and WASM engines.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {spawnSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {Engine, initSync} from "../src/bikecraft/studio_assets/wasm/bikecraft_wasm.js";

const file = name => fileURLToPath(new URL("../" + name, import.meta.url));
const json = name => JSON.parse(readFileSync(file(name),"utf8"));
const catalog = "src/bikecraft/data/catalog.json";
initSync({module:readFileSync(file("src/bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm"))});
const wasm = new Engine(JSON.stringify({tubes:json(catalog).tubes}));

function compare(native, browser, path) {
  if (typeof native === "number") {
    assert.ok(typeof browser === "number" && Math.abs(native-browser) <= 1e-8, path);
  } else if (native && typeof native === "object") {
    assert.deepEqual(Object.keys(browser).sort(),Object.keys(native).sort(),path);
    for (const [key,value] of Object.entries(native)) compare(value,browser[key],path+"."+key);
  } else assert.equal(browser,native,path);
}
function both(operation,payload,ok=true) {
  const input = JSON.stringify({contract_version:1,operation,payload});
  const cli = process.env.BIKECRAFT_CORE_BINARY || file("target/release/bikecraft-core-cli");
  const response = spawnSync(cli,["--catalog",file(catalog)],{input,encoding:"utf8",timeout:30000,maxBuffer:16*1024*1024});
  assert.equal(response.status,0,response.stderr);
  const native = JSON.parse(response.stdout);
  const browser = JSON.parse(wasm.execute(input));
  assert.equal(native.ok,ok,JSON.stringify(native.errors));
  assert.equal(browser.ok,ok,JSON.stringify(browser.errors));
  compare(ok ? native.result : native.errors, ok ? browser.result : browser.errors, operation);
  return native.result;
}
try {
  const frame = json("tests/fixtures/core_contract/v1/road.json");
  const changes = json("tests/fixtures/cable-routing.json");
  const doc = both("assembly.cables",{document:frame,changes}).document;
  const reopened = both("assembly.cables",{document:JSON.parse(JSON.stringify(doc)),changes:{}}).document;
  assert.deepEqual(reopened,doc);
  const {cables,mass_properties} = both("assembly.solve",{document:reopened});
  assert.equal(cables.drillings.length,2);
  assert.deepEqual(cables.routes[0].sections.map(s=>s.routing),["external","internal","external"]);
  assert.equal(mass_properties.inventory.filter(r=>r.id==="cable_clip:support").length,1);
  const slot = "cable_clip:support";
  const {preset} = both("component.extract",{document:doc,slot,id:"clip-a",name:"Clip A",revision:2});
  const applied = both("component.apply",{document:doc,slot,preset}).document;
  const rows = both("assembly.solve",{document:applied}).mass_properties.inventory;
  assert.equal(rows.find(r=>r.id===slot).preset_revision,2);
  changes.routes[0].internal_spans[0].entry = "support";
  both("assembly.cables",{document:frame,changes},false);
  console.log("PASS native/WASM cable edits, sections, inventory, presets, reopen and invalid transitions");
} finally {wasm.free();}
