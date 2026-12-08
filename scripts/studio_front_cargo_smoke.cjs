#!/usr/bin/env node
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const out = process.env.BIKECRAFT_UX_ARTIFACTS || 'build/front-cargo-smoke';

async function exercise(browser, family, [width,height,deviceScaleFactor], viaWizard) {
  const page = await browser.newPage({viewport:{width,height},deviceScaleFactor,bypassCSP:true,locale:'it-IT'});
  const dir=path.join(out,String(width),family);
  await fs.mkdir(dir,{recursive:true});
  let sequence=0;
  const capture=async label=>page.screenshot({path:path.join(dir,String(++sequence).padStart(2,'0')+'-'+label+'.png')});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('dialog',d=>d.accept());
  page.setDefaultTimeout(90000);
  await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.qaDoc=e.detail.document;}));
  try {
    await page.goto(url);
    await page.locator('#save:enabled').waitFor();
    await capture('inizio');
    let prefix, form;
    if(viaWizard) {
      await page.locator('#open-bike-wizard').press('Enter');
      await page.locator('#bike-wizard-use').waitFor();
      await capture('wizard');
      await page.locator(`input[name="bike-use"][value="${family}"]`).press('Space');
      prefix='bike-wizard-cargo';form=page.locator('#'+prefix);
    } else {
      await page.locator('#panel-topology > summary').press('Enter');
      await capture('topologia');
      if (!await page.locator('#frame-topology-advanced').evaluate(e=>e.open))
        await page.locator('#frame-topology-advanced > summary').press('Enter');
      await capture('famiglie');
      await page.locator(`[data-special-apply="${family}"]`).press('Enter');
      prefix='front-cargo-fields';form=page.locator('#'+prefix);
    }
    const id=key=>'#'+prefix+'-'+key;
    const waitWheel=()=>page.waitForFunction(id=>Number(document.querySelector(id).value)>1000,id('wheelbase_mm'));
    await waitWheel();
    await form.scrollIntoViewIfNeeded();
    await capture('maschera');
    if(process.env.BIKECRAFT_AXE_PATH){
      await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH});
      const violations=await form.evaluate(async el=>(await window.axe.run(el,{
        runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}
      })).violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)})));
      await fs.writeFile(path.join(dir,'accessibilita.json'),JSON.stringify(violations,null,2));
      assert.deepEqual(violations,[]);
    }
    const maskImage=width===1740?(await form.screenshot()).toString('base64'):null;
    const defaults=Number(await page.locator(id('deck_length_mm')).inputValue());
    assert.equal(await form.locator('input:not(:read-only)').count(),4);
    assert.equal(await form.locator('svg .diagram-measure').count(),5);
    await form.locator('select').selectOption('1');
    await waitWheel();
    assert.notEqual(Number(await page.locator(id('deck_length_mm')).inputValue()),defaults);
    await capture('secondo-preset');
    await form.locator('select').selectOption('0');
    await waitWheel();
    await capture('preset-standard');
    const initialWheel=Number(await page.locator(id('wheelbase_mm')).inputValue());
    await form.locator('[data-for="'+prefix+'-deck_length_mm"]').press('Enter');
    assert.ok(await page.locator(id('deck_length_mm')).evaluate(n=>n===document.activeElement));
    await capture('lettera-A');
    await page.locator(id('deck_length_mm')).fill(String(defaults+25));
    await waitWheel();
    assert.ok(Number(await page.locator(id('wheelbase_mm')).inputValue())>initialWheel+15);
    await capture('lunghezza-modificata');
    await page.locator(id('deck_length_mm')).fill(String(defaults));
    await waitWheel();
    await capture('lunghezza-ripristinata');
    if(viaWizard){
      for(const step of ['topology','review']){
        await page.locator('#bike-wizard-next').press('Enter');
        await page.locator('#bike-wizard-'+step).waitFor();await capture(step);
      }
      await page.locator('#bike-wizard-confirm').press('Enter');
      await page.locator('#bike-wizard').waitFor({state:'hidden'});
    } else {
      await page.locator('#front-cargo-apply').press('Enter');
      const confirmation=page.locator('#frame-type-confirm');
      await confirmation.waitFor({state:'visible'});
      await capture('conferma-cambio');
      await confirmation.locator('[value="apply"]').press('Enter');
      await page.locator('#front-cargo-dialog').waitFor({state:'hidden'});
      await capture('applicato');
      await page.locator('#panel-topology > summary').press('Enter');
    }
    await page.waitForFunction(f=>window.qaDoc?.geometry?.front_cargo?.family===f,family);
    const joint=page.locator('#drawing [data-drag="joint:column-top"]');
    await joint.waitFor();
    await page.locator('#drawing').scrollIntoViewIfNeeded();
    await capture('disegno');
    const initial=await page.evaluate(()=>structuredClone(window.qaDoc));
    if(width===1740){
      const image=(await page.locator('#drawing').screenshot()).toString('base64');
      await fs.writeFile(path.join(dir,'confronto.json'),JSON.stringify({family,image,maskImage,wheelbase:initialWheel,doc:initial}));
    }
    const role=initial.geometry.topology.joints.find(j=>j.id==='column-top');
    await joint.press('ArrowRight');
    await page.waitForFunction(x=>Math.abs(window.qaDoc.geometry.topology.joints.find(j=>j.id==='column-top').position_mm[0]-x)>.1,role.position_mm[0]);
    await capture('nodo-spostato');
    const moved=await page.evaluate(()=>structuredClone(window.qaDoc));
    const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    const file=path.join(dir,'telaio.json');await download.saveAs(file);
    await capture('salvato');
    await page.locator('#file').setInputFiles(file);
    await page.locator('#save:enabled').waitFor();
    assert.deepEqual(await page.evaluate(()=>window.qaDoc.geometry),moved.geometry);
    await capture('riaperto');
    assert.deepEqual(errors,[]);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    console.log('PASS',family,width,viaWizard?'wizard':'topologia',initialWheel+' mm');
  } catch(error) {
    await capture('errore');
    console.error(errors,await page.locator('[role="alert"]:visible').allTextContents());
    throw error;
  } finally { await page.close(); }
}

