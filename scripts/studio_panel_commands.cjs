// Exercise the commands supplied by the live cards, including collapsed advanced sections.
// Each document-changing command starts with its own copy of the fixture.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');

async function auditPanelCommands(browser, url, fixture, directory) {
  const page = await browser.newPage({locale:'it-IT', viewport:{width:1650,height:962}});
  const reports = [], errors = [];
  // Verify the destination of catalog links without making the offline gate depend on vendor servers.
  const origin = new URL(url).origin;
  await page.context().route(u => /^https?:$/.test(u.protocol) && u.origin !== origin,
    route => route.fulfill({contentType:'text/plain', body:'Catalog reference'}));
  page.context().on('page', reference => reference.close());
  let downloads = 0, confirmations = 0;
  page.on('pageerror', e => errors.push(e.message));
  page.on('download', () => downloads++);
  page.on('dialog', async dialog => { confirmations++; await dialog.accept(); });
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', e => {
    window.commandDocument = e.detail.document;
    window.commandRevision = (window.commandRevision || 0) + 1;
  }));
  // Panel chrome has its own gesture, persistence and focus smoke.
  const controls = 'button:not(.palette-resize, .palette-pin), a[href], [role="button"]:not(button), summary';
  async function reset(project) {
    await page.waitForFunction(()=>!document.querySelector('#open').disabled);
    const revision = await page.evaluate(()=>window.commandRevision);
    await page.locator('#file').setInputFiles({name:'commands.json',mimeType:'application/json',
      buffer:Buffer.from(JSON.stringify(project))});
    await page.waitForFunction(before => window.commandRevision > before && !document.querySelector('#save').disabled,
      revision, {timeout:60000});
  }
  async function activateCard(id, state) {
    const card = page.locator('#' + id);
    if (!await card.evaluate(n => n.open)) await card.locator(':scope > summary').press('Enter');
    else if (!await card.evaluate(n => n.classList.contains('palette-front'))) {
      await card.locator('..').locator('.slot-label').press('Enter');
    }
    // The posture study appears after the rider solver returns, separately from the frame preview.
    if (id === 'panel-rider') {
      if (state === 'mounted') await card.locator('#rider-download:enabled').waitFor();
      else await card.locator('#rider-status').filter({hasText:'Aggiungi nel progetto'}).waitFor();
    }
    return card;
  }
  function fingerprint() {
    const front = document.querySelector('.palette-front');
    return JSON.stringify([document.body.innerText, front?.id,
      [...document.querySelectorAll('details[open],dialog[open]')].map(n=>n.id || n.firstElementChild?.textContent),
      [...(front?.querySelectorAll('[aria-pressed],input:checked,input[readonly]') || [])].map(n=>[n.id,n.getAttribute('aria-pressed')]),
      [...document.querySelectorAll('.drive-track')].map(n=>Math.round(n.scrollLeft)),
      window.commandDocument]);
  }
  try {
    await page.goto(url);
    await page.locator('#save:enabled').waitFor();
    if (await page.locator('#static-demo-banner').isVisible()) await page.locator('#static-demo-banner button').press('Enter');
    const mounted = JSON.parse(await fs.readFile(fixture,'utf8'));
    mounted.rack = {deck_offset_mm:150,deck_height_mm:370,deck_thickness_mm:16};
    mounted.accessories = require('../tests/fixtures/core_contract/v1/cnc_boss_drill.json').accessories.filter(mount => mount.tube === 'down_tube');
    mounted.cables = {guides:[{id:'entry',kind:'port',distance_mm:90}],
      routes:[{id:'line',waypoints:[[0,0,0],{guide:'entry'}]}]};
    const empty = await page.evaluate(()=>window.commandDocument);
    for (const [state, project] of [['empty',empty],['mounted',mounted]]) {
      await reset(project);
      const original = await page.evaluate(()=>JSON.stringify(window.commandDocument));
      const ids = await page.locator('.inspector-section').evaluateAll(cards=>cards.map(n=>n.id));
      assert.equal(ids.length,18);
      for (const id of ids) {
        console.log('Panel commands', state, id);
        const card = await activateCard(id, state);
        const nodes = card.locator(controls);
        // Use a stable selector for each action. Dynamic rows may be recreated on undo or import.
        const inventory = await nodes.evaluateAll(list => list.flatMap((n,i) => {
          if (n.closest('[hidden],dialog:not([open])') || n === n.closest('.inspector-section').firstElementChild) return [];
          const path = [];
          let ancestor = n;
          while (!ancestor.id) {
            const siblings = [...ancestor.parentElement.children].filter(s=>s.localName===ancestor.localName);
            path.unshift(ancestor.localName + ':nth-of-type(' + (1 + siblings.indexOf(ancestor)) + ')');
            ancestor = ancestor.parentElement;
          }
          path.unshift('#' + CSS.escape(ancestor.id));
          const selector = path.join(' > ');
          return [{i,selector,name:n.getAttribute('aria-label') || n.textContent.trim() || n.getAttribute('title')}];
        }));
        for (const {i,selector,name} of inventory) {
          await activateCard(id, state);
          const node = page.locator(selector);
          // Open the containing disclosures, including mutually exclusive component sections.
          await node.evaluate(n => {
            const parents=[];
            for(let p=n.parentElement;p && !p.classList.contains('inspector-section');p=p.parentElement) {
              if(p.tagName==='DETAILS' && p.firstElementChild!==n) parents.unshift(p);
            }
            for(const p of parents) p.open=true;
          });
          if (!await node.isVisible()) continue;
          const record = {state,id,name,selector};
          if (await node.isDisabled()) {
            const reason = await node.evaluate(n => [n.title,...(n.getAttribute('aria-describedby') || '').split(' ').map(id=>document.getElementById(id)?.textContent)].filter(Boolean).join(' ').trim());
            reports.push({...record,result:reason?'disabled':'missing reason',reason});
            continue;
          }
          if (await node.evaluate(n=>n.matches('a[target="_blank"]'))) {
            const href = await node.evaluate(n=>n.href);
            const destination = new URL(href);
            destination.hash = '';
            await node.focus();
            await Promise.all([page.context().waitForEvent('request', request=>
              request.isNavigationRequest() && request.url() === destination.href), page.keyboard.press('Enter')]);
            reports.push({...record,result:'opened reference',href});
            continue;
          }
          await node.focus();
          const nativeButton = await node.evaluate(n=>{
            window.commandTarget = n;
            return n.matches('button');
          });
          const before = await page.evaluate(fingerprint);
          const nativeEvents=downloads+confirmations;
          await node.press('Enter');
          const changed = async () => {
            if (nativeEvents !== downloads+confirmations || before !== await page.evaluate(fingerprint)) return true;
            return page.evaluate(()=>document.activeElement !== window.commandTarget && document.activeElement !== document.body);
          };
          let effect = await changed();
          for(let n=0;!effect && n<6;n++) {
            await page.waitForTimeout(100);
            effect=await changed();
          }
          reports.push({...record,result:effect?'activated':'no effect'});
          if (process.env.BIKECRAFT_UX_ARTIFACTS) await page.screenshot({path:path.join(directory,
            state+'-'+id+'-'+String(i).padStart(3,'0')+'.png')});
          for (const dialog of await page.locator('dialog:modal').all()) await dialog.press('Escape');
          // Clearing a ruler, changing parts or opening an editor can replace controls
          // without editing the document. Give the next action the original UI as well.
          if (nativeButton || await page.locator('dialog:modal').count() ||
              await page.evaluate(original=>JSON.stringify(window.commandDocument)!==original,original)) {
            await reset(project);
          }
        }
        if (await card.evaluate(n=>n.open)) await card.locator(':scope > summary').press('Enter');
        await fs.writeFile(path.join(directory,'panel-commands.json'),JSON.stringify(reports,null,2));
      }
    }
    console.log(reports.length + ' panel commands checked');
    assert.deepEqual(errors,[]);
    assert.deepEqual(reports.filter(x=>['no effect','missing reason'].includes(x.result)),[]);
  } catch (error) {
    console.error('Last command', reports.at(-1), 'Studio status', await page.locator('#status').textContent(), errors);
    throw error;
  } finally { await page.close(); }
}
module.exports={auditPanelCommands};
