// Prove the released Studio, including the first PDF from a cold worker.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');
const { phase, closeWithLimit, CLOSE_MS } = require('./phase_deadline.cjs');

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

// One deadline per phase, raced by phase() from phase_deadline.cjs. The old
// script gave these same steps fixed sleeps (350 ms after Enter, 250 ms after
// each click, 75 ms of click delay) and the save download a 10 s timeout —
// about 11 s in total. The phases below share that envelope instead of growing
// it: panel 2.5 s, edit (focus, settled value, Done and its outcome) 6.5 s,
// save 2 s. Done sits inside the edit budget. Measured on a loaded Mac
// (load ~75): panel ~1 s, edit ~4-5 s (typing dominates: each key is a round
// trip), save ~0.5-0.8 s. Inside a phase there are plain awaits with mark()
// before each command; the phase timer is the only budget.
const PANEL_MS = 2500;
const EDIT_MS = 6500;
const SAVE_MS = 2000;

// Wait for the settled primary panel: the region, the diagram's letter chips
// (they appear when the deferred diagram arrives and shifts the fields down
// about 150 pt) and the Reach box with its node id — all inside the panel phase.
async function settlePrimaryPanel(page) {
    return phase(page, 'panel', PANEL_MS, async mark => {
        const chip = `A — ${REACH_NAME}`;
        mark(`the "${PANEL_NAME}" panel region`);
        await page.getByRole('region', {name: PANEL_NAME, exact: true}).waitFor();
        mark(`the "${chip}" chip (the panel diagram)`);
        await page.getByRole('button', {name: chip, exact: true}).waitFor();
        const reach = page.getByRole('textbox', {name: REACH_NAME, exact: true});
        mark(`the ${REACH_NAME} textbox`);
        await reach.waitFor();
        mark(`the ${REACH_NAME} box`);
        const box = await reach.boundingBox();
        if (!box) throw new Error(`the ${REACH_NAME} control has no box to click`);
        mark(`the ${REACH_NAME} node id`);
        return { reachId: await reach.getAttribute('id'), box };
    });
}

// Type `value` into the named Reach control and press Done, inside the edit
// phase. Waits for the control to have focus and for the typed value to settle
// (held across two polls, not one frame), records both values, and judges Done
// by fresh evidence only: success is a fresh applied signal plus the panel
// closed; a refusal counts only when new and belonging to this panel; anything
// else is ambiguous and reported with both values and the last status. The
// status and any refusal already read are cached for the deadline error.
async function editReach(page, value, panel) {
    return phase(page, 'edit', EDIT_MS, async (mark, cache) => {
        const text = String(value);
        const { reachId, box } = panel;
        const readValue = () => page.evaluate(id => document.getElementById(id).value, reachId);
        mark(`clicking the ${REACH_NAME} control`);
        await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { delay: 75 });
        // Focus: the canvas names the focused control. Values are read through
        // the captured node id: while editing, the bridge moves the accessible
        // name to the browser's text agent.
        mark(`focus on the ${REACH_NAME} control`);
        await page.waitForFunction(id => document.querySelector('canvas').getAttribute('aria-activedescendant') === id,
            reachId, { polling: 50 });
        mark(`reading the focused ${REACH_NAME} value`);
        const focused = await readValue();
        mark('selecting the text from the start (Home)');
        await page.keyboard.press('Home');
        mark('selecting to the end (Shift+End)');
        await page.keyboard.press('Shift+End');
        mark(`typing ${text}`);
        await page.keyboard.type(text);
        mark(`the typed value settling on ${text}`);
        await page.waitForFunction(({ id, text }) => document.getElementById(id).value === text,
            { id: reachId, text }, { polling: 50 });
        mark(`the typed value holding on ${text}`);
        await page.waitForTimeout(150);
        mark(`reading the held ${REACH_NAME} value`);
        const typed = await readValue();
        if (typed !== text) {
            throw new Error(`the ${REACH_NAME} control did not stay on ${text} (holds ${typed})`);
        }
        // Signals before Done, so only fresh evidence counts afterwards.
        mark('snapshotting the signals before Done');
        const before = await page.evaluate(name => {
            const panel = document.querySelector(`#studio-tree [role=region][aria-label="${name}"]`);
            return {
                status: (document.querySelector('[role=status]') || {}).textContent || '',
                alert: (document.querySelector('[role=alert]') || {}).textContent || '',
                invalid: panel ? [...panel.querySelectorAll('[aria-invalid=true]')].map(el => el.id) : [],
            };
        }, PANEL_NAME);
        cache(`status: ${before.status}${before.alert ? `; alert: ${before.alert}` : ''}`);
        mark(`the ${DONE_NAME} button box`);
        const doneBox = await page.getByRole('button', { name: DONE_NAME, exact: true }).boundingBox();
        if (!doneBox) throw new Error(`the ${DONE_NAME} button has no box to click`);
        mark(`clicking ${DONE_NAME}`);
        await page.mouse.click(doneBox.x + doneBox.width / 2, doneBox.y + doneBox.height / 2, { delay: 75 });
        mark('the Done outcome (fresh applied signal plus panel closure)');
        const handle = await page.waitForFunction(({ name, applied, before }) => {
            const panel = document.querySelector(`#studio-tree [role=region][aria-label="${name}"]`);
            // While a modal owns the input the bridge removes the normal tree,
            // so a missing panel alone never proves closure.
            const dialog = !!document.querySelector('#studio-tree [role=dialog]');
            const status = (document.querySelector('[role=status]') || {}).textContent || '';
            const alert = (document.querySelector('[role=alert]') || {}).textContent || '';
            const freshApplied = status === applied && status !== before.status;
            if (freshApplied) {
                if (!panel && !dialog) return { state: 'applied', status };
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
                    return { state: 'refused', reason, status };
                }
                return false;
            }
            if (!panel && !dialog) {
                return { state: 'ambiguous', why: 'the panel closed without a fresh applied signal', status };
            }
            return false;
        }, { name: PANEL_NAME, applied: APPLIED, before }, { polling: 100 });
        mark('reading the Done outcome');
        const outcome = await handle.jsonValue();
        if (outcome.state === 'refused') cache(`refusal: ${outcome.reason}`);
        return { focused, typed, outcome };
    });
}

