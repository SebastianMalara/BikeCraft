#!/usr/bin/env node
// Run against either Studio edition with BIKECRAFT_STUDIO_URL and optionally
// BIKECRAFT_SMOKE_ARTIFACTS set. Playwright should be available on NODE_PATH.
'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { chromium } = require('playwright');

const fixtures = path.join(__dirname, '../tests/fixtures/bikegeocalc');
const url = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/');
const edition = process.env.BIKECRAFT_EDITION || 'selfhost';
const artifacts = process.env.BIKECRAFT_SMOKE_ARTIFACTS;
const titles = {
  it: 'Importa da bikegeocalc', en: 'Import from bikegeocalc',
  de: 'Aus bikegeocalc importieren', es: 'Importar desde bikegeocalc',
  fr: 'Importer depuis bikegeocalc', 'pt-PT': 'Importar do bikegeocalc',
};
const ready = page => page.waitForFunction(() => !document.querySelector('#save').disabled && !!window.importPreview);
const current = page => page.evaluate(() => window.importPreview.document);

async function start(page, label) {
  const pageErrors = [];
  const external = [];
  const transmitted = [];
  page.on('pageerror', error => pageErrors.push(error.message));
  page.context().on('request', request => {
    const target = new URL(request.url());
    if (['http:', 'https:'].includes(target.protocol) && target.origin !== url.origin) external.push(request.url());
    if (/bikegeocalc\.com|bottomBracketX/.test(request.postData() || '')) transmitted.push(request.url());
  });
  const shot = async name => {
    if (!artifacts) return;
    const filename = path.join(artifacts, `${edition}-${label}-${name}.png`);
    if (label !== 'zoom200') {
      await page.screenshot({path: filename});
      return;
    }
    // Capture the physical viewport at real page zoom, rather than a CSS-sized image.
    const session = await page.context().newCDPSession(page);
    try {
      const {data} = await session.send('Page.captureScreenshot', {format:'png'});
      await fs.writeFile(filename, Buffer.from(data, 'base64'));
    } finally {
      await session.detach();
    }
  };
  await page.addInitScript(() => {
    window.importRevision = 0;
    document.addEventListener('bikecraft:preview', ({detail}) => {
      window.importPreview = detail;
      window.importRevision++;
    });
  });
  await page.goto(url.href);
  await ready(page);
  await shot('01-open-project');
  return {
    shot,
    check() {
      assert.deepEqual(pageErrors, []);
      assert.deepEqual(external, []);
      assert.deepEqual(transmitted, []);
    },
  };
}

async function apply(page, name) {
  const revision = await page.evaluate(() => window.importRevision);
  await page.locator('#accept-bikegeocalc').press('Enter');
  await page.locator('#bikegeocalc-dialog').waitFor({state: 'hidden'});
  await page.waitForFunction(({name, revision}) => window.importRevision > revision &&
    window.importPreview?.document.frame?.geometry.name === name, {name, revision});
  return current(page);
}

