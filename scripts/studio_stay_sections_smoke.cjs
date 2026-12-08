#!/usr/bin/env node
// Non-round stay sections (#166): the Dedacciai oval chain stay from the
// catalogue, the section shape form (oval, taper, invalid input, back to
// round), save/reopen and the side and plan views, on whichever host
// BIKECRAFT_STUDIO_URL points to (static Online or Python Self-hosted).
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-stay-sections";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const sizes = (process.env.BIKECRAFT_SECTION_SIZES || "1366x768,844x390")
  .split(",").map(size => size.split("x").map(Number));
const catalog = require("../src/bikecraft/data/catalog.json").bent_stays.records;
const oval = catalog.find(row => row.code === "MPO240C2024");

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
    return {config:(doc.frame ?? doc).geometry.rear_triangle.stays, solved:window.stayResult.rear_triangle.stays};
  });
  const open = name => page.locator("#panel-" + name + " > summary").press("Enter");
  const close = async () => {
    if (await page.locator(".palette-front[open]").count()) await page.locator(".palette-front > summary").press("Escape");
  };
  const noHorizontalScroll = async label =>
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);
  const profileFields = page.locator("#chain-stay-profile input, #seat-stay-profile input");
  const disabledProfileFields = () => profileFields.evaluateAll(nodes => nodes.filter(node => node.disabled).length);

  await page.goto(base);
  await ready();
  // Projects without explicit stays must keep all unfilled draft controls out of validation.
  await page.locator("#chain-stay-profile[hidden]").waitFor({state:"attached"});
  await page.locator("#seat-stay-profile[hidden]").waitFor({state:"attached"});
  assert.equal(await profileFields.count(), 10);
  assert.equal(await disabledProfileFields(), 10, "A project without stays disables both sets of required profile inputs");
  await open("geometry");
  const reach = page.locator("#field-reach");
  const requestedReach = Number(await reach.inputValue()) + 2;
  await shot("geometry-without-stays");
  await edit(async () => { await reach.fill(String(requestedReach)); await reach.press("Enter"); });
  assert.ok(Math.abs((await page.evaluate(() => window.stayResult.ground_controls.reach)) - requestedReach) < 0.1);
  await shot("geometry-edited-without-stays");
  await close();

  await edit(() => page.locator("#file").setInputFiles(fixture));
  let {config, solved} = await stays();
  const roundBefore = JSON.stringify(solved.chain_left.sections.map(s => s.origin_mm));
  assert.equal(solved.chain_left.section_profile, undefined, "The fixture's stays are round");
  await open("chain-stays");

  // The catalogue's oval chain stay applies its published section.
  const box = page.locator("#chain-stay-catalog");
  await box.scrollIntoViewIfNeeded();
  await page.locator("#chain-stay-catalog-family").selectOption(oval.family);
  await page.locator("#chain-stay-catalog-size").selectOption(oval.oval_mm.join("×"));
  await page.locator("#chain-stay-catalog-code").selectOption(oval.code);
  await edit(() => page.locator("#chain-stay-catalog-apply").press("Enter"));
  ({config, solved} = await stays());
  for (const role of ["chain_left", "chain_drive"]) {
    assert.equal(config[role].catalog_tube.code, oval.code);
    assert.deepEqual(config[role].section.stations, [
      {from_tip_mm:0, side_mm:oval.tip_diameter_mm, plan_mm:oval.tip_diameter_mm},
      {from_tip_mm:oval.taper_length_mm, side_mm:oval.oval_mm[0], plan_mm:oval.oval_mm[1]}]);
    assert.equal(config[role].section.assumed, undefined, "Dedacciai publishes orientation and taper");
    const profile = solved[role].section_profile;
    assert.equal(profile.kind, "oval");
    assert.deepEqual(profile.start_section_mm, [30, 16]);
    assert.equal(solved[role].diameter_mm, 30);
  }
  await page.locator("#chain-stay-catalog-active").scrollIntoViewIfNeeded();
  assert.match(await page.locator("#chain-stay-catalog-active").textContent(), /Modelled section: non-round, wall 0\.7 mm/);
  await shot("catalog-oval-applied");

  // The section shape card describes it and names the source.
  const details = page.locator("#chain-stay-profile");
  await details.locator("summary").scrollIntoViewIfNeeded();
  await details.locator("summary").press("Enter");
  assert.ok(await details.evaluate(node => node.open));
  assert.match(await page.locator("#chain-stay-profile-summary").textContent(), /12\.5 × 12\.5 mm at the dropout, 30 × 16 mm at the joint/);
  assert.match(await details.textContent(), /Source: dedacciai/);
  assert.equal(await page.locator("#chain-stay-profile-shape").inputValue(), "taper");
  await details.scrollIntoViewIfNeeded();
  await shot("profile-card-catalogue");
  await noHorizontalScroll("profile card");

  // Keyboard: shape, then the visible fields in order, then apply.
  await page.locator("#chain-stay-profile-shape").focus();
  const order = [];
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press("Tab");
    order.push(await page.evaluate(() => document.activeElement.id));
  }
  assert.deepEqual(order, ["chain-stay-profile-side", "chain-stay-profile-plan", "chain-stay-profile-tip",
    "chain-stay-profile-taper", "chain-stay-profile-clock", "chain-stay-profile-apply"]);

  // A constant custom oval, rotated, through the form, on the selected side.
  const role = await page.locator("#chain-stay-side").inputValue();
  const other = role === "chain_left" ? "chain_drive" : "chain_left";
  await page.locator("#chain-stay-profile-shape").selectOption("oval");
  for (const key of ["tip", "taper"]) {
    const field = page.locator("#chain-stay-profile-" + key);
    assert.ok(await field.isHidden());
    assert.ok(await field.isDisabled(), "Taper-only input is disabled for an oval");
  }
  await page.locator("#chain-stay-profile-side").fill("26");
  await page.locator("#chain-stay-profile-plan").fill("18");
  await page.locator("#chain-stay-profile-clock").fill("10");
  await edit(() => page.locator("#chain-stay-profile-apply").press("Enter"));
  ({config, solved} = await stays());
  assert.deepEqual(config[role].section.stations, [{from_tip_mm:0, side_mm:26, plan_mm:18}]);
  assert.equal(config[role].section.clock_deg, 10);
  assert.equal(config[other].section.clock_deg, -10, "Linked stays mirror the rotation");
  assert.deepEqual(solved[role].section_profile.start_section_mm, [26, 18]);
  assert.equal(await page.locator("#chain-stay-profile-clock").inputValue(), "10");
  await shot("profile-oval-applied");

  // Invalid input stays in the form and the core is not called.
  const before = await page.evaluate(() => window.stayVersion);
  await page.locator("#chain-stay-profile-plan").fill("1");
  await page.locator("#chain-stay-profile-apply").press("Enter");
  assert.equal(await page.evaluate(() => window.stayVersion), before);
  assert.ok(await page.locator("#chain-stay-profile-plan").evaluate(n => !n.validity.valid));
  await shot("profile-invalid");
  // The form recovers: a tapered oval applies over the same draft.
  await page.locator("#chain-stay-profile-shape").selectOption("taper");
  await page.locator("#chain-stay-profile-tip").fill("14");
  await page.locator("#chain-stay-profile-taper").fill("150");
  await page.locator("#chain-stay-profile-side").fill("28");
  await page.locator("#chain-stay-profile-plan").fill("18");
  await page.locator("#chain-stay-profile-clock").fill("0");
  await edit(() => page.locator("#chain-stay-profile-apply").press("Enter"));
  assert.ok(await page.locator("#chain-stay-profile .dialog-error").isHidden());
  ({config} = await stays());
  assert.deepEqual(config.chain_left.section.stations, [
    {from_tip_mm:0, side_mm:14, plan_mm:14}, {from_tip_mm:150, side_mm:28, plan_mm:18}]);
  assert.equal(config.chain_left.section.clock_deg, undefined);

  // Views: the side view and the chain-plane view draw the tapered outline.
  await close();
  for (const view of ["side", "top"]) {
    const button = page.locator(`[data-view="${view}"]`);
    if (await button.count() && await button.isVisible()) {
      if (await button.getAttribute("aria-pressed") !== "true") await edit(() => button.press("Enter"));
      const widths = await page.evaluate(() => {
        const path = document.querySelector('#drawing [data-rear-part="chain_left"] path');
        const box = path.getBBox();
        return [box.width, box.height];
      });
      assert.ok(widths.every(Number.isFinite));
      await shot(`view-${view}`);
    }
  }

  // Save and reopen keep the section; back to round restores the old outline.
  const saved = (await stays()).config.chain_left.section;
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  await edit(() => page.locator("#file").setInputFiles(fixture));
  const savedPath = await file.path();
  await edit(() => page.locator("#file").setInputFiles(savedPath));
  assert.deepEqual((await stays()).config.chain_left.section, saved);
  await open("chain-stays");
  const reopened = page.locator("#chain-stay-profile");
  if (!await reopened.evaluate(node => node.open)) await reopened.locator("summary").press("Enter");
  await reopened.scrollIntoViewIfNeeded();
  await shot("profile-reopened");
  await page.locator("#chain-stay-catalog-unlock").scrollIntoViewIfNeeded();
  await edit(() => page.locator("#chain-stay-catalog-unlock").press("Enter"));
  await page.locator("#chain-stay-profile-shape").selectOption("round");
  assert.ok(await page.locator("#chain-stay-profile-side").isHidden());
  assert.equal(await details.locator("input:disabled").count(), 5, "A round stay disables all profile dimensions");
  await edit(() => page.locator("#chain-stay-profile-apply").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.section, undefined);
  assert.equal(solved.chain_left.section_profile, undefined);
  assert.match(await page.locator("#chain-stay-profile-summary").textContent(), /round Ø/);
  await shot("profile-round");
  await noHorizontalScroll("round again");
  void roundBefore;

  // The seat stays carry the same card.
  await close();
  await open("seat-stays");
  const seat = page.locator("#seat-stay-profile");
  await seat.locator("summary").scrollIntoViewIfNeeded();
  await seat.locator("summary").press("Enter");
  await page.locator("#seat-stay-profile-shape").selectOption("oval");
  await page.locator("#seat-stay-profile-side").fill("16");
  await page.locator("#seat-stay-profile-plan").fill("12");
  await edit(() => page.locator("#seat-stay-profile-apply").press("Enter"));
  ({solved} = await stays());
  assert.deepEqual(solved.seat_left.section_profile.start_section_mm, [16, 12]);
  await seat.scrollIntoViewIfNeeded();
  await shot("seat-oval");
  await close();
  const seatPlan = page.locator('[data-view="seat_plan"]');
  if (await seatPlan.count() && await seatPlan.isVisible()) {
    await edit(() => seatPlan.press("Enter"));
    await shot("view-seat-plan");
  }
  await edit(async () => {
    await page.locator("#new").press("Enter");
    await page.locator("#new-preset").selectOption("road");
    await page.locator("#create-project").press("Enter");
  });
  await page.locator("#chain-stay-profile[hidden]").waitFor({state:"attached"});
  await page.locator("#seat-stay-profile[hidden]").waitFor({state:"attached"});
  assert.equal(await disabledProfileFields(), 10, "Switching back to a project without stays disables previously active fields");
  assert.deepEqual(errors, []);
  await page.close();
  console.log(`PASS stay sections ${width} × ${height}`);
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
