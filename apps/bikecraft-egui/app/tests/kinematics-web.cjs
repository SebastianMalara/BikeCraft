// Browser smoke for the suspension kinematics study (K1 P2): headless Chromium
// opens the web build on the sample project, finds the study with the keyboard
// (S, "suspension", Enter), and checks that the window opened (the canvas
// changed where it sits) without page errors, in light and dark. It saves the
// screenshots before and after.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/kinematics-web.cjs \
//     http://127.0.0.1:8797/ [out-dir]
const { chromium } = require('playwright');
const path = require('path');

const url = process.argv[2] || 'http://127.0.0.1:8797/';
const out = process.argv[3];

// Share of sampled pixels that differ between two PNG screenshots of the window area.
async function changed(page, before, after) {
  return page.evaluate(async ([a, b]) => {
    const load = src => new Promise((ok, fail) => { const i = new Image(); i.onload = () => ok(i); i.onerror = fail; i.src = src; });
    const [ia, ib] = await Promise.all([load(a), load(b)]);
    const read = img => { const c = document.createElement('canvas'); c.width = img.width; c.height = img.height; const x = c.getContext('2d'); x.drawImage(img, 0, 0); return x.getImageData(0, 0, c.width, c.height).data; };
    const da = read(ia), db = read(ib);
    let diff = 0, n = 0;
    for (let i = 0; i < da.length; i += 4 * 97) {
      n++;
      if (Math.abs(da[i] - db[i]) + Math.abs(da[i + 1] - db[i + 1]) + Math.abs(da[i + 2] - db[i + 2]) > 30) diff++;
    }
    return diff / n;
  }, [before, after]);
}

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const results = [];
  for (const theme of ['light', 'dark']) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    await page.goto(url + `?screen=work&lang=en&theme=${theme}`);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000, polling: 250 });
    await page.waitForTimeout(1500);
    const canvas = page.locator('canvas').first();
    // Focus the canvas on the empty ground below the frame; Esc closes anything it picked.
    await canvas.click({ position: { x: 825, y: 900 } });
    await page.keyboard.press('Escape');
    await page.waitForTimeout(500);
    const clip = { x: 400, y: 150, width: 850, height: 700 };
    const before = await page.screenshot({ clip });
    if (out) await page.screenshot({ path: path.join(out, `k1-web-before-${theme}.png`) });
    await page.keyboard.press('s');
    await page.waitForTimeout(300);
    await page.keyboard.type('suspension', { delay: 30 });
    await page.waitForTimeout(400);
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    const after = await page.screenshot({ clip });
    if (out) await page.screenshot({ path: path.join(out, `k1-web-study-${theme}.png`) });
    const share = await changed(page, 'data:image/png;base64,' + before.toString('base64'), 'data:image/png;base64,' + after.toString('base64'));
    // Esc closes the untouched study again.
    await page.keyboard.press('Escape');
    await page.waitForTimeout(800);
    const closed = await page.screenshot({ clip });
    const back = await changed(page, 'data:image/png;base64,' + before.toString('base64'), 'data:image/png;base64,' + closed.toString('base64'));
    results.push({ theme, window_changed: share, after_close_changed: back, errors });
    await context.close();
  }
  await browser.close();
  console.log(JSON.stringify(results, null, 1));
  const ok = results.every(r => r.window_changed > 0.2 && r.after_close_changed < r.window_changed / 2 && r.errors.length === 0);
  if (!ok) {
    console.error('FAIL: the study window did not open and close from the keyboard, or the page logged errors');
    process.exit(1);
  }
})().catch(e => {
  console.error(e);
  process.exit(1);
});
