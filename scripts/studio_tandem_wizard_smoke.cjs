#!/usr/bin/env node
// Run against Studio with matching WASM/native cores. Saves real downloads and
// reopens each wizard variant; checks unsupported, stale and invalid states.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const root = path.resolve(__dirname, '..');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const out = path.resolve(process.env.BIKECRAFT_UX_ARTIFACTS || 'build/tandem-118/after');

async function observe(page) {
  await page.addInitScript(() => {
    window.tandemQA = {document: null, result: null, sequence: 0};
    document.addEventListener('bikecraft:preview', ({detail}) => { window.tandemQA.document = detail.document; });
    const Native = window.Worker;
    window.Worker = class extends Native {
      constructor(...args) {
        super(...args);
        this.tandemRequests = new Set();
        this.addEventListener('message', ({data}) => {
          if (this.tandemRequests.delete(data.id) && data.type === 'success') {
            window.tandemQA.result = data.result;
            window.tandemQA.sequence++;
          }
        });
      }
      postMessage(packet, ...rest) {
        if (packet.payload?.operation === 'project.tandem') this.tandemRequests.add(packet.id);
        return super.postMessage(packet, ...rest);
      }
    };
  });
}
const state = page => page.evaluate(() => structuredClone(window.tandemQA));
async function nextResult(page, action) {
  const before = (await state(page)).sequence;
  await action();
  await page.waitForFunction(n => window.tandemQA.sequence > n, before);
  await page.waitForFunction(() => !document.querySelector('#tandem-calculate').disabled);
}
async function openTandem(page) {
  // Closing the visible palette also reveals any palette behind it on mobile.
  // A hidden open palette cannot receive keyboard focus until it is selected.
  for (;;) {
    const count = await page.locator('.inspector-section[open]').count();
    if (!count) break;
    await page.locator('.inspector-section[open].palette-front > summary').press('Enter');
    await page.waitForFunction(n => document.querySelectorAll('.inspector-section[open]').length < n, count);
  }
  const panel = page.locator('#panel-topology');
  if (!await panel.evaluate(n => n.open)) await panel.locator(':scope > summary').press('Enter');
  else await panel.locator(':scope > summary').focus();
  if (!await page.locator('#frame-topology-advanced').evaluate(el => el.open)) await page.locator('#frame-topology-advanced > summary').press('Enter');
  if((await state(page)).document?.geometry?.tandem_variant) {
    await page.locator('#topology-study-tandem').press('Enter');
    await page.locator('#tandem-study-file').waitFor();
  } else await nextResult(page, () => page.locator('#topology-study-tandem').press('Enter'));
}
async function disclosure(page) {
  const details = page.locator('#tandem-study-details');
  if (!await details.evaluate(n => n.open)) {
    await details.locator('summary').focus();
    await page.keyboard.press('Enter');
  }
}
async function save(page, name) {
  await disclosure(page);
  assert.equal(await page.locator('#tandem-study-save').isEnabled(), true, name + ' can save');
  const downloaded = page.waitForEvent('download');
  await page.locator('#tandem-study-save').click();
  const file = await downloaded;
  const target = path.join(out, name + '.study.json');
  await file.saveAs(target);
  assert.equal(await page.locator('#tandem-error').innerText(), '');
  return {target, study: JSON.parse(await fs.readFile(target, 'utf8'))};
}
async function wizard(page, topology) {
  await page.locator('#open-bike-wizard').click();
  await page.locator('input[name="bike-use"][value="tandem"]').check();
  await page.locator('#bike-wizard-next').click();
  await page.locator('input[name="bike-topology"][value="' + topology + '"]').check();
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-confirm').click();
  await page.waitForFunction(v=>window.tandemQA.document?.geometry?.tandem_variant===v,topology);
  await openTandem(page);
  const study=JSON.parse(await fs.readFile(path.join(root,'examples/tandem-study-document.json'),'utf8'));
  const catalog=JSON.parse(await fs.readFile(path.join(root,'src/bikecraft/data/special_frames.json'),'utf8'));
  const front=catalog.families.find(f=>f.id==='tandem').topology_overrides[topology];
  if(front)study.document.geometry.topology=front;
  else delete study.document.geometry.topology;
  await nextResult(page,()=>page.locator('#tandem-study-file').setInputFiles({name:'study.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(study))}));
}
async function run() {
  await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch({headless:true, ...(process.env.BIKECRAFT_BROWSER_CHANNEL ? {channel:process.env.BIKECRAFT_BROWSER_CHANNEL} : {})});
  const log = [], errors = [];
  try {
    for (const viewport of [{width:1366,height:768}, {width:844,height:390}, {width:390,height:844}, {width:720,height:500}]) {
      const page = await browser.newPage({viewport, locale:'it-IT', acceptDownloads:true});
      page.setDefaultTimeout(120000);
      page.on('pageerror', e => errors.push(e.message));
      page.on('dialog', d => d.accept());
      await observe(page);
      await page.goto(url);
      await page.waitForFunction(() => !document.querySelector('#open-bike-wizard').disabled);
      for (const topology of ['diamond','step-through','mixte','branched']) {
        const name = `tandem-${topology}-${viewport.width}`;
        await wizard(page, topology);
        const initial = await state(page);
        assert.ok(initial.result.frame_connectivity, name + ' connectivity');
        assert.equal(await page.locator('#tandem-build').isEnabled(), true, name + ' can compile');
        const plot = page.locator('#tandem-plot');
        await plot.screenshot({path:path.join(out, name + '.png')});
        await fs.writeFile(path.join(out, name + '.svg'), await plot.evaluate(n => n.outerHTML));
        await fs.writeFile(path.join(out, name + '.solve.json'), JSON.stringify(initial.result,null,2));
        const saved = await save(page, name);
        assert.equal(initial.document.geometry.tandem_variant,topology);
        assert.equal(saved.study.document.geometry.tandem_variant,undefined);
        await page.keyboard.press('Escape');
        await openTandem(page);
        await disclosure(page);
        await nextResult(page, () => page.locator('#tandem-study-file').setInputFiles(saved.target));
        assert.deepEqual((await state(page)).result, initial.result, name + ' reopened same geometry');
        assert.deepEqual((await state(page)).document, initial.document, name + ' main frame unchanged');
        const boom = page.locator('#tandem-layout input').nth(0);
        const z = page.locator('#tandem-layout input').nth(1);
        await boom.fill('0');
        assert.equal(await page.locator('#tandem-study-save').isDisabled(), true);
        assert.equal(await page.locator('#tandem-build').isDisabled(), true);
        await page.locator('#tandem-calculate').click();
        assert.equal(await boom.evaluate(n => n.validity.rangeUnderflow), true);
        await boom.fill('805'); await z.fill('27');
        await nextResult(page, () => page.locator('#tandem-calculate').click());
        const shifted = await save(page, name + '-shifted');
        assert.equal(shifted.study.configuration.boom_x_mm,805);
        assert.equal(shifted.study.configuration.stoker_bb_z_mm,27);
        await nextResult(page, () => page.locator('#tandem-study-file').setInputFiles(shifted.target));
        assert.equal(await boom.inputValue(),'805'); assert.equal(await z.inputValue(),'27');
        await page.screenshot({path:path.join(out, name + '-reopened.png')});
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
        assert.equal(overflow,false,name + ' page fits');
        log.push({name, save:true, reopen:true, shiftedReopen:true, invalidRecovery:true,
          members:initial.result.members.length, connectivity:initial.result.frame_connectivity});
        await page.keyboard.press('Escape');
      }
      // Curved captain tube is outside the nominal CAD profile: a drawing
      // still exists, but neither save nor build may become enabled.
      const frame = JSON.parse(await fs.readFile(path.join(root,'examples/tandem-reference-frame.json'),'utf8'));
      frame.geometry.seat_bend_offset = 10;
      await page.locator('#file').setInputFiles({name:'unsupported-tandem.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(frame))});
      await page.waitForFunction(() => window.tandemQA.document?.geometry.seat_bend_offset === 10);
      await page.waitForFunction(() => !document.querySelector('#save').disabled);
      await openTandem(page);
      assert.equal((await state(page)).result.frame_connectivity,null);
      assert.equal(await page.locator('#tandem-study-save').isDisabled(),true);
      assert.equal(await page.locator('#tandem-build').isDisabled(),true);
      await page.screenshot({path:path.join(out,`unsupported-${viewport.width}.png`)});
      log.push({name:`unsupported-${viewport.width}`, saveDisabled:true, buildDisabled:true});
      await page.close();
    }
    assert.deepEqual(errors,[]);
    console.log('OK tandem wizard: four variants save/reopen, shifted stations, invalid recovery and unsupported guards at 1366, 844, 390 and 720 px');
  } finally {
    await fs.writeFile(path.join(out,'browser-results.json'),JSON.stringify({log,errors},null,2));
    await browser.close();
  }
}
run().catch(e => {console.error(e);process.exitCode=1;});
