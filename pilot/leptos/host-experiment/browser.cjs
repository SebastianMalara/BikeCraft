#!/usr/bin/env node
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{
 const zoom=process.argv.includes('--zoom'),profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-host-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try {for(const width of zoom?[720]:[1366,390]){
  const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width,height:844}}), page=zoom?context.pages()[0]:await context.newPage(), errors=[],workers=[];
  if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
  page.on('pageerror',e=>errors.push(e.message));page.on('worker',w=>workers.push(w.url()));
  await page.goto(base+'/pilot-host-sleeve');
  const form=page.locator('#host-sleeve-form'), length=form.locator('[name=length_mm]');
  await length.waitFor();if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);const state=()=>page.evaluate(()=>window.fakeSleeveHost.state());
  assert.equal(await length.inputValue(),'60');assert.equal(await page.locator('main').evaluate(e=>e.scrollWidth<=e.clientWidth+1),true);
  await length.fill('65');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.locator('#host-sleeve-status').filter({hasText:'aggiornato'}).waitFor();
  assert.equal((await state()).project.sleeve.length_mm,65);assert.equal((await state()).history.length,1);
  await length.fill('300');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.locator('#host-sleeve-error').filter({hasText:'Misure non valide'}).waitFor();
  await page.waitForFunction(()=>document.activeElement?.id==='host-sleeve-error');
  assert.equal((await state()).project.sleeve.length_mm,65);assert.equal(await length.inputValue(),'300');
  await page.evaluate(()=>window.fakeSleeveHost.lock(true));await page.waitForFunction(()=>document.querySelector('#host-sleeve-form fieldset').disabled);
  const calls=(await state()).calls.length;await page.evaluate(()=>window.__hostSleeveSubmit({length_mm:80}));assert.equal((await state()).calls.length,calls);
  await page.evaluate(()=>{window.fakeSleeveHost.lock(false);window.fakeSleeveHost.hold();});
  await length.fill('80');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.waitForFunction(()=>document.querySelector('#host-sleeve-form fieldset').disabled);
  await page.evaluate(()=>{window.fakeSleeveHost.replace();window.fakeSleeveHost.release();});
  await page.waitForFunction(()=>!document.querySelector('#host-sleeve-form fieldset').disabled);
  assert.equal((await state()).project.name,'Other fixture');assert.equal((await state()).project.sleeve,null);assert.equal((await state()).history.length,1);
  assert.equal(await page.locator('#host-sleeve-status').innerText(),'');
  await page.evaluate(()=>window.fakeSleeveHost.hold());await length.fill('72');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.waitForFunction(()=>document.querySelector('#host-sleeve-form fieldset').disabled);
  await page.evaluate(()=>{window.fakeSleeveHost.lock(true);window.fakeSleeveHost.release();});
  await page.waitForFunction(()=>window.fakeSleeveHost.state().locked);
  assert.equal((await state()).project.sleeve,null);await page.evaluate(()=>window.fakeSleeveHost.lock(false));
  await page.waitForFunction(()=>!document.querySelector('#host-sleeve-form fieldset').disabled);
  await length.fill('70');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.locator('#host-sleeve-status').filter({hasText:'aggiornato'}).waitFor();
  await form.getByRole('button',{name:'Rimuovi manicotto'}).press('Enter');
  await page.waitForFunction(()=>window.fakeSleeveHost.state().project.sleeve===null);
  const before=(await state()).history.length;
  await page.evaluate(()=>window.fakeSleeveHost.hold());await length.fill('75');await form.getByRole('button',{name:'Applica manicotto'}).press('Enter');
  await page.waitForFunction(()=>document.querySelector('#host-sleeve-form fieldset').disabled);
  await page.evaluate(()=>{window.fakeSleeveHost.dispose();window.fakeSleeveHost.release();});
  await form.waitFor({state:'detached'});await page.waitForTimeout(100);
  assert.equal((await state()).listeners,0);assert.equal((await state()).history.length,before);assert.deepEqual(errors,[]);assert.deepEqual(workers,[]);
  await context.close();console.log(`Leptos host-owned sleeve witness passed at ${width}px.`);
 }}finally{if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