async function exercise(page, label) {
  const {shot, check} = await start(page, label);
  const old = await current(page);
  const entry = page.locator('#open-bikegeocalc');
  const dialog = page.locator('#bikegeocalc-dialog');
  const source = page.locator('#bikegeocalc-by-file');
  const linkField = page.locator('#bikegeocalc-link');
  const file = page.locator('#bikegeocalc-file');
  const error = page.locator('#bikegeocalc-error');
  const review = page.locator('#bikegeocalc-review');
  const verify = page.locator('#preview-bikegeocalc');
  const fixture = JSON.parse(await fs.readFile(path.join(fixtures, 'touring.json'), 'utf8'));
  const link = (await fs.readFile(path.join(fixtures, 'touring.url'), 'utf8')).trim();

  // Enter from Open JSON by keyboard. Required validation uses only the visible source.
  await page.locator('#open').focus();
  await page.keyboard.press('Tab');
  assert.ok(await entry.evaluate(node => document.activeElement === node));
  await page.keyboard.press('Enter');
  assert.ok(await source.evaluate(node => document.activeElement === node));
  await shot('02-dialog');
  await file.setInputFiles({name: 'invalid.txt', mimeType: 'text/plain', buffer: Buffer.from('{}')});
  await shot('03-invalid-file-selected');
  await verify.press('Enter');
  await error.waitFor();
  assert.match(await error.innerText(), /valid bikegeocalc JSON export/);
  assert.deepEqual(await current(page), old);
  assert.equal(await page.locator('#accept-bikegeocalc').isVisible(), false);
  await shot('04-invalid-file');

  await source.press('ArrowRight');
  assert.ok(await page.locator('#bikegeocalc-by-link').isChecked());
  await page.keyboard.press('Tab');
  assert.ok(await linkField.evaluate(node => document.activeElement === node));
  await shot('05-link-source');
  await linkField.fill('https://www.bikegeocalc.com/');
  await shot('06-empty-link-entered');
  await linkField.press('Enter');
  await error.waitFor();
  assert.match(await error.innerText(), /contains no measurements/);
  assert.deepEqual(await current(page), old);
  await shot('07-empty-link-error');

  await linkField.fill(link);
  await shot('08-valid-link-entered');
  await linkField.press('Enter');
  await review.waitFor();
  assert.deepEqual(await current(page), old);
  assert.equal(await page.locator('#bikegeocalc-name').innerText(), fixture.name);
  assert.match(await page.locator('#bikegeocalc-shadow').innerText(), /comparison bike/);
  assert.ok(await page.locator('#bikegeocalc-review-title').evaluate(node => document.activeElement === node));
  await shot('09-link-review');
  for (const section of ['read', 'derived', 'defaults']) {
    const details = page.locator('#bikegeocalc-' + section);
    await details.locator('summary').press('Space');
    assert.ok(await details.evaluate(node => node.open));
    assert.ok(await details.locator('dd').count() > 0);
    await shot('10-expanded-' + section);
    await details.locator('summary').press('Enter');
  }
  assert.equal(await linkField.inputValue(), link);
  assert.ok(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth + 1 &&
    document.documentElement.scrollWidth <= window.innerWidth + 1));
  const linkProject = await apply(page, fixture.name);
  await shot('11-link-project');

  await entry.press('Enter');
  await shot('12-file-dialog');
  await file.setInputFiles({
    name: 'bikecalc.txt', mimeType: 'text/plain',
    buffer: await fs.readFile(path.join(fixtures, 'touring.json')),
  });
  await shot('13-valid-file-selected');
  await verify.press('Enter');
  await review.waitFor();
  assert.equal(await page.locator('#bikegeocalc-shadow').isVisible(), false);
  assert.ok(await page.locator('#bikegeocalc-discard').isVisible());
  await shot('14-file-review');
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(await current(page), linkProject);
  await shot('15-cancelled');
  await entry.press('Enter');
  await shot('16-file-dialog-reopened');
  await file.setInputFiles(path.join(fixtures, 'touring.json'));
  await shot('17-file-reselected');
  await verify.press('Enter');
  await review.waitFor();
  await shot('18-file-reviewed-again');
  const fileProject = await apply(page, fixture.name);
  assert.deepEqual(fileProject, linkProject);
  await shot('19-file-project');

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const saved = await fs.readFile(await (await download).path());
  assert.deepEqual(JSON.parse(saved), fileProject);
  await shot('20-saved');
  const pageSeen = await page.evaluate(() => window.importRevision);
  await page.locator('#file').setInputFiles({name: 'reopened.json', mimeType:'application/json', buffer:saved});
  await page.waitForFunction(previous => window.importRevision !== previous, pageSeen);
  assert.deepEqual(await current(page), fileProject);
  await shot('21-reopened');
  check();
  console.log(`PASS ${edition} ${label}: keyboard, recovery, both sources, preview, discard, save/reopen, zero outbound requests`);
}

async function main() {
  if (artifacts) await fs.mkdir(artifacts, {recursive:true});
  const options = {channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', headless:true};
  const browser = await chromium.launch(options);
  try {
    for (const [width, height] of [[1366, 768], [390, 844]]) {
      const page = await browser.newPage({locale:'en-GB', viewport:{width,height}, acceptDownloads:true,
        deviceScaleFactor:Math.ceil(Math.max(1650 / width, 962 / height)), hasTouch:width === 390});
      await exercise(page, String(width));
      await page.context().close();
    }
    for (const [locale, title] of Object.entries(titles)) {
      const page = await browser.newPage({locale, viewport:{width:1700,height:1000}});
      const {shot, check} = await start(page, locale);
      assert.equal(await page.locator('#open-bikegeocalc').innerText(), title);
      await page.locator('#open-bikegeocalc').click();
      assert.equal(await page.locator('#bikegeocalc-title').innerText(), title);
      await shot('02-localized-dialog');
      await page.locator('#bikegeocalc-file').setInputFiles(path.join(fixtures, 'road.json'));
      await shot('03-file-selected');
      await page.locator('#preview-bikegeocalc').click();
      await page.locator('#bikegeocalc-review').waitFor();
      await shot('04-localized-review');
      check();
      await page.context().close();
    }
    console.log(`PASS ${edition}: 6 localized reviews`);
  } finally {
    await browser.close();
  }
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'bikegeocalc-chrome-'));
  let zoomed;
  try {
    zoomed = await chromium.launchPersistentContext(profile, {...options, locale:'en-GB', viewport:null,
      acceptDownloads:true, args:['--window-size=1700,1100', '--force-device-scale-factor=2']});
    const page = zoomed.pages()[0];
    await page.goto('chrome://settings/');
    await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === 'function');
    const before = await page.evaluate(() => [innerWidth, devicePixelRatio]);
    await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2, resolve)));
    await exercise(page, 'zoom200');
    assert.deepEqual(await page.evaluate(() => [innerWidth, devicePixelRatio]), [Math.floor(before[0] / 2), before[1] * 2]);
  } finally {
    await zoomed?.close();
    await fs.rm(profile, {recursive:true, force:true});
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
