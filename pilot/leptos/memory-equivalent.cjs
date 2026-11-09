#!/usr/bin/env node
/* Optional Chromium estimate including associated workers; separate from timing runs. */
const assert=require('node:assert/strict');
const crypto=require('node:crypto');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..'), base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
const digest=path=>crypto.createHash('sha256').update(fs.readFileSync(path)).digest('hex');
const scriptHash=digest(__filename);
const samples=Number(process.env.BIKECRAFT_MEMORY_SAMPLES||5);
if(!Number.isInteger(samples)||samples<1||samples>30)throw Error('BIKECRAFT_MEMORY_SAMPLES must be an integer from 1 to 30');
async function run(kind,index) {
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium',args:['--enable-blink-features=ForceEagerMeasureMemory']});
  try {
    const context=await browser.newContext({viewport:{width:1100,height:844},deviceScaleFactor:1,locale:'it-IT'});
    const page=await context.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
    await page.addInitScript(()=>{window.__workers=[];const Original=window.Worker;window.Worker=class extends Original{
      constructor(url,options){super(url,options);window.__workers.push(new URL(url,location.href).pathname);}
    };});
    await page.goto(base+(kind==='pilot'?'/pilot':'/pilot-js'));
    await page.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
    assert.deepEqual(await page.evaluate(()=>window.__workers),['/core-worker.js']);assert.deepEqual(errors,[]);
    async function measure() {
      return page.evaluate(async()=>{
        if(!window.crossOriginIsolated)return {available:false,reason:'not_cross_origin_isolated'};
        if(typeof performance.measureUserAgentSpecificMemory!=='function')return {available:false,reason:'api_unavailable'};
        try {
          const value=await Promise.race([performance.measureUserAgentSpecificMemory(),
            new Promise((_,reject)=>setTimeout(()=>reject(new Error('timeout')),12000))]);
          const worker=value.breakdown.filter(part=>part.attribution?.some(a=>a.scope==='DedicatedWorkerGlobalScope' && new URL(a.url,location.href).pathname==='/core-worker.js'));
          return {available:true,bytes:value.bytes,worker_attributed_bytes:worker.length?worker.reduce((sum,part)=>sum+part.bytes,0):null,breakdown:value.breakdown};
        } catch(e) {return {available:false,reason:e.name==='SecurityError'?'security_error':e.message};}
      });
    }
    const initial=await measure();
    for(let i=0;i<10;i++) {
      await page.locator('#reach').fill('410');await page.locator('#apply').press('Enter');
      await page.locator('#status').filter({hasText:'Disegno aggiornato.'}).waitFor();
      await page.locator('#undo').press('Enter');await page.locator('#status').filter({hasText:'Ultima modifica annullata.'}).waitFor();
    }
    const after=await measure();assert.deepEqual(errors,[]);
    return {kind,sample:index,initial,after_ten_edit_undo:after,browser_version:browser.version()};
  } finally {await browser.close();}
}
(async()=>{
  const rows=[];for(let i=0;i<samples;i++) for(const kind of i%2?['control','pilot']:['pilot','control']) rows.push(await run(kind,i+1));
  const summary={};for(const kind of ['control','pilot']) {summary[kind]={};for(const phase of ['initial','after_ten_edit_undo']) {
    const vals=rows.filter(x=>x.kind===kind && x[phase].available).map(x=>x[phase].bytes).sort((a,b)=>a-b),n=vals.length;
    summary[kind][phase]={available_samples:n,total_samples:samples,median_bytes:!n?null:n%2?vals[(n-1)/2]:(vals[n/2-1]+vals[n/2])/2};
  }}
  let revision='unknown',dirty=null;try{revision=execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8'}).trim();dirty=Boolean(execFileSync('git',['status','--porcelain'],{cwd:root,encoding:'utf8'}).trim());}catch{}
  const report={scope:'Optional browser estimate of the page and associated workers in the current process; Chromium-specific and may omit regions. Worker attribution can be absent or shared and is not total Worker memory. Cross-origin isolation and an eager-measurement flag change the environment. Not OS/process total, peak, leak proof, accessibility or a migration recommendation. Runs are separate from latency measurement and use fresh browser processes.',
    conditions:{revision,dirty,samples_per_frontend:samples,browser_channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium',browser_version:rows[0]?.browser_version,
      host_platform:os.platform(),host_arch:os.arch(),node_version:process.version,viewport:{width:1100,height:844},device_scale_factor:1,locale:'it-IT',
      browser_flag:'ForceEagerMeasureMemory',script_sha256:scriptHash,
      worker_sha256:digest(path.join(root,'src/bikecraft/studio_assets/core-worker.js')),
      bridge_sha256:digest(path.join(root,'pilot/leptos/assets/pilot-bridge.js')),
      control_sha256:digest(path.join(root,'pilot/leptos/assets/control.js')),
      style_sha256:digest(path.join(root,'pilot/leptos/assets/pilot-style.css')),
      core_wasm_sha256:digest(path.join(root,'src/bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm')),
      pilot_wasm_sha256:digest(path.join(root,'build/leptos-pilot/bikecraft_leptos_pilot_bg.wasm'))},rows,summary};
  const out=path.join(root,'build/leptos-pilot/equivalent-memory.json');fs.mkdirSync(path.dirname(out),{recursive:true});fs.writeFileSync(out,JSON.stringify(report,null,2)+'\n');console.log(`Memory estimates: ${out}`);
})().catch(e=>{console.error(e);process.exitCode=1;});
