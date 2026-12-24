// Regressions for the Studio shell post-check. Serve the release web build and run:
// NODE_PATH=<node_modules with playwright> node app/tests/settings-shell-web.cjs <url> <evidence directory>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const [base, evidence] = process.argv.slice(2);
assert.ok(base && evidence, 'Supply the local Studio URL and an evidence directory');
fs.mkdirSync(evidence, { recursive: true });
const assets = path.join(__dirname, '../assets/i18n');
const messages = Object.assign({}, ...fs.readdirSync(assets).filter(name => /^shell.*\.json$/.test(name))
  .map(name => JSON.parse(fs.readFileSync(path.join(assets, name), 'utf8'))));
const projects = path.resolve(__dirname, '../../../../examples');
const desktop = { width: 1650, height: 962 };
const phones = [{ width: 320, height: 568 }, { width: 390, height: 844 }];
const pageKeys = ['general', 'appearance', 'layout', 'units', 'settings.page.drawing',
  'settings.page.catalogs', 'navigation', 'shortcuts', 'settings.page.privacy'];
const pagesWithControls = ['general', 'appearance', 'layout', 'units', 'settings.page.drawing', 'navigation'];
const enabledRoles = new Set(['button', 'checkbox', 'radio', 'combobox', 'textbox']);

const pause = (page, ms = 130) => page.waitForTimeout(ms);
async function wait(page, message, read) {
  for (let i = 0; i < 28; i++) {
    const value = await read();
    if (value) return value;
    await pause(page, 85);
  }
  throw new Error(message);
}

function tree(page) {
  return page.evaluate(() => Array.from(document.querySelectorAll('#studio-tree [data-node]'), e => {
    const { x, y, width: w, height: h } = e.getBoundingClientRect();
    return {
      id: e.id, label: e.getAttribute('aria-label') || e.textContent, role: e.dataset.role, x, y, w, h,
      checked: e.checked || e.getAttribute('aria-checked') === 'true',
      expanded: e.getAttribute('aria-expanded') === 'true', selected: e.getAttribute('aria-selected') === 'true',
      pressed: e.getAttribute('aria-pressed') === 'true',
      inDialog: Boolean(e.closest('[data-role="dialog"]')),
      disabled: e.disabled || e.getAttribute('aria-disabled') === 'true',
    };
  }));
}

async function start(browser, { viewport = desktop, theme = 'light', lang = 'it', scale = 1, query } = {}, session) {
  const mobile = viewport.width < 1000;
  const context = session?.context
    || await browser.newContext({ viewport, screen: desktop, isMobile: mobile, hasTouch: mobile, deviceScaleFactor: 1 });
  const page = session?.page || await context.newPage();
  if (session) await page.setViewportSize(viewport);
  const t = key => messages[key][lang];
  const prefix = [theme, lang, viewport.width, scale].join('-');
  const shot = name => page.screenshot({ path: path.join(evidence, prefix + '-' + name + '.png'), scale: 'css' });
  const visible = n => {
    const { width, height } = page.viewportSize();
    return n.w > 0 && n.h > 0 && n.x + n.w / 2 >= 0 && n.x + n.w / 2 < width
      && n.y + n.h / 2 >= 0 && n.y + n.h / 2 < height;
  };
  const get = predicate => tree(page).then(nodes => nodes.find(n => visible(n) && !n.disabled && predicate(n)));
  const find = (label, check = () => true) => wait(page, 'Missing ' + label, () =>
    get(n => (typeof label === 'string' ? n.label === label : label.test(n.label)) && check(n)));
  const hit = async n => {
    assert.ok(n, 'No pointer target');
    const x = n.x + n.w / 2, y = n.y + n.h / 2;
    if (mobile) await page.touchscreen.tap(x, y);
    else await page.mouse.click(x, y);
    await pause(page);
  };
  const press = async key => { await page.keyboard.press(key); await pause(page); };
  const focus = () => page.locator('#bikecraft_canvas').getAttribute('aria-activedescendant');
  const url = new URL(base);
  url.search = new URLSearchParams({ lang, theme, scale, ...query });
  try {
    await page.goto(url.href);
    await page.waitForFunction(() => window.bikecraftFirstFrame && document.querySelectorAll('#studio-tree [data-node]').length > 10, null, { timeout: 70000 });
  } catch (error) {
    await context.close();
    throw error;
  }
  return { context, page, t, prefix, shot, get, find, hit, press, focus, mobile, setLanguage: code => { lang = code; } };
}

