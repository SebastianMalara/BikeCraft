#!/usr/bin/env node
/* Same minimal controls in JavaScript and Leptos; no production Studio benchmark. */
const assert=require('node:assert/strict');
const crypto=require('node:crypto');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {performance}=require('node:perf_hooks');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
const base=process.env.BIKECRAFT_PILOT_URL || 'http://127.0.0.1:8776';
const samples=Number(process.env.BIKECRAFT_COMPARE_SAMPLES || 10);
if (!Number.isInteger(samples) || samples<3 || samples>100) throw Error('BIKECRAFT_COMPARE_SAMPLES must be an integer from 3 to 100');
function digest(value) {return crypto.createHash('sha256').update(value).digest('hex');}
const scriptHash=digest(fs.readFileSync(__filename));
function stats(values) {
  const sorted=[...values].sort((a,b)=>a-b),mid=Math.floor(sorted.length/2);
  return {median_ms:sorted.length%2 ? sorted[mid] : (sorted[mid-1]+sorted[mid])/2,
          p95_nearest_rank_ms:sorted[Math.ceil(sorted.length*.95)-1], samples:values.length};
}
async function measure(browser,kind,index) {
  const context=await browser.newContext({viewport:{width:1100,height:844},deviceScaleFactor:1,locale:'it-IT'});
  try {
    const page=await context.newPage();const errors=[],serverPreview=[];
    page.on('pageerror',error=>errors.push(error.message));
    page.on('request',request=>{if(new URL(request.url()).pathname==='/api/preview') serverPreview.push(request.url());});
    await page.addInitScript(()=>{
      window.__compareWorker={urls:[],sent:[],received:[]};
      document.addEventListener('bikecraft:preview',event=>{window.__comparePreview=event.detail;});
      const Original=window.Worker;
      window.Worker=class extends Original {
        constructor(url,options) {
          super(url,options);window.__compareWorker.urls.push(new URL(url,location.href).pathname);
          this.addEventListener('message',({data})=>{
            const pending=window.__compareWorker.sent.find(item=>item.id===data?.id);
            if (pending && data?.type==='success') window.__compareWorker.received.push({id:data.id,
              operation:pending.operation,elapsed_ms:performance.now()-pending.start,
              reach:data.result?.document?.geometry?.reach ?? null,
              document:data.result?.document ?? null,svg:data.result?.svg ?? null});
          });
        }
        postMessage(message,...rest) {
          if (message?.type==='request') window.__compareWorker.sent.push({id:message.id,
            operation:message.payload?.operation ?? 'preview',start:performance.now()});
          return super.postMessage(message,...rest);
        }
      };
    });
    let started=performance.now();await page.goto(base+(kind==='pilot'?'/pilot':'/pilot-js'));
    await page.locator('#status').filter({hasText:'Disegno pronto'}).waitFor();
    const startup=performance.now()-started;
    assert.deepEqual(await page.evaluate(()=>[innerWidth,innerHeight,devicePixelRatio,navigator.language]),
      [1100,844,1,'it-IT'], 'both frontends must use the requested viewport, scale and locale');
    await page.waitForFunction(()=>window.__compareWorker.received.some(row=>row.document && row.svg));
    const initial=await page.evaluate(()=>window.__compareWorker.received.filter(row=>row.document && row.svg).at(-1));
    assert.equal(initial.reach,382,'both frontends must start from the same bootstrap reach');
    const initialDrawing=await page.locator('#drawing').innerHTML();
    const beforeEdit=await page.evaluate(()=>window.__compareWorker.received.length);
    started=performance.now();
    await page.locator('#reach').fill('410');await page.locator('#apply').press('Enter');
    await page.locator('#status').filter({hasText:'Disegno aggiornato'}).waitFor();
    const edit=performance.now()-started;
    const afterEdit=await page.evaluate(({before})=>window.__compareWorker.received.slice(before).find(row=>row.operation==='project.geometry' && row.reach===410),{before:beforeEdit});
    assert.ok(afterEdit?.document && afterEdit?.svg,'edit must receive project.geometry from the Worker');
    assert.notEqual(await page.locator('#drawing').innerHTML(),initialDrawing,'the displayed drawing must change');
    const beforeUndo=await page.evaluate(()=>window.__compareWorker.received.length);
    started=performance.now();
    await page.locator('#undo').press('Enter');
    await page.locator('#status').filter({hasText:'Ultima modifica annullata'}).waitFor();
    const undo=performance.now()-started;
    const afterUndo=await page.evaluate(({before})=>window.__compareWorker.received.slice(before).find(row=>row.reach===382 && row.document && row.svg),{before:beforeUndo});
    assert.ok(afterUndo,'undo must receive the restored document and drawing from the Worker');
    const urls=await page.evaluate(()=>window.__compareWorker.urls);
    assert.deepEqual(urls,['/core-worker.js']);assert.deepEqual(serverPreview,[]);assert.deepEqual(errors,[]);
    assert.deepEqual(afterUndo.document,initial.document,'undo must restore the exact starting document');
    assert.equal(afterUndo.svg,initial.svg,'undo must restore the exact starting Worker drawing');
    assert.equal(await page.locator('#drawing').innerHTML(),initialDrawing,'undo must restore the displayed drawing');
    const inspection=await page.evaluate(()=>({
      input_count:document.querySelectorAll('input').length,
      button_count:document.querySelectorAll('button').length,
      labeled_inputs:[...document.querySelectorAll('input')].filter(i=>i.labels?.length||i.getAttribute('aria-label')).length,
      live_regions:document.querySelectorAll('[aria-live],[role="status"],[role="alert"]').length,
      svg_count:document.querySelectorAll('svg').length,
    }));
    return {row:{sample:index,kind,startup_ms:startup,edit_ms:edit,undo_ms:undo,
      edit_worker_roundtrip_ms:afterEdit.elapsed_ms,undo_worker_roundtrip_ms:afterUndo.elapsed_ms,
      worker_url:urls[0],edit_operation:afterEdit.operation,undo_operation:afterUndo.operation,
      ...inspection},
      outputs:{initial_document:initial.document,edited_document:afterEdit.document,
        initial_svg:initial.svg,edited_svg:afterEdit.svg}};
  } finally {await context.close();}
}
(async()=>{
  const channel=process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium';
  const rows=[],outputs=[];
  let version;
  async function one(browser,kind,index) {version=browser.version();return measure(browser,kind,index);}
  async function pair(mode,index,shared,record=true) {
    const pair={};
    for(const kind of index%2 ? ['control','pilot'] : ['pilot','control']) {
      const browser=shared || await chromium.launch({channel});
      try {pair[kind]=await one(browser,kind,index);} finally {if(!shared) await browser.close();}
    }
    for(const key of ['initial_document','edited_document','initial_svg','edited_svg'])
      assert.deepEqual(pair.control.outputs[key],pair.pilot.outputs[key],`core output differs: ${key}`);
    if (!record) return;
    rows.push({...pair.control.row,mode},{...pair.pilot.row,mode});
    outputs.push({mode,sample:index+1,
      initial_document_sha256:digest(JSON.stringify(pair.control.outputs.initial_document)),
      edited_document_sha256:digest(JSON.stringify(pair.control.outputs.edited_document)),
      initial_svg_sha256:digest(pair.control.outputs.initial_svg),edited_svg_sha256:digest(pair.control.outputs.edited_svg)});
  }
  // Fresh browser process per observation, not a cold operating system cache.
  await pair('new_process',0,null,false);
  for(let i=0;i<samples;i++) await pair('new_process',i,null);
  const warm=await chromium.launch({channel});
  try {
    await pair('reused_process',0,warm,false);
    for(let i=0;i<samples;i++) await pair('reused_process',i,warm);
  } finally {await warm.close();}
  const summary={};for(const mode of ['new_process','reused_process']) {summary[mode]={};
    for(const kind of ['control','pilot']) {summary[mode][kind]={};
      for(const metric of ['startup_ms','edit_ms','undo_ms','edit_worker_roundtrip_ms','undo_worker_roundtrip_ms'])
        summary[mode][kind][metric]=stats(rows.filter(row=>row.mode===mode && row.kind===kind).map(row=>row[metric]));}}
  let revision='unknown',dirty=null;try{
    revision=execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim();
    dirty=Boolean(execFileSync('git',['status','--porcelain'],{cwd:root,encoding:'utf8'}).trim());
  }catch{}
  const report={scope:'Opt-in simple reach and undo controls only, same bridge/Worker and functionality. New browser process vs reused process; both use new contexts, uncontrolled OS caches and host load. Timings include automation and Worker roundtrip, not CPU. No page or Worker memory, assistive technology, production Studio or migration decision is measured. Ten default samples do not yield a stable tail estimate.',
    conditions:{revision,dirty,browser_version:version,browser_channel:channel,
      host_platform:os.platform(),host_arch:os.arch(),node_version:process.version,
      viewport:{width:1100,height:844},device_scale_factor:1,locale:'it-IT',samples_per_frontend_per_mode:samples,
      warmups:'one unreported pair per mode',order:'alternating first frontend per pair',starting_reach_mm:382,edited_reach_mm:410,
      script_sha256:scriptHash,
      worker_sha256:digest(fs.readFileSync(path.join(root,'src/bikecraft/studio_assets/core-worker.js'))),
      bridge_sha256:digest(fs.readFileSync(path.join(root,'pilot/leptos/assets/pilot-bridge.js'))),
      control_sha256:digest(fs.readFileSync(path.join(root,'pilot/leptos/assets/control.js'))),
      style_sha256:digest(fs.readFileSync(path.join(root,'pilot/leptos/assets/pilot-style.css'))),
      core_wasm_sha256:digest(fs.readFileSync(path.join(root,'src/bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm'))),
      pilot_wasm_sha256:digest(fs.readFileSync(path.join(root,'build/leptos-pilot/bikecraft_leptos_pilot_bg.wasm')))},summary,outputs,rows};
  const out=path.join(root,'build/leptos-pilot/equivalent-comparison.json');fs.mkdirSync(path.dirname(out),{recursive:true});
  fs.writeFileSync(out,JSON.stringify(report,null,2)+'\n');console.log(`Measurements: ${out}`);
})().catch(error=>{console.error(error);process.exitCode=1;});
