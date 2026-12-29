// Runs the previous Online Studio's archive code (the original Online archive adapter) unchanged,
// with localStorage in memory and its core preview replaced by the identity (the
// documents given are already normalised). Prints the stored record.
// tests/fixtures/online-archive-v1.json came from
//   node old-online-archive.cjs /path/to/old/adapter.js examples/albarda-custom-m.json 'reach.json::reach +7, saddle back'
// with reach.json the same project at reach 389.
const fs = require('node:fs');
const [adapterPath, ...docs] = process.argv.slice(2);
const src = fs.readFileSync(adapterPath, 'utf8');
const start = src.indexOf('  // --- Project archive in this browser');
const end = src.indexOf('  // --- Not part of the online edition');
const section = src.slice(start, end);
const store = new Map();
const localStorage = { getItem: k => store.has(k) ? store.get(k) : null, setItem: (k, v) => store.set(k, String(v)) };
class DemoError extends Error { constructor(status, message, code) { super(message); this.status = status; this.code = code; } }
const diagnostic = id => id;
const preview = async document => ({ document });
const ARCHIVE_KEY = "bikecraft-static-demo-archive-v1", MAX_DOCUMENT_BYTES = 512_000, ARCHIVE_MAX_BYTES = 4_000_000, ARCHIVE_MAX_ENTRIES = 24;
const run = new Function('localStorage', 'DemoError', 'diagnostic', 'preview', 'ARCHIVE_KEY', 'MAX_DOCUMENT_BYTES', 'ARCHIVE_MAX_BYTES', 'ARCHIVE_MAX_ENTRIES', 'crypto',
  section + '\nreturn { archiveSave, archiveList, archiveGet };');
const api = run(localStorage, DemoError, diagnostic, preview, ARCHIVE_KEY, MAX_DOCUMENT_BYTES, ARCHIVE_MAX_BYTES, ARCHIVE_MAX_ENTRIES, globalThis.crypto);
(async () => {
  for (const spec of docs) {
    const [file, note] = spec.split('::');
    const document = JSON.parse(fs.readFileSync(file, 'utf8'));
    await api.archiveSave(note ? { document, note } : { document });
  }
  process.stdout.write(store.get(ARCHIVE_KEY));
})();
