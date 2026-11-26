#!/usr/bin/env node
/* Share one archived revision without replacing the current project. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
const online = process.argv.includes('--online');

async function main() {
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-archive-share-'));
  try {
    const page = await browser.newPage({locale: 'it-IT', viewport:{width:process.env.BIKECRAFT_ARCHIVE_SHARE_MOBILE === '1' ? 390 : 1100,height:850}});
    await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
      window.__archiveSharePreview = event.detail;
      window.__archiveShareCount = (window.__archiveShareCount || 0) + 1;
    }));
    await page.goto(base);
    await page.waitForFunction(() => window.__archiveSharePreview && !document.querySelector('#save').disabled);
    const projectPanel = page.locator('#panel-project');
    if (await projectPanel.getAttribute('open') === null) await projectPanel.locator(':scope > summary').press('Enter');
    const name = 'Archivio privato ' + Date.now().toString(36);
    let count = await page.evaluate(() => window.__archiveShareCount);
    await page.locator('#field-name').fill(name);
    await page.waitForFunction(n => window.__archiveShareCount > n, count);
    await page.locator('#save:enabled').waitFor();
    const original = await page.evaluate(() => window.__archiveSharePreview.document);
    await page.locator('#open-project-archive').press('Enter');
    const archive = page.locator('#project-archive-dialog');
    await archive.waitFor();
    await archive.locator('#archive-controls:enabled').waitFor();
    await archive.locator('#archive-save').press('Enter');
    await archive.locator('#archive-status').filter({hasText:'Revisione archiviata.'}).waitFor();
    const row = archive.locator('#archive-list > li').filter({hasText:name});
    assert.equal(await row.count(), 1);
    const id = (await row.locator('small').textContent()).match(/[0-9a-f]{12}/)[0];
    await archive.locator('#archive-close').press('Enter');
    const geometry = page.locator('#panel-geometry');
    if (await geometry.getAttribute('open') === null) await geometry.locator(':scope > summary').press('Enter');
    count = await page.evaluate(() => window.__archiveShareCount);
    await page.locator('#field-reach').fill('413');
    await page.waitForFunction(n => window.__archiveShareCount > n, count);
    await page.locator('#save:enabled').waitFor();
    const current = await page.evaluate(() => window.__archiveSharePreview.document);
    assert.notDeepEqual(current, original);
    const undoBefore = await page.locator('#undo-edit').isEnabled();
    const redoBefore = await page.locator('#redo-edit').isEnabled();
    await geometry.locator(':scope > summary').press('Escape');
    if (await projectPanel.getAttribute('open') === null) await projectPanel.locator(':scope > summary').press('Enter');
    await page.locator('#open-project-archive:enabled').press('Enter');
    await archive.waitFor();
    const selected = archive.locator('#archive-list > li').filter({hasText:name});
    const share = selected.getByRole('button',{name:/^Condividi cifrato/});
    await selected.waitFor({timeout:10000});
    if (online) {
      // Online reads the revision from localStorage via the in-page adapter.
      await share.press('Enter');
    } else {
      await page.route('**/api/archive/get', route => route.fulfill({status:503,json:{error:'Archivio non disponibile.'}}), {times:1});
      await share.press('Enter');
      await archive.locator('#archive-error').filter({hasText:'Archivio non disponibile'}).waitFor();
      assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), current);
      let releaseRequest, startedRequest;
      const started = new Promise(resolve => { startedRequest = resolve; });
      const held = new Promise(resolve => { releaseRequest = resolve; });
      await page.route('**/api/archive/get', async route => {
        startedRequest();
        await held;
        await route.continue();
      }, {times:1});
      await share.press('Enter');
      await started;
      await page.keyboard.press('Escape');
      assert.equal(await archive.evaluate(el => el.open), true);
      releaseRequest();
    }
    const dialog = page.locator('#encrypted-share-dialog');
    await dialog.waitFor();
    assert.match(await dialog.locator('#share-archive-source').textContent(), new RegExp(id + '[0-9a-f]{52}'));
    assert.match(await dialog.locator('#share-archive-source').textContent(), new RegExp(name));
    assert.equal(await dialog.locator('#share-import-section').isHidden(), true);
    assert.ok(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth));
    await dialog.locator('#share-close').press('Enter');
    await archive.waitFor();
    assert.equal(await share.evaluate(el => el === document.activeElement), true);
    assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), current);
    await share.press('Enter');
    await dialog.waitFor();
    const [file] = await Promise.all([page.waitForEvent('download'), dialog.locator('#share-export').press('Enter')]);
    assert.equal(file.suggestedFilename(), 'bikecraft.bikecraft-share');
    const key = await dialog.locator('#share-export-key').inputValue();
    assert.match(key, /^[A-Za-z0-9_-]{43}$/);
    const bytes = fs.readFileSync(await file.path());
    assert.equal(bytes.includes(Buffer.from(key)), false);
    const sharePath = path.join(dir, 'copy.bikecraft-share'), keyPath = path.join(dir, 'key'), output = path.join(dir, 'opened.json');
    fs.writeFileSync(sharePath, bytes, {mode:0o600});
    fs.writeFileSync(keyPath, key + '\n', {mode:0o600});
    execFileSync(python, ['-m','bikecraft.cli','share-open',sharePath,'--key-file',keyPath,'--output',output], {stdio:'pipe'});
    assert.deepEqual(JSON.parse(fs.readFileSync(output,'utf8')), original);
    assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), current);
    await dialog.locator('#share-close').press('Enter');
    await archive.waitFor();
    assert.equal(await share.evaluate(el => el === document.activeElement), true);
    await archive.locator('#archive-close').press('Enter');
    assert.equal(await page.locator('#undo-edit').isEnabled(), undoBefore);
    assert.equal(await page.locator('#redo-edit').isEnabled(), redoBefore);
    assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), current);
    assert.equal(await dialog.locator('#share-export-key').inputValue(), '');
    count = await page.evaluate(() => window.__archiveShareCount);
    await page.locator('#undo-edit').press('Enter');
    await page.waitForFunction(n => window.__archiveShareCount > n, count);
    await page.locator('#save:enabled').waitFor();
    assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), original);
    count = await page.evaluate(() => window.__archiveShareCount);
    await page.locator('#redo-edit').press('Enter');
    await page.waitForFunction(n => window.__archiveShareCount > n, count);
    await page.locator('#save:enabled').waitFor();
    assert.deepEqual(await page.evaluate(() => window.__archiveSharePreview.document), current);
    if (!await page.locator('#open-encrypted-share').isVisible()) await page.locator('#panel-project details:has(#open-encrypted-share) > summary').press('Enter');
    await page.locator('#open-encrypted-share').press('Enter');
    await dialog.waitFor();
    assert.equal(await dialog.locator('#share-archive-source').isHidden(), true);
    assert.equal(await dialog.locator('#share-import-section').isVisible(), true);
    const [currentFile] = await Promise.all([page.waitForEvent('download'), dialog.locator('#share-export').press('Enter')]);
    const currentKey = await dialog.locator('#share-export-key').inputValue();
    fs.writeFileSync(path.join(dir,'current.bikecraft-share'), fs.readFileSync(await currentFile.path()), {mode:0o600});
    fs.writeFileSync(path.join(dir,'current.key'), currentKey + '\n', {mode:0o600});
    execFileSync(python, ['-m','bikecraft.cli','share-open',path.join(dir,'current.bikecraft-share'),
      '--key-file',path.join(dir,'current.key'),'--output',path.join(dir,'current.json')], {stdio:'pipe'});
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(dir,'current.json'),'utf8')), current);
    await dialog.locator('#share-close').press('Enter');
    console.log('Archived encrypted revision sharing passed.');
  } finally {
    await browser.close();
    fs.rmSync(dir, {recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
