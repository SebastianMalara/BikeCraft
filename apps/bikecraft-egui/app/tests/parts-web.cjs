// My parts loads on first use (#311, study §6.2): build-web.sh splits it into
// parts/bikecraft_parts_bg.<hash>.wasm and its texts into i18n/parts.<code>.json
// (app/src/forms/componenti/deferred.rs). This checks that neither is requested
// at startup or by the catalogue view of Parts, that opening My parts loads both,
// that a failed load (of the module or of the texts) shows Try again and that it
// then loads, that once loaded My parts opens again offline and starts a new part
// (a call into a module slot that is not filled would throw), and that Add your
// own fork clicked before the module is here opens the editor once it is, and
// that Save draft waits while another tab holds the library's Web Lock, then
// saves. Each click is checked: the window changes, and the editor takes
// typing. Serve
// build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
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
const CATALOG_CHIP = { x: 508, y: 158 };
const MINE_CHIP = { x: 588, y: 416 };
// Start in the loaded My parts view: opens the editor, through the module's actions.
const START = { x: 824, y: 434 };
// A text field of a new part's editor (Instrument of a tube, Brand of a fork).
const TUBE_FIELD = { x: 902, y: 358 };
const FORK_FIELD = { x: 902, y: 400 };
// Add your own fork in the Fork card.
const ADD_FORK = { x: 1502, y: 384 };
// Save draft in a new fork's editor scrolled to its end.
const SAVE_DRAFT = { x: 822, y: 460 };
const KEY = 'bikecraft:parts:v1';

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
const top = page => page.evaluate(() => document.getElementById('bikecraft_canvas').getBoundingClientRect().top);
const click = async (page, at) => {
    await page.mouse.click(at.x, (await top(page)) + at.y);
    await page.waitForTimeout(400);
};
// The Parts window's area, to see that a click changed the view.
const area = async page => page.screenshot({ clip: { x: 460, y: (await top(page)) + 60, width: 730, height: 840 } });
// egui focuses its hidden text input when a text field takes the keyboard.
const typing = page => page.evaluate(() => document.activeElement && document.activeElement.tagName === 'INPUT');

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
        const loaded = await area(s.page);
        await click(s.page, CATALOG_CHIP);
        await shot(s.page, 'offline-catalog.png');
        const catalog = await area(s.page);
        assert.ok(!catalog.equals(loaded), 'the Catalogue chip opened the catalogue');
        await click(s.page, MINE_CHIP);
        await s.page.waitForTimeout(500);
        await shot(s.page, 'mine-offline.png');
        const mine = await area(s.page);
        assert.ok(!mine.equals(catalog), 'the My parts chip opened My parts');
        assert.deepEqual(s.seen.requests.slice(before).filter(p => lazy.test(p)), []);
        await click(s.page, START);
        await s.page.waitForTimeout(500);
        await shot(s.page, 'mine-editor.png');
        assert.ok(!(await area(s.page)).equals(mine), 'Start opened the editor');
        assert.equal(await typing(s.page), false);
        await click(s.page, TUBE_FIELD);
        assert.equal(await typing(s.page), true, 'the editor has a text field there');
        // The aborted request is logged by the browser as an error; nothing else.
        assert.deepEqual(s.seen.errors.filter(e => !/Failed to load resource|ERR_FAILED|net::/.test(e)), []);
        await s.context.close();

        // The texts fail on their own: the same Try again loads them.
        let textsFail = true;
        const t = await open(browser, '?lang=en&screen=work&panel=from_catalog&view=mine');
        await t.context.route(/\/i18n\/parts\.en\.json$/, route => (textsFail ? route.abort() : route.continue()));
        await t.page.reload();
        await t.page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120_000 });
        await marked(t.page, MODULE);
        await t.page.waitForTimeout(1000);
        await shot(t.page, 'texts-failed.png');
        assert.ok(t.seen.warnings.some(w => w.includes('parts.en.json')), t.seen.warnings.join('\n'));
        textsFail = false;
        await click(t.page, RETRY);
        await marked(t.page, 'bikecraft-parts-en-ready');
        await t.context.close();

        // Add your own fork before the module is here: its load fails, Try
        // again stays on, and the editor opens once the module is here.
        let coldFail = true;
        const c = await open(browser, '?lang=en&screen=work&panel=fork', route => (coldFail ? route.abort() : setTimeout(() => route.continue(), 2500)));
        await c.page.waitForTimeout(500);
        await click(c.page, ADD_FORK);
        await c.page.waitForTimeout(1000);
        await shot(c.page, 'cold-fork-failed.png');
        coldFail = false;
        await click(c.page, RETRY);
        assert.equal(await c.page.evaluate(n => performance.getEntriesByName(n).length, MODULE), 0, 'clicked while loading');
        await marked(c.page, MODULE);
        await c.page.waitForTimeout(800);
        await shot(c.page, 'cold-fork-editor.png');
        await click(c.page, FORK_FIELD);
        assert.equal(await typing(c.page), true, 'the fork editor opened by itself');
        // Another tab of the origin holds the library's lock: Save draft waits.
        await c.page.keyboard.type('Acme');
        const other = await c.context.newPage();
        await other.goto(base + 'lock-holder');
        await other.evaluate(k => new Promise(held => navigator.locks.request(k, () => new Promise(release => {
            window.release = release;
            held();
        }))), KEY);
        await c.page.mouse.move(824, (await top(c.page)) + 500);
        for (let i = 0; i < 30; i++) await c.page.mouse.wheel(0, 400);
        await c.page.waitForTimeout(800);
        await click(c.page, SAVE_DRAFT);
        await c.page.waitForTimeout(800);
        assert.equal(await c.page.evaluate(k => localStorage.getItem(k), KEY), null, 'nothing written under another tab\'s lock');
        // The editor says it waits, takes no input, and offers Stop waiting.
        await shot(c.page, 'waiting-for-lock.png');
        await other.evaluate(() => window.release());
        await c.page.waitForFunction(k => (localStorage.getItem(k) || '').includes('Acme'), KEY, { timeout: 5000 });
        await shot(c.page, 'saved-after-lock.png');
        assert.deepEqual(c.seen.errors.filter(e => !/Failed to load resource|ERR_FAILED|net::/.test(e)), []);
        await c.context.close();
        console.log('parts-web: ok');
    } finally {
        await browser.close();
    }
})().catch(e => {
    console.error(e);
    process.exit(1);
});
