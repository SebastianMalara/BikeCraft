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

// The words the smoke waits for come from the app's own tables (the run forces
// lang=en), so a rewording fails loudly instead of passing silently. shell.json
// holds the shell words, studio.en.json the studio words (starter names, the
// export sheet's buttons); a key missing from both falls back.
function shellWord(key, fallback) {
    try {
        const dir = path.join(__dirname, '..', 'apps/bikecraft-egui/app/assets/i18n');
        for (const file of ['shell.json', 'studio.en.json']) {
            const table = require(path.join(dir, file));
            if (table[key] && table[key].en) return table[key].en;
        }
    } catch {
        // fall through to the fallback
    }
    return fallback;
}
const PANEL_NAME = shellWord('cmd.primary', 'Primary dimensions');
const REACH_NAME = shellWord('field.reach', 'Reach');
const DONE_NAME = shellWord('done', 'Done');
const APPLIED = shellWord('primary_applied', 'Primary dimensions applied.');
const ROAD_NAME = shellWord('preset.road', 'Road');
const SAVE_NAME = shellWord('save', 'Save');
const OPEN_NAME = shellWord('open', 'Open…');
const SEARCH_NAME = shellWord('search', 'Search commands (S)');
const PDF_NAME = shellWord('sheet.downloadPdf', 'Download PDF');
const CREATED = shellWord('created', 'Created');
const OPENED = shellWord('opened', 'Opened');

// Toolbar tips append the shortcut to the label ("Save (⌘S)") and the glyph
// depends on the platform, so a toolbar control is matched by its label
// followed by the parenthesised shortcut — required, not optional: the start
// screen also shows a bare "Open…" rail button that must not match, and a
// longer label that starts the same way ("Save as…") must not match either.
const escapeRegExp = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const tipName = label => new RegExp('^' + escapeRegExp(label) + ' \\(.*\\)$');

// One deadline per phase, raced by phase() from phase_deadline.cjs. Inside a
// phase there are plain awaits with mark() before each command, and the phase
// timer is the only budget: every inner wait carries timeout: 0. The old
// script gave these steps fixed sleeps and per-call timeouts; the phases below
// share that envelope instead of growing it. Worst case, new 515.0 s against
// the old script's 514.1 s plus its unbounded command typing: ready 90 s (old
// 90.3 s: the first frame's 90 s plus a fixed 300 ms), starter and first
// download 10 s (old a fixed click plus the download's 10 s timeout), command
// 12 s each (old fixed waits plus unbounded typing), panel 2.5 s, edit 6.5 s,
// save 2 s (unchanged from the Reach rework), reopen 10 s (old a fixed click,
// the file chooser's 30 s default, a fixed 500 ms and a 10 s download), the
// reopened download 10 s, PDF 90 s, recovery 90 s (old the alert's 90 s plus
// the page load's 30 s default).
const READY_MS = 90000;
const PROJECT_MS = 10000;
const COMMAND_MS = 12000;
const PANEL_MS = 2500;
const EDIT_MS = 6500;
const SAVE_MS = 2000;
const REOPEN_MS = 10000;
const DOWNLOAD_MS = 10000;
const PDF_MS = 90000;
const RECOVERY_MS = 90000;

// The page really rendered: the first frame plus the mirrored tree, inside one
// bounded phase. Options load or reload the page first, inside the same budget
// (the old script let navigation keep its own 30 s default on top of the 90 s
// first-frame wait).
async function ready(page, options = {}) {
    await phase(page, 'ready', READY_MS, async mark => {
        if (options.goto) {
            mark('loading the page');
            const response = await page.goto(entry.href, { timeout: 0 });
            assert.equal(response.status(), 200);
        }
        if (options.reload) {
            mark('reloading the page');
            await page.reload({ timeout: 0 });
        }
        mark('the first frame');
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { polling: 100, timeout: 0 });
        mark('the mirrored tree');
        await page.waitForFunction(() => {
            const tree = document.querySelector('#studio-tree');
            return tree && tree.childElementCount > 0;
        }, null, { polling: 100, timeout: 0 });
    });
}

