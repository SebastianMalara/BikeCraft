#!/usr/bin/env node
/* Opt-in pilot witness: real worker, drawing, validation and undo. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const root = path.resolve(__dirname,'../..');
const base = process.env.BIKECRAFT_PILOT_URL || 'http://127.0.0.1:8776';
const report = [];
async function exercise(page, mode) {
  const errors = [], requests = [];
  page.on('pageerror',error=>errors.push(error.message));
  page.on('request',request=>{ if (request.url().includes('/api/preview')) requests.push(request.url()); });
  await page.addInitScript(() => {
    window.__pilotWorkers=[];
    const OriginalWorker=window.Worker;
    window.Worker=class extends OriginalWorker { constructor(url, options) { super(url, options); window.__pilotWorkers.push(String(url)); } };
  });
  const started = Date.now();
  await page.goto(base+'/pilot');
  await page.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
  const startup = Date.now()-started;
  const field=page.getByLabel('Reach (mm)'), apply=page.getByRole('button',{name:'Aggiorna disegno'}), undo=page.getByRole('button',{name:'Annulla'});
  assert.equal(await field.inputValue(),'382');
  assert.equal(await field.getAttribute('aria-describedby'),'reach-help status');
  await field.focus(); await page.keyboard.press('Tab');
  assert.equal(await apply.evaluate(el=>el===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__pilotWorkers), ['/core-worker.js']);
  const original=await page.locator('#drawing').innerHTML();
  assert.ok(original.includes('<svg'));
  assert.equal(await undo.isDisabled(),true);
  await field.fill('10'); await apply.press('Enter');
  await page.locator('#status').filter({hasText:'estremi esclusi'}).waitFor();
  assert.equal(await page.locator('#drawing').innerHTML(),original);
  await field.fill('410');
  const editStart=Date.now(); await apply.press('Enter');
  await page.locator('#status').filter({hasText:'Disegno aggiornato.'}).waitFor();
  const edit=Date.now()-editStart;
  const changed=await page.locator('#drawing').innerHTML(); assert.notEqual(changed,original);
  await undo.press('Enter'); await page.locator('#status').filter({hasText:'Ultima modifica annullata.'}).waitFor();
  assert.equal(await page.locator('#drawing').innerHTML(),original);
  assert.equal(await field.inputValue(),'382');
  assert.equal(await undo.isDisabled(),true);
  assert.deepEqual(requests,[]); assert.deepEqual(errors,[]);
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
  const inspection=await page.evaluate(()=>({
    accessibleInput:document.querySelector('label[for="reach"]')?.textContent,
    liveStatus:document.querySelector('#status')?.getAttribute('role'),
    drawingLabel:document.querySelector('#drawing')?.getAttribute('aria-label'),
    jsHeapBytes:performance.memory?.usedJSHeapSize ?? null,
    resources:performance.getEntriesByType('resource').map(r=>({name:new URL(r.name).pathname,transferBytes:r.transferSize,decodedBytes:r.decodedBodySize})),
  }));
  await page.screenshot({path:path.join(root,'build/leptos-pilot',`pilot-${mode}.png`),animations:'disabled'});
  report.push({mode,startup_ms:startup,edit_ms:edit,...inspection});
}
async function main(){
  for(const mode of ['desktop','mobile','zoom']){
    const zoom=mode==='zoom', profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-leptos-')):null;
    const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
    const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']})
      :await browser.newContext({viewport:{width:mode==='mobile'?390:1100,height:844}});
    try{
      const page=zoom?context.pages()[0]:await context.newPage();
      if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
      await exercise(page,mode);
      if(zoom) assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    }finally{await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
  }
  const out=path.join(root,'build/leptos-pilot/report.json');
  fs.writeFileSync(out,JSON.stringify({scope:'Local pilot only; single un-warmed run per layout; JS heap is a nonstandard browser estimate and may be unavailable.',results:report},null,2)+'\n');
  console.log(`Pilot passed; measurements: ${out}`);
}
main().catch(error=>{console.error(error);process.exitCode=1;});
