#!/usr/bin/env node
// Run against a local Studio server with Playwright available in NODE_PATH.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const panelIds = ['panel-geometry', 'panel-tubes', 'panel-wheels', 'panel-cockpit', 'panel-seating', 'panel-project'];
const selector = '.inspector-section[name="inspector"]';

function waitUntilReady(page) {
  return page.waitForFunction(() => !document.querySelector('#save').disabled);
}

const serverCalculations = [];
async function observePreview(page) {
    await page.addInitScript(() => {
      window.__previewSequence = 0;
      document.addEventListener('bikecraft:preview', ({detail}) => {
        window.__lastPreview = detail;
        window.__previewSequence++;
      });
      const NativeWorker = window.Worker;
      const held = [];
      window.__releaseCore = () => held.splice(0).forEach((deliver) => deliver());
      window.Worker = class extends NativeWorker {
        addEventListener(type, listener, options) {
          if (type !== 'message') return super.addEventListener(type, listener, options);
          super.addEventListener(type, (event) => {
            const deliver = () => listener.call(this, event);
            if (window.__holdCore) held.push(deliver); else deliver();
          }, options);
        }
      };
    });
    page.on('request', (request) => {
      if (/\/api\/(preview|new|front-end|seating)$/.test(request.url())) serverCalculations.push(request.url());
    });
}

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
  if (key) await summary.press(key);
  else await summary.click();
  await assertOpenPanel(page, panel);
}

async function assertOpenPanel(page, panel) {
  const open = await page.locator(`${selector}[open]`).evaluateAll((panels) => panels.map(({ id }) => id));
  assert.deepEqual(open, [panel]);
}

async function assertNoHorizontalOverflow(page) {
  const { width, viewport } = await page.evaluate(() => ({
    width: document.documentElement.scrollWidth,
    viewport: window.innerWidth,
  }));
  assert.equal(width, viewport);
}

