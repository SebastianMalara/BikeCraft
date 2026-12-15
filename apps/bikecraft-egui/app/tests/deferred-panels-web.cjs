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
            await page.route(moduleUrl, route => fail ? route.abort('failed') : route.continue());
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
            const retry = page.getByRole('button', { name: 'Try again' }).first();
            await retry.waitFor({ state: 'attached', timeout: 30000 });
            fail = false;
            await retry.evaluate(e => e.click());
            const control = query === 'configure' ? page.locator('#studio-tree [aria-label="Chain"]').first() : page.getByRole('button', { name: ready }).first();
            await control.waitFor({ state: 'attached', timeout: 30000 });
            assert.equal(requests.length, 2, 'retry must request the module again');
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
        console.log('deferred-panels-web: loading failure, retry and panel actions passed');
    } finally {
        await browser.close();
    }
})().catch(e => { console.error(e); process.exitCode = 1; });
