#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-frame-panels";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const cards = {topology:"topology-reach", tubes:"field-seat_od", "seat-stays":"seat-stay-run", "chain-stays":"chain-stay-run"};

async function exercise(browser, width, height) {
  const axe = process.env.BIKECRAFT_AXE_PATH;
  const page = await browser.newPage({viewport:{width,height}, locale:"it-IT", bypassCSP:Boolean(axe)});
  const shot = async name => page.screenshot({path:path.join(out, `frame-${width}-${name}.png`)});
  const errors = [];
  page.on("pageerror", err => { errors.push(err.message); console.error(err); });
  page.on("dialog", dialog => dialog.accept());
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", ({detail}) => {
    window.frameResult = detail;
    window.frameVersion = (window.frameVersion || 0) + 1;
  }));
  const clickPart = async selector => {
    await page.locator("#drawing").scrollIntoViewIfNeeded();
    const point = await page.evaluate(selector => {
      for (const part of document.querySelectorAll("#drawing " + selector)) {
        const box = part.getBoundingClientRect();
        for (let y = Math.max(1, box.top); y <= Math.min(innerHeight - 1, box.bottom); y += 2) {
          for (let x = Math.max(1, box.left); x <= Math.min(innerWidth - 1, box.right); x += 2) {
            if (part.contains(document.elementFromPoint(x, y))) return {x, y};
          }
        }
      }
    }, selector);
    assert.ok(point, "Visible drawing target " + selector);
    await page.mouse.click(point.x, point.y);
  };
  const ready = () => page.waitForFunction(() => window.frameResult && !document.querySelector("#save").disabled);
  const edit = async action => {
    const before = await page.evaluate(() => window.frameVersion);
    await action();
    await page.waitForFunction(n => window.frameVersion > n, before);
    await ready();
  };
  const editorMark = async (scope, name) => {
    const mark = scope.locator(".diagram-measure:visible").first();
    const id = await mark.getAttribute("data-for");
    await mark.press("Enter");
    assert.equal(await page.evaluate(() => document.activeElement.id), id);
    await shot(name);
  };
  const open = name => page.locator("#panel-" + name + " > summary").press("Enter");
  const close = () => page.locator(".palette-front > summary").press("Escape");
  await page.goto(base);
  await ready();
  await shot("initial");
  await edit(() => page.locator("#file").setInputFiles(fixture));
  if (axe) await page.addScriptTag({path:axe});
  for (const [name, field] of Object.entries(cards)) {
    const card = page.locator("#panel-" + name);
    await open(name);
    await page.locator("#panel-" + name + ".palette-front[open]").waitFor();
    if (name.endsWith("-stays")) {
      // The previous hover must not select a different diagram while the cards move.
      await page.mouse.move(0, 0);
      await card.locator(".diagram-selector select").selectOption({index:0});
    }
    await shot(name);
    const cardBox = await card.boundingBox();
    const layout = await card.getAttribute("data-panel-layout");
    assert.equal(layout, width >= 900 ? "wide" : "tall", name + " card layout");
    if (layout === "wide") {
      assert.ok(cardBox.width > 420 && cardBox.x >= 0 && cardBox.x + cardBox.width <= width + 1, name + " wide card width");
    } else {
      assert.ok(cardBox.width <= 420, name + " card width");
    }
    const measure = card.locator('[data-for="' + field + '"]:visible');
    const input = page.locator("#" + field);
    await measure.press("Enter");
    assert.ok(await input.evaluate(node => node === document.activeElement));
    await input.hover();
    assert.ok(await measure.evaluate(node => node.classList.contains("measure-active")));
    const letters = await card.locator("input").evaluateAll(nodes => nodes.filter(n =>
      !n.closest("[hidden]") && n.labels[0]?.querySelector(".measure-letter")).map(n =>
      [n.labels[0].querySelector(".measure-letter").textContent,
        n.closest(".dimension-card").querySelector('[data-for="' + n.id + '"] text').textContent]));
    letters.forEach(([row, mark], i) => {
      assert.equal(row, String.fromCharCode(65 + i), name + " reading order");
      assert.equal(row, mark);
    });
    if (axe) {
      const violations = await page.evaluate(async () => (await window.axe.run(document, {
        runOnly:{type:"tag", values:["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]},
        resultTypes:["violations"],
      })).violations.map(v => [v.id, v.nodes.map(n => n.target)]));
      assert.deepEqual(violations, [], name + " accessibility");
    }
    if (name === "topology") {
      const advanced = card.locator("#frame-topology-advanced > summary");
      await advanced.press("Enter");
      const detail = await card.locator("#frame-topology-advanced[open]").boundingBox();
      const presets = await card.locator("#topology-presets").boundingBox();
      const families = await card.locator("#special-frames").boundingBox();
      assert.ok(detail.y >= Math.max(presets.y + presets.height, families.y + families.height) - 1,
        "Advanced topology controls leave the presets and families visible");
      await shot("topology-advanced");
      await advanced.press("Enter");
    }
    if (name === "tubes") {
      await card.locator(".diagram-selector select").selectOption({index:2});
      await card.locator('[data-for="field-bb_od"]:visible').press("Enter");
      assert.equal(await page.evaluate(() => document.activeElement.id), "field-bb_od");
      await shot("tubes-bb");
      const lock = card.locator('[data-lock-field="bb_od"]');
      await edit(() => lock.press("Enter"));
      assert.equal(await page.locator("#field-bb_od").evaluate(input => input.readOnly), true);
      await shot("tubes-bb-locked");
      await edit(() => lock.press("Enter"));
      assert.equal(await page.locator("#field-bb_od").isEditable(), true);
      await page.locator("#tube-member").selectOption("seat_tube");
      await page.locator("#edit-tube").press("Enter");
      const section = page.locator("#tube-first-section");
      for (const [kind, count] of [["round",2], ["oval",3], ["rectangular",4], ["aero",3]]) {
        await page.locator("#tube-kind").selectOption(kind);
        assert.equal(await section.locator(".diagram-measure:visible").count(), count);
        await editorMark(section, "tube-section-" + kind);
      }
      await page.locator("#tube-stock-details > summary").press("Enter");
      await editorMark(page.locator("#tube-stock-details"), "tube-stock");
      assert.equal(await page.locator("#tube-roll + .measure-unit").textContent(), "°");
      await page.locator("#tube-uniform").uncheck();
      await page.locator("#add-tube-station").press("Enter");
      const station = page.locator("#tube-station-rows fieldset").first();
      await editorMark(station, "tube-station");
      // New profiles place stations along the tube from its start node (#181).
      assert.equal(await station.locator('[data-tube-value="at_pct"]').evaluate(n => n === document.activeElement), true);
      await page.locator("#cancel-tube-edit").press("Enter");
      await page.locator("#seat-sleeve-entry > summary").press("Enter");
      await page.locator("#seat-sleeve-edit").press("Enter");
      await editorMark(page.locator("#seat-sleeve-fields"), "tube-sleeve");
      await page.locator("#seat-sleeve-cancel").press("Enter");
    }
    if (name.endsWith("-stays")) {
      const family = name.split("-")[0];
      await card.locator(".diagram-selector select").selectOption({index:1});
      await shot(name + "-plan");
      await card.locator('[data-for="' + family + '-stay-spread"]:visible').press("Space");
      assert.ok(await page.locator("#" + family + "-stay-spread").evaluate(n => n === document.activeElement));
      await page.locator("#" + family + "-stay-side").selectOption(family + "_left");
      await page.locator("#" + family + "-stay-edit").press("Enter");
      await page.locator("#rear-triangle-editor[open]").waitFor();
      assert.equal(await page.locator("#rear-stay-member").inputValue(), family + "_left");
      await shot(name + "-editor");
      if (family === "chain") {
        const details = page.locator("#rear-dropout-details");
        if (!await details.evaluate(el => el.open)) await details.locator(":scope > summary").press("Enter");
        await editorMark(details, "dropouts");
      }
      await page.locator("#rear-cancel").press("Enter");
      await page.locator("#" + family + "-stay-bridge").press("Enter");
      await page.locator("#rear-bridge-details[open]").waitFor();
      await editorMark(page.locator("#rear-editor-" + family + "_bridge"), name + "-bridge");
      await page.locator("#rear-cancel").press("Enter");
    }
    await close();
    await page.locator("#open-studio-tasks").press("Enter");
    await page.locator('[data-studio-task="panel-' + name + '"]').press("Enter");
    assert.equal(await card.evaluate(n => n.open && n.classList.contains("palette-front")), true);
    await shot(name + "-task");
    await close();
  }
  for (const [selector, name] of [[':is([data-rear-part="seat_left"], [data-rear-part="seat_drive"])',"seat-stays"],
    ['[data-rear-part="chain_drive"]',"chain-stays"], ['[data-tube="seat_tube"]',"tubes"]]) {
    await clickPart(selector);
    await page.locator("#drawing-tube-card").getByRole("button", {name:"Apri la scheda…"}).press("Enter");
    await page.locator("#panel-" + name + ".palette-front[open]").waitFor();
    await shot(name + "-drawing");
    await close();
  }
  await open("seat-stays");
  const wall = page.locator("#seat-stay-wall");
  const role = await page.locator("#seat-stay-side").inputValue();
  const original = Number(await wall.inputValue());
  await wall.focus();
  await wall.fill("20");
  await page.locator("#seat-stay-section-apply").press("Enter");
  await page.locator("#panel-seat-stays [role=alert]:visible").waitFor();
  await shot("wall-error");
  assert.ok(await wall.evaluate(n => n === document.activeElement));
  const updated = original === 1.1 ? 1.2 : 1.1;
  await wall.fill(String(updated));
  await edit(() => page.locator("#seat-stay-section-apply").press("Enter"));
  const value = () => page.evaluate(role => window.frameResult.document.geometry.rear_triangle.stays[role].wall_mm, role);
  assert.equal(await value(), updated);
  await edit(() => page.locator("#undo-edit").press("Enter"));
  assert.equal(await value(), original);
  await edit(() => page.locator("#redo-edit").press("Enter"));
  assert.equal(await value(), updated);
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  await edit(() => page.locator("#file").setInputFiles(fixture));
  assert.equal(await value(), original);
  const filename = await file.path();
  await edit(() => page.locator("#file").setInputFiles(filename));
  assert.equal(await value(), updated);
  await shot("reopened");
  if (await page.locator(".palette-front[open]").count()) await close();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await edit(() => page.locator("#file").setInputFiles(path.resolve(__dirname, "../examples/open-branched-frame-study.json")));
  await clickPart("[data-extra-tube]");
  await page.locator("#drawing-tube-card").getByRole("button", {name:"Apri la scheda…"}).press("Enter");
  await page.locator("#topology-dialog[open]").waitFor();
  assert.ok(await page.locator("#panel-topology").evaluate(n => n.open));
  await shot("topology-drawing");
  await page.locator("#cancel-topology").press("Enter");
  await shot("topology-branched");
  await close();
  const mounted = JSON.parse(await fs.readFile(path.resolve(__dirname, "../examples/mixte-mounted-assembly-study.json"), "utf8"));
  mounted.drivetrain.chainrings[0].outer_diameter_mm = 180;
  await edit(() => page.locator("#file").setInputFiles({
    name:"chainring-clearance.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify(mounted)),
  }));
  await open("chain-stays");
  const chain = page.locator("#panel-chain-stays");
  await page.mouse.move(1, 1);
  await chain.locator(".diagram-selector select").selectOption({index:1});
  for (const [id, kind] of [["tire","tire"],["ring","sprocket_outer_envelope"]]) {
    await chain.locator('[data-for="chain-stay-' + id + '"]:visible').press("Enter");
    const expected = await page.evaluate(kind => Math.min(...window.frameResult.rear_triangle.clearance.rows
      .filter(row => row.stay_id === "chain_drive" && row.target_kind === kind && (kind === "tire" || row.target_id.startsWith("chainring_")))
      .map(row => row.lower_mm)), kind);
    assert.equal(Number(await page.locator("#chain-stay-" + id).inputValue()), Math.floor(expected * 100) / 100);
  }
  await shot("chain-stays-clearance");
  assert.deepEqual(errors, []);
  await page.close();
  console.log("PASS frame panels " + width + " × " + height);
}

(async () => {
  await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    for (const [w,h] of [[1366,768],[844,390],[390,844],[1650,962]]) await exercise(browser,w,h);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
