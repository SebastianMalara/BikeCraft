// #199, #200, #201 in the browser: the revision archive survives a reload, an
// encrypted copy opens in a fresh browser context with its key, and a saved
// template starts a project in a fresh context. Also checks compatibility with
// the previous Online Studio: its archive record opens, its WebCrypto share opens
// here and ours opens with its code, and no request ever carries a share key.
// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
// node app/tests/project-store-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');
const oldStudio = require('./old-studio-share.cjs');

const url = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
url.searchParams.set('lang', 'en');
const shots = process.argv[3];
const fixtures = path.join(__dirname, 'fixtures');
const ARCHIVE_KEY = 'bikecraft-static-demo-archive-v1';

// Screen points at 1650 × 962 (filled in from the screenshots of this build).
const P = {
    roadStarter: [806, 410],
    gravelStarter: [1200, 450],
    save: [150, 17],
    start: [314, 18],
    archiveNote: [825, 417],
    archiveSave: [587, 486],
    archiveFirstOpen: [537, 581],
    archiveOldOpen: [537, 526],
    shareExport: [634, 443],
    shareCopyKey: [1029, 459],
    shareChoose: [626, 515],
    shareKeyIn: [825, 565],
    shareImport: [620, 597],
    templateStart: [738, 504],
    templateDownload: [804, 626],
    templateArchive: [615, 626],
};

async function ready(page) {
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
    await page.waitForTimeout(300);
}

async function shot(page, name) {
    if (shots) await page.screenshot({ path: path.join(shots, name + '.png') });
}

async function click(page, [x, y]) {
    await page.mouse.click(x, y, { delay: 75 });
    await page.waitForTimeout(300);
}

// The command search (S), then Enter runs the first hit.
async function command(page, query) {
    await page.mouse.click(1000, 18);
    await page.keyboard.press('Escape');
    await page.keyboard.press('s');
    await page.waitForTimeout(150);
    await page.keyboard.type(query, { delay: 30 });
    await page.waitForTimeout(200);
    await page.keyboard.press('Enter');
    await page.waitForTimeout(400);
}

async function download(page, at) {
    const [downloaded] = await Promise.all([page.waitForEvent('download', { timeout: 8_000 }), click(page, at)]);
    return { name: downloaded.suggestedFilename(), bytes: await fs.readFile(await downloaded.path()) };
}

async function savedProject(page) {
    await page.keyboard.press('Escape');
    await page.waitForTimeout(200);
    return JSON.parse((await download(page, P.save)).bytes.toString('utf8'));
}

async function choose(page, at, file) {
    const [chooser] = await Promise.all([page.waitForEvent('filechooser', { timeout: 8_000 }), click(page, at)]);
    await chooser.setFiles(file);
    await page.waitForTimeout(500);
}

async function fresh(browser, requests) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => requests.push(request.url() + '\n' + (request.postData() || '')));
    await page.goto(url.href);
    await ready(page);
    return { context, page, errors };
}

async function holdArchiveLock(page) {
    await page.evaluate(key => new Promise((resolve, reject) => {
        navigator.locks.request(key, () => new Promise(release => {
            window.releaseArchiveTestLock = release;
            resolve();
        })).catch(reject);
    }), ARCHIVE_KEY);
}

