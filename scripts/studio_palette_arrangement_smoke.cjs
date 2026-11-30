#!/usr/bin/env node
// #158: A panel lock explains movement and resizing. Layout reset commits with Preferences.
const assert = require('node:assert/strict');
const {run, report, panel, header} = require('./studio_palette_smoke_support.cjs');

const key = 'bikecraft.paletteLayout';
const savedLayout = page => page.evaluate(key => JSON.parse(localStorage.getItem(key))?.panels, key);
const openPreferences = page => page.locator('#open-preferences').press('Enter');

async function drag(page, x, y, dx, dy) {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, {steps: 6});
  await page.mouse.up();
}

async function customize(page, fork, shot) {
  const title = header(fork);
  const pin = fork.locator('.palette-pin');
  const edge = fork.locator('.palette-resize[data-edge="e"]');
  const tip = page.locator('#palette-tip:visible');
  const auto = await fork.boundingBox();
  const head = await title.boundingBox();
  await drag(page, head.x + 100, head.y + head.height / 2, 72, -20);
  assert.notEqual((await fork.boundingBox()).x, auto.x);
  await shot('02-moved');
  const east = await edge.boundingBox();
  await drag(page, east.x + east.width / 2, east.y + east.height / 2, 40, 0);
  const custom = await fork.boundingBox();
  assert.ok(custom.width > auto.width);
  await shot('03-resized');
  await title.focus();
  await page.keyboard.press('Tab');
  assert.equal(await pin.evaluate(el => el === document.activeElement), true);
  const lockCopy = await pin.getAttribute('title');
  assert.ok(lockCopy && await pin.getAttribute('aria-label'));
  assert.equal(await tip.innerText(), lockCopy);
  if (await page.locator('html').getAttribute('lang') === 'en') assert.match(lockCopy, /Lock movement and resizing/i);
  await shot('04-lock-explained');
  await page.keyboard.press('Space');
  const unlockCopy = await pin.getAttribute('title');
  assert.notEqual(unlockCopy, lockCopy);
  assert.equal(await tip.innerText(), unlockCopy);
  assert.equal(await pin.getAttribute('aria-pressed'), 'true');
  await shot('05-unlock-explained');
  await title.press('Alt+ArrowRight');
  const lockedHead = await title.boundingBox();
  await drag(page, lockedHead.x + 100, lockedHead.y + lockedHead.height / 2, 64, 18);
  assert.equal(await edge.isVisible(), false);
  assert.deepEqual(await fork.boundingBox(), custom);
  await shot('06-locked');
  await pin.press('Enter');
  assert.equal(await edge.isVisible(), true);
  await edge.press('ArrowRight');
  assert.ok((await fork.boundingBox()).width > custom.width);
  await shot('07-unlocked-and-resized');
  await pin.press('Space');
  await shot('08-locked-custom-size');
  return auto;
}

async function exercise(page, layout, shot) {
  const fork = panel(page, 'fork');
  const openIds = () => page.locator('.inspector-section[open]').evaluateAll(list => list.map(el => el.id));
  const pin = fork.locator('.palette-pin');
  const reset = page.locator('#reset-palette-layout');
  const desktop = layout === 'desktop';
  let auto;
  if (desktop) {
    await header(fork).press('Enter');
    await shot('01-automatic-fork');
    auto = await customize(page, fork, shot);
  } else {
    // Simulate arriving with a desktop layout saved by this browser.
    await page.evaluate(key => localStorage.setItem(key, JSON.stringify({
      panels:{'panel-fork':{x:100,y:80,width:480,height:440,pinned:true,manual:true}},
    })), key);
    await page.reload();
    await page.locator('#save:enabled').waitFor();
    await page.locator('#panel-chooser').selectOption('panel-fork');
    assert.equal(await pin.isVisible(), false);
    await shot('01-narrow-fork');
  }
  const saved = await savedLayout(page);
  const before = await fork.boundingBox();
  assert.ok(saved['panel-fork'].pinned);
  await openPreferences(page);
  await shot('09-preferences');
  assert.equal(await reset.isChecked(), false);
  assert.ok(await page.locator('#reset-palette-layout-help').innerText());
  await reset.press('Space');
  assert.equal(await reset.isChecked(), true);
  await shot('10-reset-staged');
  assert.deepEqual(await savedLayout(page), saved);
  if (desktop) assert.deepEqual(await fork.boundingBox(), before);
  await page.locator('#preferences-close').press('Enter');
  assert.deepEqual(await savedLayout(page), saved);
  assert.deepEqual(await openIds(), ['panel-fork']);
  if (desktop) assert.deepEqual(await fork.boundingBox(), before);
  await shot('11-cancel-kept-layout');

  await openPreferences(page);
  assert.equal(await reset.isChecked(), false);
  await reset.press('Space');
  await reset.press('Escape');
  assert.equal(await page.locator('#preferences-dialog').isVisible(), false);
  assert.deepEqual(await savedLayout(page), saved);
  await shot('12-escape-kept-layout');

  await openPreferences(page);
  await reset.press('Space');
  await page.locator('#preferences-sheet > summary').press('Enter');
  const dpi = page.locator('#preferences-dpi');
  await dpi.fill('71');
  await page.locator('#preferences-save').press('Enter');
  assert.equal(await page.locator('#preferences-dialog').isVisible(), true);
  assert.deepEqual(await savedLayout(page), saved);
  await shot('13-invalid-draft-kept-layout');
  await dpi.fill('96');
  await page.locator('#preferences-save').press('Enter');
  assert.equal(await page.locator('#preferences-dialog').isVisible(), false);
  assert.deepEqual(await savedLayout(page), {});
  assert.deepEqual(await openIds(), ['panel-fork']);
  assert.equal(await pin.getAttribute('aria-pressed'), 'false');
  if (desktop) assert.deepEqual(await fork.boundingBox(), auto);
  await shot('14-saved-reset');
}

run('158', exercise).catch(report);
