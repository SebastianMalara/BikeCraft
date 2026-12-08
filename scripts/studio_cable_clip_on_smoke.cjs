// #122: each cable line's routing (internal, external, clip-on, mixed) is one
// choice in its row; clip-on reaches the drawing, the scaled sheet and the BOM
// CSV; a clip-on line through a port is refused; older projects open unchanged.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");
const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const sizes = (process.env.BIKECRAFT_SMOKE_SIZES || "1366x768,844x390,390x844").split(",").map(size => size.split("x").map(Number));
const old = require("../tests/fixtures/core_contract/v1/assembly_flat.json");

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, deviceScaleFactor:Math.ceil(Math.max(1, 1650/width, 962/height)), bypassCSP:true});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", e => { window.cableProject = e.detail.document; }));
  page.setDefaultTimeout(30000);
  const dir = artifacts && path.join(artifacts, width + "x" + height);
  if (dir) await fs.mkdir(dir, {recursive:true});
  let count = 0;
  const shot = async state => {
    if (dir) await page.screenshot({timeout:60000, animations:"disabled", path:path.join(dir, String(++count).padStart(2, "0") + "-" + state + ".png")});
  };
  const el = selector => page.locator(selector);
  const cables = () => page.evaluate(() => window.cableProject?.cables);
  const noOverflow = async () => assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "no horizontal page scroll");
  async function audit(selector) {
    const violations = await page.evaluate(async target => (await window.axe.run(target, {runOnly:{
      type:"tag", values:["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]}})).violations.map(v => [v.id, v.nodes.map(n => n.target)]), selector);
    assert.deepEqual(violations, []);
  }

  await page.goto(base);
  await el("#save:enabled").waitFor();
  await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js")});
  await setStudioLanguage(page, "it");
  await shot("start");

  // An older project with unclassified lines opens unchanged.
  const seed = structuredClone(old);
  seed.frame.geometry.name = "Clip-on routing";
  seed.cables = {guides:[{id:"entry", kind:"port", distance_mm:90}, {id:"exit", kind:"port", distance_mm:230},
    {id:"support", kind:"clip", distance_mm:320, opening_mm:2}],
  routes:[{id:"brake", purpose:"rear_brake", waypoints:[[0, 0, 0], {guide:"entry"}, {guide:"exit"}]},
    {id:"shift", purpose:"rear_shift", waypoints:[[0, 30, 0], {guide:"support"}, [0, 30, 120]]}]};
  await el("#file").setInputFiles({name:"older.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify(seed))});
  await page.waitForFunction(() => window.cableProject?.frame?.geometry?.name === "Clip-on routing");
  const original = await cables();
  assert.deepEqual(original.routes.map(r => r.routing), [undefined, undefined]);

  // From Brakes, keyboard only, to the routing rows.
  await el("#panel-brakes > summary").press("Enter");
  await el("#panel-brakes button[data-l10n='cables.routing.title']").press("Enter");
  await el("#panel-accessories[open] #cable-panel[open] > summary:focus").waitFor();
  assert.deepEqual(await cables(), original);
  const shift = el("select[data-cable-routing='shift']");
  const brake = el("select[data-cable-routing='brake']");
  assert.equal(await shift.getAttribute("aria-label"), "Posa di shift");
  assert.deepEqual(await shift.locator("option").evaluateAll(options => options.map(o => o.value)),
    ["unspecified", "external", "internal", "clip_on", "mixed"]);
  await shift.scrollIntoViewIfNeeded();
  await audit("#cable-panel");
  await noOverflow();
  await shot("routing-rows");

  // Clip-on in one keyboard step: one undoable change, drawn in the side view.
  await shift.focus();
  await shift.selectOption("clip_on");
  await page.waitForFunction(() => window.cableProject.cables.routes[1].routing === "clip_on");
  await el("#drawing [data-routing='clip_on']").first().waitFor();
  assert.match(await el("#drawing").innerHTML(), /stroke-dasharray="3 3"/);
  assert.match(await el("#drawing [data-cable-schedule]").textContent(), /Linea con clip/);
  await page.waitForFunction(() => document.activeElement?.dataset.cableRouting === "shift", null, {timeout:5000})
    .catch(async () => assert.fail("focus after change: " + await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 120))));
  await shot("clip-on-drawn");
  await el("#undo-edit").press("Enter");
  await page.waitForFunction(() => !window.cableProject.cables.routes[1].routing);
  await el("#redo-edit").press("Enter");
  await page.waitForFunction(() => window.cableProject.cables.routes[1].routing === "clip_on");

  // A clip-on line through a port is refused, explained, and the row reverts.
  const before = await cables();
  await brake.selectOption("clip_on");
  await el("#status").filter({hasText:/solo clip come supporti/}).waitFor();
  assert.equal(await brake.inputValue(), "unspecified");
  assert.deepEqual(await cables(), before);
  await shot("clip-on-refused");
  await brake.selectOption("internal");
  await page.waitForFunction(() => window.cableProject.cables.routes[0].routing === "internal");

  // Mixed needs internal sections: the row opens the line editor for them.
  await shift.selectOption("mixed");
  await el("#cable-route-dialog[open]").waitFor();
  assert.equal(await el("#cable-route-dialog [name=routing]").inputValue(), "mixed");
  assert.equal(await shift.inputValue(), "clip_on");
  await shot("mixed-opens-editor");
  await page.keyboard.press("Escape");
  await el("#cable-route-dialog").waitFor({state:"hidden"});

  // Scaled sheet: legend and the classified-lines table.
  await el("#open-sheet").press("Enter");
  await el("#sheet-calculate").click();
  await el("#sheet-result:not([hidden])").waitFor();
  const sheet = await el("#sheet-preview").innerHTML();
  assert.match(sheet, /data-routing="clip_on"/);
  // The title block language is a sheet setting (English by default).
  assert.match(sheet, /Linea con clip|Clip-on line/);
  assert.match(sheet, /Supporti|Fittings/);
  await shot("sheet-clip-on");
  await page.keyboard.press("Escape");

  // BOM CSV: routing column for each line.
  await el("#panel-mass > summary").press("Enter");
  if (await el("#mass-reports").getAttribute("open") === null) await el("#mass-reports > summary").press("Enter");
  await el("#mass-report-csv:enabled").waitFor();
  const [download] = await Promise.all([page.waitForEvent("download"), el("#mass-report-csv").press("Enter")]);
  await el("#panel-mass > summary").press("Enter");
  const csv = await fs.readFile(await download.path(), "utf8");
  const [header, ...lines] = csv.trim().split(/\r?\n/);
  assert.match(header, /"routing"$/);
  assert.ok(lines.some(line => line.startsWith('"inventory","cable_route:shift"') && line.endsWith('"clip_on"')), csv);
  assert.ok(lines.some(line => line.startsWith('"inventory","cable_route:brake"') && line.endsWith('"internal"')), csv);

  // Saved JSON keeps the choice; reopening shows it in the row.
  const [saved] = await Promise.all([page.waitForEvent("download"), el("#save").press("Enter")]);
  const json = JSON.parse(await fs.readFile(await saved.path(), "utf8"));
  assert.deepEqual(json.cables.routes.map(r => r.routing), ["internal", "clip_on"]);
  await el("#file").setInputFiles({name:"saved.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify({...json, frame:{...json.frame, geometry:{...json.frame.geometry, name:"Reopened"}}}))});
  await page.waitForFunction(() => window.cableProject?.frame?.geometry?.name === "Reopened");
  await el("#panel-accessories[open] #cable-panel[open]").waitFor().catch(async () => {
    await el("#panel-brakes > summary").press("Enter");
    await el("#panel-brakes button[data-l10n='cables.routing.title']").press("Enter");
  });
  assert.equal(await el("select[data-cable-routing='shift']").inputValue(), "clip_on");

  // Six languages.
  const names = {en:"Clip-on", de:"Mit Clips", fr:"À clips", es:"Con clips", pt:"Com clipes"};
  for (const [language, label] of Object.entries(names)) {
    await setStudioLanguage(page, language);
    assert.equal(await el("select[data-cable-routing='shift'] option[value='clip_on']").textContent(), label);
    assert.doesNotMatch(await el("#cable-panel").innerText(), /cables\./);
    await noOverflow();
    await shot("routing-" + language);
  }
  await setStudioLanguage(page, "it");
  assert.deepEqual(errors, []);
  await page.close();
}

(async () => {
  const browser = await chromium.launch();
  try {
    for (const [width, height] of sizes) await exercise(browser, width, height);
  } finally {
    await browser.close();
  }
  console.log("studio cable clip-on smoke passed");
})().catch(error => { console.error(error); process.exit(1); });