async function load(s, file) {
  const previous = await s.get(n => n.role === 'tab' && n.y < 36 && n.selected);
  if (s.mobile) await s.hit(await s.find(s.t('phone_bar.menu'), n => n.y < 48));
  const [dialog] = await Promise.all([
    s.page.waitForEvent('filechooser', { timeout: 7000 }),
    s.find(/^Apri(?:…| \(|$)/, n => n.role === 'button' && (s.mobile ? n.y > 30 : n.y < 38)).then(s.hit),
  ]);
  await dialog.setFiles(path.join(projects, file + '.json'));
  const project = { 'albarda-m': /^Albarda/, 'gravel-drivetrain': /^Gravel/, 'longtail-559-406-frame': /^Longtail/ }[file];
  const visible = await wait(s.page, 'Project loaded', () => s.get(n => n.y < 36 && ((n.role === 'tab' && n.selected && n.id !== previous?.id && project.test(n.label)) || (n.role === 'button' && n.label.startsWith(s.t('open_projects'))))));
  if (visible.role === 'button') {
    await s.hit(visible);
    await s.find(project, n => n.y > 36 && n.role === 'button' && n.pressed);
    await s.press('Escape');
  }
}

async function picker(browser, theme) {
  const phone = { width: 390, height: 844 };
  const s = await start(browser, { viewport: phone, theme });
  try {
    await load(s, 'albarda-m');
    await load(s, 'gravel-drivetrain');
    await load(s, 'longtail-559-406-frame');
    for (const rowFocused of [false, true]) {
      await s.page.setViewportSize(phone);
      await s.hit(await s.find('Progetti aperti'));
      const row = await s.find(/Gravel/, n => n.role === 'button' && n.y > 36);
      if (rowFocused) {
        for (let i = 0; i < 35 && await s.focus() !== row.id; i++) await s.press('Tab');
        assert.equal(await s.focus(), row.id);
      }
      await s.shot('picker-open-' + rowFocused);
      await s.page.setViewportSize(desktop);
      const selected = await s.find(rowFocused ? /Gravel/ : /Longtail/, n => n.role === 'tab' && n.y < 36);
      try {
        await expectFocus(s, selected);
      } finally {
        await s.shot('picker-wide-' + rowFocused);
      }
      await s.press('Tab');
      const close = await s.find(rowFocused ? /^Chiudi progetto Gravel/ : /^Chiudi progetto Longtail/, n => n.y < 36);
      assert.equal(await s.focus(), close.id);
      await s.press('Shift+Tab');
      assert.equal(await s.focus(), selected.id);
      await s.press('Shift+Tab');
      const previous = await s.find(rowFocused ? /^Chiudi progetto Albarda/ : /^Chiudi progetto Gravel/, n => n.y < 36);
      assert.equal(await s.focus(), previous.id, 'Reverse traversal reaches the previous project close button');
    }
    await s.page.setViewportSize(phone);
    await s.hit(await s.find('Telaio', n => n.role === 'combobox'));
    await s.find('Tubi', n => n.role === 'tab');
    await s.page.setViewportSize(desktop);
    const activeTab = await s.find('Telaio', n => n.role === 'tab' && n.selected);
    await wait(s.page, 'Resize restores focus to the visible ribbon tab', async () => await s.focus() === activeTab.id);
    await s.shot('ribbon-wide');
  } finally { await s.context.close(); }
}

async function openSettings(s) {
  await s.press(process.platform === 'darwin' ? 'Meta+,' : 'Control+,');
  return wait(s.page, 'Settings modal opens', () => s.get(n => n.role === 'dialog'));
}

async function findNav(s) {
  return wait(s.page, 'Settings page selector', () =>
    s.get(n => n.role === 'combobox' && pageKeys.some(key => s.t(key) === n.label)));
}

async function searchPage(s, label) {
  if ((await findNav(s)).label === label) return;
  const command = process.platform === 'darwin' ? 'Meta' : 'Control';
  await s.press(command + '+f');
  await s.page.keyboard.press(command + '+a');
  await s.page.keyboard.insertText(label);
  await wait(s.page, 'Search selected ' + label, () => s.get(n => n.role === 'combobox' && n.label === label));
}

async function pageControls(s, dialog, scale, label) {
  const nav = await findNav(s);
  const ok = await s.find(/^OK$/i);
  const footerTop = ok.y - 12 * scale;
  const bodyTop = nav.y + nav.h + 12 * scale;
  const bodyLeft = dialog.x + 12 * scale;
  const bodyRight = dialog.x + dialog.w - 12 * scale;
  const seen = new Map(), reached = new Set();
  assert.ok(ok.x >= dialog.x && ok.x + ok.w <= dialog.x + dialog.w + 1
    && ok.y >= dialog.y && ok.y + ok.h <= dialog.y + dialog.h + 1, 'OK lies inside the Settings window');
  const fixedReset = await s.get(n => n.label === s.t('restore_defaults') && n.y >= footerTop && (
    (Math.abs(n.y - ok.y) < 1.5 && n.x + n.w <= ok.x)
    || (n.y >= ok.y + ok.h && Math.abs(n.x - dialog.x - 8 * scale) < 1.5)
  ));
  if (fixedReset) {
    assert.ok(fixedReset.x >= dialog.x && fixedReset.x + fixedReset.w <= dialog.x + dialog.w + 1
      && fixedReset.y + fixedReset.h <= dialog.y + dialog.h + 1, 'Fixed reset fits the reserved footer');
  }
  const limits = [bodyLeft, bodyTop, bodyRight, footerTop];
  for (let i = 0; i < 12; i++) {
    let whollyVisible = 0;
    const nodes = (await tree(s.page)).filter(n => n.w > 0 && n.h > 0 && !n.disabled && enabledRoles.has(n.role)
      && ![ok.id, nav.id, fixedReset?.id].includes(n.id) && ![s.t('close'), s.t('settings.search')].includes(n.label)
      && !(n.role === 'textbox' && n.label === ''));
    for (const n of nodes) {
      seen.set(n.id, n);
      assert.ok(n.x >= bodyLeft - 1.5 && n.x + n.w <= bodyRight + 1.5,
        JSON.stringify({ test: 'Every enabled setting fits the body width', config: s.prefix, label, node: n, limits }));
      if (n.y >= bodyTop - 1.5 && n.y + n.h <= footerTop + 1.5) {
        reached.add(n.id);
        whollyVisible++;
      }
    }
    if (!i && pagesWithControls.some(key => s.t(key) === label)) {
      assert.ok(whollyVisible, label + ' has at least one whole enabled control above the footer');
    }
    if (Array.from(seen).every(([id]) => reached.has(id))) break;
    await s.page.mouse.move(dialog.x + dialog.w * .65, footerTop - 16);
    await s.page.mouse.wheel(0, Math.min(115, footerTop - bodyTop - 8));
    await pause(s.page, 260);
  }
  assert.deepEqual(Array.from(seen).filter(([id]) => !reached.has(id)).map(([, n]) => n.label), [],
    label + ' has enabled controls that cannot scroll fully into view');
  return reached.size;
}

async function settingsMatrix(browser, theme) {
  const jobs = [];
  for (const viewport of phones) for (const lang of ['it', 'en', 'de', 'es', 'fr', 'pt']) for (const scale of [1, 1.3, 1.5]) {
    if (!process.env.SHELL_CONFIG || [lang, viewport.width, scale].join('-') === process.env.SHELL_CONFIG) jobs.push({ viewport, theme, lang, scale });
  }
  assert.ok(jobs.length, 'At least one Settings configuration is selected');
  const report = [], failures = [];
  await Promise.all(Array.from({ length: 3 }, async () => {
    while (jobs.length) {
      const job = jobs.pop();
      const s = await start(browser, job);
      try {
        const dialog = await openSettings(s);
        assert.ok(Math.abs((dialog.x - 6 * job.scale)) < 2, 'The requested UI scale took effect');
        let controls = 0;
        for (const key of pageKeys) {
          await searchPage(s, s.t(key));
          controls += await pageControls(s, dialog, job.scale, s.t(key));
          if (job.lang === 'de' && job.scale === 1.5 && ['appearance', 'navigation'].includes(key)) await s.shot(key);
        }
        report.push({ configuration: s.prefix, pages: pageKeys.length, controls });
      } catch (error) {
        failures.push({ configuration: s.prefix, error: String(error.message) });
        await s.shot('matrix-failure');
      } finally { await s.context.close(); }
    }
  }));
  assert.ok(failures.length === 0, JSON.stringify(failures));
  return report;
}

async function settingsPopup(browser, theme) {
  // Lower than a small phone: the shared list is up to 300 points tall, and the nine pages must
  // still be more than it shows.
  const s = await start(browser, { viewport: { width: 320, height: 440 }, lang: 'de', theme, scale: 1.5 });
  try {
    await openSettings(s);
    const nav = await findNav(s);
    await s.hit(nav);
    const isPageOption = n => pageKeys.some(key => s.t(key) === n.label) && ['option', 'button'].includes(n.role);
    const options = () => tree(s.page).then(nodes => nodes.filter(n => isPageOption(n) && n.w > 0 && n.h > 0));
    const first = await wait(s.page, 'Settings page options open', async () => {
      const shown = await options();
      return shown.length && shown;
    });
    await s.shot('pages-start');
    const box = await wait(s.page, 'Settings popup listbox bounds', () => s.get(n => n.role === 'listbox' && n.w > 150 && n.h > 20));
    // The trigger sets the popup width. The listbox bounds give its vertical scroll clip.
    const contained = n => n.x >= nav.x && n.x + n.w <= nav.x + nav.w
      && n.y >= box.y - 1 && n.y + n.h <= box.y + box.h + 1;
    // The shared list also publishes the rows scrolled out of it, so count the ones that show.
    const showing = first.filter(contained);
    assert.ok(showing.length && showing.length < pageKeys.length, JSON.stringify({ box, first }));
    assert.ok(!showing.some(n => n.label === s.t('settings.page.privacy')), JSON.stringify({ box, showing }));
    // Beside the popup, which is as wide as its selector: the list may end close to the window's
    // lower edge.
    await s.page.touchscreen.tap(Math.min(nav.x + nav.w + 12, s.page.viewportSize().width - 3), box.y + box.h / 2);
    await wait(s.page, 'A tap outside the list leaves the current page selected', async () => {
      const current = await findNav(s);
      return !current.expanded && current.label === nav.label;
    });
    await s.hit(await findNav(s));
    const cdp = await s.context.newCDPSession(s.page);
    const x = box.x + box.w * .65;
    for (let i = 0; i <= 12; i++) {
      const y = box.y + box.h - 18 - (box.h - 36) * i / 12;
      await cdp.send('Input.dispatchTouchEvent', { type: i ? 'touchMove' : 'touchStart', touchPoints: [{ x, y, id: 0 }] });
      await pause(s.page, 22);
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await pause(s.page, 450);
    const end = (await options()).filter(contained).map(n => n.label);
    assert.ok(end.includes(s.t('settings.page.privacy')) && !end.includes(s.t('general')), JSON.stringify({ box, end }));
    await s.shot('pages-end');
    const revealed = await s.find(s.t('settings.page.privacy'), isPageOption);
    const touchPoints = [{ x: revealed.x + revealed.w / 2, y: revealed.y + revealed.h / 2 }];
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
    await pause(s.page, 80);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await wait(s.page, 'Privacy selected after scrolling', async () => (await findNav(s)).label === s.t('settings.page.privacy'));
    await s.hit(await findNav(s));
    await wait(s.page, 'Settings page selector reopens', async () => (await findNav(s)).expanded);
    await s.page.setViewportSize(desktop);
    const current = await s.find(s.t('settings.page.privacy'), n => n.role === 'tab' && n.selected);
    await wait(s.page, 'Resize moves focus to the visible page tab', async () => await s.focus() === current.id);
  } finally { await s.context.close(); }
}

async function checkbox(browser, theme) {
  const s = await start(browser, { viewport: phones[0], theme });
  try {
    await openSettings(s);
    await searchPage(s, s.t('settings.page.drawing'));
    const control = await s.find(s.t('settings.readings'), n => n.role === 'checkbox');
    const checked = control.checked;
    await s.hit(control);
    await wait(s.page, 'The named readings checkbox toggles', async () =>
      (await s.find(s.t('settings.readings'), n => n.role === 'checkbox')).checked !== checked);
    await s.shot('named-readings');
  } finally { await s.context.close(); }
}

async function ratios(s, crops, state) {
  const pixels = (await s.page.screenshot({ scale: 'css', path: path.join(evidence, s.prefix + '-' + state + '.png') })).toString('base64');
  return s.page.evaluate(async ({ pixels, crops }) => {
    const bitmap = await createImageBitmap(new Blob([Uint8Array.from(atob(pixels), c => c.charCodeAt(0))]));
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext('2d');
    ctx.drawImage(bitmap, 0, 0);
    const luminance = c => c.reduce((sum, v, i) => {
      v /= 255;
      return sum + [0.2126, 0.7152, 0.0722][i] * (v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
    }, 0);
    return crops.map(([x, y, w, h]) => {
      const data = ctx.getImageData(x, y, w, h).data, counts = new Map();
      for (let i = 0; i < data.length; i += 4) {
        const rgb = Array.from(data.subarray(i, i + 3)).join(',');
        counts.set(rgb, (counts.get(rgb) || 0) + 1);
      }
      const colors = [...counts].sort((a, b) => b[1] - a[1]);
      const bg = luminance(colors[0][0].split(',').map(Number));
      assertBackground(colors[0][1], w * h);
      return {
        background: colors[0][0],
        ratio: Math.max(...colors.filter(([, count]) => count >= 3).map(([rgb]) => {
          const fg = luminance(rgb.split(',').map(Number));
          return (Math.max(fg, bg) + .05) / (Math.min(fg, bg) + .05);
        })),
      };
    });
    function assertBackground(pixels, total) {
      if (pixels < total * .45) throw new Error('Contrast crop has no predominant surface');
    }
  }, { pixels, crops });
}

async function treeContrast(browser, theme) {
  const results = [];
  for (const accent of ['blue', 'teal', 'green', 'orange', 'violet']) {
    const s = await start(browser, { theme });
    try {
      await load(s, 'albarda-m');
      await openSettings(s);
      await s.hit(await s.find(s.t('appearance'), n => n.role === 'tab'));
      await s.hit(await s.find(s.t('colorSc2.accent.' + accent), n => n.role === 'radio'));
      await s.hit(await s.find(/^OK$/i));
      const row = await s.find(/^Passo [0-9]/, n => n.x < 60 && n.y > 370 && n.y < 510);
      await s.page.mouse.move(row.x + 100, row.y + row.h / 2);
      await pause(s.page);
      const crop = [[174, row.y + 5, 64, 15]];
      const [hover] = await ratios(s, crop, 'tree-hover-' + accent);
      await s.hit(row);
      await s.page.mouse.move(650, 200);
      await pause(s.page);
      const [selected] = await ratios(s, crop, 'tree-selected-' + accent);
      assert.notEqual(hover.background, selected.background, 'Hover has a distinct fill from selection');
      results.push({ accent, hover: hover.ratio, selected: selected.ratio });
    } finally { await s.context.close(); }
  }
  assert.ok(results.every(item => item.hover >= 4.5 && item.selected >= 4.5), JSON.stringify(results));
  return results;
}

async function historyContrast(browser, theme) {
  const s = await start(browser, { theme });
  try {
    await load(s, 'albarda-m');
    const [passo, trail] = await ratios(s, [[1237, 939, 34, 14], [1351, 939, 28, 14]], 'history-labels');
    assert.ok(Math.min(passo.ratio, trail.ratio) >= 4.5, JSON.stringify({ theme, passo, trail }));
    return { passo, trail };
  } finally { await s.context.close(); }
}

const languages = ['Italiano', 'English', 'Deutsch', 'Español', 'Français', 'Português'];
const commandKey = process.platform === 'darwin' ? 'Meta' : 'Control';

function focusedNode(s) {
  return s.page.evaluate(() => {
    const id = document.querySelector('#bikecraft_canvas').getAttribute('aria-activedescendant');
    const el = document.getElementById(id);
    if (!el) return null;
    const { x, y, width: w, height: h } = el.getBoundingClientRect();
    return { id, label: el.getAttribute('aria-label') || el.textContent, role: el.dataset.role, x, y, w, h, inDialog: Boolean(el.closest('[data-role="dialog"]')) };
  });
}

async function expectFocus(s, target) {
  return wait(s.page, 'Focus on ' + target.label, async () => {
    const current = await focusedNode(s);
    return current?.id === target.id && current;
  });
}

async function bodyKeys(s, job, dialog, key) {
  await searchPage(s, s.t(key));
  await s.press(commandKey + '+f');
  const search = await s.find(s.t('settings.search'), n => n.role === 'textbox');
  const nav = await findNav(s);
  const ok = await s.find(/^OK$/i);
  const scale = job.scale;
  const footerTop = ok.y - 12 * scale;
  const reset = n => n.label === s.t('restore_defaults');
  const fixedReset = n => reset(n) && (
    (Math.abs(n.y - ok.y) < 1.5 && n.x + n.w <= ok.x)
    || (n.y >= ok.y + ok.h && Math.abs(n.x - dialog.x - 8 * scale) < 1.5)
  );
  const inDialog = n => n.w > 0 && n.h > 0 && !n.disabled && n.inDialog
    && enabledRoles.has(n.role) && !(n.role === 'textbox' && !n.label);
  const named = (await tree(s.page)).filter(inDialog);
  const fixed = new Set(named.filter(n => n.id === search.id || n.id === nav.id || n.id === ok.id
    || n.y < search.y || fixedReset(n)).map(n => n.id));
  const inside = n => {
    const margin = 1.5;
    if (fixed.has(n.id)) return n.x >= dialog.x - margin && n.x + n.w <= dialog.x + dialog.w + margin
      && n.y >= dialog.y - margin && n.y + n.h <= dialog.y + dialog.h + margin;
    return n.x >= dialog.x + 12 * scale - margin && n.x + n.w <= dialog.x + dialog.w - 12 * scale + margin
      && n.y >= nav.y + nav.h + 12 * scale - margin && n.y + n.h <= footerTop - 2 * scale + margin;
  };
  await expectFocus(s, search);
  if (job.lang === 'de' && job.viewport.width === 320 && job.scale === 1.5 && key === 'shortcuts') {
    await s.shot('shortcuts-idle-thumb');
  }
  for (const direction of ['Tab', 'Shift+Tab']) {
    const seen = new Set([search.id]);
    let previous = search.id;
    for (let step = 0; step < named.length + 2; step++) {
      await s.page.keyboard.press(direction);
      await s.page.waitForFunction(old => {
        const id = document.querySelector('#bikecraft_canvas').getAttribute('aria-activedescendant');
        return id !== old && Boolean(document.getElementById(id));
      }, previous, { timeout: 4000 });
      const n = await focusedNode(s);
      const full = inside(n) ? n : await wait(s.page, JSON.stringify({ direction, key, clipped: n, footerTop }), async () => {
        const node = await focusedNode(s);
        return node?.id === n.id && inside(node) && node;
      });
      assert.ok(named.some(n => n.id === full.id), direction + ' stays inside the Settings dialog');
      if (full.id === search.id) break;
      assert.ok(!seen.has(full.id), direction + ' reaches each control once per cycle');
      seen.add(full.id);
      if (job.lang === 'de' && job.viewport.width === 320 && job.scale === 1.5 && key === 'appearance' && reset(full)) {
        await s.shot('keyboard-body-' + direction.replace('+', '-'));
      }
      previous = full.id;
    }
    assert.equal(await s.focus(), search.id);
    assert.deepEqual(named.filter(n => !seen.has(n.id)).map(n => n.label), [], direction + ' reaches all enabled controls');
  }
  return named.length;
}

async function keyboardMatrix(browser, theme) {
  const jobs = [];
  for (const viewport of phones) for (const lang of ['it', 'en', 'de', 'es', 'fr', 'pt']) for (const scale of [1, 1.3, 1.5]) {
    if (!process.env.SHELL_CONFIG || [lang, viewport.width, scale].join('-') === process.env.SHELL_CONFIG) jobs.push({ viewport, theme, lang, scale });
  }
  const done = [], failures = [];
  assert.ok(jobs.length);
  await Promise.all(Array.from({ length: 3 }, async () => {
    let session;
    while (jobs.length) {
      const job = jobs.pop();
      let s;
      try {
        try {
          s = await start(browser, job, session);
        } catch {
          session = undefined;
          s = await start(browser, job);
        }
        session = s;
        const dialog = await openSettings(s);
        let controls = 0;
        for (const key of pageKeys) controls += await bodyKeys(s, job, dialog, key);
        done.push({ config: s.prefix, pages: pageKeys.length, controls });
        if (process.env.SHELL_PROGRESS) console.log(JSON.stringify(done.at(-1)));
      } catch (error) {
        failures.push({ config: [theme, job.lang, job.viewport.width, job.scale].join('-'), error: error.message });
        if (s) await s.shot('keyboard-matrix-failure');
      }
    }
    if (session) await session.context.close();
  }));
  assert.deepEqual(failures, []);
  return done;
}

async function walkOptions(s, trigger, labels, name) {
  await expectFocus(s, trigger);
  await s.press('Enter');
  const assertOption = async (label, key) => {
    await s.press(key);
    const option = await wait(s.page, key + ' focuses ' + label, async () => {
      const current = await focusedNode(s);
      return current?.label === label && current.role === 'option' && current;
    });
    const list = await s.get(n => n.role === 'listbox');
    assert.ok(list && option.y >= list.y - 1 && option.y + option.h <= list.y + list.h + 1);
    const published = (await tree(s.page)).filter(n => n.role === 'option');
    assert.ok(published.every(n => n.y >= list.y - 1 && n.y + n.h <= list.y + list.h + 1));
  };
  await assertOption(labels[0], 'Home');
  for (const label of labels.slice(1)) await assertOption(label, 'ArrowDown');
  await s.shot(name + '-last');
  await assertOption(labels[0], 'ArrowDown');
  await assertOption(labels.at(-1), 'ArrowUp');
  for (const label of labels.slice(0, -1).reverse()) await assertOption(label, 'ArrowUp');
  await assertOption(labels.at(-1), 'End');
  const list = await s.get(n => n.role === 'listbox');
  const last = await focusedNode(s);
  const jump = Math.max(1, Math.floor(list.h / (last.h + 6)));
  await assertOption(labels[Math.max(0, labels.length - 1 - jump)], 'PageUp');
  await assertOption(labels.at(-1), 'PageDown');
  await s.press('Tab');
  await expectFocus(s, trigger);
  assert.ok(!await s.get(n => n.role === 'listbox'));
  await s.press('Enter');
  await assertOption(labels[0], 'Home');
  await s.press('Shift+Tab');
  await expectFocus(s, trigger);
  assert.ok(!await s.get(n => n.role === 'listbox'));
}

async function keyboardLists(browser, theme) {
  const s = await start(browser, { viewport: phones[0], lang: 'de', scale: 1.5, theme });
  try {
    await openSettings(s);
    await s.press(commandKey + '+f');
    await s.press('Tab');
    await walkOptions(s, await findNav(s), pageKeys.map(s.t), 'keyboard-page-list');
    await s.press('Tab');
    const language = await s.find('Deutsch', n => n.role === 'combobox');
    await walkOptions(s, language, languages, 'keyboard-language-list');
  } finally { await s.context.close(); }
}

async function nextAndBack(s, anchor, neighbour) {
  await s.press('Tab');
  const current = await focusedNode(s);
  assert.ok(current && neighbour(current), JSON.stringify({ anchor: anchor.label, neighbour: current }));
  await s.press('Shift+Tab');
  await expectFocus(s, anchor);
}

async function clearSearch(s) {
  await s.press(commandKey + '+f');
  await s.press(commandKey + '+a');
  await s.press('Backspace');
}

async function focusThroughTabs(s, target, limit = 40) {
  for (let i = 0; i < limit && await s.focus() !== target.id; i++) await s.press('Tab');
  await expectFocus(s, target);
}

async function reflow(browser, theme) {
  let phone = phones[0];
  const s = await start(browser, { viewport: phone, theme });
  const resize = async view => {
    await s.page.setViewportSize(view);
    await pause(s.page, 190);
  };
  const strip = (name, role) => s.find(name, n => n.y < 35 && n.role === role);
  const ribbon = (name, role) => s.find(name, n => n.y >= 34 && n.y < 80 && n.role === role);
  const changePresentation = async () => {
    await openSettings(s);
    await searchPage(s, s.t('general'));
    await clearSearch(s);
    const language = await s.find('Italiano', n => n.role === 'combobox');
    await focusThroughTabs(s, language);
    await s.press('Enter');
    await s.press('Home');
    await s.press('ArrowDown');
    await s.press('ArrowDown');
    await s.press('Enter');
    s.setLanguage('de');
    await s.find('Deutsch', n => n.role === 'combobox');
    await s.find(s.t('settings.search'), n => n.role === 'textbox');
    await searchPage(s, s.t('appearance'));
    const large = await wait(s.page, '125% setting', () => tree(s.page).then(nodes => nodes.find(n => n.label === '125 %' && n.inDialog)));
    await focusThroughTabs(s, large);
    await s.press('Enter');
    await wait(s.page, 'Scale enlarged', () => s.get(n => n.role === 'dialog' && n.x > 7));
    await s.hit(await s.find(/^OK$/i));
  };
  try {
    await load(s, 'albarda-m');
    await load(s, 'gravel-drivetrain');
    await load(s, 'longtail-559-406-frame');
    for (const phase of [0, 1]) {
      if (phase) {
        phone = phones[1];
        await resize(phone);
        await changePresentation();
      }
      // Project strip. A focused non-selected tab disappears on the narrow pass.
      const picker = await strip(phase ? 'Offene Projekte' : 'Progetti aperti', 'button');
      await s.hit(picker);
      await s.find(/Gravel/, n => n.role === 'button' && n.y > 35);
      for (const wide of [true, false, true, false]) {
        await resize(wide ? desktop : phone);
        const selected = wide ? await strip(/Longtail/, 'tab') : await s.get(n => n.y < 35 && n.role === 'tab' && /Longtail/.test(n.label)) || await strip(s.t('open_projects'), 'button');
        await expectFocus(s, selected);
        await nextAndBack(s, selected, n => selected.role === 'button' ? n.label === s.t('new_tab') : n.label.includes('Longtail') && n.role === 'button');
        if (wide) {
          await s.press('Shift+Tab');
          await s.press('Shift+Tab');
          assert.match((await focusedNode(s)).label, /Gravel/);
        }
        await s.shot('project-reflow-' + phase + '-' + wide);
      }

      // Ribbon. Both its own tab and an open list fall back to the surviving tab control.
      const frame = phase ? 'Rahmen' : 'Telaio';
      const tubes = phase ? 'Rohre' : 'Tubi';
      const collapsed = await ribbon(frame, 'combobox');
      await s.hit(collapsed);
      await s.find(tubes, n => n.role === 'tab');
      for (const wide of [true, false, true, false]) {
        await resize(wide ? desktop : phone);
        const anchor = await ribbon(frame, wide ? 'tab' : 'combobox');
        await expectFocus(s, anchor);
        await nextAndBack(s, anchor, n => wide ? n.label === tubes : n.role === 'button' && n.y >= 60 && n.y < 155);
        await s.shot('ribbon-reflow-' + phase + '-' + wide);
      }

      await openSettings(s);
      await searchPage(s, s.t('units'));
      await clearSearch(s);
      const selector = await findNav(s);
      await focusThroughTabs(s, selector);
      await s.press('Enter');
      for (const wide of [true, false, true, false]) {
        await resize(wide ? desktop : phone);
        const anchor = await s.find(s.t('units'), n => n.role === (wide ? 'tab' : 'combobox'));
        await expectFocus(s, anchor);
        await nextAndBack(s, anchor, n => n.label === (wide ? s.t('settings.page.drawing') : 'mm'));
        await s.shot('settings-reflow-' + phase + '-' + wide);
      }
      await searchPage(s, s.t('general'));
      await clearSearch(s);
      const language = phase ? 'Deutsch' : 'Italiano';
      for (const wide of [true, false, true, false]) {
        const original = await s.find(language, n => n.role === 'combobox');
        await focusThroughTabs(s, original);
        await s.press('Enter');
        await s.press('End');
        await resize(wide ? desktop : phone);
        const anchor = await s.find(language, n => n.role === 'combobox');
        await expectFocus(s, anchor);
        await nextAndBack(s, anchor, n => n.label === 'OK' || n.label === s.t('restore_defaults'));
        await s.shot('language-reflow-' + phase + '-' + wide);
      }
      await s.hit(await s.find(/^OK$/i));
    }

    phone = phones[0];
    await resize(phone);
    await openSettings(s);
    await searchPage(s, s.t('appearance'));
    const large = await wait(s.page, '150% setting', () => tree(s.page).then(nodes => nodes.find(n => n.label === '150 %' && n.inDialog)));
    await focusThroughTabs(s, large);
    await s.press('Enter');
    await wait(s.page, '150% layout', () => s.get(n => n.role === 'dialog' && n.x >= 9));
    await s.hit(await s.find(/^OK$/i));
    const picker = await strip(s.t('open_projects'), 'button');
    assert.ok(picker.x >= 0 && picker.x + picker.w <= phone.width, JSON.stringify(picker));
    await s.hit(picker);
    await s.find(/Albarda/, n => n.role === 'button' && n.y > 44);
    await s.find(/Gravel/, n => n.role === 'button' && n.y > 44);
    await s.find(/Longtail/, n => n.role === 'button' && n.y > 44);
    await s.shot('project-picker-320-at-150');
    await resize(desktop);
    const selected = await strip(/Longtail/, 'tab');
    await expectFocus(s, selected);
    await s.press('Shift+Tab');
    await s.press('Shift+Tab');
    assert.match((await focusedNode(s)).label, /Gravel/);
    await resize(phone);
    await expectFocus(s, picker);
    await nextAndBack(s, picker, n => n.label === s.t('new_tab'));
    await s.shot('project-picker-focus-320-at-150');

    await s.hit(await s.find(s.t('phone_bar.menu')));
    await s.find(s.t('save'), n => n.role === 'button' && n.y > 44);
    await s.find(s.t('close_tab'), n => n.role === 'button' && n.y > 44);
  } finally { await s.context.close(); }
}

async function round4Focus(browser, theme) {
  const phone = phones[1];
  const s = await start(browser, { viewport: phone, theme });
  const toolbar = n => n.y < 36;
  try {
    for (const project of ['albarda-m', 'gravel-drivetrain', 'longtail-559-406-frame']) await load(s, project);
    const selected = await s.find(/Longtail/, n => n.role === 'tab' && n.selected && toolbar(n));
    const ribbon = await s.find('Telaio', n => n.role === 'combobox');
    await s.hit(ribbon);
    await s.find('Tubi', n => n.role === 'tab');
    await focusThroughTabs(s, selected, 150);
    await s.shot('round4-ribbon-unrelated-before');
    await s.page.setViewportSize(desktop);
    await s.find('Telaio', n => n.role === 'tab' && n.selected);
    const wide = await s.find(/Longtail/, n => n.role === 'tab' && n.selected && toolbar(n));
    await expectFocus(s, wide);
    await nextAndBack(s, wide, n => /^Chiudi progetto Longtail/.test(n.label));
    await s.shot('round4-ribbon-unrelated-after');
  } finally { await s.context.close(); }
}

async function round4Overflow(browser, theme) {
  const phone = phones[1];
  const s = await start(browser, { viewport: phone, theme });
  const toolbar = n => n.y < 36;
  try {
    await load(s, 'albarda-m');
    const trigger = await s.find(s.t('phone_bar.menu'), toolbar);
    await s.hit(trigger);
    const open = await s.find(s.t('open'), n => n.y > 36);
    await s.press('ArrowDown');
    await expectFocus(s, open);
    await s.shot('round4-overflow-open-before');
    await s.page.setViewportSize(desktop);
    const direct = await s.find(/^Apri/, toolbar);
    await expectFocus(s, direct);
    await s.press('Tab');
    assert.match((await focusedNode(s)).label, /^Salva/);
    await s.press('Shift+Tab');
    await expectFocus(s, direct);
    await s.shot('round4-overflow-open-after');
    await s.page.setViewportSize(phone);
    await expectFocus(s, await s.find(s.t('phone_bar.menu'), toolbar));
  } finally { await s.context.close(); }
}

async function setLargeScale(s) {
  await openSettings(s);
  const desktopPage = await s.get(n => n.label === s.t('appearance') && n.role === 'tab' && n.inDialog);
  if (desktopPage) await s.hit(desktopPage);
  else await searchPage(s, s.t('appearance'));
  await s.hit(await s.find('150 %', n => n.role === 'radio' && n.inDialog));
  await wait(s.page, '150% setting applied', () => s.get(n => n.label === '150 %' && n.role === 'radio' && n.checked));
  for (let i = 0; i < 2; i++) {
    const ok = await s.get(n => /^OK$/i.test(n.label) && n.inDialog);
    if (!ok) break;
    await s.hit(ok);
  }
  await wait(s.page, 'Settings closed', async () => !(await tree(s.page)).some(n => n.role === 'dialog' && n.w > 0));
}

async function round4Width(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme });
  try {
    for (const project of ['albarda-m', 'gravel-drivetrain', 'longtail-559-406-frame']) await load(s, project);
    await setLargeScale(s);
    for (const width of [419, 421, 520, 421, 419, 320]) {
      await s.page.setViewportSize({ width, height: 568 });
      await pause(s.page, 190);
      const toolbar = n => n.y < 49 && n.w && n.h && ['tab', 'button', 'combobox'].includes(n.role);
      const targets = (await tree(s.page)).filter(toolbar);
      assert.ok(targets.length >= 6);
      for (const target of targets) {
        assert.ok(target.x >= 0 && target.x + target.w <= width, JSON.stringify({ width, target }));
        for (const other of targets.filter(n => n.id !== target.id)) {
          const intersects = target.x < other.x + other.w - 0.1 && other.x < target.x + target.w - 0.1
            && target.y < other.y + other.h - 0.1 && other.y < target.y + target.h - 0.1;
          assert.ok(!intersects, JSON.stringify({ width, target, other }));
        }
      }
      if (width === 419 || width === 421) {
        await s.hit(await s.find(s.t('theme_toggle'), toolbar));
        await s.hit(await s.find(s.t('phone_bar.menu'), toolbar));
        await s.find(s.t('open'), n => n.y > 48);
        await s.shot('round4-width-' + width);
        await s.press('Escape');
        await s.hit(await s.find(s.t('theme_toggle'), toolbar));
      }
    }
  } finally { await s.context.close(); }
}

async function editReach(s, before, value) {
  await s.hit(await s.find(new RegExp(`^Reach ${before}`), n => n.x < 48));
  const label = await s.find('Reach', n => n.role === 'text' && n.x > 1300);
  const reach = await wait(s.page, 'Reach edit control', async () => (await tree(s.page)).find(n => n.role === 'textbox' && n.x >= label.x && n.y >= label.y + label.h && n.y < label.y + label.h + 12));
  await s.hit(reach);
  await expectFocus(s, reach);
  await s.press(commandKey + '+a');
  await s.page.keyboard.insertText(String(value));
  await s.press('Enter');
  const apply = await s.get(n => n.label === 'Applica' && n.role === 'button');
  if (apply) await s.hit(apply);
  await wait(s.page, `Committed Reach ${value}`, async () => (await tree(s.page)).some(n => n.y > 160 && n.label.startsWith(`Reach ${value}`)));
  const close = await s.get(n => n.label === 'Chiudi (Esc)' && n.y > 80 && n.x > 1300);
  if (close) await s.hit(close);
}

async function round4Dirty(browser, theme) {
  const s = await start(browser, { theme });
  try {
    await load(s, 'albarda-m');
    await editReach(s, 375, 385);
    await s.shot('round4-reach-edited');
    await setLargeScale(s);
    await s.page.setViewportSize(phones[0]);
    const closed = await s.find(/Progetti aperti.*Albarda.*Modifiche non salvate/, n => n.y < 48 && !n.expanded);
    await s.shot('round4-dirty-picker-closed');
    await s.hit(closed);
    await s.find(/Albarda.*Modifiche non salvate/, n => n.y > 48 && n.role === 'button');
    await s.shot('round4-dirty-picker-open');
  } finally { await s.context.close(); }
}

async function focusViaAccessKit(s, target) {
  if (await s.focus() !== target.id) await s.page.locator('#' + target.id).focus();
  await expectFocus(s, target);
}

async function round4MenuSweep(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme });
  const top = n => n.y < 36;
  const find = (label, where = top) => s.find(label, where);
  const outside = () => find(s.t('theme_toggle'));
  const actions = () => find(s.t('phone_bar.menu'));
  const openButton = () => find(/^Apri/);
  const picker = () => find(s.t('open_projects'));
  const language = () => find(s.t('language_menu'));
  const project = () => find(s.t('template_project_menu'));
  const search = () => find(s.t('search'));
  const result = [];
  const scenarios = [
    { name: 'more-actions', start: 390, up: 1650, down: 320, trigger: actions, item: () => find(s.t('open'), n => !top(n)),
      upTargets: [openButton, openButton], downTargets: [actions, actions], upNext: [/^Salva/, /^Salva/], downNext: [s.t('theme_toggle'), s.t('theme_toggle')] },
    { name: 'project-actions', start: 540, up: 1650, down: 390, trigger: project, item: () => find(s.t('save_as'), n => !top(n)),
      upTargets: [null, project], downTargets: [actions, actions], upNext: [/^Importa/, /^Salva/], downNext: [s.t('theme_toggle'), s.t('theme_toggle')] },
    { name: 'language', start: 540, up: 1650, down: 390, trigger: language, item: () => find('English', n => !top(n)),
      upTargets: [null, language], downTargets: [actions, actions], upNext: ['Deutsch', 'Italiano'], downNext: [s.t('theme_toggle'), s.t('theme_toggle')] },
    { name: 'project-picker', start: 390, up: 1650, down: 320, trigger: picker, item: () => find(/^Gravel/, n => !top(n) && n.role === 'button'),
      upTargets: [() => find(/^Gravel/), () => find(/^Longtail/)], downTargets: [null, picker], upNext: [/^Chiudi progetto Gravel/, /^Chiudi progetto Longtail/],
      downNext: [/^Longtail/, /^Albarda/] },
  ];
  const resize = async width => { await s.page.setViewportSize({ width, height: width < 1000 ? 844 : 962 }); await pause(s.page, 190); };
  try {
    for (const project of ['albarda-m', 'gravel-drivetrain', 'longtail-559-406-frame']) await load(s, project);
    for (const scenario of scenarios) for (const direction of ['up', 'down']) for (const position of [0, 1, 2]) {
      await resize(scenario.start);
      await s.hit(await scenario.trigger());
      const item = await scenario.item();
      const from = [item, await scenario.trigger(), await outside()][position];
      await focusViaAccessKit(s, from);
      await resize(scenario[direction]);
      const select = scenario[direction + 'Targets'][position];
      const target = position === 2 ? await outside() : select ? await select() : from;
      try {
        await expectFocus(s, target);
        await s.press('Tab');
        const next = await focusedNode(s);
        const expected = position === 2 ? (direction === 'up' ? (await language()).label : (await search()).label) : scenario[direction + 'Next'][position];
        assert.ok(next && (typeof expected === 'string' ? next.label === expected : expected.test(next.label)), JSON.stringify({ target, next, expected: String(expected) }));
        result.push({ menu: scenario.name, direction, position, focus: target.label, next: next.label });
      } catch (error) {
        throw new Error(JSON.stringify({ menu: scenario.name, direction, position, from: from.label, actual: await focusedNode(s) }), { cause: error });
      } finally {
        await s.press('Escape');
      }
    }
    return result;
  } finally { await s.context.close(); }
}

