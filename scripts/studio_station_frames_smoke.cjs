'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs/promises');
const path=require('node:path');
const {chromium}=require('playwright');
const out=process.env.BIKECRAFT_UX_ARTIFACTS||'build/station-smoke',url=process.env.BIKECRAFT_STUDIO_URL||'http://127.0.0.1:8769';
async function exercise(browser,family,width,height,wizard,locale){
  const page=await browser.newPage({viewport:{width,height},deviceScaleFactor:Math.max(1,Math.ceil(1650/width)),locale,bypassCSP:true});
  page.setDefaultTimeout(65000);page.on('dialog',async d=>d.accept());
  const errors=[];page.on('pageerror',e=>{errors.push(e.message);console.error(e.message);});
  const dir=path.join(out,family,String(width),locale);await fs.mkdir(dir,{recursive:true});let seq=0;
  const capture=label=>page.screenshot({path:path.join(dir,String(++seq).padStart(2,'0')+'-'+label+'.png')});
  try{
    await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{
      window.stationDoc=e.detail.document;
      window.stationRevision=(window.stationRevision || 0)+1;
    }));
    await page.goto(url);await page.locator('#save:enabled').waitFor();assert.equal(await page.locator('html').getAttribute('lang'),locale==='pt'?'pt-PT':locale);await capture('inizio');
    if(wizard){
      await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor();await capture('wizard');
      await page.locator('input[name="bike-use"][value="'+family+'"]').press('Space');
    }else{
      await page.locator('#panel-topology > summary').press('Enter');await capture('topologia');
      if(!await page.locator('#frame-topology-advanced').evaluate(e=>e.open)) await page.locator('#frame-topology-advanced > summary').press('Enter');
      await capture('catalogo');await page.locator('[data-special-apply="'+family+'"]').press('Enter');
    }
    const root=(wizard?'bike-wizard-station-':'station-fields-')+family;
    const field=k=>page.locator('#'+root+'-'+k);
    const ready=()=>page.waitForFunction(id=>Number(document.getElementById(id)?.value)>1000,root+'-wheelbase_mm');
    const first=family==='tandem'?'boom_x_mm':'deck_length_mm';
    await ready();const form=page.locator('#'+root);
    assert.equal(await form.locator('input:not(:read-only)').count(),4);
    assert.equal(await form.locator('.diagram-measure:visible').count(),5);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    await capture('maschera');
    if(process.env.BIKECRAFT_AXE_PATH){
      await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH});
      const report=await form.evaluate(async el=>(await window.axe.run(el,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})).violations.map(v=>v.id));
      assert.deepEqual(report,[]);
    }
    const initial=Number(await field(first).inputValue());
    await form.locator('[data-for="'+root+'-'+first+'"]').press('Enter');assert.ok(await field(first).evaluate(e=>e===document.activeElement));await capture('lettera-A');
    await field(first).fill('0');await form.getByRole('status').waitFor();await capture('errore-quota');
    await field(first).fill(String(initial+25));await ready();await capture('quota-modificata');
    const revision=await page.evaluate(()=>window.stationRevision);
    if(wizard){
      for(const step of (family==='longtail'?['topology','rider','posture','review']:['topology','review'])){
        await page.locator('#bike-wizard-next').press('Enter');await page.locator('#bike-wizard-'+step).waitFor();await capture(step);
      }
      await page.locator('#bike-wizard-confirm').press('Enter');await page.locator('#bike-wizard').waitFor({state:'hidden'});
    }else{
      await page.locator('#front-cargo-apply').press('Enter');
      await page.waitForFunction(old=>window.stationRevision>old || document.querySelector('#frame-type-confirm')?.open,revision);
      const confirm=page.locator('#frame-type-confirm[open]');
      if(await confirm.count()){
        await capture('conferma');
        await confirm.locator('[value="apply"]').press('Enter');
      }
      await page.locator('#front-cargo-dialog').waitFor({state:'hidden'});
      await capture('applicato');
      await page.locator('#panel-topology > summary').press('Enter');
    }
    await page.waitForFunction(old=>window.stationRevision>old,revision);
    const key=family==='tandem'?'captain-seat-top':'longtail-front-left';
    const joint=page.locator('#drawing [data-drag="joint:'+key+'"]');await joint.waitFor();await capture('disegno');
    const old=await page.evaluate(k=>window.stationDoc.geometry.topology.joints.find(j=>j.id===k).position_mm[0],key);
    await joint.press('ArrowRight');await page.waitForFunction(([k,x])=>Math.abs(window.stationDoc.geometry.topology.joints.find(j=>j.id===k).position_mm[0]-x)>.1,[key,old]);await capture('nodo-spostato');
    const saved=await page.evaluate(()=>structuredClone(window.stationDoc.geometry));
    const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    const file=path.join(dir,'telaio.json');await download.saveAs(file);await capture('salvato');
    await page.locator('#file').setInputFiles(file);await page.locator('#save:enabled').waitFor();
    assert.deepEqual(await page.evaluate(()=>window.stationDoc.geometry),saved);await capture('riaperto');
    assert.deepEqual(errors,[]);console.log('PASS',family,width,locale);
  }catch(e){await capture('errore');console.error(await page.locator('[role="alert"]:visible').allTextContents());throw e;}
  finally{await page.close();}
}
async function studies(browser){
  const page=await browser.newPage({viewport:{width:1740,height:1020},locale:'it'});
  const dir=path.join(out,'studi');await fs.mkdir(dir,{recursive:true});
  let n=0;const capture=label=>page.screenshot({path:path.join(dir,String(++n).padStart(2,'0')+'-'+label+'.png')});
  try{
    await page.goto(url);await page.locator('#save:enabled').waitFor();await capture('inizio');
    await page.locator('#open-bike-wizard').press('Enter');await page.locator('#bike-wizard-use').waitFor();
    for(const family of ['seatless','free_graph','beam','power_unit','folding']){
      const choice=page.locator('input[name="bike-use"][value="'+family+'"]');
      assert.ok(await choice.isDisabled());assert.ok((await choice.locator('..').locator('small').textContent()).trim());
      await choice.locator('..').scrollIntoViewIfNeeded();await capture(family+'-motivo');
    }
    await page.keyboard.press('Escape');await capture('chiusura-wizard');
    await page.locator('#panel-topology > summary').press('Enter');await capture('topologia');
    await page.locator('#frame-topology-advanced > summary').press('Enter');await capture('studi');
    for(const [family,button,dialog,expected] of [
      ['beam','[data-special-family="beam"] button:visible','#beam-study-dialog',0],
      ['power_unit','[data-special-family="power_unit"] button:visible','#power-unit-dialog',1],
      ['longtail','#topology-study-longtail','#longtail-dialog',4],
      ['tandem','#topology-study-tandem','#tandem-dialog',2],
      ['rinvio','#topology-study-longjohn','#bakfiets-dialog',3]
    ]){
      await page.locator(button).press('Enter');const modal=page.locator(dialog);await modal.waitFor();
      if(expected){const marks=modal.locator('.component-diagram .diagram-measure:visible');await marks.first().waitFor();assert.equal(await marks.count(),expected);await marks.first().press('Enter');}
      await capture(family);await page.keyboard.press('Escape');await modal.waitFor({state:'hidden'});await capture(family+'-chiusura');
    }
    console.log('PASS studi e motivi nel wizard');
  }catch(e){await capture('errore');throw e;}finally{await page.close();}
}
(async()=>{const browser=await chromium.launch();try{
  if(process.argv.includes('--studies')){await studies(browser);return;}
  for (const [width,height,wizard,tandemLocale,longtailLocale] of [
    [1740,1020,false,'it','en'], [1366,768,true,'de','es'],
    [844,390,false,'it','en'], [390,844,false,'fr','pt'],
  ]) {
    await exercise(browser,'tandem',width,height,wizard,tandemLocale);
    await exercise(browser,'longtail',width,height,wizard,longtailLocale);
  }
}finally{await browser.close();}})().catch(error=>{console.error(error);process.exitCode=1;});
