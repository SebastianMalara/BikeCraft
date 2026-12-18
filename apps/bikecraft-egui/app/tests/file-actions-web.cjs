// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
// node app/tests/file-actions-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const base = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
const shots = process.argv[3];
const repo = path.resolve(__dirname, '../../../..');
const projectFile = path.join(repo, 'examples/albarda-m.json');
const projectName = 'Albarda 3 M - reference';
const tree = '#studio-tree';

const button = (page, name) => page.locator(tree).getByRole('button', { name, exact: true });

async function clickAt(page, control) {
    // AccessKit mirrors the canvas controls. Use the bounds to click the canvas
    // itself so Chromium gives the app genuine user activation.
    await control.waitFor();
    const box = await control.boundingBox();
    assert.ok(box, 'Canvas control has no bounds');
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { delay: 75 });
}

async function shot(page, name) {
    if (shots) await page.screenshot({ path: path.join(shots, name + '.png') });
}

async function installFrameControls(page) {
    // Withhold the following animation frame. A pointer release goes through
    // eframe immediately. Deferring the action to the frame queue can let
    // transient user activation expire before the browser sees the request.
    await page.addInitScript(() => {
        const raf = window.requestAnimationFrame.bind(window);
        let held = null;
        window.holdFileActionFrames = () => { held = []; };
        window.resumeFileActionFrames = () => {
            const callbacks = held;
            held = null;
            callbacks.forEach(callback => raf(callback));
        };
        window.requestAnimationFrame = callback => raf(time => {
            if (held) held.push(callback);
            else callback(time);
        });
    });
}

async function browserEvent(page, event, activate, holdFrames = false) {
    if (holdFrames) {
        await page.evaluate(async () => {
            // Let any newly opened menu finish its layout before withholding frames.
            await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            window.holdFileActionFrames();
        });
    }
    try {
        const [result] = await Promise.all([
            page.waitForEvent(event, { timeout: 8000 }),
            activate(),
        ]);
        return result;
    } finally {
        if (holdFrames) await page.evaluate(() => window.resumeFileActionFrames());
    }
}

async function scenario(browser, name, theme, check, panel) {
    const context = await browser.newContext({
        viewport: { width: 1650, height: 962 },
        acceptDownloads: true,
    });
    try {
        const page = await context.newPage();
        page.setDefaultTimeout(15_000);
        const errors = [];
        page.on('pageerror', error => errors.push(error.message));
        await installFrameControls(page);
        const url = new URL(base);
        url.search = new URLSearchParams({ lang: 'it', theme, screen: panel ? 'work' : 'home' });
        if (panel) url.searchParams.set('panel', panel);
        await page.goto(url.href);
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
        if (!panel) await button(page, 'Apri').waitFor();
        await shot(page, name + '-before');
        await check(page);
        await shot(page, name + '-after');
        assert.deepEqual(errors, []);
        console.log('PASS ' + name);
    } finally {
        await context.close();
    }
}

async function loadProject(page, activate, holdFrames) {
    const chooser = await browserEvent(page, 'filechooser', activate, holdFrames);
    assert.equal(await chooser.element().getAttribute('accept'), '.json');
    await chooser.setFiles(projectFile);
    await page.locator(tree).getByRole('tab', { name: projectName, exact: true }).waitFor();
    await page.waitForFunction(() => document.querySelector('[role=status][aria-live=polite]').textContent === 'Aperto: albarda-m.json');
}

