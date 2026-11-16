#!/usr/bin/env node
/* Verify suspension preset recovery, application and keyboard reflow. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const make = compression => JSON.parse(execFileSync(python,['-c',
  "import json,sys; from bikecraft import native_runtime as n; d=n.run('project.new',{'preset':'road'})['document']; d=n.run('assembly.front_end',{'document':d,'changes':{'suspension':{'travel_mm':140,'compression_mm':int(sys.argv[1])},'spacer_stack_mm':18}})['document']; p=next(x for x in n.run('component.library',{})['presets'] if x['id']=='generic-fork'); print(json.dumps(n.run('component.apply',{'document':d,'slot':'fork','preset':p})['document']))",String(compression)],{encoding:'utf8'}));
(async () => {
  const zoom = process.env.BIKECRAFT_SUSPENSION_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-fork-')) : null;
  const browser = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome',viewport:null,args:['--window-size=1440,1000']})
    : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const page=zoom ? browser.pages()[0] : await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    if (zoom) {await page.goto('chrome://settings/');await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));}
    await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{window.__forkPreview=e.detail;window.__forkCount=(window.__forkCount||0)+1;}));
    await page.goto(base);await page.waitForFunction(()=>window.__forkPreview && !document.querySelector('#save').disabled);
    if (zoom) assert.deepEqual(await page.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);
    async function load(document) {
      const n=await page.evaluate(()=>window.__forkCount);
      await page.locator('#file').setInputFiles({name:'fork.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document))});
      await page.waitForFunction(n=>window.__forkCount>n,n);
      await page.waitForFunction(()=>!document.querySelector('#save').disabled);
      return page.evaluate(()=>window.__forkPreview.document);
    }
    async function openLibrary() {
      const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
      await page.locator('#open-component-library').press('Enter');
      const dialog=page.getByRole('dialog',{name:'Libreria parti'});await dialog.locator('#library-fields:enabled').waitFor();
      await dialog.locator('#library-family').selectOption('suspension_fork');
      await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-suspension-fork',1]));
      return dialog;
    }
    const invalid=await load(make(110));let dialog=await openLibrary();
    await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
    await dialog.locator('#library-error').filter({hasText:'compressione'}).waitFor();
    assert.deepEqual(await page.evaluate(()=>window.__forkPreview.document),invalid);
    assert.equal(await dialog.getByRole('button',{name:'Applica al progetto'}).isVisible(),false);
    await page.keyboard.press('Escape');await dialog.waitFor({state:'hidden'});
    const previous=await load(make(35));dialog=await openLibrary();
    await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
    const apply=dialog.getByRole('button',{name:'Applica al progetto'});await apply.waitFor();
    await dialog.getByText(/Solo inviluppo generico della forcella sospesa/).waitFor();
    await dialog.getByText('Il collegamento al preset della forcella precedente sarà sostituito.').waitFor();
    assert.match(await dialog.locator('#library-changes').textContent(),/Corsa forcella|Corsa disponibile/);
    assert.deepEqual(await page.evaluate(()=>window.__forkPreview.document),previous);
    const n=await page.evaluate(()=>window.__forkCount);await apply.press('Enter');await dialog.waitFor({state:'hidden'});
    await page.waitForFunction(n=>window.__forkCount>n,n);
    const saved=await page.evaluate(()=>window.__forkPreview.document);
    assert.deepEqual(saved.front_end.suspension,{travel_mm:100,compression_mm:35});
    assert.equal(saved.front_end.spacer_stack_mm,18);
    assert.equal(saved.component_presets.suspension_fork.id,'generic-suspension-fork');
    assert.equal('fork' in saved.component_presets,false);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    assert.deepEqual(await load(JSON.parse(fs.readFileSync(await download.path(),'utf8'))),saved);
    for (const [language,label] of [['en','Suspension fork'],['de','Federgabel'],['es','Horquilla de suspensión'],
                                   ['fr','Fourche suspendue'],['pt','Forqueta de suspensão']]) {
      await page.locator('#open-preferences').press('Enter');
      await page.locator('#preferences-ui-language').selectOption(language);
      await page.locator('#preferences-save').press('Enter');
      await page.locator('#preferences-dialog').waitFor({state:'hidden'});
      const panel=page.locator('#panel-project');
      if(await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
      await page.locator('#open-component-library').press('Enter');
      await page.locator('#library-fields:enabled').waitFor();
      assert.equal(await page.locator('#library-family option[value="suspension_fork"]').textContent(),label);
      await page.keyboard.press('Escape');
      await page.locator('#component-library').waitFor({state:'hidden'});
    }
    console.log('Suspension preset browser witness passed.');
  } finally {await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1});
