#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8769/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const locales = ['it', 'en', 'de', 'es', 'fr', 'pt'];
const variants = '#use-variant';
const target = variants + '-target input';
const usesGravelTyres = variants + ' [name=gravel_tires]';
const openWizard = '#open-bike-wizard';

async function activate(page, selector, key = 'Enter') {
  await page.locator(selector).focus();
  await page.keyboard.press(key);
}

async function observe(page) {
  await page.addInitScript(() => {
    document.addEventListener('bikecraft:preview', event => { window.latestProject = event.detail.document; });
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function(key, ...args) {
      if (key === 'bikecraft-static-demo-archive-v1' && window.failArchive) {
        throw new DOMException('Test archive quota', 'QuotaExceededError');
      }
      return setItem.call(this, key, ...args);
    };
  });
}

async function checkFooter(page) {
  const box = await page.locator(variants + '-apply').boundingBox();
  const viewport = await page.evaluate(() => ({
    width: innerWidth, height: innerHeight, overflow: document.documentElement.scrollWidth > innerWidth,
  }));
  assert.ok(box && box.x >= 0 && box.x + box.width <= viewport.width + 1 &&
    box.y >= 0 && box.y + box.height <= viewport.height + 1);
  assert.equal(viewport.overflow, false);
}

async function openVariant(page) {
  await activate(page, openWizard);
  await page.locator('#bike-wizard-use').waitFor();
  await activate(page, '#wizard-use-variant-entry');
  await page.locator(variants).waitFor();
  assert.equal(await page.locator(variants + '-title').evaluate(el => el === document.activeElement), true);
}

async function makeRoad(page, capture) {
  await activate(page, openWizard);
  await page.locator('#bike-wizard-use').waitFor();
  await activate(page, 'input[name=bike-use][value=road]', 'Space');
  await capture('road-use');
  for (const step of ['topology', 'rider', 'posture', 'review']) {
    await activate(page, '#bike-wizard-next');
    await page.locator('#bike-wizard-' + step).waitFor();
    await capture('road-' + step);
  }
  await activate(page, '#bike-wizard-confirm');
  await page.locator('#bike-wizard').waitFor({state:'hidden'});
  await capture('road-created');
}

