// Run: NODE_PATH=<playwright>/node_modules node app/tests/stale-status-web.cjs http://127.0.0.1:8796/
// NOT in the release gate: a long timing test must not stop a good release (coordinator
// decision; the other *-web.cjs tests are not in the gate either). ONLY=<group> runs one
// group (unknown group or no case ran = failure); CPU_THROTTLE=<rate> throttles via CDP.
//
// A spoken line leaves its hidden live region 10 s after it was written. A visible note
// (role status/alert with a place on screen) is mirrored in the browse tree as ordinary
// text, without live role, while it exists; the app's announcer nodes have no place and
// stay out. A node speaks only when node, role and label differ from its last write;
// empty or U+200B-only labels write nothing; a qualifying line really changes the region
// (add/drop one U+200B).
//
// Phase A drives the bridge under a clock installed and paused at a safely future instant
// BEFORE the module is imported. Phase B uses no clock: a MutationObserver armed before
// each action records every region write, and checks read those records and the tree, so
// no check depends on 10 real seconds not having passed, and none is satisfied by expiry
// when it claims something else.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

const base = (process.argv[2] || 'http://127.0.0.1:8796/').replace(/\/?$/, '/');
const moduleUrl = /\/parts\/bikecraft_parts_bg\.[0-9a-f]{12}\.wasm$/;
const dataUrl = /\/parts\/drive_config_v1\.[0-9a-f]{12}\.json$/;
const words = {
  en: { diagram: 'Loading the diagram', diagramFailed: 'The diagram is not available', workshop: 'Loading the workshop', workshopFailed: 'The workshop could not be loaded', drive: 'Loading drivetrain configurator', retry: 'Try again' },
  it: { diagram: 'Caricamento dello schema', diagramFailed: 'Schema non disponibile', workshop: "Caricamento dell'officina", workshopFailed: "Impossibile caricare l'officina", drive: 'Caricamento del configuratore trasmissione', retry: 'Riprova' },
};

// Panel titles and the colour-well word come from the app's own tables, so a
// rewording fails loudly instead of passing silently.
const shell = require('../assets/i18n/shell.json');
const colourWords = require('../assets/i18n/shell-diagram-color-sc2.json');
const word = (t, k, lang) => { const v = t[k]; return v && typeof v === 'object' ? (v[lang] || v.en) : v; };
const panelTitle = (cmd, lang) => word(shell, 'cmd.' + cmd, lang) || cmd;
const choosePrefixes = lang => {
  const studio = require(`../assets/i18n/studio.${lang}.json`);
  return [studio['catalogPreset.choose'], (word(colourWords, 'diagram.color_sc2.choosePart', lang) || '').split('·')[0].trim()].filter(Boolean);
};

// The bridge's regions are the id-less [role=status]/[role=alert] divs; a missing
// region is a failure, never an empty pass.
const region = (page, role) => page.evaluate(r => {
  const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
  return el ? { found: true, text: el.textContent } : { found: false, text: null };
}, role);

// Recorded region writes: a MutationObserver armed before the action, so checks
// read what was written instead of how much real time passed.
const armWrites = page => page.evaluate(() => {
  window.__w = {};
  const found = {};
  for (const role of ['status', 'alert']) {
    const el = [...document.querySelectorAll(`[role="${role}"]`)].filter(e => !e.id)[0];
    found[role] = !!el;
    if (!el) continue;
    window.__w[role] = [];
    new MutationObserver(() => window.__w[role].push(el.textContent)).observe(el, { childList: true, characterData: true, subtree: true });
  }
  return found;
});
const writes = (page, role) => page.evaluate(r => (window.__w && window.__w[r]) || null, role);

async function until(fn, timeout, what) {
  const start = Date.now();
  while (!(await fn())) {
    if (Date.now() - start > timeout) throw new Error(`${what} timed out`);
    await new Promise(r => setTimeout(r, 50));
  }
}
const untilWrite = (page, role, pred, what, timeout = 25000) =>
  until(async () => { const ws = await writes(page, role); return !!ws && pred(ws); }, timeout, what);

