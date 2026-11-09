#!/usr/bin/env node
// Confirm what the separate pilot does with Studio's saved accessibility preferences.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  const context=await browser.newContext({viewport:{width:390,height:844}});
  try {
    await context.addInitScript(()=>localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,ui_language:'en',large_text:true})));
    const studio=await context.newPage();await studio.goto(base+'/');await studio.locator('#save:enabled').waitFor();
    await studio.waitForFunction(()=>document.documentElement.lang==='en' && document.documentElement.dataset.largeText==='true');
    const pilot=await context.newPage();await pilot.goto(base+'/pilot-seat-sleeve');
    await pilot.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
    assert.equal(await pilot.locator('html').getAttribute('lang'),'it');
    assert.notEqual(await pilot.locator('html').getAttribute('data-large-text'),'true');
    assert.equal(await pilot.getByRole('heading',{name:'Studio sperimentale · manicotto superiore'}).count(),1);
    console.log('Studio applies saved English/large text; isolated pilot remains Italian and does not apply Studio large-text preference.');
  } finally {await context.close();await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
