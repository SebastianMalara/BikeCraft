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
// lang=en), so a rewording fails loudly instead of passing silently. Each table
// is read in its real shape — shell.json stores objects with an `en` field,
// studio.en.json plain strings — and a missing key is an error, never a
// hardcoded fallback.
function shellWord(key) {
    const dir = path.join(__dirname, '..', 'apps/bikecraft-egui/app/assets/i18n');
    const shell = require(path.join(dir, 'shell.json'));
    if (shell[key] && typeof shell[key].en === 'string') return shell[key].en;
    const studio = require(path.join(dir, 'studio.en.json'));
    if (typeof studio[key] === 'string') return studio[key];
    throw new Error(`no "${key}" in the app's word tables (shell.json en fields, studio.en.json strings)`);
}
const PANEL_NAME = shellWord('cmd.primary');
const REACH_NAME = shellWord('field.reach');
const DONE_NAME = shellWord('done');
const APPLIED = shellWord('primary_applied');
const ROAD_NAME = shellWord('preset.road');
const SAVE_NAME = shellWord('save');
const OPEN_NAME = shellWord('open');
const SEARCH_NAME = shellWord('search');
const PDF_NAME = shellWord('sheet.downloadPdf');
const CREATED = shellWord('created');
const OPENED = shellWord('opened');
const REOPEN_FILE = 'edited.json';

// Toolbar tips append the shortcut to the label ("Save (⌘S)") and the glyph
// depends on the platform, so a toolbar control is matched by its label
// followed by the parenthesised shortcut — required, not optional: the start
// screen also shows a bare "Open…" rail button that must not match, and a
// longer label that starts the same way ("Save as…") must not match either.
const escapeRegExp = text => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const tipName = label => new RegExp('^' + escapeRegExp(label) + ' \\(.*\\)$');

// One deadline per phase, raced by phase() from phase_deadline.cjs. Inside a
// phase there are plain awaits with mark() before each command, and the phase
// timer is the only budget: every wait the phase owns carries an explicit
// timeout: 0 where the API supports one (fileChooser.setFiles has none; the
// phase close ends it). A phase expiry means fail and close, not cancel: the
// caller stops, the page close is bounded at CLOSE_MS, mark() refuses onward
// work, and the release wrapper's own 1800 s outer guard (release_online.py
// run()) still bounds the whole run.
// The sum below covers the declared phases only; outside them sit the build
// stamp read, the screenshots and the bounded browser close (CLOSE_MS 5 s,
// raised from 1 s: measured close times exceed 1 s at a 1-minute load above
// 47 and complete below 37, and the 1 s bound failed 20 of 20 otherwise green
// runs at load 82-176). Phase sum
// 515.0 s against the old script's comparable subtotal of about 634 s (its
// 514 s of waits plus four 30 s navigation defaults) plus uncapped command
// typing: ready 90 s, project 12 s, command 20 s each, panel 2.5 s, edit 8.5 s,
// save 2 s, reopen 10 s, download 10 s, PDF 70 s, recovery 90 s. Reallocated
// only where the measurements asked, total unchanged: edit took 5.7-5.8 s of
// its old 6.5 s under mere ambient load (review round 1), and at a constant
// load of 37-52 (above the previous 34.59 start) typing "primary dimensions"
// exceeded 11 s twice while the PDF download peaked at 2.6 s of its 90 s, so
// time moved from the PDF phase to the command and project phases and from
// the command phases to edit.
const READY_MS = 90000;
const PROJECT_MS = 12000;
const COMMAND_MS = 20000;
const PANEL_MS = 2500;
const EDIT_MS = 8500;
const SAVE_MS = 2000;
const REOPEN_MS = 10000;
const DOWNLOAD_MS = 10000;
const PDF_MS = 70000;
const RECOVERY_MS = 90000;

// The page really rendered: the first frame, the mirrored tree and a named,
// enabled home control, inside one bounded phase. A nonempty tree alone can be
// partial or stale within the new document, so the home control is the proof
// the app is usable. Options load or reload the page first, inside the same
// budget (the old script let navigation keep its own 30 s default on top of
// the 90 s first-frame wait).
async function ready(page, options = {}) {
    const result = await phase(page, 'ready', READY_MS, async mark => {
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
        mark(`the "${SEARCH_NAME}" home control`);
        // The app bar's named search field is the proof the home screen rendered
        // usable: unique where the Road tile is not (once recent projects exist
        // a second "Road" button appears), named and enabled.
        const home = page.locator('#studio-tree').getByRole('textbox', { name: SEARCH_NAME, exact: true });
        await home.waitFor({ timeout: 0 });
        if (!(await home.isEnabled({ timeout: 0 }))) {
            throw new Error(`the "${SEARCH_NAME}" home control is not enabled`);
        }
    });
    console.log(`Studio: ready${options.label ? ' ' + options.label : ''} ${result.ms} ms`);
    return result;
}

