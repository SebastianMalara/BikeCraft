#!/usr/bin/env node
/* Compare the two sleeve editors inside the same Studio, without a second core. */
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {performance} = require('node:perf_hooks');
const {chromium} = require('playwright');

const root = path.resolve(__dirname, '../../..');
const base = process.env.BIKECRAFT_PILOT_URL || 'http://127.0.0.1:8776';
const channel = process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium';
const memory = process.argv.includes('--memory');
const lower = process.argv.includes('--lower');
const sleeveKey = lower ? 'seat_sleeve_lower' : 'seat_sleeve';
const entryId = lower ? 'seat-sleeve-edit-lower' : 'seat-sleeve-edit';
const samples = Number(process.env.BIKECRAFT_EMBEDDED_SAMPLES || (memory ? 5 : 10));
if (!Number.isInteger(samples) || samples < 3 || samples > 30) {
  throw new Error('BIKECRAFT_EMBEDDED_SAMPLES must be an integer from 3 to 30');
}
const sha = value => createHash('sha256').update(value).digest('hex');
const elapsed = start => performance.now() - start;
const pilotAssets = ['/studio-sleeve-experiment.js', '/pilot-bridge.js', '/host-sleeve-bridge.mjs',
  '/pilot-generated.js', '/bikecraft_leptos_pilot_bg.wasm'];

function stats(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return {
    count: sorted.length,
    median: sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2,
    p95: sorted[Math.ceil(sorted.length * .95) - 1],
  };
}

// Chromium returns a breakdown with attributions; it does not report a per-realm total.
// Classify each entry by who Chromium names, keep shared/unnamed bytes apart, and never
// present the worker share as the Worker's total memory.
async function measureMemory(page) {
  return page.evaluate(async () => {
    if (!window.crossOriginIsolated || typeof performance.measureUserAgentSpecificMemory !== 'function') {
      throw new Error('Serve il server --memory-isolation e Chrome con la misurazione disponibile.');
    }
    const value = await Promise.race([
      performance.measureUserAgentSpecificMemory(),
      new Promise((_, reject) => setTimeout(() => reject(new Error('Memory measurement timed out')), 12000)),
    ]);
    const parts = value.breakdown.map(part => ({
      bytes: part.bytes,
      types: part.types,
      attribution: part.attribution.map(item => ({
        scope: item.scope, path: item.url ? new URL(item.url, location.href).pathname : null,
      })),
    }));
    const kind = part => {
      if (!part.attribution.length) return 'unattributed_bytes';
      const scopes = new Set(part.attribution.map(item => item.scope));
      if (scopes.size === 1 && scopes.has('Window')) return 'page_bytes';
      if (scopes.size === 1 && scopes.has('DedicatedWorkerGlobalScope') &&
          part.attribution.every(item => item.path === '/core-worker.js')) return 'worker_bytes';
      return 'mixed_bytes';
    };
    const split = {page_bytes: 0, worker_bytes: 0, mixed_bytes: 0, unattributed_bytes: 0};
    for (const part of parts) split[kind(part)] += part.bytes;
    return {total_bytes: value.bytes, ...split, parts};
  });
}

