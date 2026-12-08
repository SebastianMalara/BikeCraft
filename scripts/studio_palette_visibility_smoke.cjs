#!/usr/bin/env node
// #157: Edit the design while its affected geometry is visible on desktop.
// On a narrow viewport, expose the drawing and return to the same live edit.
const assert = require('node:assert/strict');
const {run, report, panel, header} = require('./studio_palette_smoke_support.cjs');

const geometryPart = (page, id) => page.locator(`#drawing :is([data-tube="${id}"],[data-view-part="${id}"])`).first();
async function increase(field, key) {
  const page = field.page();
  const original = await page.evaluate(key => window.paletteSmokeDocument.geometry[key], key);
  await field.press('ControlOrMeta+a');
  await field.pressSequentially(String(Math.ceil(original) + 1));
  await page.waitForFunction(({key, original}) => window.paletteSmokeDocument.geometry[key] > original, {key, original});
}
const liesOutside = (datum, palette) => datum.x >= palette.x + palette.width
  || datum.x + datum.width <= palette.x || datum.y + datum.height <= palette.y;

async function desktop(page, shot) {
  const geo = panel(page, 'geometry');
  const fork = panel(page, 'fork');
  const head = geometryPart(page, 'head_tube');
  const bb = geometryPart(page, 'bb_shell');
  await shot('01-frame');
  await header(geo).press('Enter');
  await shot('02-primary');
  assert.equal(await geo.getAttribute('data-panel-layout'), 'tall');
  const angle = page.locator('#field-head_angle');
  await increase(angle, 'head_angle');
  assert.ok(liesOutside(await head.boundingBox(), await geo.boundingBox()));
  assert.ok(liesOutside(await bb.boundingBox(), await geo.boundingBox()));
  await shot('03-edit-head-angle');
  const headset = panel(page, 'headset');
  await header(headset).press('Enter');
  await shot('04-headset');
  await header(fork).press('Enter');
  await shot('05-fork');
  const box = await fork.boundingBox();
  assert.ok(box.width <= 400 && liesOutside(await head.boundingBox(), box));
  await page.locator('#field-fork_offset').focus();
  assert.equal(await page.locator('#field-fork_offset').evaluate(el => el === document.activeElement), true);
  const right = fork.locator('.palette-resize[data-edge="e"]');
  for (let i = 0; i < 7; i++) await right.press('Shift+ArrowRight');
  const viewport = page.viewportSize();
  const resized = await fork.boundingBox();
  assert.ok(resized.width > box.width);
  assert.ok(resized.x >= 0 && resized.x + resized.width <= viewport.width + 1);
  assert.equal(await fork.getAttribute('data-panel-layout'), viewport.width >= 900 ? 'wide' : 'tall');
  await shot('06-resized-fork');
}

async function narrow(page, layout, shot) {
  const geo = panel(page, 'geometry');
  const content = geo.locator('.section-content');
  const peek = geo.locator('.palette-peek');
  const bb = geometryPart(page, 'bb_shell');
  await shot('01-frame');
  await page.locator('#panel-chooser').selectOption('panel-geometry');
  await shot('02-primary');
  const reach = page.locator('#field-reach');
  await increase(reach, 'reach');
  const field = page.locator('#field-bb_drop');
  await field.scrollIntoViewIfNeeded();
  await field.focus();
  const scroll = await content.evaluate(el => el.scrollTop);
  const value = await field.inputValue();
  const editedReach = await reach.inputValue();
  assert.ok(scroll > 0);
  assert.equal(await peek.getAttribute('aria-expanded'), 'true');
  const showLabel = await peek.innerText();
  await shot('03-scrolled-edit');
  if (layout === 'mobile') await peek.tap();
  else await peek.press('Space');
  assert.equal(await peek.getAttribute('aria-expanded'), 'false');
  assert.notEqual(await peek.innerText(), showLabel);
  assert.equal(await content.isVisible(), false);
  assert.ok(await geo.evaluate(el => el.open));
  const datum = await bb.boundingBox();
  const sheet = await geo.boundingBox();
  assert.ok(datum.y >= 0 && datum.y + datum.height <= sheet.y, JSON.stringify({datum,sheet}));
  await shot('04-drawing-revealed');
  await peek.press('Enter');
  assert.equal(await peek.getAttribute('aria-expanded'), 'true');
  assert.equal(await content.evaluate(el => el.scrollTop), scroll);
  assert.equal(await field.inputValue(), value);
  assert.equal(await reach.inputValue(), editedReach);
  assert.equal(await field.evaluate(el => el === document.activeElement), true);
  await shot('05-edit-restored');
}

run('157', (page, layout, shot) => layout === 'desktop' ? desktop(page, shot) : narrow(page, layout, shot)).catch(report);
