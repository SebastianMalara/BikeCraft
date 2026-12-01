#!/usr/bin/env node
// Real Studio and Worker; only the response scheduling/failure is controlled.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773';
(async()=>{
 const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 const context=await browser.newContext({locale: 'it-IT', acceptDownloads:true});const page=await context.newPage();
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(()=>{
   window.__sequence=0;document.addEventListener('bikecraft:preview',({detail})=>{window.__preview=detail;window.__sequence++;});
   const Native=window.Worker;window.__count=0;window.__hold=false;window.__fail=false;window.__release=()=>{window.__held?.();window.__held=null;};
   window.Worker=class extends Native {
     postMessage(data,...rest){if(data.payload?.operation==='project.geometry'){window.__count++;this.target=data.id;}super.postMessage(data,...rest);}
     addEventListener(type,listener,opts){if(type!=='message')return super.addEventListener(type,listener,opts);
       return super.addEventListener(type,event=>{const data=event.data;
         if(data.id===this.target && data.type==='success' && window.__fail){window.__fail=false;listener.call(this,{data:{...data,type:'unavailable',message:'test interruption'}});return;}
         if(data.id===this.target && data.type==='success' && window.__hold){window.__held=()=>listener.call(this,event);window.__hold=false;return;}
         listener.call(this,event);
       },opts);
     }
   };
 });
 try{
  await page.goto(base);await page.locator('#save:enabled').waitFor();
  await page.evaluate(async()=>{
    const studio=document.querySelector('script[src$="/studio.js"]');
    window.__module=await import(studio.src);window.__ok=true;window.__recovered=0;window.__callbacks=0;
    window.__start=(length, guarded=true)=>{
      window.__controller=new AbortController();window.__done=null;
      const guard=guarded?{signal:window.__controller.signal,isCurrent:()=>window.__ok,onRecovered:()=>window.__recovered++}:undefined;
      const sleeve={length_mm:length,wall_mm:1.5,setback_mm:0,radial_gap_mm:0};
      window.__module.commitProjectEdit('project.geometry',{changes:{seat_sleeve:sleeve}}, {id:'sleeve.updated'},()=>window.__callbacks++,()=>window.__callbacks++,undefined,guard).then(v=>window.__done=v);
    };
  });
  const start=async length=>{await page.evaluate(n=>window.__start(n),length);};
  const waitDone=()=>page.waitForFunction(()=>window.__done!==null);
  const sleeve=()=>page.evaluate(()=>window.__preview.document.geometry.seat_sleeve??null);
  assert.equal(await sleeve(),null);assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  await page.evaluate(()=>{window.__ok=false;window.__start(60);});await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);assert.equal(await page.evaluate(()=>window.__count),0);
  await page.evaluate(()=>{window.__ok=true;window.__hold=true;});await start(60);await page.waitForFunction(()=>Boolean(window.__held));
  await page.evaluate(()=>{window.__controller.abort();window.__release();});await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);
  assert.equal(await sleeve(),null);assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  await page.evaluate(()=>{window.__hold=true;window.__ok=true;});await start(61);await page.waitForFunction(()=>Boolean(window.__held));
  await page.evaluate(()=>{window.__ok=false;window.__release();});await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);
  assert.equal(await sleeve(),null);assert.equal(await page.locator('#undo-edit').isDisabled(),true);assert.equal(await page.evaluate(()=>window.__callbacks),0);
  await page.evaluate(()=>window.__ok=true);await start(65);await waitDone();assert.equal(await page.evaluate(()=>window.__done),true);assert.equal((await sleeve()).length_mm,65);
  await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>!window.__preview.document.geometry.seat_sleeve);assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  await page.locator('#redo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===65);
  await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='true');
  await page.evaluate(()=>window.__ok=document.querySelector('#lock-frame').getAttribute('aria-pressed')!=='true');
  const count=await page.evaluate(()=>window.__count);await start(70);await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);assert.equal(await page.evaluate(()=>window.__count),count);
  await page.evaluate(()=>window.__ok=true);await start(70);await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);assert.equal((await sleeve()).length_mm,65);
  await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='false');
  await page.evaluate(()=>{window.__ok=true;window.__fail=true;});await start(75);await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);
  await page.locator('#retry-core:visible').waitFor();const failedCount=await page.evaluate(()=>window.__count);
  await page.locator('#retry-core').press('Enter');await page.locator('#save:enabled').waitFor();
  assert.equal(await page.evaluate(()=>window.__count),failedCount);assert.equal((await sleeve()).length_mm,65);assert.equal(await page.evaluate(()=>window.__recovered),1);
  await start(75);await waitDone();assert.equal(await page.evaluate(()=>window.__done),true);assert.equal((await sleeve()).length_mm,75);
  // A second failed guarded edit becomes invalid before retry: no callback or write.
  await page.evaluate(()=>window.__fail=true);await start(80);await waitDone();await page.locator('#retry-core:visible').waitFor();
  const secondCount=await page.evaluate(()=>window.__count);await page.evaluate(()=>window.__controller.abort());
  await page.locator('#retry-core').press('Enter');await page.locator('#save:enabled').waitFor();
  assert.equal(await page.evaluate(()=>window.__count),secondCount);assert.equal(await page.evaluate(()=>window.__recovered),1);assert.equal((await sleeve()).length_mm,75);
  // Existing unguarded callers still retry the edit automatically after recovery.
  await page.evaluate(()=>{window.__fail=true;window.__start(82,false);});await waitDone();
  await page.locator('#retry-core:visible').waitFor();const oldCount=await page.evaluate(()=>window.__count);
  await page.locator('#retry-core').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===82);
  await page.locator('#save:enabled').waitFor();assert.equal(await page.evaluate(()=>window.__count),oldCount+1);
  await page.locator('#undo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===75);
  await page.locator('#redo-edit').press('Enter');await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===82);
  const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const data=await require('node:fs/promises').readFile(await download.path());
  const beforeReopen=await page.evaluate(()=>window.__sequence);
  await page.locator('#file').setInputFiles({name:'guarded.json',mimeType:'application/json',buffer:data});
  await page.waitForFunction(sequence=>window.__sequence>sequence && !document.querySelector('#save').disabled &&
    document.querySelector('#undo-edit').disabled && window.__preview.document.geometry.seat_sleeve?.length_mm===82,beforeReopen);
  // A newer real document transaction supersedes a held response.
  const oldReach=await page.evaluate(()=>window.__preview.document.geometry.reach);
  await page.evaluate(()=>{window.__ok=true;window.__hold=true;window.__start(86);});
  await page.waitForFunction(()=>Boolean(window.__held));
  const replacement=await page.evaluate(async reach=>{
    window.__ok=false;
    return window.__module.commitProjectEdit('project.geometry',{changes:{reach:reach+5}}, 'Replacement applied');
  },oldReach);
  assert.equal(replacement,true);await waitDone();assert.equal(await page.evaluate(()=>window.__done),false);
  await page.evaluate(()=>window.__release());
  assert.equal((await sleeve()).length_mm,82);
  assert.equal(await page.evaluate(()=>window.__preview.document.geometry.reach),oldReach+5);
  await page.locator('#undo-edit').press('Enter');
  await page.waitForFunction(reach=>window.__preview.document.geometry.reach===reach,oldReach);
  assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  // A superseded transaction finishing must not clear the newer one's busy state.
  await page.evaluate(()=>{window.__ok=true;window.__hold=true;window.__start(87);});
  await page.waitForFunction(()=>Boolean(window.__held));
  await page.evaluate(()=>{
    window.__oldHeld=window.__held;window.__held=null;window.__hold=true;window.__ok=false;window.__replacement=null;
    window.__module.commitProjectEdit('project.geometry',{changes:{reach:window.__preview.document.geometry.reach+3}},'Newer edit').then(v=>window.__replacement=v);
  });
  await page.waitForFunction(()=>window.__done===false && Boolean(window.__held));
  assert.equal(await page.locator('#save').isDisabled(),true,'newer edit remains busy');
  await page.evaluate(()=>window.__release());await page.waitForFunction(()=>window.__replacement!==null);
  assert.equal(await page.evaluate(()=>window.__replacement),true);
  await page.evaluate(()=>window.__oldHeld());await page.locator('#save:enabled').waitFor();
  assert.deepEqual(errors,[]);console.log('Guarded Studio transactions: cancellation, lock, stale, history, saved project and Worker recovery passed.');
 }finally{await context.close();await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
