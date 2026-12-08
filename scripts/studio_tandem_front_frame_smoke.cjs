#!/usr/bin/env node
// Browser witness for the tandem "Telaio anteriore nominale" disclosure.
// Needs a running local Studio whose WASM core includes the front_frame graph,
// Playwright in NODE_PATH and BIKECRAFT_STUDIO_URL (default http://127.0.0.1:8773).
//   node scripts/studio_tandem_front_frame_smoke.cjs            # 1366 × 768, 844 × 390 and desktop-class 390 × 844
//   node scripts/studio_tandem_front_frame_smoke.cjs --zoom200  # real Chrome 200%
// The DOM-stand-in check is scripts/test_tandem_front_frame_ui.cjs and is NOT browser proof.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const example = name => path.resolve(__dirname, '../examples', name);

async function topTubeLabel() {
  const source = await fs.readFile(path.resolve(__dirname, '../src/bikecraft/studio_assets/messages.js'), 'utf8');
  return /"tube\.role\.top_tube":\s*\{"it":\s*"([^"]+)"/.exec(source)[1];
}

const ready = page => page.waitForFunction(() => !document.querySelector('#save').disabled);
async function observe(page) {
  await page.addInitScript(() => {
    window.__seq = 0;
    document.addEventListener('bikecraft:preview', () => { window.__seq++; });
  });
}
async function load(page, file) {
  const before = await page.evaluate(() => window.__seq || 0);
  await page.locator('#file').setInputFiles(example(file));
  await page.waitForFunction(n => window.__seq > n, before);
  await ready(page);
}
async function openTandem(page) {
  const panel = page.locator('#panel-cockpit');
  if (!await panel.evaluate(el => el.open)) await page.locator('#panel-cockpit > summary').press('Enter');
  const entry = page.locator('#open-tandem');
  const group = entry.locator('..');
  if (!await group.evaluate(el => el.open)) await group.locator('summary').press('Enter');
  await page.waitForFunction(() => !document.getElementById('open-tandem').disabled);
  await entry.press('Enter');
  return page.getByRole('dialog', {name: 'Studio tandem'});
}
async function noOverflow(page, dialog) {
  const {width, viewport} = await page.evaluate(() => ({width: document.documentElement.scrollWidth, viewport: innerWidth}));
  assert.ok(width <= viewport, `Horizontal overflow: ${width} > ${viewport}`);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
}

async function exercise(page, layout) {
  const topTube = await topTubeLabel();
  await load(page, 'step-through-study.json');
  let dialog = await openTandem(page);
  const outer = dialog.locator('#tandem-connectivity');
  const outerSummary = outer.locator(':scope > summary');
  const front = outer.locator('details.study-front-frame');
  const frontSummary = front.locator(':scope > summary');
  const members = front.locator('ul').nth(0);
  await outerSummary.waitFor();
  assert.equal(await outer.evaluate(el => el.open), false);
  // Keyboard: Enter opens the existing disclosure, then Space the nested one.
  await outerSummary.press('Enter');
  await frontSummary.waitFor({timeout: 10000}).catch(() => {
    throw new Error('Nested front-frame disclosure missing: rebuild the WASM core from commit 351d831 or later.');
  });
  assert.equal(await front.evaluate(el => el.open), false, 'starts closed');
  assert.equal(await members.isVisible(), false);
  await frontSummary.focus();
  await frontSummary.press('Space');
  assert.equal(await front.evaluate(el => el.open), true);
  assert.equal(await frontSummary.evaluate(el => el === document.activeElement), true);
  const text = await members.innerText();
  assert.match(text, /traverso-basso/);
  assert.ok(!text.includes(topTube), 'step-through must not list a top tube');
  assert.match(await front.innerText(), /non sono verificati/);
  assert.match(await front.locator('ul').nth(2).innerText(), /48/);
  await noOverflow(page, dialog);
  if (layout !== 'zoom200') await front.screenshot({path: path.join(artifacts, `bikecraft-ux-tandem-front-${layout}.png`)});

  // Invalid edit marks the previous result stale and hides the front content;
  // the user's open state survives the recalculation.
  const boom = dialog.getByRole('spinbutton', {name: 'Distanza orizzontale movimenti (mm)', exact: true});
  await boom.evaluate(el => { el.value = '0'; el.dispatchEvent(new Event('input', {bubbles: true})); });
  assert.equal(await members.isVisible(), false);
  assert.match(await outer.locator('#tandem-connectivity-state').innerText(), /Risultato precedente/);
  await boom.fill('805');
  await dialog.getByRole('button', {name: 'Calcola tandem'}).press('Enter');
  await members.waitFor();
  assert.equal(await front.evaluate(el => el.open), true, 'open state preserved after recalculation');
  assert.equal(await outer.locator('details.study-front-frame').count(), 1);
  assert.ok(!(await members.innerText()).includes(topTube));
  await noOverflow(page, dialog);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-tandem');

  // The diamond lists its top tube and no rear stay proxies.
  await load(page, 'tandem-reference-frame.json');
  dialog = await openTandem(page);
  await dialog.locator('#tandem-connectivity > summary').waitFor();
  if (!await dialog.locator('#tandem-connectivity').evaluate(el => el.open)) {
    await dialog.locator('#tandem-connectivity > summary').press('Enter');
  }
  const diamondFront = dialog.locator('#tandem-connectivity details.study-front-frame');
  if (!await diamondFront.evaluate(el => el.open)) await diamondFront.locator(':scope > summary').press('Space');
  const diamond = await diamondFront.locator('ul').nth(0).innerText();
  assert.ok(diamond.includes(topTube), 'diamond front lists its top tube');
  assert.doesNotMatch(diamond, /foderi|stay/i);
  await noOverflow(page, dialog);
  await page.keyboard.press('Escape');
}

async function main() {
  await fs.mkdir(artifacts, {recursive: true});
  const errors = [];
  if (process.argv.includes('--zoom200')) {
    const profile = await fs.mkdtemp(path.join(artifacts, 'studio-zoom-chrome-'));
    let chrome;
    try {
      chrome = await chromium.launchPersistentContext(profile, {locale: 'it-IT',
        channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport: null, headless: false,
        args: ['--window-size=1440,1000'],
      });
      const page = chrome.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === 'function');
      const normal = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      page.on('pageerror', error => errors.push(error.message));
      await observe(page);
      await page.goto(studioUrl.href);
      await ready(page);
      const zoom = await page.evaluate(() => [innerWidth, devicePixelRatio]);
      assert.deepEqual(zoom, [Math.floor(normal[0] / 2), normal[1] * 2]);
      await exercise(page, 'zoom200');
      assert.deepEqual(errors, []);
      console.log(`Tandem front frame passed at Chrome 200% (${normal.join('/')} → ${zoom.join('/')}).`);
    } finally {
      await chrome?.close();
      await fs.rm(profile, {recursive: true, force: true});
    }
    return;
  }
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [layout, width, height] of [['desktop', 1366, 768], ['landscape', 844, 390], ['mobile', 390, 844]]) {
      const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}});
      page.on('pageerror', error => errors.push(error.message));
      await observe(page);
      await page.goto(studioUrl.href);
      await ready(page);
      await exercise(page, layout);
      await page.close();
      console.log(`Tandem front frame passed at ${width} px.`);
    }
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
