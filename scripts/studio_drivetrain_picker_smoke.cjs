"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL;
const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const fixture = path.resolve(__dirname, "../tests/fixtures/core_contract/v1/assembly_flat.json");

async function smoke(page, name) {
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", ({detail}) => {
    window.drivePreview = detail;
    window.driveRevision = (window.driveRevision ?? 0) + 1;
  }));
  const folder = path.join(output, name);
  await fs.mkdir(folder, {recursive:true});
  const shot = async step => {
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1),
      "Studio must fit the viewport horizontally");
    await page.screenshot({path:path.join(folder, step + ".png")});
  };
  const ready = () => page.locator("#save:not([disabled])").waitFor();
  const open = async file => {
    const revision = await page.evaluate(() => window.driveRevision ?? 0);
    await page.locator("#file").setInputFiles(file);
    await page.waitForFunction(old => window.driveRevision > old, revision);
    await ready();
  };
  const dialog = page.locator("#drivetrain-wizard");
  const next = dialog.locator(".actions .primary");
  const advance = async () => {
    await dialog.locator(".actions .primary:not(:disabled)").waitFor();
    await next.press("Enter");
  };
  const picker = slot => dialog.locator(`[data-drive-wizard="${slot}"]`);
  const summary = page.locator(".drive-fit-issues > summary");

  try {
    await page.goto(url);
    await ready();
    await open(fixture);
    await shot("01-before");
    const mounted = await page.locator("#change-drivetrain").isVisible();
    if (!mounted && !await page.locator("#attach-drivetrain").isVisible()) {
      await page.locator("#panel-drivetrain > summary").press("Enter");
    }
    const change = await page.locator("#change-drivetrain").isVisible() ? "#change-drivetrain" : "#attach-drivetrain";
    await page.locator(change).press("Enter");
    await shot("02-type");
    await advance();
    await picker("frontTeeth").fill("40 / 24");
    await shot("03-chainrings");
    await advance();
    await picker("rearTeeth").fill("11 / 13 / 15 / 17 / 19 / 21 / 24 / 28 / 32 / 36");
    await shot("04-cassette");
    await advance();
    const rear = picker("rear_derailleur");
    const front = picker("front_derailleur");
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    const options = () => rear.locator("option").evaluateAll(rows => rows
      .filter(row => row.value).map(({value, textContent}) => [value, textContent]));
    const filtered = await options();
    assert.ok(filtered.length > 0);
    assert.ok(filtered.some(([id]) => id === "shimano-rd-rx400"));
    assert.ok(filtered.every(([, label]) => /\b10(?:v|s)\b/.test(label)));
    assert.ok(!filtered.some(([id]) => id === "shimano-rd-m5130-gs"));
    await rear.selectOption("shimano-rd-rx400");
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    const chain = picker("chain");
    await dialog.locator('[data-drive-wizard="chain"]:not(:disabled)').waitFor();
    assert.deepEqual(await chain.locator("option").evaluateAll(rows => rows.map(row => row.value).filter(Boolean)),
      ["shimano-cn-hg54"]);
    await shot("05-filtered");
    const toggle = dialog.locator(".drive-compat-toggle input");
    await toggle.press("Space");
    const expanded = await options();
    assert.ok(expanded.length > filtered.length);
    assert.ok(expanded.some(([id, label]) => id === "shimano-rd-m5130-gs" && /LINKGLIDE/.test(label)));
    assert.ok(expanded.some(([id]) => id === "shimano-rd-r9250"));
    assert.ok(await rear.locator('optgroup option[value="shimano-rd-m5130-gs"]').count());
    const frontId = await front.locator("option").evaluateAll(rows =>
      rows.find(row => row.textContent.includes("FD-RX820"))?.value);
    assert.ok(frontId);
    await front.selectOption(frontId);
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    await rear.selectOption("shimano-rd-m5130-gs");
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    await toggle.press("Space");
    assert.equal(await rear.inputValue(), "shimano-rd-m5130-gs");
    await toggle.press("Space");
    await dialog.locator('[data-drive-wizard="chain"]:not(:disabled)').waitFor();
    await chain.selectOption("shimano-cn-hg54");
    await dialog.locator('[data-drive-wizard="chain"]:not(:disabled)').waitFor();
    await rear.scrollIntoViewIfNeeded();
    await shot("06-incompatible");
    await advance();
    await dialog.locator('[data-fit-status="error"]').first().waitFor();
    const rows = await dialog.locator(".drive-fit-checks li").allTextContents();
    assert.ok(rows.some(line => /Capacità.*41.*32.*Errore/.test(line)));
    assert.ok(rows.some(line => /Velocità posteriori.*10.*12.*Errore/.test(line)));
    assert.ok(rows.every(line => /richiesto.*componente/.test(line)));
    assert.ok(await next.isEnabled(), "A hard fit error must not disable Apply");
    await dialog.locator(".drive-fit-checks").last().scrollIntoViewIfNeeded();
    await shot("07-review");
    await advance();
    await dialog.waitFor({state:"hidden"});
    await summary.waitFor();
    assert.match(await summary.textContent(), /Errore/);
    await summary.press("Enter");
    assert.ok(await page.locator(".drive-fit-issues li[data-fit-status=error]").count());
    await shot("08-applied");

    const download = page.waitForEvent("download");
    await page.locator("#save").press("Enter");
    const saved = path.join(folder, "saved-project.json");
    await (await download).saveAs(saved);
    const savedDocument = JSON.parse(await fs.readFile(saved, "utf8"));
    assert.equal(savedDocument.drivetrain.catalog.rear_derailleur_id, "shimano-rd-m5130-gs");
    assert.equal(savedDocument.drivetrain.catalog.chain_id, "shimano-cn-hg54");
    await page.locator("#undo-edit").press("Enter");
    await page.waitForFunction(() => window.drivePreview.document.drivetrain?.catalog?.rear_derailleur_id !== "shimano-rd-m5130-gs");
    await page.locator("#redo-edit").press("Enter");
    await page.waitForFunction(() => window.drivePreview.document.drivetrain?.catalog?.rear_derailleur_id === "shimano-rd-m5130-gs");
    await open(saved);
    assert.match(await summary.textContent(), /Errore/);
    assert.ok(await summary.isVisible());
    await summary.press("Enter");
    await shot("09-reopened");

    await page.locator("#change-drivetrain").press("Enter");
    await advance();
    await advance();
    await picker("rearTeeth").fill("11 / 13 / 15 / 17 / 19 / 21 / 24 / 28 / 32 / 37");
    await advance();
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    await front.selectOption("");
    await dialog.locator('[data-drive-wizard="rear_derailleur"]:not(:disabled)').waitFor();
    await toggle.press("Space");
    await rear.selectOption("shimano-rd-rx400");
    await advance();
    await dialog.locator('[data-fit-status="warning"]').first().waitFor();
    assert.equal(await dialog.locator('[data-fit-status="error"]').count(), 0);
    await advance();
    await dialog.waitFor({state:"hidden"});
    assert.match(await summary.textContent(), /Avviso/);
    assert.ok(await summary.evaluate(node => {
      const {x, y, width, height} = node.getBoundingClientRect();
      return document.activeElement === node && node.contains(document.elementFromPoint(x + width / 2, y + height / 2));
    }), "The fit badge should be in view and focused after Apply");
    await shot("10-margin-applied");
    assert.deepEqual(errors, []);
    console.log(`${name}: ${filtered.length} filtered rear derailleurs, ${expanded.length} expanded, applied, undo/redo and reopened`);
  } finally {
    await page.close();
  }
}

