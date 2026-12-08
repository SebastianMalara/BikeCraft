#!/usr/bin/env node
// Browser proof for the persistent rider body profile and side-drawing integration (#177):
// bare and equipped projects, missing-component guidance + route buttons, profile-derived ANSUR II
// avatar in the side drawing, pose update after body edit, preserved explicit/legacy avatar lengths,
// opt-in apply-estimates, hidden-layer recovery, plan-view absence + switch-to-side, study plot,
// undo/redo, save/reopen, and wizard profile copy. Desktop, phone landscape (844x390), desktop-class portrait, reflow.
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const root = path.resolve(__dirname, '..');
const BODY = {protocol: 'bikecraft-body-v1', provenance: 'fitter', inseam_mm: 842, foot_mm: 271};
const FULL_BODY = {protocol: 'bikecraft-body-v1', provenance: 'fitter', height_mm: 1780, inseam_mm: 842, torso_mm: 610, arm_mm: 640, foot_mm: 271};

// Fixtures written by the native core: a legacy rider file, an equipped bike without rider, and an equipped profiled bike.
function fixtures(directory) {
  const script = `
import json, sys
from pathlib import Path
from bikecraft.native_runtime import run
out = Path(sys.argv[1])
road = json.loads(Path('tests/fixtures/core_contract/v1/road.json').read_text())
legacy = run('assembly.rider', {'document': road, 'configuration': {'thigh_mm': 470.0, 'torso_deg': 33.0}})['document']
complete = run('assembly.drivetrain', {'document': json.loads(Path('examples/gravel-seating.json').read_text())})['document']
profiled = run('assembly.rider', {'document': complete, 'configuration': {'avatar_basis': 'example',
    'body_measurements': json.loads(sys.argv[2]), 'posture_preference': 'aero'}})['document']
(out / 'legacy.json').write_text(json.dumps(legacy))
(out / 'equipped.json').write_text(json.dumps(complete))
(out / 'complete.json').write_text(json.dumps(profiled))
`;
  execFileSync(python, ['-c', script, directory, JSON.stringify(BODY)], {cwd: root, env: {...process.env, PYTHONPATH: path.join(root, 'src')}});
}

async function observe(page) {
  await page.addInitScript(() => {
    window.__profileQA = {sequence: 0, document: null};
    document.addEventListener('bikecraft:preview', ({detail}) => { window.__profileQA.sequence++; window.__profileQA.document = detail.document; });
  });
}
const read = page => page.evaluate(() => structuredClone(window.__profileQA));
async function ready(page) { await page.waitForFunction(() => !document.querySelector('#save').disabled); }
async function edit(page, action) {
  const before = await read(page);
  await action();
  await page.waitForFunction(n => window.__profileQA.sequence > n, before.sequence);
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
async function load(page, file) {
  await closeAll(page);
  return edit(page, () => page.locator('#file').setInputFiles(file));
}
async function openRider(page) {
  await closeAll(page);
  await page.locator('#panel-rider > summary').click();
  await page.locator('#rider-profile').waitFor({state: 'visible'});
  const notes = page.locator('#rider-profile .advanced-controls');
  if (await notes.count() && !await notes.evaluate(el => el.open)) await notes.locator('summary').press('Enter');
}
const field = (page, key) => page.locator('#rider-profile-' + key);
async function noOverflow(page, label) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
  assert.equal(overflow, false, label + ': no horizontal page scroll');
}
const riderSvgGeometry = page => page.evaluate(() => {
  const g = document.querySelector('#drawing svg [data-rider="rider"]');
  if (!g) return null;
  return {
    basis: g.getAttribute('data-rider-basis'),
    display: g.getAttribute('display'),
    polylines: [...g.querySelectorAll('polyline')].map(p => p.getAttribute('points')),
  };
});

