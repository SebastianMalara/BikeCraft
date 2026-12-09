#!/usr/bin/env node
// Touch identification of design panels (#143): at 720 × 500 a labelled chooser names
// every panel before it opens; wider screens keep the captioned strip.
//   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773/ node scripts/studio_panel_chooser_smoke.cjs
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;

(async () => {
  if (artifacts) await fs.mkdir(artifacts, {recursive: true});
  const browser = await chromium.launch();
  try {
    for (const locale of ['it-IT', 'en-US', 'de-DE', 'fr-FR', 'es-ES', 'pt-PT']) {
      for (const [width, height] of [[720, 500], [844, 390], [1366, 768]]) {
        const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
        const page = await browser.newPage({locale, viewport: {width, height}, hasTouch: width < 900, deviceScaleFactor});
        const errors = [];
        page.on('pageerror', error => errors.push(error.message));
        await page.goto(url);
        const banner = page.locator("#static-demo-banner button");
        if (await banner.isVisible()) await banner.press("Enter");
        await page.locator('#save:enabled').waitFor();
        const screenshot = async state => {
          if (artifacts) await page.screenshot({path: path.join(artifacts, `${locale}-${width}x${height}-${state}.png`)});
        };
        await screenshot('launchers');
        const chooser = page.locator('#panel-chooser');
        // Keyboard and screen-reader names stay on every launcher.
        const names = await page.locator('.launcher-group details[id^="panel-"] > summary').evaluateAll(list => list.map(s => s.title));
        assert.equal(names.length, 18);
        assert.ok(names.every(Boolean));
        if (width >= 761) {
          assert.equal(await chooser.isVisible(), false);
        } else {
          assert.equal(await chooser.isVisible(), true);
          assert.ok(await chooser.getAttribute('aria-label'));
          const box = await chooser.boundingBox();
          assert.ok(box.height >= 32 && box.x >= 0 && box.x + box.width <= width);
          const options = await chooser.evaluate(select => ({
            groups: select.querySelectorAll('optgroup').length,
            panels: [...select.querySelectorAll('optgroup > option')].map(option => [option.value, option.textContent]),
            prompt: select.options[0].textContent,
          }));
          assert.equal(options.groups, 4);
          assert.deepEqual(options.panels.map(([, label]) => label), names);
          assert.ok(options.prompt.endsWith('…'));
          const drawingBefore = await page.locator('#drawing').boundingBox();
          const stage = await page.locator('.drawing-stage').boundingBox();
          assert.equal(drawingBefore.x, stage.x);
          assert.equal(drawingBefore.width, stage.width);
          assert.ok(drawingBefore.y >= stage.y && drawingBefore.height > 0);
          assert.equal(drawingBefore.y + drawingBefore.height, stage.y + stage.height);
          assert.ok(drawingBefore.y + drawingBefore.height <= height);
          await page.locator('#drawing svg [data-tube]').first().waitFor({state:'visible'});
          await chooser.selectOption('panel-chain-stays');
          await page.waitForFunction(() => document.getElementById('panel-chain-stays').open);
          assert.equal(await page.evaluate(() => document.activeElement?.closest('details')?.id), 'panel-chain-stays');
          assert.equal(await chooser.inputValue(), '');
          assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
          const drawingAfter = await page.locator('#drawing').boundingBox();
          assert.deepEqual(drawingAfter, drawingBefore);
          await screenshot('chainstays');
        }
        assert.deepEqual(errors, []);
        console.log(`PASS ${locale} ${width}×${height}`);
        await page.close();
      }
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
