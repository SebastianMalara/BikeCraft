#!/usr/bin/env node
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const out = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp/bikecraft-floating';
const fixture = path.join(__dirname, '../examples/mixte-mounted-assembly-study.json');
const sessionKey = 'bikecraft.palettes';
const layoutKey = 'bikecraft.paletteLayout';
const near = (a, b) => assert.ok(Math.abs(a - b) < 1, `${a} vs ${b}`);
const panel = (page, id) => page.locator('#panel-' + id);
const header = p => p.locator(':scope > summary');
const pin = p => p.locator(':scope > .palette-pin');
const handle = (p, edge) => p.locator(`.palette-resize[data-edge="${edge}"]`);
const settle = page => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
const overlap = (a, b) => a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
function same(a, b) {
  for (const key of ['x', 'y', 'width', 'height']) near(a[key], b[key]);
}
async function drawing(page) {
  return page.locator('#drawing').evaluate(el => {
    const svg = el.querySelector('svg');
    // Focusing a part can scroll the page. Compare the drawing in document coordinates.
    const pageBox = element => {
      const {x,y,width,height} = element.getBoundingClientRect();
      return {x:x+scrollX,y:y+scrollY,width,height};
    };
    return {rect:pageBox(el), svg:pageBox(svg), viewBox:svg.getAttribute('viewBox')};
  });
}
async function open(p) {
  assert.equal(await p.evaluate(el => el.open), false);
  await header(p).press('Enter');
  await p.waitFor();
  await settle(p.page());
}
async function drag(page, point, dx, dy) {
  await page.mouse.move(point.x, point.y);
  await page.mouse.down();
  await page.mouse.move(point.x + dx, point.y + dy, {steps:8});
  await page.mouse.up();
  await settle(page);
}
const middle = ({x,y,width,height}) => ({x:x+width/2,y:y+height/2});
const shot = (page, label) => page.screenshot({path:path.join(out, label + '.png')});

