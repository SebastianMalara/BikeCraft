#!/usr/bin/env node
/*
 * Workshop exports carry the chosen dimensions and nothing of the editor
 * (#139), and the construction CSV states each coordinate reference (#140).
 * Runs on either edition at 1366 × 768 and 390 × 844:
 *
 *   - Export drawing lists the readings that go into the file; the SVG holds
 *     them with units and scale, no button roles, tab stops, handles or
 *     selection, and keeps the named groups; unticked, they stay out;
 *   - the DXF gains the chosen readings as labels;
 *   - the scaled sheet, its SVG and its PDF text carry WB, Stack, Reach, HA
 *     and SA in sheet units, without the duplicate BB reading;
 *   - the construction CSV appends `<id>_reference` columns.
 *
 * Usage (Playwright in NODE_PATH, pdftotext optional on PATH):
 *   BIKECRAFT_STUDIO_URL=http://127.0.0.1:8930/ node scripts/studio_workshop_export_smoke.cjs
 * BIKECRAFT_EDITION=online labels the screenshots of the static bundle.
 */
'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');

const root = path.resolve(__dirname, '..');
const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/');
const edition = process.env.BIKECRAFT_EDITION === 'online' ? 'online' : 'selfhost';
const artifacts = process.env.BIKECRAFT_SMOKE_ARTIFACTS || path.join(root, 'build', 'workshop-export');
const viewports = [{width:1366, height:768}, {width:844, height:390}, {width:390, height:844}];
const REQUIRED = ['WB', 'Stack', 'Reach', 'HA', 'SA'];

function pdfText(file) {
  for (const tool of ['pdftotext', '/opt/homebrew/bin/pdftotext', '/usr/bin/pdftotext']) {
    try { return execFileSync(tool, ['-layout', file, '-'], {encoding:'utf8'}); } catch {}
  }
  return null;
}

// A standalone parse: the file as another program opens it, without Studio.
async function inspectSvg(page, xml) {
  return page.evaluate(source => {
    const svg = new DOMParser().parseFromString(source, 'image/svg+xml');
    const all = selector => [...svg.querySelectorAll(selector)];
    return {
      parsed:!svg.querySelector('parsererror'),
      buttons:all('[role="button"]').length,
      tabStops:all('[tabindex]').length,
      handles:all('[data-drag], [data-handle-leader]').length,
      selection:all('[class*="selected"]').length,
      scripts:all('script').length,
      title:svg.querySelector('svg > title')?.textContent ?? '',
      description:svg.querySelector('svg > desc')?.textContent ?? '',
      named:all('[data-tube][aria-label], [data-view-part][aria-label]').map(node => node.getAttribute('aria-label')),
      readings:all('[data-standard-dimension]').map(node => ({
        id:node.getAttribute('data-standard-dimension'), label:node.getAttribute('aria-label'),
        text:node.querySelector('text')?.textContent, fill:node.querySelector('text')?.getAttribute('fill'),
      })),
      legacyDrop:all('text').some(node => /^BB \d/.test(node.textContent)),
      viewBox:svg.documentElement.getAttribute('viewBox'),
    };
  }, xml);
}

const labelEntities = dxf => {
  const lines = dxf.split(/\r?\n/).map(line => line.trim());
  return lines.filter((line, i) => line === '8' && lines[i + 1] === 'LABELS').length;
};

async function download(page, trigger) {
  const [file] = await Promise.all([page.waitForEvent('download'), trigger()]);
  return {name:file.suggestedFilename(), path:await file.path()};
}

