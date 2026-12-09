#!/usr/bin/env node
// Run against a local Studio server with Playwright available in NODE_PATH.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');
const os = require('node:os');
const { chromium } = require('playwright');

const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const installedWheelWitness = process.env.BIKECRAFT_INSTALLED_WHEEL_WITNESS;
const forbiddenPosts = [];
const pageErrors = [];
const width = Number(process.env.BIKECRAFT_TEST_WIDTH || 0);

async function newPage(browser, viewport) {
  if (width) viewport = {width, height:width === 844 ? 390 : width === 390 ? 844 : 768};
  const deviceScaleFactor = Math.max(1650 / viewport.width, 962 / viewport.height) + 0.01;
  const page = await browser.newPage({locale: 'it-IT', viewport, deviceScaleFactor});
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('request', (request) => {
    const pathname = new URL(request.url()).pathname;
    if (request.method() === 'POST' && /^\/api\/(preview|new|front-end|seating)$/.test(pathname)) {
      forbiddenPosts.push(pathname);
    }
  });
  return page;
}

// Observe the Studio fetch boundary. Online installs its in-page host by assigning
// fetch after initialization, so the same probe can work with either delegate.
async function probeHost(page, bootstrapFailures = []) {
  await page.addInitScript(failures => {
    let delegate = window.fetch.bind(window);
    const probe = window.__studioHostProbe = { attempts:0, responses:{} };
    Object.defineProperty(window, 'fetch', {
      configurable:true,
      get() {
        const call = delegate;
        return async (input, init) => {
          const url = new URL(input instanceof Request ? input.url : input, location.href);
          const bootstrap = url.origin === location.origin && url.pathname === '/api/project';
          const imported = url.origin === location.origin && /^\/api\/import-(bcad|csv)$/.test(url.pathname);
          const failure = bootstrap ? failures[probe.attempts++] : null;
          if (failure === 'unreachable') throw new TypeError('Injected unavailable Studio host');
          const response = await call(input, init);
          if (bootstrap && response.ok) {
            const data = await response.clone().json();
            if (failure === 'version') data.core.engine_version = '0.0.0-mismatch';
            if (failure === 'fingerprint') data.core_resources_json += ' ';
            probe.resources = data.core_resources_json;
            if (failure) return Response.json(data, {status:response.status, headers:response.headers});
          }
          if (imported) (probe.responses[url.pathname] ??= []).push({
            status:response.status, body:await response.clone().json(),
          });
          return response;
        };
      },
      set(value) { delegate = value; },
    });
  }, bootstrapFailures);
}

async function waitReady(page) {
  await page.waitForFunction(() => !document.querySelector('#save').disabled);
}

async function waitFailure(page, message) {
  await page.locator('#status.error').waitFor();
  assert.match(await page.locator('#status').innerText(), message);
  assert.equal(await page.getByRole('button', { name: 'Riprova' }).isEnabled(), true);
  for (const action of ['new', 'open', 'open-csv', 'save', 'build', 'open-drawing-export']) {
    assert.equal(await page.locator('#' + action).isDisabled(), true, action + ' should wait for recovery');
  }
}

async function keyboardRetry(page) {
  const retry = page.getByRole('button', { name: 'Riprova' });
  assert.equal(await retry.getAttribute('aria-describedby'), 'status');
  for (let tab = 0; tab < 12; tab++) {
    if (await retry.evaluate((button) => document.activeElement === button)) break;
    await page.keyboard.press('Tab');
  }
  assert.equal(await retry.evaluate((button) => document.activeElement === button), true);
  const box = await retry.boundingBox();
  const viewport = await page.evaluate(() => ({
    width: innerWidth, height: innerHeight, scrollWidth: document.documentElement.scrollWidth,
  }));
  assert.ok(box && box.x >= 0 && box.y >= 0);
  assert.ok(box.x + box.width <= viewport.width);
  assert.ok(box.y + box.height <= viewport.height);
  assert.ok(viewport.scrollWidth <= viewport.width);
  await page.keyboard.press('Enter');
  await waitReady(page);
  assert.equal(await retry.isVisible(), false);
}

function drawing(page) {
  return page.locator('#drawing svg').evaluate((svg) => {
    const geometry = svg.cloneNode(true);
    geometry.querySelectorAll('[data-standard-dimension-layer]').forEach(layer => layer.remove());
    geometry.querySelector('[data-headset-target]')?.removeAttribute('transform');
    for (const handle of geometry.querySelectorAll('[data-drag]')) handle.removeAttribute('aria-disabled');
    return geometry.outerHTML;
  });
}

