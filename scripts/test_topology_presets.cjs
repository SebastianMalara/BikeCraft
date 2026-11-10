// Run: node scripts/test_topology_presets.cjs
// Pure contract test for the Studio topology preset module (no browser, no core).
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const ROOT = path.join(__dirname, '..');
const read = name => JSON.parse(fs.readFileSync(path.join(ROOT, name), 'utf8'));
const copy = value => JSON.parse(JSON.stringify(value));
const STANDARD = new Set([
  'seat_tube', 'head_tube', 'top_tube', 'down_tube', 'rear_axle', 'bb_shell',
  'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive',
]);

function frameOf(document) {
  return document.assembly_version !== undefined ? document.frame : document;
}

function geometryOf(document) {
  const frame = frameOf(document);
  return frame.geometry ?? frame;
}

function withoutTopology(document) {
  const result = copy(document);
  const frame = result.assembly_version !== undefined ? result.frame : result;
  const geometry = frame.geometry ?? frame;
  delete geometry.topology;
  return result;
}

function applyTopology(document, topology) {
  const result = copy(document);
  const frame = result.assembly_version !== undefined ? result.frame : result;
  const geometry = frame.geometry ?? frame;
  if (topology === null) delete geometry.topology;
  else geometry.topology = copy(topology);
  return result;
}

function assertTopologyValid(topology) {
  if (topology === null) return;
  assert.equal(typeof topology, 'object');
  const tubes = topology.extra_tubes ?? [];
  assert.ok(tubes.length <= 8);
  const ids = new Set(tubes.map(tube => tube.id));
  assert.equal(ids.size, tubes.length);
  for (const tube of tubes) {
    assert.match(tube.id, /^[a-z][a-z0-9-]{0,23}$/);
    assert.ok(!STANDARD.has(tube.id), 'extra ID must not shadow a standard host');
    assert.notEqual(tube.start.tube, tube.end.tube);
    assert.ok(tube.diameter_mm >= 6 && tube.diameter_mm <= 90);
    assert.ok(tube.wall_mm >= 0.2 && tube.wall_mm <= 5);
    assert.ok(tube.wall_mm * 2 < tube.diameter_mm);
    for (const anchor of [tube.start, tube.end]) {
      assert.ok(Number.isFinite(anchor.fraction) && anchor.fraction >= 0 && anchor.fraction <= 1);
      assert.ok(STANDARD.has(anchor.tube) || ids.has(anchor.tube));
      if (topology.omit_top_tube) assert.notEqual(anchor.tube, 'top_tube');
      if (topology.omit_down_tube) assert.notEqual(anchor.tube, 'down_tube');
    }
  }
  const resolved = new Set(STANDARD);
  const pending = tubes.slice();
  while (pending.length) {
    const index = pending.findIndex(tube => resolved.has(tube.start.tube) && resolved.has(tube.end.tube));
    assert.notEqual(index, -1, 'extra members must not contain a cycle');
    resolved.add(pending[index].id);
    pending.splice(index, 1);
  }
}

