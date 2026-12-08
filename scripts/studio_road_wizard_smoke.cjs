#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8769/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const bounds = [[1366, 768], [844, 390], [390, 844]];
const locales = ['it', 'en', 'de', 'es', 'fr', 'pt'];

async function activate(page, selector, key = 'Enter') {
  await page.locator(selector).focus();
  await page.keyboard.press(key);
}

async function observe(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
    window.latestProject = event.detail.document;
  }));
}

async function capture(page, label, name) {
  if (artifacts) await page.screenshot({path: path.join(artifacts, `road-${label}-${name}.png`)});
}

async function setLanguage(page, locale) {
  await activate(page, '#open-preferences');
  await page.locator('#preferences-ui-language').selectOption(locale);
  await activate(page, '#preferences-save');
  await page.locator('#preferences-dialog').waitFor({state: 'hidden'});
}

async function visibleTogether(page, button, heading) {
  for (const selector of [button, heading]) {
    const rect = await page.locator(selector).boundingBox();
    const viewport = await page.evaluate(() => ({width: innerWidth, height: innerHeight}));
    assert.ok(rect && rect.x >= 0 && rect.x + rect.width <= viewport.width + 1 &&
      rect.y >= 0 && rect.y + rect.height <= viewport.height + 1, selector + ' outside viewport');
  }
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
}

async function openRoad(page) {
  await activate(page, '#open-bike-wizard');
  await page.locator('#bike-wizard-use').waitFor();
  await activate(page, 'input[name=bike-use][value=road]', 'Space');
}

async function exercise(page, label, checkLocales) {
  const view = () => page.evaluate(() => window.latestProject);
  const errors = [];
  page.on('pageerror', err => errors.push(err.message));
  page.on('dialog', dialog => dialog.accept());
  await page.locator('#save:enabled').waitFor();
  const original = await view();
  const use = 'input[name=bike-use][value=road]';
  const equipped = 'input[name=road-setup][value=equipped]';
  const frame = 'input[name=road-setup][value=frame]';

  if (checkLocales) {
    const labels = new Set();
    for (const locale of locales) {
      await setLanguage(page, locale);
      await openRoad(page);
      const label = await page.locator(equipped).locator('..').innerText();
      labels.add(label);
      assert.ok(!label.includes('bikeWizard.'));
      await visibleTogether(page, '#bike-wizard-next', '#bike-wizard-step');
      await capture(page, '1366-'+locale, 'setup');
      await page.keyboard.press('Escape');
      await page.locator('#bike-wizard').waitFor({state:'hidden'});
    }
    assert.equal(labels.size, locales.length);
    await setLanguage(page, 'en');
  }

  await capture(page, label, 'initial');
  await openRoad(page);
  assert.ok(await page.locator(use).isChecked());
  assert.ok(await page.locator(equipped).isChecked());
  assert.match(await page.locator('#bike-wizard-step').innerText(), /Road|Strada/);
  assert.doesNotMatch(await page.locator('#bike-wizard-step').innerText(), /Gravel/);
  await visibleTogether(page, '#bike-wizard-next', '#bike-wizard-step');
  await capture(page, label, 'use');
  // From the selected use, Tab reaches the checked setup and ArrowRight selects the frame.
  await page.keyboard.press('Tab');
  assert.equal(await page.locator(equipped).evaluate(el => el === document.activeElement), true);
  await page.keyboard.press('ArrowRight');
  assert.ok(await page.locator(frame).isChecked());
  await capture(page, label, 'frame-selected');
  await activate(page, '#bike-wizard-next');
  await page.locator('#bike-wizard-topology').waitFor();
  await capture(page, label, 'frame-topology');
  await activate(page, '#bike-wizard-back');
  await page.locator('#bike-wizard-use').waitFor();
  assert.ok(await page.locator(frame).isChecked());
  await capture(page, label, 'frame-back');
  await page.keyboard.press('Escape');
  await page.locator('#bike-wizard').waitFor({state:'hidden'});
  assert.deepEqual(await view(), original);
  assert.equal(await page.locator('#open-bike-wizard').evaluate(el => el === document.activeElement), true);
  await capture(page, label, 'cancelled');

  await openRoad(page);
  for (const step of ['topology', 'rider', 'posture', 'review']) {
    await activate(page, '#bike-wizard-next');
    await page.locator('#bike-wizard-' + step).waitFor();
    await capture(page, label, step);
  }
  assert.deepEqual(await view(), original);
  assert.match(await page.locator('#bike-wizard-summary').innerText(), /Basic equipment|Componenti base/);
  await visibleTogether(page, '#bike-wizard-confirm', '#bike-wizard-step');
  await activate(page, '#bike-wizard-confirm');
  await page.locator('#bike-wizard').waitFor({state:'hidden'});
  const road = await view();
  for (const key of ['wheels', 'front_end', 'seating', 'drivetrain']) assert.ok(road[key], key);
  assert.ok(!road.rider);
  await capture(page, label, 'created');

  const [download] = await Promise.all([page.waitForEvent('download'), activate(page, '#save')]);
  const file = await download.path();
  await page.locator('#file').setInputFiles(file);
  await page.locator('#status[data-l10n="project.opened"]').waitFor({state:'attached'});
  assert.deepEqual(await view(), road);
  await capture(page, label, 'reopened');
  assert.deepEqual(errors, []);
  console.log(`Road wizard ${label} passed${checkLocales ? ' (six languages)' : ''}`);
}

async function main() {
  if (artifacts) await fs.mkdir(artifacts, {recursive:true});
  if (process.argv.includes('--zoom')) {
    const context = await chromium.launchPersistentContext('', {
      channel:'chrome', viewport:null, args:['--window-size=1800,1060'],
    });
    try {
      const page = context.pages()[0];
      await observe(page);
      await page.goto(url);
      const metrics = () => page.evaluate(() => ({width:innerWidth, dpr:devicePixelRatio}));
      const initial = await metrics();
      await page.goto('chrome://settings');
      await page.evaluate(() => new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await page.goto(url);
      const zoom = await metrics();
      assert.equal(zoom.dpr, initial.dpr * 2);
      assert.ok(Math.abs(initial.width / 2 - zoom.width) < 2);
      await exercise(page, '200-percent', false);
    } finally { await context.close(); }
    return;
  }
  const browser = await chromium.launch({channel:'chrome'});
  try {
    for (const [width, height] of bounds) {
      const page = await browser.newPage({viewport:{width,height}, deviceScaleFactor:width < 400 ? 5 : 2});
      await observe(page);
      await page.goto(url);
      await exercise(page, String(width), width === 1366);
      await page.close();
    }
  } finally { await browser.close(); }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
