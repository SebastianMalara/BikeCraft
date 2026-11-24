#!/usr/bin/env node
/* Full-page and tiled bag PDFs use the saved outline at actual size. */
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const python = process.env.BIKECRAFT_PYTHON || 'python3';

function project(large=false) {
  const bag=large ? "{'outline_mm':[[-1100,100],[1100,100],[1100,200],[-1100,200]]}" : "{}";
  const code="import json; from bikecraft import native_runtime as n; d=n.run('project.new',{'preset':'road'})['document']; " +
    "print(json.dumps(n.run('assembly.cargo',{'document':d,'changes':{'frame_bag':"+bag+"}})['document']))";
  return JSON.parse(execFileSync(python,['-c',code],{encoding:'utf8'}));
}
async function exercise(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview',e => {window.__preview=e.detail;window.__count=(window.__count||0)+1;}));
  await page.goto(base);
  await page.waitForFunction(() => window.__preview && !document.querySelector('#save').disabled);
  async function load(doc) {
    const before=await page.evaluate(() => window.__count);
    await page.locator('#file').setInputFiles({name:'bag.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(doc))});
    await page.waitForFunction(n => window.__count>n,before);
    await page.locator('#save:enabled').waitFor();
  }
  await load(project());
  const panel=page.locator('#panel-accessories');
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  const accessories=page.locator('#accessories-panel');
  if (await accessories.getAttribute('open')===null) await accessories.locator(':scope > summary').press('Enter');
  const cargo=page.locator('#cargo-panel');
  if (await cargo.getAttribute('open')===null) await cargo.locator(':scope > summary').press('Enter');
  const before=await page.evaluate(() => window.__preview.document);
  const button=page.locator('#frame-bag-pdf-export');
  const [pdf]=await Promise.all([page.waitForEvent('download'),button.press('Enter')]);
  assert.equal(pdf.suggestedFilename(),'sagoma-borsa.pdf');
  const bytes=fs.readFileSync(await pdf.path());
  assert.ok(bytes.subarray(0,5).equals(Buffer.from('%PDF-')));
  const code="import base64,json,sys;from bikecraft.native_runtime import run;sys.stdout.buffer.write(base64.b64decode(run('studio.frame_bag_pdf',{'document':json.load(sys.stdin)})['content_base64']))";
  const native=execFileSync(python,['-c',code],{input:JSON.stringify(before)});
  assert.deepEqual(bytes,native);
  const paper=page.getByLabel('Formato PDF');
  await page.locator('#frame-bag-pdf-paper:enabled').waitFor();
  await paper.selectOption('a4');
  assert.equal(await paper.inputValue(),'a4');
  const a4Result=Promise.race([
    page.waitForEvent('download', {timeout:10000}),
    page.locator('#frame-bag-template-error:visible').waitFor({timeout:10000}).then(async () => {
      throw new Error(await page.locator('#frame-bag-template-error').textContent());
    }),
  ]);
  const [a4]=await Promise.all([a4Result,button.click()]);
  assert.equal(a4.suggestedFilename(),'sagoma-borsa-a4.pdf');
  const a4Bytes=fs.readFileSync(await a4.path());
  const a4Code=code.replace("'document':json.load(sys.stdin)","'document':json.load(sys.stdin),'paper':'a4'");
  const a4Native=execFileSync(python,['-c',a4Code],{input:JSON.stringify(before)});
  assert.deepEqual(a4Bytes,a4Native);
  await page.locator('#frame-bag-pdf-paper:enabled').waitFor();
  await paper.selectOption('full');
  assert.equal(await paper.inputValue(),'full');
  assert.deepEqual(await page.evaluate(() => window.__preview.document),before);
  const [svg]=await Promise.all([page.waitForEvent('download'),page.locator('#frame-bag-template-export').click()]);
  assert.match(fs.readFileSync(await svg.path(),'utf8'),/id="scale-check"[^>]+ h 100 /);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth<=innerWidth));
  await load(project(true));
  if (await panel.getAttribute('open')===null) await panel.locator(':scope > summary').press('Enter');
  if (await accessories.getAttribute('open')===null) await accessories.locator(':scope > summary').press('Enter');
  if (await cargo.getAttribute('open')===null) await cargo.locator(':scope > summary').press('Enter');
  await button.press('Enter');
  await page.locator('#frame-bag-template-error:visible').waitFor();
  assert.match(await page.locator('#frame-bag-template-error').textContent(),/2000 mm/);
  assert.equal(await page.locator('#frame-bag-template-export').isEnabled(),true);
}

async function main() {
  const zoom = process.env.BIKECRAFT_BAG_PDF_ZOOM === '1';
  const profile = zoom ? fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-bottle-')) : null;
  const browser = zoom ? null : await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context = zoom ? await chromium.launchPersistentContext(profile, {locale: 'it-IT',
    channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chrome', viewport:null, args:['--window-size=1440,1000'],
  }) : null;
  try {
    if (zoom) {
      const page = context.pages()[0];
      await page.goto('chrome://settings/');
      await page.waitForFunction(() => typeof chrome.settingsPrivate?.setDefaultZoom === 'function');
      await page.evaluate(() => chrome.settingsPrivate.setDefaultZoom(2));
      await exercise(page);
      assert.deepEqual(await page.evaluate(() => [innerWidth,devicePixelRatio]), [720,2]);
    } else {
      for (const width of [1100,390]) {
        const page = await browser.newPage({locale: 'it-IT', viewport:{width,height:844}});
        await exercise(page);
        await page.close();
      }
    }
    console.log('Bag PDF browser witness passed.');
  } finally {
    if (context) await context.close();
    if (browser) await browser.close();
    if (profile) fs.rmSync(profile,{recursive:true,force:true});
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
