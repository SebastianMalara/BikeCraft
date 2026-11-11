#!/usr/bin/env node
/* Sleeve presets keep placement and require an existing sleeve. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const builtin = JSON.stringify(['generic-seat-sleeve', 1]);

function configuredProject() {
  const code = "import json; from bikecraft import native_runtime as n; " +
    "d=n.run('project.new',{'preset':'road'})['document']; " +
    "print(json.dumps(n.run('project.geometry',{'document':d,'changes':" +
    "{'seat_sleeve_lower':{'length_mm':60,'wall_mm':1.5,'setback_mm':250," +
    "'radial_gap_mm':.2}}})['document']))";
  return JSON.parse(execFileSync(python, ['-c', code], {encoding:'utf8'}));
}

async function loadProject(page, project) {
  const count = await page.evaluate(() => window.__sCount);
  await page.locator('#file').setInputFiles({
    name:'sleeve.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(project)),
  });
  await page.waitForFunction(previous => window.__sCount > previous, count);
  await page.locator('#save:enabled').waitFor();
  return page.evaluate(() => window.__sPreview.document);
}

async function openLibrary(page) {
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('seat_sleeve');
  assert.equal(await dialog.locator('#library-slot option[value="seat_sleeve"]').textContent(), 'Manicotto superiore');
  await dialog.locator('#library-slot').selectOption('seat_sleeve_lower');
  await dialog.locator('#library-preset').selectOption(builtin);
  return dialog;
}

async function checkMissingSleeve(page) {
  const original = await page.evaluate(() => window.__sPreview.document);
  const dialog = await openLibrary(page);
  await dialog.getByRole('button', {name:'Verifica applicazione'}).press('Enter');
  await dialog.locator('#library-error').filter({hasText:'Configura il manicotto selezionato'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__sPreview.document), original);
  assert.equal(await dialog.getByRole('button', {name:'Applica al progetto'}).isVisible(), false);
  await dialog.locator('#close-component-library').press('Enter');
}

async function checkIncompatibleAndApply(page, before) {
  const dialog = await openLibrary(page);
  const registry = JSON.parse(fs.readFileSync(path.join(__dirname, '../src/bikecraft/data/component_library.json')));
  const tooLong = structuredClone(registry.presets.find(preset => preset.id === 'generic-seat-sleeve'));
  tooLong.id = 'test-long-sleeve';
  tooLong.name = 'Manicotto lungo';
  tooLong.parameters.length_mm = 300;
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({
    name:'sleeve-presets.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1, presets:[tooLong]})),
  });
  await dialog.locator('#library-preset').selectOption(JSON.stringify([tooLong.id, 1]));
  await dialog.getByRole('button', {name:'Verifica applicazione'}).press('Enter');
  await dialog.locator('#library-error').filter({hasText:'Riduci lunghezza o distanza'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__sPreview.document), before);

  await dialog.locator('#library-preset').selectOption(builtin);
  await dialog.getByRole('button', {name:'Verifica applicazione'}).press('Enter');
  const apply = dialog.getByRole('button', {name:'Applica al progetto'});
  await apply.waitFor();
  await dialog.getByText(/Manicotto generico/).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__sPreview.document), before);
  assert.ok(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth));
  const count = await page.evaluate(() => window.__sCount);
  await apply.press('Enter');
  await page.waitForFunction(previous => window.__sCount > previous, count);
  await page.locator('#save:enabled').waitFor();
  const after = await page.evaluate(() => window.__sPreview.document);
  assert.deepEqual(after.frame.geometry.seat_sleeve_lower,
    {length_mm:50, wall_mm:1, setback_mm:250, radial_gap_mm:.2});
  assert.equal(after.component_presets.seat_sleeve_lower.id, 'generic-seat-sleeve');
  return after;
}

async function main() {
  const zoom = process.env.BIKECRAFT_SLEEVE_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-sleeve-')) : null;
  const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', 
    channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport:null, args:['--window-size=1440,1000'],
  }) : await browser.newContext({locale: 'it-IT', viewport:{width:process.env.BIKECRAFT_SLEEVE_MOBILE === '1' ? 390 : 1100, height:844}});
  try {
    const page = zoom ? context.pages()[0] : await context.newPage();
    if (zoom) {
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
      await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
    }
    await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
      window.__sPreview = event.detail;
      window.__sCount = (window.__sCount || 0) + 1;
    }));
    await page.goto(base);
    await page.waitForFunction(() => window.__sPreview && !document.querySelector('#save').disabled);
    if (zoom) assert.deepEqual(await page.evaluate(() => [innerWidth, devicePixelRatio]), [720, 2]);
    await checkMissingSleeve(page);
    const before = await loadProject(page, configuredProject());
    const after = await checkIncompatibleAndApply(page, before);
    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
    assert.deepEqual(await loadProject(page, JSON.parse(fs.readFileSync(await download.path(), 'utf8'))), after);
    console.log('Seat sleeve preset browser witness passed.');
  } finally {
    await context.close();
    if (browser) await browser.close();
    if (profile) fs.rmSync(profile, {recursive:true, force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