async function startup404(browser) {
  const page = await newPage(browser, { width: 390, height: 844 });
  let failedLoads = 0;
  const wasm = '**/wasm/bikecraft_wasm_bg.wasm';
  await page.route(wasm, (route) => {
    failedLoads++;
    return route.fulfill({ status: 404, body: 'Injected missing WASM asset' });
  });
  try {
    await page.goto(studioUrl.href);
    await waitFailure(page, /Caricamento del motore di calcolo non riuscito/);
    assert.equal(failedLoads, 1);
    assert.equal(await page.locator('#drawing svg').count(), 0);
    await page.screenshot({ path: path.join(artifacts, 'studio-worker-startup-failure.png') });
    await page.unroute(wasm);
    await keyboardRetry(page);
    assert.equal(await page.locator('#drawing svg').count(), 1);
  } finally {
    await page.close();
  }
}

async function startupMismatch(browser) {
  // 720 × 500 CSS px is the reflow space at 200% on a 1440 × 1000 window.
  const page = await newPage(browser, { width: 720, height: 500 });
  await probeHost(page, ['version', 'fingerprint']);
  try {
    await page.goto(studioUrl.href);
    await waitFailure(page, /La versione del motore di calcolo è incompatibile/);
    const retry = page.getByRole('button', { name: 'Riprova' });
    await retry.click();
    await waitFailure(page, /Il catalogo dei tubi non corrisponde alla sua impronta/);
    await keyboardRetry(page);
    assert.equal(await page.evaluate(() => window.__studioHostProbe.attempts), 3);
  } finally {
    await page.close();
  }
}

async function installWorkerProbe(page) {
  await page.addInitScript(() => {
    const NativeWorker = window.Worker;
    const replies = [];
    const probe = {
      hold: false,
      interruptNext: false,
      interruptions: 0,
      get held() { return replies.length; },
      release(index) { replies.splice(index, 1)[0](); },
      failIdleWorker() {
        this.worker.terminate();
        this.worker.dispatchEvent(new ErrorEvent('error', { cancelable: true }));
      },
    };
    window.__studioWorkerProbe = probe;
    window.__studioPreview = undefined;
    document.addEventListener('bikecraft:preview', ({ detail }) => { window.__studioPreview = detail; });
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        probe.worker = this;
      }

      addEventListener(type, listener, options) {
        if (type !== 'message') return super.addEventListener(type, listener, options);
        super.addEventListener(type, (event) => {
          const deliver = () => listener.call(this, event);
          if (probe.hold) replies.push(deliver);
          else deliver();
        }, options);
      }

      postMessage(message) {
        super.postMessage(message);
        if (message.type === 'request' && probe.interruptNext) {
          probe.interruptNext = false;
          probe.interruptions++;
          this.terminate();
        }
      }
    };
  });
}

function assertGroundReach(preview, expected) {
  assert.ok(Math.abs(preview.ground_controls.reach - expected) < 1e-6,
    `Ground reach ${preview.ground_controls.reach}, expected ${expected} mm`);
  const frame = preview.document.frame ?? preview.document;
  assert.equal(preview.controls.reach, frame.geometry.reach);
}

async function revisionAndInterruption(browser) {
  const page = await newPage(browser, { width: 1366, height: 768 });
  try {
    await installWorkerProbe(page);
    await page.goto(studioUrl.href);
    await waitReady(page);
    await page.locator('#panel-geometry > summary').press('Enter');
    const reach = page.locator('#field-reach');
    const original = Number(await reach.inputValue());
    const initialDrawing = await drawing(page);
    await page.evaluate(() => { window.__studioWorkerProbe.hold = true; });
    await reach.fill(String(original + 1));
    await page.waitForFunction(() => window.__studioWorkerProbe.held === 1);
    assert.equal(await page.locator('#save').isDisabled(), true);
    assert.equal(await drawing(page), initialDrawing);
    await reach.fill(String(original + 2));
    await page.waitForFunction(() => window.__studioWorkerProbe.held === 2);
    await page.evaluate(() => window.__studioWorkerProbe.release(1));
    await waitReady(page);
    const latest = await page.evaluate(() => window.__studioPreview);
    assertGroundReach(latest, original + 2);
    const latestDrawing = await drawing(page);
    assert.notEqual(latestDrawing, initialDrawing);
    await page.evaluate(() => {
      window.__studioWorkerProbe.release(0);
      window.__studioWorkerProbe.hold = false;
      window.__studioWorkerProbe.interruptNext = true;
    });
    assert.deepEqual(await page.evaluate(() => window.__studioPreview), latest);
    assert.equal(await drawing(page), latestDrawing);

    const draft = String(original + 3);
    await reach.fill(draft);
    await page.waitForFunction(() => window.__studioWorkerProbe.interruptions === 1);
    await waitFailure(page, /Il processo di calcolo non risponde/);
    assert.equal(await drawing(page), latestDrawing);
    assert.equal(await reach.inputValue(), draft);
    assert.equal(await reach.isDisabled(), true);
    assert.equal(await page.locator('#project-state').isVisible(), true);
    assert.match(await page.locator('#caption').innerText(), /ultima geometria valida/);
    await page.screenshot({ path: path.join(artifacts, 'studio-worker-interrupted.png') });
    await page.getByRole('button', { name: 'Riprova' }).press('Enter');
    await waitReady(page);
    assert.equal(await reach.inputValue(), draft);
    assertGroundReach(await page.evaluate(() => window.__studioPreview), Number(draft));
    assert.notEqual(await drawing(page), latestDrawing);

    // An error during an unfinished drag must cancel the transient handle move.
    await page.locator('#panel-geometry > summary').press('Escape');
    const afterRetry = await drawing(page);
    const handle = page.locator('[data-drag="head"]');
    const box = await handle.boundingBox();
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    assert.equal(await reach.isDisabled(), true);
    await page.mouse.move(x + 10, y);
    await page.locator('#drawing-handle-values:not([hidden])').waitFor();
    assert.notEqual(await drawing(page), afterRetry);
    await page.evaluate(() => window.__studioWorkerProbe.failIdleWorker());
    await page.mouse.up();
    await waitFailure(page, /Il processo di calcolo si è interrotto/);
    assert.equal(await drawing(page), afterRetry);
    assert.equal(await reach.inputValue(), draft);
    await page.getByRole('button', { name: 'Riprova' }).press('Enter');
    await waitReady(page);
  } finally {
    await page.close();
  }
}

