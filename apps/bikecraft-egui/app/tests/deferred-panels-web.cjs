// Run against a build-web.sh preview with NODE_PATH pointing to Playwright:
// node app/tests/deferred-panels-web.cjs http://127.0.0.1:8796/
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { chromium } = require('playwright');
const base = process.argv[2] || 'http://127.0.0.1:8796/';
const moduleUrl = /\/parts\/bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/;

// The drivetrain data (`parts/drive_config_v1.<hash>.json`) failing on its own. A small server
// in front of the preview does it, so the browser's HTTP cache behaves as in use (Playwright's
// routing switches the cache off).
const http = require('node:http');
const fs = require('node:fs');
const dataPath = /\/parts\/drive_config_v1\.[0-9a-f]{12}\.json$/;
const snippetPath = /\/snippets\/[^/]+\/[^/]+\.js$/;

async function faultyServer(state) {
    const server = http.createServer(async (req, res) => {
        const path = new URL(req.url, base).pathname;
        const upstream = await fetch(new URL(req.url.slice(1), base));
        let body = Buffer.from(await upstream.arrayBuffer());
        let status = upstream.status;
        let type = upstream.headers.get('content-type') || 'application/octet-stream';
        const headers = {};
        // A scenario can replace the digest the snippet carries: a missing or malformed
        // one, or the digest of the wrong-schema body it will serve (state.digest).
        if (state.digest && snippetPath.test(path)) {
            const text = body.toString();
            const name = text.match(/parts\/drive_config_v1\.[0-9a-f]{12}\.json/);
            if (name && /sha256-[A-Za-z0-9+/]{43}=/.test(text)) {
                let digest = state.digest;
                if (digest === 'wrong-schema') {
                    const at = path.slice(0, path.indexOf('/snippets/') + 1) + name[0];
                    const real = await (await fetch(new URL(at, base))).text();
                    state.wrongBody = real.replace('"schema_version": 1', '"schema_version": 2');
                    digest = 'sha256-' + crypto.createHash('sha256').update(state.wrongBody).digest('base64');
                }
                body = Buffer.from(text.replace(/sha256-[A-Za-z0-9+/]{43}=/, digest));
            }
        }
        // The app asks the status alone after a failure: that takes no fault from the list.
        if (dataPath.test(path) && req.method === 'HEAD') status = state.fault === 'gone' ? 404 : status;
        else if (dataPath.test(path)) {
            state.asked++;
            const fault = state.faults.length ? state.faults.shift() : state.fault;
            const real = body.toString();
            state.real = real;
            if (fault === 'gone') { status = 404; type = 'text/html'; body = Buffer.from('<!doctype html>404'); }
            else if (fault === 'html') { type = 'text/html'; body = Buffer.from('<!doctype html><p>portal'); }
            else if (fault === 'null' || fault === 'object' || fault === 'list') body = Buffer.from({ null: 'null', object: '{}', list: '[]' }[fault]);
            else if (fault === 'version') body = Buffer.from(real.replace('"schema_version": 1', '"schema_version": 2'));
            else if (fault === 'truncated') body = body.subarray(0, body.length >> 1);
            else if (fault === 'wrongschema') body = Buffer.from(state.wrongBody);
            // As the hosted files are: a bad answer stays in the cache unless the app goes past it.
            if (status === 200) headers['cache-control'] = 'public, max-age=31536000, immutable';
        }
        res.writeHead(status, { ...headers, 'content-type': type, 'content-length': body.length });
        res.end(body);
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    return { url: `http://127.0.0.1:${server.address().port}/`, close: () => { server.closeAllConnections(); server.close(); } };
}

async function driveData(browser) {
    const state = { fault: null, faults: [], asked: 0 };
    const server = await faultyServer(state);
    const failures = [];
    const failed = /drivetrain configurator could not be loaded/i;
    const alert = page => page.evaluate(() => document.querySelector('[role=alert]')?.textContent || '');
    const has = (page, label) => page.locator(`#studio-tree [aria-label="${label}"]`).count().then(n => n > 0);
    const press = async (page, label) => page.locator(`#studio-tree [aria-label="${label}"]`).first().evaluate(e => e.click());
    const shows = (page, label) => page.locator(`#studio-tree [aria-label="${label}"]`).first().waitFor({ state: 'attached', timeout: 30000 });
    const alerts = (page, text) => page.waitForFunction(t => new RegExp(t, 'i').test(document.querySelector('[role=alert]')?.textContent || ''), text, { timeout: 30000 });
    const saved = async page => {
        const [download] = await Promise.all([page.waitForEvent('download', { timeout: 20000 }), page.keyboard.press('Meta+s')]);
        return fs.readFileSync(await download.path(), 'utf8');
    };
    const search = async page => {
        await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
        await page.keyboard.press('Escape');
        await page.keyboard.press('s');
        await page.waitForTimeout(300);
        await page.keyboard.type('configure', { delay: 30 });
        await page.waitForTimeout(400);
        await page.keyboard.press('Enter');
    };
    const closeAndSave = async page => {
        await page.keyboard.press('Escape');
        await page.waitForTimeout(600);
        return saved(page);
    };
    const open = async (context, query = 'panel=drive_wizard') => {
        const page = await context.newPage();
        const errors = [], modules = [];
        page.on('pageerror', e => errors.push(String(e)));
        page.on('request', r => { if (moduleUrl.test(r.url())) modules.push(r.url()); });
        await page.goto(`${server.url}?screen=work&lang=en&${query}`);
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
        return { page, errors, modules };
    };
    const scenario = async (name, body) => {
        Object.assign(state, { fault: null, faults: [], asked: 0, digest: null, wrongBody: null });
        const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
        try {
            await body(context);
            console.log('ok   ' + name);
        } catch (e) {
            failures.push(name);
            console.log('FAIL ' + name + ': ' + e.message.split('\n')[0].slice(0, 200));
        }
        await context.close();
    };
    // Nothing is chosen or applied on a wrong answer, and Retry brings the right choices.
    for (const fault of ['null', 'object', 'list', 'version', 'truncated', 'html']) {
        await scenario(`wrong contents (${fault}) asks to retry, then recovers past the cache`, async context => {
            state.fault = fault;
            const { page, errors, modules } = await open(context);
            await alerts(page, failed.source);
            for (const label of ['Chain', 'Add', 'Apply']) assert.ok(!await has(page, label), `${label} shows on a wrong answer`);
            const before = await closeAndSave(page);
            state.fault = null;
            await search(page);
            await page.waitForTimeout(800);
            if (!await has(page, 'Chain')) await press(page, 'Try again');
            await shows(page, 'Chain');
            await press(page, 'Cassette');
            // The choices are the data's own: its freehub bodies are offered (the rows on screen).
            await shows(page, 'Any body');
            await press(page, 'Any body');
            for (const { name } of JSON.parse(state.real).freehub_bodies.slice(0, 8)) await shows(page, name);
            await page.keyboard.press('Escape');
            await page.waitForTimeout(400);
            await press(page, 'Cancel');
            await page.waitForTimeout(600);
            assert.equal(await saved(page), before, 'the project changed');
            assert.equal(state.asked, 2, 'retry must ask the server again');
            assert.equal(modules.length, 1, 'the module that had loaded is kept');
            assert.deepEqual(errors, []);
        });
    }
    await scenario('two failures, then fine', async context => {
        state.faults = ['object', 'truncated'];
        const { page } = await open(context);
        await alerts(page, failed.source);
        await press(page, 'Try again');
        await page.waitForTimeout(1500);
        assert.ok(!await has(page, 'Chain'));
        await alerts(page, failed.source);
        await press(page, 'Try again');
        await shows(page, 'Chain');
        assert.equal(state.asked, 3);
    });
    await scenario('gone from the server: save and reload', async context => {
        state.fault = 'gone';
        const { page } = await open(context);
        await alerts(page, 'save your project.*reload');
        assert.ok(!await has(page, 'Chain'));
        await closeAndSave(page);
    });
    await scenario('offline, then back', async context => {
        const { page } = await open(context, '');
        await context.setOffline(true);
        await search(page);
        await alerts(page, failed.source);
        await context.setOffline(false);
        await press(page, 'Try again');
        await shows(page, 'Chain');
    });
    await scenario('a second tab after a bad answer in the first', async context => {
        state.fault = 'object';
        const first = await open(context);
        await alerts(first.page, failed.source);
        state.fault = null;
        const second = await open(context);
        await second.page.waitForTimeout(1500);
        if (!await has(second.page, 'Chain')) await press(second.page, 'Try again');
        await shows(second.page, 'Chain');
        assert.ok(!await has(first.page, 'Chain'), 'the first tab waits for its own Retry');
    });
    await scenario('My parts works while the drivetrain data does not', async context => {
        state.fault = 'gone';
        const { page } = await open(context, 'panel=from_catalog&view=mine');
        await page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0, null, { timeout: 30000 });
        await page.waitForTimeout(2000);
        assert.ok(!/could not be loaded/.test(await alert(page)), await alert(page));
        assert.ok(!await has(page, 'Try again'));
    });
    // A missing or malformed digest must not reach the fetch at all: the failed state
    // with the normal words, and no request for the body (an unverified body never loads).
    for (const [name, digest] of [['missing', 'sha256-'], ['malformed', 'sha256-AAAA'], ['placeholder', 'sha256-DRIVE_DATA_DIGEST']]) {
        await scenario(`a ${name} digest fails before any fetch`, async context => {
            state.digest = digest;
            const { page } = await open(context);
            await alerts(page, failed.source);
            assert.equal(state.asked, 0, 'the data was fetched with a bad digest');
            assert.ok(!/save your project/i.test(await alert(page)), 'the gone words on a bad digest');
            assert.ok(!await has(page, 'Chain'), 'the configurator opened on a bad digest');
        });
    }
    // A 404, then a verified body with the wrong schema: the reason of the first
    // failure must not colour the second attempt's words.
    await scenario('a wrong schema after a 404 says the normal words', async context => {
        state.digest = 'wrong-schema';
        state.fault = 'gone';
        const { page } = await open(context);
        await alerts(page, 'save your project.*reload');
        state.fault = 'wrongschema';
        await press(page, 'Try again');
        await alerts(page, failed.source);
        assert.ok(!/save your project|reload the page/i.test(await alert(page)), 'the stale reload words stay');
        assert.equal(state.asked, 2);
    });
    server.close();
    assert.deepEqual(failures, []);
}

(async () => {
    const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
    try {
        await driveData(browser);
        if (process.env.ONLY === 'data') return;
        for (const [query, ready] of [['configure', 'Chain'], ['against a revision', 'Capture current revision']]) {
            const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await context.newPage();
            const errors = [], requests = [];
            let fail = true;
            page.on('pageerror', e => errors.push(String(e)));
            page.on('request', r => { if (moduleUrl.test(r.url())) requests.push(r.url()); });
            await page.route(moduleUrl, async route => { if (fail) { await new Promise(resolve => setTimeout(resolve, 700)); await route.abort('failed'); } else await route.continue(); });
            await page.goto(base + '?screen=work&lang=en');
            await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
            await page.waitForTimeout(1000);
            assert.equal(requests.length, 0, 'startup must not request the deferred module');
            await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
            await page.keyboard.press('Escape');
            await page.keyboard.press('s');
            await page.waitForTimeout(300);
            await page.keyboard.type(query, { delay: 30 });
            await page.waitForTimeout(400);
            await page.keyboard.press('Enter');
            const message = query === 'configure' ? 'drivetrain configurator' : 'comparison';
            await page.waitForFunction(m => document.querySelector('[role=status]')?.textContent.includes('Loading ' + m), message);
            const retry = page.getByRole('button', { name: 'Try again' }).first();
            await retry.waitFor({ state: 'attached', timeout: 30000 });
            await page.waitForFunction(m => document.querySelector('[role=alert]')?.textContent.toLowerCase().includes(m + ' could not be loaded'), message);
            await page.waitForFunction(() => {
                const canvas = document.querySelector('canvas');
                const active = document.getElementById(canvas?.getAttribute('aria-activedescendant'));
                return active?.getAttribute('aria-label') === 'Try again';
            });
            const ordered = await page.evaluate(() => {
                const tree = document.querySelector('#studio-tree');
                const text = [...tree.querySelectorAll('*')].find(e => e.childElementCount === 0 && e.textContent.toLowerCase().includes('could not be loaded'));
                const button = [...tree.querySelectorAll('[role=button],button')].find(e => e.getAttribute('aria-label') === 'Try again');
                return !!text && !!button && !!(text.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING);
            });
            assert.ok(ordered, 'failure message must precede retry in the accessibility tree');
            fail = false;
            await page.keyboard.press('Enter');
            const control = query === 'configure' ? page.locator('#studio-tree [aria-label="Chain"]').first() : page.getByRole('button', { name: ready }).first();
            await control.waitFor({ state: 'attached', timeout: 30000 });
            assert.equal(requests.length, 2, 'retry must request the module again');
            if (query === 'configure') {
                await page.waitForFunction(() => {
                    const canvas = document.querySelector('canvas');
                    const active = document.getElementById(canvas?.getAttribute('aria-activedescendant'));
                    return active?.getAttribute('aria-label') === 'Cancel';
                });
            }
            if (query === 'configure') {
                await page.locator('#studio-tree [aria-label="Belt"]').first().evaluate(e => e.click());
                await page.waitForTimeout(300);
                await page.getByRole('button', { name: 'Apply', exact: true }).evaluate(e => e.click());
                await page.getByRole('button', { name: 'Cancel', exact: true }).waitFor({ state: 'detached', timeout: 30000 });
            } else {
                await control.evaluate(e => e.click());
                await page.getByRole('button', { name: 'Remove revision' }).waitFor({ state: 'attached', timeout: 30000 });
            }
            assert.deepEqual(errors, []);
            await context.close();
        }
        // First keyboard open, without an error, restores the configurator's first focus.
        {
            const first = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await first.newPage();
            await page.route(moduleUrl, async route => { await new Promise(resolve => setTimeout(resolve, 700)); await route.continue(); });
            await page.goto(base + '?screen=work&lang=en');
            await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
            await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
            await page.keyboard.press('Escape');
            await page.keyboard.press('s');
            await page.waitForTimeout(300);
            await page.keyboard.type('configure', { delay: 30 });
            await page.waitForTimeout(400);
            await page.keyboard.press('Enter');
            await page.locator('#studio-tree [aria-label="Chain"]').first().waitFor({ state: 'attached', timeout: 30000 });
            await page.waitForFunction(() => {
                const canvas = document.querySelector('canvas');
                const active = document.getElementById(canvas?.getAttribute('aria-activedescendant'));
                return active?.getAttribute('aria-label') === 'Cancel';
            });
            await first.close();
        }
        // Workshop panels: their real Retry, and no rows acted on before the module is here.
        // Each lands where a warm open of it does: the cut list's card moves, the frame bag's stays.
        for (const [panel, landing] of [['cut_list', 'Move panel'], ['frame_bag', 'Close (Esc)']]) {
            const workshop = await browser.newContext({ viewport: { width: 1650, height: 962 } });
            const page = await workshop.newPage();
            const requests = [], errors = [];
            let fail = true;
            page.on('pageerror', e => errors.push(String(e)));
            page.on('request', r => { if (moduleUrl.test(r.url())) requests.push(r.url()); });
            await page.route(moduleUrl, async route => { await new Promise(resolve => setTimeout(resolve, 700)); if (fail) await route.abort('failed'); else await route.continue(); });
            await page.goto(base + '?screen=work&lang=en&panel=' + panel);
            await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
            await page.waitForFunction(() => document.querySelector('[role=status]')?.textContent.includes('Loading the workshop'));
            await page.waitForFunction(() => document.querySelector('[role=alert]')?.textContent.includes('The workshop could not be loaded'));
            const focused = () => page.evaluate(() => {
                const canvas = document.querySelector('canvas');
                return document.getElementById(canvas?.getAttribute('aria-activedescendant'))?.getAttribute('aria-label') ?? '';
            });
            assert.equal(await focused(), 'Try again');
            fail = false;
            await page.keyboard.press('Enter');
            await page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0, null, { timeout: 30000 });
            // The panel's own loading note goes; the status region keeps the last line said.
            await page.waitForFunction(() => !document.querySelector('#studio-tree').textContent.includes('Loading the workshop'));
            await page.waitForTimeout(1000);
            assert.equal(await focused(), landing, panel);
            assert.equal(requests.length, 2, 'retry must request the module again');
            assert.deepEqual(errors, []);
            await workshop.close();
        }
        // My Parts uses the same loader and must announce and focus retry too.
        const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
        const page = await context.newPage();
        let fail = true;
        await page.route(moduleUrl, async route => { if (fail) { await new Promise(resolve => setTimeout(resolve, 800)); await route.abort('failed'); } else await route.continue(); });
        await page.goto(base + '?screen=work&lang=en&panel=from_catalog&view=mine');
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
        await page.waitForFunction(() => document.querySelector('[role=status]')?.textContent.includes('Loading My parts'));
        await page.waitForFunction(() => document.querySelector('[role=alert]')?.textContent.includes('My parts could not be loaded'));
        await page.waitForFunction(() => {
            const canvas = document.querySelector('canvas');
            const active = document.getElementById(canvas?.getAttribute('aria-activedescendant'));
            return active?.getAttribute('aria-label') === 'Try again';
        });
        fail = false;
        await page.keyboard.press('Enter');
        await page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0);
        await context.close();
        console.log('deferred-panels-web: loading failure, retry and panel actions passed');
    } finally {
        await browser.close();
    }
})().catch(e => { console.error(e); process.exitCode = 1; });
