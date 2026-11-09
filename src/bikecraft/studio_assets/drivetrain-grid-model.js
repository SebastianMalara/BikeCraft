// Pure layout rules for the drivetrain grids. Every function takes the saved
// drivetrain and returns the exact `changes` object for one atomic
// `assembly.drivetrain` edit, or throws an Error whose `code` names the refusal.
// Positions are whole tooth counts, so the grid scale never depends on content.
export const MIN_TEETH = 8;
export const MAX_TEETH = 100;

export const PARTS = Object.freeze({
  chainrings: Object.freeze({
    selection: "selected_chainring", limit: 3, thickness: 3, step: 5, first: 47.5,
    outward: 1, // A larger ring sits further out, as in the default crankset.
    order: (a, b) => b.teeth - a.teeth,
    presets: Object.freeze([
      Object.freeze({id: "gravel1x", teeth: Object.freeze([40])}),
      Object.freeze({id: "mtb1x", teeth: Object.freeze([32])}),
      Object.freeze({id: "road2x", teeth: Object.freeze([50, 34])}),
      Object.freeze({id: "gravel2x", teeth: Object.freeze([46, 30])}),
      Object.freeze({id: "touring3x", teeth: Object.freeze([48, 36, 26])}),
    ]),
  }),
  cassette: Object.freeze({
    selection: "selected_cog", limit: 14, thickness: 2, step: 4, first: 42,
    outward: -1, // A smaller sprocket sits further out, as in the default cassette.
    order: (a, b) => a.teeth - b.teeth,
    presets: Object.freeze([
      Object.freeze({id: "road", teeth: Object.freeze([11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32])}),
      Object.freeze({id: "gravel", teeth: Object.freeze([11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42])}),
      Object.freeze({id: "mtb", teeth: Object.freeze([11, 13, 15, 18, 21, 24, 28, 32, 36, 42, 50])}),
      Object.freeze({id: "mtb12", teeth: Object.freeze([10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52])}),
    ]),
  }),
});

function refusal(code, details = {}) {
  return Object.assign(new Error(code), {code, ...details});
}

function validTeeth(teeth) {
  if (!Number.isInteger(teeth) || teeth < MIN_TEETH || teeth > MAX_TEETH) throw refusal("range", {teeth});
}

function pitchDiameter(drivetrain, teeth) {
  return drivetrain.chain_pitch_mm / Math.sin(Math.PI / teeth);
}

function free(rows, chainline, thickness) {
  return chainline >= 0 && chainline < 150 &&
    rows.every((row) => Math.abs(row.chainline_mm - chainline) >= (row.thickness_mm + thickness) / 2 - 1e-9);
}

// Choose a free chain line that keeps the physical order (larger rings outward,
// smaller sprockets outward) whenever the existing rows leave room for it, and
// otherwise any free line, so a dense legacy layout never blocks an edit.
function placeChainline(part, rows, teeth, thickness, preferred) {
  const sign = part.outward;
  const lower = rows.filter((row) => row.teeth < teeth).sort((a, b) => b.teeth - a.teeth)[0];
  const upper = rows.filter((row) => row.teeth > teeth).sort((a, b) => a.teeth - b.teeth)[0];
  const inOrder = (value) => (!lower || sign * value > sign * lower.chainline_mm) &&
    (!upper || sign * value < sign * upper.chainline_mm);
  const targets = [];
  if (preferred !== undefined) targets.push(preferred);
  if (lower && upper) targets.push((lower.chainline_mm + upper.chainline_mm) / 2);
  if (lower) targets.push(lower.chainline_mm + sign * part.step);
  if (upper) targets.push(upper.chainline_mm - sign * part.step);
  targets.push(part.first);
  const candidates = [];
  for (let offset = 0; offset < 150; offset += 0.5) {
    for (const base of targets) candidates.push(base + offset, base - offset);
  }
  const usable = (value) => free(rows, value, thickness);
  const chainline = candidates.find((value) => usable(value) && inOrder(value)) ?? candidates.find(usable);
  if (chainline === undefined) throw refusal("noSpace");
  return Math.round(chainline * 1000) / 1000;
}

function ordered(part, rows) {
  return rows.map((row, index) => ({row, index})).sort((a, b) => part.order(a.row, b.row) || a.index - b.index);
}

// `selected` is a row object; the result follows it through the reordering.
function finish(key, drivetrain, rows, selectedRow) {
  const part = PARTS[key];
  const list = ordered(part, rows).map(({row}) => row);
  const found = list.indexOf(selectedRow);
  return {[key]: list, [part.selection]: found < 0 ? Math.min(drivetrain[part.selection], list.length - 1) : found};
}

