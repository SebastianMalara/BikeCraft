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

// Independent reconstruction from the saved drivers, wheel envelopes and fork.
function checkGround(result) {
  const g={...frame(result.document)};
  if(result.document.wheels) {
    for(const side of ["front","rear"]) {
      g[side+"_bsd"]=result.document.wheels[side].tire_bsd_mm;
      g[side+"_tire_height"]=result.document.wheels[side].tire_height_mm;
    }
  }
  const sag=result.document.front_end?.suspension?.compression_mm ?? 0;
  if (sag) g.fork_length=Math.hypot(Math.sqrt(g.fork_length**2-g.fork_offset**2)-sag,g.fork_offset);
  const radians=g.head_angle*Math.PI/180;
  const axial=g.lower_headset_stack+g.head_length+Math.sqrt(g.fork_length**2-g.fork_offset**2);
  const front=[g.reach+axial*Math.cos(radians)+g.fork_offset*Math.sin(radians),
    g.stack-axial*Math.sin(radians)+g.fork_offset*Math.cos(radians)];
  const rear=[-Math.sqrt(g.chainstay**2-g.bb_drop**2),g.bb_drop];
  const radii=[g.front_bsd/2+g.front_tire_height,g.rear_bsd/2+g.rear_tire_height];
  const dx=front[0]-rear[0],dz=front[1]-rear[1];
  const angle=Math.asin((radii[0]-radii[1])/Math.hypot(dx,dz))-Math.atan2(dz,dx);
  const points=result.ground_points;
  [front,rear].forEach(([x,z],i)=>{
    const actual=points[i===0?"front_axle":"rear_axle"];
    assert.ok(Math.abs(actual[0]-(x*Math.cos(angle)-z*Math.sin(angle)))<1e-6);
    assert.ok(Math.abs(actual[2]-(x*Math.sin(angle)+z*Math.cos(angle)))<1e-6);
  });
  assert.ok(Math.abs(points.front_axle[2]-radii[0]-points.rear_axle[2]+radii[1])<1e-7);
  for (const [key,value] of Object.entries({reach:points.head_top[0],stack:points.head_top[2],bb_drop:points.rear_axle[2],
    head_angle:g.head_angle-angle*180/Math.PI,seat_angle:g.seat_angle-angle*180/Math.PI})) {
    assert.ok(Math.abs(result.ground_controls[key]-value)<1e-7,key);
  }
}

async function checkCompactCard(card,width,selector='[data-tube="seat_tube"]') {
  await card.locator("dl").getByText("Sezione",{exact:true}).waitFor();
  assert.doesNotMatch(await card.ariaSnapshot(),/Non definit[oi]/);
  const metrics=await card.evaluate((el,selector)=>{
    const box=el.getBoundingClientRect();
    const drawing=document.querySelector("#drawing");
    const tube=drawing.querySelector(selector);
    const stage=drawing.closest(".drawing-stage").getBoundingClientRect();
    const bars=[...document.querySelectorAll(".topbar, main > .project, .inspector, .board-header")];
    const overlaps=node=>{
      const r=node.getBoundingClientRect();
      return box.left<r.right && box.right>r.left && box.top<r.bottom && box.bottom>r.top;
    };
    const obstacles=[tube,...drawing.querySelectorAll("[data-drag]")];
    return {
      height:box.height,width:box.width,
      pinned:el.classList.contains("pinned"),
      clipped:el.scrollHeight-el.clientHeight,
      overflowY:getComputedStyle(el).overflowY,
      withinViewport:box.left>=0 && box.top>=0 && box.right<=innerWidth && box.bottom<=innerHeight,
      withinStage:box.left>=stage.left && box.right<=stage.right && box.top>=stage.top && box.bottom<=stage.bottom,
      bars:bars.filter(overlaps).map(node=>node.className),
      covered:obstacles.filter(overlaps).map(node=>node.dataset.drag ?? selector),
      valueSize:getComputedStyle(el.querySelector("dd")).fontSize,
      labelSize:getComputedStyle(el.querySelector("dt")).fontSize,
    };
  },selector);
  assert.deepEqual(metrics.covered,[]);
  assert.ok(metrics.width<=312,JSON.stringify(metrics));
  if (width<=760) {
    assert.ok(metrics.withinStage,JSON.stringify(metrics));
    assert.deepEqual(metrics.bars,[]);
  } else assert.ok(metrics.withinViewport,JSON.stringify(metrics));
  if (width===1366 || !metrics.pinned) assert.ok(metrics.clipped<=1,JSON.stringify(metrics));
  else assert.equal(metrics.overflowY,"auto");
  assert.equal(metrics.valueSize,metrics.labelSize);
  if (width===1366) {
    const heightLimit = metrics.pinned ? 228 : 140;
    assert.ok(metrics.height<=heightLimit,JSON.stringify(metrics));
  }
  return metrics;
}