// Click a control by its accessible name. The lookup is scoped to the mirror
// tree, strict mode rejects duplicates, and the control must be enabled, not
// just visible. The box is read twice and must be equal, immediately before
// the press, so a control that moved between lookup and press is caught here
// instead of being clicked at its old place; no screenshot or other wait sits
// between the reads and the press. The mirror tree takes no pointer events
// (web/a11y-bridge.js), so the click goes through the canvas at the box centre
// — the same pattern the Reach and Done steps use. The mirror cannot see an
// overlay painted on the canvas, so visibility here proves nothing about
// hit-testing: the step's result (the evidence each caller waits for) is what
// catches a covered control. The 75 ms press-to-release delay is unchanged.
async function clickNamed(page, mark, role, name, label, exact = false) {
    mark(`the "${label}" control`);
    const locator = page.locator('#studio-tree').getByRole(role, exact ? { name, exact: true } : { name });
    await locator.waitFor({ timeout: 0 });
    if (!(await locator.isEnabled({ timeout: 0 }))) {
        throw new Error(`the "${label}" control is not enabled`);
    }
    mark(`the "${label}" control box`);
    const first = await locator.boundingBox({ timeout: 0 });
    const second = await locator.boundingBox({ timeout: 0 });
    if (!first || !second) throw new Error(`the "${label}" control has no box to click`);
    if (first.x !== second.x || first.y !== second.y || first.width !== second.width || first.height !== second.height) {
        throw new Error(`the "${label}" control moved between two box reads ` +
            `(${JSON.stringify(first)} then ${JSON.stringify(second)})`);
    }
    mark(`clicking the "${label}" control`);
    await page.mouse.click(second.x + second.width / 2, second.y + second.height / 2, { delay: 75 });
}

