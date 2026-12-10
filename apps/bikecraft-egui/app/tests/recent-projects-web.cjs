// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
// node app/tests/recent-projects-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const url = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
url.searchParams.set('lang', 'en');
const shots = process.argv[3];

async function ready(page) {
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
    await page.waitForTimeout(300);
}

async function shot(page, name) {
    if (shots) await page.screenshot({ path: path.join(shots, name + '.png') });
}

async function click(page, x, y) {
    await page.mouse.click(x, y, { delay: 75 });
    await page.waitForTimeout(250);
}

async function download(page) {
    const [downloaded] = await Promise.all([
        page.waitForEvent('download', { timeout: 8_000 }),
        click(page, 150, 17),
    ]);
    return JSON.parse(await fs.readFile(await downloaded.path(), 'utf8'));
}

async function reopenAfterReload(page, name) {
    await page.reload();
    await ready(page);
    await shot(page, name + '-recent');
    await click(page, 500, 324);
    await shot(page, name + '-reopened');
    return download(page);
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch();
    try {
        const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', error => errors.push(error.message));
        await page.goto(url.href);
        await ready(page);
        await shot(page, 'recent-projects-initial');
        await click(page, 806, 410); // Road starter.
        await shot(page, 'recent-projects-road');
        const road = await download(page);
        assert.equal(road.geometry.name, 'Road');
        await shot(page, 'recent-projects-saved');
        assert.deepEqual(await reopenAfterReload(page, 'saved-road'), road);
        // Another tab clears recent projects (Settings → Privacy) while this tab
        // still holds the old list in memory: its next save must not bring it back.
        const KEY = 'bikecraft.recent-projects.v1';
        await page.evaluate(key => localStorage.removeItem(key), KEY);

        const imported = structuredClone(road);
        imported.geometry.name = 'Reopened from the browser';
        const [chooser] = await Promise.all([
            page.waitForEvent('filechooser', { timeout: 8_000 }),
            click(page, 115, 17),
        ]);
        await chooser.setFiles({
            name: 'browser-copy.json',
            mimeType: 'application/json',
            buffer: Buffer.from(JSON.stringify(imported)),
        });
        await page.waitForTimeout(400);
        await shot(page, 'recent-projects-picked');
        const stored = await page.evaluate(key => JSON.parse(localStorage.getItem(key)).map(s => s.entry.path), KEY);
        assert.equal(stored.length, 1, `cleared snapshots came back: ${stored}`);
        await click(page, 314, 18); // Start while a project is open.
        await shot(page, 'recent-projects-picked-listed');
        const reopened = await reopenAfterReload(page, 'picked-project');
        assert.equal(reopened.geometry.name, imported.geometry.name);
        assert.equal(reopened.geometry.reach, imported.geometry.reach);
        assert.deepEqual(errors, []);
        console.log('Saved and opened project snapshots both reopened after a reload.');
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
