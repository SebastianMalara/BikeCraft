#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-headset-selection";
const fixture = path.resolve(__dirname,"../examples/mixte-mounted-assembly-study.json");
const names = {en:"Headset",it:"Serie sterzo",de:"Steuersatz",es:"Dirección",fr:"Jeu de direction",pt:"Caixa de direção"};

async function exercise(browser,width,height,locale) {
  const phone = width === 844;
  const context = await browser.newContext({viewport:{width,height},locale,hasTouch:phone,
    deviceScaleFactor:Math.ceil(1650/width)});
  try {
    const page = await context.newPage();
    await page.goto(url);
    await page.locator("#save:enabled").waitFor();
    await page.locator("#file").setInputFiles(fixture);
    await page.locator('#status[data-l10n="project.opened"]').waitFor({state:"attached"});
    await page.locator("#save:enabled").waitFor();
    await page.locator("#drawing").scrollIntoViewIfNeeded();
    assert.match(await page.locator("#drawing-view-scale").textContent(),/^100%/);
    const shot = name => page.screenshot({path:path.join(output,`headset-${width}-${locale}-${name}.png`)});
    const drawing = page.locator("#drawing");
    const headset = drawing.locator("[data-headset-target]");
    const head = drawing.locator('[data-drag="head"]');
    const card = page.locator("#drawing-tube-card");
    const name = names[locale.slice(0,2)];
    const pressAt = (x,y) => phone ? page.touchscreen.tap(x,y) : page.mouse.click(x,y);
    async function hitCenter(locator,selector) {
      const {x,y,hit} = await locator.evaluate((node,selector) => {
        const r = node.getBoundingClientRect();
        const x = r.x+r.width/2, y = r.y+r.height/2;
        return {x,y,hit:Boolean(document.elementFromPoint(x,y)?.closest(selector))};
      },selector);
      assert.ok(hit,`Physical point ${x},${y} reaches ${selector}`);
      await pressAt(x,y);
    }
    await headset.waitFor();
    assert.equal(await headset.getAttribute("aria-label"),name);
    assert.deepEqual(await drawing.getByRole("button",{name,exact:true}).evaluateAll(nodes =>
      nodes.filter(node => node.tabIndex === 0).map(node => node.hasAttribute("data-headset-target"))),[true]);
    await shot("fitted");
    if (locale !== "en-US") return;

    await hitCenter(headset.locator("rect"),"[data-headset-target]");
    await card.locator("#drawing-tube-name").getByText(name,{exact:true}).waitFor();
    assert.equal(await card.getAttribute("data-component"),"headset");
    await shot("pointer-headset");
    await card.locator("[data-open-part]").press("Escape");

    await hitCenter(head,'[data-drag="head"]');
    const datum = page.locator('[data-selected-datum="head"]:visible');
    assert.equal(await datum.innerText(),(await head.getAttribute("aria-label")).split(" · ")[0]);
    await shot("pointer-datum");
    await page.keyboard.press("Escape");

    const tube = drawing.locator('[data-view-part="head_tube"]');
    const point = await tube.evaluate(el => {
      const r = el.getBoundingClientRect();
      for (const fraction of [.5,.4,.6,.3,.7,.2,.8]) {
        const y = r.top+r.height*fraction;
        for (let x = r.left+1; x < r.right; x+=1) {
          if (el.contains(document.elementFromPoint(x,y))) return {x,y};
        }
      }
    });
    assert.ok(point,"A painted part of the head tube remains independently reachable");
    await pressAt(point.x,point.y);
    await card.locator("#drawing-tube-name").getByText("Head tube",{exact:true}).waitFor();
    await shot("pointer-head-tube");
    await card.locator("[data-open-part]").press("Escape");

    await headset.press("Enter");
    await card.locator('[data-open-part]:focus').waitFor();
    assert.equal(await card.getAttribute("data-component"),"headset");
    await shot("keyboard-headset");
    await card.locator("[data-open-part]").press("Escape");
    assert.ok(await headset.evaluate(node => node === document.activeElement));
    await head.press("Enter");
    await datum.waitFor();
    await shot("keyboard-datum");
    await page.keyboard.press("Escape");
    await tube.press("Space");
    assert.equal(await card.getAttribute("data-member"),"head_tube");
    await shot("keyboard-head-tube");
  } finally { await context.close(); }
}

(async () => {
  await fs.mkdir(output,{recursive:true});
  const browser = await chromium.launch();
  try {
    for (const [width,height] of [[1920,1080],[1366,768],[844,390]]) await exercise(browser,width,height,"en-US");
    for (const locale of ["it-IT","de-DE","es-ES","fr-FR","pt-PT"]) await exercise(browser,844,390,locale);
    console.log("Headset selection passed at 1920 × 1080, 1366 × 768 and 390 × 844, with six localized target names");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