async function archiveAcrossTabs(browser, requests) {
    const { context, page, errors } = await fresh(browser, requests);
    await shot(page, 'archive-tabs-1-start');
    const other = await context.newPage();
    other.on('pageerror', error => errors.push(error.message));
    await other.goto(url.href);
    await ready(other);

    const tabs = [
        { tab: page, starter: P.roadStarter, name: 'Road', note: 'Road fit' },
        { tab: other, starter: P.gravelStarter, name: 'Gravel', note: 'Gravel fit' },
    ];
    for (const { tab, starter, note } of tabs) {
        await click(tab, starter);
        await command(tab, 'archive');
        await click(tab, P.archiveNote);
        await tab.keyboard.type(note);
    }
    await shot(page, 'archive-tabs-2-first-ready');
    await shot(other, 'archive-tabs-3-second-ready');

    // Keep both requests queued until we can release the origin's archive lock.
    await holdArchiveLock(page);
    for (const [index, { tab }] of tabs.entries()) {
        await click(tab, P.archiveSave);
        await page.waitForFunction(async ([key, queued]) => {
            const { pending } = await navigator.locks.query();
            return localStorage.getItem(key) || pending.filter(lock => lock.name === key).length === queued;
        }, [ARCHIVE_KEY, index + 1], { timeout: 8000 });
    }
    await shot(page, 'archive-tabs-4-first-submitted');
    await shot(other, 'archive-tabs-5-second-submitted');
    assert.ok(await page.evaluate(key => localStorage.getItem(key) === null, ARCHIVE_KEY),
        'Archive writes must wait for the origin lock');

    await page.evaluate(() => window.releaseArchiveTestLock());
    await other.waitForFunction(key => JSON.parse(localStorage.getItem(key))?.entries.length === 2, ARCHIVE_KEY);
    const state = await other.evaluate(key => JSON.parse(localStorage.getItem(key)), ARCHIVE_KEY);
    assert.equal(state.next_sequence, 3);
    assert.deepEqual(state.entries.map(row => row.sequence), [1, 2]);
    assert.deepEqual(state.entries.map(row => row.name), tabs.map(({ name }) => name));
    assert.deepEqual(state.entries.map(row => row.note), tabs.map(({ note }) => note));
    assert.notEqual(state.entries[0].revision, state.entries[1].revision);
    await other.waitForTimeout(300);
    await shot(other, 'archive-tabs-6-two-revisions-saved');
    assert.deepEqual(errors, []);
    await context.close();
    console.log('Archive: two tabs queued behind one lock and saved both revisions in order.');
}

async function archiveRoundTrip(browser, requests) {
    const { context, page, errors } = await fresh(browser, requests);
    await click(page, P.roadStarter);
    await command(page, 'archive');
    await shot(page, 'archive-1-window');
    await click(page, P.archiveNote);
    await page.keyboard.type('first fit, reach as drawn');
    await page.keyboard.press('Enter');
    await page.waitForFunction(key => localStorage.getItem(key) !== null, ARCHIVE_KEY);
    await shot(page, 'archive-2-saved');
    const stored = await page.evaluate(key => localStorage.getItem(key), ARCHIVE_KEY);
    const state = JSON.parse(stored);
    assert.equal(state.entries.length, 1);
    assert.deepEqual(Object.keys(state.entries[0]),
        ['sequence', 'revision', 'name', 'name_search', 'kind', 'archived_at', 'document', 'note', 'changes']);
    assert.equal(state.entries[0].note, 'first fit, reach as drawn');
    const road = await savedProject(page);

    await page.reload();
    await ready(page);
    await shot(page, 'archive-3-reloaded-start');
    await command(page, 'archive');
    await shot(page, 'archive-4-listed-after-reload');
    await click(page, P.archiveFirstOpen);
    await shot(page, 'archive-5-restored');
    const restored = await savedProject(page);
    assert.equal(restored.geometry.name, road.geometry.name);
    assert.equal(restored.geometry.reach, road.geometry.reach);
    assert.deepEqual(errors, []);
    await context.close();

    // The previous Online Studio's own record opens in a browser that has it.
    const old = await fs.readFile(path.join(fixtures, 'online-archive-v1.json'), 'utf8');
    const second = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
    await second.addInitScript(([key, value]) => {
        if (!localStorage.getItem(key)) localStorage.setItem(key, value);
    }, [ARCHIVE_KEY, old]);
    const page2 = await second.newPage();
    await page2.goto(url.href);
    await ready(page2);
    await command(page2, 'archive');
    await shot(page2, 'archive-6-previous-online-archive');
    await click(page2, P.archiveOldOpen);
    const custom = await savedProject(page2);
    assert.equal(custom.geometry.name, 'Albarda Custom M');
    assert.equal(custom.geometry.reach, 389);
    await second.close();
    console.log('Archive: saved, listed after a reload and restored; the previous Online archive opens.');
}