// Click a control by its accessible name. The mirror tree takes no pointer
// events (web/a11y-bridge.js), so the click goes through the canvas at the
// control's current box centre — the same pattern the Reach and Done steps
// use — and every wait is bounded by the caller's phase. The mark labels name
// the control, so a deadline error says which control did not answer.
async function clickNamed(page, mark, role, name, label, exact = false) {
    mark(`the "${label}" control`);
    const locator = page.getByRole(role, exact ? { name, exact: true } : { name });
    await locator.waitFor({ timeout: 0 });
    mark(`the "${label}" control box`);
    const box = await locator.boundingBox();
    if (!box) throw new Error(`the "${label}" control has no box to click`);
    mark(`clicking the "${label}" control`);
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { delay: 75 });
}

// Download through the named button: the download event is the evidence that
// the step happened, inside the caller's phase. The listener is attached
// before the click (Promise.all observes both, so a deadline during the click
// leaves no unhandled rejection), and the file is read and parsed inside the
// same budget.
async function downloadNamed(page, mark, role, name, label, exact = false) {
    const [file] = await Promise.all([
        page.waitForEvent('download', { timeout: 0 }),
        clickNamed(page, mark, role, name, label, exact),
    ]);
    mark('the downloaded file on disk');
    const filePath = await file.path();
    mark(`reading the download from the "${label}" control`);
    const text = await fs.readFile(filePath, 'utf8');
    mark('parsing the downloaded project');
    return JSON.parse(text);
}

// Run a command through the named search field: focus it by name, type the
// query, wait for the typed value to be there, press Enter and wait for the
// caller's evidence that the command ran — all inside one bounded phase. The
// old script pressed a fixed key sequence with fixed sleeps around it.
async function command(page, query, evidence) {
    const result = await phase(page, 'command', COMMAND_MS, async mark => {
        mark('dismissing any open panel');
        await page.keyboard.press('Escape');
        await clickNamed(page, mark, 'textbox', SEARCH_NAME, SEARCH_NAME, true);
        mark('the search field focus');
        await page.waitForFunction(name => {
            const el = document.activeElement;
            return el && el.tagName === 'INPUT' && el.getAttribute('aria-label') === name;
        }, SEARCH_NAME, { polling: 50, timeout: 0 });
        mark(`typing "${query}"`);
        await page.keyboard.type(query);
        mark('the typed query in the search field');
        await page.waitForFunction(q => document.activeElement && document.activeElement.value === q,
            query, { polling: 50, timeout: 0 });
        mark('running the command (Enter)');
        await page.keyboard.press('Enter');
        mark(evidence.label);
        await page.getByRole(evidence.role, evidence.exact ? { name: evidence.name, exact: true } : { name: evidence.name })
            .waitFor({ timeout: 0 });
    });
    console.log(`Studio: command "${query}" ${result.ms} ms`);
    return result;
}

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
// (held across two frames, not one), records both values, and judges Done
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
        // Evidence, not a fixed sleep: the value must still be there two
        // frames later (the old script waited a fixed 150 ms here).
        await page.waitForFunction(({ id, text }) => new Promise(resolve => {
            const el = document.getElementById(id);
            requestAnimationFrame(() => {
                const first = el.value;
                requestAnimationFrame(() => resolve(first === text && el.value === text));
            });
        }), { id: reachId, text }, { polling: 50, timeout: 0 });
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

// The status region text right now, for freshness snapshots.
const statusText = page => page.evaluate(() => (document.querySelector('[role=status]') || {}).textContent || '');