// Leaf mirrors of a visible note: ordinary text (no role, no aria-live) with a place.
const leaves = (page, text, within) => page.evaluate(([t, w]) => {
  const root = w ? document.querySelector(w) : document.querySelector('#studio-tree');
  if (!root) return null;
  return [...root.querySelectorAll('*')].filter(e => e.childElementCount === 0 && (e.textContent || '').includes(t)).map(e => {
    const r = e.getBoundingClientRect();
    return { role: e.getAttribute('role'), live: e.getAttribute('aria-live'), left: e.style.left, x: r.x, y: r.y, w: r.width, h: r.height };
  });
}, [text, within || null]);
const buttonRect = (page, name) => page.evaluate(n => {
  const b = [...document.querySelectorAll('#studio-tree button, #studio-tree [role="button"]')].find(e => (e.getAttribute('aria-label') || e.textContent || '').trim() === n);
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x, y: r.y, w: r.width, h: r.height };
}, name);
const near = (a, b) => !!a && !!b && a.x < b.x + b.w && b.x < a.x + a.w && (a.y + a.h <= b.y ? b.y - (a.y + a.h) : a.y - (b.y + b.h)) <= 120;

// A panel's real state: its title stands as a heading (or a region node) while
// open and leaves with it. Native buttons carry no role attribute.
const panelOpen = (page, title) => page.evaluate(t =>
  !!document.querySelector('#studio-tree [role="heading"][aria-label="' + t + '"], #studio-tree [role="region"][aria-label="' + t + '"]'), title);
const docLang = page => page.evaluate(() => document.documentElement.lang);

// A route held until the test releases it; the answer can be held separately
// until the test has seen the state it wants (retry case).
function holdRoute(pattern) {
  const state = { fail: false, opened: false, released: false, holdAnswer: false };
  let release, answer;
  const gate = new Promise(r => { release = r; });
  const answerGate = new Promise(r => { answer = r; });
  const handler = async route => {
    state.opened = true;
    await gate;
    if (state.holdAnswer) await answerGate;
    try { if (state.fail) await route.abort('failed'); else await route.continue(); }
    catch { /* the page cancelled the request while it was held */ }
  };
  return { pattern, handler, state, release: () => { state.released = true; release(); }, answer: () => answer(), opened: () => state.opened };
}

// Opens a page, arms the write recorders, runs the case, fails on page errors.
async function withPage(browser, lang, query, routes, fn) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  if (process.env.CPU_THROTTLE) {
    const cdp = await context.newCDPSession(page);
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: Number(process.env.CPU_THROTTLE) });
  }
  try {
    for (const r of routes) await page.route(r.pattern, r.handler);
    await page.goto(`${base}?screen=work&lang=${lang}&${query}`);
    await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
    const found = await armWrites(page);
    assert.ok(found.status && found.alert, 'a live region is missing');
    await fn(page);
    assert.deepEqual(errors, [], 'page errors: ' + errors.join(' | '));
  } finally { await context.close(); }
}

async function openCommand(page, id) {
  await page.locator('canvas').first().click({ position: { x: 825, y: 900 } });
  await page.keyboard.press('Escape');
  await page.keyboard.press('s');
  await page.waitForTimeout(300);
  await page.keyboard.type(id, { delay: 30 });
  await page.waitForTimeout(400);
  await page.keyboard.press('Enter');
}
const closePanel = page => page.locator('canvas').first().click({ position: { x: 825, y: 900 } }).then(() => page.keyboard.press('Escape'));

const groups = ['A', 'primary', 'loading', 'colours', 'closed', 'retry', 'lang', 'drive'];
const only = process.env.ONLY || '';
if (only && !groups.includes(only)) {
  console.error(`unknown filter ONLY=${only}; known groups: ${groups.join(', ')}`);
  process.exit(2);
}
const failures = [];
let ran = 0;
async function scenario(name, fn) {
  ran++;
  try { await fn(); console.log('ok  ', name); }
  catch (e) { failures.push(name); console.log('FAIL', name, String(e && e.message || e).split('\n')[0]); }
}

