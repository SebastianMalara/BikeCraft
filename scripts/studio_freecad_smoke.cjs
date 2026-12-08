#!/usr/bin/env node
/* Explicit FreeCAD export, rejection, stale revision and verified download. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const buildRoute = '**/api/freecad-build';
const road = JSON.parse(fs.readFileSync(path.join(__dirname,'../tests/fixtures/core_contract/v1/road.json')));
road.geometry.tube_overrides = {top_tube:{
  stock_length_mm:900, trim_start_mm:12, reverse:true, roll_deg:-23,
  source:'FreeCAD constant fillet witness', bends:[{fraction:.3, offset_mm:20, radius_mm:80}, {fraction:.65, offset_mm:-15, radius_mm:75}],
  stations:[0,900].map(s_mm => ({s_mm, kind:'oval', width_mm:26, height_mm:36, wall_mm:.8})),
}};

async function load(page, document) {
  const count = await page.evaluate(() => window.__freecadCount);
  await page.locator('#file').setInputFiles({name:'road.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document))});
  await page.waitForFunction(old => window.__freecadCount > old,count);
  await page.locator('#save:enabled').waitFor();
}
async function witness(page, mode) {
  const screenshot = state => artifacts && page.screenshot({path: path.join(artifacts, `${mode}-${state}.png`)});
  await screenshot('studio');
  await page.locator('#build').press('Enter');
  const dialog = page.locator('#build-dialog');
  await dialog.locator('[data-l10n="build.dialog.fcstd"]').filter({hasText:/FCStd/}).waitFor();
  const build = page.locator('#build-fcstd');
  const status = page.locator('#freecad-status');
  const download = page.locator('#freecad-download');
  async function exportFrame(label) {
    await build.press('Enter');
    await status.filter({hasText:'File pronto · telaio · FreeCAD'}).waitFor({timeout:120000});
    assert.match(await status.textContent(),/progetto [0-9a-f]{12}/);
    assert.equal(await page.locator('#freecad-error').isHidden(),true);
    const [file] = await Promise.all([page.waitForEvent('download'),download.press('Enter')]);
    assert.equal(file.suggestedFilename(),'model.FCStd');
    assert.equal(fs.readFileSync(await file.path()).subarray(0,2).toString(),'PK');
    if (artifacts) await file.saveAs(path.join(artifacts, `${mode}-${label}.FCStd`));
    await screenshot(label);
  }
  await load(page,road);
  await exportFrame('constant-oval');
  const changed = structuredClone(road); changed.geometry.name = 'Revisione successiva';
  await load(page,changed);
  await status.filter({hasText:'della revisione precedente'}).waitFor();
  await screenshot('previous-revision');
  const tapered = structuredClone(changed);
  tapered.geometry.tube_overrides.top_tube.stations[1].width_mm = 27;
  await load(page,tapered);
  await exportFrame('tapered-oval');
  const unsupported = structuredClone(tapered);
  unsupported.geometry.chainstay_layout = 'legacy_yoke';
  await load(page,unsupported);
  const [refusal] = await Promise.all([page.waitForResponse(buildRoute), build.press('Enter')]);
  assert.equal(refusal.status(),422);
  await page.locator('#freecad-error').filter({hasText:'Servono foderi orizzontali tubolari'}).waitFor();
  assert.equal(await download.isVisible(),true);
  await status.filter({hasText:'della revisione precedente'}).waitFor();
  await screenshot('unsupported-yoke');
  const unavailable = route => route.fulfill({status:503,contentType:'application/json',body:JSON.stringify({code:'freecad_unavailable',error:'unavailable'})});
  await page.route(buildRoute, unavailable);
  await build.press('Enter');
  await page.locator('#freecad-error').filter({hasText:'FreeCAD non disponibile'}).waitFor();
  assert.equal(await download.isVisible(),true);
  await screenshot('freecad-unavailable');
  await page.unroute(buildRoute, unavailable);
  await load(page,road);
  const [response] = await Promise.all([page.waitForResponse(buildRoute), build.press('Enter')]);
  assert.ok(response.ok(), 'FreeCAD recovers after the unavailable response');
  await status.filter({hasText:'File pronto · telaio · FreeCAD'}).waitFor({timeout:120000});
  assert.equal(await page.locator('#freecad-error').isHidden(),true);
  await screenshot('recovered');
  let release, reached;
  const requested = new Promise(resolve => { reached = resolve; });
  const allowed = new Promise(resolve => { release = resolve; });
  const delayed = async route => {
    reached();
    await allowed;
    await route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({
      download:'/download/smoke/freecad',document_sha256:'b'.repeat(64),freecad_version:'1.1.4',profile:'frame',
    })});
  };
  await page.route(buildRoute, delayed);
  await load(page,road);
  await build.press('Enter');
  await requested;
  await load(page,changed);
  release();
  await page.locator('#build-fcstd:enabled').waitFor();
  await status.filter({hasText:'della revisione precedente'}).waitFor();
  await screenshot('delayed-previous-revision');
  await page.unroute(buildRoute, delayed);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}
async function main() {
  if (artifacts) fs.mkdirSync(artifacts,{recursive:true});
  for (const mode of ['desktop','mobile','zoom']) {
    const zoom = mode === 'zoom';
    const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-freecad-')) : null;
    const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
    const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']})
      : await browser.newContext({locale: 'it-IT', hasTouch:mode === 'mobile',
        viewport:mode === 'mobile' ? {width:844,height:390} : {width:1366,height:768}});
    try {
      const page = zoom ? context.pages()[0] : await context.newPage();
      if (zoom) {
        await page.goto('chrome://settings/');
        await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
        await page.evaluate(() => new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve)));
        await page.goto('about:blank');
      }
      await page.addInitScript(() => document.addEventListener('bikecraft:preview', () => {window.__freecadCount=(window.__freecadCount||0)+1;}));
      const errors = [];
      page.on('pageerror', error => errors.push({url:page.url(), error:error.stack || error.message}));
      if (process.env.BIKECRAFT_FREECAD_REAL !== '1') {
        await page.route(buildRoute, route => {
          const document = route.request().postDataJSON().document;
          return document.geometry.chainstay_layout === 'legacy_yoke'
            ? route.fulfill({status:422,contentType:'application/json',body:JSON.stringify({error:'FreeCAD requires tubular chainstays without sleeves.'})})
            : route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({download:'/download/smoke/freecad',document_sha256:'a'.repeat(64),freecad_version:'1.1.4',profile:'frame'})});
        });
        await page.route('**/download/smoke/freecad',route => route.fulfill({status:200,body:'PK mocked archive',headers:{'Content-Type':'application/octet-stream','Content-Disposition':'attachment; filename="model.FCStd"'}}));
      }
      await page.goto(base); await page.waitForFunction(() => window.__freecadCount && !document.querySelector('#save').disabled);
      if (zoom) assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]),[720,2]);
      await witness(page,mode);
      assert.deepEqual(errors,[],mode);
      console.log(`FreeCAD Studio passed in ${mode}.`);
    } finally { await context.close(); if (browser) await browser.close(); if (profile) fs.rmSync(profile,{recursive:true,force:true}); }
  }
  console.log(`FreeCAD Studio ${process.env.BIKECRAFT_FREECAD_REAL === '1' ? 'real' : 'mocked'} passed on desktop, mobile and Chrome 200%.`);
}
main().catch(error => {console.error(error);process.exitCode=1;});
