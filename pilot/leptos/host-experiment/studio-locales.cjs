#!/usr/bin/env node
const assert=require('node:assert/strict'),fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
const titles={it:'Manicotto superiore del piantone',en:'Upper seat tube sleeve'};
const locales=['it','en','de','es','fr','pt'];
(async()=>{
 const zoom=process.argv.includes('--zoom'),profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-locale-')):null;
 const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
 try{for(const lang of zoom?['en']:locales){
  const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width:390,height:844}});
  const page=zoom?context.pages()[0]:await context.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
  if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
  await page.addInitScript(lang=>{
    localStorage.setItem('bikecraft:preferences:v1',JSON.stringify({preferences_version:1,ui_language:lang,large_text:true}));
    document.addEventListener('bikecraft:preview',({detail})=>window.__preview=detail);
    const Native=window.Worker;window.__fail=false;
    window.Worker=class extends Native {
      postMessage(data,...rest){if(data.payload?.operation==='project.geometry')this.target=data.id;super.postMessage(data,...rest);}
      addEventListener(type,listener,opts){if(type!=='message')return super.addEventListener(type,listener,opts);
        return super.addEventListener(type,e=>{if(e.data.id===this.target && e.data.type==='success' && window.__fail){window.__fail=false;listener.call(this,{data:{...e.data,type:'unavailable',message:'test failure'}});}else listener.call(this,e);},opts);}
    };
  },lang);
  await page.goto(base+'/?leptos_sleeve=1');await page.locator('#save:enabled').waitFor();await page.waitForFunction(()=>document.documentElement.dataset.leptosSleeve==='ready');
  assert.equal(await page.locator('html').getAttribute('data-large-text'),'true');if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
  await page.locator('#panel-tubes > summary').press('Enter');await page.locator('#tube-member').selectOption('seat_tube');await page.locator('#seat-sleeve-entry > summary').press('Enter');
  const entry=page.locator('#seat-sleeve-edit');await entry.press('Enter');const dialog=page.locator('dialog.leptos-sleeve-dialog');await dialog.waitFor();
  const labels=await page.evaluate(async()=>{const {text}=await import('/i18n.js');return Object.fromEntries(['sleeve.titleUpper','sleeve.helpUpper','sleeve.length','sleeve.wall','sleeve.position','sleeve.datumUpper','sleeve.gap','sleeve.apply','sleeve.remove','sleeve.pilot','common.cancel','sleeve.upperFit'].map(k=>[k,text(k)]));});
  if(lang==='it'||lang==='en')assert.equal(labels['sleeve.titleUpper'],titles[lang]);
  assert.equal(await dialog.getAttribute('aria-labelledby'),'host-sleeve-title');assert.equal(await dialog.getAttribute('aria-describedby'),'host-sleeve-help');
  for(const key of Object.keys(labels).filter(k=>k!=='sleeve.upperFit' && k!=='sleeve.remove'))assert.equal(await dialog.locator(`[data-l10n="${key}"]`).count(),1,key);
  assert.equal(await dialog.getByRole('heading',{name:labels['sleeve.titleUpper']}).count(),1);
  assert.equal(await dialog.locator('#host-sleeve-help').innerText(),labels['sleeve.helpUpper']);
  await page.waitForFunction(()=>document.activeElement?.name==='length_mm');
  assert.equal(await dialog.getByRole('button',{name:labels['sleeve.apply']}).getAttribute('class'),'primary');
  assert.equal(await dialog.getByRole('button',{name:labels['sleeve.apply']}).evaluate(e=>e.closest('.actions')!==null),true);
  if(lang==='en' && !zoom){const out=process.env.BIKECRAFT_UX_ARTIFACTS || path.resolve(__dirname,'../../../build/leptos-pilot');fs.mkdirSync(out,{recursive:true});await page.screenshot({path:path.join(out,'studio-sleeve-en-390.png')});}
  assert.equal(await dialog.evaluate(e=>e.scrollWidth<=e.clientWidth+1),true);assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await dialog.locator('[name=length_mm]').fill('300');await dialog.getByText(labels['sleeve.position'],{exact:true}).press('Enter');await dialog.locator('[name=setback_mm]').fill('300');
  await dialog.getByRole('button',{name:labels['sleeve.apply']}).press('Enter');await dialog.getByRole('alert').filter({hasText:labels['sleeve.upperFit']}).waitFor();
  await page.waitForFunction(()=>document.activeElement?.id==='host-sleeve-error');assert.equal(await dialog.locator('[name=length_mm]').inputValue(),'300');
  await dialog.locator('[name=length_mm]').fill('65');await dialog.locator('[name=setback_mm]').fill('8');await dialog.getByRole('button',{name:labels['sleeve.apply']}).press('Enter');
  await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>window.__preview.document.geometry.seat_sleeve?.length_mm===65);await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit');
  await entry.press('Enter');await dialog.waitFor();assert.equal(await dialog.getByRole('button',{name:labels['sleeve.remove']}).count(),1);
  await dialog.getByRole('button',{name:labels['common.cancel']}).press('Enter');await dialog.waitFor({state:'hidden'});
  if(lang==='en'){
    await entry.press('Enter');await dialog.waitFor();await dialog.locator('[name=length_mm]').fill('70');await page.evaluate(()=>window.__fail=true);
    await dialog.getByRole('button',{name:labels['sleeve.apply']}).press('Enter');await dialog.waitFor({state:'hidden'});
    await page.locator('#retry-core:visible').waitFor();await page.waitForFunction(()=>document.activeElement?.id==='retry-core');
    await page.locator('#retry-core').press('Enter');await page.locator('#save:enabled').waitFor();
    assert.equal(await page.evaluate(()=>window.__preview.document.geometry.seat_sleeve.length_mm),65);
    await entry.press('Enter');await dialog.waitFor();assert.equal(await dialog.getByRole('heading',{name:'Upper seat tube sleeve'}).count(),1);
    await dialog.getByRole('button',{name:'Cancel'}).press('Enter');await dialog.waitFor({state:'hidden'});
  }
  const lowerLabels=await page.evaluate(async()=>{const {text}=await import('/i18n.js');return Object.fromEntries(['sleeve.titleLower','sleeve.helpLower','sleeve.datumLower','sleeve.lowerFit'].map(k=>[k,text(k)]));});
  const lowerEntry=page.locator('#seat-sleeve-edit-lower');await lowerEntry.press('Enter');await dialog.waitFor();
  // The pilot focuses length_mm from requestAnimationFrame after showModal().
  // Wait for that move as for the upper dialog; otherwise a later focus change
  // can send the following Enter to the field and submit instead of toggling.
  await page.waitForFunction(()=>document.activeElement?.name==='length_mm');
  assert.equal(await dialog.evaluate(e=>e.open),true);
  assert.equal(await dialog.locator('[name=setback_mm]').count(),1);
  assert.equal(await dialog.getByRole('heading',{name:lowerLabels['sleeve.titleLower']}).count(),1);
  assert.equal(await dialog.locator('#host-sleeve-help').innerText(),lowerLabels['sleeve.helpLower']);
  await dialog.getByText(labels['sleeve.position'],{exact:true}).press('Enter');
  assert.equal(await dialog.evaluate(e=>e.open),true);
  assert.equal(await dialog.locator('[name=setback_mm]').count(),1);
  assert.equal(await dialog.locator('[name=setback_mm]').evaluate(e=>e.labels[0].innerText),lowerLabels['sleeve.datumLower']);
  await dialog.locator('[name=length_mm]').fill('300');await dialog.locator('[name=setback_mm]').fill('300');
  await dialog.getByRole('button',{name:labels['sleeve.apply']}).press('Enter');await dialog.getByRole('alert').filter({hasText:lowerLabels['sleeve.lowerFit']}).waitFor();
  await dialog.getByRole('button',{name:labels['common.cancel']}).press('Enter');await dialog.waitFor({state:'hidden'});await page.waitForFunction(()=>document.activeElement?.id==='seat-sleeve-edit-lower');
  await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='true');assert.equal(await entry.isDisabled(),true);assert.equal(await lowerEntry.isDisabled(),true);
  if(lang==='it' && !zoom) {
    await page.locator('#lock-frame').press('Enter');await page.waitForFunction(()=>document.querySelector('#lock-frame').getAttribute('aria-pressed')==='false');
    await page.locator('#open-preferences').press('Enter');await page.locator('#preferences-ui-language').selectOption('en');await page.locator('#preferences-save').press('Enter');
    await page.waitForFunction(()=>document.documentElement.lang==='en');await entry.press('Enter');await dialog.waitFor();
    assert.equal(await dialog.getByRole('heading',{name:'Upper seat tube sleeve'}).count(),1);
    assert.equal(await dialog.getByRole('button',{name:'Apply sleeve'}).count(),1);
    await dialog.getByRole('button',{name:'Cancel'}).press('Enter');await dialog.waitFor({state:'hidden'});
    await page.locator('#seat-sleeve-edit-lower').press('Enter');const lower=page.locator('dialog.leptos-sleeve-dialog');await lower.waitFor();
    assert.equal(await lower.getByRole('heading',{name:'Lower seat tube sleeve'}).count(),1);
  }
  assert.deepEqual(errors,[]);await context.close();console.log(`Localized Leptos sleeve ${lang}: ${zoom?'200%':'390px'} passed.`);
 }}finally{if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
