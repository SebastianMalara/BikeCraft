#!/usr/bin/env node
/* Nominal shell presets respect frame locks and survive save/reopen. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';

function project(locked) {
  const code = `import json; from bikecraft import native_runtime as n; d=n.run('project.new',{'preset':'road'})['document']; print(json.dumps(n.run('project.geometry',{'document':d,'changes':{'bb_width':73},'constraints':{'frame_locked':${locked ? 'True' : 'False'}}})['document']))`;
  return JSON.parse(execFileSync(python, ['-c',code], {encoding:'utf8'}));
}
async function load(page, value) {
  const count = await page.evaluate(() => window.__count);
  await page.locator('#file').setInputFiles({name:'frame.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(value))});
  await page.waitForFunction(old => window.__count > old, count);
  await page.locator('#save:enabled').waitFor();
  return page.evaluate(() => window.__preview.document);
}
async function library(page) {
  const panel = page.locator('#panel-project');
  if (await panel.getAttribute('open') === null) await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-component-library').press('Enter');
  const dialog = page.locator('#component-library');
  await dialog.locator('#library-fields:enabled').waitFor();
  await dialog.locator('#library-family').selectOption('bb_shell');
  await dialog.locator('#library-preset').selectOption(JSON.stringify(['generic-bb-shell',1]));
  return dialog;
}
async function witness(page) {
  const before = await load(page, project(true));
  let dialog = await library(page);
  await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
  await dialog.locator('#library-error').filter({hasText:'quote bloccate'}).waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document), before);
  await dialog.locator('#close-component-library').press('Enter');
  const unlocked = await load(page,project(false));
  dialog = await library(page);
  await dialog.getByRole('button',{name:'Verifica applicazione'}).press('Enter');
  const apply = dialog.getByRole('button',{name:'Applica al progetto'});
  await apply.waitFor();
  await dialog.getByText(/Scatola generica di ingombro/).first().waitFor();
  assert.deepEqual(await page.evaluate(() => window.__preview.document), unlocked);
  assert.ok(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth));
  const count = await page.evaluate(() => window.__count);
  await apply.press('Enter');
  await page.waitForFunction(old => window.__count > old,count);
  await page.locator('#save:enabled').waitFor();
  const after = await page.evaluate(() => window.__preview.document);
  assert.equal(after.frame.geometry.bb_width,68);
  assert.equal(after.frame.geometry.reach,unlocked.geometry.reach);
  assert.equal(after.component_presets.bb_shell.id,'generic-bb-shell');
  const [file] = await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
  assert.deepEqual(await load(page,JSON.parse(fs.readFileSync(await file.path(),'utf8'))),after);
}
async function main() {
  const zoom = process.env.BIKECRAFT_BB_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-bb-')) : null;
  const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']})
    : await browser.newContext({locale: 'it-IT', viewport:{width:process.env.BIKECRAFT_BB_MOBILE === '1' ? 390 : 1100,height:844}});
  try {
    const page = zoom ? context.pages()[0] : await context.newPage();
    if (zoom) { await page.goto('chrome://settings/'); await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function'); await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2)); }
    await page.addInitScript(() => document.addEventListener('bikecraft:preview',event => {window.__preview=event.detail;window.__count=(window.__count||0)+1;}));
    await page.goto(base);
    await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
    if (zoom) assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]),[720,2]);
    await witness(page);
    console.log('BB shell preset browser witness passed.');
  } finally { await context.close(); if (browser) await browser.close(); if (profile) fs.rmSync(profile,{recursive:true,force:true}); }
}
main().catch(error => {console.error(error);process.exitCode=1;});
