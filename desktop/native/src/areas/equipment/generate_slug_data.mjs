// Maintenance tool only: native builds embed the resulting table and need no JS.
// Match Studio's NFKD / Mark removal / lowercase ASCII slug, including marks
// newer than the system Python Unicode tables. Regenerate with Node when
// updating Unicode; output remains [codepoint, ASCII expansion] pairs.
import fs from 'node:fs';
const table = [];
for (let code = 128; code <= 0x10ffff; code++) {
  const character = String.fromCodePoint(code);
  if (/\p{Mark}/u.test(character)) { table.push([code, '']); continue; }
  const normalized = character.normalize('NFKD').replace(/\p{Mark}/gu, '').toLowerCase();
  if (/[a-z0-9]/.test(normalized)) table.push([code, normalized.replace(/[^a-z0-9]/g, '-')]);
}
fs.writeFileSync(new URL('./slug_data.json', import.meta.url), JSON.stringify(table));