async function round4SettingsSweep(browser, theme) {
  const s = await start(browser, { viewport: phones[1], lang: 'de', scale: 1.5, theme });
  const search = () => s.find(s.t('settings.search'), n => n.inDialog);
  const general = s.t('general');
  const appearance = s.t('appearance');
  const result = [];
  try {
    for (const kind of ['page', 'language']) for (const direction of ['up', 'down']) for (const position of [0, 1, 2]) {
      await s.page.setViewportSize(phones[1]);
      await openSettings(s);
      await searchPage(s, general);
      await clearSearch(s);
      const trigger = kind === 'page' ? await findNav(s) : await s.find('Deutsch', n => n.role === 'combobox');
      await s.hit(trigger);
      const item = await s.find(kind === 'page' ? appearance : 'English', n => n.role === 'option');
      const from = [item, trigger, await search()][position];
      await focusViaAccessKit(s, from);
      await s.page.setViewportSize(direction === 'up' ? desktop : phones[0]);
      await pause(s.page, 190);
      const selector = kind === 'page' ? direction === 'up' ? await s.find(position === 0 ? appearance : general, n => n.role === 'tab') : await findNav(s)
        : await s.find('Deutsch', n => n.role === 'combobox');
      const target = position === 2 ? await search() : kind === 'page' && direction === 'down' && position === 0 ? from : selector;
      try {
        await expectFocus(s, target);
        await s.press('Tab');
        const next = await focusedNode(s);
        assert.ok(next?.inDialog, JSON.stringify(next));
        if (kind === 'language' && position !== 2) assert.ok(next.label === 'OK' || next.label === s.t('restore_defaults'), JSON.stringify(next));
        if (kind === 'page' && direction === 'up') {
          const expected = position === 2 ? general : position === 1 ? appearance : s.t('layout');
          assert.equal(next.label, expected);
        }
        if (kind === 'page' && direction === 'down') assert.equal(next.id, selector.id);
        result.push({ kind, direction, position, focus: target.label, next: next.label });
      } catch (error) {
        throw new Error(JSON.stringify({ kind, direction, position, from: from.label, actual: await focusedNode(s) }), { cause: error });
      }
      await s.hit(await s.find(/^OK$/i));
    }
    return result;
  } finally { await s.context.close(); }
}

