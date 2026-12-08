#!/usr/bin/env node
// Browser proof for the Studio bike wizard: toolbar and dock entries, Topologia first in the dock,
// use → topology → rider → posture → review, cancel without changes, minivelo wheels,
// unavailable uses, materialized special frames, keyboard and 390 px layout.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const root = path.resolve(__dirname, '..');
const RIDER = {thigh_mm: 460, shank_mm: 440, torso_mm: 500, upper_arm_mm: 320, forearm_mm: 300};
const BODY = {inseam_mm: 842, foot_mm: 271};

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
  const dock = await page.$$eval('#inspector-launchers > .launcher-group > .launcher-slot', slots => slots.map(slot =>
    slot.querySelector('details.inspector-section')?.id ?? slot.firstElementChild?.id ?? 'unknown'));
  assert.deepEqual(dock, [
    'panel-topology', 'panel-geometry', 'panel-tubes', 'panel-seat-stays', 'panel-chain-stays',
    'panel-fork', 'panel-headset', 'panel-stem', 'panel-cockpit', 'panel-seating', 'panel-seatpost',
    'panel-wheels', 'panel-drivetrain', 'panel-brakes', 'panel-accessories', 'panel-mass', 'panel-rider', 'panel-project',
  ], 'dock order');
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
  for (const use of ['folding']) {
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
  // Body fields are first, each with its method and the BikeCraft protocol note; the avatar is advanced.
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm').inputValue(), '', 'new project starts without a profile');
  assert.match(await page.locator('#bike-wizard-rider .protocol-note').innerText(), /protocollo BikeCraft v1, da validare/);
  assert.match(await page.locator('#bike-wizard-body-foot_mm-method').innerText(), /dito più lungo/);
  assert.equal(await page.locator('#bike-wizard-avatar').getAttribute('open'), null, 'avatar is an advanced detail');
  for (const [key, value] of Object.entries(BODY)) await page.locator('#bike-wizard-body-' + key).fill(String(value));
  await page.locator('#bike-wizard-avatar > summary').click();
  assert.match(await page.locator('#bike-wizard-avatar').innerText(), /Non sono misure del bike fitting/);
  await page.locator('#bike-wizard-thigh_mm').fill('460');
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-error').waitFor({state: 'visible'});
  assert.match(await page.locator('#bike-wizard-error').innerText(), /cinque/);
  assert.equal(await page.locator('#bike-wizard-shank_mm').evaluate(e => e === document.activeElement), true, 'focus on missing avatar length');
  assert.equal(await page.locator('#bike-wizard-rider').isVisible(), true, 'partial avatar does not advance');
  for (const [key, value] of Object.entries(RIDER)) await page.locator('#bike-wizard-' + key).fill(String(value));
  await next(page, 'posture');
  assert.equal(await page.locator('input[name="bike-posture"][value="none"]').isChecked(), true, 'no posture is assigned silently');
  assert.match(await page.locator('#bike-wizard-posture').innerText(), /Non adatta la bici/);
  assert.ok(!/°/.test(await page.locator('#bike-wizard-postures').innerText()), 'no angles behind the choices');
  await page.locator('input[name="bike-posture"][value="endurance"]').check();
  await next(page, 'review');
  const summary = await page.locator('#bike-wizard-summary').innerText();
  for (const expected of ['Città QA', 'Passeggio e città', 'Mixte', 'Endurance', '460', 'Cavallo 842 mm', 'Ciclista da solo']) assert.ok(summary.includes(expected), expected);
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
  assert.match(await page.locator('#bike-wizard-minivelo').innerText(), /non pieghevole/);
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
  for (const [key, value] of Object.entries(BODY)) await page.locator('#bike-wizard-body-' + key).fill(String(value));
  await page.locator('#bike-wizard-provenance').selectOption('fitter');
  await next(page, 'posture');
  await page.locator('input[name="bike-posture"][value="upright"]').check();
  await next(page, 'review');
  assert.ok((await page.locator('#bike-wizard-summary').innerText()).includes('ANSUR II'), 'profile-estimated avatar shown as such');
  const city = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.equal(city.frame.geometry.topology.omit_top_tube, false);
  assert.deepEqual(city.frame.geometry.topology.step_through,
    {spacing_diameters: 1.5, head_offset_mm: 0, seat_offset_mm: 0});
  assert.equal(await page.locator('#drawing [data-tube="top_tube"]').count(), 1);
  assert.deepEqual(city.rider.body_measurements, {protocol: 'bikecraft-body-v1', provenance: 'fitter', ...BODY});
  assert.equal(city.rider.posture_preference, 'upright');
  assert.equal(city.rider.avatar_basis, 'profile_estimated');
  assert.equal(city.rider.torso_deg, 40, 'posture preference sets no angle');
  assert.equal(city.seating, null); assert.equal(city.front_end, null); assert.equal(city.drivetrain, null);

  // 5. Special frames open directly in the drawing and skip the rider steps.
  for (const use of ['tandem', 'long_john', 'wheel_deck']) {
    await page.locator('#open-bike-wizard').click(); await step(page, 'use');
    await page.locator(`input[name="bike-use"][value="${use}"]`).check();
    const settings = use === 'tandem' ? '#bike-wizard-station-tandem' : '#bike-wizard-cargo';
    await page.locator(settings).waitFor({state: 'visible'});
    await page.waitForFunction(id => Number(document.querySelector(id + '-wheelbase_mm')?.value) > 0, settings);
    await next(page, 'topology');
    await next(page, 'review');
    assert.equal(await page.locator('#bike-wizard-progress li').count(), 3, use + ' skips rider and posture');
    assert.equal(await page.locator('#bike-wizard-review-study').isVisible(), false);
    const frame = await edit(page, () => page.locator('#bike-wizard-confirm').click());
    assert.equal(frame.assembly_version, undefined, use + ' base is a frame');
    if (use === 'tandem') assert.ok(frame.geometry.tandem_variant, 'tandem topology is stored in the frame');
    else assert.equal(frame.geometry.front_cargo.family, use);
    await page.locator('#drawing svg').waitFor();
    await page.locator('dialog:modal').waitFor({state: 'hidden'});
    await capture(page, label, use);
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
    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 844, 390], ['reflow', 720, 500]]) {
      const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}, hasTouch: label === 'mobile'});
      try { await exercise(page, label); console.log(`PASS bike wizard ${label}`); } finally { await page.close(); }
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
