#!/usr/bin/env node
/* Two independent Studio windows and their read-only live drawing windows. */
const assert=require('node:assert/strict');const fs=require('node:fs');const path=require('node:path');const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8773';
const fixture=name=>JSON.parse(fs.readFileSync(path.join(__dirname,'../tests/fixtures/core_contract/v1',name)));
(async()=>{const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});try{
 const context=await browser.newContext({viewport:{width:process.env.BIKECRAFT_DETACHED_MOBILE==='1'?390:1100,height:850}});const first=await context.newPage(),second=await context.newPage();
 for(const page of [first,second]){await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__viewPreview=e.detail;window.__viewCount=(window.__viewCount||0)+1;}));await page.goto(base);await page.waitForFunction(()=>window.__viewPreview&&!document.querySelector('#save').disabled);}
 async function load(page,document){const n=await page.evaluate(()=>window.__viewCount);await page.locator('#file').setInputFiles({name:'project.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document))});await page.waitForFunction(n=>window.__viewCount>n,n);}
 await load(first,fixture('road.json'));await load(second,fixture('gravel.json'));
 async function open(page){const [child]=await Promise.all([page.waitForEvent('popup'),page.locator('#open-detached-drawing').press('Enter')]);await child.locator('#drawing svg').waitFor();assert.equal(await child.evaluate(()=>window.opener),null);await child.keyboard.press('Tab');assert.equal(await child.evaluate(()=>document.activeElement.id),'detached-close');return child;}
 const a=await open(first),b=await open(second);
 assert.equal(await a.locator('#detached-heading').textContent(),'Vista disegno separata');
 assert.equal(await a.locator('#drawing [data-drag]').count(),0);
 assert.ok(await a.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));assert.ok(await first.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 const beforeA=await a.locator('#drawing svg').getAttribute('viewBox');const beforeB=await b.locator('#drawing svg').evaluate(e=>e.outerHTML);
 await first.locator('#drawing-view-tools > summary').press('Enter');await first.locator('#drawing-zoom-in').press('Enter');
 await a.waitForFunction(previous=>document.querySelector('#drawing svg')?.getAttribute('viewBox')!==previous,beforeA);
 assert.equal(await a.locator('#drawing svg').getAttribute('viewBox'),await first.locator('#drawing svg').getAttribute('viewBox'));
 assert.equal(await b.locator('#drawing svg').evaluate(e=>e.outerHTML),beforeB);
 await first.locator('[data-view="top"]').press('Enter');await first.waitForFunction(()=>document.querySelector('#drawing').dataset.projection==='top');
 await a.waitForFunction(()=>document.querySelector('#drawing').dataset.projection==='top');
 assert.equal(await b.locator('#drawing svg').evaluate(e=>e.outerHTML),beforeB);
 await first.locator('[data-view="side"]').press('Enter');await a.waitForFunction(()=>document.querySelector('#drawing').dataset.projection==='side');
 const x=fixture('road.json');x.geometry.head_angle=71;const old=await a.locator('#drawing svg').evaluate(e=>e.outerHTML);await load(first,x);await a.waitForFunction(old=>document.querySelector('#drawing svg')?.outerHTML!==old,old);
 assert.equal(await b.locator('#drawing svg').evaluate(e=>e.outerHTML),beforeB);
 await a.locator('#detached-close').focus();await Promise.all([a.waitForEvent('close'),a.keyboard.press('Enter').catch(()=>{})]);await first.locator('#detached-status').filter({hasText:'Vista separata chiusa'}).waitFor();
 const navigated=await open(first);await navigated.goto('data:text/html,<title>Other</title><p>other page</p>');await first.locator('#detached-status').filter({hasText:'Vista separata chiusa'}).waitFor();await first.locator('[data-view="top"]').press('Enter');await first.waitForFunction(()=>document.querySelector('#drawing').dataset.projection==='top');assert.equal(await navigated.locator('svg').count(),0);await navigated.close();
 assert.notEqual(beforeA,null);await first.evaluate(()=>{window.__openSaved=window.open;window.open=()=>null;});await first.locator('#open-detached-drawing').press('Enter');await first.locator('#detached-status').filter({hasText:'Consenti le finestre'}).waitFor();await first.evaluate(()=>{window.open=()=>{throw new Error('denied')};});await first.locator('#open-detached-drawing').press('Enter');await first.locator('#detached-status').filter({hasText:'Consenti le finestre'}).waitFor();await first.evaluate(()=>window.open=window.__openSaved);
 const attached=await open(first);await Promise.all([attached.waitForEvent('close'),first.close()]);assert.equal(b.isClosed(),false);await b.locator('#detached-close').focus();await Promise.all([b.waitForEvent('close'),b.keyboard.press('Enter').catch(()=>{})]);await second.close();await context.close();console.log('Detached drawing isolation and live updates passed.');
 }finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1});
