// Browser smoke for the U5 export worker: headless Chromium opens the web build
// with `?export_smoke=1` (app/src/export_smoke.rs), which runs one export of each
// kind through the panels' actions: sheet PDF (cold, then warm at the end),
// multi-page PDF, zip of PDFs and of SVGs, PNG, JPG, BMP, DXF, SVG, the
// all-templates PDF, seat wrap PDF and DXF, tube shop sheets, frame-bag PDFs,
// and the morph GIF. It saves every download as
// <nn>-<file name> and, given a reference folder or SHA-256 manifest, checks
// the bytes of every file. It also checks startup for lazy asset requests and
// reports the time to first frame.
//
// THROTTLE_MBPS=<n> (with STARTUP_LATENCY_MS, default 40) throttles the startup
// runs through the DevTools protocol, to compare transfer-bound first frames when
// the server sends the .br files; STARTUP_ONLY=1 skips the export runs.
//
// Usage: serve web-dist (BIKECRAFT_EXPORT_SMOKE=1 sh build-web.sh), then
//   NODE_PATH=<node_modules with playwright> node app/tests/export-web.cjs \
//     http://127.0.0.1:8799/ <out-dir> [reference-dir|reference.json]
// Prints one JSON report; exits 1 on a mismatch, a page error or a failed export.
const { chromium } = require('playwright');
const { createHash } = require('node:crypto');
const fs = require('fs');
const path = require('path');

const url = process.argv[2] || 'http://127.0.0.1:8799/';
const out = process.argv[3] || 'export-web-out';
const reference = process.argv[4];
const hashes = reference?.endsWith('.json') ? JSON.parse(fs.readFileSync(reference)) : null;
const runs = Number(process.env.STARTUP_RUNS || 3);
const lazy = /export-worker\.js|\/export\/|\/fonts\/(?!DejaVuSans-subset\.ttf$)/;
const throttle = Number(process.env.THROTTLE_MBPS || 0);
const latency = Number(process.env.STARTUP_LATENCY_MS || 40);

async function context(browser) {
  return browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1, acceptDownloads: true });
}

function watch(page) {
  const errors = [];
  const requests = [];
  page.on('pageerror', e => errors.push(String(e)));
  page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('request', r => requests.push(r.url()));
  return { errors, requests };
}

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const report = { url, throttle_mbps: throttle || null, startup: [], exports: {}, files: {}, mismatches: [], errors: [] };

  // Startup without exports: first frame and no lazy requests.
  for (let i = 0; i < runs; i++) {
    const ctx = await context(browser);
    const page = await ctx.newPage();
    const seen = watch(page);
    if (throttle) {
      const cdp = await ctx.newCDPSession(page);
      const bytes = throttle * 125000;
      await cdp.send('Network.emulateNetworkConditions', { offline: false, latency, downloadThroughput: bytes, uploadThroughput: bytes });
    }
    await page.goto(url + '?screen=work&lang=en&theme=light');
    const first = await (await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000, polling: 50 })).jsonValue();
    await page.waitForTimeout(2500);
    report.startup.push({ first_frame_ms: Math.round(first), lazy_requests: seen.requests.filter(u => lazy.test(u)), errors: seen.errors });
    await ctx.close();
  }

  if (process.env.STARTUP_ONLY) {
    await browser.close();
    console.log(JSON.stringify(report, null, 1));
    return;
  }

  // The export run, light then dark.
  fs.mkdirSync(out, { recursive: true });
  for (const theme of ['light', 'dark']) {
    const dir = path.join(out, theme);
    fs.mkdirSync(dir, { recursive: true });
    const ctx = await context(browser);
    const page = await ctx.newPage();
    const seen = watch(page);
    let n = 0;
    const saves = [];
    page.on('download', d => {
      const name = `${String(++n).padStart(2, '0')}-${d.suggestedFilename()}`;
      saves.push(d.saveAs(path.join(dir, name)).then(() => name));
    });
    await page.goto(url + `?screen=work&lang=en&theme=${theme}&export_smoke=1`);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000, polling: 50 });
    // Screenshots while the first export runs (the progress card), then at the end.
    for (let i = 0; i < 40; i++) {
      const done = await page.evaluate(() => (JSON.parse(window.bikecraftExports || '[]')).length);
      if (done > 0) break;
      await page.screenshot({ path: path.join(dir, `progress-${String(i).padStart(2, '0')}-1650x962-${theme}.png`) });
      await page.waitForTimeout(150);
    }
    await page.waitForFunction(() => window.bikecraftExportsDone, null, { timeout: 600000, polling: 250 });
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(dir, `after-1650x962-${theme}.png`) });
    const names = await Promise.all(saves);
    report.exports[theme] = JSON.parse(await page.evaluate(() => window.bikecraftExports));
    report.files[theme] = names.map(name => ({ name, bytes: fs.statSync(path.join(dir, name)).size }));
    report.errors.push(...seen.errors.map(e => `${theme}: ${e}`));
    if (reference) {
      const refDir = path.join(reference, theme);
      const expected = (hashes ? Object.keys(hashes[theme]) : fs.readdirSync(refDir).filter(f => /^\d\d-/.test(f))).sort();
      if (JSON.stringify(expected) !== JSON.stringify([...names].sort())) {
        report.mismatches.push(`${theme}: files ${JSON.stringify(names)} vs reference ${JSON.stringify(expected)}`);
      }
      for (const name of names) {
        const bytes = fs.readFileSync(path.join(dir, name));
        const old = path.join(refDir, name);
        const matches = hashes
          ? createHash('sha256').update(bytes).digest('hex') === hashes[theme][name]
          : fs.existsSync(old) && bytes.equals(fs.readFileSync(old));
        if (!matches) report.mismatches.push(`${theme}: ${name} differs`);
      }
    }
    await ctx.close();
  }
  await browser.close();
  console.log(JSON.stringify(report, null, 1));
  const failed = Object.values(report.exports).flat().filter(e => e.error);
  const lazyAtStart = report.startup.filter(s => s.lazy_requests.length);
  const ok = !report.mismatches.length && !report.errors.length && !failed.length
    && Object.values(report.files).every(f => f.length === 17);
  if (!ok) {
    console.error('FAIL', { mismatches: report.mismatches, errors: report.errors, failed, lazyAtStart: lazyAtStart.length });
    process.exit(1);
  }
  if (lazyAtStart.length) console.error('NOTE: startup requested lazy assets', lazyAtStart.map(s => s.lazy_requests));
})().catch(e => {
  console.error(e);
  process.exit(1);
});
