// BikeCraft Online export worker (U5). The page starts it on the first export
// (app/src/export_job.rs): it loads the export module and the DejaVu faces once,
// then encodes each job ({id, job: JSON}) and transfers the bytes back. Progress
// messages carry `stage`; results carry `ok` with `bytes` or `error`.
import init, { set_fonts, run } from './export/bikecraft_export.js';

let ready = null, loaded = false;

async function bytes(path) {
  const response = await fetch(new URL(path, import.meta.url));
  if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

function load() {
  ready ??= Promise.all([init(), bytes('fonts/DejaVuSans.ttf'), bytes('fonts/DejaVuSansMono.ttf')])
    .then(([, sans, mono]) => {
      set_fonts(sans, mono);
      loaded = true;
    })
    .catch((error) => {
      ready = null; // the next export tries again
      throw error;
    });
  return ready;
}

function isFatal(error) {
  return error instanceof WebAssembly.RuntimeError
    || error instanceof WebAssembly.CompileError
    || error instanceof WebAssembly.LinkError;
}

self.onmessage = async ({ data: { id, job } }) => {
  try {
    if (!loaded) self.postMessage({ id, stage: 'loading' });
    await load();
    self.postMessage({ id, stage: 'encoding' });
    const out = run(job);
    self.postMessage({ id, ok: true, bytes: out.buffer }, [out.buffer]);
  } catch (error) {
    const fatal = isFatal(error);
    if (fatal) {
      ready = null;
      loaded = false;
    }
    self.postMessage({ id, ok: false, fatal, error: String(error?.message ?? error) });
  }
};
