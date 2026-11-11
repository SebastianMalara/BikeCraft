#!/usr/bin/env node
// Pure checks of the rider profile helpers shared by the wizard and the Ciclista section.
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');

(async () => {
  const profile = await import(pathToFileURL(path.join(__dirname, '../src/bikecraft/studio_assets/rider-profile.js')));
  const {withProfile, withAvatar, bodyMeasurements, profileOf, AVATAR_EXAMPLE} = profile;
  const legacy = {thigh_mm: 470, shank_mm: 430, torso_mm: 490, upper_arm_mm: 310, forearm_mm: 295, hip_x_mm: -28,
    hip_z_mm: 90, torso_deg: 33, ankle_from_heel_mm: 65, ankle_above_sole_mm: 65, nominal_foot_mm: 270,
    nominal_heel_to_pedal_mm: 170, foot_motion: {phase_a_deg: 90, pitch_a_deg: 10, phase_b_deg: 270, pitch_b_deg: -10}};
  const body = {protocol: 'bikecraft-body-v1', provenance: 'fitter', inseam_mm: 842, foot_mm: 271};

  // Empty values give no profile; given values keep protocol and provenance and nothing else is invented.
  assert.equal(bodyMeasurements({height_mm: null, inseam_mm: null}, 'fitter'), null);
  assert.deepEqual(bodyMeasurements({height_mm: null, inseam_mm: 842, foot_mm: 271}, 'fitter'), body);

  // Saving the profile preserves every other saved field, including a legacy avatar without a basis.
  const saved = withProfile(legacy, body, 'endurance');
  assert.deepEqual(saved, {...legacy, body_measurements: body, posture_preference: 'endurance'});
  assert.equal(saved.avatar_basis, undefined, 'legacy avatar keeps its unknown basis');
  assert.equal(saved.torso_deg, 33, 'posture preference assigns no torso angle');
  // Clearing the profile removes only the profile fields.
  assert.deepEqual(withProfile(saved, null, null), legacy);
  // A new rider keeps the mannequin example, marked as such.
  assert.deepEqual(withProfile(null, body, null), {avatar_basis: 'example', body_measurements: body});

  // The posture study keeps the profile; unchanged example lengths stay examples, edits become entered.
  const example = {...withProfile(null, body, 'aero')};
  const study = {...AVATAR_EXAMPLE, hip_x_mm: -18, hip_z_mm: 90, torso_deg: 52, foot_motion: null};
  assert.deepEqual(withAvatar(example, study), {...study, avatar_basis: 'example', body_measurements: body, posture_preference: 'aero'});
  assert.equal(withAvatar(example, {...study, thigh_mm: 461}).avatar_basis, 'entered');
  assert.equal(withAvatar(null, {...study, thigh_mm: 461}).avatar_basis, 'entered');
  assert.equal(withAvatar(null, study).avatar_basis, 'example');
  assert.equal(withAvatar(legacy, {...legacy}).avatar_basis, undefined, 'legacy file left as it was');
  // Removing the avatar keeps a saved profile and returns the avatar to the example.
  assert.deepEqual(withAvatar(saved, null), {avatar_basis: 'example', body_measurements: body, posture_preference: 'endurance'});
  assert.equal(withAvatar(legacy, null), null);

  assert.equal(profileOf(null).avatarBasis, 'none');
  assert.equal(profileOf(legacy).avatarBasis, 'unknown');
  assert.equal(profileOf(saved).posture, 'endurance');
  console.log('rider profile tests passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
