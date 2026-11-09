#!/usr/bin/env node
/* Semantic and state equivalence of the two opt-in minimal controls. */
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL || 'http://127.0.0.1:8776';
async function exercise(browser,route,width) {
  const context=await browser.newContext({viewport:{width,height:844},deviceScaleFactor:1,locale:'it-IT'});
  try {
    const page=await context.newPage(),errors=[],remote=[];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('request',r=>{if(new URL(r.url()).pathname==='/api/preview') remote.push(r.url());});
    await page.addInitScript(()=>{
      window.__workerTrace=[];const Original=window.Worker;
      window.Worker=class extends Original {
        constructor(url,opts){super(url,opts);window.__workerTrace.push({type:'worker',url:new URL(url,location.href).pathname});}
        postMessage(value,...rest){if(value?.type==='request')window.__workerTrace.push({type:'request',operation:value.payload?.operation??'preview'});return super.postMessage(value,...rest);}
      };
    });
    await page.goto(base+route);await page.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
    const semantic=await page.evaluate(()=>{
      const input=document.querySelector('#reach'),status=document.querySelector('#status');
      return {label:input.labels[0].textContent,description:input.getAttribute('aria-describedby'),
        type:input.type,step:input.step,required:input.required,formBusy:document.querySelector('form').getAttribute('aria-busy'),
        apply:document.querySelector('#apply').textContent,undo:document.querySelector('#undo').textContent,
        help:document.querySelector('#reach-help').textContent,statusRole:status.getAttribute('role'),
        live:status.getAttribute('aria-live'),drawing:document.querySelector('#drawing').getAttribute('aria-label'),
        heading:document.querySelector('h1').textContent};
    });
    const input=page.locator('#reach'),apply=page.locator('#apply'),undo=page.locator('#undo');
    assert.equal(await input.inputValue(),'382');assert.equal(await undo.isDisabled(),true);
    await input.focus();await page.keyboard.press('Tab');assert.equal(await apply.evaluate(e=>e===document.activeElement),true);
    const original=await page.locator('#drawing').innerHTML();assert.ok(original.includes('<svg'));
    await input.fill('10');await apply.press('Enter');
    await page.locator('#status').filter({hasText:'estremi esclusi'}).waitFor();
    assert.equal(await page.locator('#drawing').innerHTML(),original);assert.equal(await undo.isDisabled(),true);
    await input.fill('410');await apply.press('Enter');
    await page.locator('#status').filter({hasText:'Disegno aggiornato.'}).waitFor();
    const edited=await page.locator('#drawing').innerHTML();assert.notEqual(edited,original);
    assert.equal(await undo.isEnabled(),true);
    await undo.press('Enter');await page.locator('#status').filter({hasText:'Ultima modifica annullata.'}).waitFor();
    assert.equal(await input.inputValue(),'382');assert.equal(await undo.isDisabled(),true);
    assert.equal(await page.locator('#drawing').innerHTML(),original);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    const worker=await page.evaluate(()=>window.__workerTrace);
    assert.equal(worker.filter(x=>x.type==='worker' && x.url==='/core-worker.js').length,1);
    assert.deepEqual(worker.filter(x=>x.type==='request').map(x=>x.operation),['preview','project.geometry','preview']);
    assert.deepEqual(errors,[]);assert.deepEqual(remote,[]);
    return {semantic,original,edited};
  } finally {await context.close();}
}
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});try{
  for(const width of [1100,390]) {
    const left=await exercise(browser,'/pilot',width),right=await exercise(browser,'/pilot-js',width);
    assert.deepEqual(left,right,'the two controls must have equivalent semantics and core-produced drawings');
  }
  console.log('Equivalent minimal controls: semantics, Worker, invalid input, edit and undo passed at desktop and 390 px.');
} finally {await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