function retarget(drivetrain, row, teeth) {
  const next = {...row, teeth};
  if (row.teeth !== teeth && next.outer_diameter_mm != null &&
      next.outer_diameter_mm + 1e-9 < pitchDiameter(drivetrain, teeth)) {
    delete next.outer_diameter_mm; // The saved envelope no longer covers the pitch circle.
  }
  return next;
}

export function addElement(drivetrain, key, teeth, {cleared = false} = {}) {
  const part = PARTS[key];
  validTeeth(teeth);
  const rows = cleared ? [] : drivetrain[key];
  if (rows.length >= part.limit) throw refusal("limit", {limit: part.limit});
  if (rows.some((row) => row.teeth === teeth)) throw refusal("occupied", {teeth});
  const row = {teeth, chainline_mm: placeChainline(part, rows, teeth, part.thickness), thickness_mm: part.thickness};
  return finish(key, drivetrain, [...rows, row], cleared ? row : drivetrain[key][drivetrain[part.selection]]);
}

export function moveElement(drivetrain, key, index, teeth) {
  const part = PARTS[key];
  validTeeth(teeth);
  const rows = drivetrain[key];
  const moving = rows[index];
  if (!moving) throw refusal("missing", {index});
  if (moving.teeth === teeth) return null;
  if (rows.some((row, other) => other !== index && row.teeth === teeth)) throw refusal("occupied", {teeth});
  const others = rows.filter((_, other) => other !== index);
  const next = retarget(drivetrain, moving, teeth);
  next.chainline_mm = placeChainline(part, others, teeth, moving.thickness_mm, moving.chainline_mm);
  const result = rows.map((row, other) => other === index ? next : row);
  return finish(key, drivetrain, result, rows[drivetrain[part.selection]] === moving ? next : rows[drivetrain[part.selection]]);
}

export function removeElement(drivetrain, key, index) {
  const part = PARTS[key];
  const rows = drivetrain[key];
  if (!rows[index]) throw refusal("missing", {index});
  if (rows.length <= 1) throw refusal("minimum");
  const selected = rows[drivetrain[part.selection]];
  const remaining = rows.filter((_, other) => other !== index);
  const kept = selected === rows[index] ? remaining[Math.min(index, remaining.length - 1)] : selected;
  return finish(key, drivetrain, remaining, kept);
}

export function selectElement(drivetrain, key, index) {
  const part = PARTS[key];
  if (!drivetrain[key][index]) throw refusal("missing", {index});
  return drivetrain[part.selection] === index ? null : {[part.selection]: index};
}

// A preset replaces tooth counts rank by rank. Rows that survive keep their
// own chain line, thickness and bolt data; extra preset teeth get fresh slots.
export function applyPreset(drivetrain, key, presetTeeth, {cleared = false} = {}) {
  const part = PARTS[key];
  const wanted = [...presetTeeth].sort((a, b) => part.order({teeth: a}, {teeth: b}));
  if (wanted.length > part.limit) throw refusal("limit", {limit: part.limit});
  wanted.forEach(validTeeth);
  const current = cleared ? [] : ordered(part, drivetrain[key]).map(({row}) => row);
  const selectedRank = cleared ? 0 : current.indexOf(drivetrain[key][drivetrain[part.selection]]);
  const rows = [];
  const pending = [];
  wanted.forEach((teeth, rank) => {
    if (current[rank]) rows.push(retarget(drivetrain, current[rank], teeth));
    else pending.push(teeth);
  });
  for (const teeth of pending) {
    rows.push({teeth, chainline_mm: placeChainline(part, rows, teeth, part.thickness), thickness_mm: part.thickness});
  }
  const list = ordered(part, rows).map(({row}) => row);
  return {[key]: list, [part.selection]: Math.max(0, Math.min(selectedRank, list.length - 1))};
}

export function summary(rows) {
  return {count: rows.length, teeth: rows.map((row) => row.teeth)};
}

export function nearestFree(rows, wanted) {
  const taken = new Set(rows.map((row) => row.teeth));
  for (let distance = 0; distance <= MAX_TEETH; distance++) {
    for (const teeth of [wanted + distance, wanted - distance]) {
      if (teeth >= MIN_TEETH && teeth <= MAX_TEETH && !taken.has(teeth)) return teeth;
    }
  }
  return wanted;
}
