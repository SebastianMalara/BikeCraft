// Browser smoke for the frame features editor (#226): headless Chromium opens the
// web build with the Features panel on the sample project, in the drawing and in
// the 3D workspace, and saves a screenshot of each. The gate is a first frame
// without page or console errors.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/features-web.cjs \
//     http://127.0.0.1:8796/ [out-dir]
const { chromium } = require('playwright');
const path = require('path');

const url = process.argv[2] || 'http://127.0.0.1:8796/';
const out = process.argv[3];

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const results = [];
  for (const [name, query] of [
    ['features-drawing', '?lang=en&screen=work&panel=features'],
    ['features-3d', '?lang=en&screen=work&workspace=2&panel=features'],
  ]) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto(url + query);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
    await page.waitForTimeout(2000);
    if (out) await page.screenshot({ path: path.join(out, `${name}-1650x962.png`) });
    results.push({ name, errors });
    await context.close();
  }
  await browser.close();
  console.log(JSON.stringify(results, null, 1));
  if (!results.every(r => r.errors.length === 0)) {
    console.error('FAIL: the Features panel must open without page or console errors');
    process.exit(1);
  }
})().catch(e => {
  console.error(e);
  process.exit(1);
});