async function round4RibbonSweep(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme });
  const result = [];
  try {
    await load(s, 'albarda-m');
    const outside = () => s.find(s.t('theme_toggle'), n => n.y < 36);
    for (const kind of ['tabs', 'group']) for (const direction of ['up', 'down']) for (const position of [0, 1, 2]) {
      await s.page.setViewportSize(phones[1]);
      await pause(s.page, 190);
      const selector = () => s.find('Telaio', n => n.role === 'combobox');
      const group = () => s.find('Geometria', n => n.role === 'button' && n.y >= 60 && n.y < 140);
      const trigger = kind === 'tabs' ? await selector() : await group();
      await s.hit(trigger);
      const item = kind === 'tabs' ? await s.find('Tubi', n => n.role === 'tab')
        : await s.find(/^Dimensioni principali/, n => n.role === 'button');
      const from = [item, trigger, await outside()][position];
      await focusViaAccessKit(s, from);
      await s.page.setViewportSize(direction === 'up' ? desktop : phones[0]);
      await pause(s.page, 190);
      const target = position === 2 ? await outside() : direction === 'down' ? from :
        position === 0 && kind === 'group' ? await s.find(/^Dimensioni principali/, n => n.role === 'button' && n.y < 145)
          : await s.find(kind === 'tabs' && position === 0 ? 'Tubi' : 'Telaio', n => n.role === 'tab');
      try {
        await expectFocus(s, target);
        await s.press('Tab');
        const next = await focusedNode(s);
        assert.ok(next && next.id !== target.id, JSON.stringify(next));
        if (position === 2) assert.equal(next.label, s.t(direction === 'up' ? 'language_menu' : 'search'));
        if (kind === 'tabs' && position < 2) {
          const expected = position === 0 ? 'Componenti' : direction === 'up' ? 'Tubi' : 'Telaio';
          assert.equal(next.label, expected);
        }
        result.push({ kind, direction, position, focus: target.label, next: next.label });
      } catch (error) {
        throw new Error(JSON.stringify({ kind, direction, position, from: from.label, actual: await focusedNode(s) }), { cause: error });
      }
      await s.press('Escape');
    }
    return result;
  } finally { await s.context.close(); }
}

