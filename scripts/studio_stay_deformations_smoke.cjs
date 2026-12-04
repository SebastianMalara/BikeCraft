#!/usr/bin/env node
// Local stay crimps and dimples (#167): a single-side chain stay dimple and a
// seat stay crimp through the Crimps and dimples card, keyboard order, an
// invalid depth, a refused placement, undo/redo, the views, save and reopen,
// on whichever host BIKECRAFT_STUDIO_URL points to (Online or Self-hosted).
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-stay-deformations";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const sizes = (process.env.BIKECRAFT_SECTION_SIZES || "1366x768,844x390")
  .split(",").map(size => size.split("x").map(Number));

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, locale:"en-GB", hasTouch:width < 900,
    deviceScaleFactor:Math.max(1, Math.ceil(1650 / width))});
  const folder = path.join(out, `${width}x${height}`);
  await fs.mkdir(folder, {recursive:true});
  let sequence = 0;
  const shot = name => page.screenshot({path:path.join(folder, String(++sequence).padStart(2, "0") + "-" + name + ".png")});
  const errors = [];
  page.on("pageerror", err => { errors.push(err.message); console.error(err); });
  page.on("dialog", dialog => dialog.accept());
  await page.addInitScript(() => {
    if (!localStorage.getItem("bikecraft:preferences:v1")) localStorage.setItem("bikecraft:preferences:v1", JSON.stringify({ui_language:"en"}));
    document.addEventListener("bikecraft:preview", ({detail}) => {
      window.stayResult = detail;
      window.stayVersion = (window.stayVersion || 0) + 1;
    });
  });
  const ready = () => page.waitForFunction(() => window.stayResult && !document.querySelector("#save").disabled);
  const edit = async action => {
    const before = await page.evaluate(() => window.stayVersion);
    await action();
    await page.waitForFunction(n => window.stayVersion > n, before);
    await ready();
  };
  const stays = () => page.evaluate(() => {
    const doc = window.stayResult.document;
    return {config:(doc.frame ?? doc).geometry.rear_triangle.stays, solved:window.stayResult.rear_triangle.stays,
      rear:(doc.frame ?? doc).geometry.rear_triangle};
  });
  const open = name => page.locator("#panel-" + name + " > summary").press("Enter");
  const close = async () => {
    if (await page.locator(".palette-front[open]").count()) await page.locator(".palette-front > summary").press("Escape");
  };
  const noHorizontalScroll = async label =>
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);
  const card = family => page.locator(`#${family}-stay-deformations`);
  const field = (family, index, key) => page.locator(`#${family}-stay-deform-${index}-${key}`);

  await page.goto(base);
  await ready();
  await edit(() => page.locator("#file").setInputFiles(fixture));
  let {config, solved, rear} = await stays();
  assert.equal(config.chain_left.deformations, undefined, "The fixture has no deformation");
  const plainVolume = solved.chain_left.sections.length;
  await open("chain-stays");

  // Per side: the dimple goes on the left chain stay only.
  const perSide = page.locator("#chain-stay-per-side");
  if (await perSide.count() && !await perSide.isChecked()) await edit(() => perSide.check());
  const sideSelect = page.locator("#chain-stay-side");
  if (await sideSelect.inputValue() !== "chain_left") {
    await sideSelect.selectOption("chain_left");
  }
  const details = card("chain");
  await details.locator("summary").scrollIntoViewIfNeeded();
  await details.locator("summary").press("Enter");
  assert.ok(await details.evaluate(node => node.open));
  assert.match(await page.locator("#chain-stay-deform-summary").textContent(), /No local deformation/);
  assert.ok(await page.locator("#chain-stay-deform-apply").isEnabled());
  await page.locator("#chain-stay-deform-add").press("Enter");
  assert.equal(await page.evaluate(() => document.activeElement.id), "chain-stay-deform-0-shape");
  // Keyboard: shape, then the fields in order, remove, add, apply.
  const order = [];
  for (let i = 0; i < 9; i++) {
    await page.keyboard.press("Tab");
    order.push(await page.evaluate(() => document.activeElement.id));
  }
  assert.deepEqual(order, ["chain-stay-deform-0-position", "chain-stay-deform-0-length", "chain-stay-deform-0-depth",
    "chain-stay-deform-0-radius", "chain-stay-deform-0-face", "chain-stay-deform-0-transition",
    "chain-stay-deform-0-remove", "chain-stay-deform-add", "chain-stay-deform-apply"]);
  await field("chain", 0, "position").fill("200");
  await field("chain", 0, "length").fill("80");
  await field("chain", 0, "depth").fill("3");
  await field("chain", 0, "radius").fill("20");
  await field("chain", 0, "transition").fill("20");
  await details.scrollIntoViewIfNeeded();
  await shot("dimple-draft");
  await edit(() => page.locator("#chain-stay-deform-apply").press("Enter"));
  ({config, solved, rear} = await stays());
  assert.deepEqual(config.chain_left.deformations,
    [{from_tip_mm:200, length_mm:80, depth_mm:3, shape:"dimple", radius_mm:20, transition_mm:20}]);
  assert.equal(config.chain_drive.deformations, undefined, "Only the selected side is pressed");
  const resolved = solved.chain_left.section_profile.deformations[0];
  assert.equal(resolved.depth_mm, 3);
  const pressed = solved.chain_left.sections.filter(plane => plane.section?.kind === "outline");
  assert.ok(pressed.length > 10, "The drawing planes carry the pressed outline");
  assert.match(await page.locator("#chain-stay-deform-summary").textContent(), /Local deformations: 1 \(3 mm @ 200 mm/);
  await shot("dimple-applied");
  await noHorizontalScroll("deformation card");

  // An invalid depth stays in the form; a refused placement shows the core's reason.
  let before = await page.evaluate(() => window.stayVersion);
  await field("chain", 0, "depth").fill("0");
  await page.locator("#chain-stay-deform-apply").press("Enter");
  assert.equal(await page.evaluate(() => window.stayVersion), before);
  assert.ok(await field("chain", 0, "depth").evaluate(n => !n.validity.valid));
  await field("chain", 0, "depth").fill("3");
  await field("chain", 0, "position").fill("5");
  await page.locator("#chain-stay-deform-apply").press("Enter");
  const alert = page.locator("#chain-stay-deformations .dialog-error");
  await alert.waitFor({state:"visible"});
  assert.match(await alert.textContent(), /inside the tube/i);
  assert.equal(await page.evaluate(() => window.stayVersion), before);
  await shot("placement-refused");
  await field("chain", 0, "position").fill("200");

  // Undo removes the dimple, redo restores it.
  await close();
  await edit(() => page.locator("#undo-edit").press("Enter"));
  ({config} = await stays());
  assert.equal(config.chain_left.deformations, undefined);
  await edit(() => page.locator("#redo-edit").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.deformations.length, 1);

  // Views: the chain-plane view draws the dimple in the outline and marks it.
  for (const view of ["side", "top"]) {
    const button = page.locator(`[data-view="${view}"]`);
    if (await button.count() && await button.isVisible()) {
      if (await button.getAttribute("aria-pressed") !== "true") await edit(() => button.press("Enter"));
      const marks = await page.locator('#drawing [data-stay-deformation^="chain_left"]').count();
      assert.equal(marks, 1, `${view} view marks the dimple`);
      await shot(`view-${view}`);
    }
  }

  // The seat stays: a linked crimp on top of a seat stay.
  await open("seat-stays");
  const seat = card("seat");
  await seat.locator("summary").scrollIntoViewIfNeeded();
  await seat.locator("summary").press("Enter");
  await page.locator("#seat-stay-deform-add").press("Enter");
  await field("seat", 0, "shape").selectOption("flat");
  assert.ok(await field("seat", 0, "radius").isHidden());
  await field("seat", 0, "position").fill("250");
  await field("seat", 0, "length").fill("40");
  await field("seat", 0, "depth").fill("2");
  await field("seat", 0, "face").fill("90");
  await field("seat", 0, "transition").fill("10");
  await edit(() => page.locator("#seat-stay-deform-apply").press("Enter"));
  ({config, solved} = await stays());
  for (const role of ["seat_left", "seat_drive"]) {
    assert.deepEqual(config[role].deformations,
      [{from_tip_mm:250, length_mm:40, depth_mm:2, shape:"flat", transition_mm:10, face_deg:90}], role);
  }
  assert.ok(Math.abs(solved.seat_left.section_profile.volume_mm3 - solved.seat_drive.section_profile.volume_mm3)
    < 1e-6 * solved.seat_left.section_profile.volume_mm3, "Linked seat stays mirror the crimp");
  await seat.scrollIntoViewIfNeeded();
  await shot("seat-crimp");
  await close();
  const seatPlan = page.locator('[data-view="seat_plan"]');
  if (await seatPlan.count() && await seatPlan.isVisible()) {
    await edit(() => seatPlan.press("Enter"));
    await shot("view-seat-plan");
  }

  // Save and reopen keep both declarations.
  const saved = (await stays()).config;
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  await edit(() => page.locator("#file").setInputFiles(fixture));
  const savedPath = await file.path();
  await edit(() => page.locator("#file").setInputFiles(savedPath));
  ({config, solved} = await stays());
  for (const role of ["chain_left", "seat_left", "seat_drive"]) assert.deepEqual(config[role].deformations, saved[role].deformations);
  assert.equal(solved.chain_left.section_profile.deformations.length, 1);
  await open("chain-stays");
  // A reopened project shows the drive side first, which has no dimple.
  assert.equal(await sideSelect.inputValue(), "chain_drive");
  assert.equal(await field("chain", 0, "depth").count(), 0);
  await sideSelect.selectOption("chain_left");
  const reopened = card("chain");
  if (!await reopened.evaluate(node => node.open)) await reopened.locator("summary").press("Enter");
  await reopened.scrollIntoViewIfNeeded();
  assert.equal(await field("chain", 0, "depth").inputValue(), "3");
  await shot("reopened");

  // Removing the dimple returns the round stay.
  await field("chain", 0, "remove").press("Enter");
  assert.equal(await page.evaluate(() => document.activeElement.id), "chain-stay-deform-add");
  await edit(() => page.locator("#chain-stay-deform-apply").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.deformations, undefined);
  assert.equal(solved.chain_left.section_profile, undefined);
  assert.equal(solved.chain_left.sections.length, plainVolume);
  void rear;
  assert.deepEqual(errors, []);
  await page.close();
  console.log(`PASS stay deformations ${width} × ${height}`);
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
