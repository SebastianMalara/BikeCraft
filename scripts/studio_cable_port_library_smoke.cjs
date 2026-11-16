#!/usr/bin/env node
/* Cable port presets preserve installation and reject incompatible cable paths. */
const assert=require('node:assert/strict');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');const os=require('node:os');const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python=process.env.BIKECRAFT_PYTHON || 'python3';
function project(){
 const code="import json; from bikecraft import native_runtime as n; "+
 "d=n.run('project.new',{'preset':'road'})['document']; "+
 "print(json.dumps(n.run('assembly.cables',{'document':d,'changes':"+
 "{'guides':[{'id':'main','width_mm':8,'length_mm':18,'channels':1,'kind':'port','clock_deg':45},"+
 "{'id':'other','tube':'seat_tube','kind':'stop'}],"+
 "'routes':[{'id':'brake','diameter_mm':4,'waypoints':[[0,-100,0],{'guide':'main','channel':1},[400,-100,400]]}]}})['document']))";
 return JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
}
async function exercise(page){
 await page.addInitScript(()=>document.addEventListener('bikecraft:preview',event=>{window.__preview=event.detail;window.__count=(window.__count||0)+1;}));
 await page.goto(base);await page.waitForFunction(()=>window.__preview && !document.querySelector('#save').disabled);
 const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
 await page.locator('#open-component-library').press('Enter');const d=page.locator('#component-library');await d.locator('#library-fields:enabled').waitFor();
 await d.locator('#library-family').selectOption('cable_port');
 assert.equal(await d.locator('#library-slot option').first().textContent(),'Configura prima un passaggio cavo');
 assert.equal(await d.locator('#library-preview').isDisabled(),true);await d.locator('#close-component-library').press('Enter');
 let count=await page.evaluate(()=>window.__count);await page.locator('#file').setInputFiles({name:'port.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(project()))});
 await page.waitForFunction(value=>window.__count>value,count);await page.locator('#save:enabled').waitFor();
 const before=await page.evaluate(()=>window.__preview.document);
 if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
 await page.locator('#open-component-library').press('Enter');await d.locator('#library-fields:enabled').waitFor();
 await d.locator('#library-family').selectOption('cable_port');
 assert.equal(await d.locator('#library-slot option').count(),2); // The stop is not a port target.
 assert.equal(await d.locator('#library-preview').isDisabled(),true);
 await d.locator('#library-slot').selectOption('cable_port:main');
 const registry=JSON.parse(fs.readFileSync(path.join(__dirname,'../src/bikecraft/data/component_library.json')));
 const narrow=structuredClone(registry.presets.find(p=>p.id==='generic-cable-port'));
 narrow.id='narrow-port';narrow.name='Passaggio stretto';narrow.parameters.width_mm=2;
 await d.locator('#library-file-details summary').press('Enter');
 await d.locator('#library-file').setInputFiles({name:'ports.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({library_version:1,presets:[narrow]}))});
 await d.locator('#library-preset').selectOption(JSON.stringify(['narrow-port',1]));
 await d.locator('#library-preview').press('Enter');
 await d.locator('#library-error:visible').filter({hasText:'Il percorso brake è più largo del canale'}).waitFor();
 assert.deepEqual(await page.evaluate(()=>window.__preview.document),before);
 await d.locator('#library-preset').selectOption(JSON.stringify(['generic-cable-port',1]));
 await d.locator('#library-preview').press('Enter');await d.locator('#library-confirm:visible').waitFor();
 assert.match(await d.locator('#library-review').textContent(),/Lunghezza|Length/);
 assert.ok(await d.evaluate(el=>el.scrollWidth<=el.clientWidth));
 const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS || os.tmpdir();fs.mkdirSync(artifacts,{recursive:true});
 await d.screenshot({path:path.join(artifacts,`cable-port-${await page.evaluate(()=>innerWidth)}.png`),animations:'disabled'});
 assert.deepEqual(await page.evaluate(()=>window.__preview.document),before);
 count=await page.evaluate(()=>window.__count);await d.locator('#library-confirm').press('Enter');await page.waitForFunction(value=>window.__count>value,count);
 const after=await page.evaluate(()=>window.__preview.document);
 assert.equal(after.cables.guides[0].length_mm,12);assert.equal(after.cables.guides[0].width_mm,5);
 assert.equal(after.cables.guides[0].channels,1);assert.equal(after.cables.guides[0].clock_deg,45);
 assert.deepEqual(after.cables.guides[1],before.cables.guides[1]);assert.deepEqual(after.cables.routes,before.cables.routes);
 assert.equal(after.component_presets['cable_port:main'].id,'generic-cable-port');
 await page.locator('#save:enabled').waitFor();const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
 const saved=fs.readFileSync(await download.path());count=await page.evaluate(()=>window.__count);
 await page.locator('#file').setInputFiles({name:'saved.json',mimeType:'application/json',buffer:saved});await page.waitForFunction(value=>window.__count>value,count);
 assert.deepEqual(await page.evaluate(()=>window.__preview.document),after);
}
async function main(){
 const zoom=process.env.BIKECRAFT_PORT_ZOOM==='1';const profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-port-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 const context=zoom?await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):null;
 try{if(zoom){const p=context.pages()[0];await p.goto('chrome://settings/');await p.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await p.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));await exercise(p);assert.deepEqual(await p.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);}
 else for(const width of [1100,390]){const p=await browser.newPage({locale: 'it-IT', viewport:{width,height:844}});await exercise(p);await p.close();}
 console.log('Cable port preset browser witness passed.');}
 finally{if(context)await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
