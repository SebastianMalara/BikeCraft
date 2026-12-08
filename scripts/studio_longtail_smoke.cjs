#!/usr/bin/env node
// Browser proof for the Topologia studies: frame presets and studies kept apart, Tandem and Long John
// opening their real dialogs without changing the project, and a usable Longtail study (26/20 preset,
// wheels, deck and geometry edits with validated limits, core/WASM calculation, 2D drawing and
// dimensions, save and reopen). Desktop, 390 px and the 720 px reflow proxy. With --static the same
// page is the online bundle (BikeCraft online): all three studies must work there too, on WebAssembly.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const staticBundle = process.argv.includes('--static');
const origin = new URL(url).origin;

async function observe(page) {
  await page.addInitScript(() => {
    window.__studyQA = {sequence: 0, document: null};
    document.addEventListener('bikecraft:preview', ({detail}) => { window.__studyQA.sequence++; window.__studyQA.document = detail.document; });
  });
}
const read = page => page.evaluate(() => structuredClone(window.__studyQA));
async function closeAll(page) {
  for (;;) {
    const header = page.locator('.inspector-section[open].palette-front > summary');
    if (!await header.count()) return;
    await header.click();
    await page.waitForFunction(() => !document.querySelector('.inspector-section[open]') || document.querySelector('.inspector-section[open].palette-front'));
  }
}
async function openTopology(page) {
  await closeAll(page);
  await page.locator('#panel-topology > summary').click();
  if (!await page.locator('#frame-topology-advanced').evaluate(el => el.open)) await page.locator('#frame-topology-advanced > summary').press('Enter');
  await page.locator('#topology-studies').waitFor({state: 'visible'});
}
const metric = (page, key) => page.locator('#longtail-metric-' + key).innerText();
async function calculated(page, action) {
  const before = await page.locator('#longtail-plot').innerHTML();
  await action();
  await page.waitForFunction(() => !document.querySelector('#longtail-calculate').disabled);
  return before;
}
async function noOverflow(page, label) {
  const result = await page.evaluate(() => ({page: document.documentElement.scrollWidth > innerWidth,
    dialog: (() => { const d = document.querySelector('dialog[open]'); return d ? d.scrollWidth > d.clientWidth + 1 : false; })()}));
  assert.deepEqual(result, {page: false, dialog: false}, label + ': no horizontal overflow');
}

