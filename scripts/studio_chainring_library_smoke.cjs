#!/usr/bin/env node
/* A chainring preset preserves installed drivetrain placement. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';

function project(single=false) {
  const code="import json; from bikecraft import native_runtime as n; d=n.run('project.new',{'preset':'road'})['document']; " +
    "print(json.dumps(n.run('assembly.drivetrain',{'document':d,'changes':{'crank_length_mm':175,'crank_phase_deg':35,'selected_chainring':1}})['document']))";
  const result=JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
  result.drivetrain.chainrings[0].teeth=42;result.drivetrain.chainrings[1].teeth=26;
  if(single){result.drivetrain.chainrings.pop();result.drivetrain.selected_chainring=0;}
  return result;
}
async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview',e => {window.__preview=e.detail;window.__count=(window.__count||0)+1;}));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  const panel=page.locator('#panel-project');
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  let dialog=page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('chainring_set');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-chainring-set',1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-error:visible').waitFor();
  assert.match(await dialog.locator('#library-error').textContent(),/Configura prima una trasmissione/);
  await dialog.locator('#close-component-library').press('Enter');
  async function load(value) {
    const count=await page.evaluate(() => window.__count);
    await page.locator('#file').setInputFiles({name:'rings.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(value))});
    await page.waitForFunction(n => window.__count>n,count);
    await page.locator('#save:enabled').waitFor();
  }
  await load(project(true));
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  dialog=page.locator('#component-library');await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('chainring_set');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-chainring-set',1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-error:visible').waitFor();
  assert.match(await dialog.locator('#library-error').textContent(),/numero di corone deve coincidere/);
  await dialog.locator('#close-component-library').press('Enter');
  await load(project());
  const before=await page.evaluate(() => window.__preview.document);
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  dialog=page.locator('#component-library');await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('chainring_set');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-chainring-set',1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-confirm:visible').waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document),before);
  assert.ok(await dialog.evaluate(e => e.scrollWidth<=e.clientWidth));
  const previous=await page.evaluate(() => window.__count);
  await dialog.locator('#library-confirm').press('Enter');
  await page.waitForFunction(n => window.__count>n,previous);
  const after=await page.evaluate(() => window.__preview.document);
  assert.equal(after.drivetrain.crank_length_mm,175);
  assert.equal(after.drivetrain.crank_phase_deg,35);
  assert.equal(after.drivetrain.selected_chainring,1);
  assert.deepEqual(after.drivetrain.chainrings.map(r => r.teeth),[40,24]);
  assert.deepEqual(after.drivetrain.chainrings.map(r => r.chainline_mm),before.drivetrain.chainrings.map(r => r.chainline_mm));
  assert.deepEqual(after.drivetrain.cassette,before.drivetrain.cassette);
  await page.locator('#save:enabled').waitFor();
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const saved=JSON.parse(fs.readFileSync(await download.path(),'utf8'));
  const last=await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'saved.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(saved))});
  await page.waitForFunction(n => window.__count>n,last);
  assert.deepEqual(await page.evaluate(() => window.__preview.document),after);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth<=innerWidth));
}

async function main() {
  const zoom = process.env.BIKECRAFT_RING_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-bottle-')) : null;
  const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', 
    channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport:null, args:['--window-size=1440,1000'],
  }) : null;
  try {
    if (zoom) {
      const page = context.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
      await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
      await exercise(page);
      assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]), [720,2]);
    } else {
      for (const width of [1100,390]) {
        const page = await browser.newPage({locale: 'it-IT', viewport:{width,height:844}});
        await exercise(page);
        await page.close();
      }
    }
    console.log('Chainring set browser witness passed.');
  } finally {
    if (context) await context.close();
    if (browser) await browser.close();
    if (profile) fs.rmSync(profile,{recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