async function offlineEditing(browser) {
  const page = await newPage(browser, { width: 1366, height: 768 });
  try {
    await observeProjectPreview(page);
    await page.goto(studioUrl.href);
    await waitReady(page);
    const attemptedRequests = [];
    page.on('request', (request) => attemptedRequests.push(request.url()));
    await page.context().setOffline(true);
    await page.context().route('**/*', (route) => route.abort());

    const reach = page.locator('#field-reach');
    await page.locator('#panel-geometry > summary').press('Enter');
    const editedReach = Number(await reach.inputValue()) + 4;
    await reach.fill(String(editedReach));
    await waitReady(page);
    await page.locator('[data-view="top"]').press('Space');
    await waitReady(page);
    assert.equal(await page.locator('[data-view="top"]').getAttribute('aria-pressed'), 'true');

    const [download] = await Promise.all([
      page.waitForEvent('download'),
      page.locator('#save').press('Enter'),
    ]);
    const buffer = await fs.readFile(await download.path());
    const saved = JSON.parse(buffer);
    const edited = await page.evaluate(() => window.__projectPreviews.at(-1));
    assertGroundReach(edited, editedReach);
    assert.equal((saved.frame ?? saved).geometry.reach, edited.controls.reach);
    await reach.fill(String(editedReach + 1));
    await waitReady(page);
    const currentDrawing = await drawing(page);
    async function openJson(buffer) {
      page.once('dialog', (dialog) => dialog.accept());
      await page.locator('#file').setInputFiles({ name: 'bikecraft.json', mimeType: 'application/json', buffer });
    }
    const overflow = buffer.toString().replace(/("rear_tire_width"\s*:\s*)(null|[\d.]+)/, (_, key) => key + '1e999');
    const depth = 10_000;
    const nested = '{"nested":' + '['.repeat(depth) + '0' + ']'.repeat(depth) + '}';
    for (const [input, error] of [[overflow, /number out of range/], [nested, /recursion limit exceeded/]]) {
      await openJson(Buffer.from(input));
      await page.locator('#status.error').waitFor();
      assert.match(await page.locator('#status').innerText(), error);
      assert.equal(await page.getByRole('button', { name: 'Riprova' }).isVisible(), false);
      assert.equal(await reach.inputValue(), String(editedReach + 1));
      assert.equal(await drawing(page), currentDrawing);
      assert.equal(await page.locator('#project-state').isVisible(), true);
      await waitReady(page);
    }
    const count = await page.evaluate(() => window.__projectPreviews.length);
    await openJson(buffer);
    await waitProjectOpened(page, count);
    assert.equal(await reach.inputValue(), String(editedReach));
    const preview = await page.evaluate(() => window.__projectPreviews.at(-1));
    assertGroundReach(preview, editedReach);
    assert.deepEqual(preview.document, saved);

    await page.locator('#new').press('Enter');
    await page.locator('#new-name').fill('Progetto senza rete');
    await page.locator('#new-preset').selectOption('road');
    await page.locator('#create-project').press('Enter');
    await page.locator('#new-project').waitFor({ state: 'hidden' });
    await waitReady(page);
    assert.equal(await page.locator('#project-name').innerText(), 'Progetto senza rete');
    await page.locator('#panel-cockpit > summary').press('Enter');
    await page.locator('#attach-front-end').press('Enter');
    await waitReady(page);
    await page.locator('[data-view="cockpit"]').press('Space');
    await waitReady(page);
    assert.equal(await page.locator('#drawing svg').getAttribute('aria-label'), 'Cockpit in pianta');
    await page.locator('#panel-seating > summary').press('Enter');
    await page.locator('#attach-seating').press('Enter');
    await waitReady(page);
    await page.locator('#panel-seatpost > summary').press('Enter');
    await page.getByLabel('Tipo di reggisella').selectOption('dropper');
    await waitReady(page);
    await page.getByLabel('Compressione (mm)', { exact: true }).fill('60');
    await waitReady(page);
    await page.locator('[data-view="side"]').press('Space');
    await waitReady(page);
    assert.equal(await page.locator('#drawing [data-seating="saddle"] path[data-saddle-shell]').count(), 1);
    assert.deepEqual(attemptedRequests, []);
    return { saved, preview };
  } finally {
    await page.close();
  }
}


