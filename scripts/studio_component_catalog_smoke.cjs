#!/usr/bin/env node
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const baseline = process.env.BIKECRAFT_BEFORE_COMMIT;
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const fixture = Buffer.from(execFileSync(python, ['-c', [
  "import json",
  "from bikecraft import native_runtime as core",
  "doc = core.run('project.new', {'preset':'road'})['document']",
  "for group in ('front_end', 'seating', 'drivetrain', 'brakes'):",
  "    changes = {'front': {'mount_family':'flat_mount', 'adapter':True}} if group == 'brakes' else {}",
  "    doc = core.run('assembly.' + group, {'document':doc, 'changes':changes})['document']",
  "print(json.dumps(doc))",
].join('\n')]));

const parts = [
  ['stem', 'FSA', 'Omega', '100 mm · +6°', ['front_end', 'stem_length_mm'], 100],
  ['headset', 'Ritchey', 'Comp Integrated IS', 'IS42/30', ['front_end','upper_headset_stack_mm'], 6],
  ['wheels', 'Shimano', 'HB-TC500-12', '12 × 100 mm', ['wheels','front','axle_diameter_mm'], 12],
  ['fork', 'Columbus', 'Futura Disc', '45 mm', ['frame','geometry','fork_length'], 368],
  ['cockpit', 'Ritchey', 'Comp VentureMax', '440 mm', ['front_end','drop_width_mm'], 440],
  ['seatpost', 'FSA', 'Gossamer', '27.2 × 350 mm', ['seating','post_setback_mm'], 20],
  ['drivetrain', 'FSA', 'Gossamer Pro AGX+ 2×', '46/30T · 172.5 mm', ['drivetrain','crank_length_mm'], 172.5],
];

