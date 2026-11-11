#!/usr/bin/env node
// Browser proof for the Studio bike wizard: toolbar and dock entries, Topologia first in the dock,
// use → topology → rider → posture → review, cancel without changes, minivelo wheels,
// unavailable uses, tandem/long-john handover to the separate studies, keyboard and 390 px layout.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const root = path.resolve(__dirname, '..');
const RIDER = {thigh_mm: 460, shank_mm: 440, torso_mm: 500, upper_arm_mm: 320, forearm_mm: 300};

async function observe(page) {
  await page.addInitScript(() => {
    window.__wizardQA = {sequence: 0, transactions: 0, document: null, wizard: []};
    document.addEventListener('bikecraft:preview', ({detail}) => {
      window.__wizardQA.sequence++;
      window.__wizardQA.document = detail.document;
    });
    const Native = window.Worker;
    window.Worker = class extends Native {
      postMessage(packet, ...rest) {
        if (packet.payload?.operation === 'project.geometry') window.__wizardQA.transactions++;
        return super.postMessage(packet, ...rest);
      }
    };
  });
}
const read = page => page.evaluate(() => structuredClone(window.__wizardQA));
async function ready(page) { await page.waitForFunction(() => !document.querySelector('#save').disabled); }
async function edit(page, action) {
  const before = await read(page);
  await action();
  await page.waitForFunction(n => window.__wizardQA.sequence > n, before.sequence);
  await ready(page);
  return (await read(page)).document;
}
async function closeAll(page) {
  for (;;) {
    const header = page.locator('.inspector-section[open].palette-front > summary');
    if (!await header.count()) return;
    await header.click();
    await page.waitForFunction(() => !document.querySelector('.inspector-section[open]') || document.querySelector('.inspector-section[open].palette-front'));
  }
}
async function load(page) {
  await closeAll(page);
  return edit(page, () => page.locator('#file').setInputFiles(path.join(root, 'tests/fixtures/core_contract/v1/road.json')));
}
async function sentinel(page) {
  await closeAll(page);
  await page.locator('#panel-geometry > summary').click();
  const field = page.locator('#field-reach');
  const value = Number(await field.inputValue()) + 2;
  const document = await edit(page, () => field.fill(String(value)));
  await closeAll(page);
  return document;
}
const dialog = page => page.locator('#bike-wizard');
async function step(page, name) {
  await page.locator(`#bike-wizard-${name}`).waitFor({state: 'visible'});
  await page.waitForFunction(() => !document.querySelector('#bike-wizard-form').hasAttribute('aria-busy'));
}
async function next(page, name) {
  await page.locator('#bike-wizard-next').click();
  await step(page, name);
}
async function capture(page, label, name) {
  await page.screenshot({path: path.join(artifacts, `bike-wizard-${name}-${label}.png`)});
}
async function noOverflow(page, label) {
  const layout = await dialog(page).evaluate(e => {
    const r = e.getBoundingClientRect();
    return {left: r.left, right: r.right, w: innerWidth, page: document.documentElement.scrollWidth > innerWidth,
      inner: e.scrollWidth > e.clientWidth + 1};
  });
  assert.ok(layout.left >= 0 && layout.right <= layout.w + 1 && !layout.page && !layout.inner, label + ' ' + JSON.stringify(layout));
}
async function language(page, locale) {
  await page.locator('#open-preferences').click();
  await page.locator('#preferences-ui-language').selectOption(locale);
  await page.locator('#preferences-save').click();
  await page.locator('#preferences-dialog').waitFor({state: 'hidden'});
}

