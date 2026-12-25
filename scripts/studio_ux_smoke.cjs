#!/usr/bin/env node
// Run against a local Studio server with Playwright available in NODE_PATH.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const { chromium } = require('playwright');
const {addDefaultDrivetrain, clickDrawingPart, studioEntryUrl, setStudioLanguage} = require('./studio_smoke_input.cjs');

const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const panelIds = [
  'topology', 'geometry', 'tubes', 'seat-stays', 'chain-stays', 'fork', 'headset', 'stem',
  'cockpit', 'seating', 'seatpost', 'wheels', 'drivetrain', 'brakes', 'accessories', 'mass', 'rider', 'project',
].map(name => 'panel-' + name);
const selector = '.inspector-section';

function waitUntilReady(page) {
  return page.waitForFunction(() => !document.querySelector('#save').disabled);
}

const serverCalculations = [];
async function observePreview(page) {
    await page.addInitScript(() => {
      window.__previewSequence = 0;
      window.__riderCalls = 0;
      document.addEventListener('bikecraft:preview', ({detail}) => {
        window.__lastPreview = detail;
        window.__previewSequence++;
      });
      const NativeWorker = window.Worker;
      const held = [];
      window.__heldCoreCount = () => held.length;
      window.__releaseCore = (newestFirst = false) => {
        const responses = held.splice(0);
        if (newestFirst) responses.reverse();
        responses.forEach(deliver => deliver());
      };
      window.Worker = class extends NativeWorker {
        postMessage(packet, ...options) {
          if (packet.payload?.operation === 'project.rider') window.__riderCalls++;
          if (packet.payload?.operation === 'frame.connectivity') window.__connectivityCalls = (window.__connectivityCalls || 0) + 1;
          if (packet.payload?.operation === 'frame.connectivity' && window.__failConnectivity) window.__failConnectivityId = packet.id;
          if (packet.payload?.operation === 'frame.miter') window.__miterPayload = packet.payload.payload;
          if (packet.payload?.operation === 'studio.rider_animation') {
            window.__riderAnimationPayload = packet.payload.payload;
          }
          super.postMessage(packet, ...options);
        }
        addEventListener(type, listener, options) {
          if (type !== 'message') return super.addEventListener(type, listener, options);
          super.addEventListener(type, (event) => {
            const deliver = () => {
              if (event.data?.id === window.__failConnectivityId) {
                window.__failConnectivityId = undefined;
                listener.call(this, {data:{...event.data,type:'input-error',message:'test failure'}});
              } else listener.call(this, event);
            };
            if (window.__holdCore) held.push(deliver); else deliver();
          }, options);
        }
      };
    });
    page.on('request', (request) => {
      if (/\/api\/(preview|new|front-end|seating|drivetrain|mass-properties)$/.test(request.url())) serverCalculations.push(request.url());
    });
}

async function openDriveEditor(page) {
  if (!await page.locator('#panel-drivetrain.palette-front[open]').count()) {
    await openPanel(page, 'panel-drivetrain', 'Enter');
  }
  await expand(page, '#drive-grid');
}
async function mountDrivetrain(page) {
  if (!await page.locator('#panel-drivetrain.palette-front[open]').count()) {
    await openPanel(page, 'panel-drivetrain', 'Enter');
  }
  await addDefaultDrivetrain(page);
}
async function selectGear(page, part, index) {
  await openDriveEditor(page);
  await page.locator(`[data-drive-bar="${part}"] .drive-installed-part[data-index="${index}"]`).click();
}
const activeGear = (page, part) => page.locator(`[data-drive-bar="${part}"] .drive-installed-part[aria-pressed="true"]`).getAttribute('data-index');

async function editAndReadPreview(page, edit) {
  const previous = await page.evaluate(() => window.__previewSequence || 0);
  await edit();
  await page.waitForFunction((before) => window.__previewSequence > before, previous);
  await waitUntilReady(page);
  return page.evaluate(() => window.__lastPreview);
}

function assertExactPosition(actual, expected) {
  for (const key of ['effective_top_tube', 'reach', 'stack']) {
    assert.equal(actual.controls[key], expected.controls[key], `Exact ${key} changed`);
  }
}

async function openPanel(page, panel, key) {
  const summary = page.locator(`#${panel} > summary`);
  // These flows work on one category at a time. Palettes stay open independently, so, as a user would,
  // close every open one with its header (real clicks), then open this category from its launcher.
  await closeOpenPanels(page);
  if (key) await summary.press(key);
  else await summary.click();
  await page.waitForFunction(id => document.getElementById(id)?.open, panel);
  await assertOpenPanel(page, panel);
}

async function expand(page, id) {
  const detail = page.locator(id);
  if (!await detail.evaluate(node => node.open)) await detail.locator(':scope > summary').press('Enter');
}

async function openRearConstruction(page) {
  await openPanel(page, 'panel-chain-stays', 'Enter');
  await expand(page, '#frame-chain-advanced');
}

// The palette is open and in front (the only one in view on narrow screens).
async function assertOpenPanel(page, panel) {
  await page.waitForFunction((id) => document.getElementById(id)?.open && document.getElementById(id).classList.contains('palette-front'), panel);
}

// The compact dock starts closed; open the geometry category unless it is already showing.
async function showPanel(page, id) {
  if (await page.locator(`#${id}`).getAttribute('open') === null) await openPanel(page, id, 'Enter');
}
const showGeometry = (page) => showPanel(page, 'panel-geometry');

// Compact launchers and floating category panels (desktop, mobile and the 720 px zoom proxy).
async function exerciseLaunchers(page, label) {
  const tiles = page.locator(`${selector} > summary`);
  assert.equal(await tiles.count(), panelIds.length);
  await assertNoOpenPanels(page);
  await assertNoHorizontalOverflow(page);
  const dock = page.getByRole('group', {name: 'Categorie di progetto'});
  const families = {
    'Telaio': ['Topologia e telai speciali','Dimensioni primarie','Tubi e costruzione','Foderi verticali','Foderi orizzontali'],
    'Guida e seduta': ['Forcella','Serie sterzo','Attacco','Manubrio','Sella','Reggisella'],
    'Ruote e trasmissione': ['Ruote','Pedivelle e trasmissione','Freni'],
    'Equipaggiamento e progetto': ['Borracce e accessori','Masse e carichi','Ciclista','Progetto e libreria'],
  };
  for (const [name, members] of Object.entries(families)) {
    const group = dock.getByRole('group', {name, exact:true});
    assert.deepEqual(await group.locator('.inspector-section > summary').evaluateAll(nodes =>
      nodes.map(node => node.getAttribute('aria-label'))), members);
    for (const item of await group.locator('.inspector-section > summary').all()) {
      const box = await item.boundingBox();
      assert.ok(box && box.width >= 24 && box.x >= 0 && box.x + box.width <= page.viewportSize().width, name);
    }
  }
  for (const id of ['undo-edit','redo-edit','focus-drawing','lock-frame']) {
    assert.equal(await page.locator('#' + id).isVisible(), true);
  }
  if (page.viewportSize().width === 1366) {
    assert.ok((await page.locator('.inspector').boundingBox()).height <= 70, 'Original desktop dock height');
  }
  for (const id of panelIds) {
    await openPanel(page, id, 'Enter');
    assert.equal(await page.locator('#' + id + ' .section-content').isVisible(), true);
    await closeOpenPanels(page);
  }
  const wideLabels = page.viewportSize().width >= 1366;
  const geometryTile = page.locator('#panel-geometry > summary');
  const checkLauncherName = async (tile, name) => {
    const span = tile.locator(':scope > span');
    if (wideLabels) {
      assert.equal(await span.evaluate(el => getComputedStyle(el).clipPath), 'none');
      const icon = await tile.locator('.icon').boundingBox(), caption = await span.boundingBox();
      assert.ok(caption.y >= icon.y + icon.height - 1, name);
    } else {
      await tile.hover();
      const tip = page.getByRole('tooltip', {name, exact:true});
      await tip.waitFor();
      await page.mouse.move(0, 0);
      await tile.focus();
      await page.keyboard.press('Tab');
      await page.keyboard.press('Shift+Tab');
      await tip.waitFor();
    }
  };
  await checkLauncherName(geometryTile, 'Dimensioni primarie');
  const drawingBox = await page.locator('#drawing').boundingBox();
  const previewsBefore = await page.evaluate(() => window.__previewSequence);

  // Keyboard opens one floating panel inside the viewport.
  await openPanel(page, 'panel-geometry', 'Enter');
  const viewport = page.viewportSize();
  const box = await page.locator('#panel-geometry').boundingBox();
  assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= viewport.width + 0.5 && box.y + box.height <= viewport.height + 0.5,
    `${label}: the panel stays inside the viewport ${JSON.stringify(box)}`);
  const geoLayout = await page.locator('#panel-geometry').getAttribute('data-panel-layout');
  assert.equal(geoLayout, 'tall');
  assert.ok(box.width <= 420);
  await checkLauncherName(page.locator('#panel-geometry + .slot-label'), 'Dimensioni primarie');
  assert.equal(await page.locator('#panel-geometry').evaluate((panel) => getComputedStyle(panel).position), 'fixed');
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path: path.join(artifacts, `bikecraft-ux-launchers-${label}.png`)});

  // Values survive closing and reopening, and opening a panel never recalculates the project.
  const reach = page.locator('#field-reach');
  const original = await reach.inputValue();
  await reach.focus();
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#panel-geometry').getAttribute('open'), null);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#panel-geometry > summary')), true);
  await openPanel(page, 'panel-tubes', 'Space');
  await openPanel(page, 'panel-geometry', 'Space');
  assert.equal(await reach.inputValue(), original);
  assert.equal(await page.evaluate(() => window.__previewSequence), previewsBefore);

  // Escape closes only when focus is inside the panel; the drawing keeps its own focus and keys.
  await page.locator('#drawing').focus();
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#panel-geometry').getAttribute('open'), '');
  await reach.focus();
  await page.keyboard.press('Escape');
  await assertNoOpenPanels(page);

  // Closing the palettes restores the canvas size and the edit path still works.
  const after = await page.locator('#drawing').boundingBox();
  assert.deepEqual([after.width, after.height], [drawingBox.width, drawingBox.height]);
  const edited = await editAndReadPreview(page, async () => {
    await openPanel(page, 'panel-geometry', 'Enter');
    await reach.fill(String(Number(original) + 2));
  });
  assert.ok(Math.abs(edited.ground_controls.reach - Number(original) - 2) < 1e-6);
  await closeOpenPanels(page);
  await assertNoOpenPanels(page);
  await assertNoHorizontalOverflow(page);
}

// Genera 3D opens a dialog with three formats; SolidCraft is the existing build job.
async function revealBuildResults(page) {
  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#review-build').press('Enter');
  }
}

async function startSolidCraft(page) {
  await page.locator('#build').press('Enter');
  await page.locator('#build-solidcraft').press('Enter');
}

// Every category panel keeps header and last control inside the viewport, even when the header wraps.
// Real clicks open and close the panels; nothing is toggled through the DOM.
// The registry assigns one alphabet in DOM reading order per available variant.
async function assertDimensionAlphabet(card) {
  const rows = await card.locator('input').evaluateAll(inputs => inputs.filter(input =>
    !input.disabled && !input.closest('[hidden]') && input.labels[0]?.querySelector('.measure-letter')
  ).map(input => {
    const letter = input.labels[0].querySelector('.measure-letter').textContent;
    const marks = [...input.closest('.dimension-card').querySelectorAll('[data-for]')]
      .filter(mark => mark.dataset.for === input.id);
    return {id: input.id, letter, marks: marks.map(mark => mark.querySelector('text').textContent)};
  }));
  assert.ok(rows.length);
  rows.forEach(({id, letter, marks}, index) => {
    assert.equal(letter, String.fromCharCode(65 + index), id);
    assert.ok(marks.length && marks.every(text => text === letter), id + ' matches its drawing');
  });
}

async function exerciseDimensionCards(page, label) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../tests/fixtures/core_contract/v1/assembly_flat.json')));
  const active = field => page.locator(`[data-for="${field}"]:visible`);
  const ownsFocus = control => control.evaluate(el => el === document.activeElement);
  await openPanel(page, 'panel-geometry', 'Enter');
  const geoBox = await page.locator('#panel-geometry').boundingBox();
  assert.equal(await page.locator('#panel-geometry').getAttribute('data-panel-layout'), 'tall');
  assert.ok(geoBox.width <= 420);
  const geometry = page.locator('#panel-geometry');
  await assertDimensionAlphabet(geometry);
  assert.deepEqual(await geometry.locator('.measure-letter:visible').allTextContents(), [...'ABCDEFGH']);
  const selectedCard = page.locator('#panel-cockpit');
  const caption = page.locator('#panel-geometry .diagram-selector select');
  await caption.selectOption({label:'Posizione'});
  await active('field-effective_top_tube').press('Enter');
  assert.equal(await ownsFocus(page.locator('#field-effective_top_tube')), true);
  assert.equal(await page.locator('#dimensions-position-advanced').evaluate(el => el.open), true);
  await page.locator('#field-bb_drop').hover();
  assert.equal(await active('field-bb_drop').evaluate(el => el.classList.contains('measure-active')), true);
  assert.equal(await page.locator('#drawing .panel-measure-active').count(), 1);
  await active('field-bb_drop').click();
  assert.equal(await ownsFocus(page.locator('#field-bb_drop')), true);
  await assertNoHorizontalOverflow(page);
  await closeOpenPanels(page);
  await page.locator('[data-view="cockpit"]').press('Enter');
  await page.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'cockpit');
  const afterView = await page.evaluate(() => window.__previewSequence);
  await openPanel(page, 'panel-cockpit', 'Enter');
  await assertDimensionAlphabet(selectedCard);
  const help = page.locator('#front-end-handlebar .component-notes');
  assert.equal(await help.isVisible(), false);
  await active('front-end-handlebar_width_mm').press('Space');
  assert.equal(await ownsFocus(page.locator('#front-end-handlebar_width_mm')), true);
  assert.equal(await page.locator('#drawing text.panel-measure-active').count(), 1);
  await active('front-end-handlebar_clamp_diameter_mm').press('Enter');
  assert.equal(await ownsFocus(page.locator('#front-end-handlebar_clamp_diameter_mm')), true);
  assert.equal(await help.isVisible(), true);
  assert.match(await help.innerText(), /Componenti generici/);
  for (const [part, field] of [['stem','front-end-stem_length_mm'], ['headset','front-end-spacer_stack_mm'],
      ['fork','field-fork_offset']]) {
    await openPanel(page, "panel-" + part, "Enter");
    await assertDimensionAlphabet(page.locator("#panel-" + part));
    await active(field).press('Enter');
    assert.equal(await ownsFocus(page.locator('#'+field)), true);
  }
  await openPanel(page, 'panel-cockpit', 'Enter');
  assert.equal(await page.evaluate(() => window.__previewSequence), afterView, 'Diagram navigation must not edit the project');
  await editAndReadPreview(page, () => page.locator('#front-end-handlebar_kind').selectOption('drop'));
  await assertDimensionAlphabet(selectedCard);
  assert.equal(await active('front-end-handlebar_width_mm').count(), 0);
  await active('front-end-drop_width_mm').press('Enter');
  assert.equal(await ownsFocus(page.locator('#front-end-drop_width_mm')), true);
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,`bikecraft-panel-drop-${label}.png`)});
}

async function exercisePanelBounds(page, label) {
  const viewport = page.viewportSize();
  for (const id of panelIds) {
    await closeOpenPanels(page);
    await page.locator(`#${id} > summary`).click();
    await page.waitForFunction((panel) => document.getElementById(panel).open, id);
    const m = await page.evaluate(async (panelId) => {
      const panel = document.getElementById(panelId);
      const content = panel.querySelector(':scope > .section-content');
      // Wait for the palette ResizeObserver to place the expanded panel before measuring it.
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      content.scrollTop = content.scrollHeight;
      const box = panel.getBoundingClientRect();
      const contentBox = content.getBoundingClientRect();
      const header = panel.querySelector(':scope > summary').getBoundingClientRect();
      const tools = panel.querySelector(':scope > .panel-tools').getBoundingClientRect();
      const visible = [...content.querySelectorAll('*')].filter((el) => el.checkVisibility({visibilityProperty: true}) && el.getClientRects().length);
      const lastBottom = Math.max(contentBox.top, ...visible.map((el) => el.getBoundingClientRect().bottom));
      const close = getComputedStyle(panel.querySelector(':scope > summary'), '::after');
      return {box: [box.left, box.top, box.right, box.bottom], headerTop: header.top, headerBottom: header.bottom,
        toolsBottom: tools.bottom, contentTop: contentBox.top, contentBottom: contentBox.bottom, lastBottom, closeGlyph: close.content};
    }, id);
    const [left, top, right, bottom] = m.box;
    assert.ok(left >= 0 && top >= 0 && right <= viewport.width + 0.5 && bottom <= viewport.height + 0.5, `${label} ${id} stays inside the viewport ${JSON.stringify(m.box)}`);
    assert.ok(Math.abs(m.headerTop - top) < 1.5, `${label} ${id}: the header stays pinned to the top after scrolling`);
    // The header row and the scrolling content row tile the panel: nothing is hidden behind either edge.
    assert.ok(Math.abs(m.contentTop - Math.max(m.headerBottom, m.toolsBottom)) < 1.5,
      `${label} ${id}: content starts under the panel controls`);
    assert.ok(m.contentBottom <= bottom + 1, `${label} ${id}: the scroll region ends inside the panel (${m.contentBottom} > ${bottom})`);
    assert.ok(m.lastBottom <= m.contentBottom + 0.5, `${label} ${id}: the last control is reachable at the end of the scroll (${m.lastBottom} > ${m.contentBottom})`);
    assert.notEqual(m.closeGlyph, 'none', `${label} ${id}: the header shows a close affordance`);
    await assertNoHorizontalOverflow(page);
  }
  await closeOpenPanels(page);
}

// Ciclista owns the rider's data and flows. Sella, Trasmissione and Fit expose no anthropometry or posture entry.
async function exerciseRiderPanel(page, label) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  await assertNoOpenPanels(page);
  await page.locator('#panel-seating > summary').click();
  const seating = page.locator('#panel-seating');
  for (const name of ['Studia la postura', 'Fit assistito', 'Avatar: rilievo articolare', 'Salva scarpe e tacchette']) {
    assert.equal(await seating.getByRole('button', {name}).count(), 0, `Sella no longer offers ${name}`);
  }
  assert.equal(await seating.locator('#rider-body-fields, #fit-measurements, [id^="shoe-"]').count(), 0);
  await closeOpenPanels(page);
  await page.locator('#panel-drivetrain > summary').click();
  assert.equal(await page.locator('#panel-drivetrain [id^="shoe-"]').count(), 0, 'Trasmissione no longer holds the shoe editors');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  await closeOpenPanels(page);

  await page.locator('#panel-rider > summary').click();
  const rider = page.locator('#panel-rider');
  await page.getByRole('dialog', {name: 'Postura e pedalata'}).getByRole('group',{name:'Manichino sulla bici in vista laterale'}).waitFor();
  for (const [name, where] of [['Fit assistito', 'button'], ['Avatar: rilievo articolare', 'button']]) {
    assert.equal(await rider.getByRole(where, {name}).count(), 1, `Ciclista offers ${name}`);
  }
  assert.equal(await rider.locator('#rider-body-fields input').count() > 0, true);
  assert.equal(await rider.locator('#shoe-left-mounting').count(), 1);
  assert.equal(await rider.locator('#rider-mass-enable').count(), 1, 'Ciclista owns the rider mass');
  assert.equal(await page.locator('#panel-mass #rider-mass, #panel-mass #rider-mass-add').count(), 0);
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path: path.join(artifacts, `bikecraft-ux-rider-panel-${label}.png`)});
  // Real clicks: the survey opens from Ciclista and is the only anthropometry editor; Fit has no such route.
  await rider.getByRole('button', {name: 'Avatar: rilievo articolare'}).click();
  const survey = page.getByRole('dialog', {name: 'Rilievo del ciclista'});
  await survey.waitFor();
  await survey.getByRole('button', {name: 'Chiudi'}).click();
  await survey.waitFor({state: 'hidden'});
  await rider.getByRole('button', {name: 'Fit assistito'}).click();
  const fit = page.getByRole('dialog', {name: 'Fit assistito'});
  await fit.waitFor();
  assert.equal(await fit.getByRole('button', {name: 'Avatar: rilievo articolare'}).count(), 0);
  assert.equal(await fit.locator('#fit-target option[value="rider_anatomy"]').count(), 0);
  // Escape belongs to the modal: it closes Fit, leaves Ciclista open and returns focus to the Fit button.
  await page.keyboard.press('Escape');
  await fit.waitFor({state: 'hidden'});
  assert.notEqual(await page.locator('#panel-rider').getAttribute('open'), null);
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'open-fit');
  // The panel's own header closes it with a click, and the study stops with it.
  await page.locator('#panel-rider > summary').click();
  await assertNoOpenPanels(page);
  await page.waitForFunction(() => !document.querySelector('#rider-dialog[open]'));
}

// Panels move with a real mouse drag on wide screens (header handle, clamped, remembered per category,
// Escape cancels, inputs never drag) and stay anchored on narrow ones. Keyboard actions mirror the drag.
async function exercisePanelDrag(page, label) {
  const viewport = page.viewportSize();
  const geometry = page.locator('#panel-geometry');
  const header = page.locator('#panel-geometry > summary');
  const box = () => geometry.evaluate((panel) => { const r = panel.getBoundingClientRect(); return {x: r.x, y: r.y, right: r.right, bottom: r.bottom}; });
  await page.evaluate(() => scrollTo(0, 0));
  const footprint = () => page.locator('#drawing').evaluate(el => ({
    rect: el.getBoundingClientRect().toJSON(), viewBox: el.querySelector('svg').getAttribute('viewBox'),
  }));
  const initialDrawing = await footprint();
  await header.click();
  const home = await box();
  if (viewport.width <= 760) {
    const h = await header.boundingBox();
    await page.mouse.move(h.x + 100, h.y + 20);
    await page.mouse.down();
    await page.mouse.move(h.x - 40, h.y - 150, {steps: 5});
    await page.mouse.up();
    assert.deepEqual(await geometry.evaluate((panel) => [panel.style.left, panel.style.top, panel.style.right]), ['', '', ''], `${label}: the bottom sheet never moves`);
    assert.equal(await geometry.locator('.palette-resize:visible, .palette-pin:visible').count(), 0, `${label}: no move controls on narrow screens`);
    await assertNoHorizontalOverflow(page);
    await closeOpenPanels(page);
    return;
  }
  assert.equal(await geometry.getAttribute('data-panel-layout'), 'tall');
  const h = await header.boundingBox();
  const grab = {x: h.x + 120, y: h.y + h.height / 2};
  const dragDx = 100;
  const dragDy = 40;
  await page.mouse.move(grab.x, grab.y);
  await page.mouse.down();
  await page.mouse.move(grab.x + dragDx, grab.y + dragDy, {steps: 8});
  await page.mouse.up();
  const moved = await box();
  assert.ok(Math.abs(moved.x - (home.x + dragDx)) < 2 && Math.abs(moved.y - (home.y + dragDy)) < 2, `${label}: the header drags the panel`);
  assert.notEqual(await geometry.getAttribute('open'), null, `${label}: a drag does not toggle the panel`);
  // Closing and reopening keeps the position; other categories keep their own.
  await header.click();
  await header.click();
  const kept = await box();
  assert.ok(Math.abs(kept.x - moved.x) < 1 && Math.abs(kept.y - moved.y) < 1, `${label}: position kept per category`);
  const tubes = page.locator('#panel-tubes > summary');
  await tubes.press('Enter');
  assert.notEqual(await page.locator('#panel-tubes').getAttribute('open'), null);
  const stillMoved = await box();
  assert.ok(Math.abs(stillMoved.x - moved.x) < 1 && Math.abs(stillMoved.y - moved.y) < 1, `${label}: opening another palette leaves this one where it was`);
  assert.deepEqual(await footprint(), initialDrawing, `${label}: the drawing stays the same with two palettes open`);
  await tubes.press('Escape');
  // The header stays reachable at both viewport edges.
  const a = await header.boundingBox();
  await page.mouse.move(a.x + 100, a.y + 20); await page.mouse.down(); await page.mouse.move(4, 4, {steps: 6}); await page.mouse.up();
  const topLeft = await box();
  const floor = 8;
  assert.ok(topLeft.right >= 48 && Math.abs(topLeft.y - floor) < 1, `${label}: header reachable at the top left`);
  await header.press('Alt+Home');
  const b = await header.boundingBox();
  await page.mouse.move(b.x + 100, b.y + 20); await page.mouse.down(); await page.mouse.move(viewport.width - 4, viewport.height - 4, {steps: 6}); await page.mouse.up();
  const bottomRight = await header.boundingBox();
  assert.ok(bottomRight.x <= viewport.width - 48 && bottomRight.y + bottomRight.height <= viewport.height,
    `${label}: header reachable at the bottom right ${JSON.stringify(bottomRight)}`);
  await assertNoHorizontalOverflow(page);
  // Keyboard: Alt+arrows on the header (Shift for larger steps) and Alt+Home restore. There is no instruction row
  // or repeated Move/Reset button: the shortcuts live in one shared tooltip.
  assert.equal(await geometry.locator('.panel-move, .panel-tools-hint').count(), 0, `${label}: no repeated move controls`);
  assert.equal(await geometry.getByRole('button', {name: /Sposta|Ripristina posizione/}).count(), 0);
  assert.equal(await page.locator('#palette-tip').count(), 1, `${label}: the shortcuts are explained once`);
  assert.equal(await header.getAttribute('aria-describedby'), 'palette-tip');
  assert.match(await header.getAttribute('aria-keyshortcuts'), /Alt\+Home/);
  await header.focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  await page.locator('#palette-tip:visible').waitFor();
  assert.match(await page.locator('#palette-tip').innerText(), /Alt\+frecce.*Alt\+Home/s, `${label}: the tooltip shows on keyboard focus`);
  const before = await box();
  await page.keyboard.press('Alt+ArrowUp');
  assert.ok(Math.abs((await box()).y - before.y + 16) < 1.5 || before.y <= floor + .5, `${label}: Alt+arrow moves by one step`);
  await page.keyboard.press('Alt+Home');
  assert.ok(Math.abs((await box()).x - home.x) < 1 && Math.abs((await box()).y - home.y) < 1, `${label}: Alt+Home restores`);
  await page.keyboard.press('Alt+ArrowDown');
  await page.keyboard.press('Alt+Shift+ArrowRight');
  const stepped = await box();
  assert.ok(Math.abs(stepped.y - home.y - 16) < 1.5 && Math.abs(stepped.x - home.x - 64) < 1.5, `${label}: small and large steps`);
  await geometry.getByRole('status').filter({hasText: 'Pannello spostato.'}).waitFor({state: 'attached'});
  // A double click on the grip (the left edge of the header) is the mouse route back to the default place.
  const g = await header.boundingBox();
  await page.mouse.dblclick(g.x + 8, g.y + g.height / 2);
  const restored = await box();
  assert.ok(Math.abs(restored.x - home.x) < 1 && Math.abs(restored.y - home.y) < 1, `${label}: double-clicking the grip resets`);
  assert.notEqual(await geometry.getAttribute('open'), null, `${label}: the grip never toggles the palette`);
  // Escape in the middle of a drag cancels it; an input is never a handle.
  const c = await header.boundingBox();
  await page.mouse.move(c.x + 100, c.y + 20); await page.mouse.down(); await page.mouse.move(c.x - 100, c.y + 120, {steps: 5});
  await page.keyboard.press('Escape');
  await page.mouse.up();
  const cancelled = await box();
  assert.ok(Math.abs(cancelled.x - home.x) < 1.5 && Math.abs(cancelled.y - home.y) < 1.5, `${label}: Escape cancels the drag`);
  assert.notEqual(await geometry.getAttribute('open'), null);
  const field = await page.locator('#field-reach').boundingBox();
  await page.mouse.move(field.x + 20, field.y + 10); await page.mouse.down(); await page.mouse.move(field.x - 120, field.y + 90, {steps: 4}); await page.mouse.up();
  assert.ok(Math.abs((await box()).x - home.x) < 1.5, `${label}: inputs are not drag handles`);
  await page.screenshot({path: path.join(artifacts, `bikecraft-ux-panel-drag-${label}.png`)});
  await closeOpenPanels(page);
}

// Independent palettes: several stay open at once, none is closed or moved by opening another, the front one
// takes focus, Esc closes only the active one, the layout survives a reload, and narrow screens show one at a time.
// Everything is driven with real clicks, key presses and drags; nothing toggles disclosure state through the DOM.
async function exercisePalettes(page, label) {
  const viewport = page.viewportSize();
  const narrow = viewport.width <= 760;
  const road = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  const tile = (id) => page.locator(`#${id} > summary`);
  const openIds = () => page.locator(`${selector}[open]`).evaluateAll((panels) => panels.map(({ id }) => id));
  const front = () => page.evaluate(() => document.querySelector('.inspector-section.palette-front')?.id);
  const box = (id) => page.locator(`#${id}`).evaluate((panel) => { const r = panel.getBoundingClientRect(); return {x: Math.round(r.x), y: Math.round(r.y), right: r.right, bottom: r.bottom}; });
  const visible = (id) => page.locator(`#${id}`).evaluate((panel) => getComputedStyle(panel).visibility !== 'hidden');
  // Narrow screens cover part of the dock with the sheet; scroll the launcher clear of it like a user would.
  const openCategory = async (id) => {
    await tile(id).scrollIntoViewIfNeeded();
    if (narrow) {
      const delta = await tile(id).evaluate(el => el.getBoundingClientRect().top - 60);
      await page.mouse.move(4, 60);
      await page.mouse.wheel(0, delta);
    }
    if (narrow) await tile(id).click();
    else await tile(id).press("Enter");
    await page.waitForFunction((target) => document.getElementById(target).open, id);
  };
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  const categories = ['panel-geometry', 'panel-tubes', 'panel-topology'];
  for (const id of categories) await openCategory(id);
  assert.deepEqual((await openIds()).sort(), [...categories].sort(), `${label}: every opened palette stays open`);
  assert.equal(await front(), 'panel-topology', `${label}: the newest palette is in front`);
  // Topologia is a launcher with its own palette that holds the existing controls.
  for (const control of ['#open-topology', '#open-beam-study', '#connectivity-run']) {
    assert.equal(await page.locator(`#panel-topology ${control}`).count(), 1, `${label}: Topologia holds ${control}`);
  }
  assert.equal(await page.locator('#panel-topology > summary').filter({hasText: 'Topologia e telai speciali'}).count(), 1);

  if (narrow) {
    // One palette in view, the others kept open; the selector lists them and brings one back.
    assert.equal(await visible('panel-topology'), true);
    assert.equal(await visible('panel-tubes'), false, `${label}: only the front palette is shown`);
    assert.equal(await visible('panel-geometry'), false);
    const select = page.locator('#panel-topology .panel-switcher select');
    assert.equal(await select.isVisible(), true, `${label}: the selector appears when several are open`);
    assert.deepEqual(await select.locator('option').evaluateAll((options) => options.map(({ value }) => value)), categories);
    // Scroll a palette, switch away and back: its scroll position survives in the model.
    await page.locator('#panel-topology .section-content').hover();
    await page.mouse.wheel(0, 40);
    await select.selectOption('panel-tubes');
    assert.equal(await front(), 'panel-tubes');
    assert.equal(await visible('panel-tubes'), true);
    assert.equal(await visible('panel-topology'), false);
    assert.equal((await openIds()).length, 3, `${label}: switching never closes a palette`);
    await page.locator('#panel-tubes .section-content').hover();
    await page.mouse.wheel(0, 120);
    await page.waitForFunction(() => document.querySelector('#panel-tubes .section-content').scrollTop > 0);
    await page.locator('#panel-tubes .panel-switcher select').selectOption('panel-geometry');
    await page.locator('#panel-geometry .panel-switcher select').selectOption('panel-tubes');
    assert.equal(await page.locator('#panel-tubes .section-content').evaluate((el) => el.scrollTop > 0), true, `${label}: scroll position kept while hidden`);
    // Closing the front one shows the previous one; nothing else closes.
    await tile('panel-tubes').click();
    assert.equal((await openIds()).length, 2);
    assert.equal(await front(), 'panel-geometry');
    await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
    assert.equal((await openIds()).length, 2, `${label}: opening a project closes no palette`);
    await assertNoHorizontalOverflow(page);
    await page.screenshot({path: path.join(artifacts, `bikecraft-ux-palettes-${label}.png`)});
    await closeOpenPanels(page);
    return;
  }

  // Wide: a cascade of distinct, reachable positions and an increasing stacking order.
  const boxes = await Promise.all(categories.map(box));
  assert.equal(new Set(boxes.map((b) => `${b.x},${b.y}`)).size, 3, `${label}: palettes cascade instead of overlapping exactly`);
  for (const b of boxes) assert.ok(b.x >= 0 && b.y >= 0 && b.right <= viewport.width && b.bottom <= viewport.height, `${label}: inside the viewport`);
  const z = await Promise.all(categories.map((id) => page.locator(`#${id}`).evaluate((el) => Number(el.style.zIndex))));
  assert.ok(z[0] < z[1] && z[1] < z[2], `${label}: stacking follows opening order`);
  // Independence: scrolling one and opening another changes neither state, position nor scroll.
  await page.locator('#panel-tubes').locator('xpath=..').locator('.slot-label').press('Enter');
  if (viewport.width >= 900) {
    // In the horizontal layout the primary fields fit. Expand the advanced controls to test scrolling.
    await page.locator('#frame-tubes-advanced > summary').press('Enter');
    const bottom = page.locator('#panel-tubes .palette-resize[data-edge="s"]');
    for (let i = 0; i < 5; i++) await bottom.press('Shift+ArrowUp');
  }
  await page.locator('#panel-tubes .section-content').hover();
  await page.mouse.wheel(0, 150);
  await page.waitForFunction(() => document.querySelector('#panel-tubes .section-content').scrollTop > 0);
  const tubesScroll = await page.locator('#panel-tubes .section-content').evaluate(el => Math.round(el.scrollTop));
  const tubesBefore = await box('panel-tubes');
  const geometryBefore = await box('panel-geometry');
  await openCategory('panel-wheels');
  assert.equal(await page.locator('#panel-tubes .section-content').evaluate((el) => Math.round(el.scrollTop)), tubesScroll, `${label}: scroll of another palette untouched`);
  assert.deepEqual([await box('panel-tubes'), await box('panel-geometry')], [tubesBefore, geometryBefore]);
  assert.equal((await openIds()).length, 4);
  // Front on dock name, focus and drag.
  await page.locator('#panel-geometry').locator('xpath=..').locator('.slot-label').press('Enter');
  assert.equal(await front(), 'panel-geometry', `${label}: the dock name brings a buried palette forward`);
  await page.locator('#panel-tubes').locator('input, select, button').filter({visible: true}).first().focus();
  assert.equal(await front(), 'panel-tubes', `${label}: focus brings a palette to the front`);
  const wheels = page.locator('#panel-wheels > summary');
  await wheels.press('Alt+ArrowDown');
  assert.equal(await front(), 'panel-wheels', `${label}: dragging brings a palette to the front`);
  assert.equal((await openIds()).length, 4, `${label}: dragging does not close it`);
  // Esc closes only the active palette; modal dialogs keep priority; the drawing keeps its own Escape.
  await page.locator('#panel-tubes .section-content').locator('input, select, button').filter({visible: true}).first().focus();
  await page.keyboard.press('Escape');
  assert.deepEqual((await openIds()).sort(), ['panel-geometry', 'panel-topology', 'panel-wheels'], `${label}: Esc closes only the active palette`);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#panel-tubes > summary')), true);
  await page.locator('#drawing').focus();
  await page.keyboard.press('Escape');
  assert.equal((await openIds()).length, 3, `${label}: Esc on the drawing leaves palettes alone`);
  // Bring Topologia forward from the dock, then use its button.
  await page.locator('#panel-topology').locator('xpath=..').locator('.slot-label').press('Enter');
  await page.locator('#panel-topology #open-topology').click();
  const dialog = page.getByRole('dialog', {name: 'Topologia del telaio'});
  await dialog.waitFor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal((await openIds()).length, 3, `${label}: Esc closes the modal first and no palette`);
  // Layout survives a reload; opening a project closes nothing.
  const layout = await Promise.all(['panel-geometry', 'panel-topology', 'panel-wheels'].map(box));
  const order = await openIds();
  await page.reload();
  await waitUntilReady(page);
  assert.deepEqual((await openIds()).sort(), [...order].sort(), `${label}: the open set is restored`);
  assert.deepEqual(await Promise.all(['panel-geometry', 'panel-topology', 'panel-wheels'].map(box)), layout, `${label}: positions are restored`);
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  assert.equal((await openIds()).length, 3, `${label}: opening a project closes no palette`);
  // A smaller window keeps every palette reachable.
  await page.setViewportSize({width: 1000, height: 620});
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  for (const id of ['panel-geometry', 'panel-topology', 'panel-wheels']) {
    const b = await tile(id).boundingBox();
    assert.ok(b.x + b.width >= 48 && b.x <= 952 && b.y >= 0 && b.y + b.height <= 620, `${label}: ${id} stays reachable after a resize ${JSON.stringify(b)}`);
  }
  await page.setViewportSize(viewport);
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path: path.join(artifacts, `bikecraft-ux-palettes-${label}.png`)});
  await closeOpenPanels(page);
}

async function assertNoOpenPanels(page) {
  assert.deepEqual(await page.locator(`${selector}[open]`).evaluateAll((panels) => panels.map(({ id }) => id)), []);
}

async function assertNoHorizontalOverflow(page) {
  const { width, viewport } = await page.evaluate(() => ({
    width: document.documentElement.scrollWidth,
    viewport: window.innerWidth,
  }));
  assert.ok(width <= viewport, `Horizontal overflow: ${width} > ${viewport}`);
}

async function exerciseForkSuspension(page, capture = false) {
  await openPanel(page, 'panel-fork', 'Enter');
  const summary = page.getByText('Tipo e sospensione', {exact: true});
  await summary.press('Space');
  const type = page.getByLabel('Tipo di forcella');
  const travel = page.getByLabel('Corsa totale (mm)', {exact: true});
  const sag = page.getByLabel('Compressione / sag (mm)', {exact: true});
  assert.equal(await travel.isHidden(), true);
  const extended = await editAndReadPreview(page, () => type.selectOption('suspension'));
  assert.equal(extended.front_end.suspension.compression_mm, 0);
  const compressed = await editAndReadPreview(page, () => sag.fill('12'));
  assert.equal(compressed.front_end.suspension.compression_percent, 30);
  assert.deepEqual(compressed.document.frame, extended.document.frame);
  assert.equal(compressed.controls.bb_height, extended.controls.bb_height);
  assert.equal(compressed.controls.front_center, extended.controls.front_center);
  assert.ok(compressed.metrics.bb_height_mm < extended.metrics.bb_height_mm);
  assert.ok(compressed.metrics.effective_head_angle_deg > extended.metrics.effective_head_angle_deg);
  await exerciseForkTravel(page, capture);
  await sag.fill('41');
  await page.locator('#front-end-fork-compression_mm[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#front-end-error').innerText(), /corsa positiva/);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await sag.inputValue(), '12');
  await assertNoHorizontalOverflow(page);
  if (capture) {
    await sag.scrollIntoViewIfNeeded();
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-fork-suspension.png') });
    const pending = page.waitForEvent('download');
    await page.locator('#save').press('Enter');
    const saved = await pending;
    const bytes = await fs.readFile(await saved.path());
    await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
      name: saved.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
    }));
    await openPanel(page, 'panel-fork', 'Enter');
    if (!(await type.isVisible())) await summary.press('Space');
    assert.equal(await sag.inputValue(), '12');
  }
  const bottomed = await editAndReadPreview(page, async () => sag.fill(await travel.inputValue()));
  assert.equal(bottomed.front_end.suspension.compression_percent, 100);
  const rigid = await editAndReadPreview(page, () => type.selectOption('rigid'));
  assert.equal(rigid.document.front_end.suspension, undefined);
  assert.equal(rigid.effective_geometry.fork_length, extended.effective_geometry.fork_length);
  assert.equal(await travel.isDisabled(), true);
  assert.equal(await page.locator('#open-fork-travel').isHidden(), true);
}

async function exerciseForkTravel(page, capture) {
  const entry = page.locator('#open-fork-travel');
  const dialog = page.getByRole('dialog', {name: 'Corsa della forcella'});
  const slider = dialog.getByRole('slider', {name: 'Posizione lungo la corsa'});
  const tire = dialog.locator('.travel-tire');
  const plot = dialog.locator('#fork-travel-plot');
  const before = await page.evaluate(() => window.__previewSequence);
  await entry.press('Enter');
  await slider.waitFor();
  assert.equal(await slider.getAttribute('aria-valuetext'), '12 / 40 mm');
  const viewBox = await plot.getAttribute('viewBox');
  const savedAxle = await tire.getAttribute('cy');
  await slider.press('End');
  assert.equal(await slider.getAttribute('aria-valuetext'), '40 / 40 mm');
  assert.ok(Number(await tire.getAttribute('cy')) < Number(savedAxle));
  assert.equal(await plot.getAttribute('viewBox'), viewBox);
  await dialog.getByRole('button', {name: /Mostra il campione.*Pneumatico–obliquo/}).press('Enter');
  assert.equal(await slider.evaluate(node => node === document.activeElement), true);
  await dialog.getByRole('button', {name: 'Riproduci la corsa'}).press('Enter');
  await dialog.getByRole('button', {name: 'Metti in pausa'}).press('Enter');
  const paused = await slider.inputValue();
  await dialog.getByText('Precisione del calcolo', {exact: true}).press('Space');
  const step = dialog.getByLabel('Passo massimo (mm)');
  await step.fill('1');
  await dialog.getByRole('button', {name: 'Ricalcola'}).press('Enter');
  assert.equal(await step.evaluate(input => input.validity.rangeUnderflow), true);
  assert.equal(await slider.inputValue(), paused);
  await step.fill('2.5');
  await dialog.getByRole('button', {name: 'Ricalcola'}).press('Enter');
  await dialog.getByText('18 pose calcolate.', {exact: false}).waitFor();
  const steeringAngle = dialog.locator('#fork-travel-angle');
  await steeringAngle.fill('111');
  await dialog.getByRole('button', {name:'Ricalcola'}).press('Enter');
  assert.equal(await steeringAngle.evaluate(input => input.validity.rangeOverflow),true);
  await steeringAngle.fill('32');
  await dialog.getByRole('button', {name:'Ricalcola'}).press('Enter');
  await dialog.getByText('Sterzo a 32°', {exact:true}).waitFor();
  await plot.locator('polygon.travel-tire').waitFor();
  const initialTirePosition = await tire.getAttribute('transform');
  await slider.press('Home');
  if (await tire.getAttribute('transform') === initialTirePosition) await slider.press('End');
  assert.notEqual(await tire.getAttribute('transform'),initialTirePosition);
  const domain = dialog.locator('#fork-travel-domain');
  assert.equal(await domain.getAttribute('open'),null);
  await domain.locator('summary').press('Enter');
  const from = dialog.locator('#fork-domain-from'), to = dialog.locator('#fork-domain-to');
  const angular = dialog.locator('#fork-domain-angle-step'), travelStep = dialog.locator('#fork-domain-travel-step');
  const domainRun = dialog.locator('#fork-domain-run'), domainResult = dialog.locator('#fork-domain-result');
  await from.fill('30'); await to.fill('-30'); await domainRun.press('Enter');
  await dialog.locator('#fork-domain-status').getByText(/angolo iniziale/).waitFor();
  await from.fill('-110'); await to.fill('110'); await angular.fill('5'); await travelStep.fill('2.5');
  await domainRun.press('Enter');
  await dialog.locator('#fork-domain-status').getByText(/supera 256 pose/).waitFor();
  await from.fill('-30'); await to.fill('30'); await angular.fill('15'); await travelStep.fill('10');
  await domainRun.press('Enter');
  await dialog.locator('#fork-domain-status').getByText(/pose calcolate/).waitFor();
  assert.equal(await domainResult.isVisible(),true);
  assert.equal(await dialog.locator('#fork-domain-summary li').count(),2);
  await dialog.getByText('Sterzo a 32°', {exact:true}).waitFor();
  await page.evaluate(() => { window.__holdCore = true; });
  await domainRun.press('Enter');
  await dialog.locator('#fork-domain-status').getByText(/Calcolo dei limiti/).waitFor();
  await from.fill('-25');
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await page.waitForFunction(() => !document.querySelector('#fork-domain-run').disabled);
  assert.equal(await domainResult.isHidden(),true);
  await dialog.locator('#fork-domain-status').getByText(/Impostazioni cambiate/).waitFor();
  await domainRun.press('Enter');
  await dialog.locator('#fork-domain-status').getByText(/pose calcolate/).waitFor();
  await dialog.locator('#fork-domain-interval').getByText(/−25°|\-25°/).waitFor();
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth), true);
  await assertNoHorizontalOverflow(page);
  if (capture) await dialog.screenshot({path: path.join(artifacts, 'bikecraft-ux-fork-travel.png')});
  await slider.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement), true);
  assert.equal(await page.evaluate(() => window.__previewSequence), before);
}

async function assertLabeledIcons(page, online) {
  const labels = ['Nuovo', 'Apri JSON', 'Importa', 'Salva JSON', 'Laterale', 'Piano foderi orizzontali', 'Pianta cockpit', 'Esporta disegno'];
  if (online) {
    assert.equal(await page.locator('#build').isHidden(), true, 'Online hides Generate 3D');
  } else {
    labels.push('Genera 3D');
  }
  for (const name of labels) {
    const button = page.getByRole('button', { name, exact: true });
    assert.equal(await button.isVisible(), true, name);
    assert.equal(await button.locator('svg[aria-hidden="true"][focusable="false"]').count(), 1, name);
  }
  const groupIcons = page.locator('.inspector-section > summary > svg[aria-hidden="true"][focusable="false"]');
  assert.equal(await groupIcons.count(), panelIds.length);
  const drawn = await page.locator('.with-icon:visible > .icon, .inspector-section > summary > .icon')
    .evaluateAll((icons) => icons.every((icon) => {
      const bounds = icon.getBBox();
      return bounds.width > 0 && bounds.height > 0;
    }));
  assert.equal(drawn, true);
}

// A floating panel may cover part of the drawing. As a user would, close it before picking a part.
async function closeOpenPanels(page) {
  // Close the front palette until none is left; on narrow screens the next one then comes into view.
  const front = page.locator(`${selector}.palette-front[open] > summary`);
  for (let count = 0; count < panelIds.length && await front.count(); count++) {
    await front.first().click();
  }
  const left = await page.locator(`${selector}[open]`).evaluateAll((panels) => panels.map(({ id, className }) => `${id}:${className}`));
  assert.deepEqual(left, [], 'Every open palette is reachable through the front-most header');
}

async function clickDrawingStroke(page, locator, point) {
  await closeOpenPanels(page);
  await locator.scrollIntoViewIfNeeded();
  const { x, y } = await locator.evaluate((element, kind) => {
    const localPoint = kind === 'circle'
      ? new DOMPoint(element.cx.baseVal.value + element.r.baseVal.value, element.cy.baseVal.value)
      : element.getPointAtLength(element.getTotalLength() / 2);
    const screen = new DOMPoint(localPoint.x, localPoint.y).matrixTransform(element.getScreenCTM());
    return { x: screen.x, y: screen.y };
  }, point);
  await page.mouse.click(x, y);
}

async function exerciseHandlebar(page) {
  const cockpitView = page.locator('[data-view="cockpit"]');
  const type = page.locator('#front-end-handlebar_kind');
  const flatWidth = page.locator('#front-end-handlebar_width_mm');
  const dropWidth = page.locator('#front-end-drop_width_mm');
  const dropFlare = page.locator('#front-end-drop_flare_deg');
  const drawing = page.locator('#drawing svg');
  await openPanel(page, 'panel-cockpit', 'Enter');
  assert.equal(await type.inputValue(), 'flat');
  assert.equal(await flatWidth.isEditable(), true);
  assert.equal(await dropWidth.isVisible(), false);
  assert.equal(await dropWidth.isDisabled(), true);
  await editAndReadPreview(page, () => flatWidth.fill('700'));
  const flatSide = await drawing.evaluate((svg) => svg.outerHTML);

  const drop = await editAndReadPreview(page, () => type.selectOption('drop'));
  assert.equal(drop.document.front_end.handlebar_kind, 'drop');
  assert.equal(await flatWidth.isVisible(), false);
  assert.equal(await flatWidth.isDisabled(), true);
  assert.equal(await dropWidth.isEditable(), true);
  await type.focus();
  await page.keyboard.press('Tab');
  assert.equal(await dropWidth.evaluate((input) => input === document.activeElement), true);
  assert.notEqual(await drawing.evaluate((svg) => svg.outerHTML), flatSide);

  await editAndReadPreview(page, () => cockpitView.press('Space'));
  assert.equal(await cockpitView.getAttribute('aria-pressed'), 'true');
  assert.equal(await drawing.getAttribute('aria-label'), 'Cockpit in pianta');
  assert.match(await page.locator('#caption').innerText(), /X verso l’anteriore, Y verso sinistra/);
  await editAndReadPreview(page, () => dropWidth.fill('430'));
  const initialFlare = await dropFlare.inputValue();
  const beforeFlare = await drawing.evaluate((svg) => svg.outerHTML);
  const flared = await editAndReadPreview(page, () => dropFlare.fill('16'));
  assert.equal(flared.document.front_end.drop_flare_deg, 16);
  assert.notEqual(await drawing.evaluate((svg) => svg.outerHTML), beforeFlare);
  assert.match(await drawing.textContent(), /Larghezza 430\.0 mm/);
  assert.notEqual(await dropFlare.inputValue(), initialFlare);

  const validDrawing = await drawing.evaluate((svg) => svg.outerHTML);
  await dropFlare.fill('90');
  await page.locator('#front-end-drop_flare_deg[aria-invalid="true"]').waitFor();
  assert.equal((await drawing.evaluate((svg) => svg.outerHTML)).replace(/ aria-disabled="[^"]*"/g, ''), validDrawing.replace(/ aria-disabled="[^"]*"/g, ''));
  assert.equal(await page.locator('#save').isDisabled(), true);
  await page.locator('#restore-geometry').click();
  await waitUntilReady(page);
  assert.equal(await dropFlare.inputValue(), '16');

  await dropWidth.fill('');
  await page.locator('#front-end-drop_width_mm[aria-invalid="true"]').waitFor();
  const flatAgain = await editAndReadPreview(page, () => type.selectOption('flat'));
  assert.equal(flatAgain.document.front_end.handlebar_kind, 'flat');
  assert.equal(await flatWidth.inputValue(), '700');
  assert.equal(await dropFlare.isVisible(), false);
  const dropAgain = await editAndReadPreview(page, () => type.selectOption('drop'));
  assert.equal(dropAgain.document.front_end.handlebar_kind, 'drop');
  assert.equal(await dropWidth.inputValue(), '430');
  assert.equal(await dropFlare.inputValue(), '16');

  await openPanel(page, 'panel-project');
  const dropShoulder = page.locator('[data-front-end="handlebar_left_00"] polyline');
  await clickDrawingStroke(page, dropShoulder, 'line');
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await assertOpenPanel(page, 'panel-cockpit');
  assert.ok(await page.locator('#front-end-handlebar_width_mm, #front-end-drop_width_mm').filter({visible:true}).count());
}

async function exerciseSeating(page) {
  await editAndReadPreview(page, () => page.locator('[data-view="side"]').press('Space'));
  await openPanel(page, 'panel-seating', 'Enter');
  const attached = await editAndReadPreview(page, () => page.getByRole('button', { name: 'Aggiungi sella e reggisella' }).press('Enter'));
  const kind = page.locator('#seating-post_kind');
  const compression = page.getByLabel('Compressione (mm)', { exact: true });
  const sideSaddle = page.locator('#drawing [data-seating="saddle"] path[data-saddle-shell]');
  assert.equal(attached.document.seating.post_kind, 'rigid');
  assert.equal(await page.locator('#seating-saddle_fore_aft_mm').evaluate(el => el === document.activeElement), true);
  await openPanel(page, 'panel-seatpost', 'Enter');
  assert.equal(await compression.isVisible(), false);
  assert.match(await page.locator('#seating-insertion-status').innerText(), /sconosciuta/);
  assert.equal(await page.locator('#panel-seating details[open]').count(), 0);
  assert.ok(attached.seating.metrics.saddle_height_mm > attached.seating.metrics.saddle_vertical_mm);

  const exposed = page.getByLabel('Lunghezza esposta (mm)', { exact: true });
  const higher = await editAndReadPreview(page, () => exposed.fill('230'));
  assert.ok(higher.seating.metrics.saddle_height_mm > attached.seating.metrics.saddle_height_mm);

  await openPanel(page, 'panel-project');
  await sideSaddle.locator('..').press('Enter');
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await assertOpenPanel(page, 'panel-seating');
  assert.ok(await page.locator('#seating-saddle_tilt_deg').isVisible());
  assert.equal(await sideSaddle.locator('..').evaluate((element) => element.classList.contains('selected-seating')), true);
  const originalSaddle = await sideSaddle.getAttribute('d');
  const tilted = await editAndReadPreview(page, () => page.getByLabel('Inclinazione (°)', { exact: true }).fill('-8'));
  assert.equal(tilted.document.seating.saddle_tilt_deg, -8);
  assert.notEqual(await sideSaddle.getAttribute('d'), originalSaddle);

  await openPanel(page, 'panel-seatpost', 'Space');
  const extended = await editAndReadPreview(page, () => kind.selectOption('dropper'));
  assert.equal(extended.document.seating.dropper_travel_mm, 100);
  assert.equal(await compression.isVisible(), true);
  const compressed = await editAndReadPreview(page, () => compression.fill('100'));
  assert.equal(compressed.document.seating.dropper_compression_mm, compressed.document.seating.dropper_travel_mm);
  assert.ok(compressed.seating.metrics.saddle_height_mm < extended.seating.metrics.saddle_height_mm);
  assert.equal(compressed.seating.metrics.total_length_mm, extended.seating.metrics.total_length_mm);

  const insertion = page.getByLabel('Inserimento (mm)', { exact: true });
  await page.locator('#seating-post summary').press('Enter');
  await page.evaluate(() => { window.__holdCore = true; });
  try {
    await insertion.fill('60');
    await openPanel(page, 'panel-project');
    assert.equal(await insertion.isVisible(), false);
  } finally {
    await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  }
  await page.locator('#seating-insertion_mm[aria-invalid="true"]').waitFor();
  await assertOpenPanel(page, 'panel-seatpost');
  assert.equal(await page.locator('#save').isDisabled(), true);
  assert.equal(await page.locator('#build').isDisabled(), true);
  assert.equal(await page.locator('#seating-error').isVisible(), true);
  assert.match(await page.locator('#caption').innerText(), /ultima geometria valida/);
  await page.getByRole('button', { name: 'Ripristina quote valide' }).press('Enter');
  await waitUntilReady(page);
  assert.equal(await insertion.inputValue(), '120');
  assert.equal(await page.locator('#seating-error').isVisible(), false);
  assert.equal(await compression.inputValue(), '100');

  const depth = page.getByLabel('Profondità libera (mm)', { exact: true });
  await editAndReadPreview(page, () => depth.fill('90'));
  assert.match(await page.locator('#seating-insertion-status').innerText(), /oltre/);
  await editAndReadPreview(page, () => depth.fill('150'));
  assert.match(await page.locator('#seating-insertion-status').innerText(), /entro/);
  await editAndReadPreview(page, () => depth.fill(''));
  assert.match(await page.locator('#seating-insertion-status').innerText(), /sconosciuta/);

  const travel = page.getByLabel('Corsa (mm)', { exact: true });
  await editAndReadPreview(page, () => travel.fill('150'));
  await editAndReadPreview(page, () => compression.fill('80'));
  const rigid = await editAndReadPreview(page, () => kind.selectOption('rigid'));
  assert.equal(rigid.document.seating.dropper_travel_mm, 0);
  assert.equal(rigid.document.seating.dropper_compression_mm, 0);
  assert.equal(await compression.isVisible(), false);
  const restored = await editAndReadPreview(page, () => kind.selectOption('dropper'));
  assert.equal(restored.document.seating.dropper_travel_mm, 150);
  assert.equal(restored.document.seating.dropper_compression_mm, 80);

  await editAndReadPreview(page, () => kind.selectOption('rigid'));
  const [rigidDownload] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const rigidBytes = await fs.readFile(await rigidDownload.path());
  const rigidSaved = JSON.parse(rigidBytes);
  assert.equal(rigidSaved.seating.dropper_travel_mm, 0);
  assert.equal(rigidSaved.seating.dropper_compression_mm, 0);
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: rigidDownload.suggestedFilename(), mimeType: 'application/json', buffer: rigidBytes,
  }));
  await openPanel(page, 'panel-seatpost', 'Enter');
  assert.equal(await kind.inputValue(), 'rigid');
  const freshDropper = await editAndReadPreview(page, () => kind.selectOption('dropper'));
  assert.equal(freshDropper.document.seating.dropper_travel_mm, 100);
  assert.equal(freshDropper.document.seating.dropper_compression_mm, 0);
  await editAndReadPreview(page, () => compression.fill('100'));
  await page.locator('#seating-post').scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-seating-desktop.png') });
  await editAndReadPreview(page, () => page.locator('[data-view="cockpit"]').press('Space'));
}

async function exerciseDrivetrain(page) {
  const undo = page.locator('#undo-edit');
  const redo = page.locator('#redo-edit');
  const attach = page.locator('#attach-drivetrain');
  const ringBar = page.locator('[data-drive-bar="chainrings"]');
  const cogBar = page.locator('[data-drive-bar="cassette"]');
  const table = page.locator('#drivetrain-gears');
  // Tooth counts are placed in the drivetrain card; the keyboard path types the count.
  const place = async (bar, teeth) => {
    await expand(page, `[data-drive-bar="${await bar.getAttribute('data-drive-bar')}"] > details`);
    await bar.locator('.drive-source').press('Enter');
    await bar.locator('.drive-place input').fill(String(teeth));
    return editAndReadPreview(page, () => bar.locator('.drive-place input').press('Enter'));
  };
  await editAndReadPreview(page, () => page.locator('[data-view="side"]').press('Space'));
  const mounted = await editAndReadPreview(page, () => mountDrivetrain(page));
  assert.deepEqual(mounted.document.drivetrain.chainrings.map(({teeth}) => teeth), [40, 24]);
  assert.equal(mounted.document.drivetrain.cassette.length, 10);
  assert.equal(await ringBar.locator('.drive-installed-part[aria-pressed="true"]').evaluate((chip) => chip === document.activeElement), true);
  assert.equal(await page.locator('#drive-grid .drive-dimensions[open]').count(), 0);
  assert.equal((await editAndReadPreview(page, () => undo.press('Enter'))).document.drivetrain ?? null, null);
  assert.equal(await attach.isVisible(), true);
  await editAndReadPreview(page, () => redo.press('Enter'));
  await openPanel(page, 'panel-drivetrain', 'Enter');
  assert.equal(await page.locator('#panel-drivetrain .drive-bar').count(), 2);

  const chosen = await editAndReadPreview(page, () => selectGear(page, 'cassette', 6));
  assert.equal(chosen.drivetrain.metrics.selected.ratio, 40 / 24);
  assert.equal(await page.locator('#drivetrain-ratio').innerText(), (40 / 24).toFixed(2).replace('.', ','));
  const cadence = page.getByLabel('Cadenza (giri/min)');
  const faster = await editAndReadPreview(page, () => cadence.fill('100'));
  assert.ok(faster.drivetrain.metrics.selected.speed_kph > chosen.drivetrain.metrics.selected.speed_kph);
  await editAndReadPreview(page, () => page.getByRole('spinbutton', {name: 'Lunghezza pedivella (mm)', exact: true}).fill('172.5'));
  await table.locator('summary').press('Space');
  assert.equal(await table.locator('tbody tr').count(), 10);
  assert.equal(await table.locator('td[aria-current="true"]').count(), 1);
  await table.locator('summary').press('Enter');

  assert.equal((await place(ringBar, 30)).document.drivetrain.chainrings.length, 3);
  assert.equal(await ringBar.locator('.drive-source').isDisabled(), true);
  await editAndReadPreview(page, () => selectGear(page, 'chainrings', 2));
  await expand(page, '[data-drive-bar=chainrings] details');
  const removed = await editAndReadPreview(page, () => ringBar.getByRole('button', {name: 'Rimuovi la corona da 24 denti'}).press('Enter'));
  assert.deepEqual(removed.document.drivetrain.chainrings.map(({teeth}) => teeth), [40, 30]);
  assert.equal(removed.document.drivetrain.selected_chainring, 1);
  assert.equal((await editAndReadPreview(page, () => undo.press('Enter'))).document.drivetrain.selected_chainring, 2);
  await editAndReadPreview(page, () => redo.press('Space'));

  await openPanel(page, 'panel-project', 'Enter');
  await clickDrawingStroke(page, page.locator('#drawing [data-drivetrain-part="cog_9"] circle').first(), 'circle');
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  assert.equal(await cogBar.locator('.drive-installed-part[data-index="9"]').evaluate(chip => chip === document.activeElement), true);
  const added = await place(cogBar, 42);
  assert.equal(added.document.drivetrain.cassette.length, 11);
  await editAndReadPreview(page, () => selectGear(page, 'cassette', 10));
  await page.locator('#drive-grid .drive-dimensions > summary').press('Enter');
  const line = page.locator('#drivetrain-cassette-10-chainline_mm');
  await page.evaluate(() => { window.__holdCore = true; });
  try {
    await line.fill(String(added.document.drivetrain.cassette[9].chainline_mm));
    await openPanel(page, 'panel-geometry', 'Enter'); // Navigating away while the edit is pending must not lose the recovery.
  } finally {
    await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  }
  await page.locator('#focus-invalid-geometry').press('Enter');
  await page.locator('#drivetrain-cassette-10-chainline_mm[aria-invalid="true"]').waitFor();
  assert.equal(await page.locator('#drivetrain-error').isVisible(), true);
  assert.equal(await page.locator('#save').isDisabled(), true);
  await page.getByRole('button', {name: 'Ripristina quote valide'}).press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await line.inputValue()), added.document.drivetrain.cassette[10].chainline_mm);
  const selected = await page.evaluate(() => window.__lastPreview);
  assert.equal(selected.drivetrain.metrics.selected.ratio, selected.document.drivetrain.chainrings[selected.document.drivetrain.selected_chainring].teeth / 42);
  await page.locator('#drive-grid .drive-dimensions > summary').press('Space');
  await page.locator('#drive-grid').scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-drivetrain-desktop.png') });

  await openPanel(page, 'panel-geometry', 'Enter');
  const bbMode = page.getByLabel('Quota di riferimento del BB');
  const bbDetails = bbMode.locator('xpath=ancestor::details[1]');
  if (await bbDetails.getAttribute('open') === null) await bbDetails.locator('summary').press('Space');
  const pedalHeight = page.locator('#field-pedal_axle_height');
  const driven = await editAndReadPreview(page, () => bbMode.selectOption('pedal_axle_height'));
  assert.deepEqual(driven.effective_geometry, selected.effective_geometry);
  const rearMode = page.getByLabel('Quota di riferimento del carro');
  const coupled = await editAndReadPreview(page, () => rearMode.selectOption('rear_wheel_gap'));
  assert.deepEqual(coupled.effective_geometry,driven.effective_geometry);
  await bbDetails.locator('summary').press('Enter');
  assert.equal(await pedalHeight.isEditable(), true);
  const target = Math.round(driven.controls.pedal_axle_height + 5);
  const adjusted = await editAndReadPreview(page, () => pedalHeight.fill(String(target)));
  assert.ok(Math.abs(adjusted.controls.pedal_axle_height - target) < 1e-6);
  assert.equal(await page.locator('#field-bb_drop').isEditable(), false);
  await pedalHeight.locator('xpath=ancestor::section[1]').screenshot({
    path: path.join(artifacts, 'bikecraft-ux-pedal-axle-height.png'),
  });
  await openPanel(page, 'panel-drivetrain', 'Enter');
  const lengthened = await editAndReadPreview(page, () => page.getByRole('spinbutton', {name: 'Lunghezza pedivella (mm)', exact: true}).fill('177.5'));
  assert.ok(Math.abs(lengthened.controls.pedal_axle_height - target) < 1e-6);
  assert.ok(Math.abs(lengthened.controls.bb_height - adjusted.controls.bb_height - 5) < 1e-6);
  await editAndReadPreview(page, () => undo.press('Enter'));
  assert.ok(Math.abs(lengthened.controls.rear_wheel_gap - coupled.controls.rear_wheel_gap) < 1e-6);
  await editAndReadPreview(page, () => undo.press('Enter'));
  await editAndReadPreview(page, () => undo.press('Enter'));
  const restored = await editAndReadPreview(page, () => undo.press('Enter'));
  assert.deepEqual(restored.document, selected.document);
  await editAndReadPreview(page, () => page.locator('[data-view="cockpit"]').press('Space'));
}

async function exercisePedalFit(page) {
  await openPanel(page, 'panel-drivetrain', 'Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  const panel = page.locator('#drivetrain-pedals');
  assert.equal(await panel.getAttribute('open'), null);
  await page.locator('#panel-drivetrain').getByRole('button', {name: 'Pedali', exact: true}).press('Space');
  assert.equal(await panel.locator('#shoe-right').count(), 0, 'Shoes belong to Ciclista, pedals stay with the drivetrain');
  await openPanel(page, 'panel-rider', 'Enter');
  const right = page.locator('#shoe-right');
  await right.locator(':scope > summary').press('Enter');
  const mounting = right.getByRole('combobox', {name: 'Contatto scarpa destra', exact: true});
  const added = await editAndReadPreview(page, () => mounting.selectOption('clipless'));
  assert.equal(added.drivetrain.pedal_fit.feet.right.axle_to_toe_mm, 95);
  assert.equal(await page.locator('#drawing [data-drivetrain-part="cleat_right"]').count(), 1);
  const ref = right.getByLabel('Riferimento misura', {exact: true});
  const heel = await editAndReadPreview(page, () => ref.selectOption('heel'));
  assert.deepEqual(heel.drivetrain.pedal_fit, added.drivetrain.pedal_fit);
  const distance = right.getByLabel('Distanza asse–tallone (mm)', {exact: true});
  assert.equal(await distance.inputValue(), '175');
  await distance.fill('280');
  await page.locator('#shoe-right-fore_aft_mm[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(), /minore della lunghezza/);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await distance.inputValue(), '175');

  await right.getByText('Posa e ingombro', {exact: true}).press('Space');
  const stack = right.getByLabel('Spessore tacchetta (mm)', {exact: true});
  await editAndReadPreview(page, () => stack.fill('8'));
  const platform = await editAndReadPreview(page, () => mounting.selectOption('platform'));
  assert.equal(await stack.isVisible(), false);
  assert.equal(await page.locator('#drawing [data-drivetrain-part="cleat_right"]').count(), 0);
  assert.deepEqual(platform.drivetrain.pedal_fit.feet.right.sole_reference_mm, platform.drivetrain.pedal_fit.feet.right.pedal_contact_mm);
  const clipless = await editAndReadPreview(page, () => mounting.selectOption('clipless'));
  assert.equal(await stack.inputValue(), '8');

  const left = page.locator('#shoe-left');
  await left.locator(':scope > summary').press('Enter');
  const both = await editAndReadPreview(page, () => left.getByRole('combobox', {name: 'Contatto scarpa sinistra', exact: true}).selectOption('platform'));
  assert.deepEqual(both.drivetrain.pedal_fit.feet.right, clipless.drivetrain.pedal_fit.feet.right);
  // A real click on the shoe in the drawing opens Ciclista on that foot; the panel is closed first so it cannot cover the shoe.
  await closeOpenPanels(page);
  await page.locator('#drawing [data-drivetrain-part="shoe_right"] polygon').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  assert.notEqual(await page.locator('#panel-rider').getAttribute('open'), null);
  assert.notEqual(await right.getAttribute('open'), null);
  assert.equal(await page.locator('#shoe-right-length_mm').evaluate(input => document.activeElement === input), true);
  await assertNoHorizontalOverflow(page);
  await right.screenshot({path: path.join(artifacts, 'bikecraft-ux-pedal-fit-mobile.png')});

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.equal(JSON.parse(bytes).drivetrain.pedal_fit.right.cleat_stack_mm, 8);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.drivetrain.pedal_fit, both.drivetrain.pedal_fit);
}

async function exerciseSteering(page) {
  await openPanel(page, 'panel-cockpit', 'Enter');
  const entry = page.getByRole('button', {name: 'Studia la sterzata', exact: true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name: 'Studio della sterzata'});
  await dialog.getByText('Posa a 0°.', {exact: true}).waitFor();
  await dialog.getByRole('button', {name: 'Configura scarpe'}).press('Enter');
  await assertOpenPanel(page, 'panel-drivetrain');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  await openPanel(page, 'panel-rider', 'Enter');
  const foot = page.locator('#shoe-right');
  await foot.locator(':scope > summary').press('Enter');
  await editAndReadPreview(page, () => foot.getByRole('combobox', {name: 'Contatto scarpa destra', exact: true}).selectOption('clipless'));
  const setup = await editAndReadPreview(page, () => foot.getByLabel('Distanza asse–punta (mm)', {exact: true}).fill('150'));
  await openPanel(page, 'panel-cockpit', 'Enter');
  await entry.press('Enter');
  await dialog.getByText('Posa a 0°.', {exact: true}).waitFor();
  const angle = dialog.getByLabel('Angolo di sterzo (°)', {exact: true});
  assert.equal(await angle.evaluate((input) => document.activeElement === input), true);
  await angle.fill('20');
  await dialog.getByText('Posa a 20°.', {exact: true}).waitFor();
  const tire = dialog.locator('[data-steering-part="tire"]');
  assert.equal(await tire.isVisible(), true);
  assert.ok((await tire.getAttribute('points')).length > 10);
  assert.equal(await dialog.locator('[data-steering-part="right"]').count(), 1);

  const step = dialog.getByLabel('Passo massimo della scansione (°)');
  const sweep = dialog.getByRole('button', {name: 'Analizza intervallo'});
  await step.fill('0');
  await sweep.press('Enter');
  await dialog.locator('#steering-step[aria-invalid="true"]').waitFor();
  assert.equal(await step.evaluate((input) => document.activeElement === input), true);
  await step.fill('10');
  await sweep.press('Enter');
  await dialog.getByText(/15 pose da/).waitFor();
  await dialog.getByRole('button', {name: /Vai alla posa peggiore/}).press('Enter');
  await page.waitForFunction(() => document.querySelector('#steering-status').textContent.startsWith('Posa a '));
  assert.ok(Number(await angle.inputValue()) >= -70 && Number(await angle.inputValue()) <= 70);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path: path.join(artifacts, 'bikecraft-ux-steering-mobile.png')});
  await angle.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((button) => document.activeElement === button), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), setup.document);

  await entry.press('Enter');
  const mode = dialog.getByLabel('Ingombri da controllare');
  await mode.selectOption('front');
  await dialog.getByText(/Pneumatico–obliquo/).waitFor();
  await dialog.getByText(/Per controllare la corona/).waitFor();
  await angle.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  const mounted = await editAndReadPreview(page, () => page.locator('#attach-front-end').press('Enter'));
  await entry.press('Enter');
  await angle.fill('110');
  await dialog.getByText('Posa a 110°.', {exact: true}).waitFor();
  await dialog.getByText(/Corona–pneumatico/).waitFor();
  await step.fill('22');
  await sweep.press('Enter');
  await dialog.getByText(/11 pose da −110° a \+110°/).waitFor();
  assert.equal(await dialog.locator('[data-steering-part="down_tube"]').isVisible(), true);
  assert.equal(await dialog.locator('[data-steering-part="crown"]').isVisible(), true);
  assert.equal(await dialog.getByText(/Per controllare la corona/).isVisible(), false);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path: path.join(artifacts, 'bikecraft-ux-front-clearance-mobile.png')});
  const animation = dialog.locator('#steering-animation');
  assert.equal(await animation.evaluate(el=>el.open),false);
  await animation.locator('summary').press('Enter');
  await animation.getByLabel('Da (°)',{exact:true}).fill('30');
  const gifButton = animation.getByRole('button',{name:'Scarica GIF dello sterzo'});
  await gifButton.press('Enter');
  await dialog.locator('#steering-gif-status').filter({hasText:'Scegli due angoli distinti.'}).waitFor();
  await animation.getByLabel('Da (°)',{exact:true}).fill('-30');
  await animation.getByLabel('Fotogrammi').fill('4');
  await animation.getByLabel('Larghezza (px)').fill('240');
  await assertNoHorizontalOverflow(page);
  await animation.locator('summary').scrollIntoViewIfNeeded();
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-steering-gif-mobile.png')});
  const [gif] = await Promise.all([page.waitForEvent('download'),gifButton.press('Enter')]);
  assert.equal(gif.suggestedFilename(),'sterzo-bikecraft.gif');
  const gifBytes = await fs.readFile(await gif.path());
  assert.equal(gifBytes.toString('ascii',0,6),'GIF89a');
  assert.equal(gifBytes.readUInt16LE(6),240);
  await dialog.locator('#steering-gif-status').filter({hasText:'GIF dello sterzo pronto.'}).waitFor();
  await mode.selectOption('toe');
  await dialog.getByText('Posa a 0°.', {exact: true}).waitFor();
  assert.equal(await angle.getAttribute('max'), '70');
  await angle.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((button) => document.activeElement === button), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), mounted.document);
}

async function exerciseMountedSteering(page, {english = false, capture = ""} = {}) {
  const fixtures = path.resolve(__dirname, '../tests/fixtures/core_contract/v1');
  const frame = JSON.parse(await fs.readFile(path.join(fixtures, 'road.json')));
  const {wheels} = JSON.parse(await fs.readFile(path.join(fixtures, 'assembly_flat.json')));
  const setup = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'mounted-steering.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({assembly_version:1, frame, wheels,
      front_end:{handlebar_width_mm:220}, cargo:{frame_bag:{}}, pump:{},
      accessories:[
        {id:'water', tube:'head_tube', distance_mm:10, clock_deg:0, bottle_diameter_mm:140, bottle_offset_mm:-80},
        {id:'fork', tube:'fork_left'},
      ],
    })),
  }));
  if (english) {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption('en');
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  }
  await openPanel(page, 'panel-cockpit', 'Enter');
  const entry = page.getByRole('button', {name:english ? 'Study steering' : 'Studia la sterzata', exact:true});
  await entry.press('Enter');
  const dialog = page.locator('#steering-dialog');
  assert.match(await dialog.locator('#steering-help').innerText(), english ? /Choose a pose/ : /Scegli una posa/);
  const mode = dialog.locator('#steering-analysis');
  await mode.selectOption('mounted');
  assert.equal(await mode.inputValue(), 'mounted');
  const advanced = dialog.locator('#steering-mounted-inputs');
  const disclosure = advanced.locator('summary');
  assert.equal(await disclosure.textContent(), english ? 'Hand and lever dimensions' : 'Quote di mani e leve');
  assert.equal(await advanced.evaluate(el => el.open), false);
  await dialog.getByText(english ? 'Enter a hand radius or lever dimensions.' : 'Inserisci il raggio di una mano o le quote di una leva.', {exact:true}).waitFor();
  assert.equal(await dialog.locator('#steering-animation').isVisible(), false);
  await disclosure.press('Space');
  assert.equal(await advanced.evaluate(el => el.open), true);
  const hand = dialog.locator('#steering-hand-left');
  await disclosure.press('Tab');
  assert.equal(await hand.evaluate(el => el === document.activeElement), true);
  const left = advanced.locator('[data-steering-side="left"]');
  await hand.fill('4');
  await disclosure.press('Enter');
  assert.equal(await advanced.evaluate(el => el.open), false);
  const sweep = dialog.locator('#steering-sweep');
  await sweep.press('Enter');
  await dialog.locator('#steering-hand-left[aria-invalid="true"]').waitFor();
  assert.equal(await hand.evaluate(el => el === document.activeElement), true);
  assert.equal(await advanced.evaluate(el => el.open), true);
  await dialog.getByText(english ? /Enter a hand radius from 5 to 100 mm/ : /Inserisci un raggio mano da 5 a 100 mm/).waitFor();
  await hand.fill('70');
  const pose = dialog.locator('#steering-pose');
  await pose.getByText(english ? /Left hand · Bottle water · Separated/ : /Mano sinistra · Borraccia water · Separati/).waitFor();
  await pose.getByText(english ? /Left hand · Top tube/ : /Mano sinistra · Tubo orizzontale/).waitFor();
  await pose.getByText(english ? /Left hand · Down tube/ : /Mano sinistra · Tubo obliquo/).waitFor();
  await pose.getByText(english ? /Left hand · Head tube/ : /Mano sinistra · Tubo sterzo/).waitFor();
  await pose.getByText(english ? /Left hand · Frame bag/ : /Mano sinistra · Borsa nel triangolo/).waitFor();
  await pose.getByText(english ? /Left hand · Frame pump/ : /Mano sinistra · Pompa sul telaio/).waitFor();
  assert.equal(await pose.getByText(/fork/).count(), 0);

  await left.locator('[data-lever]').press('Space');
  await left.locator('[data-lever-radius]').fill('8');
  for (const [axis, start, end] of [['x','0','0'], ['y','0','0'], ['z','-110','-110']]) {
    await left.locator(`[data-start="${axis}"]`).fill(start);
    await left.locator(`[data-end="${axis}"]`).fill(end);
  }
  await sweep.press('Enter');
  await left.locator('[data-end="x"][aria-invalid="true"]').waitFor();
  await dialog.getByText(english ? /centreline must be 1 to 250 mm/ : /linea centrale della leva deve misurare da 1 a 250 mm/).waitFor();
  await left.locator('[data-end="z"]').fill('-190');
  await pose.getByText(english ? /Left lever · Bottle water · Overlap/ : /Leva sinistra · Borraccia water · Sovrapposizione/).waitFor();
  await dialog.locator('#steering-step').fill('35');
  await sweep.press('Enter');
  const results = dialog.locator('#steering-summary');
  await results.getByText(english ? /Left hand · Bottle water · Inconclusive.*over the sweep/ : /Mano sinistra · Borraccia water · Indeterminato.*sull’intervallo/).waitFor();
  await results.getByText(english ? /Left lever · Bottle water · Overlap/ : /Leva sinistra · Borraccia water · Sovrapposizione/).waitFor();
  await results.getByText(english ? /Left lever · Top tube.*over the sweep/ : /Leva sinistra · Tubo orizzontale.*sull’intervallo/).waitFor();
  await results.getByText(english ? /Left lever · Head tube.*over the sweep/ : /Leva sinistra · Tubo sterzo.*sull’intervallo/).waitFor();
  await results.getByText(english ? /Left lever · Frame bag.*over the sweep/ : /Leva sinistra · Borsa nel triangolo.*sull’intervallo/).waitFor();
  await results.getByText(english ? /Left lever · Frame pump.*over the sweep/ : /Leva sinistra · Pompa sul telaio.*sull’intervallo/).waitFor();
  await results.getByRole('button', {name:english ? /Go to worst sampled pose.*Left lever.*Bottle water/ : /Vai alla posa peggiore.*Leva sinistra.*Borraccia water/}).press('Enter');
  await dialog.getByText(english ? 'Pose at 0°.' : 'Posa a 0°.', {exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
  if (capture) {
    await results.scrollIntoViewIfNeeded();
    await dialog.screenshot({path:path.join(artifacts, `bikecraft-ux-mounted-steering-${capture}.png`)});
  }

  await mode.selectOption('toe');
  await dialog.locator('#steering-plot').waitFor();
  assert.equal(await advanced.isVisible(), false);
  await mode.selectOption('mounted');
  assert.equal(await hand.inputValue(), '70');
  assert.equal(await left.locator('[data-end="z"]').inputValue(), '-190');
  await mode.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), setup.document);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const savedPath = await saved.path();
  assert.deepEqual(JSON.parse(await fs.readFile(savedPath)), setup.document);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(savedPath));
  assert.deepEqual(reopened.document, setup.document);
}

async function exerciseAnalysisEnglish(page) {
  const file = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const original = await editAndReadPreview(page,() => page.locator('#file').setInputFiles(file));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page,'panel-cockpit','Enter');
  const entry = page.getByRole('button',{name:'Study steering',exact:true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Steering study'});
  await dialog.getByRole('combobox',{name:'Clearances to check'}).selectOption('front');
  const angle = dialog.getByRole('spinbutton',{name:'Steering angle (°)'});
  await angle.fill('120');
  await dialog.getByText('Choose an angle from −110° to +110°.',{exact:true}).waitFor();
  await angle.fill('22.5');
  await dialog.getByText('Pose at 22.5°.',{exact:true}).waitFor();
  await dialog.getByRole('img',{name:'Plan view of fork, tyre and down tube'}).waitFor();
  await dialog.getByRole('spinbutton',{name:'Maximum sweep step (°)'}).fill('22');
  await dialog.getByRole('button',{name:'Analyse sweep'}).press('Enter');
  await dialog.getByText(/11 poses from −110° to \+110°/).waitFor();
  await dialog.getByRole('button',{name:/Go to worst sampled pose.*Crown–down tube/}).waitFor();
  await dialog.getByText('Steering GIF',{exact:true}).press('Enter');
  await dialog.getByRole('spinbutton',{name:'From (°)',exact:true}).fill('30');
  const download = dialog.getByRole('button',{name:'Download steering GIF'});
  await download.press('Enter');
  await dialog.getByText('Choose two distinct angles.',{exact:true}).waitFor();
  await dialog.getByRole('spinbutton',{name:'From (°)',exact:true}).fill('-30');
  await dialog.getByRole('spinbutton',{name:'Frames',exact:true}).fill('2');
  await dialog.getByRole('spinbutton',{name:'Width (px)',exact:true}).fill('160');
  const [gif] = await Promise.all([page.waitForEvent('download'),download.press('Enter')]);
  assert.equal((await fs.readFile(await gif.path())).toString('ascii',0,6),'GIF89a');
  await dialog.getByText('Steering GIF ready.',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.equal(await entry.evaluate(button => document.activeElement === button),true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);

  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await page.locator('#ground-metrics summary').press('Enter');
  await page.locator('#view-more').press('Enter');
  await page.getByRole('button',{name:'Study lean clearance'}).press('Enter');
  const lean = page.getByRole('dialog',{name:'Lean angle and ground clearance'});
  await lean.getByRole('spinbutton',{name:'Lean angle (°)'}).fill('20.5');
  await lean.getByText('Pose at 20.5°.',{exact:true}).waitFor();
  await lean.getByRole('img',{name:'Front view of tyres, pedals and ground plane'}).waitFor();
  await lean.getByRole('button',{name:'Close',exact:true}).press('Enter');

  await openPanel(page, 'panel-fork', 'Enter');
  const forkType = page.getByLabel('Fork type');
  if (!(await forkType.isVisible())) await page.getByText('Type and suspension',{exact:true}).press('Space');
  const fork = await editAndReadPreview(page,() => forkType.selectOption('suspension'));
  await page.getByRole('button',{name:'Analyse full travel'}).press('Enter');
  const travel = page.getByRole('dialog',{name:'Fork travel'});
  const slider = travel.getByRole('slider',{name:'Position through travel'});
  await slider.waitFor();
  await slider.press('End');
  await travel.getByRole('button',{name:/Show sample at .*Tyre–down tube/}).waitFor();
  await travel.getByRole('img',{name:'Side view of tyre, down tube and fork'}).waitFor();
  await assertNoHorizontalOverflow(page);
  await travel.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),fork.document);
}

async function exerciseBcadImport(page) {
  if (await page.locator('#panel-geometry').getAttribute('open') === null) {
    await openPanel(page, 'panel-geometry', 'Enter');
  }
  await showGeometry(page);
  const original = await editAndReadPreview(page, () => page.locator('#field-reach').fill('397'));
  const entry = page.locator('#open-csv');
  await entry.press('Enter');
  const dialog = page.locator('#csv-dialog');
  const format = dialog.getByLabel('Formato',{exact:true});
  const verify = dialog.getByRole('button',{name:'Verifica importazione'});
  assert.equal(await format.evaluate(el => el === document.activeElement), true);
  await format.selectOption('bcad');
  assert.equal(await dialog.getByLabel('Preset di mappatura JSON').isVisible(), false);
  await dialog.getByLabel('File .bcad').setInputFiles({
    name:'invalid.bcad', mimeType:'application/xml', buffer:Buffer.from('<properties>'),
  });
  await verify.press('Enter');
  await dialog.getByRole('alert').getByText(/XML non valido/).waitFor();
  const fixture = path.join(__dirname, '../tests/fixtures/core_contract/v1/bcad_geometry.bcad');
  await dialog.getByLabel('File .bcad').setInputFiles(fixture);
  await verify.press('Enter');
  const title = dialog.getByRole('heading',{name:'Anteprima importazione'});
  await title.waitFor();
  assert.equal(await title.evaluate(el => el === document.activeElement), true);
  await dialog.getByText(/\.bcad 15\.0/).waitFor();
  await dialog.getByText(/392,3 mm/).waitFor();
  await dialog.locator('#bcad-preview svg').waitFor();
  const assumptions = dialog.getByText(/Quote del preset e derivate/);
  await assumptions.press('Enter');
  assert.equal(await dialog.locator('#bcad-assumptions ul').isVisible(), true);
  await assumptions.press('Enter');
  await assertNoHorizontalOverflow(page);
  const preset = dialog.getByLabel('Preset per le quote mancanti');
  await preset.selectOption('gravel');
  assert.equal(await title.isVisible(), false);
  await preset.selectOption('road');
  await verify.press('Enter');
  await title.waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-bcad-mobile.png')});
  const accept = dialog.getByRole('button',{name:'Scarta e importa'});
  const imported = await editAndReadPreview(page, () => accept.press('Enter'));
  assert.equal(imported.document.origin_format,'bikecad_bcad');
  assert.equal(imported.controls.reach,392.3);
  assert.equal(imported.document.evidence.reach.basis,'imported');
  await dialog.waitFor({state:'hidden'});
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:bytes,
  }));
  assert.deepEqual(reopened.document,imported.document);

  await entry.press('Enter');
  assert.equal(await format.inputValue(),'csv');
  const root = path.join(__dirname,'../examples/import-presets');
  await dialog.getByLabel('Tabella CSV').setInputFiles(path.join(root,'vertical-export-it-numeric.csv'));
  await dialog.getByLabel('Preset di mappatura JSON').setInputFiles(path.join(root,'vertical-export-it.json'));
  await verify.press('Enter');
  await title.waitFor();
  await dialog.getByText(/Modello 1/).waitFor();
  assert.equal(await dialog.locator('#bcad-preview').isVisible(),false);
  await page.screenshot({path:path.join(artifacts, `vertical-import-it-${page.viewportSize().width}.png`)});
  await title.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),reopened.document);
}

async function exerciseImportEnglish(page) {
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  const original = await page.evaluate(() => window.__lastPreview.document);
  await page.locator('#open-csv').press('Enter');
  const dialog = page.locator('#csv-dialog');
  await dialog.getByLabel('Format', {exact:true}).selectOption('bcad');
  const verify = dialog.getByRole('button', {name:'Check import'});
  const file = dialog.getByLabel('.bcad file');
  await file.setInputFiles({name:'invalid.bcad', mimeType:'application/xml', buffer:Buffer.from('<properties>')});
  await verify.press('Enter');
  const alert = dialog.getByRole('alert');
  await alert.getByText('Invalid .bcad XML file.').waitFor();
  assert.equal(await alert.evaluate(el => el === document.activeElement), true);
  await file.setInputFiles(path.join(__dirname, '../tests/fixtures/core_contract/v1/bcad_geometry.bcad'));
  await verify.press('Enter');
  const title = dialog.getByRole('heading', {name:'Import preview'});
  await title.waitFor();
  assert.equal(await title.evaluate(el => el === document.activeElement), true);
  await dialog.getByText(/\.bcad 15\.0/).waitFor();
  await dialog.getByText(/392\.3 mm/).waitFor();
  await dialog.getByText(/Unconverted properties/).waitFor();
  const svg = dialog.locator('#bcad-preview svg');
  assert.equal(await svg.getAttribute('aria-label'), 'Side preview of the imported frame');
  assert.match(await svg.locator('title').textContent(), /^Frame profile · /);
  await dialog.getByText(/Preset and derived dimensions/).press('Enter');
  assert.equal(await dialog.locator('#bcad-assumptions ul').isVisible(), true);
  await assertNoHorizontalOverflow(page);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original);
  await title.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#open-csv').press('Enter');
  const root = path.join(__dirname, '../examples/import-presets');
  await dialog.getByLabel('CSV table').setInputFiles(path.join(root, 'vertical-export-it-numeric.csv'));
  const mapping = dialog.getByLabel('JSON mapping preset');
  await mapping.setInputFiles({name:'bad.json', mimeType:'application/json', buffer:Buffer.from('{')});
  await verify.press('Enter');
  await alert.getByText('The mapping preset must be a valid JSON file.').waitFor();
  assert.equal(await alert.evaluate(el => el === document.activeElement), true);
  await mapping.setInputFiles(path.join(root, 'vertical-export-it.json'));
  await verify.press('Enter');
  await title.waitFor();
  await dialog.getByText(/Model 1/).waitFor();
  await dialog.getByText(/vertical export contains one model/).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts, `vertical-import-en-${page.viewportSize().width}.png`)});
  await title.press('Escape');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original);
}

async function exerciseCargoEnglish(page, capture = "") {
  const language = async locale => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(locale);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await language('en');
  if (!await page.locator('#panel-accessories[open]').count()) await openPanel(page, 'panel-accessories', 'Enter');
  if (!await page.locator('#accessories-panel[open]').count()) await page.locator('#accessories-panel > summary').press('Enter');
  const section = page.locator('#cargo-panel');
  if (!await section.evaluate(el => el.open)) await section.getByText('Bags and loads', {exact:true}).press('Enter');
  await section.getByText('Configure a rear rack to add a load.', {exact:true}).waitFor();
  assert.equal(await section.getByRole('button', {name:'Configure load'}).isDisabled(), true);
  await section.getByRole('button', {name:'Configure bag'}).press('Enter');
  const bag = page.getByRole('dialog', {name:'Frame bag'});
  const bagSave = bag.getByRole('button', {name:'Save bag', exact:true});
  assert.equal(await bag.getByLabel('Width (mm)',{exact:true}).evaluate(el => el === document.activeElement), true);
  const generated = await editAndReadPreview(page, () => bagSave.press('Enter'));
  await bag.waitFor({state:'hidden'});
  await section.getByText(/Down tube · At least .* mm of clearance/).waitFor();
  await section.getByRole('button', {name:'Edit bag', exact:true}).press('Enter');
  const bagDetails = bag.locator('summary').and(bag.getByText('Position and outline', {exact:true}));
  await bagDetails.press('Space');
  await bag.getByLabel('Use a custom outline').press('Space');
  const vertices = bag.locator('#bag-points > li');
  assert.equal(await vertices.nth(0).locator('strong').textContent(), 'Vertex 1');
  const vertex = vertices.nth(0);
  const x = vertex.getByLabel('X forward (mm)',{exact:true});
  const z = vertex.getByLabel('Z up (mm)',{exact:true});
  const original = [await x.inputValue(), await z.inputValue()];
  await x.fill(await vertices.nth(1).getByLabel('X forward (mm)',{exact:true}).inputValue());
  await z.fill(await vertices.nth(1).getByLabel('Z up (mm)',{exact:true}).inputValue());
  await bagDetails.press('Enter');
  await bagSave.press('Enter');
  const error = bag.getByRole('alert');
  await error.filter({hasText:/vertices must form a convex outline/}).waitFor();
  assert.equal(await error.evaluate(el => el === document.activeElement), true);
  assert.equal(await x.isVisible(), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), generated.document);
  if (capture) await bag.screenshot({path:path.join(artifacts, `bikecraft-ux-cargo-english-${capture}.png`)});
  await x.fill(original[0]);
  await z.fill(original[1]);
  const custom = await editAndReadPreview(page, () => bagSave.press('Enter'));
  await bag.waitFor({state:'hidden'});
  assert.equal(custom.document.cargo.frame_bag.outline_mm.length, 4);
  assert.equal(await section.getByRole('button', {name:'Edit bag', exact:true}).evaluate(el => el === document.activeElement), true);

  await page.locator('#rack-open').press('Enter');
  const rack = page.locator('#rack-dialog');
  await editAndReadPreview(page, () => rack.getByRole('button', {name:'Save rack', exact:true}).press('Enter'));
  await rack.waitFor({state:'hidden'});
  await section.getByRole('button', {name:'Configure load', exact:true}).press('Enter');
  const load = page.getByRole('dialog', {name:'Rack load'});
  await load.getByLabel('Length (mm)',{exact:true}).fill('360');
  await load.locator('summary').and(load.getByText('Offset on the rack deck', {exact:true})).press('Enter');
  await load.getByLabel('Left offset (mm)',{exact:true}).fill('2.5');
  const loaded = await editAndReadPreview(page, () => load.getByRole('button', {name:'Save load'}).press('Enter'));
  await load.waitFor({state:'hidden'});
  assert.equal(loaded.document.cargo.rack_load.lateral_mm, 2.5);
  assert.equal(loaded.cargo.rack_load.support, 'overhang');
  const coverage = loaded.cargo.rack_load.deck_coverage_fraction;
  const percent = locale => new Intl.NumberFormat(locale, {style:'percent', maximumFractionDigits:1}).format(coverage);
  await section.getByText(`Overhang. ${percent('en')} of the base is on the rack deck.`, {exact:true}).waitFor();

  const panniers = page.locator('#panniers-panel');
  await panniers.getByText('Panniers', {exact:true}).press('Enter');
  await panniers.getByRole('button', {name:'Right pannier', exact:true}).press('Enter');
  const right = page.getByRole('dialog', {name:'Right pannier'});
  const rightDetails = right.getByText('Position relative to the rack deck', {exact:true});
  await rightDetails.press('Enter');
  const gap = right.getByLabel('Gap from deck edge (mm)',{exact:true});
  await gap.fill('121');
  await rightDetails.press('Enter');
  const rightSave = right.getByRole('button', {name:'Save pannier'});
  await rightSave.press('Enter');
  assert.equal(await gap.isVisible(), true);
  assert.equal(await gap.inputValue(), '121');
  await gap.fill('12');
  await right.getByLabel('Forward offset (mm)',{exact:true}).fill('65.5');
  await editAndReadPreview(page, () => rightSave.press('Enter'));
  await right.waitFor({state:'hidden'});
  await panniers.getByText(/Shoe clearance not evaluated/).waitFor();
  await panniers.getByRole('button', {name:'Left pannier', exact:true}).press('Enter');
  const left = page.getByRole('dialog', {name:'Left pannier'});
  await left.getByRole('button', {name:'Copy dimensions from the other side'}).press('Enter');
  await left.getByText('Position relative to the rack deck', {exact:true}).press('Enter');
  assert.equal(await left.getByLabel('Forward offset (mm)',{exact:true}).inputValue(), '65.5');
  await assertNoHorizontalOverflow(page);
  assert.equal(await left.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
  const paired = await editAndReadPreview(page, () => left.getByRole('button', {name:'Save pannier'}).press('Enter'));
  await left.waitFor({state:'hidden'});
  assert.deepEqual(paired.document.cargo.pannier_left, paired.document.cargo.pannier_right);
  assert.deepEqual(paired.document.cargo.frame_bag, custom.document.cargo.frame_bag);
  assert.deepEqual(paired.document.cargo.rack_load, loaded.document.cargo.rack_load);
  await language('it');
  await section.getByText(`Sbalzo. Base sulla piattaforma ${percent('it')}.`, {exact:true}).waitFor();
  await language('en');
  await section.getByText(`Overhang. ${percent('en')} of the base is on the rack deck.`, {exact:true}).waitFor();
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = await download.path();
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(saved));
  assert.deepEqual(reopened.document, paired.document);
}

async function exercisePanniers(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  await page.locator('#cargo-panel > summary').press('Enter');
  const section = page.locator('#panniers-panel');
  await section.locator(':scope > summary').press('Enter');
  const leftEntry = section.getByRole('button', {name:'Borsa sinistra'});
  const rightEntry = section.getByRole('button', {name:'Borsa destra'});
  assert.equal(await rightEntry.isDisabled(), true);
  await page.locator('#rack-open').press('Enter');
  const rack = page.locator('#rack-dialog');
  await editAndReadPreview(page, () => rack.getByRole('button',{name:'Salva portapacchi'}).press('Enter'));
  await rack.waitFor({state:'hidden'});
  await rightEntry.press('Enter');
  const right = page.locator('#pannier-right-dialog');
  const save = right.getByRole('button', {name:'Salva borsa laterale'});
  assert.equal(await right.getByLabel('Lunghezza (mm)',{exact:true}).evaluate(el => el === document.activeElement), true);
  const advanced = right.locator('summary');
  await advanced.press('Enter');
  const gap = right.getByLabel('Distanza dal bordo (mm)',{exact:true});
  await gap.fill('121');
  await advanced.press('Enter');
  await save.press('Enter');
  assert.equal(await gap.isVisible(), true);
  assert.equal(await gap.inputValue(), '121');
  await gap.fill('12');
  await right.getByLabel('Spostamento avanti (mm)',{exact:true}).fill('65');
  await editAndReadPreview(page, () => save.press('Enter'));
  await right.waitFor({state:'hidden'});
  await section.getByText(/Scarpa non valutata/).waitFor();
  assert.equal(await rightEntry.evaluate(el => el === document.activeElement), true);
  await leftEntry.press('Enter');
  const left = page.locator('#pannier-left-dialog');
  await left.getByRole('button', {name:'Copia misure dall’altro lato'}).press('Enter');
  await left.locator('summary').press('Enter');
  assert.equal(await left.getByLabel('Spostamento avanti (mm)',{exact:true}).inputValue(), '65');
  await assertNoHorizontalOverflow(page);
  await left.screenshot({path:path.join(artifacts, 'bikecraft-ux-pannier-mobile.png')});
  const pair = await editAndReadPreview(page, () => left.getByRole('button',{name:'Salva borsa laterale'}).press('Enter'));
  assert.deepEqual(pair.document.cargo.pannier_left, pair.document.cargo.pannier_right);

  await openPanel(page, 'panel-drivetrain', 'Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  await openPanel(page, 'panel-rider', 'Enter');
  const shoe = page.locator('#shoe-right');
  await shoe.locator(':scope > summary').press('Enter');
  const withShoe = await editAndReadPreview(page, () =>
    shoe.getByRole('combobox', {name: 'Contatto scarpa destra', exact: true}).selectOption('clipless'));
  assert.equal(withShoe.cargo.pannier_right.shoe_sweep.status,'overlap');
  assert.equal(withShoe.cargo.pannier_left.shoe_sweep.status,'not_evaluated');
  await editAndReadPreview(page, () => page.locator('[data-view="top"]').press('Space'));
  await closeOpenPanels(page);
  await page.locator('[data-cargo="pannier_right"] polygon').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await right.waitFor();
  await advanced.press('Enter');
  await gap.fill('120');
  const moved = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(moved.cargo.pannier_right.shoe_sweep.status, 'separated');
  await section.getByText(/Scarpa · Almeno .* mm di luce sul giro/).waitFor();
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.cargo.pannier_right.shoe_sweep.status,'overlap');
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:bytes,
  }));
  assert.deepEqual(reopened.document.cargo, undone.document.cargo);
}

async function exerciseCargo(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#cargo-panel');
  await section.locator(':scope > summary').press('Enter');
  const bagEntry = page.locator('#frame-bag-open');
  const template = section.getByRole('button',{name:'Scarica sagoma SVG 1:1'});
  assert.equal(await template.isVisible(),false);
  const loadEntry = page.locator('#rack-load-open');
  assert.equal(await loadEntry.isDisabled(), true);
  await section.getByText('Configura un portapacchi per aggiungere il carico.').waitFor();
  await bagEntry.press('Enter');
  const bag = page.locator('#frame-bag-dialog');
  const save = bag.getByRole('button', {name:'Salva borsa'});
  assert.equal(await bag.getByLabel('Larghezza (mm)',{exact:true}).evaluate(el => el === document.activeElement), true);
  const initial = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(initial.document.cargo.frame_bag.width_mm, 64);
  await bag.waitFor({state:'hidden'});
  await section.getByText(/Obliquo · Almeno/).waitFor();
  await closeOpenPanels(page);
  await page.locator('[data-cargo="frame_bag"] polygon').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await bag.waitFor();
  await expand(page, '#frame-bag-dialog details');
  const area = bag.getByLabel('Area della sagoma utile (%)');
  await area.fill('101');
  await save.press('Enter');
  assert.equal(await area.evaluate(el => !el.validity.valid),true);
  await area.fill('75');
  const fitted = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(fitted.document.cargo.frame_bag.area_percent,75);
  assert.ok(Math.abs(fitted.cargo.frame_bag.generated_side_area_percent - 75) < 1e-8);
  assert.equal(fitted.document.cargo.frame_bag.width_mm,64);
  await section.getByText(/75% della sagoma utile/).waitFor();
  const [outline] = await Promise.all([page.waitForEvent('download'), template.press('Enter')]);
  assert.equal(outline.suggestedFilename(), 'sagoma-borsa.svg');
  const svg = await fs.readFile(await outline.path(), 'utf8');
  const physicalSize = /width="([0-9.]+)mm" height="([0-9.]+)mm" viewBox="[^ ]+ [^ ]+ ([0-9.]+) ([0-9.]+)"/.exec(svg);
  assert.ok(physicalSize);
  assert.deepEqual(physicalSize.slice(1,3),physicalSize.slice(3,5));
  assert.match(svg, /id="scale-check"[^>]+ h 100 /);
  assert.match(svg, /id="bb-datum"/);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),fitted.document);
  await bagEntry.press('Enter');
  await bag.locator('summary').press('Enter');
  assert.equal(await area.inputValue(),'75');
  await area.fill('');
  const lower = bag.getByLabel('Spostamento in alto (mm)',{exact:true});
  await lower.fill('-24');
  const shifted = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(shifted.document.cargo.frame_bag.offset_z_mm, -24);
  assert.equal(shifted.document.cargo.frame_bag.area_percent,undefined);
  await section.getByText('Obliquo · Sovrapposizione', {exact:true}).waitFor();
  const review = page.locator('#review-project-checks');
  await review.press('Enter');
  const warning = page.getByRole('button', {name:'Sovrapposizione di studio (Borsa nel triangolo)'});
  await warning.press('Enter');
  assert.equal(await bagEntry.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), shifted.document);
  await bagEntry.press('Enter');
  await bag.locator('summary').press('Enter');
  await lower.fill('0');
  // The full bag still reaches the top tube at zero offset in this frame.
  await area.fill('60');
  const cleared = await editAndReadPreview(page, () => save.press('Enter'));
  assert.ok(Object.values(cleared.cargo.frame_bag.clearance).every(row => row.status === 'separated'));
  assert.equal(await review.isHidden(), true);
  const checks = page.locator('#project-checks');
  const repeated = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(repeated.document, shifted.document);
  await review.press('Enter');
  await warning.waitFor();
  await page.keyboard.press('Escape');
  await checks.waitFor({state:'hidden'});
  await bagEntry.press('Enter');
  await bag.locator('summary').press('Enter');
  await bag.getByLabel('Usa una sagoma personalizzata').check();
  assert.equal(await area.isDisabled(),true);
  await assertNoHorizontalOverflow(page);
  await bag.screenshot({path:path.join(artifacts, 'bikecraft-ux-cargo-mobile.png')});
  const points = bag.locator('#bag-points li');
  const x1 = points.nth(0).getByLabel('X avanti (mm)',{exact:true});
  const z1 = points.nth(0).getByLabel('Z in alto (mm)',{exact:true});
  const original = [await x1.inputValue(), await z1.inputValue()];
  await x1.fill(await points.nth(1).getByLabel('X avanti (mm)',{exact:true}).inputValue());
  await z1.fill(await points.nth(1).getByLabel('Z in alto (mm)',{exact:true}).inputValue());
  await save.press('Enter');
  await bag.getByRole('alert').getByText(/contorno convesso/).waitFor();
  await x1.fill(original[0]);
  await z1.fill(original[1]);
  const custom = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(custom.document.cargo.frame_bag.outline_mm.length, 4);
  await bag.waitFor({state:'hidden'});

  await page.locator('#rack-open').press('Enter');
  const rack = page.locator('#rack-dialog');
  await editAndReadPreview(page, () => rack.getByRole('button',{name:'Salva portapacchi'}).press('Enter'));
  await rack.waitFor({state:'hidden'});
  await loadEntry.press('Enter');
  const load = page.locator('#rack-load-dialog');
  await load.getByLabel('Lunghezza (mm)',{exact:true}).fill('360');
  const loaded = await editAndReadPreview(page, () => load.getByRole('button',{name:'Salva carico'}).press('Enter'));
  assert.equal(loaded.document.cargo.rack_load.length_mm, 360);
  await load.waitFor({state:'hidden'});
  await section.getByText(/Sbalzo. Base sulla piattaforma/).waitFor();
  await page.locator('#rack-open').press('Enter');
  await rack.getByRole('button',{name:'Rimuovi portapacchi'}).press('Enter');
  await rack.getByRole('alert').getByText(/Rimuovi prima il carico/).waitFor();
  await page.keyboard.press('Escape');
  await rack.waitFor({state:'hidden'});
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(restored.document.cargo.rack_load, null);
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:bytes,
  }));
  assert.deepEqual(reopened.document.cargo, restored.document.cargo);
  assert.deepEqual(reopened.project_review, restored.project_review);
}

async function exerciseCableSteering(page) {
  const fixture = JSON.parse(await fs.readFile(path.join(__dirname, '../examples/cable-steering-study.json'), 'utf8')).payload;
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'cables.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(fixture.document)),
  }));
  await openPanel(page, 'panel-accessories', 'Enter');
  const cableSection = page.locator('#cable-panel');
  if (!await cableSection.evaluate(section => section.open)) await cableSection.locator(':scope > summary').press('Enter');
  const entry = page.locator('#cable-steering-open');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Studia la sterzata delle guaine'});
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth), true);
  const run = dialog.locator('#cable-steering-run');
  await run.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Seleziona almeno un punto libero'}).waitFor();
  for (const [id, indices] of Object.entries(fixture.configuration.moving_waypoints)) {
    for (const index of indices) await dialog.locator(`input[data-route="${id}"][data-index="${index}"]`).press('Space');
  }
  await dialog.locator('#cable-steering-from').fill('60');
  await dialog.locator('#cable-steering-to').fill('-60');
  await run.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'angolo iniziale'}).waitFor();
  await dialog.locator('#cable-steering-from').fill('-60');
  await dialog.locator('#cable-steering-to').fill('60');
  await dialog.locator('#cable-steering-step').fill('15');
  await run.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Analisi completata'}).waitFor();
  const results = dialog.locator('#cable-steering-results');
  assert.equal(await results.locator('details').count(),5);
  const dropper = results.locator('details').filter({hasText:'dropper'});
  await dropper.locator('summary').filter({hasText:'pose fattibili: 7 · non fattibili: 2'}).press('Enter');
  assert.equal(await dropper.locator('li').count(),9);
  assert.equal(await dropper.getByText(/Raggio non raggiungibile/).count(),2);
  await dropper.getByText(/Inviluppo campionato/).waitFor();
  await dropper.getByText(/Limite esterno continuo/).waitFor();
  const options = dialog.locator('#cable-steering-clearance');
  assert.equal(await options.getAttribute('open'),null);
  assert.equal(await dropper.getByText(/Nessuna borraccia/).count(),0);
  await options.locator('summary').press('Space');
  await options.getByRole('checkbox').press('Space');
  assert.equal(await results.isHidden(),true);
  await options.locator('summary').press('Enter');
  await run.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Analisi completata'}).waitFor();
  await dropper.locator('summary').press('Enter');
  await dropper.getByText('Nessuna borraccia fissata al telaio da verificare.').waitFor();
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),loaded.document);
  await dialog.locator('#cable-steering-step').fill('10');
  assert.equal(await results.isHidden(),true);
  await page.evaluate(() => { window.__holdCore = true; });
  await run.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Analisi in corso'}).waitFor();
  await dialog.locator('#cable-steering-step').fill('12');
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await run.waitFor({state:'visible'});
  await page.waitForFunction(() => !document.querySelector('#cable-steering-run').disabled);
  assert.equal(await results.isHidden(),true);
  await dialog.press('Escape');
  assert.equal(await entry.evaluate(el => el === document.activeElement),true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),loaded.document);
  const allFailed = structuredClone(fixture.document);
  const route = allFailed.cables.routes[0];
  route.bend_radius_mm = 200;
  route.waypoints = [[385, 0, 555], [405, 0, 555], [405, 20, 555]];
  allFailed.cables = {routes:[route]};
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'cable-failed.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(allFailed)),
  }));
  await openPanel(page, 'panel-accessories', 'Enter');
  if (await page.locator('#accessories-panel').getAttribute('open') === null) await page.locator('#accessories-panel > summary').press('Enter');
  if (await page.locator('#cable-panel').getAttribute('open') === null) await page.locator('#cable-panel > summary').press('Enter');
  await entry.press('Enter');
  await dialog.locator(`input[data-route="${route.id}"][data-index="1"]`).press('Space');
  await dialog.locator('#cable-steering-from').fill('0');
  await dialog.locator('#cable-steering-to').fill('1');
  await run.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Analisi completata'}).waitFor();
  const failed = results.locator('details').first();
  await failed.locator('summary').press('Enter');
  await failed.getByText('Nessuna posa fattibile campionata: inviluppo non disponibile.').waitFor();
  await failed.getByText(/Limite esterno continuo/).waitFor();
  await dialog.press('Escape');
}

async function exerciseCableBottleClearance(page) {
  const fixture = JSON.parse(await fs.readFile(path.join(__dirname, '../examples/cable-steering-study.json'), 'utf8')).payload;
  fixture.document.accessories = [{id:'water',tube:'head_tube',distance_mm:10,clock_deg:0,
    equipment:'bottle',bottle_diameter_mm:100,bottle_offset_mm:0}];
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'cable-bottles.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(fixture.document)),
  }));
  await openPanel(page,'panel-accessories','Enter');
  await page.locator('#cable-panel > summary').press('Enter');
  await page.locator('#cable-steering-open').press('Enter');
  const dialog = page.locator('#cable-steering-dialog');
  const options = dialog.locator('#cable-steering-clearance');
  const check = options.getByRole('checkbox');
  assert.equal(await options.getAttribute('open'),null);
  await options.locator('summary').press('Space');
  for (const control of [check, dialog.locator('#cable-steering-points input').first()]) {
    assert.equal(await control.evaluate(input => {
      const label = input.parentElement;
      const copy = [...label.childNodes].find(node => node !== input && node.textContent.trim());
      const range = document.createRange();
      range.selectNodeContents(copy);
      const line = range.getClientRects()[0];
      const box = input.getBoundingClientRect();
      return box.right < line.left && box.top < line.bottom && box.bottom > line.top;
    }),true);
  }
  assert.equal(await check.isChecked(),false);
  await check.press('Space');
  await options.locator('summary').press('Enter');
  assert.equal(await dialog.locator('#cable-steering-bottles').isChecked(),true);
  for (const index of fixture.configuration.moving_waypoints['front-brake']) {
    await dialog.locator(`input[data-route="front-brake"][data-index="${index}"]`).press('Space');
  }
  for (const [field,key] of [['from','from_deg'],['to','to_deg'],['step','step_deg']]) {
    await dialog.locator('#cable-steering-' + field).fill(String(fixture.configuration[key]));
  }
  await dialog.locator('#cable-steering-run').press('Enter');
  await dialog.getByRole('status').filter({hasText:'Analisi completata'}).waitFor();
  const route = dialog.locator('#cable-steering-results > details');
  const summary = route.locator('summary');
  assert.match(await summary.textContent(), /Sovrapposizioni 5 · indeterminate 0/);
  assert.equal(await route.getAttribute('open'),null);
  await summary.press('Enter');
  assert.equal(await route.getByText(/water_bottle · Sovrapposizione · luce/).count(),5);
  assert.equal(await route.getByText(/water_bottle · Separata · luce/).count(),4);
  await route.getByText(/Limite esterno continuo/).waitFor();
  assert.ok(await dialog.evaluate(el=>el.scrollWidth <= el.clientWidth + 1));
  await assertNoHorizontalOverflow(page);
  if (await page.evaluate(() => innerWidth === 390)) {
    await summary.scrollIntoViewIfNeeded();
    await page.screenshot({path:path.join(artifacts,'bikecraft-ux-cable-bottles.png')});
  }
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.activeElement?.id==='cable-steering-open');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),loaded.document);
  const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await file.path()));
  assert.deepEqual(reopened.document,loaded.document);
}

async function exerciseCablesEnglish(page, capture = "") {
  const language = async locale => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(locale);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await language('en');
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#cable-panel');
  await section.getByText('Cable and hose routing', {exact:true}).press('Enter');
  const guideDialog = page.getByRole('dialog', {name:'Cable guide or port'});
  const guideEntry = section.getByRole('button', {name:'Add guide', exact:true});
  await guideEntry.press('Enter');
  const kind = guideDialog.getByLabel('Type');
  assert.equal(await kind.evaluate(el => el === document.activeElement), true);
  assert.equal(await guideDialog.getByLabel('Tube', {exact:true}).locator('option:checked').textContent(), 'Down tube');
  await guideDialog.getByLabel('Distance along tube (mm)',{exact:true}).fill('132.5');
  const guideDetails = guideDialog.getByText('Orientation and dimensions', {exact:true});
  await guideDetails.press('Space');
  const channels = guideDialog.getByLabel('Channels', {exact:true});
  await channels.fill('5');
  await guideDetails.press('Enter');
  const saveGuide = guideDialog.getByRole('button', {name:'Save guide'});
  await saveGuide.press('Enter');
  assert.equal(await channels.isVisible(), true);
  await channels.fill('2');
  const withGuide = await editAndReadPreview(page, () => saveGuide.press('Enter'));
  assert.equal(withGuide.document.cables.guides[0].channels, 2);
  await guideDialog.waitFor({state:'hidden'});
  const guide = section.getByRole('button', {name:'External guide · guida-1'});
  assert.equal(await guide.evaluate(el => el === document.activeElement), true);
  await section.getByText('Down tube · 132.5 mm', {exact:true}).waitFor();

  await section.getByRole('button', {name:'Add route', exact:true}).press('Enter');
  const routeDialog = page.getByRole('dialog', {name:'Cable route'});
  await routeDialog.getByLabel('Purpose').selectOption({label:'Rear brake'});
  const points = routeDialog.locator('#cable-waypoints > li');
  assert.equal(await points.nth(0).locator('strong').textContent(), 'Point 1');
  await points.nth(0).getByLabel('Reference').selectOption({label:'Guide channel'});
  assert.equal(await points.nth(0).getByLabel('Guide', {exact:true}).locator('option:checked').textContent(), 'External guide · guida-1');
  await points.nth(0).getByLabel('Channel', {exact:true}).selectOption('2');
  await points.nth(1).getByLabel('X forward (mm)',{exact:true}).fill('210');
  await points.nth(1).getByLabel('Y left (mm)',{exact:true}).fill('-80.5');
  await points.nth(1).getByLabel('Z up (mm)',{exact:true}).fill('185');
  const routeDetails = routeDialog.locator('summary').and(routeDialog.getByText('Diameter and bend radius', {exact:true}));
  await routeDetails.press('Enter');
  const diameter = routeDialog.getByLabel('Diameter (mm)', {exact:true});
  await diameter.fill('7');
  await routeDetails.press('Enter');
  const saveRoute = routeDialog.getByRole('button', {name:'Save route'});
  await saveRoute.press('Enter');
  const error = routeDialog.getByRole('alert');
  await error.filter({hasText:'Route percorso-1 is wider than its guide channel.'}).waitFor();
  assert.equal(await error.evaluate(el => el === document.activeElement), true);
  assert.equal(await diameter.isVisible(), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), withGuide.document);
  await assertNoHorizontalOverflow(page);
  assert.equal(await routeDialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
  if (capture) await routeDialog.screenshot({path:path.join(artifacts, `bikecraft-ux-cables-english-${capture}.png`)});
  await diameter.fill('2');
  const routed = await editAndReadPreview(page, () => saveRoute.press('Enter'));
  const savedRoute = routed.document.cables.routes[0];
  assert.deepEqual(savedRoute.waypoints, [{guide:'guida-1', channel:2}, [210,-80.5,185]]);
  assert.equal(savedRoute.purpose, 'rear_brake');
  await routeDialog.waitFor({state:'hidden'});
  await section.getByText(/^Length .* mm$/).waitFor();
  await language('it');
  await section.getByRole('button', {name:'Freno posteriore · percorso-1'}).waitFor();
  await section.getByText('Obliquo · 132,5 mm', {exact:true}).waitFor();
  await language('en');
  await guide.press('Enter');
  await guideDialog.getByRole('button', {name:'Remove guide'}).press('Enter');
  await guideDialog.getByRole('alert').filter({hasText:/A route uses this guide/}).waitFor();
  await page.keyboard.press('Escape');
  await guideDialog.waitFor({state:'hidden'});
  assert.equal(await guide.evaluate(el => el === document.activeElement), true);
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = await download.path();
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(saved));
  assert.deepEqual(reopened.document, routed.document);
}

async function exerciseCables(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#cable-panel');
  await section.locator(':scope > summary').press('Enter');
  const guideDialog = page.locator('#cable-guide-dialog');
  const routeDialog = page.locator('#cable-route-dialog');
  const guideEntry = section.getByRole('button', {name:'Aggiungi guida'});
  const routeEntry = section.getByRole('button', {name:'Aggiungi percorso'});
  await guideEntry.press('Enter');
  const kind = guideDialog.getByLabel('Tipo');
  assert.equal(await kind.evaluate(el => el === document.activeElement), true);
  await guideDialog.locator('summary').press('Enter');
  await guideDialog.getByLabel('Canali').fill('5');
  await guideDialog.locator('summary').press('Enter');
  const saveGuide = guideDialog.getByRole('button', {name:'Salva guida'});
  await saveGuide.press('Enter');
  assert.equal(await guideDialog.getByLabel('Canali').isVisible(), true);
  await guideDialog.getByLabel('Canali').fill('4');
  const guides = await editAndReadPreview(page, () => saveGuide.press('Enter'));
  assert.equal(guides.document.cables.guides[0].channels, 4);
  await guideDialog.waitFor({state:'hidden'});
  const guide = section.getByRole('button', {name:'Guida esterna · guida-1'});
  assert.equal(await guide.evaluate(el => el === document.activeElement), true);
  await guideEntry.press('Enter');
  await kind.selectOption('port');
  const withPort = await editAndReadPreview(page, () => saveGuide.press('Enter'));
  assert.equal(withPort.document.cables.guides[1].kind, 'port');
  await guideDialog.waitFor({state:'hidden'});
  await closeOpenPanels(page);
  await page.locator('circle[data-cable-guide="guida-2"]').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await guideDialog.waitFor();
  await kind.press('Escape');
  await guideDialog.waitFor({state:'hidden'});

  await openPanel(page, 'panel-accessories', 'Enter');
  await expand(page, '#cable-panel');
  await routeEntry.press('Enter');
  await routeDialog.getByLabel('Funzione').selectOption('rear_brake');
  const points = routeDialog.locator('#cable-waypoints > li');
  await points.nth(0).getByLabel('Riferimento').selectOption('guide');
  await points.nth(0).getByLabel('Canale', {exact:true}).selectOption('4');
  await points.nth(1).getByLabel('X avanti (mm)',{exact:true}).fill('200');
  await points.nth(1).getByLabel('Y a sinistra (mm)',{exact:true}).fill('-80');
  await points.nth(1).getByLabel('Z in alto (mm)',{exact:true}).fill('180');
  await assertNoHorizontalOverflow(page);
  await routeDialog.screenshot({path: path.join(artifacts,'bikecraft-ux-cables-mobile.png')});
  const route = await editAndReadPreview(page, () => routeDialog.getByRole('button', {name:'Salva percorso'}).press('Enter'));
  assert.deepEqual(route.document.cables.routes[0].waypoints[0], {guide:'guida-1',channel:4});
  await routeDialog.waitFor({state:'hidden'});
  await section.getByText(/Lunghezza .* mm/).waitFor();
  await guide.press('Enter');
  await guideDialog.getByRole('button',{name:'Rimuovi guida'}).press('Enter');
  await guideDialog.getByRole('alert').getByText(/usata da un percorso/).waitFor();
  await page.keyboard.press('Escape');
  await guideDialog.waitFor({state:'hidden'});
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(restored.document.cables.routes.length, 0);
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.cables, restored.document.cables);
}

async function exerciseRack(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#accessories-panel');
  const fender = page.locator('#fender-dialog');
  await section.getByRole('button', {name: 'Parafango posteriore', exact: true}).press('Enter');
  await editAndReadPreview(page, () => fender.getByRole('button', {name: 'Salva parafango'}).press('Enter'));
  await fender.waitFor({state: 'hidden'});
  const entry = page.locator('#rack-open');
  await entry.press('Enter');
  const editor = page.locator('#rack-dialog');
  const save = editor.getByRole('button', {name: 'Salva portapacchi'});
  const height = editor.getByLabel('Altezza dall’asse (mm)',{exact:true});
  assert.equal(await height.evaluate((el) => el === document.activeElement), true);
  const advanced = editor.locator('summary');
  await advanced.press('Enter');
  const rods = editor.getByLabel('Diametro aste (mm)',{exact:true});
  await rods.fill('4');
  await advanced.press('Enter');
  await save.press('Enter');
  assert.equal(await rods.isVisible(), true);
  assert.equal(await rods.inputValue(), '4');
  await rods.fill('10');
  const original = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(original.document.rack.deck_height_mm, 380);
  await editor.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((el) => el === document.activeElement), true);
  await section.getByText(/Parafango · Almeno/).waitFor();

  await closeOpenPanels(page);
  const deck = page.locator('[data-rack-part="deck"] polygon');
  const {width, height: deckHeight} = await deck.boundingBox();
  // The dimension label lies over the centre of the deck in this mobile view.
  await deck.click({position: {x: width / 4, y: deckHeight / 2}});
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await editor.waitFor();
  await height.fill('348');
  const lowDeck = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(lowDeck.document.rack.deck_height_mm, 348);
  await section.getByText(/Parafango · Sovrapposizione/).waitFor();
  await section.getByText(/Pneumatico · Luce indeterminata/).waitFor();
  await entry.press('Enter');
  await height.fill('354');
  const edited = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(edited.document.rack.deck_height_mm, 354);
  await section.getByText(/Parafango · Sovrapposizione/).waitFor();
  await section.getByText(/Pneumatico · Almeno/).waitFor();
  await entry.press('Enter');
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path: path.join(artifacts, 'bikecraft-ux-rack-mobile.png')});
  await page.keyboard.press('Escape');
  await editor.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((el) => el === document.activeElement), true);
  await entry.press('Enter');
  const removed = await editAndReadPreview(page, () => editor.getByRole('button', {name: 'Rimuovi portapacchi'}).press('Enter'));
  assert.equal(removed.document.rack, undefined);
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(restored.document.rack, edited.document.rack);
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.rack, restored.document.rack);
}

async function exercisePump(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#accessories-panel');
  const entry = page.locator('#pump-open');
  await entry.press('Enter');
  const editor = page.locator('#pump-dialog');
  const save = editor.getByRole('button', {name: 'Salva pompa'});
  const compression = editor.getByLabel('Compressione montata (mm)',{exact:true});
  await compression.fill('40');
  await save.press('Enter');
  await editor.getByText(/La compressione deve rientrare/).waitFor();
  assert.equal(await compression.evaluate((el) => el === document.activeElement), true);
  await compression.fill('10');
  const initial = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(initial.document.pump.compression_mm, 10);
  await editor.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((el) => el === document.activeElement), true);
  await section.getByText(/Intera corsa · Almeno/).waitFor();

  await closeOpenPanels(page);
  await page.locator('[data-pump-part="barrel"] polygon').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await editor.waitFor();
  await editor.locator('summary').press('Enter');
  await editor.getByLabel('Corsa disponibile (mm)',{exact:true}).fill('80');
  await compression.fill('80');
  await editor.getByLabel('Offset dalla superficie (mm)',{exact:true}).fill('25');
  await editor.getByLabel('Inclinazione rispetto al tubo (°)',{exact:true}).fill('-4');
  const edited = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(edited.document.pump.travel_mm, 80);
  await section.getByText(/Montata · Almeno/).waitFor();
  await section.getByText(/Intera corsa · Sovrapposizione/).waitFor();
  await entry.press('Enter');
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path: path.join(artifacts, 'bikecraft-ux-pump-mobile.png')});
  await page.keyboard.press('Escape');
  await editor.waitFor({state: 'hidden'});
  assert.equal(await entry.evaluate((el) => el === document.activeElement), true);
  await entry.press('Enter');
  const removed = await editAndReadPreview(page, () => editor.getByRole('button', {name: 'Rimuovi pompa'}).press('Enter'));
  assert.equal(removed.document.pump, undefined);
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(restored.document.pump, edited.document.pump);
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.pump, restored.document.pump);
}

async function exerciseFenders(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#accessories-panel');
  const front = section.getByRole('button', {name: 'Parafango anteriore', exact: true});
  await front.press('Enter');
  const editor = page.locator('#fender-dialog');
  const save = editor.getByRole('button', {name: 'Salva parafango'});
  const gap = editor.getByLabel('Luce sopra il battistrada (mm)',{exact:true});
  const arc = editor.getByLabel('Ampiezza arco (°)',{exact:true});
  assert.equal(await gap.evaluate((el) => el === document.activeElement), true);
  await editor.locator('summary').press('Enter');
  await editor.getByRole('checkbox', {name: 'Aggiungi due aste di studio'}).press('Space');
  await arc.fill('50');
  await save.press('Enter');
  await editor.getByText(/L’asta deve incontrare il parafango/).waitFor();
  const anchor = editor.getByLabel('Angolo di contatto (°)',{exact:true});
  assert.equal(await anchor.evaluate((el) => el === document.activeElement), true);
  await anchor.fill('65');
  const saved = await editAndReadPreview(page, () => save.press('Enter'));
  await editor.waitFor({state: 'hidden'});
  assert.equal(saved.document.fenders.front.stay.angle_deg, 65);
  assert.equal(await front.evaluate((el) => el === document.activeElement), true);
  await section.getByText(/Luce minima dalla gomma/).waitFor();

  const rear = section.getByRole('button', {name: 'Parafango posteriore', exact: true});
  await rear.press('Enter');
  await editor.locator('summary').press('Enter');
  await editor.getByRole('spinbutton',{name:/Raggio interno fisso/}).fill('320');
  assert.equal(await gap.isDisabled(), true);
  await editor.getByText(/Il raggio fisso sostituisce la luce/).waitFor();
  const both = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(both.document.fenders.rear.fixed_inner_radius_mm, 320);
  await section.getByText(/Parafango posteriore · Gomma e parafango si sovrappongono/).waitFor();
  await closeOpenPanels(page);
  const shape = page.locator('[data-fender-part="rear_shell"] polygon');
  await shape.scrollIntoViewIfNeeded();
  const target = await shape.evaluate((node) => {
    const a = node.points.getItem(12);
    const b = node.points.getItem(node.points.numberOfItems - 13);
    const point = new DOMPoint((a.x + b.x) / 2, (a.y + b.y) / 2).matrixTransform(node.getScreenCTM());
    return {x: point.x, y: point.y};
  });
  await page.mouse.click(target.x, target.y);
  await page.locator('#drawing-tube-card[data-component="fender:rear"] .tube-actions > button[data-open-part]').press('Enter');
  await editor.getByRole('heading', {name: 'Parafango posteriore'}).waitFor();
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path: path.join(artifacts, 'bikecraft-ux-fenders-mobile.png')});
  const removed = await editAndReadPreview(page, () => editor.getByRole('button', {name: 'Rimuovi parafango'}).press('Enter'));
  assert.equal(removed.document.fenders.rear, null);
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(restored.document.fenders, both.document.fenders);
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.fenders, both.document.fenders);
}

async function exerciseAccessoriesEnglish(page) {
  const changeLanguage = async value => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await changeLanguage('en');
  await openPanel(page,'panel-accessories','Enter');
  const section = page.locator('#accessories-panel');
  await section.getByRole('button',{name:'Add mount',exact:true}).press('Enter');
  const mount = page.getByRole('dialog',{name:'Add tube mount'});
  const position = mount.getByLabel('Distance to first boss (mm)',{exact:true});
  const saveMount = mount.getByRole('button',{name:'Save mount'});
  await position.fill('2000');
  await saveMount.press('Enter');
  await mount.getByRole('alert').filter({hasText:'The mount exceeds the usable tube length.'}).waitFor();
  assert.equal(await position.inputValue(),'2000');
  await position.fill('130');
  const mounted = await editAndReadPreview(page,()=>saveMount.press('Enter'));
  await mount.waitFor({state:'hidden'});
  assert.equal(mounted.document.accessories[0].id,'attacco-1');
  const mountRow = section.getByRole('button',{name:'attacco-1 · Down tube'});
  assert.equal(await mountRow.evaluate(el=>el===document.activeElement),true);
  await section.getByText('Holes align with the study cage.',{exact:true}).waitFor();

  await section.getByRole('button',{name:'Rear mudguard',exact:true}).press('Enter');
  const fender = page.getByRole('dialog',{name:'Rear mudguard'});
  await editAndReadPreview(page,()=>fender.getByRole('button',{name:'Save mudguard'}).press('Enter'));
  await fender.waitFor({state:'hidden'});
  await section.getByText(/Rear mudguard · Minimum tyre clearance/).waitFor();

  await section.getByRole('button',{name:'Configure pump'}).press('Enter');
  const pump = page.getByRole('dialog',{name:'Frame pump'});
  const compression = pump.getByLabel('Installed compression (mm)',{exact:true});
  const savePump = pump.getByRole('button',{name:'Save pump'});
  await compression.fill('40');
  await savePump.press('Enter');
  await pump.getByRole('alert').filter({hasText:'Compression must be within the stroke.'}).waitFor();
  assert.equal(await compression.evaluate(el=>el===document.activeElement),true);
  await compression.fill('10.5');
  const pumped = await editAndReadPreview(page,()=>savePump.press('Enter'));
  assert.equal(pumped.document.pump.compression_mm,10.5);
  await pump.waitFor({state:'hidden'});
  await section.getByText('Installed length 379.5 mm.',{exact:true}).waitFor();

  await section.getByRole('button',{name:'Configure rack'}).press('Enter');
  const rack = page.getByRole('dialog',{name:'Rear rack'});
  const details = rack.locator('summary').and(rack.getByText('Mounts, stays and tilt', {exact:true}));
  const saveRack = rack.getByRole('button',{name:'Save rack'});
  await details.press('Enter');
  const rods = rack.getByLabel('Stay diameter (mm)',{exact:true});
  await rods.fill('4');
  await details.press('Enter');
  await saveRack.press('Enter');
  assert.equal(await rods.isVisible(),true);
  await rods.fill('10');
  await assertNoHorizontalOverflow(page);
  const fitted = await editAndReadPreview(page,()=>saveRack.press('Enter'));
  await rack.waitFor({state:'hidden'});
  await section.getByText(/Mudguard · At least/).waitFor();

  await changeLanguage('it');
  await section.getByRole('button',{name:'attacco-1 · Tubo obliquo'}).waitFor();
  await section.getByText('Lunghezza montata 379,5 mm.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),fitted.document);
  const [json] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name:json.suggestedFilename(),mimeType:'application/json',buffer:await fs.readFile(await json.path()),
  }));
  assert.deepEqual(reopened.document,fitted.document);
}

async function exerciseBossAccess(page, label = 'mobile') {
  await openPanel(page,'panel-accessories','Enter');
  const attachments = page.locator('#accessories-panel');
  const study = page.locator('#boss-access');
  const disclosure = study.getByText('Accesso ai boss',{exact:true});
  const run = study.getByRole('button',{name:'Calcola accesso'});
  const status = study.getByRole('status');
  const result = study.locator('#boss-access-results');
  const toolSummary = study.getByText('Orientamento utensile',{exact:true});
  assert.equal(await study.getAttribute('open'),null);
  await disclosure.press('Enter');
  assert.equal(await run.isDisabled(),true);
  await study.getByText(/Aggiungi un attacco con boss/).waitFor();

  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const assembly = JSON.parse(await fs.readFile(fixture,'utf8'));
  assembly.accessories = [{id:'acqua',tube:'down_tube',equipment:'bottle'},
                          {id:'boss-nudo',tube:'seat_tube',count:1,equipment:'bosses'}];
  const load = document => editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'boss-access.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document)),
  }));
  const revealStudy = async () => {
    if (await page.locator('#panel-accessories').getAttribute('open') === null) await openPanel(page,'panel-accessories','Enter');
    if (await attachments.getAttribute('open') === null) await attachments.locator(':scope > summary').press('Enter');
    if (await study.getAttribute('open') === null) await disclosure.press('Enter');
  };
  const original = await load(assembly);
  await revealStudy();
  const radius = study.getByRole('spinbutton',{name:'Raggio utensile (mm)'});
  const select = study.getByRole('combobox',{name:'Attacco',exact:true});
  assert.equal(await select.inputValue(),'acqua');
  await radius.fill('0');
  await run.press('Enter');
  assert.equal(await radius.evaluate(el => el === document.activeElement && !el.validity.valid),true);
  assert.equal(await result.isHidden(),true);

  await radius.fill('5');
  await run.press('Enter');
  await status.filter({hasText:'Boss con direzione calcolata · 2'}).waitFor();
  assert.equal(await run.evaluate(el => el === document.activeElement),true);
  assert.equal(await result.locator(':scope > li').count(),2);
  await result.getByText(/Boss 1 · direzione di inserimento X/).waitFor();
  assert.ok(await result.getByText(/Borraccia .* · Sovrapposizione nel modello/).count() > 0);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);

  await study.getByLabel('Includi orizzontale, obliquo e sterzo').press('Space');
  await status.filter({hasText:/Ricalcola l’accesso/}).waitFor();
  assert.equal(await result.isHidden(),true);
  await page.evaluate(() => window.__holdCore = true);
  await run.press('Enter');
  await status.filter({hasText:/Calcolo dell’accesso/}).waitFor();
  await select.selectOption('boss-nudo');
  await status.filter({hasText:/Ricalcola l’accesso/}).waitFor();
  await page.evaluate(() => {window.__holdCore = false; window.__releaseCore();});
  assert.equal(await result.isHidden(),true);
  await run.press('Enter');
  await status.filter({hasText:'Boss con direzione calcolata · 1'}).waitFor();
  await result.getByText(/Tubo sterzo · /).waitFor();
  await assertNoHorizontalOverflow(page);
  await study.screenshot({path:path.join(artifacts,'bikecraft-ux-boss-access.png')});

  assembly.accessories = [{id:'boss-nudo',tube:'down_tube',count:1,equipment:'bosses'}];
  assembly.frame.geometry.seat_bend_offset = 10;
  await load(assembly);
  await revealStudy();
  await status.filter({hasText:/Ricalcola l’accesso/}).waitFor();
  assert.equal(await result.isHidden(),true);
  await study.getByLabel('Includi orizzontale, obliquo e sterzo').press('Space');
  await run.press('Enter');
  await result.getByText('Nessun ostacolo valutato.',{exact:true}).waitFor();
  await study.getByLabel('Includi il piantone').press('Space');
  await run.press('Enter');
  await result.getByText('Piantone · Non valutato',{exact:true}).waitFor();

  const rackOption = study.getByRole('checkbox',{name:'Includi il portapacchi come ostacolo'});
  assert.equal(await rackOption.isChecked(),false);
  await study.getByText(/I fissaggi del portapacchi restano da verificare/).waitFor();
  await rackOption.press('Space');
  await status.filter({hasText:/Ricalcola l’accesso/}).waitFor();
  assert.equal(await result.isHidden(),true);
  await page.keyboard.press('Tab');
  assert.equal(await toolSummary.evaluate(el => el === document.activeElement),true);
  await page.keyboard.press('Tab');
  assert.equal(await run.evaluate(el => el === document.activeElement),true);
  await page.keyboard.press('Enter');
  await result.getByText('Portapacchi assente. Ostacoli del portapacchi non valutati.',{exact:true}).waitFor();

  const road = JSON.parse(await fs.readFile(path.join(path.dirname(fixture),'road.json'),'utf8'));
  const equipped = {
    ...assembly, frame:road,
    accessories:[
      {id:'acqua',tube:'down_tube',equipment:'bottle'},
      {id:'boss-nudo',tube:'seat_tube',distance_mm:460,clock_deg:0,count:1,equipment:'bosses'},
    ],
    rack:{deck_offset_mm:150,deck_height_mm:370,deck_thickness_mm:16},
  };
  const rackProject = await load(equipped);
  await revealStudy();
  assert.equal(await rackOption.isChecked(),true);
  assert.equal(await select.inputValue(),'boss-nudo');
  await disclosure.press('Space');
  assert.equal(await rackOption.isHidden(),true);
  await disclosure.press('Space');
  assert.equal(await rackOption.isChecked(),true);
  await select.selectOption('acqua');
  assert.equal(await rackOption.isChecked(),true);
  await select.selectOption('boss-nudo');
  assert.equal(await rackOption.isChecked(),true);
  await run.press('Enter');
  await result.getByText(/Piattaforma del portapacchi · Sovrapposizione nel modello/).waitFor();
  assert.equal(await result.getByText(/Asta .* del portapacchi · Separato nel modello/).count(),4);
  assert.equal(await run.evaluate(el => el === document.activeElement),true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),rackProject.document);
  await assertNoHorizontalOverflow(page);
  await study.screenshot({path:path.join(artifacts,`bikecraft-ux-boss-access-rack-${label}.png`)});

  await rackOption.press('Space');
  await status.filter({hasText:/Ricalcola l’accesso/}).waitFor();
  assert.equal(await result.isHidden(),true);
  await run.press('Enter');
  await status.filter({hasText:'Boss con direzione calcolata · 1'}).waitFor();
  assert.equal(await result.getByText(/del portapacchi/).count(),0);


  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const saved = await download;
  const bytes = await fs.readFile(await saved.path());
  assert.deepEqual(JSON.parse(bytes),rackProject.document);
  const reopened = await load(JSON.parse(bytes));
  assert.deepEqual(reopened.document,rackProject.document);

  const rodBike = await load({
    ...equipped,
    accessories: equipped.accessories.map(mount =>
      mount.id === 'boss-nudo' ? {...mount, distance_mm:450} : mount),
    rack:{deck_offset_mm:200,deck_height_mm:380,deck_length_mm:350,upper_fraction:.08,rod_diameter_mm:18},
  });
  await revealStudy();
  await rackOption.press('Space');
  await radius.fill('2');
  await study.getByRole('spinbutton',{name:'Lunghezza di approccio (mm)'}).fill('80');
  const rod = result.getByText(/Asta superiore sinistra del portapacchi/);
  await run.press('Enter');
  await rod.filter({hasText:'Sovrapposizione nel modello'}).waitFor();
  const bolt = await result.getByText(/direzione di inserimento/).textContent();
  assert.equal(await study.locator('#boss-access-tool').getAttribute('open'),null);
  await toolSummary.press('Space');
  const enable = study.getByRole('checkbox',{name:'Usa un verso utensile dichiarato'});
  assert.equal(await enable.isChecked(),false);
  await page.keyboard.press('Tab');
  assert.equal(await enable.evaluate(el=>el===document.activeElement),true);
  await page.keyboard.press('Space');
  const boss = study.getByRole('combobox',{name:'Boss da orientare'});
  const x = study.getByRole('spinbutton',{name:'X',exact:true});
  const y = study.getByRole('spinbutton',{name:'Y',exact:true});
  const z = study.getByRole('spinbutton',{name:'Z',exact:true});
  await select.selectOption('acqua');
  await boss.selectOption('2');
  await select.selectOption('boss-nudo');
  assert.equal(await boss.inputValue(),'1');
  await select.selectOption('acqua');
  assert.equal(await boss.inputValue(),'2');
  await select.selectOption('boss-nudo');
  await x.fill('0');
  await y.fill('2');
  await z.fill('0');
  await toolSummary.press('Space');
  await run.press('Enter');
  const error = study.getByRole('alert');
  await error.filter({hasText:'Inserisci un vettore di norma uno.'}).waitFor();
  assert.equal(await x.evaluate(el=>el===document.activeElement),true);
  assert.equal(await result.isHidden(),true);
  await y.fill('-1');
  await run.press('Enter');
  await error.filter({hasText:'Orienta il vettore verso l’esterno'}).waitFor();
  assert.equal(await x.evaluate(el=>el===document.activeElement),true);
  await x.fill('0.8660254037844386');
  await y.fill('0.5');
  await run.press('Enter');
  await rod.filter({hasText:'Separato nel modello'}).waitFor();
  await result.getByText(/Verso utensile X .*60° dall’asse del boss/).waitFor();
  assert.equal(await result.getByText(/direzione di inserimento/).textContent(),bolt);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),rodBike.document);
  await assertNoHorizontalOverflow(page);
  await study.screenshot({path:path.join(artifacts,`bikecraft-ux-boss-tool-direction-${label}.png`)});

  await enable.press('Space');
  await run.press('Enter');
  await rod.filter({hasText:'Sovrapposizione nel modello'}).waitFor();
  assert.equal(await result.getByText(/Verso utensile/).count(),0);
  await enable.press('Space');
  assert.equal(await x.inputValue(),'0.8660254037844386');
  assert.equal(await y.inputValue(),'0.5');

}

async function exerciseAccessories(page) {
  await openPanel(page, 'panel-accessories', 'Enter');
  const section = page.locator('#accessories-panel');
  const add = section.getByRole('button', {name: 'Aggiungi attacco'});
  await add.press('Enter');
  const editor = page.locator('#accessory-dialog');
  const position = editor.getByLabel('Distanza al primo boss (mm)',{exact:true});
  const save = editor.getByRole('button', {name: 'Salva attacco'});
  await position.fill('2000');
  await save.press('Enter');
  await editor.getByText(/supera la lunghezza utile/).waitFor();
  assert.equal(await position.inputValue(), '2000');
  await position.fill('130');
  const added = await editAndReadPreview(page, () => save.press('Enter'));
  await editor.waitFor({state: 'hidden'});
  assert.equal(added.document.accessories[0].id, 'attacco-1');
  const row = section.getByRole('button', {name: /attacco-1/});
  assert.equal(await row.evaluate((el) => el === document.activeElement), true);
  await section.getByText('Fori allineati alla gabbia di studio.').waitFor();
  await closeOpenPanels(page);
  await page.locator('[data-accessory-part="attacco-1_bottle"] polygon').click();
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await editor.getByRole('heading', {name: /Modifica attacco/}).waitFor();
  await editor.locator('summary').press('Enter');
  await editor.getByLabel('Diametro borraccia (mm)',{exact:true}).fill('82');
  const revised = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(revised.document.accessories[0].bottle_diameter_mm, 82);

  await row.press('Enter');
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path: path.join(artifacts, 'bikecraft-ux-accessories-mobile.png')});
  await page.keyboard.press('Escape');
  await editor.waitFor({state: 'hidden'});
  assert.equal(await row.evaluate((el) => el === document.activeElement), true);
  await row.press('Enter');
  const removed = await editAndReadPreview(page, () => editor.getByRole('button', {name: 'Rimuovi attacco'}).press('Enter'));
  assert.equal(removed.document.accessories, undefined);
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(restored.document.accessories[0].bottle_diameter_mm, 82);

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.accessories, restored.document.accessories);
}

async function exerciseRiderGif(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  await openPanel(page,'panel-drivetrain','Enter');
  const bike = await editAndReadPreview(page, () => mountDrivetrain(page));
  await openPanel(page,'panel-rider','Enter');
  const dialog = page.getByRole('dialog',{name:'Postura e pedalata'});
  await dialog.getByRole('status').filter({hasText:'Destra a 0°'}).waitFor();
  await dialog.getByRole('slider',{name:'Fase pedivella destra'}).press('ArrowRight');
  await dialog.getByRole('status').filter({hasText:'Destra a 3,6°'}).waitFor();
  await dialog.getByRole('slider',{name:'Inclinazione busto'}).press('ArrowRight');
  await dialog.getByText('GIF della pedalata',{exact:true}).press('Enter');
  const gif = dialog.locator('#rider-gif-form');
  const submit = gif.getByRole('button',{name:'Scarica GIF'});
  await page.waitForFunction(() => !document.querySelector('#rider-gif-controls').disabled);
  await gif.getByLabel('Fotogrammi').fill('49');
  await submit.press('Enter');
  assert.equal(await gif.evaluate(form => form.checkValidity()),false);
  assert.equal(await page.evaluate(() => window.__riderAnimationPayload),undefined);
  await gif.getByLabel('Fotogrammi').fill('7');
  await gif.getByLabel('Larghezza (px)').fill('240');
  await gif.getByLabel('Intervallo (ms)').fill('110');
  await gif.getByRole('checkbox',{name:'Ripeti il giro'}).press('Space');
  await assertNoHorizontalOverflow(page);
  await gif.screenshot({path:path.join(artifacts,'bikecraft-ux-rider-gif-mobile.png')});
  const [download] = await Promise.all([page.waitForEvent('download'),submit.press('Enter')]);
  assert.equal(download.suggestedFilename(),'pedalata-bikecraft.gif');
  const bytes = await fs.readFile(await download.path());
  assert.equal(bytes.toString('ascii',0,6),'GIF89a');
  assert.equal(bytes.readUInt16LE(6),240);
  assert.equal(bytes.includes(Buffer.from('NETSCAPE2.0')),false);
  const payload = await page.evaluate(() => window.__riderAnimationPayload);
  assert.equal(payload.frame_count,7);
  assert.equal(payload.phase_deg,3.6);
  assert.equal(payload.configuration.torso_deg,41);
  await dialog.getByRole('status').filter({hasText:'GIF della pedalata pronto'}).waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'rider-gif-download');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),bike.document);
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await page.waitForFunction(() => document.activeElement === document.querySelector('#panel-rider > summary'));
}

async function exerciseRiderPlayback(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  await openPanel(page,'panel-drivetrain','Enter');
  const bike = await editAndReadPreview(page, () => mountDrivetrain(page));
  const entry = page.locator('#panel-rider > summary');
  const dialog = page.getByRole('dialog',{name:'Postura e pedalata'});
  const play = dialog.getByRole('button',{name:'Riproduci un giro'});
  const pause = dialog.getByRole('button',{name:'Pausa',exact:true});
  const slider = dialog.getByRole('slider',{name:'Fase pedivella destra'});
  const plot = dialog.locator('#rider-plot');
  const exportCycle = dialog.getByRole('button',{name:'Scarica giro JSON'});
  await entry.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Destra a 0°'}).waitFor();
  const calls = await page.evaluate(() => window.__riderCalls);
  await play.press('Enter');
  await pause.waitFor();
  await page.waitForFunction(() => Number(document.querySelector('#rider-phase').value) !== 0);
  const camera = await plot.getAttribute('viewBox');
  const movingPhase = await slider.inputValue();
  await page.waitForFunction(before => document.querySelector('#rider-phase').value !== before, movingPhase);
  assert.equal(await plot.getAttribute('viewBox'),camera);
  assert.equal(await page.evaluate(() => window.__riderCalls),calls+1);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-rider-playback-mobile.png')});
  await pause.press('Enter');
  await play.waitFor();
  const frozen = await slider.inputValue();
  await page.evaluate(() => new Promise(resolve => setTimeout(resolve,180)));
  assert.equal(await slider.inputValue(),frozen);
  assert.equal(await plot.getAttribute('viewBox'),camera);

  const [cycle] = await Promise.all([page.waitForEvent('download'),exportCycle.press('Enter')]);
  const data = JSON.parse(await fs.readFile(await cycle.path(),'utf8'));
  assert.equal(cycle.suggestedFilename(),'giro-pedalata.json');
  assert.equal(data.cycle.frames.length,72);
  assert.equal(data.cycle.frames[0].phase_deg,0);
  assert.equal(data.cycle.frames[1].phase_deg,355);
  assert.equal(await page.evaluate(() => window.__riderCalls),calls+1);

  await play.press('Enter');
  await pause.waitFor();
  await play.waitFor({timeout:6500});
  assert.equal(await slider.inputValue(),'0');
  assert.equal(await page.evaluate(() => window.__riderCalls),calls+1);

  await play.press('Enter');
  await pause.waitFor();
  await slider.press('ArrowRight');
  await play.waitFor();
  await dialog.getByRole('status').filter({hasText:'Posa di studio. Destra a'}).waitFor();
  assert.equal(await page.evaluate(() => window.__riderCalls),calls+2);
  await play.press('Enter');
  await pause.waitFor();
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await page.waitForFunction(() => document.activeElement === document.querySelector('#panel-rider > summary'));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),bike.document);
}

async function exerciseRiderView(page, label = "mobile") {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  const entry = page.getByRole('group',{name:'Viste del progetto'}).getByRole('button',{name:'Ciclista'});
  const panel = page.locator('#panel-rider');
  const shoes = page.locator('#rider-shoes');
  const dialog = page.getByRole('dialog',{name:'Postura e pedalata'});
  // The view tab opens the Ciclista panel with a real key press, and Escape hands focus back to the tab.
  await entry.press('Enter');
  assert.notEqual(await panel.getAttribute('open'), null);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('#panel-rider > summary')), true);
  await shoes.getByText('Aggiungi una trasmissione per impostare scarpe e tacchette.').waitFor();
  assert.equal(await page.locator('#shoe-left-mounting').isVisible(), false);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-rider-view');
  assert.equal(await panel.getAttribute('open'), null);

  await openPanel(page,'panel-drivetrain','Enter');
  const original = await editAndReadPreview(page, () => mountDrivetrain(page));
  assert.equal(await page.locator('#drivetrain-pedals #shoe-left').count(), 0, 'Shoes no longer live under the drivetrain');
  await entry.press('Enter');
  await dialog.getByRole('group',{name:'Manichino sulla bici in vista laterale'}).waitFor();
  const left = shoes.getByText('Piede sinistro',{exact:true});
  const right = shoes.getByText('Piede destro',{exact:true});
  await left.press('Enter');
  const leftLength = page.locator('#shoe-left-length_mm');
  const clipless = await editAndReadPreview(page, () => page.locator('#shoe-left-mounting').selectOption('clipless'));
  assert.equal(clipless.drivetrain.pedal_fit.feet.left.axle_to_toe_mm, 95);
  await editAndReadPreview(page, () => leftLength.fill('298'));
  await page.locator('#shoe-left-fore_aft_mm').fill('299');
  await page.locator('#shoe-left-fore_aft_mm[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await page.locator('#shoe-left-fore_aft_mm').inputValue(), '95');
  await shoes.locator('#shoe-left-advanced').locator('..').locator('summary').press('Enter');
  await editAndReadPreview(page, () => page.locator('#shoe-left-cleat_stack_mm').fill('7'));
  await right.press('Enter');
  await editAndReadPreview(page, () => page.locator('#shoe-right-mounting').selectOption('platform'));
  const applied = await editAndReadPreview(page, () => page.locator('#shoe-right-length_mm').fill('283'));
  assert.equal(await leftLength.inputValue(),'298');
  await assertNoHorizontalOverflow(page);
  assert.equal(await panel.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await panel.evaluate(node => { node.scrollTop = 0; });
  await panel.screenshot({path:path.join(artifacts,`bikecraft-ux-rider-view-${label}.png`)});
  const {pedal_fit, ...drive} = applied.document.drivetrain;
  assert.deepEqual(drive,original.document.drivetrain);
  assert.deepEqual(applied.document.geometry,original.document.geometry);
  assert.equal(applied.document.rider,undefined);
  assert.equal(pedal_fit.left.cleat_stack_mm,7);
  assert.equal(pedal_fit.right.length_mm,283);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-rider-view');
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.notEqual(undone.document.drivetrain.pedal_fit.right.length_mm, 283);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:await fs.readFile(await file.path()),
  }));
  await entry.press('Enter');
  await left.press('Enter');
  assert.equal(await leftLength.inputValue(),'298');
  await right.press('Enter');
  assert.equal(await page.locator('#shoe-right-length_mm').inputValue(),'283');
  await page.keyboard.press('Escape');
}

async function exerciseRider(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  const entry = page.locator('#panel-rider > summary');
  const dialog = page.getByRole('dialog',{name:'Postura e pedalata'});
  const close = dialog.getByRole('button',{name:'Chiudi'});
  const save = dialog.getByRole('button',{name:'Salva nel progetto'});
  await entry.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Aggiungi nel progetto: trasmissione'}).waitFor();
  assert.equal(await save.isDisabled(),true);
  await close.press('Enter');
  await page.waitForFunction(() => document.activeElement === document.querySelector('#panel-rider > summary'));
  await openPanel(page,'panel-drivetrain','Enter');
  const bike = await editAndReadPreview(page, () => mountDrivetrain(page));
  await page.locator('#open-rider-view').press('Enter');
  const phase = dialog.getByRole('slider',{name:'Fase pedivella destra'});
  const torso = dialog.getByRole('slider',{name:'Inclinazione busto'});
  await page.waitForFunction(() => document.activeElement?.id === 'rider-phase');
  await dialog.getByRole('status').filter({hasText:'Destra a 0°'}).waitFor();
  const graphic = dialog.getByRole('group',{name:'Manichino sulla bici in vista laterale'});
  assert.equal(await graphic.locator('polyline.rider-left').count(),2);
  assert.equal(await graphic.locator('polyline.rider-right').count(),2);
  await graphic.getByRole('button',{name:'Postura e pedalata',exact:true}).press('Enter');
  assert.equal(await torso.evaluate(el=>el===document.activeElement),true);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-rider-mobile.png')});
  await phase.press('ArrowRight');
  await dialog.getByRole('status').filter({hasText:'Destra a 3,6°'}).waitFor();
  await torso.press('ArrowRight');
  await dialog.getByRole('status').filter({hasText:'Destra a 3,6°'}).waitFor();
  assert.equal(await torso.inputValue(),'41');

  await dialog.getByText('Piedi e variazione durante il giro',{exact:true}).press('Enter');
  await dialog.getByRole('checkbox',{name:'Varia l’inclinazione del piede'}).press('Space');
  const second = dialog.getByLabel('Fase B (°)',{exact:true});
  await second.fill('90');
  await dialog.getByRole('alert').filter({hasText:'due fasi distinte'}).waitFor();
  assert.equal(await save.isDisabled(),true);
  await second.fill('250');
  await dialog.getByRole('status').filter({hasText:'Destra a 3,6°'}).waitFor();
  const [study] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica studio'}).press('Enter')]);
  const report = JSON.parse(await fs.readFile(await study.path(),'utf8'));
  assert.equal(report.cycle.samples_per_leg,72);
  assert.equal(report.configuration.foot_motion.phase_b_deg,250);

  const applied = await editAndReadPreview(page, () => save.press('Enter'));
  await dialog.getByRole('status').filter({hasText:'Impostazioni salvate'}).waitFor();
  assert.equal(applied.document.rider.torso_deg,41);
  assert.deepEqual(applied.document.drivetrain,bike.document.drivetrain);
  await close.press('Enter');
  await page.waitForFunction(() => document.activeElement?.id === 'open-rider-view');
  assert.deepEqual((await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'))).document,bike.document);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:await fs.readFile(await file.path()),
  }));
  assert.deepEqual(reopened.document.rider,applied.document.rider);
  await entry.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Impostazioni presenti nel progetto'}).waitFor();
  const removed = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Rimuovi impostazioni'}).press('Enter'));
  assert.equal(removed.document.rider,undefined);
  await close.press('Enter');
}

async function exerciseFitEnglish(page) {
  const original = await editAndReadPreview(page,() => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../examples/gravel-seating.json')));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page,'panel-rider','Enter');
  const entry = page.getByRole('button',{name:'Fit assistant'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Fit assistant'});
  const compare = dialog.getByRole('button',{name:'Compare dimension'});
  await dialog.getByText('Reference bike measurements',{exact:true}).waitFor();
  await compare.press('Enter');
  await dialog.getByText(/Missing measurements: Direct BB–saddle height/).waitFor();
  await dialog.getByLabel('Direct BB–saddle height (mm)',{exact:true}).fill('750.25');
  await compare.press('Enter');
  await dialog.getByText(/Target 750\.25 mm/).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);

  // The rider survey is the only anthropometry editor and it lives in Ciclista, not in Fit.
  await dialog.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.equal(await entry.evaluate(button => document.activeElement === button),true);
  assert.equal(await page.getByRole('button',{name:'Avatar: joint survey'}).count(),1);
  const surveyEntry = page.getByRole('button',{name:'Avatar: joint survey'});
  await surveyEntry.press('Enter');
  const survey = page.getByRole('dialog',{name:'Rider survey'});
  const surveyCompare = survey.getByRole('button',{name:'Compare dimension'});
  await survey.getByText('Custom scheme and formulas',{exact:true}).press('Enter');
  await survey.getByText('Direct rider measurements',{exact:true}).waitFor();
  await survey.getByLabel('Hip–knee (mm)',{exact:true}).waitFor();
  const scheme = {version:1,name:'Misure officina',inputs:[{id:'inseam',label:'Cavallo'}],
    targets:{rider_anatomy:{thigh_mm:{offset_mm:35.5,terms:{inseam:0.5}}}}};
  await survey.getByLabel('Open JSON scheme').setInputFiles({
    name:'fit.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(scheme)),
  });
  await survey.getByText('Misure officina',{exact:true}).waitFor();
  await survey.getByLabel('Cavallo (mm)',{exact:true}).fill('840');
  await surveyCompare.press('Enter');
  await survey.getByText(/Target 455\.5 mm/).waitFor();
  await survey.getByText('Sources of mannequin dimensions',{exact:true}).press('Enter');
  await survey.getByText(/Hip–knee = 35\.5 mm \+ 0\.5 × Cavallo \(840 mm, entered\)/).waitFor();
  const [file] = await Promise.all([page.waitForEvent('download'),
    survey.getByRole('button',{name:'Download scheme'}).press('Enter')]);
  assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')),scheme);
  await assertNoHorizontalOverflow(page);
  const updated = await editAndReadPreview(page,() => survey.getByRole('button',{name:'Save mannequin dimensions'}).press('Enter'));
  assert.equal(updated.document.rider.thigh_mm,455.5);
  await survey.getByRole('status').filter({hasText:'Measurements saved to the mannequin'}).waitFor();
  await survey.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.equal(await surveyEntry.evaluate(button => document.activeElement === button),true);

  await openPanel(page,'panel-drivetrain','Enter');
  const mounted = await editAndReadPreview(page,() => mountDrivetrain(page));
  await openPanel(page,'panel-rider','Enter');
  const rider = page.getByRole('dialog',{name:'Rider posture and pedal stroke'});
  await rider.getByRole('group',{name:'Side view of the mannequin on the bike'}).waitFor();
  await rider.getByText('Avatar · joint centres (not fit measurements)',{exact:true}).press('Enter');
  assert.equal(await rider.getByLabel('Hip–knee (mm)',{exact:true}).inputValue(),'455.5');
  await rider.getByRole('button',{name:'Play one revolution'}).press('Enter');
  await rider.getByRole('button',{name:'Pause',exact:true}).press('Enter');
  await rider.getByText('Pedal stroke GIF',{exact:true}).press('Enter');
  await rider.getByLabel('Frames',{exact:true}).fill('2');
  await rider.getByLabel('Width (px)',{exact:true}).fill('160');
  const [gif] = await Promise.all([page.waitForEvent('download'),
    rider.getByRole('button',{name:'Download GIF',exact:true}).press('Enter')]);
  assert.equal((await fs.readFile(await gif.path())).toString('ascii',0,6),'GIF89a');
  await rider.getByText('Pedal stroke GIF ready.',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await rider.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),mounted.document);
}

async function exerciseFitAnatomy(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname, '../examples/gravel-seating.json')));
  await openPanel(page,'panel-drivetrain','Enter');
  const bike = await editAndReadPreview(page, () => mountDrivetrain(page));
  await openPanel(page,'panel-rider','Enter');
  // The survey belongs to Ciclista: same panel, one saved state.
  await page.getByRole('button',{name:'Avatar: rilievo articolare'}).press('Enter');
  const dialog = page.getByRole('dialog',{name:'Rilievo del ciclista'});
  await dialog.locator('#fit-controls:enabled').waitFor();
  assert.equal(await page.evaluate(() => document.activeElement?.closest('#fit-measurements') !== null), true);
  const scheme = dialog.locator('#fit-scheme-details');
  const advanced = scheme.locator(':scope > summary');
  assert.equal(await scheme.getAttribute('open'),null);
  await dialog.getByText('Rilievo diretto del ciclista',{exact:true}).waitFor();
  assert.equal(await dialog.locator('#fit-measurements input').count(),5);
  await dialog.getByLabel('Anca–ginocchio (mm)',{exact:true}).fill('455');
  const compare = dialog.getByRole('button',{name:'Confronta quota'});
  const apply = dialog.getByRole('button',{name:'Salva misure del manichino'});
  await compare.press('Enter');
  await dialog.getByText(/Misure mancanti:/).waitFor();
  await dialog.getByText(/Obiettivo 455 mm/).waitFor();
  assert.equal(await apply.isDisabled(),true);

  const schema = {
    version:1, name:'Schema di prova del ciclista',
    inputs:[{id:'inseam',label:'Cavallo'},
      {id:'shank',label:'Gamba inferiore',estimate:{from:'inseam',factor:0.5}}],
    targets:{rider_anatomy:{
      thigh_mm:{offset_mm:35,terms:{inseam:0.5}},
      shank_mm:{terms:{shank:1}},
    }},
  };
  await dialog.getByLabel('Apri schema JSON').setInputFiles({
    name:'fit-rider.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(schema)),
  });
  await dialog.getByLabel('Cavallo (mm)',{exact:true}).fill('840');
  await advanced.press('Enter');
  await compare.press('Enter');
  await dialog.getByText(/Stima: Gamba inferiore · 420 mm/).waitFor();
  await dialog.getByText('Origine delle quote del manichino',{exact:true}).press('Enter');
  await dialog.getByText(/35 mm \+ 0,5 × Cavallo \(840 mm, inserita\)/).waitFor();
  await dialog.getByText(/Gamba inferiore \(420 mm, stimata\)/).waitFor();
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-fit-anatomy-mobile.png')});

  const updated = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.getByRole('status').filter({hasText:'Misure salvate nel manichino'}).waitFor();
  assert.equal(updated.document.rider.thigh_mm,455);
  assert.equal(updated.document.rider.shank_mm,420);
  assert.deepEqual(updated.document.drivetrain,bike.document.drivetrain);
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await page.waitForFunction(() => document.activeElement?.id === 'fit-rider-direct');
  const rider = page.getByRole('dialog',{name:'Postura e pedalata'});
  // The posture study re-reads the saved rider; there is no second copy to reconcile.
  await rider.getByRole('status').filter({hasText:'Impostazioni presenti nel progetto'}).waitFor();
  await rider.getByText('Avatar · centri articolari (non misure del fit)',{exact:true}).press('Enter');
  assert.equal(await rider.getByLabel('Anca–ginocchio (mm)',{exact:true}).inputValue(),'455');
  assert.equal(await rider.getByLabel('Ginocchio–caviglia (mm)',{exact:true}).inputValue(),'420');
  await rider.getByRole('button',{name:'Chiudi'}).press('Enter');
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(undone.document,bike.document);
}

async function exerciseFit(page) {
  const original = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../examples/gravel-seating.json')));
  await openPanel(page, 'panel-rider', 'Enter');
  const entry = page.getByRole('button', {name:'Fit assistito'});
  const dialog = page.getByRole('dialog', {name:'Fit assistito'});
  const target = dialog.getByLabel('Quota da confrontare');
  const calculate = dialog.getByRole('button', {name:'Confronta quota'});
  const apply = dialog.getByRole('button', {name:'Applica quota'});
  await entry.press('Enter');
  await page.waitForFunction(() => document.activeElement?.id === 'fit-target');
  assert.equal(await dialog.locator('input[type=number]').count(), 1);
  await calculate.press('Enter');
  await dialog.getByText(/Misure mancanti: Altezza/).waitFor();
  assert.equal(await apply.isDisabled(), true);
  await dialog.getByLabel('Altezza diretta BB–sella (mm)').fill('750');
  await calculate.press('Enter');
  await dialog.getByText(/Obiettivo 750 mm/).waitFor();
  assert.equal(await apply.isEnabled(), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.getByRole('button',{name:'Avatar: rilievo articolare'}).count(),0, 'Fit does not edit the rider anatomy');
  assert.equal(await dialog.locator('#fit-target option[value="rider_anatomy"]').count(),0);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-fit-mobile.png')});

  await target.selectOption('crank_length');
  assert.equal(await apply.isDisabled(), true);
  await dialog.getByLabel('Lunghezza pedivella (mm)').waitFor();
  await target.selectOption('saddle_height');
  assert.equal(await dialog.getByLabel('Altezza diretta BB–sella (mm)').inputValue(), '750');
  const advanced = dialog.getByText('Schema e formule personalizzate', {exact:true});
  await advanced.press('Enter');
  const download = dialog.getByRole('button', {name:'Scarica schema'});
  const [file] = await Promise.all([page.waitForEvent('download'), download.press('Enter')]);
  const profile = JSON.parse(await fs.readFile(await file.path(), 'utf8'));
  const upload = data => dialog.getByLabel('Apri schema JSON').setInputFiles({
    name:'fit.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(data)),
  });
  await upload({...profile, version:9});
  await dialog.getByRole('alert').filter({hasText:'schema v1'}).waitFor();
  assert.equal(await dialog.getByLabel('Altezza diretta BB–sella (mm)').inputValue(), '750');

  await upload({
    version:1, name:'Prova personalizzata',
    inputs:[
      {id:'primary',label:'Misura primaria'},
      {id:'estimated',label:'Secondaria',estimate:{from:'primary',factor:0.5}},
    ],
    targets:{saddle_height:{distance:{offset_mm:50,terms:{estimated:1.75}}}},
  });
  await dialog.getByText('Prova personalizzata',{exact:true}).waitFor();
  await dialog.getByLabel('Misura primaria (mm)').fill('800');
  await calculate.press('Enter');
  await dialog.getByText(/Stima: Secondaria · 400 mm/).waitFor();
  const updated = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.getByRole('status').filter({hasText:'Quota applicata'}).waitFor();
  assert.deepEqual(updated.document.seating.position_control, {mode:'height',height_mm:750});
  await dialog.evaluate(node => {
    window.__fitClosed = false;
    node.addEventListener('close', () => { window.__fitClosed = true; }, {once:true});
  });
  await dialog.getByRole('button', {name:'Chiudi'}).press('Enter');
  await page.waitForFunction(() => window.__fitClosed && document.activeElement?.id === 'open-fit');

  const undo = page.locator('#undo-edit:enabled');
  await undo.waitFor();
  const undone = await editAndReadPreview(page, () => undo.press('Enter'));
  assert.deepEqual(undone.document, original.document);
  const redone = await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(redone.document.seating.position_control, updated.document.seating.position_control);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name:saved.suggestedFilename(), mimeType:'application/json', buffer:await fs.readFile(await saved.path()),
  }));
  assert.deepEqual(reopened.document.seating.position_control, updated.document.seating.position_control);
}

async function exerciseMiterCnc(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json')));
  await openPanel(page,'panel-tubes','Enter');
  const entry = page.locator('#open-miter-cnc');
  const dialog = page.getByRole('dialog',{name:'Simulazione CNC della sgolatura'});
  await entry.press('Enter');
  const calculate = dialog.getByRole('button',{name:'Calcola percorso'});
  const output = dialog.getByRole('button',{name:'Scarica G-code di simulazione'});
  assert.equal(await calculate.isDisabled(),true);
  const profile = JSON.parse(await fs.readFile(
    path.resolve(__dirname,'../src/bikecraft/studio_assets/miter-cnc-example.json'),'utf8'));
  const upload = data => dialog.locator('#cnc-profile').setInputFiles({
    name:'macchina.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  await upload({...profile,a_range_deg:[-10,100]});
  await calculate.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'corsa dichiarata'}).waitFor();
  assert.equal(await output.isDisabled(),true);
  await upload(profile);
  await calculate.press('Enter');
  await dialog.getByRole('status').filter({hasText:'pronto per il backplot'}).waitFor();
  assert.equal(await dialog.locator('#cnc-plot polyline').count(),2);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-cnc-mobile.png')});
  const [file] = await Promise.all([page.waitForEvent('download'),output.press('Enter')]);
  assert.equal(file.suggestedFilename(),'bikecraft-top_head-sim.ngc');
  assert.match(await fs.readFile(await file.path(),'utf8'),/SIMULATION ONLY.*\n[\s\S]*G93\nG1 X/);
  await dialog.getByLabel('Giunzione').selectOption('top_seat');
  assert.equal(await output.isDisabled(),true);
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await page.waitForFunction(()=>document.activeElement?.id==='open-miter-cnc');
}

async function exercisePairedCnc(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/dropout_miters.json')));
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter-cnc').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Simulazione CNC della sgolatura'});
  const joint = dialog.getByLabel('Giunzione');
  const pair = dialog.locator('#cnc-pair');
  const calculate = dialog.getByRole('button',{name:'Calcola percorso'});
  const gcode = dialog.getByRole('button',{name:'Scarica G-code di simulazione'});
  const status = dialog.getByRole('status').filter({hasText:'pronto per il backplot'});
  await joint.selectOption('chain_left_bb');
  assert.equal(await pair.evaluate(node => node.open),false);
  await pair.locator('summary').press('Enter');
  await pair.getByLabel('Seconda estremità').selectOption('chain_left_dropout');
  const profile = JSON.parse(await fs.readFile(
    path.resolve(__dirname,'../src/bikecraft/studio_assets/miter-cnc-example.json'),'utf8'));
  const upload = data => dialog.locator('#cnc-profile').setInputFiles({
    name:'macchina.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  await upload(profile);
  await calculate.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'corsa dichiarata'}).waitFor();
  assert.equal(await gcode.isDisabled(),true);
  await upload({...profile,x_range_mm:[-30,500]});
  await calculate.press('Enter');
  await status.waitFor();
  await dialog.getByText(/Zero X\/A comune/).waitFor();
  const view = dialog.getByLabel('Estremità visualizzata');
  for (const [index,name] of ['chain_left_bb','chain_left_dropout'].entries()) {
    await view.selectOption(String(index));
    const [file] = await Promise.all([page.waitForEvent('download'),gcode.press('Enter')]);
    assert.equal(file.suggestedFilename(),`bikecraft-${name}-sim.ngc`);
  }
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-cnc-pair-mobile.png')});
  await joint.selectOption('seat_left_dropout');
  assert.equal(await pair.isVisible(),false);
  assert.equal(await gcode.isDisabled(),true);
  await calculate.press('Enter');
  await status.waitFor();
  await dialog.getByText(/Allinea a X il tratto diritto lato forcellino/).waitFor();
  assert.equal(await view.isVisible(),false);
}

async function exerciseCncDrill(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/cnc_boss_drill.json')));
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter-cnc').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Simulazione CNC della sgolatura'});
  const joint = dialog.getByLabel('Giunzione');
  await joint.selectOption('top_seat');
  await dialog.getByText('Entrambe le estremità',{exact:true}).press('Enter');
  await dialog.getByLabel('Seconda estremità').selectOption('top_head');
  const example = dialog.getByRole('link',{name:'Scarica un profilo con foratura per il backplot'});
  const [exampleFile] = await Promise.all([page.waitForEvent('download'),example.press('Enter')]);
  const profile = JSON.parse(await fs.readFile(await exampleFile.path(),'utf8'));
  const upload = data => dialog.locator('#cnc-profile').setInputFiles({
    name:'macchina.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  const calculate = dialog.getByRole('button',{name:'Calcola percorso'});
  const output = dialog.locator('#cnc-drill-gcode');
  await upload({...profile,drill:{...profile.drill,depth_mm:0.5}});
  await calculate.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'prima parete'}).waitFor();
  assert.equal(await output.isVisible(),false);
  await upload(profile);
  await calculate.press('Enter');
  await dialog.getByRole('status').filter({hasText:'pronto per il backplot'}).waitFor();
  const info = dialog.locator('#cnc-drill-info');
  assert.equal(await info.evaluate(node => node.open),false);
  await info.locator('summary').press('Enter');
  assert.deepEqual(await info.getByRole('listitem').allTextContents(),[
    'top-drink · foro 1 · X 180 mm · A 90°',
    'top-drink · foro 2 · X 244 mm · A 90°',
  ]);
  const [file] = await Promise.all([page.waitForEvent('download'),output.press('Enter')]);
  assert.equal(file.suggestedFilename(),'bikecraft-top_tube-boss-drill-sim.ngc');
  const gcode = await fs.readFile(await file.path(),'utf8');
  assert.ok(gcode.includes('G0 Z5.000000\nG0 X180.000000 A90.000000\nG1 Z-2.000000 F60.000000'));
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-cnc-drill-mobile.png')});
  await joint.selectOption('down_bb');
  assert.equal(await output.isVisible(),false);
  assert.equal(await info.isVisible(),false);
}

async function exerciseUci(page, capture = 'mobile') {
  async function save(button) {
    const [file] = await Promise.all([page.waitForEvent('download'), button.press('Enter')]);
    return fs.readFile(await file.path());
  }
  const projectBefore = await save(page.locator('#save'));
  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await page.locator('#ground-metrics > summary').press('Enter');
  const entry = page.locator('#open-uci');
  const dialog = page.getByRole('dialog',{name:'Controlli geometrici UCI'});
  await page.locator('#view-more').press('Enter');
  await entry.press('Enter');
  await dialog.getByRole('status').filter({hasText:'da misurare'}).waitFor();
  await dialog.locator('[data-rule="bb_height"]').waitFor();
  assert.match(await dialog.locator('[data-rule="bb_height"]').textContent(),/Modello.*1\.3\.015/);
  assert.equal(await dialog.locator('[data-rule="overall_length"]').getAttribute('data-status'),'needs_measurement');
  await assertNoHorizontalOverflow(page);
  const profile = dialog.getByRole('group',{name:'Edizione del regolamento'});
  const edition = profile.getByRole('radio',{checked:true});
  const source = dialog.getByRole('link',{name:'Regolamento UCI'});
  assert.equal(await edition.getAttribute('value'),'uci-road-mass-2026-02');
  assert.match(await source.getAttribute('href'),/1-GEN-20260201-E\.pdf$/);
  await dialog.getByText('Inserisci misure della bici montata',{exact:true}).press('Enter');
  await dialog.getByText('Sella e cockpit',{exact:true}).press('Enter');
  const width = dialog.getByLabel('Larghezza esterna del manubrio (mm)',{exact:true});
  const solve = dialog.getByRole('button',{name:'Ricalcola controlli'});
  const download = dialog.getByRole('button',{name:'Scarica rapporto JSON'});
  await width.fill('-1');
  assert.equal(await download.isDisabled(),true);
  await solve.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Misura UCI non valida'}).waitFor();
  await width.fill('399');
  await solve.press('Enter');
  await dialog.locator('#uci-results [data-rule="bar_width"][data-status="outside_limits"]').waitFor();
  await width.fill('400');
  await solve.press('Enter');
  await dialog.locator('#uci-results [data-rule="bar_width"][data-status="within_limits"]').waitFor();
  const report = JSON.parse(await save(download));
  assert.equal(report.profile,'uci-road-mass-2026-02');
  assert.equal(report.checks.find(row=>row.id==='bar_width').basis,'declared');
  assert.ok(!report.checks.some(row => row.id.endsWith('spoke_count')));

  await edition.press('ArrowDown');
  assert.equal(await edition.getAttribute('value'),'uci-road-mass-2026-10-19');
  await dialog.locator('#uci-missing [data-rule="front_spoke_count"]').waitFor({state:'attached'});
  assert.equal(await edition.getAttribute('value'),'uci-road-mass-2026-10-19');
  assert.match(await source.getAttribute('href'),/1-GEN-20261019-E\.pdf#page=75$/);
  assert.match(await dialog.locator('#uci-spokes-help').textContent(),/12 raggi.*10 mm/);
  await dialog.getByText('Ruote',{exact:true}).press('Space');
  const count = dialog.getByLabel('Numero di raggi anteriori',{exact:true});
  const section = dialog.getByLabel('Dimensione massima della sezione dei raggi posteriori (mm)',{exact:true});
  assert.equal(await count.getAttribute('step'),'1');
  assert.equal(await count.getAttribute('inputmode'),'numeric');
  await count.fill('12.5');
  await dialog.getByText('Ruote',{exact:true}).press('Enter');
  await solve.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Misura UCI non valida: Numero di raggi anteriori'}).waitFor();
  assert.equal(await count.evaluate(el => el === document.activeElement),true);
  assert.equal(await count.inputValue(),'12.5');
  assert.equal(await download.isDisabled(),true);
  await count.fill('12');
  await section.fill('10.01');
  await solve.press('Enter');
  const octoberResult = dialog.locator('#uci-results [data-rule="front_spoke_count"][data-status="within_limits"]');
  await octoberResult.waitFor();
  assert.match(await octoberResult.textContent(),/≥ 12 · Art/);
  assert.doesNotMatch(await octoberResult.textContent(),/12°|12 mm/);
  await dialog.locator('#uci-results [data-rule="rear_spoke_section_max"][data-status="outside_limits"]').waitFor();
  const october = JSON.parse(await save(download));
  assert.equal(october.profile,'uci-road-mass-2026-10-19');
  assert.equal(october.edition,'2026-10-19');
  assert.match(october.source,/1-GEN-20261019-E\.pdf$/);
  assert.equal(october.checks.find(row=>row.id==='rear_spoke_section_max').value,10.01);

  await edition.press('ArrowUp');
  await dialog.getByRole('status').filter({hasText:'da misurare'}).waitFor();
  assert.equal(await count.isVisible(),false);
  assert.equal(await dialog.locator('[data-rule="front_spoke_count"]').count(),0);
  assert.equal(await width.inputValue(),'400');
  assert.equal(JSON.parse(await save(download)).profile,'uci-road-mass-2026-02');

  await page.evaluate(() => { window.__holdCore = true; });
  await edition.press('ArrowDown');
  await page.waitForFunction(() => window.__heldCoreCount() === 1);
  assert.equal(await download.isDisabled(),true);
  assert.equal(await dialog.locator('#uci-results li').count(),0);
  await edition.press('ArrowUp');
  await page.waitForFunction(() => window.__heldCoreCount() === 2);
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(true); });
  await dialog.getByRole('status').filter({hasText:'da misurare'}).waitFor();
  assert.equal(await dialog.locator('[data-rule="front_spoke_count"]').count(),0);
  assert.equal(JSON.parse(await save(download)).profile,'uci-road-mass-2026-02');
  await edition.press('ArrowDown');
  await octoberResult.waitFor();
  assert.equal(await count.inputValue(),'12');
  assert.equal(await section.inputValue(),'10.01');

  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1),true);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-uci-' + capture + '.png')});
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  assert.equal(await page.locator('#view-more').evaluate(el=>el===document.activeElement),true);
  const projectAfter = await save(page.locator('#save'));
  assert.deepEqual(JSON.parse(projectAfter), JSON.parse(projectBefore));
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'uci-project.json', mimeType:'application/json', buffer:projectAfter,
  }));
  assert.deepEqual(reopened.document, JSON.parse(projectBefore));
  await page.locator('#view-more').press('Enter');
  await entry.press('Enter');
  await dialog.getByRole('status').filter({hasText:'da misurare'}).waitFor();
  assert.equal(await edition.getAttribute('value'),'uci-road-mass-2026-02');
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
}

async function exerciseProjectArchive(page) {
  const entry = page.locator('#open-project-archive');
  const archive = page.getByRole('dialog',{name:'Archivio progetti'});
  const status = archive.getByRole('status');
  const save = archive.getByRole('button',{name:'Archivia revisione corrente'});
  const query = archive.getByRole('searchbox',{name:'Cerca per nome'});
  const name = 'Gravel officina · ' + Date.now().toString(36).slice(-5);
  const open = async () => {
    if (await page.locator('#panel-project').getAttribute('open') === null) {
      await openPanel(page,'panel-project','Enter');
    }
    await entry.press('Enter');
    await status.filter({hasText:/visualizzat[ae]|archivio è vuoto/}).waitFor();
  };
  const search = async text => {
    await query.fill(text);
    await archive.getByRole('button',{name:'Cerca',exact:true}).press('Enter');
  };
  await openPanel(page,'panel-project','Enter');
  const original = await editAndReadPreview(page, () => page.locator('#field-name').fill(name));
  await open();
  assert.equal(await archive.locator(':focus').getAttribute('id'),'archive-query');
  await save.press('Enter');
  await status.filter({hasText:'Revisione archiviata.'}).waitFor();
  await page.locator('#archive-save:enabled').waitFor();
  await page.locator('#project-state').waitFor({state:'hidden'});
  const rows = archive.getByRole('listitem').filter({hasText:name});
  assert.equal(await rows.count(),1);
  await save.press('Enter');
  await status.filter({hasText:'già archiviata'}).waitFor();
  await page.locator('#archive-save:enabled').waitFor();
  assert.equal(await rows.count(),1);
  const [file] = await Promise.all([page.waitForEvent('download'),
    rows.getByRole('button',{name:/^Scarica JSON/}).press('Enter')]);
  const shared = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.deepEqual(shared,original.document);
  const reference = file.suggestedFilename().match(/([0-9a-f]{12})\.json$/)[1];
  await assertNoHorizontalOverflow(page);
  await archive.getByRole('button',{name:'Chiudi'}).press('Enter');
  assert.equal(await entry.evaluate(el=>el===document.activeElement),true);
  await openPanel(page,'panel-geometry','Enter');
  await showGeometry(page);
  const updated = await editAndReadPreview(page, () => page.locator('#field-reach').fill('413'));
  assert.notEqual(original.effective_geometry.reach,updated.effective_geometry.reach);
  await open();
  await save.press('Enter');
  await status.filter({hasText:'Revisione archiviata.'}).waitFor();
  await page.locator('#archive-save:enabled').waitFor();
  assert.equal(await rows.count(),2);
  const compare = rows.getByRole('button',{name:new RegExp('^Confronta.*' + reference)});
  await page.route('**/api/archive/get', route => route.fulfill({status:503,json:{error:'Archivio non disponibile.'}}), {times:1});
  await compare.press('Enter');
  await archive.getByRole('alert').filter({hasText:'Archivio non disponibile'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),updated.document);
  await page.evaluate(() => { window.__holdCore = true; });
  await compare.press('Enter');
  const comparison = page.getByRole('dialog',{name:'Confronta'});
  await comparison.getByRole('status').filter({hasText:'Preparazione'}).waitFor();
  await comparison.getByRole('button',{name:'Chiudi'}).press('Enter');
  await archive.waitFor({state:'visible'});
  assert.equal(await compare.evaluate(el => el === document.activeElement),true);
  await compare.press('Enter');
  await comparison.waitFor({state:'visible'});
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await comparison.getByRole('status').filter({hasText:'Revisione archiviata · ' + reference}).waitFor();
  await comparison.locator('#comparison-legend').filter({hasText:'Revisione archiviata · ' + reference}).waitFor();
  assert.equal(await comparison.evaluate(el => el.scrollWidth <= el.clientWidth),true);
  await comparison.locator('#comparison-revision-options > summary').press('Enter');
  await comparison.locator('#comparison-anchor').selectOption('rear_axle');
  await comparison.locator('#comparison-legend').filter({hasText:'Revisione archiviata · ' + reference}).waitFor();
  assert.equal(await archive.isVisible(),false);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),updated.document);
  await comparison.getByRole('button',{name:'Chiudi'}).press('Enter');
  await archive.waitFor({state:'visible'});
  assert.equal(await archive.evaluate(el => el.scrollWidth <= el.clientWidth),true);
  assert.equal(await compare.evaluate(el => el === document.activeElement),true);
  const close = archive.getByRole('button',{name:'Chiudi'});
  await close.evaluate(button => {
    const dialog = button.closest('dialog');
    const next = document.querySelector('#panel-geometry > summary');
    // Simulate moving to the next control before the queued close event.
    button.addEventListener('click', () => next.focus(), {once:true});
    dialog.addEventListener('close', () => {
      dialog.dataset.focusPreserved = String(document.activeElement === next);
    }, {once:true});
  });
  await close.press('Enter');
  await page.waitForFunction(() => document.querySelector('#project-archive-dialog')?.dataset.focusPreserved);
  assert.equal(await page.locator('#project-archive-dialog').getAttribute('data-focus-preserved'),'true');
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.effective_geometry.reach,original.effective_geometry.reach);
  const redone = await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  assert.equal(redone.effective_geometry.reach,updated.effective_geometry.reach);
  await page.reload();
  await waitUntilReady(page);
  await showGeometry(page);
  const unsaved = await editAndReadPreview(page, () => page.locator('#field-reach').fill('407'));
  await open();
  await page.route('**/api/archive/list', route => route.fulfill({status:503,json:{error:'Archivio non disponibile.'}}), {times:1});
  await search(name);
  await archive.getByRole('alert').filter({hasText:'Archivio non disponibile'}).waitFor();
  await search(name);
  await status.filter({hasText:'2 revisioni visualizzate.'}).waitFor();
  await archive.screenshot({path:path.join(artifacts,'bikecraft-ux-project-archive-mobile.png')});
  const earlier = rows.getByRole('button',{name:new RegExp('^Apri.*' + reference)});
  page.once('dialog', confirmation => confirmation.dismiss());
  await earlier.press('Enter');
  await earlier.waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),unsaved.document);
  page.once('dialog', confirmation => confirmation.accept());
  const reopened = await editAndReadPreview(page, () => earlier.press('Enter'));
  assert.deepEqual(reopened.document,original.document);
  await archive.waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.activeElement===document.querySelector('#panel-geometry > summary'));
  await page.locator('#project-state').waitFor({state:'hidden'});
  const fromFile = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(),mimeType:'application/json',buffer:Buffer.from(JSON.stringify(shared)),
  }));
  assert.deepEqual(fromFile.document,original.document);
}

async function exercisePreferences(page) {
  const button = page.getByRole('button',{name:'Preferenze',exact:true});
  const dialog = page.getByRole('dialog',{name:'Preferenze di Studio'});
  const open = () => button.press('Enter');
  const sheet = page.getByRole('dialog',{name:'Tavola in scala'});
  const before = await page.evaluate(() => window.__lastPreview.document);
  const beforeSize = await button.evaluate(el=>getComputedStyle(el).fontSize);
  const toolbarIcon = page.locator('#save .icon');
  const inspectorIcon = page.locator('#panel-geometry > summary .icon');
  assert.equal(await page.getByRole('group',{name:'Viste del progetto'}).count(),1);
  const assertCheckboxTarget = async id => {
    const size = await dialog.locator('#' + id).boundingBox();
    assert.ok(size && size.width >= 24 && size.height >= 24, id + ' target must be at least 24 × 24 CSS px');
  };
  const iconWidth = icon => icon.evaluate(el => Number.parseFloat(getComputedStyle(el).width));
  const beforeIcons = await Promise.all([iconWidth(toolbarIcon),iconWidth(inspectorIcon)]);
  assert.equal(await toolbarIcon.getAttribute('aria-hidden'),'true');
  assert.equal(await inspectorIcon.getAttribute('aria-hidden'),'true');
  await open();
  assert.equal(await dialog.locator(':focus').getAttribute('id'),'preferences-start-view');
  await assertCheckboxTarget('preferences-canvas-grid');
  await assertCheckboxTarget('preferences-large-text');
  await dialog.getByText('Importa, esporta o ripristina',{exact:true}).press('Enter');
  const importPreferences = data => dialog.locator('#preferences-file').setInputFiles({
    name:'preferenze.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  await importPreferences({preferences_version:1,canvas_grid:'false'});
  await dialog.getByRole('alert').filter({hasText:'valori supportati'}).waitFor();
  const preferred = {preferences_version:1,start_view:'top',canvas_grid:false,large_text:true,
    paper:'letter',orientation:'portrait',units:'in',sheet_grid:true,font:'mono',language:'en',dpi:200};
  await importPreferences(preferred);
  await dialog.getByRole('status').filter({hasText:'caricate nella bozza'}).waitFor();
  await dialog.getByText('Impostazioni iniziali delle tavole',{exact:true}).press('Enter');
  assert.equal(await dialog.locator('#preferences-font').inputValue(),'mono');
  await assertCheckboxTarget('preferences-sheet-grid');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-preferences-mobile.png')});
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica preferenze'}).press('Enter')]);
  assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')),{...preferred,ui_language:'it'});
  await dialog.getByRole('button',{name:'Salva preferenze'}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await button.evaluate(el=>el===document.activeElement),true);
  assert.notEqual(await button.evaluate(el=>getComputedStyle(el).fontSize),beforeSize);
  const afterIcons = await Promise.all([iconWidth(toolbarIcon),iconWidth(inspectorIcon)]);
  assert.ok(afterIcons.every((value,index) => value > beforeIcons[index]));
  assert.equal(await page.locator('#drawing').getAttribute('data-grid'),'hide');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),before);
  await page.reload();
  await waitUntilReady(page);
  assert.equal(await page.locator('[data-view="top"]').getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#drawing').getAttribute('data-grid'),'hide');
  assert.deepEqual(await Promise.all([iconWidth(toolbarIcon),iconWidth(inspectorIcon)]),afterIcons);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),before);
  await assertNoHorizontalOverflow(page);
  await page.locator('#open-drawing-export').press('Enter');
  const [drawing] = await Promise.all([page.waitForEvent('download'),
    page.getByRole('button',{name:'Scarica SVG',exact:true}).press('Enter')]);
  assert.doesNotMatch(await fs.readFile(await drawing.path(),'utf8'),/bike-grid/);
  await page.locator('#drawing-export-close').press('Enter');
  const parts = page.locator('#drawing-parts');
  await parts.locator(':scope > summary').press('Enter');
  const grid = parts.getByRole('checkbox',{name:'Griglia'});
  assert.equal(await grid.isChecked(),false);
  await grid.press('Space');
  assert.equal(await page.locator('#drawing rect[fill="url(#bike-grid)"]').getAttribute('display'),null);
  await grid.press('Space');
  await parts.locator(':scope > summary').press('Enter');
  await page.locator('#open-sheet').press('Enter');
  assert.equal(await sheet.locator('#sheet-paper').inputValue(),'letter');
  assert.equal(await sheet.locator('#sheet-orientation').inputValue(),'portrait');
  assert.equal(await sheet.locator('#sheet-units').inputValue(),'in');
  await sheet.getByText('Cartiglio e griglia',{exact:true}).press('Enter');
  assert.equal(await sheet.locator('#sheet-language').inputValue(),'en');
  assert.equal(await sheet.locator('#sheet-font').inputValue(),'mono');
  await sheet.getByRole('button',{name:'Prepara tavola'}).press('Enter');
  await sheet.locator('#sheet-preview [aria-label="Technical drawing"]').waitFor();
  assert.match(await sheet.locator('#sheet-preview').textContent(),/50 mm on paper/);
  assert.match(await sheet.locator('#sheet-preview').innerHTML(),/bike-grid/);
  await sheet.locator('#sheet-close').press('Enter');
  await open();
  await dialog.getByText('Importa, esporta o ripristina',{exact:true}).press('Enter');
  await dialog.getByRole('button',{name:'Ripristina valori iniziali'}).press('Enter');
  await dialog.getByRole('button',{name:'Annulla'}).press('Enter');
  assert.equal(await page.locator('#drawing').getAttribute('data-grid'),'hide');
}

async function exerciseStudioTranslated(page, language) {
  const copy = {
    de: {open:'JSON öffnen', date:/06\.11\.26/, one:/^1 Revision wird/, many:/^2 Revisionen werden/,
      export:'Zeichnung exportieren', svg:'SVG herunterladen', badJson:'Die Datei enthält kein gültiges JSON.',
      side:/Seitenansicht/, comparison:"Geometrievergleich", miter:'Ausklinkschablone berechnen', print:'Druckkontrolle · 100 mm'},
    es: {open:'Abrir JSON', date:/0?6\/11\/26/, one:/^Se muestra 1 revisión/, many:/^Se muestran 2 revisiones/,
      export:'Exportar dibujo', svg:'Descargar SVG', badJson:'El archivo no es un JSON válido.',
      side:/Vista lateral/, comparison:"Comparación geométrica", miter:'Calcular plantilla', print:'Control de impresión · 100 mm'},
    fr: {open:'Ouvrir un JSON', date:/06\/11\/(?:20)?26/, one:/^1 révision affichée/, many:/^2 révisions affichées/,
      export:'Exporter le dessin', svg:'Télécharger le SVG', badJson:'Le fichier n’est pas un JSON valide.',
      side:/Vue latérale/, comparison:"Comparaison géométrique", miter:'Calculer le gabarit', print:'Contrôle d’impression · 100 mm'},
    pt: {open:'Abrir JSON', date:/06\/11\/(?:20)?26/, one:/^1 revisão apresentada/, many:/^2 revisões apresentadas/,
      export:'Exportar desenho', svg:'Descarregar SVG', badJson:'O ficheiro não é um JSON válido.',
      side:/Vista lateral/, comparison:"Comparação geométrica", miter:'Calcular molde', print:'Controlo de impressão · 100 mm'},
  }[language];
  const localeTag = language === 'pt' ? 'pt-PT' : language;
  const project = await page.evaluate(() => window.__lastPreview.document);
  const svg = page.locator('#drawing > svg');
  const framing = await svg.getAttribute('viewBox');
  await svg.evaluate(node => { window.__languageDrawing = node; });
  const preferences = page.locator('#preferences-dialog');
  await page.context().setOffline(true);
  try {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-start-view').press('Tab');
    const choice = page.locator('#preferences-ui-language');
    assert.equal(await choice.evaluate(el=>el===document.activeElement),true);
    await choice.selectOption(language);
    await page.locator('#preferences-save').press('Enter');
    await preferences.waitFor({state:'hidden'});
    assert.equal(await page.locator('html').getAttribute('lang'),localeTag);
    assert.equal(await svg.evaluate(node=>node===window.__languageDrawing),true);
    assert.equal(await svg.getAttribute('viewBox'),framing);
    const translatedName = await svg.getAttribute('data-drawing-aria-' + language);
    assert.ok(translatedName && translatedName !== await svg.getAttribute('data-drawing-aria-en'));
    assert.equal(await svg.getAttribute('aria-label'),translatedName);
    await page.getByRole('button',{name:copy.open,exact:true}).waitFor();
    assert.match(await page.locator('#wheelbase').textContent(),/\d,\d mm/);
    const locale = await page.evaluate(async url => {
      const {decimal, dateTime, plural} = await import(new URL('i18n.js', url));
      return [decimal(13.25,2), dateTime('2026-11-06T12:00:00'), plural('archive.count',1), plural('archive.count',2)];
    }, await studioEntryUrl(page));
    assert.equal(locale[0],'13,25');
    assert.match(locale[1],copy.date);
    assert.match(locale[2],copy.one);
    assert.match(locale[3],copy.many);
    const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')),project);
    await page.locator('#open-drawing-export').press('Enter');
    const dialog = page.getByRole('dialog',{name:copy.export});
    const [drawing] = await Promise.all([page.waitForEvent('download'),dialog.getByRole('button',{name:copy.svg,exact:true}).press('Enter')]);
    const content = await fs.readFile(await drawing.path(),'utf8');
    assert.match(content,new RegExp('xml:lang="' + localeTag + '"'));
    assert.doesNotMatch(content,/data-drawing-(?:aria|text)-/);
    await page.keyboard.press('Escape');
    await dialog.waitFor({state:'hidden'});
    await page.locator('#open-comparison').press('Enter');
    const comparison = page.locator('#comparison-dialog');
    const preview = comparison.locator('#comparison-preview');
    await preview.locator('svg').first().waitFor();
    await comparison.locator('#comparison-capture').press('Enter');
    await preview.getByRole('img', {name:copy.comparison,exact:true})
      .locator('[data-comparison-layer=reference]').waitFor();
    await page.keyboard.press('Escape');
    await comparison.waitFor({state:'hidden'});
  } finally {
    await page.context().setOffline(false);
  }
  await page.reload();
  await waitUntilReady(page);
  assert.equal(await page.locator('html').getAttribute('lang'),localeTag);
  const projectFile = buffer => page.locator('#file').setInputFiles({name:'project.json',mimeType:'application/json',buffer});
  await projectFile(Buffer.from('{'));
  await page.getByRole('status').filter({hasText:copy.badJson}).waitFor();
  const reopened = await editAndReadPreview(page,()=>projectFile(Buffer.from(JSON.stringify(project))));
  assert.deepEqual(reopened.document,project);

  await page.locator('#open-sheet').press('Enter');
  const sheet = page.locator('#sheet-dialog');
  const sheetLanguage = sheet.locator('#sheet-language');
  await sheetLanguage.locator('xpath=ancestor::details[1]/summary').press('Enter');
  assert.equal(await sheetLanguage.inputValue(),'it');
  await sheetLanguage.selectOption(language);
  await sheet.locator('#sheet-calculate').press('Enter');
  await sheet.locator('#sheet-result-title').waitFor();
  const [drawing] = await Promise.all([page.waitForEvent('download'),sheet.locator('#sheet-download').press('Enter')]);
  const printed = await fs.readFile(await drawing.path(),'utf8');
  assert.doesNotMatch(printed,/Vista laterale/);
  assert.match(printed,copy.side);
  await page.keyboard.press('Escape');

  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter').press('Enter');
  const miter = page.locator('#miter-dialog');
  await miter.locator('#miter-joint').selectOption('top_head');
  await miter.getByRole('button',{name:copy.miter,exact:true}).press('Enter');
  await miter.getByText(copy.print,{exact:true}).waitFor();
  await page.keyboard.press('Escape');
  await assertNoHorizontalOverflow(page);
}

async function exerciseStudioEnglish(page) {
  const missing = await page.evaluate(async url => {
    const {messages} = await import(new URL('messages.js', url));
    const {drivetrainLabMessages} = await import(new URL('drivetrain-lab-messages.js', url));
    const {german} = await import(new URL('messages-de.js', url));
    const {spanish} = await import(new URL('messages-es.js', url));
    const {french} = await import(new URL('messages-fr.js', url));
    const {portuguese} = await import(new URL('messages-pt.js', url));
    const placeholders = copy => [...copy.matchAll(/\{([a-zA-Z]+)\}/g)].map(match => match[1]).sort().join(',');
    const languages = [...document.querySelector('#preferences-ui-language').options].map(option => option.value);
    const catalogs = {de:german, es:spanish, fr:french, pt:portuguese};
    const completeCatalog = {...messages, ...drivetrainLabMessages};
    const errors = Object.entries(completeCatalog).flatMap(([id, source]) => languages
      .filter(language => {
        const translation = drivetrainLabMessages[id]?.[language] ?? catalogs[language]?.[id] ?? source[language];
        return !translation?.trim() || !source.it?.trim() ||
          placeholders(source.it) !== placeholders(translation);
      })
      .map(language => id + '/' + language));
    for (const [language, catalog] of Object.entries(catalogs)) {
      for (const id of Object.keys(catalog)) if (!Object.hasOwn(messages,id)) errors.push(id + '/' + language);
    }
    for (const attribute of ['data-l10n','data-l10n-aria-label','data-l10n-title','data-l10n-placeholder']) {
      for (const node of document.querySelectorAll('['+attribute+']')) {
        const id = node.getAttribute(attribute);
        if (!Object.hasOwn(completeCatalog,id)) errors.push(id);
      }
    }
    return errors;
  }, await studioEntryUrl(page));
  assert.deepEqual(missing,[]);
  const baseline = await page.evaluate(() => window.__lastPreview.document);
  await showPanel(page, 'panel-geometry');
  const reach = page.locator('#field-reach');
  const edited = await editAndReadPreview(page, () => reach.fill('404.25'));
  const language = page.locator('#preferences-ui-language');
  const preferences = page.locator('#preferences-dialog');
  const savePreferences = page.locator('#preferences-save');
  const switchLanguage = async (value) => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-start-view').press('Tab');
    assert.equal(await language.evaluate(el=>el===document.activeElement),true);
    await language.selectOption(value);
    assert.equal(await language.inputValue(),value);
    await savePreferences.press('Enter');
    await preferences.waitFor({state:'hidden'});
  };

  assert.match(await page.locator('#wheelbase').textContent(),/\d,\d mm/);
  const svg = page.locator('#drawing > svg');
  await page.locator('#drawing').press('Equal');
  const camera = () => svg.evaluate(node => {
    const {x, y, width, height} = node.viewBox.baseVal;
    return [x + width / 2, y + height / 2, node.getScreenCTM().a];
  });
  const zoom = await camera();
  await svg.evaluate(node => { window.__languageDrawing = node; });
  await page.context().setOffline(true);
  try {
    await switchLanguage('en');
    assert.equal(await svg.evaluate(node => node === window.__languageDrawing),true);
    const localized = await camera();
    assert.ok(localized.every((value, index) => Math.abs(value - zoom[index]) < 1e-6));
    assert.equal(await svg.getAttribute('aria-label'),'Frame side view');
  } finally {
    await page.context().setOffline(false);
  }
  assert.equal(await page.locator('html').getAttribute('lang'),'en');
  await page.waitForFunction(() => document.activeElement === document.querySelector('#open-preferences'));
  assert.equal(await page.locator('#panel-geometry').getAttribute('open'),'');
  assert.equal(Number(await reach.inputValue()), Number(edited.ground_controls.reach.toFixed(1)));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),edited.document);
  assert.match(await page.locator('#wheelbase').textContent(),/\d\.\d mm/);
  await page.getByRole('button',{name:'Open JSON',exact:true}).waitFor();
  // #151 names the coordinate reference and the role after the unit.
  await page.getByRole('spinbutton',{name:/^Reach \(mm\) · (Ground|Frame) · /}).waitFor();
  const modes = page.locator('#dimensions-position-advanced > summary');
  assert.match(await modes.innerText(), /Advanced.*Position/s);
  await modes.press('Enter');
  const driving = page.getByRole('combobox',{name:'Front driving dimensions',exact:true});
  await driving.waitFor();
  await driving.locator('option[value=effective_top_tube_stack]').filter({hasText:'Effective top tube + stack'}).count()
    .then(count => assert.equal(count,1));
  await modes.press('Enter');

  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,'bikecraft-ux-english.png')});
  await editAndReadPreview(page, () => page.getByRole('button',{name:'Undo',exact:true}).press('Enter'));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),baseline);
  await editAndReadPreview(page, () => page.getByRole('button',{name:'Redo',exact:true}).press('Enter'));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),edited.document);

  // Preferences and export work after the existing Studio has bootstrapped.
  await page.context().setOffline(true);
  try {
    const [downloaded] = await Promise.all([page.waitForEvent('download'),
      page.getByRole('button',{name:'Save JSON',exact:true}).press('Enter')]);
    assert.deepEqual(JSON.parse(await fs.readFile(await downloaded.path(),'utf8')),edited.document);
    await page.getByRole('button',{name:'Export drawing',exact:true}).press('Enter');
    const dialog = page.getByRole('dialog',{name:'Export drawing'});
    const [svg] = await Promise.all([page.waitForEvent('download'),
      dialog.getByRole('button',{name:'Download SVG',exact:true}).press('Enter')]);
    const svgText = await fs.readFile(await svg.path(),'utf8');
    assert.match(svgText,/aria-label="Frame side view"/);
    assert.match(svgText,/xml:lang="en"/);
    assert.doesNotMatch(svgText,/data-drawing-(?:aria|text)-/);
    await dialog.getByRole('button',{name:'Close',exact:true}).press('Enter');
  } finally {
    await page.context().setOffline(false);
  }
  await page.reload();
  await waitUntilReady(page);
  assert.equal(await page.locator('html').getAttribute('lang'),'en');
  await page.locator('#file').setInputFiles({name:'invalid.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await page.getByRole('status').filter({hasText:'The file is not valid JSON.'}).waitFor();
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'project.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(edited.document)),
  }));
  assert.deepEqual(reopened.document,edited.document);
  await page.getByRole('status').filter({hasText:'Project opened.'}).waitFor();
  await page.getByRole('button',{name:'New',exact:true}).press('Enter');
  const dialog = page.getByRole('dialog',{name:'New project'});
  assert.equal(await dialog.getByRole('textbox',{name:'Project name'}).inputValue(),'New frame');
  await dialog.getByRole('combobox',{name:'Starting geometry'}).selectOption('road');
  await dialog.getByText('Starting geometry for a road frame with a rigid fork.',{exact:true}).waitFor();
  await dialog.getByRole('button',{name:'Cancel',exact:true}).press('Enter');
  await switchLanguage('it');
  await page.getByRole('button',{name:'Apri JSON',exact:true}).waitFor();
  assert.equal(await page.locator('html').getAttribute('lang'),'it');
  assert.equal(await svg.getAttribute('aria-label'),'Profilo del telaio');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),edited.document);

  await openPanel(page,'panel-cockpit','Enter');
  const mounted = await editAndReadPreview(page, () => page.locator('#attach-front-end').press('Enter'));
  await editAndReadPreview(page, () => page.locator('[data-view="cockpit"]').press('Enter'));
  await switchLanguage('en');
  assert.equal(await svg.getAttribute('aria-label'),'Cockpit plan');
  assert.match(await svg.textContent(),/Stem reach .* mm/);
  const downloadDxf = async (ready) => {
    await page.locator('#open-drawing-export').press('Enter');
    const dialog = page.locator('#drawing-export-dialog');
    await dialog.locator('#drawing-export-dxf summary').press('Enter');
    const [dxf] = await Promise.all([page.waitForEvent('download'), dialog.locator('#export-dxf').press('Enter')]);
    assert.equal(dxf.suggestedFilename(),'bikecraft-cockpit.dxf');
    await dialog.getByRole('status').filter({hasText:ready}).waitFor();
    await dialog.locator('#drawing-export-close').press('Enter');
    return (await fs.readFile(await dxf.path(),'utf8')).split(/\n0\n(?=LWPOLYLINE\n|ENDSEC\n)/)
      .filter(entity => entity.startsWith('LWPOLYLINE\n'));
  };
  const englishDxf = await downloadDxf('DXF ready.');
  await switchLanguage('it');
  const italianDxf = await downloadDxf('DXF pronto.');
  const label = entity => entity.includes('\n8\nLABELS\n');
  assert.ok(englishDxf.some(label) && italianDxf.some(label));
  assert.notDeepEqual(englishDxf.filter(label),italianDxf.filter(label));
  assert.deepEqual(englishDxf.filter(entity => !label(entity)),italianDxf.filter(entity => !label(entity)));
  await switchLanguage('en');
  await page.getByRole('button',{name:'Scaled drawing sheet',exact:true}).press('Enter');
  const sheet = page.getByRole('dialog',{name:'Scaled drawing sheet'});
  await sheet.getByText('Title block and grid',{exact:true}).press('Enter');
  const sheetLanguage = sheet.getByLabel('Title block language');
  assert.equal(await sheetLanguage.inputValue(),'it');
  await sheetLanguage.selectOption('en');
  await sheet.getByRole('button',{name:'Prepare sheet',exact:true}).press('Enter');
  await sheet.getByRole('status').filter({hasText:/Sheet ready/}).waitFor();
  assert.match(await sheet.locator('#sheet-preview').textContent(),/Stem reach/);
  await sheet.getByText('Sheet collection',{exact:true}).press('Enter');
  await sheet.getByRole('button',{name:'Add the current sheet',exact:true}).press('Enter');
  await sheet.getByText('Sheet collection · 1 page',{exact:true}).waitFor();
  await sheet.getByRole('button',{name:'Add the current sheet',exact:true}).press('Enter');
  await sheet.getByText('Sheet collection · 2 pages',{exact:true}).waitFor();
  await sheet.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),mounted.document);
}

async function exerciseEquipmentEnglish(page) {
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});

  await openPanel(page,'panel-cockpit','Enter');
  await editAndReadPreview(page, () => page.getByRole('button',{name:'Add fork and cockpit',exact:true}).press('Enter'));
  await openPanel(page,'panel-stem','Enter');
  const stemLength = page.getByRole('spinbutton',{name:'Centre-to-centre length (mm)'});
  const stem = await editAndReadPreview(page, () => stemLength.fill('106'));
  assert.equal(stem.document.front_end.stem_length_mm,106);
  await openPanel(page,'panel-fork','Enter');
  await page.getByText('Type and suspension',{exact:true}).press('Enter');
  await editAndReadPreview(page, () => page.getByRole('combobox',{name:/^Fork type/}).selectOption('suspension'));
  await page.getByText(/Axle to crown .* Extended/).waitFor();

  await openPanel(page,'panel-wheels','Enter');
  await page.locator('#panel-wheels').getByRole('button',{name:'Front wheel',exact:true}).press('Enter');
  await page.getByRole('spinbutton',{name:'Tyre height',exact:true}).waitFor();
  await page.locator('[data-wheel-details="front"] details > summary').press('Enter');
  await page.getByText(/BB height above ground.*Fork compression/).waitFor();

  await openPanel(page,'panel-seating','Enter');
  await editAndReadPreview(page, () => page.getByRole('button',{name:'Add saddle and seatpost',exact:true}).press('Enter'));
  await openPanel(page,'panel-seatpost','Enter');
  const mounted = await editAndReadPreview(page, () => page.getByRole('combobox',{name:/^Seatpost type/}).selectOption('dropper'));
  await page.getByRole('spinbutton',{name:'Compression (mm)',exact:true}).waitFor();
  await page.getByText('Available insertion depth unknown.',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,'bikecraft-ux-equipment-english.png')});

  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('it');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  assert.equal(await page.locator('#panel-seatpost').getAttribute('open'),'');
  await page.getByRole('spinbutton',{name:'Compressione (mm)',exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),mounted.document);
}

async function exerciseDriveEnglish(page) {
  const switchLanguage = async (value) => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await switchLanguage('en');
  await openPanel(page,'panel-drivetrain','Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  assert.equal(await page.locator('#attach-drivetrain').isHidden(), true);
  const rings = page.locator('[data-drive-bar="chainrings"]');
  await rings.getByRole('heading',{name:'Chainrings',exact:true}).waitFor();
  await expand(page, '[data-drive-bar="chainrings"] > details');
  await rings.locator('.drive-source').press('Enter');
  await rings.getByLabel('Teeth of the new chainring').fill('30');
  const added = await editAndReadPreview(page, () => rings.getByLabel('Teeth of the new chainring').press('Enter'));
  assert.equal(added.document.drivetrain.chainrings.length,3);
  await expand(page, '[data-drive-bar=chainrings] details');
  await rings.getByRole('button',{name:'Remove the 40-tooth chainring',exact:true}).waitFor();
  const gear = await editAndReadPreview(page, () => selectGear(page, 'cassette', 6));
  assert.equal(await page.locator('#drivetrain-ratio').textContent(),gear.drivetrain.metrics.selected.ratio.toFixed(2));
  await page.getByText('Gear ratio and rollout table',{exact:true}).press('Enter');
  assert.equal(await page.locator('#drivetrain-gears [aria-current=true]').count(),1);
  await page.locator('#panel-drivetrain').getByRole('button',{name:'Rear derailleur',exact:true}).press('Enter');
  await editAndReadPreview(page, () => page.locator('#rear-derailleur-type').selectOption('study'));
  await page.getByText(/tooth sprocket · gap/).waitFor();
  await page.getByText('Chain and belt',{exact:true}).press('Enter');
  await page.getByText(/links · minimum/).waitFor();

  await openPanel(page,'panel-brakes','Enter');
  const brakes = page.locator('#brake-panel');
  if (!await brakes.locator('#brake-front').evaluate(el => el.open)) await brakes.getByText('Front',{exact:true}).press('Enter');
  await editAndReadPreview(page, () => brakes.getByRole('button',{name:'Add front brake',exact:true}).press('Enter'));
  const front = brakes.locator('#brake-front');
  const changed = await editAndReadPreview(page, () => front.getByRole('spinbutton',{name:'Rotor diameter (mm)'}).fill('180'));
  assert.equal(changed.document.brakes.front.rotor_diameter_mm,180);
  await front.getByText(/Nominal spacing .* check compatibility/).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,'bikecraft-ux-drive-english.png')});

  await switchLanguage('it');
  await brakes.getByRole('button',{name:'Rimuovi freno anteriore',exact:true}).waitFor();
  assert.equal(await front.getAttribute('open'),'');
  assert.equal(await front.getByRole('spinbutton',{name:'Diametro disco (mm)'}).inputValue(),'180');
  assert.equal(await page.locator('#drivetrain-ratio').textContent(),gear.drivetrain.metrics.selected.ratio.toFixed(2).replace('.',','));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),changed.document);
}

async function exerciseStudioVisualIdentity(page) {
  const file = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  await editAndReadPreview(page,() => page.locator('#file').setInputFiles(file));
  const side = page.locator('button[data-view="side"]');
  const label = page.locator('#drawing [data-view-part="dimensions"] text').filter({hasText:/BB /});
  const labelSize = await label.evaluate(element => {
    const {a,b} = element.getScreenCTM();
    return parseFloat(getComputedStyle(element).fontSize) * Math.hypot(a,b);
  });
  assert.ok(labelSize >= 9, 'Side dimension must be readable at this size: ' + labelSize);
  assert.ok(await page.locator('#drop').evaluate(element => parseFloat(getComputedStyle(element).fontSize)) >= 17);
  await page.emulateMedia({reducedMotion:'no-preference'});
  assert.match(await side.evaluate(element => getComputedStyle(element).transitionProperty),/background-color/);
  await page.emulateMedia({reducedMotion:'reduce',forcedColors:'active'});
  assert.equal(await side.evaluate(element => getComputedStyle(element).transitionDuration),'0s');
  assert.match(await side.evaluate(element => getComputedStyle(element).textDecorationLine),/underline/);
  await openPanel(page,'panel-wheels','Enter');
  const front = page.locator('#panel-wheels').getByRole('button',{name:'Ruota anteriore',exact:true});
  await front.press('Enter');
  assert.equal(await front.getAttribute('aria-pressed'),'true');
  assert.equal(await front.evaluate(element => getComputedStyle(element,'::before').borderLeftWidth),'2px');
  assert.equal(await page.locator('#drawing .selected-wheel').getAttribute('data-wheel'),'wheel.front');
  const changed = await editAndReadPreview(page,() => page.locator('[data-wheel-details="front"]').getByLabel('Altezza gomma', {exact:true}).fill('43'));
  assert.equal(changed.document.wheels.front.tire_height_mm,43);
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('#open-steering').press('Enter');
  const steering = page.locator('#steering-dialog');
  await steering.locator('#steering-analysis').selectOption('front');
  const outlines = steering.locator('#steering-plot [data-steering-part]');
  await steering.locator('[data-steering-part="crown"]').waitFor();
  const patterns = await outlines.evaluateAll(elements => Object.fromEntries(elements.map(element =>
    [element.dataset.steeringPart,getComputedStyle(element).strokeDasharray])));
  assert.equal(patterns.tire,'none');
  assert.notEqual(patterns.down_tube,patterns.tire);
  assert.notEqual(patterns.crown,patterns.down_tube);
  await steering.getByText(/tratteggiato per il tubo obliquo e puntinato per la corona/).waitFor();
  await assertNoHorizontalOverflow(page);
  await steering.getByRole('button',{name:'Chiudi',exact:true}).press('Enter');
  await page.emulateMedia({reducedMotion:null,forcedColors:null});
}

async function exerciseStudioTaskNavigation(page, mouse = false) {
  const activate = locator => mouse ? locator.click() : locator.press('Enter');
  const focused = locator => locator.evaluate(element => document.activeElement === element);
  const file = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const chooseFile = async (value) => {
    const chooser = page.waitForEvent('filechooser');
    await activate(page.locator('#open'));
    return editAndReadPreview(page, async () => (await chooser).setFiles(value));
  };
  await chooseFile(file);
  const entry = page.getByRole('button',{name:'Vai a un’attività'});
  const menu = page.getByRole('dialog',{name:'Vai a un’attività'});
  const geometryTask = menu.getByRole('button',{name:'Modifica le quote del telaio'});
  const steeringTask = menu.getByRole('button',{name:'Controlla gli ingombri in sterzata'});
  const wheelTask = menu.getByRole('button',{name:'Configura le ruote'});
  await activate(entry);
  assert.equal(await focused(geometryTask),true);
  if (!mouse) {
    await page.keyboard.press('Tab');
    assert.equal(await focused(wheelTask),true);
  }
  await page.keyboard.press('Escape');
  assert.equal(await focused(entry),true);
  await activate(entry);
  await assertNoHorizontalOverflow(page);
  await menu.screenshot({path:path.join(artifacts,'bikecraft-ux-task-navigation.png')});
  await activate(geometryTask);
  await assertOpenPanel(page,'panel-geometry');
  assert.equal(await focused(page.getByLabel('Quote di riferimento anteriori')),true);

  await showPanel(page, 'panel-geometry');
  const reach = page.locator('#field-reach');
  const drawing = page.locator('#drawing');
  await reach.focus();
  const updated = await editAndReadPreview(page, () => reach.fill('403'));
  assert.ok(Math.abs(updated.ground_controls.reach - 403) < 1e-6);
  await activate(page.getByRole('button',{name:'Vai al disegno'}));
  assert.equal(await focused(drawing),true);
  await activate(page.locator('#view-more'));
  // The return command names the field it goes back to (#164).
  await activate(page.getByRole('button',{name:/^Torna al campo Reach/}));
  assert.equal(await focused(reach),true);
  assert.equal(await reach.inputValue(),'403');

  await reach.fill('');
  await reach.and(page.locator('[aria-invalid="true"]')).waitFor();
  await openPanel(page,'panel-project',mouse ? undefined : 'Enter');
  assert.equal(await reach.isVisible(),false);
  const recovery = page.locator('#geometry-recovery');
  await recovery.getByText(/Completa la quota evidenziata/).waitFor();
  await activate(entry);
  assert.equal(await steeringTask.isDisabled(),true);
  assert.equal(await menu.getByRole('button',{name:'Esporta disegno'}).isDisabled(),true);
  await page.keyboard.press('Escape');
  await activate(recovery.getByRole('button',{name:'Vai al campo da correggere'}));
  assert.equal(await focused(reach),true);
  await activate(recovery.getByRole('button',{name:'Ripristina quote valide'}));
  await recovery.waitFor({state:'hidden'});
  assert.equal(await focused(reach),true);
  assert.equal(await reach.inputValue(),'403');
  await editAndReadPreview(page,() => activate(page.locator('#undo-edit')));
  assert.notEqual(await reach.inputValue(),'403');
  await editAndReadPreview(page,() => activate(page.locator('#redo-edit')));
  assert.equal(await reach.inputValue(),'403');

  await activate(entry);
  await activate(wheelTask);
  await assertOpenPanel(page,'panel-wheels');
  assert.equal(await focused(page.locator('[data-select-wheel="rear"]')),true);
  if (mouse) {
    const tire = drawing.locator('[data-wheel="wheel.front"] [data-wheel-part="tire"] circle').first();
    await clickDrawingStroke(page,tire,'circle');
    await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  } else {
    await activate(page.locator('#panel-wheels').getByRole('button',{name:'Ruota anteriore',exact:true}));
  }
  const front = page.locator('[data-wheel-details="front"]');
  const height = front.getByLabel('Altezza gomma', {exact:true});
  const newHeight = Number(await height.inputValue()) + 1;
  const wheelChanged = await editAndReadPreview(page,() => height.fill(String(newHeight)));
  assert.equal(wheelChanged.document.wheels.front.tire_height_mm,newHeight);

  await activate(entry);
  await activate(steeringTask);
  const steering = page.getByRole('dialog',{name:'Studio della sterzata'});
  await steering.getByText('Posa a 0°.',{exact:true}).waitFor();
  assert.equal(await focused(steering.locator('#steering-angle')),true);
  await page.keyboard.press('Escape');
  assert.equal(await focused(page.getByRole('button',{name:'Studia la sterzata',exact:true})),true);

  await activate(entry);
  await activate(menu.getByRole('button',{name:'Esporta disegno'}));
  const exportDialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const [svg] = await Promise.all([page.waitForEvent('download'),activate(exportDialog.getByRole('button',{name:'Scarica SVG'}))]);
  assert.match(svg.suggestedFilename(),/\.svg$/);
  await activate(exportDialog.getByRole('button',{name:'Chiudi',exact:true}));
  await exportDialog.waitFor({state:'hidden'});
  await activate(page.locator('#view-more'));
  await activate(page.getByRole('button',{name:/^Torna al campo Altezza gomma/}));
  assert.equal(await focused(height),true);

  const [project] = await Promise.all([page.waitForEvent('download'),activate(page.locator('#save'))]);
  const reopened = await chooseFile(await project.path());
  assert.deepEqual(reopened.document,wheelChanged.document);
  await assertNoHorizontalOverflow(page);
}

async function exerciseProjectChecks(page) {
  const checks = page.locator('#project-checks');
  const summary = checks.locator('summary');
  const review = page.locator('#review-project-checks');
  assert.equal(await checks.isHidden(), true);
  assert.equal(await review.isHidden(), true);
  const fixture = path.join(__dirname, '../tests/fixtures/core_contract/v1/assembly_flat.json');
  const sample = JSON.parse(await fs.readFile(fixture, 'utf8'));
  sample.fenders = {rear:{fixed_inner_radius_mm:320}};
  sample.rack = {deck_height_mm:315};
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'checks.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(sample)),
  }));
  if (await page.locator('#panel-geometry').getAttribute('open') === null) {
    await openPanel(page, 'panel-geometry', 'Enter');
  }
  await assertOpenPanel(page, 'panel-geometry');
  assert.equal(await review.innerText(), 'Controlli da rivedere (3)');
  await review.press('Space');
  await assertOpenPanel(page, 'panel-project');
  assert.equal(await summary.evaluate(el => el === document.activeElement), true);
  assert.equal(await summary.innerText(), 'Controlli da rivedere (3)');
  await checks.getByRole('button', {name:'Diametro asse forcella da specificare'}).press('Enter');
  const axle = page.locator('#front-end-fork_axle_diameter_mm');
  assert.equal(await axle.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), loaded.document);
  await editAndReadPreview(page, () => axle.fill(String(sample.wheels.front.axle_diameter_mm)));
  await openPanel(page, 'panel-project', 'Enter');
  assert.equal(await summary.innerText(), 'Controlli da rivedere (2)');
  if (await checks.getAttribute('open') === null) await summary.press('Enter');
  await checks.getByRole('button', {name:'Sovrapposizione del portapacchi'}).press('Enter');
  assert.equal(await page.locator('#rack-open').evaluate(el => el === document.activeElement), true);
  await openPanel(page, 'panel-project', 'Enter');
  // The check gives the signed clearance and opens the rear mudguard editor on the
  // fixed radius that causes the overlap (#160).
  await checks.getByRole('button', {name:/^Sovrapposizione con la gomma \(Parafango posteriore\): luce [-−]33 mm$/}).press('Enter');
  const editor = page.locator('#fender-dialog');
  await editor.waitFor();
  const radius = editor.getByRole('spinbutton',{name:/Raggio interno fisso/});
  assert.equal(await radius.evaluate(el => el === document.activeElement), true);
  assert.match(await editor.locator('#fender-review').innerText(), /Raggio interno fisso/);
  await radius.fill('');
  const corrected = await editAndReadPreview(page, () => editor.getByRole('button', {name:'Salva parafango'}).press('Enter'));
  await openPanel(page, 'panel-project', 'Enter');
  assert.equal(await summary.innerText(), 'Controlli da rivedere (1)');
  assert.equal(await review.innerText(), 'Controlli da rivedere (1)');
  const saved = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await saved;
  const bytes = await fs.readFile(await file.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(), mimeType:'application/json', buffer:bytes,
  }));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), corrected.document);

  delete sample.fenders;
  delete sample.rack;
  sample.front_end.fork_axle_diameter_mm = sample.wheels.front.axle_diameter_mm;
  sample.wheels.rear.tire_height_mm = 100;
  const overlapping = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'rear-overlap.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(sample)),
  }));
  assert.ok(overlapping.controls.rear_wheel_gap < 0);
  await review.press('Enter');
  const rearOverlap = checks.getByRole('button', {name:/Sovrapposizione in vista laterale con la ruota posteriore/});
  await rearOverlap.press('Enter');
  const gap = page.locator('#field-rear_wheel_gap');
  assert.equal(await gap.evaluate(el => el === document.activeElement), true);
  await showGeometry(page);
  const cleared = await editAndReadPreview(page, () => page.locator('#field-chainstay').fill('480'));
  assert.ok(cleared.controls.rear_wheel_gap > 0);
  assert.equal(await review.isHidden(), true);
  assert.equal(await checks.isHidden(), true);

  const cages = structuredClone(cleared.document);
  cages.frame.geometry.seat_bend_offset = 20;
  cages.accessories = [
    {id:'single',count:1,equipment:'cage'},
    {id:'bent',count:2,equipment:'cage',tube:'seat_tube',clock_deg:-90,distance_mm:98},
    {id:'bare',count:1,equipment:'bosses',distance_mm:240},
  ];
  page.once('dialog', confirmation => confirmation.accept());
  const loadedCages = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'cage-checks.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(cages)),
  }));
  assert.deepEqual(loadedCages.accessories.mounts.map(mount => mount.equipment_status),
    ['incompatible','incompatible','bosses_only']);
  assert.equal(await review.innerText(), 'Controlli da rivedere (2)');
  await review.press('Space');
  const cageEditor = page.locator('#accessory-dialog');
  const single = page.locator('#accessory-list [data-mount="single"]');
  await checks.getByRole('button',{name:'La gabbia single richiede almeno due boss'}).press('Enter');
  assert.equal(await single.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), loadedCages.document);
  await single.press('Enter');
  await cageEditor.locator('[name=count]').selectOption('2');
  await editAndReadPreview(page, () => cageEditor.locator('#accessory-save').press('Enter'));
  await page.waitForFunction(() => document.activeElement?.dataset.mount === 'single');
  assert.equal(await review.innerText(), 'Controlli da rivedere (1)');

  await review.press('Enter');
  const bent = page.locator('#accessory-list [data-mount="bent"]');
  const bentWarning = checks.getByRole('button',{name:'Boss disallineati per la gabbia bent'});
  await bentWarning.focus();
  await editAndReadPreview(page, () => page.keyboard.press('Control+z'));
  assert.equal(await review.innerText(), 'Controlli da rivedere (2)');
  assert.equal(await bentWarning.evaluate(el => el === document.activeElement), true);
  await editAndReadPreview(page, () => page.keyboard.press('Control+Shift+z'));
  assert.equal(await review.innerText(), 'Controlli da rivedere (1)');
  assert.equal(await bentWarning.evaluate(el => el === document.activeElement), true);
  await editAndReadPreview(page, () => page.keyboard.press('Control+z'));
  await checks.getByRole('button',{name:'La gabbia single richiede almeno due boss'}).focus();
  await editAndReadPreview(page, () => page.keyboard.press('Control+Shift+z'));
  assert.equal(await summary.evaluate(el => el === document.activeElement), true);
  await bentWarning.press('Enter');
  assert.equal(await bent.evaluate(el => el === document.activeElement), true);
  await bent.press('Enter');
  await cageEditor.locator('[name=distance_mm]').fill('210');
  const correctedCages = await editAndReadPreview(page, () => cageEditor.locator('#accessory-save').press('Enter'));
  assert.deepEqual(correctedCages.accessories.mounts.map(mount => mount.equipment_status),
    ['aligned','aligned','bosses_only']);
  await page.waitForFunction(() => document.activeElement?.dataset.mount === 'bent');
  assert.equal(await review.isHidden(), true);
  await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  await review.press('Enter');
  await bentWarning.focus();
  const reapplied = await editAndReadPreview(page, () => page.keyboard.press('Control+Shift+z'));
  assert.deepEqual(reapplied.document, correctedCages.document);
  assert.equal(await review.isHidden(), true);
  assert.equal(await page.locator('#status').evaluate(el => el === document.activeElement), true);
  const correctedDownload = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const correctedFile = await correctedDownload;
  const correctedBytes = await fs.readFile(await correctedFile.path());
  const reopenedCages = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:correctedFile.suggestedFilename(), mimeType:'application/json', buffer:correctedBytes,
  }));
  assert.deepEqual(reopenedCages.document, correctedCages.document);
  assert.equal(await checks.isHidden(), true);

  const tyreFixture = await fs.readFile(path.join(__dirname, '../tests/fixtures/rear_clearance_assumed_29.json'));
  const tyreProject = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'tyre-clearance.json', mimeType:'application/json', buffer:tyreFixture,
  }));
  assert.deepEqual(tyreProject.project_review.findings
    .filter(({kind}) => kind === 'rear_member_tire_overlap').map(({subject}) => subject),
    ['chain_left','chain_drive','seat_left','seat_drive']);
  await review.press('Enter');
  const warning = checks.getByRole('button', {name:'Sovrapposizione di studio con lo pneumatico posteriore (Fodero basso lato trasmissione)'});
  await warning.press('Enter');
  const clearance = page.locator('#rear-clearance-details');
  assert.equal(await page.locator('#rear-member').inputValue(), 'chain_drive');
  assert.equal(await clearance.locator('summary').evaluate(el => el === document.activeElement), true);
  assert.equal(await clearance.locator('[data-status=overlap] dt').textContent(), 'Pneumatico posteriore');
  await openPanel(page, 'panel-wheels', 'Enter');
  await page.locator('[data-select-wheel=rear]').press('Enter');
  const tyreWidth = page.locator('[data-wheel-details=rear]').getByRole('spinbutton',{name:'Larghezza gomma',exact:true});
  const tyreCleared = await editAndReadPreview(page, () => tyreWidth.fill('30'));
  assert.equal(tyreCleared.project_review.findings.some(({kind}) => kind === 'rear_member_tire_overlap'), false);
  await review.press('Enter');
  assert.equal(await warning.isHidden(), true);
  await assertNoHorizontalOverflow(page);
}

async function exerciseProjectEnglish(page) {
  const switchLanguage = async value => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await switchLanguage('en');
  await openPanel(page,'panel-project','Enter');
  const name = 'Progetto officina ' + Date.now();
  await editAndReadPreview(page, () => page.getByRole('textbox',{name:'Project name'}).fill(name));
  const archiveEntry = page.getByRole('button',{name:'Project archive',exact:true});
  await archiveEntry.press('Enter');
  const archive = page.getByRole('dialog',{name:'Project archive'});
  const archiveStatus = archive.getByRole('status');
  await archiveStatus.filter({hasText:/Showing|archive is empty/}).waitFor();
  await archive.getByRole('button',{name:'Archive current revision'}).press('Enter');
  await archiveStatus.filter({hasText:'Revision archived.'}).waitFor();
  const query = archive.getByRole('searchbox',{name:'Search by name'});
  await query.fill(name);
  const [archiveResponse] = await Promise.all([
    page.waitForResponse(response => response.url().endsWith('/api/archive/list') && response.ok()),
    archive.getByRole('button',{name:'Search',exact:true}).press('Enter'),
  ]);
  await archiveStatus.filter({hasText:'Showing 1 revision.'}).waitFor();
  const saved = (await archiveResponse.json()).entries[0];
  const date = new Intl.DateTimeFormat('en', {dateStyle:'short', timeStyle:'short'}).format(new Date(saved.archived_at));
  const row = archive.getByRole('listitem').filter({hasText:name});
  assert.match(await row.locator('small').textContent(), /^Frame · /);
  assert.ok((await row.locator('small').textContent()).includes(date));
  await row.getByRole('button',{name:new RegExp('^Download JSON · ' + name)}).waitFor();
  await archive.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.equal(await archiveEntry.evaluate(element => element === document.activeElement),true);

  const templates = page.getByRole('dialog',{name:'Reusable templates'});
  await page.locator('#panel-project .advanced-controls:has(#open-project-templates) > summary').press('Enter');
  await page.getByRole('button',{name:'Reusable templates'}).press('Enter');
  const importTemplate = buffer => templates.getByLabel('Open a JSON template').setInputFiles({
    name:'shape.template.json',mimeType:'application/json',buffer:Buffer.from(buffer),
  });
  await importTemplate('{');
  await templates.getByRole('alert').filter({hasText:'The file is not valid JSON.'}).waitFor();
  await templates.getByText('Create a template from this project',{exact:true}).press('Enter');
  await templates.getByLabel('What would you like to save?').selectOption('geometry');
  const [file] = await Promise.all([page.waitForEvent('download'),
    templates.getByRole('button',{name:'Download template'}).press('Enter')]);
  await importTemplate(await fs.readFile(await file.path()));
  await templates.getByRole('status').filter({hasText:'Keeps the name, locks and components.'}).waitFor();
  await templates.getByRole('button',{name:'Close',exact:true}).press('Enter');

  await page.getByRole('button',{name:'Colours and decals',exact:true}).press('Enter');
  const appearance = page.getByRole('dialog',{name:'Colours and decals'});
  await appearance.getByRole('checkbox',{name:'Base frame colour'}).press('Space');
  await appearance.getByLabel('Base colour',{exact:true}).fill('#9c432f');
  await appearance.getByText('Text and logos',{exact:true}).press('Enter');
  await appearance.getByRole('button',{name:'Add text decal'}).press('Enter');
  await appearance.getByRole('textbox',{name:'Decal text'}).fill('Officina · prova');
  await appearance.getByRole('option',{name:'Down tube'}).waitFor({state:'attached'});
  await assertNoHorizontalOverflow(page);
  await appearance.screenshot({path:path.join(artifacts,'bikecraft-ux-project-english.png')});
  const painted = await editAndReadPreview(page, () =>
    appearance.getByRole('button',{name:'Apply finish'}).press('Enter'));
  assert.equal(painted.document.appearance.base,'#9c432f');
  assert.equal(painted.document.appearance.marks[0].art.text,'Officina · prova');

  await switchLanguage('it');
  await page.getByRole('button',{name:'Colori e decal',exact:true}).press('Enter');
  const italian = page.getByRole('dialog',{name:'Colori e decal'});
  assert.equal(await italian.getByRole('textbox',{name:'Testo decal'}).inputValue(),'Officina · prova');
  await page.keyboard.press('Escape');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),painted.document);
}

function pressTemplateApply(dialog) {
  return dialog.locator('#template-apply:enabled').press('Enter');
}

async function exerciseProjectTemplates(page) {
  const fixture = name => path.resolve(__dirname,'../tests/fixtures/core_contract/v1',name+'.json');
  const load = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture(name)));
  const road = await load('road');
  const entry = page.locator('#open-project-templates');
  const dialog = page.getByRole('dialog',{name:'Template riutilizzabili'});
  const open = async () => {
    if (await page.locator('#panel-project').getAttribute('open') === null) {
      await openPanel(page,'panel-project','Enter');
    }
    if (!await entry.isVisible()) await page.locator('#panel-project .advanced-controls:has(#open-project-templates) > summary').press('Enter');
    await entry.press('Enter');
  };
  await open();
  assert.equal(await dialog.locator(':focus').getAttribute('id'),'template-file');
  await dialog.getByText('Crea un template dal progetto',{exact:true}).press('Enter');
  const download = async kind => {
    await dialog.getByLabel('Che cosa vuoi salvare?').selectOption(kind);
    const [file] = await Promise.all([page.waitForEvent('download'),
      dialog.getByRole('button',{name:'Scarica template'}).press('Enter')]);
    return JSON.parse(await fs.readFile(await file.path(),'utf8'));
  };
  const geometry = await download('geometry');
  const project = await download('project');
  assert.equal(geometry.data.geometry.reach,road.effective_geometry.reach);
  assert.equal(geometry.data.geometry.name,undefined);
  await page.keyboard.press('Escape');
  assert.equal(await entry.evaluate(el=>el === document.activeElement),true);

  const assembly = await load('assembly_flat');
  await open();
  const importTemplate = data => dialog.locator('#template-file').setInputFiles({
    name:'bici.template.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  const apply = dialog.getByRole('button',{name:'Applica template'});
  await importTemplate({...geometry,template_version:2});
  await dialog.getByRole('alert').filter({hasText:'File template BikeCraft non valido'}).waitFor();
  assert.equal(await apply.isDisabled(),true);
  const incomplete = structuredClone(geometry);
  delete incomplete.data.geometry.reach;
  await importTemplate(incomplete);
  await pressTemplateApply(dialog);
  await dialog.getByRole('alert').filter({hasText:'tutte le quote'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),assembly.document);
  await importTemplate(geometry);
  await dialog.getByRole('status').filter({hasText:'Conserva nome, blocchi e componenti'}).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-project-templates-mobile.png')});
  const changed = await editAndReadPreview(page, () => pressTemplateApply(dialog));
  assert.equal(changed.effective_geometry.name,assembly.effective_geometry.name);
  assert.equal(changed.effective_geometry.reach,road.effective_geometry.reach);
  assert.deepEqual(changed.document.wheels,assembly.document.wheels);
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(undone.document,assembly.document);
  await editAndReadPreview(page, () => page.locator('[data-view="cockpit"]').press('Enter'));
  await open();
  await importTemplate(project);
  await dialog.getByRole('status').filter({hasText:'Sostituisce il progetto intero'}).waitFor();
  const replaced = await editAndReadPreview(page, () => pressTemplateApply(dialog));
  assert.deepEqual(replaced.document,road.document);
  assert.equal(await page.locator('[data-view="side"]').getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#field-name').inputValue(),road.effective_geometry.name);
}

async function exerciseRiderTemplate(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const read = async name => JSON.parse(await fs.readFile(path.join(root,`${name}.json`),'utf8'));
  const openProject = (name, document) => editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name,mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document)),
  }));
  const openTemplate = template => page.locator('#template-file').setInputFiles({
    name:'rider.template.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(template)),
  });
  const entry = page.locator('#open-project-templates');
  const dialog = page.getByRole('dialog',{name:'Template riutilizzabili'});
  const kind = dialog.getByLabel('Che cosa vuoi salvare?');
  const openDialog = async () => {
    if (!await page.locator('#panel-project[open]').count()) await openPanel(page,'panel-project','Enter');
    if (!await entry.isVisible()) await page.locator('#panel-project .advanced-controls:has(#open-project-templates) > summary').press('Enter');
    await entry.press('Enter');
    await dialog.waitFor();
  };
  const source = await read('assembly_drop');
  source.rider = {thigh_mm:475,torso_deg:46,
    foot_motion:{phase_a_deg:60,pitch_a_deg:-8,phase_b_deg:250,pitch_b_deg:12}};
  const original = await openProject('rider-source.json',source);
  await openDialog();
  await dialog.getByText('Crea un template dal progetto',{exact:true}).press('Enter');
  await kind.selectOption('rider');
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica template'}).press('Enter')]);
  const template = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.deepEqual(template,{template_version:1,kind:'rider',data:original.document.rider});
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-rider-template.png')});
  await page.keyboard.press('Escape');

  const target = await openProject('rider-target.json',await read('assembly_flat'));
  await openDialog();
  await openTemplate({...template,data:{...template.data,thigh_mm:50}});
  await pressTemplateApply(dialog);
  const error = dialog.getByRole('alert').filter({hasText:'Controlla misure del manichino'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),target.document);
  await openTemplate(template);
  await dialog.getByRole('status').filter({hasText:'Conserva telaio e componenti'}).waitFor();
  const mounted = await editAndReadPreview(page, () => pressTemplateApply(dialog));
  assert.deepEqual(mounted.document,{...target.document,rider:template.data});
  assert.equal(await entry.evaluate(node=>node===document.activeElement),true);
  assert.deepEqual((await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'))).document,target.document);
  assert.deepEqual((await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'))).document,mounted.document);

  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await openProject('rider-reopened.json',JSON.parse(await fs.readFile(await saved.path(),'utf8')));
  assert.deepEqual(reopened.document,mounted.document);
  await openDialog();
  await openTemplate({...template,data:null});
  await dialog.getByRole('status').filter({hasText:'Rimuove le impostazioni salvate del manichino'}).waitFor();
  const cleared = await editAndReadPreview(page, () => pressTemplateApply(dialog));
  assert.deepEqual(cleared.document,target.document);
  page.once('dialog', confirmation => confirmation.accept());
  const frame = await openProject('rider-clear.json',await read('road'));
  assert.equal(frame.document.assembly_version,undefined);
  await openDialog();
  await dialog.getByText('Crea un template dal progetto',{exact:true}).press('Enter');
  assert.equal(await kind.locator('option[value="rider"]').evaluate(option=>option.disabled),true);
  await page.keyboard.press('Escape');
}

async function exerciseSheetTemplate(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const load = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,name)));
  const sheet = page.getByRole('dialog',{name:'Tavola in scala'});
  const openSheet = async () => {
    await page.getByRole('button',{name:'Tavola in scala'}).press('Enter');
    await sheet.waitFor();
  };
  const entry = page.locator('#open-project-templates');
  const dialog = page.getByRole('dialog',{name:'Template riutilizzabili'});
  const openTemplates = async () => {
    if (!await page.locator('#panel-project[open]').count()) await openPanel(page,'panel-project','Enter');
    if (!await entry.isVisible()) await page.locator('#panel-project .advanced-controls:has(#open-project-templates) > summary').press('Enter');
    await entry.press('Enter');
    await dialog.waitFor();
  };
  const importFile = data => dialog.locator('#template-file').setInputFiles({
    name:'tavola.template.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  const prepare = async () => {
    await sheet.getByRole('button',{name:'Prepara tavola'}).press('Enter');
    await sheet.getByText('Anteprima tavola',{exact:true}).waitFor();
  };
  await load('road.json');
  await openSheet();
  await sheet.locator('#sheet-paper').selectOption('a3');
  await sheet.locator('#sheet-orientation').selectOption('portrait');
  await sheet.locator('#sheet-scale').fill('10');
  await sheet.locator('#sheet-units').selectOption('in');
  await sheet.getByText('Cartiglio e griglia',{exact:true}).press('Enter');
  await sheet.locator('#sheet-subtitle').fill('Officina A&B');
  await sheet.locator('#sheet-font').selectOption('mono');
  await sheet.locator('#sheet-language').selectOption('en');
  await sheet.locator('#sheet-grid').press('Space');
  await sheet.locator('#sheet-close').press('Enter');
  await openTemplates();
  await dialog.getByText('Crea un template dal progetto',{exact:true}).press('Enter');
  await dialog.getByLabel('Che cosa vuoi salvare?').selectOption('sheet');
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica template'}).press('Enter')]);
  const template = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.deepEqual(template,{template_version:1,kind:'sheet',data:{
    paper:'a3',orientation:'portrait',scale:10,units:'in',title:'',subtitle:'Officina A&B',
    grid:true,font:'mono',language:'en',
  }});
  await page.keyboard.press('Escape');

  const target = await load('assembly_flat.json');
  await openSheet();
  await sheet.locator('#sheet-paper').selectOption('a4');
  await sheet.locator('#sheet-close').press('Enter');
  await openTemplates();
  await importFile({...template,data:{...template.data,scale:0}});
  await pressTemplateApply(dialog);
  const error = dialog.getByRole('alert').filter({hasText:'template di tavola non valide'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  await page.keyboard.press('Escape');
  await openSheet();
  assert.equal(await sheet.locator('#sheet-paper').inputValue(),'a4');
  await sheet.locator('#sheet-close').press('Enter');

  await openTemplates();
  await importFile(template);
  await pressTemplateApply(dialog);
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node=>node===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),target.document);
  assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  await openSheet();
  assert.equal(await sheet.locator('#sheet-paper').inputValue(),'a3');
  assert.equal(await sheet.locator('#sheet-scale').inputValue(),'10');
  await prepare();
  const svg = sheet.locator('#sheet-preview > svg');
  assert.equal(await svg.getAttribute('aria-label'),'Technical drawing');
  assert.equal(await svg.getAttribute('width'),'297mm');
  assert.equal(await svg.locator(':scope > title').textContent(),target.effective_geometry.name);
  assert.match(await svg.textContent(),/Officina A&B/);
  await assertNoHorizontalOverflow(page);
  await sheet.screenshot({path:path.join(artifacts,'bikecraft-ux-sheet-template.png')});
  await sheet.locator('#sheet-close').press('Enter');
}

async function exerciseVisibilityTemplate(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const openProject = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,name)));
  const selectView = view => editAndReadPreview(page, () => page.locator(`[data-view="${view}"]`).press('Enter'));
  const parts = page.locator('#drawing-parts');
  const topTube = parts.getByRole('checkbox',{name:'Tubo orizzontale'});
  const rearMode = parts.getByLabel('Dettaglio posteriore');
  const frontMode = parts.getByLabel('Dettaglio anteriore');
  const rearSeparate = parts.getByRole('checkbox',{name:'Filtri separati per la pianta'});
  const cockpitSeparate = parts.getByRole('checkbox',{name:'Filtri separati per il cockpit'});
  const bar = parts.getByRole('checkbox',{name:'Manubrio',exact:true});
  const entry = page.locator('#open-project-templates');
  const dialog = page.getByRole('dialog',{name:'Template riutilizzabili'});
  const apply = dialog.getByRole('button',{name:'Applica template'});
  const openTemplates = async () => {
    if (!await page.locator('#panel-project[open]').count()) await openPanel(page,'panel-project','Enter');
    if (!await entry.isVisible()) await page.locator('#panel-project .advanced-controls:has(#open-project-templates) > summary').press('Enter');
    await entry.press('Enter');
    await dialog.waitFor();
  };
  const importFile = data => dialog.locator('#template-file').setInputFiles({
    name:'visibilita.template.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });

  await openProject('assembly_drop.json');
  await parts.locator(':scope > summary').press('Enter');
  await topTube.press('Space');
  await frontMode.press('s');
  await selectView('top');
  await rearSeparate.press('Space');
  await rearMode.press('g');
  await rearSeparate.press('Space');
  assert.equal(await rearMode.inputValue(),'complete');
  await selectView('cockpit');
  await cockpitSeparate.press('Space');
  await bar.press('Space');

  await openTemplates();
  await dialog.getByText('Crea un template dal progetto',{exact:true}).press('Enter');
  await dialog.getByLabel('Che cosa vuoi salvare?').selectOption('visibility');
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica template'}).press('Enter')]);
  const template = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.equal(template.template_version,1);
  assert.equal(template.kind,'visibility');
  assert.deepEqual(template.data.shared,{hidden:['top-tube'],wheels:{front:'tire'}});
  assert.deepEqual(template.data.top,{hidden:['top-tube'],wheels:{front:'tire',rear:'rim'},enabled:false});
  assert.deepEqual(template.data.cockpit,{hidden:['handlebar','top-tube'],wheels:{front:'tire'},enabled:true});
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-visibility-template.png')});
  await page.keyboard.press('Escape');

  const target = await openProject('assembly_flat.json');
  await selectView('side');
  assert.equal(await topTube.isChecked(),true);
  assert.equal(await frontMode.inputValue(),'complete');
  await openTemplates();
  const invalid = structuredClone(template);
  invalid.data.cockpit.wheels.rear = 'unknown';
  await importFile(invalid);
  await pressTemplateApply(dialog);
  const error = dialog.getByRole('alert').filter({hasText:'profilo di visibilità non valido'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  assert.equal(await apply.isDisabled(),true);
  assert.equal(await topTube.isChecked(),true);
  assert.equal(await frontMode.inputValue(),'complete');

  await importFile(template);
  await dialog.getByRole('status').filter({hasText:'Il progetto resta intatto'}).waitFor();
  await pressTemplateApply(dialog);
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node=>node===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),target.document);
  assert.equal(await page.locator('#undo-edit').isDisabled(),true);
  assert.equal(await topTube.isChecked(),false);
  assert.equal(await frontMode.inputValue(),'tire');
  await selectView('top');
  assert.equal(await rearSeparate.isChecked(),false);
  await rearSeparate.press('Space');
  assert.equal(await rearMode.inputValue(),'rim');
  await selectView('cockpit');
  assert.equal(await cockpitSeparate.isChecked(),true);
  assert.equal(await bar.isChecked(),false);

  await selectView('side');
  const [project] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  assert.deepEqual(JSON.parse(await fs.readFile(await project.path(),'utf8')),target.document);
  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const exportDialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const [svg] = await Promise.all([page.waitForEvent('download'),
    exportDialog.getByRole('button',{name:'Scarica SVG'}).press('Enter')]);
  assert.match(await fs.readFile(await svg.path(),'utf8'),/data-tube="top_tube"[^>]* display="none"/);
  await page.keyboard.press('Escape');
}

async function exerciseAppearance(page) {
  await openPanel(page,'panel-project','Enter');
  const entry = page.locator('#open-frame-appearance');
  if (!await entry.isVisible()) await page.locator('#panel-project .advanced-controls:has(#open-frame-appearance) > summary').press('Enter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Colori e decal'});
  assert.equal(await dialog.locator(':focus').getAttribute('id'),'appearance-base-on');
  await dialog.getByLabel('Colore base telaio').press('Space');
  await dialog.getByLabel('Colore base',{exact:true}).fill('#9c432f');
  await dialog.getByText('Scritte e loghi',{exact:true}).press('Enter');
  await dialog.getByRole('button',{name:'Aggiungi scritta'}).press('Enter');
  await dialog.getByLabel('Testo decal').fill('Studio & prova');
  const logo = data => dialog.locator('#appearance-import').setInputFiles({
    name:'logo.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data)),
  });
  await logo({polygons:[[[1,0],[0,-.4],[.4,.3]]]});
  await dialog.getByRole('alert').filter({hasText:'poligoni normalizzati'}).waitFor();
  await logo({polygons:[[[-.4,0],[0,-.4],[.4,.3]]]});
  await dialog.getByText('Logo decal-2',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-frame-appearance-mobile.png')});
  const painted = await editAndReadPreview(page, () =>
    dialog.getByRole('button',{name:'Applica livrea'}).press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el=>el === document.activeElement),true);
  assert.equal(painted.document.appearance.base,'#9c432f');
  assert.equal(painted.document.appearance.marks.length,2);
  assert.match(painted.svg,/Studio &amp; prova/);
  assert.equal(await page.locator('#drawing [data-artwork]').count(),2);
  const parts = page.locator('#drawing-parts');
  await parts.locator(':scope > summary').press('Enter');
  const oblique = parts.getByRole('checkbox',{name:'Tubo obliquo'});
  const decal = page.locator('#drawing [data-artwork-tube="down_tube"]');
  await oblique.press('Space');
  assert.equal(await decal.getAttribute('display'),'none');
  await oblique.press('Space');
  assert.equal(await decal.getAttribute('display'),null);
  await parts.locator(':scope > summary').press('Enter');
  if (page.viewportSize()?.width >= 1366) {
    await page.evaluate(() => window.scrollTo(0,0));
    await page.screenshot({path:path.join(artifacts,'frame-appearance-desktop.png')});
  }
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.document.appearance,undefined);
  const redone = await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(redone.document.appearance,painted.document.appearance);
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const bytes = await fs.readFile(await file.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(),mimeType:'application/json',buffer:bytes,
  }));
  assert.deepEqual(reopened.document.appearance,painted.document.appearance);
}

async function exercisePowerUnit(page, layout = 'mobile') {
  await openPanel(page,'panel-topology','Enter');
  const studyControls = page.locator('#frame-topology-advanced');
  if (!await studyControls.evaluate(details => details.open)) await studyControls.locator(':scope > summary').press('Enter');
  await page.getByText('Motore e gearbox',{exact:true}).press('Enter');
  await page.locator('#open-power-unit:visible:enabled').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio gruppo motore e batteria'});
  const plot = dialog.locator('#power-unit-plot');
  const solve = dialog.getByRole('button',{name:'Calcola ingombri'});
  const angle = dialog.getByRole('spinbutton', {name:'Rotazione gruppo (°)', exact:true});
  await plot.waitFor();
  const sequence = await page.evaluate(()=>window.__previewSequence);
  const neutral = await plot.locator('.housing').getAttribute('points');
  assert.equal(await plot.locator('.battery').count(),1);
  const placement = dialog.locator('#power-unit-placement');
  const summary = placement.locator('summary');
  const references = placement.locator('dl');
  const support = placement.locator('#power-unit-placement-battery');
  assert.equal(await placement.evaluate(el => el.open),false);
  await summary.press('Enter');
  assert.match(await references.innerText(),/Asse pedivelle \(riferimento astratto\)/);
  assert.match(await support.innerText(),/Obliquo, lato interno.*posizione.*distanza/);
  await angle.evaluate(el => {
    el.value = '30';
    el.dispatchEvent(new Event('input',{bubbles:true}));
  });
  assert.equal(await references.isVisible(),false);
  assert.match(await placement.innerText(),/Risultato precedente/);
  assert.equal(await summary.evaluate(el => el === document.activeElement),true);
  await solve.press('Enter');
  await dialog.locator('#power-unit-freshness').waitFor({state:'hidden'});
  assert.notEqual(await plot.locator('.housing').getAttribute('points'),neutral);
  await assertNoHorizontalOverflow(page);
  if (layout !== 'zoom200') await dialog.screenshot({path:path.join(artifacts,`bikecraft-ux-power-unit-${layout}.png`)});
  await dialog.getByText('Posizione e ingombro della batteria',{exact:true}).press('Enter');
  const mount = dialog.getByLabel('Supporto batteria');
  assert.equal(await placement.evaluate(el => el.open),true);
  await mount.selectOption('downtube_outer');
  await solve.press('Enter');
  await support.filter({hasText:'Obliquo, lato esterno'}).waitFor();
  if (layout !== 'zoom200') await placement.screenshot({path:path.join(artifacts,`bikecraft-ux-power-placement-${layout}.png`)});
  await mount.selectOption('rear_rack');
  await solve.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Configura un portapacchi'}).waitFor();
  assert.equal(await plot.locator('.battery').count(),1);
  await mount.selectOption('none');
  await solve.press('Enter');
  await plot.locator('.battery').waitFor({state:'detached'});
  await support.filter({hasText:'Senza batteria'}).waitFor();
  await dialog.getByText('Carica parametri e punti di attacco',{exact:true}).press('Enter');
  const config = {kind:'gearbox',battery_mount:'none',source:'Dima di prova',mount_pairs:[
    {unit_mm:[20,0,0],frame_mm:[20,0,0]}, {unit_mm:[-20,0,0],frame_mm:[-20,0,0]},
  ]};
  await dialog.getByLabel('Configurazione JSON').setInputFiles({
    name:'drive.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(config)),
  });
  await dialog.getByText('Punti dichiarati entro la tolleranza impostata.',{exact:true}).waitFor();
  assert.equal(await dialog.getByLabel('Tipo di gruppo').inputValue(),'gearbox');
  assert.match(await dialog.locator('#power-unit-source').innerText(),/Fonte dichiarata Dima di prova/);
  await dialog.getByText('Scostamenti dei punti',{exact:true}).press('Enter');
  assert.equal(await dialog.locator('#power-unit-mounts dd').count(),2);
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica parametri JSON'}).press('Enter')]);
  assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')).mount_pairs,config.mount_pairs);
  assert.equal(await page.evaluate(()=>window.__previewSequence),sequence);
  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>document.activeElement?.id==='open-power-unit');
}

async function exercisePowerUnitStudyDocument(page, label = "mobile") {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const rack = JSON.parse(await fs.readFile(fixture,'utf8'));
  rack.frame.geometry.name = 'Bici studio batteria';
  rack.rack = {deck_pitch_deg:12};
  const load = document => editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'bike.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document)),
  }));
  const rackBike = await load(rack);
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname,'../src/bikecraft/data/component_library.json')));
  const generic = registry.presets.find(preset=>preset.id==='generic-battery');
  const personal = {...generic,id:'battery-sample',revision:3,name:'Batteria campione',
    parameters:{battery_length_mm:288,battery_width_mm:82,battery_height_mm:94},
    evidence:Object.fromEntries(Object.keys(generic.evidence).map(key=>[key,
      {basis:'measured',reference:'Campione con calibro',note:''}]))};
  await openPanel(page,'panel-project','Enter');
  await page.locator('#open-component-library').press('Enter');
  const library = page.getByRole('dialog',{name:'Libreria parti'});
  await library.locator('#library-fields:enabled').waitFor();
  await library.locator('#library-family').selectOption('battery');
  assert.equal(await library.getByRole('button',{name:'Verifica applicazione'}).isDisabled(),true);
  assert.equal(await library.locator('#library-slot option').textContent(),'Usa questo preset nello studio motore e batteria.');
  await library.locator('#library-file-details summary').press('Enter');
  await library.locator('#library-file').setInputFiles({name:'batteries.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[personal]}))});
  await library.locator('#library-preset').selectOption(JSON.stringify([personal.id,personal.revision]));
  await library.locator('#close-component-library').press('Enter');
  await library.waitFor({state:'hidden'});
  const entry = page.locator('#open-power-unit');
  const dialog = page.getByRole('dialog',{name:'Studio gruppo motore e batteria'});
  async function open() {
    if (!await page.locator('#panel-topology[open].palette-front').count()) await openPanel(page,'panel-topology','Enter');
    await expand(page, '#frame-topology-advanced');
    await expand(page, 'details:has(> #open-power-unit)');
    await page.locator('#open-power-unit:visible:enabled').waitFor();
    await entry.press('Enter');
    await dialog.locator('#power-unit-plot').waitFor();
  }
  await open();
  const disclosure = dialog.getByText('Documento dello studio',{exact:true});
  const housing = dialog.getByText('Corpo e uscita',{exact:true});
  const housingPreset = dialog.getByText('Preset involucro',{exact:true});
  const save = dialog.getByRole('button',{name:'Salva studio motore e batteria'});
  const openFile = dialog.getByLabel('Apri studio motore e batteria');
  const mount = dialog.getByLabel('Supporto batteria');
  const angle = dialog.getByRole('spinbutton', {name:'Rotazione gruppo (°)', exact:true});
  const battery = dialog.locator('#power-unit-plot .battery');
  const importStudy = payload => openFile.setInputFiles({
    name:'power-study.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(payload)),
  });
  const saveStudy = async () => {
    const [file] = await Promise.all([page.waitForEvent('download'),save.press('Enter')]);
    assert.equal(file.suggestedFilename(),'bikecraft-power-unit-study.json');
    return JSON.parse(await fs.readFile(await file.path(),'utf8'));
  };
  assert.equal(await save.isHidden(),true);
  await disclosure.press('Space');
  await dialog.getByText('Posizione e ingombro della batteria',{exact:true}).press('Enter');
  await mount.selectOption('rear_rack');
  await angle.fill('-25');
  // Inspect the pending edit before blur can recalculate the study automatically.
  assert.equal(await save.isDisabled(),true);
  await dialog.getByRole('button',{name:'Calcola ingombri'}).press('Enter');
  await dialog.locator('#power-unit-freshness').waitFor({state:'hidden'});
  await dialog.locator('#power-unit-placement > summary').press('Enter');
  await dialog.locator('#power-unit-placement-battery').filter({hasText:'Piano del portapacchi (riferimento d’assieme)'}).waitFor();
  const before = await saveStudy();
  assert.equal('battery_preset' in before,false);
  await dialog.getByText('Preset batteria',{exact:true}).press('Space');
  const presetChoice = dialog.getByLabel('Batteria dalla libreria');
  await presetChoice.selectOption(JSON.stringify([personal.id,personal.revision]));
  const applyPreset = dialog.getByRole('button',{name:'Applica preset batteria'});
  await applyPreset.press('Enter');
  const bound = dialog.getByText('Preset applicato: Batteria campione, revisione 3.',{exact:true});
  await bound.waitFor();
  assert.equal(await housingPreset.isHidden(),true);
  await housing.press('Enter');
  await housingPreset.press('Space');
  const housingChoice = dialog.getByLabel('Involucro dalla libreria');
  await housingChoice.selectOption(JSON.stringify(['generic-power-housing',1]));
  await dialog.getByRole('button',{name:'Applica involucro'}).press('Enter');
  await dialog.getByText('Preset applicato: Involucro generico motore o cambio, revisione 1.',{exact:true}).waitFor();
  const originalPose = await battery.getAttribute('points');
  const saved = await saveStudy();
  assert.deepEqual(saved.configuration,{...before.configuration,...personal.parameters,...saved.housing_preset.parameters});
  assert.equal(saved.housing_preset.family,'power_housing');
  assert.deepEqual(saved.battery_preset,personal);
  assert.deepEqual(saved.document,rackBike.document);
  assert.equal(saved.study_document_version,1);
  assert.equal(saved.kind,'power_unit');
  assert.equal(saved.configuration.battery_mount,'rear_rack');
  assert.equal(saved.configuration.rotation_deg,-25);

  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>document.activeElement?.id==='open-power-unit');
  const road = JSON.parse(await fs.readFile(path.join(path.dirname(fixture),'road.json'),'utf8'));
  const current = await load(road);
  await open();
  await disclosure.press('Enter');
  const baselinePose = await battery.getAttribute('points');
  await importStudy({...saved,document:road});
  await dialog.getByRole('alert').filter({hasText:'Documento motore e batteria non valido'}).waitFor();
  assert.equal(await battery.getAttribute('points'),baselinePose);
  await importStudy(saved);
  await dialog.getByText('Bici dello studio caricato: Bici studio batteria.',{exact:true}).waitFor();
  assert.equal(await battery.getAttribute('points'),originalPose);
  assert.equal(await mount.inputValue(),'rear_rack');
  assert.equal(await angle.inputValue(),'-25');
  assert.deepEqual(await saveStudy(),saved);
  await housing.press('Enter');
  await dialog.getByLabel('Larghezza corpo (mm)').fill('119');
  await dialog.getByRole('button',{name:'Calcola ingombri'}).press('Enter');
  await dialog.locator('#power-unit-freshness').waitFor({state:'hidden'});
  const editedHousing = await saveStudy();
  assert.equal('housing_preset' in editedHousing, false);
  assert.deepEqual(editedHousing.battery_preset, personal);
  await dialog.getByText('Posizione e ingombro della batteria',{exact:true}).press('Enter');
  await dialog.getByText('Preset batteria',{exact:true}).press('Enter');
  await bound.waitFor();
  await dialog.getByLabel('Larghezza batteria (mm)').fill('83');
  assert.equal(await applyPreset.isDisabled(),true);
  await dialog.getByRole('button',{name:'Calcola ingombri'}).press('Enter');
  await bound.waitFor({state:'hidden'});
  assert.equal('battery_preset' in await saveStudy(),false);
  await mount.selectOption('none');
  await dialog.getByRole('button',{name:'Calcola ingombri'}).press('Enter');
  await battery.waitFor({state:'detached'});
  assert.equal(await applyPreset.isDisabled(),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current.document);
  await assertNoHorizontalOverflow(page);
  await save.scrollIntoViewIfNeeded();
  await page.screenshot({path:path.join(artifacts,`bikecraft-ux-power-study-${label}.png`),animations:"disabled"});
  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>document.activeElement?.id==='open-power-unit');
  await open();
  assert.equal(await mount.inputValue(),'downtube_inner');
  await page.keyboard.press('Escape');
}

async function captureConnectionReport(report, name, layout) {
  // Normal-scale captures supplement the layout assertions at native zoom.
  if (layout === 'zoom200') return;
  await report.screenshot({path: path.join(artifacts, name + '-' + layout + '.png')});
}

async function exerciseTandem(page) {
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('#panel-cockpit').getByText('Tandem',{exact:true}).press('Enter');
  const entry = page.locator('#open-tandem');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio tandem'});
  const solve = dialog.getByRole('button',{name:'Calcola tandem'});
  const plot = dialog.locator('#tandem-plot');
  const loop = dialog.locator('#tandem-timing');
  const drive = dialog.locator('#tandem-drive');
  const boom = dialog.getByRole('spinbutton', {name:'Distanza orizzontale movimenti (mm)', exact:true});
  await plot.waitFor();
  const previous = await loop.innerText();
  const initialDrive = await drive.innerText();
  const sequence = await page.evaluate(()=>window.__previewSequence);
  assert.equal(await plot.locator('.bb').count(),2);
  assert.equal(await plot.locator('.chain').count(),2);
  await boom.fill('0');
  assert.equal(await boom.evaluate(el=>el.validity.rangeUnderflow),true);
  assert.equal(await dialog.getByRole('button',{name:'Scarica parametri JSON'}).isDisabled(),true);
  await boom.fill('805');
  await solve.press('Enter');
  await dialog.locator('#tandem-freshness').waitFor({state:'hidden'});
  assert.notEqual(await loop.innerText(),previous);
  assert.equal(await drive.innerText(),initialDrive);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-tandem-mobile.png')});
  await dialog.getByText('Sincronizzazione e trasmissione finale',{exact:true}).press('Enter');
  const line = dialog.getByLabel('Linea sincronizzazione posteriore (mm)');
  await line.fill('49');
  await solve.press('Enter');
  await loop.filter({hasText:'Fuori piano di 4 mm'}).waitFor();
  assert.equal(await plot.locator('.chain.timing').count(),0);
  assert.equal(await plot.locator('.chain.final-drive').count(),1);
  await line.fill('45');
  await solve.press('Enter');
  await plot.locator('.chain.timing').waitFor();
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica parametri JSON'}).press('Enter')]);
  assert.equal(JSON.parse(await fs.readFile(await file.path(),'utf8')).boom_x_mm,805);
  assert.equal(await page.evaluate(()=>window.__previewSequence),sequence);
  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>document.activeElement?.id==='open-tandem');
}

async function exerciseTandemConnectivity(page, layout) {
  const fixture = name => path.resolve(__dirname,'../examples',name);
  const load = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture(name)));
  const supported = await load('tandem-reference-frame.json');
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('#panel-cockpit').getByText('Tandem',{exact:true}).press('Enter');
  const entry = page.locator('#open-tandem');
  const dialog = page.getByRole('dialog',{name:'Studio tandem'});
  const graph = dialog.locator('#tandem-connectivity');
  const summary = graph.locator(':scope > summary');
  const members = graph.locator('#tandem-connectivity-members');
  const status = graph.locator('#tandem-connectivity-state');
  await entry.press('Enter');
  await summary.waitFor();
  assert.equal(await graph.evaluate(el => el.open),false);
  await summary.press('Enter');
  await members.waitFor();
  assert.equal(await members.locator('dt').count(),8);
  assert.match(await members.innerText(),/Asse posteriore \(riferimento astratto\)/);
  assert.match(await members.innerText(),/Scatola movimento anteriore\s+Centro del movimento anteriore/);
  const boom = dialog.getByRole('spinbutton', {name:'Distanza orizzontale movimenti (mm)', exact:true});
  await boom.evaluate(el => {
    el.value = '0';
    el.dispatchEvent(new Event('input',{bubbles:true}));
  });
  assert.equal(await boom.evaluate(el => el.validity.rangeUnderflow),true);
  assert.equal(await summary.evaluate(el => el === document.activeElement),true);
  assert.equal(await members.isVisible(),false);
  assert.match(await status.innerText(),/Risultato precedente/);
  await boom.fill('805');
  await dialog.getByRole('button',{name:'Calcola tandem'}).press('Enter');
  await members.waitFor();
  assert.equal(await graph.evaluate(el => el.open),true);
  assert.equal(await members.locator('dt').count(),8);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1),true);
  await captureConnectionReport(graph, 'bikecraft-ux-tandem-connections', layout);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),supported.document);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-tandem');

  for (const [file, connected] of [
    [fixture('step-through-study.json'), true],
    [path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json'), false],
  ]) {
    const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(file));
    const panel = page.locator('#panel-cockpit');
    if (!await panel.evaluate(el => el.open)) await openPanel(page,'panel-cockpit','Enter');
    const group = entry.locator('..');
    if (!await group.evaluate(el => el.open)) await group.locator('summary').press('Enter');
    await entry.waitFor();
    await page.waitForFunction(() => !document.getElementById('open-tandem').disabled);
    await entry.press('Enter');
    await summary.waitFor();
    assert.equal(await graph.evaluate(el => el.open),false);
    await summary.press('Space');
    if (connected) {
      await members.waitFor();
      assert.equal(await members.locator('dt').count(),8);
    } else {
      await status.filter({hasText:'Questo profilo si risolve senza un grafo nominale.'}).waitFor();
      assert.equal(await members.isVisible(),false);
    }
    assert.equal(await summary.evaluate(el => el === document.activeElement),true);
    assert.equal(await dialog.locator('#tandem-plot .bb').count(),2);
    await assertNoHorizontalOverflow(page);
    assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),loaded.document);
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => document.activeElement?.id === 'open-tandem');
  }
}

async function exerciseBeamRearSupport(page) {
  const road=path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(road));
  await showGeometry(page);
  await editAndReadPreview(page,()=>page.locator('#field-reach').fill('400'));
  const current=await page.evaluate(()=>window.__lastPreview.document);
  const undo=await page.locator('#undo-edit').isEnabled();
  const fixture=JSON.parse(await fs.readFile(path.resolve(__dirname,'../examples/beam-rear-support-study.json'),'utf8'));
  await openPanel(page,'panel-tubes','Enter');
  const topology=page.locator('#panel-topology');
  if (!await topology.evaluate(el=>el.open)) await topology.locator(':scope > summary').press('Enter');
  await expand(page, '#frame-topology-advanced');
  await page.locator('#open-beam-study').press('Enter');
  const dialog=page.locator('#beam-study-dialog'),input=dialog.locator('#beam-study-file');
  const invalid=structuredClone(fixture);invalid.rear_support.axle_diameter_mm=12;
  await input.setInputFiles({name:'invalid.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(invalid))});
  await dialog.locator('#beam-study-error').filter({hasText:'Documento beam non valido'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-result').waitFor();
  assert.equal(await dialog.locator('#beam-study-bodies > li').count(),11);
  assert.match(await dialog.locator('#beam-study-axle-title').innerText(),/solido nominale/);
  assert.match(await dialog.locator('#beam-study-scope').innerText(),/non sono verificati/i);
  assert.equal(await dialog.locator('#beam-study-connection-list > li').count(),4);
  assert.match(await dialog.locator('#beam-study-rear-connections').innerText(),/saldatura non sono verificati/);
  const old=JSON.parse(await fs.readFile(path.resolve(__dirname,'../examples/explicit-beam-study.json'),'utf8'));
  await input.setInputFiles({name:'abstract.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(old))});
  await dialog.locator('#beam-study-axle-title').filter({hasText:'datum astratto'}).waitFor();
  assert.equal(await dialog.locator('#beam-study-bodies > li').count(),8);
  assert.equal(await dialog.locator('#beam-study-rear-connections').isHidden(),true);
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-axle-title').filter({hasText:'solido nominale'}).waitFor();
  let sent;
  await page.route('**/api/beam-build',async route=>{sent=route.request().postDataJSON();
    if (process.env.BIKECRAFT_BEAM_REAR_REAL==='1') await route.continue();
    else await route.fulfill({json:{body_count:11,download:{native:'/download/mock_token/native',step:'/download/mock_token/step'}}});
  },{times:1});
  await dialog.locator('#beam-study-build').press('Enter');
  await dialog.locator('#beam-study-downloads').waitFor({state:'visible',timeout:300000});
  assert.deepEqual(sent.study,fixture);
  if (process.env.BIKECRAFT_BEAM_REAR_REAL==='1') {
    for (const kind of ['native','step']) {
      const href=await dialog.locator('#beam-study-'+kind).getAttribute('href');
      const response=await page.request.get(new URL(href,studioUrl).href);
      assert.equal(response.status(),200);assert.ok((await response.body()).length>100);
    }
  }
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  assert.equal(await page.locator('#undo-edit').isEnabled(),undo);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth),true);
  await dialog.locator('#beam-study-close').press('Enter');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'open-beam-study');
  const previous=await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.notDeepEqual(previous.document,current);
  const redone=await editAndReadPreview(page,()=>page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(redone.document,current);
}

async function exerciseBeamStudyDocument(page) {
  const road=path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(road));
  await showGeometry(page);
  await editAndReadPreview(page,()=>page.locator('#field-reach').fill('400'));
  const current=await page.evaluate(()=>window.__lastPreview.document);
  const undo=await page.locator('#undo-edit').isEnabled();
  const fixture=JSON.parse(await fs.readFile(path.resolve(__dirname,'../examples/explicit-beam-study.json'),'utf8'));
  await openPanel(page,'panel-tubes','Enter');
  const topology=page.locator('#panel-topology');
  if (!await topology.evaluate(el=>el.open)) await topology.locator(':scope > summary').press('Enter');
  await expand(page, '#frame-topology-advanced');
  await page.locator('#open-beam-study').press('Enter');
  const dialog=page.locator('#beam-study-dialog'), input=dialog.locator('#beam-study-file');
  assert.equal(await input.evaluate(el=>document.activeElement===el),true);
  await input.setInputFiles({name:'bad.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await dialog.locator('#beam-study-error').filter({hasText:'Documento beam non valido'}).waitFor();
  await page.route('**/api/beam-document',route=>route.fulfill({status:503,json:{error:'offline'}}),{times:1});
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-error').filter({hasText:'Validazione non disponibile'}).waitFor();
  let releaseFocus,startedFocus; const focusStarted=new Promise(resolve=>{startedFocus=resolve}),focusHeld=new Promise(resolve=>{releaseFocus=resolve});
  await page.route('**/api/beam-document',async route=>{startedFocus();await focusHeld;await route.continue();},{times:1});
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await focusStarted; await dialog.locator('#beam-study-close').focus(); releaseFocus();
  await dialog.locator('#beam-study-result').waitFor();
  assert.equal(await dialog.locator('#beam-study-close').evaluate(el=>document.activeElement===el),true);
  let release,started; const begun=new Promise(resolve=>{started=resolve}),held=new Promise(resolve=>{release=resolve});
  await page.route('**/api/beam-document',async route=>{started();await held;await route.continue();},{times:1});
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await begun; await dialog.locator('#beam-study-close').press('Enter'); await dialog.waitFor({state:'hidden'});
  assert.equal(await page.evaluate(()=>document.activeElement.id),'open-beam-study');
  await page.locator('#open-beam-study').press('Enter');
  const response=page.waitForResponse(r=>r.url().endsWith('/api/beam-document')); release();await response;
  assert.equal(await dialog.locator('#beam-study-result').isHidden(),true);
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-result').waitFor();
  assert.equal(await dialog.locator('#beam-study-bodies > li').count(),8);
  assert.match(await dialog.locator('#beam-study-axle').innerText(),/X .* mm.*Y .* mm.*Z .* mm/);
  assert.match(await dialog.innerText(),/datum non rappresenta un asse fisico/);
  await page.route('**/api/beam-build',route=>route.fulfill({status:409,json:{code:'core_mismatch',error:'version'}}),{times:1});
  await dialog.locator('#beam-study-build').press('Enter');
  await dialog.locator('#beam-study-error').filter({hasText:'Ricarica Studio'}).waitFor();
  await page.route('**/api/beam-build',route=>route.fulfill({status:503,json:{error:'offline'}}),{times:1});
  await dialog.locator('#beam-study-build').press('Enter');
  await dialog.locator('#beam-study-error').filter({hasText:'Generazione non riuscita'}).waitFor();
  let finishBuild,startedBuild; const buildStarted=new Promise(resolve=>{startedBuild=resolve}),buildHeld=new Promise(resolve=>{finishBuild=resolve});
  await page.route('**/api/beam-build',async route=>{startedBuild();await buildHeld;
    await route.fulfill({json:{body_count:8,download:{native:'/download/old_token/native',step:'/download/old_token/step'}}});},{times:1});
  await dialog.locator('#beam-study-build').press('Enter'); await buildStarted;
  await dialog.locator('#beam-study-progress').filter({hasText:'Generazione CAD locale in corso'}).waitFor();
  await dialog.locator('#beam-study-close').press('Enter'); await dialog.waitFor({state:'hidden'});
  await page.locator('#open-beam-study').press('Enter');
  const oldBuild=page.waitForResponse(r=>r.url().endsWith('/api/beam-build'));finishBuild();await oldBuild;
  assert.equal(await dialog.locator('#beam-study-result').isHidden(),true);
  assert.equal(await dialog.locator('#beam-study-downloads').isHidden(),true);
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-result').waitFor();
  let sent;
  await page.route('**/api/beam-build',async route=>{sent=route.request().postDataJSON();
    if (process.env.BIKECRAFT_BEAM_REAL_JOB==='1') await route.continue();
    else await route.fulfill({json:{body_count:8,download:{native:'/download/mock_token/native',step:'/download/mock_token/step'}}});
  },{times:1});
  await dialog.locator('#beam-study-build').press('Enter');
  await dialog.locator('#beam-study-downloads').waitFor({state:'visible',timeout:300000});
  assert.deepEqual(sent.study,fixture);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  assert.equal(await page.locator('#undo-edit').isEnabled(),undo);
  if (process.env.BIKECRAFT_BEAM_REAL_JOB==='1') {
    for (const kind of ['native','step']) {
      const href=await dialog.locator('#beam-study-'+kind).getAttribute('href');
      const response=await page.request.get(new URL(href,studioUrl).href);
      assert.equal(response.status(),200); assert.ok((await response.body()).length>100);
    }
  }
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth),true);
  await dialog.locator('#beam-study-close').press('Enter');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'open-beam-study');
  const previous=await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.notDeepEqual(previous.document,current);
  const redone=await editAndReadPreview(page,()=>page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(redone.document,current);
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await page.locator('#open-beam-study').press('Enter');
  await input.setInputFiles({name:'beam.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#beam-study-result').waitFor();
  assert.match(await dialog.innerText(),/Rear axle: abstract datum/);
  assert.match(await dialog.innerText(),/No standard seat tube, seatpost, dropout/);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  await dialog.locator('#beam-study-close').press('Enter');
}

function expectedStudyWithSeatInset(fixture) {
  const expected = structuredClone(fixture);
  expected.document.geometry.seat_joint_inset ??= 40;
  expected.document.evidence.seat_joint_inset ??= {
    basis: 'assumed', note: 'Demonstration default; not a measured dimension.', reference: null,
  };
  return expected;
}

async function exerciseTandemStudyDocument(page) {
  const road = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  const fixture = JSON.parse(await fs.readFile(path.resolve(__dirname,'../examples/tandem-study-document.json'),'utf8'));
  const expected = expectedStudyWithSeatInset(fixture);
  await showGeometry(page);
  await editAndReadPreview(page, () => page.locator('#field-reach').fill('400'));
  const current = await page.evaluate(() => window.__lastPreview.document);
  const undo = await page.locator('#undo-edit').isEnabled();
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('#panel-cockpit').getByText('Tandem',{exact:true}).press('Enter');
  await page.locator('#open-tandem').press('Enter');
  const dialog=page.locator('#tandem-dialog');
  await dialog.locator('#tandem-plot').waitFor();
  await dialog.locator('#tandem-study-details > summary').press('Enter');
  const input=dialog.locator('#tandem-study-file');
  await input.setInputFiles({name:'bad.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await dialog.locator('#tandem-error').filter({hasText:'Documento tandem non valido'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  await page.route('**/api/tandem-document', route=>route.fulfill({status:503,json:{error:'offline'}}),{times:1});
  await input.setInputFiles({name:'tandem.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#tandem-error').filter({hasText:'Validazione del documento non disponibile'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  let release, started;
  const begun = new Promise(resolve=>{started=resolve}), held = new Promise(resolve=>{release=resolve});
  await page.route('**/api/tandem-document', async route=>{started(); await held; await route.continue();},{times:1});
  await input.setInputFiles({name:'tandem.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await begun;
  await dialog.locator('#tandem-close').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#open-tandem').press('Enter');
  await dialog.locator('#tandem-plot').waitFor();
  const response = page.waitForResponse(r=>r.url().endsWith('/api/tandem-document'));
  release(); await response;
  assert.match(await dialog.locator('#tandem-study-source').textContent(),/progetto corrente/);
  if (!await dialog.locator('#tandem-study-details').evaluate(el=>el.open)) await dialog.locator('#tandem-study-details > summary').press('Enter');
  await input.setInputFiles({name:'tandem.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#tandem-study-source').filter({hasText:'Telaio dello studio caricato'}).waitFor();
  assert.equal(await dialog.getByRole('spinbutton', {name:'Distanza orizzontale movimenti (mm)', exact:true}).inputValue(),'805');
  assert.equal(await dialog.locator('#tandem-error').innerText(),'');
  const [file]=await Promise.all([page.waitForEvent('download'),dialog.locator('#tandem-study-save').press('Enter')]);
  assert.equal(file.suggestedFilename(),'bikecraft-tandem-study.json');
  assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')),expected);
  await assertNoHorizontalOverflow(page);
  let payload;
  await page.route('**/api/build/start',async route=>{
    payload=route.request().postDataJSON();
    if (process.env.BIKECRAFT_TANDEM_REAL_JOB === '1') await route.continue();
    else await route.fulfill({json:{job_id:'a'.repeat(32),status:'complete',input_sha256:'b'.repeat(64),attempt:1,error:null,update_eligible:false,study:payload.study,body_count:11,download:{native:'/fake-native',step:'/fake-step',manifest:'/fake-manifest'}}});
  },{times:1});
  await dialog.locator('#tandem-build').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await revealBuildResults(page);
  await page.locator('#build-revision').filter({hasText:'Tandem'}).waitFor();
  assert.deepEqual(payload.document,expected.document);
  assert.deepEqual(payload.study.configuration,fixture.configuration);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  assert.equal(await page.locator('#undo-edit').isEnabled(),undo);
  assert.notDeepEqual(payload.document,current);
  assert.equal(await page.locator('#build-artifact-state').getAttribute('data-stale'),'true');
  const previous = await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.notDeepEqual(previous.document,current);
  const restored = await editAndReadPreview(page,()=>page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(restored.document,current);
}

async function exerciseBakfietsStudyDocument(page) {
  const road = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  const physical = process.argv.includes('--bakfiets-bucket-only');
  const fixture = JSON.parse(await fs.readFile(path.resolve(__dirname,physical ? '../examples/bakfiets-bucket-study-document.json' : '../examples/bakfiets-study-document.json'),'utf8'));
  const expected = expectedStudyWithSeatInset(fixture);
  await showGeometry(page);
  await editAndReadPreview(page, () => page.locator('#field-reach').fill('400'));
  const current = await page.evaluate(() => window.__lastPreview.document);
  const undo = await page.locator('#undo-edit').isEnabled();
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('details:has(> #open-bakfiets) > summary').press('Enter');
  await page.locator('#open-bakfiets').press('Enter');
  const dialog=page.locator('#bakfiets-dialog');
  await dialog.locator('#bakfiets-plot').waitFor();
  await dialog.locator('#bakfiets-study-details > summary').press('Enter');
  const input=dialog.locator('#bakfiets-study-file');
  await input.setInputFiles({name:'bad.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await dialog.locator('#bakfiets-error').filter({hasText:'Documento cargo non valido'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  await page.route('**/api/bakfiets-document', route=>route.fulfill({status:503,json:{error:'offline'}}),{times:1});
  await input.setInputFiles({name:'cargo.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#bakfiets-error').filter({hasText:'Validazione del documento non disponibile'}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  let release, started;
  const begun = new Promise(resolve=>{started=resolve}), held = new Promise(resolve=>{release=resolve});
  await page.route('**/api/bakfiets-document', async route=>{started(); await held; await route.continue();},{times:1});
  await input.setInputFiles({name:'cargo.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await begun;
  await dialog.locator('#bakfiets-close').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#open-bakfiets').press('Enter');
  await dialog.locator('#bakfiets-plot').waitFor();
  const response = page.waitForResponse(r=>r.url().endsWith('/api/bakfiets-document'));
  release(); await response;
  assert.match(await dialog.locator('#bakfiets-study-source').textContent(),/progetto corrente/);
  if (!await dialog.locator('#bakfiets-study-details').evaluate(el=>el.open)) await dialog.locator('#bakfiets-study-details > summary').press('Enter');
  await input.setInputFiles({name:'cargo.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))});
  await dialog.locator('#bakfiets-study-source').filter({hasText:'Telaio dello studio caricato'}).waitFor();
  assert.equal(await dialog.locator('#bakfiets-angle').inputValue(),'32');
  await dialog.locator('#bakfiets-connectivity > summary').press('Enter');
  assert.equal(await dialog.locator('#bakfiets-connectivity-members dt').count(),4);
  if (physical) assert.match(await dialog.locator('#bakfiets-bucket-profile').innerText(), /cassone aperto nominale.*5 mm/);
  assert.equal(await dialog.locator('#bakfiets-error').innerText(),'');
  const [file]=await Promise.all([page.waitForEvent('download'),dialog.locator('#bakfiets-study-save').press('Enter')]);
  assert.equal(file.suggestedFilename(),'bikecraft-cargo-study.json');
  assert.deepEqual(JSON.parse(await fs.readFile(await file.path(),'utf8')),expected);
  await assertNoHorizontalOverflow(page);
  let payload;
  await page.route('**/api/build/start',async route=>{
    payload=route.request().postDataJSON();
    if (process.env.BIKECRAFT_CARGO_REAL_JOB === '1') await route.continue();
    else await route.fulfill({json:{job_id:'a'.repeat(32),status:'complete',input_sha256:'b'.repeat(64),attempt:1,error:null,update_eligible:false,study:payload.study,body_count:16,download:{native:'/fake-native',step:'/fake-step',manifest:'/fake-manifest'}}});
  },{times:1});
  await dialog.locator('#bakfiets-build').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await revealBuildResults(page);
  await page.locator('#build-revision').filter({hasText:'Cargo a passo lungo'}).waitFor();
  assert.deepEqual(payload.document,expected.document);
  assert.deepEqual(payload.study.configuration,fixture.configuration);
  assert.equal(payload.study.handlebar_deg,32);
  if (physical) assert.equal(payload.study.bucket_wall_mm,5);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current);
  assert.equal(await page.locator('#undo-edit').isEnabled(),undo);
  assert.notDeepEqual(payload.document,current);
  assert.equal(await page.locator('#build-artifact-state').getAttribute('data-stale'),'true');
  const previous = await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.notDeepEqual(previous.document,current);
  const restored = await editAndReadPreview(page,()=>page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(restored.document,current);
}

async function exerciseBakfiets(page, layout = 'mobile') {
  await openPanel(page,'panel-cockpit','Enter');
  const entry = page.locator('#open-bakfiets');
  const details = page.locator('details:has(> #open-bakfiets) > summary');
  await details.press('Enter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio cargo a passo lungo'});
  const angle = dialog.getByLabel('Angolo manubrio (°)',{exact:true});
  const plot = dialog.locator('#bakfiets-plot');
  const solve = dialog.getByRole('button',{name:'Calcola posa'});
  const save = dialog.getByRole('button',{name:'Scarica parametri JSON'});
  await dialog.getByText('Posa risolta.',{exact:true}).waitFor();
  const before = await page.evaluate(() => window.__previewSequence);
  assert.equal(await dialog.locator('#bakfiets-fork-angle').innerText(),'0°');
  assert.equal(await plot.getAttribute('aria-label'),'Pianta della cinematica cargo');
  const neutral = await plot.locator('.tie-rod').getAttribute('points');
  const connections = dialog.locator('#bakfiets-connectivity');
  const summary = connections.locator('summary');
  const members = connections.locator('#bakfiets-connectivity-members');
  assert.equal(await connections.evaluate(el => el.open),false);
  await summary.press('Enter');
  await members.waitFor();
  assert.equal(await members.locator('dt').count(),4);
  assert.match(await members.innerText(),/Tubo di collegamento superiore.*Sommità del canotto intermedio.*Sommità del canotto anteriore/s);
  const fixedGraph = await members.innerText();
  assert.equal(await summary.evaluate(el => el === document.activeElement),true);
  // Invalidate the result without shifting focus to the input.
  await angle.evaluate(el => {
    el.value = '71';
    el.dispatchEvent(new Event('input',{bubbles:true}));
  });
  assert.equal(await members.isVisible(),false);
  assert.match(await connections.innerText(),/Risultato precedente/);
  assert.equal(await summary.evaluate(el => el === document.activeElement),true);
  await summary.press('Space');
  assert.equal(await connections.evaluate(el => el.open),false);
  await summary.press('Space');
  assert.equal(await angle.evaluate(el=>el.validity.rangeOverflow),true);
  assert.equal(await save.isDisabled(),true);
  await angle.fill('30');
  await solve.press('Enter');
  await dialog.getByText('Posa risolta.',{exact:true}).waitFor();
  assert.notEqual(await dialog.locator('#bakfiets-fork-angle').innerText(),'0°');
  assert.notEqual(await plot.locator('.tie-rod').getAttribute('points'),neutral);
  assert.equal(await members.innerText(),fixedGraph);
  assert.equal(await connections.evaluate(el => el.open),true);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1),true);
  await dialog.screenshot({path:path.join(artifacts,`bikecraft-ux-bakfiets-${layout}.png`)});
  await captureConnectionReport(connections, 'bikecraft-ux-bakfiets-connections', layout);
  await dialog.getByLabel('Vista dello studio').selectOption('side');
  assert.equal(await plot.getAttribute('aria-label'),'Profilo laterale dello studio cargo');
  assert.equal(await plot.locator('.ground').count(),1);
  const [download] = await Promise.all([page.waitForEvent('download'),save.press('Enter')]);
  const config = JSON.parse(await fs.readFile(await download.path(),'utf8'));
  assert.equal(config.front_offset_x_mm,720);
  assert.equal(config.fork_arm_mm,75);
  await dialog.getByText('Forcella, tirante e cassone',{exact:true}).press('Enter');
  await dialog.getByLabel('Leva manubrio (mm)').fill('150');
  await dialog.getByLabel('Leva forcella (mm)').fill('25');
  await angle.fill('65');
  await solve.press('Enter');
  await dialog.getByText(/Posa irraggiungibile/).waitFor();
  assert.equal(await plot.locator('.tie-rod').count(),0);
  assert.equal(await members.innerText(),fixedGraph);
  await dialog.getByLabel('Leva manubrio (mm)').fill('75');
  await dialog.getByLabel('Leva forcella (mm)').fill('75');
  await angle.fill('20');
  await solve.press('Enter');
  await dialog.getByText('Posa risolta.',{exact:true}).waitFor();
  assert.equal(await page.evaluate(() => window.__previewSequence),before);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-bakfiets');
}

async function exerciseFreecadStudyExports(page, layout) {
  const fixture = name => path.resolve(__dirname,'../examples',name);
  const load = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture(name)));
  const original = await load('tandem-reference-frame.json');
  async function open(kind, group) {
    if (!await page.locator('#panel-cockpit').evaluate(el => el.open)) await openPanel(page,'panel-cockpit','Enter');
    const entry = page.locator(`#open-${kind}`);
    if (!await entry.isVisible()) await page.locator('#panel-cockpit').getByText(group,{exact:true}).press('Enter');
    await entry.press('Enter');
    const dialog = page.locator(`#${kind}-dialog`);
    await dialog.locator(`#${kind}-plot`).waitFor();
    return dialog;
  }
  const calls = [];
  const stepCalls = [];
  let respond;
  await page.route('**/api/freecad-build', async route => {
    calls.push(route.request().postDataJSON());
    await respond(route);
  });
  await page.route('**/api/step-build', route => {
    stepCalls.push(route.request().postDataJSON());
    return route.fulfill({json:{download:'/download/study-step-test/freecad', profile:'frame',
      ocp_version:'7.9.3', solid_count:9, document_sha256:'d'.repeat(64), sha256:'a'.repeat(64)}});
  });
  await page.route('**/download/study-test/freecad', route => route.fulfill({
    headers:{'content-disposition':'attachment; filename="model.FCStd"'},
    body:'mock FCStd',
  }));
  await page.route('**/download/study-step-test/freecad', route => route.fulfill({
    headers:{'content-disposition':'attachment; filename="model.step"'},
    body:'ISO-10303-21; mock',
  }));
  await page.locator('#build').press('Enter');
  const main = page.locator('#build-dialog');
  await main.waitFor();
  // The dialog identifies the two separate backends for FCStd and STEP.
  for (const name of ['SolidCraft', 'FreeCAD · FCStd', 'STEP']) await main.getByRole('heading',{name,exact:true}).waitFor();
  await main.locator('[data-l10n="build.dialog.step"]').filter({hasText:/Crea direttamente uno STEP.*OCP/}).waitFor();
  assert.equal(await main.locator('button:visible').evaluateAll(buttons => buttons.every(button => button.getBoundingClientRect().height >= 24)),true);
  assert.equal(await page.evaluate(() => document.activeElement?.id),'build-solidcraft');
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,`bikecraft-ux-build-dialog-${layout}.png`)});
  const mainFcstd = main.getByRole('button',{name:'Crea FCStd'});
  const mainStepAction = main.getByRole('button',{name:'Crea STEP'});
  assert.equal(await main.locator('#freecad-download').isVisible(),false);
  const mainResult = {
    download:'/download/study-test/freecad', profile:'frame', freecad_version:'1.1.4',
    document_sha256:'d'.repeat(64), sha256:'a'.repeat(64),
  };
  respond = route => route.fulfill({status:503,json:{code:'freecad_unavailable',error:'unavailable'}});
  await mainFcstd.press('Enter');
  await main.getByRole('alert').filter({hasText:'FreeCAD non disponibile'}).waitFor();
  respond = route => route.fulfill({json:mainResult});
  await mainFcstd.press('Enter');
  await main.getByRole('link',{name:'Scarica FCStd'}).waitFor();
  assert.equal(await main.getByRole('alert').isVisible(),false);
  assert.equal('format' in calls.at(-1),false);
  await mainStepAction.press('Enter');
  const mainStep = main.getByRole('link',{name:'Scarica STEP'});
  await mainStep.waitFor();
  assert.deepEqual(stepCalls.at(-1),calls.at(-1));
  assert.deepEqual(stepCalls.at(-1).document,original.document);
  const [mainFile] = await Promise.all([page.waitForEvent('download'),mainStep.press('Enter')]);
  assert.equal(mainFile.suggestedFilename(),'model.step');
  await main.getByRole('button',{name:'Chiudi'}).press('Enter');
  await main.waitFor({state:'hidden'});
  assert.equal(await page.evaluate(() => document.activeElement?.id),'build');
  for (const [kind, group, profile, caption] of [
    ['bakfiets','Cinematica del rinvio · studio','nominal-long-john-v1','studio cargo a passo lungo'],
    ['tandem','Tandem','nominal-planar-tandem-v1','studio tandem'],
  ]) {
    const dialog = await open(kind, group);
    const detail = dialog.locator(`#${kind}-freecad`);
    const summary = detail.locator('summary');
    const action = detail.getByRole('button',{name:'Genera file FreeCAD'});
    const status = detail.getByRole('status');
    const download = detail.getByRole('link',{name:'Scarica FCStd'});
    const solve = dialog.getByRole('button',{name:kind === 'tandem' ? 'Calcola tandem' : 'Calcola posa'});
    const input = kind === 'tandem' ? dialog.getByRole('spinbutton', {name:'Distanza orizzontale movimenti (mm)', exact:true})
      : dialog.locator('#bakfiets-angle');
    const completed = {
      download:'/download/study-test/freecad', profile, freecad_version:'1.1.4',
      document_sha256:'d'.repeat(64), sha256:'a'.repeat(64),
    };
    assert.equal(await detail.evaluate(el => el.open),false);
    await summary.press('Space');
    respond = route => route.fulfill({status:503,json:{code:'freecad_unavailable',error:'unavailable'}});
    await action.press('Enter');
    await detail.getByRole('alert').filter({hasText:'FreeCAD non disponibile'}).waitFor();
    assert.equal(await action.evaluate(el => el === document.activeElement),true);
    respond = route => route.fulfill({json:completed});
    await action.press('Enter');
    await download.waitFor();
    assert.match(await status.innerText(),new RegExp(caption));
    if (layout !== 'zoom200') await detail.screenshot({path:path.join(artifacts,`bikecraft-ux-${kind}-freecad-${layout}.png`)});
    const payload = calls.at(-1);
    assert.deepEqual(Object.keys(payload).sort(),['core','document']);
    assert.equal(payload.core.contract_version,1);
    assert.equal(payload.document.kind,kind);
    assert.equal(payload.document.study_document_version,1);
    assert.equal(payload.document.document.geometry.name,original.document.geometry.name);
    if (kind === 'bakfiets') assert.equal(payload.document.handlebar_deg,0);
    const [file] = await Promise.all([page.waitForEvent('download'),download.press('Enter')]);
    assert.equal(file.suggestedFilename(),'model.FCStd');
    assert.equal(await fs.readFile(await file.path(),'utf8'),'mock FCStd');
    const format = detail.getByLabel('Formato');
    assert.equal(await format.inputValue(),'fcstd');
    await format.selectOption('step');
    assert.equal(await download.isVisible(),false);
    await Promise.all([page.waitForResponse('**/api/step-build'),action.press('Enter')]);
    const stepDownload = detail.getByRole('link',{name:'Scarica STEP'});
    await stepDownload.waitFor();
    assert.deepEqual(stepCalls.at(-1),payload);
    const [stepFile] = await Promise.all([page.waitForEvent('download'),stepDownload.press('Enter')]);
    assert.equal(stepFile.suggestedFilename(),'model.step');
    assert.match(await fs.readFile(await stepFile.path(),'utf8'),/^ISO-10303-21;/);
    await format.selectOption('fcstd');
    await download.waitFor();
    assert.equal(await download.getAttribute('href'),completed.download);

    // A new calculation after editing must discard a late artifact.
    let release;
    const held = new Promise(resolve => { release = resolve; });
    respond = async route => { await held; await route.fulfill({json:completed}); };
    await Promise.all([page.waitForRequest('**/api/freecad-build'),action.press('Enter')]);
    await status.filter({hasText:'Generazione FreeCAD in corso'}).waitFor();
    assert.equal(await action.getAttribute('aria-disabled'),'true');
    assert.equal(await action.evaluate(el => el === document.activeElement),true);
    await input.evaluate((el, value) => {
      el.value = value;
      el.dispatchEvent(new Event('input',{bubbles:true}));
    }, kind === 'tandem' ? '805' : '15');
    assert.equal(await action.isDisabled(),true);
    assert.equal(await summary.evaluate(el => el === document.activeElement),true);
    const late = page.waitForResponse(response => response.url().endsWith('/api/freecad-build'));
    release();
    await late;
    await solve.press('Enter');
    await detail.locator('button:enabled').waitFor();
    assert.equal(await download.isVisible(),false);
    assert.equal(await status.innerText(),'');
    assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);
    await assertNoHorizontalOverflow(page);

    const heldAfterClose = new Promise(resolve => { release = resolve; });
    respond = async route => { await heldAfterClose; await route.fulfill({json:completed}); };
    await Promise.all([page.waitForRequest('**/api/freecad-build'),action.press('Enter')]);
    await page.keyboard.press('Escape');
    await dialog.waitFor({state:'hidden'});
    const afterClose = page.waitForResponse(response => response.url().endsWith('/api/freecad-build'));
    release();
    await afterClose;
    await open(kind, group);
    assert.equal(await detail.evaluate(el => el.open),false);
    await summary.press('Enter');
    assert.equal(await download.isVisible(),false);
    if (kind === 'bakfiets') {
      await dialog.locator('#bakfiets-study-details > summary').press('Enter');
      await dialog.locator('#bakfiets-study-file').setInputFiles(fixture('bakfiets-bucket-study-document.json'));
      await dialog.locator('#bakfiets-bucket-profile').filter({hasText:'cassone aperto nominale'}).waitFor();
      respond = route => route.fulfill({json:{...completed,profile:'nominal-long-john-bucket-v1'}});
      await action.press('Enter');
      await download.waitFor();
      assert.equal(calls.at(-1).document.bucket_wall_mm,5);
    }
    await page.keyboard.press('Escape');
  }
  await load('step-through-study.json');
  const tandem = await open('tandem','Tandem');
  await tandem.locator('#tandem-freecad > summary').press('Enter');
  assert.equal(await tandem.locator('#tandem-freecad-build').isEnabled(),true);
  await page.keyboard.press('Escape');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json')));
  for (const [kind, group] of [['bakfiets','Cinematica del rinvio · studio'],['tandem','Tandem']]) {
    const dialog = await open(kind, group);
    await dialog.locator(`#${kind}-freecad > summary`).press('Enter');
    assert.equal(await dialog.locator(`#${kind}-freecad-build`).isDisabled(),true);
    await page.keyboard.press('Escape');
  }
  assert.equal(calls.length,11);
  assert.equal(stepCalls.length,3);
}

async function exerciseSpecialCadJobs(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const startPath = '**/api/build/start';
  const pending = [];
  await page.route(startPath, async route => {
    const request = route.request().postDataJSON();
    pending.push(request);
    const cargo = request.study.kind === 'bakfiets';
    await route.fulfill({json:{
      job_id:cargo ? 'b'.repeat(32) : 'a'.repeat(32), status:'complete',
      input_sha256:'a'.repeat(64), attempt:1, error:null, update_eligible:false,
      study:request.study, body_count:cargo ? 16 : 11,
      download:{native:'/fake-study-native', step:'/fake-study-step', manifest:'/fake-study-manifest'},
    }});
  });
  try {
    await openPanel(page,'panel-cockpit','Enter');
    for (const [kind, title, entryName, count] of [
      ['tandem','Studio tandem','Tandem',11],
      ['bakfiets','Studio cargo a passo lungo','Cargo a passo lungo',16],
    ]) {
      const entry = page.locator('#open-' + kind);
      const summary = entry.locator('xpath=../summary');
      if (await entry.isHidden()) await summary.press('Space');
      await entry.press('Enter');
      const dialog = page.getByRole('dialog',{name:title});
      const build = dialog.getByRole('button',{name:'Genera CAD di studio'});
      await page.waitForFunction(id => !document.querySelector(id).disabled, '#' + kind + '-build');
      if (kind === 'bakfiets') {
        await dialog.locator('#bakfiets-angle').fill('30');
        assert.equal(await build.isDisabled(),true);
        await dialog.locator('#bakfiets-calculate').press('Enter');
        await page.waitForFunction(() => !document.querySelector('#bakfiets-build').disabled);
      }
      await assertNoHorizontalOverflow(page);
      await build.press('Enter');
      await dialog.waitFor({state:'hidden'});
      await page.locator('#build-revision').filter({hasText:new RegExp(entryName + '.*' + count)}).waitFor({state:'attached'});
      assert.equal(await page.locator('#build-status').evaluate(node => node === document.activeElement),true);
      assert.equal(await page.locator('#step').getAttribute('href'),'/fake-study-step');
      const request = pending.at(-1);
      assert.deepEqual(request.document, loaded.document);
      assert.equal(request.study.kind,kind);
      assert.ok(Object.keys(request.study.configuration).length > 4);
      if (kind === 'bakfiets') assert.equal(request.study.handlebar_deg,30);
    }
    assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), loaded.document);
    const assembly = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
    await editAndReadPreview(page, () => page.locator('#file').setInputFiles(assembly));
    if (await page.locator('#panel-cockpit').getAttribute('open') === null) await openPanel(page,'panel-cockpit','Enter');
    const entry = page.locator('#open-bakfiets');
    if (await entry.isHidden()) await entry.locator('xpath=../summary').press('Enter');
    await entry.press('Enter');
    await page.locator('#bakfiets-build-frame-only').waitFor();
    assert.equal(await page.locator('#bakfiets-build').isDisabled(),true);
    await page.keyboard.press('Escape');
    assert.equal(pending.length,2);
  } finally {
    await page.unroute(startPath);
  }
}

async function exerciseSpecialStudiesEnglish(page) {
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await page.reload();
  await waitUntilReady(page);
  const before = await page.evaluate(() => structuredClone(window.__lastPreview.document));
  await openPanel(page, 'panel-cockpit', 'Enter');
  await page.locator('#panel-cockpit').getByText('Steering linkage kinematics study', {exact:true}).press('Enter');
  await page.locator('#open-bakfiets').press('Enter');
  const cargo = page.getByRole('dialog', {name:'Long-wheelbase cargo study'});
  await cargo.getByText('Pose solved.', {exact:true}).waitFor();
  assert.equal(await cargo.locator('#bakfiets-plot').getAttribute('aria-label'), 'Cargo steering top view');
  await cargo.getByText('Fork, tie rod and box', {exact:true}).press('Enter');
  await cargo.getByLabel('Handlebar lever (mm)').fill('150');
  await cargo.getByLabel('Fork lever (mm)').fill('25');
  await cargo.getByRole('spinbutton', {name:'Handlebar angle (°)', exact:true}).fill('65');
  await cargo.getByRole('button', {name:'Calculate pose'}).press('Enter');
  await cargo.getByText(/Pose unreachable/).waitFor();
  await cargo.getByLabel('Handlebar lever (mm)').fill('75');
  await cargo.getByLabel('Fork lever (mm)').fill('75');
  await cargo.getByRole('spinbutton', {name:'Handlebar angle (°)', exact:true}).fill('20');
  await cargo.getByRole('button', {name:'Calculate pose'}).press('Enter');
  await cargo.getByText('Pose solved.', {exact:true}).waitFor();
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-bakfiets');
  await page.locator('#panel-cockpit').getByText('Tandem', {exact:true}).press('Enter');
  await page.locator('#open-tandem').press('Enter');
  const tandem = page.getByRole('dialog', {name:'Tandem study'});
  await tandem.locator('#tandem-plot').waitFor();
  await tandem.getByText('Timing and final drive', {exact:true}).press('Enter');
  const chainline = tandem.getByLabel('Rear timing chainline (mm)');
  await chainline.fill('49');
  await tandem.getByRole('button', {name:'Calculate tandem'}).press('Enter');
  await tandem.locator('#tandem-timing').filter({hasText:'Out of plane by 4 mm'}).waitFor();
  await chainline.fill('45');
  await tandem.getByRole('button', {name:'Calculate tandem'}).press('Enter');
  await tandem.locator('#tandem-plot .chain.timing').waitFor();
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-tandem');
  await openPanel(page, 'panel-topology', 'Enter');
  const studyControls = page.locator('#frame-topology-advanced');
  if (!await studyControls.evaluate(details => details.open)) await studyControls.locator(':scope > summary').press('Enter');
  await page.getByText('Motor and gearbox', {exact:true}).press('Enter');
  await page.locator('#open-power-unit:visible:enabled').press('Enter');
  const power = page.getByRole('dialog', {name:'Motor and battery study'});
  await power.locator('#power-unit-plot').waitFor();
  await power.getByText('Battery position and envelope', {exact:true}).press('Enter');
  const mount = power.getByLabel('Battery mount');
  await mount.selectOption('rear_rack');
  await power.getByRole('button', {name:'Calculate envelopes'}).press('Enter');
  await power.getByRole('alert').filter({hasText:'Configure a rear rack'}).waitFor();
  await mount.selectOption('none');
  await power.getByRole('button', {name:'Calculate envelopes'}).press('Enter');
  await power.locator('#power-unit-plot .battery').waitFor({state:'detached'});
  await assertNoHorizontalOverflow(page);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-power-unit');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), before);
}

async function exerciseLean(page) {
  const ground = page.locator('#ground-metrics');
  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await ground.locator('summary').press('Enter');
  const entry = page.locator('#open-lean');
  const dialog = page.getByRole('dialog', {name: 'Inclinazione e luce a terra'});
  await page.locator('#view-more').press('Enter');
  await entry.press('Enter');
  await dialog.getByText('Posa a 0°.', {exact: true}).waitFor();
  await dialog.getByRole('button', {name: 'Configura trasmissione'}).press('Enter');
  await assertOpenPanel(page, 'panel-drivetrain');
  const mount = page.locator('#attach-drivetrain');
  assert.equal(await mount.evaluate((button) => button === document.activeElement), true);
  const mounted = await editAndReadPreview(page, () => addDefaultDrivetrain(page));

  await page.locator('#view-more').press('Enter');
  await entry.press('Enter');
  const angle = dialog.getByLabel('Angolo di inclinazione (°)', {exact: true});
  await dialog.getByText(/Primo contatto · Pedale destro/).waitFor();
  assert.equal(await angle.evaluate((input) => input === document.activeElement), true);
  await angle.fill('81');
  await dialog.getByText('Scegli un angolo da 0° a 80°.').waitFor();
  assert.equal(await angle.getAttribute('aria-invalid'), 'true');
  await angle.fill('20');
  await dialog.getByText('Posa a 20°.', {exact: true}).waitFor();
  await dialog.getByLabel('Lato interno').selectOption('left');
  await dialog.getByText(/Primo contatto · Pedale sinistro/).waitFor();
  await dialog.getByRole('button', {name: 'Vai al primo contatto'}).press('Enter');
  await dialog.getByText(/Contatto con il suolo/).waitFor();
  assert.equal(await angle.evaluate((input) => input === document.activeElement), true);
  assert.equal(await dialog.locator('[data-lean-part="pedal_left"]').isVisible(), true);
  await dialog.getByLabel('Posa delle pedivelle').selectOption('current');
  await dialog.locator('#lean-status').filter({hasText: /^Posa a [\d,]+°\.$/}).waitFor();
  await angle.fill('75');
  await dialog.getByText(/Posa a 75°/).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path: path.join(artifacts, 'bikecraft-ux-lean-mobile.png')});
  await angle.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await page.locator('#view-more').evaluate((button) => button === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), mounted.document);
}

async function exerciseDriveSizing(page) {
  await openPanel(page, 'panel-drivetrain', 'Enter');
  const mounted = await editAndReadPreview(page, () => mountDrivetrain(page));
  const panel = page.locator('#drive-sizing');
  assert.equal(await panel.getAttribute('open'), null);
  await panel.locator(':scope > summary').press('Enter');
  const output = page.locator('#drive-sizing-result');
  assert.match(await output.innerText(), /40 × 36 denti/);
  const extra = page.getByLabel('Coppie di maglie aggiuntive', {exact: true});
  const noExtra = await editAndReadPreview(page, () => extra.fill('0'));
  assert.equal(noExtra.drivetrain.metrics.sizing.links, mounted.drivetrain.metrics.sizing.links - 2);
  const mode = page.getByLabel('Tipo di trasmissione per il calcolo', {exact: true});
  const belt = await editAndReadPreview(page, () => mode.selectOption('belt'));
  assert.equal(belt.drivetrain.metrics.sizing.status, 'not_coplanar');
  assert.match(await output.innerText(), /Allinea le linee/);
  assert.equal(await extra.isVisible(), false);
  const counts = page.locator('#drive-sizing-teeth');
  await counts.fill('110, 110');
  await page.locator('#drive-sizing-teeth[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(), /numeri interi distinti/);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await counts.inputValue(), '');

  await page.locator('#drive-grid .drive-dimensions > summary').press('Enter');
  await editAndReadPreview(page, () => page.locator('#drivetrain-chainrings-0-chainline_mm').fill('54'));
  const aligned = await editAndReadPreview(page, () => selectGear(page, 'cassette', 1));
  assert.equal(aligned.drivetrain.metrics.sizing.status, 'estimate');
  assert.equal(aligned.drivetrain.metrics.sizing.candidate_basis, 'theoretical');
  const supplied = await editAndReadPreview(page, () => counts.fill('104, 110'));
  assert.equal(supplied.drivetrain.metrics.sizing.candidate_basis, 'supplied');
  assert.deepEqual(supplied.drivetrain.metrics.sizing.candidates.map(({teeth}) => teeth), [104, 110]);
  assert.match(await page.locator('#drive-sizing-candidates').innerText(), /interasse/);
  await assertNoHorizontalOverflow(page);
  await panel.screenshot({path: path.join(artifacts, 'bikecraft-ux-drive-sizing-mobile.png')});

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.deepEqual(JSON.parse(bytes).drivetrain.sizing.belt_teeth, [104, 110]);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.drivetrain.metrics.sizing, supplied.drivetrain.metrics.sizing);
}

async function exerciseRearDerailleur(page) {
  await openPanel(page, 'panel-drivetrain', 'Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  const panel = page.locator('#drivetrain-rear-derailleur');
  assert.equal(await panel.getAttribute('open'), null);
  const select = page.getByRole('button', {name: 'Cambio posteriore', exact: true});
  await select.press('Space');
  assert.equal(await select.getAttribute('aria-pressed'), 'true');
  assert.equal(await panel.locator(':scope > summary').evaluate((summary) => document.activeElement === summary), true);
  const type = page.getByLabel('Deragliatore nel progetto', {exact: true});
  const added = await editAndReadPreview(page, () => type.selectOption('study'));
  const route = page.locator('#drawing [data-drivetrain-part="chain_route"]');
  assert.equal(added.drivetrain.rear_derailleur.route.status, 'resolved');
  assert.equal(await route.count(), 1);

  const cage = page.getByLabel('Interasse pulegge (mm)', {exact: true});
  const overlap = await editAndReadPreview(page, () => cage.fill('25'));
  assert.equal(overlap.drivetrain.rear_derailleur.route.status, 'overlapping_pitch_circles');
  assert.equal(await route.count(), 0);
  assert.match(await page.locator('#rear-derailleur-route').innerText(), /sovrapposti/);
  const revised = await editAndReadPreview(page, () => cage.fill('85'));
  assert.equal(revised.drivetrain.rear_derailleur.cage_length_mm, 85);

  const advanced = panel.getByText('Posizione e denti delle pulegge', {exact: true});
  await advanced.press('Enter');
  const teeth = page.getByLabel('Denti puleggia superiore', {exact: true});
  await teeth.fill('11.5');
  await page.locator('#rear-derailleur-guide_teeth[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await cage.inputValue(), '85');
  await panel.locator(':scope > summary').press('Enter'); // Collapse the detail; selecting from the drawing must reopen it.
  assert.equal(await panel.getAttribute('open'), null);
  await closeOpenPanels(page);
  await clickDrawingPart(page, '[data-drivetrain-part="derailleur_guide"] circle');
  await page.locator('#drawing-tube-card[data-component="rear-derailleur"] [data-open-part]').press('Enter');
  assert.equal(await select.getAttribute('aria-pressed'), 'true');
  assert.equal(await cage.inputValue(), '85');
  const shifted = await editAndReadPreview(page, () => selectGear(page, 'cassette', 9));
  assert.match(await page.locator('#rear-derailleur-metrics').innerText(), /Pignone 36 denti/);
  assert.notDeepEqual(shifted.drivetrain.rear_derailleur.guide_center_mm, revised.drivetrain.rear_derailleur.guide_center_mm);
  await assertNoHorizontalOverflow(page);
  await panel.screenshot({path: path.join(artifacts, 'bikecraft-ux-rear-derailleur-mobile.png')});

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.equal(JSON.parse(bytes).drivetrain.rear_derailleur.cage_length_mm, 85);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.drivetrain.rear_derailleur, shifted.drivetrain.rear_derailleur);
  await openPanel(page, 'panel-drivetrain', 'Enter');
  await select.press('Space');
  const removed = await editAndReadPreview(page, () => type.selectOption('none'));
  assert.equal(removed.drivetrain.rear_derailleur, undefined);
  assert.equal(await route.count(), 0);
}

async function exerciseFrontDerailleur(page) {
  await openPanel(page, 'panel-drivetrain', 'Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  const panel = page.locator('#drivetrain-front-derailleur');
  assert.equal(await panel.getAttribute('open'), null);
  const select = page.getByRole('button', {name: 'Cambio anteriore', exact: true});
  await select.press('Space');
  assert.equal(await select.getAttribute('aria-pressed'), 'true');
  assert.equal(await panel.locator(':scope > summary').evaluate((summary) => document.activeElement === summary), true);

  const family = page.getByLabel('Tipo di attacco anteriore', {exact: true});
  const height = page.getByLabel('Altezza attacco dal BB (mm)', {exact: true});
  const spacing = page.getByLabel('Interasse verticale degli appoggi (mm)', {exact: true});
  const front = (result) => result.drivetrain.front_derailleur;
  const mounts = page.locator('#drawing [data-drivetrain-part^="front_derailleur_direct_"]');
  await editAndReadPreview(page, () => family.selectOption('direct'));
  await editAndReadPreview(page, () => spacing.fill('26'));
  assert.equal(await mounts.count(), 2);
  const clamp = await editAndReadPreview(page, () => family.selectOption('clamp'));
  assert.equal(front(clamp).mount.clamp_diameter_mm, 28.6);
  assert.equal(await spacing.isVisible(), false);
  await editAndReadPreview(page, () => height.fill('70'));
  await editAndReadPreview(page, () => family.selectOption('direct'));
  assert.equal(await spacing.inputValue(), '26');

  await panel.getByText('Posa e dimensioni della gabbia', {exact: true}).press('Enter');
  const width = page.getByLabel('Larghezza interna gabbia (mm)', {exact: true});
  await width.fill('0');
  await page.locator('#front-derailleur-cage_width_mm[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await width.inputValue(), '12');
  const swing = page.getByLabel('Movimento fra corone', {exact: true});
  const lateral = await editAndReadPreview(page, () => swing.selectOption('lateral'));
  const shifted = await editAndReadPreview(page, () => selectGear(page, 'chainrings', 1));
  assert.deepEqual(front(lateral).mount, front(shifted).mount);
  assert.ok(front(shifted).active_pitch_gap_mm > front(lateral).active_pitch_gap_mm);
  assert.match(await page.locator('#front-derailleur-cage-status').innerText(), /Corona 24 denti/);

  const visibility = page.getByLabel('Gabbia anteriore', {exact: true});
  const hidden = await editAndReadPreview(page, () => visibility.selectOption('hide'));
  assert.equal(front(hidden).cage_status, 'hidden');
  assert.equal(await mounts.count(), 2);
  assert.equal(await page.locator('#drawing [data-drivetrain-part="front_derailleur_outer"]').count(), 0);
  assert.equal(await width.isVisible(), false);
  await panel.locator(':scope > summary').press('Enter'); // Collapse the detail; selecting from the drawing must reopen it.
  await closeOpenPanels(page);
  await clickDrawingPart(page, '[data-drivetrain-part^="front_derailleur_direct_"] polygon');
  await page.locator('#drawing-tube-card[data-component="front-derailleur"] .tube-actions > button[data-open-part]').press('Enter');
  assert.equal(await select.getAttribute('aria-pressed'), 'true');
  assert.equal(await visibility.inputValue(), 'hide');
  await assertNoHorizontalOverflow(page);
  await panel.screenshot({path: path.join(artifacts, 'bikecraft-ux-front-derailleur-mobile.png')});

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.equal(JSON.parse(bytes).drivetrain.front_derailleur.show_cage, false);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(front(reopened), front(hidden));
}

async function exerciseDiscBrakes(page) {
  await openPanel(page, 'panel-brakes', 'Enter');
  const panel = page.locator('#brake-panel');
  if (!await page.locator('#brake-front').evaluate(el => el.open)) await page.locator('#brake-front > summary').press('Enter');
  const front = page.locator('#brake-toggle-front');
  const added = await editAndReadPreview(page, () => front.press('Enter'));
  assert.equal(added.brakes.sides.front.bolt_spacing_mm, 70);
  assert.equal(added.document.brakes.rear, null);
  const rotor = page.locator('#brake-front').getByLabel('Diametro disco (mm)', {exact: true});
  await editAndReadPreview(page, () => rotor.fill('180'));
  const mount = page.locator('#brake-front').getByLabel('Tipo attacco', {exact: true});
  const selected = await editAndReadPreview(page, () => mount.selectOption('post_mount'));
  assert.equal(selected.brakes.sides.front.bolt_spacing_mm, 74);
  assert.equal(selected.brakes.primitives.find((part) => part.id === 'front_rotor').outer_radius_mm, 90);
  await rotor.fill('250');
  await page.locator('#brake-front-rotor_diameter_mm[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await rotor.inputValue(), '180');
  await page.locator('#brake-rear > summary').press('Enter');
  assert.equal(await rotor.isVisible(), false);
  const both = await editAndReadPreview(page, () => page.locator('#brake-toggle-rear').press('Enter'));
  assert.equal(both.brakes.sides.rear.bolt_spacing_mm, 34);
  assert.equal(await page.locator('#brake-rear-mount_family option[value="flat_thru"]').count(), 0);
  await assertNoHorizontalOverflow(page);

  await openPanel(page, 'panel-project', 'Enter');
  const rotorOutline = page.locator('[data-brake-part="front_rotor"] circle').first();
  await clickDrawingStroke(page, rotorOutline, 'circle');
  await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
  await assertOpenPanel(page, 'panel-brakes');
  assert.equal(await rotor.inputValue(), '180');
  await panel.screenshot({path: path.join(artifacts, 'bikecraft-ux-disc-brakes-mobile.png')});
  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.equal(JSON.parse(bytes).brakes.front.rotor_diameter_mm, 180);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.document.brakes, both.document.brakes);
  await openPanel(page, 'panel-brakes', 'Enter');
  if (await page.locator('#brake-front').getAttribute('open') === null) {
    await page.locator('#brake-front > summary').press('Enter');
  }
  const removed = await editAndReadPreview(page, () => front.press('Enter'));
  assert.equal(removed.document.brakes.front, null);
  assert.ok(removed.document.brakes.rear);
}

async function exerciseRimBrakes(page) {
  await openPanel(page, 'panel-brakes', 'Enter');
  const panel = page.locator('#brake-panel');
  assert.equal(await page.locator('#brake-rear').getAttribute('open'), null);
  const rear = page.locator('#brake-rear');
  await rear.locator(':scope > summary').press('Enter');
  const kind = rear.getByLabel('Tipo freno', {exact: true});
  await kind.selectOption('rim');
  const added = await editAndReadPreview(page, () => page.locator('#brake-toggle-rear').press('Enter'));
  assert.equal(added.document.brakes.rear.kind, 'rim');
  assert.equal(added.brakes.sides.rear.signed_radial_reach_mm, 60);
  const mount = rear.getByLabel('Fissaggio del freno a pattino', {exact: true});
  const spacing = rear.getByLabel('Interasse perni (mm)', {exact: true});
  assert.equal(await spacing.isVisible(), false);
  const cantilever = await editAndReadPreview(page, () => mount.selectOption('cantilever'));
  assert.equal(cantilever.brakes.sides.rear.signed_radial_reach_mm, -26);
  const edited = await editAndReadPreview(page, () => spacing.fill('76'));
  assert.equal(edited.brakes.sides.rear.bolt_spacing_mm, 76);

  const drop = rear.getByLabel('Pattino sotto la sede tallone (mm)', {exact: true});
  const overhang = await editAndReadPreview(page, () => drop.fill('0'));
  assert.equal(overhang.brakes.sides.rear.pad_rim_alignment, 'overhang');
  assert.match(await rear.getByRole('status').innerText(), /sporgono/);
  const advanced = rear.getByText('Quote pattini e orientamento', {exact: true});
  await advanced.press('Enter');
  const length = rear.getByLabel('Lunghezza pattino (mm)', {exact: true});
  await length.fill('5');
  await page.locator('#brake-rear-rim-pad_length_mm[aria-invalid="true"]').waitFor();
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(await length.inputValue(), '42');
  const aligned = await editAndReadPreview(page, () => drop.fill('5'));
  assert.equal(aligned.brakes.sides.rear.pad_rim_alignment, 'within_envelope');
  await openPanel(page, 'panel-project', 'Enter');
  await closeOpenPanels(page);
  // The two pads coincide in the side projection. The chainstay plan
  // separates them so the actual left pad can receive the pointer.
  await page.locator('[data-view="top"]').press('Enter');
  await page.locator('#drawing[data-projection="top"]').waitFor();
  await clickDrawingPart(page, '[data-brake-part="rear_rim_pad_left"] polygon');
  await page.locator('#drawing-tube-card[data-component="brake:rear"] [data-open-part]').press('Enter');
  await assertOpenPanel(page, 'panel-brakes');
  assert.equal(await spacing.inputValue(), '76');
  await assertNoHorizontalOverflow(page);
  await rear.screenshot({path: path.join(artifacts, 'bikecraft-ux-rim-brakes-mobile.png')});

  const download = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const file = await download;
  const bytes = await fs.readFile(await file.path());
  assert.equal(JSON.parse(bytes).brakes.rear.boss_spacing_mm, 76);
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.deepEqual(reopened.brakes, aligned.brakes);
  await openPanel(page, 'panel-brakes', 'Enter');
  if (await rear.getAttribute('open') === null) await rear.locator(':scope > summary').press('Enter');
  const disc = await editAndReadPreview(page, () => kind.selectOption('disc'));
  assert.equal(disc.brakes.sides.rear.bolt_spacing_mm, 34);
  assert.equal(await drop.isVisible(), false);

  const bridgeSource = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/bridge_miters.json');
  const bridgeProject = JSON.parse(await fs.readFile(bridgeSource,'utf8'));
  const withBridge = structuredClone(disc.document);
  withBridge.frame.geometry.rear_triangle = bridgeProject.geometry.rear_triangle;
  Object.assign(withBridge.frame.geometry.rear_triangle.bridges.seat_bridge, {
    diameter_mm:16, wall_mm:1.5, rise_mm:8,
    brake_nut_recess:{side:'negative', diameter_mm:8.2, depth_mm:1.15},
  });
  withBridge.brakes.rear = {kind:'rim'};
  page.once('dialog', dialog => dialog.accept());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'freno-ponticello.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(withBridge)),
  }));
  await openPanel(page,'panel-brakes','Enter');
  if (await rear.getAttribute('open') === null) await rear.locator(':scope > summary').press('Enter');
  const bridge = rear.getByText('Montaggio sul ponticello',{exact:true});
  const bridgePanel = bridge.locator('xpath=..');
  assert.equal(await bridgePanel.evaluate(node => node.open),false);
  await bridge.press('Enter');
  const reference = bridgePanel.getByLabel('Riferimento del freno posteriore');
  await editAndReadPreview(page, () => reference.selectOption('chain_bridge'));
  await bridgePanel.getByText(/Aggiungi il foro passante al ponticello/).waitFor();
  const attached = await editAndReadPreview(page, () => reference.selectOption('seat_bridge'));
  assert.deepEqual(attached.brakes.sides.rear.mount_center_mm,
    attached.rear_triangle.bridges.seat_bridge.brake_hole.end_face_mm);
  assert.equal(await rear.getByLabel('Distanza radiale asse–attacco (mm)', {exact:true}).isVisible(),false);
  const face = bridgePanel.getByLabel('Faccia del freno',{exact:true});
  await editAndReadPreview(page, () => face.selectOption('negative'));
  await bridgePanel.getByText(/dado e il freno sono sulla stessa faccia/).waitFor();
  await editAndReadPreview(page, () => face.selectOption('positive'));
  await bridgePanel.locator('#brake-hardware > summary').press('Enter');
  const apply = bridgePanel.getByRole('button',{name:'Applica quote perno e dado'});
  await apply.press('Enter');
  await bridgePanel.getByRole('alert').filter({hasText:'Completa tutte le quote'}).waitFor();
  for (const [label,value] of [
    ['Diametro perno (mm)','5.5'], ['Perno dalla faccia del freno (mm)','12'],
    ['Filetto dal capo del perno (mm)','10'], ['Diametro testa del dado (mm)','7.9'],
    ['Diametro corpo del dado (mm)','5.7'], ['Corpo del dado dal piano di appoggio (mm)','4'],
    ['Filetto utile dall’imbocco del dado (mm)','9'], ['Presa minima richiesta (mm)','6'],
    ['Profondità fino al fondo cieco (mm, se noto)','10'],
  ]) {
    await bridgePanel.getByLabel(label,{exact:true}).fill(value);
  }
  const nutShape = bridgePanel.locator('#brake-nut-shape > summary');
  assert.equal(await nutShape.locator('xpath=..').evaluate(node => node.open),false);
  await nutShape.press('Enter');
  const boreKind = bridgePanel.getByLabel('Tipo di foro nel dado',{exact:true});
  await boreKind.selectOption('blind');
  await bridgePanel.getByLabel('Altezza testa (mm)', {exact:true}).fill('6.5');
  const boreDiameter = bridgePanel.getByLabel('Diametro interno del dado (mm)', {exact:true});
  await boreDiameter.fill('5.8');
  await apply.press('Enter');
  await bridgePanel.getByRole('alert').filter({hasText:'Controlla che il foro stia nel corpo del dado'}).waitFor();
  await boreDiameter.fill('4.6');
  const measured = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(measured.brakes.sides.rear.bridge_mount.hardware_fit.status,'within_declared_dimensions');
  assert.deepEqual(measured.brakes.sides.rear.bridge_mount.hardware_geometry,{stud:true,nut:true});
  assert.equal(await page.locator('#drawing [data-brake-part="rear_rim_recessed_nut"]').count(),1);
  await bridgePanel.getByText(/Presa 7,15 mm su 6 mm/).waitFor();
  await assertNoHorizontalOverflow(page);
  await bridgePanel.screenshot({path:path.join(artifacts,'bikecraft-ux-caliper-bridge.png')});
  await boreKind.selectOption('through');
  assert.equal(await bridgePanel.getByLabel('Profondità fino al fondo cieco (mm, se noto)', {exact:true}).isVisible(),false);
  const openNut = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(openNut.document.brakes.rear.bridge_mount.hardware.nut_bore_depth_mm,undefined);
  const nut = openNut.brakes.primitives.find(part => part.id === 'rear_rim_recessed_nut');
  assert.equal(nut.bore_length_mm,10.5);
  const free = await editAndReadPreview(page, () => reference.selectOption(''));
  assert.equal(free.brakes.sides.rear.bridge_mount,undefined);
  assert.equal(await rear.getByLabel('Distanza radiale asse–attacco (mm)', {exact:true}).isVisible(),true);
}

async function exerciseHandlebarPosition(page) {
  const frontMode = page.locator('#control-mode');
  const advanced = frontMode.locator('xpath=ancestor::details[1]');
  await openPanel(page, 'panel-geometry', 'Enter');
  await advanced.locator('summary').press('Enter');
  assert.equal(await frontMode.locator('option[value="hand_polar"]').isDisabled(), true);
  assert.equal(await frontMode.locator('option[value="handlebar_xy"]').isDisabled(), true);
  await openPanel(page, 'panel-cockpit', 'Enter');
  const mounted = await editAndReadPreview(page, () => page.locator('#attach-front-end').press('Enter'));
  await openPanel(page, 'panel-geometry', 'Enter');
  if (await advanced.getAttribute('open') === null) await advanced.locator('summary').press('Enter');
  assert.equal(await frontMode.locator('option[value="hand_polar"]').isDisabled(), false);
  const chosen = await editAndReadPreview(page, () => frontMode.selectOption('handlebar_xy'));
  assertExactPosition(chosen, mounted);
  await advanced.locator('summary').press('Space');
  const x = page.getByLabel('Manubrio dal BB · X (mm)', {exact: true});
  const z = page.getByLabel('Manubrio dal BB · Z (mm)', {exact: true});
  assert.equal(await x.isEditable(), true);
  assert.equal(await z.isEditable(), true);
  assert.equal(await page.locator('#field-reach').isVisible(), false);
  const target = Math.round(chosen.ground_controls.handlebar_x + 8);
  const moved = await editAndReadPreview(page, () => x.fill(String(target)));
  assert.ok(Math.abs(moved.ground_controls.handlebar_x - target) < 1e-6);
  assert.ok(Math.abs(moved.ground_controls.handlebar_z - chosen.ground_controls.handlebar_z) < 1e-6);
  await assertNoHorizontalOverflow(page);
  await x.locator('xpath=ancestor::section[1]').screenshot({path: path.join(artifacts, 'bikecraft-ux-handlebar-mobile.png')});

  await openPanel(page, 'panel-stem', 'Enter');
  const stem = page.locator('#front-end-stem_length_mm');
  const lengthened = await editAndReadPreview(page, () => stem.fill(String(mounted.document.front_end.stem_length_mm + 10)));
  assert.ok(Math.abs(lengthened.ground_controls.handlebar_x - target) < 1e-6);
  assert.ok(Math.abs(lengthened.ground_controls.handlebar_z - chosen.ground_controls.handlebar_z) < 1e-6);
  assert.ok(lengthened.controls.reach < moved.controls.reach);
  await editAndReadPreview(page, () => page.locator('#lock-frame').press('Enter'));
  await stem.fill(String(mounted.document.front_end.stem_length_mm + 20));
  await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(), /Sblocca il telaio/);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await stem.inputValue()), mounted.document.front_end.stem_length_mm + 10);

  const downloadPromise = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const download = await downloadPromise;
  const bytes = await fs.readFile(await download.path());
  assert.equal(JSON.parse(bytes).frame.constraints.mode, 'handlebar_xy');
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: download.suggestedFilename(), mimeType: 'application/json', buffer: bytes,
  }));
  assert.ok(Math.abs(reopened.ground_controls.handlebar_x - target) < 1e-6);
  assert.ok(Math.abs(reopened.ground_controls.handlebar_z - chosen.ground_controls.handlebar_z) < 1e-6);

  await editAndReadPreview(page, () => page.locator('#lock-frame').press('Enter'));
  assert.equal(await frontMode.locator('option[value="handlebar_distances"]').isDisabled(), true);
  await openPanel(page, 'panel-seating', 'Enter');
  const seated = await editAndReadPreview(page, () => page.locator('#attach-seating').press('Enter'));
  await openPanel(page, 'panel-geometry', 'Enter');
  if (await advanced.getAttribute('open') === null) await advanced.locator('summary').press('Enter');
  const distances = await editAndReadPreview(page, () => frontMode.selectOption('handlebar_distances'));
  assertExactPosition(distances, seated);
  await advanced.locator('summary').press('Space');
  const bb = page.locator('#field-bb_to_handlebar');
  const saddle = page.locator('#field-saddle_to_handlebar');
  assert.equal(await bb.isEditable(), true);
  assert.equal(await saddle.isEditable(), true);
  const directTarget = Math.round(distances.controls.bb_to_handlebar + 5);
  const fitted = await editAndReadPreview(page, () => bb.fill(String(directTarget)));
  assert.ok(Math.abs(fitted.controls.bb_to_handlebar - directTarget) < 1e-8);
  await bb.fill('1');
  await page.locator('#field-bb_to_handlebar[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(), /posizione stabile/i);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await bb.inputValue()), directTarget);
  await bb.locator('xpath=ancestor::section[1]').screenshot({path: path.join(artifacts, 'bikecraft-ux-bar-distances-mobile.png')});
  await assertNoHorizontalOverflow(page);

  await openPanel(page, 'panel-stem', 'Enter');
  const refitted = await editAndReadPreview(page, () => stem.fill(String(mounted.document.front_end.stem_length_mm + 15)));
  assert.ok(Math.abs(refitted.controls.bb_to_handlebar - directTarget) < 1e-8);
  assert.ok(Math.abs(refitted.controls.saddle_to_handlebar - fitted.controls.saddle_to_handlebar) < 1e-8);

  const fittedDownload = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const fittedFile = await fittedDownload;
  const fittedBytes = await fs.readFile(await fittedFile.path());
  assert.equal(JSON.parse(fittedBytes).frame.constraints.mode, 'handlebar_distances');
  const restoredFit = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: fittedFile.suggestedFilename(), mimeType: 'application/json', buffer: fittedBytes,
  }));
  assert.ok(Math.abs(restoredFit.controls.bb_to_handlebar - directTarget) < 1e-8);
  assert.ok(Math.abs(restoredFit.controls.saddle_to_handlebar - fitted.controls.saddle_to_handlebar) < 1e-8);

  await showGeometry(page);
  if (await advanced.getAttribute('open') === null) await advanced.locator('summary').press('Enter');
  const hands = await editAndReadPreview(page, () => frontMode.selectOption('hand_polar'));
  assertExactPosition(hands, restoredFit);
  await advanced.locator('summary').press('Space');
  const handAngle = page.getByLabel('Angolo BB–mani (°)', {exact: true});
  const handDistance = page.getByLabel('Distanza BB–mani (mm)', {exact: true});
  assert.equal(await handDistance.isEditable(), true);
  const newAngle = Math.round(hands.ground_controls.bb_to_hands_angle - 2);
  const aimed = await editAndReadPreview(page, () => handAngle.fill(String(newAngle)));
  assert.ok(Math.abs(aimed.ground_controls.bb_to_hands_angle - newAngle) < 1e-6);
  await handAngle.fill('181');
  await page.locator('#field-bb_to_hands_angle[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(), /angolo maggiore/i);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await handAngle.inputValue()), newAngle);
  const contactLink = page.getByRole('button', {name: 'Modifica il punto di presa'});
  await contactLink.press('Enter');
  await assertOpenPanel(page, 'panel-cockpit');
  const correction = page.getByLabel('Correzione in avanti (mm)', {exact: true});
  assert.equal(await correction.evaluate((input) => input === document.activeElement), true);
  const handContact = page.getByLabel('Presa sul manubrio', {exact: true});
  assert.equal(await handContact.isVisible(), false);
  await editAndReadPreview(page, () => page.locator('#front-end-handlebar_kind').selectOption('drop'));
  assert.equal(await handContact.inputValue(), 'hoods');
  // At the default 120 mm depth this ground angle would require a reach
  // below the frame's allowed range. Keep the fitted project until restored.
  const beforeDrops = await page.evaluate(() => window.__lastPreview.document);
  await handContact.selectOption('drops');
  await page.locator('#front-end-drop_hand_position[aria-invalid="true"]').waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), beforeDrops);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  await editAndReadPreview(page, () => page.locator('#front-end-drop_depth_mm').fill('80'));
  const altered = await editAndReadPreview(page, () => handContact.selectOption('drops'));
  assert.ok(Math.abs(altered.controls.bb_to_hands - aimed.controls.bb_to_hands) < 1e-8);
  assert.ok(Math.abs(altered.ground_controls.bb_to_hands_angle - newAngle) < 1e-6);
  const corrected = await editAndReadPreview(page, () => correction.fill('7'));
  assert.ok(Math.abs(corrected.controls.bb_to_hands - aimed.controls.bb_to_hands) < 1e-8);
  assert.ok(Math.abs(corrected.ground_controls.bb_to_hands_angle - newAngle) < 1e-6);
  await assertNoHorizontalOverflow(page);
  await page.locator('#hand-contact').screenshot({path: path.join(artifacts, 'bikecraft-ux-hand-contact-mobile.png')});

  const handsDownload = page.waitForEvent('download');
  await page.locator('#save').press('Enter');
  const handsFile = await handsDownload;
  const handBytes = await fs.readFile(await handsFile.path());
  const handDocument = JSON.parse(handBytes);
  assert.equal(handDocument.frame.constraints.mode, 'hand_polar');
  assert.equal(handDocument.front_end.drop_hand_position, 'drops');
  assert.equal(handDocument.front_end.hand_offset_x_mm, 7);
  const restoredHands = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: handsFile.suggestedFilename(), mimeType: 'application/json', buffer: handBytes,
  }));
  assert.ok(Math.abs(restoredHands.controls.bb_to_hands - aimed.controls.bb_to_hands) < 1e-8);
  assert.ok(Math.abs(restoredHands.ground_controls.bb_to_hands_angle - newAngle) < 1e-6);
}

async function exerciseMassSupport(page) {
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const source = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  const components = Object.fromEntries([
    ['frame',2000,[40,0,350]], ['front_wheel',1200,[580,0,80]], ['rear_wheel',1800,[-400,0,80]],
  ].map(([id,mass,center]) => [id,{
    basis:'declared',source:'Valori sintetici',mass_g:mass,mass_uncertainty_g:100,
    center_mm:center,center_uncertainty_mm:[10,0,15],center_basis:'assumed',center_source:'Coordinate sintetiche',
  }]));
  const projectBytes = execFileSync(python,
    ['-m','bikecraft.cli','mass-properties',source,'--changes',JSON.stringify({components})]);
  const initial = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'carichi.json',mimeType:'application/json',buffer:projectBytes,
  }));
  assert.equal(initial.mass_properties.ground_support,undefined);
  await openPanel(page,'panel-mass','Enter');
  const analysis = page.locator('#mass-load-analysis');
  assert.equal(await analysis.getAttribute('open'),null);
  await analysis.locator('summary').press('Enter');
  const entry = analysis.getByRole('button',{name:'Tolleranze degli appoggi'});
  const dialog = page.getByRole('dialog',{name:'Tolleranze degli appoggi'});
  await entry.press('Enter');
  assert.equal(await dialog.locator('[name=front_x]').evaluate(node => node === document.activeElement),true);
  const save = dialog.getByRole('button',{name:'Applica tolleranze'});
  await save.press('Enter');
  await dialog.getByRole('alert').filter({hasText:/Inserisci una fonte/}).waitFor();
  for (const [name,value] of Object.entries({front_x:3,front_z:8,rear_x:2,rear_z:5,front_radius:12,rear_radius:7})) {
    await dialog.locator(`[name=${name}]`).fill(String(value));
  }
  await dialog.getByLabel('Fonte delle tolleranze').fill('Quote del banco di prova');
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-mass-support.png')});
  const bounded = await editAndReadPreview(page, () => save.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement),true);
  assert.equal(bounded.mass_properties.ground_support.status,'bounded');
  assert.equal(bounded.mass_properties.ground_loads.front_load_N,initial.mass_properties.ground_loads.front_load_N);
  assert.match(await analysis.locator('#mass-support-status[role=status]').textContent(),/Interasse a terra da .*Quote del banco/);

  await entry.press('Enter');
  await dialog.locator('[name=front_radius]').fill('500');
  const invalid = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(invalid.mass_properties.ground_loads.front_load_interval_N,null);
  assert.equal(invalid.mass_properties.ground_support.status,'indeterminate');
  assert.match(await analysis.locator('#mass-support-status[role=status]').textContent(),/raggio a zero/);
  await entry.press('Enter');
  const cleared = await editAndReadPreview(page,
    () => dialog.getByRole('button',{name:'Rimuovi tolleranze'}).press('Enter'));
  assert.deepEqual(cleared.mass_properties,initial.mass_properties);
}

async function exerciseMassEnglish(page) {
  const changeLanguage = async value => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await changeLanguage('en');
  await openPanel(page,'panel-mass','Enter');
  await editAndReadPreview(page,()=>page.getByRole('button',{name:'Enable mass analysis'}).press('Enter'));
  await page.getByLabel('Parts list item').waitFor();
  const item = page.locator('#mass-item');
  await item.selectOption('inventory:frame');
  const edit = page.getByRole('button',{name:'Edit data',exact:true});
  await edit.press('Enter');
  const editor = page.getByRole('dialog',{name:'Mass data · Frame'});
  const apply = editor.getByRole('button',{name:'Apply data'});
  await editor.locator('#mass-basis').selectOption('measured');
  await editor.getByLabel('Unit mass (g)',{exact:true}).fill('2200.5');
  await apply.press('Enter');
  await editor.getByRole('alert').filter({hasText:'Enter a valid value in the highlighted field.'}).waitFor();
  const source = editor.getByLabel('Mass source',{exact:true});
  assert.equal(await source.evaluate(el=>el===document.activeElement),true);
  assert.equal(await editor.getByLabel('Unit mass (g)',{exact:true}).inputValue(),'2200.5');
  await source.fill('Bilancia officina');
  const edited = await editAndReadPreview(page,()=>apply.press('Enter'));
  await editor.waitFor({state:'hidden'});
  assert.equal(await item.evaluate(el=>el===document.activeElement),true);
  const status = page.locator('#mass-item-status');
  await status.filter({hasText:'Recorded · Measured · 2200.5 g per unit · Source Bilancia officina'}).waitFor();
  assert.equal(edited.document.mass_properties.components.frame.mass_g,2200.5);
  assert.equal(await item.inputValue(),'inventory:frame');
  await page.getByText('Centre of mass and ground reactions',{exact:true}).press('Enter');
  await page.getByRole('status',{name:'Front reaction',exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.getByText('Parts list reports',{exact:true}).press('Enter');
  const [report] = await Promise.all([page.waitForEvent('download'),
    page.getByRole('button',{name:'Download JSON report',exact:true}).press('Enter')]);
  const data = JSON.parse(await fs.readFile(await report.path(),'utf8'));
  assert.deepEqual(data.document,edited.document);
  // Rider mass lives in Rider (English), edits the same state, and the summary in Mass and loads follows.
  await openPanel(page,'panel-rider','Enter');
  await page.getByRole('heading',{name:'Rider mass',exact:true}).waitFor();
  await page.getByRole('button',{name:'Add rider mass'}).press('Enter');
  const riderEditor = page.getByRole('dialog',{name:'Add rider mass'});
  await riderEditor.locator('#mass-label').fill('Rider on scale');
  await riderEditor.locator('#mass-value').fill('68000');
  await riderEditor.locator('#mass-source').fill('Workshop scale');
  await editAndReadPreview(page,()=>riderEditor.getByRole('button',{name:'Apply data'}).press('Enter'));
  await page.locator('#rider-mass-summary').filter({hasText:'Rider'}).filter({hasText:'68.000 kg'}).waitFor();
  await openPanel(page,'panel-mass','Enter');
  await page.locator('#mass-summary').filter({hasText:'68.000 kg'}).waitFor();
  await changeLanguage('it');
  await openPanel(page,'panel-rider','Enter');
  await page.getByRole('heading',{name:'Massa del ciclista',exact:true}).waitFor();
  await page.locator('#rider-mass-summary').filter({hasText:'Ciclista'}).filter({hasText:'68,000 kg'}).waitFor();
  await page.getByRole('button',{name:'Aggiungi massa del ciclista'}).waitFor();
  await openPanel(page,'panel-mass','Enter');
  await status.filter({hasText:'Registrata · Misurata · 2200,5 g per unità · Fonte Bilancia officina'}).waitFor();
  assert.equal(await item.inputValue(),'inventory:frame');
  const withRider = await page.evaluate(()=>window.__lastPreview.document);
  assert.equal(withRider.mass_properties.loads[0].category,'rider');
  assert.deepEqual({...withRider,mass_properties:{...withRider.mass_properties,loads:[]}},
    {...edited.document,mass_properties:{...edited.document.mass_properties,loads:[]}});
  const [project] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page,async()=>page.locator('#file').setInputFiles({
    name:project.suggestedFilename(),mimeType:'application/json',buffer:await fs.readFile(await project.path()),
  }));
  assert.deepEqual(reopened.document,withRider);
}

async function exerciseMassSupportEnglish(page) {
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const source = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  const components = Object.fromEntries([
    ['frame',2000,[40,0,350]], ['front_wheel',1200,[580,0,80]], ['rear_wheel',1800,[-400,0,80]],
  ].map(([id,mass,center]) => [id,{
    basis:'declared',source:'Synthetic data',mass_g:mass,mass_uncertainty_g:100,
    center_mm:center,center_uncertainty_mm:[10,0,15],center_basis:'assumed',center_source:'Synthetic coordinates',
  }]));
  const projectBytes = execFileSync(python, ['-m','bikecraft.cli','mass-properties',source,'--changes',JSON.stringify({components})]);
  const initial = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'loads.json',mimeType:'application/json',buffer:projectBytes}));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page,'panel-mass','Enter');
  const analysis = page.locator('#mass-load-analysis');
  await analysis.locator('summary').press('Enter');
  const entry = analysis.getByRole('button',{name:'Support tolerances'});
  await entry.press('Enter');
  await page.getByRole('dialog',{name:'Support tolerances'}).waitFor();
  const dialog = page.locator('#mass-support-editor');
  const save = dialog.getByRole('button',{name:'Apply tolerances'});
  assert.equal(await dialog.getByLabel('Front axle X (mm)').evaluate(node => node === document.activeElement),true);
  await save.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Enter a source and all tolerances'}).waitFor();
  assert.equal(await dialog.locator('[name=front_x]').getAttribute('aria-invalid'),'true');
  for (const [name,value] of Object.entries({front_x:3,front_z:8,rear_x:2,rear_z:5,front_radius:12,rear_radius:7}))
    await dialog.locator(`[name=${name}]`).fill(String(value));
  await dialog.getByLabel('Tolerance source').fill('Banco Δ 12');
  await setStudioLanguage(page, 'it');
  assert.equal(await dialog.getByLabel('Fonte delle tolleranze').inputValue(),'Banco Δ 12');
  await setStudioLanguage(page, 'en');
  const bounded = await editAndReadPreview(page, () => save.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement),true);
  assert.equal(bounded.mass_properties.ground_support.status,'bounded');
  assert.equal(bounded.mass_properties.ground_support.uncertainty.source,'Banco Δ 12');
  assert.equal(bounded.mass_properties.ground_loads.front_load_N,initial.mass_properties.ground_loads.front_load_N);
  await analysis.getByRole('status').filter({hasText:/Ground wheelbase from .*Source Banco Δ 12/}).waitFor();
  await entry.press('Enter');
  await dialog.getByLabel('Front tire radius (mm)').fill('500');
  const indeterminate = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(indeterminate.mass_properties.ground_support.status,'indeterminate');
  await analysis.getByRole('status').filter({hasText:'A tolerance may reduce a radius to zero.'}).waitFor();
  await entry.press('Enter');
  const cleared = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Remove tolerances'}).press('Enter'));
  assert.deepEqual(cleared.mass_properties,initial.mass_properties);
  await assertNoHorizontalOverflow(page);
}

async function exerciseMass(page) {
  const item = page.getByLabel('Elemento della distinta');
  const editor = page.getByRole('dialog', { name: /Dati di massa|Aggiungi elemento|Aggiungi massa del ciclista/ });
  const edit = page.getByRole('button', { name: 'Modifica dati' });
  const apply = page.getByRole('button', { name: 'Applica dati' });
  const itemStatus = page.locator('#mass-item-status');
  const reconfirm = page.getByRole('button', { name: 'Riconferma per questa revisione' });
  const fill = async (values) => {
    for (const [id, value] of Object.entries(values)) await editor.locator('#mass-' + id).fill(String(value));
  };
  await openPanel(page, 'panel-mass', 'Enter');
  assert.match(await page.locator('#mass-summary').innerText(), /totale sconosciuto/);
  assert.ok(await item.locator('option').count() >= 14);
  await item.selectOption('inventory:frame');
  await edit.press('Enter');
  await editor.getByLabel('Base della massa').selectOption('measured');
  await fill({value: 2200});
  await apply.press('Enter');
  await editor.locator('#mass-source[aria-invalid="true"]').waitFor();
  assert.equal(await editor.locator('#mass-value').inputValue(), '2200');
  await fill({source: 'Bilancia telaio'});
  await editor.locator('#mass-center-details summary').press('Space');
  await editor.getByLabel('Base del baricentro').selectOption('measured');
  await fill({'center-x': 0, 'center-y': 0, 'center-z': 250, 'center-source': 'Misura sul telaio',
    'center-uncertainty-x': 2, 'center-uncertainty-y': 3, 'center-uncertainty-z': 4});
  const frame = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(frame.mass_properties.groups.bike.known_mass_g, 2200);
  assert.equal(frame.mass_properties.groups.bike.mass_g, null);
  assert.equal(frame.mass_properties.ground_loads, null);
  assert.deepEqual(frame.document.mass_properties.components.frame.center_uncertainty_mm, [2, 3, 4]);

  await item.selectOption('inventory:front_wheel');
  await edit.press('Enter');
  await fill({value: 810, source: 'Scheda ruota'});
  const withWheel = await editAndReadPreview(page, () => apply.press('Enter'));
  const frontSnapshot = withWheel.document.mass_properties.components.front_wheel.component_snapshot;
  const frameSnapshot = withWheel.document.mass_properties.components.frame.component_snapshot;
  assert.ok(frontSnapshot);
  await item.selectOption('inventory:rear_wheel');
  await edit.press('Enter');
  await editor.getByLabel('Base della massa').selectOption('calculated');
  await fill({source: 'Calcolo dal volume dichiarato', material: 'Alluminio', density: 2.7,
    'material-source': 'Scheda lega', volume: 100000, 'volume-source': 'Misura di volume'});
  await apply.press('Enter');
  await editor.locator('#mass-physical-volume[aria-invalid="true"]').waitFor();
  await editor.getByLabel('Il volume è un dato fisico qualificato').check();
  const calculated = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(calculated.mass_properties.inventory.find(({id}) => id === 'rear_wheel').unit_mass_g, 270);
  const rearSnapshot = calculated.document.mass_properties.components.rear_wheel.component_snapshot;

  await openPanel(page, 'panel-wheels', 'Enter');
  await page.locator('[data-select-wheel="front"]').press('Space');
  const width = page.locator('[data-wheel-details="front"]').getByLabel('Larghezza gomma', {exact:true});
  const editedWidth = Number(await width.inputValue()) + 1;
  const changed = await editAndReadPreview(page, () => width.fill(String(editedWidth)));
  assert.equal(changed.mass_properties.inventory.find(({id}) => id === 'front_wheel').status, 'stale');
  assert.deepEqual(changed.document.mass_properties.components.front_wheel.component_snapshot, frontSnapshot);
  await openPanel(page, 'panel-mass', 'Enter');
  await item.selectOption('inventory:front_wheel');
  assert.match(await itemStatus.innerText(), /Da rivedere/);
  await page.locator('#mass-extra summary').press('Space');
  const add = page.getByRole('button', { name: 'Aggiungi elemento' });
  await add.press('Enter');
  // The category picker no longer offers Ciclista: the rider's mass is added and edited in Ciclista only.
  assert.equal(await editor.getByLabel('Categoria').locator('option[value="rider"]').count(), 0);
  await page.locator('#cancel-mass-edit').press('Enter');
  await editor.waitFor({state: 'hidden'});
  await openPanel(page, 'panel-rider', 'Enter');
  const riderItem = page.locator('#rider-mass-item');
  const riderStatus = page.locator('#rider-mass-item-status');
  const riderSummary = page.locator('#rider-mass-summary');
  await page.getByRole('button', { name: 'Aggiungi massa del ciclista' }).press('Enter');
  assert.equal(await editor.locator('#mass-category-field').isVisible(), false);
  await fill({label: 'Ciclista di prova'});
  const rider = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(rider.mass_properties.groups.rider.mass_g, null);
  assert.equal(rider.mass_properties.loads[0].unit_mass_g, null);
  assert.equal(rider.document.mass_properties.loads[0].category, 'rider');
  assert.equal(await riderItem.evaluate((select) => document.activeElement === select), true);
  assert.match(await riderStatus.innerText(), /Sconosciuta/);
  assert.match(await riderSummary.innerText(), /Ciclista\s+0,000 kg noti · totale sconosciuto/);
  await page.getByRole('button', { name: 'Modifica dati', exact: true }).press('Enter');
  await fill({value: 72500, source: 'Bilancia ciclista'});
  const weighed = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(weighed.mass_properties.groups.rider.mass_g, 72500);
  // Same state: the Ciclista summary updates and Masse e carichi shows the value without any editor for it.
  await riderSummary.filter({ hasText: '72,500 kg' }).waitFor();
  assert.match(await riderStatus.innerText(), /Dichiarata · 72500,0 g per unità|Dichiarata.*72500/);
  await openPanel(page, 'panel-mass', 'Enter');
  assert.match(await page.locator('#mass-summary').innerText(), /Ciclista\s+72,500 kg/);
  assert.equal(await item.locator('option').filter({ hasText: 'Ciclista di prova' }).count(), 0);
  const massHelp = page.locator('#mass-details > details').filter({has: page.locator('#mass-rider-note')});
  await massHelp.locator(':scope > summary').press('Enter');
  await page.locator('#mass-rider-note').waitFor({state: 'visible'});
  assert.match(await page.locator('#mass-rider-note').innerText(), /si modifica in Ciclista/);
  await massHelp.locator(':scope > summary').press('Enter');
  const csvRows = await page.evaluate(() => window.__lastPreview.document.mass_properties.loads.map(({category}) => category));
  assert.deepEqual(csvRows, ['rider']);

  await add.press('Enter');
  await editor.getByLabel('Categoria').selectOption('cargo');
  await fill({label: '=Borsa, "test"', value: 1500, source: 'Bilancia bagaglio'});
  await editor.locator('#mass-quantity-details summary').press('Space');
  await fill({quantity: 2, variant: 'Borsa piccola'});
  const cargo = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(cargo.mass_properties.groups.cargo.mass_g, 3000);
  assert.deepEqual(cargo.document.mass_properties.components.front_wheel.component_snapshot, frontSnapshot);
  assert.equal(cargo.mass_properties.inventory.find(({id}) => id === 'front_wheel').status, 'stale');
  await editAndReadPreview(page, () => page.getByRole('button', { name: 'Rimuovi elemento' }).press('Enter'));
  assert.equal((await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'))).mass_properties.groups.cargo.mass_g, 3000);
  await item.selectOption('inventory:front_wheel');
  const reviewed = await editAndReadPreview(page, () => reconfirm.press('Enter'));
  assert.equal(reviewed.mass_properties.inventory.find(({id}) => id === 'front_wheel').status, 'current');
  assert.notDeepEqual(reviewed.document.mass_properties.components.front_wheel.component_snapshot, frontSnapshot);
  assert.deepEqual(reviewed.document.mass_properties.components.frame.component_snapshot, frameSnapshot);
  assert.deepEqual(reviewed.document.mass_properties.components.rear_wheel.component_snapshot, rearSnapshot);

  await page.locator('#mass-load-analysis summary').press('Space');
  assert.match(await page.locator('#mass-load-results').innerText(), /Reazione anteriore\s+Dati insufficienti/);
  await page.locator('#mass-reports summary').press('Space');
  const readDownload = async (name) => {
    const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name }).press('Enter')]);
    return fs.readFile(await download.path(), 'utf8');
  };
  const json = JSON.parse(await readDownload('Scarica rapporto JSON'));
  assert.equal(json.schema_version, 1);
  assert.deepEqual(json.document, reviewed.document);
  assert.deepEqual(json.mass_properties, JSON.parse(JSON.stringify(reviewed.mass_properties)));
  assert.ok(json.core.generator_versions.mass_properties);
  const csv = await readDownload('Scarica CSV');
  assert.match(csv, /^"row_type","id","label","category"/);
  assert.ok(csv.includes('"\'=Borsa, ""test"""'));
  await page.locator('#mass-summary').scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-mass-desktop.png') });
}

async function exerciseHistoryAndGround(page) {
  await page.locator('#new').press('Enter');
  await editAndReadPreview(page, () => page.locator('#create-project').press('Enter'));
  await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const historyUndo = page.locator('#undo-edit');
  const historyRedo = page.locator('#redo-edit');
  await showPanel(page, 'panel-geometry');
  const reach = page.locator('#field-reach');
  const shortcut = process.platform === 'darwin' ? 'Meta' : 'Control';
  const initial = await page.evaluate(() => window.__lastPreview);
  const previousReach = initial.ground_controls.reach;
  assert.equal(await historyUndo.isDisabled(), true);
  const ground = page.locator('#ground-metrics');
  assert.equal(await ground.getAttribute('open'), null);
  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await ground.locator('summary').press('Space');
  for (const [id, key, unit] of [
    ['trail', 'trail_mm', ' mm'], ['standover', 'standover_mm', ' mm'],
    ['head-angle', 'effective_head_angle_deg', '°'], ['front-center', 'front_center_ground_mm', ' mm'],
    ['rear-center', 'rear_center_ground_mm', ' mm'],
  ]) {
    assert.equal(await page.locator('#ground-' + id).innerText(), initial.metrics[key].toFixed(1).replace('.', ',') + unit);
  }
  assert.ok(initial.metrics.trail_mm > 0);
  assert.ok(initial.metrics.standover_mm > initial.metrics.bb_height_mm);
  assert.match(await ground.innerText(), /tangente ai due pneumatici/);
  await ground.scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-ground-reflow.png') });
  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await ground.locator('summary').press('Enter');

  const first = await editAndReadPreview(page, () => reach.fill(String(previousReach + 2)));
  assert.ok(Math.abs(first.ground_controls.reach-previousReach-2)<1e-6);
  await editAndReadPreview(page, () => page.locator('[data-view="top"]').press('Space'));
  const undone = await editAndReadPreview(page, async () => {
    await page.locator('#status').focus();
    await page.keyboard.press(shortcut + '+z');
  });
  assert.equal(undone.ground_controls.reach, previousReach);
  assert.equal(await page.locator('#project-state').isVisible(), false);
  assert.equal(await page.locator('[data-view="top"]').getAttribute('aria-pressed'), 'true');
  const redone = await editAndReadPreview(page, () => page.keyboard.press(shortcut + '+Shift+z'));
  assert.equal(redone.controls.reach, first.controls.reach);
  await editAndReadPreview(page, () => historyUndo.press('Enter'));

  await openPanel(page, 'panel-seating', 'Enter');
  assert.equal((await editAndReadPreview(page, () => page.locator('#attach-seating').press('Space'))).document.seating.post_kind, 'rigid');
  assert.equal(await historyRedo.isDisabled(), true);
  assert.equal((await editAndReadPreview(page, () => historyUndo.press('Enter'))).document.seating ?? null, null);
  assert.equal((await editAndReadPreview(page, () => historyRedo.press('Space'))).document.seating.post_kind, 'rigid');

  await openPanel(page, 'panel-project', 'Enter');
  await showPanel(page, 'panel-project');
  const name = page.locator('#field-name');
  const originalName = await name.inputValue();
  await name.press('End');
  await editAndReadPreview(page, () => page.keyboard.type('X'));
  await editAndReadPreview(page, () => page.keyboard.press(shortcut + '+z'));
  assert.equal(await name.inputValue(), originalName);
  assert.equal(await page.locator('#drawing [data-seating="saddle"] path[data-saddle-shell]').count(), 1);

  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name: saved.suggestedFilename(), mimeType: 'application/json', buffer: await fs.readFile(await saved.path()),
  }));
  assert.equal(await historyUndo.isDisabled(), true);
  assert.equal(await historyRedo.isDisabled(), true);
}

async function setBuildTestEnglish(page) {
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
}

async function exerciseBuildJobs(page, english = false) {
  if (english) await setBuildTestEnglish(page);
  const label = (it, en) => english ? en : it;
  let job;
  const starts = [];
  const cancels = [];
  const retries = [];
  let missingToken = false;
  const links = {
    native: '/download/test/native', step: '/download/test/step',
    manifest: '/download/test/manifest', validation: '/download/test/validation',
    mass_report: '/download/test/mass-report', bom: '/download/test/bom',
  };
  const mockBuild = async (route) => {
    const request = route.request();
    if (!request.headers()['x-bikecraft-token']) missingToken = true;
    const endpoint = new URL(request.url()).pathname.split('/').at(-1);
    if (endpoint === 'start') {
      starts.push(request.postDataJSON());
      if (starts.length === 1) return route.abort();
      job = { job_id: 'job-test', status: 'queued', input_sha256: 'a'.repeat(64), attempt: 1, error: null };
    } else if (endpoint === 'cancel') {
      cancels.push(request.postDataJSON());
      job = { ...job, status: 'cancelling' };
    } else if (endpoint === 'retry') {
      retries.push(request.postDataJSON());
      job = { ...job, attempt: job.attempt + 1, status: 'queued', error: null };
    } else if (job.status === 'cancelling') {
      job = { ...job, status: 'cancelled' };
    } else if (job.status === 'queued') {
      if (job.attempt === 1) job = { ...job, status: 'running' };
      if (job.attempt === 2) job = { ...job, status: 'failed', error: english ? {code:'timeout', message:'Tempo massimo di generazione superato.'}
        : {code:'fixture', message:'Verifica di prova fallita.'} };
      if (job.attempt === 3) job = { ...job, status: 'complete', body_count: 12, download: links };
    }
    return route.fulfill({ json: job });
  };
  await page.route('**/api/build/**', mockBuild);

  if (!await page.locator('#panel-geometry[open]').count()) await openPanel(page, 'panel-geometry', 'Enter');
  await showPanel(page, 'panel-geometry');
  const angle = page.locator('#field-head_angle');
  const value = Number(await angle.inputValue()) + 0.25;
  const editedAngle = await editAndReadPreview(page, () => angle.fill(String(value)));
  assert.ok(Math.abs(editedAngle.ground_controls.head_angle-value)<1e-6);
  await startSolidCraft(page);
  const retry = page.getByRole('button', { name: label('Riprova 3D', 'Retry 3D build') });
  await retry.waitFor();
  if (english) await page.getByText('Build status unavailable. Could not reach the local service.', {exact:true}).waitFor();
  await retry.press('Enter');
  await page.getByText(label('SolidCraft sta generando il modello…', 'SolidCraft is building the model…'), { exact: true }).waitFor();
  assert.equal(await angle.isEditable(), true);
  assert.equal(await page.locator('#save').isEnabled(), true);
  assert.equal(await page.locator('#build-solidcraft').isDisabled(), true);
  assert.equal(await page.locator('#downloads').isVisible(), false);
  await assertNoHorizontalOverflow(page);
  await page.screenshot({ path: path.join(artifacts, label('bikecraft-ux-build-running-mobile.png', 'bikecraft-ux-build-running-english.png')) });
  assert.deepEqual(starts[0], starts[1], 'An interrupted start retries the exact same request key and snapshot');
  assert.deepEqual(starts[0].document, editedAngle.document);
  assert.equal(starts[0].core.contract_version, 1);
  await page.waitForFunction(() => JSON.parse(localStorage.getItem('bikecraft:studio-builds:v1'))?.current?.id === 'job-test');
  const reopened = await page.context().newPage();
  try {
    await reopened.route('**/api/build/**', mockBuild);
    await reopened.goto(studioUrl.href);
    await waitUntilReady(reopened);
    await reopened.getByText(label(/SolidCraft sta generando il modello/, /SolidCraft is building the model/)).waitFor();
    assert.match(await reopened.locator('#build-status').innerText(), label(/revisione precedente/, /earlier revision/));
    assert.equal(await reopened.getByRole('button', { name: label('Annulla 3D', 'Cancel 3D build') }).isEnabled(), true);
  } finally {
    await reopened.close();
  }

  await editAndReadPreview(page, () => angle.fill(String(value + 0.25)));
  assert.match(await page.locator('#build-status').innerText(), label(/revisione precedente/, /earlier revision/));
  await page.getByRole('button', { name: label('Annulla 3D', 'Cancel 3D build') }).press('Space');
  await page.getByText(label(/Annullamento della generazione/, /Cancelling the build/)).waitFor();
  await retry.waitFor();
  assert.match(await page.locator('#build-status').innerText(), label(/annullata/, /Build cancelled/));
  await retry.press('Enter');
  await page.getByText(label(/Verifica di prova fallita/, /The build exceeded its time limit/)).waitFor();
  assert.equal(await page.locator('#downloads').isVisible(), false);
  await retry.press('Enter');
  const review = page.getByRole('link', { name: label('Rivedi risultati', 'Review results') });
  await review.waitFor();
  await review.press('Enter');
  assert.match(await page.locator('#build-revision').innerText(), label(/aaaaaaaaaaaa · 12 solidi verificati/, /aaaaaaaaaaaa · 12 verified bodies/));
  assert.match(await page.locator('#build-artifact-state').innerText(), label(/revisione precedente/, /earlier revision/));
  assert.equal(await page.getByRole('link', { name: label('File STEP', 'STEP file') }).getAttribute('href'), links.step);
  assert.equal(await page.getByRole('link', { name: label('Rapporto di verifica', 'Verification report') }).getAttribute('href'), links.validation);
  assert.equal(await page.getByRole('link', { name: 'Manifest' }).getAttribute('href'), links.manifest);
  if (english) {
    const bytes = "ISO-10303-21;\n";
    await page.route("**/download/test/step", route => route.fulfill({
      contentType:"application/step", headers:{"Content-Disposition":'attachment; filename="reference.step"'}, body:bytes,
    }));
    const [file] = await Promise.all([page.waitForEvent('download'),
      page.getByRole('link', {name:'STEP file', exact:true}).press('Enter')]);
    assert.equal(file.suggestedFilename(), 'reference.step');
    assert.equal(await fs.readFile(await file.path(), 'utf8'), bytes);
  }
  assert.equal(await page.getByRole('link', { name: label('Rapporto masse', 'Mass report') }).getAttribute('href'), links.mass_report);
  assert.equal(await page.getByRole('link', { name: label('Distinta CSV', 'Bill of materials CSV') }).getAttribute('href'), links.bom);
  await page.screenshot({ path: path.join(artifacts, label('bikecraft-ux-build-review-mobile.png', 'bikecraft-ux-build-review-english.png')) });
  assert.deepEqual(cancels, [{ job_id: 'job-test' }]);
  assert.deepEqual(retries, [{ job_id: 'job-test' }, { job_id: 'job-test' }]);
  assert.equal(missingToken, false);
  await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.match(await page.locator('#build-artifact-state').innerText(), label(/ultima revisione valida/, /latest valid revision/));
  assert.equal(await page.locator('#downloads').isVisible(), true);
  await page.waitForFunction(() => {
    const record = JSON.parse(localStorage.getItem('bikecraft:studio-builds:v1'));
    return record?.lastComplete?.id === 'job-test' &&
      Object.keys(record.lastComplete).sort().join(',') === 'fingerprint,id,name,projectFingerprint';
  });
  await page.reload();
  await waitUntilReady(page);
  await review.waitFor();
  assert.equal(await page.locator('#downloads').isVisible(), false);
  await review.press('Enter');
  assert.match(await page.locator('#build-artifact-state').innerText(), label(/revisione precedente/, /earlier revision/));
  assert.equal(await page.getByRole('link', { name: label('File STEP', 'STEP file') }).getAttribute('href'), links.step);
  assert.equal(missingToken, false);
}

async function exerciseCadPreview(page) {
  await setBuildTestEnglish(page);
  const baseline = await page.evaluate(() => window.__lastPreview.document);
  const mesh = 'o top_tube\nv -40 -10 -10\nv 40 -10 -10\nv 0 10 40\nvn 0 -1 0\nf 1//1 2//1 3//1\n';
  const inputs = [];
  await page.route('**/api/build/start', route => {
    inputs.push(route.request().postDataJSON());
    return route.fulfill({json:{job_id:'mesh-test', status:'complete', input_sha256:'b'.repeat(64),
      attempt:1, body_count:1, download:{native:'/download/mesh-test/native', step:'/download/mesh-test/step',
        mesh:'/download/mesh-test/mesh'}}});
  });
  let meshRequests = 0;
  await page.route('**/download/mesh-test/mesh', route => {
    meshRequests++;
    if (meshRequests === 1) return route.fulfill({status:503,json:{code:'mesh_unavailable'}});
    return route.fulfill({contentType:'text/plain; charset=utf-8',body:mesh});
  });
  await page.evaluate(() => {
    window.__cadFrames = [];
    const original = WebGLRenderingContext.prototype.drawArrays;
    WebGLRenderingContext.prototype.drawArrays = function(mode, first, count) {
      original.call(this, mode, first, count);
      if (this.canvas.id !== 'cad-preview-canvas') return;
      const program = this.getParameter(this.CURRENT_PROGRAM);
      window.__cadFrames.push({
        count, mode,
        plane: Array.from(this.getUniform(program,this.getUniformLocation(program,'sectionPlane'))),
        orbit: Array.from(this.getUniform(program,this.getUniformLocation(program,'orbit'))),
        fit: Array.from(this.getUniform(program,this.getUniformLocation(program,'fit'))),
      });
    };
  });

  const entry = page.getByRole('button',{name:'Explore 3D model'});
  assert.equal(await entry.count(),0);
  await startSolidCraft(page);
  await revealBuildResults(page);
  await entry.waitFor();
  assert.equal(meshRequests,0);
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'CAD preview'});
  await dialog.getByRole('status').filter({hasText:'Preview unavailable.'}).waitFor();
  assert.equal(await dialog.locator('canvas').isVisible(),false);
  assert.equal(await dialog.locator('#cad-preview-measure').isVisible(),false);
  await dialog.getByRole('button',{name:'Retry',exact:true}).press('Enter');
  await dialog.getByRole('status').filter({hasText:'Preview of the generated revision.'}).waitFor();
  const canvas = dialog.getByRole('img',{name:'Interactive CAD model'});
  assert.equal(await canvas.isVisible(),true);
  const extremes = await page.evaluate(async () => {
    const {parseCadMesh} = await import('/cad-preview.js');
    const source = 'v 0 0 0\nv 4 0 0\nv 0 3 0\nv -999 0 0\nvn 0 0 1\nf 1//1 2//1 3//1\n';
    return parseCadMesh(source).extrema;
  });
  assert.deepEqual(extremes[0],[0,0,0]); // Ignore the unreferenced vertex.
  assert.deepEqual(extremes[1],[4,0,0]);
  assert.deepEqual(extremes[3],[0,3,0]);
  const lastFrame = () => page.evaluate(()=>window.__cadFrames.at(-1));
  const first = await lastFrame();
  assert.equal(first.count,3);
  await canvas.press('ArrowRight');
  assert.notDeepEqual((await lastFrame()).orbit,first.orbit);
  await canvas.press('+');
  assert.ok((await lastFrame()).fit[0] > first.fit[0]);
  await canvas.press('0');
  assert.deepEqual(await lastFrame(),first);

  const section = dialog.locator('#cad-preview-section');
  const enabled = section.getByRole('checkbox',{name:'Show section'});
  assert.equal(await enabled.isVisible(),false);
  await section.locator('summary').press('Enter');
  await enabled.press('Space');
  const meshFrame = () => page.evaluate(()=>window.__cadFrames.findLast(frame=>frame.mode===4));
  const sectionFrame = await meshFrame();
  assert.equal(sectionFrame.plane[2],1);
  assert.equal((await lastFrame()).mode,1);
  assert.equal((await lastFrame()).count,2);
  const axis = section.getByLabel('Normal axis');
  await axis.selectOption('0');
  assert.equal((await meshFrame()).plane[0],1);
  const position = section.getByLabel('Plane position');
  const previous = await position.inputValue();
  await position.press('ArrowRight');
  assert.notEqual(await position.inputValue(),previous);
  await section.getByRole('checkbox',{name:'Reverse visible side'}).press('Space');
  assert.equal((await meshFrame()).plane[0],-1);
  await enabled.press('Space');
  assert.deepEqual((await meshFrame()).plane,[0,0,0,1]);
  assert.equal(await position.isVisible(),false);
  const measure = dialog.locator('#cad-preview-measure');
  assert.equal(await measure.evaluate(node=>node.open),false);
  await measure.locator(':scope > summary').press('Enter');
  assert.equal(await measure.getByText('Approximate 3D distance: 80 mm').count(),1);
  assert.equal(await measure.locator('#cad-preview-measure-bodies').isHidden(),true);
  assert.equal(await measure.getByText('First: X -40, Y -10, Z -10 mm').count(),1);
  const firstVertex = measure.getByRole('combobox',{name:'First vertex'});
  const second = measure.getByRole('combobox',{name:'Second vertex'});
  await measure.locator(':scope > summary').press('Tab');
  assert.equal(await firstVertex.evaluate(node=>node===document.activeElement),true);
  await page.keyboard.press('Tab');
  assert.equal(await second.evaluate(node=>node===document.activeElement),true);
  await second.selectOption('5');
  await measure.getByText('Approximate 3D distance: 67.08 mm').waitFor();
  assert.equal(await measure.getByText('Second: X 0, Y 10, Z 40 mm').count(),1);
  assert.equal(await measure.getByText('Differences: ΔX 40, ΔY 20, ΔZ 50 mm').count(),1);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node=>node.scrollWidth <= node.clientWidth + 1),true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node=>node===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),baseline);
  assert.equal(meshRequests,2);
  assert.equal(inputs.length,1);

  await showPanel(page, 'panel-geometry');
  const reach = page.locator('#field-reach');
  const modifiedReach = Number(await reach.inputValue()) + 2;
  await editAndReadPreview(page,()=>reach.fill(String(modifiedReach)));
  await entry.press('Enter');
  assert.match(await dialog.locator('#cad-preview-stale').innerText(),/earlier revision/i);
  await dialog.getByRole('status').filter({hasText:'Preview of the generated revision.'}).waitFor();
  assert.equal(await dialog.locator('#cad-preview-measure').evaluate(node=>node.open),false);
  await dialog.locator('#cad-preview-measure > summary').press('Enter');
  await dialog.getByText('Approximate 3D distance: 80 mm').waitFor();
  await page.keyboard.press('Escape');
}

async function exerciseCadBodyMeasurement(page) {
  await setBuildTestEnglish(page);
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-large-text').press('Space');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  const mesh = [
    'o front', 'v 0 0 0', 'v 4 0 0', 'v 0 3 0', 'vn 0 0 1', 'f 1//1 2//1 3//1',
    'o rear', 'v 10 5 2', 'v 14 5 2', 'v 10 8 2', 'f 4//1 5//1 6//1',
    'o empty',
  ].join('\n');
  await page.route('**/api/build/start', route => route.fulfill({
    json:{job_id:'body-test',status:'complete',input_sha256:'c'.repeat(64),
      attempt:1,body_count:2,download:{mesh:'/download/body-test/mesh'}},
  }));
  await page.route('**/download/body-test/mesh', route => route.fulfill({body:mesh}));
  await startSolidCraft(page);
  await revealBuildResults(page);
  const entry = page.locator('#open-cad-preview');
  await entry.waitFor();
  await entry.press('Enter');
  const dialog = page.locator('#cad-preview-dialog');
  const measure = dialog.locator('#cad-preview-measure');
  const group = measure.locator('#cad-preview-measure-bodies');
  const ready = dialog.getByRole('status').filter({hasText:'Preview of the generated revision.'});
  await ready.waitFor();
  await measure.locator(':scope > summary').press('Enter');
  const distance = measure.getByRole('status');
  await distance.filter({hasText:'Approximate 3D distance: 15 mm'}).waitFor();
  const firstVertex = measure.getByRole('combobox',{name:'First vertex'});
  assert.equal(await firstVertex.evaluate(el=>el.getAttribute('aria-describedby')), 'cad-preview-measure-help');
  assert.match(await firstVertex.ariaSnapshot(), /combobox "First vertex"/);
  assert.match(await distance.ariaSnapshot(), /status[\s\S]*Approximate 3D distance: 15 mm/);
  assert.equal(await distance.evaluate(el=>getComputedStyle(el).fontSize), '15px');
  assert.equal(await group.getAttribute('open'),null);
  await group.locator('summary').press('Space');
  const first = group.getByRole('combobox',{name:'First body'});
  const second = group.getByRole('combobox',{name:'Second body'});
  await group.locator('summary').press('Tab');
  assert.equal(await first.evaluate(el=>el===document.activeElement),true);
  assert.deepEqual(await first.locator('option').allTextContents(),['Whole mesh','front','rear']);
  await first.selectOption({label:'rear'});
  await second.selectOption({label:'front'});
  await distance.filter({hasText:'Approximate 3D distance: 8.06 mm'}).waitFor();
  await measure.getByText('First: X 10, Y 5, Z 2 mm',{exact:true}).waitFor();
  await measure.getByText('Second: X 4, Y 0, Z 0 mm',{exact:true}).waitFor();
  await second.selectOption({label:'rear'});
  await group.locator('summary').press('Enter');
  await measure.getByText('Approximate 3D distance: 4 mm',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  assert.ok(await dialog.evaluate(node=>node.scrollWidth <= node.clientWidth + 1));
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await entry.press('Enter');
  await ready.waitFor();
  await measure.locator(':scope > summary').press('Enter');
  await measure.getByText('Approximate 3D distance: 15 mm',{exact:true}).waitFor();
  await page.keyboard.press('Escape');
}

async function exerciseBuildUpdates(page, english = false) {
  const label = (it, en) => english ? en : it;
  const starts = [];
  const statusQueries = [];
  const makeJob = (id, character, properties = {}) => ({
    job_id: id, status: 'complete', input_sha256: character.repeat(64), attempt: 1, body_count: 12,
    update_eligible: true,
    download: { native: `/download/${id}/native`, step: `/download/${id}/step`, manifest: `/download/${id}/manifest` },
    ...properties,
  });
  const original = makeJob('original', 'a');
  const updated = makeJob('updated', 'b', {
    source_job_id: original.job_id,
    source: { job_id: original.job_id, attempt: 1, input_sha256: original.input_sha256, manifest_sha256: 'f'.repeat(64) },
    update_summary: { preserved: ['wheel'], added: ['stem'], removed: [], replaced: ['frame', 'fork'] },
  });
  updated.download.update_report = '/download/updated/update-report';
  updated.download.source_native = '/download/updated/source-native';
  updated.download.source_step = '/download/updated/source-step';
  updated.download.source_manifest = '/download/updated/source-manifest';
  const fresh = makeJob('fresh', 'c', { update_eligible: false });
  const statuses = { original, updated, fresh };
  await page.route('**/api/build/**', async (route) => {
    const request = route.request();
    assert.ok(request.headers()['x-bikecraft-token']);
    if (request.method() === 'GET') {
      const id = new URL(request.url()).searchParams.get('id');
      statusQueries.push(id);
      return route.fulfill({ json: statuses[id] });
    }
    starts.push(request.postDataJSON());
    switch (starts.length) {
      case 1: return route.fulfill({ json: original });
      case 2: return route.abort();
      case 3: return route.fulfill({ json: updated });
      case 4: return route.fulfill({ status: 409, json: { code: 'job_conflict', error: 'Richiesta in conflitto.' } });
      case 5: return route.fulfill({ status: 409, json: { code: 'source_unavailable', error: 'Revisione di origine non disponibile.' } });
      case 6: return route.fulfill({ json: fresh });
      default: throw new Error('Unexpected build start');
    }
  });

  await page.goto(studioUrl.href);
  await waitUntilReady(page);
  if (english) {
    await setBuildTestEnglish(page);
    // A fresh launch titles the starting project in the interface language (#149):
    // start from the English starter so the reload below reopens the same project.
    await page.reload();
    await waitUntilReady(page);
  }
  const build = page.locator('#build');
  const revision = page.locator('#build-revision');
  await showPanel(page, 'panel-geometry');
  const angle = page.locator('#field-head_angle');
  const baseline = Number(await angle.inputValue());
  // The topbar button keeps its name; the SolidCraft choice says whether it generates or updates.
  const waitBuildLabel = (name) => page.locator('#build-solidcraft').filter({ hasText: name === label('Aggiorna 3D', 'Update 3D')
    ? label('Aggiorna con SolidCraft', 'Update with SolidCraft') : label('Genera con SolidCraft', 'Generate with SolidCraft') }).waitFor({ state: 'attached' });
  await waitBuildLabel(label('Genera 3D', 'Generate 3D'));
  await startSolidCraft(page);
  await revealBuildResults(page);
  await revision.filter({ hasText: /aaaaaaaaaaaa/ }).waitFor();
  assert.equal(starts[0].source_job_id, undefined);
  const edited = await editAndReadPreview(page, () => angle.fill(String(baseline + 0.25)));
  await waitBuildLabel(label('Aggiorna 3D', 'Update 3D'));
  await startSolidCraft(page);
  const dialog = page.getByRole('dialog', { name: label('Aggiorna modello 3D', 'Update 3D model') });
  await dialog.waitFor();
  assert.match(await dialog.locator('#build-source-description').textContent(), /aaaaaaaaaaaa/);
  assert.equal(await dialog.getByRole('button', { name: label('Genera da zero', 'Build from scratch') }).isEnabled(), true);
  assert.equal(await dialog.getByRole('button', { name: label('Aggiorna 3D', 'Update 3D') }).evaluate((button) => document.activeElement === button), true);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
  if (english) await dialog.screenshot({path:path.join(artifacts, 'bikecraft-ux-build-options-english.png'), scale:'css'});
  else await page.screenshot({path:path.join(artifacts, 'bikecraft-ux-build-options-mobile.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
  assert.equal(starts.length, 1);
  assert.ok(Math.abs(edited.ground_controls.head_angle-baseline-0.25)<1e-6);
  assert.equal(Number(await angle.inputValue()),Number(edited.ground_controls.head_angle.toFixed(2)));
  assert.equal(await build.evaluate((button) => document.activeElement === button), true);

  await startSolidCraft(page);
  await dialog.getByRole('button', { name: label('Aggiorna 3D', 'Update 3D') }).press('Enter');
  const retry = page.locator('#retry-build');
  await retry.waitFor();
  await retry.press('Enter');
  await revealBuildResults(page);
  await page.locator('#build-update-summary').waitFor();
  assert.equal(await page.locator('#build-update-summary').textContent(), label('Parti CAD · 1 conservate · 1 aggiunte · 0 rimosse · 2 sostituite', 'CAD parts · 1 preserved · 1 added · 0 removed · 2 replaced'));
  assert.equal(await page.locator('#build-update-report').getAttribute('href'), updated.download.update_report);
  assert.equal(await page.locator('#native').getAttribute('href'), updated.download.native);
  assert.equal(starts[1].source_job_id, original.job_id);
  assert.deepEqual(starts[1].document, edited.document);
  assert.deepEqual(starts[2], starts[1], 'Update start retry keeps source, snapshot, and request key');
  assert.notEqual(starts[0].idempotency_key, starts[1].idempotency_key);
  await page.locator('#review-build').press('Enter');
  await page.locator('#build-source-artifacts summary').press('Space');
  assert.equal(await page.locator('#build-source-native').getAttribute('href'), updated.download.source_native);
  if (english) {
    await page.getByRole('heading', {name:'3D results', exact:true}).waitFor();
    await page.getByText('Source revision · aaaaaaaaaaaa', {exact:true}).waitFor();
    assert.equal(await page.getByRole('link', {name:'Source SolidCraft file'}).getAttribute('href'), updated.download.source_native);
  }
  await assertNoHorizontalOverflow(page);
  await page.screenshot({ path: path.join(artifacts, label('bikecraft-ux-build-update-review-mobile.png', 'bikecraft-ux-build-update-review-english.png')) });
  await page.waitForFunction(() =>
    JSON.parse(localStorage.getItem('bikecraft:studio-builds:v1'))?.lastComplete?.id === 'updated');

  // The original job now points to a different attempt. Only the child's
  // frozen source links describe the exact attempt used for the update.
  statuses.original = makeJob('original', 'a', { attempt: 2, download: { native: '/download/original/attempt-2/native' } });
  await page.reload();
  await waitUntilReady(page);
  await revealBuildResults(page);
  await page.locator('#build-update-summary').waitFor();
  await page.locator('#build-source-artifacts summary').press('Space');
  assert.equal(await page.locator('#build-source-step').getAttribute('href'), updated.download.source_step);
  assert.equal(await page.locator('#build-source-manifest').getAttribute('href'), updated.download.source_manifest);
  assert.deepEqual(statusQueries, [updated.job_id], 'Reload does not query the mutable origin job');
  await waitBuildLabel(label('Aggiorna 3D', 'Update 3D'));
  await page.locator('#new').press('Enter');
  await page.locator('#new-name').fill(edited.effective_geometry.name);
  await page.locator('#create-project').press('Enter');
  await page.locator('#new-project').waitFor({ state: 'hidden' });
  await waitUntilReady(page);
  await waitBuildLabel(label('Genera 3D', 'Generate 3D'));
  assert.equal(await page.locator('#native').getAttribute('href'), updated.download.native);

  await page.reload();
  await waitUntilReady(page);
  await waitBuildLabel(label('Aggiorna 3D', 'Update 3D'));
  await startSolidCraft(page);
  await dialog.getByRole('button', { name: label('Aggiorna 3D', 'Update 3D') }).press('Enter');
  await page.locator('#fresh-build-recovery').waitFor();
  assert.match(await page.locator('#build-status').textContent(), label(/Richiesta in conflitto/, /The request conflicts with the build job or revision/));
  assert.equal(starts.length, 4);
  assert.equal(starts[3].source_job_id, updated.job_id);
  assert.equal(await page.locator('#native').getAttribute('href'), updated.download.native);
  assert.equal(await page.locator('#retry-build').isVisible(), false);
  await startSolidCraft(page);
  await dialog.getByRole('button', { name: label('Aggiorna 3D', 'Update 3D') }).press('Enter');
  await page.locator('#build-status').filter({ hasText: label('Revisione di origine non disponibile.', 'The source revision is unavailable.') }).waitFor();
  assert.equal(starts.length, 5, 'A rejected update does not launch a fresh build');
  assert.equal(starts[4].source_job_id, updated.job_id);
  assert.notEqual(starts[4].idempotency_key, starts[3].idempotency_key);
  assert.equal(await page.locator('#native').getAttribute('href'), updated.download.native);
  assert.equal(await page.locator('#retry-build').isVisible(), false);
  await page.locator('#fresh-build-recovery').press('Enter');
  await revealBuildResults(page);
  await revision.filter({ hasText: /cccccccccccc/ }).waitFor();
  assert.equal(starts[5].source_job_id, undefined);
  assert.notEqual(starts[5].idempotency_key, starts[4].idempotency_key);
  await showGeometry(page);
  await editAndReadPreview(page, () => angle.fill(String(baseline + 0.5)));
  await waitBuildLabel(label('Genera 3D', 'Generate 3D'));
}

async function exerciseWorkshop(page) {
  const road = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  await openPanel(page,'panel-tubes','Enter');
  const entry = page.locator('#open-workshop');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Quote d’officina'});
  const fixture = dialog.getByRole('button',{name:'Attrezzaggio'});
  const cutlist = dialog.getByRole('button',{name:'Distinta di taglio'});
  const setup = dialog.locator('#workshop-setup');
  const exportButton = dialog.locator('#workshop-download');
  const coords = dialog.getByRole('table',{name:'Coordinate di attrezzaggio'});
  await coords.waitFor();
  assert.equal(await fixture.evaluate(node => node === document.activeElement),true);
  assert.equal(await setup.evaluate(node => node.open),false);
  assert.equal(await coords.getByRole('row').count(),14);
  assert.equal(await coords.locator('td').evaluateAll(cells => cells.every(cell => cell.scrollWidth <= cell.clientWidth)),true);
  const sequence = await page.evaluate(() => window.__previewSequence);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-workshop-fixture-mobile.png')});
  await setup.locator('summary').press('Enter');
  await dialog.getByLabel('Prolunga inferiore (mm)').fill('-80');
  await dialog.getByLabel('Prolunga superiore (mm)').fill('-80');
  assert.equal(await exportButton.isDisabled(),true);
  const calculate = dialog.getByRole('button',{name:'Ricalcola quote'});
  await calculate.press('Enter');
  await dialog.getByText('I due appoggi devono rimanere in ordine.',{exact:false}).waitFor();
  await cutlist.press('Enter');
  const tubes = dialog.getByRole('table',{name:'Lunghezze dei tubi'});
  assert.equal(await tubes.getByRole('row').count(),10);
  const cutDownload = page.waitForEvent('download');
  await exportButton.press('Enter');
  const cut = await cutDownload;
  assert.equal(cut.suggestedFilename(),'distinta-taglio.csv');
  assert.match(await fs.readFile(await cut.path(),'utf8'), /"down_tube","catalog_stock"/);
  const details = dialog.locator('#workshop-member-details');
  await details.locator('summary').press('Enter');
  await dialog.getByText('Ingombro assiale campionato',{exact:true}).waitFor();
  await dialog.getByText('Distanza sul bordo esterno alto',{exact:true}).waitFor();
  await dialog.getByText('Distanza sul bordo esterno basso',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await details.screenshot({path:path.join(artifacts,'bikecraft-ux-workshop-cutlist-mobile.png')});
  await fixture.press('Enter');
  await dialog.getByRole('button',{name:'Ripristina'}).press('Enter');
  await dialog.getByText('Quote aggiornate.',{exact:true}).waitFor();
  const origin = dialog.getByLabel('Origine');
  await origin.selectOption('rear_axle');
  await dialog.getByLabel('Inclinazione dima (°)').fill('12');
  await dialog.getByLabel('Prolunga inferiore (mm)').fill('15');
  await calculate.press('Enter');
  await dialog.getByText('Quote aggiornate.',{exact:true}).waitFor();
  const axle = coords.getByRole('row',{name:/Centro asse posteriore/});
  assert.deepEqual(await axle.getByRole('cell').allTextContents(),['0','0','0']);
  const fixtureDownload = page.waitForEvent('download');
  await exportButton.press('Enter');
  const file = await fixtureDownload;
  assert.equal(file.suggestedFilename(),'quote-attrezzaggio.csv');
  assert.match(await fs.readFile(await file.path(),'utf8'), /"rear_axle","12.000000","15.000000"/);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-workshop');
  assert.equal(await page.evaluate(() => window.__previewSequence),sequence);

  // Reopen with a pointer and deliver a late close notification from the
  // previous session while the new report is being displayed.
  await entry.press('Enter');
  await coords.waitFor();
  await dialog.locator('#workshop-close').click();
  await entry.click();
  await dialog.dispatchEvent('close');
  await coords.waitFor();
  assert.equal(await fixture.getAttribute('aria-pressed'), 'true');
  await cutlist.press('Enter');
  assert.equal(await details.evaluate(node => node.open), false);
  await details.locator('summary').press('Enter');
  await details.locator('#workshop-member').selectOption('seatstay_left');
  assert.equal(await details.locator('#workshop-member').inputValue(), 'seatstay_left');
  assert.ok(await details.locator('#workshop-member-summary dt').count() > 0);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-workshop');
}

async function exerciseWorkshopCncEnglish(page) {
  const road = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  const original = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page, 'panel-tubes', 'Enter');
  await page.getByRole('button', {name:'Dimensions and cut list'}).press('Enter');
  const workshop = page.getByRole('dialog', {name:'Workshop dimensions'});
  const coords = workshop.getByRole('table', {name:'Fixture coordinates'});
  await coords.waitFor();
  await workshop.getByText('Fixture setup', {exact:true}).press('Enter');
  await workshop.getByLabel('Lower extension (mm)').fill('-80');
  await workshop.getByLabel('Upper extension (mm)').fill('-80');
  await workshop.getByRole('button', {name:'Recalculate dimensions'}).press('Enter');
  await workshop.getByRole('status').filter({hasText:'The two supports must remain in order.'}).waitFor();
  await workshop.getByRole('button', {name:'Reset'}).press('Enter');
  await workshop.getByText('Dimensions updated.', {exact:true}).waitFor();
  const [csv] = await Promise.all([page.waitForEvent('download'), workshop.getByRole('button', {name:'Download dimensions CSV'}).press('Enter')]);
  assert.match(await fs.readFile(await csv.path(),'utf8'), /bb_center/);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-workshop');
  await page.locator('#open-miter-cnc').press('Enter');
  await page.getByRole('dialog', {name:'CNC mitre simulation'}).waitFor();
  const cnc = page.locator('#miter-cnc-dialog');
  const calculate = cnc.getByRole('button', {name:'Calculate path'});
  const output = cnc.getByRole('button', {name:'Download simulation G-code'});
  const profile = JSON.parse(await fs.readFile(path.resolve(__dirname, '../src/bikecraft/studio_assets/miter-cnc-example.json'), 'utf8'));
  const upload = data => cnc.getByLabel('Machine profile JSON').setInputFiles({name:'machine.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(data))});
  await upload({...profile, a_range_deg:[-10,100]});
  await calculate.press('Enter');
  await cnc.getByRole('alert').filter({hasText:'exceeds the declared X or A travel'}).waitFor();
  await setStudioLanguage(page, 'it');
  await cnc.getByRole('alert').filter({hasText:'corsa dichiarata'}).waitFor();
  await setStudioLanguage(page, 'en');
  await cnc.getByRole('alert').filter({hasText:'exceeds the declared X or A travel'}).waitFor();
  assert.equal(await output.isDisabled(), true);
  await upload(profile);
  await calculate.press('Enter');
  await cnc.getByRole('status').filter({hasText:'Path ready for backplot.'}).waitFor();
  assert.equal(await cnc.locator('#cnc-plot polyline').count(), 2);
  const [file] = await Promise.all([page.waitForEvent('download'), output.press('Enter')]);
  assert.match(await fs.readFile(await file.path(),'utf8'), /SIMULATION ONLY.*\n[\s\S]*G93\nG1 X/);
  await assertNoHorizontalOverflow(page);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'open-miter-cnc');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
}

async function exerciseDrawingSheet(page) {
  const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const entry = page.getByRole('button',{name:'Tavola in scala'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Tavola in scala'});
  const format = dialog.getByLabel('Formato',{exact:true});
  const scale = dialog.locator('#sheet-scale');
  const advanced = dialog.locator('#sheet-advanced');
  const calculate = dialog.getByRole('button',{name:'Prepara tavola'});
  const save = dialog.getByRole('button',{name:'Scarica tavola SVG'});
  const status = dialog.locator('#sheet-status');
  assert.equal(await format.evaluate(el => el === document.activeElement),true);
  assert.equal(await advanced.evaluate(el => el.open),false);
  assert.equal(await save.isDisabled(),true);
  await scale.fill('5');
  await calculate.press('Enter');
  await status.filter({hasText:'Il foglio offre'}).waitFor();
  assert.equal(await scale.inputValue(),'5');
  assert.equal(await save.isDisabled(),true);
  await scale.fill('10');
  await advanced.locator('summary').press('Enter');
  await dialog.getByLabel('Titolo',{exact:true}).fill('Tavola collaudo');
  await advanced.locator('summary').press('Enter');
  await dialog.getByLabel('Unità quote',{exact:true}).selectOption('in');
  await calculate.press('Enter');
  await dialog.getByText('Anteprima tavola',{exact:true}).waitFor();
  assert.equal(await dialog.locator('#sheet-result-title').evaluate(el => el === document.activeElement),true);
  assert.match(await dialog.locator('#sheet-measures').textContent(),/Scala 1:10 · Quote in pollici/);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-sheet-mobile.png')});
  const [file] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  assert.equal(file.suggestedFilename(),'tavola-laterale.svg');
  const content = await fs.readFile(await file.path(),'utf8');
  assert.match(content,/width="297mm" height="210mm"/);
  assert.match(content,/Tavola collaudo/);
  assert.match(content,/paper-ruler-50mm/);
  assert.doesNotMatch(content,/data-drag=/);
  const pdfTransfers = [];
  page.on('request', request => {
    if (request.url().includes('/wasm/bikecraft_sheet_pdf')) pdfTransfers.push(request.url());
  });
  const downloadPdf = dialog.getByRole('button',{name:'Scarica PDF',exact:true});
  const [single] = await Promise.all([page.waitForEvent('download'), downloadPdf.press('Enter')]);
  assert.equal(single.suggestedFilename(),'tavola-laterale.pdf');
  assert.match(await fs.readFile(await single.path(),'latin1'),/^%PDF-1.7/);
  assert.equal(pdfTransfers.length,2);
  const sheetImage = dialog.locator('#sheet-image');
  assert.equal(await sheetImage.evaluate(el => el.open), false);
  await sheetImage.locator('summary').press('Enter');
  const dpi = sheetImage.getByLabel('Risoluzione (dpi)');
  const saveImage = sheetImage.getByRole('button',{name:'Scarica immagine della tavola'});
  await dpi.fill('301');
  assert.equal(await saveImage.isDisabled(), true);
  await dpi.fill('150');
  const [raster] = await Promise.all([page.waitForEvent('download'), saveImage.press('Enter')]);
  assert.equal(raster.suggestedFilename(), 'tavola-laterale.png');
  const rasterBytes = await fs.readFile(await raster.path());
  assert.deepEqual([rasterBytes.readUInt32BE(16), rasterBytes.readUInt32BE(20)], [1754, 1240]);
  const density = rasterBytes.indexOf('pHYs');
  assert.equal(rasterBytes.readUInt32BE(density + 4), 5906);
  assert.equal(pdfTransfers.length, 2);
  await sheetImage.locator('summary').press('Enter');
  const multipage = dialog.locator('#sheet-pdf-batch');
  assert.equal(await multipage.evaluate(el => el.open),false);
  await multipage.locator('#sheet-pdf-summary').press('Enter');
  await multipage.getByRole('button',{name:'Aggiungi la tavola corrente'}).press('Enter');
  await format.selectOption('letter');
  assert.equal(await save.isDisabled(),true);
  assert.equal(await downloadPdf.isDisabled(),true);
  assert.equal(await dialog.locator('#sheet-result').isVisible(),false);
  await dialog.getByLabel('Orientamento',{exact:true}).selectOption('portrait');
  const json = multipage.getByLabel('Aggiungi progetti JSON',{exact:true});
  await json.setInputFiles({name:'errore.json',mimeType:'application/json',buffer:Buffer.from('bad')});
  await dialog.locator('#sheet-pdf-status').filter({hasText:'Il file JSON non è leggibile.'}).waitFor();
  assert.equal(await multipage.locator('li').count(),1);
  const gravel = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/gravel.json');
  await page.route('**/wasm/bikecraft_sheet_pdf*', route => route.abort());
  await json.setInputFiles(gravel);
  await multipage.locator('li').nth(1).filter({hasText:'gravel.json'}).waitFor();
  await multipage.getByRole('button',{name:'Sposta su pagina 2'}).press('Enter');
  assert.match(await multipage.locator('li').first().textContent(), /gravel.json.*Letter/);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-sheet-pdf-mobile.png')});
  const [multi] = await Promise.all([page.waitForEvent('download'),
    multipage.getByRole('button',{name:'Scarica PDF multiprogetto'}).press('Enter')]);
  assert.equal(multi.suggestedFilename(),'tavole-bikecraft.pdf');
  const bytes = await fs.readFile(await multi.path(),'latin1');
  const pageSizes = [...bytes.matchAll(/\/MediaBox\s*\[0 0 ([\d.]+) ([\d.]+)\]/g)]
    .map(([, width, height]) => [Math.round(Number(width)), Math.round(Number(height))]);
  assert.deepEqual(pageSizes, [[612, 792], [842, 595]]);
  await multipage.getByRole('button',{name:'Rimuovi pagina 1'}).press('Enter');
  assert.equal(await multipage.locator('li').count(),1);
  const folder = await fs.mkdtemp(path.join(artifacts,'batch-fixture-'));
  try {
    await fs.copyFile(gravel, path.join(folder,'zeta.json'));
    await fs.copyFile(path.join(path.dirname(gravel),'road.json'), path.join(folder,'alfa.json'));
    await fs.writeFile(path.join(folder,'note.txt'),'nota');
    await fs.mkdir(path.join(folder,'subfolder'));
    await fs.copyFile(gravel, path.join(folder,'subfolder','ignored.json'));
    const input = multipage.getByLabel('Aggiungi cartella di progetti JSON',{exact:true});
    await input.setInputFiles(folder);
    await multipage.locator('li').nth(2).filter({hasText:'zeta.json'}).waitFor();
    assert.match(await multipage.locator('li').nth(1).textContent(),/alfa.json/);
    const zipOptions = multipage.locator('#sheet-batch-options');
    assert.equal(await zipOptions.evaluate(el => el.open),false);
    await zipOptions.locator('summary').press('Enter');
    await zipOptions.getByLabel('Formato delle tavole').selectOption('pdf');
    await assertNoHorizontalOverflow(page);
    await zipOptions.locator('summary').scrollIntoViewIfNeeded();
    await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-batch-mobile.png')});
    const [archive] = await Promise.all([page.waitForEvent('download'),
      zipOptions.getByRole('button',{name:'Scarica ZIP'}).press('Enter')]);
    assert.equal(archive.suggestedFilename(),'tavole-bikecraft.zip');
    const inspect = [
      'import json, sys, zipfile',
      'with zipfile.ZipFile(sys.argv[1]) as z:',
      '    assert z.testzip() is None',
      '    m = json.loads(z.read("manifest.json"))',
      '    assert all(z.read(p["file"]).startswith(b"%PDF") for p in m["files"])',
      '    print(json.dumps(m))',
    ].join('\n');
    const python = process.env.BIKECRAFT_PYTHON || 'python3';
    const manifest = JSON.parse(execFileSync(python,['-c',inspect,await archive.path()],{encoding:'utf8'}));
    assert.deepEqual(manifest.files.map(row => row.sheet.paper),['A4','Letter','Letter']);
    assert.deepEqual(manifest.files.slice(1).map(row => row.file),['02-alfa-side.pdf','03-zeta-side.pdf']);
  } finally {
    await fs.rm(folder,{recursive:true,force:true});
  }
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement),true);
}

async function exerciseDrawingView(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,'road.json')));
  const board = page.getByRole('group',{name:'Vista del disegno',exact:true});
  const svg = board.locator(':scope > svg');
  const measure = () => svg.evaluate(el => {
    const t = el.getScreenCTM();
    return {scale:t.a,x:t.e,y:t.f,box:el.getAttribute('viewBox')};
  });
  const near = (actual, expected) => assert.ok(Math.abs(actual-expected)<.002, actual+' vs '+expected);
  const controls = page.locator('#drawing-view-tools');
  assert.equal(await controls.evaluate(el=>el.open),false);
  const base = await measure();
  await controls.locator('summary').press('Enter');
  await controls.getByRole('button',{name:'Aumenta zoom'}).press('Enter');
  const zoomed = await measure();
  near(zoomed.scale,base.scale*1.25);
  await board.scrollIntoViewIfNeeded();
  const point = await svg.evaluate(el=>{
    const screen = new DOMPoint(120,-250).matrixTransform(el.getScreenCTM());
    return [screen.x,screen.y];
  });
  assert.ok(await board.evaluate((el,[x,y])=>el.contains(document.elementFromPoint(x,y)),point));
  await page.mouse.move(...point);
  await page.keyboard.down('Alt');
  await page.mouse.wheel(0,-150);
  await page.keyboard.up('Alt');
  await page.waitForFunction(previous => document.querySelector('#drawing > svg').getScreenCTM().a > previous,zoomed.scale);
  const reprojected = await svg.evaluate(el=>{
    const p = new DOMPoint(120,-250).matrixTransform(el.getScreenCTM());
    return [p.x,p.y];
  });
  assert.ok(Math.hypot(reprojected[0]-point[0],reprojected[1]-point[1])<2);
  const pan = controls.getByRole('button',{name:'Sposta vista'});
  await pan.press('Enter');
  await board.scrollIntoViewIfNeeded();
  const beforePan = await measure();
  const box = await board.boundingBox();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
  await page.mouse.down();
  await page.mouse.move(box.x+box.width/2+32,box.y+box.height/2+16);
  await page.mouse.up();
  const panned = await measure();
  near(panned.scale,beforePan.scale);
  near(panned.x-beforePan.x,32);
  near(panned.y-beforePan.y,16);
  await board.press('Escape');
  assert.equal(await pan.getAttribute('aria-pressed'),'false');
  await board.press('ArrowRight');
  near((await measure()).x-panned.x,-40);
  const lock = controls.getByRole('button',{name:'Blocca scala vista'});
  await lock.press('Enter');
  const locked = await measure();
  await showGeometry(page);
  const resized = await editAndReadPreview(page, () => page.locator('#field-reach').fill('405'));
  near((await measure()).scale,locked.scale);
  await editAndReadPreview(page, () => page.locator('[data-view=top]').press('Enter'));
  near((await measure()).scale,locked.scale);
  await page.setViewportSize({width:720,height:844});
  await page.waitForFunction(scale=>Math.abs(document.querySelector('#drawing > svg').getScreenCTM().a-scale)<.002,locked.scale);
  const [project] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const saved = JSON.parse(await fs.readFile(await project.path(),'utf8'));
  assert.equal(saved.geometry.reach,resized.effective_geometry.reach);
  assert.ok(Math.abs(resized.ground_controls.reach-405) < 1e-6);
  assert.equal(Object.hasOwn(saved,'viewBox'),false);
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,'gravel.json')));
  near((await measure()).scale,locked.scale);
  await editAndReadPreview(page, () => page.locator('[data-view=side]').press('Enter'));
  const framed = await measure();
  near(framed.scale,locked.scale);
  await board.press('ArrowRight');
  const crop = await measure();
  await page.setViewportSize({width:390,height:844});
  await page.waitForFunction(scale=>Math.abs(document.querySelector('#drawing > svg').getScreenCTM().a-scale)<.002,locked.scale);
  await assertNoHorizontalOverflow(page);
  await controls.screenshot({path:path.join(artifacts,'bikecraft-ux-view-scale-mobile.png')});

  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const dialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const [file] = await Promise.all([page.waitForEvent('download'),dialog.getByRole('button',{name:'Scarica SVG'}).press('Enter')]);
  const exported = await fs.readFile(await file.path(),'utf8');
  assert.notEqual(exported.match(/viewBox="([^"]+)"/)[1],crop.box);
  async function viewportPng() {
    await dialog.locator('#drawing-export-raster > summary').press('Enter');
    await dialog.getByLabel('Inquadratura').selectOption('viewport');
    const [image] = await Promise.all([page.waitForEvent('download'),
      dialog.getByRole('button',{name:'Scarica immagine'}).press('Enter')]);
    return fs.readFile(await image.path());
  }
  const croppedPng = await viewportPng();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-drawing-export');
  await lock.press('Enter');
  assert.equal(await lock.getAttribute('aria-pressed'),'false');
  await board.press('0');
  const fit = await measure();
  assert.equal(exported.match(/viewBox="([^"]+)"/)[1],fit.box);
  assert.match(await controls.locator('#drawing-view-scale').textContent(),/^100%/);
  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const fittedPng = await viewportPng();
  assert.deepEqual(croppedPng.subarray(16,24),fittedPng.subarray(16,24));
  assert.notDeepEqual(croppedPng,fittedPng);
  await page.keyboard.press('Escape');
}

async function exerciseDrawingToolsEnglish(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  const initial = await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(fixture));
  const parts = page.locator('#drawing-parts');
  await parts.locator(':scope > summary').press('Enter');
  await parts.getByRole('checkbox',{name:'Tubo sterzo',exact:true}).press('Space');
  await parts.getByLabel('Dettaglio anteriore',{exact:true}).selectOption('tire');
  const svg = page.locator('#drawing > svg');
  const framing = await svg.getAttribute('viewBox');
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  assert.equal(await parts.evaluate(el=>el.open),true);
  assert.equal(await parts.getByRole('checkbox',{name:'Head tube',exact:true}).isChecked(),false);
  const detail = parts.getByLabel('Front wheel detail',{exact:true});
  assert.equal(await detail.inputValue(),'tire');
  assert.equal(await detail.locator('option:checked').textContent(),'Tyre only');
  assert.equal(await svg.locator('[data-view-part="head_tube"]').getAttribute('display'),'none');
  assert.equal(await svg.getAttribute('viewBox'),framing);
  await parts.getByRole('button',{name:'Frame and fork',exact:true}).press('Enter');
  await parts.getByRole('status').filter({hasText:'Frame and fork preset applied.'}).waitFor();
  await parts.getByRole('button',{name:'Reset visibility',exact:true}).press('Enter');
  await parts.getByRole('status').filter({hasText:'Standard Studio visibility restored in all views.'}).waitFor();
  assert.equal(await detail.inputValue(),'complete');
  assert.equal(await parts.getByRole('checkbox',{name:'Head tube',exact:true}).isChecked(),true);
  await assertNoHorizontalOverflow(page);

  const entry = page.locator('#open-sheet');
  await entry.press('Enter');
  const sheet = page.locator('#sheet-dialog');
  const scale = sheet.locator('#sheet-scale');
  const prepare = sheet.locator('#sheet-calculate');
  await scale.fill('1');
  await prepare.press('Enter');
  const status = sheet.locator('#sheet-status');
  await status.filter({hasText:'Choose a larger sheet or reduce the scale.'}).waitFor();
  assert.equal(await scale.inputValue(),'1');
  await scale.fill('10');
  await prepare.press('Enter');
  await sheet.locator('#sheet-result-title').waitFor();
  const [file] = await Promise.all([page.waitForEvent('download'),sheet.locator('#sheet-download').press('Enter')]);
  const output = await fs.readFile(await file.path(),'utf8');
  assert.match(output,/Vista laterale/);
  assert.equal(await sheet.locator('#sheet-language').inputValue(),'it');
  await assertNoHorizontalOverflow(page);
  await page.keyboard.press('Escape');
  await sheet.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el=>el===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),initial.document);
}

async function exerciseGeometryReviewEnglish(page) {
  const selectView = name => editAndReadPreview(page,()=>page.locator(`[data-view=${name}]`).press('Enter'));
  const preview = () => page.evaluate(()=>window.__lastPreview);
  await selectView('top');
  await openPanel(page,'panel-drivetrain','Enter');
  await editAndReadPreview(page,()=>mountDrivetrain(page));
  const chainline = page.locator('#plan-chainline');
  const mode = chainline.getByLabel('Riferimento');
  const offset = chainline.locator('#plan-chainline-offset');
  await chainline.locator('summary').press('Enter');
  await mode.selectOption('mean');
  await chainline.getByRole('checkbox',{name:'Mostra quote nel disegno'}).press('Space');
  assert.equal(await offset.innerText(),'+5,0 mm');
  const baseline = await preview();

  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  assert.equal(await chainline.getByText('Chainline in plan view',{exact:true}).isVisible(),true);
  assert.equal(await chainline.getByLabel('Reference').inputValue(),'mean');
  assert.equal(await chainline.getByRole('checkbox',{name:'Show dimensions in drawing'}).isChecked(),true);
  assert.equal(await offset.innerText(),'+5.0 mm');
  assert.match(await page.locator('#drawing [data-plan-chainline="mean"]').textContent(),/Mean sprockets.*Mean chainrings/);
  assert.deepEqual((await preview()).document,baseline.document);

  await selectView('side');
  await openPanel(page,'panel-tubes','Enter');
  await expand(page, '#frame-tubes-advanced');
  await page.getByText('Head tube taper',{exact:true}).press('Enter');
  assert.match(await page.locator('#head-taper-help').innerText(),/cylindrical head tube/);
  assert.equal(await page.getByRole('heading',{name:'Bottom bracket',exact:true}).isVisible(),true);

  await openPanel(page,'panel-geometry','Enter');
  const rearMode = page.getByLabel('Rear driving dimension');
  await rearMode.locator('xpath=ancestor::details[1]').locator('summary').press('Space');
  const hint = page.locator('#rear-wheel-gap-hint');
  assert.match(await hint.innerText(),/Minimum side-view distance.*Nearest profile/);
  await editAndReadPreview(page,()=>page.getByLabel('BB driving dimension').selectOption('bb_height'));
  const valid = await editAndReadPreview(page,()=>rearMode.selectOption('rear_wheel_gap'));
  assert.match(await hint.innerText(),/Clearance and height jointly control chainstay length and BB drop/);
  const height = page.locator('#field-bb_height');
  await height.fill('900');
  await page.locator('#field-bb_height[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').innerText(),/give no unique position/);
  assert.deepEqual((await preview()).document,valid.document);
  await page.locator('#restore-geometry').press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await height.inputValue()), Number(valid.ground_controls.bb_height.toFixed(1)));
  await assertNoHorizontalOverflow(page);
}

async function exerciseVisibilityDefaults(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const open = () => editAndReadPreview(page,()=>page.locator('#file').setInputFiles(fixture));
  const view = name => editAndReadPreview(page,()=>page.locator(`[data-view=${name}]`).press('Enter'));
  const parts = page.locator('#drawing-parts');
  const status = parts.getByRole('status');
  const save = parts.getByRole('button',{name:'Save as default',exact:true});
  const remove = parts.getByRole('button',{name:'Remove saved default',exact:true});
  const head = parts.getByRole('checkbox',{name:'Head tube',exact:true});
  const rear = parts.getByRole('checkbox',{name:'Rear wheel',exact:true});
  const cockpit = parts.getByRole('checkbox',{name:'Separate filters for the cockpit',exact:true});
  const dimensions = parts.getByRole('checkbox',{name:'Geometry dimensions',exact:true});
  const wheel = parts.getByLabel('Front wheel detail',{exact:true});
  const defaults = parts.getByText('Default visibility',{exact:true});
  const opening = await open();
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await parts.locator(':scope > summary').press('Enter');
  assert.equal(await save.isVisible(),false);
  await head.press('Space');
  await wheel.selectOption('tire');
  await view('top');
  const separate = parts.getByRole('checkbox',{name:/Separate.*plan view/i});
  await separate.press('Space');
  await rear.press('Space');
  await view('cockpit');
  await cockpit.press('Space');
  await dimensions.press('Space');
  await view('top');
  await defaults.press('Enter');
  assert.equal(await remove.isDisabled(),true);
  await save.press('Enter');
  await status.filter({hasText:'Default visibility saved in this browser.'}).waitFor();
  assert.equal(await remove.isEnabled(),true);

  await page.reload();
  await waitUntilReady(page);
  const reopened = await open();
  assert.deepEqual(reopened.document,opening.document);
  await parts.locator(':scope > summary').press('Enter');
  assert.equal(await head.isChecked(),false);
  assert.equal(await wheel.inputValue(),'tire');
  await view('cockpit');
  assert.equal(await cockpit.isChecked(),true);
  assert.equal(await dimensions.isChecked(),false);
  await view('top');
  assert.equal(await separate.isChecked(),true);
  assert.equal(await rear.isChecked(),false);
  await parts.getByRole('button',{name:'Reset visibility',exact:true}).press('Enter');
  assert.equal(await rear.isChecked(),true);
  await open();
  assert.equal(await rear.isChecked(),false);

  await defaults.press('Enter');
  await remove.press('Enter');
  assert.equal(await save.evaluate(node=>node===document.activeElement),true);
  assert.equal(await rear.isChecked(),false);
  await open();
  assert.equal(await rear.isChecked(),true);
  assert.equal(await separate.isChecked(),false);
  await view('side');
  assert.equal(await head.isChecked(),true);
  assert.equal(await wheel.inputValue(),'complete');

  await page.evaluate(()=>localStorage.setItem('bikecraft:visibility-defaults:v1','{"template_version":1,"kind":"visibility","data":{"shared":{"hidden":["head-tube"],"wheels":{}},"top":{"enabled":true,"hidden":["unknown"],"wheels":{}}}}'));
  await open();
  await status.filter({hasText:'The saved default could not be loaded.'}).waitFor();
  assert.equal(await head.isChecked(),true);
  await save.press('Enter');
  await status.filter({hasText:'Default visibility saved in this browser.'}).waitFor();
  await open();
  assert.equal(await head.isChecked(),true);
  assert.equal(await status.innerText(),'');
  await assertNoHorizontalOverflow(page);
}

async function exerciseDrawingParts(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const open = name => editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,name)));
  const selectView = name => editAndReadPreview(page, () => page.locator(`[data-view=${name}]`).press('Enter'));
  const parts = page.locator('#drawing-parts');
  const svg = page.locator('#drawing > svg');
  const rear = parts.getByRole('checkbox',{name:'Ruota posteriore'});
  const head = parts.getByRole('checkbox',{name:'Tubo sterzo'});
  const rearWheel = svg.locator('[data-wheel="wheel.rear"]');
  const headTube = svg.locator('[data-view-part="head_tube"]');
  const frontWheel = svg.locator('[data-wheel="wheel.front"]');
  const save = async () => {
    const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    return fs.readFile(await file.path(),'utf8');
  };
  await open('road.json');
  const original = await save();
  assert.equal(await parts.evaluate(el=>el.open),false);
  await parts.locator(':scope > summary').press('Enter');
  const framing = await svg.getAttribute('viewBox');
  const frontDetail = parts.getByLabel('Dettaglio anteriore');
  const frontSegment = role => frontWheel.locator(`[data-wheel-part="${role}"]`);
  const rearSegment = role => rearWheel.locator(`[data-wheel-part="${role}"]`);
  assert.equal(await frontDetail.inputValue(),'complete');
  await frontDetail.press('s');
  assert.equal(await frontDetail.inputValue(),'tire');
  assert.equal(await frontSegment('tire').getAttribute('display'),null);
  assert.equal(await frontSegment('rim').getAttribute('display'),'none');
  assert.equal(await frontSegment('hub').getAttribute('display'),'none');
  assert.equal(await rearSegment('hub').getAttribute('display'),null);
  await head.press('Space');
  await rear.press('Space');
  await parts.getByRole('checkbox',{name:'Griglia'}).press('Space');
  assert.equal(await headTube.getAttribute('display'),'none');
  assert.equal(await rearWheel.getAttribute('visibility'),'hidden');
  assert.equal(await frontWheel.getAttribute('visibility'),'visible');
  assert.equal(await svg.getAttribute('viewBox'),framing);
  assert.equal(await save(),original);
  await selectView('top');
  assert.equal(await head.count(),0);
  assert.equal(await rearWheel.getAttribute('visibility'),'hidden');
  await selectView('side');
  assert.equal(await head.isChecked(),false);
  assert.equal(await headTube.getAttribute('display'),'none');
  assert.equal(await svg.locator('rect[fill="url(#bike-grid)"]').getAttribute('display'),'none');
  await assertNoHorizontalOverflow(page);
  await parts.screenshot({path:path.join(artifacts,'bikecraft-ux-drawing-parts-mobile.png')});

  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const exportDialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const [file] = await Promise.all([page.waitForEvent('download'),
    exportDialog.getByRole('button',{name:'Scarica SVG'}).press('Enter')]);
  const exported = await fs.readFile(await file.path(),'utf8');
  const missingParts = await page.evaluate(svg => {
    const doc = new DOMParser().parseFromString(svg, 'image/svg+xml');
    return [
      'g[data-view-part="head_tube"][display="none"]',
      'g[data-wheel="wheel.rear"][visibility="hidden"]',
      'g[data-wheel="wheel.front"][visibility="visible"] > g[data-wheel-part="tire"] > circle',
      'g[data-wheel="wheel.front"] > g[data-wheel-part="rim"][display="none"]',
    ].filter(selector => !doc.querySelector(selector));
  }, exported);
  assert.deepEqual(missingParts, [], 'SVG export preserves the selected drawing layers');
  async function raster() {
    await exportDialog.locator('#drawing-export-raster > summary').press('Enter');
    const [image] = await Promise.all([page.waitForEvent('download'),
      exportDialog.getByRole('button',{name:'Scarica immagine'}).press('Enter')]);
    return fs.readFile(await image.path());
  }
  const filtered = await raster();
  await page.keyboard.press('Escape');
  await page.getByRole('button',{name:'Tavola in scala'}).press('Enter');
  const sheet = page.getByRole('dialog',{name:'Tavola in scala'});
  await sheet.getByRole('button',{name:'Prepara tavola'}).press('Enter');
  await sheet.getByText('Anteprima tavola',{exact:true}).waitFor();
  const [print] = await Promise.all([page.waitForEvent('download'),
    sheet.getByRole('button',{name:'Scarica tavola SVG'}).press('Enter')]);
  const sheetSvg = await fs.readFile(await print.path(),'utf8');
  assert.match(sheetSvg,/<g data-view-part="head_tube">/);
  assert.match(sheetSvg,/<g data-wheel="wheel.rear">/);
  await page.keyboard.press('Escape');

  await parts.getByRole('button',{name:'Ripristina visibilità'}).press('Enter');
  assert.equal(await head.isChecked(),true);
  assert.equal(await headTube.getAttribute('display'),null);
  assert.equal(await rearWheel.getAttribute('visibility'),'visible');
  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const restored = await raster();
  assert.deepEqual(filtered.subarray(16,24),restored.subarray(16,24));
  assert.notDeepEqual(filtered,restored);
  await page.keyboard.press('Escape');
  await head.press('Space');
  await open('assembly_drop.json');
  assert.equal(await head.isChecked(),true);
  const partsToggle = parts.locator(':scope > summary');
  await partsToggle.press('Enter');
  await openPanel(page,'panel-wheels','Enter');
  await page.locator('[data-select-wheel="rear"]').press('Enter');
  await partsToggle.press('Enter');
  const inspectorRear = page.locator('[data-wheel-details="rear"]').getByRole('checkbox',{name:'Mostra nel disegno'});
  await rear.press('Space');
  if (!await inspectorRear.isVisible()) await page.locator('[data-wheel-details="rear"] details > summary').press('Enter');
  assert.equal(await inspectorRear.isChecked(),false);
  await inspectorRear.press('Space');
  assert.equal(await rear.isChecked(),true);
  assert.equal(await rearWheel.getAttribute('visibility'),'visible');

  const rearDetail = parts.getByLabel('Dettaglio posteriore');
  await rearDetail.press('g');
  assert.equal(await rearDetail.inputValue(),'rim');
  assert.equal(await rearSegment('rim').getAttribute('display'),null);
  assert.equal(await rearSegment('hub').getAttribute('display'),'none');
  await rear.press('Space');
  assert.equal(await rearDetail.isDisabled(),true);
  await inspectorRear.press('Space');
  assert.equal(await rearDetail.inputValue(),'rim');

  await selectView('top');
  const separateRear = parts.getByRole('checkbox',{name:'Filtri separati per la pianta'});
  await separateRear.press('Space');
  assert.equal(await rearDetail.inputValue(),'rim');
  await rearDetail.selectOption('tire');
  assert.equal(await rearSegment('rim').getAttribute('display'),'none');
  await selectView('side');
  assert.equal(await rearDetail.inputValue(),'rim');

  await selectView('cockpit');
  const separateCockpit = parts.getByRole('checkbox',{name:'Filtri separati per il cockpit'});
  const bar = parts.getByRole('checkbox',{name:'Manubrio',exact:true});
  const framePreset = parts.getByRole('button',{name:'Telaio e forcella',exact:true});
  assert.equal(await framePreset.isVisible(),false);
  await separateCockpit.press('Space');
  await bar.press('Space');
  const dimensions = parts.getByRole('checkbox',{name:'Quote geometriche'});
  await dimensions.press('Space');
  assert.equal(await svg.locator('[data-view-part="dimensions"]').getAttribute('display'),'none');
  await selectView('side');
  assert.equal(await dimensions.isChecked(),true);
  assert.equal(await bar.isChecked(),true);
  await head.press('Space');
  await framePreset.press('Enter');
  await parts.getByRole('status').filter({hasText:'Preset Telaio e forcella applicato'}).waitFor();
  assert.equal(await head.isChecked(),true);
  assert.equal(await bar.isChecked(),false);
  assert.equal(await rear.isChecked(),false);
  assert.equal(await frontWheel.getAttribute('visibility'),'hidden');
  assert.equal(await svg.locator('[data-component="fork"]').first().getAttribute('display'),null);
  await assertNoHorizontalOverflow(page);
  await parts.screenshot({path:path.join(artifacts,'bikecraft-ux-display-preset.png')});
  await selectView('top');
  assert.equal(await rearDetail.inputValue(),'tire');
  assert.equal(await rear.isChecked(),true);
  await selectView('cockpit');
  assert.equal(await bar.isChecked(),false);
  await separateCockpit.press('Space');
  assert.equal(await bar.isChecked(),false);
  await selectView('side');
  await parts.getByRole('button',{name:'Ripristina visibilità'}).press('Enter');
  assert.equal(await rearDetail.inputValue(),'complete');
  assert.equal(await bar.isChecked(),true);
  await selectView('top');
  assert.equal(await separateRear.isChecked(),true);
  assert.equal(await rearDetail.inputValue(),'complete');

  const assembly = await save();
  await page.locator('#file').setInputFiles({name:'reopen.json',mimeType:'application/json',buffer:Buffer.from(assembly)});
  await page.waitForFunction(() => document.querySelector('#drawing-parts-separate-row input').checked === false);
  assert.equal(await save(),assembly);
  await selectView('side');
}

async function exerciseRearAuxiliary(page) {
  const selectView = name => editAndReadPreview(page, () => page.locator(`[data-view=${name}]`).press('Enter'));
  const parts = page.locator('#drawing-parts');
  const separate = parts.getByRole('checkbox',{name:'Filtri separati per la pianta'});
  const rear = parts.getByRole('checkbox',{name:'Ruota posteriore'});
  const rearWheel = page.locator('#drawing [data-wheel="wheel.rear"]');
  const chainline = page.locator('#plan-chainline');
  assert.equal(await chainline.isVisible(),false);
  await selectView('top');
  assert.equal(await separate.isChecked(),false);
  await separate.press('Space');
  await rear.press('Space');
  assert.equal(await rearWheel.getAttribute('visibility'),'hidden');
  await selectView('side');
  assert.equal(await separate.count(),0);
  assert.equal(await rear.isChecked(),true);
  assert.equal(await rearWheel.getAttribute('visibility'),'visible');
  await selectView('top');
  assert.equal(await separate.isChecked(),true);
  assert.equal(await rear.isChecked(),false);
  await separate.press('Space');
  assert.equal(await rear.isChecked(),true);
  await separate.press('Space');
  assert.equal(await rear.isChecked(),false);

  const partsToggle = parts.locator(':scope > summary');
  await partsToggle.press('Enter');
  await openPanel(page,'panel-drivetrain','Enter');
  await editAndReadPreview(page, () => mountDrivetrain(page));
  await partsToggle.press('Enter');
  assert.equal(await chainline.evaluate(el=>el.open),false);
  const active = page.locator('#drawing [data-plan-chainline="active"]');
  const mean = page.locator('#drawing [data-plan-chainline="mean"]');
  const show = chainline.getByRole('checkbox',{name:'Mostra quote nel disegno'});
  const mode = chainline.getByLabel('Riferimento');
  assert.equal(await active.getAttribute('display'),'none');
  await chainline.locator('summary').press('Enter');
  await show.press('Space');
  assert.equal(await active.getAttribute('display'),null);
  assert.equal(await mean.getAttribute('display'),'none');
  assert.match(await active.textContent(),/Δ \+5.5 mm/);
  assert.equal(await page.locator('#plan-chainline-front').innerText(),'47,5 mm');
  assert.equal(await page.locator('#plan-chainline-rear').innerText(),'42,0 mm');
  assert.equal(await page.locator('#plan-chainline-offset').innerText(),'+5,5 mm');
  await editAndReadPreview(page, () => selectGear(page, 'cassette', 0));
  assert.equal(await page.locator('#plan-chainline-rear').innerText(),'58,0 mm');
  assert.equal(await page.locator('#plan-chainline-offset').innerText(),'-10,5 mm');
  assert.match(await active.textContent(),/Pignone 58.0 mm.*Δ -10.5 mm/);
  const gear = await page.evaluate(() => window.__lastPreview.document.drivetrain.selected_cog);
  await mode.press('m');
  assert.equal(await mode.inputValue(),'mean');
  assert.equal(await active.getAttribute('display'),'none');
  assert.equal(await mean.getAttribute('display'),null);
  assert.match(await mean.textContent(),/Media pignoni 40.0 mm.*Media corone 45.0 mm.*Δ \+5.0 mm/);
  assert.equal(await page.locator('#plan-chainline-offset').innerText(),'+5,0 mm');
  assert.equal(await page.evaluate(() => window.__lastPreview.document.drivetrain.selected_cog),gear);
  await show.press('Space');
  assert.equal(await mean.getAttribute('display'),'none');
  await show.press('Space');

  const downloadSvg = async () => {
    await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
    const dialog = page.getByRole('dialog',{name:'Esporta disegno'});
    const [file] = await Promise.all([page.waitForEvent('download'),
      dialog.getByRole('button',{name:'Scarica SVG'}).press('Enter')]);
    const svg = await fs.readFile(await file.path(),'utf8');
    await page.keyboard.press('Escape');
    return svg;
  };
  const exported = await downloadSvg();
  assert.match(exported,/data-plan-chainline="mean"/);
  assert.doesNotMatch(exported,/data-plan-chainline="active"/);
  await show.press('Space');
  assert.doesNotMatch(await downloadSvg(),/data-plan-chainline/);
  await show.press('Space');
  assert.equal(await rear.isChecked(),false);
  await assertNoHorizontalOverflow(page);
  await parts.screenshot({path:path.join(artifacts,'bikecraft-ux-auxiliary-parts-mobile.png')});
  await chainline.screenshot({path:path.join(artifacts,'bikecraft-ux-auxiliary-chainline-mobile.png')});
  await page.locator('#drawing').screenshot({path:path.join(artifacts,'bikecraft-ux-plan-chainline.png')});
  await parts.getByRole('button',{name:'Telaio e forcella',exact:true}).press('Enter');
  assert.equal(await page.locator('#drawing [data-drivetrain="crankset"]').first().getAttribute('display'),'none');
  assert.equal(await mean.getAttribute('display'),null);

  await parts.getByRole('button',{name:'Ripristina visibilità'}).press('Enter');
  assert.equal(await rear.isChecked(),true);
  await selectView('side');
  assert.equal(await chainline.isVisible(),false);
  assert.equal(await rear.isChecked(),true);
  await selectView('top');
  assert.equal(await chainline.evaluate(el=>el.open),true);
  assert.equal(await show.isChecked(),true);
  assert.equal(await mode.inputValue(),'mean');
  assert.equal(await mean.getAttribute('display'),null);
  const [project] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await project.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'carro.json',mimeType:'application/json',buffer,
  }));
  assert.equal(await separate.isChecked(),false);
  assert.equal(await chainline.evaluate(el=>el.open),false);
  assert.equal(await active.getAttribute('display'),'none');
  assert.equal(await mean.getAttribute('display'),'none');
  assert.equal(await page.locator('#plan-chainline-offset').textContent(),'-10,5 mm');
}

async function exerciseDrawingExport(page) {
  const viewport = await page.locator('#drawing > svg').evaluate(el => {
    const {width, height} = el.getBoundingClientRect();
    return [Math.round(width), Math.round(height)];
  });
  const entry = page.getByRole('button',{name:'Esporta disegno'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const options = dialog.locator('#drawing-export-raster');
  const svg = dialog.getByRole('button',{name:'Scarica SVG'});
  assert.equal(await svg.evaluate(el => el === document.activeElement), true);
  assert.equal(await options.evaluate(el => el.open), false);
  await options.locator('summary').press('Enter');
  const width = options.getByLabel('Larghezza (px)');
  const save = options.getByRole('button',{name:'Scarica immagine'});
  await width.fill('6001');
  assert.equal(await save.isDisabled(), true);
  await width.fill('640');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-image-mobile.png')});
  const moduleRoute = '**/wasm/bikecraft_sheet_pdf*';
  await page.route(moduleRoute, route => route.abort());
  await save.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Modulo di esportazione non disponibile'}).waitFor();
  assert.equal(await width.inputValue(), '640');
  assert.equal(await save.isEnabled(), true);
  await page.unroute(moduleRoute);
  const [png] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  const pngBytes = await fs.readFile(await png.path());
  assert.equal(png.suggestedFilename(), 'bikecraft-side.png');
  assert.equal(pngBytes.readUInt32BE(16), 640);
  await options.getByLabel('Inquadratura').selectOption('viewport');
  await options.getByLabel('Formato',{exact:true}).selectOption('bmp');
  await page.route(moduleRoute, route => route.abort());
  const [bmp] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  const bmpBytes = await fs.readFile(await bmp.path());
  assert.equal(bmp.suggestedFilename(), 'bikecraft-side.bmp');
  assert.equal(bmpBytes.toString('ascii',0,2), 'BM');
  assert.deepEqual([bmpBytes.readInt32LE(18), -bmpBytes.readInt32LE(22)], viewport);
  await options.getByLabel('Formato',{exact:true}).selectOption('jpg');
  await width.fill(String(viewport[0]*2));
  const [jpg] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  const jpgBytes = await fs.readFile(await jpg.path());
  assert.equal(jpg.suggestedFilename(), 'bikecraft-side.jpg');
  assert.equal(jpgBytes.readUInt16BE(0), 0xffd8);
  const dxfPanel = dialog.locator('#drawing-export-dxf');
  assert.equal(await dxfPanel.getAttribute('open'),null);
  await dxfPanel.locator('summary').press('Enter');
  const dxfButton = dxfPanel.getByRole('button',{name:'Scarica DXF'});
  const [dxf] = await Promise.all([page.waitForEvent('download'), dxfButton.press('Enter')]);
  const dxfText = await fs.readFile(await dxf.path(),'utf8');
  assert.equal(dxf.suggestedFilename(),'bikecraft-side.dxf');
  assert.match(dxfText,/BikeCraft side \/ mm \/ 1:1 \/ revision [a-f0-9]{64}/);
  assert.match(dxfText,/\$INSUNITS\n70\n4/);
  assert.match(dxfText,/LWPOLYLINE/);
  assert.match(await dxfPanel.getByRole('status').textContent(),/DXF pronto/);
  await assertNoHorizontalOverflow(page);
  await dxfPanel.screenshot({path:path.join(artifacts,'bikecraft-ux-dxf.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement), true);
}

async function exerciseConstructionTable(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const entry = page.getByRole('button',{name:'Esporta disegno'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Esporta disegno'});
  const construction = dialog.locator('#construction-export');
  assert.equal(await construction.evaluate(el => el.open),false);
  await construction.locator(':scope > summary').press('Enter');
  const save = construction.getByRole('button',{name:'Scarica CSV di costruzione'});
  await save.waitFor({state:'visible'});
  await page.waitForFunction(() => !document.querySelector('#construction-download').disabled);
  const columns = construction.locator('#construction-fields');
  await columns.locator('#construction-fields-title').press('Enter');
  const frameWheelbase = columns.getByRole('checkbox',{name:'Interasse nel telaio (mm)'});
  assert.equal(await frameWheelbase.isChecked(),false);
  await frameWheelbase.press('Space');
  assert.equal(await frameWheelbase.isChecked(),true);
  await columns.locator('#construction-fields-title').press('Enter');
  const projects = construction.locator('#construction-projects');
  await projects.locator('summary').press('Enter');
  const status = construction.getByRole('status');
  await projects.getByLabel('Seleziona progetti JSON',{exact:true}).setInputFiles({
    name:'errore.json', mimeType:'application/json', buffer:Buffer.from('bad'),
  });
  await save.press('Enter');
  await status.filter({hasText:'errore.json · Il file JSON non è leggibile.'}).waitFor();
  assert.equal(await columns.locator('input[value=wheelbase_frame_mm]').isChecked(),true);
  const folder = await fs.mkdtemp(path.join(artifacts,'construction-fixture-'));
  try {
    await fs.copyFile(path.join(path.dirname(fixture),'gravel.json'),path.join(folder,'gravel.json'));
    await fs.writeFile(path.join(folder,'note.txt'),'nota');
    await projects.getByLabel('Seleziona una cartella di progetti',{exact:true}).setInputFiles(folder);
    await construction.locator('#construction-plan').filter({hasText:'2 progetti'}).waitFor();
    await assertNoHorizontalOverflow(page);
    await save.scrollIntoViewIfNeeded();
    await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-construction-mobile.png')});
    // No optional file module or HTTP API is used by CSV after Studio starts.
    await page.route('**/wasm/bikecraft_sheet_pdf*', route => route.abort());
    await page.route('**/api/**', route => route.abort());
    const [file] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
    assert.equal(file.suggestedFilename(),'construction-dimensions.csv');
    const csv = await fs.readFile(await file.path(),'utf8');
    assert.match(csv,/^project,revision,.*wheelbase_frame_mm/);
    assert.match(csv,/"Strada","[0-9a-f]{64}"/);
    assert.match(csv,/"Gravel","[0-9a-f]{64}"/);
    assert.equal(csv.trimEnd().split('\r\n').length,3);
  } finally {
    await fs.rm(folder,{recursive:true,force:true});
  }
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement),true);
  await page.unroute('**/api/**');
  await page.reload();
  await waitUntilReady(page);
  await entry.press('Enter');
  await construction.locator(':scope > summary').press('Enter');
  await columns.locator('#construction-fields-title').press('Enter');
  await frameWheelbase.waitFor();
  assert.equal(await frameWheelbase.isChecked(),true);
  await construction.locator('#construction-plan').filter({hasText:'1 progetto'}).waitFor();
  await page.keyboard.press('Escape');
}

async function closeWithoutStealingFocus(dialog, target) {
  await dialog.evaluate((node, selector) => new Promise(resolve => {
    node.addEventListener('close', resolve, {once:true});
    node.close();
    document.querySelector(selector).focus();
  }), target);
  assert.equal(await dialog.page().locator(target).evaluate(node => node === document.activeElement), true);
}

async function exerciseWorkshopEnglish(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const original = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,'road.json')));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  const entry = page.getByRole('button',{name:'Export drawing'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Export drawing'});
  await dialog.getByText('Construction table CSV',{exact:true}).press('Enter');
  const construction = dialog.locator('#construction-export');
  const save = construction.getByRole('button',{name:'Download construction CSV'});
  await construction.getByText(/^1 project · \d+ dimensions$/).waitFor();
  await construction.getByText(/^Choose columns · \d+$/).press('Enter');
  const group = construction.getByRole('group',{name:'Frame',exact:true});
  const wheelbase = group.getByRole('checkbox',{name:'Wheelbase in frame coordinates (mm)'});
  await wheelbase.press('Space');
  assert.equal(await wheelbase.isChecked(),true);
  await construction.getByText('Ground dimensions',{exact:true}).press('Enter');
  await construction.getByRole('checkbox',{name:'Ground wheelbase (mm)'}).waitFor();
  await construction.getByText('Fork and wheels',{exact:true}).press('Enter');
  await construction.getByRole('checkbox',{name:'Fork offset (mm)'}).waitFor();
  await construction.getByText(/^Choose columns · \d+$/).press('Enter');
  await construction.getByText('Other projects',{exact:true}).press('Enter');
  const input = construction.getByLabel('Select JSON projects');
  await input.setInputFiles({name:'Schema incompleto.json', mimeType:'application/json', buffer:Buffer.from('{"schema_version":99}')});
  await save.press('Enter');
  await construction.getByRole('status').filter({hasText:'Schema incompleto.json · Check the project format and try again.'}).waitFor();
  assert.equal(await construction.locator('input[value=wheelbase_frame_mm]').isChecked(),true);
  await input.setInputFiles(path.join(root,'gravel.json'));
  await construction.getByText(/^2 projects · \d+ dimensions$/).waitFor();
  await assertNoHorizontalOverflow(page);
  const [csvFile] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  const csv = await fs.readFile(await csvFile.path(),'utf8');
  assert.match(csv,/^project,revision,.*wheelbase_frame_mm/);
  assert.match(csv,/"Strada","[0-9a-f]{64}"/);
  assert.match(csv,/"Gravel","[0-9a-f]{64}"/);
  await construction.getByRole('status').filter({hasText:'2 projects · CSV ready.'}).waitFor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement),true);

  if (await page.locator('#drawing-details-content').isHidden()) {
    await page.locator('#drawing-details-toggle').press('Enter');
  }
  await page.locator('#ground-metrics > summary').press('Enter');
  const uciEntry = page.locator('#open-uci');
  await page.locator('#view-more').press('Enter');
  await uciEntry.press('Enter');
  const uci = page.getByRole('dialog',{name:'UCI geometry checks'});
  const result = uci.getByRole('list',{name:'Measurements checked'});
  await result.getByText('Bottom bracket axle height above ground',{exact:true}).waitFor();
  await uci.getByText('Enter measurements from the assembled bike',{exact:true}).press('Enter');
  await uci.getByText('Saddle and cockpit',{exact:true}).press('Enter');
  const width = uci.getByLabel('Outside handlebar width (mm)',{exact:true});
  const solve = uci.getByRole('button',{name:'Recalculate checks'});
  await width.fill('-1');
  await solve.press('Enter');
  await uci.getByRole('alert').filter({hasText:'Invalid UCI measurement: Outside handlebar width.'}).waitFor();
  assert.equal(await width.inputValue(),'-1');
  await width.fill('399.25');
  await solve.press('Enter');
  await result.getByText('Outside limits · 399.25 mm',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  const [reportFile] = await Promise.all([page.waitForEvent('download'), uci.getByRole('button',{name:'Download JSON report'}).press('Enter')]);
  const report = JSON.parse(await fs.readFile(await reportFile.path(),'utf8'));
  const bar = report.checks.find(row=>row.id==='bar_width');
  assert.equal(bar.value,399.25);
  assert.equal(bar.label,'Larghezza esterna del manubrio');
  await uci.getByRole('button',{name:'Close',exact:true}).press('Enter');
  assert.equal(await page.locator('#view-more').evaluate(el => el === document.activeElement),true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);
  await page.locator('#view-more').press('Enter');
  await uciEntry.press('Enter');
  await uci.waitFor();
  await closeWithoutStealingFocus(uci,'#open-preferences');
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('it');
  await page.locator('#preferences-save').press('Enter');
  const preferences = page.locator('#preferences-dialog');
  await preferences.waitFor({state:'hidden'});
  await page.locator('#open-preferences').press('Enter');
  await preferences.waitFor();
  await closeWithoutStealingFocus(preferences,'#open-drawing-export');
  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const italianDialog = page.getByRole('dialog',{name:'Esporta disegno'});
  await italianDialog.locator('#construction-export > summary').press('Enter');
  await italianDialog.locator('#construction-fields-title').press('Enter');
  const italianWheelbase = italianDialog.getByRole('group',{name:'Telaio',exact:true})
    .getByRole('checkbox',{name:'Interasse nel telaio (mm)'});
  await italianWheelbase.waitFor();
  assert.equal(await italianWheelbase.isChecked(),true);
  await page.keyboard.press('Escape');
}

async function exerciseDrawingComparison(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const road = path.join(root,'road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  const entry = page.getByRole('button',{name:'Confronta',exact:true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Confronta la vista laterale'});
  const mode = dialog.getByLabel('Riferimento',{exact:true});
  const capture = dialog.getByRole('button',{name:'Fissa revisione corrente'});
  const status = dialog.locator('#comparison-status');
  const preview = dialog.locator('#comparison-preview');
  await preview.locator('svg').first().waitFor();
  await capture.press('Enter');
  await status.filter({hasText:'Revisione fissata'}).waitFor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el=>el===document.activeElement),true);
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,'gravel.json')));
  await entry.press('Enter');
  await dialog.locator('#comparison-legend').filter({hasText:/Corrente.*Gravel.*Riferimento.*Strada/}).waitFor();
  await dialog.locator('#comparison-differences > summary').press('Enter');
  assert.match(await dialog.locator('#comparison-delta-list dd').nth(2).textContent(), /70,654 → 76,165 mm \(\+5,511\)/);
  await dialog.locator('#comparison-differences > summary').press('Enter');
  const options = dialog.locator('#comparison-revision-options');
  await options.locator('summary').press('Enter');
  await options.getByLabel('Punto di allineamento').selectOption('rear_axle');
  const referenceLayer = preview.locator('[data-comparison-layer=reference]');
  await referenceLayer.locator('svg').waitFor();
  await page.waitForFunction(() => !document.querySelector('#comparison-anchor').disabled);
  await options.getByLabel('Progetto JSON di riferimento').setInputFiles({
    name:'errore.json', mimeType:'application/json', buffer:Buffer.from('bad'),
  });
  await status.filter({hasText:'Il file JSON non è leggibile.'}).waitFor();
  assert.equal(await referenceLayer.count(),1);
  await options.locator('summary').press('Enter');
  await dialog.locator('#comparison-differences > summary').press('Enter');
  const csvButton = dialog.getByRole('button',{name:'Scarica differenze CSV'});
  const [csv] = await Promise.all([page.waitForEvent('download'),csvButton.press('Enter')]);
  assert.equal(csv.suggestedFilename(),'differenze-revisioni.csv');
  const text = await fs.readFile(await csv.path(),'utf8');
  assert.match(text,/^reference_project,reference_revision,current_project,current_revision,anchor,field,label,unit,reference,current,delta\r\n/);
  assert.match(text,/"Strada","[a-f0-9]{64}","Gravel","[a-f0-9]{64}","rear_axle","bb_drop","BB drop","mm","70\.653742","76\.165190","5\.511448"/);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-comparison-csv.png')});
  await dialog.locator('#comparison-differences > summary').press('Enter');
  const slider = dialog.getByLabel('Opacità riferimento');
  await slider.fill('35');
  assert.equal(await referenceLayer.getAttribute('opacity'),'0.35');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-comparison-mobile.png')});
  const [svg] = await Promise.all([page.waitForEvent('download'),dialog.getByRole('button',{name:'Scarica confronto SVG'}).press('Enter')]);
  assert.match(await fs.readFile(await svg.path(),'utf8'),/data-comparison-layer="reference"[^>]*opacity="0.35"/);

  const animation = dialog.locator('#comparison-morph');
  await animation.locator('summary').press('Enter');
  await animation.getByLabel('Fotogrammi').fill('4');
  await animation.getByLabel('Larghezza (px)').fill('240');
  await animation.getByLabel('Torna al riferimento').check();
  await assertNoHorizontalOverflow(page);
  await animation.locator('summary').scrollIntoViewIfNeeded();
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-morph-mobile.png')});
  const [gif] = await Promise.all([page.waitForEvent('download'),
    animation.getByRole('button',{name:'Scarica morph GIF'}).press('Enter')]);
  assert.equal(gif.suggestedFilename(),'morph-bikecraft.gif');
  const gifBytes = await fs.readFile(await gif.path());
  assert.equal(gifBytes.toString('ascii',0,6),'GIF89a');
  assert.equal(gifBytes.readUInt16LE(6),240);
  await dialog.locator('#morph-status').filter({hasText:'GIF pronto'}).waitFor();

  await mode.selectOption('photo');
  await preview.locator('svg').waitFor();
  const photo = dialog.getByLabel('Foto locale (JPG, PNG o WebP)');
  await photo.setInputFiles({name:'errore.png',mimeType:'image/png',buffer:Buffer.from('not a photo')});
  await status.filter({hasText:'Scegli una foto JPG, PNG o WebP.'}).waitFor();
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const fixturePhoto = execFileSync(python,['-m','bikecraft.cli','draw',road,'--format','png','--width-px','400']);
  await photo.setInputFiles({name:'profilo.png',mimeType:'image/png',buffer:fixturePhoto});
  await status.filter({hasText:'Foto aperta'}).waitFor();
  const picker = dialog.locator('#comparison-photo-picker');
  await picker.scrollIntoViewIfNeeded();
  const screen = await picker.evaluate(el => {
    const point = new DOMPoint(80,90).matrixTransform(el.getScreenCTM());
    return {x:point.x,y:point.y};
  });
  await closeOpenPanels(page);
  await page.mouse.click(screen.x,screen.y);
  const ax = dialog.getByLabel('A · X (px)',{exact:true});
  const ay = dialog.getByLabel('A · Y (px)',{exact:true});
  const bx = dialog.getByLabel('B · X (px)',{exact:true});
  const by = dialog.getByLabel('B · Y (px)',{exact:true});
  assert.ok(Math.abs(Number(await ax.inputValue()) - 80) < 2);
  await bx.fill(await ax.inputValue());
  await by.fill(await ay.inputValue());
  const apply = dialog.getByRole('button',{name:'Applica calibrazione'});
  await apply.press('Enter');
  await status.filter({hasText:'Scegli due punti distanti almeno un pixel.'}).waitFor();
  await ax.fill('80');
  await ay.fill('90');
  await bx.fill('320');
  await by.fill('90');
  await dialog.getByLabel('Corrispondenza di A').selectOption('manual');
  await dialog.getByLabel('A · X (mm)',{exact:true}).fill('-400');
  await dialog.getByLabel('A · Z (mm)',{exact:true}).fill('75');
  await dialog.getByLabel('Corrispondenza di B').selectOption('manual');
  await dialog.getByLabel('B · X (mm)',{exact:true}).fill('600');
  await dialog.getByLabel('B · Z (mm)',{exact:true}).fill('75');
  await page.route('**/api/**',route=>route.abort());
  await apply.press('Enter');
  await status.filter({hasText:'Foto allineata'}).waitFor();
  const underlay = preview.locator('image[data-comparison-layer=reference]');
  const transform = await underlay.getAttribute('transform');
  assert.match(transform,/matrix\(4\.166666/);
  assert.equal(await underlay.evaluate(el=>el.getAttribute('href').startsWith('blob:')),true);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-comparison-photo-mobile.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await entry.press('Enter');
  await underlay.waitFor();
  assert.equal(await underlay.getAttribute('transform'),transform);
  await photo.setInputFiles({name:'altra.png',mimeType:'image/png',buffer:Buffer.from('bad')});
  await status.filter({hasText:'Scegli una foto JPG, PNG o WebP.'}).waitFor();
  assert.equal(await underlay.getAttribute('transform'),transform);
  await dialog.getByRole('button',{name:'Rimuovi foto'}).press('Enter');
  assert.equal(await underlay.count(),0);
  await mode.selectOption('revision');
  await dialog.locator('#comparison-legend').filter({hasText:/Riferimento.*Strada/}).waitFor();
  await page.keyboard.press('Escape');
}

async function exerciseFrameEvidence(page) {
  const pathToProject = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/assembly_flat.json');
  const input = page.locator('#file');
  const original = await editAndReadPreview(page, () => input.setInputFiles(pathToProject));
  await openPanel(page, 'panel-project', 'Enter');
  const entry = page.getByRole('button', {name:'Fonti delle quote',exact:true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Fonti delle quote'});
  const field = dialog.locator('#frame-evidence-field');
  const basis = dialog.locator('#frame-evidence-basis');
  const reference = dialog.locator('#frame-evidence-reference');
  const note = dialog.locator('#frame-evidence-note');
  const save = dialog.getByRole('button', {name:'Salva fonti'});
  assert.equal(await field.evaluate(node => node === document.activeElement),true);
  assert.equal(await save.isDisabled(),true);
  await field.selectOption('reach');
  await basis.selectOption('measured');
  await save.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Indica la fonte'}).waitFor();
  assert.equal(await reference.evaluate(node => node === document.activeElement),true);
  assert.equal(await reference.getAttribute('aria-invalid'),'true');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),original.document);
  await reference.fill('Banco misure · scheda 17');
  await note.fill('Riferimenti verificati');
  await field.selectOption('stack');
  await basis.selectOption('catalog');
  await reference.fill('Scheda telaio · revisione 2');
  await field.selectOption('reach');
  assert.equal(await reference.inputValue(),'Banco misure · scheda 17');
  assert.equal(await note.inputValue(),'Riferimenti verificati');
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth + 1),true);

  const updated = await editAndReadPreview(page, () => save.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement),true);
  assert.deepEqual(updated.document, {...original.document,frame:{...original.document.frame,
    evidence:{...original.document.frame.evidence,
      reach:{basis:'measured',reference:'Banco misure · scheda 17',note:'Riferimenti verificati'},
      stack:{basis:'catalog',reference:'Scheda telaio · revisione 2',note:original.document.frame.evidence.stack.note},
    },
  }});
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(undone.document,original.document);
  const redone = await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  assert.deepEqual(redone.document,updated.document);
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,updated.document);
}

async function exerciseSessionComparison(page) {
  const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  const initial = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const entry = page.locator('#open-comparison');
  const dialog = page.locator('#comparison-dialog');
  const history = dialog.locator('#comparison-session-history');
  const selection = dialog.locator('#comparison-history-index');
  const use = dialog.locator('#comparison-use-history');
  const legend = dialog.locator('#comparison-legend');
  const differences = dialog.locator('#comparison-differences');
  await showGeometry(page);
  const bbDrop = page.locator('#field-bb_drop');
  const startingDrop = initial.ground_controls.bb_drop;
  const display = new Intl.NumberFormat('it-IT', {maximumFractionDigits:3});

  await entry.press('Enter');
  await dialog.locator('#comparison-preview svg').first().waitFor();
  assert.equal(await history.isHidden(), true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});

  const first = await editAndReadPreview(page, () => bbDrop.fill(String(startingDrop + 3)));
  const second = await editAndReadPreview(page, () => bbDrop.fill(String(startingDrop + 8)));
  await entry.press('Enter');
  await history.waitFor();
  assert.equal(await history.getAttribute('open'), null);
  await history.locator('summary').press('Space');
  await use.waitFor();
  assert.deepEqual(await selection.locator('option').allTextContents(), ['Prima dell’ultima modifica','2 modifiche fa']);
  await selection.selectOption('1');
  await use.press('Enter');
  await legend.filter({hasText:'Riferimento dalla cronologia della sessione'}).waitFor();
  await differences.locator('summary').press('Enter');
  const drop = differences.locator('#comparison-delta-list dd').nth(2);
  assert.equal(await drop.textContent(), `${display.format(startingDrop)} → ${display.format(startingDrop + 8)} mm (+8)`);

  await selection.selectOption('0');
  await use.press('Enter');
  await drop.filter({hasText:`${display.format(startingDrop + 3)} → ${display.format(startingDrop + 8)} mm (+5)`}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), second.document);
  await assertNoHorizontalOverflow(page);
  assert.ok(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement), true);

  const undo = page.locator('#undo-edit:enabled');
  await undo.waitFor();
  const undone = await editAndReadPreview(page, () => undo.press('Enter'));
  assert.deepEqual(undone.document, first.document);
  await entry.press('Enter');
  await history.locator('summary').press('Enter');
  assert.equal(await selection.locator('option').count(), 1);
  await selection.selectOption('0');
  await use.press('Enter');
  await differences.locator('summary').press('Enter');
  await drop.filter({hasText:`${display.format(startingDrop)} → ${display.format(startingDrop + 3)} mm (+3)`}).waitFor();
  const focusAfterClose = await page.evaluate(async () => {
    const comparison = document.querySelector('#comparison-dialog');
    const closed = new Promise(resolve => comparison.addEventListener('close', resolve, {once:true}));
    comparison.close();
    document.querySelector('#redo-edit').focus();
    await closed;
    return document.activeElement.id;
  });
  assert.equal(focusAfterClose, 'redo-edit');
  await dialog.waitFor({state:'hidden'});
  const redo = page.locator('#redo-edit:enabled');
  await redo.waitFor();
  const redone = await editAndReadPreview(page, () => redo.press('Enter'));
  assert.deepEqual(redone.document, second.document);

  const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await file.path()));
  assert.deepEqual(reopened.document, second.document);
  await entry.press('Enter');
  await dialog.locator('#comparison-preview svg').first().waitFor();
  assert.equal(await history.isHidden(), true);
  await page.keyboard.press('Escape');
}

async function exerciseComparisonEvidence(page) {
  const referencePath = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  const current = JSON.parse(await fs.readFile(referencePath,'utf8'));
  const reference = '<img src=x onerror=window.__comparisonEvidenceInjected=true>';
  current.evidence ??= {};
  current.evidence.reach = {basis:'measured', reference, note:'Misura di verifica.'};
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'reach-misurato.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(current)),
  }));
  const entry = page.locator('#open-comparison');
  await entry.press('Enter');
  const dialog = page.locator('#comparison-dialog');
  const evidence = dialog.locator('#comparison-evidence');
  await dialog.locator('#comparison-preview svg').first().waitFor();
  assert.equal(await evidence.isVisible(),false);
  await dialog.locator('#comparison-revision-options > summary').press('Enter');
  await dialog.locator('#comparison-json').setInputFiles(referencePath);
  await evidence.waitFor();
  assert.equal(await evidence.evaluate(node => node.open),false);
  await evidence.locator('summary').press('Space');
  const list = evidence.locator('#comparison-evidence-list');
  await list.getByText('Reach',{exact:true}).waitFor();
  await list.getByText(reference,{exact:false}).waitFor();
  await list.getByText('Misura di verifica.',{exact:false}).waitFor();
  assert.equal(await list.locator('img').count(),0);
  assert.equal(await page.evaluate(() => window.__comparisonEvidenceInjected),undefined);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),loaded.document);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth + 1),true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(node => node === document.activeElement),true);
}

async function exerciseComparisonEnglish(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const road = path.join(root,'road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  await page.getByRole('button',{name:'Confronta',exact:true}).press('Enter');
  const originalDialog = page.getByRole('dialog',{name:'Confronta la vista laterale'});
  const capture = originalDialog.getByRole('button',{name:'Fissa revisione corrente'});
  await originalDialog.locator('#comparison-preview svg').first().waitFor();
  await page.waitForFunction(() => !document.querySelector('#comparison-capture').disabled);
  await capture.press('Enter');
  await originalDialog.locator('#comparison-status').filter({hasText:'Revisione fissata'}).waitFor();
  await page.keyboard.press('Escape');
  const current = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.join(root,'gravel.json')));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  const entry = page.getByRole('button',{name:'Compare',exact:true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Compare side views'});
  const status = dialog.locator('#comparison-status');
  await dialog.locator('#comparison-legend').filter({hasText:/Current · Gravel.*Reference · Strada/}).waitFor();
  await dialog.getByRole('img',{name:'Geometry comparison',exact:true}).waitFor();
  await dialog.getByText('Open a project or change alignment',{exact:true}).press('Enter');
  await dialog.getByLabel('Reference project JSON').setInputFiles({
    name:'Schema invalido.json',mimeType:'application/json',buffer:Buffer.from('{"schema_version":99}'),
  });
  await status.filter({hasText:'Reference project. Unsupported schema_version'}).waitFor();
  assert.equal(await dialog.locator('[data-comparison-layer=reference]').count(),1);
  await dialog.getByText('Open a project or change alignment',{exact:true}).press('Enter');
  await dialog.getByText('Dimension differences',{exact:true}).press('Enter');
  await dialog.getByText('Wheelbase',{exact:true}).waitFor();
  const [csv] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Download differences CSV'}).press('Enter')]);
  assert.match(await fs.readFile(await csv.path(),'utf8'),/"Strada".*"Gravel".*"wheelbase","Wheelbase"/);
  const [svg] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Download comparison SVG'}).press('Enter')]);
  assert.match(await fs.readFile(await svg.path(),'utf8'),/aria-label="Geometry comparison"/);
  await dialog.getByText('Animated GIF morph',{exact:true}).press('Enter');
  await dialog.getByLabel('Frames',{exact:true}).fill('2');
  await dialog.getByLabel('Width (px)',{exact:true}).fill('160');
  const [gif] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Download morph GIF'}).press('Enter')]);
  assert.equal((await fs.readFile(await gif.path())).toString('ascii',0,6),'GIF89a');
  await dialog.locator('#morph-status').filter({hasText:'GIF ready.'}).waitFor();
  await assertNoHorizontalOverflow(page);

  await dialog.getByLabel('Reference',{exact:true}).selectOption('photo');
  await dialog.locator('#comparison-preview svg').first().waitFor();
  const fixturePhoto = execFileSync(process.env.BIKECRAFT_PYTHON || 'python3',
    ['-m','bikecraft.cli','draw',road,'--format','png','--width-px','400']);
  await dialog.getByLabel('Local photo (JPG, PNG or WebP)').setInputFiles({
    name:'Foto personale.png',mimeType:'image/png',buffer:fixturePhoto,
  });
  await status.filter({hasText:'Photo opened.'}).waitFor();
  await dialog.getByRole('img',{name:'Photo for choosing points A and B'}).waitFor();
  assert.equal(await dialog.getByLabel('Match for A').inputValue(),'rear_axle');
  assert.equal(await dialog.getByLabel('Match for B').inputValue(),'front_axle');
  for (const label of ['A · X (px)','A · Y (px)','B · X (px)','B · Y (px)']) {
    await dialog.getByLabel(label,{exact:true}).fill('60');
  }
  const apply = dialog.getByRole('button',{name:'Apply calibration'});
  await apply.press('Enter');
  await status.filter({hasText:'Choose two points at least one pixel apart.'}).waitFor();
  await dialog.getByLabel('B · X (px)',{exact:true}).fill('260');
  await page.route('**/api/**', route=>route.abort());
  await apply.press('Enter');
  await status.filter({hasText:'Photo aligned'}).waitFor();
  await dialog.locator('#comparison-legend').filter({hasText:'Photo · Foto personale.png'}).waitFor();
  assert.equal(await dialog.locator('image[data-comparison-layer=reference]').count(),1);
  await assertNoHorizontalOverflow(page);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el=>el===document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),current.document);
}

async function exercisePhotoCalibrationTemplate(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const road = path.join(root,'road.json');
  const load = file => editAndReadPreview(page, () => page.locator('#file').setInputFiles(file));
  const entry = page.getByRole('button',{name:'Confronta',exact:true});
  const dialog = page.getByRole('dialog',{name:'Confronta la vista laterale'});
  const mode = dialog.locator('#comparison-mode');
  const status = dialog.locator('#comparison-status');
  const image = dialog.getByLabel('Foto locale (JPG, PNG o WebP)');
  const templatePanel = dialog.locator('#comparison-photo-templates');
  const upload = dialog.getByLabel('Apri template di calibrazione');
  const save = dialog.getByRole('button',{name:'Scarica template di calibrazione'});
  const underlay = dialog.locator('#comparison-preview image[data-comparison-layer="reference"]');
  const ax = dialog.getByLabel('A · X (px)',{exact:true});
  const putTemplate = template => upload.setInputFiles({
    name:'foto.template.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(template)),
  });
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const original = execFileSync(python,['-m','bikecraft.cli','draw',road,'--format','png','--width-px','400']);
  const loadPhoto = async (buffer,name='riferimento.png') => {
    await image.setInputFiles({name,mimeType:'image/png',buffer});
    await status.filter({hasText:'Foto aperta'}).waitFor();
  };
  const open = async () => {
    await entry.press('Enter');
    await dialog.locator('#comparison-preview svg').waitFor();
  };
  await load(road);
  await open();
  await mode.selectOption('photo');
  await loadPhoto(original);
  assert.equal(await templatePanel.evaluate(node=>node.open),false);
  await ax.fill('80');
  await dialog.getByLabel('A · Y (px)',{exact:true}).fill('90');
  await dialog.getByLabel('B · X (px)',{exact:true}).fill('320');
  await dialog.getByLabel('B · Y (px)',{exact:true}).fill('90');
  await dialog.getByLabel('Corrispondenza di A').selectOption('manual');
  await dialog.getByLabel('A · X (mm)',{exact:true}).fill('-400');
  await dialog.getByLabel('A · Z (mm)',{exact:true}).fill('75');
  await dialog.getByRole('button',{name:'Applica calibrazione'}).press('Enter');
  await status.filter({hasText:'Foto allineata'}).waitFor();
  const before = await underlay.getAttribute('transform');
  await dialog.getByLabel('Opacità riferimento').fill('42');
  await dialog.locator('#comparison-points > summary').press('Enter');
  await ax.fill('81');
  await templatePanel.locator('summary').press('Enter');
  const [file] = await Promise.all([page.waitForEvent('download'),save.press('Enter')]);
  const template = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.equal(template.kind,'photo_calibration');
  assert.equal(template.template_version,1);
  assert.equal(template.data.sha256,createHash('sha256').update(original).digest('hex'));
  assert.equal(template.data.opacity,42);
  assert.deepEqual(template.data.points,[{pixel:[80,90],xz_mm:[-400,75]},{pixel:[320,90],datum:'front_axle'}]);
  assert.doesNotMatch(JSON.stringify(template),/blob:|riferimento.png/);
  await page.keyboard.press('Escape');

  const target = await load(path.join(root,'assembly_flat.json'));
  await open();
  const different = await page.evaluate(([width,height]) => {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    canvas.getContext('2d').fillRect(0,0,width,height);
    return canvas.toDataURL('image/png').split(',')[1];
  },template.data.image_size_px);
  await loadPhoto(Buffer.from(different,'base64'),'riferimento.png');
  await templatePanel.locator('summary').press('Enter');
  await putTemplate(template);
  await status.filter({hasText:'Il template appartiene a un’altra foto'}).waitFor();
  assert.equal(await underlay.count(),0);
  await loadPhoto(original,'foto-rinominata.png');
  await putTemplate(template);
  await status.filter({hasText:'Template applicato'}).waitFor();
  const after = await underlay.getAttribute('transform');
  assert.notEqual(after,before);
  assert.equal(await underlay.getAttribute('opacity'),'0.42');
  const point = await underlay.evaluate(el => {
    const p = new DOMPoint(80,90).matrixTransform(el.transform.baseVal.getItem(0).matrix);
    return [p.x,p.y];
  });
  assert.ok(Math.abs(point[0]+400)<0.001 && Math.abs(point[1]+75)<0.001);
  assert.equal(await ax.inputValue(),'80');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),target.document);
  const invalid = structuredClone(template);
  invalid.data.points[1].pixel = [80,90];
  await putTemplate(invalid);
  await status.filter({hasText:'Scegli due punti distanti almeno un pixel'}).waitFor();
  assert.equal(await underlay.getAttribute('transform'),after);
  assert.equal(await ax.inputValue(),'80');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-photo-template.png')});
  await page.keyboard.press('Escape');
}

async function exerciseAnnotations(page) {
  const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const entry = page.getByRole('button',{name:'Quote e note'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Quote e note'});
  const list = dialog.getByLabel('Annotazione',{exact:true});
  const kind = dialog.getByLabel('Tipo',{exact:true});
  const label = dialog.getByLabel('Etichetta o testo');
  const save = dialog.getByRole('button',{name:'Applica alla vista'});
  assert.equal(await list.evaluate(el => el === document.activeElement), true);
  assert.equal(await dialog.locator('#annotation-picker').evaluate(el => el.open), false);
  await kind.selectOption('horizontal');
  await label.fill('Reach di prova');
  await dialog.locator('#annotation-anchor-2').selectOption('bb');
  await save.press('Enter');
  await dialog.getByRole('alert').waitFor({state:'visible'});
  assert.equal(await label.inputValue(), 'Reach di prova');
  await dialog.locator('#annotation-anchor-2').selectOption('head_top');
  const applied = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(applied.drawing.annotations[0].value, applied.ground_points.head_top[0]);
  await dialog.locator('#annotation-value').filter({hasText:'385,9 mm'}).waitFor();
  await list.selectOption('');
  await kind.selectOption('note');
  await label.fill('Punto fisso di prova');
  await dialog.locator('#annotation-anchor-1').selectOption('point');
  const picker = dialog.locator('#annotation-picker');
  await picker.locator('summary').press('Enter');
  const pickSvg = dialog.locator('#annotation-pick-view svg');
  await pickSvg.scrollIntoViewIfNeeded();
  const position = await pickSvg.evaluate(svg => {
    const transform = svg.getScreenCTM();
    const point = new DOMPoint(30, -80).matrixTransform(transform);
    return {x:point.x, y:point.y, scale:Math.hypot(transform.a,transform.b)};
  });
  await closeOpenPanels(page);
  await page.mouse.click(position.x, position.y);
  await dialog.locator('#annotation-pick-hint').filter({hasText:'Coordinate del punto fisso aggiornate.'}).waitFor();
  const anchor = dialog.locator('#annotation-anchors fieldset').first();
  const chosenX = Number(await anchor.locator('[data-x]').inputValue());
  const chosenZ = Number(await anchor.locator('[data-z]').inputValue());
  assert.ok(Math.hypot(chosenX-30, chosenZ-80)*position.scale < 1.5, `Picked ${chosenX}, ${chosenZ}`);
  await picker.locator('summary').press('Enter');
  const noted = await editAndReadPreview(page, () => save.press('Enter'));
  assert.equal(noted.document.drawing_annotations[1].anchors[0].kind, 'point');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-drawing-annotations-mobile.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement), true);
  await page.getByRole('button',{name:'Esporta disegno'}).press('Enter');
  const [svg] = await Promise.all([page.waitForEvent('download'), page.locator('#export-svg').press('Enter')]);
  await page.keyboard.press('Escape');
  await page.getByRole('dialog',{name:'Esporta disegno'}).waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-drawing-export');
  assert.match(await fs.readFile(await svg.path(),'utf8'), /Reach di prova/);
  const [json] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await json.path()));
  assert.deepEqual(reopened.document.drawing_annotations, noted.document.drawing_annotations);
  await editAndReadPreview(page, () => page.locator('[data-view="top"]').press('Enter'));
  assert.equal(await entry.isDisabled(), true);
  assert.equal(await page.locator('#drawing [data-annotation]').count(), 0);
  await editAndReadPreview(page, () => page.locator('[data-view="side"]').press('Enter'));
  assert.equal(await page.locator('#drawing [data-annotation]').count(), 2);
  await page.locator('#drawing [data-annotation] text').first().click();
  await dialog.waitFor({state:'visible'});
  assert.equal(await label.inputValue(), 'Reach di prova');
  const removed = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Rimuovi'}).press('Enter'));
  assert.equal(removed.document.drawing_annotations.length, 1);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
}

async function exerciseAnnotationsEnglish(page) {
  const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  async function language(value) {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  }
  await language('en');
  const entry = page.getByRole('button', {name:'Dimensions and notes'});
  await entry.press('Enter');
  await page.getByRole('dialog', {name:'Dimensions and notes'}).waitFor();
  const dialog = page.locator('#annotation-dialog');
  const list = dialog.getByLabel('Annotation', {exact:true});
  assert.equal(await list.evaluate(el => el === document.activeElement), true);
  assert.equal(await list.locator('option').first().textContent(), 'New annotation');
  await dialog.getByLabel('Type', {exact:true}).selectOption('horizontal');
  await dialog.getByLabel('Label or text').fill('User note unchanged');
  await dialog.locator('#annotation-anchor-2').selectOption('bb');
  await dialog.getByRole('button', {name:'Apply to view'}).press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Choose distinct annotation points.'}).waitFor();
  assert.equal(await dialog.getByLabel('Label or text').inputValue(), 'User note unchanged');
  assert.equal(await dialog.getByRole('alert').evaluate(el => el === document.activeElement), true);
  await setStudioLanguage(page, 'it');
  await dialog.getByRole('alert').filter({hasText:'Scegli riferimenti distinti.'}).waitFor();
  assert.equal(await dialog.locator('#annotation-label').inputValue(), 'User note unchanged');
  await setStudioLanguage(page, 'en');
  await dialog.getByRole('alert').filter({hasText:'Choose distinct annotation points.'}).waitFor();
  await dialog.locator('#annotation-anchor-2').selectOption('head_top');
  const applied = await editAndReadPreview(page, () => dialog.getByRole('button', {name:'Apply to view'}).press('Enter'));
  const annotation = applied.document.drawing_annotations[0];
  assert.equal(annotation.label, 'User note unchanged');
  assert.equal(annotation.anchors[1].datum, 'head_top');
  await dialog.locator('#annotation-value').filter({hasText:'385.9 mm'}).waitFor();
  await dialog.locator('#annotation-picker summary').press('Enter');
  assert.equal(await dialog.getByLabel('Point to set').isVisible(), true);
  assert.equal(await dialog.locator('#annotation-anchor-2 option:checked').textContent(), 'Head tube top');
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await language('it');
  await page.getByRole('button', {name:'Quote e note'}).press('Enter');
  assert.equal(await dialog.getByLabel('Annotazione', {exact:true}).locator('option').last().textContent(), 'User note unchanged');
  await dialog.locator('#annotation-list').selectOption(annotation.id);
  assert.equal(await dialog.getByLabel('Etichetta o testo').inputValue(), 'User note unchanged');
  assert.equal(await dialog.locator('#annotation-anchor-2').inputValue(), 'head_top');
  // Reproduce focus moving to another command before the queued close event.
  await dialog.evaluate(node => new Promise(resolve => {
    node.addEventListener('close', resolve, {once:true});
    node.close();
    document.querySelector('#open-preferences').focus();
  }));
  assert.equal(await page.locator('#open-preferences').evaluate(node => node === document.activeElement), true);
  assert.deepEqual((await page.evaluate(() => window.__lastPreview.document)).drawing_annotations, applied.document.drawing_annotations);
}

async function exerciseSavedHeadTaper(page) {
  const before = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/oval_miter.json')));
  await openPanel(page,'panel-tubes','Enter');
  await expand(page, '#frame-tubes-advanced');
  const summary = page.getByText('Conicità dello sterzo',{exact:true});
  const upper = page.getByRole('spinbutton',{name:'Ø esterno in sommità (mm)'});
  assert.equal(await upper.isVisible(),false);
  await summary.press('Space');
  await upper.waitFor({state:'visible'});
  await upper.fill('40');
  await page.locator('#field-head_upper_od[aria-invalid="true"]').waitFor();
  assert.equal(await page.locator('#save').isDisabled(),true);
  await page.locator("#status").filter({hasText:/Il diametro in sommità deve essere maggiore/}).waitFor();
  const updated = await editAndReadPreview(page, () => upper.fill('48'));
  assert.equal(updated.document.geometry.head_upper_od,48);
  assert.equal(before.document.geometry.head_od,updated.document.geometry.head_od);
  assert.equal(await page.locator('#drawing [data-view-part="head_tube"] polygon').count(),1);
  await summary.press('Enter');
  await upper.waitFor({state:'hidden'});
  await summary.press('Enter');
  await upper.waitFor({state:'visible'});
  assert.equal(await upper.inputValue(),'48');
  await assertNoHorizontalOverflow(page);
  await page.screenshot({path:path.join(artifacts,'bikecraft-ux-tapered-head-mobile.png')});
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const savedPath = await saved.path();
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(savedPath));
  assert.equal(reopened.document.geometry.head_upper_od,48);
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  await dialog.getByLabel('Giunzione').selectOption('top_head');
  await dialog.getByRole('button',{name:'Calcola dima'}).press('Enter');
  await dialog.getByText(/Sterzo del progetto 52 \/ 48 mm/).waitFor();
  const setup = dialog.locator('#miter-head-setup');
  assert.equal(await setup.evaluate(node => node.open), false);
  await setup.locator('summary').press('Space');
  await setup.getByText(/fra asse del tubo e generatrice dello sterzo/).waitFor();
  assert.match(await setup.locator('#miter-head-edges').textContent(), /Ø sterzo al bordo esterno alto .* basso/);
  await assertNoHorizontalOverflow(page);
  await setup.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-precut-mobile.png')});
  await dialog.getByLabel('Giunzione').selectOption('down_head');
  await dialog.getByRole('button',{name:'Calcola dima'}).press('Enter');
  await setup.getByText(/Riferimento di pretaglio non disponibile/).waitFor();
  assert.equal(await dialog.locator('#miter-build-options').isVisible(),true);
  assert.equal((await page.evaluate(() => window.__miterPayload)).head_diameters_mm,undefined);
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  if (!await upper.isVisible()) await summary.press('Enter');
  const cleared = await editAndReadPreview(page, () => upper.fill(''));
  assert.equal(cleared.document.geometry.head_upper_od,undefined);
  assert.equal(await page.locator('#drawing [data-view-part="head_tube"] polyline:not([data-tube-centerline])').count(),1);
}

async function exerciseRearMiters(page) {
  await openPanel(page,'panel-tubes','Enter');
  const entry = page.locator('#open-miter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  await entry.press('Enter');
  await dialog.getByText('Dichiara il carro per calcolare le dime dei foderi.').waitFor();
  assert.equal(await dialog.locator('#miter-rear-joints').evaluate(el => el.disabled),true);
  assert.equal(await dialog.locator('#miter-bridge-joints').evaluate(el => el.disabled),true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/rear_miters.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  const joint = dialog.getByLabel('Giunzione');
  const compute = dialog.getByRole('button',{name:'Calcola dima'});
  await joint.selectOption('seat_left_seat');
  await compute.press('Enter');
  await dialog.getByText(/Tratto rettilineo dal giunto/).waitFor();
  const buildOptions = dialog.locator('#miter-build-options');
  assert.equal(await buildOptions.isVisible(),true);
  assert.equal(await buildOptions.evaluate(node => node.open),false);
  await buildOptions.locator('summary').press('Enter');
  const left = buildOptions.locator('input[value="seat_left_seat"]');
  await left.waitFor();
  assert.equal(await left.isChecked(),true);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-rear-miter-mobile.png')});
  const [svg] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica SVG 1:1'}).press('Enter')]);
  assert.equal(svg.suggestedFilename(),'sgolatura-fodero-alto-sinistro-piantone.svg');
  assert.match(await fs.readFile(await svg.path(),'utf8'), /Fodero alto sinistro/);
  await joint.selectOption('chain_drive_bb');
  await compute.press('Enter');
  await dialog.getByText(/Tratto rettilineo dal giunto/).waitFor();
  assert.equal((await page.evaluate(() => window.__miterPayload)).joint,'chain_drive_bb');
  await buildOptions.locator('input[value="chain_drive_bb"]').press('Space');
  await assertNoHorizontalOverflow(page);
  await buildOptions.screenshot({path:path.join(artifacts,'bikecraft-ux-rear-miter-build-mobile.png')});
  let request;
  await page.route('**/api/build/start', async route => {
    request = route.request().postDataJSON();
    const job = request.miter_joints.includes('seat_bridge_left') ? 'e' : 'f';
    await route.fulfill({json:{job_id:job.repeat(32),status:'complete',input_sha256:'hash',
      attempt:1,error:null,miter_joints:request.miter_joints,body_count:11,download:{}}});
  });
  await dialog.getByRole('button',{name:'Genera 3D con sgolature'}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#build-status').filter({hasText:'Sgolature selezionate: 2'}).waitFor();
  assert.deepEqual(request.miter_joints, ['seat_left_seat','chain_drive_bb']);
  assert.equal(request.document.geometry.rear_triangle.stays.seat_left.bends.length,1);
  await page.locator('#open-workshop').press('Enter');
  const workshop = page.getByRole('dialog',{name:'Quote d’officina'});
  await workshop.getByRole('table',{name:'Coordinate di attrezzaggio'}).waitFor();
  await workshop.getByRole('button',{name:'Distinta di taglio'}).press('Enter');
  const details = workshop.locator('#workshop-member-details');
  await details.locator('summary').press('Enter');
  await details.locator('#workshop-member').selectOption('seatstay_left');
  await details.getByText('Fodero alto sinistro → piantone',{exact:true}).waitFor();
  await details.getByText('Due profili utilizzabili non disponibili').waitFor();
  await page.keyboard.press('Escape');
  await workshop.waitFor({state:'hidden'});

  const bridges = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/bridge_miters.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(bridges));
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  assert.equal(await dialog.locator('#miter-bridge-joints').evaluate(el => el.disabled),false);
  for (const side of ['drive','left']) {
    await joint.selectOption('seat_bridge_' + side);
    await compute.press('Enter');
    await dialog.getByText(/Ponticello ovale 14 × 10 mm/).waitFor();
  }
  assert.equal((await page.evaluate(() => window.__miterPayload)).joint,'seat_bridge_left');
  if (!await buildOptions.evaluate(node => node.open)) await buildOptions.locator('summary').press('Enter');
  for (const side of ['drive','left']) {
    const choice = buildOptions.locator('input[value="seat_bridge_' + side + '"]');
    if (!await choice.isChecked()) await choice.press('Space');
    assert.equal(await choice.isChecked(),true);
  }
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-bridge-miter.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});

  await page.locator('#open-workshop').press('Enter');
  await workshop.getByRole('table',{name:'Coordinate di attrezzaggio'}).waitFor();
  await workshop.getByRole('button',{name:'Distinta di taglio'}).press('Enter');
  if (!await details.evaluate(node => node.open)) await details.locator('summary').press('Enter');
  await details.locator('#workshop-member').selectOption('seat_bridge');
  await details.getByText('Ponticello alto → sinistra',{exact:true}).waitFor();
  await details.getByText('Distanza locale fra i tagli',{exact:true}).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.keyboard.press('Escape');
  await workshop.waitFor({state:'hidden'});

  const curved = JSON.parse(await fs.readFile(bridges,'utf8'));
  // Specify the seat extension so the curved-edge fixture has a fixed attachment station.
  curved.geometry.seat_joint_inset = 40;
  curved.geometry.rear_triangle.bridges.seat_bridge.rise_mm = 8;
  const loadCurved = () => page.locator('#file').setInputFiles({
    name:'ponticello-curvo.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(curved))
  });
  await editAndReadPreview(page, loadCurved);
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await joint.selectOption('seat_bridge_left');
  await dialog.getByRole('button',{name:'Calcola taglio 3D'}).press('Enter');
  await dialog.getByRole('heading',{name:'Taglio del ponticello curvo'}).waitFor();
  await dialog.getByText(/profondità esterna .* lungo l’asse curvo/).waitFor();
  assert.equal(await dialog.locator('#download-miter').isVisible(),false);
  assert.equal(await dialog.locator('#miter-export-options').isVisible(),false);
  assert.equal(await buildOptions.evaluate(node => node.open),false);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-curved-bridge-miter.png')});
  await buildOptions.locator('summary').press('Enter');
  await buildOptions.locator('input[value="seat_bridge_drive"]').press('Space');
  // Closing the dialog can precede the intercepted POST. Observe this build before checking its joints.
  await Promise.all([
    page.waitForResponse(response => new URL(response.url()).pathname === '/api/build/start'),
    dialog.getByRole('button',{name:'Genera 3D con sgolature'}).press('Enter'),
  ]);
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(request.miter_joints, ['seat_bridge_drive','seat_bridge_left']);
  assert.equal(request.document.geometry.rear_triangle.bridges.seat_bridge.rise_mm,8);

  const rearPath = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/stay_arc_miters_rear.json');
  const rear = JSON.parse(await fs.readFile(rearPath,'utf8'));
  const station = rear.bridges.seat_bridge.from_dropout_mm;
  curved.geometry.rear_triangle = rear;
  for (const side of ['seat_left','seat_drive']) rear.stays[side].bends[0].radius_mm = 35;
  await editAndReadPreview(page, loadCurved);
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await joint.selectOption('seat_bridge_left');
  await compute.press('Enter');
  await dialog.getByRole('status').filter({hasText:'Il taglio può raggiungere il bordo della curva'}).waitFor();
  assert.equal(await dialog.getByRole('button',{name:'Scarica SVG 1:1'}).isEnabled(),false);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});

  for (const side of ['seat_left','seat_drive']) rear.stays[side].bends[0].radius_mm = 190;
  rear.bridges.seat_bridge.from_dropout_mm = station + 18;
  await editAndReadPreview(page, loadCurved);
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await joint.selectOption('seat_bridge_left');
  await compute.press('Enter');
  await dialog.getByText(/Raccordo rettilineo–curva del fodero/).waitFor();
  assert.equal(await dialog.getByRole('button',{name:'Scarica SVG 1:1'}).isEnabled(),true);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-stay-blend-miter.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});

  rear.bridges.seat_bridge.from_dropout_mm = station;
  await editAndReadPreview(page, loadCurved);
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await joint.selectOption('seat_bridge_left');
  await compute.press('Enter');
  await dialog.getByText(/Fodero curvo R 190 mm/).waitFor();
  assert.equal(await dialog.getByRole('button',{name:'Scarica SVG 1:1'}).isEnabled(),true);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-stay-arc-miter.png')});
}

async function exerciseDropoutMiter(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/dropout_miters.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  await openRearConstruction(page);
  const edit = page.locator('#configure-rear-triangle');
  const editor = page.getByRole('dialog',{name:'Configurazione del carro'});
  const apply = editor.locator('#rear-apply:enabled');
  await edit.press('Enter');
  await apply.waitFor();
  const dropout = editor.locator('#rear-dropout-details');
  if (!await dropout.evaluate(node => node.open)) await dropout.locator(':scope > summary').press('Enter');
  const hood = editor.locator('#rear-hood-details');
  assert.equal(await hood.evaluate(node => node.open),false);
  await hood.locator('summary').press('Enter');
  const left = hood.getByRole('group',{name:'Sinistro',exact:true});
  const drive = hood.getByRole('group',{name:'Lato trasmissione',exact:true});
  assert.equal(await left.getByLabel('Diametro d’innesto (mm)').inputValue(),'30');
  const limit = left.getByLabel('Limite verso l’esterno (mm)');
  await limit.fill('-25');
  await hood.locator('summary').press('Enter');
  await apply.press('Enter');
  await editor.getByText(/limite esterno deve superare/).waitFor();
  assert.equal(await hood.evaluate(node => node.open),true);
  assert.equal(await limit.inputValue(),'-25');
  await limit.fill('25');
  await drive.getByLabel('Diametro d’innesto (mm)').fill('');
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path:path.join(artifacts,'bikecraft-ux-dropout-editor-mobile.png')});
  const changed = await editAndReadPreview(page, () => apply.press('Enter'));
  await editor.waitFor({state:'hidden'});
  assert.deepEqual(Object.keys(changed.document.geometry.rear_triangle.dropouts.hoods),['left']);
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document.geometry.rear_triangle.dropouts.hoods,changed.document.geometry.rear_triangle.dropouts.hoods);
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  const joint = dialog.getByLabel('Giunzione');
  assert.equal(await joint.locator('option[value=seat_drive_dropout]').evaluate(node => node.disabled),true);
  await joint.selectOption('chain_left_dropout');
  await dialog.getByRole('button',{name:'Calcola dima'}).press('Enter');
  await dialog.getByText(/Tratto rettilineo dal giunto/).waitFor();
  assert.equal(await dialog.locator('#miter-build-options').isVisible(),false);
  await dialog.getByText(/estensione reale della flangia/).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-dropout-miter-mobile.png')});
  const [svg] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica SVG 1:1'}).press('Enter')]);
  assert.equal(svg.suggestedFilename(),'sgolatura-fodero-basso-sinistro-forcellino.svg');
  await joint.selectOption('chain_left_bb');
  await dialog.getByRole('button',{name:'Calcola dima'}).press('Enter');
  await dialog.locator('#miter-build-options').waitFor();
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-miter');
  await page.locator('#open-workshop').press('Enter');
  const workshop = page.getByRole('dialog',{name:'Quote d’officina'});
  await workshop.getByRole('table',{name:'Coordinate di attrezzaggio'}).waitFor();
  await workshop.getByRole('button',{name:'Distinta di taglio'}).press('Enter');
  const details = workshop.locator('#workshop-member-details');
  await details.locator('summary').press('Enter');
  await details.locator('#workshop-member').selectOption('chainstay_left');
  await details.getByText('Fodero basso sinistro → forcellino',{exact:true}).waitFor();
  await details.getByText('Distanza sul bordo esterno alto',{exact:true}).waitFor();
  await details.locator('#workshop-member').selectOption('seatstay_left');
  await details.getByText('Sui foderi curvi le due dime restano separate').waitFor();
}

async function exerciseDropoutFlange(page) {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/dropout_miters.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  const edit = page.locator('#configure-rear-triangle');
  const editor = page.getByRole('dialog',{name:'Configurazione del carro'});
  const stayDetails = editor.locator('#rear-stay-details');
  const flange = editor.locator('#rear-stay-flange');
  const apply = editor.locator('#rear-apply:enabled');
  const openFlange = async () => {
    await openRearConstruction(page);
    await edit.press('Enter');
    await apply.waitFor();
    if (!await stayDetails.evaluate(node => node.open)) await stayDetails.locator(':scope > summary').press('Enter');
    await editor.locator('#rear-stay-member').selectOption('chain_left');
    assert.equal(await flange.evaluate(node => node.open),false);
    await flange.locator('summary').press('Enter');
  };
  await openFlange();
  const sweep = flange.getByLabel('Ampiezza totale (°)');
  assert.equal(await sweep.isDisabled(),true);
  for (const [key,value] of Object.entries({diameter_mm:30,center_x_mm:19,center_z_mm:0,
    inward_limit_mm:-25,outward_limit_mm:25,center_angle_deg:-26,sweep_deg:0})) {
    await flange.locator(`input[data-rear-value="${key}"]`).fill(String(value));
  }
  await flange.locator('summary').press('Enter');
  await apply.press('Enter');
  await editor.getByText(/Controlla il diametro, i limiti e l’angolo/).waitFor();
  assert.equal(await flange.evaluate(node => node.open),true);
  assert.equal(await sweep.inputValue(),'0');
  await sweep.fill('65');
  const wall = flange.getByLabel('Spessore radiale 3D (mm)');
  await wall.fill('15');
  await flange.locator('summary').press('Enter');
  await apply.press('Enter');
  await editor.getByText(/Lo spessore radiale deve essere maggiore/).waitFor();
  assert.equal(await flange.evaluate(node => node.open),true);
  await wall.fill('2');
  await assertNoHorizontalOverflow(page);
  await editor.screenshot({path:path.join(artifacts,'bikecraft-ux-dropout-flange-editor-mobile.png')});
  await editAndReadPreview(page, () => apply.press('Enter'));
  await editor.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'configure-rear-triangle');
  const entry = page.locator('#open-miter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  const compute = dialog.getByRole('button',{name:'Calcola dima'});
  const closeStudy = async () => {
    await dialog.evaluate(node => {
      window.__flangeStudyClosed = false;
      node.addEventListener('close', () => { window.__flangeStudyClosed = true; }, {once:true});
    });
    await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
    await page.waitForFunction(() => window.__flangeStudyClosed && document.activeElement?.id === 'open-miter');
  };
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await dialog.getByLabel('Giunzione').selectOption('chain_left_dropout');
  await compute.press('Enter');
  await dialog.getByRole('status').filter({hasText:/Il profilo supera il settore dichiarato/}).waitFor();
  assert.equal(await dialog.locator('#download-miter').isDisabled(),true);
  assert.equal(await dialog.locator('#miter-result').isVisible(),false);
  await closeStudy();
  await openFlange();
  assert.equal(await sweep.inputValue(),'65');
  await sweep.fill('90');
  const inward = flange.getByLabel('Limite verso l’interno (mm)');
  await inward.fill('-11.65512699354423');
  await editAndReadPreview(page, () => apply.press('Enter'));
  await editor.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'configure-rear-triangle');
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await dialog.getByLabel('Giunzione').selectOption('chain_left_dropout');
  await compute.press('Enter');
  await dialog.getByRole('status').filter({hasText:/L’impronta tocca o supera un limite laterale/}).waitFor();
  assert.equal(await dialog.locator('#download-miter').isDisabled(),true);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-flange-axial-limit-mobile.png')});
  await closeStudy();
  await openFlange();
  assert.equal(await inward.inputValue(),'-11.65512699354423');
  await inward.fill('-25');
  const changed = await editAndReadPreview(page, () => apply.press('Enter'));
  await editor.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'configure-rear-triangle');
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await saved.path()));
  const state = result => result.document.geometry.rear_triangle.stays.chain_left.dropout_flange;
  assert.equal(state(reopened).sweep_deg,90);
  assert.equal(state(reopened).wall_mm,2);
  assert.deepEqual(state(reopened),state(changed));
  await openPanel(page,'panel-tubes','Enter');
  await entry.press('Enter');
  await dialog.getByLabel('Giunzione').selectOption('chain_left_dropout');
  await compute.press('Enter');
  await dialog.getByRole('status').filter({hasText:/I profili rientrano nel settore dichiarato/}).waitFor();
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-dropout-flange-miter-mobile.png')});
  const [svg] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica SVG 1:1'}).press('Enter')]);
  assert.equal(svg.suggestedFilename(),'sgolatura-fodero-basso-sinistro-forcellino.svg');
  const buildOptions = dialog.locator('#miter-build-options');
  await buildOptions.locator('summary').press('Enter');
  assert.equal(await buildOptions.locator('input[value=chain_left_dropout]').isChecked(),true);
  assert.equal(await buildOptions.locator('input[value=chain_drive_dropout]').isVisible(),false);
  await buildOptions.locator('input[value=chain_left_bb]').press('Space');
  await assertNoHorizontalOverflow(page);
  await buildOptions.screenshot({path:path.join(artifacts,'bikecraft-ux-dropout-cad-miter-mobile.png')});
  let request;
  await page.route('**/api/build/start', async route => {
    request = route.request().postDataJSON();
    await route.fulfill({json:{job_id:'a'.repeat(32),status:'complete',input_sha256:'hash',
      attempt:1,error:null,miter_joints:request.miter_joints,body_count:12,download:{}}});
  });
  await dialog.getByRole('button',{name:'Genera 3D con sgolature'}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#build-status').filter({hasText:'Sgolature selezionate: 2'}).waitFor();
  assert.deepEqual(request.miter_joints,['chain_left_bb','chain_left_dropout']);
}

async function exerciseMiterEnglish(page, capture = "") {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/oval_miter.json');
  const setup = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  if (!await page.locator('#panel-tubes[open]').count()) await openPanel(page, 'panel-tubes', 'Enter');
  const entry = page.locator('#open-miter');
  const dialog = page.locator('#miter-dialog');
  const compute = dialog.locator('#compute-miter');
  const format = dialog.locator('#miter-format');
  const download = dialog.locator('#download-miter');
  const downloadFormat = async type => {
    await format.selectOption(type);
    if (type === 'pdf') await dialog.locator('#miter-paper').selectOption('a3');
    const [file] = await Promise.all([page.waitForEvent('download'), download.press('Enter')]);
    return [file.suggestedFilename(), await fs.readFile(await file.path())];
  };

  await entry.press('Enter');
  await compute.press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  const canonical = new Map();
  for (const type of ['svg','pdf','dxf']) canonical.set(type, await downloadFormat(type));
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await page.getByRole('button', {name:'Study a joint', exact:true}).press('Enter');
  await page.getByRole('dialog', {name:'Miter study'}).waitFor();
  const joint = dialog.getByLabel('Joint', {exact:true});
  assert.equal(await joint.evaluate(el => el === document.activeElement), true);
  assert.equal(await joint.locator('option:checked').textContent(), 'Top tube → head tube');
  await joint.press('Tab');
  assert.equal(await compute.evaluate(el => el === document.activeElement), true);
  assert.equal(await compute.textContent(), 'Calculate template');
  await compute.press('Enter');
  const title = dialog.getByRole('heading', {name:'Template preview'});
  await title.waitFor();
  assert.equal(await title.evaluate(el => el === document.activeElement), true);
  await dialog.getByText(/Oval 26 × 34 mm · Developed length 94.67 mm/).waitFor();
  const svg = dialog.getByRole('img', {name:'Top tube → head tube'});
  await svg.getByText('Solid outer · dashed inner · print at 100%', {exact:true}).waitFor();
  await svg.getByText('Print check · 100 mm', {exact:true}).waitFor();
  assert.equal(await svg.locator('polyline').count(), 2);
  await dialog.getByText('Head tube pre-cut dimensions', {exact:true}).press('Enter');
  await dialog.getByText(/Head tube Ø at outer edge, top .* bottom/).waitFor();
  for (const type of ['svg','pdf','dxf']) {
    const [filename, bytes] = await downloadFormat(type);
    // File names follow the interface language and keep joint, paper and format apart (#149).
    const suffix = {svg:'.svg', pdf:'-a3.pdf', dxf:'.dxf'}[type];
    assert.equal(canonical.get(type)[0], 'sgolatura-orizzontale-sterzo' + suffix);
    assert.equal(filename, 'miter-top-tube-head-tube' + suffix);
    if (type === 'dxf') assert.ok(bytes.equals(canonical.get(type)[1]), 'DXF geometry changed with language');
    if (type === 'svg') {
      const translated = bytes.toString('utf8');
      const original = canonical.get(type)[1].toString('utf8');
      assert.match(translated, /Solid outer · dashed inner · print at 100%/);
      assert.match(translated, /Print check · 100 mm/);
      assert.deepEqual([...translated.matchAll(/<polyline[^>]+points="([^"]+)"/g)].map(m => m[1]),
        [...original.matchAll(/<polyline[^>]+points="([^"]+)"/g)].map(m => m[1]));
    }
    if (type === 'pdf') {
      assert.match(bytes.toString('latin1'), /Print check: 100 mm/);
      assert.match(bytes.toString('latin1'), /Print at 100%/);
    }
  }
  await dialog.getByText('Units are millimetres. Contours, orientation guides and the scale check are on separate layers.', {exact:true}).waitFor();

  const options = dialog.getByText('Head tube diameters for the template', {exact:true});
  await options.press('Enter');
  await dialog.getByRole('checkbox', {name:'Use study diameters'}).press('Space');
  const lower = dialog.getByLabel('Lower diameter (mm)');
  await lower.fill('91');
  await options.press('Enter');
  await compute.press('Enter');
  await dialog.getByText('Enter head tube diameters between 30 and 90 mm.', {exact:true}).waitFor();
  assert.equal(await lower.isVisible(), true);
  assert.equal(await lower.getAttribute('aria-invalid'), 'true');
  assert.equal(await lower.evaluate(el => el === document.activeElement), true);
  assert.equal(await download.isDisabled(), true);
  await lower.fill('55');
  await dialog.getByLabel('Upper diameter (mm)').fill('48');
  await compute.press('Enter');
  await dialog.getByText(/Oval 26 × 34 mm · Study head tube 55 \/ 48 mm/).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__miterPayload.head_diameters_mm), [55,48]);
  assert.equal(await dialog.locator('#miter-build-options').isVisible(), false);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
  if (capture) await dialog.screenshot({path:path.join(artifacts, `bikecraft-ux-miter-english-${capture}.png`)});
  await joint.selectOption('top_seat');
  assert.equal(await options.isVisible(), false);
  await compute.press('Enter');
  await dialog.getByText(/Oval 26 × 34 mm · Developed length/).waitFor();
  assert.equal((await page.evaluate(() => window.__miterPayload)).head_diameters_mm, undefined);
  await dialog.getByRole('button', {name:'Close', exact:true}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), setup.document);
}

async function exerciseConicalMiter(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/round_taper_miter.json')));
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#open-miter').press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  const compute = dialog.getByRole('button',{name:'Calcola dima'});
  const joint = dialog.getByLabel('Giunzione');
  await joint.selectOption('top_head');
  await compute.press('Enter');
  await dialog.getByText(/Tondo rastremato.*Settore conico/).waitFor();
  assert.equal(await dialog.locator('#miter-preview polyline').count(),2);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-conical-miter-mobile.png')});
  await dialog.getByLabel('Formato dima').selectOption('pdf');
  const [pdf] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica PDF 1:1'}).press('Enter')]);
  assert.match(await fs.readFile(await pdf.path(),'latin1'), /Settore conico/);
  await joint.selectOption('top_seat');
  await compute.press('Enter');
  await dialog.getByText(/Tondo rastremato.*Settore conico/).waitFor();
  assert.equal(await dialog.locator('#miter-head-setup').isVisible(),false);
}

async function exerciseOvalMiters(page) {
  const before = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../tests/fixtures/core_contract/v1/oval_miter.json')));
  await openPanel(page,'panel-tubes','Enter');
  const entry = page.locator('#open-miter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  const compute = dialog.getByRole('button',{name:'Calcola dima'});
  const options = dialog.getByText('Diametri dello sterzo per la dima',{exact:true});
  await compute.press('Enter');
  await dialog.getByText(/Ovale 26 × 34 mm · Sviluppo 94,67 mm/).waitFor();
  const first = await dialog.locator('#miter-preview polyline').first().getAttribute('points');
  assert.equal(await dialog.locator('#miter-build-options').isVisible(),true);

  await options.press('Enter');
  await dialog.getByRole('checkbox',{name:'Usa diametri di studio'}).press('Space');
  const lower = dialog.getByRole('spinbutton',{name:'Diametro inferiore (mm)'});
  await lower.fill('91');
  await compute.press('Enter');
  assert.equal(await dialog.getByRole('button',{name:'Scarica SVG 1:1'}).isDisabled(),true);
  assert.equal(await lower.evaluate(input => input.validity.rangeOverflow),true);
  await lower.fill('55');
  await dialog.getByRole('spinbutton',{name:'Diametro superiore (mm)'}).fill('48');
  await options.press('Enter');
  await compute.press('Enter');
  await dialog.getByText(/Ovale 26 × 34 mm · Sterzo di studio 55 \/ 48 mm/).waitFor();
  assert.notEqual(await dialog.locator('#miter-preview polyline').first().getAttribute('points'),first);
  assert.equal(await dialog.locator('#miter-build-options').isVisible(),false);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(node => node.scrollWidth > node.clientWidth),false);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-oval-mobile.png')});
  const format = dialog.getByLabel('Formato dima');
  await format.selectOption('pdf');
  const [pdf] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica PDF 1:1'}).press('Enter')]);
  const studioPdf = await fs.readFile(await pdf.path());
  assert.match(studioPdf.toString('latin1'),/Sezione 26\.00 x 34\.00 mm/);
  const cliPdf = execFileSync(process.env.BIKECRAFT_PYTHON || 'python3', ['-m','bikecraft.cli','miter',
    path.resolve(__dirname, '../tests/fixtures/core_contract/v1/oval_miter.json'), 'top_head',
    '--head-diameters','55','48','--format','pdf'], {
      env:{...process.env, PYTHONPATH:path.resolve(__dirname, '../src')},
    });
  assert.deepEqual(studioPdf, cliPdf);
  const payload = await page.evaluate(() => window.__miterPayload);
  assert.deepEqual(payload.head_diameters_mm,[55,48]);
  assert.deepEqual(payload.document,before.document);
  await dialog.getByLabel('Giunzione').selectOption('top_seat');
  assert.equal(await options.isVisible(),false);
  await compute.press('Enter');
  await dialog.getByText(/Ovale 26 × 34 mm · Sviluppo/).waitFor();
  assert.equal((await page.evaluate(() => window.__miterPayload)).head_diameters_mm,undefined);
  await dialog.getByRole('button',{name:'Chiudi'}).press('Enter');
  await page.waitForFunction(() => document.activeElement?.id === 'open-miter');
}

async function exerciseTiledMiterOverlap(page) {
  const road = JSON.parse(await fs.readFile(path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json'),'utf8'));
  road.geometry.head_od = 89;
  road.geometry.top_joint_inset = 42;
  road.geometry.tube_overrides = {top_tube:{source:'Independent tiled study',stock_length_mm:680,
    stations:[0,680].map(s_mm=>({s_mm,kind:'round',width_mm:72,height_mm:72,wall_mm:1}))}};
  const original = await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({
    name:'wide-miter.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(road)),
  }));
  await openPanel(page,'panel-tubes','Enter');
  const entry = page.locator('#open-miter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Studio di sgolatura'});
  await dialog.getByRole('button',{name:'Calcola dima'}).press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  await dialog.getByLabel('Formato dima').selectOption('pdf');
  await dialog.getByLabel('Formato carta').selectOption('a4');
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica PDF 1:1'}).press('Enter')]);
  assert.equal(file.suggestedFilename(),'sgolatura-orizzontale-sterzo-a4.pdf');
  await dialog.getByText('PDF su 2 fogli. Area utile sovrapposta: 15 mm.',{exact:true}).waitFor();
  assert.match(await fs.readFile(await file.path(),'latin1'), /Area utile sovrapposta: 15 mm/);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth+1),true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => el === document.activeElement),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
}

async function exerciseMiters(page) {
  const road = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  const baseline = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  assert.equal(baseline.effective_geometry.seat_joint_inset, 40);
  await openPanel(page, 'panel-tubes', 'Enter');
  const entry = page.locator('#open-miter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Studio di sgolatura'});
  const select = dialog.getByLabel('Giunzione');
  const compute = dialog.getByRole('button', {name:'Calcola dima'});
  const save = dialog.getByRole('button', {name:'Scarica SVG 1:1'});
  assert.equal(await select.evaluate(node => node === document.activeElement), true);
  assert.equal(await save.isDisabled(), true);
  await select.press('Tab');
  assert.equal(await compute.evaluate(node => node === document.activeElement), true);
  const sequence = await page.evaluate(() => window.__previewSequence);
  await compute.press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  assert.equal(await dialog.locator('#miter-result-title').evaluate(node => node === document.activeElement), true);
  assert.equal(await dialog.locator('#miter-preview svg polyline').count(), 2);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-mobile.png')});
  const svgPromise = page.waitForEvent('download');
  await save.press('Enter');
  const downloaded = await svgPromise;
  assert.equal(downloaded.suggestedFilename(), 'sgolatura-orizzontale-sterzo.svg');
  const svg = await fs.readFile(await downloaded.path(), 'utf8');
  assert.match(svg, /width="[0-9.]+mm"/);
  assert.match(svg, /id="scale-100mm"/);
  const format = dialog.getByLabel('Formato dima');
  const paper = dialog.getByLabel('Formato carta');
  assert.equal(await paper.isVisible(), false);
  await format.selectOption('pdf');
  assert.equal(await paper.isVisible(), true);
  await paper.selectOption('a3');
  const pdfButton = dialog.getByRole('button', {name:'Scarica PDF 1:1'});
  await assertNoHorizontalOverflow(page);
  await pdfButton.scrollIntoViewIfNeeded();
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-export-mobile.png')});
  const [pdf] = await Promise.all([page.waitForEvent('download'), pdfButton.press('Enter')]);
  assert.equal(pdf.suggestedFilename(), 'sgolatura-orizzontale-sterzo-a3.pdf');
  assert.match(await fs.readFile(await pdf.path(),'latin1'), /^%PDF-1.7/);
  await format.selectOption('dxf');
  assert.equal(await paper.isVisible(), false);
  const [dxf] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Scarica DXF 1:1'}).press('Enter')]);
  assert.equal(dxf.suggestedFilename(), 'sgolatura-orizzontale-sterzo.dxf');
  assert.match(await fs.readFile(await dxf.path(),'utf8'), /\n\$INSUNITS\n70\n4\n/);
  await format.selectOption('svg');
  await select.selectOption('down_head');
  assert.equal(await save.isDisabled(), true);
  await compute.press('Enter');
  await page.waitForFunction(() => document.querySelector('#miter-status').textContent.includes('bordo'));
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'open-miter');
  assert.equal(await page.evaluate(() => window.__previewSequence), sequence);
  const round = JSON.parse(await fs.readFile(road, 'utf8'));
  round.geometry.seat_joint_inset = 0;
  round.geometry.tube_overrides = {top_tube: {stock_length_mm:650, source:'Fixture di prova',
    stations: [0,650].map(s_mm => ({s_mm,kind:'round',width_mm:28,height_mm:28,wall_mm:0.8}))}};
  const original = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'miter-round.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(round)),
  }));
  await openPanel(page, 'panel-tubes', 'Enter');
  await entry.press('Enter');
  await select.selectOption('top_seat');
  await compute.press('Enter');
  await dialog.getByText(/contatto è discontinuo o incompleto/).waitFor();
  assert.equal(await save.isDisabled(), true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await expand(page, '#frame-tubes-advanced');
  const inset = page.getByRole('spinbutton', {name:'Risalto del piantone (mm)'});
  await inset.fill('-1');
  await page.waitForFunction(() => document.querySelector('#field-seat_joint_inset').getAttribute('aria-invalid') === 'true');
  const raised = await editAndReadPreview(page, async () => {
    await inset.press('ControlOrMeta+A');
    await inset.pressSequentially('25');
    await inset.press('Tab');
  });
  assert.equal(raised.effective_geometry.seat_joint_inset, 25);
  assert.equal(await inset.getAttribute('aria-invalid'), null);
  await assertNoHorizontalOverflow(page);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles(await saved.path()));
  assert.equal(reopened.effective_geometry.seat_joint_inset, 25);
  assert.equal(original.effective_geometry.seat_joint_inset, 0);
  await openPanel(page, 'panel-tubes', 'Enter');
  await entry.press('Enter');
  await select.selectOption('top_seat');
  await compute.press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  assert.equal(await dialog.locator('#miter-preview svg polyline').count(), 2);
  const [seatTemplate] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  assert.equal(seatTemplate.suggestedFilename(), 'sgolatura-orizzontale-piantone.svg');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-top-seat-mobile.png')});
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  const custom = JSON.parse(await fs.readFile(road, 'utf8'));
  custom.geometry.tube_overrides = {top_tube: {stock_length_mm:650, source:'Fixture di prova',
    stations: [0,650].map(s_mm => ({s_mm,kind:'oval',width_mm:s_mm === 0 ? 30 : 36,height_mm:28,wall_mm:0.8}))}};
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'miter-tapered-source.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(custom)),
  }));
  if (!(await page.locator('#panel-tubes').evaluate(node => node.open))) {
    await openPanel(page, 'panel-tubes', 'Enter');
  }
  await entry.press('Enter');
  await select.selectOption('top_head');
  await compute.press('Enter');
  await page.waitForFunction(() => document.querySelector('#miter-status').textContent.includes('sezione esterna circolare o ovale costante'));
  assert.equal(await save.isDisabled(), true);
  assert.equal(await compute.evaluate(node => node === document.activeElement), true);
  await select.selectOption('down_bb');
  await compute.press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  assert.equal(await save.isEnabled(), true);
  const options = dialog.locator('#miter-build-options');
  assert.equal(await options.evaluate(node => node.open), false);
  await options.locator('summary').press('Enter');
  assert.equal(await options.locator('input[value="down_bb"]').isChecked(), true);
  const build = options.getByRole('button', {name:'Genera 3D con sgolature'});
  await options.locator('input[value="down_bb"]').press('Space');
  assert.equal(await build.isDisabled(), true);
  await options.locator('input[value="down_head"]').press('Space');
  await options.locator('input[value="down_bb"]').press('Space');
  await select.selectOption('down_bb_seat');
  await compute.press('Enter');
  await dialog.locator('#miter-result-title').waitFor({state:'visible'});
  const [compound] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  assert.equal(compound.suggestedFilename(), 'sgolatura-obliquo-movimento-e-piantone.svg');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-compound-miter-mobile.png')});
  assert.equal(await options.locator('input[value="down_bb_seat"]').isChecked(), true);
  assert.equal(await options.locator('input[value="down_bb"]').isChecked(), false);
  await options.locator('input[value="down_bb"]').press('Space');
  assert.equal(await options.locator('input[value="down_bb_seat"]').isChecked(), false);
  await options.locator('input[value="down_bb_seat"]').press('Space');
  await assertNoHorizontalOverflow(page);
  await options.screenshot({path:path.join(artifacts,'bikecraft-ux-miter-build-mobile.png')});
  let request;
  await page.route('**/api/build/start', async route => {
    request = route.request().postDataJSON();
    await route.fulfill({json:{job_id:'e'.repeat(32),status:'complete',input_sha256:'hash',
      attempt:1,error:null,miter_joints:request.miter_joints,body_count:9,download:{}}});
  });
  await build.press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#build-status').filter({hasText:'Sgolature selezionate: 2'}).waitFor();
  assert.deepEqual(request.miter_joints, ['down_head','down_bb_seat']);
  assert.equal(request.source_job_id, undefined);
  assert.equal(request.document.geometry.tube_overrides.top_tube.stations[0].kind, 'oval');
}

async function exerciseOvalLateralWallBound(page, layout) {
  const fixture = JSON.parse(await fs.readFile(path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json'), 'utf8'));
  const stock = (kind, sizes, bends = []) => ({
    source:'Synthetic wall-distance witness', stock_length_mm:900, trim_start_mm:40, roll_deg:12, bends,
    stations:sizes.map(([s_mm, width_mm, height_mm]) => ({s_mm, kind, width_mm, height_mm, wall_mm:1})),
  });
  fixture.geometry.tube_overrides = {
    down_tube:stock('oval', [[0, 28, 27.95], [900, 190, 189.95]]),
    top_tube:stock('round', [[0, 28, 28], [900, 60, 60]]),
    seat_tube:stock('oval', [[0, 36, 26], [900, 40, 30]], [{fraction:.5, offset_mm:12, radius_mm:70}]),
  };
  const result = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'oval-wall-distance.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(fixture)),
  }));
  const labels = {
    en:'Lower bound on the distance between side walls in the theoretical 3D model',
    it:'Limite inferiore della distanza tra pareti laterali nel modello 3D teorico',
    de:'Untere Grenze des Abstands zwischen den Seitenwänden im theoretischen 3D-Modell',
    es:'Límite inferior de la distancia entre paredes laterales en el modelo 3D teórico',
    fr:'Borne inférieure de la distance entre les parois latérales du modèle 3D théorique',
    pt:'Limite inferior da distância entre paredes laterais no modelo 3D teórico',
  };
  const language = async value => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await language('en');
  await openPanel(page, 'panel-tubes', 'Enter');
  const member = page.getByRole('combobox', {name:'Frame tube', exact:true});
  const section = page.locator('#tube-section-inspector');
  const summary = section.locator('summary');
  const bound = section.locator('#tube-lateral-wall-bound');
  const sectionWall = section.locator('#tube-wall-bound');
  assert.equal(await section.evaluate(el => el.open), false);
  await member.selectOption('down_tube');
  assert.equal(await member.inputValue(), 'down_tube');
  await summary.press('Space');
  const raw = result.tubing.down_tube.minimum_lateral_wall_bound_mm;
  assert.ok(raw > .9945 && raw < .995, 'fixture must detect upward rounding');
  await section.getByText(labels.en + ' · 0.994 mm', {exact:true}).waitFor();
  assert.match(await sectionWall.textContent(), /^Cross-section wall lower bound/);
  await page.keyboard.press('Tab');
  const station = section.getByRole('combobox', {name:'Position along tube'});
  assert.equal(await station.evaluate(el => el === document.activeElement), true);
  await station.selectOption('1');
  assert.equal(await section.locator('#tube-section-station').inputValue(), '1');
  assert.equal(await bound.textContent(), labels.en + ' · 0.994 mm');
  await summary.press('Enter');
  assert.equal(await bound.isHidden(), true);
  assert.equal(await summary.evaluate(el => el === document.activeElement), true);
  await summary.press('Enter');
  assert.equal(await section.locator('#tube-section-station').inputValue(), '1');
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);
  assert.equal(await section.evaluate(el => el.scrollWidth <= el.clientWidth), true);

  if (layout === 'desktop') {
    for (const locale of ['it','de','es','fr','pt','en']) {
      await language(locale);
      const formatted = new Intl.NumberFormat(locale, {maximumFractionDigits:3}).format(.994);
      await section.getByText(labels[locale] + ' · ' + formatted + ' mm', {exact:true}).waitFor();
      assert.equal(await section.locator('#tube-section-station').inputValue(), '1');
    }
  }

  await member.selectOption('top_tube');
  assert.equal(await member.inputValue(), 'top_tube');
  assert.equal(await bound.isHidden(), true);
  await section.getByText(/^Minimum distance between walls in the theoretical 3D geometry/).waitFor();
  await member.selectOption('seat_tube');
  assert.equal(await member.inputValue(), 'seat_tube');
  const curved = result.tubing.seat_tube;
  assert.ok(curved.minimum_lateral_wall_bound_mm > 0);
  assert.equal(curved.minimum_lateral_wall_mm, null);
  const curvedDisplay = new Intl.NumberFormat('en', {maximumFractionDigits:3})
    .format(Math.floor(curved.minimum_lateral_wall_bound_mm * 1000) / 1000);
  await section.getByText(labels.en + ' · ' + curvedDisplay + ' mm', {exact:true}).waitFor();
  await section.getByText(/^Cross-section wall lower bound/).waitFor();
  await member.selectOption('down_tube');
  await section.getByText(labels.en + ' · 0.994 mm', {exact:true}).waitFor();
  assert.equal(await section.locator('#tube-section-station').inputValue(), '1');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), result.document);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);
  assert.equal(await section.evaluate(el => el.scrollWidth <= el.clientWidth), true);
  if (layout !== 'reflow') {
    await section.screenshot({path:path.join(artifacts, `bikecraft-ux-oval-wall-${layout}.png`)});
  }

  const fragile = structuredClone(fixture);
  const first = 1 + 2*Number.EPSILON;
  fragile.geometry.tube_overrides.top_tube = {
    stock_length_mm:800, trim_start_mm:Number.EPSILON/2, source:'Original material station witness',
    stations:[[0,1], [first,1], [first+Number.EPSILON,.25], [first+2*Number.EPSILON,1], [800,1]]
      .map(([s_mm, wall_mm]) => ({s_mm, kind:'oval', width_mm:36, height_mm:26, wall_mm})),
  };
  const fragilePreview = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'thin-stock-station.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(fragile)),
  }));
  if (!await page.locator('#panel-tubes').evaluate(el => el.open)) await openPanel(page, 'panel-tubes', 'Enter');
  await member.selectOption('top_tube');
  if (!await section.evaluate(el => el.open)) await summary.press('Enter');
  const fragileTube = fragilePreview.tubing.top_tube;
  assert.equal(fragileTube.minimum_lateral_wall_mm, null);
  assert.equal(fragileTube.minimum_section_wall_exact_mm, null);
  assert.ok(fragileTube.minimum_lateral_wall_bound_mm > 0 && fragileTube.minimum_lateral_wall_bound_mm < .001);
  await section.getByText(labels.en + ' · 0 mm', {exact:true}).waitFor();
  await section.getByText('Cross-section wall lower bound · 0.18 mm', {exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), fragilePreview.document);
}

async function exerciseTubingEnglish(page) {
  const file = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page,() => page.locator('#file').setInputFiles(file));
  const language = async value => {
    await page.locator('#open-preferences').press('Enter');
    await page.locator('#preferences-ui-language').selectOption(value);
    await page.locator('#preferences-save').press('Enter');
    await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  };
  await language('en');
  await openPanel(page,'panel-tubes','Enter');
  const edit = page.getByRole('button',{name:'Edit profile'});
  const editor = page.getByRole('dialog',{name:'Profile · Top tube'});
  const shape = editor.getByRole('combobox',{name:'Cross-section shape'});
  const first = editor.locator('#tube-first-section');
  await edit.press('Enter');
  await shape.selectOption('oval');
  await first.getByRole('spinbutton', {name:'Width (mm)', exact:true}).fill('40');
  await first.getByRole('spinbutton', {name:'Height (mm)', exact:true}).fill('30');
  await first.getByRole('spinbutton', {name:'Wall (mm)', exact:true}).fill('1.2');
  await editor.getByText('Path and bends',{exact:true}).press('Enter');
  await editor.getByRole('button',{name:'Add bend'}).press('Enter');
  await editor.getByRole('button',{name:'Remove bend 1'}).waitFor();
  const profile = await editAndReadPreview(page,() => editor.getByRole('button',{name:'Apply profile'}).press('Enter'));
  assert.equal(profile.document.geometry.tube_overrides.top_tube.bends.length,1);
  const section = page.locator('#tube-section-inspector');
  await section.getByText('Tube cross-section',{exact:true}).press('Enter');
  await section.getByRole('combobox',{name:'Position along tube'}).waitFor();
  const station = section.locator('#tube-section-station');
  await station.selectOption('1');
  await section.getByText(/Nominal wall 1\.2 mm/).waitFor();
  const constantMinimum = profile.tubing.top_tube.minimum_section_wall_exact_mm;
  assert.ok(constantMinimum > 1.1 && constantMinimum < 1.2);
  assert.equal(profile.tubing.top_tube.minimum_lateral_wall_mm, constantMinimum);
  const minimumEn = new Intl.NumberFormat('en',{maximumFractionDigits:3}).format(constantMinimum);
  assert.equal(await section.locator('#tube-wall-bound').textContent(),
    'Minimum distance between walls in the theoretical 3D geometry · ≈ ' + minimumEn + ' mm');
  assert.equal(await section.locator('#tube-section-wall').isHidden(),true);
  await section.getByRole('img',{name:'Outer and inner cross-section in the tube’s local axes'}).waitFor();
  await language('it');
  assert.equal(await station.inputValue(),'1');
  await section.getByText(/Parete nominale 1,2 mm/).waitFor();
  const minimumIt = new Intl.NumberFormat('it',{maximumFractionDigits:3}).format(constantMinimum);
  assert.equal(await section.locator('#tube-wall-bound').textContent(),
    'Distanza minima tra le pareti nella geometria 3D teorica · ≈ ' + minimumIt + ' mm');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),profile.document);
  await language('en');

  await edit.press('Enter');
  await shape.selectOption('aero');
  await editor.getByRole('button',{name:'Apply profile'}).press('Enter');
  await editor.getByRole('alert').filter({hasText:'the chord must exceed the rear diameter'}).waitFor();
  await page.keyboard.press('Escape');
  await editor.waitFor({state:'hidden'});

  await page.getByRole('combobox',{name:'Frame tube',exact:true}).selectOption('seat_tube');
  const sleeve = page.locator('#seat-sleeve-entry');
  await sleeve.getByText('Seat tube sleeves',{exact:true}).press('Enter');
  await sleeve.getByRole('button',{name:'Add upper sleeve'}).press('Enter');
  const sleeveEditor = page.getByRole('dialog',{name:'Upper seat tube sleeve'});
  await sleeveEditor.getByRole('spinbutton', {name:'Sleeve length (mm)', exact:true}).fill('58.5');
  const sleeved = await editAndReadPreview(page,() => sleeveEditor.getByRole('button',{name:'Apply sleeve'}).press('Enter'));
  assert.equal(sleeved.document.geometry.seat_sleeve.length_mm,58.5);
  await sleeve.getByText(/Length 58\.5 mm/).waitFor();

  const topology = page.locator('#panel-topology');
  await topology.locator(':scope > summary').press('Enter');
  await topology.getByRole('button',{name:'Configure topology'}).press('Enter');
  const topologyEditor = page.getByRole('dialog',{name:'Frame topology'});
  await topologyEditor.getByRole('button',{name:'Add tube'}).press('Enter');
  const endpoint = topologyEditor.getByLabel('End anchor');
  await endpoint.selectOption('seat_tube');
  const apply = topologyEditor.getByRole('button',{name:'Apply topology'});
  await apply.press('Enter');
  await topologyEditor.getByRole('alert').filter({hasText:'two different tubes'}).waitFor();
  await endpoint.selectOption('down_tube');
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);
  const reinforced = await editAndReadPreview(page,() => apply.press('Enter'));
  assert.equal(reinforced.document.geometry.topology.extra_tubes[0].id,'aggiuntivo-1');
  await expand(page, '#frame-topology-advanced');
  await topology.getByText(/1 extra tube/).waitFor();

  const round = JSON.parse(await fs.readFile(file,'utf8'));
  round.geometry.tube_overrides = {top_tube:{
    stock_length_mm:900, trim_start_mm:40, reverse:true,
    source:'Synthetic tapered tube',
    stations:[[0,28,1.4],[450,91,.7],[900,154,1.2]].map(([s, diameter, wall]) => ({
      s_mm:s, kind:'round', width_mm:diameter, height_mm:diameter, wall_mm:wall,
    })),
  }};
  page.once('dialog', dialog => dialog.accept());
  const roundPreview = await editAndReadPreview(page,() => page.locator('#file').setInputFiles({
    name:'round-wall.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(round)),
  }));
  const roundTube = roundPreview.tubing.top_tube;
  assert.ok(Math.abs(roundTube.minimum_lateral_wall_mm - .7 / Math.hypot(1,.07)) < 1e-9);
  await openPanel(page,'panel-tubes','Enter');
  await page.getByRole('combobox',{name:'Frame tube',exact:true}).selectOption('top_tube');
  const sectionSummary = section.locator(':scope > summary');
  if (!await section.evaluate(element => element.open)) await sectionSummary.press('Enter');
  await section.getByText('Minimum distance between walls in the theoretical 3D geometry · ≈ 0.698 mm').waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);

  // This short stock can fail geometry validation. Its citation still follows the choice.
  await page.locator('#field-down_tube-supplier').selectOption('dedacciai');
  await page.locator('#field-down_tube-series').selectOption('Dedacciai ZERO (2017)');
  await page.locator('#field-down_tube').selectOption('MTO286A303');
  const source = page.locator('#field-down_tube-source');
  assert.equal(await source.getAttribute('href'), 'https://dedacciai.com/media/wysiwyg/download/steel.pdf#page=4');
  assert.ok((await source.innerText()).includes('page 4'));
}

async function exerciseFrameTopology(page) {
  const road = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  await closeOpenPanels(page);
  const detail = page.locator('#panel-topology');
  assert.equal(await detail.evaluate(el=>el.open),false);
  await detail.locator(':scope > summary').press('Enter');
  const entry = detail.getByRole('button',{name:'Configura topologia'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Topologia del telaio'});
  const omit = dialog.getByRole('checkbox',{name:'Rimuovi il tubo orizzontale standard'});
  const add = dialog.getByRole('button',{name:'Aggiungi tubo'});
  const apply = dialog.getByRole('button',{name:'Applica topologia'});
  await omit.press('Space');
  await add.press('Enter');
  const end = dialog.getByLabel('Attacco finale');
  await end.selectOption('seat_tube');
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'due tubi presenti e diversi'}).waitFor();
  await end.selectOption('rear_axle');
  assert.equal(await dialog.getByRole('alert').count(),0);
  assert.match(await dialog.textContent(), /0% destra, 100% sinistra/);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({path:path.join(artifacts,'bikecraft-ux-frame-topology-mobile.png')});
  const edited = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(edited.effective_geometry.topology.omit_top_tube,true);
  assert.equal(edited.effective_geometry.topology.extra_tubes[0].end.tube,'rear_axle');
  assert.equal(edited.metrics.standover_mm,null);
  const drawing = page.locator('#drawing');
  const standard = drawing.locator('[data-tube="top_tube"]');
  const extra = drawing.locator('[data-extra-tube="aggiuntivo-1"]');
  assert.equal(await standard.count(),0);
  assert.equal(await extra.count(),1);
  await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(await standard.count(),1);
  assert.equal(await extra.count(),0);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await file.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'step-through.json',mimeType:'application/json',buffer,
  }));
  assert.equal(await extra.count(),1);
  await openPanel(page,'panel-topology','Enter');
  await entry.press('Enter');
  assert.equal(await dialog.getByLabel('Attacco finale').inputValue(), 'rear_axle');
  await dialog.getByRole('button',{name:'Rimuovi aggiuntivo-1'}).press('Enter');
  await omit.press('Space');
  await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(await standard.count(),1);
  assert.equal(await extra.count(),0);
}

async function exerciseBbShellTopology(page) {
  const fixture = path.resolve(__dirname,'../examples/bb-shell-braced-study.json');
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  assert.deepEqual(loaded.effective_geometry.topology.extra_tubes.map(t => t.start.tube), ['bb_shell','bb_shell']);
  await openPanel(page,'panel-topology','Enter');
  const detail = page.locator('#panel-topology');
  if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  const entry = detail.getByRole('button',{name:'Configura topologia'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Topologia del telaio'});
  assert.match(await dialog.textContent(), /scatola movimento: 0% destra, 100% sinistra \(larghezza nominale\)/i);
  const starts = dialog.getByLabel('Attacco iniziale');
  assert.equal(await starts.nth(0).inputValue(), 'bb_shell');
  assert.equal(await starts.nth(1).inputValue(), 'bb_shell');
  assert.equal(await starts.nth(0).locator('option:checked').textContent(), 'Scatola movimento (asse nominale)');
  await assertNoHorizontalOverflow(page);
  const applied = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.deepEqual(applied.effective_geometry.topology.extra_tubes.map(t => t.start.tube), ['bb_shell','bb_shell']);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await saved.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'bb-study.json',mimeType:'application/json',buffer}));
  await openPanel(page,'panel-topology','Enter');
  await entry.press('Enter');
  assert.equal(await starts.nth(0).inputValue(), 'bb_shell');
  assert.equal(await starts.nth(1).inputValue(), 'bb_shell');
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => document.activeElement === el), true);
}

async function exerciseOptionalDownTube(page) {
  const road = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(road));
  await openPanel(page,'panel-accessories','Enter');
  await page.locator('#cargo-panel > summary').press('Enter');
  const bag = page.locator('#frame-bag-dialog');
  const saveBag = bag.getByRole('button',{name:'Salva borsa'});
  await page.locator('#frame-bag-open').press('Enter');
  await bag.locator('summary').press('Enter');
  await bag.getByLabel('Area della sagoma utile (%)').fill('75');
  const withBag = await editAndReadPreview(page, () => saveBag.press('Enter'));
  const detail = page.locator('#panel-topology');
  if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  const entry = detail.getByRole('button',{name:'Configura topologia'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Topologia del telaio'});
  await dialog.getByRole('button',{name:'Aggiungi tubo'}).press('Enter');
  const remove = dialog.getByRole('checkbox',{name:'Rimuovi il tubo obliquo standard'});
  const downDatum = dialog.locator('#topology-down-datum');
  assert.equal(await downDatum.isHidden(),true);
  await remove.press('Space');
  await downDatum.filter({hasText:/innesto teorico/}).waitFor();
  const end = dialog.getByLabel('Attacco finale');
  assert.equal(await end.locator('option[value="down_tube"]').evaluate(option => option.disabled), true);
  const apply = dialog.getByRole('button',{name:'Applica topologia'});
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'due tubi presenti e diversi'}).waitFor();
  await end.selectOption('head_tube');
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'salva una sagoma personalizzata in Posizione e sagoma'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),withBag.document);
  await page.keyboard.press('Escape');
  await openPanel(page, 'panel-accessories', 'Enter');
  await page.locator('#frame-bag-open').click();
  await bag.locator('summary').press('Enter');
  await bag.getByLabel('Usa una sagoma personalizzata').check();
  const customBag = await editAndReadPreview(page, () => saveBag.press('Enter'));
  assert.equal(customBag.document.cargo.frame_bag.area_percent,undefined);

  await openPanel(page, 'panel-topology', 'Enter');
  await entry.click();
  await remove.press('Space');
  await dialog.getByRole('button',{name:'Aggiungi tubo'}).press('Enter');
  await assertNoHorizontalOverflow(page);
  const edited = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(edited.cargo.frame_bag.generated_side_area_percent,null);
  assert.equal('down_tube' in edited.cargo.frame_bag.clearance,false);
  assert.equal(edited.effective_geometry.topology.omit_down_tube, true);
  assert.equal(edited.effective_geometry.topology.extra_tubes[0].end.tube, 'head_tube');
  assert.equal(await page.locator('#drawing [data-tube="down_tube"]').count(), 0);
  assert.equal(await page.locator('#tube-member option[value="down_tube"]').evaluate(option => option.disabled), true);
  await expand(page, '#frame-topology-advanced');
  await detail.getByText(/Obliquo rimosso/).waitFor();
  await openPanel(page, 'panel-tubes', 'Enter');
  await page.locator('#open-miter').click();
  const miter = page.locator('#miter-dialog');
  await miter.waitFor();
  assert.equal(await miter.locator('#miter-joint option[value="down_head"]').evaluate(option => option.disabled), true);
  await page.locator('#close-miter').press('Enter');
  await openPanel(page,'panel-cockpit','Enter');
  await page.locator('#open-steering').press('Enter');
  const steering = page.locator('#steering-dialog');
  await steering.waitFor();
  assert.equal(await steering.locator('#steering-analysis option[value="front"]').evaluate(option => option.disabled), true);
  assert.equal(await steering.locator('#steering-down-unavailable').isVisible(), true);
  await steering.locator('#steering-close').press('Enter');
  await openPanel(page,'panel-tubes','Enter');
  await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(await page.locator('#drawing [data-tube="down_tube"]').count(), 1);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await file.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'no-down.json',mimeType:'application/json',buffer}));
  assert.equal(await page.locator('#drawing [data-tube="down_tube"]').count(), 0);
  await openPanel(page,'panel-topology','Enter');
  await entry.click();
  assert.equal(await remove.isChecked(), true);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el => document.activeElement === el), true);
  await openPanel(page,'panel-cockpit','Enter');
  await editAndReadPreview(page, () => page.locator('#attach-front-end').press('Enter'));
  await openPanel(page, 'panel-fork', 'Enter');
  await page.getByText('Tipo e sospensione', {exact:true}).press('Space');
  await editAndReadPreview(page, () => page.getByLabel('Tipo di forcella').selectOption('suspension'));
  assert.equal(await page.locator('#open-fork-travel').isDisabled(), true);
  assert.equal(await page.locator('#fork-travel-unavailable').isVisible(), true);
  assert.match(await page.locator('#fork-travel-unavailable').textContent(), /richiede il tubo obliquo/);
  await assertNoHorizontalOverflow(page);
}

async function exerciseFrameConnectivity(page) {
  const source = JSON.parse(await fs.readFile(path.resolve(__dirname,'../examples/no-downtube-study.json'),'utf8'));
  source.topology.omit_top_tube = true;
  source.topology.extra_tubes = [];
  const load = value => page.locator('#file').setInputFiles({name:'connectivity.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(value))});
  const loaded = await editAndReadPreview(page, () => load(source));
  await openPanel(page, 'panel-tubes', 'Enter');
  const topology = page.locator('#panel-topology');
  if (!await topology.evaluate(el => el.open)) await topology.locator(':scope > summary').press('Enter');
  await expand(page, '#frame-topology-advanced');
  const details = page.locator('#connectivity-details');
  assert.equal(await details.evaluate(el => el.open), false);
  await details.locator(':scope > summary').press('Enter');
  await page.evaluate(() => {
    window.__connectivityLiveChanges = [];
    new MutationObserver(() => window.__connectivityLiveChanges.push(document.querySelector('#connectivity-status').textContent)).observe(
      document.querySelector('#connectivity-status'), {childList:true,characterData:true,subtree:true});
    window.__failConnectivity = true;
  });
  await page.locator('#connectivity-run').press('Enter');
  await page.locator('#connectivity-status').filter({hasText:'Impossibile calcolare'}).waitFor();
  assert.equal(await page.locator('#connectivity-run').evaluate(el => document.activeElement === el), true);
  const announcements = await page.evaluate(() => window.__connectivityLiveChanges.filter(Boolean));
  assert.deepEqual(announcements, ['Impossibile calcolare il rapporto. Riprova.']);
  await page.evaluate(() => { window.__failConnectivity = false; });
  await page.locator('#connectivity-run').press('Enter');
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.locator('#connectivity-heading').evaluate(el => document.activeElement === el), true);
  assert.equal(await page.locator('#connectivity-groups > li').count(), 2);
  assert.match(await page.locator('#connectivity-anchors').innerText(), /Asse posteriore/);
  assert.match(await page.locator('#connectivity-groups').innerText(), /proxy semplificato/);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), loaded.document);
  await assertNoHorizontalOverflow(page);

  // A slow success still focuses the result if the user stays on the button.
  await page.evaluate(() => { window.__holdCore = true; });
  await page.locator('#connectivity-run').press('Enter');
  await page.waitForFunction(() => window.__heldCoreCount() > 0);
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.locator('#connectivity-heading').evaluate(el => document.activeElement === el), true);

  // An in-flight request keeps its button focusable but cannot be submitted twice.
  await page.evaluate(() => { window.__holdCore = true; });
  await page.locator('#connectivity-run').press('Enter');
  await page.waitForFunction(() => window.__heldCoreCount() > 0);
  assert.equal(await page.locator('#connectivity-progress').isVisible(), true);
  assert.equal(await page.locator('#connectivity-run').getAttribute('aria-busy'), 'true');
  assert.equal(await page.locator('#connectivity-run').getAttribute('aria-disabled'), 'true');
  assert.equal(await page.locator('#connectivity-run').evaluate(el => document.activeElement === el), true);
  const count = await page.evaluate(() => window.__connectivityCalls);
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(() => window.__connectivityCalls), count);
  await page.keyboard.press('Tab');
  const focused = await page.evaluate(() => document.activeElement.id);
  assert.notEqual(focused, 'connectivity-run');
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.id), focused);
  assert.equal(await page.locator('#connectivity-progress').isHidden(), true);
  assert.equal(await page.locator('#connectivity-run').getAttribute('aria-busy'), 'false');
  assert.deepEqual(await page.evaluate(() => window.__connectivityLiveChanges.filter(Boolean)), announcements);

  // Returning to the button after moving away does not authorize a focus jump.
  await page.evaluate(() => { window.__holdCore = true; });
  await page.locator('#connectivity-run').press('Enter');
  await page.waitForFunction(() => window.__heldCoreCount() > 0);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  assert.equal(await page.locator('#connectivity-run').evaluate(el => document.activeElement === el), true);
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.locator('#connectivity-run').evaluate(el => document.activeElement === el), true);

  // Error is announced once even when the user has moved to another control.
  await page.evaluate(() => { window.__holdCore = true; window.__failConnectivity = true; });
  await page.locator('#connectivity-run').press('Enter');
  await page.waitForFunction(() => window.__heldCoreCount() > 0);
  await page.keyboard.press('Tab');
  const errorFocus = await page.evaluate(() => document.activeElement.id);
  await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); window.__failConnectivity = false; });
  await page.locator('#connectivity-status').filter({hasText:'Impossibile calcolare'}).waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.id), errorFocus);
  assert.deepEqual(await page.evaluate(() => window.__connectivityLiveChanges.filter(Boolean)), [...announcements, ...announcements]);
  await page.locator('#connectivity-run').press('Enter');
  await page.locator('#connectivity-result').waitFor();

  // A delayed old result must not reappear when a new project is opened.
  await page.evaluate(() => { window.__holdCore = true; });
  await page.locator('#connectivity-run').press('Enter');
  await page.waitForFunction(() => window.__heldCoreCount() > 0);
  assert.equal(await page.locator('#connectivity-result').isHidden(), true);
  await page.evaluate(() => { window.__holdCore = false; });
  source.topology.extra_tubes = [{id:'reconnect',start:{tube:'seat_tube',fraction:0.5},end:{tube:'head_tube',fraction:0.5},diameter_mm:16,wall_mm:1}];
  const connected = await editAndReadPreview(page, () => load(source));
  await page.evaluate(() => window.__releaseCore());
  assert.equal(await page.locator('#connectivity-result').isHidden(), true);
  await page.locator('#connectivity-run').press('Enter');
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.locator('#connectivity-groups > li').count(), 1);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), connected.document);
  await assertNoHorizontalOverflow(page);
}

async function exerciseOpenBranchedFixture(page) {
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/open-branched-frame-study.json')));
  assert.equal(loaded.effective_geometry.topology.omit_top_tube,true);
  assert.equal(loaded.effective_geometry.topology.omit_down_tube,true);
  for (const id of ['montante-ramo','trave-principale']) assert.equal(await page.locator(`#drawing [data-extra-tube="${id}"]`).count(),1);
  for (const id of ['top_tube','down_tube']) assert.equal(await page.locator(`#drawing [data-tube="${id}"]`).count(),0);
  await openPanel(page,'panel-tubes','Enter');
  const topology=page.locator('#panel-topology');
  if (!await topology.evaluate(el=>el.open)) await topology.locator(':scope > summary').press('Enter');
  await expand(page, '#frame-topology-advanced');
  const details=page.locator('#connectivity-details');
  if (!await details.evaluate(el=>el.open)) await details.locator(':scope > summary').press('Enter');
  await page.locator('#connectivity-run').press('Enter');
  await page.locator('#connectivity-result').waitFor();
  assert.equal(await page.locator('#connectivity-groups > li').count(),1);
  const group=await page.locator('#connectivity-groups').innerText();
  assert.match(group,/montante-ramo/); assert.match(group,/trave-principale/);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),loaded.document);
  await assertNoHorizontalOverflow(page);
  const [file]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await fs.readFile(await file.path());
  const reopened=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({name:'open-branched.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.geometry.topology,loaded.document.geometry.topology);
}

async function exerciseNominalJointLoop(page) {
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/nominal-joint-loop-study.json')));
  await openPanel(page,'panel-tubes','Enter');
  const detail=page.locator('#panel-topology');
  if (!await detail.evaluate(el=>el.open)) await detail.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const dialog=page.locator('#topology-dialog');
  const jointDetails=dialog.locator('#topology-joints').locator('xpath=..');
  assert.equal(await jointDetails.evaluate(el=>el.open),false);
  await jointDetails.locator('summary').press('Enter');
  const node=dialog.locator('#topology-joints [data-joint-id="a"]');
  assert.match(await jointDetails.innerText(), /inizialmente il movimento centrale/);
  await dialog.locator('#add-topology-joint').press('Enter');
  const added=dialog.locator('#topology-joints [data-joint-id="nodo-1"]');
  assert.equal(await added.locator('[name="X"]').evaluate(el=>document.activeElement===el),true);
  await added.getByRole('button',{name:'Rimuovi nodo nodo-1'}).press('Enter');
  await node.locator('[name="Y"]').fill('20');
  const changed=await editAndReadPreview(page,()=>dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.deepEqual(changed.document.geometry.topology.joints[0].position_mm,[180,20,320]);
  assert.equal(await page.locator('#drawing [data-extra-tube="ab"]').count(),1);
  assert.equal(await page.locator('#drawing [data-extra-tube="ca"]').count(),1);
  const restored=await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(restored.document.geometry.topology,loaded.document.geometry.topology);
  await page.locator('#open-topology').press('Enter');
  if (!await jointDetails.evaluate(el=>el.open)) await jointDetails.locator('summary').press('Enter');
  await node.getByRole('button',{name:'Rimuovi nodo a'}).press('Enter');
  await dialog.getByRole('button',{name:'Applica topologia'}).press('Enter');
  assert.equal(await dialog.locator('#topology-error').isVisible(),true);
  await dialog.getByRole('button',{name:'Annulla'}).press('Enter');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),restored.document);
  await page.locator('#open-topology').press('Enter');
  if (!await jointDetails.evaluate(el=>el.open)) await jointDetails.locator('summary').press('Enter');
  await dialog.locator('#add-topology-joint').press('Enter');
  const newJoint=dialog.locator('#topology-joints [data-joint-id="nodo-1"]');
  for (const [axis,value] of [['X','70'],['Y','30'],['Z','80']]) await newJoint.locator(`[name="${axis}"]`).fill(value);
  await dialog.locator('#add-extra-tube').press('Enter');
  await dialog.locator('#topology-members > fieldset').last().locator('[name="start_tube"]').selectOption('joint:nodo-1');
  const created=await editAndReadPreview(page,()=>dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.deepEqual(created.document.geometry.topology.joints.at(-1).position_mm,[70,30,80]);
  assert.equal(created.document.geometry.topology.extra_tubes.at(-1).start.tube,'joint:nodo-1');
  const again=await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(again.document.geometry.topology,loaded.document.geometry.topology);
  await assertNoHorizontalOverflow(page);
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await fs.readFile(await saved.path());
  const reopened=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({name:'circuito.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.geometry.topology,loaded.document.geometry.topology);
}

async function exerciseIndependentSeatFit(page) {
  const initial=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/independent-seat-fit-study.json')));
  await openPanel(page,'panel-seating','Enter');
  const detail=page.locator('#seating-independent-details');
  assert.equal(await detail.evaluate(el=>el.open),false);
  assert.equal(await page.locator('#seating-fit-x').isDisabled(),true);
  await openPanel(page,'panel-seatpost','Enter');
  assert.match(await page.locator('#seating-insertion-status').innerText(),/non disponibili/);
  await openPanel(page,'panel-seating','Enter');
  assert.equal(await page.locator('#seating-position-mode').isDisabled(),true);
  assert.equal(initial.seating.metrics.available_insertion,'unavailable');
  assert.equal(initial.seating.metrics.nominal_seat_bore_mm,null);
  assert.equal(initial.seating.primitives.some(p=>p.id.startsWith('seatpost_')),false);
  await detail.locator('summary').press('Enter');
  await page.locator('#seating-fit-az').fill('0');
  assert.equal(await page.locator('#seating-fit-az').evaluate(el=>el.form),null);
  assert.equal(await page.locator('#geometry').evaluate(el=>el.checkValidity()),true);
  await page.locator('#seating-fit-apply').press('Enter');
  assert.equal(await page.locator('#seating-fit-az').evaluate(el=>el.validity.customError),true);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),initial.document);
  await page.locator('#seating-fit-az').fill('1');
  await page.locator('#seating-fit-x').fill('70');
  const changed=await editAndReadPreview(page,()=>page.locator('#seating-fit-apply').press('Enter'));
  assert.deepEqual(changed.document.seating.independent_fit_datum.origin_mm,[70,30,600]);
  assert.equal(changed.seating_setup_datums.seat_axis_origin[0],70);
  assert.equal(changed.seating.primitives.some(p=>p.id.startsWith('seatpost_')),false);
  const restored=await editAndReadPreview(page,()=>page.locator('#seating-fit-restore').press('Enter'));
  assert.equal(restored.document.seating.independent_fit_datum,undefined);
  assert.equal(restored.seating.primitives.some(p=>p.id==='seatpost_body'),true);
  const reapplied=await editAndReadPreview(page,()=>page.locator('#seating-fit-apply').press('Enter'));
  assert.equal(reapplied.document.seating.independent_fit_datum.origin_mm[0],70);
  await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  const undone=await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(undone.document.seating.independent_fit_datum,changed.document.seating.independent_fit_datum);
  await detail.locator('summary').press('Enter');
  await page.waitForFunction(()=>document.querySelector('#seating-fit-x').disabled);
  await assertNoHorizontalOverflow(page);
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await fs.readFile(await saved.path());
  const reopened=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({name:'fit.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.seating.independent_fit_datum,changed.document.seating.independent_fit_datum);
}

async function exerciseProjectWizard(page) {
  await showGeometry(page);
  await editAndReadPreview(page,()=>page.locator('#field-reach').fill('400'));
  const original=await page.evaluate(()=>window.__lastPreview.document);
  await page.locator('#new').press('Enter');
  const direct=page.locator('#new-project'); await direct.waitFor();
  assert.equal(await direct.locator('#create-project').isVisible(),true);
  await page.route('**/api/project-wizard',route=>route.fulfill({status:503,json:{error:'offline'}}),{times:1});
  await direct.locator('#start-project-wizard').press('Enter');
  const dialog=page.locator('#project-wizard'); await dialog.waitFor();
  await dialog.locator('#wizard-error').filter({hasText:'non disponibile'}).waitFor();
  await dialog.locator('#wizard-retry').press('Enter');
  await dialog.locator('#wizard-preset-choice').waitFor({state:'visible'});
  await dialog.locator('#wizard-name').fill('Viaggio di prova');
  await dialog.locator('#wizard-preset-choice').selectOption('gravel');
  await dialog.locator('#wizard-draft-options > summary').press('Enter');
  const [draftFile]=await Promise.all([page.waitForEvent('download'),dialog.locator('#wizard-export').press('Enter')]);
  assert.equal(draftFile.suggestedFilename(),'bikecraft-wizard-draft.json');
  const draftBytes=await fs.readFile(await draftFile.path()),draft=JSON.parse(draftBytes);
  assert.equal(draft.answers.preset,'gravel'); assert.equal(draft.answers.name,'Viaggio di prova');
  const input=dialog.locator('#wizard-import');
  await input.setInputFiles({name:'bad.json',mimeType:'application/json',buffer:Buffer.from('{')});
  await dialog.locator('#wizard-error').filter({hasText:'Bozza non valida'}).waitFor();
  await page.waitForFunction(()=>document.activeElement?.id==='wizard-error');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original);
  const resumed=page.waitForResponse(response=>response.url().endsWith('/api/project-wizard') && response.request().postDataJSON()?.action==='resume');
  await input.setInputFiles({name:'draft.json',mimeType:'application/json',buffer:draftBytes});
  await resumed;
  await page.waitForFunction(()=>!document.querySelector('#wizard-next').disabled);
  await dialog.locator('#wizard-error').waitFor({state:'hidden'});
  await dialog.locator('#wizard-next').press('Enter');
  await dialog.locator('#wizard-wheel-format').waitFor({state:'visible'});
  await dialog.locator('#wizard-wheel-format').selectOption('650b');
  await dialog.locator('#wizard-next').press('Enter');
  await dialog.locator('#wizard-reach').waitFor({state:'visible'});
  await dialog.locator('#wizard-reach').fill('99');
  await dialog.locator('#wizard-back').press('Enter');
  await dialog.locator('#wizard-wheel-format').waitFor({state:'visible'});
  await dialog.locator('#wizard-next').press('Enter');
  await dialog.locator('#wizard-reach').waitFor({state:'visible'});
  await dialog.locator('#wizard-reach').fill('410'); await dialog.locator('#wizard-stack').fill('590');
  await dialog.locator('#wizard-next').press('Enter');
  await dialog.locator('#wizard-review').waitFor({state:'visible'});
  assert.match(await dialog.locator('#wizard-summary').innerText(),/584/);
  assert.match(await dialog.locator('#wizard-summary').innerText(),/410/);
  assert.equal(await dialog.locator('#wizard-discard').isVisible(),true);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth+1),true, 'wizard dialog must not overflow horizontally');
  await dialog.locator('#wizard-back').press('Enter');
  await dialog.locator('#wizard-reach').waitFor({state:'visible'});
  assert.equal(await dialog.locator('#wizard-reach').inputValue(),'410');
  await dialog.locator('#wizard-next').press('Enter');
  await dialog.locator('#wizard-review').waitFor({state:'visible'});
  page.once('dialog',d=>d.dismiss()); await dialog.locator('#wizard-confirm').press('Enter');
  assert.equal(await dialog.isVisible(),true);assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original);
  page.once('dialog',d=>d.accept());
  await dialog.locator('#wizard-confirm').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await waitUntilReady(page);
  const created=await page.evaluate(()=>window.__lastPreview);
  assert.equal(created.document.geometry.name,'Viaggio di prova');
  assert.equal(created.document.geometry.front_bsd,584);assert.equal(created.document.geometry.reach,410);
  const [projectFile] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name:projectFile.suggestedFilename(), mimeType:'application/json',
    buffer:await fs.readFile(await projectFile.path()),
  }));
  assert.deepEqual(reopened.document,created.document);
  await page.locator('#new').press('Enter');await direct.locator('#start-project-wizard').press('Enter');
  await dialog.locator('#wizard-preset-choice').waitFor({state:'visible'});
  await dialog.locator('#wizard-skip').press('Enter'); await dialog.locator('#wizard-wheel-format').waitFor({state:'visible'});
  await dialog.locator('#wizard-skip').press('Enter'); await dialog.locator('#wizard-reach').waitFor({state:'visible'});
  await dialog.locator('#wizard-skip').press('Enter'); await dialog.locator('#wizard-review').waitFor({state:'visible'});
  await dialog.locator('#wizard-cancel').press('Enter'); await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>document.activeElement?.id==='new');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),created.document);
  let release, started;
  const begun=new Promise(resolve=>{started=resolve;}), held=new Promise(resolve=>{release=resolve;});
  await page.route('**/api/project-wizard',async route=>{started();await held;await route.continue();},{times:1});
  await page.locator('#new').press('Enter');await direct.locator('#start-project-wizard').press('Enter');
  await begun;await dialog.locator('#wizard-cancel').press('Enter');await dialog.waitFor({state:'hidden'});
  await page.locator('#new').press('Enter');await direct.locator('#start-project-wizard').press('Enter');
  await dialog.locator('#wizard-preset-choice').waitFor({state:'visible'});
  await dialog.locator('#wizard-name').fill('Bozza recente');
  const late=page.waitForResponse(response=>response.url().endsWith('/api/project-wizard'));
  release();await late;await page.waitForTimeout(100);
  assert.equal(await dialog.locator('#wizard-name').inputValue(),'Bozza recente');
  await dialog.locator('#wizard-cancel').press('Enter');
  await dialog.waitFor({state:'hidden'});
  await page.locator('#new').press('Enter');
  await direct.locator('#new-name').fill('Creazione diretta');
  await direct.locator('#new-preset').selectOption('road');
  await direct.locator('#create-project').press('Enter');
  await direct.waitFor({state:'hidden'});
  await waitUntilReady(page);
  assert.equal(await page.locator('#field-name').inputValue(),'Creazione diretta');
}

async function exerciseRelativeJointLoop(page) {
  const loaded=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/relative-joint-loop-study.json')));
  await openPanel(page,'panel-tubes','Enter');
  const details=page.locator('#panel-topology');
  if (!await details.evaluate(el=>el.open)) await details.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const dialog=page.locator('#topology-dialog');
  const joints=dialog.locator('#topology-joints').locator('xpath=..');
  await joints.locator('summary').press('Enter');
  assert.match(await joints.innerText(),/riferimento è astratto/);
  const node=dialog.locator('#topology-joints [data-joint-id="a"]');
  assert.equal(await node.locator('[name="reference"]').inputValue(),'head_top');
  await node.locator('[name="reference"]').selectOption('head_bottom');
  const changed=await editAndReadPreview(page,()=>dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.equal(changed.document.geometry.topology.joints[0].reference,'head_bottom');
  await editAndReadPreview(page,()=>page.locator('#undo-edit').press('Enter'));
  const before=await page.locator('#drawing [data-extra-tube="ab"]').innerHTML();
  await openPanel(page,'panel-geometry','Enter');
  await showGeometry(page);
  const moved=await editAndReadPreview(page,()=>page.locator('#field-reach').fill(String(loaded.document.geometry.reach+35)));
  assert.notEqual(await page.locator('#drawing [data-extra-tube="ab"]').innerHTML(),before);
  assert.deepEqual(moved.document.geometry.topology.joints,loaded.document.geometry.topology.joints);
  await assertNoHorizontalOverflow(page);
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await fs.readFile(await saved.path());
  const reopened=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({name:'datum.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.geometry.topology,moved.document.geometry.topology);
}

async function exerciseDropoutLink(page) {
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(
    path.resolve(__dirname,'../examples/mixte-curved-host-study.json')));
  const entry = page.locator('#configure-rear-triangle:enabled');
  const dialog = page.locator('#rear-triangle-editor');
  const member = dialog.locator('#rear-stay-member');
  const link = dialog.getByRole('checkbox',{name:'Collega il fodero alla piastra nel grafo'});
  const offset = dialog.locator('#rear-stay-offset-fields fieldset').nth(1).locator('[data-rear-value="X"]');
  const apply = dialog.locator('#rear-apply:enabled');
  const disclosure = async id => {
    const detail = dialog.locator(id);
    if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  };
  async function openEditor() {
    await waitUntilReady(page);
    await openRearConstruction(page);
    await entry.waitFor();
    await entry.press('Enter');
    await apply.waitFor();
    await disclosure('#rear-stay-details');
    await member.selectOption('chain_left');
  }
  await openEditor();
  assert.equal(await link.isVisible(),false);
  await disclosure('#rear-stay-offsets');
  assert.equal(await link.isChecked(),false);
  await link.press('Space');
  await member.selectOption('seat_left');
  assert.equal(await link.isChecked(),false);
  await member.selectOption('chain_left');
  assert.equal(await link.isChecked(),true);
  const originalOffset = await offset.inputValue();
  await offset.fill('30');
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText:'Il collegamento richiede una piastra fissa'}).waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'rear-editor-error');
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),loaded.document);
  assert.equal(await link.isChecked(),true);
  await offset.fill(originalOffset);
  await assertNoHorizontalOverflow(page);
  assert.equal(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1),true);
  const saved = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'configure-rear-triangle');
  const geometry = structuredClone(saved.document.geometry);
  assert.equal(geometry.rear_triangle.stays.chain_left.end_on_dropout,true);
  delete geometry.rear_triangle.stays.chain_left.end_on_dropout;
  assert.deepEqual(geometry,loaded.document.geometry);
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await file.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'plate.json',mimeType:'application/json',buffer}));
  await openEditor();
  await disclosure('#rear-stay-offsets');
  assert.equal(await link.isChecked(),true);
  await link.press('Space');
  const cleared = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(cleared.document.geometry.rear_triangle.stays.chain_left.end_on_dropout,undefined);
}

async function exerciseHostedJoint(page) {
  const loaded=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/mixte-curved-host-study.json')));
  await openPanel(page,'panel-tubes','Enter');
  const detail=page.locator('#panel-topology');
  if (!await detail.evaluate(el=>el.open)) await detail.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const dialog=page.locator('#topology-dialog'), joints=dialog.locator('#topology-joints').locator('xpath=..');
  if (!await joints.evaluate(el=>el.open)) await joints.locator('summary').press('Enter');
  const row=dialog.locator('[data-joint-id="mixte-left"]'), reference=row.locator('[name="reference"]');
  assert.equal(await reference.inputValue(),'member:rear_chain_left');
  const curved = reference.locator('option[value="member:rear_chain_left"]');
  assert.equal(await curved.evaluate(option => option.disabled),false);
  assert.match(await curved.innerText(), /sviluppo asse nominale/);
  assert.equal(await row.locator('[name="joint_fraction"]').inputValue(),'50');
  await reference.selectOption('member:cross-left');
  await dialog.getByRole('button',{name:'Applica topologia'}).press('Enter');
  await dialog.locator('#topology-error').waitFor({state:'visible'});
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),loaded.document);
  await reference.selectOption('member:rear_chain_left');
  await row.locator('[name="joint_fraction"]').fill('52');
  const changed=await editAndReadPreview(page,()=>dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.deepEqual(changed.document.geometry.topology.joints[0].host,{tube:'rear_chain_left',fraction:.52});
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), true);
  const [file]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer=await fs.readFile(await file.path());
  const reopened=await editAndReadPreview(page,()=>page.locator('#file').setInputFiles({name:'hosted.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.geometry.topology,changed.document.geometry.topology);
}

async function exerciseRearChainHost(page) {
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.resolve(__dirname,'../tests/fixtures/core_contract/v1/road.json')));
  await openPanel(page,'panel-tubes','Enter');
  const detail = page.locator('#panel-topology');
  if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const dialog = page.locator('#topology-dialog');
  await dialog.locator('#add-extra-tube').press('Enter');
  assert.equal(await dialog.locator('option[value="rear_chain_left"]').first().evaluate(option => option.disabled), true);
  await page.keyboard.press('Escape'); await dialog.waitFor({state:'hidden'});
  const fixture = path.resolve(__dirname,'../examples/rear-chain-braced-study.json');
  const preview = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  await openPanel(page,'panel-tubes','Enter');
  if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const endpoint = dialog.locator('[name="end_tube"]');
  assert.equal(await endpoint.inputValue(),'rear_chain_left');
  assert.equal(await endpoint.locator('option[value="rear_chain_left"]').evaluate(option => option.disabled),false);
  assert.match(await endpoint.locator('option[value="rear_chain_left"]').innerText(), /sviluppo asse nominale/);
  await endpoint.selectOption('rear_axle');
  const old = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.equal(old.document.geometry.topology.extra_tubes[0].end.tube,'rear_axle');
  await page.locator('#open-topology').press('Enter');
  await endpoint.selectOption('rear_chain_left');
  const next = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.equal(next.document.geometry.topology.extra_tubes[0].end.tube,'rear_chain_left');
  assert.deepEqual(next.effective_geometry.rear_triangle, preview.effective_geometry.rear_triangle);
  await page.reload();
  await waitUntilReady(page);
  const mixte = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(path.resolve(__dirname,'../examples/mixte-rear-stay-study.json')));
  await openPanel(page,'panel-tubes','Enter');
  if (!await detail.evaluate(el => el.open)) await detail.locator(':scope > summary').press('Enter');
  await page.locator('#open-topology').press('Enter');
  const ends = dialog.locator('[name="end_tube"]');
  assert.equal(await ends.nth(0).inputValue(), 'rear_chain_left');
  assert.equal(await ends.nth(1).inputValue(), 'rear_chain_drive');
  for (const host of ['rear_chain_left','rear_chain_drive','rear_seat_left','rear_seat_drive']) {
    const option = ends.first().locator(`option[value="${host}"]`);
    assert.equal(await option.evaluate(el => el.disabled), false);
    assert.match(await option.innerText(), /sviluppo asse nominale/);
  }
  await ends.nth(1).selectOption('rear_seat_drive');
  const changed = await editAndReadPreview(page, () => dialog.getByRole('button',{name:'Applica topologia'}).press('Enter'));
  assert.equal(changed.document.geometry.topology.extra_tubes[1].end.tube,'rear_seat_drive');
  assert.notDeepEqual(changed.document.geometry.topology, mixte.document.geometry.topology);
  const restored = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.deepEqual(restored.document.geometry.topology, mixte.document.geometry.topology);
  await assertNoHorizontalOverflow(page);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await saved.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'mixte.json',mimeType:'application/json',buffer}));
  assert.deepEqual(reopened.document.geometry.topology, mixte.document.geometry.topology);
}

async function exerciseAvailableTubeHosts(page) {
  const fixture = path.resolve(__dirname,'../examples/no-downtube-study.json');
  const source = JSON.parse(await fs.readFile(fixture,'utf8'));
  source.topology.omit_top_tube = true;
  const loaded = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'open-tubes.json', mimeType:'application/json', buffer:Buffer.from(JSON.stringify(source)),
  }));
  assert.equal(loaded.effective_geometry.topology.omit_down_tube,true);
  assert.equal(loaded.effective_geometry.topology.omit_top_tube,true);
  await openPanel(page,'panel-accessories','Enter');

  await page.locator('#accessory-new').press('Enter');
  const accessory = page.locator('#accessory-dialog');
  const accessoryTube = accessory.locator('[name="tube"]');
  assert.equal(await accessoryTube.inputValue(),'seat_tube');
  assert.equal(await accessoryTube.locator('option[value="down_tube"]').evaluate(option => option.disabled),true);
  assert.equal(await accessoryTube.locator('option[value="top_tube"]').evaluate(option => option.disabled),true);
  assert.equal(await accessory.locator('[name="clock_deg"]').inputValue(),'-90');
  const withAccessory = await editAndReadPreview(page, () => accessory.locator('#accessory-save').press('Enter'));
  assert.equal(withAccessory.document.accessories[0].tube,'seat_tube');

  await page.locator('#cable-panel > summary').press('Enter');
  await page.locator('#cable-guide-new').press('Enter');
  const guide = page.locator('#cable-guide-dialog');
  const guideTube = guide.locator('[name="tube"]');
  assert.equal(await guideTube.inputValue(),'seat_tube');
  assert.equal(await guideTube.locator('option[value="down_tube"], option[value="top_tube"]').count(),0);
  const withGuide = await editAndReadPreview(page, () => guide.getByRole('button',{name:'Salva guida'}).press('Enter'));
  assert.equal(withGuide.document.cables.guides[0].tube,'seat_tube');

  await page.locator('#pump-open').press('Enter');
  const pump = page.locator('#pump-dialog');
  const pumpTube = pump.locator('[name="tube"]');
  assert.equal(await pumpTube.inputValue(),'seat_tube');
  assert.equal(await pumpTube.locator('option[value="down_tube"]').evaluate(option => option.disabled),true);
  assert.equal(await pumpTube.locator('option[value="top_tube"]').evaluate(option => option.disabled),true);
  const withPump = await editAndReadPreview(page, () => pump.locator('#pump-save').press('Enter'));
  assert.equal(withPump.document.pump.tube,'seat_tube');
  await assertNoHorizontalOverflow(page);
}

async function exerciseChainedTopology(page) {
  await page.evaluate(() => localStorage.setItem('bikecraft:preferences:v1',
    JSON.stringify({preferences_version:1, ui_language:'de'})));
  await page.reload();
  await waitUntilReady(page);
  const file = path.resolve(__dirname, '../examples/chained-reinforcement-study.json');
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles(file));
  const drawing = page.locator('#drawing');
  const member = drawing.locator('[data-extra-tube="rinforzo"]');
  assert.equal(await member.count(), 1);
  await openPanel(page, 'panel-topology', 'Enter');
  const detail = page.locator('#panel-topology');
  const entry = detail.getByRole('button', {name:'Topologie konfigurieren'});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Rahmentopologie'});
  const parent = dialog.getByRole('group', {name:'Rohr traverso-basso', exact:true});
  const child = dialog.getByRole('group', {name:'Rohr rinforzo', exact:true});
  const start = child.getByRole('combobox', {name:'Startanker'});
  assert.equal(await start.inputValue(), 'traverso-basso');
  const apply = dialog.getByRole('button', {name:'Topologie anwenden'});
  const baseline = await page.evaluate(() => window.__lastPreview.document);
  await parent.getByRole('combobox', {name:'Startanker'}).selectOption('rinforzo');
  await apply.press('Enter');
  const error = dialog.getByRole('alert');
  await error.filter({hasText:'Die Anschlüsse bilden einen Zyklus'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), baseline);
  await parent.getByRole('combobox', {name:'Startanker'}).selectOption('seat_tube');
  const fraction = child.locator('[name="start_fraction"]');
  await fraction.fill('45');
  await assertNoHorizontalOverflow(page);
  const edited = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.deepEqual(edited.effective_geometry.topology.extra_tubes[0].start,
    {tube:'traverso-basso', fraction:0.45});
  await entry.press('Enter');
  await parent.getByRole('button', {name:'traverso-basso entfernen'}).press('Enter');
  assert.equal(await start.inputValue(), 'traverso-basso');
  await apply.press('Enter');
  await error.filter({hasText:'Ersatz für das entfernte Trägerrohr'}).waitFor();
  assert.equal(await start.evaluate(el => el === document.activeElement), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), edited.document);
  await start.press('Escape');
  await dialog.waitFor({state:'hidden'});
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await download.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'chained.json', mimeType:'application/json', buffer,
  }));
  assert.equal(await member.count(), 1);
  await openPanel(page, 'panel-topology', 'Enter');
  await entry.press('Enter');
  assert.equal(await start.inputValue(), 'traverso-basso');
  assert.equal(await fraction.inputValue(), '45');
  await fraction.press('Escape');
  await assertNoHorizontalOverflow(page);
}

async function exerciseSeatSleeve(page, capture = false) {
  await editAndReadPreview(page, async () => {
    await page.locator('#new').press('Enter');
    await page.locator('#new-preset').selectOption('gravel');
    await page.locator('#create-project').press('Enter');
  });
  await openPanel(page, 'panel-tubes', 'Enter');
  await expand(page, '#frame-tubes-advanced');
  const bent = await editAndReadPreview(page, () => page.locator('#field-seat_bend_offset').fill('15'));
  assert.equal(bent.document.geometry.seat_bend_offset, 15);
  const role = page.locator('#tube-member');
  const entry = page.locator('#seat-sleeve-entry');
  assert.equal(await entry.isHidden(), true);
  await role.selectOption('seat_tube');
  await entry.locator('summary').press('Enter');
  const edit = page.locator('#seat-sleeve-edit');
  await edit.press('Enter');
  const dialog = page.locator('#seat-sleeve-dialog');
  assert.match(await dialog.locator('h2').innerText(), /superiore/);
  const length = dialog.getByRole('spinbutton', {name:'Lunghezza del manicotto (mm)', exact:true});
  const apply = dialog.getByRole('button', {name: 'Applica manicotto'});
  await dialog.getByText('Posizione e gioco', {exact: true}).press('Enter');
  const setback = dialog.getByRole('spinbutton', {name:'Distanza dalla sommità (mm)', exact:true});
  await length.fill('300');
  await setback.fill('300');
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText: /restare sopra la piega/}).waitFor();
  assert.equal(await length.inputValue(), '300');
  await length.fill('65');
  await setback.fill('8');
  const saved = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(saved.seat_sleeve.length_mm, 65);
  assert.equal(saved.document.geometry.seat_sleeve.setback_mm, 8);
  await dialog.waitFor({state: 'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'seat-sleeve-edit');
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(), 1);
  assert.match(await entry.innerText(), /Margine gomma in laterale/);
  const lower = page.getByRole('button', {name: 'Aggiungi manicotto inferiore'});
  await lower.press('Enter');
  assert.match(await dialog.locator('h2').innerText(), /inferiore/);
  assert.equal(await dialog.getByText('Posizione e gioco', {exact: true}).evaluate(el => el.parentElement.open), false);
  await dialog.getByText('Posizione e gioco', {exact: true}).press('Enter');
  const lowerSetback = dialog.getByRole('spinbutton', {name:'Distanza dal centro del movimento centrale (mm)', exact:true});
  await lowerSetback.fill('15');
  await length.fill('300');
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({hasText: /restare sotto la piega/}).waitFor();
  await assertNoHorizontalOverflow(page);
  await length.fill('50');
  if (capture) await page.screenshot({path: path.join(artifacts, 'bikecraft-ux-seat-sleeve-lower.png')});
  const paired = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.waitFor({state: 'hidden'});
  await page.waitForFunction(() => document.activeElement?.id === 'seat-sleeve-edit-lower');
  assert.equal(paired.document.geometry.seat_sleeve_lower.setback_mm, 15);
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(), 2);
  assert.equal(await page.locator('#drawing [data-seat-sleeve="seat_sleeve_lower"]').count(), 1);
  await assertNoHorizontalOverflow(page);
  if (capture) await page.screenshot({path: path.join(artifacts, 'bikecraft-ux-seat-sleeve.png')});
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => page.locator('#file').setInputFiles({
    name: download.suggestedFilename(), mimeType: 'application/json', buffer: await fs.readFile(await download.path()),
  }));
  assert.deepEqual(reopened.seat_sleeve, saved.seat_sleeve);
  assert.deepEqual(reopened.seat_sleeve_lower, paired.seat_sleeve_lower);
  await openPanel(page, 'panel-tubes', 'Enter');
  await role.selectOption('seat_tube');
  await entry.locator('summary').press('Enter');
  await edit.press('Enter');
  const cleared = await editAndReadPreview(page, () => dialog.getByRole('button', {name: 'Rimuovi manicotto'}).press('Enter'));
  assert.equal(cleared.document.geometry.seat_sleeve, undefined);
  assert.deepEqual(cleared.document.geometry.seat_sleeve_lower, paired.document.geometry.seat_sleeve_lower);
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(), 1);
  await page.getByRole('button', {name: 'Modifica manicotto inferiore'}).press('Enter');
  const clearedLower = await editAndReadPreview(page, () => dialog.getByRole('button', {name: 'Rimuovi manicotto'}).press('Enter'));
  assert.equal(clearedLower.document.geometry.seat_sleeve_lower, undefined);
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await page.locator('#drawing [data-seat-sleeve]').count(), 0);
}

function readAcceptedDrawing(page) {
  return page.locator('#drawing svg').evaluate(svg => {
    const copy = svg.cloneNode(true);
    // Dimension labels move around floating panels without changing the solved drawing.
    copy.querySelectorAll('[data-standard-dimension-layer]').forEach(layer => layer.remove());
    // The headset hit target keeps a constant screen size as the view rescales.
    copy.querySelector('[data-headset-target]')?.removeAttribute('transform');
    return {
      markup: copy.outerHTML.replace(/ aria-disabled="[^"]*"/g, ''),
      preview: window.__lastPreview,
      sequence: window.__previewSequence,
    };
  });
}

async function exerciseTubeProfiles(page) {
  await editAndReadPreview(page, async () => {
    await page.locator('#new').press('Enter');
    await page.locator('#create-project').press('Enter');
  });
  await openPanel(page, 'panel-tubes', 'Enter');
  const member = page.locator('#tube-member');
  const edit = page.locator('#edit-tube');
  const dialog = page.getByRole('dialog', { name: /^Profilo/ });
  const apply = dialog.getByRole('button', { name: 'Applica profilo' });
  const initial = dialog.locator('#tube-first-section');
  const legacyTop = page.locator('#field-top_tube');
  const legacySeat = page.locator('#field-seat_bend_offset');
  const legacySeatLock = page.locator('[data-lock-field="seat_bend_offset"]');
  assert.equal(await legacyTop.isVisible(), true);
  await expand(page, '#frame-tubes-advanced');
  assert.equal(await legacySeat.isVisible(), true);
  const standardSeatOffset = await legacySeat.inputValue();
  const beforeSelection = await page.evaluate(() => window.__previewSequence);
  await member.selectOption('down_tube');
  await member.selectOption('top_tube');
  assert.equal(await member.inputValue(), 'top_tube');
  assert.equal(await page.evaluate(() => window.__previewSequence), beforeSelection);
  await member.press('Tab');
  assert.equal(await edit.evaluate((button) => document.activeElement === button), true);
  await page.keyboard.press('Enter');
  await dialog.getByLabel('Forma della sezione').selectOption('oval');
  await initial.getByRole('spinbutton', {name:'Larghezza (mm)', exact:true}).fill('40');
  await initial.getByRole('spinbutton', {name:'Altezza (mm)', exact:true}).fill('30');
  await initial.getByRole('spinbutton', {name:'Parete (mm)', exact:true}).fill('1.2');
  await dialog.screenshot({ path: path.join(artifacts, 'bikecraft-ux-tubing-editor-mobile.png') });
  await dialog.locator('#tube-stock-details summary').press('Enter');
  // New profiles start at the tube's nodes (#181); this one is measured on the stock.
  assert.equal(await dialog.getByLabel('Riferimento delle stazioni').inputValue(), 'nodes');
  await dialog.getByLabel('Riferimento delle stazioni').selectOption('stock');
  await dialog.getByRole('spinbutton', {name:'Taglio dal lato di partenza (mm)', exact:true}).fill('20');
  await dialog.getByRole('spinbutton', {name:'Rotazione della sezione (°)', exact:true}).fill('30');
  await dialog.getByLabel('Inverti il grezzo').check();
  await dialog.getByLabel('Sezione e parete costanti').uncheck();
  await dialog.getByRole('button', { name: 'Aggiungi stazione' }).press('Enter');
  await dialog.getByRole('spinbutton', {name:'Posizione sul grezzo (mm)', exact:true}).fill('600');
  const end = dialog.getByRole('group', { name: 'Stazione finale' });
  await end.getByRole('spinbutton', {name:'Larghezza (mm)', exact:true}).fill('48');
  await end.getByRole('spinbutton', {name:'Altezza (mm)', exact:true}).fill('35');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({ path: path.join(artifacts, 'bikecraft-ux-tubing-stations-mobile.png') });
  await dialog.locator('#tube-bend-details summary').press('Enter');
  assert.match(await dialog.locator('#tube-bend-reference').textContent(), /giunto sul piantone al giunto alto/);
  await dialog.getByRole('button', { name: 'Aggiungi piega' }).press('Enter');
  const tapered = await editAndReadPreview(page, () => apply.press('Enter'));
  const top = tapered.tubing.top_tube;
  assert.equal(top.stations[0].stock_s_mm, 980);
  assert.equal(top.stations.length, 3);
  assert.equal(top.path.segments.filter(({ kind }) => kind === 'arc').length, 1);
  assert.equal(tapered.document.geometry.tube_overrides.top_tube.roll_deg, 30);
  assert.equal(await legacyTop.isVisible(), false);
  assert.equal(await page.locator('#field-down_tube').isVisible(), true);
  assert.equal(await page.locator('#drawing [data-tube="top_tube"] path').count(), 1);
  await page.locator('#tube-section-inspector summary').press('Space');
  await page.locator('#tube-section-station').selectOption('2');
  // One even-odd shape is the wall around its bore; the dimensions, axes and inner outline follow it (#181).
  assert.equal(await page.locator('#tube-section-diagram path[fill-rule="evenodd"]').count(), 1);
  assert.equal(await page.locator('#tube-section-diagram path').first().getAttribute('fill-rule'), 'evenodd');
  assert.match(await page.locator('#tube-section-stock').textContent(), /Scarto iniziale 20 mm/);
  assert.equal(top.continuous_envelope.status,'separated');
  assert.match(await page.locator('#tube-envelope-status').textContent(), /Modello analitico senza auto-intersezioni/);
  assert.ok(top.minimum_section_wall_bound_mm > 0);
  assert.match(await page.locator('#tube-wall-bound').textContent(), /Limite inferiore della parete in sezione/);
  assert.equal(top.minimum_section_wall_exact_mm,null);
  const stationWall = page.locator('#tube-section-wall');
  for (const index of [0,2]) {
    await page.locator('#tube-section-station').selectOption(String(index));
    const measured = top.stations[index].section.minimum_wall_exact_mm;
    const formatted = new Intl.NumberFormat('it',{maximumFractionDigits:3}).format(measured);
    assert.equal(await stationWall.textContent(),
      'Parete minima nella sezione selezionata · ≈ ' + formatted + ' mm');
  }
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),tapered.document);
  await assertNoHorizontalOverflow(page);
  await page.locator('#tube-profiles').screenshot({ path: path.join(artifacts, 'bikecraft-ux-tubing-section-mobile.png') });

  await edit.press('Enter');
  await dialog.getByLabel('Forma della sezione').selectOption('aero');
  assert.equal(await initial.getByRole('spinbutton', {name:'Diametro posteriore (mm)', exact:true}).inputValue(), '40');
  assert.equal(await initial.getByRole('spinbutton', {name:'Corda (mm)', exact:true}).inputValue(), '30');
  assert.equal(await dialog.locator('#tube-aero-note').isVisible(), true);
  const ovalDrawing = await readAcceptedDrawing(page);
  await apply.press('Enter');
  await dialog.getByRole('alert').filter({ hasText: 'la corda deve superare' }).waitFor();
  assert.equal(await initial.getByRole('spinbutton', {name:'Corda (mm)', exact:true}).inputValue(), '30');
  assert.deepEqual(await readAcceptedDrawing(page), ovalDrawing);
  await page.keyboard.press('Escape');

  await clickDrawingStroke(page, page.locator('#drawing [data-tube="seat_tube"] polyline:not([data-tube-centerline])'), 'polyline');
  await page.locator('#drawing-tube-card').getByRole('button',{name:'Apri la scheda…'}).click();
  assert.equal(await member.inputValue(), 'seat_tube');
  await assertOpenPanel(page, 'panel-tubes');
  await edit.press('Enter');
  await dialog.locator('#tube-bend-details summary').press('Enter');
  const addBend = dialog.getByRole('button', { name: 'Aggiungi piega' });
  await addBend.press('Enter');
  await addBend.press('Enter');
  const first = dialog.getByRole('group', { name: 'Piega 1' });
  const second = dialog.getByRole('group', { name: 'Piega 2' });
  await first.getByRole('spinbutton', {name:'Raggio (mm)', exact:true}).fill('1');
  await first.getByRole('spinbutton', {name:'Scostamento (mm)', exact:true}).fill('15');
  await second.getByRole('spinbutton', {name:'Scostamento (mm)', exact:true}).fill('-18');
  const validBefore = await readAcceptedDrawing(page);
  await apply.press('Enter');
  await dialog.locator('#tube-editor-error').waitFor();
  assert.deepEqual(await readAcceptedDrawing(page), validBefore);
  assert.equal(await second.getByRole('spinbutton', {name:'Scostamento (mm)', exact:true}).inputValue(), '-18');
  await first.getByRole('spinbutton', {name:'Raggio (mm)', exact:true}).fill('45');
  const curved = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(curved.tubing.seat_tube.path.segments.filter(({ kind }) => kind === 'arc').length, 2);
  assert.equal(curved.metrics.seat_id, null);
  assert.equal(await legacySeat.isVisible(), false);
  assert.equal(await legacySeatLock.isVisible(), false);
  assert.equal(await page.getByRole('heading', { name: 'Piantone', exact: true }).isVisible(), false);
  assert.equal(await page.locator('#drawing [data-tube="seat_tube"] path').count(), 1);
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.tubing.seat_tube, undefined);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));

  const [download] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const saved = await fs.readFile(await download.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: download.suggestedFilename(), mimeType: 'application/json', buffer: saved,
  }));
  assert.equal(await page.locator('#drawing [data-tube="seat_tube"] path').count(), 1);
  await openPanel(page, 'panel-tubes', 'Enter');
  await member.selectOption('seat_tube');
  await edit.press('Enter');
  await page.keyboard.press('Escape');
  assert.equal(await dialog.isVisible(), false);
  assert.equal(await edit.evaluate((button) => document.activeElement === button), true);
  await edit.press('Enter');
  const reset = await editAndReadPreview(page, () => dialog.getByRole('button', { name: 'Usa profilo standard' }).press('Enter'));
  assert.equal(reset.tubing.seat_tube, undefined);
  assert.equal(await legacySeat.isVisible(), true);
  assert.equal(await legacySeat.isEditable(), true);
  assert.equal(await legacySeat.inputValue(), standardSeatOffset);
  assert.equal(await legacySeatLock.isVisible(), true);

  await member.selectOption('down_tube');
  await edit.press('Enter');
  await dialog.getByLabel('Forma della sezione').selectOption('aero');
  await initial.getByRole('spinbutton', {name:'Diametro posteriore (mm)', exact:true}).fill('36');
  await initial.getByRole('spinbutton', {name:'Corda (mm)', exact:true}).fill('52');
  const aero = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(aero.tubing.down_tube.stations[0].section.kind, 'aero');
  assert.match(await page.locator('#tube-section-size').textContent(), /Diametro posteriore 36 mm · Corda 52 mm/);
  assert.equal(await page.locator('#tube-section-wall').isHidden(),true);
  assert.doesNotMatch(await page.locator('#tube-wall-bound').textContent(), /Parete minima/);
  await page.locator('#tube-section-inspector summary').press('Space');
  await assertNoHorizontalOverflow(page);
  await page.locator('#tube-profiles').screenshot({ path: path.join(artifacts, 'bikecraft-ux-tubing-aero-mobile.png') });
}

async function exerciseComponentLibraryEnglish(page) {
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page, 'panel-project', 'Enter');
  const entry = page.getByRole('button',{name:'Parts library',exact:true});
  const dialog = page.getByRole('dialog',{name:'Parts library'});
  const open = async () => {
    await entry.press('Enter');
    await dialog.locator('#library-fields:enabled').waitFor();
  };
  await open();
  await dialog.getByLabel('Family',{exact:true}).selectOption({label:'Wheel'});
  await dialog.getByLabel('Destination',{exact:true}).selectOption({label:'Front wheel'});
  const verify = dialog.getByRole('button',{name:'Review changes'});
  const apply = dialog.getByRole('button',{name:'Apply to project'});
  const before = await page.evaluate(() => window.__lastPreview.document);
  await verify.press('Enter');
  await apply.waitFor();
  await dialog.getByRole('heading',{name:'Preview changes'}).waitFor();
  assert.match(await dialog.locator('#library-review-target').textContent(), /Front wheel.*Revision 1/);
  assert.match(await dialog.locator('#library-warnings').textContent(), /The frame becomes an assembly/);
  await dialog.getByText('Part dimensions and data',{exact:true}).press('Enter');
  assert.match(await dialog.locator('#library-parameters').textContent(), /Tyre width.*Assumed/);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),before);
  await assertNoHorizontalOverflow(page);
  const mounted = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.ok(mounted.document.component_presets.wheel_front);
  await dialog.waitFor({state:'hidden'});
  assert.equal(await entry.evaluate(el=>el===document.activeElement),true);

  await open();
  await dialog.locator('#library-binding').filter({hasText:'Matches the applied revision'}).waitFor();
  await dialog.getByText('Save current part',{exact:true}).press('Enter');
  await dialog.getByLabel('Part name').fill('Ruota personale 42');
  const save = dialog.getByRole('button',{name:'Save to library'});
  const status = dialog.locator('#library-status');
  await save.press('Enter');
  await status.filter({hasText:'Part saved to the personal library.'}).waitFor();
  await dialog.getByText('Import or export library',{exact:true}).press('Enter');
  await dialog.locator('#library-file').setInputFiles({
    name:'libreria invalida.json',mimeType:'application/json',buffer:Buffer.from('bad'),
  });
  await dialog.getByRole('alert').filter({hasText:'Choose a valid library JSON file.'}).waitFor();
  const [file] = await Promise.all([page.waitForEvent('download'),
    dialog.getByRole('button',{name:'Export library JSON'}).press('Enter')]);
  const library = JSON.parse(await fs.readFile(await file.path(),'utf8'));
  assert.equal(library.presets.length,1);
  assert.equal(library.presets[0].name,'Ruota personale 42');
  assert.equal(library.presets[0].id,'ruota-personale-42');
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),mounted.document);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
}

async function exerciseDiscBrakeLibrary(page) {
  const road = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json');
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const brakeChanges = {rear:{rotor_diameter_mm:180, mount_family:'post_mount', caliper_angle_deg:32, rotor_inset_mm:15, adapter:true}};
  const project = execFileSync(python, ['-m','bikecraft.cli','brakes',road,'--changes',JSON.stringify(brakeChanges)]);
  const original = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name:'brake-study.json',mimeType:'application/json',buffer:project}));
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await openPanel(page, 'panel-project', 'Enter');
  const entry = page.getByRole('button', {name:'Parts library', exact:true});
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Parts library'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.getByLabel('Family', {exact:true}).selectOption('disc_brake');
  await dialog.getByLabel('Destination', {exact:true}).selectOption('brake_rear');
  await dialog.getByRole('button', {name:'Review changes'}).press('Enter');
  await dialog.getByRole('heading', {name:'Preview changes'}).waitFor();
  assert.match(await dialog.locator('#library-review-target').textContent(), /Rear brake/);
  assert.match(await dialog.locator('#library-warnings').textContent(), /compatibility are not verified/);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
  await assertNoHorizontalOverflow(page);
  const mounted = await editAndReadPreview(page, () => dialog.getByRole('button', {name:'Apply to project'}).press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(mounted.document.brakes.rear.rotor_diameter_mm,160);
  assert.equal(mounted.document.brakes.rear.mount_family,'post_mount');
  assert.equal(mounted.document.brakes.rear.caliper_angle_deg,32);
  assert.equal(mounted.document.brakes.rear.rotor_inset_mm,15);
  assert.equal(mounted.document.brakes.rear.adapter,true);
  assert.equal(mounted.document.component_presets.brake_rear.family,'disc_brake');
  assert.equal(mounted.brakes.sides.rear.fit,'not_evaluated');
  assert.ok(mounted.brakes.primitives.some(p => p.id === 'rear_rotor'));
  await entry.press('Enter');
  await dialog.locator('#library-binding').filter({hasText:'Matches the applied revision'}).waitFor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
}

async function exerciseFrontDerailleurLibrary(page, hidden=false) {
  const python=process.env.BIKECRAFT_PYTHON || 'python3';
  const fixture=JSON.parse(execFileSync(python,['-c',
    "import json,sys; from bikecraft import native_runtime; from bikecraft.specifications import from_geometry; from bikecraft.models import FrameSpec; d=from_geometry(FrameSpec()).model_dump(mode='json'); print(json.dumps(native_runtime.run('assembly.drivetrain',{'document':d,'changes':{'selected_chainring':1,'front_derailleur':{'mount_family':'direct','mount_height_mm':110,'direct_spacing_mm':26,'swing':'lateral','pitch_gap_mm':6,'cage_angle_deg':12,'cage_yaw_deg':5,'show_cage':sys.argv[1]=='true','cage_length_mm':75,'cage_width_mm':15}}})['document']))", String(!hidden)],{encoding:'utf8'}));
  const input=page.locator('#file');
  const original=await editAndReadPreview(page,()=>input.setInputFiles({name:'deragliatore.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))}));
  await openPanel(page,'panel-project','Enter');await page.locator('#open-component-library').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Libreria parti'});await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('front_derailleur');
  assert.equal(await dialog.locator('#library-slot-label').isVisible(),false);
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-front-derailleur',1]));
  await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
  const apply=dialog.getByRole('button',{name:'Applica al progetto'});await apply.waitFor();
  await dialog.getByText('Inviluppo generico della gabbia. Verifica montaggio, funzionamento e compatibilità sul componente.',{exact:true}).waitFor();
  if(hidden) await dialog.getByText('La gabbia del deragliatore anteriore rimane nascosta nel progetto.',{exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(),/Larghezza gabbia/);await assertNoHorizontalOverflow(page);
  const mounted=await editAndReadPreview(page,()=>apply.press('Enter'));await dialog.waitFor({state:'hidden'});
  for(const key of ['mount_family','mount_height_mm','direct_spacing_mm','swing','pitch_gap_mm','cage_angle_deg','cage_yaw_deg','show_cage'])
    assert.deepEqual(mounted.document.drivetrain.front_derailleur[key],original.document.drivetrain.front_derailleur[key]);
  assert.equal(mounted.document.drivetrain.selected_chainring,1);
  assert.equal(mounted.document.drivetrain.front_derailleur.cage_width_mm,12);
  assert.equal(mounted.document.component_presets.front_derailleur.id,'generic-front-derailleur');
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened=await editAndReadPreview(page,async()=>input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseRearDerailleurLibrary(page) {
  const python=process.env.BIKECRAFT_PYTHON || 'python3';
  const fixture=JSON.parse(execFileSync(python,['-c',
    "import json; from bikecraft import native_runtime; from bikecraft.specifications import from_geometry; from bikecraft.models import FrameSpec; d=from_geometry(FrameSpec()).model_dump(mode='json'); print(json.dumps(native_runtime.run('assembly.drivetrain',{'document':d,'changes':{'chain_pitch_mm':15,'selected_cog':2,'rear_derailleur':{'pitch_gap_mm':12,'guide_angle_deg':-15,'cage_angle_deg':48,'cage_length_mm':90}}})['document']))"],{encoding:'utf8'}));
  const input=page.locator('#file');
  const original=await editAndReadPreview(page,()=>input.setInputFiles({name:'cambio.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(fixture))}));
  await openPanel(page,'panel-project','Enter');await page.locator('#open-component-library').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Libreria parti'});await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('rear_derailleur');
  assert.equal(await dialog.locator('#library-slot-label').isVisible(),false);
  const choice=dialog.locator('#library-preset');
  const registry=JSON.parse(await fs.readFile(path.resolve(__dirname,'../src/bikecraft/data/component_library.json')));
  const bad=structuredClone(registry.presets.find(({id})=>id==='generic-rear-derailleur'));
  Object.assign(bad,{id:'cambio-corto',name:'Cambio corto'});bad.parameters.cage_length_mm=25;
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({name:'cambi.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[bad]}))});
  await choice.selectOption(JSON.stringify([bad.id,1]));
  const verify=dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply=dialog.getByRole('button',{name:'Applica al progetto'});
  await verify.press('Enter');
  await dialog.locator('#library-error').filter({hasText:'Le circonferenze primitive delle pulegge'}).waitFor();
  assert.equal(await apply.isVisible(),false);assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await choice.selectOption(JSON.stringify(['generic-rear-derailleur',1]));await verify.press('Enter');await apply.waitFor();
  await dialog.getByText('Inviluppo generico del deragliatore. Verifica montaggio, funzionamento e compatibilità sul componente.',{exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(),/Lunghezza gabbia/);await assertNoHorizontalOverflow(page);
  const mounted=await editAndReadPreview(page,()=>apply.press('Enter'));await dialog.waitFor({state:'hidden'});
  for(const key of ['pitch_gap_mm','guide_angle_deg','cage_angle_deg'])
    assert.equal(mounted.document.drivetrain.rear_derailleur[key],original.document.drivetrain.rear_derailleur[key]);
  assert.equal(mounted.document.drivetrain.chain_pitch_mm,15);assert.equal(mounted.document.drivetrain.selected_cog,2);
  assert.equal(mounted.document.drivetrain.rear_derailleur.cage_length_mm,75);
  assert.equal(mounted.document.component_presets.rear_derailleur.id,'generic-rear-derailleur');
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened=await editAndReadPreview(page,async()=>input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exercisePannierLibrary(page, missingRack=false) {
  const fixtures=path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const frame=JSON.parse(await fs.readFile(path.join(fixtures,'road.json')));
  const {wheels}=JSON.parse(await fs.readFile(path.join(fixtures,'assembly_flat.json')));
  const cargo={pannier_left:{length_mm:280,width_mm:120,height_mm:320,offset_mm:25,drop_mm:35,rail_gap_mm:18},
    pannier_right:{offset_mm:-30},rack_load:{height_mm:100}};
  const input=page.locator('#file');
  const document=missingRack ? {assembly_version:1,frame,wheels} : {assembly_version:1,frame,wheels,rack:{},cargo};
  const original=await editAndReadPreview(page,()=>input.setInputFiles({name:'borse.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify(document))}));
  await openPanel(page,'panel-project','Enter');await page.locator('#open-component-library').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Libreria parti'});await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('pannier');await dialog.locator('#library-slot').selectOption('pannier_left');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-pannier',1]));
  const verify=dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply=dialog.getByRole('button',{name:'Applica al progetto'});
  await verify.press('Enter');
  if(missingRack) {
    await dialog.locator('#library-error').filter({hasText:'Configura un portapacchi posteriore'}).waitFor();
    assert.equal(await apply.isVisible(),false);
    assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
    await assertNoHorizontalOverflow(page);
    return;
  }
  await apply.waitFor();
  await dialog.getByText('Inviluppo generico della borsa. Verifica montaggio, portata e compatibilità sul componente.',{exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(),/Larghezza/);
  await assertNoHorizontalOverflow(page);
  const mounted=await editAndReadPreview(page,()=>apply.press('Enter'));await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.cargo.pannier_right,original.document.cargo.pannier_right);
  assert.deepEqual(mounted.document.cargo.rack_load,original.document.cargo.rack_load);
  for(const key of ['offset_mm','drop_mm','rail_gap_mm'])
    assert.equal(mounted.document.cargo.pannier_left[key],original.document.cargo.pannier_left[key]);
  assert.equal(mounted.document.cargo.pannier_left.width_mm,110);
  assert.equal(mounted.document.component_presets.pannier_left.id,'generic-pannier');
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened=await editAndReadPreview(page,async()=>input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseRimPadLibrary(page) {
  const fixtures=path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const frame=JSON.parse(await fs.readFile(path.join(fixtures,'road.json')));
  const {wheels}=JSON.parse(await fs.readFile(path.join(fixtures,'assembly_flat.json')));
  const brakes={front:{rotor_diameter_mm:160},rear:{kind:'rim',mount_family:'cantilever',
    angle_deg:75,mount_radius_mm:300,boss_spacing_mm:84,pad_drop_mm:6,pad_gap_mm:2,
    pad_height_mm:8,pad_length_mm:50}};
  const input=page.locator('#file');
  const original=await editAndReadPreview(page,()=>input.setInputFiles({name:'freni.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({assembly_version:1,frame,wheels,brakes}))}));
  await openPanel(page,'panel-project','Enter');await page.locator('#open-component-library').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('rim_brake_pad');
  await dialog.locator('#library-slot').selectOption('rim_pad_front');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-rim-brake-pads',1]));
  const verify=dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply=dialog.getByRole('button',{name:'Applica al progetto'});
  await verify.press('Enter');
  await dialog.locator('#library-error').filter({hasText:'Rimuovi il freno a disco esistente'}).waitFor();
  assert.equal(await apply.isVisible(),false);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await dialog.locator('#library-slot').selectOption('rim_pad_rear');
  await verify.press('Enter');await apply.waitFor();
  await dialog.getByText('Inviluppi generici dei pattini. Verifica montaggio e compatibilità sul componente.',{exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(),/Altezza pattino/);
  await assertNoHorizontalOverflow(page);
  const mounted=await editAndReadPreview(page,()=>apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.brakes.front,original.document.brakes.front);
  for(const key of ['kind','mount_family','angle_deg','mount_radius_mm','boss_spacing_mm','pad_drop_mm','pad_gap_mm'])
    assert.deepEqual(mounted.document.brakes.rear[key],original.document.brakes.rear[key]);
  assert.equal(mounted.document.brakes.rear.pad_height_mm,7);
  assert.equal(mounted.document.component_presets.rim_pad_rear.id,'generic-rim-brake-pads');
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened=await editAndReadPreview(page,async()=>input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseRackLibrary(page) {
  const fixtures = path.resolve(__dirname, '../tests/fixtures/core_contract/v1');
  const frame = JSON.parse(await fs.readFile(path.join(fixtures, 'road.json')));
  const {wheels} = JSON.parse(await fs.readFile(path.join(fixtures, 'assembly_flat.json')));
  const rack = {deck_length_mm:260,deck_width_mm:110,deck_height_mm:400,deck_offset_mm:-60,
    deck_pitch_deg:7,upper_fraction:.4,upper_outboard_mm:8,lower_reference:'axle',
    lower_radius_mm:20,lower_angle_deg:100,lower_outboard_mm:6};
  const input = page.locator('#file');
  const original = await editAndReadPreview(page, () => input.setInputFiles({name:'portapacchi.json',
    mimeType:'application/json',buffer:Buffer.from(JSON.stringify({assembly_version:1,frame,wheels,rack}))}));
  await openPanel(page, 'panel-project', 'Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('rear_rack');
  assert.equal(await dialog.locator('#library-slot-label').isVisible(),false);
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-rear-rack',1]));
  await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
  const apply=dialog.getByRole('button',{name:'Applica al progetto'}); await apply.waitFor();
  await dialog.getByText('Inviluppo generico del portapacchi. Verifica montaggio, portata e compatibilità sul componente.',{exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(), /Larghezza piattaforma/);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await assertNoHorizontalOverflow(page);
  const mounted=await editAndReadPreview(page,()=>apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  for(const key of ['deck_height_mm','deck_offset_mm','deck_pitch_deg','upper_fraction','upper_outboard_mm',
    'lower_reference','lower_radius_mm','lower_angle_deg','lower_outboard_mm'])
    assert.deepEqual(mounted.document.rack[key],original.document.rack[key]);
  assert.equal(mounted.document.rack.deck_width_mm,125);
  assert.equal(mounted.document.component_presets.rear_rack.id,'generic-rear-rack');
  const [saved]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened=await editAndReadPreview(page,async()=>input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseFenderLibrary(page) {
  const fixtures = path.resolve(__dirname, '../tests/fixtures/core_contract/v1');
  const frame = JSON.parse(await fs.readFile(path.join(fixtures, 'road.json')));
  const {wheels} = JSON.parse(await fs.readFile(path.join(fixtures, 'assembly_flat.json')));
  const fenders = {front:{start_deg:20,gap_mm:8}, rear:{start_deg:-15,sweep_deg:90,gap_mm:7,
    fixed_inner_radius_mm:330,inner_width_mm:50,stay:{angle_deg:40,eyelet_x_mm:7}}};
  const input = page.locator('#file');
  const original = await editAndReadPreview(page, () => input.setInputFiles({
    name:'parafanghi.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({assembly_version:1,frame,wheels,fenders})),
  }));
  await openPanel(page, 'panel-project', 'Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.getByRole('dialog', {name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('fender');
  await dialog.locator('#library-slot').selectOption('fender_rear');
  const choice = dialog.locator('#library-preset');
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname, '../src/bikecraft/data/component_library.json')));
  const short = structuredClone(registry.presets.find(({id}) => id === 'generic-fender'));
  Object.assign(short, {id:'parafango-breve',name:'Parafango breve'});
  short.parameters.sweep_deg = 20;
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({name:'parafanghi.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[short]}))});
  await choice.selectOption(JSON.stringify([short.id,1]));
  const verify = dialog.getByRole('button', {name:'Verifica applicazione'});
  const apply = dialog.getByRole('button', {name:'Applica al progetto'});
  await verify.press('Enter');
  await dialog.locator('#library-error').filter({hasText:'L’asta non raggiunge il parafango.'}).waitFor();
  assert.equal(await apply.isVisible(), false);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
  await choice.selectOption(JSON.stringify(['generic-fender',1]));
  await verify.press('Enter');
  await apply.waitFor();
  await dialog.getByText('Guscio generico del parafango. Verifica montaggio e compatibilità sul componente.', {exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(), /Larghezza interna/);
  await assertNoHorizontalOverflow(page);
  const mounted = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.fenders.front, original.document.fenders.front);
  for (const key of ['start_deg','gap_mm','fixed_inner_radius_mm','stay'])
    assert.deepEqual(mounted.document.fenders.rear[key], original.document.fenders.rear[key]);
  assert.equal(mounted.document.fenders.rear.sweep_deg,150);
  assert.equal(mounted.document.component_presets.fender_rear.id,'generic-fender');
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document, mounted.document);
}

async function exercisePumpLibrary(page) {
  const fixtures = path.resolve(__dirname, '../tests/fixtures/core_contract/v1');
  const frame = JSON.parse(await fs.readFile(path.join(fixtures, 'road.json')));
  const {wheels} = JSON.parse(await fs.readFile(path.join(fixtures, 'assembly_flat.json')));
  const pump = {tube:'down_tube', reference:'end', distance_mm:35, clock_deg:20, compression_mm:25,
    extended_length_mm:410, travel_mm:40, barrel_diameter_mm:28};
  const input = page.locator('#file');
  const original = await editAndReadPreview(page, () => input.setInputFiles({
    name:'pompa.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({assembly_version:1, frame, wheels, pump})),
  }));
  await openPanel(page, 'panel-project', 'Enter');
  const entry = page.locator('#open-component-library');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('frame_pump');
  assert.equal(await dialog.locator('#library-slot-label').isVisible(), false);
  const choice = dialog.locator('#library-preset');
  const builtin = JSON.stringify(['generic-frame-pump', 1]);
  await choice.selectOption(builtin);
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname, '../src/bikecraft/data/component_library.json')));
  const short = structuredClone(registry.presets.find(({id}) => id === 'generic-frame-pump'));
  Object.assign(short, {id:'pompa-corsa-breve', name:'Pompa a corsa breve'});
  short.parameters.travel_mm = 10;
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({
    name:'pompe.json', mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1, presets:[short]})),
  });
  await choice.selectOption(JSON.stringify([short.id, 1]));
  const verify = dialog.getByRole('button', {name:'Verifica applicazione'});
  const apply = dialog.getByRole('button', {name:'Applica al progetto'});
  await verify.press('Enter');
  await dialog.locator('#library-error').filter({hasText:'La compressione deve rientrare nella corsa.'}).waitFor();
  assert.equal(await apply.isVisible(), false);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);

  await choice.selectOption(builtin);
  await verify.press('Enter');
  await apply.waitFor();
  await dialog.getByText('Inviluppo generico della pompa. Verifica montaggio e compatibilità sul componente.', {exact:true}).waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(), /Lunghezza estesa/);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), original.document);
  await assertNoHorizontalOverflow(page);
  const mounted = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.pump, {...original.document.pump,
    extended_length_mm:390, travel_mm:30, barrel_diameter_mm:26});
  assert.equal(mounted.document.component_presets.frame_pump.id, 'generic-frame-pump');
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page, async () => input.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document, mounted.document);
}

async function exerciseTireLibrary(page, label = 'mobile') {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const bike = JSON.parse(await fs.readFile(fixture));
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname,'../src/bikecraft/data/component_library.json')));
  const template = registry.presets.find(preset=>preset.id==='generic-tire-622');
  Object.assign(bike.wheels.front,{rim_internal_width_mm:22,rim_width_mm:29,hub_diameter_mm:31});
  const whole = {...registry.presets.find(preset=>preset.id==='generic-wheel'),parameters:bike.wheels.front};
  bike.component_presets = {wheel_front:whole};
  const file = page.locator('#file');
  const original = await editAndReadPreview(page,()=>file.setInputFiles({name:'pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify(bike))}));
  const entry = page.locator('#open-component-library');
  await openPanel(page,'panel-project','Enter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('tire');
  const slot = dialog.locator('#library-slot');
  await slot.selectOption('tire_rear');
  await slot.selectOption('tire_front');
  const measured = {...template,id:'tire-sample',name:'Pneumatico misurato',revision:2,
    parameters:{...template.parameters,tire_height_mm:42,tire_width_mm:44,tire_basis:'measured',measurement_reference:'Calibro campione B'},
    evidence:{...template.evidence}};
  for (const field of ['tire_bsd_mm','tire_height_mm','tire_width_mm']) {
    measured.evidence['/parameters/'+field] = {basis:'measured',reference:'Calibro campione B',note:''};
  }
  const bad = {...template,id:'tire-584',name:'Pneumatico 584',parameters:{...template.parameters,tire_bsd_mm:584}};
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({name:'libreria-pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[bad,measured]}))});
  const choice = dialog.locator('#library-preset');
  const verify = dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply = dialog.getByRole('button',{name:'Applica al progetto'});
  await choice.selectOption(JSON.stringify([bad.id,bad.revision]));
  await verify.press('Enter');
  const error = dialog.locator('#library-error').filter({hasText:'diametro di calettamento del pneumatico non coincide'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  assert.equal(await apply.isVisible(),false);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await choice.selectOption(JSON.stringify([measured.id,measured.revision]));
  await verify.press('Enter');
  await dialog.getByText('Il collegamento al preset di ruota o pneumatico sullo stesso lato sarà sostituito.',{exact:true}).waitFor();
  await dialog.getByText('Inviluppo nominale del pneumatico. Verifica montaggio e luce a parte.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth),true);
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth),true);
  await dialog.screenshot({path:path.join(artifacts,`bikecraft-ux-tire-preset-${label}.png`)});
  const mounted = await editAndReadPreview(page,()=>apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.wheels.front,{...original.document.wheels.front,...measured.parameters});
  assert.deepEqual(mounted.document.wheels.rear,original.document.wheels.rear);
  assert.deepEqual(mounted.document.component_presets,{tire_front:measured});
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page,async()=>file.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseRimLibrary(page, label = 'mobile') {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const bike = JSON.parse(await fs.readFile(fixture));
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname,'../src/bikecraft/data/component_library.json')));
  const template = registry.presets.find(preset=>preset.id==='generic-rim-622');
  Object.assign(bike.wheels.front,{rim_internal_width_mm:22,rim_width_mm:29,hub_diameter_mm:31});
  const whole = {...registry.presets.find(preset=>preset.id==='generic-wheel'),parameters:bike.wheels.front};
  bike.component_presets = {wheel_front:whole};
  const file = page.locator('#file');
  const original = await editAndReadPreview(page,()=>file.setInputFiles({name:'pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify(bike))}));
  const entry = page.locator('#open-component-library');
  await openPanel(page,'panel-project','Enter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('rim');
  const slot = dialog.locator('#library-slot');
  await slot.selectOption('rim_rear');
  await slot.selectOption('rim_front');
  const measured = {...template,id:'rim-sample',name:'Cerchio misurato',revision:2,
    parameters:{...template.parameters,rim_depth_mm:22}, evidence:{...template.evidence,
      '/parameters/rim_depth_mm':{basis:'measured',reference:'Calibro campione B',note:''}}};
  const bad = {...template,id:'rim-584',name:'Cerchio 584',parameters:{...template.parameters,rim_bsd_mm:584}};
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({name:'libreria-pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[bad,measured]}))});
  const choice = dialog.locator('#library-preset');
  const verify = dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply = dialog.getByRole('button',{name:'Applica al progetto'});
  await choice.selectOption(JSON.stringify([bad.id,bad.revision]));
  await verify.press('Enter');
  const error = dialog.locator('#library-error').filter({hasText:'diametro di calettamento del pneumatico non coincide'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  assert.equal(await apply.isVisible(),false);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await choice.selectOption(JSON.stringify([measured.id,measured.revision]));
  await verify.press('Enter');
  await dialog.getByText('I collegamenti ai preset sovrapposti di ruota, pneumatico o cerchio sullo stesso lato saranno sostituiti.',{exact:true}).waitFor();
  await dialog.getByText('Inviluppo generico del cerchio: compatibilità con pneumatico e mozzo non certificata.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth),true);
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth),true);
  await dialog.screenshot({path:path.join(artifacts,`bikecraft-ux-rim-preset-${label}.png`)});
  const mounted = await editAndReadPreview(page,()=>apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.wheels.front,{...original.document.wheels.front,...measured.parameters});
  assert.deepEqual(mounted.document.wheels.rear,original.document.wheels.rear);
  assert.deepEqual(mounted.document.component_presets,{rim_front:measured});
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page,async()=>file.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseHubLibrary(page, label = 'mobile') {
  const fixture = path.resolve(__dirname,'../tests/fixtures/core_contract/v1/assembly_flat.json');
  const bike = JSON.parse(await fs.readFile(fixture));
  const registry = JSON.parse(await fs.readFile(path.resolve(__dirname,'../src/bikecraft/data/component_library.json')));
  const template = registry.presets.find(preset=>preset.id==='generic-hub-front');
  Object.assign(bike.wheels.front,{rim_internal_width_mm:22,rim_width_mm:29,hub_diameter_mm:31});
  const whole = {...registry.presets.find(preset=>preset.id==='generic-wheel'),parameters:bike.wheels.front};
  bike.component_presets = {wheel_front:whole};
  const file = page.locator('#file');
  const original = await editAndReadPreview(page,()=>file.setInputFiles({name:'pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify(bike))}));
  const entry = page.locator('#open-component-library');
  await openPanel(page,'panel-project','Enter');
  await entry.press('Enter');
  const dialog = page.getByRole('dialog',{name:'Libreria parti'});
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('hub');
  const slot = dialog.locator('#library-slot');
  await slot.selectOption('hub_rear');
  await slot.selectOption('hub_front');
  const measured = {...template,id:'hub-sample',name:'Mozzo misurato',revision:2,
    parameters:{...template.parameters,hub_diameter_mm:30}, evidence:{...template.evidence,
      '/parameters/hub_diameter_mm':{basis:'measured',reference:'Calibro campione B',note:''}}};
  const bad = {...template,id:'hub-110',name:'Mozzo 110',parameters:{...template.parameters,hub_old_mm:110}};
  await dialog.locator('#library-file-details summary').press('Enter');
  await dialog.locator('#library-file').setInputFiles({name:'libreria-pneumatici.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({library_version:1,presets:[bad,measured]}))});
  const choice = dialog.locator('#library-preset');
  const verify = dialog.getByRole('button',{name:'Verifica applicazione'});
  const apply = dialog.getByRole('button',{name:'Applica al progetto'});
  await choice.selectOption(JSON.stringify([bad.id,bad.revision]));
  await verify.press('Enter');
  const error = dialog.locator('#library-error').filter({hasText:'larghezza del mozzo anteriore non coincide'});
  await error.waitFor();
  assert.equal(await error.evaluate(node=>node===document.activeElement),true);
  assert.equal(await apply.isVisible(),false);
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  await choice.selectOption(JSON.stringify([measured.id,measured.revision]));
  await verify.press('Enter');
  await dialog.getByText('I collegamenti ai preset sovrapposti di ruota o suoi componenti sullo stesso lato saranno sostituiti.',{exact:true}).waitFor();
  await dialog.getByText('Inviluppo generico del mozzo: interfaccia asse, terminali e compatibilità non certificati.',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__lastPreview.document),original.document);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth),true);
  assert.equal(await dialog.evaluate(node => node.scrollWidth <= node.clientWidth),true);
  await dialog.screenshot({path:path.join(artifacts,`bikecraft-ux-hub-preset-${label}.png`)});
  const mounted = await editAndReadPreview(page,()=>apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.deepEqual(mounted.document.wheels.front,{...original.document.wheels.front,...measured.parameters});
  assert.deepEqual(mounted.document.wheels.rear,original.document.wheels.rear);
  assert.deepEqual(mounted.document.component_presets,{hub_front:measured});
  const [saved] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const reopened = await editAndReadPreview(page,async()=>file.setInputFiles(await saved.path()));
  assert.deepEqual(reopened.document,mounted.document);
}

async function exerciseComponentLibrary(page) {
  const dialog = page.getByRole('dialog', { name: 'Libreria parti' });
  const open = page.locator('#open-component-library');
  const family = dialog.locator('#library-family');
  const slot = dialog.locator('#library-slot');
  const search = dialog.locator('#library-search');
  const choice = dialog.locator('#library-preset');
  const verify = dialog.getByRole('button', { name: 'Verifica applicazione' });
  const apply = dialog.getByRole('button', { name: 'Applica al progetto' });
  const close = dialog.getByRole('button', { name: 'Chiudi' });
  const save = dialog.getByRole('button', { name: 'Salva nella libreria' });
  const status = dialog.locator('#library-status');
  const error = dialog.locator('#library-error');
  const exportButton = dialog.getByRole('button', { name: 'Esporta libreria JSON' });
  const storedLibrary = () => page.evaluate(() => localStorage.getItem('bikecraft:component-library:v1'));
  const openLibrary = async () => {
    if (!await page.locator('#panel-project[open]').count()) await openPanel(page, 'panel-project', 'Enter');
    await open.press('Enter');
    await dialog.locator('#library-fields:enabled').waitFor();
  };
  const newProject = (name) => editAndReadPreview(page, async () => {
    await page.locator('#new').press('Enter');
    await page.locator('#new-name').fill(name);
    await page.locator('#create-project').press('Enter');
  });
  const exported = async () => {
    const [download] = await Promise.all([page.waitForEvent('download'), exportButton.press('Enter')]);
    return JSON.parse(await fs.readFile(await download.path(), 'utf8'));
  };
  const importParts = (presets) => dialog.locator('#library-file').setInputFiles({
    name: 'libreria.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify({library_version: 1, presets})),
  });

  await newProject('Primo progetto libreria');
  await openLibrary();
  await family.selectOption('fork');
  const originalFork = await page.evaluate(() => window.__lastPreview.document.geometry.fork_length);
  await verify.press('Enter');
  await apply.waitFor();
  assert.match(await dialog.locator('#library-changes').textContent(), new RegExp('Asse-coronaDa ' + originalFork + ' mm a 410 mm'));
  await family.selectOption('wheel');
  assert.equal(await apply.isVisible(), false);
  await slot.selectOption('wheel_front');
  const builtin = choice.locator('optgroup[label="Incluse"] > option').first();
  const builtinKey = await builtin.getAttribute('value');
  await choice.selectOption(builtinKey);
  await search.fill('nessuna parte con questo nome');
  assert.equal(await verify.isDisabled(), true);
  await search.fill('');
  await choice.selectOption(builtinKey);
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({ path: path.join(artifacts, 'bikecraft-ux-library-mobile.png') });
  const beforePreview = await page.evaluate(() => window.__previewSequence);
  await verify.press('Enter');
  await apply.waitFor();
  assert.equal(await page.evaluate(() => window.__previewSequence), beforePreview);
  assert.match(await dialog.locator('#library-review-target').textContent(), /Ruota anteriore/);
  assert.match(await dialog.locator('#library-warnings').textContent(), /il telaio diventa un assieme/i);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await open.evaluate((button) => document.activeElement === button), true);
  assert.equal(await page.evaluate(() => window.__lastPreview.document.wheels), undefined);
  await openLibrary();
  await verify.press('Enter');
  await apply.waitFor();
  // A modal normally prevents outside edits. Inject one to exercise the
  // revision guard if the current project changes before confirmation.
  await editAndReadPreview(page, () => page.evaluate(() => {
    const reach = document.querySelector('#field-reach');
    reach.valueAsNumber += 1;
    reach.dispatchEvent(new Event('input', {bubbles: true}));
  }));
  await apply.press('Enter');
  await error.filter({hasText: 'Il progetto è cambiato.'}).waitFor();
  assert.equal(await apply.isVisible(), false);
  await verify.press('Enter');
  await apply.waitFor();
  const mounted = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.ok(mounted.document.component_presets.wheel_front);
  await dialog.waitFor({state: 'hidden'});

  await openLibrary();
  assert.match(await dialog.locator('#library-binding').textContent(), /Corrisponde alla revisione applicata/);
  await dialog.locator('#library-save-details summary').press('Enter');
  await dialog.getByLabel('Nome della parte').fill('Ruota test personale');
  assert.equal(await dialog.getByLabel('Codice parte').inputValue(), 'ruota-test-personale');
  await save.press('Enter');
  await status.filter({hasText: 'Parte salvata nella libreria personale.'}).waitFor();
  await dialog.locator('#library-file-details summary').press('Enter');
  const archive = await exported();
  assert.equal(archive.library_version, 1);
  assert.equal(archive.presets.length, 1);
  const personal = archive.presets[0];
  assert.equal(personal.revision, 1);
  const beforeConflict = await storedLibrary();
  const incoming = {...personal, id: 'seconda-ruota', name: 'Seconda <img src=x onerror=window.__libraryInjected=1>'};
  await importParts([incoming, {...personal, name: 'Revisione in conflitto'}]);
  await error.filter({hasText: 'ha già una revisione 1'}).waitFor();
  assert.equal(await storedLibrary(), beforeConflict);
  assert.equal(await choice.locator('optgroup[label="Personali"] > option').count(), 1);
  const catalog = JSON.parse(await fs.readFile(path.join(__dirname, '../src/bikecraft/data/component_library.json'), 'utf8'));
  const foreignFamily = catalog.presets.find(({family}) => family === 'fork');
  const builtinId = JSON.parse(builtinKey)[0];
  await importParts([{...foreignFamily, id: builtinId, revision: 99}]);
  await error.filter({hasText: 'stessa famiglia in tutte le revisioni'}).waitFor();
  assert.equal(await storedLibrary(), beforeConflict);
  await importParts([incoming]);
  await status.filter({hasText: 'Una parte aggiunta.'}).waitFor();
  await choice.selectOption(JSON.stringify([incoming.id, incoming.revision]));
  assert.ok((await dialog.locator('#library-selection').textContent()).includes(incoming.name));
  assert.equal(await dialog.locator('img').count(), 0);
  assert.equal(await page.evaluate(() => window.__libraryInjected), undefined);
  assert.equal((await exported()).presets.length, 2);
  await close.press('Enter');

  await page.context().setOffline(true);
  await newProject('Secondo progetto libreria');
  await openLibrary();
  await search.fill('Ruota test personale');
  await choice.selectOption(JSON.stringify([personal.id, personal.revision]));
  await verify.press('Enter');
  await apply.waitFor();
  await dialog.locator('#library-parameters-details summary').press('Space');
  assert.match(await dialog.locator('#library-parameters').textContent(), /Larghezza pneumatico/);
  assert.match(await dialog.locator('#library-parameters').textContent(), /Indicativa/);
  await dialog.locator('#library-parameters-details summary').press('Space');
  await assertNoHorizontalOverflow(page);
  await dialog.screenshot({ path: path.join(artifacts, 'bikecraft-ux-library-preview-mobile.png') });
  const reused = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.deepEqual(reused.document.component_presets.wheel_front, personal);
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.document.wheels, undefined);
  await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));

  await openPanel(page, 'panel-wheels', 'Enter');
  await page.locator('[data-select-wheel="front"]').press('Space');
  const width = page.locator('[data-wheel-details="front"]').getByLabel('Larghezza gomma', {exact:true});
  const newWidth = Number(await width.inputValue()) + 1;
  await editAndReadPreview(page, () => width.fill(String(newWidth)));
  await openLibrary();
  assert.match(await dialog.locator('#library-binding').textContent(), /Revisione 1 · Modificata nel progetto/);
  if (!await dialog.locator('#library-save-details[open]').count()) await dialog.locator('#library-save-details summary').press('Enter');
  await save.press('Enter');
  await error.filter({hasText: 'ha già una revisione 1'}).waitFor();
  assert.equal(await dialog.getByLabel('Nome della parte').inputValue(), personal.name);
  const persisted = await storedLibrary();
  await page.evaluate(() => {
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === 'bikecraft:component-library:v1') throw new DOMException('Quota di prova', 'QuotaExceededError');
      return setItem.call(this, key, value);
    };
  });
  await dialog.getByLabel('Revisione', {exact: true}).fill('2');
  await save.press('Enter');
  await dialog.locator('#library-storage-note').filter({hasText: 'Esportale in JSON'}).waitFor();
  assert.equal(await storedLibrary(), persisted);
  assert.equal((await exported()).presets.find((entry) => entry.id === personal.id && entry.revision === 2).parameters.tire_width_mm, newWidth);
  assert.match(await dialog.locator('#library-binding').textContent(), /Revisione 1 · Modificata nel progetto/);
  await close.press('Enter');

  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await saved.path());
  await editAndReadPreview(page, () => page.locator('#file').setInputFiles({name: saved.suggestedFilename(), mimeType: 'application/json', buffer}));
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document.component_presets.wheel_front), personal);
  await page.context().setOffline(false);
  await page.reload();
  await waitUntilReady(page);
  await openLibrary();
  assert.equal(await choice.locator('optgroup[label="Personali"] > option').count(), 2);
  const originalText = '{\n  "library_version": 99, "presets": []\n}\n';
  await page.evaluate((text) => localStorage.setItem('bikecraft:component-library:v1', text), originalText);
  await page.reload();
  await waitUntilReady(page);
  await openLibrary();
  await dialog.locator('#library-storage-note').filter({hasText: 'Impossibile leggere'}).waitFor();
  const [original] = await Promise.all([
    page.waitForEvent('download'), dialog.getByRole('button', {name: 'Esporta copia originale'}).press('Enter'),
  ]);
  assert.equal(await fs.readFile(await original.path(), 'utf8'), originalText);
  assert.equal(await storedLibrary(), originalText);
  await importParts([incoming]);
  await status.filter({hasText: 'Una parte aggiunta.'}).waitFor();
  assert.equal(await storedLibrary(), originalText);
  await close.press('Enter');

  await openPanel(page, 'panel-drivetrain', 'Enter');
  const drivetrain = await editAndReadPreview(page, () => mountDrivetrain(page));
  const cassette = catalog.presets.find(({family}) => family === 'cassette');
  const differentPitch = {...cassette, id: 'cassetta-passo-diverso', name: 'Cassetta con passo diverso',
    parameters: {...cassette.parameters, chain_pitch_mm: drivetrain.document.drivetrain.chain_pitch_mm + 1}};
  await openLibrary();
  await importParts([differentPitch]);
  await status.filter({hasText: 'Una parte aggiunta.'}).waitFor();
  await family.selectOption('cassette');
  await choice.selectOption(JSON.stringify([differentPitch.id, differentPitch.revision]));
  const beforePitchCheck = await page.evaluate(() => window.__previewSequence);
  await verify.press('Enter');
  await error.filter({hasText: 'diverso da quello della trasmissione montata'}).waitFor();
  assert.equal(await apply.isVisible(), false);
  assert.equal(await page.evaluate(() => window.__previewSequence), beforePitchCheck);
}

async function exerciseRearEnvelope(page) {
  const root = path.resolve(__dirname,'../tests/fixtures/core_contract/v1');
  const python = process.env.BIKECRAFT_PYTHON || 'python3';
  const document = JSON.parse(execFileSync(python,
    ['-m','bikecraft.cli','rear-triangle',path.join(root,'road.json')]));
  const patch = JSON.parse(await fs.readFile(path.join(root,'stay-envelope-close.json'),'utf8'));
  Object.assign(document.geometry.rear_triangle.stays.chain_left,patch);
  const solved = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'carro.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(document)),
  }));
  await openRearConstruction(page);
  const member = page.locator('#rear-member');
  const status = page.locator('#rear-envelope-status');
  await member.selectOption('chain_left');
  await member.focus();
  assert.equal(await member.evaluate(el => el === document.activeElement),true);
  assert.equal(solved.rear_triangle.stays.chain_left.continuous_envelope.status,'inconclusive');
  assert.equal(solved.rear_triangle.stays.chain_left.self_intersection_status,'overlap');
  assert.match(await status.textContent(),/inconcludente.*Tratti da controllare/);
  const witness = page.locator('#rear-wall-witness');
  await witness.getByText(/Sovrapposizione dimostrata della parete analitica/).waitFor();
  assert.match(await witness.textContent(),/stazioni .* mm e .* mm.*loft CAD non è verificato/i);
  assert.equal(await page.locator('#rear-triangle-selection').evaluate(el => el.scrollWidth <= el.clientWidth),true);
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await witness.getByText(/Analytic wall overlap proven/).waitFor();
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('it');
  await page.locator('#preferences-save').press('Enter');
  await witness.getByText(/Sovrapposizione dimostrata/).waitFor();
  await assertNoHorizontalOverflow(page);
  await page.locator('#rear-triangle-selection').screenshot({path:path.join(artifacts,'bikecraft-ux-rear-envelope.png')});
  await member.selectOption('chain_drive');
  assert.equal(await member.inputValue(),'chain_drive');
  assert.match(await status.textContent(),/Modello analitico senza auto-intersezioni/);
  assert.equal(await witness.isHidden(),true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document),solved.document);

  const thin = structuredClone(document);
  thin.geometry.rear_triangle.stays.chain_left.wall_mm = 0.000001;
  const uncertain = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'carro-incerto.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(thin)),
  }));
  if (await page.locator('#panel-chain-stays').getAttribute('open') === null) await openRearConstruction(page);
  await member.selectOption('chain_left');
  assert.equal(uncertain.rear_triangle.stays.chain_left.self_intersection_status,'not_certified');
  assert.match(await status.textContent(),/inconcludente/);
  assert.equal(await witness.isHidden(),true);

  const driven = JSON.parse(execFileSync(python,
    ['-m','bikecraft.cli','drivetrain',path.join(root,'road.json')]));
  driven.frame.geometry.rear_triangle = document.geometry.rear_triangle;
  const assembly = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name:'carro-trasmissione.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(driven)),
  }));
  assert.equal(assembly.rear_triangle.clearance.rows.filter(row => row.target_kind === 'crank_sweep').length, 4);
  if (await page.locator('#panel-chain-stays').getAttribute('open') === null) {
    await openRearConstruction(page);
  }
  await member.selectOption('chain_drive');
  const clearance = page.locator('#rear-clearance-details');
  if (await clearance.getAttribute('open') === null) await clearance.locator('summary').press('Enter');
  const rows = clearance.locator('dt');
  assert.equal(await rows.filter({hasText:/posizione attuale/}).count(), 2);
  assert.equal(await rows.filter({hasText:/giro completo/}).count(), 2);
  await assertNoHorizontalOverflow(page);
  await clearance.screenshot({path:path.join(artifacts,'bikecraft-ux-crank-revolution.png')});

  await openPanel(page,'panel-drivetrain','Enter');
  const rings = page.locator('#drivetrain-chainrings');
  await openDriveEditor(page);
  const dimensions = page.locator('#drive-grid .drive-dimensions');
  if (await dimensions.getAttribute('open') === null) await dimensions.locator(':scope > summary').press('Enter');
  const ringEnvelope = rings.getByRole('group',{name:/^Corona attiva · \d+ denti$/}).locator('details')
    .filter({has:page.getByText('Ingombro esterno',{exact:true})});
  assert.equal(await ringEnvelope.getAttribute('open'),null);
  await ringEnvelope.locator('summary').press('Enter');
  const diameter = ringEnvelope.getByLabel('Diametro esterno (mm, se noto)');
  await diameter.fill('100');
  await page.locator('#drivetrain-error').filter({hasText:/deve coprire la circonferenza primitiva/}).waitFor();
  assert.equal(await diameter.inputValue(),'100');
  const withEnvelope = await editAndReadPreview(page, () => diameter.fill('180'));
  assert.equal(withEnvelope.document.drivetrain.chainrings[0].outer_diameter_mm,180);
  assert.deepEqual(withEnvelope.drivetrain.metrics,assembly.drivetrain.metrics);
  await assertNoHorizontalOverflow(page);
  await openRearConstruction(page);
  if (await clearance.getAttribute('open') === null) await clearance.locator('summary').press('Enter');
  assert.equal(await rows.filter({hasText:'Corona 1 · diametro esterno'}).count(),1);
  await clearance.screenshot({path:path.join(artifacts,'bikecraft-ux-sprocket-clearance.png')});
  await openPanel(page,'panel-drivetrain','Enter');
  const cleared = await editAndReadPreview(page, () => diameter.fill(''));
  assert.equal(cleared.document.drivetrain.chainrings[0].outer_diameter_mm,undefined);
  assert.equal(cleared.rear_triangle.clearance.rows.some(row => row.target_kind === 'sprocket_outer_envelope'),false);

  const bolts = rings.locator('[data-chainring-bolts="0"]');
  assert.equal(await bolts.getAttribute('open'),null);
  await bolts.locator('summary').press('Enter');
  const enabled = bolts.getByLabel('Modella teste lato telaio');
  const mounted = await editAndReadPreview(page, () => enabled.press('Space'));
  assert.equal(mounted.document.drivetrain.chainrings[0].bolt_heads.count,4);
  assert.equal(await page.locator('#drawing [data-drivetrain-part^="chainring_bolt_0_"]').count(),4);
  const bcd = bolts.getByLabel('Ø giro bulloni (mm)',{exact:true});
  await bcd.fill('8');
  await page.locator('#drivetrain-error').filter({hasText:/Le teste dei bulloni si toccano/}).waitFor();
  await editAndReadPreview(page, () => bcd.fill('74'));
  await assertNoHorizontalOverflow(page);
  await bolts.screenshot({path:path.join(artifacts,'bikecraft-ux-chainring-bolts.png')});
  await openRearConstruction(page);
  if (await clearance.getAttribute('open') === null) await clearance.locator('summary').press('Enter');
  assert.equal(await rows.filter({hasText:'Corona 1 · teste dei bulloni, giro completo'}).count(),1);
  await openPanel(page,'panel-drivetrain','Enter');
  const removed = await editAndReadPreview(page, () => enabled.press('Space'));
  assert.equal(removed.document.drivetrain.chainrings[0].bolt_heads,undefined);
  assert.equal(await page.locator('#drawing [data-drivetrain-part^="chainring_bolt_0_"]').count(),0);
}

async function exerciseRearTriangleEnglish(page, capture = "") {
  const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/bridge_miters.json');
  const setup = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(fixture));
  await openRearConstruction(page);
  const panel = page.locator('#rear-triangle-panel');
  await panel.getByRole('heading', {name:'Carro e forcellini'}).waitFor();
  const member = panel.locator('#rear-member');
  await member.selectOption('seat_bridge');
  await panel.getByText(/Ovale 14 mm × 10 mm.*Parete 1,2 mm/).waitFor();
  await page.locator('#open-preferences').press('Enter');
  await page.locator('#preferences-ui-language').selectOption('en');
  await page.locator('#preferences-save').press('Enter');
  await page.locator('#preferences-dialog').waitFor({state:'hidden'});
  await panel.getByRole('heading', {name:'Rear triangle and dropouts'}).waitFor();
  await panel.getByText(/Fixed dropouts.*Hub seat unknown/).waitFor();
  const edit = panel.getByRole('button', {name:'Edit rear triangle'});
  await panel.getByLabel('Rear triangle part').waitFor();
  assert.equal(await member.inputValue(), 'seat_bridge');
  assert.equal(await member.locator('option:checked').textContent(), 'Seatstay bridge');
  await panel.getByText(/Oval 14 mm × 10 mm.*Wall thickness 1.2 mm/).waitFor();
  await edit.press('Enter');
  const dialog = page.getByRole('dialog', {name:'Rear triangle setup'});
  const mode = dialog.getByLabel('Dropout type');
  await mode.waitFor();
  await dialog.locator('#rear-apply:enabled').waitFor();
  assert.equal(await mode.evaluate(input => input === document.activeElement), true);
  const bridge = dialog.locator('#rear-editor-seat_bridge');
  assert.equal(await bridge.getByLabel('Distance reference').inputValue(), 'axle_to_hole_face_xz_mm');
  await bridge.getByText('Oval section', {exact:true}).press('Enter');
  assert.equal(await bridge.getByRole('spinbutton', {name:'Perpendicular diameter (mm)', exact:true}).inputValue(), '10');
  await dialog.getByRole('button', {name:'Cancel'}).press('Enter');
  await dialog.waitFor({state:'hidden'});
  assert.equal(await edit.evaluate(button => button === document.activeElement), true);

  await member.selectOption({label:'Drive-side chainstay'});
  await edit.press('Enter');
  const apply = dialog.getByRole('button', {name:'Apply to project'});
  await dialog.locator('#rear-apply:enabled').waitFor();
  await dialog.getByText('Bend positions and radii', {exact:true}).press('Space');
  await dialog.getByRole('button', {name:'Add bend', exact:true}).press('Enter');
  const bend = dialog.getByRole('group', {name:'Bend 1'});
  const radius = bend.getByLabel('Radius (mm)');
  assert.equal(await bend.getByLabel('Position along chord (%)').evaluate(input => input === document.activeElement), true);
  await bend.getByLabel('Z offset (mm)').fill('-4.5');
  await radius.fill('1');
  await dialog.getByText('Bend positions and radii', {exact:true}).press('Enter');
  await apply.press('Enter');
  const error = dialog.getByRole('alert');
  await error.filter({hasText:/Drive-side chainstay · Increase the bend radius/}).waitFor();
  assert.equal(await error.evaluate(node => node === document.activeElement), true);
  assert.equal(await dialog.locator('#rear-stay-bends').evaluate(el => el.open), true);
  assert.equal(await bend.getByLabel('Z offset (mm)').inputValue(), '-4.5');
  assert.equal(await bend.getByRole('button', {name:'Remove bend 1'}).isVisible(), true);
  assert.deepEqual(await page.evaluate(() => window.__lastPreview.document), setup.document);
  await assertNoHorizontalOverflow(page);
  if (capture) await dialog.screenshot({path:path.join(artifacts, `bikecraft-ux-rear-english-${capture}.png`)});
  await radius.fill('65');
  const updated = await editAndReadPreview(page, () => apply.press('Enter'));
  await dialog.waitFor({state:'hidden'});
  assert.equal(await edit.evaluate(button => button === document.activeElement), true);
  await page.getByText('Rear triangle updated.', {exact:true}).waitFor();
  const geometry = doc => (doc.frame ?? doc).geometry;
  assert.equal(geometry(updated.document).name, 'Dime ponticelli');
  assert.deepEqual(geometry(updated.document).tube_overrides, geometry(setup.document).tube_overrides);
  const before = geometry(setup.document).rear_triangle;
  const after = geometry(updated.document).rear_triangle;
  assert.deepEqual(after.bridges, before.bridges);
  assert.deepEqual(after.dropouts, before.dropouts);
  assert.deepEqual(after.stays.chain_drive.bends, [{fraction:.5, offset_y_mm:-12, offset_z_mm:-4.5, radius_mm:65}]);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const savedPath = await saved.path();
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles(savedPath));
  assert.deepEqual(reopened.document, updated.document);
  await openRearConstruction(page);
  await panel.getByRole('heading', {name:'Rear triangle and dropouts'}).waitFor();
}

async function exerciseRearTriangle(page) {
  const dialog = page.getByRole('dialog', {name: 'Configurazione del carro'});
  const edit = page.locator('#configure-rear-triangle');
  const apply = dialog.getByRole('button', {name: 'Applica al progetto'});
  const position = dialog.getByLabel('Posizione slider (mm)');
  const member = page.locator('#rear-member');
  const stayMember = dialog.locator('#rear-stay-member');
  const preview = () => page.evaluate(() => window.__lastPreview);
  const openEditor = async () => {
    await edit.press('Enter');
    await apply.waitFor();
    await dialog.locator('#rear-apply:enabled').waitFor();
  };
  const openDetails = async (id) => {
    if (!await dialog.locator('#' + id + '[open]').count()) await dialog.locator('#' + id + ' > summary').press('Enter');
  };

  await editAndReadPreview(page, async () => {
    await page.locator('#new').press('Enter');
    await page.locator('#new-name').fill('Carro di prova');
    await page.locator('#create-project').press('Enter');
  });
  await openRearConstruction(page);
  assert.equal(await page.locator('#field-chainstay_layout').isVisible(), true);
  const initialSequence = await page.evaluate(() => window.__previewSequence);
  await openEditor();
  await page.keyboard.press('Escape');
  await dialog.waitFor({state: 'hidden'});
  assert.equal(await page.evaluate(() => window.__previewSequence), initialSequence);
  assert.equal((await preview()).rear_triangle, null);
  assert.equal(await edit.evaluate((button) => document.activeElement === button), true);

  await openEditor();
  await dialog.locator('#rear-dropout-mode').selectOption('slider');
  await openDetails('rear-dropout-details');
  await dialog.getByRole('spinbutton', {name:'Riferimento sinistro Y (mm)', exact:true}).fill('67.5');
  await dialog.getByRole('spinbutton', {name:'Riferimento trasmissione Y (mm)', exact:true}).fill('-67.5');
  await openDetails('rear-stay-details');
  await stayMember.selectOption('chain_left');
  await dialog.getByLabel('Diametro (mm)').fill('20');
  await stayMember.selectOption('chain_drive');
  await openDetails('rear-stay-bends');
  await dialog.getByRole('button', {name: 'Aggiungi piega'}).press('Enter');
  const bend = dialog.getByRole('group', {name: 'Piega 1'});
  await bend.getByLabel('Scostamento Z (mm)').fill('-4');
  await bend.getByLabel('Raggio (mm)').fill('1');
  await apply.press('Enter');
  const error = dialog.locator('#rear-editor-error');
  await error.filter({hasText: /fodero basso lato trasmissione.*raggio/i}).waitFor();
  assert.equal((await preview()).rear_triangle, null);
  assert.equal(await bend.getByLabel('Scostamento Z (mm)').inputValue(), '-4');
  await bend.getByLabel('Raggio (mm)').fill('65');
  await stayMember.selectOption('chain_left');
  assert.equal(await dialog.getByLabel('Diametro (mm)').inputValue(), '20');
  await stayMember.selectOption('chain_drive');
  assert.equal(await bend.getByLabel('Raggio (mm)').inputValue(), '65');
  await assertNoHorizontalOverflow(page);
  const configured = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(configured.rear_triangle.stays.chain_drive.segments.filter(({kind}) => kind === 'arc').length, 1);
  assert.equal(configured.rear_triangle.stays.chain_left.diameter_mm, 20);
  assert.equal(configured.rear_triangle.dropouts.old_mm, 142);
  assert.equal(configured.rear_triangle.dropouts.reference_spacing_mm, 135);
  assert.equal(await page.locator('#field-chainstay_layout').isVisible(), false);
  assert.equal(await page.locator('#field-rear_old').isVisible(), true);
  assert.equal(await page.locator('#drawing [data-rear-part]').count(), 6);

  await editAndReadPreview(page, () => page.locator('[data-view="top"]').press('Enter'));
  assert.equal(await page.getByLabel('Mostra sella e trasmissione in pianta').isVisible(), false);
  assert.match(await page.locator('#drawing [data-rear-measure="old"]').textContent(), /OLD 142 mm/);
  assert.match(await page.locator('#drawing [data-rear-measure="references"]').textContent(), /DS 135 mm/);
  await closeOpenPanels(page);
  await page.locator('#drawing [data-rear-part="dropout_left"] rect').click();
  await assertOpenPanel(page, 'panel-chain-stays');
  assert.equal(await member.inputValue(), 'dropout_left');
  await member.selectOption('chain_drive');
  assert.equal(await page.locator('#drawing [data-rear-part="chain_drive"].selected-rear').count(), 1);
  await page.locator('#rear-clearance-details > summary').press('Enter');
  assert.match(await page.locator('#rear-clearance-rows').textContent(), /Non valutabile/);
  await page.locator('#rear-triangle-panel').screenshot({path: path.join(artifacts, 'bikecraft-ux-rear-clearance-mobile.png')});

  const hubWarning = page.locator('#rear-hub-warning');
  assert.match(await hubWarning.textContent(), /Profondità della sede mozzo da verificare/);
  await openEditor();
  await openDetails('rear-dropout-details');
  await dialog.getByRole('spinbutton', {name:'Riferimento sinistro Y (mm)', exact:true}).fill('75');
  await dialog.getByRole('spinbutton', {name:'Riferimento trasmissione Y (mm)', exact:true}).fill('-75');
  await dialog.getByRole('spinbutton', {name:'Diametro sede mozzo (mm, se noto)', exact:true}).fill('20');
  await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(await hubWarning.isVisible(), true);
  assert.match(await hubWarning.textContent(), /Distacco sinistro dal piano 4 mm.*Distacco lato trasmissione dal piano 4 mm.*Accoppiamento del mozzo da verificare/);
  await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));

  const base = configured.rear_triangle.dropouts;
  await openEditor();
  await openDetails('rear-bridge-details');
  const upper = dialog.locator('#rear-editor-seat_bridge');
  const lower = dialog.locator('#rear-editor-chain_bridge');
  await lower.getByRole('checkbox', {name:'Ponticello foderi bassi', exact:true}).press('Space');
  await upper.getByRole('checkbox', {name:'Ponticello foderi alti', exact:true}).press('Space');
  await upper.getByText('Curvatura e asimmetria', {exact: true}).press('Enter');
  const rise = upper.getByRole('spinbutton', {name:'Freccia al centro (mm)', exact:true});
  await rise.fill('100');
  await apply.press('Enter');
  await error.filter({hasText: /ponticello foderi alti.*metà della distanza/i}).waitFor();
  assert.equal(await rise.inputValue(), '100');
  await rise.fill('8');
  const reference = upper.getByLabel('Riferimento della distanza');
  const axleDistance = upper.getByRole('spinbutton', {name:'Asse–centro in laterale (mm)', exact:true});
  await reference.press('Tab');
  assert.equal(await upper.getByRole('spinbutton', {name:'Distanza lungo il fodero sinistro (mm)', exact:true}).evaluate(input => input === document.activeElement), true);
  await reference.selectOption('axle_to_center_xz_mm');
  await axleDistance.fill('1000');
  await apply.press('Enter');
  await error.filter({hasText: /distanza dall’asse non è raggiungibile/i}).waitFor();
  assert.equal(await axleDistance.inputValue(), '1000');
  await axleDistance.fill('330');
  await reference.selectOption('from_dropout_mm');
  assert.equal(await axleDistance.isHidden(), true);
  await reference.selectOption('axle_to_center_xz_mm');
  assert.equal(await axleDistance.inputValue(), '330');
  const section = upper.getByText('Sezione tonda', {exact: true});
  await section.press('Enter');
  const oval = upper.getByLabel('Usa sezione ovale');
  const normal = upper.getByRole('spinbutton', {name:'Diametro perpendicolare (mm)', exact:true});
  assert.equal(await normal.isHidden(), true);
  await oval.press('Space');
  await normal.fill('10');
  await oval.press('Space');
  assert.equal(await normal.isHidden(), true);
  await oval.press('Space');
  assert.equal(await normal.inputValue(), '10');
  const bridgeWall = upper.getByRole('spinbutton', {name:'Parete del ponticello (mm)', exact:true});
  await bridgeWall.fill('5');
  await apply.press('Enter');
  await error.filter({hasText: /minore di metà del diametro più piccolo/i}).waitFor();
  await bridgeWall.fill('1');
  await upper.getByText('Foro del ponticello', {exact: true}).press('Enter');
  const drill = upper.getByLabel('Aggiungi foro passante');
  await drill.press('Space');
  await reference.selectOption('axle_to_hole_face_xz_mm');
  const faceDistance = upper.getByRole('spinbutton', {name:'Asse–faccia del foro in laterale (mm)', exact:true});
  const drillDiameter = upper.getByLabel('Diametro del foro (mm)');
  await faceDistance.fill('330');
  await drillDiameter.fill('18');
  await apply.press('Enter');
  await error.filter({hasText: /Riduci il diametro del foro/}).waitFor();
  await drillDiameter.fill('6');
  await bridgeWall.fill('1.5');
  const nutSeat = upper.getByText('Sede per il dado', {exact:true});
  const nutPanel = nutSeat.locator('xpath=..');
  assert.equal(await nutPanel.evaluate(node => node.open),false);
  await nutSeat.press('Enter');
  await upper.getByLabel('Aggiungi sede per il dado').press('Space');
  await upper.getByLabel('Diametro sede (mm)').fill('8');
  const nutDepth = upper.getByLabel('Profondità sede (mm)');
  await nutDepth.fill('1.6');
  await upper.getByLabel('Faccia della sede').selectOption('positive');
  await nutSeat.press('Enter');
  await apply.press('Enter');
  await error.filter({hasText:/anello completo senza sfondare la parete/i}).waitFor();
  assert.equal(await nutPanel.evaluate(node => node.open),true);
  assert.equal(await nutDepth.inputValue(),'1.6');
  await nutDepth.fill('1.2');
  await assertNoHorizontalOverflow(page);
  await nutPanel.screenshot({path:path.join(artifacts,'bikecraft-ux-bridge-nut-seat.png')});
  const bridged = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.equal(bridged.rear_triangle.bridges.chain_bridge.segments[0].kind, 'line');
  assert.equal(bridged.rear_triangle.bridges.seat_bridge.segments[0].kind, 'arc');
  assert.equal(bridged.rear_triangle.bridges.seat_bridge.normal_diameter_mm, 10);
  assert.ok(Math.abs(bridged.rear_triangle.bridges.seat_bridge.brake_hole.axle_to_face_xz_mm - 330) < 1e-6);
  assert.equal(bridged.document.geometry.rear_triangle.bridges.seat_bridge.from_dropout_mm, undefined);
  assert.equal(await page.locator('#drawing [data-rear-part$="_bridge"]').count(), 2);
  assert.equal(await page.locator('#drawing [data-rear-bridge-hole]').count(), 1);
  assert.equal(await page.locator('#drawing [data-rear-bridge-nut-recess]').count(), 1);
  assert.deepEqual(bridged.document.geometry.rear_triangle.bridges.seat_bridge.brake_nut_recess,
    {diameter_mm:8, depth_mm:1.2, side:'positive'});
  await member.selectOption('seat_bridge');
  assert.match(await page.locator('#rear-member-summary').textContent(), /Asse–centro in laterale/);
  assert.match(await page.locator('#rear-member-summary').textContent(), /Ovale 14 mm × 10 mm/);
  assert.match(await page.locator('#rear-member-summary').textContent(), /Foro Ø 6 mm.*Asse–faccia in laterale 330 mm/);
  await page.locator('#rear-triangle-panel').screenshot({path: path.join(artifacts, 'bikecraft-ux-rear-bridges.png')});
  await openEditor();
  await position.fill('5');
  const unlocked = await editAndReadPreview(page, () => apply.press('Enter'));
  assert.deepEqual(unlocked.rear_triangle.dropouts.rear_axle_mm, base.rear_axle_mm);
  const carrier = unlocked.rear_triangle.dropouts;
  for (const i of [0,1,2]) assert.ok(Math.abs(carrier.carrier_origin_mm[i] - base.carrier_origin_mm[i]
    - 5 * carrier.plate_x_axis[i]) < 1e-7);
  assert.ok(Math.abs(unlocked.rear_triangle.bridges.seat_bridge.brake_hole.axle_to_face_xz_mm - 330) < 1e-6);
  const undone = await editAndReadPreview(page, () => page.locator('#undo-edit').press('Enter'));
  assert.equal(undone.rear_triangle.dropouts.slider_position_mm, 0);
  const redone = await editAndReadPreview(page, () => page.locator('#redo-edit').press('Enter'));
  assert.equal(redone.rear_triangle.dropouts.slider_position_mm, 5);

  await editAndReadPreview(page, () => page.locator('#lock-frame').press('Enter'));
  assert.equal(await edit.textContent(), 'Regola slider');
  await openEditor();
  assert.equal(await dialog.locator('#rear-construction-fields').isVisible(), false);
  assert.match(await dialog.locator('#rear-slider-help').textContent(), /foderi restano fermi/);
  await position.fill('9');
  const locked = await editAndReadPreview(page, () => apply.press('Enter'));
  function inPlateAxes(result, point) {
    const {plate_x_axis:x, plate_z_axis:z} = result.rear_triangle.dropouts;
    return [x[0]*point[0]+x[2]*point[2],point[1],z[0]*point[0]+z[2]*point[2]];
  }
  for (const location of [r=>r.dropouts.carrier_origin_mm,r=>r.bridges.seat_bridge.center_mm]) {
    const before = inPlateAxes(unlocked,location(unlocked.rear_triangle));
    const after = inPlateAxes(locked,location(locked.rear_triangle));
    assert.ok(after.every((value,i)=>Math.abs(value-before[i])<1e-6));
  }
  assert.ok(Math.abs(locked.rear_triangle.bridges.seat_bridge.brake_hole.axle_to_face_xz_mm - 330) > 1);
  const axleX = r => inPlateAxes(r,r.rear_triangle.dropouts.rear_axle_mm)[0];
  assert.ok(Math.abs(axleX(locked) - axleX(unlocked) + 4) < 1e-7);
  assert.ok(Math.abs(locked.metrics.wheelbase - (locked.ground_points.front_axle[0]-locked.ground_points.rear_axle[0]))<1e-7);
  assert.ok(locked.metrics.wheelbase > unlocked.metrics.wheelbase);
  await assertNoHorizontalOverflow(page);

  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await saved.path());
  const reopened = await editAndReadPreview(page, () => page.locator('#file').setInputFiles({
    name: saved.suggestedFilename(), mimeType: 'application/json', buffer,
  }));
  assert.deepEqual(reopened.document.geometry.rear_triangle, locked.document.geometry.rear_triangle);
  assert.equal(reopened.constraints.frame_locked, true);

  if (await page.locator('#panel-geometry').getAttribute('open') === null) {
    await openPanel(page,'panel-geometry','Enter');
  }
  const rearMode = page.getByLabel('Quota di riferimento del carro');
  const rearDetails = rearMode.locator('xpath=ancestor::details[1]');
  if (await rearDetails.getAttribute('open') === null) await rearDetails.locator('summary').press('Enter');
  const gapLocked = await editAndReadPreview(page, () => rearMode.selectOption('rear_wheel_gap'));
  await openRearConstruction(page);
  await openEditor();
  await position.fill('10');
  await apply.press('Enter');
  await error.filter({hasText:'Scegli Carro diretto prima di spostare l’asse'}).waitFor();
  assert.deepEqual((await preview()).document,gapLocked.document);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  const released = await editAndReadPreview(page, () => page.locator('#lock-frame').press('Enter'));
  assert.ok(Math.abs(released.rear_triangle.bridges.seat_bridge.brake_hole.axle_to_face_xz_mm - 330) < 1e-6);
}

async function exerciseSeatingPosition(page) {
  const edit = (action) => editAndReadPreview(page, action);
  const mode = page.locator('#seating-position-mode');
  const details = page.locator('#seating-position-details');
  const height = page.locator('#seating-position-height');
  const x = page.locator('#seating-position-x');
  const z = page.locator('#seating-position-z');
  const exposure = page.locator('#seating-exposed_length_mm');
  const compression = page.getByLabel('Compressione (mm)', {exact: true});
  const lockFrame = page.locator('#lock-frame');
  const restore = page.getByRole('button', {name: 'Ripristina quote valide'});
  const save = page.locator('#save');
  const undo = page.locator('#undo-edit');
  const redo = page.locator('#redo-edit');
  const preview = () => page.evaluate(() => window.__lastPreview);
  const closeEnough = (value, expected) => assert.ok(Math.abs(value - expected) < 1e-6, `${value} ≠ ${expected}`);
  const samePose = (before, after) => {
    for (const key of ['clamp', 'saddle_reference', 'extended_clamp', 'extended_saddle_reference']) {
      before.seating.datums[key].forEach((value, index) => closeEnough(value, after.seating.datums[key][index]));
    }
    closeEnough(before.effective_geometry.seat_angle, after.effective_geometry.seat_angle);
    closeEnough(before.document.seating.exposed_length_mm, after.document.seating.exposed_length_mm);
  };

  await openPanel(page, 'panel-seating', 'Enter');
  await edit(() => page.locator('#attach-seating').press('Enter'));
  assert.equal(await height.isVisible(), false);
  assert.equal(await exposure.isEditable(), true);
  await details.locator(':scope > summary').press('Space');
  await page.locator('#seating-reference-details > summary').press('Enter');
  const offset = await edit(() => page.getByLabel('Offset X locale (mm)', {exact:true}).fill('12.5'));
  assert.equal(offset.document.seating.saddle_reference_offset_x_mm, 12.5);
  assert.notDeepEqual(offset.seating.datums.saddle_reference, offset.seating.datums.saddle_top);
  await page.locator('#seating-reference-details > summary').press('Enter');

  await openPanel(page, 'panel-seatpost', 'Enter');
  await edit(() => page.locator('#seating-post_kind').selectOption('dropper'));
  const compressed = await edit(() => compression.fill('40'));
  const initialHeight = Math.hypot(...compressed.seating.datums.extended_saddle_reference);
  assert.ok(compressed.seating.metrics.saddle_height_mm < initialHeight);

  await openPanel(page, 'panel-seating', 'Enter');
  const radial = await edit(() => mode.selectOption('height'));
  closeEnough(radial.document.seating.position_control.height_mm, initialHeight);
  samePose(compressed, radial);
  assert.equal(await exposure.isEditable(), false);
  assert.equal(await height.isEditable(), true);
  assert.equal(await x.isVisible(), false);
  await details.locator(':scope > summary').press('Enter');
  assert.equal(await height.isVisible(), true);

  const target = Math.round(initialHeight + 8);
  const higher = await edit(() => height.fill(String(target)));
  assert.equal(higher.document.seating.position_control.height_mm, target);
  closeEnough(Math.hypot(...higher.seating.datums.extended_saddle_reference), target);
  closeEnough(higher.effective_geometry.seat_angle, radial.effective_geometry.seat_angle);
  await height.fill('1');
  await page.locator('#seating-position-height[aria-invalid="true"]').waitFor();
  assert.equal((await preview()).document.seating.position_control.height_mm, target);
  assert.equal(await save.isDisabled(), true);
  await restore.press('Enter');
  await waitUntilReady(page);

  await openPanel(page, 'panel-seatpost', 'Enter');
  const lowered = await edit(() => compression.fill('60'));
  assert.deepEqual(lowered.document.seating.position_control, higher.document.seating.position_control);
  closeEnough(Math.hypot(...lowered.seating.datums.extended_saddle_reference), target);
  assert.ok(lowered.seating.metrics.saddle_height_mm < higher.seating.metrics.saddle_height_mm);

  await openPanel(page, 'panel-seating', 'Enter');
  await details.locator(':scope > summary').press('Enter');
  const saddleXY = await edit(() => mode.selectOption('saddle_xy'));
  samePose(lowered, saddleXY);
  const [initialX, , initialZ] = lowered.seating.datums.extended_saddle_reference;
  closeEnough(saddleXY.seating.datums.extended_saddle_reference[0], initialX);
  closeEnough(saddleXY.seating.datums.extended_saddle_reference[2], initialZ);
  assert.equal(await x.isEditable(), true);
  assert.equal(await z.isEditable(), true);
  await openPanel(page, 'panel-geometry', 'Enter');
  assert.equal(await page.locator('#field-seat_angle').isEditable(), false);
  await openPanel(page, 'panel-seating', 'Enter');

  await edit(() => lockFrame.press('Enter'));
  const targetX = Math.round(initialX + 5);
  await x.fill(String(targetX));
  await page.locator('#seating-position-x[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#seating-error').textContent(), /quote bloccate impediscono questa misura a terra: telaio bloccato\..*saddle_x, saddle_z/);
  assert.equal((await preview()).document.seating.position_control.x_mm, saddleXY.document.seating.position_control.x_mm);
  await restore.press('Enter');
  await waitUntilReady(page);
  await edit(() => lockFrame.press('Enter'));

  const shifted = await edit(() => x.fill(String(targetX)));
  closeEnough(shifted.seating.datums.extended_saddle_reference[0], targetX);
  closeEnough(shifted.ground_controls.saddle_z, saddleXY.ground_controls.saddle_z);
  assert.ok(Math.abs(shifted.effective_geometry.seat_angle - saddleXY.effective_geometry.seat_angle) > .01);
  const clampXY = await edit(() => mode.selectOption('clamp_xy'));
  samePose(shifted, clampXY);
  closeEnough(clampXY.seating.datums.extended_clamp[0], shifted.seating.datums.extended_clamp[0]);
  closeEnough(clampXY.seating.datums.extended_clamp[2], shifted.seating.datums.extended_clamp[2]);

  const manual = await edit(() => mode.selectOption('manual'));
  assert.equal(manual.document.seating.position_control ?? null, null);
  samePose(clampXY, manual);
  assert.equal(await exposure.isEditable(), true);
  assert.equal((await edit(() => undo.press('Enter'))).document.seating.position_control.mode, 'clamp_xy');
  assert.equal((await edit(() => redo.press('Enter'))).document.seating.position_control ?? null, null);
  await edit(() => undo.press('Enter'));

  await assertNoHorizontalOverflow(page);
  await details.locator(':scope > summary').press('Enter');
  await page.locator('#seating-position').screenshot({path: path.join(artifacts, 'bikecraft-ux-seating-position-mobile.png')});
  const [saved] = await Promise.all([page.waitForEvent('download'), save.press('Enter')]);
  const buffer = await fs.readFile(await saved.path());
  const reopened = await edit(() => page.locator('#file').setInputFiles({
    name: saved.suggestedFilename(), mimeType: 'application/json', buffer,
  }));
  assert.deepEqual(reopened.document.seating.position_control, clampXY.document.seating.position_control);
  assert.equal(reopened.document.seating.saddle_reference_offset_x_mm, 12.5);
  samePose(clampXY, reopened);
}

async function exerciseAxleSeatControl(page) {
  await showGeometry(page);
  const edit = action => editAndReadPreview(page,action);
  const mode = page.getByLabel('Quota di riferimento del carro');
  const details = mode.locator('xpath=ancestor::details[1]');
  const distance = page.locator('#field-rear_axle_to_seat_tube');
  const baseline = await page.evaluate(() => window.__lastPreview);
  assert.equal(await distance.isVisible(),false);
  await details.locator('summary').press('Space');
  const activated = await edit(() => mode.selectOption('rear_axle_seat_direct'));
  assert.deepEqual(activated.document.geometry,baseline.document.geometry);
  assert.equal(await distance.isEditable(),true);
  const target = Math.round(activated.controls.rear_axle_to_seat_tube - 8);
  const moved = await edit(() => distance.fill(String(target)));
  assert.equal(moved.controls.chainstay,activated.controls.chainstay);
  assert.ok(moved.document.geometry.seat_bend_offset < 0);
  assert.ok(Math.abs(moved.controls.rear_axle_to_seat_tube-target) < 1e-6);
  const horizontal = await edit(() => mode.selectOption('rear_axle_seat_horizontal'));
  assert.deepEqual(horizontal.document.geometry,moved.document.geometry);
  const rear = page.locator('#field-rear_horizontal');
  const revised = await edit(() => rear.fill(String(Math.round(horizontal.controls.rear_horizontal+5))));
  assert.ok(Math.abs(revised.controls.rear_axle_to_seat_tube-target) < 1e-6);
  assert.notEqual(revised.document.geometry.seat_bend_offset,horizontal.document.geometry.seat_bend_offset);
  await distance.fill('999');
  await page.locator('#field-rear_axle_to_seat_tube[aria-invalid="true"]').waitFor();
  await page.locator('#status').filter({hasText:'non individuano una piega univoca'}).waitFor();
  assert.deepEqual((await page.evaluate(() => window.__lastPreview)).document,revised.document);
  await page.getByRole('button',{name:'Ripristina quote valide'}).press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await distance.inputValue()),target);
  await assertNoHorizontalOverflow(page);
  await distance.locator('xpath=ancestor::section[1]').screenshot({
    path:path.join(artifacts,'bikecraft-ux-axle-seat-mobile.png'),
  });
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const buffer = await fs.readFile(await file.path());
  const reopened = await edit(() => page.locator('#file').setInputFiles({
    name:file.suggestedFilename(),mimeType:'application/json',buffer,
  }));
  assert.deepEqual(reopened.document,revised.document);
  assert.equal(reopened.constraints.rear_mode,'rear_axle_seat_horizontal');

  await openPanel(page,'panel-seating','Enter');
  await edit(() => page.locator('#attach-seating').press('Enter'));
  await page.locator('#seating-position-details > summary').press('Enter');
  const height = await edit(() => page.locator('#seating-position-mode').selectOption('height'));
  const targetHeight = height.document.seating.position_control.height_mm;
  await openPanel(page,'panel-geometry','Enter');
  const shifted = await edit(() => distance.fill(String(target+10)));
  assert.ok(Math.abs(shifted.controls.rear_axle_to_seat_tube - target - 10) < 1e-6);
  assert.ok(Math.abs(Math.hypot(...shifted.seating.datums.extended_saddle_reference)-targetHeight) < 1e-6);
  assert.notEqual(shifted.document.seating.exposed_length_mm,height.document.seating.exposed_length_mm);
  await openPanel(page,'panel-seating','Enter');
  const position = page.locator('#seating-position-mode');
  if (await page.locator('#seating-position-details').getAttribute('open') === null) {
    await page.locator('#seating-position-details > summary').press('Enter');
  }
  const xy = await edit(() => position.selectOption('saddle_xy'));
  const [x,,z] = xy.seating.datums.extended_saddle_reference;
  await openPanel(page,'panel-geometry','Enter');
  const combined = await edit(() => distance.fill(String(target+6)));
  assert.ok(Math.abs(combined.controls.rear_axle_to_seat_tube-target-6) < 1e-6);
  const [nextX,,nextZ] = combined.seating.datums.extended_saddle_reference;
  assert.ok(Math.max(Math.abs(nextX-x),Math.abs(nextZ-z)) < 1e-6);
  assert.notEqual(combined.effective_geometry.seat_angle,xy.effective_geometry.seat_angle);
  await assertNoHorizontalOverflow(page);
}

async function exerciseRearWheelGap(page) {
  const input = page.locator('#field-rear_wheel_gap');
  const hint = page.locator('#rear-wheel-gap-hint');
  const mode = page.getByLabel('Quota di riferimento del carro');
  const bbMode = page.getByLabel('Quota di riferimento del BB');
  const details = mode.locator('xpath=ancestor::details[1]');
  const restore = page.getByRole('button', {name: 'Ripristina quote valide'});
  const preview = () => page.evaluate(() => window.__lastPreview);
  const edit = (action) => editAndReadPreview(page, action);
  const axle = page.locator('#drawing [data-drag="rear"]');
  const gapKey = 'rear_wheel_gap';

  await openPanel(page, 'panel-geometry', 'Enter');
  assert.equal(await input.isVisible(), false);
  await details.locator('summary').press('Space');
  assert.equal(await input.isVisible(), true);
  assert.equal(await input.isEditable(), false);
  assert.match(await hint.textContent(), /vista laterale.*scatola del movimento centrale/);
  const baseline = await preview();
  const initialGap = baseline.controls[gapKey];
  assert.ok(Number.isFinite(initialGap));
  assert.ok(Math.abs(Number(await input.inputValue()) - initialGap) < .001);

  const grounded = await edit(() => bbMode.selectOption('bb_height'));
  const coupled = await edit(() => mode.selectOption(gapKey));
  assert.deepEqual(coupled.document.geometry, grounded.document.geometry);
  assert.equal(coupled.constraints.bb_mode, 'bb_height');
  const height = page.locator('#field-bb_height');
  const newHeight = Math.round(grounded.controls.bb_height + 5);
  assert.equal(await height.isEditable(), true);
  assert.equal(await input.isEditable(), true);
  assert.match(await hint.textContent(), /Distanza e altezza pilotano insieme/);
  const raised = await edit(() => height.fill(String(newHeight)));
  assert.ok(Math.abs(raised.controls.bb_height - newHeight) < 1e-6);
  assert.ok(Math.abs(raised.controls[gapKey] - initialGap) < 1e-6);
  const newGap = Math.round(initialGap + 6);
  const widened = await edit(() => input.fill(String(newGap)));
  assert.ok(Math.abs(widened.controls[gapKey] - newGap) < 1e-6);
  assert.ok(Math.abs(widened.controls.bb_height - newHeight) < 1e-6);
  await assertNoHorizontalOverflow(page);
  await input.locator('xpath=ancestor::section[1]').screenshot({
    path:path.join(artifacts,'bikecraft-ux-coupled-gap-mobile.png'),
  });
  await height.fill('900');
  await page.locator('#field-bb_height[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').textContent(),/Nessuna posizione univoca/);
  assert.deepEqual((await preview()).document,widened.document);
  await restore.press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await height.inputValue()),newHeight);
  await edit(() => page.locator('#undo-edit').press('Enter'));
  await edit(() => page.locator('#undo-edit').press('Enter'));

  const selected = await edit(() => bbMode.selectOption('bb_drop'));
  assert.equal(selected.constraints.rear_mode, gapKey);
  assert.deepEqual(selected.document.geometry, baseline.document.geometry);
  assert.equal(await input.isEditable(), true);
  assert.equal(await axle.getAttribute('aria-disabled'), 'false');
  await details.locator('summary').press('Enter');
  assert.equal(await input.isVisible(), true);

  const target = Math.round(initialGap + 8);
  const changed = await edit(() => input.fill(String(target)));
  assert.ok(Math.abs(changed.controls[gapKey] - target) < 1e-5);
  assert.ok(changed.controls.chainstay > baseline.controls.chainstay);
  assert.equal(changed.controls.bb_drop, baseline.controls.bb_drop);
  await assertNoHorizontalOverflow(page);
  await input.locator('xpath=ancestor::section[1]').screenshot({
    path: path.join(artifacts, 'bikecraft-ux-rear-wheel-gap-mobile.png'),
  });
  assert.equal((await edit(() => page.locator('#undo-edit').press('Enter'))).controls.chainstay, baseline.controls.chainstay);
  assert.equal((await edit(() => page.locator('#redo-edit').press('Enter'))).controls.chainstay, changed.controls.chainstay);
  await showGeometry(page);
  const changedDrop = await edit(() => page.locator('#field-bb_drop').fill(String(baseline.controls.bb_drop + 2)));
  assert.ok(Math.abs(changedDrop.controls[gapKey] - target) < 1e-5);
  await edit(() => page.locator('#undo-edit').press('Enter'));

  await input.fill('-10000');
  await page.locator('#field-rear_wheel_gap[aria-invalid="true"]').waitFor();
  assert.match(await page.locator('#status').textContent(), /fuori dal campo calcolabile/);
  assert.equal((await preview()).controls.chainstay, changed.controls.chainstay);
  assert.equal(await page.locator('#save').isDisabled(), true);
  await restore.press('Enter');
  await waitUntilReady(page);
  assert.equal(Number(await input.inputValue()), target);

  await details.locator('summary').press('Space');
  const lock = page.locator('[data-lock-field="chainstay"]');
  await edit(() => lock.press('Enter'));
  await input.fill(String(target + 5));
  await page.locator('#field-rear_wheel_gap[aria-invalid="true"]').waitFor();
  // A real lock conflict names the locked dimension (#154).
  assert.match(await page.locator('#status').textContent(), /^Le quote bloccate impediscono questa misura a terra: Carro diretto\. Il disegno mostra l’ultima geometria valida\. · Carro diretto$/);
  assert.equal((await preview()).controls.chainstay, changed.controls.chainstay);
  await restore.press('Enter');
  await waitUntilReady(page);
  await edit(() => lock.press('Enter'));

  const [saved] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
  const savedBytes = await fs.readFile(await saved.path());
  const reopened = await edit(() => page.locator('#file').setInputFiles({
    name: saved.suggestedFilename(), mimeType: 'application/json', buffer: savedBytes,
  }));
  assert.equal(reopened.constraints.rear_mode, gapKey);
  assert.equal(reopened.controls.chainstay, changed.controls.chainstay);
  await openPanel(page, 'panel-geometry', 'Enter');
  if (await details.getAttribute('open') === null) await details.locator('summary').press('Enter');
  const direct = await edit(() => mode.selectOption('chainstay'));
  assert.deepEqual(direct.document.geometry, reopened.document.geometry);
  assert.equal(await axle.getAttribute('aria-disabled'), 'false');
  await edit(() => page.locator('#undo-edit').press('Enter'));
  assert.equal(await page.locator('#project-state').isVisible(), false);

  const beforeSave = await edit(() => bbMode.selectOption('bb_height'));
  const [coupledFile] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  const coupledBytes = await fs.readFile(await coupledFile.path());
  const coupledReopened = await edit(() => page.locator('#file').setInputFiles({
    name:coupledFile.suggestedFilename(),mimeType:'application/json',buffer:coupledBytes,
  }));
  assert.deepEqual(coupledReopened.document,beforeSave.document);
  assert.equal(coupledReopened.constraints.rear_mode,gapKey);
  assert.equal(coupledReopened.constraints.bb_mode,'bb_height');

  const shaped = JSON.parse(await fs.readFile(path.join(__dirname, '../examples/advanced-tubing.json'), 'utf8'));
  const seatTube = shaped.geometry.tube_overrides.seat_tube;
  seatTube.roll_deg = 30;
  for (const [index, station] of seatTube.stations.entries()) {
    Object.assign(station,{kind:'oval',width_mm:30 + index * 6,height_mm:46 - index * 5});
  }
  Object.assign(shaped.constraints,{rear_mode:gapKey,bb_mode:'bb_height'});
  // Opening a project closes the category panels; reopen geometry the way a user would before reading the field.
  const loadShaped = async name => {
    const preview = await edit(() => page.locator('#file').setInputFiles({
      name,mimeType:'application/json',buffer:Buffer.from(JSON.stringify(shaped)),
    }));
    await showGeometry(page);
    return preview;
  };
  const oval = await loadShaped('piantone-ovale.json');
  assert.equal(oval.controls.rear_wheel_gap_detail.outline_error_bound_mm,.01);
  assert.match(await hint.textContent(), /Approssimazione del contorno entro 0,01 mm/);
  assert.equal(await input.isEditable(),true);
  const ovalGap = Math.round(oval.controls[gapKey] + 4);
  const ovalEdited = await edit(() => input.fill(String(ovalGap)));
  assert.ok(Math.abs(ovalEdited.controls[gapKey] - ovalGap) < 1e-6);
  assert.ok(Math.abs(ovalEdited.controls.bb_height - oval.controls.bb_height) < 1e-6);
  await assertNoHorizontalOverflow(page);
  await input.locator('xpath=ancestor::section[1]').screenshot({
    path:path.join(artifacts,'bikecraft-ux-shaped-gap-mobile.png'),
  });
  await edit(() => page.locator('#undo-edit').press('Enter'));
  seatTube.roll_deg = 120;
  for (const [index, station] of seatTube.stations.entries()) {
    Object.assign(station,{kind:'aero',width_mm:30,height_mm:40 + index * 10});
  }
  const aero = await loadShaped('piantone-aero.json');
  assert.equal(aero.controls.rear_wheel_gap_detail.outline_error_bound_mm,.01);
  assert.equal(await input.isEditable(),true);
  const aeroTarget = Math.round(aero.controls[gapKey] + 4);
  const aeroEdited = await edit(() => input.fill(String(aeroTarget)));
  assert.ok(Math.abs(aeroEdited.controls[gapKey] - aeroTarget) < 1e-6);
  assert.ok(Math.abs(aeroEdited.controls.bb_height - aero.controls.bb_height) < 1e-6);
  await input.locator('xpath=ancestor::section[1]').screenshot({
    path:path.join(artifacts,'bikecraft-ux-aero-gap-mobile.png'),
  });
  await edit(() => page.locator('#undo-edit').press('Enter'));
  if (await details.getAttribute('open') === null) await details.locator('summary').press('Enter');
  const fixedDrop = await edit(() => bbMode.selectOption('bb_drop'));
  await openPanel(page,'panel-tubes','Enter');
  await page.locator('#tube-member').selectOption('seat_tube');
  await page.locator('#edit-tube').press('Enter');
  const tubeDialog = page.getByRole('dialog',{name:/^Profilo/});
  await tubeDialog.locator('#tube-stock-details > summary').press('Enter');
  await tubeDialog.getByRole('spinbutton', {name:'Rotazione della sezione (°)', exact:true}).fill('60');
  const rotated = await edit(() => tubeDialog.getByRole('button',{name:'Applica profilo'}).press('Enter'));
  await tubeDialog.waitFor({state:'hidden'});
  assert.equal(rotated.document.geometry.tube_overrides.seat_tube.roll_deg,60);
  assert.equal(rotated.controls.bb_drop,fixedDrop.controls.bb_drop);
  assert.ok(Math.abs(rotated.controls[gapKey] - fixedDrop.controls[gapKey]) < 1e-6);
  assert.ok(Math.abs(rotated.controls.chainstay - fixedDrop.controls.chainstay) > .1);
  await edit(() => page.locator('#undo-edit').press('Enter'));
  await edit(() => page.locator('#undo-edit').press('Enter'));
  await openPanel(page,'panel-geometry','Enter');

  Object.assign(shaped.geometry,{chainstay:205,seat_angle:55,bb_drop:120});
  const unsupported = await loadShaped('asse-avanzato.json');
  assert.equal(unsupported.controls[gapKey], null);
  assert.equal(unsupported.constraints.rear_mode, gapKey);
  assert.equal(await input.isVisible(), false);
  assert.match(await hint.textContent(), /asse posteriore deve trovarsi dietro.*scegli Carro diretto/);
  if (await details.getAttribute('open') === null) await details.locator('summary').press('Enter');
  const fallback = await edit(() => mode.selectOption('chainstay'));
  assert.deepEqual(fallback.document.geometry, unsupported.document.geometry);
  assert.equal(await mode.locator('option[value="rear_wheel_gap"]').isDisabled(), true);
  await assertNoHorizontalOverflow(page);
}

async function run() {
  await fs.mkdir(artifacts, { recursive: true });
  const zoomStudy = process.argv.includes('--component-panels-zoom') ? exerciseDimensionCards
    : process.argv.includes('--boss-access-zoom') ? exerciseBossAccess
    : process.argv.includes('--power-placement-zoom') ? exercisePowerUnit
    : process.argv.includes('--power-unit-document-zoom') ? exercisePowerUnitStudyDocument
    : process.argv.includes('--cargo-zoom') ? exerciseCargo
    : process.argv.includes('--freecad-study-zoom') ? exerciseFreecadStudyExports
    : process.argv.includes('--bakfiets-zoom') ? exerciseBakfiets
    : process.argv.includes('--tandem-connectivity-zoom') ? exerciseTandemConnectivity
    : process.argv.includes('--dropout-link-zoom') ? exerciseDropoutLink
    : process.argv.includes('--rider-view-zoom') ? exerciseRiderView
    : process.argv.includes('--hub-library-zoom') ? exerciseHubLibrary
    : process.argv.includes('--rim-library-zoom') ? exerciseRimLibrary
    : process.argv.includes('--tire-library-zoom') ? exerciseTireLibrary
    : process.argv.includes('--oval-lateral-wall-zoom') ? exerciseOvalLateralWallBound
    : process.argv.includes('--tubing-english-zoom') ? exerciseTubingEnglish
    : process.argv.includes('--hosted-joint-zoom') ? exerciseHostedJoint : null;
  if (zoomStudy) {
    const profile = await fs.mkdtemp(path.join(artifacts,'studio-zoom-chrome-'));
    let chrome;
    try {
      chrome = await chromium.launchPersistentContext(profile, {locale: 'it-IT',
        channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport:null, headless:false,
        args:['--window-size=1440,1000'],
      });
      const page = chrome.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof window.chrome?.settingsPrivate?.setDefaultZoom === 'function');
      const normal = await page.evaluate(() => [innerWidth,devicePixelRatio]);
      await page.evaluate(() => new Promise(resolve => window.chrome.settingsPrivate.setDefaultZoom(2,resolve)));
      const errors = [];
      page.on('pageerror',error => errors.push(error.message));
      await observePreview(page);
      await page.goto(studioUrl.href);
      await waitUntilReady(page);
      const zoom = await page.evaluate(() => [innerWidth,devicePixelRatio]);
      assert.deepEqual(zoom, [Math.floor(normal[0]/2),normal[1]*2]);
      await zoomStudy(page,'zoom200');
      assert.deepEqual(errors,[]);
      assert.deepEqual(serverCalculations,[]);
      console.log(`Studio ${zoomStudy.name} passed at Chrome 200% (${normal.join('/')} → ${zoom.join('/')}).`);
    } finally {
      await chrome?.close();
      await fs.rm(profile,{recursive:true,force:true});
    }
    return;
  }
  const browser = await chromium.launch({ channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium' });
  if (process.argv.includes('--rider-view')) {
    try {
      for (const [label,width,height] of [['desktop',1440,1000],['mobile',390,844]]) {
        const page = await browser.newPage({locale: 'it-IT', viewport:{width,height}});
        const errors = [];
        page.on('pageerror',error => errors.push(error.message));
        await observePreview(page);
        await page.goto(studioUrl.href);
        await waitUntilReady(page);
        await exerciseRiderView(page,label);
        assert.deepEqual(errors,[]);
        await page.close();
        console.log(`Studio rider view passed at ${width} px.`);
      }
    } finally {
      await browser.close();
    }
    return;
  }
  const pageErrors = [];
  try {
    if (process.argv.includes('--rear-chain-host-only')) {
      for (const width of [390,720,1366]) {
        const page=await browser.newPage({locale: 'it-IT', viewport:{width,height:844}});
        page.on('pageerror',error=>pageErrors.push(error.message));
        await observePreview(page); await page.goto(studioUrl.href); await waitUntilReady(page);
        await exerciseRearChainHost(page); await page.close();
      }
      assert.deepEqual(pageErrors,[]); assert.deepEqual(serverCalculations,[]);
      console.log('Studio rear chain host passed at 390, 720 and 1366 px.'); return;
    }

    const focusedStudy = process.argv.includes('--lean-only') ? exerciseLean
      : process.argv.includes('--drivetrain-editor-only') ? exerciseDrivetrain
      : process.argv.includes('--component-panels-only') ? exerciseDimensionCards
      : process.argv.includes('--palette-layout-only') ? exercisePanelDrag
      : process.argv.includes('--palette-stack-only') ? exercisePalettes
      : process.argv.includes('--palette-launchers-only') ? exerciseLaunchers
      : process.argv.includes('--palette-bounds-only') ? exercisePanelBounds
      : process.argv.includes('--beam-rear-only') ? exerciseBeamRearSupport
      : process.argv.includes('--beam-study-only') ? exerciseBeamStudyDocument
      : process.argv.includes('--independent-seat-fit-only') ? exerciseIndependentSeatFit
      : process.argv.includes('--dropout-link-only') ? exerciseDropoutLink
      : process.argv.includes('--hosted-joint-only') ? exerciseHostedJoint
      : process.argv.includes('--drawing-view-only') ? exerciseDrawingView
      : process.argv.includes('--project-wizard-only') ? exerciseProjectWizard
      : process.argv.includes('--relative-joint-loop-only') ? exerciseRelativeJointLoop
      : process.argv.includes('--nominal-joint-loop-only') ? exerciseNominalJointLoop
      : process.argv.includes('--bakfiets-bucket-only') ? exerciseBakfietsStudyDocument
      : process.argv.includes('--bakfiets-document-only') ? exerciseBakfietsStudyDocument
      : process.argv.includes('--freecad-study-only') ? exerciseFreecadStudyExports
      : process.argv.includes('--bakfiets-only') ? exerciseBakfiets
      : process.argv.includes('--tandem-connectivity-only') ? exerciseTandemConnectivity
      : process.argv.includes('--tandem-only') ? exerciseTandem
      : process.argv.includes('--drive-english-only') ? exerciseDriveEnglish
      : process.argv.includes('--power-unit-only') ? exercisePowerUnit
      : process.argv.includes('--power-unit-document-only') ? exercisePowerUnitStudyDocument
      : process.argv.includes('--tandem-document-only') ? exerciseTandemStudyDocument
      : process.argv.includes('--open-branched-only') ? exerciseOpenBranchedFixture
      : process.argv.includes('--uci-only') ? exerciseUci
      : process.argv.includes('--boss-access-only') ? exerciseBossAccess
      : process.argv.includes('--hub-library-only') ? exerciseHubLibrary
      : process.argv.includes('--rim-library-only') ? exerciseRimLibrary
      : process.argv.includes('--tire-library-only') ? exerciseTireLibrary
      : process.argv.includes('--cargo-only') ? exerciseCargo
      : process.argv.includes('--oval-lateral-wall-only') ? exerciseOvalLateralWallBound
      : process.argv.includes('--tubing-english-only') ? exerciseTubingEnglish
      : process.argv.includes('--session-comparison-only') ? exerciseSessionComparison
      : process.argv.includes('--connectivity-only') ? exerciseFrameConnectivity : null;
    if (focusedStudy) {
      for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 390, 844], ['reflow', 720, 500]]) {
        const study = await browser.newPage({locale: 'it-IT', viewport:{width,height}});
        study.on('pageerror', error => pageErrors.push(error.message));
        await observePreview(study);
        await study.goto(studioUrl.href);
        await waitUntilReady(study);
        await focusedStudy(study, label);
        await study.close();
      }
      assert.deepEqual(pageErrors, []);
      assert.deepEqual(serverCalculations, []);
      console.log('Focused Studio study passed on desktop, 390 px mobile, and 720 px reflow.');
      return;
    }
    const online = process.argv.includes('--online');
    async function openStudio(page) {
      await page.goto(studioUrl.href);
      await waitUntilReady(page);
      await assertLabeledIcons(page, online);
      if (online) {
        const notice = page.locator('#static-demo-banner button');
        if (await notice.isVisible()) await notice.press('Enter');
      }
    }
    if (process.argv.includes('--component-exports-only')) {
      const {exerciseComponentExports} = require('./studio_component_export_smoke.cjs');
      await exerciseComponentExports(browser, {url:studioUrl, artifacts, online, observePreview, openStudio});
      return;
    }
    const importReview = process.argv.includes('--import-review-only');
    if (importReview || process.argv.includes('--pointer-input-only')) {
      const studies = importReview ? [exerciseBcadImport, exerciseImportEnglish]
        : [exerciseRearDerailleur, exerciseFrontDerailleur, exerciseRimBrakes, exerciseWorkshop];
      const viewports = importReview ? [[1366, 768], [844, 390]] : [[1366, 768], [390, 844]];
      for (const [width, height] of viewports) {
        for (const exercise of studies) {
          const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
          const study = await browser.newPage({locale:'it-IT', viewport:{width,height}, deviceScaleFactor});
          study.on('pageerror', error => pageErrors.push(error.message));
          try {
            await observePreview(study);
            await openStudio(study);
            await study.screenshot({path:path.join(artifacts, `${exercise.name}-${width}-before.png`)});
            await exercise(study);
            await study.screenshot({path:path.join(artifacts, `${exercise.name}-${width}-after.png`)});
            console.log(`PASS ${exercise.name} at ${width}x${height}`);
          } finally {
            await study.close();
          }
        }
      }
      assert.deepEqual(pageErrors, []);
      assert.deepEqual(serverCalculations, []);
      return;
    }
    const page = await browser.newPage({locale: 'it-IT', viewport: { width: 1366, height: 768 }, deviceScaleFactor: 2 });
    page.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(page);
    await openStudio(page);
    await assertNoOpenPanels(page);
    await assertNoHorizontalOverflow(page);
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-inspector-desktop.png') });
    await openPanel(page, 'panel-geometry', 'Space');
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-controls-desktop.png') });
    const bbMark = page.locator('#panel-geometry [data-for="field-bb_drop"]');
    await bbMark.press('Enter');
    assert.equal(await page.locator('#field-bb_drop').evaluate(e => e === document.activeElement), true);
    assert.equal(await bbMark.evaluate(e => e.classList.contains('measure-active')), true);
    assert.equal(await page.locator('#drawing [data-view-part="dimensions"].panel-measure-active').count(), 1);
    await page.locator('#panel-geometry > summary').press('Space');
    await assertNoOpenPanels(page);
    await openPanel(page, 'panel-geometry', 'Space');
    const cockpitView = page.locator('[data-view="cockpit"]');

    await page.locator('#new').click();
    await page.locator('#new-name').fill('Prova Studio');
    await page.locator('#new-preset').selectOption('road');
    await page.locator('#create-project').click();
    await page.locator('#new-project').waitFor({ state: 'hidden' });
    await waitUntilReady(page);
    assert.equal(await cockpitView.isDisabled(), true);
    assert.deepEqual(await page.locator(selector).evaluateAll((panels) => panels.map(({ id }) => id)), panelIds);
    // Creating a project does not close palettes: Geometria, open before, is still open and in front.
    await assertOpenPanel(page, 'panel-geometry');
    assert.equal(await page.locator('.advanced-controls[open]').count(), 0);
    assert.equal(await page.locator('#field-reach').isVisible(), true);
    assert.equal(await page.locator('#field-effective_top_tube').isVisible(), false);
    const reach = await page.locator('#field-reach').inputValue();

    await openPanel(page, 'panel-tubes', 'Enter');
    const seatWall = await page.locator('#field-seat_wall').inputValue();
    await openPanel(page, 'panel-project', 'Space');
    await page.locator('#field-name').fill('Prova Studio aggiornata');
    await waitUntilReady(page);
    await openPanel(page, 'panel-tubes');
    assert.equal(await page.locator('#field-seat_wall').inputValue(), seatWall);
    await openPanel(page, 'panel-project');
    assert.equal(await page.locator('#field-name').inputValue(), 'Prova Studio aggiornata');
    await openPanel(page, 'panel-geometry');
    assert.equal(await page.locator('#field-reach').inputValue(), reach);

    await showGeometry(page);
    await page.locator('#field-reach').fill('');
    await page.locator('#field-reach[aria-invalid="true"]').waitFor();
    await openPanel(page, 'panel-project');
    await page.locator('#field-name').fill('Prova Studio con quota mancante');
    await page.locator('#field-reach[aria-invalid="true"]').waitFor();
    await assertOpenPanel(page, 'panel-geometry');
    assert.equal(await page.locator('#field-name').getAttribute('aria-invalid'), null);
    assert.equal(await page.locator('#save').isDisabled(), true);
    await page.locator('#restore-geometry').click();
    await waitUntilReady(page);
    assert.equal(await page.locator('#field-reach').inputValue(), reach);
    assert.equal(await page.locator('#field-name').inputValue(), 'Prova Studio aggiornata');

    const frontAdvanced = page.locator('#panel-geometry .advanced-controls').first();
    await frontAdvanced.locator('summary').press('Enter');
    const pilot = await editAndReadPreview(page, () => page.locator('#control-mode').selectOption('effective_top_tube_stack'));
    assert.equal(await page.locator('#field-reach').inputValue(), reach);
    await frontAdvanced.locator('summary').press('Space');
    assert.equal(await page.locator('#field-reach').isVisible(), false);
    const ett = page.locator('#field-effective_top_tube');
    assert.equal(await ett.isVisible(), true);
    assert.equal(await ett.isEditable(), true);
    await assertDimensionAlphabet(page.locator('#panel-geometry'));
    const displayedEtt = await ett.inputValue();
    assert.match(displayedEtt, /^\d+(?:\.\d{1,3})?$/);
    assert.notEqual(Number(displayedEtt), pilot.controls.effective_top_tube);

    const headAngle = Number((pilot.ground_controls.head_angle + 0.5).toFixed(1));
    await showGeometry(page);
    const changedHead = await editAndReadPreview(page, () => page.locator('#field-head_angle').fill(String(headAngle)));
    assert.ok(Math.abs(changedHead.ground_controls.head_angle - headAngle) < 1e-6);
    assertExactPosition(changedHead, pilot);
    assert.equal(Number(await ett.inputValue()), Number(changedHead.ground_controls.effective_top_tube.toFixed(1)));
    const delta = frontAdvanced.locator('[data-derived-change="front_center"]');
    assert.equal(await delta.isVisible(),false);
    await frontAdvanced.locator('summary').press('Enter');
    const change = changedHead.ground_controls.front_center - pilot.ground_controls.front_center;
    const deltaText = new Intl.NumberFormat('it-IT',{maximumFractionDigits:3,signDisplay:'always'}).format(change);
    assert.equal(await delta.innerText(),`Avancentro orizzontale · Suolo · ${deltaText} mm`);
    assert.equal(await frontAdvanced.locator('[data-derived-change="effective_top_tube"]').count(),0);
    await assertNoHorizontalOverflow(page);

    await openPanel(page, 'panel-project');
    const name = 'Prova Studio con cockpit';
    const renamed = await editAndReadPreview(page, () => page.locator('#field-name').fill(name));
    assert.equal(renamed.effective_geometry.name, name);
    assertExactPosition(renamed, pilot);

    await openPanel(page, 'panel-cockpit');
    const mounted = await editAndReadPreview(page, () => page.locator('#attach-front-end').click());
    await assertOpenPanel(page, 'panel-cockpit');
    assert.equal(await cockpitView.isEnabled(), true);
    await openPanel(page, 'panel-fork', 'Enter');
    assert.equal(await page.locator('#front-hub-fit').isVisible(), false);
    await page.getByText('Accoppiamento asse e mozzo', {exact: true}).press('Space');
    assert.match(await page.locator('#front-hub-fit').innerText(), /sconosciuto/);
    const axle = page.getByLabel('Ø asse forcella (mm)', { exact: true });
    const axleDiameter = mounted.document.wheels.front.axle_diameter_mm;
    await editAndReadPreview(page, () => axle.fill(String(axleDiameter)));
    assert.match(await page.locator('#front-hub-fit').innerText(), /battuta mozzo e diametro asse compatibili/i);
    await axle.fill(String(axleDiameter + 1));
    await page.locator('#front-end-fork_axle_diameter_mm[aria-invalid="true"]').waitFor();
    await page.locator('#restore-geometry').press('Enter');
    await waitUntilReady(page);
    assert.equal(Number(await axle.inputValue()), axleDiameter);
    await editAndReadPreview(page, () => axle.fill(''));
    assert.match(await page.locator('#front-hub-fit').innerText(), /sconosciuto/);
    await exerciseForkSuspension(page, true);
    await openPanel(page, 'panel-stem', 'Enter');
    const changedStem = await editAndReadPreview(page, () => page.locator('#front-end-stem_length_mm').fill('95'));
    assert.equal(changedStem.document.front_end.stem_length_mm, 95);
    assertExactPosition(changedStem, pilot);

    const frontTire = page.locator('[data-wheel="wheel.front"] [data-wheel-part="tire"] circle').first();
    await clickDrawingStroke(page, frontTire, 'circle');
    await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
    await assertOpenPanel(page, 'panel-wheels');
    assert.equal(await page.locator('[data-select-wheel="front"]').getAttribute('aria-pressed'), 'true');
    const stem = page.locator('[data-front-end="stem_extension"] polyline');
    await clickDrawingStroke(page, stem, 'line');
    await page.locator('#drawing-tube-card[data-component] .tube-actions > button[data-open-part]').press('Enter');
    await assertOpenPanel(page, 'panel-stem');
    assert.equal(await page.locator('#front-end-stem_length_mm').isVisible(), true);
    assert.equal(await page.locator('#front-end-stem_length_mm').inputValue(), '95');

    // Delay the worker reply until the user closes the field's section.
    await page.evaluate(() => { window.__holdCore = true; });
    const previousDrawing = await readAcceptedDrawing(page);
    const stemLength = page.locator('#front-end-stem_length_mm');
    try {
      await stemLength.fill('1');
      await openPanel(page, 'panel-project');
      assert.equal(await stemLength.isVisible(), false);
    } finally {
      await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
    }
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await assertOpenPanel(page, 'panel-stem');
    assert.equal(await page.locator('#save').isDisabled(), true);
    assert.deepEqual(await readAcceptedDrawing(page), previousDrawing);
    assert.equal(await page.locator('#drawing [data-drag][aria-disabled="false"]').count(), 0);
    await stemLength.fill('');
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await page.locator('#restore-geometry').click();
    await waitUntilReady(page);
    assert.equal(await stemLength.inputValue(), '95');
    assert.equal(await stemLength.getAttribute('aria-invalid'), null);
    await exerciseHandlebar(page);
    await exerciseSeating(page);
    await exerciseDrivetrain(page);
    await exerciseMass(page);
    const massEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    massEnglishPage.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(massEnglishPage);
    await massEnglishPage.goto(studioUrl.href);
    await waitUntilReady(massEnglishPage);
    await exerciseMassEnglish(massEnglishPage);
    await massEnglishPage.close();

    const [download] = await Promise.all([
      page.waitForEvent('download'),
      page.locator('#save').press('Enter'),
    ]);
    const bytes = await fs.readFile(await download.path());
    const saved = JSON.parse(bytes);
    assert.equal(saved.frame.constraints.mode, 'effective_top_tube_stack');
    assert.equal(saved.front_end.stem_length_mm, 95);
    assert.equal(saved.front_end.handlebar_kind, 'drop');
    assert.equal(saved.front_end.drop_width_mm, 430);
    assert.equal(saved.front_end.drop_flare_deg, 16);
    assert.equal(saved.front_end.handlebar_width_mm, 700);
    assert.equal(saved.seating.post_kind, 'dropper');
    assert.equal(saved.seating.dropper_compression_mm, 100);
    assert.equal(saved.seating.saddle_tilt_deg, -8);
    assert.equal(saved.seating.free_insertion_depth_mm, null);
    assert.equal(saved.drivetrain.crank_length_mm, 172.5);
    assert.equal(saved.drivetrain.selected_cog, 10);
    assert.equal(saved.drivetrain.cassette[10].teeth, 42);
    assert.equal(saved.mass_properties.components.frame.mass_g, 2200);
    assert.equal(saved.mass_properties.loads[1].record.quantity, 2);
    assert.equal(saved.frame.geometry.reach, pilot.controls.reach);
    assert.equal(saved.frame.geometry.stack, pilot.controls.stack);
    const savedEtt = await ett.inputValue();
    const upload = { name: download.suggestedFilename(), mimeType: 'application/json', buffer: bytes };
    await page.locator('#file').setInputFiles(upload);
    await waitUntilReady(page);
    await closeOpenPanels(page);
    await openPanel(page, 'panel-geometry', 'Enter');
    assert.equal(await cockpitView.getAttribute('aria-pressed'), 'true');
    assert.equal(await ett.isVisible(), true);
    assert.equal(await ett.inputValue(), savedEtt);
    await assertNoHorizontalOverflow(page);
    await openPanel(page, 'panel-drivetrain', 'Enter');
    assert.equal(await activeGear(page, 'cassette'), '10');
    assert.equal(await page.getByLabel('Cadenza (giri/min)').inputValue(), '100');
    await openPanel(page, 'panel-mass', 'Enter');
    await page.getByLabel('Elemento della distinta').selectOption('inventory:rear_wheel');
    assert.match(await page.locator('#mass-item-status').innerText(), /Calcolata/);
    await openPanel(page, 'panel-seatpost', 'Enter');
    assert.equal(await page.locator('#seating-post_kind').inputValue(), 'dropper');
    assert.equal(await page.getByLabel('Compressione (mm)', { exact: true }).inputValue(), '100');
    await openPanel(page, 'panel-seating', 'Space');
    assert.equal(await page.getByLabel('Inclinazione (°)', { exact: true }).inputValue(), '-8');
    await openPanel(page, 'panel-cockpit', 'Enter');
    assert.equal(await page.locator('#front-end-handlebar_kind').inputValue(), 'drop');
    assert.equal(await page.locator('#front-end-drop_flare_deg').inputValue(), '16');
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-desktop.png') });

    const standalone = { ...upload, buffer: Buffer.from(JSON.stringify(pilot.document)) };
    await page.locator('#file').setInputFiles(standalone);
    await waitUntilReady(page);
    assert.equal(await cockpitView.isDisabled(), true);
    assert.equal(await page.locator('[data-view="side"]').getAttribute('aria-pressed'), 'true');

    await page.close();

    const mobileContext = await browser.newContext({locale: 'it-IT', viewport: { width: 390, height: 844 }, deviceScaleFactor: 5 });
    const mobile = await mobileContext.newPage();
    mobile.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(mobile);
    await openStudio(mobile);
    const viewButtons = mobile.locator('[data-view]');
    assert.deepEqual(await viewButtons.evaluateAll(buttons => buttons.map(button => button.dataset.view)),
      ['side', 'top', 'seat_plan', 'cockpit']);
    const viewRows = await viewButtons.evaluateAll(buttons =>
      new Set(buttons.map(button => button.getBoundingClientRect().top)).size);
    assert.equal(viewRows, 1, 'The four labeled views fit on one row at 390 CSS px');
    await assertNoHorizontalOverflow(mobile);
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-controls-mobile.png') });
    await mobile.locator('#file').setInputFiles(upload);
    await waitUntilReady(mobile);
    await assertNoOpenPanels(mobile);
    await openPanel(mobile, 'panel-seatpost', 'Space');
    const mobilePostKind = mobile.locator('#seating-post_kind');
    const exposureMark = mobile.locator('[data-for="seating-exposed_length_mm"]:visible');
    await exposureMark.press('Space');
    assert.equal(await mobile.locator('#seating-exposed_length_mm').evaluate(el => el === document.activeElement), true);
    await mobile.keyboard.press('Shift+Tab');
    assert.equal(await mobilePostKind.evaluate((select) => select === document.activeElement), true);
    assert.equal(await mobile.getByLabel('Compressione (mm)', { exact: true }).inputValue(), '100');
    await assertNoHorizontalOverflow(mobile);
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-seating-mobile.png') });
    await openPanel(mobile, 'panel-drivetrain', 'Enter');
    await mobile.locator('#drivetrain-gears summary').press('Space');
    assert.equal(await mobile.locator('#drivetrain-gears tbody tr').count(), 11);
    assert.equal(await activeGear(mobile, 'cassette'), '10');
    await assertNoHorizontalOverflow(mobile);
    await mobile.locator('#drivetrain-gears summary').scrollIntoViewIfNeeded();
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-drivetrain-mobile.png') });
    await openPanel(mobile, 'panel-mass', 'Enter');
    await mobile.getByRole('button', { name: 'Modifica dati' }).press('Enter');
    await assertNoHorizontalOverflow(mobile);
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-mass-mobile.png') });
    await mobile.getByRole('dialog').getByRole('button', { name: 'Annulla' }).press('Space');
    await editAndReadPreview(mobile, () => mobile.locator('[data-view="cockpit"]').press('Space'));
    await openPanel(mobile, 'panel-cockpit', 'Enter');
    await assertNoHorizontalOverflow(mobile);
    await mobile.locator('#front-end-handlebar_kind').scrollIntoViewIfNeeded();
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-mobile.png') });
    if (online) {
      // The shared journey above exercises editing, recovery, and save/reopen.
      // The rest of this runner includes CAD, HTTP fixtures and host-side exports.
      await mobileContext.close();
      assert.deepEqual(pageErrors, []);
      assert.deepEqual(serverCalculations, []);
      console.log('Studio Online editing and project round trip passed at 1366 × 768 and 390 × 844.');
      return;
    }
    await exerciseBuildJobs(mobile);
    await mobileContext.close();
    const updatePage = await browser.newPage({locale: 'it-IT', viewport: { width: 390, height: 844 } });
    updatePage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(updatePage);
    await exerciseBuildUpdates(updatePage);
    await updatePage.close();
    const cadPreviewPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cadPreviewPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(cadPreviewPage);
    await cadPreviewPage.goto(studioUrl.href);
    await waitUntilReady(cadPreviewPage);
    await exerciseCadPreview(cadPreviewPage);
    const cadBodyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cadBodyPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cadBodyPage);
    await cadBodyPage.goto(studioUrl.href);
    await waitUntilReady(cadBodyPage);
    await exerciseCadBodyMeasurement(cadBodyPage);
    await cadBodyPage.close();
    await cadPreviewPage.close();
    for (const exercise of [exerciseBuildJobs, exerciseBuildUpdates]) {
      const buildContext = await browser.newContext({locale: 'it-IT', viewport:{width:390,height:844}});
      const buildEnglish = await buildContext.newPage();
      buildEnglish.on('pageerror', error => pageErrors.push(error.message));
      await observePreview(buildEnglish);
      await buildEnglish.goto(studioUrl.href);
      await waitUntilReady(buildEnglish);
      await exercise(buildEnglish, true);
      await buildContext.close();
    }
    const tubesPage = await browser.newPage({locale: 'it-IT', viewport: { width: 390, height: 844 } });
    tubesPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(tubesPage);
    await tubesPage.goto(studioUrl.href);
    await waitUntilReady(tubesPage);
    await exerciseSeatSleeve(tubesPage);
    await exerciseTubeProfiles(tubesPage);
    await tubesPage.close();
    const tubingEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    tubingEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(tubingEnglishPage);
    await tubingEnglishPage.goto(studioUrl.href);
    await waitUntilReady(tubingEnglishPage);
    await exerciseTubingEnglish(tubingEnglishPage);
    await tubingEnglishPage.close();
    const topologyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    topologyPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(topologyPage);
    await topologyPage.goto(studioUrl.href);
    await waitUntilReady(topologyPage);
    await exerciseFrameTopology(topologyPage);
    await topologyPage.close();
    const bbTopologyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    bbTopologyPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(bbTopologyPage);
    await bbTopologyPage.goto(studioUrl.href);
    await waitUntilReady(bbTopologyPage);
    await exerciseBbShellTopology(bbTopologyPage);
    await bbTopologyPage.close();
    const openDownPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    openDownPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(openDownPage);
    await openDownPage.goto(studioUrl.href);
    await waitUntilReady(openDownPage);
    await exerciseOptionalDownTube(openDownPage);
    const availableTubePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    availableTubePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(availableTubePage);
    await availableTubePage.goto(studioUrl.href);
    await waitUntilReady(availableTubePage);
    await exerciseAvailableTubeHosts(availableTubePage);
    await availableTubePage.close();
    await openDownPage.close();
    const chainedTopologyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    chainedTopologyPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(chainedTopologyPage);
    await chainedTopologyPage.goto(studioUrl.href);
    await exerciseChainedTopology(chainedTopologyPage);
    await chainedTopologyPage.close();
    const rearHostPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    rearHostPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(rearHostPage);
    await rearHostPage.goto(studioUrl.href);
    await waitUntilReady(rearHostPage);
    await exerciseRearChainHost(rearHostPage);
    await rearHostPage.close();
    const dropoutLinkPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    dropoutLinkPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(dropoutLinkPage);
    await dropoutLinkPage.goto(studioUrl.href);
    await waitUntilReady(dropoutLinkPage);
    await exerciseDropoutLink(dropoutLinkPage);
    await dropoutLinkPage.close();
    const nominalJointPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    nominalJointPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(nominalJointPage);
    await nominalJointPage.goto(studioUrl.href);
    await waitUntilReady(nominalJointPage);
    await exerciseNominalJointLoop(nominalJointPage);
    await nominalJointPage.reload();
    await waitUntilReady(nominalJointPage);
    await exerciseRelativeJointLoop(nominalJointPage);
    await nominalJointPage.close();
    const cargoSteeringPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cargoSteeringPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cargoSteeringPage);
    await cargoSteeringPage.goto(studioUrl.href);
    await waitUntilReady(cargoSteeringPage);
    await exerciseBakfiets(cargoSteeringPage);
    await cargoSteeringPage.close();
    const cargoDocumentPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cargoDocumentPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cargoDocumentPage);
    await cargoDocumentPage.goto(studioUrl.href);
    await waitUntilReady(cargoDocumentPage);
    await exerciseBakfietsStudyDocument(cargoDocumentPage);
    await cargoDocumentPage.close();
    const tandemPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    tandemPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(tandemPage);
    await tandemPage.goto(studioUrl.href);
    await waitUntilReady(tandemPage);
    await exerciseTandem(tandemPage);
    await tandemPage.close();
    const tandemDocumentPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    tandemDocumentPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(tandemDocumentPage);
    await tandemDocumentPage.goto(studioUrl.href);
    await waitUntilReady(tandemDocumentPage);
    await exerciseTandemStudyDocument(tandemDocumentPage);
    await tandemDocumentPage.close();
    const specialCadPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    specialCadPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(specialCadPage);
    await specialCadPage.goto(studioUrl.href);
    await waitUntilReady(specialCadPage);
    await exerciseSpecialCadJobs(specialCadPage);
    await specialCadPage.close();
    const powerUnitPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    powerUnitPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(powerUnitPage);
    await powerUnitPage.goto(studioUrl.href);
    await waitUntilReady(powerUnitPage);
    await exercisePowerUnit(powerUnitPage);
    await powerUnitPage.close();

    const powerStudyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    powerStudyPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(powerStudyPage);
    await powerStudyPage.goto(studioUrl.href);
    await waitUntilReady(powerStudyPage);
    await exercisePowerUnitStudyDocument(powerStudyPage);
    await powerStudyPage.close();
    const specialEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    specialEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(specialEnglishPage);
    await specialEnglishPage.goto(studioUrl.href);
    await waitUntilReady(specialEnglishPage);
    await exerciseSpecialStudiesEnglish(specialEnglishPage);
    await specialEnglishPage.close();
    const riderGifPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    riderGifPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(riderGifPage);
    await riderGifPage.goto(studioUrl.href);
    await waitUntilReady(riderGifPage);
    await exerciseRiderGif(riderGifPage);
    await riderGifPage.close();
    const riderPlaybackPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    riderPlaybackPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(riderPlaybackPage);
    await riderPlaybackPage.goto(studioUrl.href);
    await waitUntilReady(riderPlaybackPage);
    await exerciseRiderPlayback(riderPlaybackPage);
    await riderPlaybackPage.close();
    const riderPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    riderPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(riderPage);
    await riderPage.goto(studioUrl.href);
    await waitUntilReady(riderPage);
    await exerciseRider(riderPage);
    await riderPage.close();
    const riderViewPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    riderViewPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(riderViewPage);
    await riderViewPage.goto(studioUrl.href);
    await waitUntilReady(riderViewPage);
    await exerciseRiderView(riderViewPage);
    await riderViewPage.close();
    const fitEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    fitEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(fitEnglishPage);
    await fitEnglishPage.goto(studioUrl.href);
    await waitUntilReady(fitEnglishPage);
    await exerciseFitEnglish(fitEnglishPage);
    await fitEnglishPage.close();
    const fitAnatomyPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    fitAnatomyPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(fitAnatomyPage);
    await fitAnatomyPage.goto(studioUrl.href);
    await waitUntilReady(fitAnatomyPage);
    await exerciseFitAnatomy(fitAnatomyPage);
    await fitAnatomyPage.close();
    const fitPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    fitPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(fitPage);
    await fitPage.goto(studioUrl.href);
    await waitUntilReady(fitPage);
    await exerciseFit(fitPage);
    await fitPage.close();
    const cncPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cncPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cncPage);
    await cncPage.goto(studioUrl.href);
    await waitUntilReady(cncPage);
    await exerciseMiterCnc(cncPage);
    await cncPage.close();
    const pairCncPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    pairCncPage.on('pageerror',error => pageErrors.push(error.message));
    await observePreview(pairCncPage);
    await pairCncPage.goto(studioUrl.href);
    await waitUntilReady(pairCncPage);
    await exercisePairedCnc(pairCncPage);
    await pairCncPage.close();
    const drillCncPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    drillCncPage.on('pageerror',error => pageErrors.push(error.message));
    await observePreview(drillCncPage);
    await drillCncPage.goto(studioUrl.href);
    await waitUntilReady(drillCncPage);
    await exerciseCncDrill(drillCncPage);
    await drillCncPage.close();
    const uciPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    uciPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(uciPage);
    await uciPage.goto(studioUrl.href);
    await waitUntilReady(uciPage);
    await exerciseUci(uciPage);
    await uciPage.close();
    const archivePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    archivePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(archivePage);
    await archivePage.goto(studioUrl.href);
    await waitUntilReady(archivePage);
    await exerciseProjectArchive(archivePage);
    await archivePage.close();
    const preferencesPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    preferencesPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(preferencesPage);
    await preferencesPage.goto(studioUrl.href);
    await waitUntilReady(preferencesPage);
    await exercisePreferences(preferencesPage);
    await preferencesPage.close();
    const englishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}, acceptDownloads:true});
    englishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(englishPage);
    await englishPage.goto(studioUrl.href);
    await waitUntilReady(englishPage);
    await exerciseStudioEnglish(englishPage);
    for (const language of ['de', 'es', 'fr', 'pt']) {
      const localizedPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
      localizedPage.on('pageerror',error=>pageErrors.push(error.message));
      await observePreview(localizedPage);
      await localizedPage.goto(studioUrl.href);
      await waitUntilReady(localizedPage);
      await exerciseStudioTranslated(localizedPage, language);
      await localizedPage.close();
    }
    await englishPage.close();
    const equipmentPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    equipmentPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(equipmentPage);
    await equipmentPage.goto(studioUrl.href);
    await waitUntilReady(equipmentPage);
    await exerciseEquipmentEnglish(equipmentPage);
    await equipmentPage.close();
    const driveEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    driveEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(driveEnglishPage);
    await driveEnglishPage.goto(studioUrl.href);
    await waitUntilReady(driveEnglishPage);
    await exerciseDriveEnglish(driveEnglishPage);
    await driveEnglishPage.close();
    const analysisEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    analysisEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(analysisEnglishPage);
    await analysisEnglishPage.goto(studioUrl.href);
    await waitUntilReady(analysisEnglishPage);
    await exerciseAnalysisEnglish(analysisEnglishPage);
    await analysisEnglishPage.close();
    const visualPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    visualPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(visualPage);
    await visualPage.goto(studioUrl.href);
    await waitUntilReady(visualPage);
    await exerciseStudioVisualIdentity(visualPage);
    await visualPage.close();
    const taskNavigationPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    taskNavigationPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(taskNavigationPage);
    await taskNavigationPage.goto(studioUrl.href);
    await waitUntilReady(taskNavigationPage);
    await exerciseStudioTaskNavigation(taskNavigationPage);
    await taskNavigationPage.close();
    const projectEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    projectEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(projectEnglishPage);
    await projectEnglishPage.goto(studioUrl.href);
    await waitUntilReady(projectEnglishPage);
    await exerciseProjectChecks(projectEnglishPage);
    await projectEnglishPage.reload();
    await waitUntilReady(projectEnglishPage);
    await exerciseProjectEnglish(projectEnglishPage);
    await projectEnglishPage.close();
    const templatesPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    templatesPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(templatesPage);
    await templatesPage.goto(studioUrl.href);
    await waitUntilReady(templatesPage);
    await exerciseProjectTemplates(templatesPage);
    await templatesPage.close();
    const riderTemplatePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    riderTemplatePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(riderTemplatePage);
    await riderTemplatePage.goto(studioUrl.href);
    await waitUntilReady(riderTemplatePage);
    await exerciseRiderTemplate(riderTemplatePage);
    await riderTemplatePage.close();
    const sheetTemplatePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    sheetTemplatePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(sheetTemplatePage);
    await sheetTemplatePage.goto(studioUrl.href);
    await waitUntilReady(sheetTemplatePage);
    await exerciseSheetTemplate(sheetTemplatePage);
    await sheetTemplatePage.close();
    const visibilityPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    visibilityPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(visibilityPage);
    await visibilityPage.goto(studioUrl.href);
    await waitUntilReady(visibilityPage);
    await exerciseVisibilityTemplate(visibilityPage);
    await visibilityPage.close();
    const appearancePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    appearancePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(appearancePage);
    await appearancePage.goto(studioUrl.href);
    await waitUntilReady(appearancePage);
    await exerciseAppearance(appearancePage);
    await appearancePage.close();
    const sheetPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    sheetPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(sheetPage);
    await sheetPage.goto(studioUrl.href);
    await waitUntilReady(sheetPage);
    await exerciseDrawingSheet(sheetPage);
    await sheetPage.close();
    const cameraPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cameraPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(cameraPage);
    await cameraPage.goto(studioUrl.href);
    await waitUntilReady(cameraPage);
    await exerciseDrawingView(cameraPage);
    await exerciseDrawingParts(cameraPage);
    const toolsEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    toolsEnglish.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(toolsEnglish);
    await toolsEnglish.goto(studioUrl.href);
    await waitUntilReady(toolsEnglish);
    await exerciseDrawingToolsEnglish(toolsEnglish);
    await toolsEnglish.close();
    const geometryReviewEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    geometryReviewEnglish.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(geometryReviewEnglish);
    await geometryReviewEnglish.goto(studioUrl.href);
    await waitUntilReady(geometryReviewEnglish);
    await exerciseGeometryReviewEnglish(geometryReviewEnglish);
    await geometryReviewEnglish.close();
    const visibilityDefaults = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    visibilityDefaults.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(visibilityDefaults);
    await visibilityDefaults.goto(studioUrl.href);
    await waitUntilReady(visibilityDefaults);
    await exerciseVisibilityDefaults(visibilityDefaults);
    await visibilityDefaults.close();
    await exerciseRearAuxiliary(cameraPage);
    await cameraPage.close();
    const imagePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    imagePage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(imagePage);
    await imagePage.goto(studioUrl.href);
    await waitUntilReady(imagePage);
    await exerciseDrawingExport(imagePage);
    await imagePage.close();
    const constructionPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    constructionPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(constructionPage);
    await constructionPage.goto(studioUrl.href);
    await waitUntilReady(constructionPage);
    await exerciseConstructionTable(constructionPage);
    await constructionPage.close();
    const workshopEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    workshopEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(workshopEnglishPage);
    await workshopEnglishPage.goto(studioUrl.href);
    await waitUntilReady(workshopEnglishPage);
    await exerciseWorkshopEnglish(workshopEnglishPage);
    await workshopEnglishPage.close();
    const comparisonPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    comparisonPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(comparisonPage);
    await comparisonPage.goto(studioUrl.href);
    await waitUntilReady(comparisonPage);
    await exerciseDrawingComparison(comparisonPage);
    await comparisonPage.close();
    const sessionComparisonPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    sessionComparisonPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(sessionComparisonPage);
    await sessionComparisonPage.goto(studioUrl.href);
    await waitUntilReady(sessionComparisonPage);
    await exerciseSessionComparison(sessionComparisonPage);
    await sessionComparisonPage.close();
    const frameEvidencePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    frameEvidencePage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(frameEvidencePage);
    await frameEvidencePage.goto(studioUrl.href);
    await waitUntilReady(frameEvidencePage);
    await exerciseFrameEvidence(frameEvidencePage);
    await frameEvidencePage.close();
    const comparisonEvidence = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    comparisonEvidence.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(comparisonEvidence);
    await comparisonEvidence.goto(studioUrl.href);
    await waitUntilReady(comparisonEvidence);
    await exerciseComparisonEvidence(comparisonEvidence);
    await comparisonEvidence.close();
    const comparisonEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    comparisonEnglish.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(comparisonEnglish);
    await comparisonEnglish.goto(studioUrl.href);
    await waitUntilReady(comparisonEnglish);
    await exerciseComparisonEnglish(comparisonEnglish);
    await comparisonEnglish.close();
    const photoTemplatePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    photoTemplatePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(photoTemplatePage);
    await photoTemplatePage.goto(studioUrl.href);
    await waitUntilReady(photoTemplatePage);
    await exercisePhotoCalibrationTemplate(photoTemplatePage);
    await photoTemplatePage.close();
    const annotationsPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    annotationsPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(annotationsPage);
    await annotationsPage.goto(studioUrl.href);
    await waitUntilReady(annotationsPage);
    await exerciseAnnotations(annotationsPage);
    await annotationsPage.close();
    const annotationsEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    annotationsEnglishPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(annotationsEnglishPage);
    await annotationsEnglishPage.goto(studioUrl.href);
    await waitUntilReady(annotationsEnglishPage);
    await exerciseAnnotationsEnglish(annotationsEnglishPage);
    await annotationsEnglishPage.close();
    const ovalMiterPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    ovalMiterPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(ovalMiterPage);
    await ovalMiterPage.goto(studioUrl.href);
    await waitUntilReady(ovalMiterPage);
    await exerciseOvalMiters(ovalMiterPage);
    await exerciseSavedHeadTaper(ovalMiterPage);
    const conePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    conePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(conePage);
    await conePage.goto(studioUrl.href);
    await waitUntilReady(conePage);
    await exerciseConicalMiter(conePage);
    await conePage.close();
    const rearMiterPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    rearMiterPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(rearMiterPage);
    await rearMiterPage.goto(studioUrl.href);
    await waitUntilReady(rearMiterPage);
    await exerciseRearMiters(rearMiterPage);
    await rearMiterPage.close();
    const dropoutPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    dropoutPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(dropoutPage);
    await dropoutPage.goto(studioUrl.href);
    await waitUntilReady(dropoutPage);
    await exerciseDropoutMiter(dropoutPage);
    await dropoutPage.close();
    const flangePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    flangePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(flangePage);
    await flangePage.goto(studioUrl.href);
    await waitUntilReady(flangePage);
    await exerciseDropoutFlange(flangePage);
    await flangePage.close();
    await ovalMiterPage.close();
    const miterPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    miterPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(miterPage);
    await miterPage.goto(studioUrl.href);
    await waitUntilReady(miterPage);
    await exerciseMiters(miterPage);
    const tiledMiterPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    tiledMiterPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(tiledMiterPage);
    await tiledMiterPage.goto(studioUrl.href);
    await waitUntilReady(tiledMiterPage);
    await exerciseTiledMiterOverlap(tiledMiterPage);
    await tiledMiterPage.close();
    const miterEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:720,height:500}});
    miterEnglish.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(miterEnglish);
    await miterEnglish.goto(studioUrl.href);
    await waitUntilReady(miterEnglish);
    await exerciseMiterEnglish(miterEnglish, 'reflow');
    await miterEnglish.close();
    await miterPage.close();
    const workshopPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    workshopPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(workshopPage);
    await workshopPage.goto(studioUrl.href);
    await waitUntilReady(workshopPage);
    await exerciseWorkshop(workshopPage);
    await workshopPage.close();
    const workshopCncEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    workshopCncEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(workshopCncEnglishPage);
    await workshopCncEnglishPage.goto(studioUrl.href);
    await waitUntilReady(workshopCncEnglishPage);
    await exerciseWorkshopCncEnglish(workshopCncEnglishPage);
    await workshopCncEnglishPage.close();
    const libraryPage = await browser.newPage({locale: 'it-IT', viewport: { width: 390, height: 844 } });
    libraryPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(libraryPage);
    await libraryPage.goto(studioUrl.href);
    await waitUntilReady(libraryPage);
    await exerciseComponentLibrary(libraryPage);
    await libraryPage.close();

    const tireLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    tireLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(tireLibraryPage);
    await tireLibraryPage.goto(studioUrl.href);
    await waitUntilReady(tireLibraryPage);
    await exerciseTireLibrary(tireLibraryPage);
    await tireLibraryPage.close();
    const rimLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    rimLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(rimLibraryPage);
    await rimLibraryPage.goto(studioUrl.href);
    await waitUntilReady(rimLibraryPage);
    await exerciseRimLibrary(rimLibraryPage);
    await rimLibraryPage.close();
    const hubLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    hubLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(hubLibraryPage);
    await hubLibraryPage.goto(studioUrl.href);
    await waitUntilReady(hubLibraryPage);
    await exerciseHubLibrary(hubLibraryPage);
    await hubLibraryPage.close();
    const libraryEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    libraryEnglish.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(libraryEnglish);
    await libraryEnglish.goto(studioUrl.href);
    await waitUntilReady(libraryEnglish);
    await exerciseComponentLibraryEnglish(libraryEnglish);
    await libraryEnglish.close();
    const frontDerailleurLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    frontDerailleurLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(frontDerailleurLibraryPage);
    await frontDerailleurLibraryPage.goto(studioUrl.href);
    await waitUntilReady(frontDerailleurLibraryPage);
    await exerciseFrontDerailleurLibrary(frontDerailleurLibraryPage, true);
    await frontDerailleurLibraryPage.close();
    const derailleurLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    derailleurLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(derailleurLibraryPage);
    await derailleurLibraryPage.goto(studioUrl.href);
    await waitUntilReady(derailleurLibraryPage);
    await exerciseRearDerailleurLibrary(derailleurLibraryPage);
    await derailleurLibraryPage.close();
    const pannierMissingRackPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    pannierMissingRackPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(pannierMissingRackPage);
    await pannierMissingRackPage.goto(studioUrl.href);
    await waitUntilReady(pannierMissingRackPage);
    await exercisePannierLibrary(pannierMissingRackPage,true);
    await pannierMissingRackPage.close();
    const pannierLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    pannierLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(pannierLibraryPage);
    await pannierLibraryPage.goto(studioUrl.href);
    await waitUntilReady(pannierLibraryPage);
    await exercisePannierLibrary(pannierLibraryPage);
    await pannierLibraryPage.close();
    const rimPadLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    rimPadLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(rimPadLibraryPage);
    await rimPadLibraryPage.goto(studioUrl.href);
    await waitUntilReady(rimPadLibraryPage);
    await exerciseRimPadLibrary(rimPadLibraryPage);
    await rimPadLibraryPage.close();
    const rackLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    rackLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(rackLibraryPage);
    await rackLibraryPage.goto(studioUrl.href);
    await waitUntilReady(rackLibraryPage);
    await exerciseRackLibrary(rackLibraryPage);
    await rackLibraryPage.close();
    const fenderLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    fenderLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(fenderLibraryPage);
    await fenderLibraryPage.goto(studioUrl.href);
    await waitUntilReady(fenderLibraryPage);
    await exerciseFenderLibrary(fenderLibraryPage);
    await fenderLibraryPage.close();
    const pumpLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    pumpLibraryPage.on('pageerror',error=>pageErrors.push(error.message));
    await observePreview(pumpLibraryPage);
    await pumpLibraryPage.goto(studioUrl.href);
    await waitUntilReady(pumpLibraryPage);
    await exercisePumpLibrary(pumpLibraryPage);
    await pumpLibraryPage.close();
    const discLibraryPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    discLibraryPage.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(discLibraryPage);
    await discLibraryPage.goto(studioUrl.href);
    await waitUntilReady(discLibraryPage);
    await exerciseDiscBrakeLibrary(discLibraryPage);
    await discLibraryPage.close();
    // Reflow proxy for a 1440×1000 window at 200% zoom; not a real browser zoom test.
    const discLibraryReflow = await browser.newPage({locale: 'it-IT', viewport:{width:720,height:500}, deviceScaleFactor:2});
    discLibraryReflow.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(discLibraryReflow);
    await discLibraryReflow.goto(studioUrl.href);
    await waitUntilReady(discLibraryReflow);
    await exerciseDiscBrakeLibrary(discLibraryReflow);
    await discLibraryReflow.close();
    const rearPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    rearPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(rearPage);
    await rearPage.goto(studioUrl.href);
    await waitUntilReady(rearPage);
    await exerciseRearTriangle(rearPage);
    await rearPage.close();
    const rearEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:1366,height:768}});
    rearEnglish.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(rearEnglish);
    await rearEnglish.goto(studioUrl.href);
    await waitUntilReady(rearEnglish);
    await exerciseRearTriangleEnglish(rearEnglish, 'desktop');
    await rearEnglish.close();
    const envelopePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    envelopePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(envelopePage);
    await envelopePage.goto(studioUrl.href);
    await waitUntilReady(envelopePage);
    await exerciseRearEnvelope(envelopePage);
    await envelopePage.close();

    const gapPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    gapPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(gapPage);
    await gapPage.goto(studioUrl.href);
    await waitUntilReady(gapPage);
    await exerciseRearWheelGap(gapPage);
    await gapPage.close();

    const axleSeatPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    axleSeatPage.on('pageerror',error => pageErrors.push(error.message));
    await observePreview(axleSeatPage);
    await axleSeatPage.goto(studioUrl.href);
    await waitUntilReady(axleSeatPage);
    await exerciseAxleSeatControl(axleSeatPage);
    await axleSeatPage.close();

    const seatingPositionPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    seatingPositionPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(seatingPositionPage);
    await seatingPositionPage.goto(studioUrl.href);
    await waitUntilReady(seatingPositionPage);
    await exerciseSeatingPosition(seatingPositionPage);
    await seatingPositionPage.close();

    const independentSeatFitPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    independentSeatFitPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(independentSeatFitPage);
    await independentSeatFitPage.goto(studioUrl.href);
    await waitUntilReady(independentSeatFitPage);
    await exerciseIndependentSeatFit(independentSeatFitPage);
    await independentSeatFitPage.close();

    const pedalFitPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    pedalFitPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(pedalFitPage);
    await pedalFitPage.goto(studioUrl.href);
    await waitUntilReady(pedalFitPage);
    await exercisePedalFit(pedalFitPage);
    await pedalFitPage.close();

    const steeringPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    steeringPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(steeringPage);
    await steeringPage.goto(studioUrl.href);
    await waitUntilReady(steeringPage);
    await exerciseSteering(steeringPage);
    await steeringPage.close();
    const mountedSteeringMobile = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    mountedSteeringMobile.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(mountedSteeringMobile);
    await mountedSteeringMobile.goto(studioUrl.href);
    await waitUntilReady(mountedSteeringMobile);
    await exerciseMountedSteering(mountedSteeringMobile, {capture:'mobile'});
    await mountedSteeringMobile.close();
    const mountedSteeringEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:1366,height:768}});
    mountedSteeringEnglish.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(mountedSteeringEnglish);
    await mountedSteeringEnglish.goto(studioUrl.href);
    await waitUntilReady(mountedSteeringEnglish);
    await exerciseMountedSteering(mountedSteeringEnglish, {english:true, capture:'desktop'});
    await mountedSteeringEnglish.close();

    const importPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    importPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(importPage);
    await importPage.goto(studioUrl.href);
    await waitUntilReady(importPage);
    await exerciseBcadImport(importPage);
    await importPage.close();
    for (const viewport of [{width:390,height:844}, {width:720,height:500}]) {
      const importEnglish = await browser.newPage({locale: 'it-IT', viewport});
      importEnglish.on('pageerror', error => pageErrors.push(error.message));
      await observePreview(importEnglish);
      await importEnglish.goto(studioUrl.href);
      await waitUntilReady(importEnglish);
      await exerciseImportEnglish(importEnglish);
      await importEnglish.close();
    }


    const pannierPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    pannierPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(pannierPage);
    await pannierPage.goto(studioUrl.href);
    await waitUntilReady(pannierPage);
    await exercisePanniers(pannierPage);
    await pannierPage.close();

    const massSupportPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    massSupportPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(massSupportPage);
    await massSupportPage.goto(studioUrl.href);
    await waitUntilReady(massSupportPage);
    await exerciseMassSupport(massSupportPage);
    await massSupportPage.close();
    const massSupportEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    massSupportEnglishPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(massSupportEnglishPage);
    await massSupportEnglishPage.goto(studioUrl.href);
    await waitUntilReady(massSupportEnglishPage);
    await exerciseMassSupportEnglish(massSupportEnglishPage);
    await massSupportEnglishPage.close();

    const cargoPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    cargoPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(cargoPage);
    await cargoPage.goto(studioUrl.href);
    await waitUntilReady(cargoPage);
    await exerciseCargo(cargoPage);
    await cargoPage.close();
    const cargoEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:720,height:500}});
    cargoEnglish.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cargoEnglish);
    await cargoEnglish.goto(studioUrl.href);
    await waitUntilReady(cargoEnglish);
    await exerciseCargoEnglish(cargoEnglish, 'reflow');
    await cargoEnglish.close();

    const cablePage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    cablePage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(cablePage);
    await cablePage.goto(studioUrl.href);
    await waitUntilReady(cablePage);
    await exerciseCables(cablePage);
    await exerciseCableSteering(cablePage);
    await cablePage.close();
    const cableBottlePage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    cableBottlePage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cableBottlePage);
    await cableBottlePage.goto(studioUrl.href);
    await waitUntilReady(cableBottlePage);
    await exerciseCableBottleClearance(cableBottlePage);
    await cableBottlePage.close();
    const cableEnglish = await browser.newPage({locale: 'it-IT', viewport:{width:720,height:500}});
    cableEnglish.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(cableEnglish);
    await cableEnglish.goto(studioUrl.href);
    await waitUntilReady(cableEnglish);
    await exerciseCablesEnglish(cableEnglish, 'reflow');
    await cableEnglish.close();

    const rackPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    rackPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(rackPage);
    await rackPage.goto(studioUrl.href);
    await waitUntilReady(rackPage);
    await exerciseRack(rackPage);
    await rackPage.close();

    const pumpPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    pumpPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(pumpPage);
    await pumpPage.goto(studioUrl.href);
    await waitUntilReady(pumpPage);
    await exercisePump(pumpPage);
    await pumpPage.close();

    const fendersPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    fendersPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(fendersPage);
    await fendersPage.goto(studioUrl.href);
    await waitUntilReady(fendersPage);
    await exerciseFenders(fendersPage);
    await fendersPage.close();

    const accessoriesPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    accessoriesPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(accessoriesPage);
    await accessoriesPage.goto(studioUrl.href);
    await waitUntilReady(accessoriesPage);
    await exerciseAccessories(accessoriesPage);
    await accessoriesPage.close();
    const bossAccessPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    bossAccessPage.on('pageerror', error => pageErrors.push(error.message));
    await observePreview(bossAccessPage);
    await bossAccessPage.goto(studioUrl.href);
    await waitUntilReady(bossAccessPage);
    await exerciseBossAccess(bossAccessPage);
    await bossAccessPage.close();
    const accessoriesEnglishPage = await browser.newPage({locale: 'it-IT', viewport:{width:390,height:844}});
    accessoriesEnglishPage.on('pageerror', error=>pageErrors.push(error.message));
    await observePreview(accessoriesEnglishPage);
    await accessoriesEnglishPage.goto(studioUrl.href);
    await waitUntilReady(accessoriesEnglishPage);
    await exerciseAccessoriesEnglish(accessoriesEnglishPage);
    await accessoriesEnglishPage.close();

    const leanPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    leanPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(leanPage);
    await leanPage.goto(studioUrl.href);
    await waitUntilReady(leanPage);
    await exerciseLean(leanPage);
    await leanPage.close();

    const sizingPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    sizingPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(sizingPage);
    await sizingPage.goto(studioUrl.href);
    await waitUntilReady(sizingPage);
    await exerciseDriveSizing(sizingPage);
    await sizingPage.close();

    const derailleurPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    derailleurPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(derailleurPage);
    await derailleurPage.goto(studioUrl.href);
    await waitUntilReady(derailleurPage);
    await exerciseRearDerailleur(derailleurPage);
    await derailleurPage.close();

    const frontDerailleurPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    frontDerailleurPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(frontDerailleurPage);
    await frontDerailleurPage.goto(studioUrl.href);
    await waitUntilReady(frontDerailleurPage);
    await exerciseFrontDerailleur(frontDerailleurPage);
    await frontDerailleurPage.close();

    const brakePage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    brakePage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(brakePage);
    await brakePage.goto(studioUrl.href);
    await waitUntilReady(brakePage);
    await exerciseDiscBrakes(brakePage);
    await brakePage.close();

    const rimBrakePage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    rimBrakePage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(rimBrakePage);
    await rimBrakePage.goto(studioUrl.href);
    await waitUntilReady(rimBrakePage);
    await exerciseRimBrakes(rimBrakePage);
    await rimBrakePage.close();

    const barPage = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    barPage.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(barPage);
    await barPage.goto(studioUrl.href);
    await waitUntilReady(barPage);
    await exerciseHandlebarPosition(barPage);
    await barPage.close();

    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 390, 844], ['zoom200', 720, 500]]) {
      const launcherPage = await browser.newPage({locale: 'it-IT', viewport: {width, height}});
      launcherPage.on('pageerror', (error) => pageErrors.push(error.message));
      await observePreview(launcherPage);
      await launcherPage.goto(studioUrl.href);
      await waitUntilReady(launcherPage);
      await exerciseLaunchers(launcherPage, label);
      await launcherPage.close();
    }

    for (const [label, width, height] of [['desktop', 1366, 768], ['mobile', 390, 844], ['zoom200', 720, 500]]) {
      for (const exercise of [exercisePanelBounds, exerciseRiderPanel, exercisePanelDrag, exercisePalettes]) {
        const boundsPage = await browser.newPage({locale: 'it-IT', viewport: {width, height}});
        boundsPage.on('pageerror', (error) => pageErrors.push(error.message));
        await observePreview(boundsPage);
        await boundsPage.goto(studioUrl.href);
        await waitUntilReady(boundsPage);
        await exercise(boundsPage, label);
        await boundsPage.close();
      }
    }

    // At 200% zoom, a 1440×1000 window has roughly this CSS layout area.
    const zoomProxy = await browser.newPage({locale: 'it-IT', viewport: { width: 720, height: 500 }, deviceScaleFactor: 2 });
    zoomProxy.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(zoomProxy);
    await zoomProxy.goto(studioUrl.href);
    await waitUntilReady(zoomProxy);
    await assertNoHorizontalOverflow(zoomProxy);
    await openPanel(zoomProxy, 'panel-project', 'Enter');
    assert.equal(await zoomProxy.locator('#field-name').isEditable(), true);
    await openPanel(zoomProxy, 'panel-geometry', 'Enter');
    await exerciseHistoryAndGround(zoomProxy);
    await openPanel(zoomProxy, 'panel-cockpit', 'Enter');
    await editAndReadPreview(zoomProxy, () => zoomProxy.locator('#attach-front-end').press('Enter'));
    await exerciseForkSuspension(zoomProxy);
    await assertNoHorizontalOverflow(zoomProxy);
    await zoomProxy.close();
    assert.deepEqual(pageErrors, []);
    assert.deepEqual(serverCalculations, [], 'Ordinary edits must not call server solve endpoints');
    console.log('Studio UX smoke passed on desktop, 390 px mobile, and a 720 px reflow proxy.');
  } finally {
    await browser.close();
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
