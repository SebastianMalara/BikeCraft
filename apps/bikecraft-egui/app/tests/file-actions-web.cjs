// Serve build-web.sh's web-dist, then run with NODE_PATH pointing to Playwright:
// node app/tests/file-actions-web.cjs http://127.0.0.1:8797/ [screenshot-dir]
// BIKECRAFT_BROWSER=webkit runs the cases that do not need Chromium CDP.
// BIKECRAFT_CASES limits the run to scenario names matching a regular expression.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium, webkit } = require('playwright');

const base = new URL(process.argv[2] || 'http://127.0.0.1:8797/');
const shots = process.argv[3];
const engine = process.env.BIKECRAFT_BROWSER === 'webkit' ? webkit : chromium;
const only = new RegExp(process.env.BIKECRAFT_CASES || '.');
const repo = path.resolve(__dirname, '../../../..');
const projectFile = path.join(repo, 'examples/albarda-m.json');
const projectName = 'Albarda 3 M - reference';
const tree = '#studio-tree';

const button = (page, name) => page.locator(tree).getByRole('button', { name, exact: true });

async function clickAt(page, control, touch = false) {
    // AccessKit mirrors the canvas controls. Use the bounds to click the canvas
    // itself so Chromium gives the app genuine user activation.
    await control.waitFor();
    const box = await control.boundingBox();
    assert.ok(box, 'Canvas control has no bounds');
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    if (touch) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y, { delay: 75 });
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

async function scenario(browser, name, theme, check, panel, { touch = false, throttled = false, clipboard = false, screen = panel ? 'work' : 'home' } = {}) {
    if (!only.test(name)) return;
    const context = await browser.newContext({
        viewport: touch ? { width: 390, height: 844 } : { width: 1650, height: 962 },
        hasTouch: touch,
        acceptDownloads: true,
    });
    try {
        if (clipboard) {
            await context.grantPermissions(engine === chromium ? ['clipboard-read', 'clipboard-write'] : ['clipboard-read']);
        }
        const page = await context.newPage();
        // Keep chooser interception armed before the app starts. A listener
        // installed at the same time as Enter can miss an immediate picker.
        page.on('filechooser', () => {});
        const cdp = throttled && engine === chromium ? await context.newCDPSession(page) : null;
        page.setDefaultTimeout(15_000);
        const errors = [];
        page.on('pageerror', error => errors.push(error.message));
        await installFrameControls(page);
        const url = new URL(base);
        url.search = new URLSearchParams({ lang: 'it', theme, screen });
        if (panel) url.searchParams.set('panel', panel);
        await page.goto(url.href);
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 90_000 });
        if (screen === 'home') await button(page, 'Apri').waitFor();
        if (cdp) await cdp.send('Emulation.setCPUThrottlingRate', { rate: 6 });
        await shot(page, name + '-before');
        await check(page, cdp);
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
    const activate = typeof label === 'function' ? label : () => clickAt(page, button(page, label));
    const download = await browserEvent(page, 'download', activate, holdFrames);
    assert.match(download.suggestedFilename(), /\.json$/);
    const saved = JSON.parse(await fs.readFile(await download.path(), 'utf8'));
    assert.equal(saved.geometry.name, projectName);
    assert.equal(saved.geometry.reach, 382);
}

