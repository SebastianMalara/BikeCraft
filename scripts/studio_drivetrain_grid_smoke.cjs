#!/usr/bin/env node
// Drivetrain grids (issue #115): fixed tooth scale, drag/move/remove, presets,
// undo/redo, save/reopen, legacy projects, keyboard, touch and Chrome 200% zoom.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const {setStudioLanguage} = require('./studio_smoke_input.cjs');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || os.tmpdir();
const CELL = 24, PAD = 12, MIN = 8;

const rings = (doc) => doc.drivetrain.chainrings.map((row) => row.teeth);
const cogs = (doc) => doc.drivetrain.cassette.map((row) => row.teeth);

async function changed(page, action) {
  const before = await page.evaluate(() => window.__gridCount);
  await action();
  try {
    await page.waitForFunction((count) => window.__gridCount > count, before, {timeout: 8000});
  } catch (error) {
    const state = await page.evaluate(() => ({status: document.querySelector('[data-drive-status]').textContent,
      error: document.querySelector('#drivetrain-error').textContent, app: document.querySelector('#status').textContent, busy: document.querySelector('#drive-grid').hasAttribute('aria-busy'),
      wizard: document.querySelector('#drivetrain-wizard[open] [role=alert]')?.textContent,
      chips: [...document.querySelectorAll('.drive-chip')].map((node) => node.dataset.teeth)}));
    throw new Error(`Gesture produced no edit: ${JSON.stringify(state)}`, {cause: error});
  }
  await settled(page);
  return page.evaluate(() => window.__grid.document);
}

async function unchanged(page, action, expectedText) {
  const before = await page.evaluate(() => window.__gridCount);
  await action();
  if (expectedText) await page.locator('[data-drive-status]').filter({hasText: expectedText}).waitFor();
  await page.waitForTimeout(150);
  assert.equal(await page.evaluate(() => window.__gridCount), before, 'A refused gesture must not touch the document');
}

async function settled(page) {
  await page.waitForFunction(() => !document.querySelector('#drive-grid').hasAttribute('aria-busy') &&
    !document.querySelector('#save').disabled);
}

const bar = (page, key) => page.locator(`[data-drive-bar="${key}"]`);
const chips = (page, key) => bar(page, key).locator('.drive-chip');
const chip = (page, key, teeth) => bar(page, key).locator(`.drive-chip[data-teeth="${teeth}"]`);

// Scroll the fixed ruler (as a person would) only when `teeth` is out of view, then return its viewport centre.
async function cell(page, key, teeth, scrollIntoView = true) {
  if (scrollIntoView) await bar(page, key).evaluate((node) => node.querySelector('.drive-track').scrollIntoView({block: 'center'}));
  return page.evaluate(([name, count, cellWidth, pad, min]) => {
    const track = document.querySelector(`[data-drive-bar="${name}"] .drive-track`);
    const centre = pad + (count - min) * cellWidth + cellWidth / 2;
    if (centre < track.scrollLeft + 2 * cellWidth || centre > track.scrollLeft + track.clientWidth - 2 * cellWidth) {
      track.scrollLeft = Math.max(0, centre - track.clientWidth / 2);
    }
    const box = track.getBoundingClientRect();
    return {x: box.left + centre - track.scrollLeft, y: box.top + box.height / 2};
  }, [key, teeth, CELL, PAD, MIN]);
}

async function fullSets(page, doc, columns) {
  const layout = await page.locator('.drive-bars').evaluate(bars => {
    const groups = [...bars.querySelectorAll('.drive-bar')];
    return {sideBySide: Math.abs(groups[0].getBoundingClientRect().top - groups[1].getBoundingClientRect().top) < 1,
      width: bars.clientWidth,
      sets: groups.map(group => {
        const list = group.querySelector('.drive-installed');
        const bounds = list.getBoundingClientRect();
        const parts = [...list.querySelectorAll('button')];
        return {teeth:parts.map(part => Number(part.dataset.teeth)).sort((a,b) => a-b),
          selected:parts.filter(part => part.getAttribute('aria-pressed') === 'true').map(part => Number(part.dataset.teeth)),
          fits:list.scrollWidth <= list.clientWidth && parts.every(part => {
            const box = part.getBoundingClientRect();
            return box.width >= 44 && box.height >= 44 &&
              box.left >= bounds.left - 1 && box.right <= bounds.right + 1 &&
              box.top >= bounds.top - 1 && box.bottom <= bounds.bottom + 1;
          })};
      })};
  });
  assert.deepEqual(layout.sets.map(set => set.teeth), [rings(doc), cogs(doc)].map(set => [...set].sort((a,b) => a-b)));
  assert.deepEqual(layout.sets.map(set => set.selected), [[rings(doc)[doc.drivetrain.selected_chainring]],
    [cogs(doc)[doc.drivetrain.selected_cog]]]);
  assert.ok(layout.sets.every(set => set.fits), JSON.stringify(layout));
  if (columns !== undefined) assert.equal(layout.sideBySide, columns === 2, JSON.stringify(layout));
}

