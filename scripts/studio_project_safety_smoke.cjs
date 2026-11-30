#!/usr/bin/env node
/*
 * Project safety in Studio (#138, #142), on either edition:
 *
 *   - a download the browser refuses or cancels leaves "Download not
 *     confirmed", keeps a browser copy and restores it after another project;
 *   - a download the browser cannot start keeps the changes unsaved; a retry,
 *     the downloaded file reopened and "I have the file" end the pending state;
 *   - a lazily loaded import module or engine that fails to load keeps the
 *     design, shows the browser's reason, retries with the same file (Online)
 *     and "Keep the project and reload" reopens the edited design;
 *   - a local engine that cannot restart offers the same reload (both editions).
 *
 * Usage (Playwright in NODE_PATH):
 *   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8930/ node scripts/studio_project_safety_smoke.cjs
 *   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8931/ BIKECRAFT_EDITION=online node scripts/studio_project_safety_smoke.cjs
 * BIKECRAFT_SMOKE_ARTIFACTS names the screenshot folder.
 */
'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const root = path.resolve(__dirname, '..');
const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/');
const online = process.env.BIKECRAFT_EDITION === 'online';
const edition = online ? 'online' : 'selfhost';
const artifacts = process.env.BIKECRAFT_SMOKE_ARTIFACTS || path.join(root, 'build', 'project-safety');
const viewports = [{width:1366, height:768}, {width:390, height:844}];
const BCAD = path.join(root, 'tests', 'fixtures', 'core_contract', 'v1', 'bcad_geometry.bcad');
const OTHER = path.join(root, 'tests', 'fixtures', 'core_contract', 'v1', 'gravel.json');
const RECOVERY_KEY = 'bikecraft:studio-recovery:v1';

let size;
async function shot(page, name) {
  await page.screenshot({path:path.join(artifacts, `${edition}-${size.width}-${name}.png`)});
}

async function newPage(browser, options = {}) {
  const context = await browser.newContext({viewport:size, locale:'it-IT', acceptDownloads:options.downloads !== false});
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('dialog', dialog => { errors.push('unexpected dialog: ' + dialog.message()); dialog.dismiss(); });
  await page.addInitScript(() => {
    document.addEventListener('bikecraft:preview', ({detail}) => { window.__preview = detail; });
  });
  page.errors = errors;
  return page;
}

const ready = page => page.waitForFunction(() => !document.querySelector('#save').disabled, null, {timeout:90_000});
const current = page => page.evaluate(() => window.__preview.document);
const stored = page => page.evaluate(key => JSON.parse(localStorage.getItem(key)), RECOVERY_KEY);
const state = page => page.locator('#project-state').evaluate(node => ({
  visible:!node.hidden, message:node.getAttribute('data-l10n'), text:node.textContent.trim(),
}));
const visible = (page, selector) => page.locator(selector).evaluate(node => !node.hidden && node.getClientRects().length > 0);

async function noHorizontalScroll(page) {
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), true, 'no horizontal page scroll');
}

async function editReach(page, delta) {
  if (await page.locator('#field-reach').isHidden()) {
    await page.evaluate(() => document.querySelector('#panel-geometry > summary')?.click());
  }
  const reach = page.locator('#field-reach');
  const before = await page.evaluate(() => window.__preview);
  const value = Number(await reach.inputValue()) + delta;
  await reach.fill(String(value));
  await page.waitForFunction(previous => window.__preview !== previous && !document.querySelector('#save').disabled,
    before, {timeout:60_000});
  await page.keyboard.press('Escape');
  return current(page);
}

async function openFile(page, file) {
  const before = await page.evaluate(() => window.__preview);
  await page.locator('#file').setInputFiles(file);
  await page.waitForFunction(previous => window.__preview !== previous && !document.querySelector('#save').disabled,
    before, {timeout:60_000});
}

