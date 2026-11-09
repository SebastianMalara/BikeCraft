// Host-owned upper-sleeve experiment. This module owns no project or Worker.
// A revision identifies the whole host document, not merely the sleeve.
export function mountSleeveBridge(host, view) {
  let current = null, pending = null, disposed = false, generation = 0, abort = null;
  const copy = value => structuredClone(value);
  function receive(snapshot) {
    if (disposed) return;
    if (!snapshot || typeof snapshot.revision !== 'string' || !snapshot.revision ||
        typeof snapshot.ready !== 'boolean' || !('value' in snapshot)) throw new TypeError('Invalid host snapshot');
    current = copy(snapshot);
    view.render(copy(current), {busy:pending !== null});
  }
  // subscribe returns an unsubscribe function; snapshots are authoritative.
  const unsubscribe = host.subscribe(receive);
  if (typeof unsubscribe !== 'function') throw new TypeError('Host subscription needs cleanup');
  receive(host.snapshot());
  async function commit(value) {
    if (disposed || !current?.ready || pending !== null) return false;
    const ticket = ++generation, expected = current.revision;
    pending = ticket;
    abort = new AbortController();
    view.render(copy(current), {busy:true});
    try {
      // The host MUST atomically enforce expected revision and locks; a bridge
      // cannot undo a stale write once the host has accepted it.
      const result = await host.commit(copy(value), expected, abort.signal);
      if (disposed || ticket !== generation) return false;
      pending = null; abort = null;
      if (!current.ready || (current.revision !== expected && (result?.ok !== true || result.revision !== current.revision))) {
        view.render(copy(current), {busy:false});
        return false;
      }
      if (result?.ok !== true) {
        view.error(String(result?.message || 'Modifica non applicata.'));
        view.render(copy(current), {busy:false});
        return false;
      }
      // Host publishes the new snapshot before acknowledging with its revision.
      // An acknowledgement is never a replacement project or snapshot.
      if (result.revision !== current.revision) {
        view.render(copy(current), {busy:false});
        return false;
      }
      view.render(copy(current), {busy:false});
      view.accepted();
      return true;
    } catch (error) {
      if (disposed || ticket !== generation) return false;
      pending = null; abort = null;
      if (!current.ready || current.revision !== expected) { view.render(copy(current), {busy:false}); return false; }
      view.error(String(error?.message || 'Modifica non applicata.'));
      view.render(copy(current), {busy:false});
      return false;
    }
  }
  return Object.freeze({
    commit,
    dispose() {
      if (disposed) return;
      disposed = true; ++generation; pending = null; abort?.abort(); abort = null;
      unsubscribe();
      view.dispose();
    },
  });
}