async function exercise(page, label, files) {
  const screenshot = name => page.screenshot({path: path.join(artifacts, `rider-${name}-${label}.png`)});
  const checkpoint = async name => {
    if (process.env.BIKECRAFT_RIDER_EVIDENCE_ALL) await screenshot(name);
  };
  await observe(page);
  const errors = [];
  page.on('pageerror', e => { errors.push(e.message); console.error('PAGEERROR', e.message); });
  page.on('dialog', d => d.type() === 'confirm' ? d.accept() : d.dismiss());
  await page.goto(url); await ready(page);
  await checkpoint('initial');

  // 1. Bare frame project: empty profile, missing-component guidance + route buttons, local edits until save.
  const frame = await load(page, path.join(root, 'tests/fixtures/core_contract/v1/road.json'));
  await openRider(page);
  assert.equal(await field(page, 'inseam_mm').inputValue(), '');
  assert.equal(await page.locator('#rider-profile-frame-note').isVisible(), true);
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /valori di esempio/);
  assert.match(await page.locator('#rider-profile .protocol-note').innerText(), /protocollo BikeCraft v1, da validare/);
  assert.match(await page.locator('#rider-profile-foot_mm-method').innerText(), /dito più lungo/);
  assert.equal(await page.locator('#rider-profile-save').isDisabled(), true);
  // Missing-component guidance explains side-only + lists all 3 missing parts with route buttons.
  const bareGuide = await page.locator('#rider-profile-drawing-status').innerText();
  assert.match(bareGuide, /vista laterale/i);
  assert.match(bareGuide, /sella e reggisella/);
  assert.match(bareGuide, /forcella e cockpit/);
  assert.match(bareGuide, /trasmissione/);
  assert.equal(await riderSvgGeometry(page), null, 'bare frame draws no rider avatar');
  await checkpoint('bare-missing-parts');
  // Both route lists open the matching component panel.
  const targets = {seating: 'seating', front_end: 'cockpit', drivetrain: 'drivetrain'};
  for (const [label, actions] of [['drawing', '#rider-profile-drawing-actions'], ['posture', '#rider-missing-actions']]) {
    const buttons = page.locator(`${actions} button[data-rider-route]`);
    await buttons.last().waitFor();
    assert.equal(await buttons.count(), 3);
    for (const [part, panel] of Object.entries(targets)) {
      await page.locator(`${actions} button[data-rider-route="${part}"]`).click();
      await page.locator(`#panel-${panel}.palette-front[open]`).waitFor();
      await checkpoint(`${label}-${part}-route`);
      await openRider(page);
    }
  }

  await field(page, 'inseam_mm').fill('842');
  await field(page, 'foot_mm').fill('271');
  await page.locator('#rider-profile-provenance').selectOption('fitter');
  await page.locator('#rider-profile-posture').selectOption('endurance');
  const untouched = await read(page);
  assert.deepEqual(untouched.document, frame, 'typing does not change the project');
  await page.locator('#rider-profile-revert').click();
  assert.equal(await field(page, 'inseam_mm').inputValue(), '', 'revert restores the saved (empty) profile');
  assert.equal((await read(page)).sequence, untouched.sequence, 'revert makes no transaction');
  // Invalid value: error, focus on the field, nothing saved.
  await field(page, 'foot_mm').fill('900');
  await page.locator('#rider-profile-save').click();
  await page.locator('#rider-profile-error').waitFor({state: 'visible'});
  assert.equal(await field(page, 'foot_mm').evaluate(e => e === document.activeElement), true);
  assert.deepEqual((await read(page)).document, frame);
  await checkpoint('manual-invalid');
  await field(page, 'foot_mm').fill('271');
  await field(page, 'inseam_mm').fill('842');
  await page.locator('#rider-profile-provenance').selectOption('fitter');
  await page.locator('#rider-profile-posture').selectOption('endurance');
  await page.screenshot({path: path.join(artifacts, `rider-profile-${label}.png`)});
  await noOverflow(page, label);
  const saved = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.deepEqual(saved.rider.body_measurements, BODY);
  assert.equal(saved.rider.posture_preference, 'endurance');
  assert.equal(saved.rider.avatar_basis, 'profile_estimated');
  assert.equal(saved.rider.torso_deg, 40, 'preference assigns no angle');
  assert.deepEqual(saved.frame, frame, 'the bike is unchanged');
  assert.equal(saved.seating, null); assert.equal(saved.front_end, null); assert.equal(saved.drivetrain, null);
  await page.locator('#rider-profile-status').filter({hasText: 'salvato'}).waitFor();
  // One Undo returns to the frame, Redo restores the profile.
  await closeAll(page);
  assert.deepEqual(await edit(page, () => page.locator('#undo-edit').click()), frame);
  assert.deepEqual(await edit(page, () => page.locator('#redo-edit').click()), saved);
  await checkpoint('bare-profile-saved');

  // 2. Save JSON and reopen: the Ciclista section is precompiled from the file.
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
  const savedFile = path.join(files, `saved-${label}.json`);
  await download.saveAs(savedFile);
  await load(page, path.join(root, 'tests/fixtures/core_contract/v1/road.json'));
  const reopened = await load(page, savedFile);
  assert.deepEqual(reopened.rider, saved.rider);
  await openRider(page);
  assert.equal(await field(page, 'inseam_mm').inputValue(), '842');
  assert.equal(await field(page, 'foot_mm').inputValue(), '271');
  assert.equal(await field(page, 'height_mm').inputValue(), '', 'absent values stay absent');
  assert.equal(await page.locator('#rider-profile-provenance').inputValue(), 'fitter');
  assert.equal(await page.locator('#rider-profile-posture').inputValue(), 'endurance');

  // 3. Equipped bike: saving a profile draws the rider in the side drawing from ANSUR II estimates,
  // updates the side-drawing geometry on edit, omits rider in plan views, and recovers hidden layer.
  await load(page, path.join(files, 'equipped.json'));
  assert.equal(await riderSvgGeometry(page), null, 'no rider before profile saved');
  await openRider(page);
  for (const key of ['height_mm', 'inseam_mm', 'torso_mm', 'arm_mm', 'foot_mm']) {
    await field(page, key).fill(String(FULL_BODY[key]));
  }
  await page.locator('#rider-profile-provenance').selectOption('fitter');
  const eqSaved = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.equal(eqSaved.rider.avatar_basis, 'profile_estimated');
  const svg1 = await riderSvgGeometry(page);
  assert.ok(svg1 && svg1.polylines.length >= 4, 'equipped side drawing renders rider avatar');
  assert.equal(svg1.basis, 'profile_estimated');
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /ANSUR II/);
  assert.match(await page.locator('#rider-profile-drawing-status').innerText(), /visibile/i);
  // Rider posture panel reflects the profile-estimated avatar and draws its study plot.
  await page.locator('#rider-study').waitFor({state: 'visible'});
  await page.locator('#rider-plot [data-rider-figure]').waitFor({state: 'visible'});
  assert.match(await page.locator('#rider-basis-note').innerText(), /ANSUR II/);
  await screenshot('side-drawing');

  // Edit inseam + torso + arm: actual avatar geometry in the side drawing changes.
  await field(page, 'inseam_mm').fill('920');
  await field(page, 'torso_mm').fill('700');
  await field(page, 'arm_mm').fill('700');
  const eqTaller = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.equal(eqTaller.rider.avatar_basis, 'profile_estimated');
  assert.notEqual(eqTaller.rider.thigh_mm, eqSaved.rider.thigh_mm);
  assert.notEqual(eqTaller.rider.torso_mm, eqSaved.rider.torso_mm);
  const svg2 = await riderSvgGeometry(page);
  assert.notDeepEqual(svg2.polylines, svg1.polylines, 'side drawing avatar geometry updates after profile edit');
  await checkpoint('edited-pose');

  // Plan view (top): rider absent, guidance explains side-only, button switches back to side view.
  await closeAll(page);
  await edit(page, () => page.locator('[data-view="top"]').click());
  assert.equal(await riderSvgGeometry(page), null, 'plan view omits rider avatar');
  await openRider(page);
  assert.match(await page.locator('#rider-profile-drawing-status').innerText(), /solo nella vista laterale/i);
  await checkpoint('side-only-guidance');
  await edit(page, () => page.locator('#rider-profile-switch-side').click());
  assert.ok(await riderSvgGeometry(page), 'switching back to side view restores rider');

  // Hidden layer recovery: hide rider via Visible parts, verify guidance + Show rider button.
  await closeAll(page);
  const partsPanel = page.locator('#drawing-parts');
  if (!await partsPanel.evaluate(el => el.open)) await partsPanel.locator('> summary').click();
  const riderCheckbox = partsPanel.locator('label', {hasText: /Postura e pedalata|Rider/}).locator('input[type="checkbox"]');
  await riderCheckbox.uncheck();
  await partsPanel.locator('> summary').click();
  assert.equal((await riderSvgGeometry(page)).display, 'none', 'rider layer hidden');
  await openRider(page);
  assert.match(await page.locator('#rider-profile-drawing-status').innerText(), /nascosto/i);
  await checkpoint('hidden-layer');
  await page.locator('#rider-profile-show-layer').click();
  assert.equal((await riderSvgGeometry(page)).display, null, 'Show rider button reveals rider layer');
  await checkpoint('shown-layer');

  // 4. The wizard does not carry the profile into a new project unless asked.
  await load(page, savedFile);
  await closeAll(page);
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state: 'visible'});
  const wizardNext = async name => {
    await page.locator('#bike-wizard-next').click();
    await page.locator('#bike-wizard-' + name).waitFor({state: 'visible'});
    await page.waitForFunction(() => !document.querySelector('#bike-wizard-form').hasAttribute('aria-busy'));
  };
  await wizardNext('topology'); await wizardNext('rider');
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm').inputValue(), '', 'not copied implicitly');
  await page.locator('#bike-wizard-copy-profile').click();
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm').inputValue(), '842');
  assert.equal(await page.locator('#bike-wizard-provenance').inputValue(), 'fitter');
  await page.locator('#bike-wizard-body-height_mm').fill('1780');
  // Cancel after copying and editing: the open project is untouched.
  const beforeCancel = await read(page);
  await page.locator('#bike-wizard-cancel').click();
  await page.locator('#bike-wizard').waitFor({state: 'hidden'});
  assert.deepEqual((await read(page)).document, reopened);
  assert.equal((await read(page)).sequence, beforeCancel.sequence);
  // Again, copy and confirm: the new project carries the copied profile plus the new value.
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state: 'visible'});
  await wizardNext('topology'); await wizardNext('rider');
  await page.locator('#bike-wizard-copy-profile').click();
  await page.locator('#bike-wizard-body-height_mm').fill('1780');
  await wizardNext('posture');
  assert.equal(await page.locator('input[name="bike-posture"][value="endurance"]').isChecked(), true, 'copied preference');
  await wizardNext('review');
  const copied = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.deepEqual(copied.rider.body_measurements, {...BODY, height_mm: 1780});
  assert.equal(copied.rider.posture_preference, 'endurance');
  assert.equal(copied.rider.avatar_basis, 'profile_estimated');
  // A wizard without copying gives a project with no rider at all.
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state: 'visible'});
  await wizardNext('topology'); await wizardNext('rider'); await wizardNext('posture'); await wizardNext('review');
  const fresh = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.equal(fresh.rider, undefined, 'another bike starts without the previous profile');

  // 5. Legacy file: avatar origin unknown; saving a profile preserves its avatar and torso angle.
  const legacy = await load(page, path.join(files, 'legacy.json'));
  await openRider(page);
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /prima del profilo/);
  await field(page, 'arm_mm').fill('640');
  const legacySaved = await edit(page, () => page.locator('#rider-profile-save').click());
  const {body_measurements: legacyBody, ...legacyRest} = legacySaved.rider;
  assert.deepEqual(legacyRest, legacy.rider, 'every legacy field preserved');
  assert.deepEqual(legacyBody, {protocol: 'bikecraft-body-v1', provenance: 'self_measured', arm_mm: 640});

  // 6. Complete bike with explicit avatar edits: entered lengths are preserved on body edits,
  // and opt-in Apply estimates updates them only on request.
  await load(page, path.join(files, 'complete.json'));
  await openRider(page);
  await page.locator('#rider-study').waitFor({state: 'visible'});
  const thighDetails = page.locator('#rider-body-fields').locator('xpath=..');
  if (await thighDetails.getAttribute('open') === null) await thighDetails.locator('summary').click();
  const thigh = page.locator('#rider-body-fields input').first();
  await thigh.fill('462');
  await page.waitForFunction(() => !document.querySelector('#rider-save').disabled);
  const studied = await edit(page, () => page.locator('#rider-save').click());
  assert.deepEqual(studied.rider.body_measurements, BODY, 'study save keeps the body profile');
  assert.equal(studied.rider.posture_preference, 'aero');
  assert.equal(studied.rider.avatar_basis, 'entered');
  assert.equal(studied.rider.thigh_mm, 462);
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /inserite/);
  // Edit inseam while avatar is entered: thigh_mm=462 is protected from silent replacement.
  await field(page, 'inseam_mm').fill('900');
  const protectedEdit = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.equal(protectedEdit.rider.avatar_basis, 'entered');
  assert.equal(protectedEdit.rider.thigh_mm, 462, 'explicit avatar length protected from silent replacement');
  // Opt-in Apply estimates button switches explicitly to profile_estimated.
  await page.locator('#rider-profile-apply-estimates').waitFor({state: 'visible'});
  const optedIn = await edit(page, () => page.locator('#rider-profile-apply-estimates').click());
  assert.equal(optedIn.rider.avatar_basis, 'profile_estimated');
  assert.notEqual(optedIn.rider.thigh_mm, 462);
  await checkpoint('applied-avatar-estimates');

  // 7. Issue #178: ANSUR II height + M/F prefill in Rider profile and Bike wizard,
  // distinct estimate vs manual badges, out-of-range refusal, override persistence on recalculation
  // & reopen, undo/redo, explicit replace-manual button, and live side drawing screenshot.
  await load(page, path.join(files, 'equipped.json'));
  await openRider(page);
  // Out-of-range stature refused cleanly without touching fields.
  await field(page, 'height_mm').fill('1350');
  await page.locator('#rider-profile-reference_group').selectOption('female');
  await page.locator('#rider-profile-prefill').click();
  assert.match(await page.locator('#rider-profile-prefill-status').innerText(), /1409–1829/);
  assert.equal(await field(page, 'inseam_mm').inputValue(), '', 'out-of-range prefill leaves fields blank');

  // Valid Female stature (1628 mm): fills all 4 fields with ANSUR II P50 (F) estimates.
  await field(page, 'height_mm').fill('1628');
  await page.locator('#rider-profile-prefill').press('Enter');
  assert.equal(await field(page, 'inseam_mm').inputValue(), '781');
  assert.equal(await field(page, 'torso_mm').inputValue(), '547');
  assert.equal(await field(page, 'arm_mm').inputValue(), '606');
  assert.equal(await field(page, 'foot_mm').inputValue(), '246');
  assert.equal(await page.locator('#rider-profile-inseam_mm-badge').getAttribute('data-value-source'), 'estimated');
  assert.match(await page.locator('#rider-profile-inseam_mm-badge').innerText(), /ANSUR II P50 \(F\)/);
  await checkpoint('female-prefill');

  // Manually edit inseam to 805: badge switches immediately to manual; recalculating at Male 1756 preserves 805.
  await field(page, 'inseam_mm').fill('805');
  assert.equal(await page.locator('#rider-profile-inseam_mm-badge').getAttribute('data-value-source'), 'manual');
  await field(page, 'height_mm').fill('1900');
  assert.equal(await field(page, 'arm_mm').inputValue(), '606', 'out-of-range edit keeps prior estimate visible');
  await page.locator('#rider-profile-save').click();
  await page.locator('#rider-profile-error').waitFor({state: 'visible'});
  assert.equal(await field(page, 'height_mm').evaluate(e => e === document.activeElement), true);
  assert.equal((await read(page)).document.rider, undefined);
  await checkpoint('unsupported-height-with-estimates');
  await field(page, 'height_mm').fill('1756');
  await page.locator('#rider-profile-reference_group').selectOption('male');
  assert.equal(await field(page, 'arm_mm').inputValue(), '660', 'switching reference group refreshes existing estimates');
  assert.match(await page.locator('#rider-profile-arm_mm-badge').innerText(), /ANSUR II P50 \(M\)/);
  await page.locator('#rider-profile-prefill').click();
  assert.equal(await field(page, 'inseam_mm').inputValue(), '805', 'manual override preserved on recalculation');
  assert.equal(await field(page, 'torso_mm').inputValue(), '593', 'estimated torso updated to Male 1756');
  assert.equal(await field(page, 'arm_mm').inputValue(), '660');
  assert.equal(await field(page, 'foot_mm').inputValue(), '271');
  assert.equal(await page.locator('#rider-profile-inseam_mm-badge').getAttribute('data-value-source'), 'manual');
  assert.equal(await page.locator('#rider-profile-torso_mm-badge').getAttribute('data-value-source'), 'estimated');
  assert.equal(await page.locator('#rider-profile-prefill-replace').isVisible(), true);
  await screenshot('prefill-panel');

  // Save, undo, redo, save JSON & reopen: override provenance persists identically.
  const prefilled = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.equal(prefilled.rider.body_measurements.reference_group, 'male');
  assert.equal(prefilled.rider.body_measurements.prefill_method, 'ansur2-height-quantile-p50-v1');
  assert.deepEqual(prefilled.rider.body_measurements.estimated_fields, ['torso_mm', 'arm_mm', 'foot_mm']);
  assert.equal(prefilled.rider.body_measurements.inseam_mm, 805);
  assert.equal(prefilled.rider.avatar_basis, 'profile_estimated');
  await closeAll(page);
  const drawing = await riderSvgGeometry(page);
  assert.ok(drawing?.polylines.length >= 4 && drawing.display !== 'none', 'prefilled rider is visible on the bike');
  await screenshot('drawn-on-bike');
  const [preDownload] = await Promise.all([page.waitForEvent('download'), page.locator('#save').click()]);
  const preFile = path.join(files, `prefilled-${label}.json`);
  await preDownload.saveAs(preFile);
  await edit(page, () => page.locator('#undo-edit').click());
  assert.equal((await read(page)).document.rider, undefined, 'undo removes prefilled rider');
  await edit(page, () => page.locator('#redo-edit').click());
  assert.deepEqual((await read(page)).document.rider, prefilled.rider);
  const preReopened = await load(page, preFile);
  assert.deepEqual(preReopened.rider, prefilled.rider);
  await openRider(page);
  assert.equal(await page.locator('#rider-profile-inseam_mm-badge').getAttribute('data-value-source'), 'manual');
  assert.equal(await page.locator('#rider-profile-torso_mm-badge').getAttribute('data-value-source'), 'estimated');
  await checkpoint('prefill-reopened');

  await page.locator('#rider-profile-reference_group').selectOption('');
  assert.equal(await field(page, 'inseam_mm').inputValue(), '805', 'clearing group keeps manual values');
  assert.equal(await field(page, 'torso_mm').inputValue(), '', 'clearing group clears estimates');
  await page.locator('#rider-profile-revert').click();
  assert.equal(await field(page, 'torso_mm').inputValue(), '593', 'revert restores estimate and group');

  // Explicit Replace manual values too overwrites inseam with 845 (Male 1756).
  await page.locator('#rider-profile-prefill').click();
  await page.locator('#rider-profile-prefill-replace').click();
  assert.equal(await field(page, 'inseam_mm').inputValue(), '845');
  assert.equal(await page.locator('#rider-profile-inseam_mm-badge').getAttribute('data-value-source'), 'estimated');
  await checkpoint('manual-value-replaced');

  // Wizard prefill + manual override persistence.
  await closeAll(page);
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state: 'visible'});
  await page.locator('input[name="bike-use"][value="road"]').check();
  await page.locator('input[name="road-setup"][value="equipped"]').check();
  await wizardNext('topology'); await wizardNext('rider');
  await page.locator('#bike-wizard-body-height_mm').fill('1680');
  await page.locator('#bike-wizard-body-reference_group').selectOption('female');
  await page.locator('#bike-wizard-body-prefill').click();
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm').inputValue(), '812');
  assert.equal(await page.locator('#bike-wizard-body-foot_mm').inputValue(), '253');
  await page.locator('#bike-wizard-body-inseam_mm').fill('825');
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm-badge').getAttribute('data-value-source'), 'manual');
  await checkpoint('wizard-prefill');
  await wizardNext('posture');
  await page.locator('#bike-wizard-back').click();
  await page.locator('#bike-wizard-rider').waitFor({state: 'visible'});
  assert.equal(await page.locator('#bike-wizard-body-inseam_mm').inputValue(), '825');
  assert.equal(await page.locator('#bike-wizard-body-foot_mm-badge').getAttribute('data-value-source'), 'estimated');
  await wizardNext('posture'); await wizardNext('review');
  await checkpoint('wizard-review');
  const wizardPrefilled = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.equal(wizardPrefilled.rider.body_measurements.reference_group, 'female');
  assert.deepEqual(wizardPrefilled.rider.body_measurements.estimated_fields, ['torso_mm', 'arm_mm', 'foot_mm']);
  assert.equal(wizardPrefilled.rider.body_measurements.inseam_mm, 825);
  assert.equal(wizardPrefilled.rider.avatar_basis, 'profile_estimated');
  assert.ok(await riderSvgGeometry(page), 'equipped road created via wizard prefill draws rider immediately');
  await checkpoint('wizard-created');
  assert.deepEqual(errors, []);
}

module.exports = {exercise, fixtures};
if (require.main === module) (async () => {
  await fs.mkdir(artifacts, {recursive: true});
  const files = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-profile-'));
  fixtures(files);
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const sizes = [['desktop', 1366, 768], ['phone-landscape', 844, 390], ['mobile', 390, 844], ['reflow', 720, 500]];
    if (process.env.BIKECRAFT_RIDER_EVIDENCE_ALL) sizes.push(['full-size', 1650, 962]);
    for (const [label, width, height] of sizes) {
      const deviceScaleFactor = process.env.BIKECRAFT_RIDER_EVIDENCE_ALL ? Math.ceil(Math.max(1650 / width, 962 / height)) : 1;
      const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}, deviceScaleFactor, hasTouch: label === 'phone-landscape', acceptDownloads: true});
      try { await exercise(page, label, files); console.log(`PASS rider profile ${label}`); } finally { await page.close(); }
    }
  } finally { await browser.close(); await fs.rm(files, {recursive: true, force: true}); }
})().catch(e => { console.error(e); process.exitCode = 1; });