async function exercise(page, label, files) {
  await observe(page);
  const errors = [], external = [];
  page.on('pageerror', e => { errors.push(e.message); console.error('PAGEERROR', e.message); });
  page.on('request', request => { if (!request.url().startsWith(origin)) external.push(request.url()); });
  await page.goto(url);
  await page.waitForFunction(() => !document.querySelector('#new').disabled);
  const start = await read(page);

  // Topologia is first in the dock; frame presets and studies are separate groups.
  assert.equal(await page.locator('#inspector-launchers > .launcher-group > .launcher-slot').first().locator(':scope > details').getAttribute('id'), 'panel-topology');
  await openTopology(page);
  const order = await page.evaluate(() => {
    const presets = document.querySelector('#topology-presets'), studies = document.querySelector('#topology-studies');
    return {separate: !presets.contains(studies) && !studies.contains(presets),
      presetsFirst: Boolean(presets.compareDocumentPosition(studies) & Node.DOCUMENT_POSITION_FOLLOWING),
      presetButtons: presets.querySelectorAll('[data-topology-preset]').length,
      studyButtons: [...studies.querySelectorAll('button')].map(button => button.id)};
  });
  assert.deepEqual(order, {separate: true, presetsFirst: true, presetButtons: 4,
    studyButtons: ['topology-study-tandem', 'topology-study-longjohn', 'topology-study-longtail', 'open-power-unit']});
  assert.match(await page.locator('#topology-studies').innerText(), /Non sono preset/);

  // Tandem and Long John: real dialogs in every edition; the "not in this edition" note stays hidden.
  for (const [button, dialog] of [['#topology-study-tandem', '#tandem-dialog'], ['#topology-study-longjohn', '#bakfiets-dialog']]) {
    const note = page.locator(button + '-local');
    assert.equal(await note.isVisible(), false);
    await page.waitForFunction(selector => !document.querySelector(selector).disabled, button);
    await page.locator(button).click();
    await page.locator(dialog).waitFor({state: 'visible'});
    await page.waitForTimeout(300);
    await page.keyboard.press('Escape');
    await page.locator(dialog).waitFor({state: 'hidden'});
    await page.waitForFunction(selector => document.activeElement === document.querySelector(selector), button);
  }
  assert.deepEqual((await read(page)).sequence, start.sequence, 'opening studies does not change the project');

  // Longtail: opens on the 26/20 preset and calculates with the core.
  await page.locator('#topology-study-longtail').press('Enter');
  await page.locator('#longtail-dialog').waitFor({state: 'visible'});
  await page.locator('#longtail-result').waitFor({state: 'visible'});
  assert.equal(await page.locator('#longtail-field-front_bsd').inputValue(), '559');
  assert.equal(await page.locator('#longtail-field-rear_bsd').inputValue(), '406');
  assert.equal(await metric(page, 'wheelbase'), '1390,5 mm');
  assert.equal(await metric(page, 'deckTop'), '550 mm');
  assert.match(await metric(page, 'clearance'), /19 mm · libera/);
  assert.equal(await page.locator('#longtail-plot [data-name="deck"]').count(), 1);
  assert.equal(await page.locator('#longtail-plot [data-name="rear_wheel"]').count(), 1);
  assert.match(await page.locator('#longtail-plot').innerHTML(), /interasse 1390,5/);
  assert.match(await page.locator('#longtail-scope').innerText(), /Nessun CAD, nessuna verifica strutturale/);
  await page.screenshot({path: path.join(artifacts, `longtail-${label}.png`)});
  await noOverflow(page, label);
  await page.locator('#longtail-plot').screenshot({path: path.join(artifacts, `longtail-plot-${label}.png`)});

  // Wheels and deck edits recalculate; values stay within the validated limits.
  await page.locator('#longtail-dialog details:has(#longtail-wheels) > summary').press('Enter');
  await page.locator('#longtail-field-rear_bsd').selectOption('451');
  await page.locator('#longtail-field-deck_top_from_axle_mm').fill('320');
  await calculated(page, () => page.locator('#longtail-calculate').click());
  assert.notEqual(await metric(page, 'deckTop'), '550 mm');
  assert.match(await page.locator('#longtail-wheels-summary').innerText(), /451 mm dietro/);
  // Geometry of the study frame (advanced detail): a longer chainstay lengthens the wheelbase.
  await page.locator('#longtail-dialog details:has(#longtail-geometry) > summary').click();
  const wheelbase = await metric(page, 'wheelbase');
  await page.locator('#longtail-field-chainstay').fill('680');
  await calculated(page, () => page.locator('#longtail-calculate').click());
  assert.notEqual(await metric(page, 'wheelbase'), wheelbase);
  // Out-of-range value: refused, focus on the field, the drawing keeps the last valid result.
  const valid = await page.locator('#longtail-plot').innerHTML();
  await page.locator('#longtail-field-deck_length_mm').fill('100');
  await page.locator('#longtail-calculate').click();
  assert.equal(await page.locator('#longtail-field-deck_length_mm').evaluate(e => e === document.activeElement || !e.validity.valid), true);
  await page.locator('#longtail-field-deck_length_mm').fill('800');
  // A deck starting ahead of the bottom bracket is a long john: explicit error from the core.
  await page.locator('#longtail-field-deck_front_from_axle_mm').fill('900');
  await page.locator('#longtail-field-deck_length_mm').fill('1500');
  await page.locator('#longtail-calculate').click();
  await page.locator('#longtail-error').waitFor({state: 'visible'});
  assert.match(await page.locator('#longtail-error').innerText(), /long john/i);
  assert.equal(await page.locator('#longtail-plot').innerHTML(), valid, 'last valid drawing kept');
  assert.match(await page.locator('#longtail-freshness').innerText(), /ultimo risultato valido/);
  // Deck into the tyre: interference reported with text, not only colour.
  await page.locator('#longtail-field-deck_front_from_axle_mm').fill('515');
  await page.locator('#longtail-field-deck_length_mm').fill('800');
  await page.locator('#longtail-field-deck_top_from_axle_mm').fill('150');
  await calculated(page, () => page.locator('#longtail-calculate').click());
  assert.match(await metric(page, 'clearance'), /interferenza/);
  assert.equal(await page.locator('#longtail-conflict').isVisible(), true);
  await page.locator('#longtail-field-deck_top_from_axle_mm').fill('320');
  await calculated(page, () => page.locator('#longtail-calculate').click());

  // Save the study, reopen it from the file: same frame, deck and result.
  await page.locator('#longtail-dialog details:has(#longtail-file) > summary').click();
  const [svgDownload] = await Promise.all([page.waitForEvent('download'), page.locator('#longtail-export-svg').press('Enter')]);
  const svgFile = path.join(files, `longtail-${label}.svg`);
  await svgDownload.saveAs(svgFile);
  assert.match(await fs.readFile(svgFile, 'utf8'), /data-name="deck"/);
  const saved = await metric(page, 'wheelbase');
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#longtail-save').click()]);
  const file = path.join(files, `longtail-${label}.json`);
  await download.saveAs(file);
  const study = JSON.parse(await fs.readFile(file, 'utf8'));
  assert.equal(study.longtail_study_version, 1);
  assert.equal(study.document.geometry.rear_bsd, 451);
  assert.equal(study.document.geometry.chainstay, 680);
  assert.equal(study.configuration.deck_top_from_axle_mm, 320);
  await page.locator('#longtail-use-preset').click();
  await page.waitForFunction(() => document.querySelector('#longtail-metric-wheelbase').textContent === '1390,5 mm');
  await page.locator('#longtail-file').setInputFiles(file);
  await page.locator('#longtail-status').filter({hasText: 'riaperto'}).waitFor();
  assert.equal(await metric(page, 'wheelbase'), saved);
  assert.equal(await page.locator('#longtail-field-rear_bsd').inputValue(), '451');
  // A file that is not a longtail study is refused with a message.
  const bad = path.join(files, 'not-longtail.json');
  await fs.writeFile(bad, JSON.stringify({tandem_study_version: 1}));
  await page.locator('#longtail-file').setInputFiles(bad);
  await page.locator('#longtail-error').filter({hasText: 'File non valido'}).waitFor();
  assert.equal(await metric(page, 'wheelbase'), saved, 'invalid file keeps the study');

  // Starting from the open frame copies it; the project itself never changes.
  await page.locator('#longtail-use-project').click();
  await page.locator('#longtail-source').filter({hasText: 'copia di'}).waitFor();
  await page.locator('#longtail-close').click();
  await page.locator('#longtail-dialog').waitFor({state: 'hidden'});
  assert.equal(await page.locator('#topology-study-longtail').evaluate(e => e === document.activeElement), true, 'focus back to Topologia');
  const end = await read(page);
  assert.equal(end.sequence, start.sequence, 'no project transaction or preview from any study');
  assert.deepEqual(errors, []);
  assert.deepEqual(external, [], 'no external request');
}

