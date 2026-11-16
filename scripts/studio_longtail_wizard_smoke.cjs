#!/usr/bin/env node
// Real wizard -> active longtail -> JSON save/reopen. No CAD backend required.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const os = require('node:os');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || 'build/longtail-wizard';

async function exercise(page,label) {
  page.setDefaultTimeout(90000);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('dialog',d=>d.accept());
  await page.addInitScript(()=>{window.longtailQA={sequence:0,document:null};document.addEventListener('bikecraft:preview',e=>{window.longtailQA={sequence:window.longtailQA.sequence+1,document:e.detail.document};});});
  await page.goto(url);
  await page.waitForFunction(()=>!document.querySelector('#open-bike-wizard').disabled);
  const read=()=>page.evaluate(()=>structuredClone(window.longtailQA));
  const next=async step=>{await page.locator('#bike-wizard-next').click();await page.locator('#bike-wizard-'+step).waitFor({state:'visible'});};
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state:'visible'});
  await page.locator('input[name="bike-use"][value="longtail"]').check();
  await page.locator('#bike-wizard-longtail').waitFor({state:'visible'});
  const field=key=>page.locator('#bike-wizard-longtail-'+key);
  assert.equal(await field('front_bsd').inputValue(),'559');
  assert.equal(await field('rear_bsd').inputValue(),'406');
  assert.equal(await field('deck_length_mm').inputValue(),'800');
  const before=await read();
  await field('deck_top_from_axle_mm').fill('150');
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-error').waitFor({state:'visible'});
  await page.waitForFunction(()=>document.activeElement?.id==='bike-wizard-longtail-deck_top_from_axle_mm');
  assert.deepEqual((await read()).document,before.document,'Invalid draft leaves the project unchanged');
  await field('deck_top_from_axle_mm').fill('330');
  await field('deck_length_mm').fill('900');
  await field('deck_width_mm').fill('200');
  await field('rear_bsd').selectOption('451');
  await page.locator('#bike-wizard-name').fill('Longtail wizard QA');
  await page.screenshot({path:path.join(artifacts,'longtail-wizard-inputs-'+label+'.png')});
  await next('topology');
  await page.locator('input[name="bike-topology"][value="branched"]').check();
  await next('rider');await next('posture');await next('review');
  assert.match(await page.locator('#bike-wizard-summary').innerText(),/Longtail/);
  for(const step of ['posture','rider','topology','use']){await page.locator('#bike-wizard-back').click();await page.locator('#bike-wizard-'+step).waitFor({state:'visible'});}
  assert.equal(await field('deck_length_mm').inputValue(),'900');
  assert.equal(await field('rear_bsd').inputValue(),'451');
  await next('topology');await next('rider');await next('posture');await next('review');
  await page.locator('#bike-wizard-confirm').click();
  await page.locator('#bike-wizard').waitFor({state:'hidden'});
  await page.waitForFunction(()=>window.longtailQA.document?.geometry?.longtail);
  const document=(await read()).document;
  assert.equal(document.geometry.longtail.deck_length_mm,900);
  assert.equal(document.geometry.longtail.deck_width_mm,200);
  assert.equal(document.geometry.rear_bsd,451);
  const members=document.geometry.topology.extra_tubes.filter(t=>t.id.startsWith('longtail-'));
  assert.equal(members.length,6);
  assert.equal(document.geometry.topology.joints.length,4);
  const svg=await page.locator('#drawing').innerHTML();
  for(const member of members)assert.ok(svg.includes(member.id),'Active drawing shows '+member.id);
  await page.locator('#drawing').screenshot({path:path.join(artifacts,'longtail-wizard-side-'+label+'.png')});
  await fs.writeFile(path.join(artifacts,'longtail-wizard-'+label+'.json'),JSON.stringify(document,null,2));
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').click()]);
  const file=path.join(artifacts,'longtail-wizard-saved-'+label+'.json');await download.saveAs(file);
  const count=(await read()).sequence;
  await page.locator('#file').setInputFiles(path.resolve(file));
  await page.waitForFunction(n=>window.longtailQA.sequence>n,count);
  assert.deepEqual((await read()).document,document,'Saved project round-trip retains tail and configuration');
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
  // A fresh wizard starts from the fixture, rather than inheriting the previous inputs.
  await page.locator('#open-bike-wizard').click();await page.locator('#bike-wizard-use').waitFor({state:'visible'});
  await page.locator('input[name="bike-use"][value="longtail"]').check();
  assert.equal(await field('deck_length_mm').inputValue(),'800');
  assert.ok(!/bikeWizard\.|longtail\.|preset\.longtail/.test(await page.locator('#bike-wizard').innerText()));
  await page.keyboard.press('Escape');
  if(label==='desktop')for(const locale of ['it','en','de','es','fr','pt']) {
    await page.locator('#open-preferences').click();
    await page.locator('#preferences-ui-language').selectOption(locale);
    await page.locator('#preferences-save').click();await page.locator('#preferences-dialog').waitFor({state:'hidden'});
    await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor({state:'visible'});
    await page.locator('input[name="bike-use"][value="longtail"]').check();
    assert.ok(!/bikeWizard\.|longtail\.|preset\.longtail/.test(await page.locator('#bike-wizard').innerText()),locale+' translated longtail controls');
    await page.screenshot({path:path.join(artifacts,'longtail-wizard-language-'+locale+'.png')});
    await page.keyboard.press('Escape');
  }
  assert.deepEqual(errors,[]);
}
module.exports={exercise};
if(require.main===module)(async()=>{
 await fs.mkdir(artifacts,{recursive:true});
 if(process.argv.includes('--zoom')) {
  const profile=await fs.mkdtemp(path.join(os.tmpdir(),'bikecraft-longtail-wizard-zoom-'));
  const context=await chromium.launchPersistentContext(profile,{channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chrome',viewport:null,headless:false,locale:'it-IT',acceptDownloads:true,args:['--window-size=1440,1000']});
  try{const page=context.pages()[0];await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof window.chrome?.settingsPrivate?.setDefaultZoom==='function');
   const before=await page.evaluate(()=>[innerWidth,devicePixelRatio]);
   await page.evaluate(()=>new Promise(resolve=>window.chrome.settingsPrivate.setDefaultZoom(2,resolve)));
   await exercise(page,'zoom200');
   assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[Math.floor(before[0]/2),before[1]*2]);
   console.log('PASS longtail wizard real Chrome zoom 200%');
  }finally{await context.close();await fs.rm(profile,{recursive:true,force:true});}return;
 }
 const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const [label,width,height] of [['desktop',1366,768],['mobile',390,844],['reflow',720,500]]){
  const page=await browser.newPage({locale:'it-IT',viewport:{width,height},acceptDownloads:true});
  try{await exercise(page,label);console.log('PASS longtail wizard '+label);}finally{await page.close();}
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
