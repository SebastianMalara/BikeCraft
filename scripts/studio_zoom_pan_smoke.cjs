#!/usr/bin/env node
// Run against either Studio edition. BIKECRAFT_UX_ARTIFACTS enables gesture snapshots.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const fixture = path.resolve(__dirname, "../examples/gravel-drivetrain.json");
const near = (a,b,tolerance = 1) => assert.ok(Math.abs(a-b) < tolerance, a + " vs " + b);
const nextPaint = page => page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));

async function measure(svg) {
  return svg.evaluate(el => {
    const t = el.getScreenCTM();
    return {scale:t.a, x:t.e, y:t.f, box:el.getAttribute("viewBox"), scroll:scrollY};
  });
}

async function pointOn(svg, node) {
  await svg.scrollIntoViewIfNeeded();
  return svg.evaluate((el, selector) => {
    const target = selector ? el.querySelector(selector) : el;
    const r = target.getBoundingClientRect();
    const fractions = selector ? [.5,.4,.6,.3] : [.18,.82,.32,.68,.5];
    for (const dx of fractions) for (const dy of fractions) {
      const x=Math.round(r.left+r.width*dx), y=Math.round(r.top+r.height*dy);
      const hit = document.elementFromPoint(x,y);
      if (!target.contains(hit)) continue;
      const interactive = hit.closest("[tabindex], [data-drag]");
      if (selector || !interactive?.matches("svg *")) return {x,y};
    }
    throw Error("No exposed point on " + (selector || el.id));
  }, node);
}

async function drag(page, point, alt) {
  await page.mouse.move(point.x,point.y);
  if (alt) await page.keyboard.down("Alt");
  await page.mouse.down();
  await page.mouse.move(point.x+26,point.y+12,{steps:4});
  // Releasing Alt before the button must not turn the gesture into selection.
  if (alt) await page.keyboard.up("Alt");
  await page.mouse.up();
}

async function checkView(page, svg, board, hint, name, shot, touch) {
  const area = page.locator(board);
  const diagram = page.locator(svg);
  const node = name === "side" ? '[data-drag="head"]' : undefined;
  await diagram.waitFor();
  await area.press("0");
  await diagram.scrollIntoViewIfNeeded();
  assert.equal(await page.locator(hint+" span:visible").count(),1);
  assert.equal(await page.locator(hint+" span:visible").getAttribute("data-l10n"),
    touch ? "drawing.touchHint" : "drawing.pointerHint");
  const gap = await page.locator(hint).evaluate((el,selector) => {
    const h=el.getBoundingClientRect(), d=document.querySelector(selector).getBoundingClientRect();
    return Math.max(h.top-d.bottom,d.top-h.bottom);
  },svg);
  assert.ok(gap >= -1, name+" hint overlaps the drawing");
  const panels = () => page.locator(".inspector-section[open]").evaluateAll(nodes => nodes.map(n=>n.id));
  const openBefore = await panels();
  const point = await pointOn(diagram,node);
  const before = await measure(diagram);
  await shot(page,name+"-fit");
  await page.mouse.move(point.x,point.y);
  await page.keyboard.down("Alt");
  await page.mouse.wheel(0,-120);
  await page.keyboard.up("Alt");
  await page.waitForFunction(({svg,scale}) => document.querySelector(svg).getScreenCTM().a > scale,{svg,scale:before.scale});
  const zoom = await measure(diagram);
  near(zoom.scroll,before.scroll);
  near((point.x-before.x)/before.scale*zoom.scale+zoom.x,point.x);
  near((point.y-before.y)/before.scale*zoom.scale+zoom.y,point.y);
  await shot(page,name+"-zoom");
  await drag(page,point,true);
  const pan = await measure(diagram);
  near(pan.x-zoom.x,26); near(pan.y-zoom.y,12); near(pan.scale,zoom.scale,.001);
  assert.deepEqual(await panels(),openBefore);
  await shot(page,name+"-pan");
  await area.press("ArrowRight");
  near((await measure(diagram)).x-pan.x,-40);
  await area.press("+");
  assert.ok((await measure(diagram)).scale > pan.scale);
  await area.press("-");
  near((await measure(diagram)).scale,pan.scale,.001);
  await area.press("0");
  assert.equal((await measure(diagram)).box,before.box);

  // Ordinary drag on blank drawing space and wheel scrolling do not move its camera.
  const blank = await pointOn(diagram);
  await drag(page,blank,false);
  await page.mouse.wheel(0,80);
  await nextPaint(page);
  assert.equal((await measure(diagram)).box,before.box);
  await shot(page,name+"-ordinary");

  if (touch) {
    const p = await pointOn(diagram);
    const cdp = await page.context().newCDPSession(page);
    const pair = (radius, dx) => [-1,1].map((sign,i) => ({id:i+1,x:p.x+sign*radius+dx,y:p.y}));
    const send = (type,touchPoints) => cdp.send("Input.dispatchTouchEvent",{type,touchPoints});
    const fit = await measure(diagram);
    await send("touchStart",pair(14,0));
    await send("touchMove",pair(22,0));
    await send("touchMove",pair(28,0));
    const pinched = await measure(diagram);
    near(pinched.scale,fit.scale*2,.02);
    await send("touchMove",pair(28,10));
    near((await measure(diagram)).x-pinched.x,10);
    await send("touchEnd",[]);
    await shot(page,name+"-touch");
    await cdp.detach();
    await area.press("0");
  }
}

