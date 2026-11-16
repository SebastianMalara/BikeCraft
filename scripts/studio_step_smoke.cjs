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
  // Keyboard path: focus the toolbar button, open with Enter, Tab to STEP,
  // Escape closes the dialog and focus returns to the opener.
  await page.locator('#build').focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('#build-dialog');
  await dialog.locator('[data-l10n="build.dialog.step"]').filter({hasText:/STEP/}).waitFor();
  let tabs = 0;
  while (await page.evaluate(() => document.activeElement?.id) !== 'build-step') {
    assert.ok(++tabs <= 12, 'STEP action not reachable with Tab');
    await page.keyboard.press('Tab');
  }
  assert.ok(await page.evaluate(() => document.querySelector('#build-dialog').contains(document.activeElement)));
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('#build-dialog').open);
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'build');
  await page.keyboard.press('Enter');
  await dialog.locator('[data-l10n="build.dialog.step"]').filter({hasText:/STEP/}).waitFor();
  const build = page.locator('#build-step');
  const status = page.locator('#freecad-status');
  const error = page.locator('#freecad-error');
  const download = page.locator('#freecad-download');

  // Refused legacy-yoke geometry: the message names the field and no file appears.
  await load(page, yoke);
  while (await page.evaluate(() => document.activeElement?.id) !== 'build-step') await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await error.filter({hasText: 'geometry.chainstay_layout'}).waitFor({timeout: 60000});
  assert.match(await error.textContent(), /Questa geometria non può essere esportata in STEP/);
  assert.doesNotMatch(await error.textContent(), /FreeCAD/);
  assert.equal(await download.isVisible(), false);

  // Real direct export of a tubular frame.
  await load(page, road);
  await build.press('Enter');
  await status.filter({hasText: /STEP pronto · telaio · 9 solidi verificati · OCP/}).waitFor({timeout: 120000});
  assert.match(await status.textContent(), /progetto [0-9a-f]{12}/);
  assert.equal(await error.isHidden(), true);
  assert.equal((await download.textContent()).trim(), 'Scarica STEP');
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

  // Missing optional dependency: install guidance, previous file kept.
  await page.route('**/api/step-build', route => route.fulfill({status: 503, contentType: 'application/json',
    body: JSON.stringify({code: 'step_unavailable', install: 'pip install "bikecraft[step-ocp]"', error: 'missing'})}));
  await build.press('Enter');
  await error.filter({hasText: 'bikecraft[step-ocp]'}).waitFor();
  assert.equal(await download.isVisible(), true);
  await page.unroute('**/api/step-build');

  // Refusal again, then recovery without reload.
  await load(page, yoke);
  await build.press('Enter');
  await error.filter({hasText: 'geometry.chainstay_layout'}).waitFor({timeout: 60000});
  await load(page, road);
  await build.press('Enter');
  await status.filter({hasText: /STEP pronto · telaio/}).waitFor({timeout: 120000});
  assert.equal(await error.isHidden(), true);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  if (artifacts) await page.screenshot({path: path.join(artifacts, `studio-step-${mode}.png`)});
}

async function main() {
  const executablePath = process.env.BIKECRAFT_BROWSER_EXECUTABLE || undefined;
  const browser = await chromium.launch({executablePath});
  try {
    const viewports = {desktop: {width: 1366, height: 768}, mobile: {width: 390, height: 844},
                       reflow: {width: 720, height: 500}};
    for (const [mode, viewport] of Object.entries(viewports)) {
      const context = await browser.newContext({locale: 'it-IT', acceptDownloads: true, viewport});
      const page = await context.newPage();
      await page.addInitScript(() => document.addEventListener('bikecraft:preview',
        () => { window.__previewCount = (window.__previewCount || 0) + 1; }));
      const errors = []; page.on('pageerror', failure => errors.push(failure.message));
      await page.goto(base);
      await page.waitForFunction(() => window.__previewCount && !document.querySelector('#save').disabled);
      await witness(page, mode);
      assert.deepEqual(errors, []);
      await context.close();
    }
  } finally {
    await browser.close();
  }
  console.log('Direct STEP Studio smoke passed at 1366x768, 390x844 and 720x500.');
}
main().catch(failure => { console.error(failure); process.exitCode = 1; });