// A browser that refuses or cancels the download: Studio cannot know, so it
// keeps a browser copy and restores it after another project replaced it.
async function refusedDownload(browser) {
  const page = await newPage(browser, {downloads:false});
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, 3);
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    await shot(page, '138-01-dirty');
    await page.locator('#save').click();
    await page.locator('#project-recovery:not([hidden])').waitFor();
    const pending = await state(page);
    assert.equal(pending.visible, true, 'the indicator stays visible after the download request');
    assert.equal(pending.message, 'shell.downloadUnconfirmed');
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.saved');
    for (const id of ['#save-confirm', '#save-retry', '#save-copy']) assert.equal(await visible(page, id), true, id);
    assert.equal(await visible(page, '#recovery-restore'), false);
    assert.deepEqual((await stored(page)).document, edited, 'the browser copy is the downloaded revision');
    await noHorizontalScroll(page);
    await shot(page, '138-02-download-unconfirmed');

    // Another project replaces it without a prompt: the copy keeps the design.
    await openFile(page, OTHER);
    assert.notDeepEqual(await current(page), edited);
    assert.equal(await visible(page, '#recovery-restore'), true);
    assert.match(await page.locator('#project-recovery-text').innerText(), /copia non confermata/);
    await shot(page, '138-03-copy-offered');
    await page.locator('#recovery-restore').press('Enter');
    await page.waitForFunction(key => !localStorage.getItem(key), RECOVERY_KEY);
    await ready(page);
    assert.deepEqual(await current(page), edited, 'the restored design equals the unconfirmed download');
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.equal(await visible(page, '#project-recovery'), false);
    await shot(page, '138-04-restored');
    assert.deepEqual(page.errors, []);
  } finally {
    await page.context().close();
  }
}

// A download the browser cannot start, then a retry that works, the file
// reopened, and the explicit confirmation.
async function failedThenConfirmed(browser) {
  const page = await newPage(browser);
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, -2);
    await page.evaluate(() => {
      window.__createObjectURL = URL.createObjectURL;
      URL.createObjectURL = () => { throw new DOMException('Blocked by the test', 'SecurityError'); };
    });
    await page.locator('#save').click();
    await page.locator('#save-retry:not([hidden])').waitFor();
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.saveFailed');
    assert.equal(await page.locator('#status').evaluate(node => node.classList.contains('error')), true);
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.equal(await visible(page, '#save-confirm'), false, 'nothing to confirm when no download started');
    assert.equal(await stored(page), null, 'no copy claims a download that never started');
    await noHorizontalScroll(page);
    await shot(page, '138-05-download-failed');

    await page.evaluate(() => { URL.createObjectURL = window.__createObjectURL; });
    const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save-retry').press('Enter')]);
    assert.equal(file.suggestedFilename(), 'bikecraft.json');
    const saved = JSON.parse(await fs.readFile(await file.path(), 'utf8'));
    assert.deepEqual(saved, edited, 'the retried download carries the design');
    assert.equal((await state(page)).message, 'shell.downloadUnconfirmed');
    await shot(page, '138-06-retried');

    // Reopening the downloaded file proves the round trip and ends the copy.
    await openFile(page, {name:'bikecraft.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(saved))});
    assert.deepEqual(await current(page), edited, 'the round trip preserves the design');
    assert.equal((await state(page)).visible, false);
    assert.equal(await stored(page), null);
    assert.equal(await visible(page, '#project-recovery'), false);
    await shot(page, '138-07-round-trip');

    // The explicit confirmation.
    const again = await editReach(page, 1);
    await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
    assert.deepEqual((await stored(page)).document, again);
    await page.locator('#save-confirm').press('Enter');
    assert.equal((await state(page)).visible, false);
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.saveConfirmed');
    assert.equal(await stored(page), null);
    assert.equal(await page.evaluate(() => document.activeElement.id), 'save');
    await shot(page, '138-08-confirmed');
    assert.deepEqual(page.errors, []);
  } finally {
    await page.context().close();
  }
}

