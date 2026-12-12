// Browser regression test for export worker error recovery (#286):
// 1. A normal encoder error (invalid job input) fails the job without restarting the worker.
// 2. A fatal Wasm trap (WebAssembly.RuntimeError) resets the worker so the next valid job completes.
// 3. A worker load error resets the worker so the next valid job completes.
//
// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
//   node app/tests/export-worker-recovery-web.cjs http://127.0.0.1:8797/
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

const base = new URL(process.argv[2] || 'http://127.0.0.1:8797/');

const VALID_JOB = JSON.stringify({
    version: 6,
    job: {
        kind: 'dxf',
        svg: '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10"><line x1="0" y1="0" x2="10" y2="10"/></svg>',
        view: 'side',
        revision: 'a'.repeat(64), // DXF revisions are SHA-256 hex digests
    },
});

async function findExportSnippet(baseUrl) {
    const html = await (await fetch(baseUrl)).text();
    const glueMatch = html.match(/"(\.\/(?:a\/[0-9a-f]+\/)?bikecraft\.js)"/);
    assert.ok(glueMatch, 'index.html should reference bikecraft.js');
    const glueUrl = new URL(glueMatch[1], baseUrl);
    const glue = await (await fetch(glueUrl)).text();
    const snippets = [...glue.matchAll(/['"](\.\/snippets\/[^'"]+\.js)['"]/g)].map(m => new URL(m[1], glueUrl));
    for (const url of snippets) {
        const src = await (await fetch(url)).text();
        if (src.includes('export_run')) return url.href;
    }
    throw new Error('export_run snippet not found in web-dist');
}

async function openHarness(context, snippetUrl) {
    const page = await context.newPage();
    await page.route(base.href, route => route.fulfill({
        status: 200,
        contentType: 'text/html',
        body: `<!doctype html><script type="module">import * as api from ${JSON.stringify(snippetUrl)}; window.exportApi = api;</script>`,
    }));
    await page.goto(base.href);
    await page.waitForFunction(() => Boolean(window.exportApi), null, { timeout: 30_000 });
    return page;
}

(async () => {
    const snippetUrl = await findExportSnippet(base);
    const browser = await chromium.launch();
    try {
        // 1. Normal invalid input keeps the worker open for the next valid job.
        {
            const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await openHarness(context, snippetUrl);
            let workerFetches = 0;
            page.on('request', req => {
                if (/\/export-worker\.js$/.test(new URL(req.url()).pathname)) workerFetches++;
            });

            const bad = await page.evaluate(() =>
                window.exportApi.export_run('{not json').then(() => ({ ok: true }), e => ({ ok: false, error: e.message }))
            );
            assert.equal(bad.ok, false);
            assert.equal(workerFetches, 1, 'initial job should start one worker');

            const good = await page.evaluate(job =>
                window.exportApi.export_run(job).then(b => new TextDecoder().decode(b))
            , VALID_JOB);
            assert.match(good, /SECTION/);
            assert.equal(workerFetches, 1, 'non-fatal error must reuse the existing worker');
            await context.close();
        }

        // 2. A fatal Wasm trap resets the worker so the next valid job runs on a fresh instance.
        {
            const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await openHarness(context, snippetUrl);
            let workerFetches = 0;
            let exportModFetches = 0;
            page.on('request', req => {
                if (/\/export-worker\.js$/.test(new URL(req.url()).pathname)) workerFetches++;
            });
            await page.route(/\/export\/bikecraft_export\.js$/, async route => {
                exportModFetches++;
                if (exportModFetches > 1) return route.continue();
                const response = await route.fetch();
                const original = await response.text();
                const patched = original.replace(
                    'export function run(',
                    'function realRun('
                );
                assert.notEqual(patched, original, 'expected export function run( in bikecraft_export.js');
                const body = patched + `
let __trapped = false;
const __trapWasm = new Uint8Array([0,97,115,109,1,0,0,0,1,4,1,96,0,0,3,2,1,0,7,5,1,1,116,0,0,10,5,1,3,0,0,11]);
export function run(job) {
  if (__trapped) throw new Error('reused trapped worker');
  __trapped = true;
  new WebAssembly.Instance(new WebAssembly.Module(__trapWasm)).exports.t();
  return realRun(job);
}
`;
                await route.fulfill({
                    response,
                    headers: { ...response.headers(), 'cache-control': 'no-store' },
                    body,
                });
            });

            const trapped = await page.evaluate(job =>
                window.exportApi.export_run(job).then(() => ({ ok: true }), e => ({ ok: false, error: e.message }))
            , VALID_JOB);
            assert.equal(trapped.ok, false);
            assert.match(trapped.error, /unreachable/i);
            assert.equal(workerFetches, 1);

            const recovered = await page.evaluate(job =>
                window.exportApi.export_run(job).then(b => new TextDecoder().decode(b))
            , VALID_JOB);
            assert.match(recovered, /SECTION/);
            assert.equal(workerFetches, 2, 'fatal Wasm trap must restart the export worker');
            assert.equal(exportModFetches, 2, 'fresh worker must reload the export module');
            await context.close();
        }

        // 3. A worker load failure resets the worker so a subsequent retry succeeds.
        {
            const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await openHarness(context, snippetUrl);
            let attempts = 0;
            await page.route(/\/export-worker\.js$/, route => {
                attempts++;
                if (attempts === 1) return route.fulfill({ status: 500, body: 'unavailable' });
                return route.continue();
            });

            const failed = await page.evaluate(job =>
                window.exportApi.export_run(job).then(() => ({ ok: true }), e => ({ ok: false, error: e.message }))
            , VALID_JOB);
            assert.equal(failed.ok, false);

            const recovered = await page.evaluate(job =>
                window.exportApi.export_run(job).then(b => new TextDecoder().decode(b))
            , VALID_JOB);
            assert.match(recovered, /SECTION/);
            assert.equal(attempts, 2);
            await context.close();
        }

        console.log('Export worker keeps running on invalid input and restarts cleanly after Wasm traps and load failures.');
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
