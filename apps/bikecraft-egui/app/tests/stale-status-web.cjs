// Run against a staged preview with NODE_PATH pointing to Playwright:
//   NODE_PATH=<playwright>/node_modules node app/tests/stale-status-web.cjs http://127.0.0.1:8796/
// The tracked web gate (scripts/release_online.py, next to egui_drive_data_gate.cjs)
// runs the same file against the local release server.
//
// A spoken line leaves its hidden live region a fixed time (10 s) after it was
// written, whoever wrote it: the regions are there to speak, not to be read
// later, and what is true stands in the mirrored tree. A node speaks only when
// its label changed since its own last write, so a node resent after scrolling
// or resizing stays silent once the region has emptied; an empty label writes
// nothing; a node that leaves the tree is forgotten.
//
// Phase A drives the bridge module directly under a faked clock (no sleeps):
// expiry, empty labels, resent nodes, intentional repeats (U+200B), the same
// message from a second node, a newer write resetting the timer, independent
// regions, forgotten nodes, a modal dialog and slowed (paused) timers.
// Phase B runs the real app in English and Italian: slow, failed, retry,
// ready, closed while loading, two panels one after the other, a language
// change, a toast and an intentional repeat after the region had emptied.
// Every wait is a polling gate that fails by a named assertion; on main the
// expiry gates fail by name. Failures collect; the exit code is non-zero when
// any scenario failed. ONLY=<name> runs one group.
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

// The bridge's regions are the id-less [role=status]/[role=alert] divs appended to
// body: #bikecraft-drivetrain-status and #loading carry ids, and the mirrored tree
// never renders status/alert nodes. Read the right region, never the first match.
const regionText = (page, role) => page.evaluate(r => {
  const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
  return el ? el.textContent : '';
}, role);

const regionHas = (page, role, text, timeout = 30000) => page.waitForFunction(([r, t]) => {
  const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
  return (el ? el.textContent : '').includes(t);
}, [role, text], { timeout, polling: 100 });

const regionEmpty = (page, role, timeout = 15000) => page.waitForFunction(r => {
  const el = [...document.querySelectorAll('[role="' + r + '"]')].filter(e => !e.id)[0];
  return (el ? el.textContent : '') === '';
}, role, { timeout, polling: 100 });

// Gates that fail by a named assertion instead of a bare timeout.
async function expectHas(page, role, text, name, timeout = 30000) {
  try {
    await regionHas(page, role, text, timeout);
  } catch {
    assert.fail(`${name}: "${text}" never reached the ${role} region (it holds "${await regionText(page, role)}")`);
  }
}

async function expectEmpties(page, role, name, timeout = 15000) {
  try {
    await regionEmpty(page, role, timeout);
  } catch {
    assert.fail(`${name}: the line never left the ${role} region (it still holds "${await regionText(page, role)}")`);
  }
}

const moduleReady = page =>
  page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0, null, { timeout: 30000 });

async function open(browser, lang, query, route) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 }, acceptDownloads: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  if (route) await page.route(route.pattern, route.handler);
  await page.goto(`${base}?screen=work&lang=${lang}&${query}`);
  await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
  return { context, page, errors };
}

const delay = ms => async route => { await new Promise(r => setTimeout(r, ms)); await route.continue(); };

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