async function exercise(page) {
    const errors = [];
    const assets = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('response', response => {
        if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
        assets.push(new URL(response.url()).pathname);
    });
    await ready(page, { goto: true });
    // The revision of the build really served, written into the run's log; the
    // optional second argument pins it (the release gate passes the build id).
    // Read without a locator wait: an unstamped build has no meta to wait for.
    const stamp = await page.evaluate(() => {
        const meta = document.querySelector('meta[name=bikecraft-build]');
        return meta ? meta.getAttribute('content') : null;
    });
    console.log(`Studio: build revision ${stamp || 'unstamped'}`);
    if (build) assert.equal(stamp, build);
    assert.ok(!assets.some(asset => /export-worker\.js|\/export\//.test(asset)), 'startup requested the export worker');
    // The identity of the assets really served, for the run's receipt.
    console.log(`Studio: startup module ${assets.find(asset => asset.endsWith('/bikecraft_bg.wasm')) || 'not requested'}`);
    await shot(page, '01-start');
    // The starter and the first project download share one phase: the old
    // script allowed this stretch a fixed click plus the download's 10 s.
    const projectPhase = await phase(page, 'project', PROJECT_MS, async mark => {
        mark('the status before the starter');
        const before = await statusText(page);
        await clickNamed(page, mark, 'button', ROAD_NAME, ROAD_NAME, true);
        mark(`the fresh "${CREATED}" status`);
        await page.waitForFunction(({ created, before }) => {
            const status = (document.querySelector('[role=status]') || {}).textContent || '';
            return status !== before && status.includes(created);
        }, { created: CREATED, before }, { polling: 50, timeout: 0 });
        return downloadNamed(page, mark, 'button', tipName(SAVE_NAME), SAVE_NAME);
    });
    const original = projectPhase.value;
    console.log(`Studio: starter and first download ${projectPhase.ms} ms`);
    assert.equal(original.geometry.name, 'Road');

    await command(page, 'primary dimensions', { role: 'region', name: PANEL_NAME, exact: true, label: `the "${PANEL_NAME}" panel region` });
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
        const [file] = await Promise.all([
            page.waitForEvent('download', { timeout: 0 }),
            clickNamed(page, mark, 'button', tipName(SAVE_NAME), SAVE_NAME),
        ]);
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
    await ready(page, { reload: true });
    // Reopen through the named Open button: the file chooser is the evidence
    // the button worked, the fresh "Opened" status the evidence the file loaded.
    const reopenPhase = await phase(page, 'reopen', REOPEN_MS, async mark => {
        mark('the status before the reopen');
        const before = await statusText(page);
        const [chooser] = await Promise.all([
            page.waitForEvent('filechooser', { timeout: 0 }),
            clickNamed(page, mark, 'button', tipName(OPEN_NAME), OPEN_NAME),
        ]);
        mark('setting the reopened file');
        await chooser.setFiles({
            name: 'edited.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(saved)),
        });
        mark(`the fresh "${OPENED}" status`);
        await page.waitForFunction(({ opened, before }) => {
            const status = (document.querySelector('[role=status]') || {}).textContent || '';
            return status !== before && status.includes(opened);
        }, { opened: OPENED, before }, { polling: 50, timeout: 0 });
    });
    console.log(`Studio: reopen ${reopenPhase.ms} ms`);
    const comparePhase = await phase(page, 'download', DOWNLOAD_MS, async mark =>
        downloadNamed(page, mark, 'button', tipName(SAVE_NAME), SAVE_NAME));
    console.log(`Studio: reopened download ${comparePhase.ms} ms`);
    assert.deepEqual(comparePhase.value, saved);
    await shot(page, '04-reopened');

    await command(page, 'pdf', { role: 'button', name: PDF_NAME, exact: true, label: `the "${PDF_NAME}" button` });
    await shot(page, '05-pdf-panel');
    const pdfPhase = await phase(page, 'pdf', PDF_MS, async mark => {
        const [file] = await Promise.all([
            page.waitForEvent('download', { timeout: 0 }),
            clickNamed(page, mark, 'button', PDF_NAME, PDF_NAME, true),
        ]);
        mark('the PDF file on disk');
        const pdfPath = await file.path();
        mark('reading the PDF');
        return fs.readFile(pdfPath);
    });
    const pdf = pdfPhase.value;
    console.log(`Studio: PDF download ${pdfPhase.ms} ms`);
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
    await phase(page, 'recovery', RECOVERY_MS, async mark => {
        mark('loading the page with the startup module blocked');
        const response = await page.goto(entry.href, { timeout: 0 });
        assert.equal(response.status(), 200);
        mark('the startup failure alert');
        const alert = page.locator('#loading.failed[role=alert]');
        await alert.waitFor({ timeout: 0 });
        mark('reading the startup failure alert');
        assert.match(await alert.textContent(), /BikeCraft could not start/);
    });
    await shot(page, '07-startup-failed');
    await page.unroute(wasm);
    await ready(page, { reload: true });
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

module.exports = { entry, exercise, ready, clickNamed, downloadNamed, command, shot, viewport };
