#!/usr/bin/env node
// Browser-generated touch and pointer events on the actual fitted drawing.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-touch-datum";

async function exercise(browser, phone) {
  const width = phone ? 844 : 1366;
  const context = await browser.newContext({viewport:{width,height:phone ? 390 : 768},
    deviceScaleFactor:phone ? 5 : 2, hasTouch:phone, locale:"en-US"});
  try {
    const page = await context.newPage();
    await page.addInitScript(() => {
      window.pointerEvents = [];
      document.addEventListener("bikecraft:preview", ({detail}) => { window.preview = detail; });
      for (const type of ["pointerdown","gotpointercapture","pointerup","pointercancel","lostpointercapture"]) {
        document.addEventListener(type, event => {
          if (event.pointerType === "touch") window.pointerEvents.push([type,event.target.dataset.drag ?? event.target.id]);
        }, true);
      }
    });
    const ready = () => page.waitForFunction(() => window.preview && !document.querySelector("#save").disabled);
    const shot = name => page.screenshot({path:path.join(output,`datum-${width}-${name}.png`)});
    const snapshot = () => page.evaluate(() => window.preview.document);
    const node = page.locator('#drawing [data-drag="head"]');
    const undo = page.locator("#undo-edit");
    await page.goto(url);
    await ready();
    await node.scrollIntoViewIfNeeded();
    const before = await snapshot();
    await shot("initial");
    if (phone) {
      const session = await context.newCDPSession(page);
      const touch = (type, ...points) => session.send("Input.dispatchTouchEvent", {type,touchPoints:points});
      const head = async () => node.evaluate(n => {
        const {x,y} = new DOMPoint(n.cx.baseVal.value,n.cy.baseVal.value).matrixTransform(n.getScreenCTM());
        return {x,y,id:0};
      });
      const scroll = () => page.evaluate(() => window.scrollY);
      const yBefore = await scroll();
      const p = await head();
      await touch("touchStart",p);
      for (let i=1;i<=7;i++) await touch("touchMove",{...p,x:p.x+3*i,y:p.y-2*i});
      await page.locator("#drawing-handle-values:not([hidden])").waitFor();
      await shot("preview");
      assert.deepEqual(await snapshot(),before);
      assert.equal(await scroll(),yBefore);
      await touch("touchEnd");
      await ready();
      assert.equal(await scroll(),yBefore);
      const firstEvents = await page.evaluate(() => window.pointerEvents.splice(0));
      assert.deepEqual(firstEvents, [["pointerdown","head"],["gotpointercapture","drawing"],
        ["pointerup","drawing"],["lostpointercapture","drawing"]]);
    } else {
      await node.press("ArrowRight");
      await ready();
    }
    assert.notDeepEqual(await snapshot(),before);
    await shot("committed");
    if (phone) await undo.tap();
    else await undo.press("Enter");
    await ready();
    assert.deepEqual(await snapshot(),before);
    assert.ok(await undo.isDisabled());
    await shot("undone");
    if (!phone) return;

    await page.locator("#drawing").press("0");
    const session = await context.newCDPSession(page);
    const touch = (type, ...points) => session.send("Input.dispatchTouchEvent", {type,touchPoints:points});
    const p = await node.evaluate(n => {
      const {x,y} = new DOMPoint(n.cx.baseVal.value,n.cy.baseVal.value).matrixTransform(n.getScreenCTM());
      return {x,y,id:0};
    });
    const scale = await node.evaluate(el => el.getScreenCTM().a);
    await touch("touchStart",p);
    await touch("touchMove",{...p,x:p.x+30*scale,y:p.y-20*scale});
    await page.locator("#drawing-handle-values:not([hidden])").waitFor();
    await shot("cancelling-preview");
    await touch("touchCancel");
    await ready();
    assert.ok((await page.evaluate(() => window.pointerEvents.splice(0))).some(e => e[0] === "pointercancel" && e[1] === "drawing"));
    assert.deepEqual(await snapshot(),before);
    assert.ok(await undo.isDisabled());
    await shot("cancelled");

    await touch("touchStart",p);
    const movedHead = {...p,x:p.x+30*scale};
    await touch("touchMove",movedHead);
    await page.locator("#drawing-handle-values:not([hidden])").waitFor();
    const second = {id:1,x:p.x-100,y:p.y};
    await touch("touchStart",movedHead,second);
    await touch("touchMove",{...movedHead,x:movedHead.x+30},{...second,x:second.x-30});
    await page.waitForFunction(() => parseInt(document.querySelector("#drawing-view-scale").textContent,10) > 120);
    await touch("touchEnd");
    await ready();
    assert.deepEqual(await snapshot(),before);
    assert.ok(await undo.isDisabled());
    await shot("handle-to-pinch");
    await page.locator("#drawing").press("0");

    const box = async () => (await page.locator("#drawing svg").getAttribute("viewBox")).split(/\s+/).map(Number);
    const center = await page.locator("#drawing svg").evaluate(svg => {
      const r = svg.getBoundingClientRect();
      return {x:r.left+r.width/2,y:r.top+r.height*.7};
    });
    const pair = (radius,dy=0) => [-1,1].map((sign,id) => ({id,x:center.x+sign*radius,y:center.y+dy}));
    await touch("touchStart",...pair(28));
    await touch("touchMove",...pair(43));
    await touch("touchMove",...pair(56));
    await page.waitForFunction(() => parseInt(document.querySelector("#drawing-view-scale").textContent,10) > 180);
    const zoomed = await box();
    await shot("pinch");
    await touch("touchMove",...pair(56,24));
    await page.waitForFunction(y => Number(document.querySelector("#drawing svg").getAttribute("viewBox").split(/\s+/)[1]) !== y,zoomed[1]);
    const moved = await box();
    assert.ok(Math.abs(moved[2]-zoomed[2]) < 0.1);
    await touch("touchEnd");
    await ready();
    assert.deepEqual(await snapshot(),before);
    assert.ok(await undo.isDisabled());
    await shot("two-finger-pan");

    const empty = await page.locator("#drawing svg").evaluate(svg => {
      const r = svg.getBoundingClientRect();
      return {x:r.left+16,y:r.top+r.height*.7,id:0};
    });
    const beforeEmptyTouch = await box();
    await touch("touchStart",empty);
    for (let i=1;i<=8;i++) await touch("touchMove",{...empty,y:empty.y-i*12});
    await touch("touchEnd");
    assert.equal(await page.evaluate(() => window.scrollY),0);
    assert.deepEqual(await box(), beforeEmptyTouch);
    assert.deepEqual(await snapshot(),before);
    await shot("no-page-scroll");
  } finally { await context.close(); }
}

(async () => {
  await fs.mkdir(output,{recursive:true});
  const browser = await chromium.launch();
  try {
    await exercise(browser,true);
    await exercise(browser,false);
    console.log("Datum drag passed at 844 × 390 (touch) and 1366 × 768 (keyboard)");
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
