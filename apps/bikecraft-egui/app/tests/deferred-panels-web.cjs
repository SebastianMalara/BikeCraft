// Run against a build-web.sh preview with NODE_PATH pointing to Playwright:
// node app/tests/deferred-panels-web.cjs http://127.0.0.1:8796/
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const base = process.argv[2] || 'http://127.0.0.1:8796/';
const moduleUrl = /\/parts\/bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/;

(async () => {
    const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
    try {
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
                    return active?.getAttribute('aria-label')?.startsWith('Close');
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
                return active?.getAttribute('aria-label')?.startsWith('Close');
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
