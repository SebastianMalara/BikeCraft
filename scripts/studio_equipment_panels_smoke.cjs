#!/usr/bin/env node
// Exercise the canonical editor transactions and the read-only load report in the component cards.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const {addDefaultDrivetrain} = require('./studio_smoke_input.cjs');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/assembly_flat.json');
const cards = ['accessories', 'mass', 'rider', 'project'];
const languageLabels = {
  it: ['Borracce e accessori', 'Progetto e libreria'], en: ['Bottles and accessories', 'Project and library'],
  de: ['Trinkflaschen und Zubehör', 'Projekt und Bibliothek'], es: ['Bidones y accesorios', 'Proyecto y biblioteca'],
  fr: ['Bidons et accessoires', 'Projet et bibliothèque'], pt: ['Bidões e acessórios', 'Projeto e biblioteca'],
};

async function exercise(browser, width, height) {
  const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
  const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}, deviceScaleFactor, bypassCSP: true});
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.addInitScript(() => {
    document.addEventListener('bikecraft:preview', ({detail}) => { window.equipmentDocument = detail.document; });
  });
  const item = selector => page.locator(selector);
  const press = selector => item(selector).press('Enter');
  const snapshot = name => page.screenshot({path:path.join(artifacts, `equipment-${width}x${height}-${name}.png`)});
  async function closeCard() {
    const summary = item('.palette-front[open] > summary');
    if (await summary.count()) await summary.press('Enter');
  }
  async function openCard(name) {
    await closeCard();
    await press('#panel-' + name + ' > summary');
    await item('#panel-' + name + '.palette-front[open]').waitFor();
  }
  async function pair(scope, field) {
    const mark = item(scope + ' [data-for="' + field + '"]');
    // Scrolling a field into view can put a different measure under a stationary pointer.
    await page.mouse.move(0, 0);
    await mark.press('Enter');
    assert.equal(await page.evaluate(() => document.activeElement.id), field, field + ' focus');
    assert.ok(await mark.evaluate(el => el.classList.contains('measure-active')), field + ' highlight');
    await item('#' + field).hover();
    assert.ok(await mark.evaluate(el => el.classList.contains('measure-active')), field + ' hover');
    const letter = await mark.locator('text').textContent();
    assert.match(letter, /^[A-Z]+$/);
    assert.equal(await item('#' + field).evaluate(el => el.labels[0].querySelector('.measure-letter').textContent), letter);
  }
  async function checkLayout(name) {
    const panel = item('#panel-' + name);
    const bounds = await panel.boundingBox();
    const layout = await panel.getAttribute('data-panel-layout');
    const expectWide = width >= 900 && name !== 'project';
    assert.equal(layout, expectWide ? 'wide' : 'tall', name + ' layout');
    assert.ok((expectWide ? bounds.width > 420 : bounds.width <= 420) && bounds.x >= 0 && bounds.x + bounds.width <= width + 1);
    assert.ok(await panel.locator(':scope > .section-content').evaluate(el => el.scrollWidth <= el.clientWidth + 1));
  }
  try {
    await page.goto(base);
    await item('#save:enabled').waitFor();
    await item('#file').setInputFiles(fixture);
    await page.waitForFunction(() => window.equipmentDocument?.wheels);
    await snapshot('inizio');
    const axe = process.env.BIKECRAFT_AXE_PATH;
    if (axe) await page.addScriptTag({path:axe});
    for (const name of cards) {
      await openCard(name);
      if (name === 'mass') {
        if (await item('#attach-mass').isVisible()) await press('#attach-mass');
        await item('#mass-details:not([hidden])').waitFor();
      }
      await checkLayout(name);
      await snapshot(name);
      if (axe) {
        const problems = await page.evaluate(async id => (await window.axe.run('#panel-' + id, {
          runOnly: {type:'tag', values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']},
        })).violations.map(v => [v.id, v.nodes.map(n => n.target)]), name);
        assert.deepEqual(problems, [], name);
      }
      await closeCard();
      await press('#open-studio-tasks');
      const task = item('#studio-tasks-dialog[open] [data-studio-task="panel-' + name + '"]');
      await task.waitFor();
      await task.press('Enter');
      await item('#panel-' + name + '.palette-front[open]').waitFor();
      if (name === 'rider') {
        const study = item('#rider-dialog[open]');
        await study.waitFor();
        await snapshot('rider-reopened');
        // A native close notification from the previous study can arrive late.
        // The check below covers the other path: the palette closed from its
        // summary and reopened before the browser delivers that event.
        await study.dispatchEvent('close');
        assert.ok(await study.isVisible(), 'A previous close must not dismiss the reopened Rider study');
        assert.ok(await item('#panel-rider.palette-front[open]').isVisible());
        await snapshot('rider-after-late-close');
      }
    }

    await openCard('rider');
    await item('#rider-dialog[open]').waitFor();
    const riderStayedOpen = await page.evaluate(async () => {
      const panel = document.querySelector('#panel-rider');
      const dialog = document.querySelector('#rider-dialog');
      // Reopen through the real task before the browser delivers the previous dialog's close event.
      const reopen = new MutationObserver(() => {
        if (dialog.open) return;
        reopen.disconnect();
        document.querySelector('#open-studio-tasks').click();
        document.querySelector('[data-studio-task="panel-rider"]').click();
      });
      reopen.observe(dialog, {attributeFilter: ['open']});
      const closed = new Promise(resolve => dialog.addEventListener('close', resolve, {once: true}));
      panel.querySelector('summary').click();
      await closed;
      return panel.open && panel.classList.contains('palette-front');
    });
    assert.equal(riderStayedOpen, true, 'A deferred close must leave the reopened Rider palette open');
    await item('#rider-dialog[open]').waitFor();
    await snapshot('rider-reopened-before-close-event');

    await openCard('accessories');
    await pair('#panel-accessories', 'accessory-distance_mm');
    await item('#accessory-dialog [name="equipment"]').selectOption('bosses');
    await item('#accessory-dialog [data-for="accessory-bottle_height_mm"]').waitFor({state:'hidden'});
    await item('#accessory-dialog [name="equipment"]').selectOption('bottle');
    await pair('#accessory-dialog', 'accessory-bottle_height_mm');
    await item('#accessory-distance_mm').fill('2000');
    await press('#accessory-save');
    await item('#accessory-error:not([hidden])').waitFor();
    await snapshot('attacco-errore');
    await item('#accessory-distance_mm').fill('140');
    await press('#accessory-save');
    await item('#accessory-dialog').waitFor({state:'hidden'});
    await closeCard();
    await item('#drawing [data-accessory]').first().click();
    await press('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]');
    await item('#panel-accessories.palette-front[open]').waitFor();
    assert.equal(await item('#accessory-distance_mm').inputValue(), '140');
    await press('#accessory-close');
    for (const [entry, editor, field] of [
      ['rack-open','rack','deck_length_mm'], ['pump-open','pump','extended_length_mm'],
      ['fender-front','fender','inner_width_mm'], ['fender-rear','fender','start_deg'],
    ]) {
      await press('#' + entry);
      await pair('#' + editor + '-dialog', editor + '-' + field);
      if (editor === 'rack') {
        await press('#rack-save');
        await item('#rack-dialog').waitFor({state:'hidden'});
      } else await press('#' + editor + '-close');
    }

    await press('#cable-panel > summary');
    for (const [entry, editor, field] of [
      ['cable-guide-new','cable-guide','length_mm'], ['cable-route-new','cable-route','bend_radius_mm'],
    ]) {
      await press('#' + entry);
      await pair('#' + editor + '-dialog', editor + '-' + field);
      await press('#' + editor + '-dialog [data-cable-close]');
    }
    await press('#cargo-panel > summary');
    await press('#panniers-panel > summary');
    for (const [editor, field] of [
      ['frame-bag','width_mm'], ['rack-load','height_mm'], ['pannier-left','width_mm'], ['pannier-right','rail_gap_mm'],
    ]) {
      await press('#' + editor + '-open');
      await pair('#' + editor + '-dialog', editor + '-' + field);
      await press('#' + editor + '-dialog [data-cargo-close]');
    }
    await openCard('mass');
    for (const field of ['load-combined','load-frontReaction','load-rearReaction']) await pair('#mass-panel', field);
    await press('#edit-mass');
    await press('#mass-center-details > summary');
    await item('#mass-center-basis').selectOption('declared');
    await pair('#mass-editor', 'mass-center-z');
    await press('#cancel-mass-edit');
    await openCard('drivetrain');
    await addDefaultDrivetrain(page);
    await page.waitForFunction(() => window.equipmentDocument.drivetrain);
    await openCard('rider');
    for (const [side, mounting] of [['left','clipless'],['right','platform']]) {
      await press('#shoe-' + side + ' > summary');
      await item('#shoe-' + side + '-mounting').selectOption(mounting);
      await page.waitForFunction(([side, mounting]) => window.equipmentDocument.drivetrain.pedal_fit?.[side]?.mounting === mounting, [side, mounting]);
      await pair('#shoe-' + side, 'shoe-' + side + (side === 'left' ? '-cleat_stack_mm' : '-length_mm'));
    }
    await item('#shoe-right-reference').selectOption('heel');
    await page.waitForFunction(() => window.equipmentDocument.drivetrain.pedal_fit.right.fore_aft_reference === 'heel');
    const referenceMark = item('#shoe-right [data-for="shoe-right-fore_aft_mm"]');
    const referenceLabel = await item('#shoe-right-fore_aft_mm').evaluate(el => el.labels[0].querySelector('[data-l10n]').textContent);
    assert.ok((await referenceMark.getAttribute('aria-label')).includes(referenceLabel));
    await pair('#panel-rider', 'rider-profile-inseam_mm');
    await item('#rider-profile-inseam_mm').fill('832');
    await press('#rider-profile-save');
    await page.waitForFunction(() => window.equipmentDocument.rider?.body_measurements?.inseam_mm === 832);
    await press('#undo-edit');
    await page.waitForFunction(() => !window.equipmentDocument.rider?.body_measurements?.inseam_mm);
    await press('#redo-edit');
    await page.waitForFunction(() => window.equipmentDocument.rider?.body_measurements?.inseam_mm === 832);
    await openCard('project');
    await press('#open-component-library');
    await item('#component-library[open] #close-component-library:enabled').waitFor();
    await press('#close-component-library');
    await item('#component-library').waitFor({state:'hidden'});
    await item('#save:enabled').waitFor();
    const expected = await page.evaluate(() => window.equipmentDocument);
    const [file] = await Promise.all([page.waitForEvent('download'), press('#save')]);
    const bytes = await fs.readFile(await file.path());
    assert.deepEqual(JSON.parse(bytes), expected);
    await item('#file').setInputFiles(fixture);
    await page.waitForFunction(() => !window.equipmentDocument.rider?.body_measurements?.inseam_mm);
    await item('#file').setInputFiles({name:'equipment.json', mimeType:'application/json', buffer:bytes});
    await page.waitForFunction(() => window.equipmentDocument.rider?.body_measurements?.inseam_mm === 832);
    assert.deepEqual(await page.evaluate(() => window.equipmentDocument), expected);
    for (const [language, [accessories, project]] of Object.entries(languageLabels)) {
      await press('#open-preferences');
      await item('#preferences-ui-language').selectOption(language);
      await press('#preferences-save');
      for (const [name, title] of [['accessories',accessories],['project',project]]) {
        await openCard(name);
        assert.equal(await item('#panel-' + name + ' > summary').getAttribute('title'), title);
      }
      for (const [name, field] of [['mass','load-combined'],['rider','rider-profile-height_mm']]) {
        await openCard(name);
        const mark = item('#panel-' + name + ' [data-for="' + field + '"]');
        assert.ok((await mark.getAttribute('aria-label')).includes('A'));
      }
    }
    assert.deepEqual(errors, []);
    console.log('PASS equipment cards', width, height);
  } finally { await page.close(); }
}

(async () => {
  await fs.mkdir(artifacts, {recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [width,height] of [[1366,768],[844,390],[390,844],[1650,962]]) await exercise(browser, width, height);
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
