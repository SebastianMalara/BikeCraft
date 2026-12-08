#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "build/studio-orientation";
const labels = {
  it: "Ruota il dispositivo", en: "Rotate your device", de: "Gerät drehen",
  es: "Gira el dispositivo", fr: "Tournez votre appareil", pt: "Rode o dispositivo",
};
const phone = {width: 390, height: 844};
const tablet = {width: 768, height: 1024};
const landscape = ({width, height}) => ({width: height, height: width});

async function run(browser, portrait, locale, startInLandscape = false) {
  const page = await browser.newPage({
    locale, viewport: startInLandscape ? landscape(portrait) : portrait, hasTouch: true, isMobile: true,
    deviceScaleFactor: Math.max(1650 / portrait.width, 962 / portrait.width),
  });
  const capture = name => page.screenshot({path: path.join(output, `${locale}-${portrait.width}-${name}.png`)});
  const prompt = page.getByRole("dialog", {name: labels[locale]});
  try {
    await page.goto(url);
    if (startInLandscape) {
      await page.locator("#save:enabled").waitFor();
      assert.equal(await prompt.isVisible(), false);
      await capture("landscape-entry");
      await page.setViewportSize(portrait);
    }
    await prompt.waitFor();
    assert.equal(await page.locator(":focus").getAttribute("id"), "studio-rotate-title");
    await capture("portrait");
    await page.keyboard.press("Escape");
    assert.ok(await prompt.isVisible());
    await page.setViewportSize(landscape(portrait));
    await prompt.waitFor({state: "hidden"});
    await page.locator("#save:enabled").waitFor();
    await capture("landscape");
    const geometry = page.locator("#panel-geometry > summary");
    const reach = page.locator("#field-reach");
    await geometry.press("Enter");
    await reach.waitFor();
    await capture("geometry");
    const editedReach = Number(await reach.inputValue()) + 2;
    await reach.fill(String(editedReach));
    await reach.press("Enter");
    const undo = page.locator("#undo-edit");
    const error = page.locator("#status.error");
    await page.waitForFunction(() => !document.querySelector("#undo-edit").disabled ||
      document.querySelector("#status").classList.contains("error"));
    if (await error.isVisible()) {
      await capture("geometry-error");
      assert.fail(`${locale} ${portrait.width}px: ${await error.textContent()}`);
    }
    assert.ok(await undo.isEnabled());
    await capture("unsaved-geometry");
    await geometry.press("Escape");
    await page.locator("#open-preferences").press("Enter");
    const preferences = page.locator("#preferences-dialog");
    await preferences.waitFor();
    const grid = page.locator("#preferences-canvas-grid");
    const priorGrid = await grid.isChecked();
    await grid.press("Space");
    assert.equal(await grid.isChecked(), !priorGrid);
    const focused = "preferences-canvas-grid";
    await capture("workflow");
    await page.setViewportSize(portrait);
    await prompt.waitFor();
    await capture("workflow-paused");
    await page.setViewportSize(landscape(portrait));
    await prompt.waitFor({state: "hidden"});
    assert.ok(await preferences.isVisible());
    assert.equal(await page.evaluate(() => document.activeElement.id), focused);
    assert.equal(await grid.isChecked(), !priorGrid);
    await capture("workflow-restored");
    await page.locator("#preferences-close").press("Enter");
    await geometry.press("Enter");
    await reach.waitFor();
    assert.equal(Number(await reach.inputValue()), editedReach);
    assert.ok(await undo.isEnabled());
    await capture("unsaved-geometry-restored");
  } finally { await page.close(); }
}

(async () => {
  await fs.mkdir(output, {recursive: true});
  const browser = await chromium.launch();
  try {
    for (const locale of Object.keys(labels)) await run(browser, phone, locale, locale === "en");
    await run(browser, tablet, "en", true);
    const desktop = await browser.newPage({viewport: phone, deviceScaleFactor: 4.24});
    await desktop.goto(url);
    await desktop.locator("#save:enabled").waitFor();
    assert.equal(await desktop.locator("#studio-rotate-device").isVisible(), false);
    await desktop.screenshot({path: path.join(output, "desktop-narrow.png")});
    await desktop.close();
    const mobileWithMouse = await browser.newPage({viewport: phone, deviceScaleFactor: 4.24,
      userAgent: "Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36"});
    await mobileWithMouse.goto(url);
    assert.equal(await mobileWithMouse.evaluate(() => matchMedia("(pointer: fine)").matches), true);
    await mobileWithMouse.locator("#studio-rotate-device:modal").waitFor();
    await mobileWithMouse.screenshot({path: path.join(output, "phone-with-mouse.png")});
    await mobileWithMouse.close();
    console.log("Orientation: 6 phone languages, 1 tablet and 1 narrow desktop passed, plus a phone with a mouse.");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
