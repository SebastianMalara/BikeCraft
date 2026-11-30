#!/usr/bin/env node
// Drawing measurement readings follow "Larger editor text" (#163) without collisions,
// strip captions stay legible at 1366 × 768, and centreline/layer choices are kept.
//   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773/ node scripts/studio_drawing_label_size_smoke.cjs
const assert = require('node:assert/strict');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';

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
      return {visible: Boolean(box), inside: Boolean(box) && box.left >= slot.left - 1 && box.right <= slot.right + 1, height: box?.height ?? 0};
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
    for (const locale of ['en-US', 'it-IT', 'de-DE']) {
      const page = await browser.newPage({locale, viewport: {width: 1366, height: 768}});
      await page.goto(url);
      await page.locator('#save:enabled').waitFor();
      await page.waitForTimeout(400);
      // Centrelines off before the preference change: the readability control keeps it.
      await page.locator('#drawing-centerlines').evaluate(input => { if (input.checked) input.click(); });
      await page.waitForTimeout(300);
      const normal = await measure(page);
      await setLargeText(page, true);
      const large = await measure(page);
      for (const [label, state] of [['normal', normal], ['large', large]]) {
        assert.ok(state.count >= 10, `${locale} ${label} readings ${state.count}`);
        assert.equal(state.overlaps, 0, `${locale} ${label} overlaps`);
        assert.equal(state.captions.length, 18);
        assert.ok(state.captions.every(caption => caption.visible && caption.inside), `${locale} ${label} captions ${JSON.stringify(state.captions)}`);
        assert.equal(state.centerlines, false);
        assert.equal(state.axes, 0);
      }
      assert.deepEqual(normal.heights, [19]);
      assert.deepEqual(large.heights, [23]);
      assert.equal(large.viewBox, normal.viewBox, 'the model scale is unchanged');
      await setLargeText(page, false);
      assert.deepEqual((await measure(page)).heights, [19]);
      console.log(`PASS ${locale}: readings ${normal.heights} → ${large.heights} px, ${large.count} without overlap`);
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
