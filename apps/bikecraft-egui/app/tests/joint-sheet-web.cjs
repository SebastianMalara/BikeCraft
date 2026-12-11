// Browser smoke for #236 (Drawing › Workshop › Cut list › Joint sheet): headless
// Chromium on the web build at 1650×962. A Start starter frame gets TIG as the
// frame default and fillet brazing at the top tube → head tube joint (Joints);
// the saved project holds exactly that. The workshop's Joint sheet view lists
// the joints with their fabrication notes, its PDF (encoded in the export
// worker) holds the same rows and the guidance line, and the side-view sheet
// and Project checks are captured, with screenshots of each step.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/joint-sheet-web.cjs \
//     http://127.0.0.1:8799/ <screenshot-dir>
// Needs `pdftotext` (poppler). Clicks are positions in a 1650×962 canvas
// (JOINT_SHEET_COORDS overrides), wherever the page puts the canvas.
// Prints one JSON report; exits 1 when a check fails.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { chromium } = require('playwright');
const { open, shot, pause, command, saveProject, fit, click } = require('./import-settings-bom-web.cjs');

const shots = process.argv[3] || 'joint-sheet-web';
const report = { steps: [], errors: [] };

const coords = {
  defaultMethod: [1556, 259, 326], // Joints › frame default › TIG welding
  jointMethod: [1556, 555, 654], // Joints › top tube → head tube › Fillet brazing
  done: [1597, 678], // Joints › Done
  view: [884, 137, 236], // Cut list › Workshop view › Joint sheet
  pdf: [570, 516], // Joint sheet › Export the joint sheet (PDF)
  close: [1162, 318], // the joint sheet window's close button
  idle: [700, 946], // an empty spot of the status bar
  ...JSON.parse(process.env.JOINT_SHEET_COORDS || '{}'),
};

async function choose(page, x, y, optionY) {
  await click(page, x, y);
  await pause(page, 400);
  await click(page, x, optionY);
  await pause(page, 900);
}

async function run(page, query) {
  await click(page, ...coords.idle);
  await pause(page, 300);
  await command(page, query);
}

(async () => {
  fs.mkdirSync(shots, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  try {
    const { context, page } = await open(browser, '?lang=en&theme=light');
    page.on('pageerror', e => report.errors.push(String(e)));
    report.canvas = await fit(page);
    await pause(page, 1500);
    await run(page, 'joints');
    await pause(page, 800);
    await choose(page, ...coords.defaultMethod);
    await choose(page, ...coords.jointMethod);
    await shot(page, '1-joints');
    const saved = await saveProject(page);
    report.joining = (saved.frame ? saved.frame.geometry : saved.geometry).joining;
    assert.deepEqual(report.joining, { default: { method: 'tig' }, joints: { top_head: { method: 'fillet_brazed' } } });
    report.steps.push('saved project: TIG default, fillet-brazed top tube → head tube');
    await click(page, ...coords.done);
    await pause(page, 600);
    await run(page, 'cut list');
    await pause(page, 2500);
    await choose(page, ...coords.view);
    await pause(page, 2000);
    await shot(page, '2-joint-sheet');
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60000 }), click(page, ...coords.pdf)]);
    const pdf = path.join(shots, download.suggestedFilename());
    await download.saveAs(pdf);
    report.pdf = { name: download.suggestedFilename(), bytes: fs.statSync(pdf).size };
    const text = execFileSync('pdftotext', ['-layout', pdf, '-']).toString();
    fs.writeFileSync(path.join(shots, 'joint-sheet.txt'), text);
    for (const expected of ['Joint sheet', 'Top tube → head tube', 'Fillet brazing', 'TIG welding', 'brass', 'er70s_2',
      'no value here is a structural assessment', 'TIG welding: tack in the jig', 'Fillet brazing: tack in the jig']) {
      assert.ok(text.includes(expected), `PDF lacks "${expected}"`);
    }
    assert.equal(report.pdf.name, 'joint-sheet.pdf');
    report.steps.push('joint sheet PDF: rows, guidance and jig notes');
    await click(page, ...coords.close);
    await pause(page, 1200);
    await shot(page, '3-side-sheet');
    report.steps.push('side-view sheet with its joint table');
    await run(page, 'project checks');
    await pause(page, 2000);
    await shot(page, '4-project-checks');
    report.steps.push('project checks');
    await context.close();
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
