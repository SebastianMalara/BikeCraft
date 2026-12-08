#!/usr/bin/env node
/* Public management requires review, typed confirmation and owner credential. */
const assert=require('node:assert/strict');
const fs=require('node:fs');const os=require('node:os');const path=require('node:path');
const crypto=require('node:crypto');const {chromium}=require('playwright');
const base=process.env.BIKECRAFT_STUDIO_URL, owner=process.env.BIKECRAFT_TEST_OWNER_TOKEN;
async function exercise(page) {
  const shot = state => process.env.BIKECRAFT_UX_ARTIFACTS && page.screenshot({
    path:path.join(process.env.BIKECRAFT_UX_ARTIFACTS, `public-manage-${page.viewportSize()?.width ?? 'zoom'}-${state}.png`),
  });
  let publishes=0;const responseChecks=[];
  page.on('request',r=>{if(owner) assert.ok(!r.url().includes(owner));if(r.url().endsWith('/api/public-archive/publish')) publishes++;});
  page.on('response',r=>{if(owner && r.url().includes('/api/public-archive/')) responseChecks.push(r.text().then(t=>assert.ok(!t.includes(owner))));});
  await page.addInitScript(()=>document.addEventListener('bikecraft:preview',event=>{window.__preview=event.detail;}));
  await page.goto(base);await page.waitForFunction(()=>window.__preview && !document.querySelector('#save').disabled);
  await shot('ready');
  const banner = page.locator('#static-demo-banner button');
  if (await banner.isVisible()) await banner.click();
  const panel=page.locator('#panel-project');if(await panel.getAttribute('open')===null)await panel.locator(':scope > summary').press('Enter');
  await page.locator('#open-project-archive').press('Enter');
  const d=page.locator('#project-archive-dialog');await d.locator('#archive-controls:enabled').waitFor();
  if (await page.locator('html[data-host-cad="unavailable"]').count()) {
    assert.ok(await d.locator('#archive-public').isHidden());
    assert.equal(publishes, 0);
    await shot('online-local-archive');
    return;
  }
  assert.ok(owner, 'Set BIKECRAFT_TEST_OWNER_TOKEN for the local relay witness');
  await d.locator('#archive-public > summary').press('Enter');await d.locator('#archive-public-manage > summary').press('Enter');
  assert.ok(await d.evaluate(el=>el.scrollWidth<=el.clientWidth));
  const token=d.locator('#archive-public-owner'),title=d.locator('#archive-public-title');
  const button=d.locator('#archive-public-publish'), reviewed=d.locator('#archive-public-reviewed'), confirm=d.locator('#archive-public-confirm');
  await token.fill(owner);await title.fill('Pubblicazione di prova');assert.equal(await button.isDisabled(),true);
  assert.equal(publishes,0);
  await d.locator('#archive-public-review').press('Enter');
  const snapshot=JSON.parse(await d.locator('#archive-public-document').inputValue());
  assert.deepEqual(snapshot,await page.evaluate(()=>window.__preview.document));
  assert.ok(await d.evaluate(el=>el.scrollWidth<=el.clientWidth));
  await reviewed.check();await confirm.fill('PUBLIC');assert.equal(await button.isEnabled(),true);
  const original=await page.evaluate(()=>window.__preview.document.geometry.name);
  await page.evaluate(()=>{window.__preview.document.geometry.name='Cambiato durante revisione';});
  await button.press('Enter');await d.locator('#archive-error:visible').filter({hasText:'Il progetto è cambiato'}).waitFor();
  assert.equal(publishes,0);
  await page.evaluate(value=>{window.__preview.document.geometry.name=value;},original);
  await d.locator('#archive-public-review').press('Enter');await reviewed.check();await confirm.fill('PUBLIC');
  await token.fill(crypto.randomBytes(32).toString('base64url'));await button.press('Enter');
  await d.locator('#archive-error:visible').filter({hasText:'Pubblicazione non riuscita'}).waitFor();
  await token.fill(owner);await button.press('Enter');
  await d.locator('#archive-public-manage-status').filter({hasText:'Progetto pubblicato'}).waitFor();
  await shot('published');
  assert.equal(await confirm.inputValue(),'');assert.equal(await reviewed.isChecked(),false);
  assert.match(await d.locator('#archive-public-url').inputValue(),/\/v1\/public\/[0-9a-f]{32}$/);
  await d.locator('#archive-public-query').fill('Pubblicazione di prova');await d.locator('#archive-public-search').press('Enter');
  const results=d.locator('#archive-public-results');await page.waitForFunction(()=>!document.querySelector('#archive-public-results').disabled);
  const id=await results.locator('option').nth(1).getAttribute('value');await results.selectOption(id);
  const remove=d.locator('#archive-public-unpublish');assert.equal(await remove.isEnabled(),true);
  const dismiss=page.waitForEvent('dialog').then(x=>x.dismiss());await remove.press('Enter');await dismiss;
  assert.equal(await remove.isEnabled(),true);
  const accept=page.waitForEvent('dialog').then(x=>x.accept());await remove.press('Enter');await accept;
  await d.locator('#archive-public-manage-status').filter({hasText:'Progetto rimosso'}).waitFor();
  await shot('removed');
  assert.equal(await d.locator('#archive-public-url').inputValue(),'');
  await d.locator('#archive-controls:enabled').waitFor();
  await d.locator('#archive-close').click();
  assert.equal(await token.inputValue(), '');
  await shot('closed');
  await page.locator('#open-project-archive').click();
  if (await d.locator('#archive-public').getAttribute('open') === null) {
    await d.locator('#archive-public > summary').press('Enter');
  }
  await d.locator('#archive-public-manage > summary').press('Enter');
  await token.fill('new-session-test');
  // Reproduce a close notification from the previous session arriving late.
  await d.dispatchEvent('close');
  assert.equal(await token.inputValue(),'new-session-test');
  assert.equal(await d.locator('#archive-public-manage').getAttribute('open'),'');
  await d.locator('#archive-controls:enabled').waitFor();
  await shot('reopened');
  await d.locator('#archive-close').press('Enter');
  await page.waitForFunction(()=>document.querySelector('#archive-public-owner').value==='');
  assert.equal(await page.evaluate(secret => Object.values(localStorage).some(value => value.includes(secret)),owner),false);
  await Promise.all(responseChecks);
}
async function main(){
  if (process.env.BIKECRAFT_UX_ARTIFACTS) fs.mkdirSync(process.env.BIKECRAFT_UX_ARTIFACTS, {recursive:true});
  const zoom=process.env.BIKECRAFT_PUBLIC_MANAGE_ZOOM==='1';
  const profile=zoom?fs.mkdtempSync(path.join(os.tmpdir(),'bikecraft-manage-')):null;
  const browser=zoom?null:await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const context=zoom?await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:'chrome',viewport:null,args:['--window-size=1440,1000']}):null;
  try{
    if(zoom){const p=context.pages()[0];await p.goto('chrome://settings/');await p.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');await p.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));await exercise(p);assert.deepEqual(await p.evaluate(()=>[innerWidth,devicePixelRatio]),[720,2]);}
    else for(const [width,height] of [[1366,768],[844,390],[1100,844],[390,844]]) {
      const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
      const p = await browser.newPage({locale: 'it-IT', viewport:{width,height}, deviceScaleFactor, hasTouch:width === 844});
      await exercise(p);
      await p.close();
      console.log(`Archive management checks passed at ${width}x${height}.`);
    }
    console.log('Public management browser witness passed.');
  } finally {if(context)await context.close();if(browser)await browser.close();if(profile)fs.rmSync(profile,{recursive:true,force:true});}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
