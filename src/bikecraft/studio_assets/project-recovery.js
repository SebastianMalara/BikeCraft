// A browser copy of the open design that a download could lose. A browser
// cannot report whether a download reached the disk, so Studio keeps one copy
// here until the user confirms the file, reopens it, restores it or discards
// it (#138).
const copyKey = "bikecraft:studio-recovery:v1";
const format = "bikecraft-recovery-v1";
// Studio opens JSON projects up to 512 kB; the copy leaves room for indentation.
const maxCharacters = 2_000_000;

function valid(record) {
  return record?.format === format && record.document && typeof record.document === "object"
    && !Array.isArray(record.document) && typeof record.saved_at === "string";
}

// Returns the stored record, or undefined when the browser refuses storage.
export function keepCopy(document, {reason, dirty, name}) {
  const record = {format, reason, dirty:Boolean(dirty), name:String(name ?? ""), saved_at:new Date().toISOString(), document};
  try {
    const serialized = JSON.stringify(record);
    if (serialized.length > maxCharacters) return undefined;
    localStorage.setItem(copyKey, serialized);
    return {...record, key:JSON.stringify(document)};
  } catch {
    return undefined;
  }
}

export function readCopy() {
  try {
    const record = JSON.parse(localStorage.getItem(copyKey));
    if (valid(record)) return {...record, key:JSON.stringify(record.document)};
  } catch {}
  return undefined;
}

export function clearCopy() {
  try { localStorage.removeItem(copyKey); } catch {}
}
