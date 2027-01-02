// Run against a staged preview with NODE_PATH pointing to Playwright:
//   node app/tests/stale-status-web.cjs http://127.0.0.1:8796/
// A deferred panel's wait line belongs to that panel: when the panel closes,
// becomes ready or fails, the line leaves the hidden live region or is
// replaced by the new state; clearing says nothing new. Short messages that
// belong to no panel (toasts) keep today's behaviour.
//
// Two paths reach the regions and both are exercised: the shared announcement
// nodes (workshop panel, ?panel=cut_list) and the wait note's own live node
// (primary panel, ?panel=primary). Every scenario runs; failures collect and
// the exit code is non-zero when any failed.
const assert = require('node:assert/strict');
const { chromium } = require('playwright');

const base = process.argv[2] || 'http://127.0.0.1:8796/';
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

const region = (page, role) => page.evaluate(r => document.querySelector(`[role=${r}]`)?.textContent || '', role);
const status = page => region(page, 'status');
const alert = page => region(page, 'alert');
const regionHas = (page, role, text, timeout = 30000) =>
  page.waitForFunction(([r, t]) => (document.querySelector(`[role=${r}]`)?.textContent || '').includes(t), [role, text], { timeout });
const settled = page => page.waitForTimeout(1200);
const moduleReady = page =>
  page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0, null, { timeout: 30000 });

async function open(browser, lang, query, route) {
  const context = await browser.newContext({ viewport: { width: 1650, height: 962 } });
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
    console.log('ok', name);
  } catch (e) {
    failures.push(name);
    console.log('FAIL', name, String(e && e.message || e).split('\n')[0]);
  }
}

(async () => {
  const browser = await chromium.launch({ args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const only = process.env.ONLY || '';
  try {
    for (const lang of ['en', 'it']) {
      const w = words[lang];
      const tag = s => `${s}/${lang}`;

      // Slow module, then ready: the wait line is said, and leaves when the
      // panel is ready. cut_list speaks through the shared announcement nodes,
      // primary through its wait note's own live node.
      if (!only || only === 'slow') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`slow-ready-${panel}`), async () => {
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, { pattern: moduleUrl, handler: delay(2500) });
            try {
              await regionHas(page, 'status', word);
              await moduleReady(page);
              await settled(page);
              const said = await status(page);
              assert.ok(!said.includes(word), `the wait line stays in the region after ready: ${said}`);
              assert.deepEqual(errors, []);
            } finally { await context.close(); }
          });
        }
      }

      // Failed, then retry, then ready: the failure replaces the wait line, stays
      // while on screen, and leaves when the panel is ready.
      if (!only || only === 'failed') {
        for (const [panel, word, failed] of [['cut_list', w.workshop, w.workshopFailed], ['primary', w.diagram, w.diagramFailed]]) {
          await scenario(tag(`failed-retry-ready-${panel}`), async () => {
            let fail = true;
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, {
              pattern: moduleUrl,
              handler: async route => { await new Promise(r => setTimeout(r, 700)); if (fail) await route.abort('failed'); else await route.continue(); },
            });
            try {
              await regionHas(page, 'status', word);
              await regionHas(page, 'alert', failed);
              const saidStatus = await status(page);
              assert.ok(!saidStatus.includes(word), `the loading line stays beside the failure: ${saidStatus}`);
              await page.waitForTimeout(800);
              assert.ok((await alert(page)).includes(failed), 'the failure left while still on screen');
              fail = false;
              await page.getByRole('button', { name: w.retry }).first().evaluate(e => e.click());
              await moduleReady(page);
              await settled(page);
              const saidAlert = await alert(page);
              assert.ok(!saidAlert.includes(failed), `the failure stays in the region after ready: ${saidAlert}`);
              const saidStatus2 = await status(page);
              assert.ok(!saidStatus2.includes(word), `the wait line stays in the region after ready: ${saidStatus2}`);
              assert.deepEqual(errors, []);
            } finally { await context.close(); }
          });
        }
      }

      // Closed while loading: the wait line leaves with the panel.
      if (!only || only === 'closed') {
        for (const [panel, word] of [['cut_list', w.workshop], ['primary', w.diagram]]) {
          await scenario(tag(`closed-while-loading-${panel}`), async () => {
            const { context, page, errors } = await open(browser, lang, `panel=${panel}`, { pattern: moduleUrl, handler: delay(8000) });
            try {
              await regionHas(page, 'status', word);
              await closePanel(page);
              await settled(page);
              const said = await status(page);
              assert.ok(!said.includes(word), `the wait line stays in the region after close: ${said}`);
              assert.deepEqual(errors, []);
            } finally { await context.close(); }
          });
        }
      }

      // Two panels one after the other: each takes its own line, and neither stays.
      if (!only || only === 'two') {
        await scenario(tag('two-panels'), async () => {
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', {
            pattern: moduleUrl, handler: delay(2500),
          });
          try {
            await page.route(dataUrl, delay(2500));
            await regionHas(page, 'status', w.workshop);
            await moduleReady(page);
            await settled(page);
            const first = await status(page);
            assert.ok(!first.includes(w.workshop), `the first panel's line stays: ${first}`);
            await closePanel(page);
            await openCommand(page, 'drive_wizard');
            await regionHas(page, 'status', w.drive);
            await settled(page);
            assert.ok((await status(page)).includes(w.drive), "the second panel's line never came");
            await page.waitForResponse(r => dataUrl.test(r.url()), { timeout: 30000 }).catch(() => {});
            await page.waitForTimeout(3500);
            const second = await status(page);
            assert.ok(!second.includes(w.drive), `the second panel's line stays after ready: ${second}`);
            assert.ok(!second.includes(w.workshop), `the first panel's line came back: ${second}`);
            assert.deepEqual(errors, []);
          } finally { await context.close(); }
        });
      }

      // A toast belongs to no panel: it still reaches the region and stays.
      if (!only || only === 'toast') {
        await scenario(tag('toast-keeps-behaviour'), async () => {
          const { context, page, errors } = await open(browser, lang, 'panel=cut_list', { pattern: moduleUrl, handler: delay(2500) });
          try {
            await regionHas(page, 'status', w.workshop);
            await moduleReady(page);
            await settled(page);
            const [download] = await Promise.all([page.waitForEvent('download', { timeout: 20000 }), page.keyboard.press('Meta+s')]);
            assert.ok(download, 'no download');
            await regionHas(page, 'status', w.saved, 15000);
            assert.deepEqual(errors, []);
          } finally { await context.close(); }
        });
      }
    }

    // Language change while a panel waits: the ownership survives the reword,
    // and closing the panel still clears the region in both languages.
    if (!only || only === 'lang') {
      await scenario('language-change', async () => {
        const w = words.it, en = words.en;
        const { context, page, errors } = await open(browser, 'it', 'panel=cut_list', { pattern: moduleUrl, handler: delay(9000) });
        try {
          await regionHas(page, 'status', w.workshop);
          await page.keyboard.press('Meta+,');
          await page.waitForFunction(() => document.querySelector('#studio-tree [role=dialog]'), null, { timeout: 15000 });
          await page.locator('#studio-tree [aria-label="Italiano"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.locator('#studio-tree [aria-label="English"]').first().evaluate(e => e.click());
          await page.waitForTimeout(500);
          await page.keyboard.press('Escape');
          await page.waitForTimeout(1500);
          await closePanel(page);
          await settled(page);
          const after = await status(page);
          assert.ok(!after.includes(w.workshop) && !after.includes(en.workshop), `a wait line stays after close: ${after}`);
          assert.deepEqual(errors, []);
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
