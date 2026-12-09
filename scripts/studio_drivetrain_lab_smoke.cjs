#!/usr/bin/env node
// Run once for each local edition with its Studio URL and an explicit axe path.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require("playwright");
const { setStudioLanguage } = require("./studio_smoke_input.cjs");

const url = process.env.BIKECRAFT_STUDIO_URL;
const axePath = process.env.BIKECRAFT_AXE_PATH;
const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const example = path.join(__dirname, "..", "examples", "gravel-drivetrain.json");
const label = process.env.BIKECRAFT_EDITION || "studio";

async function openProject(page, input) {
  const count = await page.evaluate(() => window.labEdits.length);
  await page.locator("#file").setInputFiles(input);
  await page.waitForFunction(count => window.labEdits.length > count, count);
  return page.evaluate(() => window.labEdits.at(-1));
}

async function audit(page, name) {
  const report = await page.evaluate(async () => window.axe.run("#drivetrain-lab", {
    runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]},
    resultTypes:["violations","incomplete","passes"],
  }));
  await fs.writeFile(path.join(output, name + "-axe.json"), JSON.stringify(report,null,2));
  assert.deepEqual(report.violations.map(({id,nodes}) => [id, nodes.map(node => node.target)]), []);
  return report.passes.length;
}

async function run(browser, width, height, phone) {
  const context = await browser.newContext({locale:"en-US", viewport:{width,height},
    isMobile:phone, hasTouch:phone, bypassCSP:true, acceptDownloads:true});
  const page = await context.newPage();
  const problems = [];
  page.on("pageerror", error => problems.push(error.message));
  page.on("dialog", dialog => { if (dialog.type() === "confirm") void dialog.accept(); });
  const variant = `${label}-${width}x${height}`;
  const screenshot = name => page.screenshot({path:path.join(output,`${variant}-${name}.png`),animations:"disabled"});
  try {
    await page.addInitScript(() => {
      window.labEdits = [];
      document.addEventListener("bikecraft:preview", event => window.labEdits.push(event.detail.document));
    });
    await page.goto(url);
    await page.waitForFunction(() => window.labEdits.length > 0);
    const tasks = page.locator("#open-studio-tasks");
    const dialog = page.locator("#drivetrain-lab");
    const field = name => dialog.locator(`[data-lab-field="${name}"]`);
    const status = dialog.locator(".lab-status");
    const ready = () => dialog.locator(".lab-footer > button").waitFor({state:"visible"}).then(() =>
      page.waitForFunction(() => !document.querySelector("#drivetrain-lab .lab-footer > button")?.disabled));
    const view = name => phone ? dialog.locator(`.lab-nav [data-l10n="drivetrainLab.${name}"]`).click() : Promise.resolve();
    const banner = page.locator("#static-demo-banner button");
    if (await banner.isVisible()) await banner.press("Enter");
    await setStudioLanguage(page, "en");
    await page.addScriptTag({path:axePath});
    await tasks.press("Enter");
    await page.locator("#task-drivetrain-lab").press("Enter");
    await ready();
    assert.match(await status.textContent(), /Indexing to verify/);
    await screenshot("initial");
    if (!phone) {
      for (const [locale, title] of Object.entries({
        it:"Laboratorio trasmissione",de:"Antriebslabor",es:"Laboratorio de transmisión",
        fr:"Laboratoire de transmission",pt:"Laboratório de transmissão",en:"Drivetrain lab",
      })) {
        await setStudioLanguage(page,locale);
        assert.equal(await dialog.locator("h2").textContent(), title);
        assert.ok(await dialog.locator("[data-l10n]").evaluateAll(nodes =>
          nodes.every(element => element.textContent !== element.dataset.l10n)));
      }
    }

    assert.equal(await dialog.locator(".lab-footer > button").textContent(),"Download study");
    const pending = page.waitForEvent("download");
    await dialog.locator(".lab-footer > button").press("Enter");
    assert.equal((await pending).suggestedFilename(), "bikecraft-drivetrain-lab.json");
    await page.keyboard.press("Escape");
    await dialog.waitFor({state:"hidden"});
    assert.equal(await page.evaluate(() => document.activeElement?.id), "open-studio-tasks");

    if (!phone) {
      await page.locator("#panel-drivetrain > summary").press("Enter");
      await page.locator("#attach-drivetrain").press("Enter");
      const wizard = page.locator("#drivetrain-wizard");
      const wizardField = name => wizard.locator(`[data-drive-wizard="${name}"]`);
      const next = wizard.locator('[data-l10n="wizard.next"]');
      await wizardField("type").selectOption("internal");
      await next.press("Enter");
      await next.press("Enter");
      await wizardField("product").selectOption("shimano-sg-s700");
      await next.press("Enter");
      await next.press("Enter");
      const explore = wizard.locator('[data-l10n="drivetrainLab.explore"]');
      try { await wizard.locator('[data-l10n="drivetrainLab.explore"]:visible:enabled').waitFor({timeout:15000}); }
      catch (error) { throw new Error("Wizard review did not offer the lab: " + await wizard.innerText(), {cause:error}); }
      await explore.press("Enter");
      await ready();
      assert.equal(await field("hub").inputValue(), "s700");
      await page.keyboard.press("Escape");
      await wizard.waitFor();
      assert.ok(await explore.evaluate(button => button === document.activeElement));
      await page.keyboard.press("Escape");
      await wizard.waitFor({state:"hidden"});
      await page.locator("#panel-drivetrain > summary").press("Enter");
    }
    const original = await openProject(page, example);
    await page.locator("#panel-drivetrain > summary").press("Enter");
    const entry = page.locator("#open-drivetrain-lab");
    await entry.press("Enter");
    await ready();
    const history = await page.evaluate(() => window.labEdits.length);
    await field("hub").selectOption("s7001_belt");
    await field("shifter").selectOption("jtek");
    await ready();
    await view("diagram");
    assert.match(await dialog.locator(".lab-summary").textContent(), /Shifter pairing unconfirmed/);
    await view("inputs");
    await field("shifter").selectOption("sb_n110_short");
    await ready();
    await view("diagram");
    assert.match(await dialog.locator(".lab-summary").textContent(), /Listed for this hub or family/);
    await view("inputs");
    await field("shifter").selectOption("equal");
    await field("drum").selectOption("4");
    await ready();
    assert.equal(await status.getAttribute("data-status"), "red");
    assert.match(await status.textContent(), /Travel too short for every gear/);
    assert.equal(await field("personal_margin_percent").count(), 0);
    assert.match(await dialog.locator(".lab-inputs").textContent(), /7% margin applies only to derailleur range/);
    await view("results");
    const pulleys = dialog.locator(".lab-results table").first();
    assert.equal(await pulleys.locator("tbody tr").nth(3).locator(".lab-verdict").getAttribute("data-status"), "red");
    assert.equal(await pulleys.locator("tbody tr").nth(4).locator(".lab-verdict").getAttribute("data-status"), "green");
    const desktopProof = await audit(page, variant + "-results");
    if (phone) await dialog.locator(".lab-body").evaluate(body => { body.scrollTop = 42; });
    await screenshot("results");
    if (!phone) {
      await page.setViewportSize({width:1650,height:962});
      await screenshot("travel-handover");
      await page.setViewportSize({width,height});
    }
    await view("inputs");
    await field("drum").selectOption("5");
    await field("plate").selectOption("002");
    await ready();
    assert.match(await status.textContent(), /Indexing to verify/);
    await view("diagram");
    assert.match(await dialog.locator(".lab-summary").textContent(), /listed for a derailleur/);
    assert.match(await dialog.locator(".lab-summary").textContent(), /Sufficient cable travel/);
    await view("inputs");
    await field("plate").selectOption("");
    await field("lever_revision").fill("0101");
    await ready();
    assert.match(await dialog.locator(".lab-inputs").textContent(), /replacement pulley and cover/);
    await view("diagram");
    await screenshot("diagram");
    await view("results");
    assert.equal(await dialog.locator(".lab-results table").last().locator("tbody tr").count(),11);
    assert.match(await dialog.locator(".lab-results table").last().locator("tbody tr").nth(5).textContent(), /−6\.6|-6\.6/);
    await view("inputs");
    await dialog.locator(".lab-inputs details > summary").click();
    const gear6 = field("target_mm/5");
    await gear6.fill("3");
    await dialog.locator("[role=alert]").filter({hasText:"Take-up positions"}).waitFor();
    await dialog.locator("[data-lab-error-focus]").click();
    assert.match(await page.evaluate(() => document.activeElement.dataset.labField), /^target_mm\//);
    await gear6.fill("27.5");
    await field("fixing_mm").fill("184");
    await ready();
    assert.equal(await page.evaluate(() => window.labEdits.length), history);
    assert.match(await gear6.locator("..").textContent(), /Source value: 27.7/);
    const inputsProof = await audit(page, variant + "-overrides");
    await screenshot("overrides");
    const portablePromise = page.waitForEvent("download");
    await dialog.locator(".lab-files > summary").click();
    await dialog.locator('[data-l10n="drivetrainLab.portable"]').click();
    const portable = await portablePromise;
    const portablePath = path.join(output, variant + ".json");
    await portable.saveAs(portablePath);
    await dialog.locator(".lab-files > summary").click();
    await dialog.locator('input[type=file]').setInputFiles(portablePath);
    await ready();
    assert.equal(await gear6.inputValue(), "27.5");

    const indexedStudy = JSON.parse(await fs.readFile(portablePath,"utf8"));
    const target = [52.9,47.8,42.6,37.8,32.5,27.5,21.1,15.8,11.1,5.9,0];
    Object.assign(indexedStudy.overrides, {
      detent_deg:target.map(value => (value + 0.5) * 180 / (12 * Math.PI)),
      engagement_min_mm:target.map(value => value - 0.15),
      engagement_max_mm:target.map(value => value + 0.15),
      offset_mm:-0.5, uncertainty_mm:0.1,
    });
    await dialog.locator('input[type=file]').setInputFiles({
      name:"detent-fixture.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(indexedStudy)),
    });
    await ready();
    assert.equal(await status.getAttribute("data-status"), "green");
    await view("diagram");
    await screenshot("indexed");
    await view("inputs");
    if (phone) {
      await page.setViewportSize({width:390,height:844});
      await page.locator("#studio-rotate-device").waitFor();
      await screenshot("rotate");
      await page.setViewportSize({width,height});
      await page.locator("#studio-rotate-device").waitFor({state:"hidden"});
      assert.equal(await gear6.inputValue(), "27.5");
    }
    await dialog.locator(".lab-footer > button").click();
    await page.waitForFunction(() => window.labEdits.at(-1)?.drivetrain_lab?.overrides.target_mm[5] === 27.5);
    const saved = await page.evaluate(() => window.labEdits.at(-1));
    assert.deepEqual(saved.drivetrain,original.drivetrain);
    await dialog.locator(".lab-header button").click();
    assert.equal(await page.evaluate(() => document.activeElement?.id), "open-drivetrain-lab");
    await page.locator("#undo-edit").press("Enter");
    await page.waitForFunction(() => !window.labEdits.at(-1)?.drivetrain_lab);
    await page.locator("#redo-edit").press("Enter");
    await page.waitForFunction(() => window.labEdits.at(-1)?.drivetrain_lab);
    await openProject(page, {name:"saved.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(saved))});
    await tasks.press("Enter");
    await page.locator("#task-drivetrain-lab").click();
    await ready();
    assert.equal(await gear6.inputValue(),"27.5");
    assert.equal(await field("fixing_mm").inputValue(),"184");
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);
    await screenshot("saved-reopened");
    if (!phone) {
      await page.setViewportSize({width:1650,height:962});
      await screenshot("handover");
    }
    await page.keyboard.press("Escape");
    assert.deepEqual(problems,[]);
    console.log(JSON.stringify({variant,axePassedRules:desktopProof+inputsProof,axeViolations:0}));
  } finally { await context.close(); }
}

async function main() {
  assert.ok(url && axePath && output);
  await fs.mkdir(output,{recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    await run(browser,1366,768,false);
    await run(browser,844,390,true);
  } finally { await browser.close(); }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
