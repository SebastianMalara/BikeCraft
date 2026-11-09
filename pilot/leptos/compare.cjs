#!/usr/bin/env node
/* Descriptive same-machine measurements; interfaces have different scope. */
const fs = require('node:fs');
const path = require('node:path');
const {chromium} = require('playwright');
const root = path.resolve(__dirname,'../..');
const base = process.env.BIKECRAFT_PILOT_URL || 'http://127.0.0.1:8776';
async function measure(browser,kind) {
  const context=await browser.newContext({viewport:{width:1100,height:844}});
  try {
    const page=await context.newPage();
    if(kind==='studio') await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__cmp=e.detail;}));
    const start=Date.now();await page.goto(base+(kind==='pilot'?'/pilot':'/'));
    if(kind==='pilot') await page.locator('#status').filter({hasText:'Disegno pronto'}).waitFor();
    else await page.locator('#save:enabled').waitFor();
    const startup=Date.now()-start;
    const startEdit=Date.now();
    if(kind==='pilot') {
      await page.locator('#reach').fill('410');await page.locator('#apply').press('Enter');
      await page.locator('#status').filter({hasText:'Disegno aggiornato'}).waitFor();
    } else {
      await page.locator('#field-reach').fill('410');
      await page.waitForFunction(()=>window.__cmp?.document?.geometry?.reach===410);
    }
    const interaction=Date.now()-startEdit;
    return {kind,startup_ms:startup,interaction_ms:interaction,...await page.evaluate(()=>({
      js_heap_bytes:performance.memory?.usedJSHeapSize??null,
      input_count:document.querySelectorAll('input').length,
      button_count:document.querySelectorAll('button').length,
      labeled_inputs:[...document.querySelectorAll('input')].filter(i=>i.labels?.length||i.getAttribute('aria-label')).length,
      live_regions:document.querySelectorAll('[aria-live],[role="status"],[role="alert"]').length,
      svg_count:document.querySelectorAll('svg').length,
    }))};
  } finally {await context.close();}
}
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});try {
  const rows=[];for(let i=0;i<3;i++)for(const kind of ['studio','pilot'])rows.push(await measure(browser,kind));
  const report={scope:'Descriptive local samples with different UI scope; no parity, performance or accessibility claim. JS heap excludes Worker and is nonstandard.',rows};
  const out=path.join(root,'build/leptos-pilot/comparison.json');fs.writeFileSync(out,JSON.stringify(report,null,2)+'\n');console.log(`Measurements: ${out}`);
} finally {await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
