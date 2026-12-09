// Headless check that the web build renders at physical resolution.
//
// Usage: serve web-dist, then
//   NODE_PATH=<node_modules with playwright and sharp> node tools/dpr-check.cjs http://127.0.0.1:8795/ [out-dir]
//
// At DPR 1 and 2 it checks that the canvas backing store is its CSS size times the
// device pixel ratio, that the layout in points is the same (the DPR 2 frame scaled
// down matches the DPR 1 frame), and that the DPR 2 frame carries more detail than
// the DPR 1 frame scaled up (sharp, not enlarged).
//
// Chromium's deviceScaleFactor emulation reports devicePixelRatio 2 but gives
// ResizeObserver's devicePixelContentBoxSize in CSS pixels, so eframe would size the
// canvas at CSS size; real browsers report device pixels there. The DPR 2 run hides
// that box so eframe takes its contentBoxSize x devicePixelRatio path (Safari's).
const { chromium } = require('playwright');
const sharp = require('sharp');
const path = require('path');

const url = process.argv[2] || 'http://127.0.0.1:8795/';
const out = process.argv[3];
const W = 1440;
const H = 900;

async function frame(browser, dpr) {
  const context = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: dpr });
  if (dpr !== 1) {
    await context.addInitScript(() => {
      delete ResizeObserverEntry.prototype.devicePixelContentBoxSize;
    });
  }
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.goto(url);
  await page.waitForFunction(() => {
    const c = document.getElementById('bikecraft_canvas');
    return c && c.width > 300;
  });
  await page.waitForTimeout(2500);
  const size = await page.evaluate(() => {
    const c = document.getElementById('bikecraft_canvas');
    return { width: c.width, height: c.height, css: c.clientWidth, cssHeight: c.clientHeight, dpr: devicePixelRatio };
  });
  const png = await page.screenshot();
  if (out) await sharp(png).toFile(path.join(out, `dpr-${dpr}.png`));
  await context.close();
  return { size, png, errors };
}

async function gray(png, width, height) {
  return sharp(png).resize(width, height, { kernel: 'lanczos3' }).greyscale().raw().toBuffer();
}

function meanDiff(a, b) {
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum / a.length;
}

function detail(pixels, width) {
  let sum = 0;
  for (let i = 1; i < pixels.length; i++) if (i % width) sum += Math.abs(pixels[i] - pixels[i - 1]);
  return sum / pixels.length;
}

(async () => {
  const browser = await chromium.launch();
  const one = await frame(browser, 1);
  const two = await frame(browser, 2);
  await browser.close();
  const failures = [];
  for (const [dpr, run] of [[1, one], [2, two]]) {
    const s = run.size;
    console.log(`DPR ${dpr}: canvas ${s.width}x${s.height}, CSS ${s.css}x${s.cssHeight}, devicePixelRatio ${s.dpr}`);
    if (Math.abs(s.width - Math.round(s.css * dpr)) > 1 || Math.abs(s.height - Math.round(s.cssHeight * dpr)) > 1) {
      failures.push(`DPR ${dpr}: backing store ${s.width}x${s.height} is not CSS x ${dpr}`);
    }
    if (run.errors.length) failures.push(`DPR ${dpr}: page errors ${run.errors.join('; ')}`);
  }
  const base = await gray(one.png, W, H);
  const down = await gray(two.png, W, H);
  const layout = meanDiff(base, down);
  const native = await gray(two.png, W * 2, H * 2);
  const enlarged = await gray(one.png, W * 2, H * 2);
  const sharpness = detail(native, W * 2) / detail(enlarged, W * 2);
  console.log(`Layout difference (DPR 2 scaled down vs DPR 1): ${layout.toFixed(2)} grey levels`);
  console.log(`Detail ratio (DPR 2 vs DPR 1 scaled up): ${sharpness.toFixed(2)}`);
  if (layout > 6) failures.push(`layout differs by ${layout.toFixed(2)} grey levels`);
  if (sharpness < 1.05) failures.push(`DPR 2 frame is not sharper (${sharpness.toFixed(2)})`);
  if (failures.length) {
    console.error(failures.join('\n'));
    process.exit(1);
  }
  console.log('DPR check passed');
})();