async function saveProject(page, label, holdFrames) {
    const download = await browserEvent(page, 'download', () => clickAt(page, button(page, label)), holdFrames);
    assert.match(download.suggestedFilename(), /\.json$/);
    const saved = JSON.parse(await fs.readFile(await download.path(), 'utf8'));
    assert.equal(saved.geometry.name, projectName);
    assert.equal(saved.geometry.reach, 382);
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch({ headless: true, args: ['--disable-features=MacAppCodeSignClone'] });
    try {
        await scenario(browser, 'home-card', 'light', async page => {
            await loadProject(page, () => clickAt(page, button(page, 'Apri')), true);
            await shot(page, 'home-card-loaded');
            await clickAt(page, page.locator(tree).getByRole('tab', { name: 'Inizio', exact: true }));
            await saveProject(page, 'Salva', true);
            await saveProject(page, 'Salva con nome…', true);
        });
        await scenario(browser, 'file-menu', 'light', async page => {
            await loadProject(page, () => clickAt(page, button(page, 'Apri…')), true);
        });
        await scenario(browser, 'toolbar', 'dark', async page => {
            await loadProject(page, () => clickAt(page, button(page, /^Apri… \(/)), true);
            await saveProject(page, /^Salva \(/, true);
        });
        for (const [name, shortcut] of [['command-o', 'Meta+o'], ['control-o', 'Control+o']]) {
            await scenario(browser, name, 'light', async page => {
                await page.mouse.click(400, 295, { delay: 75 });
                await page.locator('#bikecraft_canvas').focus();
                await loadProject(page, () => page.keyboard.press(shortcut, { delay: 75 }));
            });
        }
        await scenario(browser, 'command-search', 'dark', async page => {
            await clickAt(page, page.locator(tree).getByRole('textbox', { name: 'Cerca comandi (S)', exact: true }));
            await page.keyboard.type('Apri', { delay: 50 });
            const result = button(page, 'Apri…').nth(1);
            await result.waitFor();
            assert.ok((await result.boundingBox()).x > 1000, 'Apri search result should be below the search field');
            await shot(page, 'command-search-results');
            await loadProject(page, () => clickAt(page, result), true);
        });
        await scenario(browser, 'invalid-project', 'light', async page => {
            const chooser = await browserEvent(page, 'filechooser', () => clickAt(page, button(page, 'Apri')), true);
            await chooser.setFiles({
                name: 'non-valido.json',
                mimeType: 'application/json',
                buffer: Buffer.from('{ invalid JSON'),
            });
            await page.waitForFunction(() => document.querySelector('[role=alert][aria-live=assertive]').textContent
                === 'non-valido.json: Il file non è un JSON valido.');
            assert.equal(await page.locator(tree).getByRole('tab', { name: projectName, exact: true }).count(), 0);
            await shot(page, 'invalid-project-message');
            await loadProject(page, () => clickAt(page, button(page, 'Apri')), true);
        });
        for (const [name, label, file, accept] of [
            ['geometry-json', 'Importa geometria: file esportato…', 'tests/fixtures/bikegeocalc/road.json', '.json,.txt'],
            ['geometry-bcad', 'File .bcad…', 'tests/fixtures/core_contract/v1/bcad_geometry.bcad', '.bcad,.xml'],
            ['geometry-csv', 'Tabella CSV…', 'examples/geometry-table-multi.csv', '.csv,.tsv,.txt'],
        ]) {
            await scenario(browser, name, 'light', async page => {
                await clickAt(page, button(page, 'Importa'));
                const item = button(page, label);
                await item.waitFor();
                await shot(page, name + '-menu');
                const chooser = await browserEvent(page, 'filechooser', () => clickAt(page, item), true);
                assert.equal(await chooser.element().getAttribute('accept'), accept);
                await chooser.setFiles(path.join(repo, file));
                const review = page.locator(tree).getByRole('dialog');
                const apply = review.getByRole('button', { name: /^(Usa progetto importato|Apri \d+ progetti)$/ });
                await apply.waitFor();
                assert.ok(await apply.isEnabled());
            });
        }
        for (const [name, file] of [
            ['comparison-photo-jpg', 'app/tests/data/photo-16x8.jpg'],
            ['comparison-photo-png', 'packaging/icon/apple-touch-icon.png'],
        ]) {
            await scenario(browser, name, 'light', async page => {
                const pick = button(page, 'Foto locale (JPG o PNG)');
                await pick.waitFor();
                await shot(page, name + '-chooser');
                const chooser = await browserEvent(page, 'filechooser', () => clickAt(page, pick), true);
                assert.equal(await chooser.element().getAttribute('accept'), '.jpg,.jpeg,.png');
                await chooser.setFiles(path.resolve(__dirname, '../..', file));
                await button(page, 'Rimuovi foto').waitFor();
            }, 'vs_photo');
        }
    } finally {
        await browser.close();
    }
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
