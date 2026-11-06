#!/usr/bin/env node
// Run against a local Studio server with Playwright available in NODE_PATH.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');

const studioUrl = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const panelIds = ['panel-geometry', 'panel-tubes', 'panel-wheels', 'panel-cockpit', 'panel-project'];
const selector = '.inspector-section[name="inspector"]';

function waitUntilReady(page) {
  return page.waitForFunction(() => !document.querySelector('#save').disabled);
}

async function editAndReadPreview(page, edit) {
  const url = new URL('/api/preview', studioUrl).href;
  const responsePromise = page.waitForResponse((response) => (
    response.url() === url && response.request().method() === 'POST'
  ));
  await edit();
  const response = await responsePromise;
  assert.equal(response.ok(), true, await response.text());
  await waitUntilReady(page);
  return response.json();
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

async function run() {
  await fs.mkdir(artifacts, { recursive: true });
  const browser = await chromium.launch({ channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium' });
  const pageErrors = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    page.on('pageerror', (error) => pageErrors.push(error.message));
    await page.goto(studioUrl.href);
    await waitUntilReady(page);
    await assertOpenPanel(page, 'panel-geometry');

    await page.locator('#new').click();
    await page.locator('#new-name').fill('Prova Studio');
    await page.locator('#new-preset').selectOption('road');
    await page.locator('#create-project').click();
    await page.locator('#new-project').waitFor({ state: 'hidden' });
    await waitUntilReady(page);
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

    // Hold the preview request until the user switches sections, then let the server reject it.
    let releasePreview;
    const waitForSwitch = new Promise((resolve) => { releasePreview = resolve; });
    const previewUrl = new URL('/api/preview', studioUrl).href;
    await page.route(previewUrl, async (route) => {
      await waitForSwitch;
      await route.continue();
    }, { times: 1 });
    const previousDrawing = await page.locator('#drawing svg').evaluate((svg) => svg.outerHTML);
    const stemLength = page.locator('#front-end-stem_length_mm');
    try {
      await stemLength.fill('1');
      await openPanel(page, 'panel-project');
      assert.equal(await stemLength.isVisible(), false);
    } finally {
      releasePreview();
    }
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await assertOpenPanel(page, 'panel-cockpit');
    assert.equal(await page.locator('#save').isDisabled(), true);
    assert.equal(await page.locator('#drawing svg').evaluate((svg) => svg.outerHTML), previousDrawing);
    await stemLength.fill('');
    await page.locator('#front-end-stem_length_mm[aria-invalid="true"]').waitFor();
    await page.locator('#restore-geometry').click();
    await waitUntilReady(page);
    assert.equal(await stemLength.inputValue(), '95');
    assert.equal(await stemLength.getAttribute('aria-invalid'), null);

    const downloadPromise = page.waitForEvent('download');
    await page.locator('#save').click();
    const download = await downloadPromise;
    const bytes = await fs.readFile(await download.path());
    const saved = JSON.parse(bytes);
    assert.equal(saved.frame.constraints.mode, 'effective_top_tube_stack');
    assert.equal(saved.front_end.stem_length_mm, 95);
    assert.equal(saved.frame.geometry.reach, pilot.controls.reach);
    assert.equal(saved.frame.geometry.stack, pilot.controls.stack);
    const upload = { name: download.suggestedFilename(), mimeType: 'application/json', buffer: bytes };
    await page.locator('#file').setInputFiles(upload);
    await waitUntilReady(page);
    await assertOpenPanel(page, 'panel-geometry');
    assert.equal(await ett.isVisible(), true);
    assert.equal(await ett.inputValue(), displayedEtt);
    await assertNoHorizontalOverflow(page);
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({ path: path.join(artifacts, 'bikecraft-ux-desktop.png') });

    const mobile = await browser.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 1 });
    mobile.on('pageerror', (error) => pageErrors.push(error.message));
    await mobile.goto(studioUrl.href);
    await waitUntilReady(mobile);
    await mobile.locator('#file').setInputFiles(upload);
    await waitUntilReady(mobile);
    await assertOpenPanel(mobile, 'panel-geometry');
    await assertNoHorizontalOverflow(mobile);
    await mobile.locator('#panel-geometry > summary').scrollIntoViewIfNeeded();
    await mobile.screenshot({ path: path.join(artifacts, 'bikecraft-ux-mobile.png') });

    // At 200% zoom, a 1440×1000 window has roughly this CSS layout area.
    const zoomProxy = await browser.newPage({ viewport: { width: 720, height: 500 }, deviceScaleFactor: 2 });
    zoomProxy.on('pageerror', (error) => pageErrors.push(error.message));
    await zoomProxy.goto(studioUrl.href);
    await waitUntilReady(zoomProxy);
    await assertNoHorizontalOverflow(zoomProxy);
    await openPanel(zoomProxy, 'panel-project', 'Enter');
    assert.equal(await zoomProxy.locator('#field-name').isEditable(), true);
    assert.deepEqual(pageErrors, []);
    console.log('Studio UX smoke passed on desktop, 390 px mobile, and a 720 px reflow proxy.');
  } finally {
    await browser.close();
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
