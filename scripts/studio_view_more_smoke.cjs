#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium, firefox, webkit} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;

async function exercise(browser, width, height, locale) {
  const mobile = width === 844;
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
    // With no edited field there is nothing to return to: the return command is hidden.
    // Add tube, separate view, UCI, lean and the workshop destination (#159).
    assert.equal(items.length, 5, context);
    assert.equal(await page.locator('#resume-editor').isHidden(), true, context);
    for (const item of items) {
      assert.ok(item.height >= (mobile ? 44 : 32) && item.height <= 48 && item.fits, context);
    }
    assert.ok(box.left >= 7 && box.right <= width - 7 && box.bottom <= height - 7, context);
    const naturalHeight = contentHeight + paddingAndBorder;
    const spaceBelow = height - 8 - (anchor.bottom + 4);
    const spaceAbove = anchor.top - 4 - 8;
    const below = naturalHeight <= spaceBelow || spaceBelow >= spaceAbove;
    const availableHeight = below ? spaceBelow : spaceAbove;
    assert.ok(Math.abs(box.height - Math.min(naturalHeight, availableHeight)) < 1, context);
    assert.equal(scrolls, naturalHeight > availableHeight + 1, context);
    assert.ok(Math.abs(below ? box.top - anchor.bottom - 4 : anchor.top - box.bottom - 4) < 1, context);
    await capture('aperto');
    if (scrolls) {
      await trigger.focus();
      const commands = await menu.locator('button:visible:enabled').all();
      assert.ok(commands.length > 1, context);
      for (const [index, command] of commands.entries()) {
        await page.keyboard.press('Tab');
        assert.ok(await command.evaluate(node => node === document.activeElement), context);
        const reachable = await command.evaluate(node => {
          const item = node.getBoundingClientRect();
          const bounds = node.parentElement.getBoundingClientRect();
          const center = item.top + item.height / 2;
          return center > bounds.top && center < bounds.bottom;
        });
        assert.ok(reachable, context);
        await capture(`comando-${index + 1}`);
      }
      assert.ok(await menu.evaluate(node => node.scrollTop > 0), context);
    }
    await page.keyboard.press('Escape');
    await menu.waitFor({state: 'hidden'});
    assert.equal(await trigger.evaluate(el => el === document.activeElement), true);
    await capture('richiuso');
    // After editing a field the command names it and returns focus to it.
    await page.locator('#panel-geometry > summary').press('Enter');
    const field = page.locator('#field-head_angle');
    await field.focus();
    const fieldName = await field.evaluate(el => (el.getAttribute('aria-label') || el.labels?.[0]?.textContent || '').replace(/\s+/g, ' ').trim());
    // Esc closes the palette that holds the focus; the field is still the last edited one.
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => !document.getElementById('panel-geometry').open);
    await trigger.focus();
    await page.keyboard.press('Enter');
    await page.locator('#view-more-actions:popover-open').waitFor();
    const resume = page.locator('#resume-editor');
    assert.equal(await resume.isVisible(), true, `${context} resume visible`);
    const resumeText = (await resume.textContent()).trim();
    assert.ok(fieldName && resumeText.includes(fieldName), `${width}×${height} ${locale}: ${resumeText} / ${fieldName}`);
    assert.equal(await menu.evaluate(el => [...el.querySelectorAll('button')].filter(b => !b.hidden).length), 6);
    await capture('torna-al-campo');
    await resume.click();
    await page.waitForFunction(() => document.activeElement?.id === 'field-head_angle');
    assert.equal(await page.locator('#panel-geometry').evaluate(el => el.open), true);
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
    for (const [width, height] of [[1366, 768], [1920, 1080], [844, 390]]) {
      for (const locale of ['it-IT', 'en-US', 'de-DE', 'fr-FR', 'es-ES', 'pt-PT']) {
        await exercise(browser, width, height, locale);
      }
    }
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
