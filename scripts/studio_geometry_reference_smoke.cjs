#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-geometry-reference";
const albarda = {reach:382,stack:600,head_angle:69.5,head_length:155,seat_angle:74,
  seat_length:500,chainstay:420,bb_drop:85,fork_length:410,fork_offset:53,lower_headset_stack:12};
const options = {
  en:["Ground","Frame reference"],it:["Suolo","Riferimento telaio"],de:["Boden","Rahmenbezug"],
  es:["Suelo","Referencia del cuadro"],fr:["Sol","Référence cadre"],pt:["Solo","Referência do quadro"],
};

async function exercise(browser,width,height,locale) {
  const phone = width === 390;
  const context = await browser.newContext({viewport:{width,height},locale,hasTouch:phone,
    deviceScaleFactor:Math.ceil(1650/width),acceptDownloads:true});
  try {
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror",error => errors.push(error.message));
    await page.addInitScript(() => document.addEventListener("bikecraft:preview", ({detail}) => {
      window.result = detail;
      window.calculation = (window.calculation ?? 0)+1;
    }));
    const wait = () => page.waitForFunction(() => window.result && !document.querySelector("#save").disabled);
    const shot = name => page.screenshot({path:path.join(output,`reference-${width}-${locale}-${name}.png`)});
    const activate = locator => phone ? locator.tap() : locator.press("Enter");
    const panel = name => page.locator("#panel-"+name);
    const open = name => activate(panel(name).locator(":scope > summary"));
    const close = name => panel(name).locator(":scope > summary").press("Escape");
    const field = key => page.locator("#field-"+key);
    const edits = async action => {
      const n = await page.evaluate(() => window.calculation);
      await action();
      await page.waitForFunction(n => window.calculation > n,n);
      await wait();
    };
    const set = async (key,value) => edits(async () => {
      await field(key).fill(String(value));
      await field(key).press("Enter");
    });
    const checkOverflow = () => page.evaluate(() => {
      const sheet = document.querySelector("#panel-geometry > .section-content");
      return {page:document.documentElement.scrollWidth-innerWidth, panel:sheet.scrollWidth-sheet.clientWidth};
    });

    await page.goto(url);
    await wait();
    await shot("initial");
    await open("geometry");
    const reference = page.locator("#geometry-reference");
    await reference.waitFor();
    assert.equal(await reference.inputValue(),"ground");
    const pair = options[locale.slice(0,2)];
    assert.deepEqual(await reference.locator("option").allTextContents(),pair);
    await shot("ground");
    const initial = await page.evaluate(() => window.result.document);
    if (phone) await reference.selectOption("frame");
    else await reference.press("f");
    assert.equal(await reference.inputValue(),"frame");
    assert.deepEqual(await page.evaluate(() => window.result.document),initial);
    assert.ok((await field("reach").getAttribute("aria-label")).includes(pair[1]));
    if (locale !== "en-US") {
      const review = page.locator("#geometry-reference-review > summary");
      await activate(review);
      assert.deepEqual(await page.locator(".geometry-reference-table th[scope=col]").allTextContents().then(labels=>labels.slice(1)),[pair[1],pair[0]]);
      assert.deepEqual(await checkOverflow(),{page:0,panel:0});
      assert.deepEqual(errors,[]);
      await shot("comparison");
      return;
    }
    assert.match(await field("reach").getAttribute("aria-label"),/Frame reference.*driving/);
    await shot("frame");
    for (const [key,value] of Object.entries(albarda).slice(0,8)) {
      if (Number(await field(key).inputValue()) !== value) await set(key,value);
      await shot("schedule-"+key);
    }
    const compare = page.locator("#geometry-reference-review > summary");
    await activate(compare);
    await page.locator("#geometry-reference-review[open]").waitFor();
    assert.match(await page.locator("#geometry-reference-model").innerText(),/Modelled radial tyre heights.*Fork axle diameter unset/);
    await shot("model-and-comparison");
    await activate(page.locator('[data-geometry-field="fork_length"]'));
    assert.equal(await page.evaluate(() => document.activeElement.id),"field-fork_length");
    await set("fork_length",albarda.fork_length);
    await shot("schedule-fork-length");
    await set("fork_offset",albarda.fork_offset);
    await shot("schedule-fork-offset");
    await close("fork");
    await activate(page.locator('[data-geometry-field="lower_headset_stack"]'));
    if (Number(await field("lower_headset_stack").inputValue()) !== albarda.lower_headset_stack) {
      await set("lower_headset_stack",albarda.lower_headset_stack);
    }
    await shot("schedule-headset");
    await close("headset");
    const savedGeometry = await page.evaluate(() => (result.document.frame ?? result.document).geometry);
    for (const [key,value] of Object.entries(albarda)) assert.ok(Math.abs(savedGeometry[key]-value)<.001,`${key} ${savedGeometry[key]}`);
    const reach = page.locator('[data-geometry-comparison="reach"]');
    assert.equal(await reach.locator('[data-reference="frame"]').innerText(),"382 mm");
    assert.notEqual(await reach.locator('[data-reference="ground"]').innerText(),"382 mm");
    assert.deepEqual(await checkOverflow(),{page:0,panel:0});
    await shot("schedule-comparison");

    // Invalid values keep the last valid document. The basis remains available
    // once the user corrects the field and the solve succeeds.
    await field("reach").fill("9999");
    await page.locator('#field-reach[aria-invalid="true"]').waitFor();
    assert.deepEqual(await page.evaluate(() => (result.document.frame ?? result.document).geometry),savedGeometry);
    await shot("invalid-reference-value");
    await set("reach",albarda.reach);
    await reference.selectOption("ground");
    const target = Number(await field("reach").inputValue())+2;
    await set("reach",target);
    await shot("ground-target");
    await activate(page.locator('[data-geometry-field="lower_headset_stack"]'));
    await set("lower_headset_stack",16);
    await shot("later-headset-edit");
    await close("headset");
    const drift = page.locator('[data-geometry-target="ground:reach"]');
    assert.equal(await drift.count(),1);
    await close("geometry");
    await edits(() => activate(page.locator("#undo-edit")));
    assert.equal(await drift.count(),0);
    await shot("undo-clears-delta");
    await edits(() => activate(page.locator("#redo-edit")));
    assert.equal(await drift.count(),1);
    await shot("redo-restores-delta");
    const warning = page.locator("#review-geometry-targets");
    await warning.waitFor();
    await activate(page.locator("#open-drawing-export"));
    await shot("export-review");
    await activate(page.locator("#drawing-export-dialog [data-review-geometry-targets]"));
    await geometryReview();
    async function geometryReview() {
      assert.equal(await page.evaluate(() => document.activeElement.parentElement.id),"geometry-reference-review");
      const reading = await drift.locator("span").innerText();
      assert.match(reading,/^Reach · Ground · .* mm → .* mm \([+−-][\d.]+ mm\)$/);
      await shot("ground-delta");
      await activate(drift.getByRole("button",{name:"Edit Reach",exact:true}));
      assert.equal(await page.evaluate(() => document.activeElement.id),"field-reach");
      await set("reach",target);
      assert.equal(await drift.count(),0);
      await shot("reapplied-target");
      const remaining = page.locator('#geometry-target-deltas button[data-l10n="geometry.reference.accept"]');
      const count = await remaining.count();
      for (let index=0; index<count; index++) await activate(remaining.first());
      assert.ok(await warning.isHidden());
    }
    await close("geometry");
    const solved = await page.evaluate(() => result.document);
    const download = page.waitForEvent("download");
    await page.locator("#save").press("Enter");
    const downloaded = await (await download).path();
    const json = JSON.parse(await fs.readFile(downloaded,"utf8"));
    assert.deepEqual(json,solved);
    await edits(() => page.locator("#file").setInputFiles({
      name:"albarda-reference.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(json)),
    }));
    assert.deepEqual(await page.evaluate(() => result.document),solved);
    assert.ok(await warning.isHidden());
    await shot("reopened");
    assert.deepEqual(errors,[]);
  } finally { await context.close(); }
}

(async () => {
  await fs.mkdir(output,{recursive:true});
  const browser = await chromium.launch();
  try {
    for (const [width,height] of [[1366,768],[390,844]]) await exercise(browser,width,height,"en-US");
    for (const locale of ["it-IT","de-DE","es-ES","fr-FR","pt-PT"]) await exercise(browser,390,844,locale);
    console.log("Geometry schedule, review, recovery and reopen passed at 1366 × 768 and 390 × 844, with six localized references");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
