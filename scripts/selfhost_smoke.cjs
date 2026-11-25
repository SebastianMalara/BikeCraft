#!/usr/bin/env node
// Real installed-package smoke. Optional password is read from a file, never logged.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {chromium} = require('playwright');

async function main() {
  const base = process.env.BIKECRAFT_STUDIO_URL;
  const output = process.env.BIKECRAFT_UX_ARTIFACTS;
  assert.ok(base && output, 'Set BIKECRAFT_STUDIO_URL and BIKECRAFT_UX_ARTIFACTS');
  fs.mkdirSync(output, {recursive: true});
  const passwordFile = process.env.BIKECRAFT_SMOKE_PASSWORD_FILE;
  const httpCredentials = passwordFile ? {username: 'bikecraft', password: fs.readFileSync(passwordFile, 'utf8').trim()} : undefined;
  if (httpCredentials) {
    for (const resource of ['/', '/api/project', '/wasm/bikecraft_wasm_bg.wasm']) {
      assert.equal((await fetch(base + resource)).status, 401, 'Anonymous request must be denied');
    }
  }
  const browser = await chromium.launch({executablePath: process.env.BIKECRAFT_BROWSER_EXECUTABLE || undefined});
  try {
    const context = await browser.newContext({httpCredentials, acceptDownloads: true, viewport: {width: 1650, height: 1000}});
    const page = await context.newPage();
    const shot = name => page.screenshot({path: path.join(output, name + '.png')});
    const preview = async action => {
      const previous = await page.evaluate(() => window.__previewCount || 0);
      await action();
      await page.waitForFunction(n => window.__previewCount > n, previous, {timeout: 60000});
      await page.locator('#save:enabled').waitFor();
      return page.evaluate(() => window.__packagePreview);
    };
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
      window.__previewCount = (window.__previewCount || 0) + 1;
      window.__packagePreview = event.detail;
    }));
    await page.goto(base);
    await page.locator('#save:enabled').waitFor({timeout: 60000});
    await shot('01-studio');
    const road = fs.readFileSync(path.join(__dirname, '../tests/fixtures/core_contract/v1/road.json'));
    await preview(() => page.locator('#file').setInputFiles({name: 'road.json', mimeType: 'application/json', buffer: road}));
    await shot('02-imported-road');
    const reach = page.locator('#field-reach');
    if (!(await reach.isVisible())) await page.locator('#panel-geometry > summary').click();
    await shot('03-geometry');
    const before = Number(await reach.inputValue());
    const assertGroundReach = (preview, expected) =>
      assert.ok(Math.abs(preview.ground_controls.reach - expected) < 1e-6,
        `Ground reach ${preview.ground_controls.reach} mm, expected ${expected} mm`);
    async function changeReach(value) {
      const edited = await preview(async () => {
        await reach.fill(String(value));
        await reach.press('Enter');
      });
      assertGroundReach(edited, value);
      return edited.document;
    }
    const edited = await changeReach(before + 5);
    await shot('04-reach-edited');
    const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
    const document = JSON.parse(fs.readFileSync(await saved.path(), 'utf8'));
    assert.deepEqual(document, edited);
    await saved.saveAs(path.join(output, 'edited.json'));
    await page.screenshot({path: path.join(output, 'studio-package.png')});
    await changeReach(before + 10);
    await shot('06-second-edit');
    // Reopening replaces the second unsaved edit. Confirm that specific prompt.
    page.once('dialog', dialog => dialog.accept());
    const reopened = await preview(() => page.locator('#file').setInputFiles(path.join(output, 'edited.json')));
    assert.deepEqual(reopened.document, document);
    assertGroundReach(reopened, before + 5);
    assert.equal(Number(await reach.inputValue()), before + 5);
    await shot('07-reopened');
    await page.locator('#open-drawing-export').click();
    await shot('08-drawing-export');
    const [svg] = await Promise.all([page.waitForEvent('download'), page.locator('#export-svg').click()]);
    assert.match(fs.readFileSync(await svg.path(), 'utf8'), /<svg/);
    await svg.saveAs(path.join(output, 'drawing.svg'));
    await shot('09-svg');
    await page.locator('#drawing-export-close').click();
    await shot('10-close-export');
    await page.locator('#build').click();
    await shot('11-build');
    await page.locator('#build-step').click();
    await shot('12-building-step');
    await page.locator('#freecad-download:visible').waitFor({timeout: 180000});
    const [step] = await Promise.all([page.waitForEvent('download'), page.locator('#freecad-download').click()]);
    const data = fs.readFileSync(await step.path(), 'utf8');
    assert.ok(data.startsWith('ISO-10303-21;'));
    assert.equal((data.match(/MANIFOLD_SOLID_BREP/g) || []).length, 9);
    await step.saveAs(path.join(output, 'model.step'));
    await page.screenshot({path: path.join(output, 'studio-step-package.png')});
    assert.deepEqual(errors, []);
    fs.writeFileSync(path.join(output, 'result.json'), JSON.stringify({base, reachBefore: before, reachAfter: before + 5,
      constructionReach: document.geometry.reach,
      reopened: true, svg: true, stepSolids: 9, browserErrors: errors, authenticated: !!httpCredentials}, null, 2));
    await context.close();
  } finally {
    await browser.close();
  }
  console.log('Self-hosted Studio: dimension edit, JSON, SVG and real OCP STEP export passed.');
}
main().catch(error => {console.error(error); process.exitCode = 1;});
