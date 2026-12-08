#!/usr/bin/env node
// Real entry-point equality and active-project save/reopen for the shared catalog.
'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs/promises');
const path=require('node:path');
const os=require('node:os');
const {chromium}=require('playwright');
const url=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773/';
const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS||'build/special-frames';
async function exercise(page,label){
 const keyboard=label==='keyboard';
 const activate=locator=>keyboard?locator.press('Enter'):locator.click();
 const check=locator=>keyboard?locator.press('Space'):locator.check();
 const choose=async(locator,value)=>{if(!keyboard)return locator.selectOption(value);
  // Native macOS headless selects support type-ahead; allow its previous buffer to expire.
  const option=locator.locator('option[value="'+value+'"]');await page.waitForTimeout(1100);
  await locator.press((await option.textContent()).trim()[0]);
  assert.equal(await locator.inputValue(),value,'Keyboard selects requested variant');};
 page.setDefaultTimeout(90000);const errors=[];page.on('pageerror',e=>errors.push(e.message));page.on('dialog',d=>d.accept());
 await page.addInitScript(()=>{window.specialQA={sequence:0,document:null};document.addEventListener('bikecraft:preview',e=>{window.specialQA={sequence:window.specialQA.sequence+1,document:e.detail.document};window.specialNodes=e.detail.drawing_nodes;window.specialParts=e.detail.editable_parts;});});
 await page.goto(url);await page.locator('#save:enabled').waitFor();
 const read=()=>page.evaluate(()=>structuredClone(window.specialQA));
 // Handles and standard dimensions are laid out in CSS pixels and reflow
 // when the palette closes. Compare the tube projection and handle identities.
 const drawing=()=>page.locator('#drawing').evaluate(el=>{
  const svg=el.querySelector('svg').cloneNode(true);
  const handles=[...svg.querySelectorAll('[data-drag]')].map(node=>[node.dataset.drag,node.getAttribute('aria-label')]);
  svg.querySelectorAll('[data-drag],[data-handle-leader],[data-standard-dimension-layer]').forEach(node=>node.remove());
  return {svg:svg.outerHTML,handles,nodes:window.specialNodes,parts:window.specialParts};
 });
 const initial=(await read()).document;
 const openTopology=async()=>{
  const panel=page.locator('#panel-topology');
  if(!await panel.evaluate(e=>e.open))await panel.locator('summary').first().press('Enter');
  else if(!await panel.evaluate(e=>e.classList.contains('palette-front')))await panel.locator('..').locator('.slot-label').press('Enter');
  if (!await page.locator('#frame-topology-advanced').evaluate(el => el.open)) await page.locator('#frame-topology-advanced > summary').press('Enter');
  await page.waitForFunction(()=>document.querySelector('#panel-topology').classList.contains('palette-front'));
 };
 const changed=async n=>{await page.waitForFunction(n=>window.specialQA.sequence>n,n);await page.locator('#save:enabled').waitFor();};
 const changedType=async n=>{
  await page.waitForFunction(n=>window.specialQA.sequence>n||document.querySelector('#frame-type-confirm')?.open,n);
  const confirm=page.locator('#frame-type-confirm[open]');
  if(await confirm.count())await activate(confirm.locator('[value="apply"]'));
  await changed(n);
 };
 const next=async step=>{await activate(page.locator('#bike-wizard-next'));await page.locator('#bike-wizard-'+step).waitFor({state:'visible'});};
 const catalog=await page.evaluate(async()=>{const p=await(await fetch('/api/project')).json();return(await fetch('/api/special-frame-catalog',{method:'POST',headers:{'Content-Type':'application/json','X-BikeCraft-Token':p.token},body:'{}'})).json();});
 for(const family of catalog.families.filter(f=>f.apply))for(const variant of family.variants){
  await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor({state:'visible'});
  await check(page.locator(`input[name="bike-use"][value="${family.id}"]`));await next('topology');
  await check(page.locator(`input[name="bike-topology"][value="${variant}"]`));
  if(family.capabilities.supports_rider){await next('rider');await next('posture');}
  await next('review');const beforeWizard=(await read()).sequence;
  await activate(page.locator('#bike-wizard-confirm'));await page.locator('#bike-wizard').waitFor({state:'hidden'});await changed(beforeWizard);
  const wizard=(await read()).document;
  await openTopology();const selectionBefore=await read();await choose(page.locator(`[data-special-variant="${family.id}"]`),variant);
  await page.locator('#save:enabled').waitFor();assert.equal((await read()).sequence,selectionBefore.sequence,'Selecting a special variant makes no project transaction');
  const before=(await read()).sequence;
  await activate(page.locator(`[data-special-apply="${family.id}"]:enabled`));
  if(family.cargo_presets||family.launch_fields){
    const id=family.cargo_presets?'front-cargo-fields-wheelbase_mm':'station-fields-'+family.id+'-wheelbase_mm';
    await page.waitForFunction(id=>!!document.getElementById(id)?.value,id);
    await activate(page.locator('#front-cargo-apply'));
  }
  await changedType(before);
  const topology=(await read()).document;assert.deepEqual(topology,wizard,`${family.id}/${variant} Wizard vs Topology`);
  const rendered=await drawing();const svg=rendered.svg;
  if(family.cargo_presets)assert.ok(svg.includes('steering-rod'));
  if(family.id==='longtail')assert.ok(svg.includes('longtail-'));
  else if(family.id==='tandem') {
    assert.equal(topology.geometry.tandem_variant,variant);
    assert.ok(rendered.nodes['joint:captain-seat-top']&&svg.includes('timing-boom'));
  }
  const prefix=path.join(artifacts,`${family.id}-${variant}-${label}`);
  await fs.writeFile(prefix+'.json',JSON.stringify(topology,null,2));
  const openPanels = page.locator('.inspector-section[open]');
  const frontPanel = page.locator('.inspector-section[open].palette-front > summary');
  const maxClosures = await openPanels.count();
  for (let count = 0; count < maxClosures && await openPanels.count(); count++) {
    assert.ok(await frontPanel.isVisible(), 'An open panel needs a reachable front header');
    await frontPanel.press('Enter');
  }
  const stillOpen = await openPanels.evaluateAll(panels => panels.map(panel => panel.id));
  assert.deepEqual(stillOpen, [], `Panels still open after ${maxClosures} header activations`);
  await page.locator('#drawing').screenshot({path:prefix+'.png'});
  const [download]=await Promise.all([page.waitForEvent('download'),activate(page.locator('#save'))]);await download.saveAs(prefix+'-saved.json');
  const n=(await read()).sequence;await page.locator('#file').setInputFiles(path.resolve(prefix+'-saved.json'));await changed(n);
  assert.deepEqual((await read()).document,topology,'Actual file download/reopen');
  assert.deepEqual(await drawing(),rendered,'Reopened frame, members and drawing handles');
  console.log(`PASS ${label} ${family.id}/${variant}: wizard = Topology = reopened`);
 }
 await openTopology();
 for(const family of catalog.families.filter(f=>!f.apply))assert.ok(await page.locator(`[data-special-apply="${family.id}"]`).isDisabled(),family.id+' study-only');
 // Application is one undo step and can be redone without losing the graph.
 const beforeUndo=(await read()).document;
 await choose(page.locator('[data-special-variant="longtail"]'),'diamond');let n=(await read()).sequence;
 await activate(page.locator('[data-special-apply="longtail"]:enabled'));
 if(await page.locator("#front-cargo-dialog").isVisible()) await activate(page.locator('#front-cargo-apply'));
 await changedType(n);const afterApply=(await read()).document;assert.notDeepEqual(afterApply,beforeUndo,'Apply creates an undoable change');
 n=(await read()).sequence;await page.locator('#undo-edit').press('Enter');await changed(n);assert.deepEqual((await read()).document,beforeUndo);
 n=(await read()).sequence;await page.locator('#redo-edit').press('Enter');await changed(n);assert.deepEqual((await read()).document,afterApply);
 if(label==='desktop'){
  const family='tandem';
  await openTopology();await page.locator(`[data-special-variant="${family}"]`).selectOption('mixte');
  const beforeType=(await read()).sequence;
  await page.locator(`[data-special-apply="${family}"]`).click();
  await page.locator('#front-cargo-dialog').waitFor({state:'visible'});
  await page.screenshot({path:path.join(artifacts,'tandem-config.png')});
  await page.locator('#station-fields-tandem-boom_x_mm').fill('805');
  await page.locator('#front-cargo-apply').press('Enter');
  const confirmation=page.locator('#frame-type-confirm');await confirmation.waitFor({state:'visible'});
  await page.screenshot({path:path.join(artifacts,'tandem-confirm.png')});
  await confirmation.locator('[value="apply"]').press('Enter');await changedType(beforeType);
  await page.screenshot({path:path.join(artifacts,'tandem-applied.png')});
  assert.equal((await read()).document.geometry.topology.joints.find(j=>j.id==='captain-bb-left').position_mm[0],805);
 }
 if(label==='desktop'){
  const locked=structuredClone(initial);locked.constraints.frame_locked=true;
  const dimensionLocked=structuredClone(initial);dimensionLocked.constraints.locked_fields=['reach'];
  const mounted=JSON.parse(await fs.readFile(path.join(__dirname,'../examples/gravel-seating.json'),'utf8'));
  for(const [name,doc]of[['locked',locked],['dimension-locked',dimensionLocked],['mounted',mounted]]){
   const file=path.join(artifacts,'change-'+name+'.json');await fs.writeFile(file,JSON.stringify(doc));let n=(await read()).sequence;
   await page.locator('#file').setInputFiles(path.resolve(file));await changed(n);const before=(await read()).document;
   await openTopology();for(const family of catalog.families.filter(f=>f.apply))assert.ok(await page.locator(`[data-special-apply="${family.id}"]`).isEnabled(),name+' allows '+family.id);
   assert.deepEqual((await read()).document,before);console.log('PASS UI replacement available '+name);
  }
 }
 if(label==='desktop'){
  for(const locale of ['it','en','de','es','fr','pt']){
   await page.locator('#open-preferences').click();await page.locator('#preferences-ui-language').selectOption(locale);await page.locator('#preferences-save').click();await page.locator('#preferences-dialog').waitFor({state:'hidden'});
   await openTopology();for(const family of catalog.families){const card=page.locator(`[data-special-family="${family.id}"]`);assert.equal(await card.locator('select').getAttribute('aria-label'),await card.locator('h4').innerText(),locale+' accessible family name');}const text=await page.locator('#special-frames').innerText();assert.ok(!/special\.catalog\.|bikeWizard\.|topology\.preset\./.test(text),locale+' translated catalog');
   await page.screenshot({path:path.join(artifacts,'catalog-'+locale+'.png')});
  }
 }
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false,'No horizontal page overflow');
 assert.deepEqual(errors,[]);
}
module.exports={exercise};
if(require.main===module)(async()=>{
 await fs.mkdir(artifacts,{recursive:true});
 if(process.argv.includes('--zoom')){
  const profile=await fs.mkdtemp(path.join(os.tmpdir(),'bikecraft-special-zoom-'));
  const context=await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,headless:false,locale:'it-IT',acceptDownloads:true,args:['--window-size=1440,1000']});
  try{const page=context.pages()[0];await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof window.chrome?.settingsPrivate?.setDefaultZoom==='function');
   const before=await page.evaluate(()=>[innerWidth,devicePixelRatio]);await page.evaluate(()=>new Promise(r=>window.chrome.settingsPrivate.setDefaultZoom(2,r)));
   await exercise(page,'zoom200');assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[Math.floor(before[0]/2),before[1]*2]);console.log('PASS special frames real Chrome zoom 200%');
  }finally{await context.close();await fs.rm(profile,{recursive:true,force:true});}return;
 }
 const browser=await chromium.launch();
 try{for(const [label,width,height]of(process.argv.includes('--keyboard')?[['keyboard',1366,768]]:process.argv.includes('--desktop')?[['desktop',1366,768]]:[['desktop',1366,768],['landscape',844,390],['mobile',390,844],['reflow',720,500]])){
  const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
  const page=await browser.newPage({viewport:{width,height},deviceScaleFactor,acceptDownloads:true,locale:'it-IT'});
  try{await exercise(page,label);}finally{await page.close();}
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
