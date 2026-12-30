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

// The words the smoke waits for come from the app's own tables (the run forces
// lang=en), so a rewording fails loudly instead of passing silently.
function shellWord(key, fallback) {
    try {
        const shell = require(path.join(__dirname, '..', 'apps/bikecraft-egui/app/assets/i18n/shell.json'));
        return (shell[key] && shell[key].en) || fallback;
    } catch {
        return fallback;
    }
}
const PANEL_NAME = shellWord('cmd.primary', 'Primary dimensions');
const REACH_NAME = shellWord('field.reach', 'Reach');
const DONE_NAME = shellWord('done', 'Done');
const APPLIED = shellWord('primary_applied', 'Primary dimensions applied.');

// One deadline per phase. The old script gave these same steps fixed sleeps
// (350 ms after Enter, 250 ms after each click, 75 ms of click delay) and the
// save download a 10 s timeout — about 11 s in total. The phases below share
// that envelope instead of growing it: panel 2.5 s, edit (focus, settled
// value, Done and its outcome) 6.5 s, save 2 s. Done sits inside the edit
// budget. Measured on a loaded Mac (load ~75): panel ~1 s, edit ~4-5 s
// (typing dominates: each key is a round trip), save ~0.5-0.8 s.
const PANEL_MS = 2500;
const EDIT_MS = 6500;
const SAVE_MS = 2000;

// One deadline helper for the three phases. Every step of a phase runs inside
// its budget — waits, clicks, typing, the locator box and node id, the download
// start, the file on disk, reading it. A phase that ends late fails even when
// its work succeeded, naming the phase, its time and the last step reached;
// the remaining budget is never floored, so an expired phase cannot limp on.
// Playwright timeouts become the phase's timeout error; file, JSON and app
// errors keep their own identity and propagate unchanged.
function phase(name, budgetMs) {
    const t0 = Date.now();
    let last = 'start';
    const left = () => budgetMs - (Date.now() - t0);
    const elapsed = () => Date.now() - t0;
    const timeout = where => new Error(
        `the ${name} phase exceeded its ${budgetMs} ms budget ${where} (${elapsed()} ms elapsed, last step "${last}")`);
    const step = async (label, fn) => {
        last = label;
        const remaining = left();
        if (remaining <= 0) throw timeout(`before step "${label}" could start`);
        let value;
        try {
            value = await fn(remaining);
        } catch (error) {
            if (error && error.name === 'TimeoutError') throw timeout(`at step "${label}"`);
            throw error;
        }
        if (left() <= 0) throw timeout(`after step "${label}" finished`);
        return value;
    };
    // Bound an operation that takes no timeout of its own (the file on disk,
    // reading it) by the remaining budget.
    const within = promise => new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(timeout(`at step "${last}"`)), Math.max(0, left()));
        promise.then(
            value => {
                clearTimeout(timer);
                if (left() <= 0) reject(timeout(`after step "${last}" finished`));
                else resolve(value);
            },
            error => { clearTimeout(timer); reject(error); },
        );
    });
    const done = value => {
        if (left() <= 0) throw timeout('after its last step');
        return {value, ms: elapsed()};
    };
    return {step, within, done};
}

const lastStatus = page => page.evaluate(() => (document.querySelector('[role=status]') || {}).textContent || '');

// Wait for the settled primary panel: the region, the diagram's letter chips
// (they appear when the deferred diagram arrives and shifts the fields down
// about 150 pt) and the Reach box with its node id — all inside the panel
// budget.
async function settlePrimaryPanel(page) {
    const ph = phase('panel', PANEL_MS);
    const chip = `A — ${REACH_NAME}`;
    const value = await (async () => {
        await ph.step(`the "${PANEL_NAME}" panel region`, remaining =>
            page.getByRole('region', {name: PANEL_NAME, exact: true}).waitFor({timeout: remaining}));
        await ph.step(`the "${chip}" chip (the panel diagram)`, remaining =>
            page.getByRole('button', {name: chip, exact: true}).waitFor({timeout: remaining}));
        const reach = page.getByRole('textbox', {name: REACH_NAME, exact: true});
        await ph.step(`the ${REACH_NAME} textbox`, remaining => reach.waitFor({timeout: remaining}));
        return ph.step(`the ${REACH_NAME} box and node id`, async () => {
            const box = await reach.boundingBox();
            if (!box) throw new Error(`the ${REACH_NAME} control has no box to click`);
            return {reachId: await reach.getAttribute('id'), box};
        });
    })();
    return ph.done(value);
}

