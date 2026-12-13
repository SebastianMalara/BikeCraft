// My parts loads on first use (#311, study §6.2): build-web.sh splits it into
// parts/bikecraft_parts_bg.<hash>.wasm and its texts into i18n/parts.<code>.json
// (app/src/forms/componenti/deferred.rs). This checks that neither is requested
// at startup or by the catalogue view of Parts, that opening My parts loads both,
// that a failed load shows Try again and that it then loads, and that once loaded
// My parts opens again offline and starts a new part (a call into a module slot
// that is not filled would throw). Serve build-web.sh's web-dist, then run with
// NODE_PATH pointing to Playwright:
//   node app/tests/parts-web.cjs http://127.0.0.1:8796/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const base = process.argv[2] || 'http://127.0.0.1:8796/';
const shots = process.argv[3];
const lazy = /\/parts\/|\/i18n\/parts\./;
const MODULE = 'bikecraft-parts-module';

// Positions in the 1650 × 962 window, from the canvas top (a staged preview
// puts a band above it): Try again in the failed My parts view, Catalogue in
// the loaded My parts view, then My parts in the shorter catalogue view.
const RETRY = { x: 824, y: 481 };
const CATALOG_CHIP = { x: 508, y: 209 };
const MINE_CHIP = { x: 588, y: 416 };
// Start in the loaded My parts view: opens the editor, through the module's actions.
const START = { x: 824, y: 455 };

async function open(browser, query, route) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, deviceScaleFactor: 1 });
    if (route) await context.route(/\/parts\/bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/, route);
    const page = await context.newPage();
    const seen = { errors: [], warnings: [], requests: [] };
    page.on('pageerror', e => seen.errors.push(String(e)));
    page.on('console', m => {
        if (m.type() === 'error') seen.errors.push(m.text());
        if (m.type() === 'warning') seen.warnings.push(m.text());
    });
    page.on('request', r => seen.requests.push(new URL(r.url()).pathname));
    await page.goto(base + query);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120_000 });
    return { page, seen, context };
}

const marked = (page, name) => page.waitForFunction(n => performance.getEntriesByName(n).length > 0, name, { timeout: 30_000 });
const parts = seen => seen.requests.filter(p => lazy.test(p)).map(p => p.replace(/.*\/(parts\/)?/, ''));
const shot = async (page, name) => shots && page.screenshot({ path: path.join(shots, name) });
const click = async (page, at) => {
    const top = await page.evaluate(() => document.getElementById('bikecraft_canvas').getBoundingClientRect().top);
    await page.mouse.click(at.x, top + at.y);
    await page.waitForTimeout(400);
};

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
    try {
        // Startup and the catalogue view of Parts: nothing of My parts.
        for (const query of ['?screen=work', '?screen=work&panel=from_catalog']) {
            const s = await open(browser, query);
            await s.page.waitForTimeout(1500);
            assert.deepEqual(parts(s.seen), [], `${query}: ${parts(s.seen)}`);
            assert.deepEqual(s.seen.errors, [], query);
            await s.context.close();
        }

        // Opening My parts loads the module and its texts in the language in use.
        for (const lang of ['it', 'de']) {
            const s = await open(browser, `?lang=${lang}&screen=work&panel=from_catalog&view=mine`);
            await marked(s.page, MODULE);
            await marked(s.page, `bikecraft-parts-${lang}-ready`);
            await s.page.waitForTimeout(500);
            await shot(s.page, `mine-${lang}.png`);
            const [wasm, json] = parts(s.seen).sort();
            assert.equal(json, `parts.${lang}.json`, parts(s.seen).join());
            assert.match(wasm || '', /^bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/, parts(s.seen).join());
            assert.equal(parts(s.seen).length, 2, parts(s.seen).join());
            assert.deepEqual(s.seen.errors, [], lang);
            await s.context.close();
        }

        // A failed load says so and offers Try again, which loads it.
        let fail = true;
        const s = await open(browser, '?screen=work&panel=from_catalog&view=mine', route => (fail ? route.abort() : route.continue()));
        await s.page.waitForTimeout(1500);
        await shot(s.page, 'mine-failed.png');
        assert.ok(s.seen.warnings.some(w => w.startsWith('My parts:')), s.seen.warnings.join('\n'));
        assert.equal(await s.page.evaluate(n => performance.getEntriesByName(n).length, MODULE), 0);
        fail = false;
        await click(s.page, RETRY);
        await marked(s.page, MODULE);
        await s.page.waitForTimeout(500);
        await shot(s.page, 'mine-retried.png');
        // Loaded once, My parts opens again offline with no request.
        await s.context.setOffline(true);
        const before = s.seen.requests.length;
        await click(s.page, CATALOG_CHIP);
        await shot(s.page, 'offline-catalog.png');
        await click(s.page, MINE_CHIP);
        await s.page.waitForTimeout(500);
        await shot(s.page, 'mine-offline.png');
        assert.deepEqual(s.seen.requests.slice(before).filter(p => lazy.test(p)), []);
        await click(s.page, START);
        await s.page.waitForTimeout(500);
        await shot(s.page, 'mine-editor.png');
        // The aborted request is logged by the browser as an error; nothing else.
        assert.deepEqual(s.seen.errors.filter(e => !/Failed to load resource|ERR_FAILED|net::/.test(e)), []);
        await s.context.close();
        console.log('parts-web: ok');
    } finally {
        await browser.close();
    }
})().catch(e => {
    console.error(e);
    process.exit(1);
});