async function observeProjectPreview(page) {
  await page.addInitScript(() => {
    window.__projectPreviews = [];
    document.addEventListener('bikecraft:preview', ({ detail: { document, controls, ground_controls, metrics } }) => {
      window.__projectPreviews.push({ document, controls, ground_controls, metrics });
    });
  });
}

async function waitProjectOpened(page, count) {
  await page.waitForFunction(previous => {
    if (window.__projectPreviews.length <= previous) return false;
    const pitch = window.__projectPreviews.at(-1).metrics.pitch;
    const angle = new Intl.NumberFormat('it-IT', {maximumFractionDigits:1}).format(pitch);
    const expected = Math.abs(pitch) >= 0.05
      ? `Progetto aperto. Posa su entrambe le ruote, inclinazione ${angle}°.` : 'Progetto aperto.';
    const status = document.querySelector('#status');
    return !status.classList.contains('error') && status.textContent === expected;
  }, count);
  await waitReady(page);
}

async function reopenProject(page, name, buffer, open = () => page.locator('#open').press('Enter')) {
  const count = await page.evaluate(() => window.__projectPreviews.length);
  const [chooser] = await Promise.all([
    page.waitForEvent('filechooser'),
    open(),
  ]);
  await chooser.setFiles({ name, mimeType: 'application/json', buffer });
  await waitProjectOpened(page, count);
  assert.equal(await page.locator('[data-view="side"]').getAttribute('aria-pressed'), 'true');
  return page.evaluate(() => window.__projectPreviews.at(-1));
}

async function legacyProjectReplay(browser) {
  const page = await newPage(browser, { width: 1366, height: 768 });
  if (installedWheelWitness) await probeHost(page);
  const fixtures = [
    '../tests/fixtures/core_contract/v1/legacy_road.json',
    '../examples/step-through-study.json',
    '../tests/fixtures/core_contract/v1/assembly_flat.json',
  ];
  const cases = [];
  try {
    await observeProjectPreview(page);
    await page.goto(studioUrl.href);
    await waitReady(page);
    if (installedWheelWitness) {
      const resources = await page.evaluate(() => window.__studioHostProbe.resources);
      assert.ok(resources);
      await page.evaluate(async resources => {
        const studio = document.querySelector('script[src$="/studio.js"]').src;
        const module = await import(new URL('wasm/bikecraft_wasm.js', studio));
        await module.default();
        window.__miterWitnessEngine = new module.Engine(resources);
      }, resources);
    }
    const attemptedRequests = [];
    page.on('request', (request) => attemptedRequests.push(request.url()));
    await page.context().setOffline(true);
    await page.context().route('**/*', (route) => route.abort());

    for (const fixture of fixtures) {
      const name = path.basename(fixture);
      const buffer = await fs.readFile(path.resolve(__dirname, fixture));
      const source = JSON.parse(buffer);
      const preview = await reopenProject(page, name, buffer);
      const rendered = await drawing(page);
      const originalFrame = source.frame?.geometry ?? source;
      const savedFrame = preview.document.frame ?? preview.document;
      assert.equal(savedFrame.schema_version, 1, name);
      for (const field of ['name', 'reach', 'stack']) {
        assert.equal(savedFrame.geometry[field], originalFrame[field], name + ' ' + field);
      }
      if (source.topology) {
        assert.equal(savedFrame.geometry.topology.omit_top_tube, true, name);
        assert.equal(savedFrame.geometry.topology.extra_tubes[0].id, 'traverso-basso', name);
      }
      if (source.assembly_version) {
        assert.equal(preview.document.assembly_version, 1, name);
        assert.equal(preview.document.front_end.handlebar_kind, 'flat', name);
        assert.deepEqual(preview.document.wheels, source.wheels, name);
      }

      const [download] = await Promise.all([
        page.waitForEvent('download'),
        page.locator('#save').press('Enter'),
      ]);
      const bytes = await fs.readFile(await download.path());
      const saved = JSON.parse(bytes);
      assert.deepEqual(saved, preview.document, name + ' download');
      assert.deepEqual(await reopenProject(page, download.suggestedFilename(), bytes), preview, name + ' reopen');
      assert.equal(await drawing(page), rendered, name + ' side drawing');
      let miter, miterInvalid;
      if (installedWheelWitness && name === 'legacy_road.json') {
        miter = await page.evaluate(document => JSON.parse(window.__miterWitnessEngine.execute(JSON.stringify({
          contract_version: 1, operation: 'frame.miter', request_id: 'wheel-miter',
          payload: {document, joint: 'top_head', template_format: 'pdf', paper: 'a4'},
        }))), saved);
        assert.equal(miter.engine.id, 'rust-wasm');
        assert.equal(miter.ok, true);
        miterInvalid = await page.evaluate(document => JSON.parse(window.__miterWitnessEngine.execute(JSON.stringify({
          contract_version: 1, operation: 'frame.miter', request_id: 'wheel-miter-invalid',
          payload: {document, joint: 'invalid_joint', template_format: 'pdf', paper: 'a4'},
        }))), saved);
        assert.equal(miterInvalid.ok, false);
      }
      cases.push({ name, source, saved, preview, ...(miter ? {miter, miterInvalid} : {}) });
    }
    assert.deepEqual(attemptedRequests, []);
    return cases;
  } finally {
    await page.close();
  }
}


