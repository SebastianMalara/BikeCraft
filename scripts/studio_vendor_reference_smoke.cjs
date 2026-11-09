#!/usr/bin/env node
/* References are bootstrapped locally, read-only and available offline. */
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
(async()=>{
  const zoom=process.env.BIKECRAFT_VENDOR_ZOOM==='1';
  const profile=zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-vendor-')) : null;
  const browser=zoom ? await chromium.launchPersistentContext(profile,{channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chrome',viewport:null,args:['--window-size=1440,1000']})
    : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  try {
    const page=zoom ? browser.pages()[0] : await browser.newPage({viewport:{width:390,height:844}});
    if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
    let bootstrapCount=0;
    await page.route('**/api/project',async route=>{
      bootstrapCount++;
      if(bootstrapCount!==1) return route.continue();
      const response=await route.fetch(), data=await response.json();
      data.catalog_references=null;
      await route.fulfill({response,json:data});
    });
    await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__vendorPreview=e.detail;}));
    await page.goto(base);await page.waitForFunction(()=>window.__vendorPreview&&!document.querySelector('#save').disabled);
    if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    const original=await page.evaluate(()=>window.__vendorPreview.document);
    const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
    await page.locator('#open-component-library').press('Enter');
    const dialog=page.locator('#component-library');await dialog.locator('#library-fields:enabled').waitFor();
    const refs=dialog.locator('#vendor-references');assert.equal(await refs.getAttribute('open'),null);
    await refs.locator(':scope > summary').press('Enter');
    await refs.locator('#vendor-status').filter({hasText:'Riferimenti non disponibili'}).waitFor();
    assert.equal(await refs.locator('#vendor-retry').isVisible(),true);
    await refs.locator('#vendor-retry').press('Enter');
    await refs.locator('#vendor-status').filter({hasText:'Risultati:'}).waitFor();
    assert.equal(await refs.locator('#vendor-retry').isHidden(),true);
    const requests=[];page.on('request',r=>requests.push(r.url()));
    await page.context().setOffline(true);
    const query=refs.locator('#vendor-search');await query.fill('shimano RT-6B750');
    assert.equal(await refs.locator('#vendor-results > li').count(),2);
    const rotor=refs.locator('#vendor-results > li').filter({hasText:'RT-6B750 200 mm'});
    assert.match(await rotor.textContent(),/Diametro rotore\s*200 mm/);
    assert.match(await rotor.textContent(),/Spessore rotore\s*2,2 mm/);
    assert.match(await rotor.textContent(),/Attacco rotore\s*6-bolt/);
    assert.match(await rotor.textContent(),/Qualità: quote dichiarate/);
    const link=rotor.locator('a');assert.equal(await link.count(),1);
    assert.equal(await link.getAttribute('href'),'https://bike.shimano.com/en-NA/products/components/pdp.P-RT-6B750.html');
    assert.equal(await link.getAttribute('rel'),'noopener noreferrer');
    assert.equal(await rotor.getByRole('button').count(),0);
    assert.doesNotMatch(await rotor.textContent(),/Larghezza pista/);
    await query.fill('no-such-part-zz');await refs.locator('#vendor-status').filter({hasText:'Nessun riferimento trovato'}).waitFor();
    assert.equal(await refs.locator('#vendor-results > li').count(),0);
    await query.fill('shimano RT-CL750');assert.equal(await refs.locator('#vendor-results > li').count(),2);
    assert.match(await refs.locator('#vendor-results').textContent(),/CENTER LOCK/);
    await query.fill('shimano');
    const filters=refs.locator('#vendor-filters');
    const disclosure=filters.locator(':scope > summary');
    assert.equal(await filters.getAttribute('open'),null);
    await disclosure.press('Space');
    const interfaceFilter=filters.getByRole('searchbox',{name:'Interfaccia dichiarata'});
    const dimension=filters.getByRole('combobox',{name:'Quota dichiarata'});
    const minimum=filters.getByRole('spinbutton',{name:'Minimo'});
    const maximum=filters.getByRole('spinbutton',{name:'Massimo'});
    assert.equal(await minimum.isDisabled(),true);
    await interfaceFilter.fill('6-bolt');
    await dimension.selectOption({label:'Diametro rotore (mm)'});
    await minimum.fill('220');
    await maximum.fill('220');
    assert.equal(await refs.locator('#vendor-results > li').count(),1);
    assert.match(await refs.locator('#vendor-results').textContent(),/RT-6B750 220 mm/);
    await maximum.fill('200');
    const filterError=refs.getByRole('alert').filter({hasText:/minimo non superiore al massimo/});
    await filterError.waitFor();
    assert.equal(await minimum.getAttribute('aria-invalid'),'true');
    assert.equal(await refs.locator('#vendor-results > li').count(),0);
    await disclosure.press('Enter');
    assert.equal(await filterError.isVisible(),true);
    await disclosure.press('Enter');
    await minimum.fill('200');
    assert.equal(await filterError.isHidden(),true);
    assert.match(await refs.locator('#vendor-results').textContent(),/RT-6B750 200 mm/);
    await disclosure.press('Enter');
    assert.equal(await disclosure.textContent(),'Filtri attivi · interfaccia e quota');
    await disclosure.press('Enter');
    assert.equal(await minimum.inputValue(),'200');
    assert.equal(await maximum.inputValue(),'200');
    await query.fill('');
    await interfaceFilter.fill('');
    assert.equal(await refs.locator('#vendor-results > li').count(),2);
    await dimension.selectOption({label:'Spessore rotore (mm)'});
    assert.equal(await minimum.inputValue(),'');
    assert.equal(await maximum.inputValue(),'');
    assert.equal(await refs.locator('#vendor-results > li').count(),4);
    assert.deepEqual(await page.evaluate(()=>window.__vendorPreview.document),original);
    assert.deepEqual(requests,[]);
    assert.ok(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth));
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await page.context().setOffline(false);
    await dialog.locator('#close-component-library').press('Enter');await dialog.waitFor({state:'hidden'});
    for(const [language,label] of [['en','Commercial references · read only'],['de','Kommerzielle Referenzen · nur lesen'],
      ['es','Referencias comerciales · solo lectura'],['fr','Références commerciales · lecture seule'],['pt','Referências comerciais · só leitura']]){
      await page.locator('#open-preferences').press('Enter');await page.locator('#preferences-ui-language').selectOption(language);
      await page.locator('#preferences-save').press('Enter');await page.locator('#preferences-dialog').waitFor({state:'hidden'});
      if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
      await page.locator('#open-component-library').press('Enter');await dialog.locator('#library-fields:enabled').waitFor();
      assert.equal(await refs.locator(':scope > summary').textContent(),label);
      assert.ok(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth));
      await dialog.locator('#close-component-library').press('Enter');await dialog.waitFor({state:'hidden'});
    }
    console.log('Commercial reference browser witness passed.');
  }finally{await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1});