// Phase A synthetic helpers.
const node = (id, role, label, extra = {}) => ({
  id, role, label, value: null, numeric: null, min: null, max: null, description: null, labels: [], descriptions: [],
  controls: [], rect: null, level: null, disabled: false, readonly: false, invalid: false, busy: false, modal: false,
  expanded: null, selected: null, toggled: null, children: [], ...extra,
});
const send = (page, nodes, rootChildren) => page.evaluate(([ns, rc]) => {
  const rootNode = { id: 'root', role: '', label: null, value: null, labels: [], descriptions: [], controls: [], children: rc, rect: null, modal: false };
  window.__bridge.update(JSON.stringify(['root', 'root', 'en', 1, [rootNode, ...ns]]));
}, [nodes, rootChildren]);
const harnessText = (page, role) => page.evaluate(r => {
  const el = document.querySelector(`[role="${r}"][data-probe="harness"]`);
  return el ? el.textContent : null;
}, role);

async function phaseA(browser, url) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
  const page = await context.newPage();
  try {
    await page.goto(base + 'stale-status-probe');
    await page.evaluate(() => { const c = document.createElement('canvas'); c.id = 'bikecraft_canvas'; document.body.appendChild(c); });
    // Install and pause at a safely future instant BEFORE the bridge is imported.
    const T = Date.now() + 3600000;
    await page.clock.install({ time: T });
    await page.clock.pauseAt(T);
    await page.evaluate(async u => {
      window.__bridge = await import(u + '?probe=1');
      for (const r of ['status', 'alert']) {
        const all = [...document.querySelectorAll(`[role="${r}"]`)].filter(e => !e.id);
        all[all.length - 1].dataset.probe = 'harness';
      }
    }, url);

    await scenario('A1 expiry: not early, not late', async () => {
      await send(page, [node('a1', 'status', 'Hello')], ['a1']);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the write never reached the region');
      await page.clock.fastForward(9500);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the line left before its time');
      await page.clock.fastForward(1500);
      assert.equal(await harnessText(page, 'status'), '', 'A1: the line never left the region');
    });
    await scenario('A2 empty and U+200B-only labels write nothing', async () => {
      await send(page, [node('a2', 'status', 'Keep')], ['a2']);
      await page.clock.fastForward(5000);
      await send(page, [node('a2', 'status', 'Keep'), node('a3', 'status', ''), node('a4', 'status', '\u200b')], ['a2', 'a3', 'a4']);
      assert.equal(await harnessText(page, 'status'), 'Keep', 'A2: an empty or U+200B-only label wrote into the region');
      await page.clock.fastForward(6000);
      assert.equal(await harnessText(page, 'status'), '', 'A2: an empty label reset the timer');
      await send(page, [node('a5', 'status', 'K2')], ['a5']);
      await send(page, [node('a5', 'status', 'K2'), node('a6', 'status', '\u200b')], ['a5', 'a6']);
      assert.equal(await harnessText(page, 'status'), 'K2', 'A2: a U+200B-only label overwrote the region');
      await page.clock.fastForward(11000);
    });
    await scenario('A3 a resent node stays silent', async () => {
      await send(page, [node('a7', 'status', 'R')], ['a7']);
      await send(page, [node('a7', 'status', 'R', { rect: [1, 2, 30, 10] })], ['a7']);
      assert.equal(await harnessText(page, 'status'), 'R', 'A3: a resent node mutated a region holding the same words');
      await page.clock.fastForward(11000);
      await send(page, [node('a7', 'status', 'R', { rect: [5, 6, 30, 10] })], ['a7']);
      assert.equal(await harnessText(page, 'status'), '', 'A3: a resent node spoke again after the region emptied');
    });
    await scenario('A4 a repeat and a second node really change the region', async () => {
      await send(page, [node('a8', 'status', 'M')], ['a8']);
      await page.clock.fastForward(11000);
      await send(page, [node('a8', 'status', 'M\u200b')], ['a8']);
      assert.equal(await harnessText(page, 'status'), 'M\u200b', 'A4: the intentional repeat did not speak after the region emptied');
      await page.clock.fastForward(11000);
      await send(page, [node('a9', 'status', 'S')], ['a9']);
      await send(page, [node('a9', 'status', 'S'), node('a10', 'status', 'S')], ['a9', 'a10']);
      assert.equal(await harnessText(page, 'status'), 'S\u200b', 'A4: the second node did not change a region holding the same words');
      await page.clock.fastForward(11000);
    });
    await scenario('A5 two regions, two timers', async () => {
      await send(page, [node('a11', 'status', 'S'), node('a12', 'alert', 'E')], ['a11', 'a12']);
      await page.clock.fastForward(5000);
      await send(page, [node('a11', 'status', 'S'), node('a12', 'alert', 'E'), node('a13', 'alert', 'E2')], ['a11', 'a12', 'a13']);
      await page.clock.fastForward(6000);
      assert.equal(await harnessText(page, 'status'), '', 'A5: the status line outlived its own timer');
      assert.equal(await harnessText(page, 'alert'), 'E2', 'A5: a status write reset the alert timer');
      await page.clock.fastForward(5000);
      assert.equal(await harnessText(page, 'alert'), '', 'A5: the alert line never expired');
    });
    await scenario('A6 a node that leaves the tree is forgotten', async () => {
      await send(page, [node('a14', 'status', 'G')], ['a14']);
      await page.clock.fastForward(11000);
      await send(page, [], []);
      await send(page, [node('a14', 'status', 'G')], ['a14']);
      assert.equal(await harnessText(page, 'status'), 'G', 'A6: a returning node was not forgotten');
    });
    await scenario('A7 a role change with the same words still speaks', async () => {
      await send(page, [node('a15', 'status', 'P')], ['a15']);
      await send(page, [node('a15', 'alert', 'P')], ['a15']);
      assert.equal(await harnessText(page, 'alert'), 'P', 'A7: the promoted node was suppressed');
      assert.equal(await harnessText(page, 'status'), 'P', 'A7: the promotion disturbed the status region');
    });
    await scenario('A8 a visible note mirrors once, in a dialog too, and leaves with it', async () => {
      await send(page, [node('a16', 'status', 'V', { rect: [3, 4, 50, 12] })], ['a16']);
      const ns = await leaves(page, 'V');
      assert.ok(ns && ns.length === 1, 'A8: the visible note is not mirrored exactly once');
      assert.ok(ns[0].role === null && ns[0].live === null, 'A8: the mirror carries a role or live');
      assert.ok(ns[0].left !== '' && ns[0].w > 0, 'A8: the mirror has no place');
      await send(page, [node('a16', 'status', 'V', { rect: [3, 4, 50, 12] }), node('a17', 'status', 'N')], ['a16', 'a17']);
      assert.equal(await harnessText(page, 'status'), 'N', 'A8: the announcer never reached the region');
      assert.equal((await leaves(page, 'N') || []).length, 0, 'A8: the announcer was mirrored into the tree');
      await send(page, [node('a18', 'dialog', 'Wait', { modal: true, children: ['a19'] }), node('a19', 'status', 'D', { rect: [10, 10, 40, 12] })], ['a18']);
      const inDialog = await leaves(page, 'D', '#studio-tree [role="dialog"]');
      assert.ok(inDialog && inDialog.length === 1, 'A8: the note in the dialog is not mirrored once inside it');
      await send(page, [node('a17', 'status', 'N')], ['a17']);
      assert.equal((await leaves(page, 'V') || []).length, 0, 'A8: the mirror outlived its note');
      assert.equal((await leaves(page, 'D') || []).length, 0, 'A8: the dialog mirror outlived its note');
    });
  } finally { await context.close(); }
}

