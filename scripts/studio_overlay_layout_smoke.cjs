#!/usr/bin/env node
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium}=require("playwright");

const url=process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output=process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-overlays";
const members='[data-tube]:not([data-seat-sleeve]),[data-extra-tube],[data-proxy-stay],'+
  '[data-rear-part]:not([data-rear-part^="dropout"]),[data-view-part="head_tube"],[data-view-part="bb_shell"]';
const parts=["stem","wheel.front","saddle"];

async function clearance(page,selector,pointer,overlay) {
  const conflicts=await page.evaluate(({selector,pointer,overlay})=>{
    const drawing=document.querySelector("#drawing");
    const svg=drawing.querySelector("svg");
    const view=svg.getBoundingClientRect();
    const selected=[...drawing.querySelectorAll(selector)];
    if (!selected.length) throw Error("Missing selected part "+selector);
    const shapes=selected.flatMap(el=>el instanceof SVGGeometryElement ? [el]
      : [...el.querySelectorAll("path,circle,ellipse,line,rect,polygon,polyline")]);
    const panels=[...document.querySelectorAll("#drawing-tube-card,#drawing-side-dimensions,#drawing-handle-values")]
      .filter(el=>!el.hidden && getComputedStyle(el).visibility==="visible")
      .map(el=>[el.id,el.getBoundingClientRect()]);
    const area=(a,b)=>Math.max(0,Math.min(a.right,b.right)-Math.max(a.left,b.left))*
      Math.max(0,Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top));
    const handles=[...svg.querySelectorAll("[data-drag]")].filter(el=>el.getClientRects().length);
    const stage=drawing.closest(".drawing-stage").getBoundingClientRect();
    const bars=[...document.querySelectorAll(".topbar, main > .project, .inspector, .board-header")];
    return panels.flatMap(([id,box],i)=>{
      if (overlay && id!==overlay) return [];
      const painted=shapes.flatMap(shape=>{
        const bounds=shape.getBoundingClientRect(), matrix=shape.getScreenCTM();
        if (!matrix || !shape.getClientRects().length) return [];
        const style=getComputedStyle(shape);
        if (style.visibility!=="visible") return [];
        const stroke=style.stroke!=="none" && Number(style.strokeOpacity)>0;
        const fill=style.fill!=="none" && Number(style.fillOpacity)>0;
        const scale=style.vectorEffect==="non-scaling-stroke" ? 1 : Math.max(Math.hypot(matrix.a,matrix.b),Math.hypot(matrix.c,matrix.d));
        const pad=stroke ? parseFloat(style.strokeWidth)*scale/2 : 0;
        const x=Math.max(box.left,view.left,bounds.left-pad), y=Math.max(box.top,view.top,bounds.top-pad);
        const right=Math.min(box.right,view.right,bounds.right+pad), bottom=Math.min(box.bottom,view.bottom,bounds.bottom+pad);
        if (right<=x || bottom<=y) return [];
        // Sample the actual SVG fill/stroke in screen space. The convex
        // bounding box of a sloping tube would count the surrounding air.
        const inverse=matrix.inverse();
        let covered=0;
        for(let row=y;row<bottom;row+=0.5) {
          for(let column=x;column<right;column+=0.5) {
            const p=new DOMPoint(column,row).matrixTransform(inverse);
            if ((fill && shape.isPointInFill(p)) || (stroke && shape.isPointInStroke(p))) covered+=0.25;
          }
        }
        return covered ? [[id,"paint",shape.tagName,covered]] : [];
      });
      const mobileCard=id==="drawing-tube-card" && innerWidth<=760;
      return [
        ...mobileCard && area(box,stage)<box.width*box.height-0.01 ? [[id,"outside drawing stage"]] : [],
        ...mobileCard ? bars.map(bar=>[id,bar.className,area(box,bar.getBoundingClientRect())]).filter(row=>row[2]>0) : [],
        ...painted,
        ...handles.map(h=>[id,h.dataset.drag,area(box,h.getBoundingClientRect())]).filter(row=>row[2]>0),
        ...panels.slice(i+1).map(([peer,r])=>[id,peer,area(box,r)]).filter(row=>row[2]>0),
        ...pointer && pointer.x>box.left && pointer.x<box.right && pointer.y>box.top && pointer.y<box.bottom
          ? [[id,"pointer"]]:[],
      ];
    });
  },{selector,pointer,overlay});
  assert.deepEqual(conflicts,[],selector);
}

