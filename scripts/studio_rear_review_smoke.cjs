#!/usr/bin/env node
/* Review a proved study-envelope overlap and navigate to its evidence. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
const python = process.env.BIKECRAFT_PYTHON || 'python3';
(async () => {
  const zoom = process.env.BIKECRAFT_REVIEW_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-review-')) : null;
  const browser = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', 
    channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport:null, args:['--window-size=1440,1000'],
  }) : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const page = zoom ? browser.pages()[0] : await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    if (zoom) {
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
      await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
    }
    await page.addInitScript(() => document.addEventListener('bikecraft:preview', e => {window.__reviewPreview=e.detail;window.__reviewCount=(window.__reviewCount||0)+1;}));
    await page.goto(base);
    if (zoom) assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]),[720,2]);
    await page.waitForFunction(() => window.__reviewPreview && !document.querySelector('#save').disabled);
    const input=page.locator('#file');
    const rear=JSON.parse(execFileSync(python,['-m','bikecraft.cli','rear-triangle',fixture]));
    const data=JSON.parse(execFileSync(python,['-m','bikecraft.cli','drivetrain',fixture]));
    data.frame.geometry.rear_triangle=rear.geometry.rear_triangle;
    async function load(document) {
      const before=await page.evaluate(() => window.__reviewCount);
      await input.setInputFiles({name:'review.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document))});
      await page.waitForFunction(previous => window.__reviewCount > previous, before);
      return page.evaluate(() => window.__reviewPreview);
    }
    const clear=await load(data);
    const types=new Set(['chainring_pitch_proxy','crank_proxy','crank_sweep','sprocket_outer_envelope','chainring_bolt_sweep']);
    assert.equal(clear.rear_triangle.clearance.rows.some(r => types.has(r.target_kind) && r.status==='overlap'),false);
    assert.equal(await page.getByRole('button',{name:/Inviluppi di fodero e trasmissione/}).count(),0);
    data.drivetrain.q_factor_mm=80;
    const overlap=await load(data);
    const rows=overlap.rear_triangle.clearance.rows.filter(r => types.has(r.target_kind) && r.status==='overlap');
    assert.ok(rows.some(r=>r.stay_id==='chain_left'));
    await page.locator('#review-project-checks').press('Enter');
    const check=page.getByRole('button',{name:'Inviluppi di fodero e trasmissione sovrapposti (Fodero basso sinistro)'});
    assert.equal(await check.count(),1);
    await check.press('Enter');
    assert.equal(await page.locator('#rear-member').inputValue(),'chain_left');
    const summary=page.locator('#rear-clearance-details > summary');
    assert.equal(await summary.evaluate(el=>el===document.activeElement),true);
    assert.equal(await page.locator('#rear-clearance-details').getAttribute('open'),'');
    assert.ok(await page.locator('#rear-clearance-rows [data-status="overlap"]').count()>0);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption('en');
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
    await page.locator('#review-project-checks').press('Enter');
    await page.getByRole('button',{name:'Stay and drivetrain study envelopes overlap (Left chainstay)'}).waitFor();
    for (const [language,label] of [
      ['de','Studienhüllkörper von Strebe und Antrieb überlappen'],
      ['es','Solapamiento de envolventes de estudio'],
      ['fr','Chevauchement des enveloppes d’étude'],
      ['pt','Sobreposição dos volumes de estudo'],
    ]) {
      await page.locator('#open-preferences').press('Enter');
      await page.locator('#preferences-ui-language').selectOption(language);
      await page.locator('#preferences-save').press('Enter');
      await page.locator('#preferences-dialog').waitFor({state:'hidden'});
      await page.getByRole('button',{name:new RegExp(label)}).first().waitFor();
      assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
    }
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption('it');
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
    data.drivetrain.q_factor_mm=150;
    await load(data);
    assert.equal(await page.getByRole('button',{name:/Inviluppi di fodero e trasmissione/}).count(),0);
    console.log('Rear drivetrain review passed.');
  } finally {await browser.close(); if (profile) fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
