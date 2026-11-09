#!/usr/bin/env node
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const mode of ['normal','missing','english']){
  const context=await browser.newContext(),page=await context.newPage(),loaded=[];
  if(mode==='english')await page.addInitScript(()=>localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,ui_language:'en'})));
  if(mode==='missing')await page.route('**/studio-sleeve-experiment.js',route=>route.abort());
  page.on('request',r=>{if(new URL(r.url()).pathname==='/studio-sleeve-experiment.js')loaded.push(r.url());});
  await page.goto(base+(mode==='normal'?'/':'/?leptos_sleeve=1'));await page.locator('#save:enabled').waitFor();
  if(mode==='missing')await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='unavailable');
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');
  await page.locator('#seat-sleeve-entry > summary').press('Enter');await page.locator('#seat-sleeve-edit').press('Enter');
  await page.locator('#seat-sleeve-dialog').waitFor();assert.equal(await page.locator('#host-sleeve-form').count(),0);
  if(mode==='missing'){assert.equal(loaded.length,1);assert.match(await page.locator('#seat-sleeve-entry').innerText(),/editor standard/);}else assert.equal(loaded.length,0);
  await context.close();console.log(`Studio standard fallback: ${mode} passed.`);
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
