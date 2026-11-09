#!/usr/bin/env node
const assert=require('node:assert/strict');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
(async()=>{
 const zoom=process.argv.includes('--zoom'),profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-embedded-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try {for(const width of zoom?[720]:[1366,390]){
  const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width,height:844},acceptDownloads:true});
  const page=zoom?context.pages()[0]:await context.newPage(),errors=[],workers=[];page.on('pageerror',e=>errors.push(e.message));page.on('worker',w=>workers.push(w.url()));
  if(process.argv.includes('--large-text'))await page.addInitScript(()=>localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,large_text:true})));
  await page.addInitScript(()=>{
   window.__previewCount=0;
   document.addEventListener('bikecraft:preview',({detail})=>{
    window.__preview=detail;
    window.__previewCount++;
   });
   const Native=window.Worker;window.__hold=false;window.__fail=false;window.__release=()=>{window.__held?.();window.__held=null;};
   window.Worker=class extends Native {
    postMessage(packet,...rest){if(packet.payload?.operation==='project.geometry')this.target=packet.id;super.postMessage(packet,...rest);}
    addEventListener(type,listener,options){if(type!=='message')return super.addEventListener(type,listener,options);return super.addEventListener(type,e=>{
      if(e.data.id===this.target && e.data.type==='success' && window.__fail){window.__fail=false;listener.call(this,{data:{...e.data,type:'unavailable',message:'test failure'}});return;}
      if(e.data.id===this.target && e.data.type==='success' && window.__hold){window.__hold=false;window.__held=()=>listener.call(this,e);return;}
      listener.call(this,e);
    },options);}
   };
  });
  if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
  await page.goto(base+'/?leptos_sleeve=1');await page.locator('#save:enabled').waitFor();await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='ready');
  if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');
  await page.locator('#seat-sleeve-entry > summary').press('Enter');
  const entry=page.locator('#seat-sleeve-edit'),standard=page.locator('#seat-sleeve-dialog');
  const dialog=page.getByRole('dialog',{name:'Manicotto superiore del piantone'});
  const open=async()=>{await entry.press('Enter');await dialog.waitFor();await page.waitForFunction(()=>document.activeElement?.name==='length_mm');assert.equal(await standard.isVisible(),false);};
  const len=()=>dialog.locator('[name=length_mm]'),apply=()=>dialog.getByRole('button',{name:'Applica manicotto'});
  await open();if(process.argv.includes('--large-text'))assert.equal(await page.locator('html').getAttribute('data-large-text'),'true');assert.equal(await dialog.evaluate(e=>e.scrollWidth<=e.clientWidth+1),true);assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  if(!zoom && width===390){const out=process.env.BIKECRAFT_UX_ARTIFACTS || path.resolve(__dirname,'../../../build/leptos-pilot');fs.mkdirSync(out,{recursive:true});await page.screenshot({path:path.join(out,'studio-host-sleeve-390.png')});}
  await len().fill('70');await dialog.getByRole('button',{name:'Annulla'}).press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve??null),null);
  await open();await len().fill('65');await apply().press('Enter');await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===65);await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>!window.__preview.document.geometry.seat_sleeve);
  await page.locator('#redo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===65);
  // A newer real Studio transaction supersedes an in-flight sleeve edit.
  await open();await len().fill('85');await page.evaluate(()=>window.__hold=true);await apply().press('Enter');await page.waitForFunction(()=>Boolean(window.__held));
  const oldReach=await page.evaluate(()=>window.__preview.document.geometry.reach);
  const newer=await page.evaluate(async reach=>(await import('/studio.js')).commitProjectEdit('project.geometry',{changes:{reach:reach+3}},'Nuova modifica'),oldReach);
  assert.equal(newer,true);await page.evaluate(()=>window.__release());
  assert.equal(await dialog.isVisible(),true);assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
  assert.equal(await page.evaluate(()=>window.__preview.document.geometry.reach),oldReach+3);
  await dialog.getByRole('button',{name:'Annulla'}).press('Enter');await page.locator('#undo-edit').press('Enter');
  await page.waitForFunction(reach=>window.__preview.document.geometry.reach===reach,oldReach);
  await open();await len().fill('300');await dialog.getByText('Posizione e gioco').press('Enter');await dialog.locator('[name=setback_mm]').fill('300');await apply().press('Enter');
  await dialog.getByRole('alert').filter({hasText:'restare sopra la piega'}).waitFor();await page.waitForFunction(()=>document.activeElement?.id==='host-sleeve-error');
  await dialog.getByRole('button',{name:'Annulla'}).press('Enter');
  await open();await len().fill('80');await page.evaluate(()=>window.__hold=true);await apply().press('Enter');await page.waitForFunction(()=>Boolean(window.__held));
  await dialog.getByRole('button',{name:'Annulla'}).press('Enter');await dialog.waitFor({state:'hidden'});await page.evaluate(()=>window.__release());
  await page.locator('#save:enabled').waitFor();assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
  await open();await len().fill('75');await page.evaluate(()=>window.__fail=true);await apply().press('Enter');
  await dialog.waitFor({state:'hidden'});await page.locator('#retry-core:visible').waitFor();await page.waitForFunction(()=>document.activeElement?.id==='retry-core');await page.locator('#retry-core').press('Enter');await page.locator('#save:enabled').waitFor();
  assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
  await open();await len().fill('75');await apply().press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===75);
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await require('node:fs/promises').readFile(await download.path());
  const beforeReopen=await page.evaluate(()=>window.__previewCount);
  await page.locator('#file').setInputFiles({name:'saved.json',mimeType:'application/json',buffer});
  await page.waitForFunction(count=>window.__previewCount>count && document.querySelector('#undo-edit').disabled &&
   !document.querySelector('#save').disabled && window.__preview.document.geometry.seat_sleeve?.length_mm===75,beforeReopen);
  for(const selector of ['#panel-tubes','#seat-sleeve-entry']){
   const details=page.locator(selector);
   if(!await details.evaluate(element=>element.open))await details.locator(':scope > summary').press('Enter');
   if(selector==='#panel-tubes')await page.locator('#tube-member').selectOption('seat_tube');
  }
  await open();assert.equal(await len().inputValue(),'75');
  await dialog.getByRole('button',{name:'Rimuovi manicotto'}).press('Enter');await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>!window.__preview.document.geometry.seat_sleeve);
  await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===75);
  await page.locator('#seat-sleeve-edit-lower').press('Enter');const lower=page.getByRole('dialog',{name:'Manicotto inferiore del piantone'});await lower.waitFor();
  assert.equal(await standard.isVisible(),false);await lower.getByRole('button',{name:'Annulla'}).press('Enter');await lower.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit-lower');
  await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='true').catch(async e=>{console.error('Lock debug',await page.evaluate(()=>({status:document.querySelector('#status').textContent,pressed:document.querySelector('#lock-frame').getAttribute('aria-pressed'),doc:window.__preview.document.constraints,active:document.activeElement.outerHTML})));throw e;});assert.equal(await entry.isDisabled(),true);
  assert.deepEqual(errors,[]);assert.equal(workers.length,2,'one Studio Worker and one recovery Worker');assert.ok(workers.every(url=>new URL(url).pathname==='/core-worker.js'));
  await context.close();console.log(`Embedded Leptos sleeve: ${width}px passed.`);
 }}finally{if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
