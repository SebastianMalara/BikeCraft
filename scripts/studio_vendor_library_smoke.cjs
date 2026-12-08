#!/usr/bin/env node
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const {chromium} = require('playwright');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const fixture = execFileSync(python, ['-c',
  "import json; from bikecraft import native_runtime as n; " +
  "d=n.run('project.new',{'preset':'road'})['document']; " +
  "print(json.dumps(n.run('assembly.brakes',{'document':d,'changes':{'front':{'track_width_mm':17,'mount_family':'post_mount'}}})['document']))"], {encoding:'utf8'});

async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', e => {
    window.__preview = e.detail;
    window.__count = (window.__count || 0) + 1;
  }));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  await page.locator('#panel-tubes > summary').press('Enter');
  await page.locator('#field-down_tube-supplier').selectOption('dedacciai');
  await page.locator('#field-down_tube-series').selectOption('Dedacciai Steel (2025)');
  const tube = page.locator('#field-down_tube option[value="MTQ380B806"]');
  assert.equal(await tube.count(), 1);
  await page.locator('#field-down_tube').press('Escape');
  const count = await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'disc.json',mimeType:'application/json',buffer:Buffer.from(fixture)});
  await page.waitForFunction(n => window.__count > n, count);
  await page.locator('#save:enabled').waitFor();
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  const select = dialog.locator('#library-preset');
  await dialog.locator('#library-family').selectOption('stem');
  assert.equal(await select.locator('option').filter({hasText:'Ritchey'}).count(), 37);
  await dialog.locator('#library-family').selectOption('disc_rotor');
  await dialog.locator('#library-slot').selectOption('rotor_front');
  assert.equal(await select.locator('option').filter({hasText:/Shimano|SRAM/}).count(), 27);
  await select.selectOption(JSON.stringify(['shimano-rt-6b750-220', 1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-confirm:visible').waitFor();
  const before = await page.evaluate(() => window.__count);
  await dialog.locator('#library-confirm').press('Enter');
  await page.waitForFunction(n => window.__count > n, before);
  const brake = await page.evaluate(() => window.__preview.document.brakes.front);
  assert.equal(brake.rotor_diameter_mm, 220);
  assert.equal(brake.rotor_thickness_mm, 2.2);
  assert.equal(brake.track_width_mm, 17);
  assert.equal(brake.mount_family, 'post_mount');
  await page.locator('#save:enabled').waitFor();
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = JSON.parse(fs.readFileSync(await download.path(), 'utf8'));
  assert.equal(saved.component_presets.rotor_front.id, 'shimano-rt-6b750-220');
  const reopen = await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles(await download.path());
  await page.waitForFunction(n => window.__count > n, reopen);
  assert.deepEqual(await page.evaluate(() => window.__preview.document.brakes.front), brake);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}

(async () => {
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [width, height] of [[1366,768], [844,390], [720,844], [390,844]]) {
      const page = await browser.newPage({viewport:{width,height}});
      await exercise(page);
      await page.close();
      console.log(`Vendor component library passed at ${width} × ${height}.`);
    }
    console.log('Vendor component library browser witness passed.');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