async function exercise(browser,width,height) {
  const ctx=await browser.newContext({locale:"it-IT",viewport:{width,height},hasTouch:width===844,
    deviceScaleFactor:Math.ceil(1650/width)});
  const page=await ctx.newPage(), board=page.locator("#drawing");
  const card=page.locator("#drawing-tube-card"), context=page.locator("#drawing-side-dimensions");
  const dir=path.join(output,String(width));
  await fs.mkdir(dir,{recursive:true});
  let sequence=0;
  const shot=label=>page.screenshot({path:path.join(dir,String(++sequence).padStart(3,"0")+"-"+label+".png")});
  const errors=[];
  page.on("pageerror",e=>errors.push(String(e)));
  page.on("dialog",d=>d.accept());
  await page.addInitScript(()=>document.addEventListener("bikecraft:preview",()=>window.rev=(window.rev||0)+1));
  const ready=()=>page.locator("#save:enabled").waitFor();
  const layout=()=>page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  async function change(action) {
    const before=await page.evaluate(()=>window.rev);
    await action();
    await page.waitForFunction(n=>window.rev>n,before);
    await ready();
  }
  async function view(id) {
    const tab=page.locator('[data-view="'+id+'"]');
    if(await tab.getAttribute("aria-pressed")!=="true") await change(()=>tab.press("Enter"));
    await board.scrollIntoViewIfNeeded();
    await shot("vista-"+id);
  }
  async function select(selector,label) {
    const part=board.locator(selector).first();
    await part.press("Enter");
    await card.locator("dl dd").first().waitFor();
    const component=await part.getAttribute("data-drawing-component");
    if (component) assert.equal(await card.getAttribute("data-component"),component,label);
    await layout();
    try { await clearance(page,selector); }
    catch (error) { await shot(label+"-errore"); throw error; }
    await shot(label);
  }
  async function camera(key,selector,label) {
    const svg=board.locator("svg").first();
    const before=await svg.getAttribute("viewBox");
    await board.press(key);
    await layout();
    assert.notEqual(await svg.getAttribute("viewBox"),before,label);
    await card.waitFor();
    await clearance(page,selector);
    await shot(label);
  }
  async function pointerCamera(selector) {
    const toggle=page.locator("#drawing-view-tools > summary");
    await toggle.click();
    await shot("inquadratura-aperta");
    await page.locator("#drawing-zoom-in").click();
    await context.waitFor();
    await card.waitFor();
    await layout();
    await clearance(page,selector);
    await shot("zoom-dal-comando");
    await toggle.click();
    await board.scrollIntoViewIfNeeded();
    await layout();
    const point=await board.evaluate(el=>{
      const r=el.getBoundingClientRect();
      for(const fy of [.25,.5,.75]) {
        for(const fx of [.1,.35,.65,.9]) {
          const x=r.x+r.width*fx,y=r.y+r.height*fy;
          if(el.contains(document.elementFromPoint(x,y))) return {x,y};
        }
      }
    });
    assert.ok(point,"Free pointer target for pan");
    const svg=board.locator("svg").first(), before=await svg.getAttribute("viewBox");
    await page.keyboard.down("Alt");
    await page.mouse.move(point.x,point.y);
    await page.mouse.down();
    await page.mouse.move(point.x+22,point.y+12);
    await layout();
    await context.waitFor();
    await card.waitFor();
    await clearance(page,selector);
    await shot("pan-con-puntatore");
    await page.mouse.up();
    await page.keyboard.up("Alt");
    assert.notEqual(await svg.getAttribute("viewBox"),before);
  }
  async function gesture(selector,node,label,dx,dy) {
    const handle=board.locator('[data-drag="'+node+'"]');
    await handle.scrollIntoViewIfNeeded();
    const point=await handle.evaluate(e=>{
      const p=new DOMPoint(e.cx.baseVal.value,e.cy.baseVal.value).matrixTransform(e.getScreenCTM());
      if(document.elementFromPoint(p.x,p.y)!==e)throw Error("Handle covered "+ e.dataset.drag);
      return {x:p.x,y:p.y};
    });
    const touch=width===844 ? await ctx.newCDPSession(page) : null;
    const finger=(type,p)=>touch.send("Input.dispatchTouchEvent",{type,
      touchPoints:type==="touchEnd"?[]:[{...p,radiusX:2,radiusY:2}]});
    if(touch)await finger("touchStart",point);
    else {await page.mouse.move(point.x,point.y);await page.mouse.down();}
    const target={x:point.x+dx,y:point.y+dy};
    if(touch)await finger("touchMove",target);
    else await page.mouse.move(target.x,target.y);
    await page.locator("#drawing-handle-values:visible").waitFor();
    if (node==="seat_stay_joint") {
      await context.locator(".relative-dimensions").getByText(/Ribassamento foderi verticali/).waitFor();
    }
    await card.waitFor();
    await layout();
    await clearance(page,selector,target);
    await shot(label+"-durante");
    await change(()=>touch ? finger("touchEnd",target) : page.mouse.up());
    await touch?.detach();
    await shot(label+"-rilascio");
  }
  try {
    await page.goto(url);
    await ready();
    await shot("inizio");
    const banner=page.locator("#static-demo-banner button");
    if(await banner.isVisible()){await banner.click();await shot("edizione");}
    await page.locator("#new").press("Enter");
    await page.locator("#new-preset").selectOption("gravel");
    await shot("nuovo-gravel");
    await change(()=>page.locator("#create-project").press("Enter"));
    const covered=[];
    await view("side");
    const stay='[data-proxy-stay="seatstay_drive"]';
    const joint='[data-drag="seat_stay_joint"]';
    const joined='[data-tube="seat_tube"]:not([data-seat-sleeve]),[data-proxy-stay^="seatstay_"],'+joint;
    const drop=card.locator('[data-dimension="seat_stay_drop"]');
    await select(stay,"fodero-ribassato");
    assert.match(await drop.innerText(),/75 mm/);
    await camera("=",stay,"fodero-ribassato-zoom");
    await camera("ArrowRight",stay,"fodero-ribassato-pan");
    await camera("0",stay,"fodero-ribassato-adatta");
    covered.push("fodero-ribassato");
    await select(joint,"nodo-foderi");
    assert.match(await drop.innerText(),/75 mm/);
    await clearance(page,joined);
    covered.push("nodo-foderi");
    await gesture(joined,"seat_stay_joint","nodo-foderi",2,6);
    await change(()=>page.locator("#undo-edit").press("Enter"));
    await shot("ribassamento-ripristinato");
    for(const id of ["side","top","seat_plan","cockpit"]) {
      const tab=page.locator('[data-view="'+id+'"]');
      if(await tab.isDisabled()) continue;
      await view(id);
      const selectors=await board.locator(members).evaluateAll(els=>[...new Set(els.filter(e=>e.getClientRects().length).map(e=>{
        const key=["data-tube","data-extra-tube","data-proxy-stay","data-rear-part","data-view-part"].find(k=>e.hasAttribute(k));
        return '['+key+'="'+CSS.escape(e.getAttribute(key))+'"]'+(key==="data-tube"?":not([data-seat-sleeve])":"");
      }))]);
      assert.ok(selectors.length,id);
      for(const selector of selectors) {
        const label=id+"-"+selector.match(/"([^"]+)"/)[1];
        await select(selector,label);
        covered.push(label);
        if(id==="side" && selector.includes('"seat_tube"')) {
          await context.waitFor();
          assert.equal(await context.locator("[data-dimension]").count(),0);
          await camera("=",selector,"piantone-zoom");
          await camera("ArrowLeft",selector,"piantone-pan");
          await pointerCamera(selector);
          await camera("0",selector,"piantone-adatta");
          await gesture(selector,"top_seat_joint","giunzione-piantone",3,-3);
        }
        await page.keyboard.press("Escape");
      }
    }
    await change(()=>page.locator("#file").setInputFiles(path.join(__dirname,"../examples/gravel-seating.json")));
    await shot("gravel-montato");
    for(const id of ["side","top","seat_plan","cockpit"]) {
      await view(id);
      for(const member of parts) {
        const selector='[data-drawing-component="'+member+'"]';
        if(!await board.locator(selector).count()) continue;
        await select(selector,id+"-"+member);
        covered.push(id+"-"+member);
        await camera("=",selector,id+"-"+member+"-zoom");
        await camera("ArrowRight",selector,id+"-"+member+"-pan");
        await camera("0",selector,id+"-"+member+"-adatta");
        if(id==="side" && member==="stem") await gesture(selector,"component/stem/stem_length_mm","attacco",6,-2);
        await page.keyboard.press("Escape");
      }
    }
    for(const member of parts) assert.ok(covered.includes("side-"+member),member);
    await view("side");
    const saddle='[data-drawing-component="saddle"]';
    await select(saddle,"scheda-compatta-iniziale");
    const title=card.locator("#drawing-tube-name");
    const footprint=()=>board.evaluate(el=>{
      const {width,height}=el.getBoundingClientRect();
      return {width,height,viewBox:el.querySelector("svg").getAttribute("viewBox")};
    });
    const original=await footprint();
    if(width>=761) {
      const {x,y,width:w,height:h}=await title.boundingBox();
      await page.mouse.move(x+w/2,y+h/2);
      await page.mouse.down();
      await page.mouse.move(x+w/2,16,{steps:8});
      await page.mouse.up();
      assert.ok((await card.boundingBox()).y<28,"The compact card can cover the project toolbar");
    } else {
      await title.press("Alt+Shift+ArrowUp");
    }
    assert.equal(await card.getAttribute("data-manual-position"),"");
    assert.deepEqual(await footprint(),original);
    await shot("scheda-compatta-spostata");
    await title.press("Alt+Home");
    await layout();
    await clearance(page,saddle);
    await shot("scheda-compatta-ripristinata");
    assert.deepEqual(errors,[]);
    await fs.writeFile(path.join(dir,"sagome-verificate.json"),JSON.stringify(covered,null,2)+"\n");
    console.log(width+" × "+height+": zero overlap, "+covered.length+" selections");
  } finally {await ctx.close();}
}

if (require.main === module) (async()=>{
  const browser=await chromium.launch();
  try {for(const size of [[1366,768],[844,390]])await exercise(browser,...size);}
  finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});

module.exports = {clearance};
