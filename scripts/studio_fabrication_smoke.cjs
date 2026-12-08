// #159: one workshop destination links the scaled sheet, construction dimensions
// and a printable 1:1 miter; the export dialog opens the sheet for the same view;
// the tube editor keeps its contextual joint route. Keyboard, six languages, a11y.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");
const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const sizes = (process.env.BIKECRAFT_SMOKE_SIZES || "1366x768,844x390,390x844").split(",").map(size => size.split("x").map(Number));

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, deviceScaleFactor:Math.ceil(Math.max(1, 1650/width, 962/height)), bypassCSP:true});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.setDefaultTimeout(30000);
  const dir = artifacts && path.join(artifacts, width + "x" + height);
  if (dir) await fs.mkdir(dir, {recursive:true});
  let count = 0;
  const shot = async state => {
    if (dir) await page.screenshot({timeout:60000, animations:"disabled", path:path.join(dir, String(++count).padStart(2, "0") + "-" + state + ".png")});
  };
  const el = selector => page.locator(selector);
  const focused = () => page.evaluate(() => document.activeElement?.id || document.activeElement?.localName);
  const noOverflow = async () => assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "no horizontal page scroll");
  async function audit(selector) {
    const violations = await page.evaluate(async target => (await window.axe.run(target, {runOnly:{
      type:"tag", values:["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]}})).violations.map(v => [v.id, v.nodes.map(n => n.target)]), selector);
    assert.deepEqual(violations, []);
  }
  async function closeWith(dialog) {
    await page.keyboard.press("Escape");
    await el(dialog).waitFor({state:"hidden"});
  }

  await page.goto(base);
  await el("#save:enabled").waitFor();
  await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js")});
  await setStudioLanguage(page, "it");
  await shot("start");

  // A named task opens the workshop hub with the keyboard.
  await el("#open-studio-tasks").focus();
  await page.keyboard.press("Enter");
  const task = el("#studio-tasks-dialog [data-studio-task='fabrication']");
  await task.waitFor();
  assert.equal(await task.textContent(), "Prepara la fabbricazione");
  await task.focus();
  await shot("task-chooser");
  await page.keyboard.press("Enter");
  const hub = el("#fabrication-dialog");
  await hub.waitFor();
  assert.equal(await focused(), "fabrication-sheet");
  for (const id of ["sheet", "workshop", "construction", "miter"]) {
    assert.equal(await el("#fabrication-" + id).isEnabled(), true, id + " is available");
  }
  await noOverflow();
  await audit("#fabrication-dialog");
  await shot("hub");
  await closeWith("#fabrication-dialog");
  assert.equal(await focused(), "open-studio-tasks");

  // The scaled sheet opens from the hub and keeps the active (plan) view.
  await el("[data-view='top']").click();
  await page.waitForFunction(() => document.querySelector("[data-view='top']").getAttribute("aria-pressed") === "true");
  await el("#view-more").click();
  await el("#open-fabrication").click();
  await hub.waitFor();
  await page.keyboard.press("Enter");
  await el("#sheet-dialog").waitFor();
  assert.equal(await el("#sheet-view-name").textContent(), "Vista: Piano foderi orizzontali");
  await shot("hub-sheet-plan-view");
  await closeWith("#sheet-dialog");
  assert.equal(await focused(), "view-more", "focus returns to the launcher");

  // The export dialog's sheet reference is a command for the same view.
  await el("#open-drawing-export").click();
  const link = el("#export-open-sheet");
  await link.waitFor();
  assert.equal(await link.evaluate(node => node.localName), "button");
  await audit("#drawing-export-dialog");
  await shot("export-sheet-link");
  await link.focus();
  await page.keyboard.press("Enter");
  await el("#sheet-dialog").waitFor();
  assert.equal(await el("#drawing-export-dialog").isVisible(), false);
  assert.equal(await el("#sheet-view-name").textContent(), "Vista: Piano foderi orizzontali");
  assert.equal(await el("[data-view='top']").getAttribute("aria-pressed"), "true");
  await el("#sheet-calculate").click();
  await el("#sheet-result:not([hidden])").waitFor();
  assert.match(await el("#sheet-preview").innerHTML(), /<svg/);
  await shot("sheet-from-export");
  await closeWith("#sheet-dialog");
  await el("[data-view='side']").click();

  // Construction dimensions: workshop dialog and the construction CSV section.
  const openHub = async () => {
    await el("#open-studio-tasks").click();
    await el("#studio-tasks-dialog [data-studio-task='fabrication']").click();
    await hub.waitFor();
  };
  await openHub();
  await el("#fabrication-workshop").press("Enter");
  await el("#workshop-dialog").waitFor();
  await shot("hub-workshop");
  await closeWith("#workshop-dialog");
  assert.equal(await focused(), "open-studio-tasks");
  await openHub();
  await el("#fabrication-construction").press("Enter");
  await el("#drawing-export-dialog").waitFor();
  assert.equal(await el("#construction-export").getAttribute("open"), "");
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector("#construction-export > summary")), true);
  await shot("hub-construction");
  await closeWith("#drawing-export-dialog");

  // A printable 1:1 miter: the miter dialog opens with the print PDF selected.
  await openHub();
  await el("#fabrication-miter").press("Enter");
  await el("#miter-dialog").waitFor();
  assert.equal(await el("#miter-format").inputValue(), "pdf");
  await el("#compute-miter").click();
  await el("#download-miter:enabled").waitFor();
  assert.equal(await el("#miter-format").inputValue(), "pdf");
  assert.equal(await el("#miter-paper-field").isVisible(), true);
  assert.match(await el("#download-miter").textContent(), /PDF 1:1/);
  await shot("hub-miter-pdf");
  const download = page.waitForEvent("download");
  await el("#download-miter").click();
  const file = await download;
  assert.match(file.suggestedFilename(), /\.pdf$/);
  await closeWith("#miter-dialog");
  assert.equal(await focused(), "open-studio-tasks");

  // The tube editor keeps the contextual joint route and lists the hub.
  await el("#panel-tubes > summary").press("Enter");
  await el("#open-miter").scrollIntoViewIfNeeded();
  assert.equal(await el("#open-miter").isEnabled(), true);
  assert.equal(await el("#open-fabrication-tubes").isEnabled(), true);
  await shot("tubes-workshop-group");
  await el("#open-fabrication-tubes").press("Enter");
  await hub.waitFor();
  await closeWith("#fabrication-dialog");
  assert.equal(await focused(), "open-fabrication-tubes");
  await el("#panel-tubes > summary").click();

  // Six languages: every hub string is translated (no keys, no Italian fallback).
  const italian = await hub.evaluate(node => node.innerText);
  for (const language of ["en", "de", "fr", "es", "pt"]) {
    await setStudioLanguage(page, language);
    await openHub();
    const copy = await hub.evaluate(node => node.innerText);
    assert.doesNotMatch(copy, /fabrication\.|tasks\.|sheet\./);
    assert.notEqual(copy, italian);
    await noOverflow();
    await shot("hub-" + language);
    await closeWith("#fabrication-dialog");
    await el("#open-drawing-export").click();
    assert.doesNotMatch(await el("#drawing-export-help").innerText(), /export\./);
    if (language === "en") assert.equal(await el("#export-open-sheet").textContent(), "Scaled drawing sheet");
    await closeWith("#drawing-export-dialog");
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
  console.log("studio fabrication smoke passed");
})().catch(error => { console.error(error); process.exit(1); });
