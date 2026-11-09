#!/usr/bin/env node
/* A bottle preset addresses one existing mount and preserves installation. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';

function project() {
  const code = "import json; from bikecraft import native_runtime as n; " +
    "d=n.run('project.new',{'preset':'road'})['document']; " +
    "print(json.dumps(n.run('assembly.accessories',{'document':d,'mounts':" +
    "[{'id':'bottle-a','bottle_diameter_mm':80,'bottle_offset_mm':-11}," +
    "{'id':'bottle-b','tube':'seat_tube','distance_mm':100}]})['document']))";
  return JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
}

async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
    window.__preview = event.detail;
    window.__count = (window.__count || 0) + 1;
  }));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  const count = await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'bottle.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project()))});
  await page.waitForFunction(previous => window.__count > previous,count);
  await page.locator('#save:enabled').waitFor();
  const before = await page.evaluate(() => window.__preview.document);
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('bottle');
  assert.equal(await dialog.locator('#library-preview').isDisabled(),true);
  assert.equal(await dialog.locator('#library-slot option').count(),3);
  await dialog.locator('#library-slot').selectOption('accessory_mount:bottle-a');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-bottle',1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-confirm:visible').waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document),before);
  assert.ok(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth));
  const previous = await page.evaluate(() => window.__count);
  await dialog.locator('#library-confirm').press('Enter');
  await page.waitForFunction(value => window.__count > value,previous);
  const after = await page.evaluate(() => window.__preview.document);
  assert.equal(after.accessories[0].bottle_diameter_mm,74);
  assert.equal(after.accessories[0].bottle_offset_mm,-11);
  assert.deepEqual(after.accessories[1],before.accessories[1]);
  assert.equal(after.component_presets['accessory_mount:bottle-a'].id,'generic-bottle');
  await page.locator('#save:enabled').waitFor();
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = JSON.parse(fs.readFileSync(await download.path(), 'utf8'));
  const last = await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'saved.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(saved))});
  await page.waitForFunction(value => window.__count > value,last);
  assert.deepEqual(await page.evaluate(() => window.__preview.document),after);
}

async function main() {
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const width of [1100,390]) {
      const page = await browser.newPage({viewport:{width,height:844}});
      await exercise(page);
      await page.close();
    }
    console.log('Bottle preset browser witness passed.');
  } finally { await browser.close(); }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
