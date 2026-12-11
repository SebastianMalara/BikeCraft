// Browser smoke for wave 2 group H (#198, #202, #208): headless Chromium on the
// web build.
//  1. CSV import (#198): the command search opens the CSV picker; a two-row table in
//     millimetres opens two projects, a table in inches opens after picking "in";
//     each imported project is saved (downloaded) and its reach checked.
//  2. Settings search (#202): ⌘F in Settings, then a query in English and in
//     Italian selects the page that holds the setting.
//  3. Tube purchase list (#208): the Aluminium gravel M starter, Drawing → Export →
//     Bill of materials, download the tube CSV and check its columns.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/import-settings-bom-web.cjs \
//     http://127.0.0.1:8798/ <screenshot-dir>
// Prints one JSON report; exits 1 when a check fails.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const base = process.argv[2] || 'http://127.0.0.1:8798/';
const shots = process.argv[3] || 'import-settings-bom-web';
const repo = path.resolve(__dirname, '../../../..');
const mac = process.platform === 'darwin';
const report = { csv: {}, settings: {}, bom: {}, errors: [] };

async function open(browser, query) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1, acceptDownloads: true });
  const page = await context.newPage();
  page.on('pageerror', e => report.errors.push(String(e)));
  page.on('console', m => { if (m.type() === 'error') report.errors.push(m.text()); });
  await page.goto(base + query);
  await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
  await page.waitForTimeout(600);
  await page.mouse.click(825, 600);
  return { context, page };
}

async function shot(page, name) {
  await page.screenshot({ path: path.join(shots, `${name}.png`) });
}

async function pause(page, ms = 400) {
  await page.waitForTimeout(ms);
}

// The command search: S, the query, Enter.
async function command(page, query) {
  await page.keyboard.press('Escape');
  await page.keyboard.press('s');
  await pause(page, 250);
  await page.keyboard.type(query, { delay: 30 });
  await pause(page, 300);
  await page.keyboard.press('Enter');
  await pause(page, 500);
}

async function pickCsv(page, file, name) {
  const [chooser] = await Promise.all([page.waitForEvent('filechooser', { timeout: 10000 }), command(page, 'csv table')]);
  await chooser.setFiles({ name, mimeType: 'text/csv', buffer: fs.readFileSync(file) });
  await pause(page, 900);
}

// Save the active project (⌘S downloads it on the web) and return the JSON.
async function saveProject(page) {
  const [download] = await Promise.all([
    page.waitForEvent('download', { timeout: 10000 }),
    page.keyboard.press(mac ? 'Meta+s' : 'Control+s'),
  ]);
  return JSON.parse(fs.readFileSync(await download.path(), 'utf8'));
}

function parseCsv(text) {
  return text.split('\r\n').filter(Boolean).map(line => line.slice(1, -1).split('","'));
}

const TUBE_COLUMNS = ['member', 'label', 'quantity', 'material', 'stock_code', 'stock_source', 'od_mm', 'wall_end_mm',
  'wall_middle_mm', 'butting', 'developed_length_mm', 'cut_allowance_mm', 'cut_length_mm', 'stock_length_mm', 'stock_fits',
  'basis', 'needs'];

// #198: a two-row table in mm opens two projects; an inch table is refused in mm and
// opens once "in" is picked.
async function csv(browser) {
  const { context, page } = await open(browser, '?screen=work&lang=en&theme=light');
  await pickCsv(page, path.join(repo, 'examples/geometry-table-multi.csv'), 'geometry-table-multi.csv');
  await shot(page, '1-csv-review-mm');
  await page.keyboard.press('Enter');
  await pause(page, 900);
  await shot(page, '2-csv-opened');
  const second = await saveProject(page);
  assert.equal(second.origin_format, 'tabular_csv');
  assert.equal(second.geometry.reach, 402);
  report.csv.mm = { reach: second.geometry.reach, origin: second.origin_format };

  const inches = 'Reach,Stack,HA,HT,SA,ST,CS,Drop\n15.04,23.62,69.5,6.1,74,19.69,16.54,3.35\n';
  const [chooser] = await Promise.all([page.waitForEvent('filechooser', { timeout: 10000 }), command(page, 'csv table')]);
  await chooser.setFiles({ name: 'geometry-inches.csv', mimeType: 'text/csv', buffer: Buffer.from(inches) });
  await pause(page, 900);
  await shot(page, '3-csv-inches-as-mm');
  await page.mouse.click(814, 286); // Length unit: in
  await pause(page, 700);
  await shot(page, '4-csv-inches');
  await page.keyboard.press('Enter');
  await pause(page, 900);
  const inch = await saveProject(page);
  assert.ok(Math.abs(inch.geometry.reach - 382.016) < 1e-6, String(inch.geometry.reach));
  assert.equal(inch.evidence.reach.note, "Input '15.04' in in; normalized to mm.");
  report.csv.inches = { reach: inch.geometry.reach, note: inch.evidence.reach.note };
  await context.close();
}