async function legacyAssemblyEditReplay(browser) {
  const page = await newPage(browser, {width: 1366, height: 768});
  try {
    await probeHost(page);
    await observeProjectPreview(page);
    await page.goto(studioUrl.href);
    await waitReady(page);
    const resources = await page.evaluate(() => window.__studioHostProbe.resources);
    assert.ok(resources);
    await page.evaluate(async resources => {
      const studio = document.querySelector('script[src$="/studio.js"]').src;
      const module = await import(new URL('wasm/bikecraft_wasm.js', studio));
      await module.default();
      window.__historicalWitnessEngine = new module.Engine(resources);
    }, resources);
    const attemptedRequests = [];
    page.on('request', request => attemptedRequests.push(request.url()));
    await page.context().setOffline(true);
    await page.context().route('**/*', route => route.abort());
    const name = 'albarda-custom-assembly.json';
    const bytes = await fs.readFile(path.resolve(__dirname, '../tests/fixtures/historical', name));
    const source = JSON.parse(bytes);
    assert.equal(source.frame.constraints, undefined);
    assert.equal(source.front_end, undefined);
    const original = await reopenProject(page, name, bytes);
    assert.equal(original.document.front_end, null);
    assert.deepEqual(original.document.wheels, source.wheels);
    const frame = original.document.frame;
    assert.deepEqual(frame.constraints.locked_fields, []);
    for (const [field, evidence] of Object.entries(source.frame.evidence))
      assert.deepEqual(frame.evidence[field], evidence, 'original evidence: ' + field);

    await page.locator('#panel-geometry > summary').press('Enter');
    const lock = page.locator('[data-lock-field="reach"]');
    let count = await page.evaluate(() => window.__projectPreviews.length);
    await lock.press('Enter');
    await page.waitForFunction(previous => window.__projectPreviews.length > previous, count);
    await waitReady(page);
    const locked = await page.evaluate(() => window.__projectPreviews.at(-1));
    assert.deepEqual(locked.document.frame.constraints.locked_fields, ['reach']);
    assert.deepEqual(locked.document.frame.evidence, frame.evidence);
    assert.equal(await lock.getAttribute('aria-pressed'), 'true');
    assert.equal(await page.locator('#field-reach').evaluate(input => input.readOnly), true);
    const wasmDenied = await page.evaluate(({document, reach}) =>
      JSON.parse(window.__historicalWitnessEngine.execute(JSON.stringify({
        contract_version:1, operation:'project.geometry', request_id:'historical-assembly-edit',
        payload:{document, changes:{reach:reach+1}},
      }))), {document:locked.document, reach:original.controls.reach});
    assert.equal(wasmDenied.ok, false);
    assert.equal(wasmDenied.result, undefined);

    count = await page.evaluate(() => window.__projectPreviews.length);
    const nextStack = 605;
    await page.locator('#field-stack').fill(String(nextStack));
    await page.locator('#field-stack').press('Tab');
    await page.waitForFunction(({previous, next}) => window.__projectPreviews.length > previous &&
      Math.abs(window.__projectPreviews.at(-1).ground_controls.stack - next) < 1e-6, {previous:count, next:nextStack});
    await waitReady(page);
    const edited = await page.evaluate(() => window.__projectPreviews.at(-1));
    assert.deepEqual(edited.document.frame.constraints.locked_fields, ['reach']);
    assert.ok(Math.abs(edited.ground_controls.reach - original.ground_controls.reach) < 1e-6);
    assert.ok(Math.abs(edited.ground_controls.stack - nextStack) < 1e-6);
    assert.ok(Math.abs(edited.document.frame.geometry.stack - 604.048997) < 1e-6);
    assert.deepEqual(edited.document.wheels, original.document.wheels);
    assert.equal(edited.document.front_end, null);
    for (const [field, evidence] of Object.entries(frame.evidence)) {
      if (['reach','stack'].includes(field)) {
        assert.deepEqual(edited.document.frame.evidence[field], {...evidence, note:'Updated by geometry transaction.'});
      } else assert.deepEqual(edited.document.frame.evidence[field], evidence, 'preserved evidence: ' + field);
    }
    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
    const savedBytes = await fs.readFile(await download.path());
    const saved = JSON.parse(savedBytes);
    assert.deepEqual(saved, edited.document);
    assert.deepEqual(await reopenProject(page, download.suggestedFilename(), savedBytes), edited);
    assert.deepEqual(attemptedRequests, []);
    return {name, source, original, locked, preview:edited, saved, nextStack, wasmDenied};
  } finally {
    await page.close();
  }
}


