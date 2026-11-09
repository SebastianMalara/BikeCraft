#!/usr/bin/env node
// Chrome accessibility-tree and keyboard comparison; not a screen reader test.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
async function ax(page,selector){
 const cdp=await page.context().newCDPSession(page);await cdp.send('Accessibility.enable');
 const {root}=await cdp.send('DOM.getDocument');const {nodeId}=await cdp.send('DOM.querySelector',{nodeId:root.nodeId,selector});
 const {node}=await cdp.send('DOM.describeNode',{nodeId});
 const {nodes}=await cdp.send('Accessibility.getPartialAXTree',{backendNodeId:node.backendNodeId,fetchRelatives:false});
 await cdp.detach();return nodes[0];
}
(async()=>{
 const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const kind of ['standard','leptos'])for(const lang of ['it','en']){
  const context=await browser.newContext({viewport:{width:390,height:844}}),page=await context.newPage(),errors=[];
  page.on('pageerror',e=>errors.push(e.message));await page.emulateMedia({forcedColors:'active',reducedMotion:'reduce'});
  await page.addInitScript(lang=>{
   localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,ui_language:lang,large_text:true}));
   document.addEventListener('bikecraft:preview',({detail})=>window.__preview=detail);
   const Native=window.Worker;window.__hold=false;window.__release=()=>{window.__held?.();window.__held=null;};
   window.Worker=class extends Native {
    postMessage(data,...rest){if(data.payload?.operation==='project.geometry')this.target=data.id;super.postMessage(data,...rest);}
    addEventListener(type,listener,options){if(type!=='message')return super.addEventListener(type,listener,options);return super.addEventListener(type,event=>{
     if(event.data.id===this.target && event.data.type==='success' && window.__hold){window.__hold=false;window.__held=()=>listener.call(this,event);return;}listener.call(this,event);
    },options);}
   };
  },lang);
  await page.goto(base+(kind==='leptos'?'/?leptos_sleeve=1':'/'));await page.locator('#save:enabled').waitFor();
  if(kind==='leptos')await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='ready');
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');await page.locator('#seat-sleeve-entry > summary').press('Enter');
  const entry=page.locator('#seat-sleeve-edit'),dialog=page.locator(kind==='leptos'?'dialog.leptos-sleeve-dialog':'#seat-sleeve-dialog');
  const labels=await page.evaluate(async()=>{const {text}=await import('/i18n.js');return Object.fromEntries(['sleeve.titleUpper','sleeve.helpUpper','sleeve.position','sleeve.apply','common.cancel','sleeve.upperFit'].map(k=>[k,text(k)]));});
  const open=async()=>{await entry.press('Enter');await dialog.waitFor();await page.waitForFunction(()=>document.activeElement?.name==='length_mm');};
  const select=kind==='leptos'?'dialog.leptos-sleeve-dialog':'#seat-sleeve-dialog';
  await open();const tree=await ax(page,select);assert.equal(tree.role.value,'dialog');assert.equal(tree.name.value,labels['sleeve.titleUpper']);assert.equal(tree.description.value,labels['sleeve.helpUpper']);
  assert.equal(await dialog.evaluate(e=>e.scrollWidth<=e.clientWidth+1),true);assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  const apply=()=>dialog.getByRole('button',{name:labels['sleeve.apply']}),cancel=()=>dialog.getByRole('button',{name:labels['common.cancel']});
  await dialog.locator('[name=length_mm]').fill('300');await dialog.getByText(labels['sleeve.position'],{exact:true}).press('Enter');await dialog.locator('[name=setback_mm]').fill('300');await apply().press('Enter');
  const error=dialog.getByRole('alert');await error.filter({hasText:labels['sleeve.upperFit']}).waitFor();await page.waitForFunction(()=>document.activeElement?.getAttribute('role')==='alert');
  const errorAX=await ax(page,kind==='leptos'?'#host-sleeve-error':'#seat-sleeve-error');assert.equal(errorAX.role.value,'alert');assert.equal(await error.innerText(),labels['sleeve.upperFit']);
  await dialog.locator('[name=length_mm]').fill('65');await dialog.locator('[name=setback_mm]').fill('8');await page.evaluate(()=>window.__hold=true);await apply().press('Enter');await page.waitForFunction(()=>Boolean(window.__held));
  await page.waitForFunction(selector=>document.querySelector(selector).querySelector('[type=submit]').disabled,select);
  assert.equal(await cancel().isDisabled(),kind==='standard');
  const cancelAX=await ax(page,kind==='leptos'?'.leptos-sleeve-dialog .actions button:not([type=submit]):not(#host-sleeve-remove)':'#seat-sleeve-cancel');
  assert.equal(cancelAX.role.value,'button');assert.equal(cancelAX.name.value,labels['common.cancel']);
  const disabled=cancelAX.properties?.find(p=>p.name==='disabled')?.value.value||false;assert.equal(disabled,kind==='standard');
  if(lang==='en'){const out=process.env.BIKECRAFT_UX_ARTIFACTS || path.resolve(__dirname,'../../../build/leptos-pilot');fs.mkdirSync(out,{recursive:true});await page.screenshot({path:path.join(out,`accessibility-${kind}-en-busy.png`)});}
  if(kind==='leptos'){
    // The active Apply transfers focus to the still-enabled Cancel control.
    assert.equal(await dialog.getAttribute('aria-busy'),'true');
    const busyAX=await ax(page,select);assert.equal(busyAX.properties?.find(p=>p.name==='busy')?.value.value,1);
    assert.equal(await cancel().evaluate(e=>e===document.activeElement),true,'Cancel receives focus before the active Apply control is disabled');
    await error.waitFor({state:'hidden'});
    await page.keyboard.press('Enter');await dialog.waitFor({state:'hidden'});await page.evaluate(()=>window.__release());await page.locator('#save:enabled').waitFor();
    assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve??null),null);
    await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
    await open();await dialog.locator('[name=length_mm]').fill('65');await page.evaluate(()=>window.__hold=true);await apply().press('Enter');await page.waitForFunction(()=>Boolean(window.__held));
    await page.keyboard.press('Escape');await dialog.waitFor({state:'hidden'});
    const other=page.locator('#panel-tubes > summary');await other.focus();
    await page.evaluate(()=>window.__release());await page.locator('#save:enabled').waitFor();
    assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve??null),null);
    assert.equal(await other.evaluate(e=>e===document.activeElement),true,'Do not steal focus if user moved it');
  }else{
    await page.keyboard.press('Escape');assert.equal(await dialog.isVisible(),true);await page.evaluate(()=>window.__release());await dialog.waitFor({state:'hidden'});
    await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
  }
  assert.deepEqual(errors,[]);console.log(`${kind} ${lang}: accessible name/description, alert, busy keyboard and 390px forced colors passed.`);await context.close();
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
