#!/usr/bin/env node
/* Anonymous public browsing, explicit selection and dirty-project recovery. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL;

async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview',event=>{window.__preview=event.detail;window.__count=(window.__count||0)+1;}));
  await page.goto(base);
  await page.waitForFunction(()=>window.__preview && !document.querySelector('#save').disabled);
  const panel=page.locator('#panel-project');
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#field-name').fill('Modifica non salvata');
  await page.locator('#field-name').press('Tab');
  await page.waitForFunction(()=>window.__preview.document.geometry.name==='Modifica non salvata');
  const original=await page.evaluate(()=>window.__preview.document);
  await page.locator('#open-project-archive').press('Enter');
  const dialog=page.locator('#project-archive-dialog');
  await dialog.locator('#archive-controls:enabled').waitFor();
  await dialog.locator('#archive-public > summary').press('Enter');
  assert.ok(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth));
  const query=dialog.locator('#archive-public-query');
  await query.fill('nessuna');await dialog.locator('#archive-public-search').press('Enter');
  await dialog.locator('#archive-public-status').filter({hasText:'Nessun progetto trovato'}).waitFor();
  assert.equal(await dialog.locator('#archive-public-open').isDisabled(),true);
  await query.fill('alpina');await dialog.locator('#archive-public-search').press('Enter');
  const results=dialog.locator('#archive-public-results'); await results.waitFor({state:'visible'});
  await page.waitForFunction(()=>!document.querySelector('#archive-public-results').disabled);
  assert.equal(await dialog.locator('#archive-public-open').isDisabled(),true);
  const id=await results.locator('option').nth(1).getAttribute('value');await results.selectOption(id);
  const reject=page.waitForEvent('dialog').then(d=>d.dismiss());
  await dialog.locator('#archive-public-open').press('Enter');await reject;
  assert.deepEqual(await page.evaluate(()=>window.__preview.document),original);
  const accept=page.waitForEvent('dialog').then(d=>d.accept());
  await dialog.locator('#archive-public-open').press('Enter');await accept;
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>window.__preview.document.geometry.name==='Progetto pubblico Alpina');
  await page.locator('#save:enabled').waitFor();
  const opened=await page.evaluate(()=>window.__preview.document);
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const saved=fs.readFileSync(await download.path());
  const count=await page.evaluate(()=>window.__count);
  await page.locator('#file').setInputFiles({name:'public.json',mimeType:'application/json',buffer:saved});
  await page.waitForFunction(previous=>window.__count>previous,count);
  await page.locator('#save:enabled').waitFor();
  await page.waitForFunction(expected=>JSON.stringify(window.__preview.document)===JSON.stringify(expected),opened);
}
async function main() {
  const zoom=process.env.BIKECRAFT_PUBLIC_ARCHIVE_ZOOM==='1';
  const profile=zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-public-')) : null;
  const browser=zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context=zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']}) : null;
  try {
    if (zoom) {
      const page=context.pages()[0];await page.goto('chrome://settings/');
      await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');
      await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));await exercise(page);
      assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    } else for (const [width, height] of [[1366,768],[844,390],[1100,844],[390,844]]) {
      const page = await browser.newPage({locale: 'it-IT', viewport:{width,height}, hasTouch:width === 844});
      await exercise(page);
      await page.close();
      console.log(`Public archive checks passed at ${width}x${height}.`);
    }
    console.log('Public archive browser witness passed.');
  } finally {if(context)await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