async function hostImportReplay(browser) {
  const cases = [
    { format: 'bcad', source: 'tests/fixtures/core_contract/v1/bcad_geometry.bcad', preset: 'road',
      invalid: '<properties>', error: /XML non valido/, origin: 'bikecad_bcad', reach: 392.3 },
    { format: 'csv', source: 'examples/geometry-table-multi.csv', preset: 'examples/import-presets/geometry-table-v1.json',
      invalid: 'Reach,Stack\n402,600\n', error: /Mapped columns absent/, origin: 'tabular_csv', reach: 402 },
  ];
  const results = [];
  for (const { format, source, preset, invalid, error, origin, reach } of cases) {
    const page = await newPage(browser, { width: 390, height: 844 });
    try {
      await probeHost(page);
      await observeProjectPreview(page);
      await page.goto(studioUrl.href);
      await waitReady(page);
      const count = await page.evaluate(() => window.__projectPreviews.length);
      await page.locator('#open-csv').press('Enter');
      const dialog = page.locator('#csv-dialog');
      const file = dialog.locator('#csv-file');
      await dialog.locator('#import-format').selectOption(format);
      if (format === 'csv') {
        await dialog.locator('#csv-preset').setInputFiles(path.resolve(__dirname, '..', preset));
        await dialog.locator('#csv-row').fill('2');
      } else {
        await dialog.locator('#bcad-preset').selectOption(preset);
      }
      async function review(status) {
        const endpoint = '/api/import-' + format;
        const count = await page.evaluate(key => window.__studioHostProbe.responses[key]?.length || 0, endpoint);
        await dialog.getByRole('button', { name: 'Verifica importazione' }).press('Enter');
        await page.waitForFunction(([key, previous]) => window.__studioHostProbe.responses[key]?.length > previous,
          [endpoint, count]);
        const response = await page.evaluate(key => window.__studioHostProbe.responses[key].at(-1), endpoint);
        assert.equal(response.status, status, format);
        return response.body;
      }
      const accept = dialog.locator('#accept-csv');
      const bytes = await fs.readFile(path.resolve(__dirname, '..', source));
      const mimeType = format === 'csv' ? 'text/csv' : 'application/xml';
      const name = path.basename(source);
      await file.setInputFiles({ name, mimeType, buffer: Buffer.from(invalid) });
      await review(422);
      await dialog.getByRole('alert').getByText(error).waitFor();
      assert.equal(await accept.isVisible(), false);

      await file.setInputFiles({ name, mimeType, buffer: bytes });
      const host = await review(200);
      await dialog.locator('#csv-review-title').waitFor();
      assert.equal(await page.evaluate(() => window.__projectPreviews.length), count);
      const sha256 = createHash('sha256').update(bytes).digest('hex');
      assert.equal(host.import_report[format + '_sha256'], sha256);
      if (format === 'bcad') {
        assert.equal(host.import_report.source_version, '15.0');
        assert.equal(host.import_report.preset, preset);
        assert.equal(host.document.evidence.source_id.reference, 'bcad-sha256:' + sha256);
        assert.equal(host.document.evidence.reach.reference,
          'bcad-sha256:' + sha256 + ';property=FCD textfield;selector=Top tube front center measure style=3');
      } else {
        assert.equal(host.import_report.row, 1);
        assert.match(host.import_report.preset_id, /^[0-9a-f]{64}$/);
        assert.equal(host.document.evidence.reach.reference,
          'csv-sha256:' + sha256 + ';row=1;column=Reach;preset-sha256:' + host.import_report.preset_id);
      }
      assert.equal(host.document.origin_format, origin);
      assert.equal(host.document.evidence.reach.basis, 'imported');
      assert.equal(host.document.geometry.reach, reach);

      const attemptedRequests = [];
      page.on('request', request => attemptedRequests.push(request.url()));
      await page.context().setOffline(true);
      await accept.press('Enter');
      await dialog.waitFor({ state: 'hidden' });
      await page.waitForFunction(previous => window.__projectPreviews.length > previous, count);
      const preview = await page.evaluate(() => window.__projectPreviews.at(-1));
      assert.deepEqual(preview.document, host.document, format + ' confirmed document');
      const [download] = await Promise.all([
        page.waitForEvent('download'),
        page.locator('#save').press('Enter'),
      ]);
      const downloaded = await fs.readFile(await download.path());
      const saved = JSON.parse(downloaded);
      assert.deepEqual(saved, preview.document, format + ' saved document');
      assert.deepEqual(await reopenProject(page, download.suggestedFilename(), downloaded), preview,
        format + ' reopened preview');
      assert.deepEqual(attemptedRequests, []);
      results.push({ format, source, preset, sha256, saved, preview });
    } finally {
      await page.close();
    }
  }
  return results;
}