module.exports = {exercise};
if (require.main === module) (async () => {
  await fs.mkdir(artifacts, {recursive: true});
  const files = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-longtail-'));
  if (process.argv.includes('--zoom')) {
    const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-longtail-zoom-'));
    const context = await chromium.launchPersistentContext(profile, {locale: 'it-IT',
      channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport: null, headless: false,
      args: ['--window-size=1440,1000'], acceptDownloads: true});
    try {
      const page = context.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === 'function');
      const normal = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await exercise(page, (staticBundle ? 'static-' : '') + 'zoom200', files);
      const zoom = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      assert.deepEqual(zoom, [Math.floor(normal[0] / 2), normal[1] * 2]);
      console.log(`PASS longtail ${staticBundle ? 'static ' : ''}Chrome real zoom 200% ${normal} -> ${zoom}`);
    } finally { await context.close(); await fs.rm(profile, {recursive: true, force: true}); await fs.rm(files, {recursive: true, force: true}); }
    return;
  }
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 844, 390], ['reflow', 720, 500]]) {
      const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}, hasTouch: label === 'mobile', acceptDownloads: true});
      try { await exercise(page, (staticBundle ? 'static-' : '') + label, files); console.log(`PASS longtail ${staticBundle ? 'static ' : ''}${label}`); }
      finally { await page.close(); }
    }
  } finally { await browser.close(); await fs.rm(files, {recursive: true, force: true}); }
})().catch(e => { console.error(e); process.exitCode = 1; });