// Download through the named button: the download event is the evidence that
// the step happened, inside the caller's phase. The listener is attached
// before the click and observed, so a deadline during the click leaves no
// unhandled rejection; while the event is awaited the mark still names the
// control. The file is read and parsed inside the same budget. This one helper
// serves all three JSON saves (first download, save, reopened download).
async function downloadNamed(page, mark, role, name, label, exact = false) {
    const downloaded = page.waitForEvent('download', { timeout: 0 });
    downloaded.catch(() => {}); // observed: a deadline during the click must not crash the process
    await clickNamed(page, mark, role, name, label, exact);
    mark(`the download from the "${label}" control`);
    const file = await downloaded;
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
// evidence must be new: the destination is verified absent right after typing,
// immediately before Enter (a panel that appears while typing cannot pass as
// the command's result), and the query is read back from the same named search
// field and must differ from what it held before typing. The old script pressed
// a fixed key sequence with fixed sleeps around it.
async function command(page, query, evidence) {
    const result = await phase(page, 'command', COMMAND_MS, async mark => {
        const t0 = performance.now();
        const laps = {};
        const lap = name => { laps[name] = Math.round(performance.now() - t0); };
        mark('dismissing any open panel');
        await page.keyboard.press('Escape');
        await clickNamed(page, mark, 'textbox', SEARCH_NAME, SEARCH_NAME, true);
        mark('the search field focus');
        await page.waitForFunction(name => {
            const el = document.activeElement;
            return el && el.tagName === 'INPUT' && el.getAttribute('aria-label') === name;
        }, SEARCH_NAME, { polling: 50, timeout: 0 });
        lap('focus');
        mark('the search field before typing');
        const before = await page.evaluate(name => {
            const el = document.activeElement;
            return el && el.getAttribute('aria-label') === name ? el.value : null;
        }, SEARCH_NAME);
        if (before !== '') {
            throw new Error(`the search field already holds ${JSON.stringify(before)} before typing`);
        }
        mark(`typing "${query}"`);
        await page.keyboard.type(query);
        mark('the typed query in the same search field');
        await page.waitForFunction(({ name, q, before }) => {
            const el = document.activeElement;
            return el && el.getAttribute('aria-label') === name && el.value === q && q !== before;
        }, { name: SEARCH_NAME, q: query, before }, { polling: 50, timeout: 0 });
        lap('type');
        mark(evidence.label);
        const destination = page.locator('#studio-tree').getByRole(evidence.role,
            evidence.exact ? { name: evidence.name, exact: true } : { name: evidence.name });
        if (await destination.count() !== 0) {
            throw new Error(`the command phase: ${evidence.label} is already present before Enter`);
        }
        mark('running the command (Enter)');
        await page.keyboard.press('Enter');
        mark(evidence.label);
        await destination.waitFor({ timeout: 0 });
        lap('run');
        console.log(`Studio: command "${query}" steps focus ${laps.focus} ms, ` +
            `type ${laps.type - laps.focus} ms, run ${laps.run - laps.type} ms`);
    });
    console.log(`Studio: command "${query}" ${result.ms} ms`);
    return result;
}

// Wait for the settled primary panel: the region, the diagram's letter chips
// (they appear when the deferred diagram arrives and shifts the fields down
// about 150 pt) and the Reach node id — all inside the panel phase. The box is
// not carried out: editReach re-acquires it immediately before its press, so
// no screenshot or wait can sit between the read and the click.
async function settlePrimaryPanel(page) {
    return phase(page, 'panel', PANEL_MS, async mark => {
        const chip = `A — ${REACH_NAME}`;
        mark(`the "${PANEL_NAME}" panel region`);
        await page.locator('#studio-tree').getByRole('region', { name: PANEL_NAME, exact: true }).waitFor({ timeout: 0 });
        mark(`the "${chip}" chip (the panel diagram)`);
        await page.locator('#studio-tree').getByRole('button', { name: chip, exact: true }).waitFor({ timeout: 0 });
        const reach = page.locator('#studio-tree').getByRole('textbox', { name: REACH_NAME, exact: true });
        mark(`the ${REACH_NAME} textbox`);
        await reach.waitFor({ timeout: 0 });
        mark(`the ${REACH_NAME} node id`);
        return { reachId: await reach.getAttribute('id', { timeout: 0 }) };
    });
}

// Type `value` into the named Reach control and press Done, inside the edit
// phase. Waits for the control to have focus and for the typed value to settle
// (held across two frames, not one), records both values, and judges Done
// by fresh evidence only: success is a fresh applied signal plus the panel
// closed; a refusal counts only when new and belonging to this panel; anything
// else is ambiguous and reported with both values and the last status. The
// status and any refusal already read are cached for the deadline error. The
// step laps are logged so the phase's slow step is visible under load; the
// app-level proof stays the fresh Done signal plus the saved Reach.
async function editReach(page, value, panel) {
    return phase(page, 'edit', EDIT_MS, async (mark, cache) => {
        const t0 = performance.now();
        const laps = {};
        const lap = name => { laps[name] = Math.round(performance.now() - t0); };
        const text = String(value);
        const { reachId } = panel;
        const readValue = () => page.evaluate(id => document.getElementById(id).value, reachId);
        await clickNamed(page, mark, 'textbox', REACH_NAME, REACH_NAME, true);
        // Focus: the canvas names the focused control. Values are read through
        // the captured node id: while editing, the bridge moves the accessible
        // name to the browser's text agent.
        mark(`focus on the ${REACH_NAME} control`);
        await page.waitForFunction(id => document.querySelector('canvas').getAttribute('aria-activedescendant') === id,
            reachId, { polling: 50, timeout: 0 });
        lap('focus');
        mark(`reading the focused ${REACH_NAME} value`);
        const focused = await readValue();
        mark('selecting the text from the start (Home)');
        await page.keyboard.press('Home');
        mark('selecting to the end (Shift+End)');
        await page.keyboard.press('Shift+End');
        mark(`typing ${text}`);
        await page.keyboard.type(text);
        lap('type');
        mark(`the typed value settling on ${text}`);
        await page.waitForFunction(({ id, text }) => document.getElementById(id).value === text,
            { id: reachId, text }, { polling: 50, timeout: 0 });
        mark(`the typed value holding on ${text}`);
        // One awaited evaluation, not a waitForFunction predicate: Playwright
        // tests a predicate's truthiness before awaiting it, so a returned
        // Promise would pass unconditionally. The node is looked up again in
        // each frame (the bridge can replace it) and both samples must equal
        // the typed text; a first-frame mismatch fails even when the last read
        // matches. The real proof stays the fresh Done signal plus the saved
        // Reach (the old script waited a fixed 150 ms here).
        const held = await page.evaluate(({ id, text }) => new Promise(resolve => {
            requestAnimationFrame(() => {
                const first = document.getElementById(id);
                const firstValue = first ? first.value : null;
                requestAnimationFrame(() => {
                    const second = document.getElementById(id);
                    resolve({ firstValue, secondValue: second ? second.value : null, text });
                });
            });
        }), { id: reachId, text });
        if (held.firstValue !== text || held.secondValue !== text) {
            throw new Error(`the edit phase: the ${REACH_NAME} control did not hold ${text} across two frames ` +
                `(frame 1: ${JSON.stringify(held.firstValue)}, frame 2: ${JSON.stringify(held.secondValue)})`);
        }
        lap('settle');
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
        await clickNamed(page, mark, 'button', DONE_NAME, DONE_NAME, true);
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
        }, { name: PANEL_NAME, applied: APPLIED, before }, { polling: 100, timeout: 0 });
        mark('reading the Done outcome');
        const outcome = await handle.jsonValue();
        lap('done');
        if (outcome.state === 'refused') cache(`refusal: ${outcome.reason}`);
        console.log(`Reach: edit steps focus ${laps.focus} ms, select+type ${laps.type - laps.focus} ms, ` +
            `settle ${laps.settle - laps.type} ms, Done ${laps.done - laps.settle} ms`);
        return { focused, typed, outcome };
    });
}