async function run(browser,width,height) {
  const touch = width===390;
  const context = await browser.newContext({viewport:{width,height},hasTouch:touch,locale:"it-IT",
    deviceScaleFactor:output ? Math.ceil(1650/width) : 1});
  const page = await context.newPage();
  const errors = [];
  context.on("weberror",e=>errors.push(e.error().message));
  let sequence = 0;
  async function shot(target, state) {
    if (output) await target.screenshot({path:path.join(output,width+"-"+String(++sequence).padStart(2,"0")+"-"+state+".png")});
  }
  try {
    await page.addInitScript(() => {
      window.previewCount = 0;
      document.addEventListener("bikecraft:preview", e => {
        window.lastDocument = e.detail.document;
        window.previewCount++;
      });
    });
    async function afterPreview(action) {
      const count = await page.evaluate(()=>window.previewCount);
      await action();
      await page.waitForFunction(previous=>window.previewCount > previous,count);
    }
    await page.goto(base);
    await page.locator("#save:enabled").waitFor();
    await afterPreview(()=>page.locator("#file").setInputFiles(fixture));
    await page.waitForFunction(() => window.lastDocument?.drivetrain);
    const initial = await page.evaluate(()=>window.lastDocument);
    const diagram = page.locator("#drawing > svg");
    for (const view of ["side","top","cockpit"]) {
      await afterPreview(()=>page.locator('[data-view="'+view+'"]').press("Enter"));
      await page.locator('#drawing[data-projection="'+view+'"]').waitFor();
      await checkView(page,"#drawing > svg","#drawing","#drawing-gestures",view,shot,touch);
    }
    await afterPreview(()=>page.locator('[data-view="side"]').press("Enter"));
    await page.locator('#drawing[data-projection="side"]').waitFor();
    const box = await diagram.getAttribute("viewBox");
    await page.evaluate(() => document.addEventListener("wheel", e => { window.outsideWheelPrevented=e.defaultPrevented; }, {once:true}));
    await page.locator("#drawing-view-tools > summary").scrollIntoViewIfNeeded();
    await page.locator("#drawing-view-tools > summary").hover();
    await page.keyboard.down("Alt");
    // Keep the pointer over the toolbar for the entire native scroll gesture.
    await page.mouse.wheel(0,4);
    await page.keyboard.up("Alt");
    await nextPaint(page);
    await page.waitForFunction(() => typeof window.outsideWheelPrevented === "boolean");
    assert.equal(await diagram.getAttribute("viewBox"),box);
    assert.equal(await page.evaluate(()=>window.outsideWheelPrevented),false);

    await page.locator("#view-more").press("Enter");
    const [child] = await Promise.all([page.waitForEvent("popup"),page.locator("#open-detached-drawing").press("Enter")]);
    await child.setViewportSize({width,height});
    await checkView(child,"#drawing > svg","#drawing","#drawing-gestures","detached",shot,touch);
    await child.close();
    await page.locator("#open-rider-view").press("Enter");
    await checkView(page,"#rider-plot","#rider-plot","#rider-gestures","rider",shot,touch);
    await page.locator("#rider-close").press("Enter");

    await page.locator("#open-sheet").press("Enter");
    await page.locator("#sheet-calculate").press("Enter");
    await checkView(page,"#sheet-preview > svg","#sheet-preview","#sheet-gestures","sheet",shot,touch);
    const paper = await page.locator("#sheet-preview > svg").getAttribute("viewBox");
    await page.locator("#sheet-preview").press("+");
    const [download] = await Promise.all([page.waitForEvent("download"),page.locator("#sheet-download").press("Enter")]);
    assert.equal((await fs.readFile(await download.path(),"utf8")).match(/viewBox="([^"]+)"/)[1],paper);
    assert.notEqual(await page.locator("#sheet-preview > svg").getAttribute("viewBox"),paper);
    await page.locator("#sheet-close").press("Enter");
    assert.deepEqual(await page.evaluate(()=>window.lastDocument),initial);

    const tube = await pointOn(diagram,'[data-tube="seat_tube"]');
    const start = await measure(diagram);
    await drag(page,tube,true);
    near((await measure(diagram)).x-start.x,26);
    assert.equal(await page.locator("#drawing-tube-card.pinned").count(),0);
    await shot(page,"alt-drag-tube");
    await page.locator("#drawing").press("0");

    // Switch to navigation while a node has pointer capture and a preview in flight.
    const handle = await pointOn(diagram,'[data-drag="head"]');
    await page.mouse.move(handle.x,handle.y);
    await page.mouse.down();
    await page.mouse.move(handle.x+4,handle.y+2);
    await page.keyboard.down("Alt");
    await page.mouse.wheel(0,-100);
    await page.waitForFunction(scale => document.querySelector("#drawing > svg").getScreenCTM().a > scale,start.scale);
    await page.mouse.move(handle.x+8,handle.y+2);
    const takeover = await measure(diagram);
    await page.mouse.move(handle.x+26,handle.y+2);
    near((await measure(diagram)).x-takeover.x,18);
    await page.mouse.up();
    await page.keyboard.up("Alt");
    assert.deepEqual(await page.evaluate(()=>window.lastDocument),initial);
    await shot(page,"zoom-during-node-edit");
    await page.locator("#drawing").press("0");
    await drag(page,await pointOn(diagram,'[data-drag="head"]'),false);
    await page.waitForFunction(old=>JSON.stringify(window.lastDocument)!==JSON.stringify(old),initial);
    await shot(page,"unmodified-drag-edits-node");
    assert.deepEqual(errors,[]);
    console.log("Six drawing surfaces passed at "+width+" × "+height+(touch?" with two-finger input.":"."));
  } finally {
    await context.close();
  }
}

(async () => {
  if (output) await fs.mkdir(output,{recursive:true});
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    await run(browser,1366,768);
    await run(browser,390,844);
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1;});