async function assertLabeledIcons(page) {
  const labels = ['Nuovo', 'Apri JSON', 'Importa CSV', 'Salva JSON', 'Genera 3D', 'Laterale', 'Pianta carro', 'Pianta cockpit', 'Esporta SVG'];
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

async function clickDrawingStroke(page, locator, point) {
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
  await page.locator('[data-select-front-end="handlebar"]').press('Enter');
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
  await assertOpenPanel(page, 'panel-cockpit');
  assert.equal(await page.locator('[data-select-front-end="handlebar"]').getAttribute('aria-pressed'), 'true');
}

async function exerciseSeating(page) {
  await editAndReadPreview(page, () => page.locator('[data-view="side"]').press('Space'));
  await openPanel(page, 'panel-seating', 'Enter');
  const attached = await editAndReadPreview(page, () => page.getByRole('button', { name: 'Aggiungi sella e reggisella' }).press('Enter'));
  const post = page.getByRole('button', { name: 'Reggisella', exact: true });
  const saddle = page.getByRole('button', { name: 'Sella', exact: true });
  const kind = page.getByLabel('Tipo di reggisella');
  const compression = page.getByLabel('Compressione (mm)', { exact: true });
  const sideSaddle = page.locator('#drawing [data-seating="saddle"] polygon');
  assert.equal(attached.document.seating.post_kind, 'rigid');
  assert.equal(await post.evaluate((button) => document.activeElement === button), true);
  assert.equal(await compression.isVisible(), false);
  assert.match(await page.locator('#seating-insertion-status').innerText(), /sconosciuta/);
  assert.equal(await page.locator('#panel-seating details[open]').count(), 0);
  assert.ok(attached.seating.metrics.saddle_height_mm > attached.seating.metrics.saddle_vertical_mm);

  const exposed = page.getByLabel('Lunghezza esposta (mm)', { exact: true });
  const higher = await editAndReadPreview(page, () => exposed.fill('230'));
  assert.ok(higher.seating.metrics.saddle_height_mm > attached.seating.metrics.saddle_height_mm);

  await openPanel(page, 'panel-project');
  await sideSaddle.click();
  await assertOpenPanel(page, 'panel-seating');
  assert.equal(await saddle.getAttribute('aria-pressed'), 'true');
  assert.equal(await page.locator('#drawing [data-seating="saddle"]').evaluate((element) => element.classList.contains('selected-seating')), true);
  const originalSaddle = await sideSaddle.getAttribute('points');
  const tilted = await editAndReadPreview(page, () => page.getByLabel('Inclinazione (°)', { exact: true }).fill('-8'));
  assert.equal(tilted.document.seating.saddle_tilt_deg, -8);
  assert.notEqual(await sideSaddle.getAttribute('points'), originalSaddle);

  await post.press('Space');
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
  await assertOpenPanel(page, 'panel-seating');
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
  await openPanel(page, 'panel-seating', 'Enter');
  assert.equal(await kind.inputValue(), 'rigid');
  const freshDropper = await editAndReadPreview(page, () => kind.selectOption('dropper'));
  assert.equal(freshDropper.document.seating.dropper_travel_mm, 100);
  assert.equal(freshDropper.document.seating.dropper_compression_mm, 0);
  await editAndReadPreview(page, () => compression.fill('100'));
  await page.locator('#seating-post').scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-seating-desktop.png') });
  await editAndReadPreview(page, () => page.locator('[data-view="cockpit"]').press('Space'));
}

async function run() {
  await fs.mkdir(artifacts, { recursive: true });
  const browser = await chromium.launch({ channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium' });
  const pageErrors = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1366, height: 768 } });
    page.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(page);
    await page.goto(studioUrl.href);
    await waitUntilReady(page);
    await assertOpenPanel(page, 'panel-geometry');
    await assertLabeledIcons(page);
    await assertNoHorizontalOverflow(page);
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-controls-desktop.png') });
    await page.locator('#panel-geometry > summary').press('Space');
    assert.equal(await page.locator(`${selector}[open]`).count(), 0);
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-inspector-desktop.png') });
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
    const displayedEtt = await ett.inputValue();
    assert.match(displayedEtt, /^\d+(?:\.\d{1,3})?$/);
    assert.notEqual(Number(displayedEtt), pilot.controls.effective_top_tube);

    const headAngle = pilot.effective_geometry.head_angle + 0.5;
    const changedHead = await editAndReadPreview(page, () => page.locator('#field-head_angle').fill(String(headAngle)));
    assert.equal(changedHead.effective_geometry.head_angle, headAngle);
    assertExactPosition(changedHead, pilot);
    assert.equal(await ett.inputValue(), displayedEtt);

    await openPanel(page, 'panel-project');
    const name = 'Prova Studio con cockpit';
    const renamed = await editAndReadPreview(page, () => page.locator('#field-name').fill(name));
    assert.equal(renamed.effective_geometry.name, name);
    assertExactPosition(renamed, pilot);

    await openPanel(page, 'panel-cockpit');
    await page.locator('#attach-front-end').click();
    await waitUntilReady(page);
    await assertOpenPanel(page, 'panel-cockpit');
    assert.equal(await cockpitView.isEnabled(), true);
    const changedStem = await editAndReadPreview(page, () => page.locator('#front-end-stem_length_mm').fill('95'));
    assert.equal(changedStem.document.front_end.stem_length_mm, 95);
    assertExactPosition(changedStem, pilot);

    const frontTire = page.locator('[data-wheel="wheel.front"] [data-wheel-part="tire"] circle').first();
    await clickDrawingStroke(page, frontTire, 'circle');
    await assertOpenPanel(page, 'panel-wheels');
    assert.equal(await page.locator('[data-select-wheel="front"]').getAttribute('aria-pressed'), 'true');
    const stem = page.locator('[data-front-end="stem_extension"] polyline');
    await clickDrawingStroke(page, stem, 'line');
    await assertOpenPanel(page, 'panel-cockpit');
    assert.equal(await page.locator('[data-select-front-end="stem"]').getAttribute('aria-pressed'), 'true');
    assert.equal(await page.locator('#front-end-stem_length_mm').inputValue(), '95');

    // Delay the worker reply until the user closes the field's section.
    await page.evaluate(() => { window.__holdCore = true; });
    const previousDrawing = await page.locator('#drawing svg').evaluate((svg) => svg.outerHTML);
    const stemLength = page.locator('#front-end-stem_length_mm');
    try {
      await stemLength.fill('1');
      await openPanel(page, 'panel-project');
      assert.equal(await stemLength.isVisible(), false);
    } finally {
      await page.evaluate(() => { window.__holdCore = false; window.__releaseCore(); });
    }
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await assertOpenPanel(page, 'panel-cockpit');
    assert.equal(await page.locator('#save').isDisabled(), true);
    assert.equal((await page.locator('#drawing svg').evaluate((svg) => svg.outerHTML)).replace(/ aria-disabled="[^"]*"/g, ''), previousDrawing.replace(/ aria-disabled="[^"]*"/g, ''));
    assert.equal(await page.locator('#drawing [data-drag][aria-disabled="false"]').count(), 0);
    await stemLength.fill('');
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await page.locator('#restore-geometry').click();
    await waitUntilReady(page);
    assert.equal(await stemLength.inputValue(), '95');
    assert.equal(await stemLength.getAttribute('aria-invalid'), null);
    await exerciseHandlebar(page);
    await exerciseSeating(page);

    const downloadPromise = page.waitForEvent('download');
    await page.locator('#save').click();
    const download = await downloadPromise;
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
    assert.equal(saved.frame.geometry.reach, pilot.controls.reach);
    assert.equal(saved.frame.geometry.stack, pilot.controls.stack);
    const upload = { name: download.suggestedFilename(), mimeType: 'application/json', buffer: bytes };
    await page.locator('#file').setInputFiles(upload);
    await waitUntilReady(page);
    await assertOpenPanel(page, 'panel-geometry');
    assert.equal(await cockpitView.getAttribute('aria-pressed'), 'true');
    assert.equal(await ett.isVisible(), true);
    assert.equal(await ett.inputValue(), displayedEtt);
    await assertNoHorizontalOverflow(page);
    await openPanel(page, 'panel-seating', 'Enter');
    assert.equal(await page.getByLabel('Tipo di reggisella').inputValue(), 'dropper');
    assert.equal(await page.getByLabel('Compressione (mm)', { exact: true }).inputValue(), '100');
    await page.getByRole('button', { name: 'Sella', exact: true }).press('Space');
    assert.equal(await page.getByLabel('Inclinazione (°)', { exact: true }).inputValue(), '-8');
    await openPanel(page, 'panel-cockpit');
    await page.locator('[data-select-front-end="handlebar"]').press('Enter');
    assert.equal(await page.locator('#front-end-handlebar_kind').inputValue(), 'drop');
    assert.equal(await page.locator('#front-end-drop_flare_deg').inputValue(), '16');
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-desktop.png') });

    const standalone = { ...upload, buffer: Buffer.from(JSON.stringify(pilot.document)) };
    await page.locator('#file').setInputFiles(standalone);
    await waitUntilReady(page);
    assert.equal(await cockpitView.isDisabled(), true);
    assert.equal(await page.locator('[data-view="side"]').getAttribute('aria-pressed'), 'true');

    const mobile = await browser.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 1 });
    mobile.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(mobile);
    await mobile.goto(studioUrl.href);
    await waitUntilReady(mobile);
    await assertLabeledIcons(mobile);
    const viewRows = await mobile.locator('[data-view]').evaluateAll((buttons) =>
      new Set(buttons.map((button) => button.getBoundingClientRect().top)).size);
    assert.equal(viewRows, 1, 'The three labeled views fit on one row at 390 CSS px');
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-controls-mobile.png') });
    await mobile.locator('#file').setInputFiles(upload);
    await waitUntilReady(mobile);
    await assertOpenPanel(mobile, 'panel-geometry');
    await openPanel(mobile, 'panel-seating', 'Enter');
    const mobilePostKind = mobile.getByLabel('Tipo di reggisella');
    const mobilePost = mobile.getByRole('button', { name: 'Reggisella', exact: true });
    await mobilePost.press('Space');
    await mobile.keyboard.press('Tab');
    assert.equal(await mobile.getByRole('button', { name: 'Sella', exact: true }).evaluate((button) => button === document.activeElement), true);
    await mobile.keyboard.press('Tab');
    assert.equal(await mobilePostKind.evaluate((select) => select === document.activeElement), true);
    assert.equal(await mobile.getByLabel('Compressione (mm)', { exact: true }).inputValue(), '100');
    await assertNoHorizontalOverflow(mobile);
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-seating-mobile.png') });
    await editAndReadPreview(mobile, () => mobile.locator('[data-view="cockpit"]').press('Space'));
    await openPanel(mobile, 'panel-cockpit', 'Enter');
    await mobile.locator('[data-select-front-end="handlebar"]').press('Enter');
    await assertNoHorizontalOverflow(mobile);
    await mobile.locator('#front-end-handlebar_kind').scrollIntoViewIfNeeded();
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-mobile.png') });

    // At 200% zoom, a 1440×1000 window has roughly this CSS layout area.
    const zoomProxy = await browser.newPage({ viewport: { width: 720, height: 500 }, deviceScaleFactor: 2 });
    zoomProxy.on('pageerror', (error) => pageErrors.push(error.message));
    await observePreview(zoomProxy);
    await zoomProxy.goto(studioUrl.href);
    await waitUntilReady(zoomProxy);
    await assertNoHorizontalOverflow(zoomProxy);
    await openPanel(zoomProxy, 'panel-project', 'Enter');
    assert.equal(await zoomProxy.locator('#field-name').isEditable(), true);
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
