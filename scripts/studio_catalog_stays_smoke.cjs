#!/usr/bin/env node
// Pre-bent catalogue stays (#135): choose, slide, change plane, save/reopen and
// unlock, on whichever host BIKECRAFT_STUDIO_URL points to (static or Python).
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-catalog-stays";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const sizes = [[1366, 768], [390, 844]];

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, locale:"it-IT", hasTouch:width === 390,
    deviceScaleFactor:Math.ceil(1650 / width)});
  const folder = path.join(out, String(width));
  await fs.mkdir(folder, {recursive:true});
  let sequence = 0;
  const shot = name => page.screenshot({path:path.join(folder, String(++sequence).padStart(2, "0") + "-" + name + ".png")});
  const errors = [];
  page.on("pageerror", err => { errors.push(err.message); console.error(err); });
  page.on("dialog", dialog => dialog.accept());
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", ({detail}) => {
    window.stayResult = detail;
    window.stayVersion = (window.stayVersion || 0) + 1;
  }));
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
  const close = () => page.locator(".palette-front > summary").press("Escape");
  const noHorizontalScroll = async label =>
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);

  await page.goto(base);
  await ready();
  await edit(() => page.locator("#file").setInputFiles(fixture));
  await open("chain-stays");
  const panel = page.locator("#panel-chain-stays");
  await panel.locator(".palette-front, [open]").first().waitFor().catch(() => {});
  const box = page.locator("#chain-stay-catalog");
  await box.scrollIntoViewIfNeeded();
  await shot("chain-before");
  assert.ok(await page.locator("#chain-stay-catalog-active").isHidden());

  // Filter by family and size, then choose a double-bend chain stay.
  await page.locator("#chain-stay-catalog-family").selectOption("Zona");
  await page.locator("#chain-stay-catalog-size").selectOption("24");
  const codes = await page.locator("#chain-stay-catalog-code option").evaluateAll(o => o.map(x => x.value));
  assert.ok(codes.includes("ZON114OV425133") && codes.every(c => c.startsWith("ZON")), codes.join());
  await page.locator("#chain-stay-catalog-code").selectOption("ZON114OV425133");
  assert.match(await page.locator("#chain-stay-catalog-preview").textContent(), /150 mm R230/);
  await shot("chain-selected");
  await edit(() => page.locator("#chain-stay-catalog-apply").press("Enter"));
  let {config, solved} = await stays();
  for (const role of ["chain_left", "chain_drive"]) {
    assert.equal(config[role].catalog_tube.code, "ZON114OV425133");
    assert.deepEqual(config[role].bends, []);
    assert.equal(config[role].diameter_mm, 24);
    assert.equal(solved[role].segments.filter(s => s.kind === "arc").length, 2);
    const [lo, hi] = solved[role].catalog_tube.stock_range_mm ?? solved[role].catalog_tube.tip_cut_range_mm;
    assert.ok(config[role].catalog_tube.tip_cut_mm >= lo - 0.05 && config[role].catalog_tube.tip_cut_mm <= hi + 0.05);
  }
  await page.locator("#chain-stay-catalog-active").waitFor();
  await page.locator("#chain-stay-catalog-active").scrollIntoViewIfNeeded();
  await shot("chain-applied");
  assert.ok(await page.locator("#chain-stay-bends").isHidden(), "Locked shape hides the bend editor");

  // Rigid slide inside the valid range moves both cuts.
  const report = solved.chain_left.catalog_tube;
  const [lo, hi] = report.stock_range_mm ?? report.tip_cut_range_mm;
  const target = Math.round(((lo + hi) / 2) * 2) / 2;
  await page.locator("#chain-stay-catalog-cut").fill(String(target));
  await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.catalog_tube.tip_cut_mm, target);
  assert.equal(config.chain_drive.catalog_tube.tip_cut_mm, target);
  assert.ok(Math.abs(solved.chain_left.catalog_tube.far_cut_mm - report.far_cut_mm) > 0.1);
  assert.equal(await page.locator("#chain-stay-catalog-cut").inputValue(), String(target));
  await shot("chain-slid");

  // Past the stock range the geometry stays valid and the card warns.
  if (report.stock_range_mm && report.tip_cut_range_mm[1] - report.stock_range_mm[1] > 4) {
    const short = Math.round(report.stock_range_mm[1] + 3);
    await page.locator("#chain-stay-catalog-cut").fill(String(short));
    await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));
    const warned = (await stays()).solved.chain_left.catalog_tube;
    assert.ok(warned.issues.some(issue => issue.code === "stock_short_far"));
    await page.locator("#chain-stay-catalog .catalog-stay-issues li").first().waitFor();
    await page.locator("#chain-stay-catalog .catalog-stay-issues").scrollIntoViewIfNeeded();
    await shot("chain-short-stock-warning");
    await page.locator("#chain-stay-catalog-cut").fill(String(target));
    await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));
  }

  // A slide outside the range is refused before reaching the core.
  const before = await page.evaluate(() => window.stayVersion);
  await page.locator("#chain-stay-catalog-cut").fill(String(Math.ceil(report.tip_cut_range_mm[1]) + 40));
  await page.locator("#chain-stay-catalog-update").press("Enter");
  await page.locator("#chain-stay-catalog .dialog-error:visible").waitFor();
  assert.equal(await page.evaluate(() => window.stayVersion), before);
  assert.ok(await page.locator("#chain-stay-catalog-cut").evaluate(n => n === document.activeElement));
  await shot("chain-invalid-slide");
  await page.locator("#chain-stay-catalog-cut").fill(String(target));

  // Side-view plane: the stay leaves the horizontal plane.
  await page.locator("#chain-stay-catalog-plane").selectOption("90");
  await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.catalog_tube.plane_deg, 90);
  const zs = solved.chain_left.points.map(p => p[2]);
  assert.ok(Math.max(...zs) - Math.min(...zs) > 1, "Bends now show in the side view");
  await shot("chain-side-plane");
  await page.locator("#chain-stay-catalog-plane").selectOption("0");
  await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));

  // Save and reopen keep code, slide and plane.
  const saved = (await stays()).config.chain_left.catalog_tube;
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  await edit(() => page.locator("#file").setInputFiles(fixture));
  assert.equal((await stays()).config.chain_left.catalog_tube, undefined);
  const savedPath = await file.path();
  await edit(() => page.locator("#file").setInputFiles(savedPath));
  assert.deepEqual((await stays()).config.chain_left.catalog_tube, saved);
  await shot("chain-reopened");

  // Plan view shows the fitted shape.
  if (await page.locator(".palette-front[open]").count()) await close();
  const plan = page.locator('[data-view="top"]');
  if (await plan.count() && await plan.isVisible()) {
    if (await plan.getAttribute("aria-pressed") !== "true") await edit(() => plan.click());
    await shot("chain-plan-view");
  }

  // Unlock turns it into a custom bent stay with the same vertices.
  if (!await page.locator("#panel-chain-stays").evaluate(n => n.open)) await open("chain-stays");
  const points = (await stays()).solved.chain_left.points;
  await page.locator("#chain-stay-catalog-unlock").scrollIntoViewIfNeeded();
  await edit(() => page.locator("#chain-stay-catalog-unlock").press("Enter"));
  ({config, solved} = await stays());
  assert.equal(config.chain_left.catalog_tube, undefined);
  assert.equal(config.chain_left.bends.length, 2);
  solved.chain_left.points.forEach((p, i) => p.forEach((v, j) => assert.ok(Math.abs(v - points[i][j]) < 1e-6)));
  assert.ok(await page.locator("#chain-stay-catalog-active").isHidden());
  await page.locator("#chain-stay-bends").scrollIntoViewIfNeeded();
  await shot("chain-unlocked");
  await noHorizontalScroll("chain stays");
  await close();

  // Seat stays use the same card.
  await open("seat-stays");
  await page.locator("#seat-stay-catalog").scrollIntoViewIfNeeded();
  await page.locator("#seat-stay-catalog-code").selectOption("ZON615560133CR");
  await edit(() => page.locator("#seat-stay-catalog-apply").press("Enter"));
  ({config} = await stays());
  assert.equal(config.seat_drive.catalog_tube.code, "ZON615560133CR");
  await page.locator("#seat-stay-catalog-active").scrollIntoViewIfNeeded();
  await shot("seat-applied");
  await noHorizontalScroll("seat stays");
  // Dedacciai has a documented shape with no blank length. The only
  // editable placement control on the fitted partial row is its rotation.
  const seatPicker = page.locator("#seat-stay-catalog-code");
  const sourceRow = require("../src/bikecraft/data/catalog.json").bent_stays.records.find(row => row.code === "MPV160B207");
  await seatPicker.selectOption(sourceRow.code);
  const partialPreview = page.locator("#seat-stay-catalog-preview");
  assert.match(await partialPreview.textContent(), /Quote parziali.*Tagli e scorrimento/);
  const sourceLink = page.locator("#seat-stay-catalog a");
  assert.match(await sourceLink.getAttribute("href"), /dedacciai.com.*#page=12$/);
  await partialPreview.scrollIntoViewIfNeeded();
  await shot("dedacciai-selected");
  await edit(() => page.locator("#seat-stay-catalog-apply").press("Enter"));
  ({config, solved} = await stays());
  for (const role of ["seat_left", "seat_drive"]) {
    assert.deepEqual(config[role].catalog_tube.pair_axis, sourceRow.pair_axis);
    const stay = solved[role];
    const report = stay.catalog_tube;
    for (const key of ["stock_length_mm", "tip_cut_mm", "far_cut_mm", "tip_cut_range_mm", "stock_range_mm"]) {
      assert.equal(report[key], null, key);
    }
    assert.ok(Math.abs(report.used_length_mm - stay.length_mm) < 1e-6);
    assert.deepEqual(stay.segments.filter(segment => segment.kind === "arc").map(arc => arc.radius_mm), [230, 150]);
  }
  const seatActive = page.locator("#seat-stay-catalog-active");
  const seatCut = page.locator("#seat-stay-catalog-cut");
  assert.ok(await seatCut.isDisabled() && await seatCut.isHidden());
  assert.ok(await page.locator("#seat-stay-catalog-range").isHidden());
  await seatActive.locator('dd').last().scrollIntoViewIfNeeded();
  assert.equal(await seatActive.locator('dd:visible').count(), 1);
  await shot("dedacciai-fitted");
  const seatPlane = page.locator("#seat-stay-catalog-plane");
  await seatPlane.focus();
  await seatPlane.press("Tab");
  assert.ok(await page.locator("#seat-stay-catalog-update").evaluate(el => el === document.activeElement));
  await seatPlane.selectOption("90");
  await shot("dedacciai-rotation-selected");
  await edit(() => page.locator("#seat-stay-catalog-update").press("Enter"));
  assert.equal((await stays()).config.seat_left.catalog_tube.plane_deg, 90);
  await shot("dedacciai-rotated");
  await close();
  await shot("dedacciai-panel-closed");
  await edit(() => page.locator('[data-view="seat_plan"]').press("Enter"));
  await shot("dedacciai-seat-plan");
  await noHorizontalScroll("Dedacciai partial dimensions");

  // A synthetic two-plane snapshot checks the views without supplying
  // invented Dedacciai measurements. It is also used in STEP tests and engine comparisons.
  const twoPlane = require("../tests/fixtures/catalog_two_plane_pair_axis.json");
  const spatialDoc = JSON.parse(await fs.readFile(fixture, "utf8"));
  for (const side of ["left", "drive"]) {
    Object.assign(spatialDoc.geometry.rear_triangle.stays[`chain_${side}`], {bends:[], catalog_tube:twoPlane});
  }
  await edit(() => page.locator("#file").setInputFiles({name:"two-plane.json", mimeType:"application/json",
    buffer:Buffer.from(JSON.stringify(spatialDoc))}));
  await shot("two-plane-reopened");
  const twoPlaneArcs = (await stays()).solved.chain_left.segments.filter(segment => segment.kind === "arc");
  assert.equal(twoPlaneArcs.length, 2);
  assert.ok(Math.abs(twoPlaneArcs[0].normal.reduce((sum, component, i) => sum + component * twoPlaneArcs[1].normal[i], 0)) < 1e-9);
  for (const view of ["side", "top"]) {
    await edit(() => page.locator(`[data-view="${view}"]`).press("Enter"));
    await shot(`two-plane-${view}`);
  }
  const member = page.locator('#drawing [data-rear-part="chain_drive"]');
  await member.press("Enter");
  const card = page.locator('#drawing-tube-card[data-member="chainstay_drive"]');
  const developed = card.getByText("Sviluppato", {exact:true}).locator("xpath=following-sibling::dd");
  await developed.waitFor();
  const shown = Number((await developed.textContent()).replace(" mm", "").replace(",", "."));
  assert.ok(Math.abs(shown - (await stays()).solved.chain_drive.length_mm) < .11);
  await shot("two-plane-inspector");
  assert.deepEqual(errors, []);
  await page.close();
  console.log(`PASS catalog stays ${width} × ${height}`);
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
