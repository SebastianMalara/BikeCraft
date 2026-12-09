#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const {addDefaultDrivetrain, clickDrawingPart} = require('./studio_smoke_input.cjs');

const fixture = path.resolve(__dirname, '../examples/mixte-mounted-assembly-study.json');
const cards = [
  ['wheels', 'wheel-rear-rim_bsd_mm', 'wheel.rear'],
  ['brakes', 'brake-front-rotor_diameter_mm', 'brake:front'],
  ['drivetrain', 'drivetrain-crank_length_mm', 'pedals'],
  ['seating', 'seating-saddle_fore_aft_mm', 'saddle'],
  ['seatpost', 'seating-exposed_length_mm', 'post'],
  ['fork', 'field-fork_offset', 'fork'],
  ['headset', 'field-lower_headset_stack', 'headset'],
  ['stem', 'front-end-stem_length_mm', 'stem'],
  ['cockpit', 'front-end-handlebar_width_mm', 'handlebar'],
];
module.exports = {fixture, cards};

async function exercise(browser, width, height, directory) {
  const page = await browser.newPage({locale:'it-IT', viewport:{width,height}, deviceScaleFactor:Math.ceil(Math.max(1650/width,962/height))});
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('dialog', dialog => dialog.accept());
  await page.addInitScript(() => {
    window.mountedSequence = 0;
    document.addEventListener('bikecraft:preview', event => {
      window.mountedDocument = event.detail.document;
      window.mountedSequence++;
    });
  });
  let sequence = 0;
  const picture = async name => {
    await page.screenshot({path:path.join(directory, width + '-' + String(++sequence).padStart(3,'0') + '-' + name + '.png')});
  };
  const edit = async (action, name) => {
    const before = await page.evaluate(() => window.mountedSequence);
    await action();
    await page.waitForFunction(n => window.mountedSequence > n && !document.querySelector('#save').disabled, before);
    await picture(name);
  };
  const front = id => page.locator('#panel-' + id + '.palette-front[open]');
  const close = async () => {
    const card = page.locator('.inspector-section.palette-front[open]');
    if (await card.count()) {
      await card.locator(':scope > summary').press('Enter');
      await card.waitFor({state:'hidden'});
      await picture('closed');
    }
  };
  const open = async id => {
    await close();
    await page.locator('#panel-' + id + ' > summary').press('Enter');
    await front(id).waitFor();
    await picture(id);
  };
  const checkAlphabet = async root => {
    const rows = await root.locator('input').evaluateAll(inputs => inputs.flatMap(input => {
      const badge = input.labels[0]?.querySelector('.measure-letter');
      if (!badge || input.disabled || input.closest('[hidden]')) return [];
      const marks = [...input.closest('.dimension-card').querySelectorAll('[data-for]')]
        .filter(mark => mark.dataset.for === input.id);
      return [{id:input.id, letter:badge.textContent, marks:marks.map(mark => mark.querySelector('text').textContent)}];
    }));
    for (const [i, {id, letter, marks}] of rows.entries()) {
      const expected = String.fromCharCode(65 + i % 26);
      assert.equal(letter, (i < 26 ? '' : 'A') + expected, id);
      assert.ok(marks.length && marks.every(mark => mark === letter), id);
    }
    assert.ok(rows.length);
  };
  const check = async (id, field) => {
    const input = page.locator('#' + field);
    const mark = front(id).locator(`[data-for="${field}"]:visible`);
    await checkAlphabet(id === 'brakes' ? input.locator('xpath=ancestor::details[@id="brake-front" or @id="brake-rear"]') : front(id));
    await mark.press('Enter');
    assert.ok(await input.evaluate(node => node === document.activeElement));
    await picture(field + '-focus');
    await input.hover();
    assert.ok(await mark.evaluate(node => node.classList.contains('measure-active')));
    const letter = await input.evaluate(node => node.labels[0].querySelector('.measure-letter').textContent);
    assert.equal(await mark.locator('text').textContent(), letter);
    assert.match(letter, /^[A-Z]+$/);
    const box = await front(id).boundingBox();
    const layout = await front(id).getAttribute('data-panel-layout');
    const expectWide = width >= 900 && !['wheels', 'seatpost', 'headset', 'stem', 'fork', 'drivetrain'].includes(id);
    assert.equal(layout, expectWide ? 'wide' : 'tall', id + ' layout');
    const wideWidth = expectWide || (id === 'drivetrain' && width >= 761);
    assert.ok(wideWidth ? box.width > 420 && box.x >= 0 && box.x + box.width <= width + 1 : box.width <= 420, id + ' width');
    if (id === 'drivetrain' && width === 844) {
      assert.ok(Math.abs(box.width - (width - 16)) < 1, 'Installed gearing uses the available landscape width');
    }
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  };
  try {
    await page.goto(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
    await page.locator('#save:enabled').waitFor();
    const editionNote = page.locator('#static-demo-banner');
    if (await editionNote.isVisible()) {
      await page.screenshot({path:path.join(directory, width + '-edition-note.png')});
      await editionNote.locator('button').press('Enter');
      await editionNote.waitFor({state:'detached'});
    }
    await picture('frame');
    await open('wheels');
    await check('wheels','field-rear_bsd');
    await page.locator('[data-select-wheel=front]').press('Enter');
    await check('wheels','field-front_bsd');
    await page.locator('[data-lock-field="front_bsd"]').press('Enter');
    await page.waitForFunction(() => document.querySelector('#field-front_bsd').readOnly);
    await picture('bsd-locked');
    await close();
    await edit(() => page.locator('#file').setInputFiles(fixture), 'assembly');
    // Choose rear for the two wheel variants independently of the previous document.
    await open('wheels');
    await page.locator('[data-select-wheel=rear]').press('Enter');
    await close();
    const drawingState = () => page.locator('#drawing').evaluate(el => ({
      rect: el.getBoundingClientRect().toJSON(), viewBox: el.querySelector('svg').getAttribute('viewBox'),
    }));
    const closedDrawing = await drawingState();
    for (const [id, field, component] of cards) {
      await open(id);
      if (id === 'drivetrain' && width >= 1366) {
        const fit = await front(id).locator('.section-content').evaluate(body => {
          const viewport = body.getBoundingClientRect();
          const grid = body.querySelector('#drive-grid[open]').getBoundingClientRect();
          return grid.top >= viewport.top && grid.bottom <= viewport.bottom;
        });
        assert.ok(fit, 'The complete installed gearing grid fits without scrolling');
        assert.deepEqual(await drawingState(), closedDrawing);
        await page.locator('[data-drive-more]').press('Enter');
        await page.locator('#drivetrain-crank_length_mm:focus').waitFor();
        assert.equal(await page.locator('#drive-grid').evaluate(grid => grid.open), false);
      }
      await check(id, field);
      await close();
      await page.locator('#open-studio-tasks').press('Enter');
      await picture('tasks-' + id);
      const task = id === 'wheels' ? id : 'panel-' + id;
      await page.locator(`[data-studio-task="${task}"]`).press('Enter');
      await front(id).waitFor();
      await picture('task-' + id);
      await close();
      const geometry = `[data-drawing-component="${component}"]`;
      await page.locator('#drawing ' + geometry).first().scrollIntoViewIfNeeded();
      const inspector = page.locator(`#drawing-tube-card[data-component="${component}"]`);
      const openPart = inspector.locator('.tube-actions > button[data-open-part]');
      if (id === 'wheels') {
        await page.locator('#drawing').evaluate(drawing => {
          const overlay = document.createElement('div');
          overlay.id = 'pointer-smoke-overlay';
          overlay.style.cssText = 'position:fixed;inset:0;z-index:10000';
          drawing.after(overlay);
        });
        try {
          await assert.rejects(() => clickDrawingPart(page, geometry), /No topmost painted hit point.*pointer-smoke-overlay/);
        } finally {
          await page.locator('#pointer-smoke-overlay').evaluate(overlay => overlay.remove());
        }
      }
      await clickDrawingPart(page, geometry);
      await inspector.waitFor();
      await picture('pointer-' + id);
      await openPart.press('Enter');
      await front(id).waitFor();
      await picture('drawing-' + id);
      await close();

      // Independently verify routing for a named SVG component.
      await page.locator('#drawing ' + geometry).first().dispatchEvent('click');
      await openPart.press('Enter');
      await front(id).waitFor();
      await close();
    }
    await open('wheels');
    await page.locator('[data-select-wheel=front]').press('Enter');
    await check('wheels','wheel-front-tire_height_mm');
    await open('seating');
    await page.locator('#seating-independent-details > summary').press('Enter');
    await check('seating','seating-fit-z');
    await open('seatpost');
    await edit(() => page.locator('#seating-post_kind').selectOption('dropper'), 'dropper');
    await check('seatpost','seating-dropper_compression_mm');
    await open('brakes');
    await edit(() => page.locator('#brake-front-kind').selectOption('rim'), 'rim-brake');
    await edit(() => page.locator('#brake-front-rim-mount_family').selectOption('cantilever'), 'cantilever');
    await check('brakes','brake-front-rim-boss_spacing_mm');
    await open('drivetrain');
    if (!await page.locator('#drive-grid').evaluate(node => node.open)) await page.locator('#drive-grid > summary').press('Enter');
    await page.locator('.drive-dimensions > summary').press('Enter');
    await check('drivetrain', 'drivetrain-line-chainrings');
    const chainline = page.locator('#drivetrain-line-chainrings');
    const line = Number(await chainline.inputValue()) + 1;
    await edit(() => chainline.fill(String(line)), 'chainline');
    const mountedDrive = await page.evaluate(() => window.mountedDocument.drivetrain);
    const ring = mountedDrive.selected_chainring;
    assert.equal(mountedDrive.chainrings[ring].chainline_mm, line);
    assert.equal(Number(await page.locator('#drivetrain-chainrings-' + ring + '-chainline_mm').inputValue()), line);
    await chainline.focus();
    assert.ok(await page.evaluate(() => !!document.activeElement.closest('#drive-grid')));
    await picture('drive-grid');
    await open('stem');
    const stem = page.locator('#front-end-stem_length_mm');
    const original = Number(await stem.inputValue());
    await stem.fill('1');
    await page.locator('#front-end-stem_length_mm[aria-invalid=true]').waitFor();
    await picture('invalid-stem');
    await close();
    await page.locator('#focus-invalid-geometry').press('Enter');
    assert.ok(await stem.evaluate(node => node === document.activeElement));
    await picture('error-focus');
    await page.locator('#restore-geometry').press('Enter');
    await page.locator('#save:enabled').waitFor();
    assert.equal(Number(await stem.inputValue()), original);
    await picture('restored-stem');
    await edit(() => stem.fill(String(original + 5)), 'changed-stem');
    await edit(() => page.locator('#undo-edit').press('Enter'), 'undo');
    assert.equal(Number(await stem.inputValue()), original);
    await edit(() => page.locator('#redo-edit').press('Enter'), 'redo');
    const [file] = await Promise.all([page.waitForEvent('download'), page.locator('#save').press('Enter')]);
    const buffer = await fs.readFile(await file.path());
    assert.equal(JSON.parse(buffer).front_end.stem_length_mm, original + 5);
    await edit(() => page.locator('#file').setInputFiles({name:'mounted.json',mimeType:'application/json',buffer}), 'reopened');
    assert.deepEqual(await page.evaluate(() => window.mountedDocument), JSON.parse(buffer));
    assert.deepEqual(errors, []);
    console.log('Mounted component cards passed at ' + width + ' × ' + height);
  } catch (error) {
    await picture('failure');
    throw error;
  } finally {
    await page.close();
  }
}

async function verifyHeaderLayout(browser, url, directory) {
  const sample = require('../tests/fixtures/core_contract/v1/assembly_flat.json');
  const review = {...sample, fenders:{rear:{fixed_inner_radius_mm:320}}, rack:{deck_height_mm:315}};
  const moreLabels = {it:'Altro', en:'More', de:'Mehr', es:'Más', fr:'Plus', pt:'Mais'};
  for (const [locale, moreLabel] of Object.entries(moreLabels)) {
    for (const [width,height] of [[1366,768],[844,390],[390,844]]) {
      const page = await browser.newPage({locale, viewport:{width,height}, hasTouch:width < 900,
        isMobile:width === 390, deviceScaleFactor:width === 390 ? 5 : 2});
      page.on('dialog', dialog => dialog.accept());
      const shot = state => page.screenshot({path:path.join(directory,`header-${locale}-${width}-${state}.png`)});
      async function checkFlyout(tool) {
        await page.waitForFunction(selector => {
          const menu = document.querySelector(selector + '[open] > .drawing-tool-content');
          if (!menu) return false;
          const box = menu.getBoundingClientRect();
          return box.top >= 0 && box.bottom <= innerHeight + 1 && box.left >= 0 && box.right <= innerWidth
            && menu.contains(document.elementFromPoint(box.x + box.width/2, box.y + box.height/2));
        }, tool);
      }
      async function checkDrawing(state) {
        await page.evaluate(async () => {
          window.scrollTo(0, 0);
          await document.fonts.ready;
          await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        });
        const result = await page.locator('#drawing > svg').evaluate(svg => {
          const bounds = svg.getBoundingClientRect();
          const hint = document.querySelector('#drawing-gestures').getBoundingClientRect();
          const notice = document.querySelector('#static-demo-banner')?.getBoundingClientRect();
          return {
            visible: Math.min(bounds.bottom, innerHeight) - Math.max(bounds.top, 0),
            noticeHeight: notice?.height ?? 0,
            clear: svg.contains(document.elementFromPoint(bounds.left + bounds.width / 2,
              (Math.max(0, bounds.top) + Math.min(bounds.bottom, innerHeight)) / 2)),
            hintClear: hint.height > 0 && hint.bottom <= bounds.top + 1,
            noticeClear: !notice || notice.bottom <= bounds.top + 1 || notice.top >= bounds.bottom - 1,
            cards: document.querySelectorAll('.inspector-section[open]').length,
          };
        });
        assert.equal(result.cards, 0);
        const minimum = height * (width === 1366 ? 0.6 : 1/3);
        if (width === 844) assert.ok(result.noticeHeight <= 42, JSON.stringify(result));
        assert.ok(result.visible + result.noticeHeight >= minimum - 2
          && result.clear && result.hintClear && result.noticeClear, JSON.stringify({locale,width,state,...result}));
        await shot(state);
        console.log(`Visible drawing at ${width} × ${height} (${locale}, ${state}): ${result.visible.toFixed(1)} px`);
      }
      async function check(state) {
        await page.evaluate(() => window.scrollTo(0,0));
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        const geometry = await page.evaluate(() => {
          const bar = document.querySelector('.inspector').getBoundingClientRect();
          const card = document.querySelector('#panel-drivetrain').getBoundingClientRect();
          const controls = [...document.querySelectorAll('.board-header button, .drawing-tool-buttons > details > summary')].filter(el => el.checkVisibility());
          const bounds = controls.map(el => el.getBoundingClientRect());
          const control = document.querySelector('#open-drawing-export');
          const rect = control.getBoundingClientRect();
          return {exportTop:rect.top, gap:card.top-bar.bottom, center:card.top + card.height/2, row:Math.max(...bounds.map(b=>b.top)) < Math.min(...bounds.map(b=>b.bottom)),
            exportHit:control.contains(document.elementFromPoint(rect.left + rect.width/2,rect.top + rect.height/2)),
            overflow:document.documentElement.scrollWidth-innerWidth};
        });
        assert.ok(Math.abs(geometry.center - height/2) < 1, JSON.stringify({locale,width,state,...geometry}));
        assert.ok(geometry.overflow <= 1);
        if (width === 1366) assert.ok(geometry.row, JSON.stringify({locale,width,state,...geometry}));
        await shot(state);
      }
      try {
        await page.goto(url);
        if (width < height) {
          const rotate = page.locator('#studio-rotate-device');
          await rotate.waitFor({state:'visible'});
          await shot('rotate');
          await page.setViewportSize({width:844,height:390});
          await rotate.waitFor({state:'hidden'});
          await shot('rotated');
          console.log(`Portrait rotation passed at ${width} × ${height} (${locale})`);
          continue;
        }
        await page.locator('#save:enabled').waitFor();
        await checkDrawing('first-visit');
        const notice = page.locator('#static-demo-banner button');
        if (await notice.isVisible()) {
          await notice.press('Enter');
          await checkDrawing('first-visit-dismissed');
        }
        await page.locator('#panel-drivetrain > summary').press('Enter');
        await check('clean');
        await addDefaultDrivetrain(page);
        await page.locator('#project-state:visible').waitFor();
        await check('dirty');
        await page.locator('#file').setInputFiles({name:'checks.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(review))});
        await page.locator('#review-project-checks:visible').waitFor();
        await check('review');
        await addDefaultDrivetrain(page);
        await page.locator('#project-state:visible').waitFor();
        await page.locator('#review-project-checks:visible').waitFor();
        await check('review-dirty');
        const summary = page.locator('#panel-drivetrain > summary');
        await summary.press('Escape');
        await checkDrawing('review-dirty-canvas');
        const camera = page.locator('#drawing-view-tools > summary');
        const parts = page.locator('#drawing-parts > summary');
        await camera.press('Enter');
        await page.locator('#drawing-zoom-in:visible').waitFor();
        await checkFlyout('#drawing-view-tools');
        await shot('camera');
        await parts.press('Space');
        assert.equal(await page.locator('#drawing-view-tools').evaluate(el => el.open), false);
        await page.locator('#drawing-parts-frame:visible').waitFor();
        await checkFlyout('#drawing-parts');
        await shot('parts');
        await page.locator('#drawing-parts-frame').press('Escape');
        assert.ok(await parts.evaluate(el => el === document.activeElement && !el.parentElement.open));
        await summary.press('Enter');
        // Stress a multiline localized notice while the same card remains open.
        const lines = await page.locator('#status').evaluate(n => {
          n.textContent = (n.textContent + ' ').repeat(16);
          const range = document.createRange();
          range.selectNodeContents(n);
          return range.getClientRects().length;
        });
        assert.ok(lines > 1, 'The status must actually wrap');
        await check('wrapped');
        await page.locator('#panel-drivetrain > summary').press('Escape');
        await checkDrawing('wrapped-canvas');
        const status = page.locator('#status');
        await status.focus();
        assert.equal(await status.evaluate(el => el === document.activeElement), true);
        await status.press('End');
        await page.waitForFunction(() => {
          const el = document.querySelector('#status');
          return el.scrollHeight <= el.clientHeight || el.scrollTop > 0;
        });
        assert.equal(await page.locator('#view-more').textContent(), moreLabel);
        await page.locator('#view-more').press('Enter');
        await page.locator('#view-more-actions:popover-open').waitFor();
        await shot('more');
        await page.keyboard.press('Escape');
        assert.equal(await page.locator('#view-more:focus').count(),1);
        await page.locator('#view-more').press('Space');
        await page.locator('#open-uci').press('Enter');
        await page.locator('#uci-dialog:modal').waitFor();
        await shot('uci');
        await page.locator('#uci-close').press('Enter');
        await page.locator('#view-more:focus').waitFor();
        await page.locator('#open-drawing-export').press('Enter');
        await page.locator('#drawing-export-dialog:modal').waitFor();
        await shot('export');
        console.log(`Header states and view actions passed at ${width} × ${height} (${locale})`);
      } finally { await page.close(); }
    }
  }
}

async function main() {
  const directory = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp/bikecraft-mounted';
  await fs.mkdir(directory,{recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
    if (!process.argv.includes('--commands-only')) await verifyHeaderLayout(browser, url, directory);
    if (process.argv.includes('--header-only')) return;
    const {auditPanelCommands} = require('./studio_panel_commands.cjs');
    if (!process.argv.includes('--commands-only')) {
      for (const [width,height] of [[1366,768],[844,390],[390,844],[1650,962]]) await exercise(browser,width,height,directory);
    }
    await auditPanelCommands(browser, url, fixture, directory);
  } finally {
    await browser.close();
  }
}
if (require.main === module) main().catch(error => {console.error(error); process.exitCode = 1;});
