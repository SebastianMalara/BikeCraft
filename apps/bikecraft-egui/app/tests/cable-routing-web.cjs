// Cable routing on the shipped WebAssembly against the native core: the same
// project opened, edited, saved, reopened, and an invalid internal transition
// refused. Build the core (`cargo build --release -p bikecraft-core-cli`), serve
// the web build, then with NODE_PATH pointing to Playwright:
//   node app/tests/cable-routing-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { chromium } = require('playwright');

const base = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
const shots = process.argv[3];
const repo = path.resolve(__dirname, '../../../..');
const read = async name => JSON.parse(await fs.readFile(path.join(repo, name), 'utf8'));

function native(document, changes) {
    const cli = process.env.BIKECRAFT_CORE_BINARY || path.join(repo, 'target/release/bikecraft-core-cli');
    const run = spawnSync(cli, ['--catalog', path.join(repo, 'src/bikecraft/data/catalog.json')], {
        input: JSON.stringify({ contract_version: 1, operation: 'assembly.cables', payload: { document, changes } }),
        encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
    });
    assert.equal(run.status, 0, run.stderr || String(run.error));
    return JSON.parse(run.stdout);
}

function same(expected, actual, at = 'document') {
    if (typeof expected === 'number') {
        assert.ok(typeof actual === 'number' && Math.abs(expected - actual) <= 1e-8, `${at}: ${actual} != ${expected}`);
    } else if (expected && typeof expected === 'object') {
        assert.deepEqual(Object.keys(actual).sort(), Object.keys(expected).sort(), at);
        for (const [key, value] of Object.entries(expected)) same(value, actual[key], `${at}.${key}`);
    } else assert.equal(actual, expected, at);
}

// AccessKit mirrors the canvas controls: click the canvas at their bounds.
async function click(page, control) {
    await control.waitFor();
    const box = await control.boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { delay: 75 });
    await page.waitForTimeout(400);
}

// A field below the panel's visible part is scrolled into it.
async function reveal(page, control) {
    await control.waitFor();
    for (let turn = 0; turn < 20; turn++) {
        const box = await control.boundingBox();
        if (box && box.y + box.height < 840) return;
        await page.mouse.move(1480, 700);
        await page.mouse.wheel(0, 200);
        await page.waitForTimeout(300);
    }
    assert.fail('the field did not scroll into view');
}

async function open(browser, file) {
    const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    const url = new URL(base);
    url.search = new URLSearchParams({ lang: 'en', screen: 'work' });
    await page.goto(url.href);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
    await choose(page, file);
    return { page, errors };
}

async function choose(page, file) {
    const button = page.getByRole('button', { name: /^Open… \(/ });
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), click(page, button)]);
    await chooser.setFiles(file);
    await page.waitForTimeout(1500);
}

async function save(page) {
    await page.locator('#bikecraft_canvas').focus();
    const [download] = await Promise.all([page.waitForEvent('download'), page.keyboard.press('Control+s')]);
    return JSON.parse(await fs.readFile(await download.path(), 'utf8'));
}

(async () => {
    const changes = await read('tests/fixtures/cable-routing.json');
    const start = native(await read('tests/fixtures/core_contract/v1/road.json'), changes);
    assert.ok(start.ok, JSON.stringify(start.errors));
    const document = start.result.document;
    const invalid = structuredClone(document);
    invalid.cables.routes[0].internal_spans[0].entry = 'support';
    const refused = native(invalid, {});
    assert.equal(refused.ok, false, 'the native core must refuse a span that starts at a clip');

    const work = await fs.mkdtemp(path.join(os.tmpdir(), 'bikecraft-cables-'));
    const file = async (name, value) => {
        const target = path.join(work, name);
        await fs.writeFile(target, JSON.stringify(value));
        return target;
    };
    const browser = await chromium.launch();
    try {
        const { page, errors } = await open(browser, await file('cables.json', document));
        same(native(document, {}).result.document, await save(page));
        console.log('PASS opened as the native core has it');

        await page.keyboard.press('s');
        await page.keyboard.type('Cable routing', { delay: 40 });
        await page.keyboard.press('Enter');
        const distance = page.getByRole('textbox', { name: 'Distance along tube', exact: true });
        await reveal(page, distance);
        await click(page, distance);
        await page.keyboard.press('ControlOrMeta+a');
        await page.keyboard.type('140');
        await page.keyboard.press('Tab');
        await click(page, page.getByRole('button', { name: 'Apply', exact: true }));
        const guides = structuredClone(document.cables.guides);
        // Applying a port in the panel also writes its fixed values: no stand-off.
        Object.assign(guides.find(guide => guide.id === 'port-a'), { distance_mm: 140, stand_off_mm: 0 });
        const edited = native(document, { guides }).result.document;
        const saved = await save(page);
        assert.equal(saved.cables.guides.find(guide => guide.id === 'port-a').distance_mm, 140);
        same(edited, saved);
        if (shots) await page.screenshot({ path: path.join(shots, 'cables-edited.png') });
        console.log('PASS edit saved as the native core computes it');

        const alertBefore = await page.locator('[role=alert]').textContent();
        await choose(page, await file('invalid.json', invalid));
        const alert = await page.waitForFunction(b => { const t = document.querySelector('[role=alert]')?.textContent || ''; return t !== b ? t : false; }, alertBefore, { polling: 100, timeout: 15000 }).then(h => h.jsonValue());
        assert.match(alert, /invalid\.json: .*transition/, 'the refusal names the file and the transition');
        same(edited, await save(page));
        if (shots) await page.screenshot({ path: path.join(shots, 'cables-refused.png') });
        console.log(`PASS invalid internal transition refused: ${alert}`);
        assert.deepEqual(errors, []);

        const again = await open(browser, await file('edited.json', saved));
        same(edited, await save(again.page));
        assert.deepEqual(again.errors, []);
        console.log('PASS reopened unchanged');
    } finally {
        await browser.close();
        await fs.rm(work, { recursive: true, force: true });
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
