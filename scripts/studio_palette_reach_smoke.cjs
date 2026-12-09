#!/usr/bin/env node
// Every palette stays reachable at real 200% zoom sizes (1366 × 768 → 683 × 384,
// 1920 × 1080 → 960 × 540, 1440 × 900 → 720 × 450, 1280 × 720 → 640 × 360) and
// at the two reference viewports: the open palette lies inside the viewport, its
// scroll region has room, and the last control is visible at the end of the scroll.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773/";
const out = process.env.BIKECRAFT_UX_ARTIFACTS;
const sizes = [[683, 384], [960, 540], [720, 450], [640, 360], [1366, 768], [844, 390], [390, 844]];

(async () => {
  if (out) await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  const failures = [];
  try {
    for (const [width, height] of sizes) {
      const page = await browser.newPage({locale:"en-US", viewport:{width, height},
        deviceScaleFactor:Math.ceil(Math.max(1650 / width, 962 / height))});
      const errors = [];
      page.on("pageerror", error => errors.push(error.message));
      await page.goto(url);
      const banner = page.locator("#static-demo-banner button");
      if (await banner.isVisible()) await banner.press("Enter");
      await page.locator("#save:enabled").waitFor();
      const ids = await page.evaluate(() => [...document.querySelectorAll(".inspector-section")].map(panel => panel.id));
      assert.ok(ids.length >= 18, "every palette is listed");
      for (const id of ids) {
        await page.evaluate(() => { document.querySelectorAll(".inspector-section[open]").forEach(p => { p.open = false; }); scrollTo(0, 0); });
        await page.locator(`#${id} > summary`).click();
        await page.waitForFunction(panel => document.getElementById(panel).open, id);
        const m = await page.evaluate(panelId => {
          const panel = document.getElementById(panelId);
          const content = panel.querySelector(":scope > .section-content");
          content.scrollTop = content.scrollHeight;
          const box = panel.getBoundingClientRect(), region = content.getBoundingClientRect();
          const controls = [...content.querySelectorAll("button, input, select, a, textarea, summary")]
            .filter(el => el.checkVisibility({visibilityProperty:true}) && el.getClientRects().length);
          const last = Math.max(region.top, ...controls.map(el => el.getBoundingClientRect().bottom));
          return {top:box.top, bottom:box.bottom, regionBottom:region.bottom, region:region.height, last, height:innerHeight};
        }, id);
        const label = `${width} × ${height} ${id}`;
        const ok = m.top >= 0 && m.bottom <= m.height + .5 && m.region >= 40
          && m.last <= m.regionBottom + .5 && m.last <= m.height + .5;
        if (!ok) {
          failures.push(`${label} ${JSON.stringify(m)}`);
          if (out) await page.screenshot({path:path.join(out, `${width}x${height}-${id}.png`)});
        }
      }
      if (out) await page.screenshot({path:path.join(out, `${width}x${height}-last-palette.png`)});
      assert.deepEqual(errors, []);
      await page.close();
      console.log(`PASS palettes reachable at ${width} × ${height} (${ids.length})`);
    }
  } finally {
    await browser.close();
  }
  assert.deepEqual(failures, []);
})().catch(error => { console.error(error); process.exitCode = 1; });