// Type `value` into the named Reach control and press Done, inside one edit
// budget. Waits for the control to have focus and for the typed value to
// settle (held across two polls, not one frame), records both values, and
// judges Done by fresh evidence only: success is a fresh applied signal plus
// the panel closed; a refusal counts only when new and belonging to this
// panel; anything else is ambiguous and reported with both values and the
// last status.
async function editReach(page, value, panel) {
    const ph = phase('edit', EDIT_MS);
    const text = String(value);
    const {reachId, box} = panel;
    const readValue = () => page.evaluate(id => document.getElementById(id).value, reachId);
    let focused;
    let typed;
    try {
        const result = await (async () => {
            await ph.step(`clicking the ${REACH_NAME} control`, () =>
                page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, {delay: 75}));
            // Focus: the canvas names the focused control. Values are read through
            // the captured node id: while editing, the bridge moves the accessible
            // name to the browser's text agent.
            await ph.step(`focus on the ${REACH_NAME} control`, remaining =>
                page.waitForFunction(id => document.querySelector('canvas').getAttribute('aria-activedescendant') === id,
                    reachId, {timeout: remaining, polling: 50}));
            focused = await ph.step(`reading the focused ${REACH_NAME} value`, () => readValue());
            await ph.step(`selecting and typing ${text}`, async () => {
                await page.keyboard.press('Home');
                await page.keyboard.press('Shift+End');
                await page.keyboard.type(text);
            });
            await ph.step(`the typed value settling on ${text}`, remaining =>
                page.waitForFunction(({id, text}) => document.getElementById(id).value === text,
                    {id: reachId, text}, {timeout: remaining, polling: 50}));
            typed = await ph.step(`the typed value holding on ${text}`, async () => {
                await page.waitForTimeout(150);
                const held = await readValue();
                if (held !== text) throw new Error(`the ${REACH_NAME} control did not stay on ${text} (holds ${held})`);
                return held;
            });
            // Signals before Done, so only fresh evidence counts afterwards.
            const before = await ph.step('snapshotting the signals before Done', () => page.evaluate(name => {
                const panel = document.querySelector(`#studio-tree [role=region][aria-label="${name}"]`);
                return {
                    status: (document.querySelector('[role=status]') || {}).textContent || '',
                    alert: (document.querySelector('[role=alert]') || {}).textContent || '',
                    invalid: panel ? [...panel.querySelectorAll('[aria-invalid=true]')].map(el => el.id) : [],
                };
            }, PANEL_NAME));
            const doneBox = await ph.step(`the ${DONE_NAME} button box`, async () => {
                const box = await page.getByRole('button', {name: DONE_NAME, exact: true}).boundingBox();
                if (!box) throw new Error(`the ${DONE_NAME} button has no box to click`);
                return box;
            });
            await ph.step(`clicking ${DONE_NAME}`, () =>
                page.mouse.click(doneBox.x + doneBox.width / 2, doneBox.y + doneBox.height / 2, {delay: 75}));
            return ph.step('the Done outcome (fresh applied signal plus panel closure)', async remaining => {
                const handle = await page.waitForFunction(({name, applied, before}) => {
                    const panel = document.querySelector(`#studio-tree [role=region][aria-label="${name}"]`);
                    // While a modal owns the input the bridge removes the normal tree,
                    // so a missing panel alone never proves closure.
                    const dialog = !!document.querySelector('#studio-tree [role=dialog]');
                    const status = (document.querySelector('[role=status]') || {}).textContent || '';
                    const alert = (document.querySelector('[role=alert]') || {}).textContent || '';
                    const freshApplied = status === applied && status !== before.status;
                    if (freshApplied) {
                        if (!panel && !dialog) return {state: 'applied', status};
                        return false; // applied signal fresh; the panel must still close
                    }
                    if (panel && !dialog) {
                        const fresh = [...panel.querySelectorAll('[aria-invalid=true]')].map(el => el.id)
                            .filter(id => !before.invalid.includes(id));
                        const newAlert = alert && alert !== before.alert;
                        const alertInPanel = newAlert && panel.textContent.includes(alert);
                        if (fresh.length || alertInPanel) {
                            const marked = fresh.length ? document.getElementById(fresh[0]) : null;
                            const described = marked && marked.getAttribute('aria-describedby');
                            let reason = (described && (document.getElementById(described) || {}).textContent) || '';
                            if (!reason && marked) reason = marked.getAttribute('aria-description') || '';
                            // A fresh panel mark proves the refusal belongs to this panel,
                            // so a new global alert can name it.
                            if (!reason && newAlert) reason = alert;
                            if (!reason) reason = 'the panel marks a field invalid';
                            return {state: 'refused', reason, status};
                        }
                        return false;
                    }
                    if (!panel && !dialog) {
                        return {state: 'ambiguous', why: 'the panel closed without a fresh applied signal', status};
                    }
                    return false;
                }, {name: PANEL_NAME, applied: APPLIED, before}, {timeout: remaining, polling: 100});
                return handle.jsonValue();
            });
        })();
        return ph.done({focused, typed, outcome: result});
    } catch (error) {
        // A phase that ran out of budget still reports the values and the last
        // status, so a stuck Done is diagnosable.
        if (error.message.startsWith('the edit phase exceeded') && focused !== undefined) {
            error.message += ` (focused ${focused}, typed ${typed === undefined ? 'not yet read' : typed}, last status: ${await lastStatus(page)})`;
        }
        throw error;
    }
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
    // The identity of the assets really served, for the run's receipt.
    console.log(`Studio: startup module ${assets.find(asset => asset.endsWith('/bikecraft_bg.wasm')) || 'not requested'}`);
    await shot(page, '01-start');
    await click(page, 1209, 448); // Road starter.
    const original = JSON.parse(await download(page, 156, 17));
    assert.equal(original.geometry.name, 'Road');

    await command(page, 'primary dimensions');
    const panelPhase = await settlePrimaryPanel(page);
    const panel = panelPhase.value;
    await shot(page, '02-dimensions');
    const reachPhase = await editReach(page, 391, panel);
    const reach = reachPhase.value;
    const outcomeText = reach.outcome.state === 'applied'
        ? `applied (${reach.outcome.status}), panel closed`
        : reach.outcome.state === 'refused'
            ? `Apply refused: ${reach.outcome.reason}`
            : `ambiguous: ${reach.outcome.why}`;
    console.log(`Reach: panel ${panelPhase.ms} ms, edit ${reachPhase.ms} ms; focused ${reach.focused}, typed ${reach.typed}, ${outcomeText}`);
    if (reach.outcome.state === 'refused') {
        throw new Error(`Apply of Reach ${reach.typed} was refused (focused value ${reach.focused}): ${reach.outcome.reason} (last status: ${reach.outcome.status})`);
    }
    if (reach.outcome.state !== 'applied') {
        throw new Error(`ambiguous Done outcome: ${reach.outcome.why} (focused ${reach.focused}, typed ${reach.typed}, last status: ${reach.outcome.status})`);
    }
    // The save phase covers the download start, the file on disk, reading it
    // and parsing it, all inside the save budget. File and JSON errors keep
    // their own identity; only the budget produces the phase's timeout error.
    const save = phase('save', SAVE_MS);
    const file = await save.step('the save download starting', async remaining => {
        const [download] = await Promise.all([
            page.waitForEvent('download', {timeout: remaining}),
            click(page, 156, 17),
        ]);
        return download;
    });
    const savePath = await save.step('the saved file on disk', () => save.within(file.path()));
    const savedText = await save.step('reading the saved file', () => save.within(fs.readFile(savePath, 'utf8')));
    const saved = await save.step('parsing the saved project', () => JSON.parse(savedText));
    const {ms: saveMs} = save.done(saved);
    console.log(`Reach: save ${saveMs} ms; saved reach ${saved.geometry.reach}`);
    if (saved.geometry.reach === original.geometry.reach) {
        // A confirmed Apply that leaves the saved project unchanged is a fault
        // of the app, reported with the trace rather than retried.
        throw new Error(`app fault: the Reach draft ${reach.typed} (focused ${reach.focused}) was applied and the panel ` +
            `closed (${reach.outcome.status}), but the saved project still has reach ${saved.geometry.reach}`);
    }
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
