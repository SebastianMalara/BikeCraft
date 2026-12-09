#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium } = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "build/studio-fullwindow";
const keyOutput = process.env.BIKECRAFT_FULLWINDOW_KEY_ARTIFACTS;
const axe = process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js");
const portrait = {width:390, height:844};
const landscape = {width:844, height:390};
const desktop = {width:1366, height:768};
const wide = {width:1920, height:1080};
const fixture = path.join(__dirname, "../examples/albarda-m.json");
const settle = page => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));

async function frame(page) {
  const box = await page.locator("#studio").evaluate(root => {
    window.scrollTo(10000, 10000);
    const {x,y,width,height} = root.getBoundingClientRect();
    const html = document.documentElement;
    const board = document.querySelector(".board");
    const content = getComputedStyle(board);
    return {
      root:[x,y,width,height], viewport:[0,0,innerWidth,innerHeight],
      extent:[html.scrollWidth,html.scrollHeight,scrollX,scrollY],
      edges:[content.borderTopWidth,content.borderRadius],
    };
  });
  assert.deepEqual(box.root, box.viewport);
  assert.deepEqual(box.extent, [...box.viewport.slice(2),0,0]);
  assert.deepEqual(box.edges, ["0px","0px"]);
}

async function downloads(page, selector) {
  const [file] = await Promise.all([page.waitForEvent("download"), page.locator(selector).press("Enter")]);
  return fs.readFile(await file.path());
}

