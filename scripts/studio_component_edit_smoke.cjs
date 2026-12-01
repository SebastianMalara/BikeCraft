#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const output = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp/bikecraft-component-edit';
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const base = require('../examples/albarda-custom-assembly.json');
const stemPreset=require('../src/bikecraft/data/component_library.json').presets.find(p=>p.id==='ritchey-31055427033');
const bike = {...base, component_presets:{stem:stemPreset}, front_end:{}, seating:{}, drivetrain:{
  rear_derailleur:{}, front_derailleur:{}, pedal_fit:{right:{}},
}, brakes:{front:{},rear:{kind:'rim'}}, rider:{}};
const cards = [
  ['wheel.front','rim_bsd_mm',4,0], ['wheel.rear','tire_height_mm',0,-4],
  ['fork','fork_offset',4,0], ['headset','spacer_stack_mm',-2,-4],
  ['stem','stem_length_mm',5,-1], ['handlebar','handlebar_rise_mm',0,-4],
  ['saddle','saddle_fore_aft_mm',4,0], ['post','exposed_length_mm',-2,-4],
  ['crankset','crank_length_mm',4,0], ['pedals','pedal_length_mm',3,0],
  ['chainring:0','teeth',0,-3], ['cassette:4','teeth',0,-3], ['front-derailleur','mount_height_mm',-2,-4],
  ['rear-derailleur','cage_length_mm',2,4], ['chain','chain_pitch_mm',0,-1],
  ['shoe_right','fore_aft_mm',4,0], ['brake:front','rotor_diameter_mm',0,-4],
  ['brake:rear','mount_radius_mm',0,-4], ['rider','torso_deg',-3,-3],
];
const equipment = [
  [{rack:{}}, [['rack','deck_height_mm',0,-5]]],
  [{fenders:{front:{},rear:{}}}, [['fender:front','gap_mm',0,-4],['fender:rear','gap_mm',0,-4]]],
  [{accessories:[{id:'bottle'}],pump:{}}, [['accessory:bottle','distance_mm',4,-4],['pump','distance_mm',4,0]]],
  [{rack:{},cargo:{frame_bag:{},rack_load:{},pannier_left:{},pannier_right:{}}},
    [['frame_bag','offset_x_mm',4,0],['rack_load','height_mm',0,-4],['pannier_left','length_mm',4,0],['pannier_right','height_mm',0,-4]]],
  [{cables:{guides:[{id:'a'}],routes:[{id:'housing',waypoints:[[0,-50,100],[250,-20,240]]}]}},
    [['guide:a','distance_mm',4,-4],['route:housing','diameter_mm',0,-1]]],
];

