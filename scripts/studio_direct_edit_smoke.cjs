#!/usr/bin/env node
// Real pointer drags, keyboard selection and file round trips on the two Studio editions.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-direct-edit";
const ready = page => page.waitForFunction(() => !document.querySelector("#save").disabled);
const snapshot = page => page.evaluate(() => window.lastDrawing);
const frame = d => (d.frame ?? d).geometry;

async function checkCompactCard(card,width,selector='[data-tube="seat_tube"]') {
  await card.locator(".tube-missing:visible").waitFor();
  const summary=await card.locator(".tube-missing").innerText();
  for (const field of ["ingombro assiale campionato","grezzo","materiale","massa","sgolature"]) {
    assert.ok(summary.includes(field),field);
  }
  assert.equal((await card.innerText()).match(/Non definit[oi]/g)?.length,1);
  assert.ok((await card.ariaSnapshot()).includes(summary));
  const metrics=await card.evaluate((el,selector)=>{
    const box=el.getBoundingClientRect();
    const drawing=document.querySelector("#drawing");
    const tube=drawing.querySelector(selector);
    const obstacles=[tube,...drawing.querySelectorAll("[data-drag]")];
    return {
      height:box.height,width:box.width,drawingHeight:drawing.getBoundingClientRect().height,
      clipped:el.scrollHeight-el.clientHeight,
      withinViewport:box.left>=0 && box.top>=0 && box.right<=innerWidth && box.bottom<=innerHeight,
      covered:obstacles.filter(node=>{
        const r=node.getBoundingClientRect();
        return box.left<r.right && box.right>r.left && box.top<r.bottom && box.bottom>r.top;
      }).map(node=>node.dataset.drag ?? selector),
      valueSize:getComputedStyle(el.querySelector("dd")).fontSize,
      labelSize:getComputedStyle(el.querySelector("dt")).fontSize,
    };
  },selector);
  assert.deepEqual(metrics.covered,[]);
  assert.ok(metrics.withinViewport && metrics.width<=312 && metrics.clipped<=1,JSON.stringify(metrics));
  assert.equal(metrics.valueSize,metrics.labelSize);
  if (width===1366) assert.ok(metrics.height<=metrics.drawingHeight/4,JSON.stringify(metrics));
  return metrics;
}

