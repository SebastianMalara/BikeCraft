// Run against a staged preview with NODE_PATH pointing to Playwright:
//   NODE_PATH=<playwright>/node_modules node app/tests/stale-status-web.cjs http://127.0.0.1:8796/
// The tracked web gate (scripts/release_online.py, next to egui_drive_data_gate.cjs)
// runs the same file against the local release server with ONLY cleared, so the
// whole suite always runs there. An unknown ONLY fails; so does a run with no case.
//
// A spoken line leaves its hidden live region a fixed time (10 s) after it was
// written, whoever wrote it: the regions are there to speak, not to be read
// later. A visible note (role status or alert with a place on screen) is also
// mirrored in the browse tree as ordinary text, without live role, while it
// exists; the app's two announcer nodes have no place and stay out of the tree.
// A node speaks only when node, role and label all differ from its last write;
// an empty or U+200B-only label writes nothing; a qualifying line really changes
// the region (add or drop one U+200B) even when it already holds the same words;
// a node that leaves the tree is forgotten.
//
// Phase A drives the bridge module directly under a paused clock (no sleeps).
// Phase B runs the real app in English and Italian: the late module is held and
// released by the test's own gate, panel and language state are asserted before
// and after, a missing region is a failure, no wait is swallowed, and expiry is
// driven with page.clock after the state that must already hold is checked.
// Every gate fails by a named assertion; on main the expiry gates fail by name.
// Failures collect; the exit code is non-zero when any scenario failed.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

const base = (process.argv[2] || 'http://127.0.0.1:8796/').replace(/\/?$/, '/');
const moduleUrl = /\/parts\/bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/;
const dataUrl = /\/parts\/drive_config_v1\.[0-9a-f]{12}\.json$/;

const words = {
  en: {
    workshop: 'Loading the workshop', workshopFailed: 'The workshop could not be loaded',
    diagram: 'Loading the diagram', diagramFailed: 'The diagram is not available',
    drive: 'Loading drivetrain configurator', retry: 'Try again', saved: 'Saved',
  },
  it: {
    workshop: "Caricamento dell'officina", workshopFailed: "Impossibile caricare l'officina",
    diagram: 'Caricamento dello schema', diagramFailed: 'Schema non disponibile',
    drive: 'Caricamento del configuratore trasmissione', retry: 'Riprova', saved: 'Salvato',
  },
};

// Panel titles and the colour-well word come from the app's own tables, so a
// rewording fails loudly instead of passing silently.
const shell = require('../assets/i18n/shell.json');
const colourWords = require('../assets/i18n/shell-diagram-color-sc2.json');
const word = (table, key, lang) => {
  const v = table[key];
  if (v && typeof v === 'object') return v[lang] || v.en;
  return v;
};
const panelTitle = (cmd, lang) => word(shell, 'cmd.' + cmd, lang) || cmd;
// The well's name is the choosePart format when those texts are loaded, else the
// catalogPreset.choose fallback; match either prefix.
const choosePrefixes = lang => {
  const studio = require(`../assets/i18n/studio.${lang}.json`);
  const part = (word(colourWords, 'diagram.color_sc2.choosePart', lang) || '').split('·')[0].trim();
  return [studio['catalogPreset.choose'], part].filter(Boolean);
};

// The bridge's regions are the id-less [role=status]/[role=alert] divs appended to
// body: #bikecraft-drivetrain-status and #loading carry ids, and visible notes are
// mirrored as ordinary text without a role. A missing region is a failure, never
// an empty pass.
const regionState = (page, role) => page.evaluate(r => {
  const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
  return el ? { found: true, text: el.textContent } : { found: false, text: null };
}, role);

async function expectHas(page, role, text, name, timeout = 30000) {
  try {
    await page.waitForFunction(([r, t]) => {
      const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
      return !!el && el.textContent.includes(t);
    }, [role, text], { timeout, polling: 100 });
  } catch {
    const s = await regionState(page, role);
    assert.fail(`${name}: "${text}" never reached the ${role} region (${s.found ? `it holds "${s.text}"` : 'the region is missing'})`);
  }
}

async function expectEmpties(page, role, name, timeout = 15000) {
  try {
    await page.waitForFunction(r => {
      const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
      return !!el && el.textContent === '';
    }, role, { timeout, polling: 100 });
  } catch {
    const s = await regionState(page, role);
    assert.fail(`${name}: the ${role} region ${s.found ? `still holds "${s.text}"` : 'is missing'}`);
  }
}

