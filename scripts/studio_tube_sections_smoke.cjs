#!/usr/bin/env node
// Authored tube sections (#181): every shape preset with its illustrated
// parameters, stations at the tube's nodes plus an extra one inserted, moved
// and removed, material, the live join preview, actionable refusals, the
// inspector's dimensioned cross-section and longitudinal section, keyboard
// order, undo/redo, save and reopen, and the stock reference, on whichever
// host BIKECRAFT_STUDIO_URL points to (Online or Self-hosted).
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-tube-sections";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const sizes = (process.env.BIKECRAFT_SECTION_SIZES || "1366x768,844x390,390x844")
  .split(",").map(size => size.split("x").map(Number));
const shots = new Set((process.env.BIKECRAFT_TUBE_SHOTS || "editor,preview,inspector").split(","));

const PRESET_FIELDS = {
  round: ["Diameter (mm)", "Wall (mm)"],
  square: ["Side (mm)", "Wall (mm)", "Corner radius (mm)"],
  rectangular: ["Width (mm)", "Height (mm)", "Wall (mm)", "Corner radius (mm)"],
  oval: ["Width (mm)", "Height (mm)", "Wall (mm)"],
  aero: ["Rear diameter (mm)", "Chord (mm)", "Wall (mm)"],
};

async function exercise(browser, width, height) {
  const axe = process.env.BIKECRAFT_AXE_PATH;
  const page = await browser.newPage({viewport:{width, height}, locale:"en-GB", hasTouch:width < 900,
    bypassCSP:Boolean(axe), deviceScaleFactor:Math.max(1, Math.ceil(1650 / width))});
  const folder = path.join(out, `${width}x${height}`);
  await fs.mkdir(folder, {recursive:true});
  let sequence = 0;
  // The whole viewport, so each picture shows the editor or inspector in its page, at least 1650 px wide.
  const shot = async (name) => {
    if (shots.has(name.split("-")[0])) {
      await page.screenshot({path:path.join(folder, String(++sequence).padStart(2, "0") + "-" + name + ".png")});
    }
  };
  const errors = [];
  page.on("pageerror", err => { errors.push(err.message); console.error(err); });
  page.on("dialog", dialog => dialog.accept());
  await page.addInitScript(() => {
    if (!localStorage.getItem("bikecraft:preferences:v1")) localStorage.setItem("bikecraft:preferences:v1", JSON.stringify({ui_language:"en"}));
    document.addEventListener("bikecraft:preview", ({detail}) => {
      window.tubeResult = detail;
      window.tubeVersion = (window.tubeVersion || 0) + 1;
    });
  });
  const ready = () => page.waitForFunction(() => window.tubeResult && !document.querySelector("#save").disabled);
  const version = () => page.evaluate(() => window.tubeVersion);
  const edit = async action => {
    const before = await version();
    await action();
    await page.waitForFunction(n => window.tubeVersion > n, before);
    await ready();
  };
  const result = () => page.evaluate(() => window.tubeResult);
  const override = async () => {
    const doc = (await result()).document;
    return (doc.frame ?? doc).geometry.tube_overrides?.down_tube;
  };
  const noHorizontalScroll = async label =>
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);
  const audit = async label => {
    if (!axe) return;
    const violations = await page.evaluate(async () => (await window.axe.run(document.querySelector("#tube-editor[open]") ?? document, {
      runOnly:{type:"tag", values:["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]}, resultTypes:["violations"],
    })).violations.map(v => [v.id, v.nodes.map(n => n.target)]));
    assert.deepEqual(violations, [], label + " accessibility");
  };
  const dialog = page.locator("#tube-editor");
  const first = page.locator("#tube-first-section");
  const rows = page.locator("#tube-station-rows > fieldset");
  const row = node => page.locator(`#tube-station-rows > fieldset[data-node="${node}"]`);
  const value = (scope, key) => scope.locator(`[data-tube-value="${key}"]`);
  // The visible number fields of a section, each found by its accessible name.
  const assertFields = async (scope, labels, label) => {
    assert.equal(await scope.locator("input[type=number]:visible").count(), labels.length, label);
    for (const name of labels) {
      assert.equal(await scope.getByRole("spinbutton", {name, exact:true}).isVisible(), true, label + ": " + name);
    }
  };
  const legends = () => rows.evaluateAll(nodes => nodes.map(node => node.querySelector("legend").textContent.trim()));
  const nodesOrder = () => rows.evaluateAll(nodes => nodes.map(node => node.dataset.node));
  const preview = page.locator("#tube-join-summary");
  const waitPreview = pattern => page.waitForFunction(([source, flags]) =>
    new RegExp(source, flags).test(document.querySelector("#tube-join-summary").textContent) ||
    new RegExp(source, flags).test(document.querySelector("#tube-preview-error").textContent), [pattern.source, pattern.flags]);
  const setPosition = async (scope, percent) => {
    await value(scope, "at_pct").fill(String(percent));
    await value(scope, "at_pct").dispatchEvent("change");
  };

  await page.goto(base);
  if (width < height && width < 900) {
    const rotate = page.getByRole("dialog", {name:"Rotate your device"});
    await rotate.waitFor();
    await shot("editor-rotate-device");
    await page.setViewportSize({width:844, height:390});
    await rotate.waitFor({state:"hidden"});
  }
  await ready();
  await edit(() => page.locator("#file").setInputFiles(fixture));
  if (axe) await page.addScriptTag({path:axe});
  const original = await override();
  assert.equal(original, undefined, "The fixture keeps the catalogue down tube");
  await page.locator("#panel-tubes > summary").press("Enter");
  await page.locator("#tube-member").selectOption("down_tube");
  await page.locator("#edit-tube").press("Enter");
  await dialog.waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.id), "tube-kind");

  // Presets: each illustrates its own parameters in the section diagram.
  for (const [preset, labels] of Object.entries(PRESET_FIELDS)) {
    await page.locator("#tube-kind").selectOption(preset);
    await assertFields(first, labels, preset + " fields");
    assert.equal(await first.locator(".diagram-measure:visible").count(), labels.length, preset + " illustrated measures");
  }
  await shot("editor-presets");
  await page.locator("#tube-kind").selectOption("round");
  await value(first, "width_mm").fill("38");
  await value(first, "wall_mm").fill("1");

  // Stations at the tube's nodes: start, middle, end; stock-only fields stay hidden.
  await page.locator("#tube-stock-details > summary").press("Enter");
  assert.equal(await page.locator("#tube-reference").inputValue(), "nodes");
  assert.equal(await page.locator("#tube-stock-length").isHidden(), true);
  assert.equal(await page.locator("#tube-reverse").isHidden(), true);
  assert.match(await page.locator("#tube-reference-help").textContent(), /start node \(0 %\)/);
  await page.locator("#tube-uniform").uncheck();
  assert.deepEqual(await nodesOrder(), ["middle", "end"]);
  assert.deepEqual(await legends(), ["Middle node · 50 %", "End node · 100 %"]);
  assert.equal(await value(row("middle"), "at_pct").count(), 0, "The middle node is fixed at 50 %");
  await row("middle").locator("[data-tube-kind]").selectOption("oval");
  await value(row("middle"), "width_mm").fill("44");
  await value(row("middle"), "height_mm").fill("32");
  await value(row("middle"), "wall_mm").fill("0.9");
  await row("end").locator("[data-tube-kind]").selectOption("aero");
  await assertFields(row("end"), PRESET_FIELDS.aero, "end node fields");
  assert.equal(await row("end").getByRole("combobox", {name:"Shape", exact:true}).inputValue(), "aero");
  await value(row("end"), "width_mm").fill("36");
  await value(row("end"), "height_mm").fill("56");
  await value(row("end"), "wall_mm").fill("1");

  // Insert a station: it lands in the widest interval and takes the focus.
  await page.locator("#add-tube-station").press("Enter");
  assert.deepEqual(await nodesOrder(), ["station", "middle", "end"]);
  const extra = row("station");
  assert.ok(await value(extra, "at_pct").evaluate(n => n === document.activeElement));
  assert.equal(await value(extra, "at_pct").inputValue(), "25");
  assert.equal((await legends())[0], "Station 2 · 25 %");
  await extra.locator("[data-tube-kind]").selectOption("square");
  await value(extra, "corner_radius_mm").fill("6");
  // Keyboard: shape, position, side, wall, corner radius, remove, then the next row.
  await extra.locator("[data-tube-kind]").focus();
  const order = [];
  for (let i = 0; i < 5; i++) {
    await page.keyboard.press("Tab");
    order.push(await page.evaluate(() => document.activeElement.dataset.tubeValue ?? document.activeElement.tagName.toLowerCase()));
  }
  assert.deepEqual(order, ["at_pct", "width_mm", "wall_mm", "corner_radius_mm", "button"]);
  await page.keyboard.press("Tab");
  assert.equal(await page.evaluate(() => document.activeElement.closest("fieldset")?.dataset.node), "middle");

  // Reposition: rows follow their position along the tube, and come back.
  await setPosition(extra, 75);
  assert.deepEqual(await nodesOrder(), ["middle", "station", "end"]);
  assert.equal((await legends())[1], "Station 3 · 75 %");
  await setPosition(extra, 25);
  assert.deepEqual(await nodesOrder(), ["station", "middle", "end"]);

  // Material, then the live preview of the join and the longitudinal section.
  await page.locator("#tube-material").selectOption("titanium");
  await waitPreview(/Loft through 4 stations/);
  const transitions = await page.locator("#tube-join-transitions li").allTextContents();
  assert.equal(transitions.length, 3);
  assert.match(transitions[0], /^Round → Square · ruled shape transition · 0 mm – /);
  assert.match(transitions[2], /^Oval → Study aero · ruled shape transition/);
  assert.equal(await page.locator("#tube-preview-long").isVisible(), true);
  assert.equal(await page.locator("#tube-preview-long .long-stations text").count(), 4);
  assert.match(await page.locator("#tube-preview-long-caption").textContent(),
    /Stations: Start node 0 mm, Station 2 [\d.,]+ mm, Middle node [\d.,]+ mm, End node [\d.,]+ mm/);
  await page.locator("#tube-join-preview").scrollIntoViewIfNeeded();
  await shot("preview-join");
  await noHorizontalScroll("tube editor");
  await audit("tube editor");

  // Refusals stay in the editor with an actionable reason.
  let before = await version();
  await value(row("end"), "wall_mm").fill("18");
  await waitPreview(/Station 4: a 18 mm wall closes the bore of a 36 mm section\. Keep it under 18 mm\./);
  await page.locator("#apply-tube-edit").press("Enter");
  await page.locator("#tube-editor-error").filter({hasText:/closes the bore/}).waitFor();
  assert.equal(await version(), before);
  await value(row("end"), "wall_mm").fill("1");
  // The refused apply described the old draft; editing clears it.
  assert.equal(await page.locator("#tube-editor-error").isHidden(), true);
  await setPosition(extra, 49.8);
  await waitPreview(/Between stations 2 and 3 the outline moves [\d.]+ mm over [\d.]+ mm: place them at least [\d.]+ mm apart/);
  assert.equal(await version(), before);
  await page.locator("#tube-preview-error").scrollIntoViewIfNeeded();
  await shot("preview-refused");
  await setPosition(extra, 25);
  await waitPreview(/Loft through 4 stations/);

  await edit(() => page.locator("#apply-tube-edit").press("Enter"));
  await dialog.waitFor({state:"hidden"});
  const authored = await override();
  assert.deepEqual(authored.centreline_stations, [
    {at:0, kind:"round", width_mm:38, height_mm:38, wall_mm:1, corner_radius_mm:0},
    {at:0.25, kind:"rectangular", width_mm:38, height_mm:38, wall_mm:1, corner_radius_mm:6},
    {at:0.5, kind:"oval", width_mm:44, height_mm:32, wall_mm:0.9, corner_radius_mm:0},
    {at:1, kind:"aero", width_mm:36, height_mm:56, wall_mm:1, corner_radius_mm:0},
  ]);
  assert.equal(authored.material, "titanium");
  assert.equal(authored.stations, undefined);
  const tube = (await result()).tubing.down_tube;
  assert.equal(tube.join.mode, "loft");
  assert.deepEqual(tube.stations.map(s => s.node), ["start", "station", "middle", "end"]);
  assert.ok(tube.sections.every(plane => plane.section.kind === "blend"));
  assert.ok(tube.estimated_mass_g > 0 && tube.minimum_section_wall_sampled_mm > 0);
  assert.equal(await page.locator('#drawing [data-tube="down_tube"]').count() > 0, true);

  // Inspector: dimensioned cross-section at each station and the longitudinal section.
  const inspector = page.locator("#tube-section-inspector");
  if (!await inspector.evaluate(node => node.open)) await inspector.locator("summary").press("Enter");
  const options = (await page.locator("#tube-section-station option").allTextContents()).map(text => text.trim());
  assert.deepEqual(options.map(text => text.split(" · ")[0]), ["Start node", "Station 2", "Middle node", "End node"]);
  for (const [index, size] of [[0, "38 mm"], [1, "38 mm"], [2, "44 mm"], [3, "56 mm"]]) {
    await page.locator("#tube-section-station").selectOption(String(index));
    const labels = await page.locator("#tube-section-diagram text").allTextContents();
    assert.ok(labels.includes(size), `station ${index} is dimensioned (${labels})`);
    assert.ok(labels.includes("u") && labels.includes("v"), "The local axes are marked");
    assert.match(await page.locator("#tube-section-size").textContent(), new RegExp(options[index].split(" · ")[0]));
  }
  assert.match(await page.locator("#tube-section-size").textContent(),
    /^Study aero · Rear diameter 36 mm · Chord 56 mm · Nominal wall 1 mm · End node, [\d.,]+ mm from the start node$/);
  await page.locator("#tube-section-station").selectOption("1");
  assert.match(await page.locator("#tube-section-size").textContent(), /^Square · Section 38 mm × 38 mm · Nominal wall 1 mm · Station 2/);
  assert.equal(await page.locator("#tube-long-section .long-inner").count(), 1);
  assert.equal(await page.locator("#tube-long-section .long-stations text").count(), 4);
  assert.match(await page.locator("#tube-join-report").textContent(), /Loft through 4 stations/);
  assert.match(await page.locator("#tube-material-report").textContent(), /Material Titanium · indicative density [\d.]+ g\/cm³ · estimated mass \d+ g/);
  assert.match(await page.locator("#tube-wall-bound").textContent(), /Sampled minimum wall along the tube/);
  await inspector.scrollIntoViewIfNeeded();
  await shot("inspector-sections");
  await noHorizontalScroll("tube inspector");

  // The side view draws the authored outline (the plan views show the stays).
  assert.equal(await page.locator('[data-view="side"]').getAttribute("aria-pressed"), "true");
  assert.equal(await page.locator('#drawing [data-tube="down_tube"] path').count(), 1);

  // Undo and redo.
  await page.locator("#panel-tubes > summary").press("Escape").catch(() => {});
  await edit(() => page.locator("#undo-edit").press("Enter"));
  assert.equal(await override(), undefined);
  await edit(() => page.locator("#redo-edit").press("Enter"));
  assert.deepEqual(await override(), authored);

  // Save and reopen keep the profile and the editor rebuilds its rows.
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  const savedPath = await file.path();
  await edit(() => page.locator("#file").setInputFiles(fixture));
  await edit(() => page.locator("#file").setInputFiles(savedPath));
  assert.deepEqual(await override(), authored);
  await page.locator("#panel-tubes > summary").press("Enter").catch(() => {});
  await page.locator("#tube-member").selectOption("down_tube");
  await page.locator("#edit-tube").press("Enter");
  await dialog.waitFor();
  assert.equal(await page.locator("#tube-reference").inputValue(), "nodes");
  assert.equal(await page.locator("#tube-material").inputValue(), "titanium");
  assert.equal(await page.locator("#tube-uniform").isChecked(), false);
  assert.deepEqual(await nodesOrder(), ["station", "middle", "end"]);
  assert.equal(await row("station").locator("[data-tube-kind]").inputValue(), "square");

  // Remove the extra station; focus moves to the next row.
  await page.locator("#tube-stock-details > summary").press("Enter");
  await row("station").locator(":scope > button").press("Enter");
  assert.deepEqual(await nodesOrder(), ["middle", "end"]);
  assert.ok(await page.evaluate(() => document.activeElement.closest("fieldset")?.dataset.node === "middle"));
  await edit(() => page.locator("#apply-tube-edit").press("Enter"));
  assert.deepEqual((await override()).centreline_stations.map(s => s.at), [0, 0.5, 1]);

  // The stock reference shows the stock fields and keeps the end section.
  await page.locator("#edit-tube").press("Enter");
  await page.locator("#tube-stock-details > summary").press("Enter");
  await page.locator("#tube-reference").selectOption("stock");
  assert.equal(await page.locator("#tube-stock-length").isVisible(), true);
  assert.deepEqual(await nodesOrder(), ["end"]);
  assert.equal(await row("end").locator("[data-tube-kind]").inputValue(), "aero");
  assert.match(await page.locator("#tube-reference-help").textContent(), /before cutting/);
  await page.locator("#cancel-tube-edit").press("Enter");
  await dialog.waitFor({state:"hidden"});
  assert.equal((await override()).stations, undefined, "Cancel keeps the node reference");

  assert.deepEqual(errors, []);
  await page.close();
  console.log(`PASS tube sections ${width} × ${height}`);
}

(async () => {
  await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    for (const [w, h] of sizes) await exercise(browser, w, h);
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
