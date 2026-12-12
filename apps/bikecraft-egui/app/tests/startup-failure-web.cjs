// A failed start or a panic shows a message instead of "BikeCraft…" or a frozen
// canvas (#249). Serve build-web.sh's web-dist, then run with NODE_PATH pointing
// to Playwright:
// node app/tests/startup-failure-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const base = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
const shots = process.argv[3];

async function message(page) {
    await page.waitForSelector('#loading.failed', { timeout: 90_000 });
    return page.textContent('#loading');
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch();
    try {
        const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });

        // The JavaScript glue download breaks (#281).
        const noGlue = await context.newPage();
        await noGlue.route(/bikecraft\.js$/, route => route.abort());
        await noGlue.goto(base.href);
        const glueFailed = await message(noGlue);
        assert.match(glueFailed, /BikeCraft could not start/);
        assert.equal(await noGlue.getAttribute('#loading', 'role'), 'alert');
        if (shots) await noGlue.screenshot({ path: path.join(shots, 'glue-failed.png') });

        // The module download breaks.
        const broken = await context.newPage();
        await broken.route(/bikecraft_bg\.wasm/, route => route.abort());
        await broken.goto(base.href);
        const failed = await message(broken);
        assert.match(failed, /BikeCraft could not start/);
        if (shots) await broken.screenshot({ path: path.join(shots, 'startup-failed.png') });

        // The catalogue download breaks (its own file, or its staged c/<hash>.json).
        const noCatalog = await context.newPage();
        await noCatalog.route(/\/catalog\.json|\/c\/[0-9a-f]+\.json/, route => route.abort());
        await noCatalog.goto(base.href);
        assert.match(await message(noCatalog), /component catalogue did not load/);
        if (shots) await noCatalog.screenshot({ path: path.join(shots, 'catalogue-failed.png') });

        // A panic after the first frame.
        const crash = await context.newPage();
        const url = new URL(base.href);
        url.searchParams.set('crash_test', '1');
        await crash.goto(url.href);
        const stopped = await message(crash);
        assert.match(stopped, /BikeCraft stopped on an error .*crash test.*Reload the page/s);
        assert.equal(await crash.getAttribute('#loading', 'role'), 'alert');
        if (shots) await crash.screenshot({ path: path.join(shots, 'panic-message.png') });
        console.log('A failed start, a missing catalogue and a panic all show the page message.');
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
