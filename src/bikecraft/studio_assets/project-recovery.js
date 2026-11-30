// A browser copy of the design that a download or a reload could lose. A
// browser cannot report whether a download reached the disk, and a reload
// starts from the host's project. Each save replaces the one copy here; it
// stays until the next save or until the user discards it (#138, #142).
const copyKey = "bikecraft:studio-recovery:v1";
const reloadKey = "bikecraft:studio-recovery-reload:v1";
const format = "bikecraft-recovery-v1";
// Studio opens JSON projects up to 512 kB; the copy leaves room for indentation.
const maxCharacters = 2_000_000;

function valid(record) {
  return record?.format === format && record.document && typeof record.document === "object"
    && !Array.isArray(record.document) && typeof record.saved_at === "string";
}

// Returns the stored record, or undefined when the browser refuses storage.
export function keepCopy(document, {reason, dirty, name}) {
  const record = {format, reason, dirty:Boolean(dirty), name:String(name ?? ""), saved_at:new Date().toISOString(),
    reopened:false, document};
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

// Records what happened to the copy: reopened (the user has this revision or
// a newer file) or offered at a start. The copy itself stays.
export function markCopy(fields) {
  const record = readCopy();
  if (!record) return undefined;
  try {
    const {key, ...stored} = record;
    localStorage.setItem(copyKey, JSON.stringify({...stored, ...fields}));
    return {...record, ...fields};
  } catch {
    return undefined;
  }
}

export function clearCopy() {
  try { localStorage.removeItem(copyKey); } catch {}
}

// Marks the next page load of this tab as the reload the user asked for.
export function markReload() {
  try {
    sessionStorage.setItem(reloadKey, "1");
    return true;
  } catch {
    return false;
  }
}

export function takeReload() {
  try {
    const requested = sessionStorage.getItem(reloadKey) === "1";
    sessionStorage.removeItem(reloadKey);
    return requested;
  } catch {
    return false;
  }
}