async function phaseB(browser, only) {
  // Primary fails (en): after expiry the reason is still readable once beside Retry.
  if (!only || only === 'primary') await scenario('primary-fails/en', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'en', 'panel=primary', [hold], async page => {
      await until(() => hold.opened(), 60000, 'the module was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.en.diagram), 'the loading line never reached the region');
      await until(async () => (await leaves(page, words.en.diagram) || []).length === 1, 15000, 'the loading note is not mirrored once');
      hold.state.fail = true;
      hold.release();
      await untilWrite(page, 'alert', ws => ws.some(t => t.includes(words.en.diagramFailed)), 'the failure was never written');
      await untilWrite(page, 'alert', ws => ws.length > 0 && ws[ws.length - 1] === '', 'the failure line never left the region');
      const ns = await leaves(page, words.en.diagramFailed);
      assert.ok(ns && ns.length === 1, 'the reason is not readable exactly once after expiry');
      assert.ok(ns[0].role === null && ns[0].live === null, 'the mirror carries a live role');
      assert.ok(ns[0].w > 0 && ns[0].h > 0, 'the reason has no place');
      assert.ok(near(ns[0], await buttonRect(page, words.en.retry)), 'the reason is not beside Retry');
      await until(() => panelOpen(page, panelTitle('primary', 'en')), 15000, 'the panel closed by itself');
    });
  });
  // Loading note (it): still readable after expiry while the request is STILL held.
  if (!only || only === 'loading') await scenario('loading-held/it', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'it', 'panel=primary', [hold], async page => {
      await until(() => hold.opened(), 60000, 'the module was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.it.diagram), 'the loading line never reached the region');
      await until(async () => (await leaves(page, words.it.diagram) || []).length === 1, 15000, 'the loading note is not mirrored once');
      await untilWrite(page, 'status', ws => ws.length > 0 && ws[ws.length - 1] === '', 'the loading line never left the region');
      const ns = await leaves(page, words.it.diagram);
      assert.ok(ns && ns.length === 1, 'the loading note is not readable once after expiry');
      assert.ok(ns[0].w > 0 && ns[0].h > 0, 'the loading note lost its place');
      assert.ok(!hold.state.released, 'the request was not still held');
      hold.release();
      await until(async () => (await leaves(page, words.it.diagram) || []).length === 0, 15000, 'the note never left the tree');
    });
  });
  // Colours dialog (en): the note mirrors inside the dialog and stays readable after expiry while held.
  if (!only || only === 'colours') await scenario('colours-dialog/en', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'en', 'panel=colours', [], async page => {
      await until(() => panelOpen(page, panelTitle('colours', 'en')), 15000, 'the colours panel is not open');
      await page.route(hold.pattern, hold.handler); // opening Colours does not fetch; the well click does
      const clicked = await page.evaluate(ps => {
        const b = [...document.querySelectorAll('#studio-tree button, #studio-tree [role="button"]')].find(e => ps.some(p => (e.getAttribute('aria-label') || '').startsWith(p)));
        if (!b) return false;
        b.click();
        return true;
      }, choosePrefixes('en'));
      assert.ok(clicked, 'no colour well button in the tree');
      await until(() => hold.opened(), 60000, 'the module was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.en.diagram), 'the wait never reached the region');
      await until(() => page.evaluate(() => !!document.querySelector('#studio-tree [role="dialog"]')), 15000, 'no dialog');
      await until(async () => (await leaves(page, words.en.diagram, '#studio-tree [role="dialog"]') || []).length === 1, 15000, 'the note in the dialog is not mirrored once');
      await untilWrite(page, 'status', ws => ws.length > 0 && ws[ws.length - 1] === '', 'the wait line never left the region');
      const ns = await leaves(page, words.en.diagram, '#studio-tree [role="dialog"]');
      assert.ok(ns && ns.length === 1 && ns[0].w > 0 && ns[0].h > 0, 'the dialog note is not readable once with its place after expiry');
      assert.ok(!hold.state.released, 'the request was not still held');
      hold.release();
      await until(async () => (await leaves(page, words.en.diagram) || []).length === 0, 15000, 'the note never left the tree');
    });
  });
  // Closed while loading (it): panel and note leave, closing writes nothing, expiry is recorded later.
  if (!only || only === 'closed') await scenario('closed-while-loading/it', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'it', 'panel=cut_list', [hold], async page => {
      await until(() => hold.opened(), 60000, 'the module was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.it.workshop), 'the loading line never reached the region');
      await until(async () => (await leaves(page, words.it.workshop) || []).length === 1, 15000, 'the loading note is not mirrored once');
      const before = (await writes(page, 'status')).length;
      await closePanel(page);
      await until(async () => !(await panelOpen(page, panelTitle('cut_list', 'it'))), 15000, 'the panel is still open after close');
      await until(async () => (await leaves(page, words.it.workshop) || []).length === 0, 15000, 'the note never left the tree');
      assert.equal((await writes(page, 'status')).length, before, 'closing wrote to the region');
      await untilWrite(page, 'status', ws => ws.length > before && ws[ws.length - 1] === '', 'the line never left the region');
    });
  });
  // Retry (en): the answer is held until loading was seen, then aborted; the failure is written again after the region emptied.
  if (!only || only === 'retry') await scenario('retry/en', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'en', 'panel=cut_list', [hold], async page => {
      hold.state.fail = true;
      await until(() => hold.opened(), 60000, 'the module was never requested');
      hold.release();
      await untilWrite(page, 'alert', ws => ws.some(t => t.includes(words.en.workshopFailed)), 'the first failure was never written');
      await untilWrite(page, 'alert', ws => ws.length > 0 && ws[ws.length - 1] === '', 'the first failure never left the region');
      const before = (await writes(page, 'status')).length;
      hold.state.holdAnswer = true;
      await page.getByRole('button', { name: words.en.retry }).first().evaluate(e => e.click());
      await untilWrite(page, 'status', ws => ws.length > before && ws.slice(before).some(t => t.includes(words.en.workshop)), 'the retry never showed loading');
      hold.answer();
      await untilWrite(page, 'alert', ws => { const e = ws.indexOf(''); return e >= 0 && ws.slice(e + 1).some(t => t.includes(words.en.workshopFailed)); }, 'the repeat was not written after the region emptied');
    });
  });
  // Language change (it to en): the document language changes, the waiting line is not rewritten, expiry is recorded after close.
  if (!only || only === 'lang') await scenario('language-change', async () => {
    const hold = holdRoute(moduleUrl);
    await withPage(browser, 'it', 'panel=cut_list', [hold], async page => {
      await until(() => hold.opened(), 60000, 'the module was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.it.workshop), 'the loading line never reached the region');
      assert.equal(await docLang(page), 'it', 'the document did not start in Italian');
      await page.keyboard.press('ControlOrMeta+,');
      await page.waitForFunction(() => document.querySelector('#studio-tree [role=dialog]'), null, { timeout: 15000 });
      await page.locator('#studio-tree [aria-label="Italiano"]').first().evaluate(e => e.click());
      await page.waitForTimeout(500);
      await page.locator('#studio-tree [aria-label="English"]').first().evaluate(e => e.click());
      await page.waitForTimeout(500);
      await page.keyboard.press('Escape');
      await until(async () => (await docLang(page)) === 'en', 15000, 'the document language did not change');
      const ws = await writes(page, 'status');
      assert.ok(ws.every(t => !t.includes(words.en.workshop)), 'the switch rewrote the waiting line');
      const now = await region(page, 'status');
      assert.ok(now.found && now.text.includes(words.it.workshop), 'the switch cleared the waiting line');
      await closePanel(page);
      await until(async () => !(await panelOpen(page, panelTitle('cut_list', 'en'))), 15000, 'the panel is still open after close');
      await untilWrite(page, 'status', ws2 => ws2.length > 0 && ws2[ws2.length - 1] === '', 'the old-language line never left the region');
    });
  });
  // Drivetrain (en): a successful answer makes the module really ready.
  if (!only || only === 'drive') await scenario('drivetrain-ready/en', async () => {
    const data = holdRoute(dataUrl);
    await withPage(browser, 'en', '', [data], async page => {
      await openCommand(page, 'drive_wizard');
      await until(() => data.opened(), 60000, 'the drive data was never requested');
      const r = await region(page, 'status');
      assert.ok(r.found && r.text.includes(words.en.drive), 'the wait never reached the region');
      assert.equal(await page.evaluate(() => !!document.querySelector('#studio-tree [role="dialog"]')), true, 'the panel is not open');
      const responded = page.waitForResponse(r2 => dataUrl.test(r2.url()), { timeout: 30000 });
      data.release();
      const resp = await responded;
      assert.equal(resp.status(), 200, 'the answer was not successful');
      await until(() => page.evaluate(() => !!document.querySelector('#studio-tree [aria-label="Chain"]')), 30000, "the configurator never offered the data's own choices");
    });
  });
}

(async () => {
  const browser = await chromium.launch();
  try {
    const html = await (await fetch(base + 'index.html')).text();
    const m = html.match(/import\(".\/a\/([0-9a-f]+)\/bikecraft\.js"\)/);
    assert.ok(m, 'gate: index.html does not name the fingerprinted module directory');
    if (!only || only === 'A') await phaseA(browser, `${base}a/${m[1]}/a11y-bridge.js`);
    if (only !== 'A') await phaseB(browser, only);
  } finally { await browser.close(); }
  if (!ran) { console.error('no case ran'); process.exit(2); }
  if (failures.length) {
    console.log('FAILED', failures.length, 'scenarios:', failures.join(', '));
    process.exit(1);
  }
  console.log('ALL SCENARIOS PASSED');
})().catch(e => { console.error(e); process.exit(1); });
