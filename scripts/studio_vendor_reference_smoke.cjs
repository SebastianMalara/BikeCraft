#!/usr/bin/env node
/* References are bootstrapped locally, read-only and available offline. */
const assert=require('node:assert/strict');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const artifacts=process.env.BIKECRAFT_UX_ARTIFACTS;
(async()=>{
  const zoom=process.env.BIKECRAFT_VENDOR_ZOOM==='1';
  const desktop1366=process.argv.includes('--desktop-1366');
  const landscape=process.argv.includes('--landscape');
  const desktop=desktop1366||process.env.BIKECRAFT_VENDOR_VIEWPORT==='desktop';
  const viewport=landscape?{width:844,height:390}:desktop1366?{width:1366,height:768}:desktop?{width:1440,height:1000}:{width:390,height:844};
  const profile=zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-vendor-')) : null;
  const browser=zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chrome',headless:true,viewport:null,args:['--window-size=1440,1000']})
    : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chromium'});
  try {
    const page=zoom ? browser.pages()[0] : await browser.newPage({locale: 'it-IT', viewport, deviceScaleFactor:desktop ? 2 : 5});
    const shot = async name => {
      if (!artifacts) return;
      fs.mkdirSync(artifacts, {recursive:true});
      await page.screenshot({path:path.join(artifacts, `vendor-${zoom ? 'zoom' : viewport.width}-${name}.png`)});
    };
    if(zoom){await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
    else assert.equal(await page.evaluate(()=>innerWidth),viewport.width);
    const online = process.argv.includes('--online');
    let bootstrapCount=0;
    if (online) {
      // Online resolves /api/project inside the page. Inject one missing
      // catalog after its real adapter returns, then exercise the actual retry.
      await page.route('**/static-demo-adapter.js', async route => {
        const response = await route.fetch();
        const fault = `
          (() => {
            const adapterFetch = window.fetch;
            window.__vendorBootstrapCalls = 0;
            window.fetch = async (input, init) => {
              const response = await adapterFetch(input, init);
              const url = input instanceof Request ? input.url : input;
              if (new URL(url, location.href).pathname === '/api/project' &&
                  ++window.__vendorBootstrapCalls === 1) {
                const data = await response.json();
                data.catalog_references = null;
                return Response.json(data, {status: response.status});
              }
              return response;
            };
          })();
        `;
        await route.fulfill({response, body: (await response.text()) + fault});
      });
    } else {
      await page.route('**/api/project',async route=>{
        bootstrapCount++;
        if(bootstrapCount!==1) return route.continue();
        const response=await route.fetch(), data=await response.json();
        data.catalog_references=null;
        await route.fulfill({response,json:data});
      });
    }
    await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__vendorPreview=e.detail;}));
    await page.goto(base);await page.waitForFunction(()=>window.__vendorPreview&&!document.querySelector('#save').disabled);
    if(zoom)assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    await shot('studio');
    const original=await page.evaluate(()=>window.__vendorPreview.document);
    const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
    await page.locator('#open-component-library').press('Enter');
    const dialog=page.locator('#component-library');await dialog.locator('#library-fields:enabled').waitFor();
    const refs=dialog.locator('#vendor-references');assert.equal(await refs.getAttribute('open'),null);
    await refs.locator(':scope > summary').press('Enter');
    await refs.locator('#vendor-status').filter({hasText:'Riferimenti non disponibili'}).waitFor();
    assert.equal(await refs.locator('#vendor-retry').isVisible(),true);
    await shot('unavailable');
    await refs.locator('#vendor-retry').press('Enter');
    await refs.locator('#vendor-status').filter({hasText:'Risultati:'}).waitFor();
    assert.equal(await refs.locator('#vendor-retry').isHidden(),true);
    assert.equal(online ? await page.evaluate(() => window.__vendorBootstrapCalls) : bootstrapCount, 2);
    await shot('recovered');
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
    await query.fill('shimano BR-R9200');
    const rimBrake=refs.locator('#vendor-results > li');assert.equal(await rimBrake.count(),1);
    assert.match(await rimBrake.textContent(),/Sbraccio freno dichiarato\s*51 mm/);
    assert.match(await rimBrake.textContent(),/Larghezza cerchio minima\s*20,8 mm/);
    assert.match(await rimBrake.textContent(),/Larghezza cerchio massima\s*28 mm/);
    assert.equal(await rimBrake.locator('a').getAttribute('href'),'https://productinfo.shimano.com/index.html/spec/road-brake-caliper-brake');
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
    assert.equal(await refs.locator('#vendor-results > li').count(),5);
    await query.fill('GROWTAC EQUAL');
    await dimension.selectOption({label:'Interasse fori di montaggio (mm)'});
    await minimum.fill('34');await maximum.fill('34');
    assert.equal(await refs.locator('#vendor-results > li').count(),2);
    for(const [search,marker,pageNumber,name] of [
      ['140 without adapter','Ø140 without adapter',1,'GROWTAC · EQUAL Flat Mount · Ø140 without adapter (2022 drawing)'],
      ['160 with adapter','Ø160 with adapter',2,'GROWTAC · EQUAL Flat Mount · rear Ø160 with adapter (2022 drawing)'],
    ]){
      await query.fill(search);
      const equal=refs.locator('#vendor-results > li').filter({hasText:marker});
      assert.equal(await equal.count(),1);
      assert.equal(await equal.locator('h4').textContent(),name);
      assert.match(await equal.textContent(),/Interasse fori di montaggio\s*34 mm/);
      const link=equal.locator('a');assert.equal(await link.count(),1);
      assert.equal(await link.getAttribute('href'),`https://growtac.com/wp/wp-content/uploads/mdbc_fm_clearance_check_en_20220928.pdf#page=${pageNumber}`);
      assert.equal(await link.textContent(),`GROWTAC EQUAL Flat Mount Clearance Check Sheet, 28 September 2022, page ${pageNumber}`);
    }
    await minimum.fill('35');await maximum.fill('35');assert.equal(await refs.locator('#vendor-results > li').count(),0);
    await query.fill('Duplex');
    await dimension.selectOption({label:'Diametro esterno attacco manubrio (mm)'});
    await minimum.fill('22.2');await maximum.fill('22.2');
    const duplex=refs.locator('#vendor-results > li');assert.equal(await duplex.count(),1);
    assert.match(await duplex.textContent(),/Diametro esterno attacco manubrio\s*22[,.]2 mm/);
    assert.equal(await duplex.locator('a').getAttribute('href'),'https://www.paulcomp.com/wp-content/uploads/2015/08/duplex_lever_instructions.pdf#page=2');
    await minimum.fill('23');await maximum.fill('23');assert.equal(await duplex.count(),0);
    await query.fill('Hope PRO5 Front 100 CL SP');
    await dimension.selectOption({label:'Flangia sinistra dal centro (NDS) (mm)'});
    await minimum.fill('21');await maximum.fill('21');
    const hub=refs.locator('#vendor-results > li');assert.equal(await hub.count(),1);
    assert.match(await hub.textContent(),/PCD fori raggi sinistra \(NDS\)\s*46 mm/);
    assert.match(await hub.textContent(),/Flangia destra dal centro \(DS\)\s*33 mm/);
    assert.equal(await hub.locator('a').getAttribute('href'),'https://www.hopetech.com/_repository/1/documents/Pro5_PCD_Straight_Pull.pdf#page=1');
    await minimum.fill('22');await maximum.fill('22');assert.equal(await hub.count(),0);
    await query.fill('PRO5 Front 110 CL SP');
    await dimension.selectOption({label:'Flangia sinistra dal centro (NDS) (mm)'});
    await minimum.fill('26');await maximum.fill('26');
    const hub110=refs.locator('#vendor-results > li');assert.equal(await hub110.count(),1);
    assert.match(await hub110.textContent(),/Flangia sinistra dal centro \(NDS\)\s*26 mm/);
    assert.match(await hub110.textContent(),/Flangia destra dal centro \(DS\)\s*33 mm/);
    assert.equal(await hub110.locator('a').getAttribute('href'),'https://www.hopetech.com/_repository/1/documents/Pro5_PCD_Straight_Pull.pdf#page=1');
    await minimum.fill('27');await maximum.fill('27');assert.equal(await hub110.count(),0);
    await query.fill('PRO5 Rear 135 CL SP');
    await dimension.selectOption({label:'Offset raggio sinistro (NDS) (mm)'});
    await minimum.fill('2.3');await maximum.fill('2.3');
    const rearHub=refs.locator('#vendor-results > li');assert.equal(await rearHub.count(),1);
    assert.match(await rearHub.textContent(),/PCD fori raggi destra \(DS\)\s*61 mm/);
    assert.match(await rearHub.textContent(),/Flangia sinistra dal centro \(NDS\)\s*31[,.]5 mm/);
    assert.match(await rearHub.textContent(),/Offset raggio sinistro \(NDS\)\s*2[,.]3 mm/);
    assert.equal(await rearHub.locator('a').getAttribute('href'),'https://www.hopetech.com/_repository/1/documents/Pro5_PCD_Straight_Pull.pdf#page=1');
    await minimum.fill('2.4');await maximum.fill('2.4');assert.equal(await rearHub.count(),0);
    await query.fill('steel T47 shell');
    await interfaceFilter.fill('T47');
    await dimension.selectOption({label:'Larghezza fornita (mm)'});
    await minimum.fill('69');await maximum.fill('69');
    const shell=refs.locator('#vendor-results > li');assert.equal(await shell.count(),1);
    assert.match(await shell.textContent(),/BB2040/);
    assert.match(await shell.textContent(),/Diametro dello scarico interno\s*47[,.]75 mm/);
    await minimum.fill('74');await maximum.fill('74');
    assert.match(await shell.textContent(),/BB2042/);
    await interfaceFilter.fill('');
    await query.fill('Ritchey Comp Beacon');
    await dimension.selectOption({label:'Larghezza alle estremità inferiori (mm)'});
    await minimum.fill('586');
    await maximum.fill('586');
    const beacon=refs.locator('#vendor-results > li');
    assert.equal(await beacon.count(),1);
    assert.match(await beacon.textContent(),/Larghezza nominale\s*460 mm/);
    assert.match(await beacon.textContent(),/Larghezza alle estremità inferiori\s*586 mm/);
    assert.equal(await beacon.locator('a[href*="c219fe70604c31e208185c7196d140ff65f5f519.pdf"]').count(),1);
    await minimum.fill('460');
    await maximum.fill('460');
    assert.equal(await beacon.count(),0);
    await query.fill('Cane Creek Hellbender 70');
    await interfaceFilter.fill('EC44/40');
    await dimension.selectOption({label:'Profondità di alesaggio inferiore richiesta (mm)'});
    await minimum.fill('15');await maximum.fill('15');
    const headset=refs.locator('#vendor-results > li');
    assert.equal(await headset.count(),1);
    assert.match(await headset.textContent(),/Stack inferiore\s*12 mm/);
    assert.match(await headset.textContent(),/Profondità di alesaggio inferiore richiesta\s*15 mm/);
    assert.match(await headset.textContent(),/SHIS superiore\s*ZS44\/28\.6/);
    assert.equal(await headset.locator('a[href*="62000202393"]').count(),1);
    await minimum.fill('12');await maximum.fill('12');
    assert.equal(await headset.count(),0);
    await query.fill('SRAM');
    await interfaceFilter.fill('DUB Road Wide');
    await dimension.selectOption({label:'Linea catena (mm)'});
    await minimum.fill('47.5');await maximum.fill('47.5');
    const crank=refs.locator('#vendor-results > li');
    assert.equal(await crank.count(),1);
    assert.match(await crank.textContent(),/Force 1 Wide/);
    assert.match(await crank.textContent(),/Offset corona\s*6,5 mm/);
    assert.equal(await crank.locator('a[href*="/service/models/fc-frc-1w-d2"]').count(),1);
    await interfaceFilter.fill('2x');
    await minimum.fill('45');await maximum.fill('45');
    assert.equal(await crank.count(),1);
    assert.match(await crank.textContent(),/RED FC-RED-E1/);
    assert.match(await crank.textContent(),/Offset corona\s*0 mm/);
    await query.fill('GRX FC-RX820-2');
    await interfaceFilter.fill('2x12');
    await dimension.selectOption({label:'Fattore Q (mm)'});
    await minimum.fill('151');await maximum.fill('151');
    const grx=refs.locator('#vendor-results > li');assert.equal(await grx.count(),1);
    assert.match(await grx.textContent(),/Linea catena\s*47 mm/);
    assert.match(await grx.textContent(),/PCD primo valore dichiarato\s*110 mm/);
    assert.match(await grx.textContent(),/PCD secondo valore dichiarato\s*80 mm/);
    assert.match(await grx.textContent(),/Combinazione corone\s*48-31T/);
    assert.equal(await grx.locator('a[href*="2024-2025_Specifications_v032_en.pdf#page=103"]').count(),1);
    await minimum.fill('152');await maximum.fill('152');assert.equal(await grx.count(),0);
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
    console.log(`Commercial reference browser witness passed (${zoom?'zoom 200%':`${viewport.width} × ${viewport.height}`}).`);
  }finally{await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1});