// The status region text right now, for freshness snapshots.
const statusText = page => page.evaluate(() => (document.querySelector('[role=status]') || {}).textContent || '');

async function exercise(page) {
    const errors = [];
    const assets = [];
    // Export requests are recorded from page creation: the PDF must be cold —
    // no export-worker or export-module request before the press (a prewarm
    // during reopen or panel display must not pass as the press's own work),
    // and the module response must come after it. The app starts the worker
    // only inside export_run (app/src/export_job.rs:254-256 called from
    // :280-281); its font prewarm fetches fonts/... and never /export/
    // (export_job.rs fetch_fonts), and the staged index.html has no prefetch.
    const exportRequests = [];
    const exportModuleResponses = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => {
        const pathname = new URL(request.url()).pathname;
        if (/export-worker\.js|\/export\//.test(pathname)) exportRequests.push(request);
    });
    page.on('response', response => {
        if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
        const pathname = new URL(response.url()).pathname;
        assets.push(pathname);
        if (pathname.endsWith('/export/bikecraft_export_bg.wasm')) exportModuleResponses.push(pathname);
    });
    await ready(page, { goto: true, label: 'load' });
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
        mark(`the fresh "${CREATED}" notice for ${ROAD_NAME}`);
        await page.waitForFunction(({ created, road, before }) => {
            const status = (document.querySelector('[role=status]') || {}).textContent || '';
            return status !== before && status.replace(/\u200b$/, '') === `${created}: ${road}`;
        }, { created: CREATED, road: ROAD_NAME, before }, { polling: 50, timeout: 0 });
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
    // and parsing it, all under the one phase deadline, through the same helper
    // as the other two JSON saves. File and JSON errors keep their own identity;
    // only the deadline produces the phase error.
    const savePhase = await phase(page, 'save', SAVE_MS, async mark =>
        downloadNamed(page, mark, 'button', tipName(SAVE_NAME), SAVE_NAME));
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
    await ready(page, { reload: true, label: 'reload' });
    // Reopen through the named Open button: the file chooser is the evidence
    // the button worked, the fresh "Opened" notice naming the reopened file the
    // evidence the file loaded (replaces the fixed 500 ms). The listener is
    // attached before the click and observed, and the mark names the control
    // while the chooser is awaited.
    const reopenPhase = await phase(page, 'reopen', REOPEN_MS, async mark => {
        mark('the status before the reopen');
        const before = await statusText(page);
        const chooserPromise = page.waitForEvent('filechooser', { timeout: 0 });
        chooserPromise.catch(() => {}); // observed: a deadline during the click must not crash the process
        await clickNamed(page, mark, 'button', tipName(OPEN_NAME), OPEN_NAME);
        mark(`the file chooser from the "${OPEN_NAME}" control`);
        const chooser = await chooserPromise;
        mark('setting the reopened file');
        await chooser.setFiles({
            name: REOPEN_FILE, mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(saved)),
        });
        mark(`the fresh "${OPENED}" notice for ${REOPEN_FILE}`);
        await page.waitForFunction(({ opened, file, before }) => {
            const status = (document.querySelector('[role=status]') || {}).textContent || '';
            return status !== before && status.replace(/\u200b$/, '') === `${opened}: ${file}`;
        }, { opened: OPENED, file: REOPEN_FILE, before }, { polling: 50, timeout: 0 });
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
        mark('no export-worker or export-module request before the press');
        assert.equal(exportRequests.length, 0,
            `the pdf phase: export requested before the press (saw ${exportRequests.map(r => r.url()).join(', ') || 'none'})`);
        await page.evaluate(() => {
            window.__pdfPressTime = null;
            window.addEventListener('pointerdown', e => { window.__pdfPressTime = e.timeStamp; }, { capture: true, once: true });
        });
        const downloaded = page.waitForEvent('download', { timeout: 0 });
        downloaded.catch(() => {}); // observed: a deadline during the click must not crash the process
        await clickNamed(page, mark, 'button', PDF_NAME, PDF_NAME, true);
        mark(`the download from the "${PDF_NAME}" control`);
        const file = await downloaded;
        mark('the export requests to finish');
        await Promise.all(exportRequests.map(r => r.response().then(res => res?.finished(), () => {})));
        const timing = await page.evaluate(() => {
            const all = performance.getEntriesByType('resource');
            return {
                total: all.length,
                press: window.__pdfPressTime,
                entries: all.map(e => ({ path: new URL(e.name).pathname, startTime: e.startTime }))
                    .filter(e => /export-worker\.js|\/export\//.test(e.path)),
            };
        });
        assert.ok(timing.total < 250, `resource timing buffer full (${timing.total} >= 250)`);
        assert.ok(timing.press !== null, 'the pdf phase: pointerdown was not recorded');
        const workerEntries = timing.entries.filter(e => /export-worker\.js/.test(e.path));
        const workerReqs = exportRequests.filter(r => /export-worker\.js/.test(r.url()));
        assert.ok(workerEntries.length >= workerReqs.length && workerEntries.length > 0,
            `the pdf phase: export-worker entries (${workerEntries.length}) < requests (${workerReqs.length})`);
        for (const e of timing.entries) {
            assert.ok(e.startTime >= timing.press,
                `export requested before the press (${e.path} ${Math.round(timing.press - e.startTime)} ms early)`);
        }
        console.log(`Studio: PDF press ${Math.round(timing.press)}, first export request ${Math.round(Math.min(...timing.entries.map(e => e.startTime)))}`);
        mark('the PDF file on disk');
        const pdfPath = await file.path();
        mark('reading the PDF');
        return fs.readFile(pdfPath);
    });
    const pdf = pdfPhase.value;
    console.log(`Studio: PDF download ${pdfPhase.ms} ms`);
    assert.equal(pdf.subarray(0, 5).toString(), '%PDF-');
    assert.ok(exportModuleResponses.length > 0,
        'the pdf phase: no export module response came');
    await shot(page, '06-first-export');
    assert.deepEqual(errors, []);
    console.log(`Studio: edited, saved, reopened and downloaded first PDF (${pdf.length} bytes)`);
    return { saved, pdf };
}

async function recovery(context) {
    const page = await context.newPage();
    const wasm = /\/bikecraft_bg\.wasm$/;
    await page.route(wasm, route => route.abort());
    const recoveryPhase = await phase(page, 'recovery', RECOVERY_MS, async mark => {
        mark('loading the page with the startup module blocked');
        const response = await page.goto(entry.href, { timeout: 0 });
        assert.equal(response.status(), 200);
        mark('the startup failure alert');
        const alert = page.locator('#loading.failed[role=alert]');
        await alert.waitFor({ timeout: 0 });
        mark('reading the startup failure alert');
        assert.match(await alert.textContent({ timeout: 0 }), /BikeCraft could not start/);
    });
    console.log(`Studio: recovery ${recoveryPhase.ms} ms`);
    await shot(page, '07-startup-failed');
    await page.unroute(wasm);
    await ready(page, { reload: true, label: 'recovery' });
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