async function download(page, x, y, timeout = 10000) {
    const [file] = await Promise.all([page.waitForEvent('download', { timeout }), click(page, x, y)]);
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
    // and parsing it, all under the one phase deadline. File and JSON errors
    // keep their own identity; only the deadline produces the phase error.
    const savePhase = await phase(page, 'save', SAVE_MS, async mark => {
        mark('the save download starting');
        const [file] = await Promise.all([page.waitForEvent('download'), click(page, 156, 17)]);
        mark('the saved file on disk');
        const savePath = await file.path();
        mark('reading the saved file');
        const savedText = await fs.readFile(savePath, 'utf8');
        mark('parsing the saved project');
        return JSON.parse(savedText);
    });
    const saved = savePhase.value;
    console.log(`Reach: save ${savePhase.ms} ms; saved reach ${saved.geometry.reach}`);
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
    return { saved, pdf };
}

async function recovery(context) {
    const page = await context.newPage();
    const wasm = /\/bikecraft_bg\.wasm$/;
    await page.route(wasm, route => route.abort());
    await page.goto(entry.href);
    const alert = page.locator('#loading.failed[role=alert]');
    await alert.waitFor({ timeout: 90000 });
    assert.match(await alert.textContent(), /BikeCraft could not start/);
    await shot(page, '07-startup-failed');
    await page.unroute(wasm);
    await page.reload();
    await ready(page);
    await shot(page, '08-recovered');
    console.log('Studio: failed startup displayed an error and reload recovered');
}

async function main() {
    if (shots) await fs.mkdir(shots, { recursive: true });
    const browser = await chromium.launch();
    let failure = null;
    try {
        const context = await browser.newContext({ viewport, acceptDownloads: true });
        await exercise(await context.newPage());
        await recovery(context);
    } catch (error) {
        // The earlier error is printed first and stays the main one.
        failure = error;
        console.error(error);
    }
    // Bounded close that tells closed, rejected and expired apart and prints
    // the close failure. process.exit then ends the script — including a read
    // whose promise never settles — and Playwright kills the launched browser's
    // process group in its own process 'exit' handler (see phase_deadline.cjs),
    // so no browser is left behind. A read blocked inside the system (a libuv
    // threadpool thread stuck in open(), e.g. on a writerless FIFO) is not
    // ended by process.exit: Node's exit path joins the threadpool threads and
    // waits forever; the release wrapper's own limit ends that case.
    const close = await closeWithLimit(() => browser.close());
    if (close.status === 'rejected') {
        console.error(`browser close rejected: ${close.error && close.error.message}`);
        if (!failure) failure = close.error instanceof Error ? close.error : new Error(String(close.error));
    } else if (close.status === 'expired') {
        console.error(`browser close did not finish within ${CLOSE_MS} ms`);
        if (!failure) failure = new Error(`browser close did not finish within ${CLOSE_MS} ms`);
    }
    process.exit(failure ? 1 : 0);
}

if (require.main === module) {
    main().catch(error => {
        console.error(error);
        process.exit(1);
    });
}

module.exports = { entry, exercise, ready, click, shot, download, viewport };
