#!/usr/bin/env node
// Use only a disposable installed wheel; restore its asset even on failure.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const {chromium}=require('playwright');
const file=process.env.BIKECRAFT_PILOT_TAMPER_FILE;
if(!file)throw new Error('Set BIKECRAFT_PILOT_TAMPER_FILE to the disposable installed adapter.');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{
 const original=fs.readFileSync(file);let browser;
 try{
  fs.writeFileSync(file,Buffer.concat([original,Buffer.from('\n// tamper witness\n')]));
  browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  const page=await browser.newPage();let status;
  page.on('response',r=>{if(new URL(r.url()).pathname==='/studio-sleeve-experiment.js')status=r.status();});
  await page.goto(base+'/?leptos_sleeve=1');await page.locator('#save:enabled').waitFor();
  await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='unavailable');assert.equal(status,503);
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');
  await page.locator('#seat-sleeve-entry > summary').press('Enter');
  assert.match(await page.locator('#seat-sleeve-entry').innerText(),/editor standard/);
  await page.locator('#seat-sleeve-edit').press('Enter');await page.locator('#seat-sleeve-dialog').waitFor();
  assert.equal(await page.locator('#host-sleeve-form').count(),0);
  console.log('Installed tampered adapter: HTTP 503 and visible standard-editor fallback passed.');
 }finally{if(browser)await browser.close();fs.writeFileSync(file,original);}
})().catch(e=>{console.error(e);process.exitCode=1;});
