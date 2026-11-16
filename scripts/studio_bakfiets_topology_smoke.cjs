#!/usr/bin/env node
// Run against a local Studio server with Playwright available in NODE_PATH.
// Loads each long-john topology, opens the cargo study and checks the side view
// against the resolved base-frame members and the four cargo booms.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = new URL(process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773');
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const root = path.resolve(__dirname, '..');
const CARGO = ['Head_tube_PROXY', 'bakfiets_front_head', 'bakfiets_upper_boom', 'bakfiets_lower_boom'];
const EXPECTED = {
  diamond: ['chain_drive', 'chain_left', 'down_tube', 'seat_drive', 'seat_left', 'seat_tube', 'top_tube'],
  'step-through': ['chain_drive', 'chain_left', 'down_tube', 'seat_drive', 'seat_left', 'seat_tube'],
  mixte: ['chain_drive', 'chain_left', 'down_tube', 'extra_tube_longherone-destro',
          'extra_tube_longherone-sinistro', 'seat_drive', 'seat_left', 'seat_tube'],
  branched: ['chain_drive', 'chain_left', 'extra_tube_montante-ramo',
             'extra_tube_trave-principale', 'seat_drive', 'seat_left', 'seat_tube'],
};

async function openCargo(page) {
  const panel = page.locator('#panel-cockpit');
  if (!await panel.evaluate(element => element.open)) await panel.locator('> summary').click();
  if (!await page.locator('#open-bakfiets').isVisible()) {
    await page.getByText('Cargo a passo lungo', {exact:true}).press('Enter');
  }
  await page.locator('#open-bakfiets').press('Enter');
  const dialog = page.locator('#bakfiets-dialog');
  await dialog.locator('#bakfiets-result').waitFor({state:'visible'});
  return dialog;
}

async function members(dialog) {
  return dialog.locator('#bakfiets-plot [data-member]')
    .evaluateAll(nodes => nodes.map(node => node.getAttribute('data-member')).sort());
}

async function wizard(page, variant) {
  await page.locator('#open-bike-wizard').click();
  await page.locator('#bike-wizard-use').waitFor({state:'visible'});
  await page.locator('input[name="bike-use"][value="long_john"]').check();
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-topology').waitFor({state:'visible'});
  await page.locator(`input[name="bike-topology"][value="${variant}"]`).check();
  await page.locator('#bike-wizard-next').click();
  await page.locator('#bike-wizard-review').waitFor({state:'visible'});
  await page.locator('#bike-wizard-confirm').click();
}

(async () => {
  await fs.mkdir(artifacts, {recursive:true});
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const page = await browser.newPage({locale:'it-IT', viewport:{width:1440, height:1000}});
  page.setDefaultTimeout(120000);
  page.on('dialog', dialog => dialog.accept());
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await page.goto(url.href);
    await page.waitForFunction(() => !document.querySelector('#save').disabled);
    for (const variant of Object.keys(EXPECTED)) {
      await wizard(page, variant);
      const dialog = page.locator('#bakfiets-dialog');
      await dialog.locator('#bakfiets-result').waitFor({state:'visible'});
      await dialog.locator('#bakfiets-view').selectOption('side');
      await dialog.locator('#bakfiets-plot[data-projection="side"]').waitFor();
      assert.equal(await dialog.locator('#bakfiets-plot').getAttribute('aria-label'), 'Profilo laterale dello studio cargo');
      assert.deepEqual(await members(dialog), [...EXPECTED[variant], ...CARGO].sort(), variant + ' members');
      const order = await dialog.locator('#bakfiets-plot').evaluate(plot => [...plot.children].map(node =>
        node.getAttribute('data-member') ? 'member:' + node.getAttribute('data-member') : node.getAttribute('class')));
      assert.ok(order.indexOf('member:bakfiets_upper_boom') > order.indexOf('bucket'),
        variant + ' upper boom is drawn above the bucket');
      await dialog.locator('#bakfiets-plot').screenshot({path:path.join(artifacts, `long-john-${variant}-side.png`)});
      await fs.writeFile(path.join(artifacts, `long-john-${variant}-side.svg`),
        await dialog.locator('#bakfiets-plot').evaluate(plot => plot.outerHTML));
      await dialog.locator('#bakfiets-view').selectOption('top');
      await dialog.locator('#bakfiets-plot[data-projection="top"]').waitFor();
      assert.deepEqual(await members(dialog), [...EXPECTED[variant], ...CARGO].sort(), variant + ' top members');
      await page.keyboard.press('Escape');
      await dialog.waitFor({state:'hidden'});
      console.log(`PASS long john ${variant}`);
    }

    // The saved step-through study carries a declared extra tube anchored to
    // seat_tube and down_tube; it must be drawn from the same resolved graph.
    const dialog = await openCargo(page);
    await dialog.locator('#bakfiets-study-details > summary').press('Enter');
    const study = await fs.readFile(path.join(root, 'examples/bakfiets-study-document.json'));
    await dialog.locator('#bakfiets-study-file').setInputFiles({
      name:'bikecraft-cargo-study.json', mimeType:'application/json', buffer:study,
    });
    await dialog.locator('#bakfiets-study-source').filter({hasText:'Telaio dello studio caricato'}).waitFor();
    await dialog.locator('#bakfiets-view').selectOption('side');
    const saved = await members(dialog);
    assert.ok(saved.includes('extra_tube_traverso-basso'), 'saved study extra tube');
    assert.ok(saved.includes('down_tube'), 'saved study down tube');
    assert.ok(!saved.includes('top_tube'), 'saved step-through has no top tube');
    await dialog.locator('#bakfiets-plot').screenshot({path:path.join(artifacts, 'long-john-saved-study-side.png')});
    await page.keyboard.press('Escape');
    await dialog.waitFor({state:'hidden'});
    await page.locator('#panel-cockpit').locator('#open-bakfiets').waitFor();
    assert.deepEqual(errors, []);
    console.log('PASS long john saved study document');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exit(1); });
