#!/usr/bin/env node
// Drawing measurement readings follow "Larger editor text" (#163) without collisions,
// strip captions stay legible at 1366 × 768, and centreline/layer choices are kept.
//   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773/ node scripts/studio_drawing_label_size_smoke.cjs
const assert = require('node:assert/strict');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;

async function measure(page) {
  return page.evaluate(() => {
    const boxes = [...document.querySelectorAll('#drawing [data-standard-dimension]')].map(g => g.getBoundingClientRect());
    let overlaps = 0;
    for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
      const [a, b] = [boxes[i], boxes[j]];
      if (a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top) overlaps++;
    }
    const captions = [...document.querySelectorAll('#inspector-launchers details[id^="panel-"]:not([open]) > summary')].map(summary => {
      const slot = summary.closest('.launcher-slot').getBoundingClientRect();
      const text = [...summary.children].find(child => child.matches('span') && getComputedStyle(child).display !== 'none' && child.getBoundingClientRect().width > 2);
      const box = text?.getBoundingClientRect();
      return {visible: Boolean(box), inside: Boolean(box) && box.left >= slot.left - 1 && box.right <= slot.right + 1,
        height: box?.height ?? 0, name:summary.getAttribute('aria-label')?.trim()};
    });
    const svg = document.querySelector('#drawing svg');
    return {count: boxes.length, heights: [...new Set(boxes.map(box => Math.round(box.height)))], overlaps, captions,
      centerlines: document.getElementById('drawing-centerlines').checked,
      axes: svg.querySelectorAll('[data-tube-centerline]:not([display="none"])').length,
      viewBox: svg.getAttribute('viewBox')};
  });
}

async function setLargeText(page, value) {
  await page.locator('#open-preferences').click();
  const box = page.locator('#preferences-large-text');
  if (await box.isChecked() !== value) await box.click();
  await page.locator('#preferences-save').click();
  await page.locator('#preferences-dialog').waitFor({state: 'hidden'});
  await page.waitForTimeout(400);
}

(async () => {
  const browser = await chromium.launch();
  try {
    for (const [width, height] of [[1366, 768], [844, 390], [390, 844]]) for (const locale of ['en-US', 'it-IT', 'de-DE']) {
      const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
      const page = await browser.newPage({locale, viewport: {width, height}, deviceScaleFactor});
      const shot = state => artifacts && page.screenshot({path:path.join(artifacts, `labels-${locale}-${width}-${state}.png`)});
      await page.goto(url);
      await page.locator('#save:enabled').waitFor();
      await shot('ready');
      const banner = page.locator('#static-demo-banner button');
      if (await banner.isVisible()) await banner.click();
      await page.waitForTimeout(400);
      // Centrelines off before the preference change: the readability control keeps it.
      const parts = page.locator('#drawing-parts > summary');
      const centerlines = page.locator('#drawing-centerlines');
      await parts.click();
      if (await centerlines.isChecked()) await centerlines.click();
      await shot('centerlines-off');
      await parts.click();
      await page.waitForTimeout(300);
      const normal = await measure(page);
      await shot('normal');
      await setLargeText(page, true);
      const large = await measure(page);
      await shot('large');
      for (const [label, state] of [['normal', normal], ['large', large]]) {
        assert.ok(state.count >= (width === 1366 ? 10 : 6), `${locale} ${label} readings ${state.count}`);
        assert.equal(state.overlaps, 0, `${locale} ${label} overlaps`);
        assert.equal(state.captions.length, 18);
        if (width === 1366) {
          assert.ok(state.captions.every(caption => caption.visible && caption.inside), `${locale} ${label} captions ${JSON.stringify(state.captions)}`);
        } else if (width === 844) {
          assert.ok(await page.locator('#inspector-launchers').isVisible());
          assert.ok(state.captions.every(caption => caption.name && (!caption.visible || caption.inside)),
            `${locale} ${label} landscape launchers ${JSON.stringify(state.captions)}`);
        } else {
          assert.ok(await page.locator('#panel-chooser').isVisible());
        }
        assert.equal(state.centerlines, false);
        assert.equal(state.axes, 0);
      }
      assert.deepEqual(normal.heights, [19]);
      assert.deepEqual(large.heights, [23]);
      assert.equal(large.viewBox, normal.viewBox, 'the model scale is unchanged');
      await setLargeText(page, false);
      assert.deepEqual((await measure(page)).heights, [19]);
      await shot('restored');
      console.log(`PASS ${locale} at ${width}x${height}: readings ${normal.heights} → ${large.heights} px, ${large.count} without overlap`);
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