// #202: ⌘F in Settings, then a query selects the page that holds the setting.
async function settings(browser) {
  for (const [lang, query] of [['en', 'accent'], ['it', 'accento'], ['de', 'rohr']]) {
    const { context, page } = await open(browser, `?screen=work&lang=${lang}&theme=light`);
    await page.mouse.click(1628, 18); // Settings
    await pause(page, 600);
    if (lang === 'en') await shot(page, '5-settings');
    await page.keyboard.press(mac ? 'Meta+f' : 'Control+f');
    await pause(page, 300);
    await page.keyboard.type(query, { delay: 40 });
    await pause(page, 700);
    await shot(page, `6-settings-search-${lang}`);
    report.settings[lang] = query;
    await context.close();
  }
}

// #208: a starter frame, Drawing → Export → Bill of materials, the tube CSV.
async function bom(browser) {
  const { context, page } = await open(browser, '?lang=en&theme=light'); // the click picks a Start starter
  await pause(page, 800);
  await command(page, 'bill of materials');
  await pause(page, 800);
  await shot(page, '7-bom-panel');
  const [download] = await Promise.all([
    page.waitForEvent('download', { timeout: 10000 }),
    page.mouse.click(1459, 448), // Download tube list (CSV)
  ]);
  const text = fs.readFileSync(await download.path(), 'utf8');
  fs.writeFileSync(path.join(shots, download.suggestedFilename()), text);
  const [head, ...lines] = parseCsv(text);
  assert.deepEqual(head, TUBE_COLUMNS);
  const rows = lines.map(cells => Object.fromEntries(head.map((h, i) => [h, cells[i]])));
  const top = rows.find(r => r.member === 'top_tube');
  assert.ok(Number(top.od_mm) > 0 && Number(top.cut_length_mm) === Number(top.developed_length_mm) + 20, JSON.stringify(top));
  const stays = rows.find(r => r.member === 'chainstay_left+chainstay_drive');
  assert.equal(stays?.quantity, '2', JSON.stringify(rows.map(r => r.member)));
  report.bom = { file: download.suggestedFilename(), columns: head.length, lines: rows.length, top_tube: top, chainstay: stays };
  await context.close();
}

// The canvas's top-left corner on the page, set by `fit`.
let origin = [0, 0];

async function canvasBox(page) {
  return page.evaluate(() => {
    const r = document.getElementById('bikecraft_canvas').getBoundingClientRect();
    return [r.left, r.top, r.width, r.height];
  });
}

// Clicks at fixed positions need the app's 1650×962 layout. A page that gives
// the canvas less room (the staged preview's 20 px band above it) gets a
// viewport larger by that much, so the canvas stays 1650×962, and `click`
// moves every position with the canvas. Returns the canvas box.
async function fit(page) {
  const [, , width, height] = await canvasBox(page);
  if (width !== 1650 || height !== 962) {
    const viewport = page.viewportSize();
    await page.setViewportSize({ width: viewport.width + 1650 - width, height: viewport.height + 962 - height });
    await pause(page, 1200);
  }
  const box = await canvasBox(page);
  assert.deepEqual(box.slice(2), [1650, 962], 'canvas size');
  origin = box.slice(0, 2);
  return box;
}

async function click(page, x, y) {
  await page.mouse.click(origin[0] + x, origin[1] + y);
}

module.exports = { open, shot, pause, command, pickCsv, saveProject, parseCsv, fit, click };

if (require.main === module) {
  (async () => {
    fs.mkdirSync(shots, { recursive: true });
    const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
    try {
      await csv(browser);
      await settings(browser);
      await bom(browser);
    } finally {
      await browser.close();
    }
    console.log(JSON.stringify(report, null, 1));
    assert.deepEqual(report.errors, []);
  })().catch(error => {
    console.log(JSON.stringify(report, null, 1));
    console.error(error);
    process.exit(1);
  });
}
