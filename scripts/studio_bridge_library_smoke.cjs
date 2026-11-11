#!/usr/bin/env node
/* Existing bridge geometry and placement survive section preset application. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const bridgeProject = JSON.parse(execFileSync(python, ['-c', `
import json
from bikecraft import native_runtime

document = native_runtime.run('project.new', {'preset': 'road'})['document']
document = native_runtime.run('project.rear_triangle', {'document': document})['document']
triangle = document['geometry']['rear_triangle']
triangle['bridges'] = {'seat_bridge': {
    'from_dropout_mm': 350, 'diameter_mm': 14, 'wall_mm': 1.2, 'rise_mm': 10
}}
payload = {'document': document, 'configuration': triangle}
print(json.dumps(native_runtime.run('project.rear_triangle', payload)['document']))
`], {encoding: 'utf8'}));

async function openLibrary(page) {
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) {
    await panel.locator(':scope > summary').press('Enter');
  }
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('stay_bridge');
  await dialog.locator('#library-slot').selectOption('seat_bridge');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-stay-bridge', 1]));
  return dialog;
}

async function main() {
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const page = await browser.newPage({locale: 'it-IT', viewport: {width: 390, height: 844}});
    await page.addInitScript(() => {
      document.addEventListener('bikecraft:preview', event => {
        window.bridgePreview = event.detail;
        window.bridgePreviewCount = (window.bridgePreviewCount || 0) + 1;
      });
    });
    await page.goto(base);
    await page.waitForFunction(() => window.bridgePreview && !document.querySelector('#save').disabled);

    const readDocument = () => page.evaluate(() => window.bridgePreview.document);
    const initial = await readDocument();
    let dialog = await openLibrary(page);
    await dialog.getByRole('button', {name: 'Verifica applicazione'}).press('Enter');
    await dialog.locator('#library-error').filter({hasText: 'Configura il ponticello selezionato'}).waitFor();
    assert.deepEqual(await readDocument(), initial);
    assert.equal(await dialog.getByRole('button', {name: 'Applica al progetto'}).isVisible(), false);
    await dialog.locator('#close-component-library').press('Enter');

    let previewCount = await page.evaluate(() => window.bridgePreviewCount);
    await page.locator('#file').setInputFiles({
      name: 'bridge.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(bridgeProject)),
    });
    await page.waitForFunction(count => window.bridgePreviewCount > count, previewCount);
    await page.locator('#save:enabled').waitFor();

    const previous = await readDocument();
    dialog = await openLibrary(page);
    await dialog.getByRole('button', {name: 'Verifica applicazione'}).press('Enter');
    const apply = dialog.getByRole('button', {name: 'Applica al progetto'});
    await apply.waitFor();
    await dialog.getByText(/Sezione generica del ponticello/).waitFor();
    assert.deepEqual(await readDocument(), previous);
    assert.ok(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth));

    previewCount = await page.evaluate(() => window.bridgePreviewCount);
    await apply.press('Enter');
    await page.waitForFunction(count => window.bridgePreviewCount > count, previewCount);
    const after = await readDocument();
    const bridge = after.frame.geometry.rear_triangle.bridges.seat_bridge;
    assert.equal(bridge.diameter_mm, 16);
    assert.equal(bridge.rise_mm, 10);
    assert.equal(after.component_presets.seat_bridge.id, 'generic-stay-bridge');
    console.log('Stay bridge preset browser witness passed.');
  } finally {
    await browser.close();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