async function run(browser,width,height) {
  const ctx=await browser.newContext({locale:'it-IT', viewport:{width,height}, hasTouch:true,
    deviceScaleFactor:Math.ceil(1650/width)});
  const page=await ctx.newPage();
  const touch=width===390 ? await ctx.newCDPSession(page) : null;
  const dir=path.join(output,String(width));
  await fs.mkdir(dir,{recursive:true});
  const errors=[];
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message);});
  page.on('dialog',d=>d.accept());
  page.setDefaultTimeout(90000);
  await page.addInitScript(()=>document.addEventListener('bikecraft:preview',e=>{
    window.componentPreview=e.detail;
    window.generation=(window.generation || 0)+1;
  }));
  let seq=0;
  const shot=name=>page.screenshot({path:path.join(dir,String(++seq).padStart(3,'0')+'-'+name.replaceAll(':','-')+'.png')});
  const doc=()=>page.evaluate(()=>window.componentPreview.document);
  const ready=()=>page.locator('#save:enabled').waitFor();
  async function next(action) {
    const n=await page.evaluate(()=>window.generation);
    await action();
    await page.waitForFunction(old=>window.generation>old,n);
    await ready();
  }
  async function open(d,name) {
    await next(()=>page.locator('#file').setInputFiles({name:'component.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(d))}));
    await page.locator('#drawing').scrollIntoViewIfNeeded();
    await shot(name);
  }
  const card=page.locator('#drawing-tube-card');
  async function select(id) {
    const part=page.locator('#drawing [data-drawing-component="'+id+'"][tabindex="0"]').first();
    await part.press('Enter');
    await page.locator('#drawing-tube-card[data-component="'+id+'"]:visible').waitFor();
    await shot(id+'-selezione');
  }
  async function value(id,key) {
    return page.evaluate(([id,key])=>window.componentPreview.editable_parts[id].primary.find(f=>f.key===key).value,[id,key]);
  }
  async function drag(id,key,dx,dy) {
    console.log(width,id,key);
    await select(id);
    const node=page.locator('#drawing [data-drag="component/'+id+'/'+key+'"]');
    await node.scrollIntoViewIfNeeded();
    const {x,y,scale}=await node.evaluate(e=>{
      const pt=new DOMPoint(e.cx.baseVal.value,e.cy.baseVal.value).matrixTransform(e.getScreenCTM());
      if(document.elementFromPoint(pt.x,pt.y)!==e) throw Error('Covered handle '+e.dataset.drag+': '+document.elementFromPoint(pt.x,pt.y)?.outerHTML.slice(0,120));
      return {x:pt.x,y:pt.y,scale:e.getScreenCTM().a};
    });
    const before=await value(id,key);
    const original=id==='wheel.front' ? await doc() : null;
    const finger=(type,x,y)=>touch.send('Input.dispatchTouchEvent',{type,touchPoints:type==='touchEnd' ? [] : [{x,y,radiusX:1,radiusY:1}]});
    if(touch) await finger('touchStart',x,y);
    else { await page.mouse.move(x,y); await page.mouse.down(); }
    if(touch) await finger('touchMove',x+dx*scale,y+dy*scale);
    else await page.mouse.move(x+dx*scale,y+dy*scale);
    const tip=page.locator('#drawing-handle-values:visible');
    await tip.waitFor();
    assert.ok((await tip.innerText()).trim());
    if (id==='stem') assert.match(await tip.innerText(), /X dal movimento centrale.*Altezza da terra/);
    await shot(id+'-trascinamento');
    await next(()=>touch ? finger('touchEnd') : page.mouse.up());
    assert.notEqual(await value(id,key),before,id);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await shot(id+'-rilascio');
    if (original) {
      const released=await doc();
      await next(()=>page.locator('#undo-edit').press('Enter'));
      assert.deepEqual(await doc(),original);
      await shot('ruota-annulla');
      await next(()=>page.locator('#redo-edit').press('Enter'));
      assert.deepEqual(await doc(),released);
      await shot('ruota-ripeti');
    }
  }
  try {
    await page.goto(url);await ready();await shot('inizio');
    const banner=page.locator('#static-demo-banner button');
    if(await banner.isVisible()) { await banner.click();await shot('disegno'); }
    await open(bike,'montata');
    const rim=page.locator('[data-wheel="wheel.front"] circle').first();
    const hit=await rim.evaluate(el=>{
      const matrix=el.getScreenCTM(),length=el.getTotalLength();
      for(let i=0;i<180;i++) {
        const {x,y}=el.getPointAtLength(length*i/180).matrixTransform(matrix);
        if(document.elementFromPoint(x,y)?.closest('[data-drawing-component="wheel.front"]')) return {x,y};
      }
      throw Error('Front wheel has no exposed selectable stroke');
    });
    if(touch) await page.touchscreen.tap(hit.x,hit.y); else await page.mouse.click(hit.x,hit.y);
    await page.locator('#drawing-tube-card[data-component="wheel.front"]:visible').waitFor();
    await shot('ruota-puntatore');
    for (const record of cards) {
      // Earlier drags preserve their camera. Fit the tall rider for this separate edit.
      if (record[0] === 'rider') await page.locator('#drawing').press('0');
      await drag(...record);
    }
    await select('stem');
    const before=await doc();
    const input=card.locator('[data-component-field="stem_length_mm"]');
    assert.ok(await card.getByText(stemPreset.name,{exact:true}).isVisible());
    const reference=Object.values(stemPreset.evidence).find(e=>e.reference).reference;
    assert.ok(await card.locator('a').evaluateAll((links,url)=>links.some(l=>l.href===url),reference));
    await input.fill('-2000');await input.press('Enter');
    await page.waitForFunction(()=>{const e=document.querySelector('[data-component-field="stem_length_mm"]');return !e.validity.valid || e.getAttribute('aria-invalid')==='true';});
    assert.deepEqual(await doc(),before);
    await shot('valore-rifiutato');
    await next(async()=>{await input.fill('96');await input.press('Tab');});
    assert.equal(await page.evaluate(()=>document.activeElement.dataset.componentField),'stem_angle_deg');
    const edited=await doc();
    assert.equal(edited.front_end.stem_length_mm,96);
    await shot('attacco-valore');
    await next(()=>page.locator('#undo-edit').press('Enter'));
    assert.deepEqual(await doc(),before);
    await shot('annulla');
    await next(()=>page.locator('#redo-edit').press('Enter'));
    assert.deepEqual(await doc(),edited);
    await shot('ripeti');
    await select('stem');
    const stem=page.locator('[data-drag="component/stem/stem_length_mm"]');
    await next(()=>stem.press('ArrowRight'));
    assert.equal((await doc()).front_end.stem_length_mm,97);
    await shot('freccia');
    const [download]=await Promise.all([page.waitForEvent('download'),page.locator('#save').press('Enter')]);
    await open(JSON.parse(await fs.readFile(await download.path(),'utf8')),'riaperto');
    assert.equal((await doc()).front_end.stem_length_mm,97);
    await select('stem');
    await card.locator('.tube-actions > button[data-open-part]').press('Enter');
    await page.locator('#panel-stem[open]').waitFor();
    assert.equal(await page.locator('#front-end-stem_length_mm').evaluate(e=>e===document.activeElement),true);
    await shot('campo-pannello');
    await page.keyboard.press('Escape');
    await select('rider');
    await card.locator('[data-open-part]').press('Enter');
    await page.waitForFunction(()=>document.activeElement?.id==='rider-torso');
    await shot('campo-ciclista');
    await page.locator('#rider-close').press('Enter');
    await page.locator('#rider-dialog').waitFor({state:'hidden'});
    await next(()=>page.locator('#lock-frame').press('Enter'));
    await select('stem');
    assert.ok(await input.isDisabled());
    await stem.press('ArrowRight');
    assert.equal((await doc()).front_end.stem_length_mm,97);
    await shot('blocco');
    await next(()=>page.locator('#lock-frame').press('Enter'));
    await next(()=>page.locator('[data-view="cockpit"]').click());
    await drag('handlebar','handlebar_width_mm',0,-4);
    const sideView = page.locator('[data-view="side"]');
    await next(()=>width===390 ? sideView.tap() : sideView.click());
    assert.equal(await page.locator('#drawing').getAttribute('data-projection'),'side');
    for(const [config,records] of equipment) {
      await open({...base,...config},records[0][0]+'-montato');
      for(const record of records) await drag(...record);
    }
    assert.deepEqual(errors,[]);
    console.log('PASS component editing',width,height);
  } catch(err) {
    await shot('errore');
    console.error(await page.locator('#status').innerText());
    throw err;
  } finally { await ctx.close(); }
}

(async()=>{
  const browser=await chromium.launch();
  try {
    for(const [w,h] of [[1366,768],[390,844]])
      if(!process.env.BIKECRAFT_WIDTH || Number(process.env.BIKECRAFT_WIDTH)===w) await run(browser,w,h);
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
