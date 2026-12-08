#!/usr/bin/env node
/*
 * Project safety in Studio (#138, #142), on either edition:
 *
 *   - a saved project keeps a safety copy in the browser; when the browser
 *     cancelled the download, the copy comes back after an older project and
 *     once after a restart, but not after a normal save and reopen;
 *   - a download the browser cannot start, or a browser without storage for
 *     the copy, keeps the changes unsaved with Download again and Copy JSON;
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
const viewports = [{width:1366, height:768}, {width:844, height:390}, {width:390, height:844}];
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
  // A dialog fails the run unless the step announced it (page.expectDialog).
  page.on('dialog', dialog => {
    if (page.expectDialog) {
      page.expectDialog = false;
      return dialog.accept();
    }
    errors.push('unexpected dialog: ' + dialog.message());
    return dialog.dismiss();
  });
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

const offered = page => visible(page, '#recovery-restore');

// A browser that cancels the download reports nothing: the project counts as
// saved, and the safety copy brings the design back after an older project
// and once after a restart.
async function cancelledDownload(browser) {
  const page = await newPage(browser, {downloads:false});
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, 3);
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    await shot(page, '138-01-dirty');
    await page.locator('#save').click();
    await page.waitForFunction(() => document.querySelector('#project-state').hidden);
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.saved');
    assert.equal(await visible(page, '#project-recovery'), false, 'a normal save shows no warning');
    const copy = await stored(page);
    assert.deepEqual(copy.document, edited, 'the safety copy is the saved revision');
    assert.equal(copy.reopened, false);
    await noHorizontalScroll(page);
    await shot(page, '138-02-saved');

    // An older project: the copy is newer, so Studio offers it.
    await openFile(page, OTHER);
    assert.notDeepEqual(await current(page), edited);
    assert.equal(await offered(page), true);
    assert.match(await page.locator('#project-recovery-text').innerText(), /copia di sicurezza di «.+».*più recente del progetto aperto/);
    await noHorizontalScroll(page);
    await shot(page, '138-03-copy-offered');
    await page.locator('#recovery-restore').press('Enter');
    await page.waitForFunction(() => document.querySelector('#status').getAttribute('data-l10n') === 'recovery.restored');
    await ready(page);
    assert.deepEqual(await current(page), edited, 'the restored design equals the saved revision');
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.equal(await visible(page, '#project-recovery'), false);
    assert.deepEqual((await stored(page)).document, edited, 'the copy stays until the next save');
    await shot(page, '138-04-restored');

    // A restart (as after a crash) offers the copy once.
    await page.reload();
    await ready(page);
    assert.equal(await offered(page), true, 'offered at the first start');
    await shot(page, '138-05-offered-at-start');
    await page.reload();
    await ready(page);
    assert.equal(await offered(page), false, 'not at every start');
    assert.deepEqual(page.errors, []);
  } finally {
    await page.context().close();
  }
}

// A normal save and reopen, a new project, and a later start offer nothing.
async function quietRoundTrip(browser) {
  const page = await newPage(browser);
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, -2);
    const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
    assert.equal(file.suggestedFilename(), 'bikecraft.json');
    const saved = JSON.parse(await fs.readFile(await file.path(), 'utf8'));
    assert.deepEqual(saved, edited, 'the download carries the design');
    assert.equal((await state(page)).visible, false);
    await openFile(page, {name:'bikecraft.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(saved))});
    assert.deepEqual(await current(page), edited, 'the round trip preserves the design');
    assert.equal(await visible(page, '#project-recovery'), false, 'no offer after reopening the saved revision');
    assert.equal((await stored(page)).reopened, true);
    await shot(page, '138-06-round-trip');
    await openFile(page, OTHER);
    assert.equal(await offered(page), false, 'a reopened copy is not offered after another project');
    await page.reload();
    await ready(page);
    assert.equal(await offered(page), false, 'nor at the next start');
    await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
    await page.locator('#new').click();
    await page.locator('#create-project').click();
    await page.waitForFunction(() => document.querySelector('#status').getAttribute('data-l10n') === 'project.created');
    await ready(page);
    assert.equal(await offered(page), false, 'a new project does not bring up the copy');
    const again = await editReach(page, 1);
    assert.equal(await visible(page, '#project-recovery'), false, 'editing never shows a warning');
    assert.notDeepEqual(again, edited);
    assert.deepEqual(page.errors, []);
  } finally {
    await page.context().close();
  }
}

// A download the browser cannot start, and a browser without local storage:
// the changes stay unsaved with Download again and Copy JSON.
async function visibleFailures(browser) {
  const page = await newPage(browser);
  try {
    await page.goto(studioUrl.href);
    await ready(page);
    const edited = await editReach(page, 2);
    await page.evaluate(() => {
      window.__createObjectURL = URL.createObjectURL;
      URL.createObjectURL = () => { throw new DOMException('Blocked by the test', 'SecurityError'); };
    });
    await page.locator('#save').click();
    await page.locator('#save-retry:not([hidden])').waitFor();
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.saveFailed');
    assert.equal(await page.locator('#status').evaluate(node => node.classList.contains('error')), true);
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.equal(await visible(page, '#save-copy'), true);
    assert.equal(await stored(page), null, 'no copy for a download that never started');
    await noHorizontalScroll(page);
    await shot(page, '138-07-download-failed');
    await page.evaluate(() => { URL.createObjectURL = window.__createObjectURL; });
    await Promise.all([page.waitForEvent('download'), page.locator('#save-retry').press('Enter')]);
    assert.equal((await state(page)).visible, false, 'the retry saves');
    assert.equal(await visible(page, '#project-recovery'), false);
    assert.deepEqual((await stored(page)).document, edited);

    // No room for the safety copy: the download starts, the changes stay unsaved.
    const next = await editReach(page, 1);
    await page.evaluate(() => {
      const setItem = Storage.prototype.setItem;
      Storage.prototype.setItem = function (key, value) {
        if (key.startsWith('bikecraft:studio-recovery')) throw new DOMException('Full', 'QuotaExceededError');
        return setItem.call(this, key, value);
      };
    });
    const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
    await page.locator('#save-retry:not([hidden])').waitFor();
    assert.equal(await page.locator('#status').getAttribute('data-l10n'), 'project.savedWithoutCopy');
    assert.deepEqual(await state(page), {visible:true, message:'shell.unsaved', text:'Modifiche da salvare'});
    assert.match(await page.locator('#project-recovery-text').innerText(), /Riaprire il file scaricato/);
    await noHorizontalScroll(page);
    await shot(page, '138-08-no-storage');
    const saved = JSON.parse(await fs.readFile(await file.path(), 'utf8'));
    assert.deepEqual(saved, next);
    // The changes are unsaved, so opening the file asks first.
    page.expectDialog = true;
    await openFile(page, {name:'bikecraft.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(saved))});
    assert.deepEqual(await current(page), next);
    assert.equal((await state(page)).visible, false, 'reopening the file saves the project');
    assert.equal(await visible(page, '#project-recovery'), false);
    await shot(page, '138-09-reopened');
    assert.equal(page.expectDialog, false, 'the replace prompt appeared');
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
    assert.equal(await visible(page, '#project-recovery'), false, 'the reopened design is not offered again');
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
      await cancelledDownload(browser);
      await quietRoundTrip(browser);
      await visibleFailures(browser);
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
