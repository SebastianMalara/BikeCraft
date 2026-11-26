#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium, firefox, webkit} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;

async function exercise(browser, width, height, locale) {
  const mobile = width === 390;
  const page = await browser.newPage({
    locale, viewport: {width, height}, hasTouch: mobile,
    deviceScaleFactor: mobile ? 5 : 2,
  });
  const capture = async state => {
    if (!artifacts || locale !== 'it-IT') return;
    await page.screenshot({path: path.join(artifacts, `menu-altro-${width}x${height}-${state}.png`)});
  };
  try {
    await page.goto(url);
    await page.locator('#save:enabled').waitFor();
    const trigger = page.locator('#view-more');
    const menu = page.locator('#view-more-actions');
    await trigger.scrollIntoViewIfNeeded();
    await trigger.focus();
    await capture('chiuso');
    await page.keyboard.press('Enter');
    await page.locator('#view-more-actions:popover-open[style*="top"]').waitFor();
    const dimensions = await menu.evaluate(el => {
      const box = el.getBoundingClientRect();
      const anchor = document.querySelector('#view-more').getBoundingClientRect();
      const style = getComputedStyle(el);
      const rows = [...el.children].filter(child => !child.hidden);
      return {
        box: box.toJSON(), anchor: anchor.toJSON(),
        paddingAndBorder: ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth']
          .reduce((total, key) => total + parseFloat(style[key]), 0),
        items: rows.filter(child => child.matches('button')).map(child => ({
          height: child.getBoundingClientRect().height, fits: child.scrollWidth <= child.clientWidth,
        })),
        contentHeight: rows.reduce((total, child) => total + child.getBoundingClientRect().height, 0),
        scrolls: el.scrollHeight > el.clientHeight,
      };
    });
    const context = `${width}×${height} ${locale} ${JSON.stringify(dimensions)}`;
    const {box, anchor, items, paddingAndBorder, contentHeight, scrolls} = dimensions;
    assert.equal(items.length, 5, context);
    for (const item of items) {
      assert.ok(item.height >= (mobile ? 44 : 32) && item.height <= 48 && item.fits, context);
    }
    assert.ok(Math.abs(box.height - contentHeight - paddingAndBorder) < 1 && !scrolls, context);
    assert.ok(Math.abs(box.top - anchor.bottom - 4) < 1, context);
    assert.ok(box.left >= 7 && box.right <= width - 7 && box.bottom <= height - 7, context);
    await capture('aperto');
    await page.keyboard.press('Escape');
    await menu.waitFor({state: 'hidden'});
    assert.equal(await trigger.evaluate(el => el === document.activeElement), true);
    await capture('richiuso');
    console.log(`PASS ${width}×${height} ${locale}: menu ${box.height} px, rows ${items.map(item => item.height).join(', ')} px`);
  } finally {
    await page.close();
  }
}

async function main() {
  if (artifacts) await fs.mkdir(artifacts, {recursive: true});
  const engine = process.env.BIKECRAFT_BROWSER_ENGINE || 'chromium';
  const channel = process.env.BIKECRAFT_BROWSER_CHANNEL;
  const browser = await {chromium, firefox, webkit}[engine].launch(channel ? {channel} : {});
  try {
    for (const [width, height] of [[1366, 768], [1920, 1080], [390, 844]]) {
      for (const locale of ['it-IT', 'en-US', 'de-DE', 'fr-FR', 'es-ES', 'pt-PT']) {
        await exercise(browser, width, height, locale);
      }
    }
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