async function exercise(browser, viewport) {
  const page = await browser.newPage({viewport, locale:'en-GB', hasTouch:viewport.width === 844,
    deviceScaleFactor: artifacts ? Math.ceil(Math.max(1650/viewport.width, 962/viewport.height)) : 1});
  const errors = [];
  let sequence = 0;
  let activePanel;
  const picture = async name => {
    if (artifacts) await page.screenshot({path:path.join(artifacts, `${viewport.width}x${viewport.height}-${String(++sequence).padStart(3,'0')}-${name}.png`)});
  };
  page.on('pageerror', error => errors.push(error.message));
  page.on('dialog', dialog => dialog.accept());
  await page.addInitScript(() => {
    document.addEventListener("bikecraft:preview", event => {
      window.catalogDocument = event.detail.document;
    });
  });
  const save = page.locator('#save');
  const picker = id => page.locator(`#panel-${id} .component-catalog`);
  const summary = id => page.locator(`#panel-${id} > summary`);
  const doc = () => page.evaluate(() => window.catalogDocument);
  const see = async (keys, value) => {
    await page.waitForFunction(({keys,value}) => JSON.stringify(keys.reduce((obj,key) => obj?.[key], window.catalogDocument)) === JSON.stringify(value), {keys,value}, {timeout:12000});
    await save.waitFor();
  };
  async function upload(buffer) {
    await page.locator('#save:enabled').waitFor({timeout:45000});
    await page.locator('#file').setInputFiles({name:"catalog-bike.json", mimeType:"application/json", buffer});
    await page.waitForFunction(() => window.catalogDocument?.drivetrain && !document.querySelector('#save').disabled);
  }
  async function open(id) {
    if (activePanel) {
      await summary(activePanel).press('Enter');
      await picture(activePanel + '-closed');
    }
    await summary(id).press('Enter');
    activePanel = id;
    await picture(id + '-panel');
    const root = picker(id);
    if (await root.getAttribute('open') === null) await root.locator('summary').press('Enter');
    await picture(id + '-picker');
    return root;
  }
  async function select(root, brand, model, variant) {
    const controls = root.locator('select');
    const [vendor, product, version] = await controls.count() === 4
      ? [controls.nth(1), controls.nth(2), controls.nth(3)] : [controls.nth(0), controls.nth(1), controls.nth(2)];
    await vendor.selectOption({label:brand});
    await picture('vendor');
    await product.selectOption({label:model});
    await picture('model');
    await version.selectOption({label:variant});
    await picture('variant');
    await version.focus();
    await page.keyboard.press('Tab');
    const control = root.locator('button[data-l10n="catalogPreset.apply"]');
    assert.ok(await control.isEnabled(), 'Chosen variant must enable Apply');
    assert.ok(await control.evaluate(node => document.activeElement === node), 'Tab from Variant must focus Apply');
    await page.keyboard.press('Enter');
  }
  try {
    if (baseline) {
      const clean = [];
      for (const name of ['studio.js','studio.css']) {
        clean.push([name, execFileSync('git', ['show', `${baseline}:src/bikecraft/studio_assets/${name}`])]);
      }
      for (const [name, body] of clean) await page.route('**/' + name, route => route.fulfill({
        body, contentType:name.endsWith('js') ? "text/javascript" : "text/css",
      }));
      await page.goto(base);
      await save.waitFor({state:'visible'});
      await upload(fixture);
      await picture('baseline-project');
      await summary('stem').press('Enter');
      await picture('baseline-stem');
      for (const [name] of clean) await page.unroute('**/' + name);
    }
    await page.goto(base);
    if (await summary('stem').locator('..').getAttribute('open') !== null) await summary('stem').press('Enter');
    await upload(fixture);
    assert.equal((await doc()).component_presets, undefined);
    await picture('mounted-project');
    for (const [panel, brand, model, variant, keys, value] of parts) {
      const root = await open(panel);
      if (panel === 'stem') {
        const vendor = root.locator('select').first();
        await vendor.selectOption('Ritchey');
        await picture('ritchey-vendor');
        let count = 0;
        for (const model of await root.locator('select').nth(1).locator('option').evaluateAll(options =>
          options.map(option => option.value).filter(Boolean))) {
          await root.locator('select').nth(1).selectOption(model);
          await picture('ritchey-model');
          count += await root.locator('select').nth(2).locator('option').count() - 1;
        }
        assert.equal(count, 37);
      }
      await select(root, brand, model, variant);
      await see(keys, value);
      await picture(panel + '-applied');
      if (panel === 'drivetrain') {
        await root.locator('select').first().selectOption('cassette');
        await picture('cassette-slot');
        await select(root, 'SRAM', 'XPLR XG-1251', '10–44T');
        await see(['drivetrain','cassette','11','teeth'], 44);
        await picture('cassette-applied');
      }
    }
    const brakes = await open('brakes');
    let rotorCount = 0;
    for (const brand of ['Shimano', 'SRAM']) {
      await brakes.locator('select').nth(1).selectOption(brand);
      await picture('rotor-vendor');
      const models = brakes.locator('select').nth(2);
      for (const model of await models.locator('option').evaluateAll(options =>
        options.map(option => option.value).filter(Boolean))) {
        await models.selectOption(model);
        await picture('rotor-model');
        rotorCount += await brakes.locator('select').nth(3).locator('option').count() - 1;
      }
    }
    assert.equal(rotorCount, 27);
    await select(brakes, 'Shimano', 'RT-6B750', '200 mm');
    await brakes.getByRole('alert').filter({hasText:/mozzo|hub|Nabe|buje|moyeu|cubo/i}).waitFor();
    await picture('rotor-refused');
    await select(brakes, 'SRAM', 'Paceline X', '160 mm · Center Lock');
    await see(['brakes','front','rotor_thickness_mm'], 1.85);
    await picture('rotor-applied');
    await brakes.locator('select').first().selectOption('caliper_front');
    await picture('caliper-slot');
    await select(brakes, 'Shimano', 'GRX BR-RX820', 'Flat Mount');
    await see(['component_presets','caliper_front','id'], 'shimano-br-rx820');
    await picture('caliper-applied');
    assert.equal((await doc()).brakes.front.mount_family, 'flat_mount');

    const stem = await open('stem');
    const length = page.locator('#front-end-stem_length_mm');
    await length.fill('105');
    await length.press('Tab');
    await see(['front_end','stem_length_mm'], 105);
    await stem.locator('button[data-l10n="catalogPreset.restore"]').waitFor({state:'visible'});
    await picture('stem-edited');
    await stem.locator('summary').press('Enter');
    assert.match(await stem.locator('summary small').textContent(), /modificat|modified/i);
    await picture('stem-mismatch-collapsed');
    await stem.locator('summary').press('Enter');
    await picture('stem-mismatch-expanded');

    const [download] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
    await picture('downloaded');
    const exported = await fs.readFile(await download.path());
    const saved = JSON.parse(exported);
    assert.equal(saved.component_presets.stem.model, 'Omega');
    assert.equal(saved.component_presets.stem.variant, '100 mm · +6°');
    assert.equal(saved.component_presets.stem.parameters.stem_length_mm, 100);
    assert.equal(saved.front_end.stem_length_mm, 105);
    // Simulate removal in a newer edition of the catalog. The current values
    // and the Restore action must come from the saved project.
    await page.route(/\/api\/project$|\/static-demo-config\.json$/, async route => {
      const response = await route.fetch();
      const json = await response.json();
      const catalog = (json.bootstrap ?? json).catalog_references;
      catalog.components = catalog.components.filter(row => row.id !== 'fsa-omega-stem-100');
      await route.fulfill({response, json});
    });
    await page.reload();
    await upload(exported);
    if (await summary('stem').locator('..').getAttribute('open') === null) await summary('stem').press('Enter');
    if (await stem.getAttribute('open') === null) await stem.locator('summary').press('Enter');
    await see(['front_end','stem_length_mm'], 105);
    await stem.locator('button[data-l10n="catalogPreset.restore"]').waitFor({state:'visible'});
    await picture('reopened-after-catalog-change');
    await stem.locator('button[data-l10n="catalogPreset.restore"]').press('Enter');
    await see(['front_end','stem_length_mm'], 100);
    assert.equal((await doc()).component_presets.stem.id, 'fsa-omega-stem-100');
    await picture('restored');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
  } catch (error) {
    console.error({errors, status:await page.locator('#status').textContent(), alerts:await page.locator('.component-catalog [role=alert]').allTextContents()});
    await picture('failed');
    throw error;
  } finally {
    await page.close();
  }
}

(async () => {
  if (artifacts) await fs.mkdir(artifacts, {recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const viewport of [{width:1366,height:768}, {width:844,height:390}]) {
      await exercise(browser, viewport);
      console.log(`Component catalog passed at ${viewport.width} × ${viewport.height}.`);
    }
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