async function run(browser,width,height) {
  const context=await browser.newContext({viewport:{width,height},deviceScaleFactor:Math.ceil(1650/width),locale:"it-IT",hasTouch:true});
  const page=await context.newPage();
  const touch=width===390 ? await context.newCDPSession(page) : null;
  const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  page.on("dialog",d=>d.accept());
  await page.addInitScript(()=>document.addEventListener("bikecraft:preview",e=>{window.lastDrawing=e.detail;window.generation=(window.generation||0)+1;}));
  let sequence=0;
  const shot=async name=>page.screenshot({path:path.join(output,width+"-"+String(++sequence).padStart(3,"0")+"-"+name+".png")});
  const next=async action=>{
    const n=await page.evaluate(()=>window.generation);
    await action();
    await page.waitForFunction(old=>window.generation>old,n);
    await ready(page);
  };
  const open=async doc=>{
    await next(()=>page.locator("#file").setInputFiles({name:"studio.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(doc))}));
    await page.locator("#drawing").scrollIntoViewIfNeeded();
  };
  const handle=id=>page.locator('#drawing [data-drag="'+id+'"]');
  async function point(el){
    await el.scrollIntoViewIfNeeded();
    // Choose an exposed physical point, also for concentric projected nodes.
    return el.evaluate(e=>{
      const r=e.getBoundingClientRect();
      for (const dx of [0,-.3,.3,-.45,.45]) for (const dy of [0,-.3,.3,-.45,.45]){
        const x=r.x+r.width*(.5+dx),y=r.y+r.height*(.5+dy);
        if(e.contains(document.elementFromPoint(x,y))) return {x,y};
      }
      throw new Error("No exposed pointer target: "+e.outerHTML.slice(0,150));
    });
  }
  async function drag(id,dx,dy,{escape=false,snap=false,reject=false}={}){
    const start=await snapshot(page);
    const p=await point(handle(id));
    const scale=await handle(id).evaluate(e=>e.getScreenCTM().a);
    const n=await page.evaluate(()=>window.generation);
    const sequenceDrag=snap && id==="head";
    if (sequenceDrag) await shot("gesto-inizio");
    const touchEvent=(type,x,y)=>touch.send("Input.dispatchTouchEvent",{type,
      touchPoints:type==="touchEnd" ? [] : [{x,y,radiusX:2,radiusY:2}],
      modifiers:snap ? 8 : 0});
    const travel=(x,y)=>touch ? touchEvent("touchMove",x,y) : page.mouse.move(x,y);
    if (touch) await touchEvent("touchStart",p.x,p.y);
    else {await page.mouse.move(p.x,p.y);await page.mouse.down();}
    if(snap) await page.keyboard.down("Shift");
    if (sequenceDrag) {
      await travel(p.x+dx*scale/2,p.y+dy*scale/2);
      await page.waitForFunction(v=>Number(document.querySelector("#field-reach").value)!==v,start.controls.reach);
      await shot("gesto-intermedio");
    }
    await travel(p.x+dx*scale,p.y+dy*scale);
    if (sequenceDrag) await page.waitForFunction(v=>Number(document.querySelector("#field-reach").value)===v,Math.round(start.controls.reach+dx));
    if(reject) await page.waitForFunction(()=>document.querySelector("#status").classList.contains("error"));
    else await page.locator("#drawing-handle-values:not([hidden])").waitFor({timeout:12000});
    await shot("drag-"+id.replaceAll(":","-"));
    if(escape) await page.keyboard.press("Escape");
    if (touch) await touchEvent("touchEnd"); else await page.mouse.up();
    if(snap) await page.keyboard.up("Shift");
    await ready(page);
    if(!reject) await page.waitForFunction(old=>window.generation>old,n);
    const result=await snapshot(page);
    if(escape || reject) assert.deepEqual(result.document,start.document,id);
    else assert.notDeepEqual(frame(result.document),frame(start.document),id);
    return result;
  }
  try {
    await page.goto(url);
    await ready(page);
    await shot("iniziale");
    const editionNote=page.locator("#static-demo-banner button");
    if (await editionNote.isVisible()) {
      await editionNote.click();
      await shot("avviso-edizione-chiuso");
    }
    const baseline={name:"Prova modifica diretta",seat_bend_offset:0,chainstay_layout:"tubular",seat_joint_inset:30};
    await open(baseline);
    await shot("telaio");
    const first=await snapshot(page);
    const moved=await drag("head",8,-5,{snap:true});
    assert.equal(moved.controls.reach,Math.round(moved.controls.reach));
    await next(()=>page.locator("#undo-edit").press("Enter"));
    assert.deepEqual((await snapshot(page)).document,first.document);
    assert.ok(await page.locator("#undo-edit").isDisabled());
    await shot("annulla");
    await drag("head",6,1,{escape:true});
    for(const id of ["head_bottom","seat_top","rear","bb","top_head_joint","down_head_joint","top_seat_joint"]) await drag(id,3,-2);
    await next(()=>handle("seat_top").press("ArrowLeft"));
    await shot("tastiera");
    let d=(await snapshot(page)).document;
    d.constraints.locked_fields=["reach"];
    await open(d);
    const reach=(await snapshot(page)).controls.reach;
    assert.equal((await drag("head",5,-3)).controls.reach,reach);
    await drag("head",8,0,{reject:true});
    assert.match(await page.locator("#status").textContent(),/reach/i);
    await open(baseline);
    const tube=page.locator('#drawing [data-tube="seat_tube"]').first();
    const tp=await point(tube);
    await page.mouse.move(tp.x,tp.y);
    const card=page.locator("#drawing-tube-card");
    await card.waitFor();
    await page.waitForFunction(()=>document.querySelector("#drawing-tube-card dd")?.textContent.includes("mm"));
    assert.equal(await card.locator("input,select,textarea").count(),0);
    await checkCompactCard(card,width);
    await shot("scheda-hover");
    await page.touchscreen.tap(tp.x,tp.y);
    await card.locator('[data-bend-add="seat_tube"]').waitFor();
    const compact=await checkCompactCard(card,width);
    console.log("Pinned seat card at "+width+": "+JSON.stringify(compact));
    await shot("scheda-tocco");
    await next(()=>card.locator("[data-bend-add]").click());
    assert.equal((await snapshot(page)).effective_geometry.seat_bend_offset,10);
    for(const summary of await page.locator(".inspector-section[open] > summary").all()) await summary.click();
    await drag("bend:seat_tube:0",4,-3);
    const curved=await snapshot(page);
    const [download]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
    const saved=JSON.parse(await fs.readFile(await download.path(),"utf8"));
    assert.deepEqual(frame(saved),frame(curved.document));
    await fs.writeFile(path.join(output,"curved-frame.json"),JSON.stringify(saved,null,2));
    await open(saved);
    await tube.press("Enter");
    await card.locator("[data-bend-remove]").waitFor();
    await shot("scheda-tastiera");
    await next(()=>card.locator("[data-bend-remove]").click());
    assert.equal((await snapshot(page)).effective_geometry.seat_bend_offset,0);
    await shot("piega-rimossa");
    const topology=JSON.parse(await fs.readFile(path.resolve(__dirname,"../examples/mixte-hosted-joint-study.json")));
    topology.topology.joints.push({id:"libero",position_mm:[80,20,240]});
    topology.rear_triangle.bridges={chain_bridge:{from_dropout_mm:340,diameter_mm:14,wall_mm:1}};
    await open(topology);
    await drag("joint:libero",4,2);
    await drag("joint:mixte-left",4,2);
    await drag("extra:cross-left:start",2,-4);
    await next(()=>page.locator('[data-view="top"]').click());
    await drag("axle:left",3,-1);
    await drag("bb:drive",0,2);
    await drag("stay:chain_drive:start",1,2);
    await drag("stay:chain_drive:end",1,2);
    await drag("bridge:chain_bridge:end",3,0);
    await drag("bridge:chain_bridge:start",3,0);
    await shot("pianta");
    const addAndRemove=async (selector,id,dx,dy)=>{
      const el=page.locator(selector).first();
      await el.press("Enter");
      await next(()=>card.locator("[data-bend-add]").click());
      await drag("bend:"+id+":0",dx,dy);
      if (id==="top_tube") await fs.writeFile(path.join(output,"catalog-curved.json"),JSON.stringify((await snapshot(page)).document,null,2));
      await el.press("Enter");
      await next(()=>card.locator("[data-bend-remove]").first().click());
    };
    await addAndRemove('#drawing [data-rear-part="chain_drive"]',"chainstay_drive",2,1);
    await addAndRemove('#drawing [data-rear-part="chain_bridge"]',"chain_bridge",2,0);
    await open(baseline);
    if (await page.locator('[data-view="side"]').getAttribute("aria-pressed")!=="true") await next(()=>page.locator('[data-view="side"]').press("Enter"));
    await addAndRemove('#drawing [data-tube="top_tube"]',"top_tube",2,-2);
    for (const id of ["head_tube","bb_shell"]) {
      const selector='[data-view-part="'+id+'"]';
      await page.locator('#drawing '+selector).first().press("Enter");
      await card.locator('.tube-missing:visible').waitFor();
      const metrics=await checkCompactCard(card,width,selector);
      assert.ok(await card.getByRole("button",{name:"Piega non prevista"}).isDisabled());
      console.log(id+" at "+width+": "+metrics.height+" px");
      await shot("scheda-"+id);
      await page.keyboard.press("Escape");
    }
    async function checkRoute(selector, panel, field, side) {
      const before = await snapshot(page);
      await page.locator("#drawing " + selector).first().press("Enter");
      await card.getByRole("button", {name:"Modifica nella scheda…"}).press("Enter");
      const owner = page.locator("#panel-" + panel + ".palette-front[open]");
      await owner.waitFor();
      const focused = owner.locator("#" + field);
      assert.ok(await focused.evaluate(el => el === document.activeElement), field);
      if (side) assert.equal(await focused.inputValue(), side);
      if (field.startsWith("field-")) {
        const measure = owner.locator('[data-for="' + field + '"].measure-active:visible');
        await measure.press("Enter");
        assert.ok(await focused.evaluate(el => el === document.activeElement));
      }
      assert.deepEqual((await snapshot(page)).document, before.document);
      await shot("scheda-" + panel + "-" + field);
      await focused.press("Escape");
      await owner.waitFor({state:"hidden"});
    }
    await checkRoute('[data-tube="seat_tube"]', "tubes", "edit-tube");
    await checkRoute('[data-view-part="head_tube"]', "geometry", "field-head_length");
    await checkRoute('[data-view-part="bb_shell"]', "tubes", "field-bb_width");
    await open(topology);
    await checkRoute('[data-rear-part="seat_left"]', "seat-stays", "seat-stay-side", "seat_left");
    await checkRoute('[data-rear-part="chain_drive"]', "chain-stays", "chain-stay-side", "chain_drive");
    await checkRoute('[data-rear-part="chain_bridge"]', "chain-stays", "chain-stay-bridge");
    assert.deepEqual(errors,[]);
    console.log("Direct edit passed at "+width+" × "+height);
  } catch(e) {
    await shot("errore");
    console.error(await page.locator("#status").textContent(),errors);
    throw e;
  } finally {await context.close();}
}
(async()=>{
  await fs.mkdir(output,{recursive:true});
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {for(const [w,h] of [[1366,768],[390,844]]) await run(browser,w,h);}
  finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