async function run(browser,width,height,existingContext) {
  const context=existingContext ?? await browser.newContext({viewport:{width,height},deviceScaleFactor:Math.ceil(1650/width),locale:"it-IT",hasTouch:true});
  const page=context.pages()[0] ?? await context.newPage();
  page.setDefaultTimeout(90000);
  const touch=width===844 ? await context.newCDPSession(page) : null;
  const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  page.on("dialog",d=>d.accept());
  await page.addInitScript(()=>document.addEventListener("bikecraft:preview",e=>{window.lastDrawing=e.detail;window.generation=(window.generation||0)+1;}));
  let sequence=0;
  const checkDrawing=async()=>{
    const ground=await page.evaluate(()=>{
      if(document.querySelector("#drawing").dataset.projection !== "side") return null;
      const wheels=["rear","front"].map(side=>document.querySelector('#drawing [data-wheel="wheel.'+side+'"] [data-wheel-part="tire"] circle'));
      if(wheels.some(w=>!w)) throw new Error("Missing tire in side projection");
      const top=wheels[0].ownerSVGElement.getBoundingClientRect().top;
      const [rear,front]=wheels.map(e=>new DOMPoint(e.cx.baseVal.value,e.cy.baseVal.value+e.r.baseVal.value).matrixTransform(e.getScreenCTM()).y);
      return {rear,front,top};
    });
    if (ground === null) return null;
    const gap = Math.abs(ground.rear-ground.front);
    assert.ok(gap<0.003,"Screen tire contact difference "+gap);
    return {screen:ground.rear,canvas:ground.rear-ground.top};
  };
  const shot=async name=>page.screenshot({path:path.join(output,width+"-"+String(++sequence).padStart(3,"0")+"-"+name+".png")});
  const next=async action=>{
    const n=await page.evaluate(()=>window.generation);
    await action();
    await page.waitForFunction(old=>window.generation>old,n);
    await ready(page);
    const result=await snapshot(page);
    if (!result.reference_frame_controls) {
      checkGround(result);
      await checkDrawing();
    }
    await shot("anteprima");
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
  const touchEvent=(type,x,y,snap=false)=>touch.send("Input.dispatchTouchEvent",{type,
      touchPoints:type==="touchEnd" ? [] : [{x,y,radiusX:2,radiusY:2}],
      modifiers:snap ? 8 : 0});
  async function drag(id,dx,dy,{escape=false,snap=false,reject=false}={}){
    const start=await snapshot(page);
    const p=await point(handle(id));
    const groundBefore=await checkDrawing();
    const scale=await handle(id).evaluate(e=>e.getScreenCTM().a);
    const n=await page.evaluate(()=>window.generation);
    const sequenceDrag=snap && id==="head";
    const gif = width === 1366 && !reject && id === "seat_stay_joint" &&
      frame(start.document).seat_stay_drop === 75 && process.argv.includes("--seat-joints-only");
    const record = index => gif && page.screenshot({
      path:path.join(output,"gesto-"+String(index).padStart(2,"0")+".png")
    });
    await record(0);
    await shot("prima-"+id.replaceAll(":","-"));
    const travel=(x,y)=>touch ? touchEvent("touchMove",x,y,snap) : page.mouse.move(x,y);
    if (touch) await touchEvent("touchStart",p.x,p.y,snap);
    else {await page.mouse.move(p.x,p.y);await page.mouse.down();}
    if(snap) await page.keyboard.down("Shift");
    if (sequenceDrag) {
      await travel(p.x+dx*scale/2,p.y+dy*scale/2);
      await page.waitForFunction(v=>Number(document.querySelector("#field-reach").value)!==v,Number(start.ground_controls.reach.toFixed(1)));
      await shot("gesto-intermedio");
    }
    if (gif) {
      for (const i of [1,2,3,4,5]) {
        const old = await page.locator("#drawing-handle-values").textContent();
        await travel(p.x+dx*scale*i/6,p.y+dy*scale*i/6);
        await page.waitForFunction(value => {
          const tip = document.querySelector("#drawing-handle-values");
          return !tip.hidden && tip.textContent !== value;
        }, old);
        await record(i);
      }
    }
    await travel(p.x+dx*scale,p.y+dy*scale);
    if (sequenceDrag) await page.waitForFunction(v=>Number(document.querySelector("#field-reach").value)===v,Math.round(start.ground_controls.reach+dx));
    if(reject) await page.waitForFunction(()=>document.querySelector("#status").classList.contains("error"));
    else await page.locator("#drawing-handle-values:not([hidden])").waitFor({timeout:45000});
    if (id === "seat_stay_joint" && !reject) {
      const context = page.locator("#drawing-side-dimensions .relative-dimensions");
      const reading = /Ribassamento foderi verticali ([\d,]+) mm/.exec(await context.innerText());
      assert.ok(reading, "Missing contextual seatstay drop");
      const drop = Number(await page.locator("#field-seat_stay_drop").inputValue());
      assert.ok(Math.abs(Number(reading[1].replace(",", ".")) - drop) <= 0.051);
      assert.notEqual(drop, frame(start.document).seat_stay_drop ?? 0);
    }
    await record(6);
    const groundDuring=await checkDrawing();
    // A docked box can reflow the page during the gesture. The drawing
    // keeps its ground within the canvas until the camera recentres at commit.
    if (groundBefore !== null) assert.ok(Math.abs(groundDuring.canvas-groundBefore.canvas)<0.75,
      id+" moved the ground during drag: "+groundBefore.canvas+" -> "+groundDuring.canvas);
    await shot("drag-"+id.replaceAll(":","-"));
    if(escape) await page.keyboard.press("Escape");
    if (touch) await touchEvent("touchEnd",undefined,undefined,snap); else await page.mouse.up();
    if(snap) await page.keyboard.up("Shift");
    await ready(page);
    if(!reject) await page.waitForFunction(old=>window.generation>old,n);
    const result=await snapshot(page);
    if(escape || reject) assert.deepEqual(result.document,start.document,id);
    else assert.notDeepEqual(frame(result.document),frame(start.document),id);
    checkGround(result);
    const groundAfter=await checkDrawing();
    const reference=escape || reject ? "canvas" : "screen";
    if (groundBefore !== null) assert.ok(Math.abs(groundAfter[reference]-groundBefore[reference])<0.75,
      id+" moved the ground on release: "+groundBefore[reference]+" -> "+groundAfter[reference]);
    await record(7);
    await shot("dopo-"+id.replaceAll(":","-"));
    return result;
  }

  async function separateSeatJoints() {
    const near = (a,b) => assert.ok(a.every((v,i) => Math.abs(v-b[i]) < 1e-6), JSON.stringify({a,b}));
    const pointOf = (state,id) => state.drawing_nodes[id].point;
    await next(async () => {
      await page.locator("#new").click();
      await page.locator("#new-preset").selectOption("gravel");
      await page.locator("#new-name").fill("Gravel");
      await page.locator("#new-project-form [type=submit]").click();
    });
    const gravel = await snapshot(page);
    assert.equal(frame(gravel.document).seat_stay_drop, 75);
    assert.ok(Math.abs(gravel.metrics.pitch) < 0.05);
    await shot("gravel-ribassato");
    if (width === 1366 && process.argv.includes("--seat-joints-only"))
      await page.screenshot({path:path.join(output,"gravel-1366x768.png"),});
    const lower = await drag("seat_stay_joint", 5, 14);
    near(pointOf(gravel,"top_seat_joint"), pointOf(lower,"top_seat_joint"));
    assert.ok(frame(lower.document).seat_stay_drop > 75);
    const top = await drag("top_seat_joint", -3, -9);
    near(pointOf(lower,"seat_stay_joint"), pointOf(top,"seat_stay_joint"));
    assert.notDeepEqual(pointOf(lower,"top_seat_joint"), pointOf(top,"top_seat_joint"));

    const compact = page.locator('#drawing-tube-card [data-dimension="seat_stay_drop"]');
    await page.locator('#drawing [data-proxy-stay="seatstay_drive"]').press("Enter");
    await compact.waitFor();
    await shot("fodero-scheda-compatta");
    await compact.locator("button").press("Enter");
    await compact.locator("input").fill("80");
    await next(() => compact.locator("input").press("Enter"));
    const editedStay = await snapshot(page);
    assert.equal(frame(editedStay.document).seat_stay_drop, 80);
    await page.keyboard.press("Escape");
    if (touch) {
      const node = await point(handle("seat_stay_joint"));
      await page.touchscreen.tap(node.x,node.y);
    } else await handle("seat_stay_joint").press("Enter");
    await compact.waitFor();
    await shot("nodo-scheda-compatta");
    await compact.locator("button").press("Enter");
    const dropInput = compact.locator("input");
    await dropInput.fill("-1");
    await dropInput.press("Enter");
    await compact.locator('input[aria-invalid="true"]').waitFor();
    assert.deepEqual((await snapshot(page)).document,editedStay.document);
    await dropInput.fill("72");
    await next(() => dropInput.press("Enter"));
    assert.equal(frame((await snapshot(page)).document).seat_stay_drop, 72);

    const panel = page.locator("#panel-seat-stays");
    await panel.locator("summary").first().click();
    const field = panel.locator("#field-seat_stay_drop");
    await field.waitFor();
    await panel.locator('[data-for="field-seat_stay_drop"]').press("Enter");
    assert.equal(await field.evaluate(el => document.activeElement === el), true);
    await shot("foderi-schema-quotato");
    if (width === 1366 && process.argv.includes("--seat-joints-only"))
      await page.screenshot({path:path.join(output,"schema-1366x768.png"),});
    await next(() => field.fill("0"));
    const coincident = await snapshot(page);
    near(pointOf(coincident,"top_seat_joint"), pointOf(coincident,"seat_stay_joint"));
    await panel.locator("summary").first().click();
    await shot("nodi-coincidenti");
    await next(() => handle("seat_stay_joint").press("ArrowDown"));
    const moved = await snapshot(page);
    near(pointOf(coincident,"top_seat_joint"), pointOf(moved,"top_seat_joint"));

    const locked = structuredClone(moved.document);
    (locked.frame ?? locked).constraints.locked_fields = ["seat_stay_drop"];
    await open(locked);
    await drag("seat_stay_joint", 3, 10, {reject:true});
    assert.match(await page.locator("#status").textContent(), /ribassamento/i);
    await shot("nodo-bloccato");
    await open(gravel.document);
    await next(() => page.locator('[data-view="seat_plan"]').click());
    const plan = await snapshot(page);
    assert.ok(plan.proxy_seat_stays.clearance.rows.every(row => Number.isFinite(row.lower_mm)));
    assert.notEqual(plan.tube_details.seatstay_drive.angles[0], coincident.tube_details.seatstay_drive.angles[0]);
    await shot("piano-foderi-verticali");
    if (width === 1366 && process.argv.includes("--seat-joints-only"))
      await page.screenshot({path:path.join(output,"piano-1366x768.png"),});
    await next(() => page.locator('[data-view="side"]').click());
  }

  async function familyNodes(baseline, cargoOnly=false) {
    const variants=JSON.parse(await fs.readFile(path.resolve(__dirname,"../src/bikecraft/data/special_frames.json"))).variants;
    for (const variant of cargoOnly ? [] : variants) {
      await open({...baseline,topology:variant.topology});
      const id=({"diamond":"head", "step-through":"seat_top", "mixte":"extra:longherone-destro:end",
        "branched":"extra:montante-ramo:start"})[variant.id];
      const moved=await drag(id,3,-2);
      assert.equal(Boolean(moved.editable_parts.top_tube),!variant.topology?.omit_top_tube);
      assert.equal(Boolean(moved.editable_parts.down_tube),!variant.topology?.omit_down_tube);
    }
    for (const family of cargoOnly ? ["long_john","wheel_deck"] : ["longtail","tandem","long_john","wheel_deck"]) {
      const panel=page.locator("#panel-topology");
      await panel.locator(":scope > summary").press("Enter");
      const advanced=page.locator("#frame-topology-advanced");
      if (!await advanced.evaluate(el=>el.open)) await advanced.locator(":scope > summary").press("Enter");
      const selection=page.locator('[data-special-variant="'+family+'"]');
      await selection.selectOption("branched");
      await next(async () => {
        await page.locator('[data-special-apply="'+family+'"]').press("Enter");
        if (family === "long_john" || family === "wheel_deck" || family === "tandem" || family === "longtail") {
          await page.locator("#front-cargo-dialog").waitFor();
          await shot(family+"-configurazione");
          await page.locator("#front-cargo-apply").press("Enter");
        }
        const confirmation = page.locator("#frame-type-confirm");
        await confirmation.waitFor({state:"visible"});
        await shot(family+"-conferma");
        await confirmation.locator('[value="apply"]').press("Enter");
        if (family === "long_john" || family === "wheel_deck" || family === "tandem" || family === "longtail") await page.locator("#front-cargo-dialog").waitFor({state:"hidden"});
      });
      for(const summary of await page.locator(".inspector-section[open] > summary").all()) await summary.press("Enter");
      await page.locator("#drawing").press("0");
      const loaded=await snapshot(page);
      const geometry=frame(loaded.document);
      if (loaded.reference_frame_controls) {
        assert.ok(Object.keys(loaded.drawing_nodes).every(key=>key.startsWith("component/")));
        assert.ok(loaded.editable_parts["wheel.front"]?.component);
        assert.deepEqual(loaded.editable_parts.seat_tube.destination,{panel:"tubes",field:"field-seat_joint_inset"});
        assert.equal(await page.locator("#drawing [data-drag]").count(),0);
        await shot(family+"-studio");
        continue;
      }
      assert.ok(!loaded.reference_frame_controls,family);
      const lowered = await drag("seat_stay_joint", 3, 12);
      assert.ok(frame(lowered.document).seat_stay_drop > 0, family);
      assert.deepEqual(frame(lowered.document).topology,geometry.topology);
      for (const side of ["left","drive"])
        assert.notDeepEqual(lowered.rear_triangle.stays["seat_"+side].start_mm,
          loaded.rear_triangle.stays["seat_"+side].start_mm);
      await next(()=>page.locator("#undo-edit").press("Enter"));
      for (const member of geometry.topology.extra_tubes) {
        const part=loaded.editable_parts["extra_tube_"+member.id];
        assert.ok(part,member.id);
        for (const end of [member.start,member.end]) {
          if (end.tube.startsWith("joint:")) {
            assert.ok(part.nodes.includes(end.tube),member.id+" / "+end.tube);
            assert.ok(loaded.drawing_nodes[end.tube].drivers.every(d=>part.dimensions.includes(d)));
          }
        }
      }
      if (family!=="longtail") {
        if (family!=="tandem") assert.equal(geometry.front_cargo.family,family);
        const joint=family==="tandem" ? "captain-seat-top" : "column-top";
        const index=geometry.topology.joints.findIndex(j=>j.id===joint);
        assert.deepEqual(loaded.drawing_nodes["joint:"+joint].drivers,
          [0,2].map(axis=>"topology/joints/"+index+"/position_mm/"+axis));
        const moved=await drag("joint:"+joint,3,-2);
        assert.notDeepEqual(frame(moved.document).topology.joints[index].position_mm,
          geometry.topology.joints[index].position_mm);
        if (family==="tandem") continue;
        const corner="joint:deck-nose-left";
        const rail=loaded.editable_parts["extra_tube_deck-rail-left"];
        assert.ok(rail.nodes.includes(corner));
        const shifted=await drag(corner,3,-2);
        await shot(family+"-nodo-spostato");
        assert.notDeepEqual(shifted.drawing_nodes[corner].point,loaded.drawing_nodes[corner].point);
        const member="extra_tube_deck-rail-left";
        await page.locator('#drawing [data-extra-tube="deck-rail-left"]').first().press("Enter");
        const field=page.locator('#drawing-tube-card [data-dimension="length"]');
        await field.locator("button").press("Enter");
        const target=Math.round(shifted.editable_parts[member].side.length)+8;
        await field.locator("input").fill(String(target));
        await shot(family+"-quota-longherone");
        await next(()=>field.locator("input").press("Enter"));
        const changed=await snapshot(page);
        assert.ok(Math.abs(changed.editable_parts[member].side.length-target)<0.002);
        if(cargoOnly) await fs.writeFile(path.join(output,family+"-edited.json"),JSON.stringify(changed.document,null,2));
        await shot(family+"-longherone-modificato");
        await page.keyboard.press("Escape");
        continue;
      }
      const rail=page.locator('#drawing [data-extra-tube="longtail-rail-left"]').first();
      await rail.press("Enter");
      assert.ok(await handle("joint:longtail-front-left").evaluate(el=>el.hasAttribute("data-member-node")));
      await shot("longtail-estremi-longherone");
      await page.keyboard.press("Escape");
      const length=frame(loaded.document).longtail.deck_length_mm;
      const moved=await drag("joint:longtail-back-left",-10,-3);
      assert.ok(frame(moved.document).longtail.deck_length_mm>length+8);
      await next(()=>page.locator("#undo-edit").press("Enter"));
      assert.deepEqual((await snapshot(page)).document,loaded.document);
      await drag("joint:longtail-front-drive",3,-2);
      await drag("extra:longtail-brace-left:end",3,0);
      await next(()=>page.locator('[data-view="top"]').press("Enter"));
      const plan=await snapshot(page);
      const wider=await drag("joint:longtail-back-left",0,-2);
      assert.ok(frame(wider.document).longtail.deck_width_mm>frame(plan.document).longtail.deck_width_mm);
      await drag("dropout:left",0,-1);
      await next(()=>handle("joint:longtail-back-left").press("ArrowUp"));
      const [file]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
      const saved=JSON.parse(await fs.readFile(await file.path(),"utf8"));
      await fs.writeFile(path.join(output,"longtail-edited.json"),JSON.stringify(saved,null,2));
      await open(saved);
      assert.deepEqual((await snapshot(page)).document,saved);
      if (await page.locator('[data-view="side"]').getAttribute("aria-pressed")!=="true") await next(()=>page.locator('[data-view="side"]').press("Enter"));
    }
    if(cargoOnly)return;
    const withoutDownTube=JSON.parse(await fs.readFile(path.resolve(__dirname,"../examples/no-downtube-study.json")));
    await open(withoutDownTube);
    const braced=await drag("extra:contrafforte-destro:end",3,-2);
    assert.ok(braced.editable_parts.top_tube && !braced.editable_parts.down_tube);
    for (const preset of ["blank","road","gravel","rigid_mtb","minivelo_406","minivelo_451"]) {
      await page.locator("#new").press("Enter");
      await page.locator("#new-preset").selectOption(preset);
      await shot("nuovo-"+preset);
      await next(()=>page.locator("#create-project").press("Enter"));
      const moved=await drag("head",3,-2);
      assert.ok(moved.editable_parts.head_tube.nodes.includes("head"));
      if (preset === "gravel") {
        for (const [family, configuration] of [
          ["tandem", {chain_pitch_mm:12.7}],
          ["long_john", {front_offset_x_mm:720}],
        ]) {
          await open({...moved.document, special_frame:{family,variant:"diamond",configuration}});
          const legacy = await snapshot(page);
          assert.ok(legacy.reference_frame_controls, family);
          assert.ok(Object.keys(legacy.drawing_nodes).every(key=>key.startsWith("component/")));
          assert.ok(legacy.editable_parts["wheel.front"]?.component);
          assert.deepEqual(legacy.editable_parts.seat_tube.destination,{panel:"tubes",field:"field-seat_joint_inset"});
          assert.equal(await page.locator("#drawing [data-drag]").count(),0);
          await page.locator('#drawing [data-drawing-component="wheel.front"][tabindex="0"]').press("Enter");
          await page.locator('#drawing-tube-card[data-component="wheel.front"]:visible').waitFor();
          await shot(family+"-studio");
          await page.keyboard.press("Escape");
        }
      }
    }
  }
  async function sideDimensions(baseline){
    await open(baseline);
    const tube=page.locator('#drawing [data-tube="seat_tube"]').first();
    const overlay=page.locator("#drawing-side-dimensions");
    const card=page.locator("#drawing-tube-card");
    const original=await snapshot(page);
    await tube.press("Enter");
    await overlay.waitFor();await shot("quote-piantone");
    assert.match(await overlay.innerText(),/∠/);
    assert.doesNotMatch(await overlay.innerText(),/Sporgenza/);
    assert.equal(await overlay.locator("[data-dimension]").count(),0);
    const measure=key=>card.locator('[data-dimension="'+key+'"]');
    const length=original.editable_parts.seat_tube.side.length;
    await measure("length").locator("button").press("Enter");
    const input=measure("length").locator("input");
    await input.fill("-1");await input.press("Enter");
    await input.locator('xpath=self::*[@aria-invalid="true"]').waitFor();
    assert.deepEqual((await snapshot(page)).document,original.document);
    await shot("quota-rifiutata");
    await input.fill(String(Math.round(length)+13));await shot("quota-in-linea");
    await next(()=>input.press("Enter"));
    const sized=await snapshot(page);
    assert.ok(Math.abs(sized.editable_parts.seat_tube.side.length-(Math.round(length)+13))<0.003);
    assert.equal(await overlay.locator("[data-dimension]").count(),0);
    await overlay.locator(".relative-dimensions").waitFor();
    await shot("quota-applicata");
    const angle=measure("angle").locator("button");
    const pos=await point(angle);
    if(touch)await touchEvent("touchStart",pos.x,pos.y);
    else {await page.mouse.move(pos.x,pos.y);await page.mouse.down();}
    if(touch)await touchEvent("touchMove",pos.x+12,pos.y);
    else await page.mouse.move(pos.x+12,pos.y);
    await page.locator("#drawing .dimension-preview").waitFor();
    await shot("angolo-trascinato");
    await next(async()=>{if(touch)await touchEvent("touchEnd");else await page.mouse.up();});
    const turned=await snapshot(page);
    assert.ok(Math.abs(turned.editable_parts.seat_tube.side.angle-sized.editable_parts.seat_tube.side.angle-1.2)<0.02);
    await next(()=>page.locator("#undo-edit").press("Enter"));assert.deepEqual((await snapshot(page)).document,sized.document);
    await tube.press("Enter");
    const wall=card.locator('[data-dimension="wall"]');
    await wall.locator("button").press("Enter");await wall.locator("input").fill("1.24");await shot("parete-scheda");
    await next(()=>wall.locator("input").press("Enter"));
    assert.equal((await snapshot(page)).effective_geometry.seat_wall,1.24);
    await card.getByRole("button",{name:"Apri la scheda…"}).press("Escape");
    await handle("front_axle").press("Enter");
    assert.ok((await overlay.innerText()).includes("movimento centrale"));
    await shot("quota-nodo");await page.keyboard.press("Escape");
    assert.equal(await overlay.isVisible(),false);
    const [download]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
    const saved=JSON.parse(await fs.readFile(await download.path(),"utf8"));
    await fs.writeFile(path.join(output,"side-dimensions-edited.json"),JSON.stringify(saved,null,2));
    await open(saved);
    assert.deepEqual((await snapshot(page)).document,saved);
  }
  async function curvesOnly(baseline) {
    const card=page.locator("#drawing-tube-card");
    const selectView=async name=>{
      const button=page.locator('[data-view="'+name+'"]');
      if(await button.getAttribute("aria-pressed")!=="true") await next(()=>button.press("Enter"));
    };
    const addAndRemove=async(selector,id,dx,dy)=>{
      const member=page.locator(selector).first();
      await member.press("Enter");
      await card.locator('[data-bend-add="'+id+'"]').click();
      const bend="bend:"+id+":0";
      await drag(bend,dx,dy);
      await next(()=>handle(bend).press("ArrowRight"));
      if(id==="top_tube") await fs.writeFile(path.join(output,"catalog-curved.json"),JSON.stringify((await snapshot(page)).document,null,2));
      await member.press("Enter");
      await next(()=>card.locator("[data-bend-remove]").first().click());
      assert.equal((await snapshot(page)).drawing_nodes[bend],undefined);
    };
    await open(baseline);
    await selectView("side");
    await addAndRemove('#drawing [data-tube="seat_tube"]',"seat_tube",2,-2);
    await addAndRemove('#drawing [data-tube="top_tube"]',"top_tube",2,-2);
    await addAndRemove('#drawing [data-tube="down_tube"]',"down_tube",2,2);
    const topology=JSON.parse(await fs.readFile(path.resolve(__dirname,"../examples/mixte-hosted-joint-study.json")));
    topology.topology.joints.push({id:"libero",position_mm:[80,20,240]});
    topology.rear_triangle.bridges={chain_bridge:{from_dropout_mm:340,diameter_mm:14,wall_mm:1}};
    await open(topology);
    await selectView("side");
    await addAndRemove('#drawing [data-rear-part="chain_drive"]',"chainstay_drive",2,-2);
    await addAndRemove('#drawing [data-rear-part="seat_left"]',"seatstay_left",2,-2);
    await addAndRemove('#drawing [data-rear-part="chain_bridge"]',"chain_bridge",2,0);
    const extra=page.locator('#drawing [data-extra-tube="cross-left"]');
    await extra.click();
    const disabled=card.locator('[data-bend-add="extra_tube_cross-left"]');
    await disabled.waitFor();
    assert.equal(await disabled.isDisabled(),true);
    assert.ok(await disabled.getAttribute("title"));
    assert.deepEqual(errors,[]);
    console.log("Side curves and dimensions passed at "+width+" × "+height);
  }
  try {
    await page.goto(url);
    await ready(page);
    checkGround(await snapshot(page));
    await checkDrawing();
    await shot("iniziale");
    const editionNote=page.locator("#static-demo-banner button");
    if (await editionNote.isVisible()) {
      await editionNote.click();
      await shot("avviso-edizione-chiuso");
    }
    const baseline={name:"Prova modifica diretta",seat_bend_offset:0,chainstay_layout:"tubular",seat_joint_inset:30};
    if(process.argv.includes("--curves-only")) {await curvesOnly(baseline);return;}
    if(process.argv.includes("--dimensions-only")){
      await sideDimensions(baseline);assert.deepEqual(errors,[]);console.log("Side dimensions passed at "+width+" × "+height);return;
    }
    if (process.argv.includes("--families-only") || process.argv.includes("--cargo-only")) {
      await familyNodes(baseline,process.argv.includes("--cargo-only"));
      assert.deepEqual(errors,[]);
      console.log("Family gestures passed at "+width+" × "+height);
      return;
    }
    await separateSeatJoints();
    if (process.argv.includes("--seat-joints-only")) {
      assert.deepEqual(errors,[]);
      console.log("Separate seat joints passed at "+width+" × "+height);
      return;
    }
    await open(baseline);
    await shot("telaio");
    const first=await snapshot(page);
    const moved=await drag("head",8,-5,{snap:true});
    assert.ok(Math.abs(moved.ground_controls.reach-Math.round(moved.ground_controls.reach))<1e-5);
    await next(()=>page.locator("#undo-edit").press("Enter"));
    assert.deepEqual((await snapshot(page)).document,first.document);
    assert.ok(await page.locator("#undo-edit").isDisabled());
    await next(()=>page.locator("#redo-edit").press("Enter"));
    assert.deepEqual((await snapshot(page)).document,moved.document);
    await next(()=>page.locator("#undo-edit").press("Enter"));
    await shot("annulla");
    await drag("head",6,1,{escape:true});
    for(const id of ["head_bottom","seat_top","rear","bb","top_head_joint","down_head_joint","top_seat_joint","front_axle","fork_crown"]) await drag(id,3,-2);
    for (const id of ["head","head_bottom","seat_top","rear","bb","top_head_joint","down_head_joint","top_seat_joint"]) {
      await next(()=>handle(id).press("ArrowUp"));
    }
    await shot("tastiera");
    let d=(await snapshot(page)).document;
    d.constraints.locked_fields=["reach"];
    await open(d);
    const reach=(await snapshot(page)).ground_controls.reach;
    assert.ok(Math.abs((await drag("head",5,-3)).ground_controls.reach-reach)<1e-5);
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
    await next(()=>handle("bend:seat_tube:0").press("ArrowRight"));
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
    for(const id of ["joint:libero","joint:mixte-left","extra:cross-left:start"]) await next(()=>handle(id).press("ArrowUp"));
    await next(()=>page.locator('[data-view="top"]').click());
    await drag("axle:left",3,-1);
    await drag("bb:drive",0,2);
    await drag("stay:chain_drive:start",1,2);
    await drag("stay:chain_drive:end",1,2);
    await drag("bridge:chain_bridge:end",3,0);
    await drag("bridge:chain_bridge:start",3,0);
    for(const [id,key] of [["axle:left","ArrowLeft"],["bb:drive","ArrowUp"],["stay:chain_drive:start","ArrowLeft"],
      ["stay:chain_drive:end","ArrowUp"],["bridge:chain_bridge:end","ArrowLeft"],["bridge:chain_bridge:start","ArrowLeft"]]) {
      await next(()=>handle(id).press(key));
    }
    await shot("pianta");
    const addAndRemove=async (selector,id,dx,dy)=>{
      const el=page.locator(selector).first();
      await el.press("Enter");
      await next(()=>card.locator("[data-bend-add]").click());
      if(await page.locator("#drawing").getAttribute("data-projection") === "side" &&
        (id.startsWith("chainstay_") || id.startsWith("seatstay_"))) {
        const role=id.replace(/^(chain|seat)stay/,"$1");
        assert.ok(Math.abs((await snapshot(page)).effective_geometry.rear_triangle.stays[role].bends[0].offset_z_mm)>0,
          "Side-view bend must affect the side-plane offset");
      }
      await drag("bend:"+id+":0",dx,dy);
      await next(()=>handle("bend:"+id+":0").press("ArrowRight"));
      if (id==="top_tube") await fs.writeFile(path.join(output,"catalog-curved.json"),JSON.stringify((await snapshot(page)).document,null,2));
      await el.press("Enter");
      await next(()=>card.locator("[data-bend-remove]").first().click());
    };
    await addAndRemove('#drawing [data-rear-part="chain_drive"]',"chainstay_drive",2,1);
    await addAndRemove('#drawing [data-rear-part="chain_bridge"]',"chain_bridge",2,0);
    await open(baseline);
    if (await page.locator('[data-view="side"]').getAttribute("aria-pressed")!=="true") await next(()=>page.locator('[data-view="side"]').press("Enter"));
    await addAndRemove('#drawing [data-tube="top_tube"]',"top_tube",2,-2);
    await addAndRemove('#drawing [data-tube="down_tube"]',"down_tube",2,2);
    await open(topology);
    if (await page.locator('[data-view="side"]').getAttribute("aria-pressed")!=="true") await next(()=>page.locator('[data-view="side"]').press("Enter"));
    await addAndRemove('#drawing [data-rear-part="chain_drive"]',"chainstay_drive",2,-2);
    await addAndRemove('#drawing [data-rear-part="seat_left"]',"seatstay_left",2,-2);
    const extra=page.locator('#drawing [data-extra-tube="cross-left"]');
    await extra.press("Enter");
    await card.locator('[data-bend-add="extra_tube_cross-left"]').waitFor();
    assert.equal(await card.locator('[data-bend-add="extra_tube_cross-left"]').isDisabled(),true);
    assert.ok(await card.locator('#drawing-bend-reason').isVisible());
    assert.match(await card.locator('[data-bend-add="extra_tube_cross-left"]').ariaSnapshot(),/Piega non prevista/);
    for (const id of ["head_tube","bb_shell"]) {
      const selector='[data-view-part="'+id+'"]';
      await page.locator('#drawing '+selector).first().press("Enter");
      const metrics=await checkCompactCard(card,width,selector);
      assert.ok(await card.getByRole("button",{name:"Piega non prevista"}).isDisabled());
      console.log(id+" at "+width+": "+metrics.height+" px");
      await shot("scheda-"+id);
      await page.keyboard.press("Escape");
    }
    async function checkRoute(selector, panel, field, side) {
      // Exercise keyboard focus independently of a pointer parked over the opening palette.
      await page.mouse.move(0, 0);
      const before = await snapshot(page);
      await page.locator("#drawing " + selector).first().press("Enter");
      await card.getByRole("button", {name:"Apri la scheda…"}).press("Enter");
      assert.equal(await page.locator("#drawing-side-dimensions").isVisible(),false);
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
    await open({...baseline, rear_tire_height:35, front_tire_height:55, front_bsd:622, rear_bsd:622});
    await drag("rear",2,-3);
    await next(()=>handle("rear").press("ArrowUp"));
    const mixed=(await snapshot(page)).ground_points;
    assert.ok(Math.abs(mixed.front_axle[2]-mixed.rear_axle[2]-20)<1e-7);
    await shot("ruote-di-raggio-diverso");
    const gravel=JSON.parse(await fs.readFile(path.join(__dirname,"../examples/gravel-seating.json")));
    await open(gravel);
    assert.ok(Math.abs((await snapshot(page)).metrics.pitch)<0.005);
    assert.equal(await page.locator("#status").innerText(),"Progetto aperto.");
    await shot("gravel-in-piano");
    const almostLevel=structuredClone(gravel);
    almostLevel.frame.geometry.stack+=0.25;
    await open(almostLevel);
    const smallPitch=Math.abs((await snapshot(page)).metrics.pitch);
    assert.ok(smallPitch>0.001 && smallPitch<0.05);
    assert.equal(await page.locator("#status").innerText(),"Progetto aperto.");
    await shot("scarto-inferiore-al-decimo");
    // The historical drawing has construction reach 382 mm and a different
    // ground reach. Exercise the actual lock button, the field and both gestures.
    const historical=JSON.parse(await fs.readFile(path.join(__dirname,"../tests/fixtures/historical/albarda-custom-assembly.json")));
    await open(historical);
    assert.match(await page.locator("#status").innerText(),/inclinazione 0,4°/);
    await shot("albarda-storica-inclinata");
    const geometryPanel=page.locator("#panel-geometry > summary");
    await geometryPanel.press("Enter");
    await next(()=>page.locator('[data-lock-field="reach"]').press("Enter"));
    const pinned=(await snapshot(page)).ground_controls.reach;
    const keepReach=async()=>{
      const current=await snapshot(page);
      assert.deepEqual(current.document.frame.constraints.locked_fields,["reach"]);
      assert.ok(Math.abs(current.ground_controls.reach-pinned)<1e-7);
      return current;
    };
    const stack=page.locator("#field-stack");
    for(const value of [605,607.4]){
      await next(async()=>{await stack.fill(String(value));await stack.press("Tab");});
      const current=await keepReach();
      assert.ok(Math.abs(current.ground_controls.stack-value)<1e-7);
      assert.equal(Number(await stack.inputValue()),value);
      await shot("albarda-stack-"+value);
    }
    const [file]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
    const stored=JSON.parse(await fs.readFile(await file.path(),"utf8"));
    await open(stored);
    const reopened=await keepReach();
    assert.deepEqual(reopened.document,stored);
    assert.ok(Math.abs(reopened.ground_controls.stack-607.4)<1e-7);
    await shot("albarda-riaperta");
    if(await geometryPanel.locator("..").getAttribute("open")!==null) await geometryPanel.press("Enter");
    await drag("seat_top",3,-2);
    await keepReach();
    await next(()=>handle("head_bottom").press("ArrowUp"));
    await keepReach();
    await shot("albarda-nodo-tastiera");
    const flat=structuredClone(first.document);
    const g=flat.geometry;
    const h=g.head_angle*Math.PI/180;
    const axial=g.head_length+g.lower_headset_stack+Math.sqrt(g.fork_length**2-g.fork_offset**2);
    g.stack=g.bb_drop+axial*Math.sin(h)-g.fork_offset*Math.cos(h);
    const mixte=JSON.parse(await fs.readFile(path.join(__dirname,"../examples/mixte-mounted-assembly-study.json")));
    mixte.frame.geometry.stack+=20; // Tilt the frame while keeping the original running gear.
    for (const [project,template] of [["piano",flat],["albarda",historical],["mixte",mixte]]) {
      for (const lock of ["reach","stack","head_angle","seat_angle","bb_drop"]) {
        const doc=structuredClone(template);
        const frameDoc=doc.frame ?? doc;
        frameDoc.constraints={...frameDoc.constraints,locked_fields:[lock]};
        await open(doc);
        const initial=(await snapshot(page)).ground_controls[lock];
        const verify=async()=>assert.ok(Math.abs((await snapshot(page)).ground_controls[lock]-initial)<1e-7,project+" / "+lock);
        if (!await page.locator("#panel-geometry").evaluate(el=>el.open)) await geometryPanel.press("Enter");
        for (const field of ["reach","stack"].filter(k=>k!==lock)){
          const box=page.locator("#field-"+field);
          const target=Number((Number(await box.inputValue())+0.5).toFixed(1));
          await next(async()=>{await box.fill(String(target));await box.press("Tab");});
          await verify();
          assert.ok(Math.abs((await snapshot(page)).ground_controls[field]-target)<1e-7);
        }
        await geometryPanel.press("Enter");
        const node=lock==="seat_angle" ? "head_bottom" : "seat_top";
        await drag(node,2,-1);
        await verify();
        await next(()=>handle(node).press("ArrowUp"));
        await verify();
        await shot("blocco-"+project+"-"+lock);
      }
    }
    await familyNodes(baseline);
    await sideDimensions(baseline);
    assert.deepEqual(errors,[]);
    console.log("Direct edit passed at "+width+" × "+height);
  } catch(e) {
    if (!page.isClosed()) {
      try { await shot("errore"); } catch { /* Keep the original test failure. */ }
      console.error(await page.locator("#status").textContent(),errors);
    }
    throw e;
  } finally {await context.close();}
}
(async()=>{
  await fs.mkdir(output,{recursive:true});
  if (process.argv.includes("--zoom")) {
    const context=await chromium.launchPersistentContext("",{headless:true,viewport:null,locale:"it-IT",hasTouch:true,
      channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium",args:["--window-size=1800,1120"]});
    try {
      const page=context.pages()[0];
      await page.goto("chrome://settings/");
      await page.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==="function");
      const initial=await page.evaluate(()=>innerWidth);
      await page.evaluate(()=>new Promise(done=>chrome.settingsPrivate.setDefaultZoom(2,done)));
      await page.goto(url);
      const [width,height]=await page.evaluate(()=>[innerWidth,innerHeight]);
      assert.ok(Math.abs(width-initial/2)<=1,"Actual browser zoom must halve the CSS viewport");
      await run(null,width,height,context);
    } finally {await context.close();}
    return;
  }
  const browser=await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    for(const [w,h] of process.argv.includes("--review") ? [[1650,962]] : [[1366,768],[844,390]])
      if(!process.env.BIKECRAFT_WIDTH || Number(process.env.BIKECRAFT_WIDTH)===w) await run(browser,w,h);
  }
  finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