(async () => {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await engine.launch({
        headless: true,
        args: engine === chromium ? ['--disable-features=MacAppCodeSignClone'] : [],
    });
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
        await scenario(browser, 'command-search-pointer', 'dark', async page => {
            await clickAt(page, page.locator(tree).getByRole('textbox', { name: 'Cerca comandi (S)', exact: true }));
            await page.keyboard.type('Apri', { delay: 50 });
            const result = button(page, 'Apri…').nth(1);
            await loadProject(page, () => clickAt(page, result), true);
        });
        for (const touch of [false, true]) {
            const layout = touch ? 'phone' : 'desktop';
            const options = { touch, throttled: true };
            for (const modifier of ['Meta', 'Control']) {
                await scenario(browser, `${layout}-${modifier}-open-save`, 'light', async page => {
                    await page.locator('#bikecraft_canvas').focus();
                    await loadProject(page, () => page.keyboard.press(`${modifier}+o`), true);
                    await saveProject(page, () => page.keyboard.press(`${modifier}+s`), true);
                    await saveProject(page, () => page.keyboard.press(`${modifier}+Shift+s`), true);
                }, null, options);
            }
            await scenario(browser, `${layout}-search-enter`, 'dark', async page => {
                const name = 'Cerca comandi (S)';
                if (touch) await clickAt(page, button(page, name), true);
                else await clickAt(page, page.locator(tree).getByRole('textbox', { name, exact: true }));
                await page.waitForFunction(name => document.activeElement?.getAttribute('aria-label') === name, name);
                await page.keyboard.type('Apri', { delay: 50 });
                await button(page, 'Apri…').nth(1).waitFor();
                await shot(page, `${layout}-search-result`);
                await loadProject(page, () => page.keyboard.press('Enter'), true);
            }, null, options);
        }
        await scenario(browser, 'keyboard-import', 'light', async page => {
            await page.locator('#bikecraft_canvas').focus();
            const chooser = await browserEvent(page, 'filechooser', () => page.keyboard.press('Meta+i'), true);
            assert.equal(await chooser.element().getAttribute('accept'), '.json,.txt');
        }, null, { throttled: true });
        await scenario(browser, 'phone-share-clipboard', 'light', async page => {
            await loadProject(page, () => clickAt(page, button(page, 'Apri'), true), true);
            await clickAt(page, page.locator(tree).getByRole('tab', { name: 'Inizio', exact: true }), true);
            await clickAt(page, button(page, 'Condivisione cifrata'), true);
            const download = await browserEvent(page, 'download', () => clickAt(page, button(page, 'Scarica copia cifrata'), true), true);
            assert.match(download.suggestedFilename(), /\.bikecraft-share$/);

            const keyField = page.locator(tree).getByRole('textbox', { name: 'Chiave da inviare separatamente', exact: true });
            const key = await keyField.inputValue();
            assert.ok(/^[\w-]{43}$/.test(key), 'Expected a 43-character share key');
            const copy = button(page, 'Copia la chiave');
            const copied = page.locator(tree).getByText(/^Chiave copiata negli appunti/);
            if (engine === chromium) await page.evaluate(() => navigator.clipboard.writeText(''));
            await clickAt(page, copy, true);
            await copied.waitFor();
            const matches = await page.evaluate(async key => (await navigator.clipboard.readText()) === key, key);
            assert.ok(matches, 'Browser clipboard differs from the displayed key');
            if (shots) await page.screenshot({path: path.join(shots, 'phone-clipboard-copied.png'), mask: [keyField]});
            if (engine === chromium) await page.evaluate(() => navigator.clipboard.writeText(''));

            // Suspend the next write, then simulate clipboard denial. The UI
            // must wait for the outcome and leave the same key available to select.
            await page.evaluate(() => {
                navigator.clipboard.writeText = () => new Promise((resolve, reject) => {
                    window.denyKeyCopy = () => reject(new DOMException('Denied', 'NotAllowedError'));
                });
            });
            await page.evaluate(() => window.holdFileActionFrames());
            try {
                await clickAt(page, copy, true);
                await page.waitForFunction(() => typeof window.denyKeyCopy === 'function', null, { polling: 50 });
                assert.equal(await copied.count(), 0);
                await page.evaluate(() => window.denyKeyCopy());
            } finally {
                await page.evaluate(() => window.resumeFileActionFrames());
            }
            await page.locator(tree).getByText(/^Impossibile copiare la chiave/).waitFor();
            assert.ok(await keyField.inputValue() === key, 'Manual copy fallback lost the key');
            if (shots) await page.screenshot({path: path.join(shots, 'phone-clipboard-fallback.png'), mask: [keyField]});
            await page.keyboard.press('Escape');
            await keyField.waitFor({ state: 'hidden' });
        }, null, { touch: true, throttled: true, clipboard: true });
        if (engine === chromium) {
            for (const [name, label] of [['reach', /^Reach [\d.,]+ mm$/], ['bb-drop', /^Drop movimento [\d.,]+ mm$/]]) {
                await scenario(browser, `phone-touch-${name}`, 'dark', async (page, cdp) => {
                    const handle = page.locator(tree).getByRole('slider', { name: label });
                    const before = Number(await handle.getAttribute('aria-valuenow'));
                    assert.ok(before > 0);
                    const { x, y, width, height } = await handle.boundingBox();
                    const point = { x: Math.round(x + width / 2), y: Math.round(y + height / 2) };
                    await shot(page, `phone-touch-${name}-handle`);
                    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] });
                    await new Promise(resolve => setTimeout(resolve, name === 'reach' ? 450 : 900));
                    for (let distance = 5; distance <= 50; distance += 5) {
                        await cdp.send('Input.dispatchTouchEvent', {
                            type: 'touchMove',
                            touchPoints: [{ ...point, x: point.x + distance }],
                        });
                        await new Promise(resolve => setTimeout(resolve, 45));
                    }
                    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
                    const after = Number(await handle.getAttribute('aria-valuenow'));
                    assert.ok(after > before, 'Slow touch drag did not increase the dimension');
                    console.log(`  ${name}: ${before} → ${after} mm`);
                }, null, { touch: true, throttled: true, screen: 'work' });
            }
        }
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
