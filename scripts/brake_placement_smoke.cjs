#!/usr/bin/env node
/* Issue 121: real-browser WASM, native and reference comparisons and Studio placement UX.
 * First generate build/issue121/after with brake_placement_proof.py and build WASM.
 * Start Studio on BIKECRAFT_STUDIO_URL. No network services other than loopback.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8827';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const proof = path.resolve('build/issue121');
const out = path.resolve(process.env.BIKECRAFT_UX_ARTIFACTS || proof);
fs.mkdirSync(out, {recursive:true});
const resources = {tubes:JSON.parse(fs.readFileSync('src/bikecraft/data/catalog.json')).tubes};
const source = `import json,sys
from pathlib import Path
from bikecraft import native_runtime as n, reference_engine as r
rows=[]
def append(label,d,draw):
 payload={'document':d}
 expected=n.run('assembly.solve',payload)['brakes']
 ref=r.execute({'contract_version':1,'operation':'assembly.solve','payload':payload})
 assert ref['ok'],ref
 views=[]
 if draw:
  for view in ('side','top'):
   views.append({'view':view,'svg':n.preview(d,view)['svg'],'sheet':n.drawing_sheet(d,view)['svg']})
 rows.append({'label':label,'document':d,'native':expected,'python':ref['result']['brakes'],'views':views})
for p in sorted(Path('build/issue121/after').glob('*.json')):
 if p.name=='placements.json': continue
 append(p.stem,json.loads(p.read_text()),p.stem.endswith('-160'))
for compression in (0,60,120):
 d=n.run('project.new',{'preset':'rigid_mtb'})['document']
 d=n.run('assembly.front_end',{'document':d,'changes':{'suspension':{'travel_mm':120,'compression_mm':compression}}})['document']
 d=n.run('assembly.brakes',{'document':d,'changes':{'front':{'mount_family':'post_mount'}}})['document']
 append('suspension-'+str(compression),d,True)
d=n.run('project.new',{'preset':'gravel'})['document']
d=n.run('project.rear_triangle',{'document':d})['document']
config=d['geometry']['rear_triangle']
config['stays']['chain_left']['bends']=[{'fraction':.84,'offset_y_mm':0,'offset_z_mm':30,'radius_mm':80}]
d=n.run('project.geometry',{'document':d,'changes':{'rear_triangle':config}})['document']
d=n.run('assembly.brakes',{'document':d,'changes':{'rear':{}}})['document']
append('curved-stay',d,True)
print(json.dumps(rows))`;
function compare(a,b,label='root') {
 if(typeof b==='number') {assert.equal(typeof a,'number',label);assert.ok(Math.abs(a-b)<1e-6,`${label}: ${a} != ${b}`);}
 else if(Array.isArray(b)) {assert.equal(a.length,b.length,label);b.forEach((v,i)=>compare(a[i],v,`${label}.${i}`));}
 else if(b && typeof b==='object') {assert.deepEqual(Object.keys(a).sort(),Object.keys(b).sort(),label);for(const k of Object.keys(b))compare(a[k],b[k],`${label}.${k}`);}
 else assert.equal(a,b,label);
}
async function parity(browser) {
 const cases=JSON.parse(execFileSync(python,['-c',source],{encoding:'utf8',maxBuffer:128*1024*1024}));
 for(const c of cases)compare(c.native,c.python,c.label+' native/Python');
 const page=await browser.newPage();
 await page.route('**/studio.js',route=>route.abort());
 await page.goto(base,{waitUntil:'domcontentloaded'});
 const results=await page.evaluate(async({cases,resources})=>{
  const studio=document.querySelector('script[src$="/studio.js"]');
  const {default:init, Engine}=await import(new URL('wasm/bikecraft_wasm.js',studio.src));
  await init();
  const engine=new Engine(JSON.stringify(resources));
  const check=r=>{const v=JSON.parse(r);if(!v.ok)throw Error(JSON.stringify(v.errors));return v.result;};
  const parts=svg=>{const xml=new DOMParser().parseFromString(svg,'image/svg+xml');return [...xml.querySelectorAll('[data-brake-part]')].map(g=>g.outerHTML);};
  let views=0;
  const responses=cases.map(c=>{
   const brakes=check(engine.execute(JSON.stringify({contract_version:1,operation:'assembly.solve',payload:{document:c.document}}))).brakes;
   for(const v of c.views){
    const preview=check(engine.preview(JSON.stringify(c.document),v.view));
    const sheet=check(engine.sheet(JSON.stringify({document:c.document,view:v.view,settings:{}})));
    if(JSON.stringify(parts(preview.svg))!==JSON.stringify(parts(v.svg)))throw Error(c.label+' '+v.view+' preview differs');
    if(JSON.stringify(parts(sheet.svg))!==JSON.stringify(parts(v.sheet)))throw Error(c.label+' '+v.view+' sheet differs');
    views++;
   }
   return brakes;
  });return {responses,views};
 },{cases,resources});
 results.responses.forEach((v,i)=>compare(v,cases[i].native,cases[i].label+' WASM/native'));
 await page.close();
 return {cases:cases.length,preview_and_sheet_pairs:results.views};
}
async function ux(page,label) {
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__p=e.detail;window.__seq=(window.__seq||0)+1;}));
 await page.goto(base);await page.waitForFunction(()=>window.__p && !document.querySelector('#save').disabled);
 async function edit(action) {const n=await page.evaluate(()=>window.__seq);await action();await page.waitForFunction(n=>window.__seq>n,n);await page.locator('#save:enabled').waitFor();return page.evaluate(()=>window.__p);}
 const bytes=fs.readFileSync(path.join(proof,'after/gravel-flat_mount-160.json'));
 await edit(()=>page.locator('#file').setInputFiles({name:'brakes.json',mimeType:'application/json',buffer:bytes}));
 await page.locator('#panel-brakes > summary').press('Enter');
 if (!await page.locator('#brake-front').evaluate(el=>el.open)) await page.locator('#brake-front > summary').press('Enter');
 await page.locator('#brake-front').getByText('Quote disco e attacco',{exact:true}).press('Enter');
 const auto=page.locator('#brake-front-automatic');const angle=page.locator('#brake-front-caliper_angle_deg');
 assert.equal(await auto.isChecked(),true);assert.equal(await angle.isDisabled(),true);
 const original=await page.evaluate(()=>window.__p.brakes.sides.front.caliper_angle_deg);
 assert.ok(Math.abs(Number(await angle.inputValue())-original)<1e-8);
 let p=await edit(()=>auto.press('Space'));assert.equal(p.document.brakes.front.caliper_angle_deg,original);
 p=await edit(()=>angle.fill('150'));assert.equal(p.brakes.sides.front.placement,'manual');
 await page.locator('#brake-front > summary').press('Enter');await page.locator('#brake-front > summary').press('Enter');
 assert.equal(await angle.inputValue(),'150');
 await angle.fill('181');await page.locator('#brake-front-caliper_angle_deg[aria-invalid="true"]').waitFor();
 await page.locator('#restore-geometry').press('Enter');await page.locator('#save:enabled').waitFor();assert.equal(await angle.inputValue(),'150');
 p=await edit(()=>auto.press('Space'));assert.equal(p.document.brakes.front.caliper_angle_deg,null);
 p=await edit(()=>page.locator('#undo-edit').press('Enter'));assert.equal(p.document.brakes.front.caliper_angle_deg,150);
 p=await edit(()=>page.locator('#redo-edit').press('Enter'));assert.equal(p.document.brakes.front.caliper_angle_deg,null);
 const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
 const saved=fs.readFileSync(await download.path());assert.equal(JSON.parse(saved).brakes.front.caliper_angle_deg,null);
 p=await edit(()=>page.locator('#file').setInputFiles({name:'saved.json',mimeType:'application/json',buffer:saved}));
 assert.equal(p.brakes.sides.front.placement,'automatic');
 assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.locator('#panel-brakes').screenshot({path:path.join(out,`studio-${label}.png`)});
 assert.deepEqual(errors,[]);
}
(async()=>{
 const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chrome'});
 try {
  const result=await parity(browser);
  console.log('Brake geometry parity passed: '+JSON.stringify(result));
  const viewports=[[1366,768],[844,390],[390,844],[720,844]];
  for(const [width,height] of viewports){
   const deviceScaleFactor=Math.ceil(Math.max(1650/width,962/height));
   const page=await browser.newPage({locale:'it-IT',viewport:{width,height},deviceScaleFactor});
   await ux(page,String(width));
   await page.close();
  }
  let zoom;
  if(process.env.BIKECRAFT_BRAKE_ZOOM==='1'){
   const profile=fs.mkdtempSync(path.join(os.tmpdir(),'brake-zoom-'));
   const context=await chromium.launchPersistentContext(profile,{channel:'chrome',headless:true,viewport:null,args:['--window-size=1440,1000']});
   try{const page=context.pages()[0];await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));await ux(page,'zoom200');zoom=await page.evaluate(()=>({width:innerWidth,dpr:devicePixelRatio}));assert.equal(zoom.width,720);assert.equal(zoom.dpr,2);}
   finally{await context.close();fs.rmSync(profile,{recursive:true,force:true});}
  }
  fs.writeFileSync(path.join(out,'browser-results.json'),JSON.stringify({...result,ux_widths:viewports.map(([width])=>width),zoom200:zoom},null,2));
  console.log(JSON.stringify(result)+'; Studio keyboard, errors, undo/redo and save/reopen passed at '+viewports.map(size=>size.join('×')).join(', ')+'.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
