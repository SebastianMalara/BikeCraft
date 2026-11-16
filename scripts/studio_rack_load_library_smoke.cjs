#!/usr/bin/env node
/* Rack load keeps offsets and rejects unsupported overhang. */
const assert=require('node:assert/strict');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');const os=require('node:os');const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773';
const python=process.env.BIKECRAFT_PYTHON||'python3';
function project(){
 const code="import json; from bikecraft import native_runtime as n; "+
 "d=n.run('project.new',{'preset':'road'})['document']; "+
 "d=n.run('assembly.rack',{'document':d,'changes':{}})['document']; "+
 "print(json.dumps(n.run('assembly.cargo',{'document':d,'changes':{'rack_load':{'length_mm':200,'width_mm':80,'height_mm':140,'offset_mm':20,'lateral_mm':10}}})['document']))";
 return JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
}
async function load(page,doc){
 const n=await page.evaluate(()=>window.__count);
 await page.locator('#file').setInputFiles({name:'bike.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(doc))});
 await page.waitForFunction(old=>window.__count>old,n);await page.locator('#save:enabled').waitFor();
 return page.evaluate(()=>window.__preview.document);
}
async function open(page){
 const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
 await page.locator('#open-component-library').press('Enter');const dialog=page.locator('#component-library');
 await dialog.locator('#library-fields:enabled').waitFor();await dialog.locator('#library-family').selectOption('rack_load');
 await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-rack-load',1]));return dialog;
}
async function exercise(page){
 await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__preview=e.detail;window.__count=(window.__count||0)+1;}));
 await page.goto(base);await page.waitForFunction(()=>window.__preview&&!document.querySelector('#save').disabled);
 let before=await page.evaluate(()=>window.__preview.document);let dialog=await open(page);
 await dialog.locator('#library-preview').press('Enter');await dialog.locator('#library-error:visible').filter({hasText:'portapacchi'}).waitFor();
 assert.deepEqual(await page.evaluate(()=>window.__preview.document),before);await dialog.locator('#close-component-library').press('Enter');
 before=await load(page,project());dialog=await open(page);
 const registry=JSON.parse(fs.readFileSync(path.join(__dirname,'../src/bikecraft/data/component_library.json')));
 const oversized=structuredClone(registry.presets.find(p=>p.id==='generic-rack-load'));oversized.id='oversized-load';oversized.name='Carico lungo';oversized.parameters.length_mm=400;
 await dialog.locator('#library-file-details summary').press('Enter');
 await dialog.locator('#library-file').setInputFiles({name:'load.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({library_version:1,presets:[oversized]}))});
 await dialog.locator('#library-preset').selectOption(JSON.stringify(['oversized-load',1]));
 await dialog.locator('#library-preview').press('Enter');await dialog.locator('#library-error:visible').filter({hasText:'entro il piano'}).waitFor();
 assert.deepEqual(await page.evaluate(()=>window.__preview.document),before);
 await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-rack-load',1]));
 await dialog.locator('#library-preview').press('Enter');await dialog.locator('#library-confirm:visible').waitFor();
 assert.match(await dialog.locator('#library-review').textContent(),/fissaggio, portata e compatibilità/);
 assert.ok(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth));
 const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS||os.tmpdir();fs.mkdirSync(artifacts,{recursive:true});
 await dialog.screenshot({path:path.join(artifacts,`rack-load-${await page.evaluate(()=>innerWidth)}.png`),animations:'disabled'});
 const n=await page.evaluate(()=>window.__count);await dialog.locator('#library-confirm').press('Enter');await page.waitForFunction(old=>window.__count>old,n);
 const after=await page.evaluate(()=>window.__preview.document);
 assert.deepEqual(after.rack,before.rack);assert.equal(after.cargo.rack_load.offset_mm,20);assert.equal(after.cargo.rack_load.lateral_mm,10);
 assert.equal(after.cargo.rack_load.length_mm,240);assert.equal(after.cargo.rack_load.width_mm,100);
 await page.locator('#save:enabled').waitFor();const [file]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
 assert.deepEqual(await load(page,JSON.parse(fs.readFileSync(await file.path(),'utf8'))),after);
}
(async()=>{const zoom=process.env.BIKECRAFT_RACK_LOAD_ZOOM==='1',profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-rack-load-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 const context=zoom?await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):null;
 try{if(zoom){const page=context.pages()[0];await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));await exercise(page);assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);}
 else for(const width of [1100,390]){const page=await browser.newPage({locale: 'it-IT', viewport:{width,height:844}});await exercise(page);await page.close();}
 console.log('Rack load preset browser witness passed.');}finally{if(context)await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