async function shareRoundTrip(browser, requests) {
    const { context, page, errors } = await fresh(browser, requests);
    await click(page, P.roadStarter);
    const road = await savedProject(page);
    await command(page, 'encrypted');
    await shot(page, 'share-1-window');
    const file = await download(page, P.shareExport);
    assert.equal(file.name, 'bikecraft.bikecraft-share');
    await shot(page, 'share-2-exported');
    await click(page, P.shareCopyKey);
    await shot(page, 'share-3-key-copied');
    const key = (await page.evaluate(() => navigator.clipboard.readText())).trim();
    assert.match(key, /^[A-Za-z0-9_-]{43}$/);
    assert.ok(!file.bytes.includes(Buffer.from(key)), 'the key is not in the file');
    // The previous Studio's own code opens our copy.
    const byStudio = await oldStudio.open(new Uint8Array(file.bytes), key);
    assert.equal(byStudio.geometry.name, road.geometry.name);
    await context.close();

    // A fresh browser context: the file and the key, nothing else.
    const other = await fresh(browser, requests);
    await command(other.page, 'encrypted');
    await shot(other.page, 'share-4-fresh-window');
    await choose(other.page, P.shareChoose, { name: 'bikecraft.bikecraft-share', mimeType: 'application/octet-stream', buffer: file.bytes });
    await click(other.page, P.shareKeyIn);
    await other.page.keyboard.type(key);
    await shot(other.page, 'share-5-fresh-context-ready');
    await click(other.page, P.shareImport);
    await shot(other.page, 'share-6-opened');
    const opened = await savedProject(other.page);
    assert.equal(opened.geometry.name, road.geometry.name);
    assert.equal(opened.geometry.reach, road.geometry.reach);
    // And a copy made by the previous Studio.
    const studioFile = await fs.readFile(path.join(fixtures, 'share', 'studio-v1.bikecraft-share'));
    const studioKey = (await fs.readFile(path.join(fixtures, 'share', 'studio-v1.key'), 'utf8')).trim();
    await command(other.page, 'encrypted');
    await shot(other.page, 'share-7-window-with-project');
    await choose(other.page, P.shareChoose, { name: 'studio.bikecraft-share', mimeType: 'application/octet-stream', buffer: studioFile });
    await click(other.page, P.shareKeyIn);
    await other.page.keyboard.type(studioKey);
    await click(other.page, P.shareImport);
    await shot(other.page, 'share-8-studio-copy-opened');
    assert.equal((await savedProject(other.page)).geometry.name, 'Albarda Custom M');
    for (const sent of requests) {
        assert.ok(!sent.includes(key) && !sent.includes(studioKey), 'a share key left the page: ' + sent.slice(0, 120));
    }
    assert.deepEqual(errors, []);
    assert.deepEqual(other.errors, []);
    await other.context.close();
    console.log('Share: an encrypted copy opened in a fresh context; Studio copies open both ways; no key in any request.');
}

async function templateRoundTrip(browser, requests) {
    const { context, page, errors } = await fresh(browser, requests);
    await click(page, P.roadStarter);
    const road = await savedProject(page);
    await command(page, 'templates');
    await shot(page, 'template-1-window');
    const file = await download(page, P.templateDownload);
    assert.equal(file.name, 'bikecraft-project.template.json');
    const template = JSON.parse(file.bytes.toString('utf8'));
    assert.equal(template.template_version, 1);
    assert.equal(template.kind, 'project');

    // Saving a template must queue behind the same lock as a normal revision.
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
    await command(page, 'templates');
    await holdArchiveLock(page);
    await click(page, P.templateArchive);
    await page.waitForFunction(async key => {
        const {pending} = await navigator.locks.query();
        return pending.some(lock => lock.name === key);
    }, ARCHIVE_KEY, {timeout: 8000});
    assert.equal(await page.evaluate(key => localStorage.getItem(key), ARCHIVE_KEY), null);
    await page.evaluate(() => window.releaseArchiveTestLock());
    await page.waitForFunction(key => JSON.parse(localStorage.getItem(key))?.entries.length === 1, ARCHIVE_KEY);
    await page.waitForTimeout(300);
    await shot(page, 'template-1-archived');
    await context.close();

    const other = await fresh(browser, requests);
    await command(other.page, 'templates');
    await shot(other.page, 'template-2-fresh-context');
    await choose(other.page, P.templateStart, { name: file.name, mimeType: 'application/json', buffer: file.bytes });
    await shot(other.page, 'template-3-started');
    const started = await savedProject(other.page);
    assert.equal(started.geometry.name, road.geometry.name);
    assert.equal(started.geometry.reach, road.geometry.reach);
    assert.deepEqual(errors, []);
    assert.deepEqual(other.errors, []);
    await other.context.close();
    console.log('Templates: a saved project template started a project in a fresh context.');
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch();
    const requests = [];
    try {
        await archiveAcrossTabs(browser, requests);
        await archiveRoundTrip(browser, requests);
        await shareRoundTrip(browser, requests);
        await templateRoundTrip(browser, requests);
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
