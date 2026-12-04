"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require("playwright");
const cases = require("../tests/fixtures/drive_systems.json");
const fixture = path.resolve(__dirname, "../examples/albarda-custom-assembly.json");
const url = process.env.BIKECRAFT_STUDIO_URL;
const output = process.env.BIKECRAFT_UX_ARTIFACTS;

async function checkResult(page, scenario) {
  const { status, ratio } = await page.evaluate(() => {
    const { drivetrain } = window.drivePreview;
    return {
      status: drivetrain.catalog?.internal_drive?.status ?? drivetrain.metrics.sizing.status,
      ratio: drivetrain.metrics.selected?.internal_ratio,
    };
  });
  assert.equal(status, scenario.expectation.status, scenario.name);
  if (scenario.expectation.ratio !== undefined) assert.equal(ratio, scenario.expectation.ratio, scenario.name);
}

async function exercise(browser, width, height, scenarios) {
  const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor, locale: "en-US" });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", ({ detail }) => {
    window.drivePreview = detail;
    window.driveRevision = (window.driveRevision ?? 0) + 1;
  }));
  const folder = path.join(output, `${width}x${height}`);
  await fs.mkdir(folder, { recursive: true });
  const shot = name => page.screenshot({ path: path.join(folder, name + ".png") });
  const ready = () => page.locator("#save:not([disabled])").waitFor();
  const openDetails = async id => {
    const details = page.locator(id);
    if (!await details.evaluate(element => element.open)) await details.locator(":scope > summary").press("Enter");
  };
  const open = async file => {
    const revision = await page.evaluate(() => window.driveRevision);
    await page.locator("#file").setInputFiles(file);
    await page.waitForFunction(old => window.driveRevision > old, revision);
    await ready();
  };
  const submit = (operation, changes) => page.evaluate(async ({operation, changes}) => {
    const studio = await import(document.querySelector('script[src$="/studio.js"]').src);
    return studio.commitProjectEdit(operation, changes, { id: "drive.updated" });
  }, { operation, changes });

  try {
    await page.goto(url);
    await ready();
    await shot("00-before");
    const catalog = await page.evaluate(async () => (await (await fetch("/api/project")).json()).catalog_references);
    for (const [index, scenario] of scenarios.entries()) {
      const prefix = `${String(index + 1).padStart(2, "0")}-${scenario.name}`;
      await open(fixture);
      await shot(prefix + "-opened-base");
      const drive = scenario.edits.drivetrain_changes;
      if (drive.catalog) {
        assert.ok(catalog.components.some(r => r.id === drive.catalog.internal_drive.id));
      } else {
        const chosen = drive.sizing.gates;
        for (const sku of [chosen.belt_part_number, chosen.front_sprocket_part_number, chosen.rear_sprocket_part_number]) {
          assert.ok(catalog.components.some(r => r.sku === sku), sku);
        }
      }
      if (!await page.evaluate(() => Boolean(window.drivePreview.document.drivetrain))) {
        assert.equal(await submit("assembly.drivetrain", {}), true);
        await shot(prefix + "-attached");
      }
      assert.equal(await submit("project.geometry", scenario.edits), true, scenario.name);
      await checkResult(page, scenario);
      await shot(prefix + "-applied");
      if (drive.catalog || scenario.name === "gates-cdx") {
        await openDetails("#panel-drivetrain");
        await shot(prefix + "-drivetrain");
        await openDetails("#drive-grid");
        await shot(prefix + "-rings");
        if (drive.catalog) {
          await page.locator("[data-drive-ratio]").waitFor();
          const ratio = await page.evaluate(() => window.drivePreview.drivetrain.metrics.selected.ratio);
          assert.ok((await page.locator("[data-drive-ratio]").textContent()).endsWith(ratio.toFixed(2)));
          await page.locator("[data-drive-more]").press("Enter");
          await shot(prefix + "-advanced");
          assert.equal((await page.locator("#drivetrain-ratio").textContent()).trim(), ratio.toFixed(2));
          await openDetails("#drivetrain-gears");
          await page.locator("#drivetrain-gears td[data-selected]").scrollIntoViewIfNeeded();
          assert.ok((await page.locator("#drivetrain-gears td[data-selected]").textContent()).startsWith(ratio.toFixed(2)));
          await shot(prefix + "-gear-table");
        } else {
          await page.locator("[data-drive-more]").press("Enter");
          await shot(prefix + "-advanced");
          await openDetails("#drive-sizing");
          await page.locator("#drive-sizing-result").scrollIntoViewIfNeeded();
          assert.match(await page.locator("#drive-sizing-result").textContent(), /Gates CDX/);
          assert.match(await page.locator("#drive-sizing-candidates").textContent(), /11M-115T-12CTS BLUE/);
          await shot(prefix + "-candidate");
        }
        await page.locator("#panel-drivetrain > summary").press("Enter");
        await shot(prefix + "-closed");
      }
      const download = page.waitForEvent("download");
      await page.locator("#save").press("Enter");
      const saved = path.join(folder, prefix + ".json");
      await (await download).saveAs(saved);
      await shot(prefix + "-saved");
      await open(saved);
      await checkResult(page, scenario);
      const selection = await page.evaluate(() => window.drivePreview.document.drivetrain);
      assert.deepEqual(selection.catalog ?? selection.sizing.gates,
        drive.catalog ?? Object.fromEntries(Object.entries(drive.sizing.gates).filter(([, value]) => value !== null)));
      await shot(prefix + "-reopened");
    }
    assert.deepEqual(errors, []);
    console.log(`${width}×${height}: ${scenarios.length} catalog-backed selections saved and reopened`);
  } finally {
    await page.close();
  }
}

async function main() {
  assert.ok(url && output, "Set BIKECRAFT_STUDIO_URL and BIKECRAFT_UX_ARTIFACTS");
  const browser = await chromium.launch();
  const selected = cases.filter(scenario => [
    "powershift-1", "schlumpf-mountain-drive-arm-130-1", "gates-cdx",
    "gates-cdx-no-opening", "gates-cdx-missing-travel", "gates-cdn", "gates-cdc",
  ].includes(scenario.name));
  try {
    for (const [width, height] of [[1366, 768], [844, 390], [390, 844]]) {
      await exercise(browser, width, height, selected);
    }
  } finally {
    await browser.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