(async () => {
  const {
    TOPOLOGY_PRESET_IDS,
    TOPOLOGY_PRESET_LANGUAGES,
    TOPOLOGY_PRESET_MESSAGES,
    TOPOLOGY_PRESET_REASONS,
    TopologyPresetError,
    topologyPresetMessage,
    topologyPresetPayload,
    topologyPresets,
  } = await import('file://' + path.join(ROOT, 'src/bikecraft/studio_assets/topology-presets.js'));

  const road = read('tests/fixtures/core_contract/v1/road.json');
  const assembly = read('tests/fixtures/core_contract/v1/assembly_flat.json');
  const flatStep = read('examples/step-through-study.json');

  // 1. Stable inventory and bi-lingual copy for labels, hover/focus and touch.
  assert.deepEqual([...TOPOLOGY_PRESET_IDS], ['diamond', 'step-through', 'mixte', 'branched']);
  assert.deepEqual([...TOPOLOGY_PRESET_LANGUAGES], ['it', 'en']);
  for (const entry of Object.values(TOPOLOGY_PRESET_MESSAGES)) {
    assert.equal(typeof entry.it, 'string');
    assert.equal(typeof entry.en, 'string');
    assert.ok(entry.it.trim() && entry.en.trim());
    assert.ok(!/[{}]/.test(topologyPresetMessage(
      Object.keys(TOPOLOGY_PRESET_MESSAGES).find(key => TOPOLOGY_PRESET_MESSAGES[key] === entry),
      'it', {tube: 'top_tube', id: 'x'})));
  }
  const presets = topologyPresets(road);
  assert.equal(presets.length, 4);
  for (const preset of presets) {
    for (const key of [preset.labelKey, preset.descriptionKey, preset.applyKey, preset.touchHintKey]) {
      assert.ok(Object.hasOwn(TOPOLOGY_PRESET_MESSAGES, key), key);
      assert.ok(topologyPresetMessage(key, 'it').length > 0);
      assert.ok(topologyPresetMessage(key, 'en').length > 0);
    }
    assert.notEqual(preset.descriptionKey, preset.labelKey);
    assert.equal(preset.touchHintKey, 'topology.preset.touchHint');
    assert.equal(preset.available, true);
    assert.deepEqual(preset.blockers, []);
    assertTopologyValid(preset.topology);
  }
  assert.equal(topologyPresetMessage('topology.preset.diamond.label', 'it'), 'Diamante');
  assert.equal(topologyPresetMessage('topology.preset.diamond.label', 'en'), 'Diamond');
  assert.equal(topologyPresetMessage('topology.preset.error.unknownPreset', 'it', {id: 'x'}),
    'Preset di topologia sconosciuto: x.');
  assert.match(topologyPresetMessage('topology.preset.error.accessoryHost', 'en', {tube: 'top_tube'}),
    /top_tube/);

  // 2. Every available preset produces exactly one geometry transaction with
  //    topology as its only change, and does not mutate the document.
  const before = JSON.stringify(road);
  const expectedTopology = {
    diamond: null,
    'step-through': {omit_top_tube: true},
  };
  for (const preset of presets) {
    const payload = topologyPresetPayload(road, preset.id);
    assert.deepEqual(Object.keys(payload), ['operation', 'changes']);
    assert.equal(payload.operation, 'project.geometry');
    assert.deepEqual(Object.keys(payload.changes), ['topology']);
    assert.deepEqual(payload.changes.topology, preset.topology);
    assert.deepEqual(JSON.parse(JSON.stringify(payload)), payload);
    if (Object.hasOwn(expectedTopology, preset.id)) {
      assert.deepEqual(payload.changes.topology, expectedTopology[preset.id]);
    }
    const updated = applyTopology(road, payload.changes.topology);
    assert.deepEqual(withoutTopology(updated), withoutTopology(road));
    assert.deepEqual(geometryOf(updated).topology ?? null, payload.changes.topology);
  }
  assert.equal(JSON.stringify(road), before);

  // 3. Named preset geometry: two mixte rails and a branched main beam + post.
  const mixte = topologyPresetPayload(road, 'mixte').changes.topology;
  assert.equal(mixte.omit_top_tube, true);
  assert.equal(mixte.extra_tubes.length, 2);
  assert.deepEqual(mixte.extra_tubes.map(tube => [
    tube.id, tube.start.tube, tube.start.fraction, tube.end.tube, tube.end.fraction,
  ]), [
    ['longherone-destro', 'head_tube', 0.45, 'rear_axle', 0],
    ['longherone-sinistro', 'head_tube', 0.45, 'rear_axle', 1],
  ]);
  const branched = topologyPresetPayload(road, 'branched').changes.topology;
  assert.equal(branched.omit_top_tube, true);
  assert.equal(branched.omit_down_tube, true);
  assert.deepEqual(branched.extra_tubes.map(tube => [
    tube.id, tube.start.tube, tube.end.tube,
  ]), [
    ['montante-ramo', 'bb_shell', 'trave-principale'],
    ['trave-principale', 'seat_tube', 'head_tube'],
  ]);

  // 4. Flat and effective-geometry documents are accepted without normalization.
  for (const document of [road, road.geometry, flatStep, assembly]) {
    assert.equal(topologyPresets(document).length, 4);
    assert.equal(topologyPresetPayload(document, 'diamond').changes.topology, null);
  }

  // 5. Components outside the topology are never modified, even when a preset
  //    changes the topology of an assembly that already has components.
  const mounted = copy(assembly);
  mounted.accessories = [{id: 'water', tube: 'down_tube', equipment: 'bosses'}];
  mounted.pump = {tube: 'seat_tube'};
  mounted.cables = {guides: [{id: 'guide-a', tube: 'seat_tube'}]};
  mounted.cargo = {frame_bag: {outline_mm: [[70, 140], [140, 270], [-10, 280]]}};
  for (const id of ['diamond', 'step-through']) {
    const payload = topologyPresetPayload(mounted, id);
    const updated = applyTopology(mounted, payload.changes.topology);
    assert.deepEqual(withoutTopology(updated), withoutTopology(mounted));
  }

  // 6. Explicit blockers. Each reason carries a stable code, a message key and
  //    values so the UI can explain the refusal instead of applying partially.
  const blocked = (document, id) => topologyPresets(document).find(preset => preset.id === id);
  const locked = copy(road);
  locked.constraints = {...locked.constraints, frame_locked: true};
  for (const preset of topologyPresets(locked)) {
    assert.equal(preset.available, false);
    assert.equal(preset.blockers[0].code, TOPOLOGY_PRESET_REASONS.frameLocked);
  }
  const seatless = copy(road);
  seatless.geometry.topology = {omit_top_tube: true, omit_seat_tube: true};
  for (const preset of topologyPresets(seatless)) {
    assert.equal(preset.available, false);
    assert.equal(preset.blockers[0].code, TOPOLOGY_PRESET_REASONS.seatTubeLess);
  }
  const hosted = copy(road);
  hosted.geometry.rear_triangle = {stays: {chain_drive: {start_host: {tube: 'head_tube', fraction: 0.5}}}};
  for (const preset of topologyPresets(hosted)) {
    assert.equal(preset.available, false);
    assert.equal(preset.blockers[0].code, TOPOLOGY_PRESET_REASONS.rearStayHost);
  }

  const topAccessory = copy(assembly);
  topAccessory.accessories = [{id: 'top-bag', tube: 'top_tube', equipment: 'bosses'}];
  assert.equal(blocked(topAccessory, 'diamond').available, true);
  assert.equal(blocked(topAccessory, 'step-through').available, false);
  assert.equal(blocked(topAccessory, 'step-through').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.accessoryHost);
  assert.equal(blocked(topAccessory, 'step-through').blockers[0].values.tube, 'top_tube');
  assert.equal(blocked(topAccessory, 'step-through').blockers[0].values.tubeKey, 'tube.role.top_tube');

  const downAccessory = copy(assembly);
  downAccessory.accessories = [{id: 'down-bag', tube: 'down_tube', equipment: 'bosses'}];
  assert.equal(blocked(downAccessory, 'step-through').available, true);
  assert.equal(blocked(downAccessory, 'branched').available, false);
  assert.equal(blocked(downAccessory, 'branched').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.accessoryHost);

  const autoBag = copy(assembly);
  autoBag.cargo = {frame_bag: {}};
  assert.equal(blocked(autoBag, 'diamond').available, true);
  assert.equal(blocked(autoBag, 'step-through').available, false);
  assert.equal(blocked(autoBag, 'step-through').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.frameBagOutline);
  const customBag = copy(autoBag);
  customBag.cargo.frame_bag.outline_mm = [[70, 140], [140, 270], [-10, 280]];
  assert.equal(blocked(customBag, 'step-through').available, true);

  const marked = copy(road);
  marked.appearance = {marks: [{tube: 'top_tube', station_pct: 20}]};
  assert.equal(blocked(marked, 'diamond').available, true);
  assert.equal(blocked(marked, 'step-through').available, false);
  assert.equal(blocked(marked, 'step-through').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.appearanceMark);

  const pump = copy(assembly);
  pump.pump = {tube: 'top_tube'};
  assert.equal(blocked(pump, 'diamond').available, true);
  assert.equal(blocked(pump, 'step-through').available, false);
  assert.equal(blocked(pump, 'step-through').blockers[0].code, TOPOLOGY_PRESET_REASONS.pumpHost);

  const topGuide = copy(assembly);
  topGuide.cables = {guides: [{id: 'guide-a', tube: 'top_tube'}]};
  assert.equal(blocked(topGuide, 'step-through').available, false);
  assert.equal(blocked(topGuide, 'step-through').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.cableGuideHost);
  const downGuide = copy(assembly);
  downGuide.cables = {guides: [{id: 'guide-a', tube: 'down_tube'}]};
  assert.equal(blocked(downGuide, 'step-through').available, true);
  assert.equal(blocked(downGuide, 'branched').available, false);
  assert.equal(blocked(downGuide, 'branched').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.cableGuideHost);

  const overridden = copy(road);
  overridden.geometry.tube_overrides = {top_tube: {code: 'custom', trim_start: 0, reverse: false}};
  assert.equal(blocked(overridden, 'diamond').available, true);
  assert.equal(blocked(overridden, 'step-through').available, false);
  assert.equal(blocked(overridden, 'step-through').blockers[0].code,
    TOPOLOGY_PRESET_REASONS.customTube);

  // 7. Separate study types are refused as a whole, never offered as a frame preset.
  for (const kind of ['tandem', 'bakfiets', 'beam', 'power_unit', 'graph', 'motor_gearbox', 'recumbent']) {
    const study = {kind, reach: 382, stack: 575};
    for (const preset of topologyPresets(study)) {
      assert.equal(preset.available, false);
      assert.equal(preset.blockers[0].code, TOPOLOGY_PRESET_REASONS.unsupportedDocument);
      assert.equal(preset.blockers[0].messageKey, 'topology.preset.error.unsupportedDocument');
    }
    assert.throws(() => topologyPresetPayload(study, 'diamond'), TopologyPresetError);
  }

  const explicitFrame = copy(road);
  explicitFrame.kind = 'frame';
  assert.equal(topologyPresets(explicitFrame).every(preset => preset.available), true);

  // 8. Unknown presets and blocked presets throw the explicit contract error.
  assert.throws(() => topologyPresetPayload(road, 'unknown'), error => {
    assert.ok(error instanceof TopologyPresetError);
    assert.equal(error.code, TOPOLOGY_PRESET_REASONS.unknownPreset);
    assert.equal(error.messageKey, 'topology.preset.error.unknownPreset');
    assert.equal(error.presetId, 'unknown');
    return true;
  });
  assert.throws(() => topologyPresetPayload(locked, 'mixte'), error => {
    assert.ok(error instanceof TopologyPresetError);
    assert.equal(error.code, TOPOLOGY_PRESET_REASONS.frameLocked);
    assert.equal(error.presetId, 'mixte');
    return true;
  });

  // 9. Returned topology is a clone; mutating it cannot change the next request.
  const first = topologyPresetPayload(road, 'mixte').changes.topology;
  first.extra_tubes[0].start.fraction = 0.99;
  assert.equal(topologyPresetPayload(road, 'mixte').changes.topology.extra_tubes[0].start.fraction, 0.45);

  // Integrated UI catalogs cover every preset/reason in all six Studio languages.
  const assets = path.join(ROOT, 'src/bikecraft/studio_assets');
  const {messages} = await import(path.join(assets, 'messages.js'));
  const catalogs = {
    it:Object.fromEntries(Object.entries(messages).map(([key,value]) => [key,value.it])),
    en:Object.fromEntries(Object.entries(messages).map(([key,value]) => [key,value.en])),
  };
  for (const [locale,exportName] of [['de','german'],['es','spanish'],['fr','french'],['pt','portuguese']]) {
    catalogs[locale] = (await import(path.join(assets, `messages-${locale}.js`)))[exportName];
  }
  const placeholders = value => [...value.matchAll(/\{([a-zA-Z]+)\}/g)].map(match => match[1]).sort();
  for (const key of [...Object.keys(TOPOLOGY_PRESET_MESSAGES),'topology.preset.current','topology.preset.info','topology.preset.reason']) {
    for (const [locale,catalog] of Object.entries(catalogs)) {
      assert.ok(catalog[key]?.trim(), `${locale}: missing ${key}`);
      assert.deepEqual(placeholders(catalog[key]),placeholders(catalogs.en[key]),`${locale}: placeholders ${key}`);
    }
  }
  const {sameTopology} = await import(path.join(assets, 'topology-preset-ui.js'));
  assert.ok(sameTopology(undefined,null));
  assert.ok(sameTopology({omit_top_tube:true,omit_down_tube:false,extra_tubes:[],joints:[]},{omit_top_tube:true}));
  assert.equal(sameTopology({omit_down_tube:true},null),false);
  assert.equal(sameTopology({extra_tubes:[{diameter_mm:28.6}]},{extra_tubes:[{diameter_mm:31.8}]}),false);
  assert.equal(sameTopology({extra_tubes:[{start:{fraction:0}}]},{extra_tubes:[{start:{fraction:1}}]}),false);

  console.log('topology presets tests passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