async function centre(locator, scrollIntoView = true) {
  if (scrollIntoView) await locator.evaluate((node) => node.closest('[data-drive-bar]').querySelector('.drive-track').scrollIntoView({block: 'center'}));
  const box = await locator.boundingBox();
  return {x: box.x + box.width / 2, y: box.y + box.height / 2};
}

async function mouseDrag(page, from, to) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, {steps: 5});
  await page.mouse.move(to.x, to.y, {steps: 5});
  await page.mouse.up();
}

async function touchDrag(page, from, to) {
  const session = await page.context().newCDPSession(page);
  const touch = (x, y) => [{x, y, id: 1}];
  await session.send('Input.dispatchTouchEvent', {type: 'touchStart', touchPoints: touch(from.x, from.y)});
  for (let step = 1; step <= 10; step++) {
    await session.send('Input.dispatchTouchEvent', {
      type: 'touchMove', touchPoints: touch(from.x + (to.x - from.x) * step / 10, from.y + (to.y - from.y) * step / 10),
    });
  }
  await session.send('Input.dispatchTouchEvent', {type: 'touchEnd', touchPoints: []});
  await session.detach();
}

// The target cell is resolved first: scrolling the ruler to reach it must not move the grabbed part.
async function dragChip(page, drag, key, from, to) {
  const target = await cell(page, key, to);
  const start = await centre(chip(page, key, from));
  return drag(page, start, target);
}

async function dragNew(page, drag, source, key, teeth) {
  let target = await cell(page, key, teeth);
  let start = await centre(source);
  if (!await source.evaluate((el, point) => el.contains(document.elementFromPoint(point.x, point.y)), start)) {
    // At high zoom, centering the ruler can put the drag handle under the sheet tools.
    // Place the handle at the start of the scrollable content before reading both points.
    await source.evaluate(el => el.scrollIntoView({block: 'start', inline: 'nearest'}));
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    target = await cell(page, key, teeth, false);
    start = await centre(source, false);
  }
  assert.ok(await source.evaluate((el, point) => el.contains(document.elementFromPoint(point.x, point.y)), start));
  return drag(page, start, target);
}

async function catalogWitness(page) {
  const banner = page.locator('#static-demo-banner button');
  if (await banner.isVisible()) await banner.press('Enter');
  await page.locator('#panel-drivetrain > summary').press('Enter');
  await page.locator('#attach-drivetrain').press('Enter');
  const dialog = page.locator('#drivetrain-wizard');
  const field = key => dialog.locator(`[data-drive-wizard="${key}"]`);
  const next = dialog.locator('button[data-l10n="wizard.next"]');
  const back = dialog.locator('button[data-l10n="wizard.back"]');
  const apply = dialog.locator('button[data-l10n="special.catalog.apply"]');
  const shot = name => page.screenshot({path:path.join(artifacts, `catalog-${name}.png`), animations:'disabled'});
  const advance = async () => {
    await dialog.locator('button[data-l10n="wizard.next"]:enabled').waitFor();
    await next.press('Enter');
  };

  await advance();
  await field('frontTeeth').fill('40 / 24');
  await advance();
  await field('rearTeeth').fill('11 / 13 / 15 / 17 / 19 / 21 / 24 / 28 / 32 / 36');
  await advance();
  await dialog.locator('[data-drive-wizard="rear_derailleur"]:enabled').waitFor();
  assert.equal(await field('rear_derailleur').locator('option[value="shimano-rd-r9250"]').count(), 0);
  await dialog.locator('.drive-compat-toggle input').press('Space');
  await field('rear_derailleur').selectOption('shimano-rd-r9250');
  assert.ok(await dialog.locator('a').count() > 0);
  await advance();
  await dialog.locator('[data-l10n="driveWizard.incompatible"]').waitFor();
  assert.ok(await apply.isEnabled());
  assert.ok(await dialog.locator('[data-fit-status="error"]').count());
  await shot('incompatible-derailleur');
  const incompatible = await changed(page, () => apply.press('Enter'));
  assert.equal(incompatible.drivetrain.catalog.rear_derailleur_id, 'shimano-rd-r9250');
  await dialog.waitFor({state:'hidden'});
  await changed(page, () => page.locator('#undo-edit').press('Enter'));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('it');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  assert.equal(await page.locator('html').getAttribute('lang'), 'it');
  await setStudioLanguage(page, 'en');
  assert.ok(!(await page.evaluate(() => window.__grid.document)).drivetrain);

  await page.locator('#attach-drivetrain').press('Enter');
  await field('type').selectOption('internal');
  await advance();
  await advance();
  await field('product').selectOption('pinion-p1.18');
  await field('internalGear').selectOption('1');
  await field('rearTeeth').fill('20');
  await advance();
  await field('gearbox_mount').selectOption('none');
  await advance();
  await dialog.locator('[data-l10n="driveWizard.incompatible"]').waitFor();
  assert.ok(await apply.isEnabled());
  await shot('incompatible-gearbox');
  await back.press('Enter');
  await field('gearbox_mount').selectOption('pinion_classic');
  await next.press('Enter');
  await dialog.locator('[data-l10n="driveWizard.fitUnknown"]').waitFor();
  await shot('review-gearbox');
  const doc = await changed(page, () => apply.press('Enter'));
  assert.equal(doc.drivetrain.catalog.internal_drive.id, 'pinion-p1.18');
  assert.equal(doc.drivetrain.catalog.internal_drive.gear_index, 1);
  assert.equal(await page.evaluate(() => window.__grid.drivetrain.metrics.selected.internal_gear_index), 1);
  await page.locator('#change-drivetrain').press('Enter');
  assert.equal(await field('type').inputValue(), 'internal');
  await next.press('Enter');
  await next.press('Enter');
  assert.equal(await field('product').inputValue(), 'pinion-p1.18');
  assert.equal(await field('internalGear').inputValue(), '1');
  await shot('prefilled-gearbox');
  await page.keyboard.press('Escape');
}

