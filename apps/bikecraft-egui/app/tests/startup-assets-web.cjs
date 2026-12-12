// The startup module leaves out the component catalogue and Studio's texts other
// than Italian: the page fetches catalog.json and, unless it is Italian, the active
// language's file alongside the module, and other languages on demand. Serve build-web.sh's web-dist (or a staged
// preview), then run with NODE_PATH pointing to Playwright:
// node app/tests/startup-assets-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const base = process.argv[2] || 'http://127.0.0.1:8797/';
const shots = process.argv[3];

async function open(browser, query, init) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
    if (init) await context.addInitScript(init);
    const page = await context.newPage();
    const seen = { errors: [], requests: [], firstFrameRequests: null };
    page.on('pageerror', e => seen.errors.push(String(e)));
    page.on('console', m => { if (m.type() === 'error') seen.errors.push(m.text()); });
    page.on('request', r => seen.requests.push(new URL(r.url()).pathname));
    await page.goto(base + query);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120_000 });
    seen.firstFrameRequests = [...seen.requests];
    await page.waitForTimeout(500);
    return { page, seen, context };
}

// The app bar's language button and the Español item of its menu (1650 × 962 window),
// from the canvas top (a staged preview puts a band above it).
const LANG_BUTTON = { x: 1557, y: 18 };
const LANG_ITEM = { x: 1460, y: 147 };

const names = requests => requests.filter(p => /catalog|\/i18n\/|\/c\/[0-9a-f]{12}\.json$/.test(p)).map(p => p.replace(/.*\//, ''));

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
    try {
        // German from the address: the catalogue and German, nothing else, before the first frame.
        const de = await open(browser, '?lang=de&screen=work');
        const early = names(de.seen.firstFrameRequests);
        assert.ok(early.some(n => /^(catalog|[0-9a-f]{12})\.json$/.test(n)), `no catalogue request: ${early}`);
        assert.ok(early.includes('lang.de.json'), `no German texts: ${early}`);
        assert.ok(!early.includes('lang.en.json') && !early.includes('lang.it.json'), `extra languages: ${early}`);
        if (shots) await de.page.screenshot({ path: path.join(shots, 'startup-de.png') });
        assert.deepEqual(de.seen.errors, []);
        await de.context.close();

        // The saved setting picks the language when the address has none.
        const saved = await open(browser, '?screen=work', () => {
            if (!localStorage.getItem('bikecraft-settings')) localStorage.setItem('bikecraft-settings', '(lang:Fr)');
        });
        assert.ok(names(saved.seen.firstFrameRequests).includes('lang.fr.json'), names(saved.seen.firstFrameRequests).join());
        assert.deepEqual(saved.seen.errors, []);
        await saved.context.close();

        // Default Italian is embedded: only the catalogue; the catalogue-backed panel opens.
        const it = await open(browser, '?screen=work&panel=from_catalog');
        assert.deepEqual(names(it.seen.firstFrameRequests).filter(n => n.startsWith('lang.')), []);
        if (shots) await it.page.screenshot({ path: path.join(shots, 'catalog-panel-it.png') });
        assert.deepEqual(it.seen.errors, []);
        await it.context.close();

        // Switching language at run time fetches that language and redraws in it.
        const sw = await open(browser, '?screen=work');
        if (shots) await sw.page.screenshot({ path: path.join(shots, 'switch-before.png') });
        const top = await sw.page.evaluate(() => document.getElementById('bikecraft_canvas').getBoundingClientRect().top);
        await sw.page.mouse.click(LANG_BUTTON.x, top + LANG_BUTTON.y);
        await sw.page.waitForTimeout(400);
        if (shots) await sw.page.screenshot({ path: path.join(shots, 'switch-menu.png') });
        await sw.page.mouse.click(LANG_ITEM.x, top + LANG_ITEM.y);
        await sw.page.waitForFunction(() => performance.getEntriesByName('bikecraft-i18n-es-ready').length > 0, null, { timeout: 30_000 });
        await sw.page.waitForTimeout(500);
        assert.ok(names(sw.seen.requests).includes('lang.es.json'), names(sw.seen.requests).join());
        if (shots) await sw.page.screenshot({ path: path.join(shots, 'switch-es.png') });
        const saved2 = await sw.page.evaluate(() => localStorage.getItem('bikecraft-settings'));
        assert.match(saved2 || '', /lang:\s*"?Es/i);
        // English aliases are available on demand, even in a fresh non-English session.
        assert.ok(!names(sw.seen.requests).includes('lang.en.json'));
        await sw.page.mouse.click(825, top + 600);
        await sw.page.keyboard.press('s');
        await sw.page.keyboard.type('stock', { delay: 40 });
        await sw.page.waitForFunction(() => performance.getEntriesByName('bikecraft-i18n-en-ready').length > 0, null, { timeout: 30_000 });
        assert.equal(names(sw.seen.requests).filter(n => n === 'lang.en.json').length, 1);
        if (shots) await sw.page.screenshot({ path: path.join(shots, 'search-en-from-es.png') });
        assert.deepEqual(sw.seen.errors, []);
        await sw.context.close();
        console.log('Startup fetched the catalogue and only the active language; the language switch works; no console errors.');
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