const failures = [];
async function scenario(name, fn) {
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
      await send(page, [node('n1', 'status', 'Hello')], ['n1']);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the write never reached the region');
      await page.clock.fastForward(9500);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A1: the line left before its time (9.5 s)');
      await page.clock.fastForward(1500);
      assert.equal(await harnessText(page, 'status'), '', 'A1: the line never left the region (11 s)');
    });

    await scenario('A2 empty label writes nothing and starts no timer', async () => {
      // n1 is re-sent with its old label: silent too (the region has emptied).
      await send(page, [node('n1', 'status', 'Hello'), node('n2', 'status', '')], ['n1', 'n2']);
      assert.equal(await harnessText(page, 'status'), '', 'A2: an empty label or a resent node wrote into the emptied region');
      await page.clock.fastForward(20000);
      assert.equal(await harnessText(page, 'status'), '', 'A2: an empty label started a timer');
    });

    await scenario('A3 a resent node (new rect, same label) stays silent after the region emptied', async () => {
      await send(page, [node('n1', 'status', 'Hello', { rect: [1, 2, 30, 10] })], ['n1']);
      assert.equal(await harnessText(page, 'status'), '', 'A3: a resent node spoke again after the region had emptied');
    });

    await scenario('A4 an intentional repeat (U+200B) speaks again after the region emptied', async () => {
      await send(page, [node('n1', 'status', 'Hello\u200b')], ['n1']);
      assert.equal(await harnessText(page, 'status'), 'Hello\u200b', 'A4: the U+200B repeat did not speak after the region had emptied');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A4: the repeated line never expired');
    });

    await scenario('A5 the same message from a second node speaks after the region emptied', async () => {
      await send(page, [node('n1', 'status', 'Hello\u200b'), node('n5', 'status', 'Hello')], ['n1', 'n5']);
      assert.equal(await harnessText(page, 'status'), 'Hello', 'A5: the same message from a second node did not speak');
      await page.clock.fastForward(11000);
    });

    await scenario('A6 a newer write resets the timer and gets its full time', async () => {
      await send(page, [node('n6', 'status', 'A')], ['n6']);
      assert.equal(await harnessText(page, 'status'), 'A', 'A6: the first write never reached the region');
      await page.clock.fastForward(9000);
      await send(page, [node('n6', 'status', 'A'), node('n7', 'status', 'B')], ['n6', 'n7']);
      assert.equal(await harnessText(page, 'status'), 'B', 'A6: the newer write never reached the region');
      await page.clock.fastForward(1500); // 10.5 s: the older timer would have fired at 10 s
      assert.equal(await harnessText(page, 'status'), 'B', 'A6: the older timer fired early; the newer write lost its full time');
      await page.clock.fastForward(9000); // 19.5 s
      assert.equal(await harnessText(page, 'status'), '', 'A6: the newer write never expired');
    });

    await scenario('A7 the two regions keep independent timers', async () => {
      await send(page, [node('n8', 'status', 'S'), node('n9', 'alert', 'E')], ['n8', 'n9']);
      await page.clock.fastForward(5000);
      await send(page, [node('n8', 'status', 'S'), node('n9', 'alert', 'E'), node('n10', 'alert', 'E2')], ['n8', 'n9', 'n10']);
      await page.clock.fastForward(6000); // 11 s: the status timer (10 s) has fired
      assert.equal(await harnessText(page, 'status'), '', 'A7: the status line outlived its own timer');
      assert.equal(await harnessText(page, 'alert'), 'E2', 'A7: a status write reset the alert timer');
      await page.clock.fastForward(5000); // 16 s: the alert timer (reset at 5 s) has fired
      assert.equal(await harnessText(page, 'alert'), '', 'A7: the alert line never expired');
    });

    await scenario('A8 a node that leaves the tree is forgotten', async () => {
      await send(page, [node('n11', 'status', 'G')], ['n11']);
      assert.equal(await harnessText(page, 'status'), 'G', 'A8: the write never reached the region');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A8: the line never expired');
      await send(page, [], []); // the node leaves the tree
      await send(page, [node('n11', 'status', 'G')], ['n11']); // and returns with the same label
      assert.equal(await harnessText(page, 'status'), 'G', 'A8: a returning node was not forgotten; its old label suppressed the new write');
    });

    await scenario('A9 a write while a modal dialog is open still reaches the region', async () => {
      await send(page, [node('dlg', 'dialog', 'Wait', { modal: true }), node('n12', 'status', 'M')], ['dlg', 'n12']);
      assert.equal(await harnessText(page, 'status'), 'M', 'A9: a write under a modal dialog never reached the region');
    });

    await scenario('A10 slowed timers (hidden tab): the line stays, never clears early', async () => {
      await send(page, [node('n13', 'status', 'T')], ['n13']);
      assert.equal(await harnessText(page, 'status'), 'T', 'A10: the write never reached the region');
      // The clock is paused: real time passes but no page timer can fire — the
      // model of a hidden tab whose timers are throttled.
      await new Promise(r => setTimeout(r, 1500));
      assert.equal(await harnessText(page, 'status'), 'T', 'A10: the line cleared while timers were slowed');
      await page.clock.fastForward(11000);
      assert.equal(await harnessText(page, 'status'), '', 'A10: the line never left once timers ran again');
    });
  } finally {
    await context.close();
  }
}

