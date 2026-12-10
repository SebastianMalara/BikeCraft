// Browser smoke for the 3D view (U4 P5): headless Chromium opens the web build in
// the 3D workspace with the frame-rate run on (`?orbit=<frames>`), waits for the
// app's report (`window.bikecraftOrbit`: frames, mean and 5th-percentile fps,
// triangles, renderer) and saves a screenshot.
//
// Usage: serve web-dist (build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/modello-web.cjs \
//     http://127.0.0.1:8796/ [out-dir] [triangles]
//
// The gate is 30 fps or more. Chromium runs with its GPU (ANGLE on Metal on macOS)
// so the wgpu renderer gets WebGL2, or WebGPU where Chromium offers it headless.
const { chromium } = require('playwright');
const path = require('path');

const url = process.argv[2] || 'http://127.0.0.1:8796/';
const out = process.argv[3];
const triangles = Number(process.argv[4] || 50000);
const frames = 600;

(async () => {
  const browser = await chromium.launch({
    args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist', '--enable-unsafe-webgpu', '--disable-gpu-vsync', '--disable-frame-rate-limit'],
  });
  const results = [];
  for (const theme of ['light', 'dark']) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(String(e)));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    const query = `?workspace=2&lang=en&theme=${theme}&orbit=${frames}&orbit_tris=${triangles}`;
    await page.goto(url + query);
    const report = await page.waitForFunction(() => window.bikecraftOrbit, null, { timeout: 180000, polling: 500 });
    const data = JSON.parse(await report.jsonValue());
    const gpu = await page.evaluate(() => ({ webgpu: !!navigator.gpu, ua: navigator.userAgent }));
    if (out) await page.screenshot({ path: path.join(out, `p5-web-orbit-1650x962-${theme}.png`) });
    results.push({ theme, ...data, webgpu_api: gpu.webgpu, errors });
    await context.close();
  }
  await browser.close();
  console.log(JSON.stringify(results, null, 1));
  const ok = results.every(r => r.fps_mean >= 30 && r.triangles >= triangles && r.errors.length === 0 && r.renderer.startsWith('wgpu'));
  if (!ok) {
    console.error('FAIL: the browser frame-rate gate is 30 fps on the wgpu renderer, without errors');
    process.exit(1);
  }
})().catch(e => {
  console.error(e);
  process.exit(1);
});
