/** Intersect a triangle mesh with an axis-aligned plane in model millimetres.
 *
 * Input is an interleaved Float32Array: position XYZ, normal XYZ, colour RGB,
 * repeated for each triangle vertex. Output is pairs of XYZ endpoints for GL
 * LINES. The input is never modified. Classification uses exact numeric plane
 * comparisons: no tolerance turns a nearby triangle into a false crossing.
 * Triangles wholly in the plane and zero-area triangles are ignored; isolated
 * tangent vertices do not form segments. A non-coplanar triangle with an edge
 * in the plane contributes that edge. Shared mesh edges may occur twice; no
 * global deduplication, loop construction, or filled-section claim is made.
 * Non-finite triangles are ignored. Runtime and allocation are O(triangles).
 */
export function sectionSegments(buffer, axis, position) {
  if (!(buffer instanceof Float32Array) || buffer.length % 27 !== 0) {
    throw new TypeError("Expected an interleaved Float32Array of triangles");
  }
  if (!Number.isInteger(axis) || axis < 0 || axis > 2 || !Number.isFinite(position)
      || !Number.isFinite(Math.fround(position))) {
    throw new RangeError("Expected axis 0, 1 or 2 and a finite plane position");
  }
  const result = new Float32Array((buffer.length / 27) * 6);
  const vertices = [[0, 0, 0], [0, 0, 0], [0, 0, 0]];
  const distances = [0, 0, 0];
  const cuts = [[0, 0, 0], [0, 0, 0]];
  let used = 0;
  for (let offset = 0; offset < buffer.length; offset += 27) {
    let finite = true;
    for (let i = 0; i < 3; i++) {
      for (let j = 0; j < 3; j++) {
        const value = buffer[offset + i * 9 + j];
        finite &&= Number.isFinite(value);
        vertices[i][j] = value;
      }
      distances[i] = vertices[i][axis] - position;
    }
    if (!finite || distances.every(value => value === 0)) continue;
    const [a, b, c] = vertices;
    const abx = b[0] - a[0], aby = b[1] - a[1], abz = b[2] - a[2];
    const acx = c[0] - a[0], acy = c[1] - a[1], acz = c[2] - a[2];
    const nx = aby * acz - abz * acy, ny = abz * acx - abx * acz, nz = abx * acy - aby * acx;
    if (nx === 0 && ny === 0 && nz === 0) continue;
    let count = 0;
    for (let i = 0; i < 3; i++) {
      if (distances[i] === 0) {
        for (let k = 0; k < 3; k++) cuts[count][k] = vertices[i][k];
        count++;
      }
    }
    for (let i = 0; i < 3; i++) {
      const j = (i + 1) % 3;
      if ((distances[i] < 0 && distances[j] > 0) || (distances[i] > 0 && distances[j] < 0)) {
        const t = distances[i] / (distances[i] - distances[j]);
        for (let k = 0; k < 3; k++) cuts[count][k] = vertices[i][k] + t * (vertices[j][k] - vertices[i][k]);
        cuts[count][axis] = position;
        count++;
      }
    }
    if (count !== 2 || cuts[0].every((value, index) => Math.fround(value) === Math.fround(cuts[1][index]))) continue;
    result.set(cuts[0], used);
    result.set(cuts[1], used + 3);
    used += 6;
  }
  return result.slice(0, used);
}
