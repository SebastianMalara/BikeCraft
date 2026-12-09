#!/usr/bin/env node
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require("playwright");
const { families } = require("../src/bikecraft/data/metal_starters.json");

const url = process.env.BIKECRAFT_STUDIO_URL;
const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const axe = process.env.BIKECRAFT_AXE_PATH;
const layouts = [
  { name: "desktop", viewport: { width: 1366, height: 768 }, deviceScaleFactor: 1.3 },
  { name: "phone", viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 4.3 },
  { name: "narrow", viewport: { width: 390, height: 844 }, deviceScaleFactor: 4.3 },
];

async function ready(page) {
  await page.locator("#save:enabled").waitFor();
  await page.locator("#drawing svg").waitFor();
}

function current(page) {
  return page.evaluate(() => window.__preview.document);
}

async function selectWithKeyboard(page, control, value) {
  const options = await control.locator("option").evaluateAll(nodes =>
    nodes.map(node => ({value: node.value, label: node.textContent.toLowerCase()})));
  const label = options.find(option => option.value === value).label;
  const length = options.some(option => option.value !== value && option.label[0] === label[0]) ? 2 : 1;
  await control.focus();
  await page.keyboard.type(label.slice(0, length));
  await page.keyboard.press("Tab");
  assert.equal(await control.inputValue(), value);
}

async function checkChooser(browser, layout) {
  const { name, ...options } = layout;
  const page = await browser.newPage({ locale: "en", acceptDownloads: true, ...options });
  const dir = path.join(output, name);
  await fs.mkdir(dir, { recursive: true });
  const capture = filename => page.screenshot({path: path.join(dir, filename + ".png")});
  const chooser = page.locator("#new-project");
  const starter = chooser.locator("#new-preset");
  const purpose = chooser.locator("#metal-purpose");
  const archetype = chooser.locator("#metal-archetype");
  const size = chooser.locator("#metal-size");
  const choose = (control, value) => name === "phone" ? control.selectOption(value)
    : selectWithKeyboard(page, control, value);
  let audited = false;
  try {
    await page.addInitScript({path: axe});
    await page.addInitScript(() => {
      document.addEventListener("bikecraft:preview", ({detail}) => { window.__preview = detail; });
    });
    await page.goto(url);
    if (name === "phone") {
      const rotate = page.getByRole("dialog", { name: "Rotate your device" });
      await rotate.waitFor();
      await capture("portrait-entry");
      await page.setViewportSize({width: 844, height: 390});
      await rotate.waitFor({state: "hidden"});
    }
    await ready(page);
    await capture("before");
    for (const family of families) {
      for (const row of family.sizes) {
        const key = row.id;
        await page.locator("#new").press("Enter");
        await chooser.waitFor();
        await capture(key + "-dialog");
        await starter.selectOption("metal-starters");
        await capture(key + "-metal");
        if (!audited) {
          const violations = await page.evaluate(async () => (await window.axe.run("#new-project")).violations);
          assert.deepEqual(violations.map(item => ({id:item.id, nodes:item.nodes.map(node => node.target)})), []);
          audited = true;
        }
        await choose(purpose, family.purpose);
        await capture(key + "-purpose");
        await choose(archetype, family.id);
        await capture(key + "-archetype");
        await choose(size, row.size);
        await capture(key + "-size");
        assert.ok(await chooser.evaluate(dialog => dialog.scrollWidth <= dialog.clientWidth + 1));
        if (name === "phone" && key === "metal_endurance_road_s") {
          await page.setViewportSize({width: 390, height: 844});
          const rotate = page.getByRole("dialog", { name: "Rotate your device" });
          await rotate.waitFor();
          await capture(key + "-portrait-paused");
          await page.setViewportSize({width: 844, height: 390});
          await rotate.waitFor({state: "hidden"});
          assert.equal(await size.inputValue(), row.size);
          await capture(key + "-landscape-resumed");
        }
        await chooser.locator("#create-project").press("Enter");
        await chooser.waitFor({state: "hidden"});
        await ready(page);
        const first = await current(page);
        assert.equal(first.geometry.source_id, key);
        assert.equal(first.geometry.name, row.label);
        assert.equal(first.geometry.stack, row.geometry.stack);
        assert.equal(first.geometry.reach, row.geometry.reach);
        assert.match(first.evidence.fork_length.reference, /\/metal-starters\.md$/);
        await capture(key + "-opened");
        const downloading = page.waitForEvent("download");
        await page.locator("#save").press("Enter");
        const download = await downloading;
        const saved = path.join(dir, key + ".json");
        await download.saveAs(saved);
        assert.deepEqual(JSON.parse(await fs.readFile(saved, "utf8")), first);
        await page.evaluate(() => { window.metalBeforeReopen = window.__preview; });
        await page.locator("#file").setInputFiles(saved);
        await page.waitForFunction(() => window.__preview !== window.metalBeforeReopen &&
          !document.querySelector("#save").disabled);
        await ready(page);
        assert.deepEqual(await current(page), first);
        await capture(key + "-reopened");
        if (row.size === "M") console.log(name, key, "opened, saved and reopened");
      }
    }
    console.log(name, "18 projects opened, saved and reopened. Axe passed.");
  } finally {
    await page.close();
  }
}

async function main() {
  assert.ok(url && output && axe, "Set BIKECRAFT_STUDIO_URL, BIKECRAFT_UX_ARTIFACTS and BIKECRAFT_AXE_PATH");
  const browser = await chromium.launch();
  try {
    for (const layout of layouts) await checkChooser(browser, layout);
  } finally {
    await browser.close();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