async function exercise(browser, layout, mobile) {
  const viewport = mobile ? portrait : layout;
  const page = await browser.newPage({locale:"en-US", viewport, isMobile:mobile, hasTouch:mobile, deviceScaleFactor:mobile ? 3 : 2});
  const label = mobile ? "phone" : String(viewport.width);
  const errors = [];
  let count = 0;
  page.on("pageerror", error => errors.push(error.message));
  page.on("dialog", dialog => dialog.accept());
  const shot = async (name, key) => {
    const file = path.join(output, label + "-" + String(++count).padStart(2,"0") + "-" + name + ".png");
    await page.screenshot({path:file});
    if (key && keyOutput) await fs.copyFile(file, path.join(keyOutput, key + ".png"));
  };
  const button = page.locator("#drawing-details-toggle");
  const content = page.locator("#drawing-details-content");
  const canvas = page.locator("#drawing");
  const reading = page.locator('[data-standard-dimension="wheelbase"]');
  const line = page.locator('[data-standard-dimension-line="wheelbase"]');
  const grip = page.locator('[data-dimension-grip="wheelbase"]');
  const offset = () => line.evaluate(el => {
    const [a, start, , b] = el.getAttribute("d").match(/-?\d+(?:\.\d+)?,-?\d+(?:\.\d+)?/g)
      .map(point => Number(point.split(",")[1]));
    return Math.round((start - Math.max(a, b)) * 100) / 100;
  });
  const current = () => page.evaluate(() => window.fullWindowPreview.document);
  const waitLane = async value => {
    await page.waitForFunction(value => {
      const doc = window.fullWindowPreview?.document;
      return doc && ((doc.frame ?? doc).dimension_layout?.wheelbase ?? null) === value;
    }, value);
    await settle(page);
  };
  const audit = async selector => {
    const violations = await page.evaluate(async selector => (await axe.run(selector)).violations
      .map(violation => ({id:violation.id, targets:violation.nodes.map(node => node.target)})), selector);
    assert.deepEqual(violations, [], "axe " + selector);
  };

  try {
    await page.addInitScript(() => document.addEventListener("bikecraft:preview", event => {
      window.fullWindowPreview = event.detail;
    }));
    await page.goto(url);
    if (mobile) {
      await page.getByRole("dialog", {name:"Rotate your device"}).waitFor();
      await frame(page);
      await shot("portrait");
      await page.setViewportSize(landscape);
      await page.getByRole("dialog", {name:"Rotate your device"}).waitFor({state:"hidden"});
    }
    const online = page.locator("#static-demo-banner button");
    if (await online.isVisible()) await online.press("Enter");
    await page.locator("#save:enabled").waitFor();
    await page.locator("#file").setInputFiles(fixture);
    await page.waitForFunction(() => window.fullWindowPreview?.document.geometry?.name === "Albarda 3 M - reference");
    await reading.waitFor();
    await settle(page);
    await frame(page);
    assert.equal(await button.getAttribute("aria-expanded"), "false");
    assert.equal(await content.isVisible(), false);
    await shot("closed", mobile ? "phone-landscape" : viewport.width === 1366 && "closed");
    let height = (await canvas.boundingBox()).height;
    if (mobile) await button.tap();
    else await button.click();
    assert.equal(await button.getAttribute("aria-expanded"), "true");
    if (mobile) {
      const area = await canvas.boundingBox();
      const expanded = await content.boundingBox();
      assert.equal(area.height, height);
      assert.ok(expanded.y < area.y + area.height && expanded.y >= area.y);
    } else {
      assert.ok((await canvas.boundingBox()).height < height);
    }
    await frame(page);
    await shot("open", !mobile && viewport.width === 1366 && "open");
    await button.press("Space");
    assert.equal((await canvas.boundingBox()).height, height);
    await page.keyboard.press("Alt+Shift+D");
    assert.ok(await content.isVisible());
    await content.focus();
    await page.keyboard.press("Alt+Shift+D");
    assert.equal(await button.evaluate(el => document.activeElement === el), true);
    assert.equal(await content.isVisible(), false);
    await settle(page);

    if (viewport === wide) {
      console.log("PASS 1920 × 1080 viewport and disclosure");
      return;
    }
    await page.evaluate(await fs.readFile(axe, "utf8"));
    await audit("#drawing-details-toggle");
    await audit('#drawing [data-standard-dimension]');
    assert.equal(await page.getByRole("slider", {name:/wheelbase/i}).count(), 1);
    const before = await current();
    const originalLine = await line.getAttribute("d");
    const originalOffset = await offset();
    assert.equal((before.frame ?? before).dimension_layout, undefined);

    const getGripPoint = () => grip.evaluate(el => {
      const matrix = el.getScreenCTM();
      const svg = el.ownerSVGElement;
      const length = el.getTotalLength();
      for (const fraction of [.35,.2,.6,.75,.9,.1]) {
        const {x,y} = el.getPointAtLength(length * fraction).matrixTransform(matrix);
        if (document.elementFromPoint(x,y) === el && y - 45 > svg.getBoundingClientRect().top) return {x,y};
      }
      throw new Error("Wheelbase line has no reachable drag grip");
    });
    let {x,y} = await getGripPoint();
    if (mobile) {
      const cdp = await page.context().newCDPSession(page);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", {type,touchPoints:points});
      await touch("touchStart", [{x,y}]);
      await touch("touchMove", [{x,y:y-42}]);
      await shot("touch-drag");
      await touch("touchEnd", []);
      await cdp.detach();
    } else {
      await page.mouse.move(x,y);
      assert.equal(await line.getAttribute("data-emphasized"), "");
      await page.mouse.down();
      await page.mouse.move(x,y-42,{steps:5});
      await settle(page);
      assert.notEqual(await line.getAttribute("d"), originalLine);
      await page.keyboard.press("Escape");
      await page.mouse.up();
      await settle(page);
      assert.equal(await offset(), originalOffset);
      assert.deepEqual(await current(), before);
      await page.mouse.move(x,y);
      await page.mouse.down();
      await page.mouse.move(x,y-108,{steps:6});
      await settle(page);
      const positions = await page.evaluate(() => {
        const y = id => {
          const grip = document.querySelector(`[data-dimension-grip="${id}"]`);
          return grip.getPointAtLength(grip.getTotalLength() / 2).y;
        };
        return [y("wheelbase"), y("front_center")];
      });
      assert.ok(positions[0] < positions[1], "Moving WB crosses the front-center stack");
      await shot("dragging");
      await page.mouse.up();
    }
    await page.waitForFunction(() => {
      const doc = window.fullWindowPreview?.document;
      return Number.isInteger((doc?.frame ?? doc)?.dimension_layout?.wheelbase);
    });
    await settle(page);
    const edited = await current();
    const step = (edited.frame ?? edited).dimension_layout.wheelbase;
    assert.deepEqual(edited.geometry, before.geometry);
    assert.notEqual(await line.getAttribute("d"), originalLine);
    await shot("moved", !mobile && "dimension-moved");

    await reading.focus();
    await page.keyboard.press("ArrowUp");
    await waitLane(step-1);
    assert.equal(await reading.evaluate(el => document.activeElement === el), true);
    await audit('#drawing [data-standard-dimension]');
    await page.locator("#undo-edit").press("Enter");
    await waitLane(step);
    await page.locator("#undo-edit").press("Enter");
    await waitLane(null);
    assert.equal(await offset(), originalOffset);
    await shot("undo");
    await page.locator("#redo-edit").press("Enter");
    await waitLane(step);

    const saved = await downloads(page, "#save");
    assert.equal(JSON.parse(saved).dimension_layout.wheelbase, step);
    await page.reload();
    await page.locator("#save:enabled").waitFor();
    assert.equal(await button.getAttribute("aria-expanded"), "false");
    await page.locator("#file").setInputFiles({name:"dimension-layout.json", mimeType:"application/json", buffer:saved});
    await waitLane(step);
    const movedOffset = await offset();
    assert.equal(movedOffset, (mobile ? 69.75 : 155) + step * 22);
    await shot("reopened");

    async function drawingExport() {
      await page.locator("#open-drawing-export").press("Enter");
      const svg = (await downloads(page, "#export-svg")).toString();
      assert.match(svg, /data-standard-dimension-line="wheelbase"/);
      assert.doesNotMatch(svg, /data-dimension-grip|aria-valuenow/);
      await page.keyboard.press("Escape");
      return svg.match(/<path d="([^"]*)" data-standard-dimension-line="wheelbase"/)[1];
    }
    async function sheetExport(savePdf) {
      await page.locator("#open-sheet").press("Enter");
      await page.locator("#sheet-calculate").press("Enter");
      const annotation = page.locator('#sheet-preview [data-annotation="standard-wheelbase"]');
      await annotation.waitFor();
      const svg = await annotation.innerHTML();
      if (savePdf) assert.equal((await downloads(page, "#sheet-download-pdf")).subarray(0,5).toString(), "%PDF-");
      await page.locator("#sheet-close").press("Enter");
      return svg;
    }
    const movedExport = mobile ? null : await drawingExport();
    const movedSheet = mobile ? null : await sheetExport(true);

    await page.locator("#drawing-parts > summary").press("Enter");
    await page.locator("#open-drawing-settings").press("Enter");
    await page.locator("#reset-dimension-layout").press("Enter");
    await waitLane(null);
    await shot("reset");
    await page.keyboard.press("Escape");
    assert.equal(await offset(), originalOffset);
    if (!mobile) {
      assert.notEqual(await drawingExport(), movedExport);
      assert.notEqual(await sheetExport(false), movedSheet);
    }
    await page.locator("#undo-edit").press("Enter");
    await waitLane(step);
    assert.equal(await offset(), movedOffset);
    await frame(page);
    assert.deepEqual(errors, []);
    console.log("PASS", label, "disclosure, drag, keyboard, undo, save/reopen, reset, axe");
  } finally {
    await page.close();
  }
}

(async () => {
  await fs.mkdir(output, {recursive:true});
  if (keyOutput) await fs.mkdir(keyOutput, {recursive:true});
  const browser = await chromium.launch();
  try {
    await exercise(browser, desktop, false);
    await exercise(browser, wide, false);
    await exercise(browser, landscape, true);
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
