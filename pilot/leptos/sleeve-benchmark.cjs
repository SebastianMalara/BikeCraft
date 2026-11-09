#!/usr/bin/env node
/* Repeated comparable upper-sleeve interactions; not a full Studio benchmark. */
const assert=require('node:assert/strict');
const crypto=require('node:crypto');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {performance}=require('node:perf_hooks');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..'),base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
const samples=Number(process.env.BIKECRAFT_SLEEVE_SAMPLES||10);
if(!Number.isInteger(samples)||samples<3||samples>100)throw Error('BIKECRAFT_SLEEVE_SAMPLES must be an integer from 3 to 100');
const digest=value=>crypto.createHash('sha256').update(value).digest('hex');
const fileHash=relative=>digest(fs.readFileSync(path.join(root,relative)));
const scriptHash=digest(fs.readFileSync(__filename));
function stats(values){const a=[...values].sort((x,y)=>x-y),n=a.length;return {samples:n,
  median_ms:n%2?a[(n-1)/2]:(a[n/2-1]+a[n/2])/2,p95_nearest_rank_ms:a[Math.ceil(n*.95)-1]};}
async function measure(browser,kind,sample){
  const context=await browser.newContext({viewport:{width:1366,height:768},deviceScaleFactor:1,locale:'it-IT'});
  try {
    const page=await context.newPage(),errors=[],remote=[];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('request',r=>{if(new URL(r.url()).pathname==='/api/preview')remote.push(r.url());});
    await page.addInitScript(()=>{
      window.__bench={urls:[],sent:[],results:[],failures:[]};const Original=window.Worker;
      window.Worker=class extends Original {
        constructor(url,options){super(url,options);window.__bench.urls.push(new URL(url,location.href).pathname);
          this.addEventListener('message',({data})=>{
            const sent=window.__bench.sent.find(item=>item.id===data?.id);
            if(!sent)return;
            if(data.type==='input-error')window.__bench.failures.push({operation:sent.operation,message:data.message});
            if(data.type==='success' && data.result?.document && data.result?.svg)
              window.__bench.results.push({operation:sent.operation,document:data.result.document,svg:data.result.svg});
          });}
        postMessage(value,...rest){if(value?.type==='request')window.__bench.sent.push({id:value.id,operation:value.payload?.operation??'preview'});return super.postMessage(value,...rest);}
      };
    });
    await page.goto(base+(kind==='pilot'?'/pilot-seat-sleeve':'/'));
    if(kind==='pilot')await page.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
    else {await page.locator('#save:enabled').waitFor();const panel=page.locator('#panel-tubes');
      if(!await panel.evaluate(el=>el.open))await panel.locator(':scope > summary').press('Enter');
      await page.locator('#tube-member').selectOption('seat_tube');}
    assert.deepEqual(await page.evaluate(()=>[innerWidth,innerHeight,devicePixelRatio,navigator.language]),[1366,768,1,'it-IT']);
    await page.waitForFunction(()=>window.__bench.results.some(r=>r.document && r.svg));
    const latest=()=>page.evaluate(()=>window.__bench.results.at(-1));
    const initial=await latest(),drawing=await page.locator('#drawing').innerHTML();
    const entry=page.locator('#seat-sleeve-entry');if(!await entry.evaluate(el=>el.open))await entry.locator(':scope > summary').press('Enter');
    const edit=page.locator('#seat-sleeve-edit'),dialog=page.locator('#seat-sleeve-dialog');
    let start=performance.now();await edit.press('Enter');await dialog.waitFor({state:'visible'});
    await page.waitForFunction(()=>document.activeElement?.name==='length_mm');
    const dialogOpen=performance.now()-start;
    const get=name=>dialog.locator(`[name="${name}"]`),apply=dialog.locator('#seat-sleeve-apply');
    assert.deepEqual(await Promise.all(['length_mm','wall_mm','setback_mm','radial_gap_mm'].map(name=>get(name).inputValue())),['60','1.5','0','0']);
    await dialog.locator('details > summary').press('Enter');await get('length_mm').fill('300');await get('setback_mm').fill('300');
    start=performance.now();await apply.press('Enter');await dialog.locator('#seat-sleeve-error').filter({hasText:'restare sopra la piega'}).waitFor();
    await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-error');
    const invalid=performance.now()-start;
    const failure=await page.evaluate(()=>window.__bench.failures.at(-1));assert.equal(failure?.operation,'project.geometry');
    assert.equal(await page.locator('#drawing').innerHTML(),drawing,'invalid input cannot change drawing');
    assert.deepEqual((await latest()).document,initial.document,'invalid input cannot change project');
    await get('length_mm').fill('65');await get('wall_mm').fill('1.5');await get('setback_mm').fill('8');await get('radial_gap_mm').fill('0');
    start=performance.now();await apply.press('Enter');await dialog.waitFor({state:'hidden'});
    await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
    await page.locator('#drawing [data-seat-sleeve]').waitFor();const accepted=performance.now()-start;
    const added=await latest();assert.equal(added.operation,'project.geometry');assert.equal(added.document.geometry.seat_sleeve.length_mm,65);
    await edit.press('Enter');await dialog.waitFor({state:'visible'});
    start=performance.now();await dialog.locator('#seat-sleeve-remove').press('Enter');await dialog.waitFor({state:'hidden'});
    await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
    assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(),0);const remove=performance.now()-start;
    const removed=await latest();assert.equal(removed.operation,'project.geometry');assert.equal(removed.document.geometry.seat_sleeve??null,null);
    assert.deepEqual(await page.evaluate(()=>window.__bench.urls),['/core-worker.js']);assert.deepEqual(errors,[]);assert.deepEqual(remote,[]);
    return {row:{sample,kind,dialog_open_ms:dialogOpen,invalid_feedback_ms:invalid,accepted_edit_ms:accepted,remove_ms:remove},
      outputs:{initial_document:initial.document,initial_svg:initial.svg,added_document:added.document,added_svg:added.svg,
        removed_document:removed.document,removed_svg:removed.svg}};
  } finally {await context.close();}
}
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});try{
  const rows=[],outputs=[];
  for(let i=-2;i<samples;i++){
    const pair={};for(const kind of (i+2)%2?['pilot','studio']:['studio','pilot'])pair[kind]=await measure(browser,kind,i+1);
    for(const key of Object.keys(pair.studio.outputs))assert.deepEqual(pair.studio.outputs[key],pair.pilot.outputs[key],`core output differs: ${key}`);
    if(i<0)continue;
    rows.push(pair.studio.row,pair.pilot.row);
    outputs.push({sample:i+1,...Object.fromEntries(Object.entries(pair.studio.outputs).map(([k,v])=>[k+'_sha256',digest(typeof v==='string'?v:JSON.stringify(v))]))});
  }
  const summary={};for(const kind of ['studio','pilot']){summary[kind]={};for(const key of ['dialog_open_ms','invalid_feedback_ms','accepted_edit_ms','remove_ms'])summary[kind][key]=stats(rows.filter(r=>r.kind===kind).map(r=>r[key]));}
  let revision='unknown',dirty=null;try{revision=execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim();dirty=Boolean(execFileSync('git',['status','--porcelain'],{cwd:root,encoding:'utf8'}).trim());}catch{}
  const report={scope:'One upper sleeve interaction, not full Studio or a framework comparison. Panel selection precedes open timing. Values are filled before timing invalid and accepted submissions; remove timing starts with the populated dialog already open. Each measurement includes Playwright actions and waits, Worker and rendering; not CPU. Fresh contexts reuse one browser process; caches and host load are uncontrolled. p95 with ten samples is the maximum. No memory, screen-reader, full equivalence or migration conclusion.',
    conditions:{revision,dirty,browser_version:browser.version(),browser_channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium',node_version:process.version,host_platform:os.platform(),host_arch:os.arch(),viewport:{width:1366,height:768},device_scale_factor:1,locale:'it-IT',samples_per_frontend:samples,warmup_pairs:2,order:'alternating per pair',script_sha256:scriptHash,
      studio_panel_sha256:fileHash('src/bikecraft/studio_assets/seat-sleeve.js'),pilot_source_sha256:fileHash('pilot/leptos/src/sleeve.rs'),
      worker_sha256:fileHash('src/bikecraft/studio_assets/core-worker.js'),bridge_sha256:fileHash('pilot/leptos/assets/pilot-bridge.js'),
      core_wasm_sha256:fileHash('src/bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm'),pilot_wasm_sha256:fileHash('build/leptos-pilot/bikecraft_leptos_pilot_bg.wasm')},summary,outputs,rows};
  const out=path.join(root,'build/leptos-pilot/sleeve-benchmark.json');fs.mkdirSync(path.dirname(out),{recursive:true});fs.writeFileSync(out,JSON.stringify(report,null,2)+'\n');console.log(`Measurements: ${out}`);
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
