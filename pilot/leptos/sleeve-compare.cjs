#!/usr/bin/env node
/* Compare Studio's upper sleeve dialog to the isolated Leptos pilot. */
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
const artifacts=path.resolve(__dirname,'../../build/leptos-pilot');
async function exercise(page,kind) {
  const errors=[],remote=[];page.on('pageerror',error=>errors.push(error.message));
  page.on('request',request=>{if(new URL(request.url()).pathname==='/api/preview')remote.push(request.url());});
  await page.addInitScript(()=>{
    window.__sleeveTrace={urls:[],sent:[],received:[]};
    const Original=window.Worker;
    window.Worker=class extends Original {
      constructor(url,options) {super(url,options);window.__sleeveTrace.urls.push(new URL(url,location.href).pathname);
        this.addEventListener('message',({data})=>{
          const sent=window.__sleeveTrace.sent.find(item=>item.id===data?.id);
          if(sent && data?.type==='success' && data.result?.document && data.result?.svg)
            window.__sleeveTrace.received.push({operation:sent.operation,document:data.result.document,svg:data.result.svg});
        });
      }
      postMessage(data,...rest) {if(data?.type==='request')window.__sleeveTrace.sent.push({id:data.id,operation:data.payload?.operation??'preview'});return super.postMessage(data,...rest);}
    };
  });
  await page.goto(base+(kind==='pilot'?'/pilot-seat-sleeve':'/'));
  if(kind==='pilot') await page.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
  else {
    await page.locator('#save:enabled').waitFor();
    const details=page.locator('#panel-tubes');
    if(!await details.evaluate(e=>e.open))await details.locator(':scope > summary').press('Enter');
    await page.locator('#tube-member').selectOption('seat_tube');
  }
  await page.waitForFunction(()=>window.__sleeveTrace.received.some(r=>r.document && r.svg));
  const result=()=>page.evaluate(()=>window.__sleeveTrace.received.filter(r=>r.document && r.svg).at(-1));
  const original=await result(), initialDrawing=await page.locator('#drawing').innerHTML();
  const entry=page.locator('#seat-sleeve-entry');
  if(!await entry.evaluate(e=>e.open))await entry.locator(':scope > summary').press('Enter');
  const edit=page.locator('#seat-sleeve-edit'), dialog=page.locator('#seat-sleeve-dialog');
  await edit.press('Enter');await dialog.waitFor({state:'visible'});
  await page.keyboard.press('Escape');await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  await edit.press('Enter');await dialog.waitFor({state:'visible'});
  assert.equal(await page.getByRole('dialog',{name:'Manicotto superiore del piantone'}).count(),1);
  assert.equal(await dialog.evaluate(el=>el.matches(':modal')),true);
  assert.equal(await dialog.getAttribute('aria-describedby'),'seat-sleeve-help');
  assert.ok((await dialog.locator('#seat-sleeve-help').innerText()).length>0);
  for(let i=0;i<12;i++) {
    await page.keyboard.press('Tab');
    assert.equal(await dialog.evaluate(el=>el.contains(document.activeElement) || document.activeElement===document.body),true,'modal focus cannot reach background controls');
  }
  await dialog.locator('[name=length_mm]').focus();
  const fields=['length_mm','wall_mm','setback_mm','radial_gap_mm'];
  const semantics=await dialog.evaluate((el,fields)=>fields.map(name=>{
    const i=el.querySelector(`[name="${name}"]`);return {name,label:i.labels[0].textContent.trim(),type:i.type,min:i.min,max:i.max,step:i.step,required:i.required};
  }),fields);
  const get=name=>dialog.locator(`[name="${name}"]`),apply=dialog.locator('#seat-sleeve-apply');
  await page.waitForFunction(()=>document.activeElement?.name==='length_mm');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(()=>document.activeElement?.name),'wall_mm');
  assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
  assert.equal(await dialog.evaluate(el=>{const box=el.getBoundingClientRect();return box.left>=-1 && box.right<=innerWidth+1;}),true,
    'dialog must fit in the visible viewport');
  assert.equal(await get('length_mm').inputValue(),'60');assert.equal(await get('wall_mm').inputValue(),'1.5');
  const advanced=dialog.locator('details');assert.equal(await advanced.evaluate(e=>e.open),false);
  await advanced.locator('summary').press('Enter');
  await get('length_mm').fill('300');await get('setback_mm').fill('300');await apply.press('Enter');
  const alert=dialog.locator('#seat-sleeve-error');assert.equal(await alert.getAttribute('role'),'alert');await alert.filter({hasText:'restare sopra la piega'}).waitFor();
  await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-error');
  assert.equal(await page.locator('#drawing').innerHTML(),initialDrawing);
  fs.mkdirSync(artifacts,{recursive:true});
  const metrics=await page.evaluate(()=>({width:innerWidth,height:innerHeight,dpr:devicePixelRatio}));
  const screenshot=path.join(artifacts,`sleeve-${kind}-${metrics.width}.png`);
  if(metrics.dpr===2) {
    // Playwright's default viewport screenshot clips a real Chrome page zoom.
    const cdp=await page.context().newCDPSession(page);
    const captured=await cdp.send('Page.captureScreenshot',{format:'png',captureBeyondViewport:true,
      clip:{x:0,y:0,width:metrics.width*metrics.dpr,height:metrics.height*metrics.dpr,scale:1}});
    fs.writeFileSync(screenshot,Buffer.from(captured.data,'base64'));await cdp.detach();
  } else await page.screenshot({path:screenshot,animations:'disabled'});
  const errorText=await alert.innerText();
  await get('length_mm').fill('65');await get('setback_mm').fill('8');await apply.press('Enter');
  await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  const added=await result();assert.equal(added.operation,'project.geometry');assert.equal(added.document.geometry.seat_sleeve.length_mm,65);
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(),1);
  const summary=await page.locator('#seat-sleeve-summary').innerText();
  await edit.press('Enter');await dialog.waitFor({state:'visible'});assert.equal(await advanced.evaluate(e=>e.open),false);
  await get('length_mm').fill('80');await dialog.locator('#seat-sleeve-cancel').press('Enter');
  await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  assert.equal((await result()).document.geometry.seat_sleeve.length_mm,65);
  await edit.press('Enter');await dialog.waitFor({state:'visible'});
  assert.equal(await get('length_mm').inputValue(),'65');
  await advanced.locator('summary').press('Enter');
  assert.equal(await get('setback_mm').inputValue(),'8');
  await get('radial_gap_mm').fill('');await advanced.locator('summary').press('Enter');
  await apply.press('Enter');assert.equal(await advanced.evaluate(e=>e.open),true,'invalid field must reveal its disclosure');
  await get('length_mm').fill('70');await get('wall_mm').fill('2');await get('setback_mm').fill('10');await get('radial_gap_mm').fill('0.4');
  await apply.press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  const edited=await result();assert.equal(edited.operation,'project.geometry');assert.equal(edited.document.geometry.seat_sleeve.radial_gap_mm,0.4);
  await edit.press('Enter');await dialog.waitFor({state:'visible'});
  assert.equal(await dialog.locator('#seat-sleeve-remove').isVisible(),true);
  await dialog.locator('#seat-sleeve-remove').press('Enter');await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  const removed=await result();assert.equal(removed.operation,'project.geometry');assert.equal(removed.document.geometry.seat_sleeve??null,null);
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(),0);
  assert.deepEqual(await page.evaluate(()=>window.__sleeveTrace.urls),['/core-worker.js']);
  assert.deepEqual(remote,[]);assert.deepEqual(errors,[]);
  if(kind==='pilot') {
    const bootstrap=await page.evaluate(()=>fetch('/api/project',{cache:'no-store'}).then(r=>r.json()));
    assert.deepEqual(bootstrap.document,original.document,'pilot must not modify the server project');
  }
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  return {semantics,errorText,summary,original,added,edited,removed};
}
async function main() {
  const zoom=process.argv.includes('--zoom'),accessibility=process.argv.includes('--accessibility'),viewports=zoom?[[720,500]]:accessibility?[[390,844]]:[[1366,768],[390,844]];
  for(const [width,height] of viewports) {
    const results={};
    for(const kind of ['studio','pilot']) {
      const profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-sleeve-')):null;
      const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
      const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width,height}});
      try {
        const page=zoom?context.pages()[0]:await context.newPage();
        if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
        if(process.argv.includes('--large-text')) await page.addInitScript(()=>localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,large_text:true})));
        if(accessibility) {await page.emulateMedia({forcedColors:'active',reducedMotion:'reduce'});await page.addInitScript(()=>document.addEventListener('DOMContentLoaded',()=>{document.documentElement.style.fontSize='200%';},{once:true}));}
        results[kind]=await exercise(page,kind);
        if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
      } finally {await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
    }
    assert.deepEqual(results.pilot,results.studio,'both panels must produce the same results and accessible field semantics');
  }
  console.log(zoom?'Upper sleeve Studio/Leptos comparison passed at Chrome 200%.':accessibility?'Upper sleeve Studio/Leptos comparison passed at 390 px, 200% text, forced colors and reduced motion.':'Upper sleeve Studio/Leptos comparison passed at desktop and 390 px.');
}
main().catch(error=>{console.error(error);process.exitCode=1;});
