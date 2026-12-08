#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const root = path.resolve(__dirname, '..');

async function observe(page) {
  await page.addInitScript(() => {
    window.__presetQA = {sequence:0, transactions:0, document:null};
    document.addEventListener('bikecraft:preview', ({detail}) => {
      window.__presetQA.sequence++;
      window.__presetQA.document = detail.document;
    });
    const Native = window.Worker;
    window.Worker = class extends Native {
      postMessage(packet, ...rest) {
        if (['project.geometry','project.special_frame.apply'].includes(packet.payload?.operation) && !packet.payload.resultOnly) window.__presetQA.transactions++;
        return super.postMessage(packet, ...rest);
      }
    };
  });
}
const read = page => page.evaluate(() => structuredClone(window.__presetQA));
async function ready(page) { await page.waitForFunction(() => !document.querySelector('#save').disabled); }
async function edit(page, action) {
  const before = await read(page);
  await action();
  try { await page.waitForFunction(n => window.__presetQA.sequence > n, before.sequence); }
  catch (error) {
    console.error('Preview timeout',await page.evaluate(()=>({sequence:window.__presetQA.sequence,transactions:window.__presetQA.transactions,status:document.querySelector('#status')?.textContent})));
    throw error;
  }
  await ready(page);
  return (await read(page)).document;
}
async function closeAll(page) {
  for (;;) {
    const header = page.locator('.inspector-section[open].palette-front > summary');
    if (!await header.count()) return;
    await header.click();
    await page.waitForFunction(() => !document.querySelector('.inspector-section[open]') || document.querySelector('.inspector-section[open].palette-front'));
  }
}
async function open(page, id) {
  await closeAll(page);
  await page.locator(`#${id} > summary`).click();
  await page.waitForFunction(id => document.getElementById(id).classList.contains('palette-front'), id);
}
async function load(page, name='tests/fixtures/core_contract/v1/road.json') {
  await closeAll(page);
  return edit(page, () => page.locator('#file').setInputFiles(path.join(root,name)));
}
const action = (page,id) => page.locator(`[data-topology-preset="${id}"]`);
async function capture(page,label,name) {
  const filename=path.join(artifacts,`topology-${name}-${label}.png`);
  if(label==='chrome200') {
    const session=await page.context().newCDPSession(page);
    const result=await session.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
    await fs.writeFile(filename,Buffer.from(result.data,'base64'));await session.detach();
  } else await page.screenshot({path:filename});
}
async function language(page,locale) {
  await page.locator('#open-preferences').click();
  await page.locator('#preferences-ui-language').selectOption(locale);
  await page.locator('#preferences-save').click();
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
}
async function exercise(page,label) {
  await observe(page);const errors=[],requests=[];
  page.on('pageerror',e=>{errors.push(e.message);console.error('PAGEERROR',e.message);});
  page.on('dialog',dialog=>dialog.type()==='confirm'?dialog.accept():dialog.dismiss());
  await page.route('**/*',route=>{
    const request=route.request();
    if(!['GET','HEAD'].includes(request.method())){requests.push(request.url());return route.abort();}
    return route.continue();
  });
  await page.goto(url);await ready(page);
  for(const id of ['diamond','step-through','mixte','branched']) {
    console.log(`Testing ${label} preset ${id}`);
    await load(page);
    if(id==='diamond') {
      await open(page,'panel-topology');
      await edit(page,()=>action(page,'mixte').click());
    }
    const base=(await read(page)).document;
    await open(page,'panel-geometry');
    const field=page.locator('#field-reach');
    const value=Number(await field.inputValue())+2;
    const sentinel=await edit(page,()=>field.fill(String(value)));
    await open(page,'panel-topology');
    const before=await read(page);
    const applied=await edit(page,async()=>{
      await action(page,id).click();
      if(id==='diamond') await page.locator('#frame-type-confirm button[value="apply"]').press('Enter');
    });
    assert.equal((await read(page)).transactions-before.transactions,1,`${id}: exactly one core transaction`);
    const withoutTopology=document=>{
      const copy=structuredClone(document),frame=copy.frame??copy;
      delete frame.geometry.topology;
      // The core records provenance for the edited field; all dimensions, other evidence and components stay exact.
      if(frame.evidence) delete frame.evidence.topology;
      return copy;
    };
    assert.deepEqual(withoutTopology(applied),withoutTopology(sentinel),`${id}: dimensions/components preserved`);
    await closeAll(page);
    assert.deepEqual(await edit(page,()=>page.locator('#undo-edit').click()),sentinel,`${id}: one Undo restores pre-preset document`);
    assert.deepEqual(await edit(page,()=>page.locator('#undo-edit').click()),base,`${id}: previous history sentinel remains`);
    assert.deepEqual(await edit(page,()=>page.locator('#redo-edit').click()),sentinel);
    assert.deepEqual(await edit(page,()=>page.locator('#redo-edit').click()),applied);
    await open(page,'panel-topology');
    assert.equal(await action(page,id).isDisabled(),true,`${id}: already applied`);
    assert.equal(await action(page,id).getAttribute('aria-pressed'),'true');
    const unchanged=await read(page),b=await action(page,id).boundingBox();
    await page.mouse.click(b.x+b.width/2,b.y+b.height/2); // Genuine pointer on the native disabled action.
    await page.waitForTimeout(100);
    assert.equal((await read(page)).transactions,unchanged.transactions,`${id}: no transaction for current preset`);
    assert.equal((await read(page)).sequence,unchanged.sequence);
    await closeAll(page);
    assert.deepEqual(await edit(page,()=>page.locator('#undo-edit').click()),sentinel,`${id}: no extra Undo entry`);
  }
  await load(page);await open(page,'panel-topology');
  const info=page.locator('[data-topology-info="mixte"]');
  const description=page.locator('#topology-preset-description-mixte');
  await page.mouse.move(1,1);await info.hover();await description.waitFor({state:'visible'});
  await capture(page,label,'hover');await page.mouse.move(1,1);
  for(let i=0;i<40&&!await info.evaluate(e=>e===document.activeElement);i++)await page.keyboard.press('Tab');
  assert.equal(await info.evaluate(e=>e===document.activeElement),true,'Info reachable by Tab');
  await description.waitFor({state:'visible'});await capture(page,label,'focus');
  if(label==='mobile') {
    await info.tap();await page.keyboard.press('Tab');await description.waitFor({state:'visible'});
    assert.equal(await info.getAttribute('aria-expanded'),'true');await capture(page,label,'touch');await info.tap();
  }
  await closeAll(page);
  for(const locale of ['it','en','de','es','fr','pt']) {
    await language(page,locale);await open(page,'panel-topology');
    const heading=await page.locator('#topology-presets-heading').innerText();
    assert.ok(heading&&!heading.includes('topology.preset.'),locale);
    assert.equal(await page.locator('[data-topology-preset]').count(),4);
    for(const id of ['diamond','step-through','mixte','branched']) {
      assert.ok(await action(page,id).getAttribute('aria-label'));
      assert.ok((await page.locator(`#topology-preset-description-${id}`).textContent()).length>30);
    }
    await closeAll(page);
    await edit(page,()=>page.locator('#lock-frame').click());
    await open(page,'panel-topology');
    assert.equal(await action(page,'diamond').isDisabled(),true);
    for(const id of ['step-through','mixte','branched']) assert.equal(await action(page,id).isEnabled(),true);
    const state=await read(page);
    const family = ['it','de','fr'].includes(locale) ? 'long_john' : 'wheel_deck';
    const apply=page.locator('[data-special-apply="'+family+'"]');
    await apply.press('Enter');
    const cargoApply=page.locator('#front-cargo-apply');
    await page.waitForFunction(()=>Number(document.querySelector('#front-cargo-fields-wheelbase_mm').value)>1000);
    await capture(page,label,locale+'-cargo');
    await cargoApply.press('Enter');
    const dialog=page.locator('#frame-type-confirm');
    await dialog.waitFor({state:'visible'});
    assert.ok(await dialog.locator('button[value="cancel"]').evaluate(e=>e===document.activeElement));
    const copy=await dialog.innerText();
    assert.ok(!copy.includes('frame.type') && copy.length>60);
    await capture(page,label,locale+'-confirm');
    await page.keyboard.press('Escape');
    assert.deepEqual((await read(page)).document,state.document);
    assert.equal((await read(page)).transactions,state.transactions);
    await edit(page,async()=>{
      await apply.press('Enter');
      await page.locator('#front-cargo-dialog').waitFor({state:'visible'});
      await cargoApply.press('Enter');
      await dialog.waitFor({state:'visible'});
      await dialog.locator('button[value="apply"]').press('Enter');
    });
    const result=(await read(page)).document;
    assert.equal((result.frame ?? result).geometry.front_cargo.family,family);
    await capture(page,label,locale+'-changed');
    await closeAll(page);
    assert.deepEqual(await edit(page,()=>page.locator('#undo-edit').press('Enter')),state.document);
    await closeAll(page);await edit(page,()=>page.locator('#lock-frame').click());
  }
  await language(page,'it');await closeAll(page);await open(page,'panel-topology');
  const layout=await page.locator('#panel-topology').evaluate(e=>{
    const r=e.getBoundingClientRect();return {left:r.left,right:r.right,top:r.top,bottom:r.bottom,w:innerWidth,h:innerHeight,overflow:document.documentElement.scrollWidth>innerWidth};
  });
  assert.ok(layout.left>=0&&layout.right<=layout.w+1&&layout.top>=0&&layout.bottom<=layout.h+1&&!layout.overflow,JSON.stringify(layout));
  await capture(page,label,'overview');
  assert.deepEqual(errors,[]);assert.deepEqual(requests,[]);
}

// Exported for the narrow/real-zoom QA runners as well as the standard invocation.
module.exports={exercise,observe};
if(require.main===module)(async()=>{
  await fs.mkdir(artifacts,{recursive:true});
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  try{for(const [label,width,height] of [['desktop',1366,768],['mobile',844,390],['large',1650,962]]) {
    const page=await browser.newPage({locale: 'it-IT', viewport:{width,height},hasTouch:label==='mobile',deviceScaleFactor:label==='mobile'?5:2});
    try{await exercise(page,label);console.log(`PASS topology presets ${label}`);}finally{await page.close();}
  }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