async function witness(page, mode) {
  const touch = ['mobile', 'landscape'].includes(mode);
  const drag = touch ? touchDrag : mouseDrag;
  const undo = page.locator('#undo-edit'), redo = page.locator('#redo-edit');
  const status = page.locator('[data-drive-status]');
  const shot = async (name) => {
    const file = path.join(artifacts, `drivetrain-grid-${name}-${mode}.png`);
    if (mode !== 'zoom') return page.screenshot({path: file, animations: 'disabled'});
    // Preserve the current scroll position and capture the real 200% viewport at high resolution.
    const session = await page.context().newCDPSession(page);
    const {data} = await session.send('Page.captureScreenshot', {format: 'png'});
    await session.detach();
    return fs.writeFileSync(file, Buffer.from(data, 'base64'));
  };

  await shot('start');
  const banner = page.locator('#static-demo-banner');
  if (await banner.isVisible()) await banner.locator('button').press('Enter');
  const drawingState = () => page.locator('#drawing').evaluate(el => {
    const {width,height} = el.getBoundingClientRect();
    return {width,height,viewBox:el.querySelector('svg').getAttribute('viewBox')};
  });
  const drawingBefore = await drawingState();
  await page.locator('#panel-drivetrain > summary').press('Enter');
  await shot('card');
  await page.locator('#attach-drivetrain:visible').waitFor();
  assert.equal(await page.locator('#drive-grid').isHidden(), true);
  assert.equal(await page.locator('[data-catalog-panel=drivetrain]').isHidden(), true);
  assert.equal(await page.locator('#open-power-unit').isHidden(), true);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const placement = await page.locator('#panel-drivetrain').evaluate(panel => {
    const {x,y,width,height,right,bottom} = panel.getBoundingClientRect();
    return {width,x,right,bottom,layout:panel.dataset.panelLayout,innerWidth,innerHeight,
      centred:Math.abs(x+width/2-innerWidth/2)<1 && Math.abs(y+height/2-innerHeight/2)<1};
  });
  assert.equal(placement.layout, 'tall');
  const widthOk = placement.width <= 420;
  assert.ok(widthOk && placement.x >= 0 && placement.right <= placement.innerWidth
    && placement.bottom <= placement.innerHeight && (placement.innerWidth <= 760 || placement.centred), JSON.stringify(placement));
  assert.deepEqual(await drawingState(),drawingBefore);
  await shot('add');
  const dialog = page.locator('#drivetrain-wizard');
  const next = dialog.locator('button[data-l10n="wizard.next"]');
  const apply = dialog.locator('button[data-l10n="special.catalog.apply"]:enabled');
  const field = key => dialog.locator(`[data-drive-wizard="${key}"]`);
  const pressNext = () => next.and(page.locator(':enabled')).press('Enter');
  const advance = async name => { await pressNext(); await shot(name); };
  const cancel = async () => { await page.keyboard.press('Escape'); await dialog.waitFor({state:'hidden'}); };
  for (const [type, nextCount] of [['internal', 2], ['powershift', 2], ['schlumpf', 1]]) {
    await page.locator('#attach-drivetrain').press('Enter');
    await field('type').selectOption(type);
    for (let step = 0; step < nextCount; step++) await pressNext();
    if (await field('product').isDisabled()) {
      await pressNext();
      await dialog.locator('[role=status]').filter({hasText:'Scegli un prodotto'}).waitFor();
    }
    await shot(type);
    await cancel();
    assert.equal(await page.locator('#attach-drivetrain:focus').count(), 1);
    assert.ok(!(await page.evaluate(() => window.__grid.document)).drivetrain);
  }

  if (touch) await page.locator('#attach-drivetrain').tap();
  else await page.locator('#attach-drivetrain').press('Enter');
  await shot('type');
  await advance('front');
  await field('frontTeeth').fill('40 / 40');
  await next.press('Enter');
  assert.equal(await field('frontTeeth').evaluate(input => input.validity.customError), true);
  await field('frontTeeth').fill('40 / 24');
  await advance('rear');
  await dialog.locator('button[data-l10n="wizard.back"]').press('Enter');
  assert.equal(await field('frontTeeth').inputValue(), '40 / 24');
  await pressNext();
  await pressNext();
  await advance('review');
  await apply.waitFor();
  let doc = await changed(page, () => apply.press('Enter'));
  assert.deepEqual(rings(doc), [40, 24]);
  assert.equal(doc.drivetrain.cassette.length, 10);
  const original = doc;
  const edit = bar(page, 'chainrings').locator('.drive-edit-teeth');
  await edit.fill('41');
  doc = await changed(page, () => edit.press('Enter'));
  assert.deepEqual(rings(doc), [41, 24]);
  assert.match(await page.locator('[data-drive-ratio]').innerText(), /41 \/ 19/);
  const updated = doc;
  await shot('direct-edit');

  for (const type of ['single_speed', 'belt']) {
    await page.locator('#change-drivetrain').press('Enter');
    assert.equal(await field('type').inputValue(), 'derailleur');
    await field('type').selectOption(type);
    await advance(type + '-front');
    assert.equal(await field('frontTeeth').inputValue(), '41');
    await advance(type + '-rear');
    await pressNext();
    if (type === 'belt') await pressNext();
    await apply.waitFor();
    doc = await changed(page, () => apply.press('Enter'));
    assert.equal(doc.drivetrain.sizing.mode, type);
    assert.equal(doc.drivetrain.cassette.length, 1);
    assert.deepEqual(doc.previous_drivetrain.drivetrain, updated.drivetrain);
    await shot(type + '-installed');
    const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
    const buffer = fs.readFileSync(await download.path());
    await changed(page, () => page.locator('#file').setInputFiles({name:'setup.json', mimeType:'application/json', buffer}));
    doc = await changed(page, () => page.locator('#restore-drivetrain').press('Enter'));
    assert.deepEqual(doc.drivetrain, updated.drivetrain);
    assert.equal(doc.previous_drivetrain.drivetrain.sizing.mode, type);
    await shot(type + '-restored');
  }
  await edit.fill('40');
  doc = await changed(page, () => edit.press('Enter'));


  assert.equal(await page.locator('#panel-drivetrain[open] #drive-grid[open] [data-drive-bar]').count(), 2);
  assert.equal(await page.locator('.board #drive-grid').count(), 0);
  await fullSets(page, doc, ['desktop', 'landscape'].includes(mode) ? 2 : 1);
  await shot('mounted');

  for (const key of ['chainrings', 'cassette']) await bar(page, key).locator('details > summary').press('Enter');
  // Fixed scale: a part's cell does not move when other parts come and go.
  const left40 = await chip(page, 'chainrings', 40).evaluate((node) => node.style.left);
  const rulerWidth = await bar(page, 'chainrings').locator('.drive-ruler').evaluate((node) => node.style.width);
  assert.equal(left40, `${PAD + (40 - MIN) * CELL}px`);

  // Fully hidden parts offer a jump; a partially visible chip remains directly reachable.
  const visibleTeeth = () => chips(page, 'chainrings').evaluateAll((nodes) => {
    const view = nodes[0].closest('.drive-track').getBoundingClientRect();
    return nodes.map((node) => {
      const box = node.getBoundingClientRect();
      return {teeth: Number(node.dataset.teeth), inside: box.right > view.left + 1 && box.left < view.right - 1};
    });
  });
  const hidden = (await visibleTeeth()).filter((part) => !part.inside);
  const indicators = bar(page, 'chainrings').locator('.drive-jump:not([hidden])');
  assert.equal(await indicators.count(), hidden.length ? 1 : 0, 'Exactly the sides with hidden parts offer a jump');
  if (hidden.length) {
    await indicators.first().click();
    await page.waitForFunction(([teeth]) => {
      const node = document.querySelector(`[data-drive-bar="chainrings"] .drive-chip[data-teeth="${teeth}"]`);
      const view = node.closest('.drive-track').getBoundingClientRect();
      const box = node.getBoundingClientRect();
      return box.left >= view.left - 1 && box.right <= view.right + 1;
    }, [hidden[0].teeth]);
  }
  const scrollRight = bar(page, 'chainrings').getByRole('button', {name: 'Scorri la griglia a destra'});
  const trackNode = bar(page, 'chainrings').locator('.drive-track');
  const beforeScroll = await trackNode.evaluate((node) => node.scrollLeft);
  await scrollRight.click();
  await page.waitForFunction((before) => document.querySelector('[data-drive-bar="chainrings"] .drive-track').scrollLeft > before, beforeScroll);
  assert.match(await bar(page, 'chainrings').innerText(), /La griglia scorre/);

  // Explicit reset: the bar empties without touching the document; the first drop replaces the rings.
  // Acceptance: from the emptied bar, drag a chainring to 50 (1× 50), then another to 42 (2× 50/42).
  await bar(page, 'chainrings').getByRole('button', {name: 'Svuota corone'}).click();
  assert.equal(await chips(page, 'chainrings').count(), 0);
  assert.deepEqual(rings(await page.evaluate(() => window.__grid.document)), [40, 24]);
  const source = bar(page, 'chainrings').locator('.drive-source');
  doc = await changed(page, async () => dragNew(page, drag, source, 'chainrings', 50));
  assert.deepEqual(rings(doc), [50]);
  assert.match(await bar(page, 'chainrings').locator('.drive-count').innerText(), /1× 50/);
  assert.equal(await chip(page, 'chainrings', 50).getAttribute('aria-pressed'), 'true');
  assert.equal(doc.drivetrain.selected_chainring, 0);
  doc = await changed(page, async () => dragNew(page, drag, source, 'chainrings', 42));
  assert.deepEqual(rings(doc), [50, 42]);
  assert.match(await bar(page, 'chainrings').locator('.drive-count').innerText(), /2× 50\/42/);
  assert.equal(await chip(page, 'chainrings', 50).evaluate((node) => node.style.left), `${PAD + (50 - MIN) * CELL}px`);
  assert.equal(await bar(page, 'chainrings').locator('.drive-ruler').evaluate((node) => node.style.width), rulerWidth);
  await fullSets(page, doc);
  await shot('two-rings');
  const twoRings = doc;

  // One gesture is one undo step.
  doc = await changed(page, () => undo.press('Enter'));
  assert.deepEqual(rings(doc), [50]);
  doc = await changed(page, () => redo.press('Enter'));
  assert.deepEqual(doc, twoRings);

  // Move with a drag; a taken cell is refused and leaves the document untouched.
  doc = await changed(page, async () => dragChip(page, drag, 'chainrings', 42, 44));
  assert.deepEqual(rings(doc), [50, 44]);
  await unchanged(page, async () => dragChip(page, drag, 'chainrings', 44, 50), 'già occupata');
  assert.deepEqual(rings(await page.evaluate(() => window.__grid.document)), [50, 44]);

  // Keyboard: arrows move one tooth, Shift moves five, Delete removes, and focus follows the part.
  await chip(page, 'chainrings', 44).focus();
  doc = await changed(page, () => page.keyboard.press('ArrowLeft'));
  assert.deepEqual(rings(doc), [50, 43]);
  assert.equal(await chip(page, 'chainrings', 43).evaluate((node) => node === document.activeElement), true);
  doc = await changed(page, () => page.keyboard.press('Shift+ArrowLeft'));
  assert.deepEqual(rings(doc), [50, 38]);
  // Undo/redo shortcuts pressed on a part keep the focus on a part of the same bar.
  const focusedChip = (teeth) => page.waitForFunction((count) => {
    const node = document.activeElement;
    return node?.classList.contains('drive-chip') && node.dataset.teeth === String(count) &&
      node.closest('[data-drive-bar]').dataset.driveBar === 'chainrings';
  }, teeth);
  doc = await changed(page, () => page.keyboard.press('Control+z'));
  assert.deepEqual(rings(doc), [50, 43]);
  await focusedChip(43);
  await shot('undo');
  doc = await changed(page, () => page.keyboard.press('Control+Shift+z'));
  assert.deepEqual(rings(doc), [50, 38]);
  await focusedChip(38);
  const keptRow = doc.drivetrain.chainrings[0];
  doc = await changed(page, () => page.keyboard.press('Delete'));
  assert.deepEqual(rings(doc), [50]);
  assert.deepEqual(doc.drivetrain.chainrings[0], keptRow);
  // The last ring cannot be removed: a drivetrain needs one.
  assert.equal(await bar(page, 'chainrings').getByRole('button', {name: /^Rimuovi la corona/}).isDisabled(), true);
  await unchanged(page, () => chip(page, 'chainrings', 50).press('Delete'), 'Serve almeno una corona');
  doc = await changed(page, () => undo.press('Enter'));
  assert.deepEqual(rings(doc), [50, 38]);
  doc = await changed(page, () => redo.press('Enter'));
  assert.deepEqual(rings(doc), [50]);

  // Removal by dragging a part off the bar (two rings first).
  doc = await changed(page, async () => dragNew(page, drag, source, 'chainrings', 42));
  assert.deepEqual(rings(doc), [50, 42]);
  const from = await centre(chip(page, 'chainrings', 42));
  const trackBox = await bar(page, 'chainrings').locator('.drive-track').boundingBox();
  const out = {x: trackBox.x + trackBox.width / 2, y: trackBox.y - 90};
  doc = await changed(page, () => drag(page, from, out));
  assert.deepEqual(rings(doc), [50]);

  // Touch and keyboard alternative without dragging: choose the teeth, then place.
  await source.press('Enter');
  const place = bar(page, 'chainrings').locator('.drive-place input');
  await place.waitFor();
  await place.fill('50');
  await page.locator('[data-drive-bar="chainrings"] .drive-form-state').filter({hasText: 'occupata'}).waitFor();
  await place.fill('36');
  doc = await changed(page, () => place.press('Enter'));
  assert.deepEqual(rings(doc), [50, 36]);
  assert.equal(await chip(page, 'chainrings', 36).evaluate((node) => node === document.activeElement), true);
  await source.press('Space');
  await place.press('Escape');
  assert.equal(await source.evaluate((node) => node === document.activeElement), true);
  // −/+ buttons move the active part (50) one tooth: a non-drag path for touch.
  doc = await changed(page, () => bar(page, 'chainrings').getByRole('button', {name: /verso destra/}).click());
  assert.deepEqual(rings(doc), [51, 36]);
  doc = await changed(page, () => bar(page, 'chainrings').getByRole('button', {name: /verso sinistra/}).click());
  assert.deepEqual(rings(doc), [50, 36]);

  // Ring limit.
  doc = await changed(page, () => bar(page, 'chainrings').getByRole('button', {name: /3× 48/}).click());
  assert.deepEqual(rings(doc), [48, 36, 26]);
  assert.equal(await source.isDisabled(), true);
  assert.equal((await bar(page, 'chainrings').locator('.drive-ruler').evaluate((node) => node.style.width)), rulerWidth);

  // Cassette: same mechanism, count derived from the placed parts.
  const cogSource = bar(page, 'cassette').locator('.drive-source');
  await bar(page, 'cassette').getByRole('button', {name: 'Svuota cassetta'}).click();
  assert.equal(await chips(page, 'cassette').count(), 0);
  for (const teeth of [11, 13, 15]) {
    doc = await changed(page, async () => dragNew(page, drag, cogSource, 'cassette', teeth));
  }
  assert.deepEqual(cogs(doc), [11, 13, 15]);
  assert.match(await bar(page, 'cassette').locator('.drive-count').innerText(), /Pignoni: 3 · 11–15/);
  const chainlines = doc.drivetrain.cassette.map((row) => row.chainline_mm);
  assert.ok(chainlines[0] > chainlines[1] && chainlines[1] > chainlines[2], 'smaller sprockets sit further out');
  await cogSource.press('Enter');
  const cogInput = bar(page, 'cassette').locator('.drive-place input');
  await cogInput.fill('17');
  doc = await changed(page, () => cogInput.press('Enter'));
  assert.deepEqual(cogs(doc), [11, 13, 15, 17]);
  // A tap on the ruler places the part while the placement form is open (touch path).
  await cogSource.click();
  await cogInput.fill('19');
  const tap = await cell(page, 'cassette', 19);
  doc = await changed(page, () => page.mouse.click(tap.x, tap.y));
  assert.deepEqual(cogs(doc), [11, 13, 15, 17, 19]);
  await shot('cassette');

  // Each bar has its own presets under Advanced.
  doc = await changed(page, () => bar(page, 'chainrings').getByRole('button', {name: /2× 50\/34/}).click());
  assert.deepEqual(rings(doc), [50, 34]);
  doc = await changed(page, () => bar(page, 'cassette').getByRole('button', {name: /11–42 gravel/}).click());
  assert.deepEqual(cogs(doc), [11, 13, 15, 17, 19, 21, 24, 28, 32, 36, 42]);
  assert.deepEqual(rings(doc), [50, 34]);
  await chip(page, 'cassette', 42).focus();
  doc = await changed(page, () => page.keyboard.press('ArrowRight'));
  assert.deepEqual(cogs(doc).slice(-2), [36, 43]);
  doc = await changed(page, async () => dragChip(page, drag, 'chainrings', 34, 32));
  assert.deepEqual(rings(doc), [50, 32]);
  await shot('presets');

  // Check a wide 1× cassette with the ruler collapsed, then resize and reflow.
  doc = await changed(page, () => bar(page, 'chainrings').locator('[data-preset="gravel1x"]').click());
  doc = await changed(page, () => bar(page, 'cassette').locator('[data-preset="mtb12"]').click());
  const toggleRulers = async () => {
    for (const key of ['chainrings', 'cassette']) await bar(page, key).locator('details > summary').press('Enter');
  };
  await toggleRulers();
  await fullSets(page, doc, mode === 'landscape' ? 2 : 1);
  await page.locator('#panel-drivetrain > .section-content').evaluate(node => { node.scrollTop = 0; });
  await shot(mode === 'landscape' ? 'full-cassette-two-columns' : 'full-cassette-stacked');
  if (mode === 'desktop') {
    const east = page.locator('#panel-drivetrain > [data-edge="e"]');
    for (let i = 0; i < 7; i++) await east.press('Shift+ArrowRight');
    await fullSets(page, doc, 2);
    await shot('full-cassette-two-columns');
    for (let i = 0; i < 7; i++) await east.press('Shift+ArrowLeft');
    await fullSets(page, doc, 1);
  }
  const compact = bar(page, 'cassette').locator('.drive-installed-part[data-teeth="52"]');
  doc = await changed(page, () => touch ? compact.tap() : compact.press('Enter'));
  assert.equal(cogs(doc)[doc.drivetrain.selected_cog], 52);
  await fullSets(page, doc);
  doc = await changed(page, () => compact.press('ArrowLeft'));
  assert.equal(cogs(doc)[doc.drivetrain.selected_cog], 51);
  await fullSets(page, doc);
  await toggleRulers();
  doc = await changed(page, () => bar(page, 'cassette').locator('[data-preset="gravel"]').click());
  doc = await changed(page, () => bar(page, 'chainrings').locator('[data-preset="road2x"]').click());
  doc = await changed(page, () => chip(page, 'chainrings', 34).press('Shift+ArrowLeft'));
  doc = await changed(page, () => chip(page, 'chainrings', 29).press('ArrowRight'));
  doc = await changed(page, () => chip(page, 'chainrings', 30).press('ArrowRight'));
  doc = await changed(page, () => chip(page, 'chainrings', 31).press('ArrowRight'));
  await fullSets(page, doc);

  // Selecting a part sets the active gear and the ratio line follows.
  doc = await changed(page, () => chip(page, 'cassette', 13).click());
  assert.equal(doc.drivetrain.selected_cog, 1);
  doc = await changed(page, () => chip(page, 'chainrings', 32).click());
  assert.equal(doc.drivetrain.selected_chainring, 1);
  assert.match(await page.locator('[data-drive-ratio]').innerText(), /32 \/ 13/);
  assert.equal(await page.locator('#drivetrain-gears').count(), 1);

  // Study dimensions follow the selected elements in the card.
  await page.locator('.drive-dimensions > summary').press('Enter');
  const line = page.locator('#drivetrain-chainrings-1-chainline_mm');
  assert.equal(await line.isVisible(), true);
  assert.equal(await page.locator('#drivetrain-chainrings-0-chainline_mm').isVisible(), false);
  assert.equal(await page.locator('#drivetrain-chainrings-1-teeth').count(), 0);
  // The legend of the visible row follows the tooth count even when the row count is unchanged.
  const legend = page.locator('#drivetrain-chainrings fieldset:not([hidden]) legend');
  assert.match(await legend.textContent(), /32 denti/);
  doc = await changed(page, () => bar(page, 'chainrings').getByRole('button', {name: /2× 46\/30/}).click());
  assert.deepEqual(rings(doc), [46, 30]);
  assert.match(await legend.textContent(), /30 denti/);
  doc = await changed(page, () => undo.press('Enter'));
  assert.deepEqual(rings(doc), [50, 32]);
  assert.match(await legend.textContent(), /32 denti/);

  // Save and reopen keep ratios, chainlines and every other setting.
  const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = JSON.parse(fs.readFileSync(await file.path(), 'utf8'));
  assert.deepEqual(saved, doc);
  await changed(page, () => page.locator('#file').setInputFiles({name: 'bike.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(original))}));
  assert.deepEqual(rings(await page.evaluate(() => window.__grid.document)), [40, 24]);
  doc = await changed(page, () => page.locator('#file').setInputFiles({name: 'bike.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(saved))}));
  assert.deepEqual(doc, saved);
  await shot('reopened');
  assert.match(await page.locator('#drivetrain-chainrings fieldset:not([hidden]) legend').textContent(), /32 denti/, 'Reopen with the same row count updates the legend');
  assert.deepEqual(await chips(page, 'chainrings').evaluateAll((nodes) => nodes.map((node) => Number(node.dataset.teeth))), [32, 50]);

  // Legacy project: unsorted rows, custom chain lines, envelopes and bolt heads survive an unrelated gesture.
  const legacy = structuredClone(saved);
  legacy.drivetrain.chainrings = [
    {teeth: 36, chainline_mm: 52, thickness_mm: 3, outer_diameter_mm: 160, bolt_heads: {count: 4, bolt_circle_mm: 64, head_diameter_mm: 10, inward_projection_mm: 3, phase_offset_deg: 0}},
    {teeth: 24, chainline_mm: 40, thickness_mm: 3},
  ];
  legacy.drivetrain.selected_chainring = 0;
  doc = await changed(page, () => page.locator('#file').setInputFiles({name: 'legacy.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(legacy))}));
  assert.deepEqual(doc.drivetrain.chainrings, legacy.drivetrain.chainrings);
  doc = await changed(page, () => bar(page, 'cassette').getByRole('button', {name: /11–32 strada/}).click());
  assert.deepEqual(doc.drivetrain.chainrings, legacy.drivetrain.chainrings, 'Untouched bar must be byte-identical');
  doc = await changed(page, async () => dragNew(page, drag, bar(page, 'chainrings').locator('.drive-source'), 'chainrings', 30));
  assert.deepEqual(rings(doc), [36, 30, 24]);
  assert.deepEqual(doc.drivetrain.chainrings[0], legacy.drivetrain.chainrings[0]);
  assert.deepEqual(doc.drivetrain.chainrings[2], legacy.drivetrain.chainrings[1]);
  assert.equal(doc.drivetrain.selected_chainring, 0);
  for (const key of ['crank_length_mm', 'q_factor_mm', 'cadence_rpm', 'chain_pitch_mm', 'sizing', 'rear_derailleur', 'front_derailleur', 'pedal_fit']) {
    assert.deepEqual(doc.drivetrain[key], legacy.drivetrain[key]);
  }

  // Dense legacy layout: an impossible placement is refused with a message and recovered by reopening.
  const dense = structuredClone(saved);
  dense.drivetrain.cassette = Array.from({length: 10}, (_, index) => ({teeth: 11 + index, chainline_mm: 7 + index * 15, thickness_mm: 14}));
  dense.drivetrain.selected_cog = 0;
  doc = await changed(page, () => page.locator('#file').setInputFiles({name: 'dense.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(dense))}));
  await unchanged(page, async () => dragNew(page, drag, cogSource, 'cassette', 30), 'spazio per le linee catena');
  assert.deepEqual(await page.evaluate(() => window.__grid.document), doc);
  doc = await changed(page, () => page.locator('#file').setInputFiles({name: 'bike.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(saved))}));
  assert.equal(await status.innerText().then((value) => value.includes('spazio')), false);

  // Layout: no page-level horizontal scroll and no clipped grid at this size.
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'page overflows horizontally');
  assert.ok(await page.locator('#drive-grid').evaluate((node) => node.scrollWidth <= node.clientWidth), 'grid section overflows');
  // The tracks scroll inside themselves and are reachable from the keyboard.
  assert.equal(await bar(page, 'chainrings').locator('.drive-track').getAttribute('tabindex'), '0');
  // Return to the crank settings, then close the card from the keyboard.
  await page.locator('[data-drive-more]').press('Enter');
  assert.equal(await page.locator('#panel-drivetrain').getAttribute('open'), '');
  assert.equal(await page.locator('#drivetrain-crank_length_mm:focus').count(), 1);
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#panel-drivetrain:not([open]) > summary:focus').count(), 1);
  await shot('closed');

  if (mode === 'desktop') {
    // A manually resized card stays the same size when a bare project opens.
    const palette = page.locator('#panel-drivetrain');
    await palette.locator(':scope > summary').press('Enter');
    const size = async () => {
      const {x, y, width, height} = await palette.boundingBox();
      return {x, y, width, height};
    };
    const fitted = await size();
    const frame = fs.readFileSync(path.join(__dirname, '../examples/tandem-reference-frame.json'));
    await changed(page, () => page.locator('#file').setInputFiles({name:'frame.json', mimeType:'application/json', buffer:frame}));
    assert.deepEqual(await size(), fitted);
    await page.locator('#attach-drivetrain').press('Enter');
    for (const language of ['en', 'de', 'es', 'fr', 'pt', 'it']) {
      await setStudioLanguage(page, language);
      assert.equal(await dialog.locator('h2').evaluate(node => node.textContent === node.dataset.l10n), false);
      assert.equal(await field('type').locator('option').count(), 6);
      assert.ok(await field('type').locator('option').evaluateAll(nodes =>
        nodes.every(node => node.textContent !== node.dataset.l10n)));
      await shot('locale-' + language);
    }
    await cancel();
    assert.deepEqual(await size(), fitted);
    await shot('manual-size-empty');
  }
}

(async () => {
  fs.mkdirSync(artifacts, {recursive: true});
  const modes = (process.env.GRID_MODES || "desktop,landscape,mobile,zoom").split(",");
  for (const mode of modes) {
    const zoom = mode === 'zoom';
    const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-grid-')) : null;
    const browser = zoom ? null : await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
    const context = zoom
      ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel: 'chrome', viewport: null,
          args: ['--window-size=1440,1000', '--force-device-scale-factor=2']})
      : await browser.newContext({locale: 'it-IT', viewport: mode === 'mobile' ? {width:720, height:500} : mode === 'landscape' ? {width:844, height:390} : {width:1366, height:768}, deviceScaleFactor: mode === 'mobile' ? 5 : mode === 'landscape' ? 3 : 2, hasTouch: ['mobile', 'landscape'].includes(mode)});
    try {
      const page = zoom ? context.pages()[0] : await context.newPage();
      if (zoom) {
        await page.goto('chrome://settings/');
        await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
        await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
      }
      await page.addInitScript(() => document.addEventListener('bikecraft:preview', (event) => {
        window.__grid = event.detail;
        window.__gridCount = (window.__gridCount || 0) + 1;
      }));
      const errors = [];
      page.on('pageerror', (error) => errors.push(error.stack ?? error.message));
      page.on('dialog', (dialog) => dialog.accept()); // Opening a file over unsaved edits asks before discarding.
      await page.goto(base);
      await page.waitForFunction(() => window.__grid && !document.querySelector('#save').disabled);
      if (zoom) assert.deepEqual(await page.evaluate(() => [innerWidth, devicePixelRatio]), [720, 4]);
      if (mode === 'catalog') await catalogWitness(page);
      else await witness(page, mode);
      assert.deepEqual(errors, [], `Page errors in ${mode}`);
    } finally {
      await context.close();
      if (browser) await browser.close();
      if (profile) fs.rmSync(profile, {recursive: true, force: true});
    }
  }
  console.log('Drivetrain grids passed (' + modes.join(', ') + ').');
})().catch((error) => { console.error(error); process.exitCode = 1; });
