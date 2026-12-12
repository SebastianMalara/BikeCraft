#!/usr/bin/env node
// Pure checks of the rider profile and ANSUR II anthropometry helpers shared by the wizard and Ciclista.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {pathToFileURL} = require('node:url');

(async () => {
  const profile = await import(pathToFileURL(path.join(__dirname, '../src/bikecraft/studio_assets/rider-profile.js')));
  const anthro = await import(pathToFileURL(path.join(__dirname, '../src/bikecraft/studio_assets/rider-anthropometry.js')));
  const jsonData = JSON.parse(fs.readFileSync(path.join(__dirname, '../src/bikecraft/data/rider_anthropometry.json'), 'utf8'));

  // Embedded JS anthropometry dataset must match the canonical JSON table bit-for-bit.
  assert.deepEqual(anthro.RIDER_ANTHROPOMETRY, jsonData);

  const {withProfile, withAvatar, bodyMeasurements, profileOf, AVATAR_EXAMPLE, AVATAR_ESTIMATE_DEFAULTS} = profile;
  const legacy = {thigh_mm: 470, shank_mm: 430, torso_mm: 490, upper_arm_mm: 310, forearm_mm: 295, hip_x_mm: -28,
    hip_z_mm: 90, torso_deg: 33, ankle_from_heel_mm: 65, ankle_above_sole_mm: 65, nominal_foot_mm: 270,
    nominal_heel_to_pedal_mm: 170, foot_motion: {phase_a_deg: 90, pitch_a_deg: 10, phase_b_deg: 270, pitch_b_deg: -10}};
  const body = {protocol: 'bikecraft-body-v1', provenance: 'fitter', inseam_mm: 842, foot_mm: 271};
  const fullBody = {protocol: 'bikecraft-body-v1', provenance: 'fitter', height_mm: 1780, inseam_mm: 842, torso_mm: 610, arm_mm: 640, foot_mm: 271};

  // Empty values give no profile; given values keep protocol and provenance and nothing else is invented.
  assert.equal(bodyMeasurements({height_mm: null, inseam_mm: null}, 'fitter'), null);
  assert.deepEqual(bodyMeasurements({height_mm: null, inseam_mm: 842, foot_mm: 271}, 'fitter'), body);

  const pair = bodyMeasurements({thigh_mm: 426, shank_mm: 402, leg_provenance: 'assisted', inseam_mm: 840}, 'fitter');
  assert.equal(pair.protocol, 'bikecraft-body-v2');
  const measured = withProfile(null, pair, null);
  assert.deepEqual([measured.thigh_mm, measured.shank_mm], [426, 402]);
  // A v2 profile also opens in the retained web editor. Both measured links
  // have labels even though only the five original measurements are editable.
  const notice = {childNodes: [], classList: {contains: () => false},
    setAttribute(k, v) { this[k] = v; }, getAttribute(k) { return this[k]; }, hasAttribute(k) { return k in this; }};
  profile.avatarNotice(notice, measured);
  assert.match(notice.textContent, /426.*402/);
  assert.equal(withProfile(legacy, pair, null).thigh_mm, 470);
  assert.equal(withProfile(legacy, pair, null, {applyEstimates: true}).thigh_mm, 426);
  assert.equal(withProfile(null, bodyMeasurements({shoulder_width_mm: 390}, 'assisted'), null).avatar_basis, 'example');

  // Saving the profile preserves every other saved field, including a legacy avatar without a basis.
  const saved = withProfile(legacy, body, 'endurance');
  assert.deepEqual(saved, {...legacy, body_measurements: body, posture_preference: 'endurance'});
  assert.equal(saved.avatar_basis, undefined, 'legacy avatar keeps its unknown basis and explicit lengths');
  assert.equal(saved.torso_deg, 33, 'posture preference assigns no torso angle');
  // Clearing the profile removes only the profile fields on a legacy avatar.
  assert.deepEqual(withProfile(saved, null, null), legacy);

  // A new rider with body measurements derives ANSUR II avatar estimates and labels them profile_estimated.
  const estimated = withProfile(null, body, null);
  const partialEst = anthro.estimateAvatarFromBody(body);
  assert.equal(estimated.avatar_basis, 'profile_estimated');
  assert.deepEqual(estimated.body_measurements, body);
  assert.equal(estimated.thigh_mm, partialEst.values.thigh_mm);
  assert.equal(estimated.shank_mm, partialEst.values.shank_mm);
  assert.equal(estimated.nominal_foot_mm, 271);
  assert.equal(estimated.torso_mm, AVATAR_ESTIMATE_DEFAULTS.torso_mm, 'unmapped torso keeps example');
  assert.equal(estimated.upper_arm_mm, AVATAR_ESTIMATE_DEFAULTS.upper_arm_mm, 'unmapped arm keeps example');

  // Updating body measurements refreshes profile_estimated avatar lengths.
  const fullSaved = withProfile(estimated, fullBody, 'aero');
  const fullEst = anthro.estimateAvatarFromBody(fullBody);
  assert.equal(fullSaved.avatar_basis, 'profile_estimated');
  assert.equal(fullSaved.torso_mm, fullEst.values.torso_mm);
  assert.equal(fullSaved.upper_arm_mm + fullSaved.forearm_mm, 640, 'upper_arm + forearm == arm_mm');

  // Explicit entered avatar is never silently replaced when saving a body profile.
  const entered = {...fullSaved, thigh_mm: 461, avatar_basis: 'entered'};
  const afterProfileEdit = withProfile(entered, {...fullBody, inseam_mm: 910}, 'sport');
  assert.equal(afterProfileEdit.avatar_basis, 'entered');
  assert.equal(afterProfileEdit.thigh_mm, 461, 'explicit thigh_mm protected from silent replacement');

  // Opt-in applyEstimates replaces entered avatar with profile-derived ANSUR II values.
  const reEstimated = withProfile(afterProfileEdit, afterProfileEdit.body_measurements, 'sport', {applyEstimates: true});
  assert.equal(reEstimated.avatar_basis, 'profile_estimated');
  assert.equal(reEstimated.thigh_mm, anthro.estimateAvatarFromBody(afterProfileEdit.body_measurements).values.thigh_mm);

  // Clearing body measurements on a profile_estimated rider reverts to example values.
  const clearedBody = withProfile(fullSaved, null, 'aero');
  assert.equal(clearedBody.avatar_basis, 'example');
  assert.equal(clearedBody.thigh_mm, AVATAR_EXAMPLE.thigh_mm);

  // Posture study keeps profile_estimated when unchanged, switches to entered when edited.
  const study = {...AVATAR_EXAMPLE, ...fullEst.values, hip_x_mm: -18, hip_z_mm: 90, torso_deg: 52, foot_motion: null};
  assert.equal(withAvatar(fullSaved, study).avatar_basis, 'profile_estimated');
  assert.equal(withAvatar(fullSaved, {...study, thigh_mm: 461}).avatar_basis, 'entered');
  assert.equal(withAvatar(null, {...study, thigh_mm: 461}).avatar_basis, 'entered');
  assert.equal(withAvatar(null, {...AVATAR_EXAMPLE, hip_x_mm: -18, hip_z_mm: 90, torso_deg: 40, foot_motion: null}).avatar_basis, 'example');
  assert.equal(withAvatar(legacy, {...legacy}).avatar_basis, undefined, 'legacy file left as it was');

  // Removing explicit avatar while a body profile is saved restores profile_estimated.
  const removedToProfile = withAvatar(saved, null);
  assert.equal(removedToProfile.avatar_basis, 'profile_estimated');
  assert.equal(removedToProfile.thigh_mm, partialEst.values.thigh_mm);
  assert.deepEqual(removedToProfile.body_measurements, body);
  assert.equal(withAvatar(legacy, null), null);

  assert.equal(profileOf(null).avatarBasis, 'none');
  assert.equal(profileOf(legacy).avatarBasis, 'unknown');
  assert.equal(profileOf(fullSaved).avatarBasis, 'profile_estimated');
  assert.equal(profileOf(saved).posture, 'endurance');

  // ANSUR II height + M/F prefill (#178): source-backed fixtures, boundaries, out-of-range refusals.
  const fixtures = [
    ['male', 1491, {inseam_mm: 690, torso_mm: 514, arm_mm: 557, foot_mm: 234}],
    ['male', 1756, {inseam_mm: 845, torso_mm: 593, arm_mm: 660, foot_mm: 271}],
    ['male', 1993, {inseam_mm: 984, torso_mm: 664, arm_mm: 752, foot_mm: 304}],
    ['female', 1409, {inseam_mm: 653, torso_mm: 483, arm_mm: 519, foot_mm: 215}],
    ['female', 1628, {inseam_mm: 781, torso_mm: 547, arm_mm: 606, foot_mm: 246}],
    ['female', 1829, {inseam_mm: 899, torso_mm: 606, arm_mm: 686, foot_mm: 274}],
  ];
  for (const [group, height, expected] of fixtures) {
    const pre = anthro.estimateBodyFromHeight(height, group);
    assert.equal(pre.ok, true, `${group}@${height} must succeed`);
    assert.equal(pre.prefill_method, 'ansur2-height-quantile-p50-v1');
    for (const [k, v] of Object.entries(expected)) assert.equal(pre.values[k], v, `${group}@${height} ${k}`);
  }
  for (const [group, bad] of [['male', 1490], ['male', 1994], ['female', 1408], ['female', 1830]]) {
    const out = anthro.estimateBodyFromHeight(bad, group);
    assert.equal(out.ok, false);
    assert.equal(out.reason, 'out_of_range');
  }
  const preMeta = bodyMeasurements({height_mm: 1756, inseam_mm: 860, torso_mm: 593, arm_mm: 661, foot_mm: 271}, 'self_measured', {
    reference_group: 'male', prefill_method: anthro.PREFILL_METHOD, estimated_fields: ['torso_mm', 'arm_mm', 'foot_mm'],
  });
  assert.deepEqual(preMeta.estimated_fields, ['torso_mm', 'arm_mm', 'foot_mm']);
  assert.equal(preMeta.reference_group, 'male');
  console.log('rider profile tests passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
