// Browser smoke for #233/#235 (Tubes › Workshop): headless Chromium on the web
// build at 1650×962. A Start starter frame shows the miter template (top tube →
// head tube) and the cut list with no joint method. The Joints panel then sets
// the frame default to lugged brazing (its socket cut field appears, "square"),
// and the miter template and the cut list show the square cut, the socket mark
// and the finished and cut lengths, with screenshots of each step.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/joint-cuts-web.cjs \
//     http://127.0.0.1:8799/ <screenshot-dir>
// The clicks are positions in a 1650×962 canvas (JOINT_CUTS_COORDS overrides),
// wherever the page puts the canvas (`fit` in import-settings-bom-web.cjs), so
// the smoke also runs on the staged preview with its band above the canvas.
// Prints one JSON report; exits 1 when a check fails.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require('playwright');
const { open, shot, pause, command, saveProject, fit, click } = require('./import-settings-bom-web.cjs');

const shots = process.argv[3] || 'joint-cuts-web';
const report = { steps: [], errors: [] };

async function choose(page, x, y, optionY) {
  await click(page, x, y);
  await pause(page, 350);
  await click(page, x, optionY);
  await pause(page, 900);
}

const coords = {
  defaultMethod: [1556, 259, 390], // Joints › frame default › Lugged brazing
  done: [1597, 678], // Joints › Done
  calculate: [545, 592], // Miter templates › Calculate template
  view: [884, 137, 204], // Cut list › Workshop view › Cut list
  close: [1162, 91], // the window's close button
  idle: [700, 946], // an empty spot of the status bar
  ...JSON.parse(process.env.JOINT_CUTS_COORDS || '{}'),
};

// The command search, after dropping the focus a closed window leaves behind
// (with a focused widget the search shortcut does not open the search).
async function run(page, query) {
  await click(page, ...coords.idle);
  await pause(page, 300);
  await command(page, query);
}

async function outputs(page, prefix) {
  await run(page, 'miter templates');
  await pause(page, 1200);
  await click(page, ...coords.calculate);
  await pause(page, 3000);
  await shot(page, `${prefix}-miter`);
  await click(page, ...coords.close);
  await pause(page, 600);
  await run(page, 'cut list');
  await pause(page, 2000);
  await choose(page, ...coords.view);
  await pause(page, 2000);
  await shot(page, `${prefix}-cut-list`);
  await click(page, ...coords.close);
  await pause(page, 600);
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
    await shot(page, '1-joints-unset');
    await click(page, ...coords.done);
    await pause(page, 600);
    await outputs(page, '2-unset');
    report.steps.push('unset: miter template and cut list');
    await run(page, 'joints');
    await pause(page, 800);
    await choose(page, ...coords.defaultMethod);
    await shot(page, '3-joints-lugged');
    const saved = await saveProject(page);
    const geometry = d => (d.frame ? d.frame.geometry : d.geometry);
    report.joining = geometry(saved).joining;
    assert.deepEqual(report.joining, { default: { method: 'lugged_brazed' } });
    report.steps.push('saved project: frame default lugged brazing');
    await click(page, ...coords.done);
    await pause(page, 600);
    await outputs(page, '4-lugged');
    report.steps.push('lugged: miter template and cut list');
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