async function main() {
  assert.ok(url && output, "Set BIKECRAFT_STUDIO_URL and BIKECRAFT_UX_ARTIFACTS");
  if (process.argv.includes("--zoom")) {
    const context = await chromium.launchPersistentContext("", {
      channel:"chrome", viewport:null, locale:"it-IT", args:["--window-size=1800,1060"],
    });
    try {
      const page = context.pages()[0];
      const measure = () => page.evaluate(() => ({width:innerWidth, dpr:devicePixelRatio}));
      const initial = await measure();
      await page.goto("chrome://settings");
      await page.evaluate(() => new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await page.goto(url);
      const zoom = await measure();
      assert.equal(zoom.dpr, initial.dpr * 2);
      assert.ok(Math.abs(initial.width / 2 - zoom.width) < 2);
      await smoke(page, "200-percent");
    } finally {
      await context.close();
    }
    return;
  }
  const browser = await chromium.launch({channel: "chrome"});
  try {
    const desktop = await browser.newPage({viewport:{width:1366, height:768}, locale:"it-IT", deviceScaleFactor:2});
    await smoke(desktop, "1366x768");
    const phone = await browser.newPage({viewport:{width:390, height:844}, locale:"it-IT", deviceScaleFactor:3, isMobile:true, hasTouch:true});
    await phone.goto(url);
    const rotation = phone.locator("#studio-rotate-device");
    await rotation.waitFor({state:"visible"});
    await fs.mkdir(output, {recursive:true});
    await phone.screenshot({path:path.join(output, "390x844-rotate.png")});
    await phone.setViewportSize({width:844, height:390});
    await rotation.waitFor({state:"hidden"});
    await smoke(phone, "844x390");
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
