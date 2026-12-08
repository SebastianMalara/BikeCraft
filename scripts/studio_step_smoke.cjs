#!/usr/bin/env node
/* Direct OCP STEP from the Genera 3D dialog: real export, verified download,
   stale revision, refused geometry with the field to change, missing optional
   dependency, a real Tab/Escape focus path, at 1366x768, 390x844 and the
   720x500 reflow viewport.  Browser zoom and screen readers are not covered.

   Run against a local Studio server started with the optional OCP extension:
     BIKECRAFT_STUDIO_URL=http://127.0.0.1:8773 node scripts/studio_step_smoke.cjs
   BIKECRAFT_BROWSER_EXECUTABLE may point to a cached Chromium binary. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {chromium} = require('playwright');
const {tabTo} = require('./studio_smoke_input.cjs');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const road = JSON.parse(fs.readFileSync(path.join(__dirname, '../tests/fixtures/core_contract/v1/road.json')));
// The same frame with the legacy yoke chainstays, which have no explicit solid.
const yoke = structuredClone(road); yoke.geometry.chainstay_layout = 'legacy_yoke';

async function load(page, document) {
  const count = await page.evaluate(() => window.__previewCount);
  await page.locator('#file').setInputFiles({name: 'project.json', mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(document))});
  await page.waitForFunction(old => window.__previewCount > old, count);
  await page.locator('#save:enabled').waitFor();
}

async function witness(page, mode) {
  const screenshot = state => artifacts && page.screenshot({path: path.join(artifacts, `studio-step-${mode}-${state}.png`)});
  const build = page.locator('#build-step');
  const unreachable = /#build-step unreachable after 12 Tabs \(focus: (?:#[\w-]+|[a-z][\w-]*)\)/;
  await screenshot('ready');
  if (await page.locator('html[data-host-cad="unavailable"]').count()) {
    assert.ok(await page.locator('#build').isHidden());
    assert.ok(await page.locator('#build-dialog').isHidden());
    await assert.rejects(() => tabTo(page, 'build-step', 12), unreachable);
    return;
  }
  // Keyboard path: focus the toolbar button, open with Enter, Tab to STEP,
  // Escape closes the dialog and focus returns to the opener.
  await page.locator('#build').focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('#build-dialog');
  await dialog.locator('[data-l10n="build.dialog.step"]').filter({hasText:/STEP/}).waitFor();
  await tabTo(page, 'build-step', 12);
  assert.ok(await page.evaluate(() => document.querySelector('#build-dialog').contains(document.activeElement)));
  await screenshot('focused');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('#build-dialog').open);
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'build');
  await page.keyboard.press('Enter');
  await dialog.locator('[data-l10n="build.dialog.step"]').filter({hasText:/STEP/}).waitFor();
  const status = page.locator('#freecad-status');
  const error = page.locator('#freecad-error');
  const download = page.locator('#freecad-download');
  const expectYokeRefusal = async () => {
    const refusal = error.filter({hasText: /STEP non può esportare questo carro.*Tipo di carro.*Due foderi tubolari.*Il progetto non è stato modificato/});
    await refusal.waitFor({timeout: 60000});
    assert.doesNotMatch(await refusal.textContent(), /FreeCAD|geometry\.chainstay_layout/);
    assert.ok(await page.locator('#step-show-chainstays').isVisible());
  };

  // Refused legacy-yoke geometry: the message names the field and no file appears.
  await load(page, yoke);
  await build.evaluate(button => { button.hidden = true; });
  try {
    await assert.rejects(() => tabTo(page, 'build-step', 12), unreachable);
    await screenshot('unreachable');
  } finally {
    await build.evaluate(button => { button.hidden = false; });
  }
  await tabTo(page, 'build-step', 12);
  await page.keyboard.press('Enter');
  await expectYokeRefusal();
  assert.equal(await download.isVisible(), false);
  await screenshot('refused');

  // Real direct export of a tubular frame.
  await load(page, road);
  await build.press('Enter');
  await status.filter({hasText: /STEP pronto · telaio · 9 solidi verificati · OCP/}).waitFor({timeout: 120000});
  assert.match(await status.textContent(), /progetto [0-9a-f]{12}/);
  assert.equal(await error.isHidden(), true);
  assert.equal((await download.textContent()).trim(), 'Scarica STEP');
  await screenshot('download');
  const [file] = await Promise.all([page.waitForEvent('download'), download.press('Enter')]);
  assert.equal(file.suggestedFilename(), 'model.step');
  const data = fs.readFileSync(await file.path());
  assert.equal(data.subarray(0, 13).toString(), 'ISO-10303-21;');
  assert.equal((data.toString().match(/MANIFOLD_SOLID_BREP/g) || []).length, 9);
  if (artifacts) fs.copyFileSync(await file.path(), path.join(artifacts, `studio-${mode}.step`));

  // A new revision marks the file as stale but keeps it downloadable.
  const changed = structuredClone(road); changed.geometry.name = 'Revisione successiva';
  await load(page, changed);
  await status.filter({hasText: 'della revisione precedente'}).waitFor();
  assert.equal(await download.isVisible(), true);
  await screenshot('stale');

  // Missing optional dependency: install guidance, previous file kept.
  await page.route('**/api/step-build', route => route.fulfill({status: 503, contentType: 'application/json',
    body: JSON.stringify({code: 'step_unavailable', install: 'pip install "bikecraft[step-ocp]"', error: 'missing'})}));
  await build.press('Enter');
  await error.filter({hasText: 'bikecraft[step-ocp]'}).waitFor();
  assert.equal(await download.isVisible(), true);
  await screenshot('dependency');
  await page.unroute('**/api/step-build');

  // Refusal again, then recovery without reload.
  await load(page, yoke);
  await build.press('Enter');
  await expectYokeRefusal();
  await load(page, road);
  await build.press('Enter');
  await status.filter({hasText: /STEP pronto · telaio/}).waitFor({timeout: 120000});
  assert.equal(await error.isHidden(), true);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await screenshot('recovered');
}

async function main() {
  if (artifacts) fs.mkdirSync(artifacts, {recursive:true});
  const executablePath = process.env.BIKECRAFT_BROWSER_EXECUTABLE || undefined;
  const browser = await chromium.launch({executablePath});
  try {
    const viewports = {desktop: {width: 1366, height: 768}, landscape: {width: 844, height: 390},
                       mobile: {width: 390, height: 844},
                       reflow: {width: 720, height: 500}};
    for (const [mode, viewport] of Object.entries(viewports)) {
      const deviceScaleFactor = Math.ceil(Math.max(1650 / viewport.width, 962 / viewport.height));
      const context = await browser.newContext({locale: 'it-IT', acceptDownloads: true, viewport, deviceScaleFactor});
      const page = await context.newPage();
      await page.addInitScript(() => document.addEventListener('bikecraft:preview',
        () => { window.__previewCount = (window.__previewCount || 0) + 1; }));
      const errors = []; page.on('pageerror', failure => errors.push(failure.message));
      await page.goto(base);
      await page.waitForFunction(() => window.__previewCount && !document.querySelector('#save').disabled);
      await witness(page, mode);
      assert.deepEqual(errors, []);
      console.log(`STEP availability and keyboard checks passed at ${viewport.width}x${viewport.height}.`);
      await context.close();
    }
  } finally {
    await browser.close();
  }
}
main().catch(failure => { console.error(failure); process.exitCode = 1; });
