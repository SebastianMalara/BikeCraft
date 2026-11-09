#!/usr/bin/env node
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773';
async function witness(page,mode){
  const panel=page.locator('#quick-drive'), preset=page.locator('#quick-drive-preset');
  const preview=page.locator('#quick-drive-preview'), error=page.locator('#quick-drive-error');
  const sequence=()=>page.evaluate(()=>window.__quickCount);
  const changed=async fn=>{const n=await sequence();await fn();await page.waitForFunction(x=>window.__quickCount>x,n);return page.evaluate(()=>window.__quickPreview.document);};
  const original=await page.evaluate(()=>window.__quickPreview.document);
  assert.equal(await panel.locator('#quick-drive-controls').isHidden(),true);
  await panel.locator('summary').press('Enter');
  assert.match(await preview.innerText(),/40.*11.*42/);
  let doc=await changed(()=>page.locator('#quick-drive-apply').press('Enter'));
  assert.deepEqual(doc.drivetrain.chainrings.map(x=>x.teeth),[40]);
  assert.equal(doc.drivetrain.cassette.length,11);
  assert.equal(await page.locator('#quick-drive-ring').isDisabled(),true);
  assert.match(await page.locator('#quick-drive-single').innerText(),/1×/);
  const one=doc;
  await preset.selectOption('road');assert.match(await preview.innerText(),/50 \/ 34/);
  assert.deepEqual(await page.evaluate(()=>window.__quickPreview.document),one);
  doc=await changed(()=>page.locator('#quick-drive-apply').press('Enter'));
  assert.deepEqual(doc.drivetrain.chainrings.map(x=>x.teeth),[50,34]);
  assert.equal(doc.drivetrain.cassette.length,11);
  for (const key of ['crank_length_mm','q_factor_mm','cadence_rpm','chain_pitch_mm','rear_derailleur','front_derailleur']) assert.deepEqual(doc.drivetrain[key],one.drivetrain[key]);
  assert.notEqual(await page.locator('#quick-drive-ring').isDisabled(),true);
  const two=doc;
  const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS||os.tmpdir();
  fs.mkdirSync(artifacts,{recursive:true});
  await panel.screenshot({path:path.join(artifacts,`quick-drivetrain-${mode}.png`),animations:'disabled'});
  doc=await changed(()=>page.locator('#undo-edit').press('Enter'));assert.deepEqual(doc,one);
  doc=await changed(()=>page.locator('#redo-edit').press('Enter'));assert.deepEqual(doc,two);
  const gear=page.locator('#quick-drive-cog');await gear.focus();
  doc=await changed(()=>gear.press('ArrowRight'));
  assert.equal(doc.drivetrain.selected_cog,1);
  assert.match(await page.locator('#quick-drive-ratio').innerText(),/50.*12/);
  assert.equal(await gear.getAttribute('aria-valuetext'),'12 denti');
  const ring=page.locator('#quick-drive-ring');await ring.focus();
  doc=await changed(()=>ring.press('ArrowRight'));
  assert.equal(doc.drivetrain.selected_chainring,1);
  assert.match(await page.locator('#quick-drive-ratio').innerText(),/34.*12/);
  assert.equal(await ring.getAttribute('aria-valuetext'),'34 denti');
  await preset.selectOption('mtb');
  doc=await changed(()=>page.locator('#quick-drive-apply').press('Enter'));
  assert.deepEqual(doc.drivetrain.chainrings.map(x=>x.teeth),[32]);
  const [file]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const saved=JSON.parse(fs.readFileSync(await file.path(),'utf8'));assert.deepEqual(saved,doc);
  const loaded=await changed(()=>page.locator('#file').setInputFiles({name:'bike.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(saved))}));assert.deepEqual(loaded,saved);
  const dense=structuredClone(saved);
  dense.drivetrain.cassette=Array.from({length:10},(_,i)=>({teeth:11+i,chainline_mm:7+i*15,thickness_mm:14,outer_diameter_mm:null,bolt_heads:null}));
  dense.drivetrain.selected_cog=0;
  const denseLoaded=await changed(()=>page.locator('#file').setInputFiles({name:'dense.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(dense))}));
  if (await panel.locator('details').getAttribute('open')===null) await panel.locator('summary').press('Enter');
  await preset.selectOption('gravel');
  await page.locator('#quick-drive-apply').press('Enter');await error.filter({hasText:'spazio per le linee catena'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__quickPreview.document),denseLoaded);
  await preset.selectOption('road'); // Same row count is invalid for dense case; recovery by reopening valid project.
  await changed(()=>page.locator('#file').setInputFiles({name:'bike.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(saved))}));
  assert.equal(await error.isHidden(),true);
  await page.locator('#quick-drive-advanced').press('Enter');
  assert.equal(await page.locator('#panel-drivetrain').getAttribute('open'),'');
  assert.equal(await page.locator('#drivetrain-panel').evaluate(e=>e===document.activeElement),true);
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  assert.ok(await panel.evaluate(e=>e.scrollWidth<=e.clientWidth));
  assert.ok(original);
}
(async()=>{for(const mode of ['desktop','mobile','zoom']){
 const zoom=mode==='zoom',profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-drive-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 const ctx=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width:mode==='mobile'?390:1100,height:844}});
 try{const page=zoom?ctx.pages()[0]:await ctx.newPage();if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
 await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__quickPreview=e.detail;window.__quickCount=(window.__quickCount||0)+1;}));
 const errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto(base);await page.waitForFunction(()=>window.__quickPreview&&!document.querySelector('#save').disabled);
 if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);await witness(page,mode);assert.deepEqual(errors,[]);
 }finally{await ctx.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}}
 console.log('Quick drivetrain passed on desktop, 390 px and Chrome 200%.');})().catch(e=>{console.error(e);process.exitCode=1;});