async function measure(browser, embedded, sample) {
  const context = await browser.newContext({viewport: {width: 1366, height: 768}, deviceScaleFactor: 1, locale: 'it-IT'});
  try {
    const page = await context.newPage();
    const workers = [], errors = [], requests = [];
    page.on('worker', worker => workers.push(new URL(worker.url()).pathname));
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => requests.push(new URL(request.url()).pathname));
    await page.addInitScript(() => {
      document.addEventListener('bikecraft:preview', event => { window.__sleeveBenchmarkPreview = event.detail; });
      // Main-thread blocking (long tasks, >50 ms) and slow interactions (Event Timing, >=16 ms).
      // observe() may only warn for an unsupported type, so support is checked explicitly and
      // reported; zero must never mean "API absent".
      const supported = PerformanceObserver.supportedEntryTypes || [];
      window.__fluidity = {long: [], events: new Map(), supported: ['longtask', 'event'].every(type => supported.includes(type))};
      if (window.__fluidity.supported) {
        new PerformanceObserver(list => { for (const entry of list.getEntries()) window.__fluidity.long.push([entry.startTime, entry.duration]); })
          .observe({type: 'longtask', buffered: true});
        // Several entries (pointerdown, pointerup, click, keydown...) can share one interactionId: keep the longest per interaction.
        new PerformanceObserver(list => {
          for (const entry of list.getEntries()) {
            if (!entry.interactionId) continue;
            const known = window.__fluidity.events.get(entry.interactionId);
            if (!known || entry.duration > known[1]) window.__fluidity.events.set(entry.interactionId, [entry.startTime, entry.duration]);
          }
        }).observe({type: 'event', durationThreshold: 16, buffered: true});
      }
    });
    const snapshot = () => page.evaluate(() => {
      const {document: project, svg} = window.__sleeveBenchmarkPreview;
      if (!project || typeof svg !== 'string') throw new Error('Studio preview missing project or SVG');
      return {project, svg};
    });
    const startup = performance.now();
    await page.goto(base + (embedded ? '/?leptos_sleeve=1' : '/'), {waitUntil: 'domcontentloaded'});
    await page.locator('#save:enabled').waitFor();
    const studio_ready_ms = elapsed(startup);
    if (embedded) await page.waitForFunction(() => document.documentElement.dataset.leptosSleeve === 'ready');
    const editor_ready_ms = elapsed(startup);
    const readyAt = await page.evaluate(() => performance.now());
    const initial_memory = memory ? await measureMemory(page) : null;
    const initial = await snapshot();
    assert.equal(initial.project.geometry[sleeveKey] ?? null, null, 'initial sleeve must be absent');
    const panel = page.locator('#panel-tubes');
    if (!await panel.evaluate(element => element.open)) await panel.locator(':scope > summary').press('Enter');
    await page.locator('#tube-member').selectOption('seat_tube');
    const sleeve = page.locator('#seat-sleeve-entry');
    if (!await sleeve.evaluate(element => element.open)) await sleeve.locator(':scope > summary').press('Enter');
    const entry = page.locator('#' + entryId);
    const dialog = page.locator(embedded ? 'dialog:has(#host-sleeve-form)' : '#seat-sleeve-dialog');
    const field = name => dialog.locator('[name="' + name + '"]');
    const apply = dialog.getByRole('button', {name: 'Applica manicotto', exact: true});
    const open = async () => {
      await entry.press('Enter');
      await dialog.waitFor({state: 'visible'});
      await page.waitForFunction(() => document.activeElement?.name === 'length_mm');
    };
    const submit = async () => {
      await apply.press('Enter');
      await dialog.waitFor({state: 'hidden'});
      await page.waitForFunction(key => window.__sleeveBenchmarkPreview.document.geometry[key]?.length_mm === 65, sleeveKey);
      await page.waitForFunction(id => document.activeElement?.id === id, entryId);
    };
    const undo = async () => {
      const button = page.locator('#undo-edit:enabled');
      if (memory) await button.click();
      else {
        await button.waitFor();
        await button.press('Enter');
      }
      await page.waitForFunction(key => !window.__sleeveBenchmarkPreview.document.geometry[key], sleeveKey);
      await page.locator('#save:enabled').waitFor();
    };
    let start = performance.now();
    await open();
    const open_ms = elapsed(start);
    await dialog.getByText('Posizione e gioco', {exact: true}).press('Enter');
    await field('length_mm').fill('300');
    await field('setback_mm').fill('300');
    start = performance.now();
    await apply.press('Enter');
    const alert = dialog.getByRole('alert').filter({hasText: lower ? 'restare sotto la piega' : 'restare sopra la piega'});
    await alert.waitFor({state: 'visible'});
    await page.waitForFunction(() => document.activeElement?.getAttribute('role') === 'alert');
    const invalid_ms = elapsed(start);
    assert.deepEqual(await snapshot(), initial, 'rejected edit changed the project or drawing');
    await field('length_mm').fill('65');
    await field('setback_mm').fill('8');
    start = performance.now();
    await submit();
    const apply_ms = elapsed(start);
    const accepted = await snapshot();
    start = performance.now();
    await undo();
    const undo_ms = elapsed(start);
    const restored = await snapshot();
    assert.deepEqual(restored, initial, 'undo did not restore the original project and drawing');
    if (memory) for (let i = 1; i < 10; i++) {
      await open();
      await field('length_mm').fill('65');
      await dialog.getByText('Posizione e gioco', {exact: true}).press('Enter');
      await field('setback_mm').fill('8');
      await submit();
      await undo();
    }
    const after_memory = memory ? await measureMemory(page) : null;
    const flat = (prefix, value) => Object.fromEntries(Object.entries(value)
      .filter(([key]) => key !== 'parts').map(([key, bytes]) => [prefix + '_' + key, bytes]));
    await page.waitForTimeout(200);
    const fluidity = await page.evaluate(ready => {
      const f = window.__fluidity;
      if (!f.supported) throw new Error('This browser does not list longtask and event in PerformanceObserver.supportedEntryTypes');
      const sum = list => list.reduce((total, [, duration]) => total + duration, 0);
      const startup = f.long.filter(([start]) => start < ready), flow = f.long.filter(([start]) => start >= ready);
      const events = [...f.events.values()].filter(([start]) => start >= ready);
      return {
        startup_long_task_count: startup.length, startup_long_task_ms: sum(startup),
        flow_long_task_count: flow.length, flow_long_task_ms: sum(flow),
        flow_slow_interactions: events.length, flow_max_interaction_ms: Math.max(0, ...events.map(([, duration]) => duration)),
      };
    }, readyAt);
    const pilot_transfer_bytes = await page.evaluate(assets => performance.getEntriesByType('resource')
      .filter(item => assets.includes(new URL(item.name).pathname))
      .reduce((sum, item) => sum + item.transferSize, 0), pilotAssets);
    assert.equal(requests.filter(url => url === '/studio-sleeve-experiment.js').length, embedded ? 1 : 0);
    assert.equal(requests.filter(url => url === '/api/preview').length, 0);
    assert.deepEqual(workers, ['/core-worker.js']);
    assert.deepEqual(errors, []);
    return {
      sample, kind: embedded ? 'leptos' : 'standard',
      breakdown: memory ? {initial: initial_memory.parts, after_ten_edit_undo: after_memory.parts} : undefined,
      metrics: memory ? {...flat('initial', initial_memory), ...flat('after', after_memory)} :
        {studio_ready_ms, editor_ready_ms, open_ms, invalid_ms, apply_ms, undo_ms, ...fluidity, pilot_transfer_bytes},
      outputs: Object.fromEntries(Object.entries({initial, accepted, restored})
        .map(([phase, result]) => [phase, sha(JSON.stringify(result))])),
    };
  } finally { await context.close(); }
}