async function exercise(page, label) {
  await observe(page);
  const errors = [], confirms = [];
  page.on('pageerror', e => { errors.push(e.message); console.error('PAGEERROR', e.message); });
  page.on('dialog', d => { confirms.push(d.message()); d.type() === 'confirm' ? d.accept() : d.dismiss(); });
  await page.goto(url); await ready(page);

  // Dock: Topologia first and no wizard entry; the wizard opens only from the toolbar, next to Nuovo.
  const dock = await page.$$eval('#inspector-launchers > .launcher-slot', slots => slots.map(slot =>
    slot.querySelector('details.inspector-section')?.id ?? slot.firstElementChild?.id ?? 'unknown'));
  assert.deepEqual(dock, ['panel-topology', 'panel-geometry', 'panel-tubes', 'panel-wheels', 'panel-cockpit',
    'panel-seating', 'panel-drivetrain', 'panel-mass', 'panel-rider', 'panel-project'], 'dock order');
  assert.equal(await page.locator('#inspector-launchers button.launcher-tile, #dock-bike-wizard').count(), 0, 'no dock wizard');
  assert.equal(await page.locator('.project .actions > #new + #open-bike-wizard').count(), 1, 'toolbar entry beside Nuovo');

  // 1. Full walk, then Cancel: document, history and transactions are untouched.
  await load(page);
  const base = (await read(page)).document;
  const edited = await sentinel(page);
  const before = await read(page);
  await page.locator('#open-bike-wizard').focus();
  await page.keyboard.press('Enter');
  await step(page, 'use');
  assert.equal(await page.locator('#bike-wizard-step').evaluate(e => e === document.activeElement), true, 'focus on step');
  for (const use of ['longtail', 'folding']) {
    const input = page.locator(`input[name="bike-use"][value="${use}"]`);
    assert.equal(await input.isDisabled(), true, use + ' unavailable');
    const reason = await input.locator('xpath=..').innerText();
    assert.match(reason, /Non disponibile/, use + ' reason');
  }
  await page.locator('input[name="bike-use"][value="city"]').check();
  await page.locator('#bike-wizard-name').fill('Città QA');
  await capture(page, label, 'use');
  await next(page, 'topology');
  assert.equal(await page.locator('input[name="bike-topology"][value="step-through"]').isChecked(), true, 'city proposes step-through');
  await page.locator('input[name="bike-topology"][value="mixte"]').check();
  await next(page, 'rider');
  await page.locator('#bike-wizard-thigh_mm').fill('460');
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-error').waitFor({state: 'visible'});
  assert.match(await page.locator('#bike-wizard-error').innerText(), /cinque/);
  assert.equal(await page.locator('#bike-wizard-shank_mm').evaluate(e => e === document.activeElement), true, 'focus on missing measurement');
  assert.equal(await page.locator('#bike-wizard-rider').isVisible(), true, 'partial rider does not advance');
  for (const [key, value] of Object.entries(RIDER)) await page.locator('#bike-wizard-' + key).fill(String(value));
  await next(page, 'posture');
  assert.equal(await page.locator('input[name="bike-posture"][value="upright"]').isChecked(), true, 'city proposes upright');
  await page.locator('input[name="bike-posture"][value="endurance"]').check();
  await next(page, 'review');
  const summary = await page.locator('#bike-wizard-summary').innerText();
  for (const expected of ['Città QA', 'Passeggio e città', 'Mixte', 'Endurance', '460']) assert.ok(summary.includes(expected), expected);
  await capture(page, label, 'review');
  await noOverflow(page, 'review');
  // Back keeps the recorded answers.
  await page.locator('#bike-wizard-back').click(); await step(page, 'posture');
  assert.equal(await page.locator('input[name="bike-posture"][value="endurance"]').isChecked(), true);
  await next(page, 'review');
  await page.locator('#bike-wizard-cancel').click();
  await dialog(page).waitFor({state: 'hidden'});
  const after = await read(page);
  assert.deepEqual(after.document, edited, 'Cancel leaves the project unchanged');
  assert.equal(after.transactions, before.transactions, 'no core transaction while the wizard is open');
  assert.equal(after.sequence, before.sequence, 'no preview while the wizard is open');
  assert.equal(await page.locator('#open-bike-wizard').evaluate(e => e === document.activeElement), true, 'focus returns to the entry');
  assert.equal(await page.locator('#project-state').isVisible(), true, 'unsaved state kept');
  assert.deepEqual(await edit(page, () => page.locator('#undo-edit').click()), base, 'history intact after Cancel');
  await edit(page, () => page.locator('#redo-edit').click());

  // 2. Esc also cancels without changes and gives focus back to the toolbar entry.
  await page.locator('#open-bike-wizard').click();
  await step(page, 'use');
  await page.locator('input[name="bike-use"][value="road"]').check();
  await next(page, 'topology');
  await page.keyboard.press('Escape');
  await dialog(page).waitFor({state: 'hidden'});
  assert.deepEqual((await read(page)).document, edited, 'Esc leaves the project unchanged');
  assert.equal(await page.locator('#open-bike-wizard').evaluate(e => e === document.activeElement), true);

  // 3. Minivelo 451 by keyboard: confirmation replaces the project only after the review.
  await page.locator('#open-bike-wizard').click();
  await step(page, 'use');
  await page.locator('input[name="bike-use"][value="minivelo"]').check();
  await page.locator('#bike-wizard-minivelo').waitFor({state: 'visible'});
  assert.match(await page.locator('#bike-wizard-minivelo').innerText(), /non è una bici pieghevole/);
  await page.locator('input[name="bike-wheel"][value="451"]').check();
  await next(page, 'topology'); await next(page, 'rider'); await next(page, 'posture'); await next(page, 'review');
  assert.equal(await page.locator('#bike-wizard-review-minivelo').isVisible(), true);
  assert.ok((await page.locator('#bike-wizard-summary').innerText()).includes('451 mm'));
  assert.equal(await page.locator('#bike-wizard-discard').isVisible(), true, 'discard notice for unsaved project');
  const confirmsBefore = confirms.length;
  const minivelo = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  await dialog(page).waitFor({state: 'hidden'});
  assert.equal(confirms.length, confirmsBefore + 1, 'explicit discard confirmation');
  const geometry = (minivelo.frame ?? minivelo).geometry;
  assert.equal(geometry.front_bsd, 451); assert.equal(geometry.rear_bsd, 451);
  assert.equal(minivelo.assembly_version, undefined, 'defaults keep a frame');
  assert.equal(await page.locator('#open-bike-wizard').evaluate(e => e === document.activeElement), true, 'focus returns after confirm');

  // 4. City with rider: topology and rider are in the confirmed project.
  await page.locator('#open-bike-wizard').click(); await step(page, 'use');
  await page.locator('input[name="bike-use"][value="city"]').check();
  await next(page, 'topology'); await next(page, 'rider');
  for (const [key, value] of Object.entries(RIDER)) await page.locator('#bike-wizard-' + key).fill(String(value));
  await next(page, 'posture'); await next(page, 'review');
  const city = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.equal(city.frame.geometry.topology.omit_top_tube, true);
  for (const [key, value] of Object.entries(RIDER)) assert.equal(city.rider[key], value);
  assert.equal(city.rider.torso_deg, 65);

  // 5. Tandem and long-john: base frame, then the separate study opens; rider steps are skipped.
  for (const [use, study] of [['tandem', '#tandem-dialog'], ['long_john', '#bakfiets-dialog']]) {
    await page.locator('#open-bike-wizard').click(); await step(page, 'use');
    await page.locator(`input[name="bike-use"][value="${use}"]`).check();
    await page.locator('#bike-wizard-special').waitFor({state: 'visible'});
    await next(page, 'topology');
    await next(page, 'review');
    assert.equal(await page.locator('#bike-wizard-progress li').count(), 3, use + ' skips rider and posture');
    assert.equal(await page.locator('#bike-wizard-review-study').isVisible(), true);
    const frame = await edit(page, () => page.locator('#bike-wizard-confirm').click());
    assert.equal(frame.assembly_version, undefined, use + ' base is a frame');
    await page.locator(study).waitFor({state: 'visible'});
    await capture(page, label, use);
    await page.keyboard.press('Escape');
    await page.locator(study).waitFor({state: 'hidden'});
    await closeAll(page);
  }

  // 6. Six languages: no raw keys in any step.
  for (const locale of ['en', 'de', 'es', 'fr', 'pt', 'it']) {
    await language(page, locale);
    await page.locator('#open-bike-wizard').click(); await step(page, 'use');
    for (const name of ['topology', 'rider', 'posture', 'review']) {
      const copy = await dialog(page).innerText();
      assert.ok(!/bikeWizard\.|topology\.preset\./.test(copy), locale + ' ' + copy.slice(0, 200));
      await next(page, name);
    }
    assert.ok(!/bikeWizard\./.test(await dialog(page).innerText()), locale + ' review');
    await page.locator('#bike-wizard-cancel').click(); await dialog(page).waitFor({state: 'hidden'});
  }
  assert.deepEqual(errors, []);
}

module.exports = {exercise};
if (require.main === module) (async () => {
  await fs.mkdir(artifacts, {recursive: true});
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 390, 844], ['reflow', 720, 500]]) {
      const page = await browser.newPage({viewport: {width, height}, hasTouch: label === 'mobile'});
      try { await exercise(page, label); console.log(`PASS bike wizard ${label}`); } finally { await page.close(); }
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
