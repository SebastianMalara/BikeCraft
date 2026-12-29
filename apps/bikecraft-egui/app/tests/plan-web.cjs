// The chainstay plan view (#269) loads on first use, with My parts' second
// module (app/src/workspace/plan_door.rs). This checks that the module is not
// requested at startup nor by the chainstay panel's side view, that choosing the
// plan view loads it once, that dragging a bend there changes it (the drag ends
// through the door), and that a failed download shows a note with Try again
// in the canvas and the stay panel. Positions are in the 1650 × 962 window. Serve build-web.sh's
// web-dist, then run with NODE_PATH pointing to Playwright:
//   node app/tests/plan-web.cjs http://127.0.0.1:8796/ [screenshot-dir]
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium } = require('playwright');

const base = process.argv[2] || 'http://127.0.0.1:8796/';
const shots = process.argv[3];
const lazy = /\/parts\/bikecraft_parts_bg\.[0-9a-f]+\.wasm$/;
const shell = Object.assign({}, ...['shell', 'shell-telaio', 'shell-componenti'].map(f => require('../assets/i18n/' + f + '.json')));
shell.open = Object.fromEntries(Object.entries(shell.open).map(([k, v]) => [k, v.replace(/…$/, '')]));

async function run(browser, lang, fail) {
  const t = key => shell[key][lang];
  const page = await browser.newPage({ viewport: { width: 1650, height: 962 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const requests = [];
  page.on('request', r => lazy.test(new URL(r.url()).pathname) && requests.push(r.url()));
  let blocked = fail;
  await page.route(lazy, async route => {
    if (blocked) {
      await new Promise(resolve => setTimeout(resolve, 800));
      await route.abort();
    } else await route.continue();
  });
  const click = locator => locator.first().evaluate(el => el.click());
  const button = key => page.getByRole('button', { name: t(key), exact: true });
  const radio = key => page.getByRole('radio', { name: t(key), exact: true });
  const snap = name => shots && page.screenshot({ path: path.join(shots, `269-lazy-${lang}-${name}.png`) });
  const url = new URL(base);
  url.search = new URLSearchParams({ lang, theme: 'light', screen: 'home' });
  await page.goto(url.href);
  await page.waitForFunction(() => window.bikecraftFirstFrame && !document.getElementById('loading'));
  // A project with two tubular stays, so the plan draws them and a bend.
  const [chooser] = await Promise.all([page.waitForEvent('filechooser'), click(button('open'))]);
  await chooser.setFiles(path.resolve(__dirname, '../../../../tests/fixtures/rear_clearance_assumed_29.json'));
  await click(page.getByRole('tab', { name: t('tab.tubi'), exact: true }));
  await click(button('cmd.chainstays'));
  await click(button('plan.add'));
  await radio('plan.side').waitFor();
  await page.waitForTimeout(500);
  assert.deepEqual(requests, [], 'no module request at startup or in the side view');
  await click(radio('plan.plan'));
  if (fail) {
    // The note says why, and Try again (My parts' button text) loads it.
    const retry = button('parts.retry');
    await page.waitForFunction(text => document.querySelector('[role=status]')?.textContent.includes(text), t('plan.loading'));
    await page.waitForFunction(label => [...document.querySelectorAll('#studio-tree button[aria-describedby]')]
      .some(el => (el.getAttribute('aria-label') || el.textContent) === label), t('parts.retry'));
    await page.waitForFunction(text => document.querySelector('[role=alert]')?.textContent.includes(text), t('plan.loadFailed'));
    const active = await page.waitForFunction(text => {
      const canvas = document.querySelector('canvas');
      const active = document.getElementById(canvas?.getAttribute('aria-activedescendant'));
      return active?.getAttribute('aria-label') === text && active.id;
    }, t('parts.retry'));
    await page.locator(`[aria-label="${t('plan.loadFailed')}"], :text-is("${t('plan.loadFailed')}")`).first().waitFor({ state: 'attached' });
    await snap('failed');
    blocked = false;
    await click(retry.and(page.locator(`#${await active.jsonValue()}`)));
    await retry.first().waitFor({ state: 'detached' });
  }
  await page.waitForFunction(() => performance.getEntriesByName('bikecraft-parts-module').length > 0);
  await page.waitForTimeout(800);
  await snap('plan');
  assert.equal(await page.locator(`#studio-tree [aria-label="${t('plan.loading')}"], #studio-tree :text-is("${t('plan.loading')}")`).count(), 0);
  // Drag B1 (drive side, at the middle of the stay) towards the wheel.
  const lateral = page.getByRole('textbox', { name: t('plan.lateral'), exact: true });
  const before = await lateral.inputValue();
  await page.mouse.move(734, 620);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) {
    await page.mouse.move(734, 620 - 3 * i);
    await page.waitForTimeout(30);
  }
  await page.mouse.up();
  await page.waitForFunction(([id, old]) => document.getElementById(id).value !== old, [await lateral.getAttribute('id'), before]);
  await snap('dragged');
  // Back to the side view and again to the plan: no new download.
  const loads = requests.length;
  await click(radio('plan.side'));
  await click(radio('plan.plan'));
  await page.waitForTimeout(400);
  assert.equal(requests.length, loads, 'the module loads once');
  assert.deepEqual(errors, []);
  console.log(lang, fail ? 'failed, then retried;' : 'loaded;', 'lateral offset', before, '->', await lateral.inputValue());
  await page.close();
}

(async () => {
  const browser = await chromium.launch();
  try {
    await run(browser, 'en', false);
    await run(browser, 'it', true);
  } finally {
    await browser.close();
  }
})().catch(e => {
  console.error(e);
  process.exit(1);
});