async function exercise(page, label, checkLocales) {
  const view = () => page.evaluate(() => window.latestProject);
  const errors = [];
  page.on('pageerror', err => errors.push(err.message));
  page.on('dialog', dialog => dialog.accept());
  const capture = name => artifacts && page.screenshot({path: path.join(artifacts, `variant-${label}-${name}.png`)});
  const preview = async () => {
    await activate(page, variants + '-preview');
    await page.locator(variants + '-review-title:focus').waitFor();
    await page.locator(variants + ' form[aria-busy]').waitFor({state:'hidden'});
    await checkFooter(page);
  };
  const cancel = async () => {
    await page.keyboard.press('Escape');
    await page.locator(variants).waitFor({state:'hidden'});
    await page.locator(openWizard + ':focus').waitFor();
  };
  const keepTyres = () => activate(page, usesGravelTyres, 'Space');
  const touring = () => activate(page, target + '[value="touring"]', 'Space');
  const latest = async (id, value) => page.waitForFunction(([selector, message]) =>
    document.querySelector(selector)?.getAttribute('data-l10n') === message, [id, value]);

  // The archive may already hold revisions (other smokes, earlier runs, other
  // users): the checks below use the entries this run adds, not absolute counts.
  const archiveIds = async () => {
    await activate(page, '#panel-project > summary');
    await activate(page, '#open-project-archive');
    await page.locator('#project-archive-dialog').waitFor();
    await page.locator('#project-archive-dialog[aria-busy="false"]').waitFor();
    const ids = await page.locator('#archive-list > li small').allInnerTexts();
    await page.keyboard.press('Escape');
    await page.locator('#project-archive-dialog').waitFor({state:'hidden'});
    if (await page.locator('#panel-project').getAttribute('open') !== null) await activate(page, '#panel-project > summary');
    return ids.map(text => /[0-9a-f]{12}/.exec(text)[0]);
  };

  await page.locator('#save:enabled').waitFor();
  await makeRoad(page, capture);
  // A per-run reach keeps this original distinct from revisions already archived.
  await activate(page, '#panel-geometry > summary');
  const reach = page.locator('#field-reach');
  const reachTarget = Number(await reach.inputValue()) + (Date.now() % 40 + 1) / 10;
  const unedited = JSON.stringify(await view());
  await reach.fill(String(reachTarget));
  await reach.press('Tab');
  // The field may show the ground reach (#151): wait for the project to change.
  await page.waitForFunction(previous => JSON.stringify(window.latestProject) !== previous, unedited);
  assert.ok(Math.abs(Number(await reach.inputValue()) - reachTarget) < 0.051);
  await activate(page, '#panel-geometry > summary');
  // Reopen it as a file so the variant checks start with an empty undo history.
  const edited = await view();
  await page.locator('#file').setInputFiles({name:'road.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(edited))});
  await latest('#status', 'project.opened');
  await page.locator('#undo-edit:disabled').waitFor();
  const road = await view();
  const archivedBefore = await archiveIds();
  assert.ok(road.front_end && road.seating && road.drivetrain);

  if (checkLocales) {
    const titles = new Set();
    for (const locale of locales) {
      await activate(page, '#open-preferences');
      await page.locator('#preferences-ui-language').selectOption(locale);
      await activate(page, '#preferences-save');
      await page.locator('#preferences-dialog').waitFor({state:'hidden'});
      await openVariant(page);
      titles.add(await page.locator(variants + '-title').innerText());
      await touring();
      assert.equal(await page.locator(target + ':checked').inputValue(), 'touring');
      await preview();
      assert.doesNotMatch(await page.locator(variants).innerText(), /useVariant\./);
      await capture('locale-' + locale);
      await cancel();
    }
    assert.equal(titles.size, locales.length);
  }

  await openVariant(page);
  assert.ok(await page.locator(usesGravelTyres).isChecked());
  assert.ok(await page.locator(variants + '-apply').isDisabled());
  await capture('gravel-options');
  await preview();
  assert.match(await page.locator(variants + '-diff').innerText(), /28.*→.*42/);
  assert.deepEqual(await view(), road);
  await capture('gravel-preview');
  await keepTyres();
  await page.locator(variants + '-review').waitFor({state:'hidden'});
  await preview();
  assert.ok(await page.locator(variants + '-apply').isDisabled());
  await capture('gravel-keep-tyres');
  await cancel();
  assert.deepEqual(await view(), road);
  assert.ok(await page.locator('#undo-edit').isDisabled());
  await capture('cancelled');

  await openVariant(page);
  await preview();
  // Deny the archive write in both hosts. The previous revision stays open.
  const reject = route => route.fulfill({status:507, contentType:'application/json', body:'{"error":"Test archive quota"}'});
  await page.route('**/api/archive/save', reject);
  await page.evaluate(() => { window.failArchive = true; });
  await activate(page, variants + '-apply');
  await latest(variants + '-error', 'useVariant.archiveError');
  assert.deepEqual(await view(), road);
  assert.ok(await page.locator('#undo-edit').isDisabled());
  await capture('archive-failure');
  await page.evaluate(() => { window.failArchive = false; });
  await page.unroute('**/api/archive/save', reject);
  await activate(page, variants + '-apply');
  await page.locator(variants).waitFor({state:'hidden'});
  const gravel = await view();
  assert.deepEqual(gravel.frame, road.frame);
  assert.equal(gravel.wheels.front.tire_height_mm, 42);
  await capture('gravel-applied');

  await activate(page, '#undo-edit');
  await page.locator('#redo-edit:enabled').waitFor();
  assert.deepEqual(await view(), road);
  await capture('gravel-undone');

  await openVariant(page);
  await touring();
  assert.equal(await page.locator(target + ':checked').inputValue(), 'touring');
  assert.ok(!await page.locator(usesGravelTyres).isChecked());
  await capture('touring-options');
  const rack = variants + ' [name=rear_rack]';
  await activate(page, rack, 'Space');
  await preview();
  assert.ok(!await page.locator(rack).isChecked());
  await capture('touring-mudguards-only');
  await activate(page, rack, 'Space');
  assert.ok(await page.locator(variants + '-apply').isDisabled());
  await preview();
  await capture('touring-preview');
  await activate(page, variants + '-apply');
  await page.locator(variants).waitFor({state:'hidden'});
  const tour = await view();
  assert.deepEqual(tour.frame, road.frame);
  assert.deepEqual(tour.wheels, road.wheels);
  assert.ok(tour.fenders.front && tour.fenders.rear && tour.rack);
  assert.deepEqual(tour.front_end, road.front_end);
  assert.deepEqual(tour.seating, road.seating);
  assert.deepEqual(tour.drivetrain, road.drivetrain);
  await capture('touring-applied');

  const [download] = await Promise.all([page.waitForEvent('download'), activate(page, '#save')]);
  const file = await download.path();
  await page.locator('#file').setInputFiles(file);
  await latest('#status', 'project.opened');
  assert.deepEqual(await view(), tour);
  await capture('touring-reopened');

  await activate(page, '#panel-project > summary');
  await activate(page, '#project-use-variant-entry');
  await page.locator(variants).waitFor();
  await touring();
  for (const part of ['front_fender', 'rear_fender', 'rear_rack']) {
    const control = page.locator(variants + ' [name=' + part + ']');
    assert.ok(await control.isChecked() && await control.isDisabled());
  }
  await preview();
  assert.ok(await page.locator(variants + '-apply').isDisabled());
  await capture('touring-existing-kept');
  await page.keyboard.press('Escape');
  await page.locator('#project-use-variant-entry:focus').waitFor();

  await activate(page, '#open-project-archive');
  await page.locator('#project-archive-dialog').waitFor();
  await page.locator('#archive-list [data-l10n="archive.open"]').first().waitFor();
  await page.locator('#project-archive-dialog[aria-busy="false"]').waitFor();
  // Two applies from the same original (gravel, undo, touring) add one entry.
  const archivedAfter = (await page.locator('#archive-list > li small').allInnerTexts())
    .map(text => /[0-9a-f]{12}/.exec(text)[0]);
  assert.equal(archivedAfter.slice(1, 1 + Math.min(archivedBefore.length, archivedAfter.length - 1)).join(),
    archivedBefore.slice(0, archivedAfter.length - 1).join(), 'exactly one new archive entry');
  assert.ok(!archivedBefore.includes(archivedAfter[0]), 'the original is a new archive entry');
  await capture('archive-original');
  await activate(page, '#archive-list > li:first-child [data-l10n="archive.open"]');
  await latest('#status', 'archive.opened');
  assert.deepEqual(await view(), road);
  await capture('original-reopened');
  assert.deepEqual(errors, []);
  console.log(`Use variant ${label} passed${checkLocales ? ' (six languages)' : ''}`);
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
    for (const [width, height] of [[1366,768], [844,390], [390,844]]) {
      const page = await browser.newPage({viewport:{width,height}, deviceScaleFactor:width < 400 ? 5 : 2});
      await observe(page);
      await page.goto(url);
      await exercise(page, String(width), width === 1366);
      await page.close();
    }
  } finally { await browser.close(); }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
