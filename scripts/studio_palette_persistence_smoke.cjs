#!/usr/bin/env node
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs/promises');
const {chromium}=require('playwright');
const url=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773/';
const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS||'/tmp';
const root=path.resolve(__dirname,'..');
const box=locator=>locator.evaluate(e=>{const r=e.getBoundingClientRect();return {x:r.x,y:r.y,right:r.right,bottom:r.bottom};});
const near=(a,b)=>assert.ok(Math.abs(a-b)<2,`${a} versus ${b}`);
const settledScroll=locator=>locator.evaluate(e=>new Promise((resolve,reject)=>{
  let previous=e.scrollTop,stable=0;const started=performance.now();
  const sample=()=>{
    const current=e.scrollTop;stable=Math.abs(current-previous)<.25?stable+1:0;previous=current;
    if(stable>=5)return resolve(current);
    if(performance.now()-started>3000)return reject(new Error('Wheel scroll did not settle'));
    requestAnimationFrame(sample);
  };requestAnimationFrame(sample);
}));
async function capture(page,label,name){
  const filename=path.join(artifacts,`palette-${name}-${label}.png`);
  if(label==='chrome200'){
    const c=await page.context().newCDPSession(page),r=await c.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
    await fs.writeFile(filename,Buffer.from(r.data,'base64'));await c.detach();
  }else await page.screenshot({path:filename});
}
async function exercise(page,label){
  const errors=[],mutations=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('dialog',d=>d.type()==='confirm'?d.accept():d.dismiss());
  await page.route('**/*',route=>{
    if(['GET','HEAD'].includes(route.request().method()))return route.continue();
    mutations.push(route.request().url());return route.abort();
  });
  await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{
    window.__paletteDoc=e.detail.document;
    window.__palettePreviewCount=(window.__palettePreviewCount||0)+1;
  }));
  await page.goto(url);await page.waitForFunction(()=>!document.querySelector('#save').disabled);
  // All fixture setup remains in the local core; no server mutation or CAD job is issued.
  await page.locator('#file').setInputFiles(path.join(root,'examples/mixte-mounted-assembly-study.json'));
  await page.waitForFunction(()=>window.__paletteDoc?.assembly_version===1&&!document.querySelector('#save').disabled);
  const narrow=await page.evaluate(()=>innerWidth<=760);
  const tile=id=>page.locator(`#${id} > summary`);
  const panel=id=>page.locator('#'+id);
  const body=id=>page.locator(`#${id} > .section-content`);
  const topologyState=()=>page.locator('#panel-topology').evaluate(e=>{const c=e.querySelector(':scope > .section-content');return {top:c.scrollTop,client:c.clientHeight,total:c.scrollHeight,height:e.getBoundingClientRect().height,descriptions:[...e.querySelectorAll('.topology-preset-description')].map(d=>d.hidden),connectivity:e.querySelector('#connectivity-details').open};});
  const front=()=>page.evaluate(()=>document.querySelector('.inspector-section.palette-front')?.id);
  const state=()=>page.evaluate(()=>[...document.querySelectorAll('.inspector-section[open]')].map(e=>e.id).sort());
  async function open(id){
    await tile(id).scrollIntoViewIfNeeded();
    if(narrow){const delta=await tile(id).evaluate(e=>e.getBoundingClientRect().top-60);await page.mouse.move(4,60);await page.mouse.wheel(0,delta);}
    if(narrow) await tile(id).click(); else await tile(id).press('Enter');
    await page.waitForFunction(id=>document.getElementById(id).classList.contains('palette-front'),id);
  }
  async function raise(id){
    if(narrow)await page.locator('.palette-front .panel-switcher select').selectOption(id);
    else await panel(id).locator('xpath=..').locator('.slot-label').press('Enter');
    assert.equal(await front(),id);
  }
  await open('panel-topology');
  // Pin all four explanations through their real information controls to exercise a long scroll body.
  for(const id of ['diamond','step-through','mixte','branched'])await page.locator(`[data-topology-info="${id}"]`).click();
  if (!await page.locator('#frame-topology-advanced').evaluate(el => el.open)) await page.locator('#frame-topology-advanced > summary').press('Enter');
  await page.locator('#connectivity-details > summary').click();
  await page.locator('#connectivity-run').click();
  await page.locator('#connectivity-result').waitFor({state:'visible'});
  await body('panel-topology').hover();await page.mouse.wheel(0,650);
  await page.waitForFunction(()=>document.querySelector('#panel-topology > .section-content').scrollTop>0);
  const beforeDoc=await page.evaluate(()=>structuredClone(window.__paletteDoc));
  const previews=await page.evaluate(()=>window.__palettePreviewCount);
  const topScroll=await settledScroll(body('panel-topology'));
  console.log(label,'topology before rider',await topologyState());
  let moved=await box(panel('panel-topology'));
  if(!narrow){
    const h=await box(tile('panel-topology')),x=h.x+90,y=h.y+20;
    await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x-120,y+35,{steps:10});await page.mouse.up();
    moved=await box(panel('panel-topology'));
    near(await body('panel-topology').evaluate(e=>e.scrollTop),topScroll);
    const c=await box(tile('panel-topology')),cx=c.x+100,cy=c.y+20;
    await page.mouse.move(cx,cy);await page.mouse.down();await page.mouse.move(cx+50,cy+30,{steps:8});
    await page.keyboard.press('Escape');await page.waitForTimeout(250);await page.mouse.up();
    assert.equal(await panel('panel-topology').evaluate(e=>e.open),true,'Delayed release after Esc must not close palette');
    const after=await box(panel('panel-topology'));near(after.x,moved.x);near(after.y,moved.y);
  }
  await page.locator('#open-rider-view').press('Enter');
  await page.waitForFunction(()=>document.querySelector('#rider-dialog').open);
  assert.deepEqual(await state(),['panel-rider','panel-topology']);
  await page.locator('#rider-plot').waitFor({state:'visible'});
  await body('panel-rider').hover();await page.mouse.wheel(0,600);
  await page.waitForFunction(()=>document.querySelector('#panel-rider > .section-content').scrollTop>0);
  const riderScroll=await settledScroll(body('panel-rider'));
  await capture(page,label,'rider-front');
  console.log(label,'topology behind rider',await topologyState());
  await raise('panel-topology');console.log(label,'topology after switch',await topologyState());
  near(await body('panel-topology').evaluate(e=>e.scrollTop),topScroll);
  const kept=await box(panel('panel-topology'));if(!narrow){near(kept.x,moved.x);near(kept.y,moved.y);}
  const h=await tile('panel-topology').boundingBox();
  await tile('panel-topology').click({position:{x:h.width-18,y:h.height/2}});
  await page.waitForFunction(()=>!document.querySelector('#panel-topology').open);
  assert.deepEqual(await state(),['panel-rider']);near(await body('panel-rider').evaluate(e=>e.scrollTop),riderScroll);
  await open('panel-topology');
  await page.waitForFunction(t=>Math.abs(document.querySelector('#panel-topology > .section-content').scrollTop-t)<2,topScroll);
  const reopened=await box(panel('panel-topology'));if(!narrow){near(reopened.x,moved.x);near(reopened.y,moved.y);}
  assert.deepEqual(await state(),['panel-rider','panel-topology']);
  const viewport=await page.evaluate(()=>({w:innerWidth,h:innerHeight}));
  for(const id of ['panel-topology','panel-rider']){
    await raise(id);const b=await box(panel(id)),header=await box(tile(id));
    const expectWide=viewport.w>=900;
    assert.equal(await panel(id).getAttribute('data-panel-layout'),expectWide?'wide':'tall',id);
    if(expectWide)assert.ok(b.right-b.x>420,`${id} should use wide layout`);
    else assert.ok(b.right-b.x<=420,`${id} exceeds the compact width`);
    assert.ok(b.right>=48&&b.x<=viewport.w-48&&b.y>=0,`${id} unreachable`);
    assert.ok(header.y>=b.y-1&&header.bottom<=b.bottom+1,`${id} header clipped`);
  }
  await raise('panel-topology');await capture(page,label,'topology-front');
  assert.deepEqual(await page.evaluate(()=>window.__paletteDoc),beforeDoc,'Palette changes must not edit geometry');
  assert.equal(await page.evaluate(()=>window.__palettePreviewCount),previews,'Palette navigation must not recalculate the project');
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
  assert.deepEqual(errors,[]);assert.deepEqual(mutations,[]);
  return {topScroll,riderScroll,moved,reopened};
}
module.exports={exercise};
if(require.main===module)(async()=>{
  await fs.mkdir(artifacts,{recursive:true});const b=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  try{for(const [label,width,height] of (process.argv.includes('--mobile')?[['mobile',390,844]]:[['desktop',1366,768],['landscape',844,390],['mobile',390,844]])){
    const p=await b.newPage({locale: 'it-IT', viewport:{width,height}});try{const result=await exercise(p,label);console.log('PASS palette persistence',label,JSON.stringify(result));}finally{await p.close();}
  }}finally{await b.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
