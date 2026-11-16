#!/usr/bin/env node
/* A boss preset addresses one existing mount and preserves installation. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';

function project() {
  const code = "import json; from bikecraft import native_runtime as n; " +
    "d=n.run('project.new',{'preset':'road'})['document']; " +
    "print(json.dumps(n.run('assembly.brakes',{'document':d,'changes':{'front':{'rotor_diameter_mm':180,'mount_family':'post_mount'}}})['document']))";
  return JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
}
async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', e => { window.__preview=e.detail; window.__count=(window.__count||0)+1; }));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  const count=await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'disc.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project()))});
  await page.waitForFunction(n => window.__count>n,count);
  await page.locator('#save:enabled').waitFor();
  const panel=page.locator('#panel-project');
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog=page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('disc_caliper');
  await dialog.locator('#library-slot').selectOption('caliper_front');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-disc-caliper',1]));
  await dialog.locator('#library-preview').press('Enter');
  await dialog.locator('#library-confirm:visible').waitFor();
  assert.ok(await dialog.evaluate(e => e.scrollWidth<=e.clientWidth));
  const previous=await page.evaluate(() => window.__count);
  await dialog.locator('#library-confirm').press('Enter');
  await page.waitForFunction(n => window.__count>n,previous);
  const doc=await page.evaluate(() => window.__preview.document);
  assert.equal(doc.brakes.front.rotor_diameter_mm,180);
  assert.equal(doc.brakes.front.mount_family,'post_mount');
  assert.equal(doc.brakes.front.caliper_envelope.radial_length_mm,16);
  await page.locator('#save:enabled').waitFor();
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const saved=JSON.parse(fs.readFileSync(await download.path(),'utf8'));
  assert.deepEqual(saved.brakes.front.caliper_envelope,doc.brakes.front.caliper_envelope);
  const drive=page.locator('#panel-drivetrain');
  if (await drive.getAttribute('open')===null) await drive.locator(':scope > summary').press('Enter');
  const brakes=page.locator('#brake-panel');
  if (await brakes.getAttribute('open')===null) await brakes.locator(':scope > summary').press('Enter');
  const front=page.locator('#brake-front');
  if (await front.getAttribute('open')===null) await front.locator(':scope > summary').press('Enter');
  await front.getByText('Quote disco e attacco',{exact:true}).press('Enter');
  const envelope=front.getByText('Inviluppo pinza generico',{exact:true});
  await envelope.press('Enter');
  const radial=front.getByLabel('Estensione radiale',{exact:true});
  const editCount=await page.evaluate(() => window.__count);
  await radial.fill('20');
  await page.waitForFunction(n => window.__count>n,editCount);
  assert.equal(await page.evaluate(() => window.__preview.document.brakes.front.caliper_envelope.radial_length_mm),20);
  await radial.fill('9');
  await front.locator('#brake-front-radial_length_mm[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await page.locator('#save:enabled').waitFor();
  assert.equal(await radial.inputValue(),'20');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}

async function main() {
  const zoom = process.env.BIKECRAFT_CALIPER_ZOOM === '1';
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
    console.log('Caliper preset browser witness passed.');
  } finally {
    if (context) await context.close();
    if (browser) await browser.close();
    if (profile) fs.rmSync(profile,{recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
