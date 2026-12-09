// Studio writes a project with JSON.stringify(document, null, 2) + "\n" after the
// WebAssembly core hands it the document as compact JSON. This checks that the
// bytes bikecraft-host saves are exactly those, for every file the round-trip test
// wrote (BIKECRAFT_ROUNDTRIP_DIR): node studio_files.cjs <dir>
const fs = require("fs");
const path = require("path");
const dir = process.argv[2];
let ok = 0;
const bad = [];
for (const name of fs.readdirSync(dir).filter((n) => n.endsWith(".compact")).sort()) {
  const base = name.slice(0, -".compact".length);
  const studio = JSON.stringify(JSON.parse(fs.readFileSync(path.join(dir, name), "utf8")), null, 2) + "\n";
  const saved = fs.readFileSync(path.join(dir, base + ".saved"), "utf8");
  if (studio === saved) ok += 1;
  else bad.push(base);
}
console.log(`${ok} identical, ${bad.length} different${bad.length ? ": " + bad.join(", ") : ""}`);
process.exit(bad.length || !ok ? 1 : 0);
