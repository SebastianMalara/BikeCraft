#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const root = path.resolve(__dirname, '..');
const url = process.env.BIKECRAFT_STUDIO_URL;
const edition = process.env.BIKECRAFT_EDITION;
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
assert.ok(url && edition && artifacts);
const scenarios = [
  ['desktop', 1366, 768, 2],
  ['landscape', 844, 390, 3],
  ['portrait', 390, 844, 5],
];

async function exercise(page, scenario) {
  const shot = async state => {
    const file = path.join(artifacts, `${edition}-${scenario}-${state}.png`);
    if (scenario !== 'zoom') return page.screenshot({path:file});
    const session = await page.context().newCDPSession(page);
    try {
      const {cssLayoutViewport:viewport} = await session.send('Page.getLayoutMetrics');
      const {data} = await session.send('Page.captureScreenshot', {format:'png', fromSurface:true,
        clip:{x:0, y:0, width:viewport.clientWidth, height:viewport.clientHeight, scale:2}});
      await fs.writeFile(file, Buffer.from(data, 'base64'));
    } finally { await session.detach(); }
  };
  const ready = () => page.waitForFunction(() => !document.querySelector('#save').disabled);
  const read = () => page.evaluate(() => structuredClone(window.stepThroughQA));
  const frame = result => result?.document?.frame ?? result?.document;
  const topology = result => frame(result)?.geometry.topology;
  const drawing = page.locator('#drawing');
  const top = drawing.locator('[data-tube="top_tube"]');
  const bridge = drawing.locator('[data-extra-tube="step-through-bridge"]');
  const form = page.locator('#step-through-layout');
  const input = name => form.locator(`[name="${name}"]`);
  const submit = form.locator('button[type="submit"]');
  const alert = form.locator('[data-step-through-error]');
  const summary = page.locator('#panel-topology > summary');
  const load = (file) => page.locator('#file').setInputFiles(file);
  const closePanel = async () => { if (await page.locator('#panel-topology[open]').count()) await summary.click(); };
  const openPanel = async () => { if (!await page.locator('#panel-topology[open]').count()) await summary.click(); };
  const edit = async action => {
    const before = (await read()).revision;
    await action();
    await page.waitForFunction(n => window.stepThroughQA.revision > n, before);
    await ready();
    return read();
  };

  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('dialog', dialog => dialog.accept());
  await page.addInitScript(() => {
    window.stepThroughQA = {revision:0, document:null};
    document.addEventListener('bikecraft:preview', ({detail}) => {
      window.stepThroughQA = {revision:window.stepThroughQA.revision + 1, document:detail.document};
    });
  });
  await page.goto(url);
  if (scenario === 'portrait') {
    const rotate = page.getByRole('dialog', {name:'Rotate your device'});
    await rotate.waitFor();
    assert.equal(await rotate.evaluate(dialog => dialog.matches(':modal')), true);
    await shot('rotate');
    return 'rotate prompt';
  }
  await shot('before');
  try {
    await ready();
  } catch (error) {
    await shot('startup-error');
    throw new Error(JSON.stringify({
      status:await page.locator('#status').textContent(), errors,
    }), {cause:error});
  }

  const legacy = await edit(() => load(path.join(root, 'examples/step-through-study.json')));
  assert.equal(topology(legacy).omit_top_tube, true);
  assert.equal(topology(legacy).step_through, undefined);
  assert.equal(await top.count(), 0);
  await openPanel();
  assert.ok(await input('single').isChecked());
  await shot('legacy-single');

  await closePanel();
  await edit(() => load(path.join(root, 'tests/fixtures/core_contract/v1/road.json')));
  await openPanel();
  const preset = page.locator('[data-topology-preset="step-through"]');
  const initial = await edit(() => preset.press('Enter'));
  assert.equal(topology(initial).step_through.spacing_diameters, 1.5);
  assert.equal(await preset.isDisabled(), true);
  assert.equal(await top.count(), 1);
  assert.equal(await input('single').isChecked(), false);
  await shot('twin-default');

  await input('head').fill('200');
  await submit.press('Enter');
  await alert.waitFor({state:'visible'});
  assert.equal(topology(await read()).step_through.head_offset_mm, 0);
  assert.equal(await input('head').inputValue(), '200');
  await shot('rejected');

  await input('head').fill('6');
  await input('seat').fill('9');
  await input('spacing').fill('1.6');
  await input('bridge').press('Space');
  await input('lower').fill('58');
  const modified = await edit(() => submit.press('Enter'));
  assert.deepEqual(topology(modified).step_through, {spacing_diameters:1.6, head_offset_mm:6, seat_offset_mm:9});
  assert.equal(topology(modified).extra_tubes[0].end.fraction, .58);
  assert.equal(await bridge.count(), 1);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await shot('bridge-applied');

  await edit(async () => {
    await input('single').press('Space');
    await submit.press('Enter');
  });
  assert.equal(await top.count(), 0);
  assert.equal(await bridge.count(), 0);
  await shot('single-applied');

  await closePanel();
  const restored = await edit(() => page.locator('#undo-edit').click());
  assert.deepEqual(restored.document, modified.document);
  for (const view of ['top', 'seat_plan', 'side']) {
    await edit(() => page.locator(`[data-view="${view}"]`).click());
    assert.equal(await top.count(), 1);
    assert.equal(await bridge.count(), 1);
    await shot('view-' + view);
  }
  const downloadEvent = page.waitForEvent('download');
  await page.locator('#save').click();
  const download = await downloadEvent;
  const buffer = await fs.readFile(await download.path());
  const reopened = await edit(() => load({name:'twin.json', mimeType:'application/json', buffer}));
  assert.deepEqual(topology(reopened), topology(modified));
  await shot('reopened');
  assert.deepEqual(errors, []);
  return 'legacy, preset, rejection, edited twin, bridge, single, Undo, three views and save/reopen';
}

(async () => {
  if (process.argv.includes('--zoom')) {
    const context = await chromium.launchPersistentContext('', {
      channel:'chrome', locale:'en', viewport:null, args:['--window-size=1800,1060'],
    });
    try {
      const page = context.pages()[0];
      await page.goto(url);
      const width = await page.evaluate(() => innerWidth);
      await page.goto('chrome://settings');
      await page.evaluate(() => new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve)));
      await page.goto(url);
      assert.ok(Math.abs(width / 2 - await page.evaluate(() => innerWidth)) < 2);
      console.log(`${edition} zoom: ${await exercise(page, 'zoom')}`);
    } finally { await context.close(); }
    return;
  }
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chrome"});
  try {
    for (const [scenario, width, height, deviceScaleFactor] of scenarios) {
      const context = await browser.newContext({locale:'en', viewport:{width, height}, deviceScaleFactor,
        isMobile:scenario !== 'desktop', hasTouch:scenario !== 'desktop'});
      try {
        const page = await context.newPage();
        console.log(`${edition} ${scenario}: ${await exercise(page, scenario)}`);
      } finally { await context.close(); }
    }
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
