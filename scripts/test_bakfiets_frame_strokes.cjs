// Run: node scripts/test_bakfiets_frame_strokes.cjs
// Pure regression for the long-john side and top view strokes. No browser.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const CARGO = ['Head_tube_PROXY', 'bakfiets_front_head', 'bakfiets_upper_boom', 'bakfiets_lower_boom'];
const BASE = {
  diamond: ['chain_drive', 'chain_left', 'down_tube', 'seat_drive', 'seat_left', 'seat_tube', 'top_tube'],
  'step-through': ['chain_drive', 'chain_left', 'down_tube', 'seat_drive', 'seat_left', 'seat_tube'],
  mixte: ['chain_drive', 'chain_left', 'down_tube', 'seat_drive', 'seat_left', 'seat_tube'],
  branched: ['chain_drive', 'chain_left', 'seat_drive', 'seat_left', 'seat_tube'],
};
const EXTRA = {
  diamond: [],
  'step-through': [],
  mixte: ['extra_tube_longherone-destro', 'extra_tube_longherone-sinistro'],
  branched: ['extra_tube_montante-ramo', 'extra_tube_trave-principale'],
};

const close = (a, b, label) => {
  assert.equal(a.length, b.length, label + ' length');
  a.forEach((value, index) => assert.ok(Math.abs(value - b[index]) < 1e-9,
    `${label}[${index}]: ${value} != ${b[index]}`));
};
const points = (strokes, id) => strokes.find(stroke => stroke.member === id)?.points;

(async () => {
  const module = await import('file://' + path.join(__dirname, '../src/bikecraft/studio_assets/bakfiets.js'));
  const variants = JSON.parse(fs.readFileSync(path.join(__dirname,
    '../tests/fixtures/bakfiets-topology/variants.json'), 'utf8'));
  for (const [variant, fixture] of Object.entries(variants)) {
    const strokes = module.bakfietsFrameStrokes(fixture.result, fixture.document);
    const ids = strokes.map(stroke => stroke.member);
    assert.equal(new Set(ids).size, ids.length, variant + ' has duplicate member strokes');
    assert.deepEqual([...ids].sort(), [...BASE[variant], ...EXTRA[variant], ...CARGO].sort(), variant + ' members');
    assert.deepEqual([...ids].filter(id => !id.startsWith('extra_tube_') && !id.startsWith('bakfiets_')
      && id !== 'Head_tube_PROXY').sort(), BASE[variant], variant + ' base members');
    assert.deepEqual([...ids].filter(id => id.startsWith('extra_tube_')).sort(), EXTRA[variant],
      variant + ' extra members');

    const expected = fixture.expected;
    const ends = expected.seat_path;
    const cap = ends.at(-1), lower = ends[0];
    const length = Math.hypot(...cap.map((x,i) => x-lower[i]));
    const inset = fixture.document.geometry.seat_joint_inset ?? 40;
    const joint = cap.map((x,i) => x-inset*(x-lower[i])/length);
    if (expected.top_tube) {
      close(points(strokes, 'top_tube')[0], joint, variant + ' top start');
      close(points(strokes, 'top_tube').at(-1), expected.top_tube[1], variant + ' top end');
    } else {
      assert.equal(points(strokes, 'top_tube'), undefined, variant + ' has no top tube');
    }
    if (expected.down_tube) {
      close(points(strokes, 'down_tube')[0], expected.down_tube[0], variant + ' down start');
      close(points(strokes, 'down_tube').at(-1), expected.down_tube[1], variant + ' down end');
    } else {
      assert.equal(points(strokes, 'down_tube'), undefined, variant + ' has no down tube');
    }
    if (expected.seat_path) {
      close(points(strokes, 'seat_tube')[0], expected.seat_path[0], variant + ' seat start');
      close(points(strokes, 'seat_tube').at(-1), expected.seat_path.at(-1), variant + ' seat end');
    }
    for (const [id, ends] of Object.entries(expected.extra_tubes)) {
      close(points(strokes, 'extra_tube_' + id)[0], ends[0], variant + ' ' + id + ' start');
      close(points(strokes, 'extra_tube_' + id).at(-1), ends[1], variant + ' ' + id + ' end');
    }
    close(points(strokes, 'chain_left')[0], expected.chainstay[0], variant + ' chain start');
    close(points(strokes, 'chain_left').at(-1), expected.chainstay.at(-1), variant + ' chain end');
    close(points(strokes, 'seat_left')[0], [joint[0],expected.seatstay[0][1],joint[2]], variant + ' seatstay start');
    close(points(strokes, 'seat_left').at(-1), expected.seatstay[1], variant + ' seatstay end');

    const anchors = fixture.result.frame_connectivity.anchors_mm;
    const cargo = fixture.result.frame_connectivity.members;
    for (const [id, ends] of Object.entries(cargo)) {
      for (const [index, point] of points(strokes, id).entries()) {
        close(point, anchors[ends[index]], variant + ' ' + id + ' anchor ' + ends[index]);
      }
    }
    assert.ok(points(strokes, 'bakfiets_upper_boom'), variant + ' upper cargo boom');
  }

  // Removing a member from the resolved graph removes its stroke; the renderer
  // never falls back to the old hard-coded strokes.
  const diamond = structuredClone(variants.diamond);
  diamond.result.frame_connectivity.base_frame.members =
    diamond.result.frame_connectivity.base_frame.members.filter(member => member.id !== 'top_tube');
  assert.equal(points(module.bakfietsFrameStrokes(diamond.result, diamond.document), 'top_tube'), undefined,
    'graph membership drives the strokes');

  // A frame without the optional joint geometry still yields a topology-shaped
  // drawing: the head endpoints are the fallback joints and nothing throws.
  const bare = module.bakfietsFrameStrokes(variants.diamond.result, {geometry: {}});
  assert.ok(points(bare, 'top_tube'), 'top tube without joint insets');
  close(points(bare, 'top_tube').at(-1), variants.diamond.result.neutral.middle_top_mm,
    'top tube falls back to the head top');

  // Assembly documents carry the frame geometry under `frame`; the graph is
  // unchanged, so the same members must appear.
  const assembly = module.bakfietsFrameStrokes(variants.mixte.result,
    {assembly_version: 1, frame: variants.mixte.document});
  assert.deepEqual(assembly.map(stroke => stroke.member).sort(),
    [...BASE.mixte, ...EXTRA.mixte, ...CARGO].sort(), 'assembly frame geometry');

  console.log('bakfiets frame strokes ok');
})().catch(error => { console.error(error); process.exit(1); });