(async () => {
  const rows = [];
  let browserVersion;
  const launch = () => chromium.launch({
    channel, args: memory ? ['--enable-blink-features=ForceEagerMeasureMemory'] : [],
  });
  const shared = memory ? null : await launch();
  try {
    const warmup = memory ? 0 : 2;
    for (let index = -warmup; index < samples; index++) {
      const pair = [];
      for (const embedded of index % 2 ? [true, false] : [false, true]) {
        const browser = shared || await launch();
        try {
          browserVersion = browser.version();
          pair.push(await measure(browser, embedded, index + 1));
        } catch (error) {
          throw new Error('Pair ' + (index + 1) + ', ' + (embedded ? 'Leptos' : 'standard'), {cause: error});
        } finally { if (!shared) await browser.close(); }
      }
      assert.deepEqual(pair[0].outputs, pair[1].outputs, 'editor outputs differ within a matched pair');
      if (index >= 0) rows.push(...pair);
    }
  } finally { if (shared) await shared.close(); }
  const summary = {};
  for (const kind of ['standard', 'leptos']) {
    const matching = rows.filter(row => row.kind === kind);
    summary[kind] = Object.fromEntries(Object.keys(matching[0].metrics)
      .map(metric => [metric, stats(matching.map(row => row.metrics[metric]))]));
  }
  // Paired Leptos − standard difference per sample (rows are pushed standard/leptos in either order).
  const paired = {};
  for (const metric of Object.keys(rows[0].metrics)) {
    const differences = [];
    for (let n = 1; n <= samples; n++) {
      const pair = rows.filter(row => row.sample === n);
      differences.push(pair.find(row => row.kind === 'leptos').metrics[metric] -
        pair.find(row => row.kind === 'standard').metrics[metric]);
    }
    paired[metric] = {...stats(differences), values: differences};
  }
  const report = {
    mode: memory ? 'memory' : 'timing',
    sleeve: lower ? 'lower' : 'upper',
    scope: memory ? 'Chromium measureUserAgentSpecificMemory estimate for the page and associated workers, not total OS memory. Bytes are split only by the attribution Chromium reports: page (Window only), worker (core-worker.js only), mixed (several scopes) and unattributed; a worker figure is what Chromium attributes, not the Worker total. Fresh browser per sample, initial and after ten edit/undo cycles. Transfer bytes are not memory.' :
      'One ' + (lower ? 'lower' : 'upper') + ' sleeve only. Local timings include Playwright and rendering, not isolated CPU time. Long tasks (>50 ms) and Event Timing interactions (>=16 ms, one per interactionId, longest entry kept; support checked via supportedEntryTypes and the run fails if absent) are counted from the editor-ready mark; startup ones are kept apart; both include automation effects and are not a frame-rate or INP score. Fresh contexts share one Chrome process. Two warmup pairs excluded. P95 nearest rank equals max for the default sample count.',
    conditions: {
      revision: execFileSync('git', ['rev-parse', 'HEAD'], {cwd: root, encoding: 'utf8'}).trim(),
      dirty: !!execFileSync('git', ['status', '--porcelain'], {cwd: root, encoding: 'utf8'}).trim(),
      script_sha256: sha(fs.readFileSync(__filename)),
      assets: Object.fromEntries([
        'src/bikecraft/studio_assets/studio.js',
        'src/bikecraft/studio_assets/seat-sleeve.js',
        'src/bikecraft/studio_assets/core-worker.js',
        'pilot/leptos/host-experiment/bridge.mjs',
        'src/bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm',
        'pilot/leptos/assets/studio-sleeve-experiment.js',
        'build/leptos-pilot/bikecraft_leptos_pilot_bg.wasm',
      ].map(file => [file, sha(fs.readFileSync(path.join(root, file)))])),
      browser: browserVersion, channel, node: process.version, os: os.platform(), arch: os.arch(),
      viewport: [1366, 768], locale: 'it-IT', order: 'alternating per pair',
      ...(memory ? {browser_flag: 'ForceEagerMeasureMemory'} : {}),
    },
    summary, paired_leptos_minus_standard: paired, rows,
  };
  const suffix = lower ? '-lower' : '';
  const out = path.join(root, 'build/leptos-pilot', memory ? `embedded-memory${suffix}.json` : `embedded-comparison${suffix}.json`);
  fs.mkdirSync(path.dirname(out), {recursive: true});
  fs.writeFileSync(out, JSON.stringify(report, null, 2) + '\n');
  console.log(out, JSON.stringify(summary));
})().catch(error => { console.error(error); process.exitCode = 1; });
