// Browser smoke for #232 (Tubes › Workshop › Joints): headless Chromium on the web
// build. A Start starter frame opens the Joints panel: every joint reads "Method not
// set" and the saved project has no `joining`. Then the frame default becomes TIG,
// the top tube → head tube joint becomes fillet brazing, and the saved project
// carries both, with screenshots of each step.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/joints-web.cjs \
//     http://127.0.0.1:8799/ <screenshot-dir>
// Prints one JSON report; exits 1 when a check fails.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');
const { open, shot, pause, command, saveProject } = require('./import-settings-bom-web.cjs');

const shots = process.argv[3] || 'joints-web';
const report = { steps: [], errors: [] };

// Pick `label` in the dropdown at (x, y): open it, type nothing, click the option row.
async function choose(page, x, y, optionY) {
  await page.mouse.click(x, y);
  await pause(page, 350);
  await page.mouse.click(x, optionY);
  await pause(page, 900);
}

(async () => {
  fs.mkdirSync(shots, { recursive: true });
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  try {
    const { context, page } = await open(browser, '?lang=en&theme=light');
    page.on('pageerror', e => report.errors.push(String(e)));
    await pause(page, 1500);
    await command(page, 'joints');
    await pause(page, 800);
    await shot(page, '1-joints-unset');
    const before = await saveProject(page);
    const geometry = d => (d.frame ? d.frame.geometry : d.geometry);
    assert.equal(geometry(before).joining, undefined);
    report.steps.push('unset: saved project has no joining');
    const coords = JSON.parse(process.env.JOINTS_COORDS || '{}');
    if (coords.defaultMethod) {
      await choose(page, ...coords.defaultMethod);
      await shot(page, '2-default-tig');
      await choose(page, ...coords.jointMethod);
      await shot(page, '3-top-head-fillet');
      const after = await saveProject(page);
      report.joining = geometry(after).joining;
      assert.deepEqual(report.joining, { default: { method: 'tig' }, joints: { top_head: { method: 'fillet_brazed' } } });
      report.steps.push('saved project carries the default and the override');
      // The table of every resolved joint sits below the fields.
      await page.mouse.move(coords.jointMethod[0], coords.jointMethod[1]);
      await page.mouse.wheel(0, 1200);
      await pause(page, 600);
      await shot(page, '4-all-joints');
    }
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