(async () => {
  const browser = await chromium.launch();
  const only = process.env.ONLY || '';
  try {
    // The bridge's address inside the staged preview, from index.html's import.
    const html = await (await fetch(base + 'index.html')).text();
    const m = html.match(/import\(".\/a\/([0-9a-f]+)\/bikecraft\.js"\)/);
    assert.ok(m, 'gate: index.html does not name the fingerprinted module directory');
    if (!only || only === 'A') await phaseA(browser, `${base}a/${m[1]}/a11y-bridge.js`);

    for (const lang of ['en', 'it']) {
      const w = words[lang];
      const tag = s => `${s}/${lang}`;

      // Slow module, then ready: the wait line is said and leaves when its time
      // is up. cut_list speaks through the shared announcement nodes, primary
      // through its wait note's own live node.
      if (!only || only === 'slow') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`slow-ready-${panel}`), async () => {
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, { pattern: moduleUrl, handler: delay(2500) });
            try {
              await expectHas(page, 'status', word, tag(`slow-ready-${panel}`));
              await moduleReady(page);
              await expectEmpties(page, 'status', tag(`slow-ready-${panel}: the wait line stays after ready`));
              assert.deepEqual(errors, [], tag(`slow-ready-${panel}: page errors`));
            } finally { await context.close(); }
          });
        }
      }

      // Failed, then retry, then ready: the failure is said, and both lines
      // leave when their time is up.
      if (!only || only === 'failed') {
        await scenario(tag('failed-retry-ready'), async () => {
          let fail = true;
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', {
            pattern: moduleUrl,
            handler: async route => { await new Promise(r => setTimeout(r, 700)); if (fail) await route.abort('failed'); else await route.continue(); },
          });
          try {
            await expectHas(page, 'status', w.workshop, tag('failed-retry-ready: loading'));
            await expectHas(page, 'alert', w.workshopFailed, tag('failed-retry-ready: failure'));
            fail = false;
            await page.getByRole('button', { name: w.retry }).first().evaluate(e => e.click());
            await moduleReady(page);
            await expectEmpties(page, 'alert', tag('failed-retry-ready: the failure stays after ready'));
            await expectEmpties(page, 'status', tag('failed-retry-ready: the wait line stays after ready'));
            assert.deepEqual(errors, [], tag('failed-retry-ready: page errors'));
          } finally { await context.close(); }
        });
      }

      // Closed while loading: the wait line leaves when its time is up.
      if (!only || only === 'closed') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`closed-while-loading-${panel}`), async () => {
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, { pattern: moduleUrl, handler: delay(8000) });
            try {
              await expectHas(page, 'status', word, tag(`closed-while-loading-${panel}`));
              await closePanel(page);
              await expectEmpties(page, 'status', tag(`closed-while-loading-${panel}: the wait line stays after close`));
              assert.deepEqual(errors, [], tag(`closed-while-loading-${panel}: page errors`));
            } finally { await context.close(); }
          });
        }
      }

      // Two panels one after the other: each line leaves; the first does not return.
      if (!only || only === 'two') {
        await scenario(tag('two-panels'), async () => {
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', { pattern: moduleUrl, handler: delay(2500) });
          try {
            await expectHas(page, 'status', w.workshop, tag('two-panels: first panel'));
            await moduleReady(page);
            await expectEmpties(page, 'status', tag('two-panels: the first panel\'s line stays'));
            await closePanel(page);
            await page.route(dataUrl, delay(2500));
            await openCommand(page, 'drive_wizard');
            await expectHas(page, 'status', w.drive, tag('two-panels: second panel'));
            await page.waitForResponse(r => dataUrl.test(r.url()), { timeout: 30000 }).catch(() => {});
            await expectEmpties(page, 'status', tag('two-panels: the second panel\'s line stays'), 20000);
            assert.ok(!(await regionText(page, 'status')).includes(w.workshop), tag('two-panels: the first panel\'s line came back'));
            assert.deepEqual(errors, [], tag('two-panels: page errors'));
          } finally { await context.close(); }
        });
      }

      // A toast belongs to no panel: it still reaches the region, and leaves too.
      if (!only || only === 'toast') {
        await scenario(tag('toast'), async () => {
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', { pattern: moduleUrl, handler: delay(2500) });
          try {
            await expectHas(page, 'status', w.workshop, tag('toast: waiting'));
            await moduleReady(page);
            await expectEmpties(page, 'status', tag('toast: the wait line stays'));
            const [download] = await Promise.all([page.waitForEvent('download', { timeout: 20000 }), page.keyboard.press('Meta+s')]);
            assert.ok(download, tag('toast: no download'));
            await expectHas(page, 'status', w.saved, tag('toast: the toast never reached the region'), 15000);
            await expectEmpties(page, 'status', tag('toast: the toast line stays'));
            assert.deepEqual(errors, [], tag('toast: page errors'));
          } finally { await context.close(); }
        });
      }

      // An intentional repeat (U+200B) speaks again after the region emptied.
      if (!only || only === 'repeat') {
        await scenario(tag('repeat-after-expiry'), async () => {
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', {
            pattern: moduleUrl,
            handler: async route => { await new Promise(r => setTimeout(r, 700)); await route.abort('failed'); },
          });
          try {
            await expectHas(page, 'alert', w.workshopFailed, tag('repeat-after-expiry: first failure'));
            await expectEmpties(page, 'alert', tag('repeat-after-expiry: the first failure never left'));
            await page.getByRole('button', { name: w.retry }).first().evaluate(e => e.click());
            await expectHas(page, 'alert', w.workshopFailed, tag('repeat-after-expiry: the repeat did not speak after the region had emptied'), 15000);
            assert.deepEqual(errors, [], tag('repeat-after-expiry: page errors'));
          } finally { await context.close(); }
        });
      }
    }

    // Language change while a panel waits: the old words are not re-spoken, and
    // the line still leaves when its time is up.
    if (!only || only === 'lang') {
      await scenario('language-change', async () => {
        const w = words.it;
        const { context, page, errors } = await open(browser, 'it', 'panel=cut_list', { pattern: moduleUrl, handler: delay(15000) });
        try {
          await expectHas(page, 'status', w.workshop, 'language-change: waiting');
          await page.keyboard.press('Meta+,');
          await page.waitForFunction(() => document.querySelector('#studio-tree [role=dialog]'), null, { timeout: 15000 });
          await page.locator('#studio-tree [aria-label="Italiano"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.locator('#studio-tree [aria-label="English"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.keyboard.press('Escape');
          assert.ok((await regionText(page, 'status')).includes(w.workshop), 'language-change: the switch re-wrote or cleared the waiting line');
          await closePanel(page);
          await expectEmpties(page, 'status', 'language-change: the old-language line stays after close');
          assert.deepEqual(errors, [], 'language-change: page errors');
        } finally { await context.close(); }
      });
    }
  } finally {
    await browser.close();
  }
  if (failures.length) {
    console.log('FAILED', failures.length, 'scenarios:', failures.join(', '));
    process.exit(1);
  }
  console.log('ALL SCENARIOS PASSED');
})().catch(e => { console.error(e); process.exit(1); });
