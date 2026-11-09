#!/usr/bin/env node
// Compare real Studio's standard and opt-in editors on the same project/Worker.
const assert=require('node:assert/strict'),fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
async function exercise(page,kind,width){
 const errors=[],workers=[];page.on('pageerror',e=>errors.push(e.message));page.on('worker',w=>workers.push(new URL(w.url()).pathname));
 await page.addInitScript(()=>{
  window.__previewCount=0;
  document.addEventListener('bikecraft:preview',({detail})=>{
   window.__preview=detail;
   window.__previewCount++;
  });
  const Native=window.Worker;window.__operations=[];window.__hold=false;window.__release=()=>{window.__held?.();window.__held=null;};
  window.Worker=class extends Native {
   postMessage(packet,...rest){if(packet.payload?.operation==='project.geometry'){this.target=packet.id;window.__operations.push(packet.payload.payload?.changes);}super.postMessage(packet,...rest);}
   addEventListener(type,listener,opts){if(type!=='message')return super.addEventListener(type,listener,opts);return super.addEventListener(type,e=>{
    if(e.data.id===this.target&&e.data.type==='success'&&window.__hold){window.__hold=false;window.__held=()=>listener.call(this,e);return;}listener.call(this,e);
   },opts);}
  };
 });
 await page.goto(base+(kind==='leptos'?'/?leptos_sleeve=1':'/'));await page.locator('#save:enabled').waitFor();
 if(kind==='leptos')await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='ready');
 const openDetails=async selector=>{
  const details=page.locator(selector);
  if(!await details.evaluate(element=>element.open))await details.locator(':scope > summary').press('Enter');
  await page.locator(`${selector}[open]`).waitFor();
 };
 const selectSeatTube=async()=>{
  await openDetails('#panel-tubes');
  await page.locator('#tube-member').selectOption('seat_tube');
  await openDetails('#seat-sleeve-entry');
 };
 await selectSeatTube();
 const standard=page.locator('#seat-sleeve-dialog'),pilot=page.locator('dialog.leptos-sleeve-dialog'),dialog=kind==='leptos'?pilot:standard;
 const entry=side=>page.locator(side==='upper'?'#seat-sleeve-edit':'#seat-sleeve-edit-lower');
 const title=side=>side==='upper'?'Manicotto superiore del piantone':'Manicotto inferiore del piantone';
 const open=async side=>{await entry(side).press('Enter');await dialog.waitFor();assert.equal(await dialog.getByRole('heading',{name:title(side)}).count(),1);await page.waitForFunction(()=>document.activeElement?.name==='length_mm');
  const desc=await dialog.getAttribute('aria-describedby');assert.ok((await page.locator('#'+desc).innerText()).includes(side==='upper'?'superiore':'inferiore'));};
 const length=()=>dialog.locator('[name=length_mm]'),advanced=()=>dialog.getByText('Posizione e gioco',{exact:true}),setback=()=>dialog.locator('[name=setback_mm]');
 const apply=()=>dialog.getByRole('button',{name:'Applica manicotto'}),cancel=()=>dialog.getByRole('button',{name:'Annulla'});
 await open('upper');await length().fill('65');await apply().press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===65);
 await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
 await open('lower');await advanced().press('Enter');assert.match(await setback().evaluate(e=>e.labels[0].innerText),/centro del movimento/);
 await length().fill('300');await setback().fill('300');await apply().press('Enter');await dialog.getByRole('alert').filter({hasText:'restare sotto la piega'}).waitFor();
 await page.waitForFunction(()=>document.activeElement?.getAttribute('role')==='alert');assert.equal(await length().inputValue(),'300');
 await length().fill('50');await setback().fill('15');await apply().press('Enter');await dialog.waitFor({state:'hidden'});
 await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve_lower?.length_mm===50);await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit-lower');
 const both=await page.evaluate(()=>window.__preview.document);assert.equal(both.geometry.seat_sleeve.length_mm,65);assert.equal(both.geometry.seat_sleeve_lower.setback_mm,15);
 const operations=await page.evaluate(()=>window.__operations);assert.ok(operations.some(x=>x?.seat_sleeve?.length_mm===65));assert.ok(operations.some(x=>x?.seat_sleeve_lower?.length_mm===50));
 await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>!window.__preview.document.geometry.seat_sleeve_lower);assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
 await page.locator('#redo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve_lower?.length_mm===50);
 const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);const buffer=await require('node:fs/promises').readFile(await download.path());
 const beforeReopen=await page.evaluate(()=>window.__previewCount);
 await page.locator('#file').setInputFiles({name:'both.json',mimeType:'application/json',buffer});
 await page.waitForFunction(count=>window.__previewCount>count && document.querySelector('#undo-edit').disabled &&
  !document.querySelector('#save').disabled && window.__preview.document.geometry.seat_sleeve_lower?.length_mm===50,beforeReopen);
 await selectSeatTube();
 await open('lower');assert.equal(await length().inputValue(),'50');await advanced().press('Enter');assert.equal(await setback().inputValue(),'15');
 if(kind==='leptos'&&width===390){const out=process.env.BIKECRAFT_UX_ARTIFACTS||path.resolve(__dirname,'../../../build/leptos-pilot');fs.mkdirSync(out,{recursive:true});await page.screenshot({path:path.join(out,'lower-sleeve-390.png')});}
 await dialog.getByRole('button',{name:'Rimuovi manicotto'}).press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>!window.__preview.document.geometry.seat_sleeve_lower);
 const removed=await page.evaluate(()=>window.__preview.document);assert.equal(removed.geometry.seat_sleeve.length_mm,65);
 await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve_lower?.length_mm===50);
 if(kind==='leptos'){
  await open('lower');await length().fill('55');await page.evaluate(()=>window.__hold=true);await apply().press('Enter');await page.waitForFunction(()=>Boolean(window.__held));
  await page.keyboard.press('Escape');await dialog.waitFor({state:'hidden'});await page.evaluate(()=>window.__release());await page.locator('#save:enabled').waitFor();
  assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve_lower.length_mm),50);await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit-lower');
 }
 await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='true');assert.equal(await entry('upper').isDisabled(),true);assert.equal(await entry('lower').isDisabled(),true);
 assert.deepEqual(errors,[]);assert.deepEqual(workers,['/core-worker.js']);return {both,removed};
}
(async()=>{
 const zoom=process.argv.includes('--zoom'),profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-both-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const width of zoom?[720]:[1366,390]){
  const results={};for(const kind of ['standard','leptos']){
   const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000'],acceptDownloads:true}):await browser.newContext({viewport:{width,height:844},acceptDownloads:true});
   const page=zoom?context.pages()[0]:await context.newPage();if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
   results[kind]=await exercise(page,kind,width);if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);await context.close();
  }
  assert.deepEqual(results.leptos,results.standard);console.log(`Both sleeves standard/Leptos: ${width}px passed.`);
 }}finally{if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