// A local engine that cannot start again offers to keep the design and reload.
async function engineRestartFailure(browser) {
  const page = await newPage(browser);
  await page.addInitScript(() => {
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(...args) { super(...args); window.__worker = this; }
    };
  });
  const wasm = '**/wasm/bikecraft_wasm_bg.wasm*';
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, 4);
    await page.route(wasm, route => route.fulfill({status:404, body:'Injected stale deploy'}));
    await page.evaluate(() => {
      window.__worker.terminate();
      window.__worker.dispatchEvent(new ErrorEvent('error', {cancelable:true}));
    });
    await page.locator('#retry-core:not([hidden])').waitFor();
    await page.locator('#retry-core').click();
    await page.waitForFunction(() => !document.querySelector('#retry-core').disabled
      && document.querySelector('#status').classList.contains('error'), null, {timeout:60_000});
    assert.equal(await visible(page, '#keep-reload'), true, 'the reload that keeps work sits beside Retry');
    assert.deepEqual(await current(page), edited, 'the design stays while the engine is missing');
    await noHorizontalScroll(page);
    await shot(page, '142-05-engine-missing');
    await page.unroute(wasm);
    await Promise.all([page.waitForEvent('load'), page.locator('#keep-reload').press('Enter')]);
    await ready(page);
    await page.waitForFunction(() => document.querySelector('#status').getAttribute('data-l10n') === 'recovery.reloaded');
    assert.deepEqual(await current(page), edited, 'the reload reopens the edited design');
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.equal(await stored(page), null, 'the copy is consumed once the design is open again');
    await shot(page, '142-06-engine-reloaded');
    assert.deepEqual(page.errors.filter(message => !/dialog/.test(message)), []);
  } finally {
    await page.context().close();
  }
}

// Online loads its import port and the main-thread engine on first use.
async function lazyImportFailure(browser) {
  const page = await newPage(browser);
  const blocked = new Set();
  await page.route(/\/(host-imports\.js|wasm\/bikecraft_wasm\.js)(\?|$)/, route => {
    const name = new URL(route.request().url()).pathname.endsWith('host-imports.js') ? 'module' : 'engine';
    return blocked.has(name) ? route.abort('internetdisconnected') : route.continue();
  });
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, 5);
    blocked.add('module');
    await page.locator('#open-csv').click();
    await page.locator('#import-format').selectOption('bcad');
    await page.locator('#csv-file').setInputFiles(BCAD);
    await page.locator('#preview-csv').click();
    await page.locator('#csv-recovery:not([hidden])').waitFor({timeout:30_000});
    assert.equal(await page.locator('#csv-error').getAttribute('data-l10n'), 'lazy.unavailable');
    assert.match(await page.locator('#csv-recovery-reason').innerText(), /^Motivo indicato dal browser: .+/);
    assert.deepEqual(await current(page), edited, 'the failed import leaves the design');
    assert.equal((await state(page)).message, 'shell.unsaved');
    await noHorizontalScroll(page);
    await shot(page, '142-01-module-unavailable');

    // In place: the same selected file, a module that loads this time.
    blocked.delete('module');
    await page.locator('#csv-retry').press('Enter');
    await page.locator('#csv-review:not([hidden])').waitFor({timeout:60_000});
    assert.equal(await visible(page, '#csv-recovery'), false);
    assert.deepEqual(await current(page), edited, 'the import preview does not replace the design');
    await shot(page, '142-02-retried-in-place');
    await page.locator('#cancel-csv').click();

    // A stale engine chunk: a fresh page, so the main-thread engine is not loaded yet.
    await page.reload();
    await ready(page);
    const second = await editReach(page, 6);
    blocked.add('engine');
    await page.locator('#open-csv').click();
    await page.locator('#import-format').selectOption('bcad');
    await page.locator('#csv-file').setInputFiles(BCAD);
    await page.locator('#preview-csv').click();
    await page.locator('#csv-recovery:not([hidden])').waitFor({timeout:30_000});
    assert.equal(await page.locator('#csv-error').getAttribute('data-l10n'), 'lazy.unavailable');
    await shot(page, '142-03-engine-unavailable');
    blocked.delete('engine');
    await Promise.all([page.waitForEvent('load'), page.locator('#csv-keep-reload').press('Enter')]);
    await ready(page);
    await page.waitForFunction(() => document.querySelector('#status').getAttribute('data-l10n') === 'recovery.reloaded');
    assert.deepEqual(await current(page), second, 'the reload reopens the edited design');
    assert.equal((await state(page)).message, 'shell.unsaved');
    await shot(page, '142-04-reloaded');
    assert.deepEqual(page.errors, []);
  } finally {
    await page.context().close();
  }
}

(async () => {
  await fs.mkdir(artifacts, {recursive:true});
  const browser = await chromium.launch();
  try {
    for (const viewport of viewports) {
      size = viewport;
      await refusedDownload(browser);
      await failedThenConfirmed(browser);
      if (online) await lazyImportFailure(browser);
      await engineRestartFailure(browser);
      console.log(`project safety ${edition} ${size.width}×${size.height}: ok`);
    }
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exit(1);
});