async function englishRecovery(browser) {
  const page = await newPage(browser, { width: 720, height: 500 });
  await page.addInitScript(() => localStorage.setItem('bikecraft:preferences:v1', JSON.stringify({preferences_version:1, ui_language:'en'})));
  await installWorkerProbe(page);
  const wasm = '**/wasm/bikecraft_wasm_bg.wasm';
  await probeHost(page, ['unreachable', 'version', 'fingerprint']);
  try {
    await page.goto(studioUrl.href);
    const status = page.locator('#status');
    const retry = page.getByRole('button', {name:'Retry', exact:true});
    await page.locator('#status.error').waitFor();
    assert.match(await status.innerText(), /local service could not be reached.*Select Retry/s);
    await retry.press('Enter');
    await page.waitForFunction(() => document.querySelector('#status').textContent.includes('version is incompatible'));
    await retry.press('Enter');
    await page.waitForFunction(() => document.querySelector('#status').textContent.includes('does not match its fingerprint'));
    await page.route(wasm, route => route.fulfill({status:404, body:'Missing WASM'}));
    await retry.press('Enter');
    await page.waitForFunction(() => document.querySelector('#status').textContent.includes('engine could not be loaded'));
    await page.unroute(wasm);
    await retry.press('Enter');
    await waitReady(page);
    await page.evaluate(() => window.__studioWorkerProbe.failIdleWorker());
    await page.waitForFunction(() => document.querySelector('#status').textContent.includes('calculation process stopped'));
    assert.match(await status.innerText(), /Select Retry/);
    await retry.press('Enter');
    await waitReady(page);
    assert.equal(await retry.isVisible(), false);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width || 720);
  } finally { await page.close(); }
}

async function tabTo(page, selector) {
  for (let tab = 0; tab < 150; tab++) {
    if (await page.evaluate(target => document.activeElement?.matches(target), selector)) return;
    await page.keyboard.press('Tab');
  }
  assert.fail('Tab did not reach ' + selector);
}

async function realChromeZoom() {
  await fs.mkdir(artifacts, { recursive: true });
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-zoom-'));
  let context;
  try {
    context = await chromium.launchPersistentContext(profile, {locale: 'it-IT',
      channel: 'chrome', headless: false, viewport: null, args: ['--window-size=1440,1000'],
    });
    const page = context.pages()[0];
    const measure = () => page.evaluate(() => ({
      width: innerWidth, height: innerHeight, dpr: devicePixelRatio,
      scrollWidth: document.documentElement.scrollWidth,
    }));
    const baseline = await measure();
    await page.goto('chrome://settings/appearance');
    const zoom = await page.evaluate(async () => {
      const read = () => new Promise(resolve => chrome.settingsPrivate.getDefaultZoom(resolve));
      const before = await read();
      await new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve));
      return { before, after: await read() };
    });
    assert.deepEqual(zoom, { before: 1, after: 2 });
    await observeProjectPreview(page);
    const pageErrors = [];
