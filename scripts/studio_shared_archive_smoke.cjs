#!/usr/bin/env node
/* Explicit archive search, authenticated open, recovery and reflow. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL;
const archiveToken = process.env.BIKECRAFT_TEST_ARCHIVE_TOKEN;
const key = process.env.BIKECRAFT_TEST_SHARE_KEY;

async function exercise(page) {
  const bodies=[];
  page.on("request", request => { if (request.url().includes("/api/shared-archive/")) bodies.push(request.postData() || ""); });
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => { window.__preview = event.detail; }));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  if (!await page.locator('#open-encrypted-share').isVisible()) await page.locator('#panel-project details:has(#open-encrypted-share) > summary').press('Enter');
  await page.locator('#open-encrypted-share').press('Enter');
  const dialog = page.locator('#encrypted-share-dialog');
  await dialog.locator('#shared-archive > summary').press('Enter');
  assert.ok(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth));
  const original = await page.evaluate(() => window.__preview.document);
  const token = page.locator('#shared-archive-token');
  await token.fill(crypto.randomBytes(32).toString('base64url'));
  await page.locator('#shared-archive-search').press('Enter');
  await page.locator('#share-error:visible').waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document),original);
  await token.fill(archiveToken);
  await page.locator('#shared-archive-query').fill('alpina');
  await page.locator('#shared-archive-search').press('Enter');
  await page.locator('#shared-archive-results:enabled').waitFor();
  assert.match(await page.locator('#shared-archive-results').textContent(),/Alpina/);
  assert.equal(await page.locator('#shared-archive-open').isDisabled(),true);
  const id = await page.locator('#shared-archive-results option').nth(1).getAttribute('value');
  await page.locator('#shared-archive-results').selectOption(id);
  const field=page.locator('#shared-archive-key');
  await field.fill(crypto.randomBytes(32).toString('base64url'));
  await page.locator('#shared-archive-open').press('Enter');
  await page.locator('#share-error:visible').waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document),original);
  await field.fill(key);
  const rejected = page.waitForEvent('dialog').then(d => d.dismiss());
  await page.locator('#shared-archive-open').press('Enter'); await rejected;
  assert.deepEqual(await page.evaluate(() => window.__preview.document),original);
  const accepted = page.waitForEvent('dialog').then(d => d.accept());
  await page.locator('#shared-archive-open').press('Enter'); await accepted;
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => window.__preview.document.geometry.name === 'Archivio Alpina');
  // The browser dispatches the dialog close event after hiding the modal.
  await page.waitForFunction(() => ['shared-archive-token', 'shared-archive-key'].every(id =>
    document.getElementById(id).value === ''));
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  if (!await page.locator('#open-encrypted-share').isVisible()) await page.locator('#panel-project details:has(#open-encrypted-share) > summary').press('Enter');
  await page.locator('#open-encrypted-share').press('Enter');
  await dialog.locator('#shared-archive > summary').press('Enter');
  assert.ok(await token.evaluate(input => input.value === ''));
  assert.ok(await field.evaluate(input => input.value === ''));
  await page.locator('#share-close').press('Enter');
  await dialog.waitFor({state:'hidden'});
  assert.ok(bodies.length >= 3 && bodies.every(body => !body.includes(key)));
}

async function main() {
  const zoom = process.env.BIKECRAFT_SHARED_ARCHIVE_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-archive-')) : null;
  const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']}) : null;
  try {
    if (zoom) {
      const page=context.pages()[0]; await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
      await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
      await exercise(page);
      assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]),[720,2]);
    } else {
      for (const [width, height] of [[1366,768],[844,390],[1100,844],[390,844]]) {
        const page = await browser.newPage({locale: 'it-IT', viewport:{width,height}, hasTouch:width === 844});
        await exercise(page);
        await page.close();
        console.log(`Shared archive checks passed at ${width}x${height}.`);
      }
    }
    console.log('Shared archive browser witness passed.');
  } finally {
    if (context) await context.close(); if (browser) await browser.close();
    if (profile) fs.rmSync(profile,{recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode=1; });
