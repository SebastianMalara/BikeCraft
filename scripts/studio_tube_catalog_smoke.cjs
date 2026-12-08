#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8769";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const generic = "nominal/38x1/0.7/1x750";

async function exercise(browser, width, height, zoomContext) {
  const scale = Math.max(1650 / width, 962 / height) + .01;
  const context = zoomContext ?? await browser.newContext({
    viewport:{width,height}, deviceScaleFactor:scale, locale:"en-GB", hasTouch:width === 844,
  });
  const page = context.pages()[0] ?? await context.newPage();
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.on("dialog", dialog => dialog.accept());
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", event => {
    window.preview = event.detail;
    window.previewCount = (window.previewCount ?? 0) + 1;
  }));
  const folder = artifacts && path.join(artifacts, zoomContext ? "zoom200" : String(width));
  if (folder) await fs.mkdir(folder, {recursive:true});
  const capture = folder && zoomContext ? await context.newCDPSession(page) : null;
  let m = 0;
  async function shot(name, control) {
    await control?.scrollIntoViewIfNeeded();
    if (!folder) return;
    const file = path.join(folder, `after-${String(++m).padStart(2, "0")}-${name}.png`);
    if (capture) {
      const {data} = await capture.send("Page.captureScreenshot", {format:"png"});
      await fs.writeFile(file, Buffer.from(data, "base64"));
    } else await page.screenshot({path:file});
  }
  const ready = () => page.locator("#save:enabled").waitFor();
  const top = page.locator("#field-top_tube");
  const down = page.locator("#field-down_tube");
  const topSupplier = page.locator("#field-top_tube-supplier");
  const topSeries = page.locator("#field-top_tube-series");
  const topFilter = page.locator("#field-top_tube-filter");
  const downSupplier = page.locator("#field-down_tube-supplier");
  const downSeries = page.locator("#field-down_tube-series");
  const downFilter = page.locator("#field-down_tube-filter");
  const launcher = page.locator("#panel-tubes > summary");
  const code = role => page.evaluate(role => {
    const doc = window.preview.document;
    return (doc.frame ?? doc).geometry[role].code;
  }, role);
  async function waitForCode(role, selected) {
    await page.waitForFunction(([role, selected]) => {
      const doc = window.preview?.document;
      return (doc?.frame ?? doc)?.geometry?.[role].code === selected;
    }, [role, selected]);
    await ready();
  }

  try {
    await page.goto(url);
    await ready();
    await shot("studio");
    await launcher.press("Enter");
    await shot("initial-picker", top);
    assert.equal(await topSupplier.inputValue(), "columbus");
    assert.deepEqual(await topSupplier.locator("option").allTextContents(), ["Generic", "Columbus", "Dedacciai", "Reynolds"]);
    assert.match(await page.locator("#field-top_tube-source").textContent(), /Columbus.*2021.*page 1[34]/);
    const initialCode = await top.inputValue();
    const previewCount = await page.evaluate(() => window.previewCount);

    await page.getByRole("combobox", {name:"Top tube Supplier",exact:true}).press("r");
    assert.equal(await topSupplier.inputValue(), "reynolds");
    await shot("supplier-reynolds", topSupplier);
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.id), "field-top_tube-series");
    await page.keyboard.press("8");
    assert.equal(await topSeries.inputValue(), "853");
    await shot("series-853", topSeries);
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.id), "field-top_tube-filter");
    await topFilter.fill("no-such-tube");
    await page.getByText("No matching tubes", {exact:true}).waitFor();
    assert.equal(await top.inputValue(), initialCode);
    await shot("no-match", top);
    await topFilter.fill("bx2110l");
    assert.deepEqual(await top.locator("option").evaluateAll(options => options.map(option => option.value)),
      [initialCode, "BX2110L"]);
    assert.equal(await page.evaluate(() => window.previewCount), previewCount);
    await shot("code-filtered", top);
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.id), "field-top_tube");
    await page.keyboard.press("b");
    await waitForCode("top_tube", "BX2110L");
    assert.match(await page.locator("#field-top_tube-source").textContent(), /Reynolds.*2019.*page 11/);
    assert.match(await top.getAttribute("aria-describedby"), /field-top_tube-source-note/);
    assert.equal(await page.locator("#field-top_tube-source-note").textContent(), "Archived catalogue");
    await shot("reynolds-assigned", page.locator("#field-top_tube-source-note"));

    await top.press("Escape");
    assert.equal(await page.locator("#panel-tubes").getAttribute("open"), null);
    await shot("picker-closed");
    await launcher.press("Enter");
    assert.equal(await topFilter.inputValue(), "bx2110l");
    assert.equal(await downSupplier.inputValue(), "columbus");
    await shot("filters-preserved", topFilter);
    await downSupplier.selectOption("generic");
    await shot("supplier-generic", downSupplier);
    await downSeries.selectOption("butted");
    await shot("series-butted", downSeries);
    await downFilter.fill("38");
    await shot("sizes-filtered", down);
    await down.selectOption(generic);
    await waitForCode("down_tube", generic);
    const genericNote = page.locator("#field-down_tube-source-note");
    assert.match(await genericNote.textContent(), /Nominal design dimensions.*No product for sale/);
    assert.equal(await page.locator("#field-down_tube-source").isVisible(), false);
    assert.equal(await down.getAttribute("aria-describedby"), "field-down_tube-source-note");
    assert.match(await down.locator("option:checked").textContent(), /Ø38 × 1\/0\.7\/1 × 750 mm/);
    await shot("nominal-assigned", genericNote);

    await page.locator("#open-workshop").press("Enter");
    await page.locator("#workshop-fixture-results").waitFor();
    await shot("workshop-fixture");
    await page.locator("#workshop-show-cutlist").press("Enter");
    await shot("workshop-cutlist");
    await page.locator("#workshop-member-details > summary").press("Enter");
    assert.equal(await page.locator("#workshop-member").inputValue(), "down_tube");
    const trim = page.locator("#workshop-member-summary dt").filter({hasText:"End trim"}).locator("xpath=following-sibling::dd[1]");
    const margin = Number.parseFloat(await trim.textContent());
    assert.ok(margin > 0 && margin < 750, `Remaining trim margin: ${margin}`);
    await shot("stock-margin", trim);
    await page.locator("#workshop-close").press("Enter");
    await shot("workshop-closed");

    const saving = page.waitForEvent("download");
    await page.locator("#save").press("Enter");
    const file = await fs.readFile(await (await saving).path());
    await shot("project-saved");

    await downSupplier.selectOption("dedacciai");
    await shot("supplier-dedacciai", downSupplier);
    await downSeries.selectOption("AEGIS");
    await shot("series-aegis", downSeries);
    await down.selectOption("MTV350E309");
    await page.locator("#geometry-recovery").waitFor();
    assert.match(await page.locator("#geometry-recovery-message").textContent(), /stock tube is too short/i);
    assert.equal(await down.getAttribute("aria-invalid"), "true");
    assert.equal(await code("down_tube"), generic);
    await shot("stock-too-short", page.locator("#geometry-recovery-message"));
    await downSeries.selectOption("K-19 Titanium");
    await shot("series-titanium", downSeries);
    await down.selectOption("MTQ440T101");
    await waitForCode("down_tube", "MTQ440T101");
    assert.match(await page.locator("#field-down_tube-source").textContent(), /Dedacciai.*2024.*page 6/);
    assert.equal(await down.getAttribute("aria-invalid"), null);
    assert.equal(await page.locator("#field-down_tube-source-note").textContent(), "");
    await shot("recovered", page.locator("#field-down_tube-source"));

    await page.locator("#file").setInputFiles({name:"round-tube-catalog.json", mimeType:"application/json", buffer:file});
    await waitForCode("down_tube", generic);
    assert.equal(await code("top_tube"), "BX2110L");
    assert.equal(await downSupplier.inputValue(), "generic");
    assert.equal(await downSeries.inputValue(), "butted");
    await shot("reopened", genericNote);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth));
    if (width === 1366 && !zoomContext) {
      for (const [language, filterLabel, nominal] of [
        ["it", "Filtra tubi", "Quote nominali"],
        ["de", "Rohre filtern", "Nennmaße"],
        ["es", "Filtrar tubos", "Medidas nominales"],
        ["fr", "Filtrer les tubes", "Cotes nominales"],
        ["pt", "Filtrar tubos", "Dimensões nominais"],
      ]) {
        await page.locator("#open-preferences").press("Enter");
        await shot(`preferences-${language}`);
        await page.locator("#preferences-ui-language").selectOption(language);
        await shot(`language-${language}`);
        await page.locator("#preferences-save").press("Enter");
        await page.waitForFunction(lang => document.documentElement.lang.startsWith(lang), language);
        assert.match(await genericNote.textContent(), new RegExp(nominal));
        assert.equal(await page.locator("#field-down_tube-filter-label").textContent(), filterLabel);
        assert.equal(await down.inputValue(), generic);
        await shot(`picker-${language}`, genericNote);
      }
    }
    assert.deepEqual(errors, []);
    console.log(`Tube catalogue picker passed at ${width} × ${height} (stock margin ${margin.toFixed(2)} mm)`);
  } finally {
    await context.close();
  }
}

(async () => {
  if (process.argv.includes("--zoom")) {
    const profile = await fs.mkdtemp(path.join(os.tmpdir(), "bikecraft-tube-zoom-"));
    let chrome;
    try {
      chrome = await chromium.launchPersistentContext(profile, {
        channel: "chrome", headless: false, locale: "en-GB", viewport: null,
        args: ["--window-size=1760,1120"],
      });
      const page = chrome.pages()[0];
      await page.goto("chrome://settings/");
      await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === "function");
      const [normalWidth, normalScale] = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await page.goto(url);
      const [width, height, scale] = await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio]);
      assert.equal(width, Math.floor(normalWidth / 2));
      assert.equal(scale, normalScale * 2);
      await exercise(null, width, height, chrome);
    } finally {
      await chrome?.close();
      await fs.rm(profile, {recursive:true, force:true});
    }
    return;
  }
  const browser = await chromium.launch();
  try {
    for (const [width, height] of [[1366,768], [844,390], [390,844], [720,500]]) await exercise(browser, width, height);
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
