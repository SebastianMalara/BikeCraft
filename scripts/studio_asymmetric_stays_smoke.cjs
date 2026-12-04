#!/usr/bin/env node
// Different stays per side (#136, #137): the option in the chain and seat stay
// cards and in the plan views, per-side section, attachment points, catalogue
// stay with its slide, clearances by side, save/reopen and turning it off, on
// whichever host BIKECRAFT_STUDIO_URL points to (static or Python).
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const out = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-asymmetric-stays";
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/bridge_miters.json");
const assembly = path.resolve(__dirname, "../tests/fixtures/rear_clearance_assumed_29.json");
const sizes = [[1366, 768], [844, 390]];
const close = (a, b) => Math.abs(a - b) < 1e-9;

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, locale:"it-IT", hasTouch:width === 844,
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
  const state = () => page.evaluate(() => {
    const doc = window.stayResult.document;
    const rear = (doc.frame ?? doc).geometry.rear_triangle;
    return {rear, config:rear.stays, solved:window.stayResult.rear_triangle.stays, sides:window.stayResult.stay_sides};
  });
  const open = async name => {
    if (!await page.locator("#panel-" + name).evaluate(n => n.open)) await page.locator("#panel-" + name + " > summary").press("Enter");
  };
  const closePanel = () => page.locator(".palette-front > summary").press("Escape");
  const noHorizontalScroll = async label =>
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);
  const toggle = async family => {
    const box = page.locator(`#${family}-stay-per-side`);
    await box.scrollIntoViewIfNeeded();
    await box.focus();
    await edit(() => page.keyboard.press("Space"));
  };
  const mirrored = (left, drive) => close(left.diameter_mm, drive.diameter_mm) && close(left.wall_mm, drive.wall_mm)
    && left.end_offset_mm.every((v, i) => close(v, i === 1 ? -drive.end_offset_mm[i] : drive.end_offset_mm[i]))
    && left.start_offset_mm.every((v, i) => close(v, i === 1 ? -drive.start_offset_mm[i] : drive.start_offset_mm[i]))
    && JSON.stringify(left.catalog_tube ?? null) === JSON.stringify(drive.catalog_tube ?? null);

  const source = JSON.parse(await fs.readFile(assembly, "utf8"));
  source.brakes = {rear:{}};
  const mounted = path.join(folder, "mounted-disc.json");
  await fs.writeFile(mounted, JSON.stringify(source));
  await page.goto(base);
  await ready();
  await edit(() => page.locator("#file").setInputFiles(fixture));
  await open("chain-stays");
  await page.locator("#chain-stay-per-side").scrollIntoViewIfNeeded();
  assert.equal(await page.locator("#chain-stay-per-side").isChecked(), false);
  assert.equal(await page.locator("#chain-stay-per-side-help").getAttribute("data-l10n"), "rear.perSide.offHelp");
  assert.equal(await page.locator("#chain-stay-section-apply").getAttribute("data-l10n"), "rear.sectionBoth");
  const table = page.locator("#chain-stay-side-clearance");
  assert.equal(await table.locator("tbody tr").count(), 3);
  await shot("chain-off");

  // Off: a section edit on the drive side reaches both stays.
  await page.locator("#chain-stay-side").selectOption("chain_drive");
  await page.locator("#chain-stay-diameter").fill("20");
  await edit(() => page.locator("#chain-stay-section-apply").press("Enter"));
  let {config, sides} = await state();
  assert.equal(config.chain_left.diameter_mm, 20);
  assert.equal(config.chain_drive.diameter_mm, 20);
  assert.equal(sides.chain.per_side, false);

  // On, by keyboard: the flag is saved and the geometry does not move.
  const before = (await state()).solved.chain_left.points;
  await toggle("chain");
  let solved;
  ({config, sides, solved} = await state());
  assert.equal((await state()).rear.chain_stays_per_side, true);
  assert.deepEqual(solved.chain_left.points, before);
  assert.equal(await page.locator("#chain-stay-per-side-help").getAttribute("data-l10n"), "rear.perSide.onHelp");
  assert.ok(await page.locator("#chain-stay-per-side").evaluate(n => n === document.activeElement));
  await shot("chain-on");

  // Drive side: section and dropout attachment change that side only.
  await page.locator("#chain-stay-diameter").fill("22");
  await edit(() => page.locator("#chain-stay-section-apply").press("Enter"));
  const details = page.locator("#chain-stay-attachment");
  await details.locator("summary").scrollIntoViewIfNeeded();
  await details.locator("summary").press("Enter");
  const outward = page.locator("#chain-stay-end-outward");
  await outward.fill("3");
  await shot("chain-attachment");
  await edit(() => page.locator("#chain-stay-attachment-apply").press("Enter"));
  ({config} = await state());
  assert.equal(config.chain_drive.diameter_mm, 22);
  assert.equal(config.chain_left.diameter_mm, 20);
  assert.equal(config.chain_drive.end_offset_mm[1], -3);
  assert.notEqual(config.chain_left.end_offset_mm[1], 3);

  // Left side: a catalogue bent stay with its own slide.
  await page.locator("#chain-stay-side").selectOption("chain_left");
  await page.locator("#chain-stay-catalog").scrollIntoViewIfNeeded();
  assert.equal(await page.locator("#chain-stay-catalog-apply").getAttribute("data-l10n"), "rear.catalog.applySide");
  await page.locator("#chain-stay-catalog-code").selectOption("ZON114OV425133");
  await edit(() => page.locator("#chain-stay-catalog-apply").press("Enter"));
  ({config, solved} = await state());
  assert.equal(config.chain_left.catalog_tube.code, "ZON114OV425133");
  assert.equal(config.chain_drive.catalog_tube, undefined);
  const report = solved.chain_left.catalog_tube;
  const [lo, hi] = report.stock_range_mm ?? report.tip_cut_range_mm;
  const target = Math.round(((lo + hi) / 2) * 2) / 2;
  await page.locator("#chain-stay-catalog-cut").fill(String(target));
  assert.equal(await page.locator("#chain-stay-catalog-update").getAttribute("data-l10n"), "rear.catalog.updateSide");
  await edit(() => page.locator("#chain-stay-catalog-update").press("Enter"));
  ({config, solved} = await state());
  assert.equal(config.chain_left.catalog_tube.tip_cut_mm, target);
  assert.equal(config.chain_drive.catalog_tube, undefined);
  await page.locator("#chain-stay-catalog-active").scrollIntoViewIfNeeded();
  await shot("chain-left-catalog");

  await noHorizontalScroll("chain stays per side");

  // Plan view: the same option, drawn per side.
  await closePanel();
  const plan = page.locator('[data-view="top"]');
  if (await plan.count() && await plan.isVisible()) {
    if (await plan.getAttribute("aria-pressed") !== "true") await edit(() => plan.click());
    assert.equal(await page.locator("#plane-stays-per-side").isChecked(), true);
    assert.equal(await page.locator('[data-stay-reading="chain_drive"]').count(), 1);
    await shot("chain-plan-per-side");
    await edit(() => page.locator('[data-view="side"]').click());
  }

  // Save and reopen keep both sides and the option.
  const saved = (await state()).rear;
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#save").press("Enter")]);
  await edit(() => page.locator("#file").setInputFiles(fixture));
  assert.equal((await state()).rear.chain_stays_per_side, undefined);
  const savedPath = await file.path();
  await edit(() => page.locator("#file").setInputFiles(savedPath));
  assert.deepEqual((await state()).rear, saved);
  await open("chain-stays");
  assert.equal(await page.locator("#chain-stay-per-side").isChecked(), true);
  await page.locator("#chain-stay-per-side").scrollIntoViewIfNeeded();
  await shot("chain-reopened");

  // Off again: the selected side (drive) is copied, mirrored, onto the other.
  await page.locator("#chain-stay-side").selectOption("chain_drive");
  await toggle("chain");
  let rear;
  ({config, rear, sides} = await state());
  assert.equal(rear.chain_stays_per_side, undefined);
  assert.ok(mirrored(config.chain_left, config.chain_drive));
  assert.equal(config.chain_left.end_offset_mm[1], 3);
  assert.equal(sides.chain.per_side, false);
  await shot("chain-off-mirrored");
  await closePanel();

  // Seat stays: on, then a left-side section only.
  await open("seat-stays");
  await toggle("seat");
  await page.locator("#seat-stay-side").selectOption("seat_left");
  await page.locator("#seat-stay-wall").fill("1");
  await edit(() => page.locator("#seat-stay-section-apply").press("Enter"));
  ({config, rear} = await state());
  assert.equal(rear.seat_stays_per_side, true);
  assert.equal(config.seat_left.wall_mm, 1);
  assert.notEqual(config.seat_drive.wall_mm, 1);
  assert.equal(await page.locator("#seat-stay-side-clearance tbody tr").count(), 2);
  await page.locator("#seat-stay-per-side").scrollIntoViewIfNeeded();
  await shot("seat-on");
  await noHorizontalScroll("seat stays per side");

  // Dedacciai bent stays (#165) per side: a pair-axis partial row on the drive
  // side only, its own rotation, then a different row on the other side.
  const rows = require("../src/bikecraft/data/catalog.json").bent_stays.records;
  const dedacciai = code => rows.find(row => row.code === code);
  const seatCode = page.locator("#seat-stay-catalog-code");
  const seatApply = page.locator("#seat-stay-catalog-apply");
  const seatUpdate = page.locator("#seat-stay-catalog-update");
  await page.locator("#seat-stay-side").selectOption("seat_drive");
  await page.locator("#seat-stay-catalog").scrollIntoViewIfNeeded();
  assert.equal(await seatApply.getAttribute("data-l10n"), "rear.catalog.applySide");
  await seatCode.selectOption("MPV160B207");
  await edit(() => seatApply.press("Enter"));
  ({config, solved} = await state());
  assert.deepEqual(config.seat_drive.catalog_tube.pair_axis, dedacciai("MPV160B207").pair_axis);
  assert.equal(config.seat_left.catalog_tube, undefined);
  assert.equal(config.seat_left.wall_mm, 1);
  assert.equal(solved.seat_drive.catalog_tube.stock_length_mm, null);
  assert.equal(solved.seat_drive.catalog_tube.angle_reference, "pair_axis");
  assert.equal(solved.seat_left.catalog_tube, undefined);
  assert.ok(await page.locator("#seat-stay-catalog-cut").isHidden());
  assert.equal(await seatUpdate.getAttribute("data-l10n"), "rear.catalog.updateRotationSide");
  await page.locator("#seat-stay-catalog-plane").selectOption("90");
  await edit(() => seatUpdate.press("Enter"));
  ({config} = await state());
  assert.equal(config.seat_drive.catalog_tube.plane_deg, 90);
  assert.equal(config.seat_left.catalog_tube, undefined);
  await page.locator("#seat-stay-catalog-active").scrollIntoViewIfNeeded();
  await shot("seat-drive-dedacciai");
  await page.locator("#seat-stay-side").selectOption("seat_left");
  await seatCode.selectOption("MPV160B206");
  await edit(() => seatApply.press("Enter"));
  ({config, solved} = await state());
  assert.deepEqual(config.seat_left.catalog_tube.pair_axis, dedacciai("MPV160B206").pair_axis);
  assert.equal(config.seat_drive.catalog_tube.code, "MPV160B207");
  assert.equal(config.seat_drive.catalog_tube.plane_deg, 90);
  assert.notEqual(solved.seat_left.length_mm, solved.seat_drive.length_mm);
  assert.equal((await state()).sides.seat.per_side, true);
  await page.locator("#seat-stay-catalog-active").scrollIntoViewIfNeeded();
  await shot("seat-left-dedacciai");
  await noHorizontalScroll("Dedacciai stays per side");
  await closePanel();

  // Clearances by side on a mounted assembly with a rear disc: tyre, chainring
  // and disc/caliper for each side; a thicker drive stay changes only its column.
  await edit(() => page.locator("#file").setInputFiles(mounted));
  await open("chain-stays");
  await toggle("chain");
  const sideTable = page.locator("#chain-stay-side-clearance");
  await sideTable.scrollIntoViewIfNeeded();
  const read = () => sideTable.locator("tbody td").allTextContents();
  const first = await read();
  assert.equal(first.length, 6);
  assert.ok(first.every(text => /mm$/.test(text)), first.join());
  await page.locator("#chain-stay-side").selectOption("chain_drive");
  await page.locator("#chain-stay-diameter").fill("26");
  await page.locator("#chain-stay-wall").fill("0.9");
  await edit(() => page.locator("#chain-stay-section-apply").press("Enter"));
  const second = await read();
  assert.notEqual(second[0], first[0], "drive tyre clearance follows the drive stay");
  assert.equal(second[1], first[1], "non-drive tyre clearance is unchanged");
  await sideTable.scrollIntoViewIfNeeded();
  await shot("chain-clearance-by-side");
  await noHorizontalScroll("clearance by side");
  assert.deepEqual(errors, []);
  await page.close();
  console.log(`PASS asymmetric stays ${width} × ${height}`);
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
