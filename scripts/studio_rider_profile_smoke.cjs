#!/usr/bin/env node
// Browser proof for the persistent rider body profile: Ciclista editor (commit only on save, revert,
// undo), save/reopen, legacy files, the posture study keeping the profile, and the wizard offering the
// open project's profile only on request. Desktop, 390 px and the 720 px reflow proxy.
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

// Fixtures written by the native core: a legacy rider file and a complete bike with a saved profile.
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
  if (!await notes.evaluate(el => el.open)) await notes.locator('summary').press('Enter');
}
const field = (page, key) => page.locator('#rider-profile-' + key);
async function noOverflow(page, label) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
  assert.equal(overflow, false, label + ': no horizontal page scroll');
}

async function exercise(page, label, files) {
  await observe(page);
  const errors = [];
  page.on('pageerror', e => { errors.push(e.message); console.error('PAGEERROR', e.message); });
  page.on('dialog', d => d.type() === 'confirm' ? d.accept() : d.dismiss());
  await page.goto(url); await ready(page);

  // 1. Frame project: empty profile, frame note, example avatar notice; edits stay local until saved.
  const frame = await load(page, path.join(root, 'tests/fixtures/core_contract/v1/road.json'));
  await openRider(page);
  assert.equal(await field(page, 'inseam_mm').inputValue(), '');
  assert.equal(await page.locator('#rider-profile-frame-note').isVisible(), true);
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /valori di esempio/);
  assert.match(await page.locator('#rider-profile .protocol-note').innerText(), /protocollo BikeCraft v1, da validare/);
  assert.match(await page.locator('#rider-profile-foot_mm-method').innerText(), /dito più lungo/);
  assert.equal(await page.locator('#rider-profile-save').isDisabled(), true);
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
  await field(page, 'foot_mm').fill('271');
  await field(page, 'inseam_mm').fill('842');
  await page.locator('#rider-profile-provenance').selectOption('fitter');
  await page.locator('#rider-profile-posture').selectOption('endurance');
  await page.screenshot({path: path.join(artifacts, `rider-profile-${label}.png`)});
  await noOverflow(page, label);
  const saved = await edit(page, () => page.locator('#rider-profile-save').click());
  assert.deepEqual(saved.rider.body_measurements, BODY);
  assert.equal(saved.rider.posture_preference, 'endurance');
  assert.equal(saved.rider.avatar_basis, 'example');
  assert.equal(saved.rider.torso_deg, 40, 'preference assigns no angle');
  assert.deepEqual(saved.frame, frame, 'the bike is unchanged');
  assert.equal(saved.seating, null); assert.equal(saved.front_end, null); assert.equal(saved.drivetrain, null);
  await page.locator('#rider-profile-status').filter({hasText: 'salvato'}).waitFor();
  // One Undo returns to the frame, Redo restores the profile.
  await closeAll(page);
  assert.deepEqual(await edit(page, () => page.locator('#undo-edit').click()), frame);
  assert.deepEqual(await edit(page, () => page.locator('#redo-edit').click()), saved);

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

  // 3. The wizard does not carry the profile into a new project unless asked.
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
  // A wizard without copying gives a project with no rider at all.
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state: 'visible'});
  await wizardNext('topology'); await wizardNext('rider'); await wizardNext('posture'); await wizardNext('review');
  const fresh = await edit(page, () => page.locator('#bike-wizard-confirm').click());
  assert.equal(fresh.rider, undefined, 'another bike starts without the previous profile');

  // 4. Legacy file: avatar origin unknown; saving a profile preserves its avatar and torso angle.
  const legacy = await load(page, path.join(files, 'legacy.json'));
  await openRider(page);
  assert.match(await page.locator('#rider-profile-avatar').innerText(), /prima del profilo/);
  await field(page, 'arm_mm').fill('640');
  const legacySaved = await edit(page, () => page.locator('#rider-profile-save').click());
  const {body_measurements: legacyBody, ...legacyRest} = legacySaved.rider;
  assert.deepEqual(legacyRest, legacy.rider, 'every legacy field preserved');
  assert.deepEqual(legacyBody, {protocol: 'bikecraft-body-v1', provenance: 'self_measured', arm_mm: 640});

  // 5. Complete bike: the posture study saves the avatar and keeps the profile.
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
  assert.deepEqual(errors, []);
}

module.exports = {exercise, fixtures};
if (require.main === module) (async () => {
  await fs.mkdir(artifacts, {recursive: true});
  const files = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-profile-'));
  fixtures(files);
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 390, 844], ['reflow', 720, 500]]) {
      const page = await browser.newPage({locale: 'it-IT', viewport: {width, height}, hasTouch: label === 'mobile', acceptDownloads: true});
      try { await exercise(page, label, files); console.log(`PASS rider profile ${label}`); } finally { await page.close(); }
    }
  } finally { await browser.close(); await fs.rm(files, {recursive: true, force: true}); }
})().catch(e => { console.error(e); process.exitCode = 1; });
