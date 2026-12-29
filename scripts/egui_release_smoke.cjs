// Prove the released Studio, including the first PDF from a cold worker.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const entry = new URL(process.argv[2] || process.env.BIKECRAFT_STUDIO_URL);
const build = process.argv[3];
const shots = process.env.BIKECRAFT_UX_ARTIFACTS;
entry.searchParams.set('lang', 'en');
const viewport = { width: 1650, height: 962 };

async function shot(page, name) {
    if (shots) await page.screenshot({path: path.join(shots, name + '.png')});
}

async function ready(page) {
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, {timeout: 90000});
    await page.waitForTimeout(300);
}

async function click(page, x, y) {
    await page.mouse.click(x, y, {delay: 75});
    await page.waitForTimeout(250);
}

async function command(page, query) {
    await page.keyboard.press('Escape');
    await page.keyboard.press('s');
    await page.waitForTimeout(150);
    await page.keyboard.type(query);
    await page.waitForTimeout(200);
    await page.keyboard.press('Enter');
    await page.waitForTimeout(350);
}

async function download(page, x, y, timeout = 10000) {
    const [file] = await Promise.all([page.waitForEvent('download', {timeout}), click(page, x, y)]);
    return fs.readFile(await file.path());
}

async function exercise(page) {
    const errors = [];
    const assets = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('response', response => {
        if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
        assets.push(new URL(response.url()).pathname);
    });
    const response = await page.goto(entry.href);
    assert.equal(response.status(), 200);
    await ready(page);
    if (build) assert.equal(await page.locator('meta[name=bikecraft-build]').getAttribute('content'), build);
    assert.ok(!assets.some(asset => /export-worker\.js|\/export\//.test(asset)), 'startup requested the export worker');
    await shot(page, '01-start');
    await click(page, 1209, 448); // Road starter.
    const original = JSON.parse(await download(page, 156, 17));
    assert.equal(original.geometry.name, 'Road');

    await command(page, 'primary dimensions');
    await shot(page, '02-dimensions');
    await click(page, 1505, 473); // Reach field.
    await page.keyboard.press('Home');
    await page.keyboard.press('Shift+End');
    await page.keyboard.type('391');
    await click(page, 1594, 898); // Done.
    const saved = JSON.parse(await download(page, 156, 17));
    assert.notEqual(saved.geometry.reach, original.geometry.reach);
    assert.ok(Math.abs(saved.geometry.reach - 391) < 0.05, `saved reach ${saved.geometry.reach}`);
    await shot(page, '03-saved');
    await page.reload();
    await ready(page);
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), click(page, 124, 17)]);
    await chooser.setFiles({
        name: 'edited.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(saved)),
    });
    await page.waitForTimeout(500);
    assert.deepEqual(JSON.parse(await download(page, 156, 17)), saved);
    await shot(page, '04-reopened');

    await command(page, 'pdf');
    await shot(page, '05-pdf-panel');
    const pdf = await download(page, 1501, 562, 90000); // Download PDF.
    assert.equal(pdf.subarray(0, 5).toString(), '%PDF-');
    assert.ok(assets.some(asset => asset.endsWith('/export/bikecraft_export_bg.wasm')), 'export module did not load');
    await shot(page, '06-first-export');
    assert.deepEqual(errors, []);
    console.log(`Studio: edited, saved, reopened and downloaded first PDF (${pdf.length} bytes)`);
    return {saved, pdf};
}

async function recovery(context) {
    const page = await context.newPage();
    const wasm = /\/bikecraft_bg\.wasm$/;
    await page.route(wasm, route => route.abort());
    await page.goto(entry.href);
    const alert = page.locator('#loading.failed[role=alert]');
    await alert.waitFor({timeout: 90000});
    assert.match(await alert.textContent(), /BikeCraft could not start/);
    await shot(page, '07-startup-failed');
    await page.unroute(wasm);
    await page.reload();
    await ready(page);
    await shot(page, '08-recovered');
    console.log('Studio: failed startup displayed an error and reload recovered');
}

async function main() {
    if (shots) await fs.mkdir(shots, {recursive: true});
    const browser = await chromium.launch();
    try {
        const context = await browser.newContext({viewport, acceptDownloads: true});
        await exercise(await context.newPage());
        await recovery(context);
    } finally {
        await browser.close();
    }
}

module.exports = {entry, exercise, ready, click, shot, download, viewport};

if (require.main === module) main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
