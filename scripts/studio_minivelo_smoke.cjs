#!/usr/bin/env node
// Wheel-specific minivelo defaults, mounted cranks, persistence and guarded V1 edits.
const assert=require('node:assert/strict');
const fs=require('node:fs/promises');
const path=require('node:path');
const os=require('node:os');
const {chromium}=require('playwright');
const url=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773/';
const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS||'build/minivelo-defaults';
async function exercise(page,label){
 page.setDefaultTimeout(60000);const errors=[];page.on('pageerror',e=>errors.push(e.message));page.on('dialog',d=>d.accept());
 await page.addInitScript(()=>{window.miniQA={count:0,document:null};document.addEventListener('bikecraft:preview',e=>{window.miniQA={count:window.miniQA.count+1,document:e.detail.document};});});
 const read=()=>page.evaluate(()=>structuredClone(window.miniQA));
 const ready=()=>page.locator('#save:enabled').waitFor();
 const edit=async action=>{const n=(await read()).count;await action();await page.waitForFunction(n=>window.miniQA.count>n,n);await ready();return (await read()).document;};
 const next=async step=>{await page.locator('#bike-wizard-next').press('Enter');await page.locator('#bike-wizard-'+step).waitFor({state:'visible'});};
 const closePanels=async()=>{for(;;){const p=page.locator('.inspector-section[open].palette-front > summary');if(!await p.count())break;await p.press('Enter');}};
 await page.goto(url);await ready();
 for(const wheel of ['406','451']){
  await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor({state:'visible'});
  await page.locator('input[name=bike-use][value=minivelo]').press('Space');
  await page.locator('input[name=bike-wheel][value="'+wheel+'"]').press('Space');
  assert.match(await page.locator('#bike-wizard-minivelo').innerText(),/170 mm/);
  assert.match(await page.locator('#bike-wizard-minivelo').innerText(),/50 mm/);
  await next('topology');await next('rider');await next('posture');await next('review');
  const summary=await page.locator('#bike-wizard-summary').innerText();
  // Values rounded from the released stock geometry (see test_minivelo_defaults.py).
  assert.match(summary,wheel==='406'?/57[.,]1 mm/:/59[.,]6 mm/);
  assert.ok(!/preset\.|bikeWizard\./.test(summary));
  await page.screenshot({path:path.join(artifacts,'minivelo-'+wheel+'-review-'+label+'.png')});
  const frame=await edit(()=>page.locator('#bike-wizard-confirm').press('Enter'));
  assert.equal(frame.geometry.front_bsd,Number(wheel));assert.equal(frame.geometry.rear_bsd,Number(wheel));assert.ok(frame.geometry.bb_drop<0);
  await page.locator('#panel-drivetrain > summary').press('Enter');
  if (!await page.locator('#drive-grid').evaluate(n=>n.open)) await page.locator('#drive-grid > summary').press('Enter');
  const mounted=await edit(()=>page.locator('#attach-drivetrain').click());
  assert.equal(mounted.drivetrain.crank_length_mm,170);
  const phase=page.locator('#drivetrain-crank_phase_deg');
  for(const details of await phase.locator('xpath=ancestor::details').all())if(!await details.evaluate(e=>e.open))await details.locator(':scope > summary').press('Enter');
  const posed=await edit(()=>phase.fill('-90'));
  await closePanels();
  assert.ok((await page.locator('#drawing').innerHTML()).includes('pedal_right'));
  await page.locator('#drawing').screenshot({path:path.join(artifacts,'minivelo-'+wheel+'-mounted-'+label+'.png')});
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').click()]);
  const file=path.join(artifacts,'minivelo-'+wheel+'-mounted-'+label+'.json');await download.saveAs(file);
  const reopened=await edit(()=>page.locator('#file').setInputFiles(path.resolve(file)));
  assert.deepEqual(reopened,posed);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
 }
 // The same presets are available in New and the older four-step wizard.
 await page.locator('#new').press('Enter');
 assert.equal(await page.locator('#new-preset option[value=minivelo_406]').count(),1);
 assert.equal(await page.locator('#new-preset option[value=minivelo_451]').count(),1);
 await page.locator('#start-project-wizard').press('Enter');await page.locator('#wizard-preset').waitFor({state:'visible'});
 await page.locator('#wizard-preset-choice').selectOption('minivelo_406');
 await page.locator('#wizard-next').press('Enter');await page.locator('#wizard-wheels').waitFor({state:'visible'});
 await page.locator('#wizard-next').press('Enter');await page.locator('#wizard-geometry').waitFor({state:'visible'});
 const before=(await read()).document;
 await page.locator('#wizard-stack').fill('800');await page.locator('#wizard-next').press('Enter');
 await page.locator('#wizard-error').waitFor({state:'visible'});assert.deepEqual((await read()).document,before);
 assert.equal(await page.evaluate(()=>document.activeElement.id),'wizard-error');
 await page.screenshot({path:path.join(artifacts,'minivelo-default-refused-'+label+'.png')});
 await page.locator('#wizard-stack').fill('560');await page.locator('#wizard-next').press('Enter');await page.locator('#wizard-review').waitFor({state:'visible'});
 const corrected=await edit(()=>page.locator('#wizard-confirm').press('Enter'));assert.equal(corrected.geometry.front_bsd,406);
 if(label==='desktop')for(const locale of ['it','en','de','es','fr','pt']){
  await page.locator('#open-preferences').click();await page.locator('#preferences-ui-language').selectOption(locale);await page.locator('#preferences-save').click();await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor({state:'visible'});await page.locator('input[name=bike-use][value=minivelo]').check();await page.locator('input[name=bike-wheel][value="451"]').check();
  await next('topology');await next('rider');await next('posture');await next('review');
  assert.ok(!/preset\.|bikeWizard\./.test(await page.locator('#bike-wizard').innerText()));
  await page.screenshot({path:path.join(artifacts,'minivelo-language-'+locale+'.png')});await page.keyboard.press('Escape');
 }
 assert.deepEqual(errors,[]);
}
module.exports={exercise};
if(require.main===module)(async()=>{
 await fs.mkdir(artifacts,{recursive:true});
 if(process.argv.includes('--zoom')){
  const profile=await fs.mkdtemp(path.join(os.tmpdir(),'bikecraft-minivelo-zoom-'));
  const context=await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,headless:false,locale:'it-IT',acceptDownloads:true,args:['--window-size=1440,1000']});
  try{const page=context.pages()[0];await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof window.chrome?.settingsPrivate?.setDefaultZoom==='function');const before=await page.evaluate(()=>[innerWidth,devicePixelRatio]);await page.evaluate(()=>new Promise(r=>window.chrome.settingsPrivate.setDefaultZoom(2,r)));await exercise(page,'zoom200');assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[Math.floor(before[0]/2),before[1]*2]);console.log('PASS minivelo real Chrome zoom 200%');}
  finally{await context.close();await fs.rm(profile,{recursive:true,force:true});}return;
 }
 const browser=await chromium.launch();try{for(const [label,width,height]of [['desktop',1366,768],['mobile',390,844],['reflow',720,500]]){const page=await browser.newPage({locale:'it-IT',viewport:{width,height},acceptDownloads:true});try{await exercise(page,label);console.log('PASS minivelo '+label);}catch(e){await page.screenshot({path:path.join(artifacts,'minivelo-failure-'+label+'.png')});throw e;}finally{await page.close();}}}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