const width = Number(process.env.BIKECRAFT_TEST_WIDTH || 0);
    page.on('pageerror', error => pageErrors.push(error.message));
    const wasm = '**/wasm/bikecraft_wasm_bg.wasm';
    let failedLoads = 0;
    await page.route(wasm, route => {
      failedLoads++;
      return route.fulfill({ status: 404, body: 'Injected missing WASM asset' });
    });
    await page.goto(studioUrl.href);
    await waitFailure(page, /Caricamento del motore di calcolo non riuscito/);
    const zoomed = await measure();
    assert.equal(zoomed.dpr, baseline.dpr * 2);
    assert.ok(Math.abs(zoomed.width * 2 - baseline.width) <= 2, JSON.stringify({baseline, zoomed}));
    assert.ok(zoomed.scrollWidth <= zoomed.width);
    await page.screenshot({ path: path.join(artifacts, 'studio-worker-zoom200-failure.png') });
    assert.equal(failedLoads, 1);
    await page.unroute(wasm);
    await keyboardRetry(page);

    const attemptedRequests = [];
    page.on('request', request => attemptedRequests.push(request.url()));
    await context.setOffline(true);
    const fixture = 'legacy_road.json';
    const bytes = await fs.readFile(path.join(__dirname, '../tests/fixtures/core_contract/v1', fixture));
    async function open() {
      await tabTo(page, '#open');
      await page.keyboard.press('Enter');
    }
    const original = await reopenProject(page, fixture, bytes, open);
    assert.equal(original.controls.reach, 385);
    const reach = page.locator('#field-reach');
    if (!await reach.isVisible()) {
      await tabTo(page, '#panel-geometry > summary');
      await page.keyboard.press('Enter');
    }
    await tabTo(page, '#field-reach');
    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+a' : 'Control+a');
    await page.keyboard.type('389');
    await page.keyboard.press('Tab');
    await page.waitForFunction(() => window.__projectPreviews.at(-1)?.controls.reach === 389);
    await waitReady(page);
    const edited = await page.evaluate(() => window.__projectPreviews.at(-1));
    const savedDrawing = await drawing(page);
    await tabTo(page, '#save');
    const [download] = await Promise.all([page.waitForEvent('download'), page.keyboard.press('Enter')]);
    const saved = await fs.readFile(await download.path());
    assert.deepEqual(JSON.parse(saved), edited.document);
    assert.deepEqual(await reopenProject(page, download.suggestedFilename(), saved, open), edited);
    assert.equal(await drawing(page), savedDrawing);
    const finalLayout = await measure();
    assert.ok(finalLayout.scrollWidth <= finalLayout.width);
    assert.deepEqual(attemptedRequests, []);
    assert.deepEqual(pageErrors, []);
    await page.screenshot({ path: path.join(artifacts, 'studio-worker-zoom200-reopen.png') });

    const report = {
      scenario: 'realChromeZoom', method: 'automated headed Chrome browser default zoom',
      browser: context.browser()?.version() ?? await page.evaluate(() => navigator.userAgent),
      zoom, baseline, zoomed, finalLayout, fixture, reach_mm: edited.controls.reach,
      injected_wasm_404: failedLoads, offline_requests: attemptedRequests.length, page_errors: pageErrors,
    };
    await fs.writeFile(path.join(artifacts, 'studio-worker-zoom200.json'), JSON.stringify(report, null, 2) + '\n');
    console.log(JSON.stringify(report, null, 2));
  } finally {
    if (context) await context.close();
    await fs.rm(profile, { recursive: true, force: true });
  }
}

async function run() {
  await fs.mkdir(artifacts, { recursive: true });
  const browser = await chromium.launch({ channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium' });
  const results = { browser: browser.version(), studio: studioUrl.origin, width:width || 'mixed', scenarios: [] };
  try {
    const outcomes = new Map();
    for (const scenario of [startup404, startupMismatch, revisionAndInterruption, offlineEditing,
      englishRecovery, legacyProjectReplay, legacyAssemblyEditReplay, hostImportReplay]) {
      const outcome = await scenario(browser);
      outcomes.set(scenario, outcome);
      const report = { name: scenario.name, passed: true };
      if (scenario === legacyProjectReplay) report.fixtures = outcome.map(({ name }) => name);
      if (scenario === hostImportReplay) {
        report.fixtures = outcome.map(({ format, source, sha256 }) => ({ format, source, sha256 }));
      }
      results.scenarios.push(report);
      console.log('Passed ' + scenario.name);
    }
    assert.deepEqual(forbiddenPosts, []);
    assert.deepEqual(pageErrors, []);
    if (installedWheelWitness) {
      await fs.writeFile(installedWheelWitness, JSON.stringify({
        ...outcomes.get(offlineEditing), legacy: outcomes.get(legacyProjectReplay), legacyAssembly: outcomes.get(legacyAssemblyEditReplay), imports: outcomes.get(hostImportReplay),
      }));
    }
  } finally {
    await browser.close();
    await fs.writeFile(path.join(artifacts, 'studio-worker-recovery.json'),
      JSON.stringify({ ...results, forbiddenPosts, pageErrors }, null, 2) + '\n');
  }
}

(process.argv.includes('--real-chrome-zoom') ? realChromeZoom() : run()).catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