async function round4Persistent(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme });
  const result = [];
  try {
    await load(s, 'albarda-m');
    const editor = () => s.find(s.t('search'), n => n.role === 'textbox');
    for (const [from, to] of [[phones[1], desktop], [desktop, phones[1]]]) {
      for (const position of ['item', 'trigger', 'outside']) {
        await s.page.setViewportSize(from);
        await pause(s.page, 190);
        const findSearch = await s.find(s.t('search'), n => n.y < 36);
        await s.hit(findSearch);
        const input = await editor();
        await s.page.keyboard.insertText('Salva');
        const item = await s.find(s.t('save'), n => n.role === 'button' && n.y > 36 && n.w > 150);
        const target = position === 'item' ? item : position === 'trigger' ? input : await s.find(s.t('theme_toggle'), n => n.y < 36);
        await focusViaAccessKit(s, target);
        await s.page.setViewportSize(to);
        await pause(s.page, 190);
        await expectFocus(s, target);
        if (position === 'trigger') await s.page.locator('#bikecraft_canvas').focus();
        await s.press('Tab');
        const next = await focusedNode(s);
        assert.ok(next && next.id !== target.id, JSON.stringify({ position, next }));
        result.push({ popup: 'command search', from: from.width, to: to.width, position, focus: target.label, next: next.label });
        await s.press('Escape');
        const activeInput = await s.get(n => n.label === s.t('search') && n.role === 'textbox');
        if (activeInput) {
          await s.hit(activeInput);
          await s.press(commandKey + '+a');
          await s.press('Backspace');
        }
      }
    }
    await s.page.setViewportSize(desktop);
    const open = await s.find(s.t('measures_open'), n => n.y > 900);
    await s.hit(open);
    const close = await s.find(s.t('vista_bottom_close'), n => n.y > 900);
    await focusViaAccessKit(s, close);
    await s.page.setViewportSize(phones[1]);
    const phoneClose = await s.find(s.t('vista_bottom_close'), n => n.y > 800);
    await expectFocus(s, phoneClose);
    await nextAndBack(s, phoneClose, n => n.label.includes(s.t('warnings')));
    result.push({ surface: 'history tray', focus: phoneClose.label });
    return result;
  } finally { await s.context.close(); }
}