// Leaf mirrors of a visible note in the browse tree: ordinary text (no role, no
// aria-live) with a place on screen. Ancestors are excluded by childElementCount.
const treeNotes = (page, text, within) => page.evaluate(([t, w]) => {
  const root = w ? document.querySelector(w) : document.querySelector('#studio-tree');
  if (!root) return null;
  return [...root.querySelectorAll('*')].filter(e => e.childElementCount === 0 && (e.textContent || '').includes(t))
    .map(e => {
      const r = e.getBoundingClientRect();
      return { role: e.getAttribute('role'), live: e.getAttribute('aria-live'), x: r.x, y: r.y, w: r.width, h: r.height };
    });
}, [text, within || null]);

const buttonRect = (page, name) => page.evaluate(n => {
  const b = [...document.querySelectorAll('#studio-tree [role="button"], #studio-tree button')]
    .find(e => (e.getAttribute('aria-label') || e.textContent || '').trim() === n);
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
}, name);

const near = (a, b) => !!a && !!b && a.x < b.x + b.w && b.x < a.x + a.w &&
  (a.y + a.h <= b.y ? b.y - (a.y + a.h) : a.y - (b.y + b.h)) <= 120;

// A panel's real state: its title stands as a heading (or the region node some
// panels keep) while it is open and leaves with it. Native buttons carry no role
// attribute, so role selectors alone miss them.
const panelOpen = (page, title) => page.evaluate(t =>
  !!document.querySelector('#studio-tree [role="heading"][aria-label="' + t + '"], #studio-tree [role="region"][aria-label="' + t + '"]'), title);
const docLang = page => page.evaluate(() => document.documentElement.lang);

// Ready signals from the tree itself (performance.mark is faked under page.clock):
// the cut list's table appears when its data is in; a wait note leaves when done.
const readyCutList = (page, name) =>
  until(() => page.evaluate(() => !!document.querySelector('#studio-tree [role="table"]')), 30000, name + ': the panel never became ready');
const noteGone = async (page, text, name) =>
  until(async () => (await treeNotes(page, text) || []).length === 0, 15000, name + ': the note never left the tree');

// Node-side gate poll (the page clock does not govern the test's own gates).
async function until(fn, timeout = 30000, what = 'gate') {
  const start = Date.now();
  while (!(await fn())) {
    if (Date.now() - start > timeout) throw new Error(`${what} timed out`);
    await new Promise(r => setTimeout(r, 50));
  }
}

// A route held until the test releases it; fail decides abort vs continue.
function holdRoute(pattern) {
  const state = { fail: false, opened: false, delay: 0 };
  let release;
  const gate = new Promise(r => { release = r; });
  const handler = async route => {
    state.opened = true;
    await gate;
    // state.delay lets the panel render the loading state for a frame before the
    // answer lands, so a retry is a real visible state change and not a same-frame
    // blip the app's own transition dedup would (correctly) not re-announce.
    if (state.delay) await new Promise(r => setTimeout(r, state.delay));
    try {
      if (state.fail) await route.abort('failed');
      else await route.continue();
    } catch { /* the page cancelled the request while it was held */ }
  };
  return { pattern, handler, state, release: () => release(), opened: () => state.opened };
}

async function open(browser, lang, query, routes = []) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.clock.install(); // time flows normally; fastForward jumps it for expiry
  for (const r of routes) await page.route(r.pattern, r.handler);
  await page.goto(`${base}?screen=work&lang=${lang}&${query}`);
  await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
  return { context, page, errors };
}

// Open a panel mid-session through the command search, by its command id.
async function openCommand(page, id) {
  await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
  await page.keyboard.press('Escape');
  await page.keyboard.press('s');
  await page.waitForTimeout(300);
  await page.keyboard.type(id, { delay: 30 });
  await page.waitForTimeout(400);
  await page.keyboard.press('Enter');
}

// Close the open panel with Escape, after focusing the canvas.
async function closePanel(page) {
  await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
  await page.keyboard.press('Escape');
}

const groups = ['A', 'mirror', 'slow', 'failed', 'closed', 'two', 'toast', 'repeat', 'lang'];
const only = process.env.ONLY || '';
if (only && !groups.includes(only)) {
  console.error(`unknown filter ONLY=${only}; known groups: ${groups.join(', ')}`);
  process.exit(2);
}