async function load(page) {
  await page.goto(url);
  await page.locator('#save:enabled').waitFor({state:'attached'});
  const banner = page.locator('#static-demo-banner button');
  if (await banner.isVisible()) await banner.press('Enter');
  await page.locator('#file').setInputFiles(fixture);
  await page.waitForFunction(() => window.floatingDocument?.assembly_version === 1 && !document.querySelector('#save').disabled);
  await page.evaluate(() => scrollTo(0, 0));
  await settle(page);
}
async function observe(context) {
  await context.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
    window.floatingDocument = event.detail.document;
  }));
}
async function desktop(page, width, height) {
  const prefix = width + 'x' + height;
  const a = panel(page,'drivetrain'), b = panel(page,'cockpit'), stem = panel(page,'stem');
  const project = structuredClone(await page.evaluate(() => window.floatingDocument));
  const initial = await drawing(page);
  const unchanged = async () => assert.deepEqual(await drawing(page), initial);
  await shot(page,prefix+'-disegno');
  await open(stem);
  const stemBox = await stem.boundingBox();
  near(stemBox.x+(stemBox.width/2),width/2);
  near(stemBox.y+(stemBox.height/2),height/2);
  await unchanged();
  await shot(page,prefix+'-attacco-centrato');
  await header(stem).press('Escape');
  await unchanged();
  await open(a);
  const home = await a.boundingBox();
  near(home.x+(home.width/2),width/2);
  near(home.y+(home.height/2),height/2);
  await shot(page,prefix+'-trasmissione-centrata');
  for (const edge of ['n','ne','e','se','s','sw','w','nw']) {
    await header(a).press('Alt+Home');
    const dx = edge.includes('w') ? -30 : edge.includes('e') ? 30 : 0;
    const dy = edge.includes('n') ? -24 : edge.includes('s') ? 24 : 0;
    await drag(page,middle(await handle(a,edge).boundingBox()),dx,dy);
    const box = await a.boundingBox();
    const growLeft = dx < 0 ? Math.min(-dx, home.x - 8) : 0;
    const growRight = dx > 0 ? Math.min(dx, width - 8 - home.x - home.width) : 0;
    const growTop = dy < 0 ? Math.min(-dy, home.y - 8) : 0;
    const growBottom = dy > 0 ? Math.min(dy, height - 8 - home.y - home.height) : 0;
    assert.ok(box.x >= 8 && box.x+box.width <= width-7 && box.y >= 8 && box.y+box.height <= height-7);
    near(box.x,home.x - growLeft);
    near(box.y,home.y - growTop);
    near(box.width,home.width + growLeft + growRight);
    near(box.height,home.height + growTop + growBottom);
    await unchanged();
    await shot(page,prefix+'-ridimensionata-'+edge);
  }
  await header(a).press('Alt+Home');
  await header(a).focus();
  await page.keyboard.press('Tab');
  assert.equal(await pin(a).evaluate(el => el === document.activeElement),true);
  await handle(a,'se').press('Shift+ArrowDown');
  const grownHeight = Math.min(home.height + 64, height - 8 - home.y);
  near((await a.boundingBox()).height,grownHeight);
  await handle(a,'se').press('Shift+ArrowUp');
  near((await a.boundingBox()).height,grownHeight-64);
  await handle(a,'se').press('ArrowLeft');
  near((await a.boundingBox()).width,home.width-16);
  await drag(page,middle(await handle(a,'e').boundingBox()), 680 - (await a.boundingBox()).width,0);
  assert.equal(await a.getAttribute('data-panel-layout'),'tall');
  const body = a.locator('.section-content');
  assert.equal(await body.evaluate(el=>el.scrollWidth-el.clientWidth),0);
  await unchanged();
  await shot(page,prefix+'-trasmissione-formato-alto');
  await header(a).press('Alt+Home');

  const head = await header(a).boundingBox();
  const projectBar = await page.locator('main > .project').boundingBox();
  await drag(page,{x:head.x+100,y:head.y+20},0,projectBar.y+10-head.y);
  assert.ok(overlap(await a.boundingBox(),projectBar),'A panel can cover the project bar');
  await unchanged();
  await shot(page,prefix+'-trasmissione-sopra-barra');
  await header(a).press('Alt+Home');
  await open(b);
  assert.ok(overlap(await a.boundingBox(),await b.boundingBox()),'Centred panels can overlap');
  assert.ok((await b.boundingBox()).y >= (await header(a).boundingBox()).y +
    (await header(a).boundingBox()).height - 1,'Cascade exposes the earlier heading');
  await shot(page,prefix+'-cascata');
  const bHead = await header(b).boundingBox();
  await drag(page,{x:bHead.x+110,y:bHead.y+20},home.x-bHead.x,home.y-bHead.y);
  assert.ok(overlap(await header(a).boundingBox(),await b.boundingBox()),'Manual placement can cover the earlier heading');
  await shot(page,prefix+'-sopra-altra-scheda');
  await header(b).press('Escape');

  const restoredHead = await header(a).boundingBox();
  await drag(page,{x:restoredHead.x+120,y:restoredHead.y+24},-80,-104);
  await handle(a,'s').press('ArrowDown');
  const saved = await a.boundingBox();
  await pin(a).click();
  assert.equal(await pin(a).getAttribute('aria-pressed'),'true');
  assert.equal(await handle(a,'s').isVisible(),false);
  await header(a).press('Alt+ArrowUp');
  same(await a.boundingBox(),saved);
  for (const [name, selector] of [['seat_tube','[data-tube=seat_tube]:not([data-seat-sleeve])'],
    ['down_tube','[data-tube=down_tube]'],['wheel.front','[data-drawing-component="wheel.front"]']]) {
    const member = page.locator('#drawing '+selector).first();
    await member.press('Enter');
    await page.locator('#drawing-tube-card:visible').waitFor();
    await settle(page);
    same(await a.boundingBox(),saved);
    await unchanged();
    await shot(page,prefix+'-fissata-selezione-'+name);
    await page.keyboard.press('Escape');
  }
  await open(stem);
  same(await a.boundingBox(),saved);
  await unchanged();
  await shot(page,prefix+'-fissata-con-attacco');
  await header(stem).press('Escape');
  await header(a).press('Escape');
  assert.deepEqual(await page.evaluate(() => window.floatingDocument),project);

  // A fresh tab has no open set and still restores the browser's pin and size on reopening.
  const newTab = await page.context().newPage();
  try {
    await load(newTab);
    const reopened = panel(newTab,'drivetrain');
    assert.equal(await reopened.evaluate(el => el.open),false);
    await open(reopened);
    assert.equal(await pin(reopened).getAttribute('aria-pressed'),'true');
    same(await reopened.boundingBox(),saved);
    await shot(newTab,prefix+'-nuova-sessione');
    await pin(reopened).press('Enter');
    assert.equal(await pin(reopened).getAttribute('aria-pressed'),'false');
    same(await reopened.boundingBox(),saved);
    await pin(reopened).press('Enter');
    assert.equal(await pin(reopened).getAttribute('aria-pressed'),'true');
    await newTab.locator('#open-preferences').press('Enter');
    await newTab.locator('#reset-palette-layout').press('Space');
    await newTab.locator('#preferences-save').press('Enter');
    assert.deepEqual(await newTab.evaluate(key=>JSON.parse(localStorage.getItem(key)).panels,layoutKey),{});
    assert.equal(await reopened.evaluate(el => el.open),true);
    assert.equal(await pin(reopened).getAttribute('aria-pressed'),'false');
    same(await reopened.boundingBox(),home);
    await shot(newTab,prefix+'-disposizione-ripristinata');

    // At the right/lower edge the panel may extend out of the window. The close target remains visible.
    const r = await header(reopened).boundingBox();
    await drag(newTab,{x:r.x+70,y:r.y+20},width-2-(r.x+70),height-2-(r.y+20));
    const atEdge = await reopened.boundingBox();
    const atEdgeHeader = await header(reopened).boundingBox();
    assert.ok(atEdge.x + atEdge.width > width && atEdge.y + atEdge.height > height);
    assert.ok(width-atEdge.x >= 48 && atEdgeHeader.y+atEdgeHeader.height <= height);
    await shot(newTab,prefix+'-recuperabile-al-bordo');
    await newTab.mouse.click(width-27,atEdgeHeader.y+atEdgeHeader.height/2);
    assert.equal(await reopened.evaluate(el=>el.open),false);
    await newTab.evaluate(()=>scrollTo(0,0));
    assert.deepEqual(await drawing(newTab),initial);
    await shot(newTab,prefix+'-chiusa-dal-bordo');
  } finally {await newTab.close();}
}
async function mobile(page) {
  const initial = await drawing(page);
  assert.ok(initial.svg.height > 200 && initial.rect.y + initial.rect.height < 844);
  for (const id of ['drivetrain','headset']) {
    const p = panel(page,id);
    await open(p);
    assert.equal(await p.getAttribute('data-panel-layout'),'tall');
    assert.equal(await p.locator('.palette-resize:visible, .palette-pin:visible').count(),0);
    assert.deepEqual(await drawing(page),initial);
    await shot(page,'390x844-'+id);
    await header(p).press('Escape');
    assert.deepEqual(await drawing(page),initial);
  }
}
async function migrate(browser, version, state, width, height) {
  const page = await browser.newPage({locale:'it-IT',viewport:{width,height},deviceScaleFactor:width===390?5:2});
  try {
    await observe(page.context());
    await page.addInitScript(({key,state})=>sessionStorage.setItem(key,JSON.stringify(state)),{key:sessionKey,state});
    await load(page);
    for (const id of state.open) {
      const p = page.locator('#'+id);
      assert.equal(await p.evaluate(el=>el.open),true);
      if (width < 761 && !await p.evaluate(el=>el.classList.contains('palette-front'))) {
        await page.locator('.palette-front .panel-switcher select').selectOption(id);
      }
      const rect = await p.boundingBox();
      assert.ok(rect.x >= 7 && rect.y >= 0 && rect.x+rect.width <= width-7 && rect.y+rect.height <= height+1,
        `${version}, ${id}, ${JSON.stringify(rect)}`);
    }
    await shot(page,`migrazione-${version}-${width}`);
  } finally {await page.close();}
}
async function touch(browser, width, height) {
  const page = await browser.newPage({locale:'it-IT',viewport:{width,height},hasTouch:true,
    deviceScaleFactor:Math.ceil(Math.max(1650/width,962/height))});
  try {
    await observe(page.context());
    await load(page);
    const p = panel(page,'headset');
    await open(p);
    const before = await p.boundingBox();
    const {x,y} = middle(await handle(p,'se').boundingBox());
    const session = await page.context().newCDPSession(page);
    await session.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y}]});
    await session.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:x+30,y:y+30}]});
    await session.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
    await settle(page);
    const after = await p.boundingBox();
    near(after.width,before.width+30);
    near(after.height,before.height+30);
    await shot(page,`${width}x${height}-ridimensionata-tocco`);
  } finally {await page.close();}
}
(async () => {
  await fs.mkdir(out,{recursive:true});
  const browser = await chromium.launch();
  const reports = [];
  try {
    for (const [width,height] of [[1366,768],[1920,1080],[390,844]]) {
      const context = await browser.newContext({locale:'it-IT',viewport:{width,height},deviceScaleFactor:width===390?5:2});
      await observe(context);
      try {
        const page = await context.newPage();
        const errors=[];
        page.on('pageerror',e=>{errors.push(e.message);console.error(e);});
        await load(page);
        if (width >= 761) await desktop(page,width,height);
        else await mobile(page);
        assert.deepEqual(errors,[]);
        reports.push(width+' × '+height);
      } finally {await context.close();}
    }
    const wheels = {'panel-wheels':{x:2500,y:1600}};
    const old = {open:['panel-wheels','panel-drivetrain'],positions:{...wheels,'panel-drivetrain':{x:1150,y:900}}};
    const wide = {...old,positions:wheels,placed:{'panel-drivetrain':{x:16,y:450,layout:'wide',anchored:true}}};
    await migrate(browser,'1.0',old,1366,768);
    for (const [w,h] of [[1366,768],[1920,1080],[390,844]]) await migrate(browser,'1.1',wide,w,h);
    for (const [w,h] of [[1366,768],[844,390]]) await touch(browser,w,h);
    console.log('PASS floating panels, drawing invariant, migration and touch:',reports.join(', '));
  } finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