async function round4Gutter(browser, theme) {
  const s = await start(browser, { viewport: desktop, lang: 'de', scale: 1.5, theme });
  try {
    await openSettings(s);
    await s.hit(await s.find(s.t('shortcuts'), n => n.inDialog && n.role === 'tab'));
    await s.shot('round4-shortcuts-gutter');
  } finally { await s.context.close(); }
}

async function round4OverflowActions(browser, theme) {
  const s = await start(browser, { theme });
  const result = [];
  try {
    await load(s, 'albarda-m');
    await editReach(s, 375, 385);
    await editReach(s, 385, 390);
    await s.press(commandKey + '+z');
    const actions = [
      [s.t('open'), /^Apri/], [s.t('save'), /^Salva \(/], [s.t('undo'), /^Annulla \(/],
      [s.t('redo'), /^Ripeti \(/], [s.t('close_tab'), /^Chiudi progetto Albarda/],
      [s.t('template_save_menu'), s.t('template_project_menu')], [s.t('settings'), /^Impostazioni \(/],
      ...languages.map(name => [name, s.t('language_menu')]),
    ];
    for (const [label, equivalent] of actions) {
      await s.page.setViewportSize(phones[0]);
      await pause(s.page, 190);
      await s.hit(await s.find(s.t('phone_bar.menu'), n => n.y < 36));
      const item = await s.find(label, n => n.y > 36 && n.role === 'button');
      await focusViaAccessKit(s, item);
      await s.page.setViewportSize(desktop);
      await pause(s.page, 190);
      const wide = await s.find(equivalent, n => n.y < 36);
      await expectFocus(s, wide);
      await s.page.setViewportSize(phones[0]);
      await pause(s.page, 190);
      const compact = await s.find(s.t('phone_bar.menu'), n => n.y < 36);
      // Save, Undo and Redo move in this width range. The other actions only have a phone-menu entry.
      await expectFocus(s, compact);
      result.push({ label, wide: wide.label, compact: compact.label });
    }
    return result;
  } finally { await s.context.close(); }
}

// Every listed label is whole inside the window, and each button's centre belongs to it.
async function wholeDialog(s, texts, buttons) {
  const { width, height } = s.page.viewportSize();
  for (const [labels, role] of [[texts, null], [buttons, 'button']]) for (const label of labels) {
    const n = await wait(s.page, 'Dialog shows ' + label, async () => (await tree(s.page))
      .findLast(n => (typeof label === 'string' ? n.label === label : label.test(n.label)) && n.w > 0 && (!role || n.role === role)));
    assert.ok(n.x >= 0 && n.y >= 0 && n.x + n.w <= width + 0.1 && n.y + n.h <= height + 0.1, JSON.stringify({ width, height, n }));
    if (role) {
      const over = (await tree(s.page)).filter(o => o.role === 'button' && buttons.some(b => (typeof b === 'string' ? b === o.label : b.test(o.label)))
        && o.id !== n.id && o.y > 60 && n.x + n.w / 2 > o.x && n.x + n.w / 2 < o.x + o.w && n.y + n.h / 2 > o.y && n.y + n.h / 2 < o.y + o.h);
      assert.deepEqual(over, [], label + ' has its own place');
    }
  }
}

const dialogOpen = (s, title) => tree(s.page).then(nodes => nodes.some(n => n.role === 'heading' && n.w > 0 && title.test(n.label)));
// The answer to a key or a touch shows in a later frame.
const dialogCloses = (s, title, how) => wait(s.page, how + ' closes the dialog', async () => !await dialogOpen(s, title));

// On a phone its name also tells the open project and whether it is saved.
const pickerTrigger = s => s.find(new RegExp('^' + s.t('open_projects')), n => n.role === 'button' && n.y < 48);

async function chooseProject(s, name) {
  const trigger = await pickerTrigger(s);
  if (!trigger.expanded) await s.hit(trigger);
  await s.hit(await s.find(name, n => n.role === 'button' && n.y > 35 && n.w > 140));
}

async function phonePending(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme });
  const title = /^Modifiche in sospeso$/;
  const whole = () => wholeDialog(s, [s.t('pending_title'), s.t('pending_body')], [s.t('apply'), s.t('discard'), s.t('panel.stay')]);
  try {
    for (const project of ['albarda-m', 'gravel-drivetrain', 'longtail-559-406-frame']) await load(s, project);
    await s.hit(await s.find(/^Cerca comandi/, n => n.y < 42));
    await s.page.keyboard.insertText('foderi orizzontali');
    await pause(s.page, 320);
    await s.press('Enter');
    await s.find('Diametro', n => n.y > 135);
    const hide = await s.get(n => n.label === 'Nascondi schema');
    if (hide) await s.hit(hide);
    await pause(s.page, 350);
    const field = await wait(s.page, 'Diameter field', async () => {
      const nodes = (await tree(s.page)).filter(n => n.w > 0 && n.y > 135);
      const label = nodes.find(n => n.label === 'Diametro' && !['slider', 'button'].includes(n.role));
      return label && (label.role === 'spinbutton' ? label : nodes
        .find(n => ['textbox', 'spinbutton'].includes(n.role) && Math.abs(n.y + n.h / 2 - label.y - label.h / 2) < 30));
    });
    await s.hit(field);
    await s.press(commandKey + '+a');
    await s.page.keyboard.type('21', { delay: 45 });
    await pause(s.page, 260);
    await chooseProject(s, /^Albarda/);
    await whole();
    await s.shot('phone-pending-390');
    await s.page.setViewportSize(phones[0]);
    await pause(s.page, 350);
    await whole();
    await s.shot('phone-pending-resized');
    await s.press('Escape');
    await dialogCloses(s, title, 'Escape');
    for (const key of ['Enter', 'touch']) {
      await chooseProject(s, /^Albarda/);
      await whole();
      await s.shot('phone-pending-direct');
      const stay = await s.find(s.t('panel.stay'), n => n.role === 'button');
      if (key === 'touch') await s.hit(stay);
      else {
        await focusThroughTabs(s, stay, 8);
        await s.press('Enter');
      }
      await dialogCloses(s, title, key + ' on the last button');
      const trigger = await pickerTrigger(s);
      if (key === 'Enter') await expectFocus(s, trigger);
    }
  } finally { await s.context.close(); }
}

async function phoneClose(browser, theme) {
  const s = await start(browser, { theme });
  const title = /^Salvare le modifiche/;
  try {
    await load(s, 'gravel-drivetrain');
    await load(s, 'albarda-m');
    await editReach(s, 375, 385);
    await setLargeScale(s);
    await s.page.setViewportSize(phones[0]);
    await pause(s.page, 250);
    await chooseProject(s, /^Albarda/);
    for (const how of ['Escape', 'Enter', 'touch']) {
      await s.press(commandKey + '+w');
      await wholeDialog(s, [title, s.t('close_body')], [/^Salva…$/, s.t('dont_save'), s.t('cancel')]);
      await s.shot('phone-close');
      if (how === 'Escape') await s.press(how);
      else if (how === 'Enter') {
        await focusThroughTabs(s, await s.find(s.t('cancel'), n => n.role === 'button'), 8);
        await s.press(how);
      } else {
        // The browser build saves by offering the file.
        const saved = s.page.waitForEvent('download', { timeout: 7000 });
        await s.hit(await s.find(/^Salva…$/, n => n.role === 'button'));
        await saved;
      }
      await dialogCloses(s, title, how);
    }
  } finally { await s.context.close(); }
}

async function phoneAbout(browser, theme) {
  const s = await start(browser, { viewport: phones[0], theme });
  try {
    for (const how of ['Escape', 'touch']) {
      const field = await s.find(/^Cerca comandi/, n => n.y < 50);
      await s.hit(field);
      await s.press(commandKey + '+a');
      await s.page.keyboard.insertText('informazioni su bikecraft');
      await pause(s.page, 400);
      await s.press('Enter');
      if (!await wait(s.page, 'About', () => dialogOpen(s, /^BikeCraft$/)).catch(() => false)) {
        await s.hit(await s.find(/^Informazioni su BikeCraft/, n => n.y > 22));
      }
      await wholeDialog(s, ['BikeCraft'], ['OK']);
      await s.shot('phone-about');
      if (how === 'Escape') {
        await s.press(how);
        const focused = await wait(s.page, 'Focus back on the search field', async () => {
          const n = await focusedNode(s);
          return n?.role === 'textbox' && n;
        });
        assert.ok(focused.y < 50, JSON.stringify(focused));
      } else await s.hit(await s.find('OK', n => n.role === 'button'));
      await dialogCloses(s, /^BikeCraft$/, how);
    }
  } finally { await s.context.close(); }
}

async function longPicker(browser, theme) {
  const report = [];
  const files = Array.from({ length: 8 }, (_, i) => {
    const data = JSON.parse(fs.readFileSync(path.join(projects, 'albarda-m.json'), 'utf8'));
    data.name = `Langstreckenrahmen ${i + 1} · Sonderanfertigung für die Alpenüberquerung · ${data.name}`;
    return { name: `long-${i + 1}.json`, mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(data)) };
  });
  for (const scale of [1, 1.3, 1.5]) {
    const s = await start(browser, { lang: 'de', theme, scale });
    try {
      for (const [i, file] of files.entries()) {
        const [dialog] = await Promise.all([
          s.page.waitForEvent('filechooser', { timeout: 7000 }),
          s.find(/^Öffnen(?:…| \(|$)/, n => n.role === 'button' && n.y < 50 * scale).then(s.hit),
        ]);
        await dialog.setFiles(file);
        await s.find(new RegExp(`^Langstreckenrahmen ${i + 1} `), n => n.role === 'tab' && n.selected);
      }
      await s.page.setViewportSize(phones[0]);
      await pause(s.page, 370);
      const trigger = await s.find(s.t('open_projects'), n => n.y < 48 * scale);
      await s.hit(trigger);
      const row = n => /^Langstreckenrahmen \d/.test(n.label) && n.role === 'button';
      const top = trigger.y + trigger.h, seen = [];
      const reach = async (key, number) => {
        await s.page.keyboard.press(key);
        await wait(s.page, `${key} reaches ${number}`, async () => {
          const n = await focusedNode(s);
          if (!n || !row(n)) return false;
          // Any row that shows as focused is whole, also on the way.
          assert.ok(n.x >= 0 && n.y >= top && n.x + n.w <= phones[0].width && n.y + n.h <= phones[0].height, JSON.stringify({ scale, key, n }));
          return n.label.startsWith(`Langstreckenrahmen ${number} `);
        });
        seen.push([key, number]);
      };
      const numbers = [1, 2, 3, 4, 5, 6, 7, 8];
      for (const n of numbers) await reach('Tab', n);
      await s.shot('long-picker-last');
      for (const n of [7, 6, 5, 4, 3, 2, 1]) await reach('Shift+Tab', n);
      for (const n of numbers.slice(1)) await reach('ArrowDown', n);
      await reach('ArrowDown', 1);
      await reach('ArrowUp', 8);
      await reach('Home', 1);
      await reach('End', 8);
      await reach('ArrowUp', 7);
      await reach('ArrowUp', 6);
      await s.shot('long-picker-sixth');
      await s.press('Enter');
      const again = await s.find(s.t('open_projects'), n => n.y < 48 * scale);
      if (!again.expanded) await s.hit(again);
      const chosen = await wait(s.page, 'The chosen project', async () => (await tree(s.page)).find(n => row(n) && n.pressed));
      assert.match(chosen.label, /^Langstreckenrahmen 6 /);
      report.push({ scale, steps: seen.length });
    } finally { await s.context.close(); }
  }
  return report;
}

// egui's hidden text input stays where the last field was: a narrower window must not zoom
// the page out to reach it.
async function phoneTyping(browser, theme) {
  const s = await start(browser, { viewport: phones[1], theme, query: { screen: 'work', panel: 'primary' } });
  try {
    await pause(s.page, 1500);
    const field = (await tree(s.page)).filter(n => n.role === 'textbox' && !n.disabled && n.y > 60 && n.y + n.h < 784).sort((a, b) => b.x - a.x)[0];
    await s.page.touchscreen.tap(field.x + field.w - 12, field.y + field.h / 2);
    await pause(s.page, 300);
    await s.page.keyboard.type('5');
    await pause(s.page, 300);
    assert.ok(await s.page.evaluate(() => parseFloat(document.querySelector('body > input').style.left)) > phones[0].width);
    await s.page.setViewportSize(phones[0]);
    await pause(s.page, 900);
    // Before any screenshot: taking one resets the zoom.
    const page = await s.page.evaluate(() => [innerWidth, document.documentElement.scrollWidth, visualViewport.scale]);
    await s.shot('phone-typing');
    assert.deepEqual(page, [phones[0].width, phones[0].width, 1]);
  } finally { await s.context.close(); }
}

(async () => {
  const tests = { picker, settingsMatrix, settingsPopup, checkbox, treeContrast, historyContrast, keyboardMatrix, keyboardLists, reflow, round4Focus, round4Overflow, round4Width, round4Dirty, round4MenuSweep, round4SettingsSweep, round4RibbonSweep, round4Persistent, round4Gutter, round4OverflowActions, phonePending, phoneClose, phoneAbout, longPicker, phoneTyping };
  const selected = (process.env.SHELL_CHECK || Object.keys(tests).join(',')).split(',');
  const themes = (process.env.SHELL_THEME || 'light,dark').split(',');
  const args = ['--disable-features=MacAppCodeSignClone'];
  const channel = process.env.SHELL_CHROME_METAL === '1' ? 'chrome' : undefined;
  if (channel) args.push('--enable-gpu', '--use-angle=metal');
  const browser = await chromium.launch({ headless: true, channel, args });
  const failures = [];
  try {
    for (const name of selected) for (const theme of themes) {
      try {
        const result = await tests[name](browser, theme);
        console.log(JSON.stringify({ name, theme, result: result ?? 'passed' }));
      } catch (error) {
        failures.push({ name, theme, error: String(error.stack) });
        console.error(JSON.stringify(failures.at(-1)));
      }
    }
  } finally { await browser.close(); }
  if (failures.length) process.exitCode = 1;
})().catch(error => { console.error(error); process.exitCode = 1; });
