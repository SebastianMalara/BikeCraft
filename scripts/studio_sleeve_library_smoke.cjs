#!/usr/bin/env node
/* Sleeve presets keep placement and require an existing sleeve. */
const assert=require('node:assert/strict');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773';
const python=process.env.BIKECRAFT_PYTHON||'python3';
const configured=JSON.parse(execFileSync(python,['-c',"import json; from bikecraft import native_runtime as n; d=n.run('project.new',{'preset':'road'})['document']; print(json.dumps(n.run('project.geometry',{'document':d,'changes':{'seat_sleeve_lower':{'length_mm':60,'wall_mm':1.5,'setback_mm':250,'radial_gap_mm':.2}}})['document']))"],{encoding:'utf8'}));
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});try{
 const page=await browser.newPage({viewport:{width:390,height:844}});
 await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__sPreview=e.detail;window.__sCount=(window.__sCount||0)+1;}));
 await page.goto(base);await page.waitForFunction(()=>window.__sPreview&&!document.querySelector('#save').disabled);
 async function open(){const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');await page.locator('#open-component-library').press('Enter');const dialog=page.locator('#component-library');await dialog.locator('#library-fields:enabled').waitFor();await dialog.locator('#library-family').selectOption('seat_sleeve');assert.equal(await dialog.locator('#library-slot option[value="seat_sleeve"]').textContent(),'Manicotto superiore');await dialog.locator('#library-slot').selectOption('seat_sleeve_lower');await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-seat-sleeve',1]));return dialog;}
 const invalid=await page.evaluate(()=>window.__sPreview.document);let dialog=await open();await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');await dialog.locator('#library-error').filter({hasText:'Configura il manicotto selezionato'}).waitFor();assert.deepEqual(await page.evaluate(()=>window.__sPreview.document),invalid);assert.equal(await dialog.getByRole('button',{name:'Applica al progetto'}).isVisible(),false);await dialog.locator('#close-component-library').press('Enter');
 let n=await page.evaluate(()=>window.__sCount);await page.locator('#file').setInputFiles({name:'sleeve.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(configured))});await page.waitForFunction(n=>window.__sCount>n,n);await page.locator('#save:enabled').waitFor();const before=await page.evaluate(()=>window.__sPreview.document);dialog=await open();
 const registry=JSON.parse(fs.readFileSync(path.join(__dirname,'../src/bikecraft/data/component_library.json')));
 const tooLong=structuredClone(registry.presets.find(p=>p.id==='generic-seat-sleeve'));
 tooLong.id='test-long-sleeve';tooLong.name='Manicotto lungo';tooLong.parameters.length_mm=300;
 await dialog.locator('#library-file-details summary').press('Enter');
 await dialog.locator('#library-file').setInputFiles({name:'sleeve-presets.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({library_version:1,presets:[tooLong]}))});
 await dialog.locator('#library-preset').selectOption(JSON.stringify([tooLong.id,1]));
 await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
 await dialog.locator('#library-error').filter({hasText:'Riduci lunghezza o distanza'}).waitFor();
 assert.deepEqual(await page.evaluate(()=>window.__sPreview.document),before);
 await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-seat-sleeve',1]));
 await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');const apply=dialog.getByRole('button',{name:'Applica al progetto'});await apply.waitFor();await dialog.getByText(/Manicotto generico/).waitFor();assert.deepEqual(await page.evaluate(()=>window.__sPreview.document),before);assert.ok(await dialog.evaluate(e=>e.scrollWidth<=e.clientWidth));n=await page.evaluate(()=>window.__sCount);await apply.press('Enter');await page.waitForFunction(n=>window.__sCount>n,n);const after=await page.evaluate(()=>window.__sPreview.document);assert.deepEqual(after.frame.geometry.seat_sleeve_lower,{length_mm:50,wall_mm:1,setback_mm:250,radial_gap_mm:.2});assert.equal(after.component_presets.seat_sleeve_lower.id,'generic-seat-sleeve');console.log('Seat sleeve preset browser witness passed.');
 }finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1});