const failures = [];
let ran = 0;
async function scenario(name, fn) {
  ran++;
  try {
    await fn();
    console.log('ok  ', name);
  } catch (e) {
    failures.push(name);
    console.log('FAIL', name, String(e && e.message || e).split('\n')[0]);
  }
}

// A synthetic accesskit node for phase A: every field the bridge reads.
const node = (id, role, label, extra = {}) => ({
  id, role, label, value: null, numeric: null, min: null, max: null, description: null,
  labels: [], descriptions: [], controls: [], rect: null, level: null,
  disabled: false, readonly: false, invalid: false, busy: false, modal: false,
  expanded: null, selected: null, toggled: null, children: [], ...extra,
});

// Feed the harness bridge one full tree (root plus the given nodes).
const send = (page, nodes, rootChildren) => page.evaluate(([ns, rc]) => {
  const rootNode = {
    id: 'root', role: '', label: null, value: null, labels: [], descriptions: [],
    controls: [], children: rc, rect: null, modal: false,
  };
  window.__bridge.update(JSON.stringify(['root', 'root', 'en', 1, [rootNode, ...ns]]));
}, [nodes, rootChildren]);

// The harness regions, tagged right after the module import (see phase A).
const harnessText = (page, role) => page.evaluate(r => {
  const el = document.querySelector(`[role="${r}"][data-probe="harness"]`);
  return el ? el.textContent : null;
}, role);

// Leaf mirrors in the harness tree (ordinary text with a place, no live role).
const harnessNotes = (page, text, within) => page.evaluate(([t, w]) => {
  const root = w ? document.querySelector(w) : document.querySelector('#studio-tree');
  if (!root) return null;
  return [...root.querySelectorAll('*')].filter(e => e.childElementCount === 0 && (e.textContent || '').includes(t))
    .map(e => ({ role: e.getAttribute('role'), live: e.getAttribute('aria-live'), left: e.style.left, top: e.style.top, w: e.getBoundingClientRect().width }));
}, [text, within || null]);