async function run(browser, size) {
  const context = await browser.newContext({viewport:size, locale:'it-IT', acceptDownloads:true});
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.setDefaultTimeout(60_000);
  let step = 0;
  const shot = name => page.screenshot({path:path.join(artifacts, `${edition}-${size.width}-${String(++step).padStart(2, '0')}-${name}.png`)});
  const open = async id => {
    const button = page.locator('#' + id);
    await button.scrollIntoViewIfNeeded();
    await button.click();
  };
  try {
    await page.goto(studioUrl.href);
    await page.locator('#save:enabled').waitFor({timeout:90_000});
    const screen = await page.locator('#drawing [data-standard-dimension] text').allTextContents();
    assert.ok(screen.length >= 6, 'the standard readings are on screen');
    await shot('screen');

    // #139 · Export drawing: an explicit, discoverable choice.
    await open('open-drawing-export');
    const choice = page.locator('#export-standard');
    assert.equal(await choice.isChecked(), true);
    assert.equal(await choice.isDisabled(), false);
    const summary = await page.locator('#export-standard-summary').innerText();
    assert.match(summary, /^Nel file: .+\. .*Maniglie, selezione, evidenziazioni e focus dell’editor non entrano nel file\.$/);
    const listed = summary.match(/^Nel file: ([^.]+)\./)[1].split(', ');
    for (const code of REQUIRED) assert.ok(listed.includes(code), `${code} is listed`);
    const excluded = summary.match(/Escluse: ([^.]+)\./)?.[1].split(', ') ?? [];
    assert.deepEqual(listed.filter(code => excluded.includes(code)), [], 'a reading is either in the file or left out');
    await shot('export-choice');

    const withReadings = await download(page, () => page.locator('#export-svg').click());
    const svg = await inspectSvg(page, await fs.readFile(withReadings.path, 'utf8'));
    assert.equal(svg.parsed, true);
    assert.deepEqual([svg.buttons, svg.tabStops, svg.handles, svg.selection, svg.scripts], [0, 0, 0, 0, 0],
      'no editor controls in the static drawing');
    assert.ok(svg.title.length > 0, 'the drawing keeps its title');
    assert.match(svg.description, /millimetri.*gradi.*1 unità SVG = 1 mm/);
    assert.ok(svg.named.includes('Tubo orizzontale') || svg.named.length >= 5, 'named groups stay readable');
    assert.deepEqual(svg.readings.map(reading => reading.text.split(' ')[0]), listed, 'the file holds what the dialog lists');
    for (const reading of svg.readings) {
      assert.match(reading.label, /\d (mm|°)$|\d°$/, `${reading.id} states its unit`);
      assert.equal(reading.fill, '#1b394d', 'the reading carries its own style');
    }
    // Compare with the screen: every reading shown in Studio is in the file.
    for (const text of screen) assert.ok(svg.readings.some(reading => reading.text === text), `${text} exported`);
    assert.equal(svg.legacyDrop, !listed.includes('BBD'));

    await choice.press('Space');
    assert.match(await page.locator('#export-standard-summary').innerText(), /^Le quote standard restano fuori dal file\./);
    const plain = await inspectSvg(page, await fs.readFile((await download(page, () => page.locator('#export-svg').click())).path, 'utf8'));
    assert.equal(plain.readings.length, 0, 'unticked readings stay out');
    assert.equal(plain.legacyDrop, true, 'the drawing keeps its own BB reading');
    assert.deepEqual([plain.buttons, plain.tabStops, plain.handles], [0, 0, 0]);
    await shot('export-unticked');

    // DXF: the same readings become labels at 1:1.
    await page.locator('#drawing-export-dxf > summary').click();
    const bare = labelEntities(await fs.readFile((await download(page, () => page.locator('#export-dxf').click())).path, 'utf8'));
    await choice.press('Space');
    const marked = labelEntities(await fs.readFile((await download(page, () => page.locator('#export-dxf').click())).path, 'utf8'));
    assert.ok(marked > bare + listed.length, `DXF labels ${bare} → ${marked}`);

    // #140 · Construction CSV: each dependent column names its reference.
    await page.locator('#construction-export > summary').click();
    await page.locator('#construction-download:enabled').waitFor();
    const table = await fs.readFile((await download(page, () => page.locator('#construction-download').click())).path, 'utf8');
    // Text cells are quoted, as in every BikeCraft CSV; the default project name has no comma.
    const [header, row] = table.trim().split(/\r\n/).map(line => line.split(',').map(cell => cell.replace(/^"|"$/g, '')));
    const at = name => row[header.indexOf(name)];
    for (const [id, basis] of [['reach_mm', 'ground'], ['stack_mm', 'ground'], ['head_angle_deg', 'frame'], ['bb_drop_mm', 'ground']]) {
      assert.ok(header.indexOf(id) < header.indexOf(id + '_reference'), `${id} keeps its place`);
      assert.equal(at(id + '_reference'), basis, id);
    }
    assert.deepEqual(header.slice(0, 2), ['project', 'revision']);
    await page.locator('#construction-reference-note').scrollIntoViewIfNeeded();
    await shot('construction-reference');
    await page.locator('#drawing-export-close').click();

    // #139 · Scaled sheet: the chosen set at sheet scale and units.
    await open('open-sheet');
    const sheetChoice = page.locator('#sheet-standard');
    assert.equal(await sheetChoice.isChecked(), true);
    const sheetListed = (await page.locator('#sheet-standard-summary').innerText()).match(/^Nel file: ([^.]+)\./)[1].split(', ');
    for (const code of REQUIRED) assert.ok(sheetListed.includes(code), `${code} on the sheet`);
    await page.locator('#sheet-calculate').click();
    await page.locator('#sheet-preview > svg').waitFor();
    await shot('sheet-preview');
    const sheetSvg = await fs.readFile((await download(page, () => page.locator('#sheet-download').click())).path, 'utf8');
    for (const code of REQUIRED) assert.match(sheetSvg, new RegExp(`>${code} · \\d+[.,]\\d+ (mm|°)<`), `${code} in the sheet SVG`);
    assert.doesNotMatch(sheetSvg, />BB \d/, 'one BB reading only');
    assert.doesNotMatch(sheetSvg, /role="button"|tabindex=/);
    const pdf = await download(page, () => page.locator('#sheet-download-pdf').click());
    const text = pdfText(pdf.path);
    if (text === null) console.log('pdftotext unavailable: PDF text layer not checked');
    else {
      for (const code of REQUIRED) assert.match(text, new RegExp(`${code} · \\d+\\.\\d+ (mm|°)`), `${code} in the PDF text`);
      assert.match(text, /1:\d+ · quote in mm/, 'the PDF states scale and units');
    }
    await sheetChoice.press('Space');
    assert.match(await page.locator('#sheet-standard-summary').innerText(), /restano fuori/);
    await page.locator('#sheet-calculate').click();
    await page.locator('#sheet-preview > svg').waitFor();
    assert.doesNotMatch(await page.locator('#sheet-preview').innerHTML(), /Stack · /);
    await shot('sheet-unticked');
    await page.locator('#sheet-close').click();
    assert.deepEqual(errors, []);
    console.log(`workshop exports ${edition} ${size.width}×${size.height}: ok (${listed.length} readings, DXF labels ${bare} → ${marked})`);
  } finally {
    await context.close();
  }
}

(async () => {
  await fs.mkdir(artifacts, {recursive:true});
  const browser = await chromium.launch();
  try {
    for (const size of viewports) await run(browser, size);
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exit(1);
});
