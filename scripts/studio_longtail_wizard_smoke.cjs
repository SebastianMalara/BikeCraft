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
  await page.locator('#bike-wizard-station-longtail').waitFor({state:'visible'});
  const field=key=>page.locator('#bike-wizard-station-longtail-'+key);
  assert.equal(await field('deck_length_mm').inputValue(),'800');
  const before=await read();
  await field('deck_top_from_axle_mm').fill('150');
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-station-longtail [role=status]').waitFor({state:'visible'});
  await page.waitForFunction(()=>document.activeElement?.id==='bike-wizard-station-longtail-deck_top_from_axle_mm');
  assert.deepEqual((await read()).document,before.document,'Invalid draft leaves the project unchanged');
  await field('deck_top_from_axle_mm').fill('330');
  await field('deck_length_mm').fill('900');
  await field('deck_width_mm').fill('200');
  await page.locator('#bike-wizard-name').fill('Longtail wizard QA');
  await page.screenshot({path:path.join(artifacts,'longtail-wizard-inputs-'+label+'.png')});
  await next('topology');
  await page.locator('input[name="bike-topology"][value="branched"]').check();
  await next('rider');await next('posture');await next('review');
  assert.match(await page.locator('#bike-wizard-summary').innerText(),/Longtail/);
  for(const step of ['posture','rider','topology','use']){await page.locator('#bike-wizard-back').click();await page.locator('#bike-wizard-'+step).waitFor({state:'visible'});}
  assert.equal(await field('deck_length_mm').inputValue(),'900');
  await next('topology');await next('rider');await next('posture');await next('review');
  await page.locator('#bike-wizard-confirm').click();
  await page.locator('#bike-wizard').waitFor({state:'hidden'});
  await page.waitForFunction(()=>window.longtailQA.document?.geometry?.longtail);
  let document=(await read()).document;
  assert.equal(document.geometry.longtail.deck_length_mm,900);
  assert.equal(document.geometry.longtail.deck_width_mm,200);
  assert.equal(document.geometry.rear_bsd,406);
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
  // General wheel and frame controls must recheck the persisted deck.
  const openPanel=async id=>{
    if(!await page.locator('#'+id).evaluate(e=>e.open))await page.locator('#'+id+' > summary').press('Enter');
    else if(!await page.locator('#'+id).evaluate(e=>e.classList.contains('palette-front')))
      await page.locator('#'+id).locator('..').locator('.slot-label').press('Enter');
    await page.waitForFunction(id=>document.getElementById(id).classList.contains('palette-front'),id);
  };
  const saveAfterWheelEdit = async () => {
    // At 844 × 390 the floating wheel palette can cover the Save button.
    const wheels = page.locator('#panel-wheels');
    await wheels.locator(':scope > summary').press('Escape');
    assert.equal(await wheels.evaluate(panel => panel.open), false);
    const [download] = await Promise.all([
      page.waitForEvent('download', {timeout:15000}),
      page.locator('#save').click({timeout:10000}),
    ]);
    return download;
  };
  const reject=async(id,value,panel)=>{
    await openPanel(panel);
    const before=await read();
    const drawnGeometry=()=>page.locator('#drawing').evaluate(e=>[...e.querySelectorAll('polyline,circle')].map(n=>['points','cx','cy','r'].map(k=>n.getAttribute(k))));
    const svg=await drawnGeometry();
    await page.locator('#'+id).fill(value);
    await page.locator('#geometry-recovery').waitFor({state:'visible'});
    assert.deepEqual((await read()).document,before.document,'Rejected edit preserves active project');
    assert.deepEqual(await drawnGeometry(),svg,'Rejected edit preserves drawn geometry');
    assert.equal(await page.locator('#'+id).getAttribute('aria-invalid'),'true');
    assert.ok(!/longtail\.edit/.test(await page.locator('#geometry-recovery-message').innerText()));
    await page.screenshot({path:path.join(artifacts,'longtail-edit-'+id+'-'+label+'.png')});
    await page.locator('#'+panel+' > summary').press('Enter');
    await page.locator('#focus-invalid-geometry').press('Enter');
    assert.equal(await page.evaluate(()=>document.activeElement.id),id,'Recovery reaches hidden field');
    await page.locator('#restore-geometry').press('Enter');
    await page.locator('#geometry-recovery').waitFor({state:'hidden'});
    assert.deepEqual((await read()).document,before.document);
  };
  await reject('field-rear_bsd','622','panel-wheels');
  await reject('field-chainstay','480','panel-geometry');
  await openPanel('panel-wheels');
  const n=(await read()).sequence;
  await page.locator('#field-rear_tire_height').fill('42');
  await page.waitForFunction(n=>window.longtailQA.sequence>n,n);
  document=(await read()).document;
  assert.equal(document.geometry.rear_tire_height,42);
  assert.equal(document.geometry.longtail.deck_length_mm,900);
  const editedDownload = await saveAfterWheelEdit();
  const editedFile=path.join(artifacts,'longtail-edited-'+label+'.json');await editedDownload.saveAs(editedFile);
  const editedCount=(await read()).sequence;
  await page.locator('#file').setInputFiles(path.resolve(editedFile));
  await page.waitForFunction(n=>window.longtailQA.sequence>n,editedCount);
  assert.deepEqual((await read()).document,document,'Accepted wheel edit survives reopening');
  if(await page.locator('#panel-wheels').evaluate(e=>e.open))await page.locator('#panel-wheels > summary').press('Enter');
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
    await reject('field-rear_bsd','622','panel-wheels');
    await page.locator('#panel-wheels > summary').press('Enter');
    await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor({state:'visible'});
    await page.locator('input[name="bike-use"][value="longtail"]').check();
    assert.ok(!/bikeWizard\.|longtail\.|preset\.longtail/.test(await page.locator('#bike-wizard').innerText()),locale+' translated longtail controls');
    await page.screenshot({path:path.join(artifacts,'longtail-wizard-language-'+locale+'.png')});
    await page.keyboard.press('Escape');
  }
  // Adding a rider promotes a wizard longtail to an assembly. Its mounted
  // wheel controls override the frame wheel fields and must use the same guard.
  await page.locator('#open-bike-wizard').click();
  await page.locator('input[name="bike-use"][value="longtail"]').check();
  await next('topology');await next('rider');await next('posture');
  await page.locator('input[name="bike-posture"][value="upright"]').check();
  await next('review');await page.locator('#bike-wizard-confirm').click();
  await page.waitForFunction(()=>window.longtailQA.document?.assembly_version);
  await openPanel('panel-wheels');
  await page.locator('[data-select-wheel="rear"]').click();
  const tyre=page.locator('#wheel-rear-tire_height_mm');
  const mounted=(await read()).document;
  await tyre.fill('70');
  await page.locator('#geometry-recovery').waitFor({state:'visible'});
  assert.match(await page.locator('#geometry-recovery-message').innerText(),/longtail/i);
  assert.deepEqual((await read()).document,mounted,'Mounted tyre refusal preserves assembly');
  await page.locator('#restore-geometry').press('Enter');
  await page.locator('#geometry-recovery').waitFor({state:'hidden'});
  const mountedCount=(await read()).sequence;
  await tyre.fill('42');
  await page.waitForFunction(n=>window.longtailQA.sequence>n || !document.querySelector('#geometry-recovery').hidden,mountedCount);
  assert.ok((await read()).sequence>mountedCount,await page.locator('#geometry-recovery-message').innerText());
  const mountedEdit=(await read()).document;
  assert.equal(mountedEdit.wheels.rear.tire_height_mm,42);
  assert.deepEqual(mountedEdit.frame,mounted.frame,'Mounted wheel edit keeps base frame declaration');
  const mountedDownload = await saveAfterWheelEdit();
  const mountedFile=path.join(artifacts,'longtail-mounted-'+label+'.json');await mountedDownload.saveAs(mountedFile);
  const mountedSaved=(await read()).sequence;
  await page.locator('#file').setInputFiles(path.resolve(mountedFile));
  await page.waitForFunction(n=>window.longtailQA.sequence>n,mountedSaved);
  assert.deepEqual((await read()).document,mountedEdit,'Mounted wheel edit survives reopening');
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
 try{for(const [label,width,height] of [['desktop',1366,768],['landscape',844,390],['mobile',390,844],['reflow',720,500]]){
  const page=await browser.newPage({locale:'it-IT',viewport:{width,height},acceptDownloads:true});
  try{await exercise(page,label);console.log('PASS longtail wizard '+label);}finally{await page.close();}
 }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