async function phaseA(browser, url) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
  const page = await context.newPage();
  try {
    // A same-origin page without the app: any missing path serves an error page.
    await page.goto(base + 'stale-status-probe');
    await page.evaluate(() => {
      const c = document.createElement('canvas');
      c.id = 'bikecraft_canvas';
      document.body.appendChild(c);
    });
    await page.clock.install({ time: new Date('2025-01-01T00:00:00Z') });
    await page.clock.pauseAt(new Date('2025-01-01T00:00:00Z'));
    // A cache-busted import: a fresh module instance with its own regions, even
    // when the probe URL fell back to the app and the app already loaded one.
    await page.evaluate(async u => {
      window.__bridge = await import(u + '?probe=1');
      for (const r of ['status', 'alert']) {
        const all = [...document.querySelectorAll(`[role="${r}"]`)].filter(e => !e.id);
        all[all.length - 1].dataset.probe = 'harness';
      }
    }, url);

    await scenario('A1 expiry: a written line leaves when its time is up, not before', async () => {
      await send(page, [node('a1', 'status', 'Hello')], ['a1']);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the write never reached the region');
      await page.clock.fastForward(9500);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the line left before its time (9.5 s)');
      await page.clock.fastForward(1500);
      assert.equal(await harnessText(page, 'status'), '', 'A1: the line never left the region (11 s)');
    });

    await scenario('A2 empty and U+200B-only labels write nothing and reset no timer', async () => {
      await send(page, [node('a2', 'status', 'Keep')], ['a2']);
      assert.equal(await harnessText(page, 'status'), 'Keep', 'A2: the write never reached the region');
      await page.clock.fastForward(5000);
      await send(page, [node('a2', 'status', 'Keep'), node('a3', 'status', '')], ['a2', 'a3']);
      assert.equal(await harnessText(page, 'status'), 'Keep', 'A2: an empty label wrote into the region');
      await page.clock.fastForward(6000); // 11 s: a2's own timer (10 s) has fired
      assert.equal(await harnessText(page, 'status'), '', 'A2: an empty label reset the timer');
      await send(page, [node('a4', 'status', 'K2')], ['a4']);
      await send(page, [node('a4', 'status', 'K2'), node('a5', 'status', '\u200b')], ['a4', 'a5']);
      assert.equal(await harnessText(page, 'status'), 'K2', 'A2: a U+200B-only label overwrote the region');
      await page.clock.fastForward(11000);
    });

    await scenario('A3 a resent node stays silent on a full and on an emptied region', async () => {
      await send(page, [node('a6', 'status', 'R')], ['a6']);
      assert.equal(await harnessText(page, 'status'), 'R', 'A3: the write never reached the region');
      await send(page, [node('a6', 'status', 'R', { rect: [1, 2, 30, 10] })], ['a6']);
      assert.equal(await harnessText(page, 'status'), 'R', 'A3: a resent node mutated a region holding the same words');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A3: the line never expired');
      await send(page, [node('a6', 'status', 'R', { rect: [5, 6, 30, 10] })], ['a6']);
      assert.equal(await harnessText(page, 'status'), '', 'A3: a resent node spoke again after the region had emptied');
    });

    await scenario('A4 an intentional repeat (U+200B) speaks again after the region emptied', async () => {
      await send(page, [node('a7', 'status', 'M')], ['a7']);
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A4: the first line never expired');
      await send(page, [node('a7', 'status', 'M\u200b')], ['a7']);
      assert.equal(await harnessText(page, 'status'), 'M\u200b', 'A4: the U+200B repeat did not speak after the region had emptied');
      await page.clock.fastForward(11000);
    });

    await scenario('A5 the same message from a second node really mutates a full region', async () => {
      await send(page, [node('a8', 'status', 'S')], ['a8']);
      assert.equal(await harnessText(page, 'status'), 'S', 'A5: the first write never reached the region');
      await send(page, [node('a8', 'status', 'S'), node('a9', 'status', 'S')], ['a8', 'a9']);
      assert.equal(await harnessText(page, 'status'), 'S\u200b', 'A5: the second node\'s qualifying line did not change the region');
      await page.clock.fastForward(11000);
    });

    await scenario('A6 a newer write resets the timer and gets its full time', async () => {
      await send(page, [node('a10', 'status', 'A')], ['a10']);
      assert.equal(await harnessText(page, 'status'), 'A', 'A6: the first write never reached the region');
      await page.clock.fastForward(9000);
      await send(page, [node('a10', 'status', 'A'), node('a11', 'status', 'B')], ['a10', 'a11']);
      assert.equal(await harnessText(page, 'status'), 'B', 'A6: the newer write never reached the region');
      await page.clock.fastForward(1500); // 10.5 s: the older timer would have fired at 10 s
      assert.equal(await harnessText(page, 'status'), 'B', 'A6: the older timer fired early; the newer write lost its full time');
      await page.clock.fastForward(9000); // 19.5 s
      assert.equal(await harnessText(page, 'status'), '', 'A6: the newer write never expired');
    });

    await scenario('A7 the two regions keep independent timers', async () => {
      await send(page, [node('a12', 'status', 'S'), node('a13', 'alert', 'E')], ['a12', 'a13']);
      await page.clock.fastForward(5000);
      await send(page, [node('a12', 'status', 'S'), node('a13', 'alert', 'E'), node('a14', 'alert', 'E2')], ['a12', 'a13', 'a14']);
      await page.clock.fastForward(6000); // 11 s: the status timer (10 s) has fired
      assert.equal(await harnessText(page, 'status'), '', 'A7: the status line outlived its own timer');
      assert.equal(await harnessText(page, 'alert'), 'E2', 'A7: a status write reset the alert timer');
      await page.clock.fastForward(5000); // 16 s: the alert timer (reset at 5 s) has fired
      assert.equal(await harnessText(page, 'alert'), '', 'A7: the alert line never expired');
    });

    await scenario('A8 a node that leaves the tree is forgotten', async () => {
      await send(page, [node('a15', 'status', 'G')], ['a15']);
      assert.equal(await harnessText(page, 'status'), 'G', 'A8: the write never reached the region');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A8: the line never expired');
      await send(page, [], []); // the node leaves the tree
      await send(page, [node('a15', 'status', 'G')], ['a15']); // and returns with the same label
      assert.equal(await harnessText(page, 'status'), 'G', 'A8: a returning node was not forgotten; its old label suppressed the new write');
    });

    await scenario('A9 a write under a modal dialog reaches the region and the note mirrors inside it', async () => {
      await send(page, [node('a16', 'dialog', 'Wait', { modal: true, children: ['a17'] }), node('a17', 'status', 'M', { rect: [10, 10, 40, 12] })], ['a16']);
      assert.equal(await harnessText(page, 'status'), 'M', 'A9: a write under a modal dialog never reached the region');
      const notes = await harnessNotes(page, 'M', '#studio-tree [role="dialog"]');
      assert.ok(notes && notes.length === 1, 'A9: the note under the dialog is not mirrored exactly once');
      assert.ok(notes[0].role === null && notes[0].live === null, 'A9: the mirrored note carries a live role');
      assert.ok(notes[0].left !== '' && notes[0].w > 0, 'A9: the mirrored note has no place');
    });

    await scenario('A10 slowed timers: the line stays, never clears early', async () => {
      await send(page, [node('a18', 'status', 'T')], ['a18']);
      assert.equal(await harnessText(page, 'status'), 'T', 'A10: the write never reached the region');
      // The clock is paused: real time passes but no page timer can fire.
      await new Promise(r => setTimeout(r, 1500));
      assert.equal(await harnessText(page, 'status'), 'T', 'A10: the line cleared while timers were slowed');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A10: the line never left once timers ran again');
    });

    await scenario('A11 a node promoted from status to alert with the same words still speaks', async () => {
      await send(page, [node('a19', 'status', 'P')], ['a19']);
      assert.equal(await harnessText(page, 'status'), 'P', 'A11: the status write never reached the region');
      await send(page, [node('a19', 'alert', 'P')], ['a19']);
      assert.equal(await harnessText(page, 'alert'), 'P', 'A11: the promoted node was suppressed by the node-only cache');
      assert.equal(await harnessText(page, 'status'), 'P', 'A11: the promotion disturbed the status region');
    });

    await scenario('A12 visible notes mirror as ordinary text; announcers stay out; leavers leave', async () => {
      // A visible note (role status, a place on screen) mirrors as ordinary text.
      await send(page, [node('a20', 'status', 'V', { rect: [3, 4, 50, 12] })], ['a20']);
      let notes = await harnessNotes(page, 'V');
      assert.ok(notes && notes.length === 1, 'A12: the visible note is not mirrored exactly once');
      assert.ok(notes[0].role === null && notes[0].live === null, 'A12: the mirror carries a role or live');
      assert.ok(notes[0].left !== '' && notes[0].w > 0, 'A12: the mirror has no place on screen');
      // The app's announcer node (no place) stays out of the tree but still speaks.
      await send(page, [node('a20', 'status', 'V', { rect: [3, 4, 50, 12] }), node('a21', 'status', 'N')], ['a20', 'a21']);
      assert.equal(await harnessText(page, 'status'), 'N', 'A12: the announcer node never reached the region');
      notes = await harnessNotes(page, 'N');
      assert.ok(notes && notes.length === 0, 'A12: the announcer node was mirrored into the tree');
      // When the note leaves the tree, its mirror leaves with it.
      await send(page, [node('a21', 'status', 'N')], ['a21']);
      notes = await harnessNotes(page, 'V');
      assert.ok(notes && notes.length === 0, 'A12: the mirror outlived its note');
    });
  } finally {
    await context.close();
  }
}

