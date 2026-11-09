#!/usr/bin/env node
// Studio and the isolated pilot share only the saved large-text choice.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_PILOT_URL||'http://127.0.0.1:8776';
const key='bikecraft:preferences:v1';
(async()=>{
  const zoom=process.argv.includes('--zoom');
  const profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-large-text-')):null;
  const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  const context=zoom?await chromium.launchPersistentContext(profile,{channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):await browser.newContext({viewport:{width:390,height:844}});
  try {
    const studio=zoom?context.pages()[0]:await context.newPage();
    if(zoom) {await studio.goto('chrome://settings/');await studio.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await studio.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
    await studio.goto(base+'/');await studio.locator('#save:enabled').waitFor();
    await studio.evaluate(key=>localStorage.setItem(key,JSON.stringify({preferences_version:1,ui_language:'en',large_text:true})),key);
    await studio.reload();await studio.waitForFunction(()=>document.documentElement.lang==='en' && document.documentElement.dataset.largeText==='true');
    const pilot=await context.newPage();await pilot.goto(base+'/pilot-seat-sleeve');
    await pilot.locator('#status').filter({hasText:'Disegno pronto.'}).waitFor();
    assert.equal(await pilot.locator('html').getAttribute('lang'),'it');
    assert.equal(await pilot.locator('html').getAttribute('data-large-text'),'true');
    const large=await pilot.locator('html').evaluate(el=>parseFloat(getComputedStyle(el).fontSize));
    await pilot.locator('#seat-sleeve-entry summary').press('Enter');
    await pilot.locator('#seat-sleeve-edit').press('Enter');
    const dialog=pilot.getByRole('dialog',{name:'Manicotto superiore del piantone'});
    await dialog.waitFor();await pilot.waitForFunction(()=>document.activeElement?.name==='length_mm');
    assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
    assert.equal(await pilot.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    if(zoom) assert.deepEqual(await pilot.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    await pilot.keyboard.press('Escape');
    await studio.evaluate(key=>localStorage.setItem(key,JSON.stringify({preferences_version:1,large_text:false})),key);
    await pilot.waitForFunction(()=>document.documentElement.dataset.largeText==='false');
    const normal=await pilot.locator('html').evaluate(el=>parseFloat(getComputedStyle(el).fontSize));
    assert.ok(large>normal,`large font ${large} must exceed normal ${normal}`);
    await studio.evaluate(key=>localStorage.setItem(key,JSON.stringify({preferences_version:1,large_text:true})),key);
    await pilot.waitForFunction(()=>document.documentElement.dataset.largeText==='true');
    await studio.evaluate(key=>localStorage.setItem(key,'{malformed'),key);
    await pilot.waitForFunction(()=>document.documentElement.dataset.largeText==='false');
    await studio.evaluate(key=>localStorage.setItem(key,JSON.stringify({preferences_version:2,large_text:true})),key);
    await pilot.waitForTimeout(100);
    assert.equal(await pilot.locator('html').getAttribute('data-large-text'),'false');
    console.log(`Large-text preference passed: ${normal}px -> ${large}px, ${zoom?'Chrome 200%':'390px'}, Italian pilot, keyboard and reflow.`);
  } finally {await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(error=>{console.error(error);process.exitCode=1;});
