// The bike wizard (#188), size guide (#196) and rider-first entry with a
// .bcrider profile (Q128) in the Online build, at 1280x720 and at phone width.
// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
// node app/tests/wizard-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const url = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
url.searchParams.set('lang', 'en');
const shots = process.argv[3];

async function ready(page) {
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
    await page.waitForTimeout(400);
}

async function shot(page, name) {
    if (shots) await page.screenshot({ path: path.join(shots, name + '.png') });
}

async function click(page, x, y) {
    await page.mouse.click(x, y, { delay: 75 });
    await page.waitForTimeout(300);
}

async function type(page, x, y, text) {
    await click(page, x, y);
    await page.keyboard.type(text, { delay: 30 });
    await page.waitForTimeout(200);
}

// The phone window is 760 pt tall from y 42: the Height field and Create.
const PHONE_HEIGHT_Y = 194;
const PHONE_CREATE = [310, 778];
const RIDER = {
    format: 'bikecraft-rider',
    version: 1,
    rider: {
        avatar_basis: 'example',
        body_measurements: { height_mm: 1820, inseam_mm: 870, protocol: 'bikecraft-body-v1', provenance: 'self_measured' },
    },
};

async function download(page, x, y) {
    const [file] = await Promise.all([page.waitForEvent('download', { timeout: 8_000 }), click(page, x, y)]);
    return JSON.parse(await fs.readFile(await file.path(), 'utf8'));
}

async function desktop(browser) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, acceptDownloads: true });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto(url.href);
    await ready(page);
    await shot(page, 'desktop-1-start');
    await click(page, 643, 192); // "Start from the rider"
    await shot(page, 'desktop-2-wizard-open');
    // Typed measurements: the guide suggests a size.
    await type(page, 436, 191, '1750');
    await type(page, 436, 241, '840');
    await shot(page, 'desktop-3-measurements');
    // Rider-first: load a saved profile instead.
    const [chooser] = await Promise.all([page.waitForEvent('filechooser', { timeout: 8_000 }), click(page, 342, 160)]);
    await chooser.setFiles({ name: 'me.bcrider', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(RIDER)) });
    await page.waitForTimeout(500);
    await shot(page, 'desktop-4-profile-loaded');
    await click(page, 951, 656); // Create project
    await shot(page, 'desktop-5-created');
    const project = await download(page, 150, 17);
    assert.equal(project.rider.body_measurements.height_mm, 1820);
    assert.equal(project.rider.body_measurements.inseam_mm, 870);
    assert.match(project.frame.geometry.source_id, /^metal_aluminium_gravel_l$/);
    assert.deepEqual(errors, []);
    await context.close();
}

async function phone(browser) {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto(url.href);
    await ready(page);
    await shot(page, 'phone-1-start');
    await click(page, 221, 290); // "Start from the rider"
    await shot(page, 'phone-2-wizard-open');
    await type(page, 189, PHONE_HEIGHT_Y, '1650');
    await shot(page, 'phone-3-height');
    await click(page, ...PHONE_CREATE);
    await shot(page, 'phone-4-created');
    assert.deepEqual(errors, []);
    await context.close();
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch();
    try {
        await desktop(browser);
        await phone(browser);
        console.log('Wizard opened, loaded a rider profile and created the proposed project; phone layout opened.');
    } finally {
        await browser.close();
    }
})().catch(e => {
    console.error(e);
    process.exit(1);
});