(async () => {
  const browser = await chromium.launch();
  try {
    // The bridge's address inside the staged preview, from index.html's import.
    const html = await (await fetch(base + 'index.html')).text();
    const m = html.match(/import\(".\/a\/([0-9a-f]+)\/bikecraft\.js"\)/);
    assert.ok(m, 'gate: index.html does not name the fingerprinted module directory');
    if (!only || only === 'A') await phaseA(browser, `${base}a/${m[1]}/a11y-bridge.js`);

    for (const lang of ['en', 'it']) {
      const w = words[lang];
      const tag = s => `${s}/${lang}`;
      const title = cmd => panelTitle(cmd, lang);

      // A failed Primary diagram: 15 s later a reader still finds the reason next
      // to Retry, once, not twice, with its place; the region line has left.
      if (!only || only === 'mirror') {
        await scenario(tag('mirror-failed-primary'), async () => {
          const name = tag('mirror-failed-primary');
          const hold = holdRoute(moduleUrl);
          const { context, page, errors } = await open(browser, lang, 'panel=primary', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.diagram, name + ': loading');
            await until(async () => await panelOpen(page, title('primary')), 15000, name + ': the panel is not open while loading');
            assert.equal(await docLang(page), lang, name + ': wrong document language');
            let notes = await treeNotes(page, w.diagram);
            assert.ok(notes && notes.length === 1, name + ': the loading note is not mirrored exactly once');
            assert.ok(notes[0].role === null && notes[0].live === null, name + ': the loading mirror carries a live role');
            assert.ok(notes[0].w > 0 && notes[0].h > 0, name + ': the loading mirror has no place');
            hold.state.fail = true;
            hold.release();
            await expectHas(page, 'alert', w.diagramFailed, name + ': failure');
            await until(async () => (await treeNotes(page, w.diagramFailed) || []).length === 1, 15000, name + ': the failure mirror');
            notes = await treeNotes(page, w.diagramFailed);
            assert.equal(notes.length, 1, name + ': the reason is not mirrored exactly once');
            assert.ok(notes[0].role === null && notes[0].live === null, name + ': the reason mirror carries a live role');
            assert.ok(notes[0].w > 0 && notes[0].h > 0, name + ': the reason mirror has no place');
            const retry = await buttonRect(page, w.retry);
            assert.ok(retry, name + ': no Retry button in the tree');
            assert.ok(near(notes[0], retry), name + ': the reason is not next to Retry');
            await page.clock.fastForward(15000);
            await expectEmpties(page, 'alert', name + ': the failure line never left the region');
            // 15 s later a reader still finds the reason next to Retry, once, with its place.
            notes = await treeNotes(page, w.diagramFailed);
            assert.ok(notes && notes.length === 1, name + ': the reason left the tree after expiry');
            assert.ok(notes[0].w > 0 && notes[0].h > 0, name + ': the reason lost its place after expiry');
            assert.ok(near(notes[0], await buttonRect(page, w.retry)), name + ': the reason is no longer next to Retry');
            assert.equal(await panelOpen(page, title('primary')), true, name + ': the panel closed by itself');
            assert.equal(await docLang(page), lang, name + ': the language changed by itself');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });

        // A loading note mirrors too, and leaves the tree when the note is gone.
        await scenario(tag('mirror-loading-primary'), async () => {
          const name = tag('mirror-loading-primary');
          const hold = holdRoute(moduleUrl);
          const { context, page, errors } = await open(browser, lang, 'panel=primary', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.diagram, name + ': loading');
            const notes = await treeNotes(page, w.diagram);
            assert.ok(notes && notes.length === 1, name + ': the loading note is not mirrored exactly once');
            assert.ok(notes[0].w > 0 && notes[0].h > 0, name + ': the loading mirror has no place');
            hold.release();
            await noteGone(page, w.diagram, name);
            await until(async () => await panelOpen(page, title('primary')), 15000, name + ': the panel is not open after ready');
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the wait line never left the region');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });

        // A note inside a dialog mirrors inside it, and leaves when the wait ends.
        await scenario(tag('mirror-dialog-colours'), async () => {
          const name = tag('mirror-dialog-colours');
          const hold = holdRoute(moduleUrl);
          // Opening Colours does not fetch; the well click starts the load, so the
          // route goes in after the panel is open and before the click.
          const { context, page, errors } = await open(browser, lang, 'panel=colours');
          try {
            assert.equal(await panelOpen(page, title('colours')), true, name + ': the colours panel is not open');
            await page.route(hold.pattern, hold.handler);
            const prefixes = choosePrefixes(lang);
            assert.ok(prefixes.length, name + ': no colour-well word in the tables');
            const clicked = await page.evaluate(ps => {
              const b = [...document.querySelectorAll('#studio-tree button, #studio-tree [role="button"]')]
                .find(e => ps.some(p => (e.getAttribute('aria-label') || '').startsWith(p)));
              if (!b) return false;
              b.click();
              return true;
            }, prefixes);
            assert.ok(clicked, name + ': no colour well button in the tree');
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.diagram, name + ': the wait never reached the region');
            await until(async () => !!(await page.evaluate(() => document.querySelector('#studio-tree [role="dialog"]'))), 15000, name + ': no dialog');
            const notes = await treeNotes(page, w.diagram, '#studio-tree [role="dialog"]');
            assert.ok(notes && notes.length === 1, name + ': the note in the dialog is not mirrored exactly once');
            assert.ok(notes[0].role === null && notes[0].live === null, name + ': the dialog note mirror carries a live role');
            assert.ok(notes[0].w > 0 && notes[0].h > 0, name + ': the dialog note mirror has no place');
            hold.release();
            await noteGone(page, w.diagram, name);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the wait line never left the region');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });
      }

      // Slow module, then ready: the wait line is said and leaves when its time is up.
      if (!only || only === 'slow') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`slow-ready-${panel}`), async () => {
            const name = tag(`slow-ready-${panel}`);
            const hold = holdRoute(moduleUrl);
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, [hold]);
            try {
              await until(() => hold.opened(), 60000, name + ': the module was never requested');
              await expectHas(page, 'status', word, name + ': loading');
              await until(async () => await panelOpen(page, title(panel)), 15000, name + ': the panel is not open while loading');
              hold.release();
              if (panel === 'cut_list') await readyCutList(page, name);
              else await noteGone(page, word, name);
              await page.clock.fastForward(11000);
              await expectEmpties(page, 'status', name + ': the wait line stays after ready');
              await until(async () => await panelOpen(page, title(panel)), 15000, name + ': the panel is not open after ready');
              assert.equal(await docLang(page), lang, name + ': wrong document language');
              assert.deepEqual(errors, [], name + ': page errors');
            } finally { await context.close(); }
          });
        }
      }

      // Failed, then retry, then ready: the failure is said, and both lines leave.
      if (!only || only === 'failed') {
        await scenario(tag('failed-retry-ready'), async () => {
          const name = tag('failed-retry-ready');
          const hold = holdRoute(moduleUrl);
          hold.state.fail = true;
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.workshop, name + ': loading');
            hold.release();
            await expectHas(page, 'alert', w.workshopFailed, name + ': failure');
            await until(async () => await panelOpen(page, title('cut_list')), 15000, name + ': the panel is not open after the failure');
            hold.state.fail = false;
            await page.getByRole('button', { name: w.retry }).first().evaluate(e => e.click());
            await readyCutList(page, name);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'alert', name + ': the failure stays after ready');
            await expectEmpties(page, 'status', name + ': the wait line stays after ready');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });
      }

      // Closed while loading: what must already hold is checked before the 10 s
      // are over; page.clock drives the expiry itself.
      if (!only || only === 'closed') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`closed-while-loading-${panel}`), async () => {
            const name = tag(`closed-while-loading-${panel}`);
            const hold = holdRoute(moduleUrl);
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, [hold]);
            try {
              await until(() => hold.opened(), 60000, name + ': the module was never requested');
              await expectHas(page, 'status', word, name + ': loading');
              await until(async () => await panelOpen(page, title(panel)), 15000, name + ': the panel is not open while loading');
              await closePanel(page);
              // Before the 10 s are over: the panel and its note are already gone,
              // and the region still holds the line (clearing says nothing new).
              await until(async () => !(await panelOpen(page, title(panel))), 15000, name + ': the panel is still open after close');
              await until(async () => (await treeNotes(page, word) || []).length === 0, 15000, name + ': the note leaving the tree');
              const still = await regionState(page, 'status');
              assert.ok(still.found && still.text.includes(word), name + ': the line left the region before its time');
              await page.clock.fastForward(11000);
              await expectEmpties(page, 'status', name + ': the wait line stays after close');
              assert.equal(await docLang(page), lang, name + ': wrong document language');
              assert.deepEqual(errors, [], name + ': page errors');
            } finally { await context.close(); }
          });
        }
      }

      // Two panels one after the other, and a reopen: each line leaves; the first
      // does not come back; the reopened panel speaks again.
      if (!only || only === 'two') {
        await scenario(tag('two-panels'), async () => {
          const name = tag('two-panels');
          const hold = holdRoute(moduleUrl);
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.workshop, name + ': first panel');
            hold.release();
            await readyCutList(page, name);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the first panel\'s line stays');
            await closePanel(page);
            await until(async () => !(await panelOpen(page, title('cut_list'))), 15000, name + ': the panel is still open after close');
            const data = holdRoute(dataUrl);
            await page.route(data.pattern, data.handler);
            await openCommand(page, 'drive_wizard');
            await until(() => data.opened(), 60000, name + ': the drive data was never requested');
            await expectHas(page, 'status', w.drive, name + ': second panel');
            assert.equal(await page.evaluate(() => !!document.querySelector('#studio-tree [role="dialog"]')), true, name + ': the second panel is not open');
            const responded = page.waitForResponse(r => dataUrl.test(r.url()), { timeout: 30000 });
            data.release();
            await responded;
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the second panel\'s line stays');
            assert.ok(!(await regionState(page, 'status')).text.includes(w.workshop), name + ': the first panel\'s line came back');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });

        await scenario(tag('reopen'), async () => {
          const name = tag('reopen');
          const hold = holdRoute(moduleUrl);
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.workshop, name + ': loading');
            await closePanel(page);
            // Before the 10 s are over: the panel and its note are already gone.
            await until(async () => !(await panelOpen(page, title('cut_list'))), 15000, name + ': the panel is still open after close');
            await until(async () => (await treeNotes(page, w.workshop) || []).length === 0, 15000, name + ': the note leaving the tree');
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the first line never left');
            // The reopened panel must speak again after the region had emptied.
            await openCommand(page, 'cut_list');
            await until(async () => await panelOpen(page, title('cut_list')), 15000, name + ': the panel did not reopen');
            await expectHas(page, 'status', w.workshop, name + ': the reopened panel never spoke again');
            hold.release();
            await readyCutList(page, name);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the wait line stays after ready');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });
      }

      // A toast belongs to no panel: it still reaches the region, and leaves too.
      if (!only || only === 'toast') {
        await scenario(tag('toast'), async () => {
          const name = tag('toast');
          const hold = holdRoute(moduleUrl);
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            await expectHas(page, 'status', w.workshop, name + ': waiting');
            hold.release();
            await readyCutList(page, name);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the wait line stays');
            const [download] = await Promise.all([page.waitForEvent('download', { timeout: 20000 }), page.keyboard.press('ControlOrMeta+s')]);
            assert.ok(download, name + ': no download');
            await expectHas(page, 'status', w.saved, name + ': the toast never reached the region', 15000);
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'status', name + ': the toast line stays');
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });
      }

      // An intentional repeat (U+200B) speaks again after the region emptied.
      if (!only || only === 'repeat') {
        await scenario(tag('repeat-after-expiry'), async () => {
          const name = tag('repeat-after-expiry');
          const hold = holdRoute(moduleUrl);
          hold.state.fail = true;
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', [hold]);
          try {
            await until(() => hold.opened(), 60000, name + ': the module was never requested');
            hold.release();
            await expectHas(page, 'alert', w.workshopFailed, name + ': first failure');
            await page.clock.fastForward(11000);
            await expectEmpties(page, 'alert', name + ': the first failure never left');
            hold.state.delay = 700; // the retry's answer waits a few frames: the loading state renders
            await page.getByRole('button', { name: w.retry }).first().evaluate(e => e.click());
            await expectHas(page, 'alert', w.workshopFailed, name + ': the repeat did not speak after the region had emptied', 15000);
            assert.deepEqual(errors, [], name + ': page errors');
          } finally { await context.close(); }
        });
      }
    }

    // Language change while a panel waits: the old words are not re-spoken, the
    // document language really changes, and the line still leaves in time.
    if (!only || only === 'lang') {
      await scenario('language-change', async () => {
        const name = 'language-change';
        const w = words.it;
        const hold = holdRoute(moduleUrl);
        const { context, page, errors } = await open(browser, 'it', 'panel=cut_list', [hold]);
        try {
          await until(() => hold.opened(), 60000, name + ': the module was never requested');
          await expectHas(page, 'status', w.workshop, name + ': waiting');
          assert.equal(await docLang(page), 'it', name + ': the document did not start in Italian');
          await page.keyboard.press('ControlOrMeta+,');
          await page.waitForFunction(() => document.querySelector('#studio-tree [role=dialog]'), null, { timeout: 15000 });
          await page.locator('#studio-tree [aria-label="Italiano"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.locator('#studio-tree [aria-label="English"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.keyboard.press('Escape');
          assert.equal(await docLang(page), 'en', name + ': the document language did not change');
          const still = await regionState(page, 'status');
          assert.ok(still.found && still.text.includes(w.workshop), name + ': the switch re-wrote or cleared the waiting line');
          await closePanel(page);
          await until(async () => !(await panelOpen(page, panelTitle('cut_list', 'en'))), 15000, name + ': the panel is still open after close');
          await page.clock.fastForward(11000);
          await expectEmpties(page, 'status', name + ': the old-language line stays after close');
          assert.deepEqual(errors, [], name + ': page errors');
        } finally { await context.close(); }
      });
    }
  } finally {
    await browser.close();
  }
  if (!ran) {
    console.error('no case ran');
    process.exit(2);
  }
  if (failures.length) {
    console.log('FAILED', failures.length, 'scenarios:', failures.join(', '));
    process.exit(1);
  }
  console.log('ALL SCENARIOS PASSED');
})().catch(e => { console.error(e); process.exit(1); });
