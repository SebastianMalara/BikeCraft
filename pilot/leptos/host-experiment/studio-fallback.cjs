#!/usr/bin/env node
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const mode of ['normal','missing','english-missing']){
  const context=await browser.newContext(),page=await context.newPage(),loaded=[];
  if(mode==='english-missing')await page.addInitScript(()=>localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,ui_language:'en'})));
  if(mode!=='normal')await page.route('**/studio-sleeve-experiment.js',route=>route.abort());
  page.on('request',r=>{if(new URL(r.url()).pathname==='/studio-sleeve-experiment.js')loaded.push(r.url());});
  await page.goto(base+(mode==='normal'?'/':'/?leptos_sleeve=1'));await page.locator('#save:enabled').waitFor();
  if(mode!=='normal')await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='unavailable');
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');
  await page.locator('#seat-sleeve-entry > summary').press('Enter');await page.locator('#seat-sleeve-edit').press('Enter');
  const standard=page.locator('#seat-sleeve-dialog');await standard.waitFor();assert.equal(await page.locator('#host-sleeve-form').count(),0);
  await page.keyboard.press('Escape');await standard.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  await page.locator('#seat-sleeve-edit-lower').press('Enter');await standard.waitFor();assert.equal(await page.locator('#host-sleeve-form').count(),0);
  if(mode!=='normal'){assert.equal(loaded.length,1);const notice=await page.locator('#seat-sleeve-entry').innerText();assert.match(notice,mode==='missing'?/editor standard/:/standard editor/);}else assert.equal(loaded.length,0);
  await context.close();console.log(`Studio standard fallback: ${mode} passed.`);
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
