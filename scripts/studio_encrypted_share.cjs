#!/usr/bin/env node
/* Offline encrypted sharing, interoperability, failure atomicity and reflow. */
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {chromium} = require('playwright');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const header = Buffer.from('BikeCraft share v1\n');
const source = JSON.parse(fs.readFileSync(path.resolve(__dirname, '../tests/fixtures/core_contract/v1/road.json')));

function seal(project, key, nonce) {
  const cipher = crypto.createCipheriv('aes-256-gcm', key, nonce);
  cipher.setAAD(header);
  return Buffer.concat([header, nonce, cipher.update(JSON.stringify(project)), cipher.final(), cipher.getAuthTag()]);
}
function open(bytes, key) {
  assert.ok(bytes.subarray(0, header.length).equals(header));
  const decipher = crypto.createDecipheriv('aes-256-gcm', key, bytes.subarray(header.length, header.length + 12));
  decipher.setAAD(header); decipher.setAuthTag(bytes.subarray(-16));
  return JSON.parse(Buffer.concat([decipher.update(bytes.subarray(header.length + 12, -16)), decipher.final()]));
}
async function exercise(page, context) {
  const errors=[]; const requests=[];
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', r => requests.push(r.url()+' '+(r.postData() || '')));
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', ({detail}) => {window.__sharePreview=detail;}));
  await page.goto(base); await page.waitForFunction(()=>!document.querySelector('#save').disabled && window.__sharePreview);
  await context.setOffline(true);
  const summary=page.locator('#panel-project > summary');await summary.press('Enter');
  if (!await page.locator('#open-encrypted-share').isVisible()) await page.locator('#panel-project details:has(#open-encrypted-share) > summary').press('Enter');
  await page.locator('#open-encrypted-share').press('Enter');
  const dialog=page.getByRole('dialog',{name:'Condivisione cifrata'});
  await dialog.waitFor();
  const overflow=await dialog.evaluate(el=>({scroll:el.scrollWidth,width:el.clientWidth}));
  assert.ok(overflow.scroll<=overflow.width, 'sharing dialog overflows horizontally');
  const exported=page.locator('#share-export-key');
  const [first] = await Promise.all([page.waitForEvent('download'),page.locator('#share-export').press('Enter')]);
  assert.equal(first.suggestedFilename(),'bikecraft.bikecraft-share');
  const firstKey=await exported.inputValue();assert.ok(/^[A-Za-z0-9_-]{43}$/.test(firstKey), 'Invalid sharing key format');
  const firstBytes=fs.readFileSync(await first.path());const firstProject=open(firstBytes,Buffer.from(firstKey,'base64url'));
  if (process.env.BIKECRAFT_SHARE_INTEROP_DIR) {
    fs.writeFileSync(path.join(process.env.BIKECRAFT_SHARE_INTEROP_DIR,'browser.bikecraft-share'),firstBytes);
    fs.writeFileSync(path.join(process.env.BIKECRAFT_SHARE_INTEROP_DIR,'browser.key'),firstKey+'\n',{mode:0o600});
    fs.writeFileSync(path.join(process.env.BIKECRAFT_SHARE_INTEROP_DIR,'browser-project.json'),JSON.stringify(firstProject));
  }
  assert.deepEqual(firstProject,await page.evaluate(()=>window.__sharePreview.document));
  assert.equal(firstBytes.includes(Buffer.from(firstKey)),false);
  const [second] = await Promise.all([page.waitForEvent('download'),page.locator('#share-export').press('Enter')]);
  const secondKey=await exported.inputValue();const secondBytes=fs.readFileSync(await second.path());
  assert.ok(firstKey!==secondKey, 'Sharing key was reused');assert.notDeepEqual(firstBytes.subarray(header.length,header.length+12),secondBytes.subarray(header.length,header.length+12));
  assert.deepEqual(open(secondBytes,Buffer.from(secondKey,'base64url')),firstProject);
  const interop=process.env.BIKECRAFT_SHARE_INTEROP_DIR;
  const key=interop ? Buffer.from(fs.readFileSync(path.join(interop,'host.key'),'utf8').trim(),'base64url') : crypto.randomBytes(32);
  const nonce=crypto.randomBytes(12);const project=structuredClone(source);
  project.geometry.name='Copia cifrata indipendente';
  const bytes=interop ? fs.readFileSync(path.join(interop,'host.bikecraft-share')) : seal(project,key,nonce);
  const file=page.locator('#share-file');const input=page.locator('#share-import-key');const action=page.locator('#share-import');
  const previous=await page.evaluate(()=>window.__sharePreview.document);
  async function setFile(data){await file.setInputFiles({name:'condiviso.bikecraft-share',mimeType:'application/octet-stream',buffer:data});}
  async function rejected(data,keyText){await setFile(data);await input.fill(keyText);await action.press('Enter');
    await page.locator('#share-error').filter({hasText:'Impossibile aprire il file'}).waitFor();
    assert.deepEqual(await page.evaluate(()=>window.__sharePreview.document),previous);}
  await rejected(bytes,crypto.randomBytes(32).toString('base64url'));
  const altered=Buffer.from(bytes);altered[altered.length-1]^=1;await rejected(altered,key.toString('base64url'));
  const malformed=Buffer.from(bytes);malformed[0]^=1;await rejected(malformed,key.toString('base64url'));
  await rejected(bytes,key.toString('base64url')+'=');
  await rejected(bytes,key.toString('base64url').slice(0,42)+'!');
  await rejected(Buffer.alloc(header.length+12+16+512001),key.toString('base64url'));
  function confirmOpen(accept) {
    const response = page.waitForEvent('dialog').then(dialog => accept ? dialog.accept() : dialog.dismiss());
    return Promise.all([response, action.press('Enter')]);
  }
  const invalidProject={schema_version:999,geometry:{name:'Invalid project'}};
  await setFile(seal(invalidProject,key,crypto.randomBytes(12)));await input.fill(key.toString('base64url'));
  await confirmOpen(true);
  await page.locator('#share-error').waitFor({state:'visible'});
  await page.waitForFunction(()=>!document.querySelector('#share-controls').disabled);
  assert.deepEqual(await page.evaluate(()=>window.__sharePreview.document),previous);
  await setFile(bytes);await input.fill(key.toString('base64url'));
  await confirmOpen(false); await page.waitForFunction(()=>!document.querySelector('#share-controls').disabled);
  assert.deepEqual(await page.evaluate(()=>window.__sharePreview.document),previous);
  await confirmOpen(true);await dialog.waitFor({state:'hidden'});
  await page.waitForFunction(()=>window.__sharePreview.document.geometry.name==='Copia cifrata indipendente');
  if (interop) {
    const expected=JSON.parse(fs.readFileSync(path.join(interop,'host-project.json'),'utf8'));
    assert.deepEqual(await page.evaluate(()=>window.__sharePreview.document),expected);
  }
  await page.waitForFunction(()=>!document.querySelector('#share-import-key').value && !document.querySelector('#share-export-key').value);
  assert.equal(await input.inputValue(),'');assert.equal(await exported.inputValue(),'');
  assert.equal((await page.evaluate(()=>JSON.stringify(localStorage))).includes(firstKey),false);
  assert.equal(requests.some(x=>x.includes(firstKey)||x.includes(key.toString('base64url'))),false);
  const dimensions=await page.evaluate(()=>({scroll:document.documentElement.scrollWidth,width:innerWidth}));
  assert.equal(dimensions.scroll,dimensions.width);assert.deepEqual(errors,[]);
  await context.setOffline(false);
}
async function main(){
  if (process.env.BIKECRAFT_SHARE_ZOOM === '1') {
    const customProfile = process.env.BIKECRAFT_SHARE_PROFILE;
    const profile = customProfile || fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-share-zoom-'));
    const context=await chromium.launchPersistentContext(profile, {locale: 'it-IT', channel:process.env.BIKECRAFT_BROWSER_CHANNEL||'chrome',viewport:null,args:['--window-size=1440,1000'],acceptDownloads:true});
    try {
      const page=context.pages()[0] || await context.newPage();
      await page.goto('chrome://settings/');
      await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');
      await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(1));
      await page.goto(base);
      const baseline=await page.evaluate(()=>({width:innerWidth,dpr:devicePixelRatio}));
      await page.goto('chrome://settings/');
      await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==='function');
      await page.evaluate(()=>chrome.settingsPrivate.setDefaultZoom(2));
      await page.goto(base);
      const dimensions=await page.evaluate(()=>({width:innerWidth,height:innerHeight,dpr:devicePixelRatio}));
      assert.ok(Math.abs(dimensions.width*2-baseline.width)<=2);
      assert.equal(dimensions.dpr,baseline.dpr*2);
      await exercise(page,context);
      console.log('Encrypted sharing passed actual Chrome 200% zoom:',JSON.stringify(dimensions));
    } finally {
      await context.close();
      if (!customProfile) fs.rmSync(profile,{recursive:true,force:true});
    }
    return;
  }
  const channel = process.env.BIKECRAFT_BROWSER_CHANNEL;
  const browser = await chromium.launch(channel ? {channel} : {});
  try {const context=await browser.newContext({locale: 'it-IT', viewport:{width:390,height:844},acceptDownloads:true});
    try {await exercise(await context.newPage(),context);} finally {await context.close();}}
  finally {await browser.close();}
  console.log('Encrypted sharing: offline, Node interoperability, atomic rejection and mobile passed.');
}
main().catch(e=>{console.error(e);process.exitCode=1});