async function checkLanguages(browser) {
  for(const locale of ['it','en','de','es','fr','pt']){
    const page=await browser.newPage({locale,viewport:{width:1740,height:1020}});
    const dir=path.join(out,'lingue',locale);
    await fs.mkdir(dir,{recursive:true});
    const capture=label=>page.screenshot({path:path.join(dir,label+'.png')});
    try {
      await page.goto(url);
      await page.locator('#save:enabled').waitFor();
      assert.equal(await page.locator('html').getAttribute('lang'),locale==='pt'?'pt-PT':locale);
      await capture('01-inizio');
      await page.locator('#panel-topology > summary').press('Enter');
      await capture('02-topologia');
      await page.locator('#frame-topology-advanced > summary').press('Enter');
      await capture('03-famiglie');
      for(const family of ['long_john','wheel_deck']){
        await page.locator(`[data-special-apply="${family}"]`).press('Enter');
        await page.waitForFunction(()=>!!document.querySelector('#front-cargo-fields-wheelbase_mm').value);
        const labels=await page.locator('#front-cargo-dialog .measure-caption').allTextContents();
        assert.equal(labels.length,5);
        assert.ok(labels.every(l=>l.trim() && !l.includes('cargo.')));
        for(const input of await page.locator('#front-cargo-fields input').all()) {
          assert.ok((await input.getAttribute('aria-label')).trim());
        }
        await capture(family+'-maschera');
        await page.keyboard.press('Escape');
        await page.locator('#front-cargo-dialog').waitFor({state:'hidden'});
        await capture(family+'-chiusura');
      }
      console.log('PASS lingua',locale);
    } finally { await page.close(); }
  }
}

(async()=>{
  const browser=await chromium.launch();
  try {
    if(process.argv.includes('--languages')){await checkLanguages(browser);return;}
    for(const size of [[1740,1020,1],[1366,768,1.5],[844,390,3],[390,844,4.25]]){
      if(process.env.BIKECRAFT_CARGO_WIDTH && size[0]!==Number(process.env.BIKECRAFT_CARGO_WIDTH)) continue;
      for(const family of ['long_john','wheel_deck']){
        await exercise(browser,family,size,size[0]===1366);
      }
    }
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1;});
