#!/usr/bin/env node
// Decimal input and out-of-range geometry in Studio (#154). Run against either edition:
//   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773/ node scripts/studio_decimal_input_smoke.cjs
const assert = require('node:assert/strict');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';

async function ready(page) {
  await page.goto(url);
  await page.locator('#save:enabled').waitFor();
  await page.locator('#panel-geometry > summary').press('Enter');
  await page.waitForFunction(() => document.getElementById('panel-geometry').open);
}

async function commit(page, field, keys) {
  await field.click({clickCount: 3});
  await page.keyboard.type(keys);
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => !/…$/.test(document.getElementById('status').textContent.trim()));
  await page.waitForTimeout(300);
}

async function exercise(browser, locale, width, height) {
  const italian = locale === 'it-IT';
  const context = await browser.newContext({locale, viewport: {width, height}, hasTouch: width === 844,
    permissions: ['clipboard-read', 'clipboard-write']});
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await ready(page);
    const angle = page.locator('#field-head_angle');
    if (italian) {
      // Typed comma: 69,5 applies 69.5° with no solver error.
      await commit(page, angle, '69,5');
      assert.equal(await angle.inputValue(), '69.5');
      assert.equal(await angle.getAttribute('aria-invalid'), null);
      // Pasted comma.
      await angle.click({clickCount: 3});
      await page.evaluate(() => navigator.clipboard.writeText('70,25'));
      await page.keyboard.press('ControlOrMeta+V');
      assert.equal(await angle.inputValue(), '70.25');
      await page.keyboard.press('Enter');
    } else {
      // The point still works; a comma is refused with an explicit message, never dropped silently.
      await commit(page, angle, '69.5');
      assert.equal(await angle.inputValue(), '69.5');
      await angle.click({clickCount: 3});
      await page.keyboard.type('69,');
      assert.match(await page.locator('#status').textContent(), /point/);
      assert.equal(await angle.inputValue(), '69');
      await page.keyboard.press('Escape');
      await ready(page);
    }
    // Out of range: the admissible range is stated at the field, before any solve, without locks.
    await commit(page, page.locator('#field-head_angle'), '99');
    const field = page.locator('#field-head_angle');
    const message = await page.locator('#error-field-head_angle').textContent();
    assert.match(message, italian ? /maggiore di 45° e minore di 90°/ : /more than 45° and less than 90°/);
    assert.ok(!/lock|blocc/i.test(message), message);
    assert.equal(await field.getAttribute('aria-invalid'), 'true');
    assert.match(await field.getAttribute('aria-describedby'), /error-field-head_angle/);
    // Closing the palette keeps Go to field and Restore valid dimensions.
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => !document.getElementById('panel-geometry').open);
    assert.equal(await page.locator('#focus-invalid-geometry').isVisible(), true);
    assert.equal(await page.locator('#restore-geometry').isVisible(), true);
    await page.locator('#focus-invalid-geometry').click();
    await page.waitForFunction(() => document.activeElement?.id === 'field-head_angle');
    await page.locator('#restore-geometry').click();
    await page.waitForFunction(() => document.getElementById('field-head_angle').getAttribute('aria-invalid') === null);
    assert.equal(await page.locator('#error-field-head_angle').count(), 0);
    assert.deepEqual(errors, []);
    console.log(`PASS ${locale} ${width}×${height}`);
  } finally {
    await context.close();
  }
}

(async () => {
  const browser = await chromium.launch();
  try {
    for (const [width, height] of [[1366, 768], [844, 390]]) {
      for (const locale of ['it-IT', 'en-US']) await exercise(browser, locale, width, height);
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
