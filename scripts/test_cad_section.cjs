// Run with node scripts/test_cad_section.cjs; imports the browser ES module unchanged.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
  const source = fs.readFileSync(path.join(__dirname, '../src/bikecraft/studio_assets/cad-section.js'));
  const {sectionSegments} = await import('data:text/javascript;base64,' + source.toString('base64'));
  const mesh = (...triangles) => new Float32Array(triangles.flatMap(triangle =>
    triangle.flatMap(point => [...point, 7, 8, 9, .1, .2, .3])));
  const segment = (points, axis, pos) => [...sectionSegments(mesh(points), axis, pos)];
  const p = [[-1,0,0], [1,2,0], [1,0,2]];
  const copy = mesh(p), original = copy.slice();
  assert.deepEqual([...sectionSegments(copy,0,0)], [0,1,0,0,0,1]);
  assert.deepEqual(copy, original);
  assert.deepEqual(segment([[0,0,0],[-1,2,0],[1,0,2]],0,0), [0,0,0,0,1,1]);
  assert.deepEqual(segment([[0,0,0],[0,2,0],[1,0,2]],0,0), [0,0,0,0,2,0]);
  assert.deepEqual(segment([[0,0,0],[1,2,0],[1,0,2]],0,0), []); // tangent
  assert.deepEqual(segment([[0,0,0],[0,2,0],[0,0,2]],0,0), []); // coplanar
  assert.deepEqual(segment([[-1,0,0],[0,0,0],[1,0,0]],0,0), []); // zero area
  assert.deepEqual(segment([[-1,0,0],[1,0,0],[1,2,0]],1,1), [1,1,0,0,1,0]);
  assert.deepEqual(segment([[0,0,-1],[2,0,1],[0,2,1]],2,0), [1,0,0,0,1,0]);
  assert.deepEqual(segment([[1e-7,0,0],[1,2,0],[1,0,2]],0,0), []); // no epsilon expansion
  assert.deepEqual([...sectionSegments(mesh([[0,0,0],[0,2,0],[1,0,2]], [[0,0,0],[0,2,0],[-1,0,2]]),0,0)],
    [0,0,0,0,2,0,0,0,0,0,2,0]); // duplicate shared edges allowed
  assert.deepEqual([...sectionSegments(mesh([[NaN,0,0],[1,2,0],[-1,0,2]],p),0,0)], [0,1,0,0,0,1]);
  const faces = [
    [[-1,-1,-1],[1,-1,-1],[1,1,-1]], [[-1,-1,-1],[1,1,-1],[-1,1,-1]],
    [[-1,-1,1],[1,1,1],[1,-1,1]], [[-1,-1,1],[-1,1,1],[1,1,1]],
    [[-1,-1,-1],[1,-1,1],[1,-1,-1]], [[-1,-1,-1],[-1,-1,1],[1,-1,1]],
    [[-1,1,-1],[1,1,-1],[1,1,1]], [[-1,1,-1],[1,1,1],[-1,1,1]],
    [[-1,-1,-1],[-1,1,-1],[-1,1,1]], [[-1,-1,-1],[-1,1,1],[-1,-1,1]],
    [[1,-1,-1],[1,1,1],[1,1,-1]], [[1,-1,-1],[1,-1,1],[1,1,1]],
  ];
  for (const axis of [0,1,2]) {
    const result = sectionSegments(mesh(...faces),axis,0);
    assert.equal(result.length, 8 * 6);
    let length = 0;
    for (let i = 0; i < result.length; i += 6) {
      assert.equal(result[i+axis], 0);
      assert.equal(result[i+3+axis], 0);
      length += Math.hypot(result[i]-result[i+3], result[i+1]-result[i+4], result[i+2]-result[i+5]);
    }
    assert.equal(length, 8); // perimeter of a 2 × 2 cube section
    assert.equal(sectionSegments(mesh(...faces),axis,2).length, 0);
  }
  assert.throws(() => sectionSegments(new Float32Array(2),0,0), TypeError);
  assert.throws(() => sectionSegments(mesh(p),3,0), RangeError);
  assert.throws(() => sectionSegments(mesh(p),0,Infinity), RangeError);
  console.log('CAD section tests passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
