const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');

const locales = ['en-US', 'it-IT', 'de-DE', 'es-ES', 'fr-FR', 'pt-PT'];
const zoomRequested = process.argv.includes('--zoom');
const channel = process.env.BIKECRAFT_BROWSER_CHANNEL || (zoomRequested ? 'chrome' : 'chromium');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const fixture = path.join(__dirname, '../examples/albarda-m.json');
const panel = (page, id) => page.locator('#panel-' + id);
const header = p => p.locator(':scope > summary');

async function load(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
    window.paletteSmokeDocument = event.detail.document;
  }));
  await page.goto(url);
  const banner = page.locator('#static-demo-banner button');
  if (await banner.isVisible()) await banner.press('Enter');
  await page.locator('#save:enabled').waitFor();
  await page.locator('#file').setInputFiles(fixture);
  await page.waitForFunction(() => window.paletteSmokeDocument?.geometry?.name === 'Albarda 3 M - reference');
  await page.evaluate(() => scrollTo(0, 0));
}

async function shot(page, prefix, name) {
  if (!process.env.BIKECRAFT_UX_ARTIFACTS) return;
  const dir = path.join(process.env.BIKECRAFT_UX_ARTIFACTS, prefix);
  await fs.mkdir(dir, {recursive:true});
  const file = path.join(dir, name + '.png');
  if (!zoomRequested) {
    await page.screenshot({path:file});
    return;
  }
  // Capture the real browser viewport at higher resolution for visual review.
  const cdp = await page.context().newCDPSession(page);
  try {
    const {cssVisualViewport: viewport} = await cdp.send('Page.getLayoutMetrics');
    const zoom = viewport.zoom;
    const {data} = await cdp.send('Page.captureScreenshot', {captureBeyondViewport:false, clip:{
      x:viewport.pageX * zoom, y:viewport.pageY * zoom,
      width:viewport.clientWidth * zoom, height:viewport.clientHeight * zoom, scale:1,
    }});
    await fs.writeFile(file, Buffer.from(data, 'base64'));
  } finally { await cdp.detach(); }
}

async function run(issue, exercise) {
  async function check(page, layout, locale, variant = layout) {
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await load(page);
    const prefix = [issue, variant, locale].join('-');
    await exercise(page, layout, name => shot(page, prefix, name));
    assert.deepEqual(errors, []);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    console.log('PASS', prefix);
  }

  if (zoomRequested) {
    const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'palette-zoom-'));
    let chrome;
    try {
      chrome = await chromium.launchPersistentContext(profile, {
        channel, locale:'en-US', viewport:null, headless:false,
        args:['--window-size=1366,1000', '--force-device-scale-factor=2'],
      });
      const page = chrome.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === 'function');
      const normal = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await page.goto(url);
      const zoom = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      assert.deepEqual(zoom, [Math.floor(normal[0] / 2), normal[1] * 2]);
      assert.ok(zoom[0] <= 760, 'Real browser zoom reaches the sheet layout');
      await check(page, 'zoom', locales[0]);
      console.log('Chrome 200%', normal, '→', zoom);
    } finally {
      await chrome?.close();
      await fs.rm(profile, {recursive:true, force:true});
    }
    return;
  }

  const browser = await chromium.launch({channel});
  try {
    for (const locale of locales) {
      for (const [layout, width, height, deviceScaleFactor] of [
        ['desktop', 1366, 768, 2], ['desktop', 844, 390, 3], ['mobile', 720, 500, 3],
      ]) {
        const page = await browser.newPage({
          locale, viewport:{width, height}, deviceScaleFactor, hasTouch:width < 900,
        });
        try {
          await check(page, layout, locale, `${layout}-${width}x${height}`);
        } finally {
          await page.close();
        }
      }
    }
  } finally { await browser.close(); }
}

function report(error) { console.error(error); process.exitCode = 1; }

module.exports = {run, report, panel, header};
