// Exercise the same chainstay drawing transactions on the static and Python hosts.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {clearance} = require("./studio_overlay_layout_smoke.cjs");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-chain-plane";
const fixture = require("../tests/fixtures/rear_clearance_assumed_29.json");
const vertical = process.argv.includes("--seat");
const family = vertical ? "seat" : "chain";
const view = vertical ? "seat_plan" : "top";
const drive = family + "_drive", left = family + "_left";
const matchedKey = family + "_bends_matched";
if (vertical) fixture.brakes = {rear:{}};
const geometry = ({document}) => (document.frame ?? document).geometry;
const config = result => geometry(result).rear_triangle;

async function exercise(browser,width,height) {
  const context = await browser.newContext({viewport:{width,height}, locale:"it-IT",
    hasTouch:width===844, deviceScaleFactor:Math.ceil(1650/width)});
  const page = await context.newPage();
  page.on("dialog", d => d.accept());
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  const folder = path.join(output,String(width));
  await fs.mkdir(folder,{recursive:true});
  let sequence = 0;
  const shot = label => page.screenshot({path:path.join(folder,String(++sequence).padStart(2,"0")+"-"+label+".png")});
  const ready = () => page.waitForFunction(() => !document.querySelector("#save").disabled);
  const preview = () => page.evaluate(() => window.chainPreview);
  const change = async fn => {
    const revision = await page.evaluate(() => window.chainRevision);
    await fn();
    await page.waitForFunction(old => window.chainRevision > old || document.querySelector("#status.error"),revision);
    assert.equal(await page.evaluate(() => window.chainRevision > 0 && document.querySelector("#status.error")?.textContent || ""), "");
    await ready();
  };
  const open = doc => change(() => page.locator("#file").setInputFiles({
    name:"chain-plane.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(doc))}));
  const memberSelector = `[data-rear-part="${drive}"]`;
  const member = page.locator(`#drawing ${memberSelector}`);
  const bend = page.locator(`#drawing [data-drag="bend:${family}stay_drive:0"]`);
  const card = page.locator("#drawing-tube-card");
  const selectView = async id => {
    const tab = page.locator(`[data-view="${id}"]`);
    if (await tab.getAttribute("aria-pressed") !== "true") await change(() => tab.click());
  };
  const makePreset = async preset => {
    await page.locator("#new").press("Enter");
    await page.locator("#new-preset").selectOption(preset);
    await change(() => page.locator("#create-project").press("Enter"));
    return (await preview()).document;
  };
  async function addFromCard(document, id, role, offset, label) {
    await open(document);
    await selectView(id);
    const [kind,side] = role.split("_");
    const member = kind+"stay_"+side;
    const shape = page.locator(`#drawing [data-proxy-stay="${member}"], #drawing [data-rear-part="${role}"]`);
    const baseline = await preview();
    const add = card.getByRole("button",{name:"Aggiungi piega",exact:true});
    await shape.press("Enter");
    await add.waitFor();
    assert.ok(await add.isEnabled(),label);
    const loweredGravel = label === "gravel-seat_plan-seat_drive";
    const dropField = card.locator('[data-dimension="seat_stay_drop"] button');
    if (loweredGravel) {
      assert.equal(config(baseline) ?? null,null,label);
      assert.equal(geometry(baseline).seat_stay_drop,75,label);
      assert.equal(await dropField.textContent(),"75 mm",label);
      assert.ok(await dropField.isEnabled(),label);
    }
    await shot(label+"-scheda");
    await change(() => add.press("Enter"));
    const edited = await preview();
    const original = config(baseline)?.stays[role].bends ?? [];
    const bends = config(edited).stays[role].bends;
    const expectedCount = original.length || Number(!config(baseline) && kind === "chain");
    assert.equal(bends.length,expectedCount+1,label);
    for (const bend of original) assert.ok(bends.some(item=>JSON.stringify(item)===JSON.stringify(bend)),label);
    const added = bends.find(b=>b.radius_mm===80 && !original.some(item=>JSON.stringify(item)===JSON.stringify(b)));
    assert.equal(Math.abs(added?.[`offset_${offset}_mm`]),10,label);
    assert.equal(added?.[`offset_${offset==="y"?"z":"y"}_mm`],0,label);
    if (!config(baseline) && kind === "seat") {
      for (const other of ["chain_left","chain_drive"]) {
        const [prior, next] = [baseline.tube_details["chainstay_"+other.split("_")[1]].radius,
          config(edited).stays[other].bends[0].radius_mm];
        assert.ok(Math.abs(prior-next)<1e-6,label);
      }
    }
    if (loweredGravel) {
      const checkAttachment = result => {
        assert.equal(geometry(result).seat_stay_drop,75,label);
        assert.deepEqual(result.ground_points.seat_stay_joint,baseline.ground_points.seat_stay_joint,label);
        for (const role of ["seat_drive","seat_left"]) {
          assert.equal(config(result).stays[role].start_at_seat_stay_joint,true,label);
          const before = baseline.proxy_seat_stays.stays[role].start_mm;
          const after = result.rear_triangle.stays[role].start_mm;
          assert.ok(before.every((coordinate,i)=>Math.abs(coordinate-after[i])<1e-8),`${label}/${role}: ${before} → ${after}`);
        }
      };
      checkAttachment(edited);
      await shot(label+"-piega");
      const [download] = await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
      await open(JSON.parse(await fs.readFile(await download.path(),"utf8")));
      checkAttachment(await preview());
      assert.deepEqual(config(await preview()),config(edited),label);
      await shot(label+"-riaperta");
    } else {
      await shot(label+"-piega");
    }
    if (label==="blank-top-chain_drive") {
      await change(()=>page.locator("#undo-edit").press("Enter"));
      assert.deepEqual((await preview()).document,baseline.document);
      await shot(label+"-annullata");
      await change(()=>page.locator("#redo-edit").press("Enter"));
      assert.deepEqual((await preview()).document,edited.document);
      await open(edited.document);
      assert.deepEqual(config(await preview()),config(edited));
      await shot(label+"-riaperta");
    }
    if (id !== "side") {
      await shape.press("Enter");
      await card.locator("[data-bend-remove]").first().waitFor();
      assert.equal(await page.locator("#drawing > svg > title").count(),0,label);
      assert.ok(await page.locator("#drawing > svg").getAttribute("aria-label"),label);
      assert.equal(await card.locator(".tube-missing").count(),0,label);
      assert.doesNotMatch(await card.locator("dl").innerText(),/[-−]\d+(?:[.,]\d)?°|\d[.,]\d{2,}\s*(?:mm|°)/u,label);
    }
  }
  try {
    await page.addInitScript(() => document.addEventListener("bikecraft:preview", e => {
      window.chainPreview=e.detail;
      window.chainRevision=(window.chainRevision||0)+1;
    }));
    await page.goto(url);
    await ready();
    await shot("inizio");
    const banner=page.locator("#static-demo-banner button");
    if (await banner.isVisible()) {await banner.click();await shot("edizione");}
    await open(fixture);
    await shot("assieme");
    await change(() => page.locator(`[data-view="${view}"]`).click());
    await member.scrollIntoViewIfNeeded();
    const initial = await preview();
    assert.equal(await page.locator("#plane-stays-per-side").isChecked(),false);
    if (vertical) assert.ok(await page.locator('#drawing [data-brake="rear"]').count());
    else assert.equal(await page.locator('#drawing [data-chainring-envelope="outer"]').count(),1);
    assert.equal(await page.locator("#drawing [data-projected-stay]").count(),2);
    assert.ok(await page.locator("#projected-stay-legend").isVisible());
    if (width === 1366) {
      const tops = await page.locator(".board-header button:visible").evaluateAll(tabs => tabs.map(t => {
        const r = t.getBoundingClientRect();
        return r.top + r.height / 2;
      }));
      assert.ok(Math.max(...tops)-Math.min(...tops)<2);
    }
    await shot("piano");
    await member.press("Enter");
    await card.locator("[data-bend-add]").waitFor();
    await shot("azioni");
    await change(() => card.locator("[data-bend-add]").click());
    await bend.scrollIntoViewIfNeeded();
    await shot("prima-piega");
    await member.press("Enter");
    await change(() => card.locator("[data-bend-add]").click());
    const baseline=await preview();
    for (const side of ["drive","left"]) {
      const memberId = family+"stay_"+side;
      const part = baseline.editable_parts[memberId];
      for (const index of [0,1]) {
        const id = "bend:"+memberId+":"+index;
        assert.ok(part.nodes.includes(id));
        assert.ok(baseline.drawing_nodes[id].drivers.every(key => part.dimensions.includes(key)));
      }
    }
    const before=config(baseline).stays[drive].bends;
    assert.equal(before.length,2);
    assert.ok(before[0].offset_y_mm*before[1].offset_y_mm<0);
    assert.equal(before[0].offset_z_mm,0);
    await bend.scrollIntoViewIfNeeded();
    const readings=page.locator(`#chain-plane-readings [data-stay-reading="${drive}"]`);
    const summary=await readings.textContent();
    await shot("curva-s");
    if (width === 1366) {
      const svg = page.locator("#drawing > svg");
      const fit = await svg.getAttribute("viewBox");
      await bend.hover();
      await page.keyboard.down("Alt");
      await page.mouse.wheel(0,-120);
      await page.waitForFunction(box => document.querySelector("#drawing > svg").getAttribute("viewBox") !== box, fit);
      const zoom = await svg.getAttribute("viewBox");
      await shot("zoom-alt");
      await bend.hover();
      const bounds = await bend.boundingBox();
      await page.mouse.down();
      await page.mouse.move(bounds.x + bounds.width/2 + 18, bounds.y + bounds.height/2 + 12, {steps:3});
      await page.mouse.up();
      await page.keyboard.up("Alt");
      assert.notEqual(await svg.getAttribute("viewBox"),zoom);
      assert.deepEqual((await preview()).document,baseline.document);
      await shot("pan-alt");
      await page.locator("#drawing").press("0");
      await bend.scrollIntoViewIfNeeded();
    }
    const point=await bend.evaluate(e=>{
      const center=new DOMPoint(e.cx.baseVal.value,e.cy.baseVal.value).matrixTransform(e.getScreenCTM());
      return {x:center.x,y:center.y,scale:e.getScreenCTM().a};
    });
    const touch=width===844 ? await context.newCDPSession(page) : null;
    const gesture=(type,x,y)=>touch.send("Input.dispatchTouchEvent",{type,
      touchPoints:type==="touchEnd"?[]:[{x,y,radiusX:2,radiusY:2}]});
    if(touch) await gesture("touchStart",point.x,point.y);
    else {await page.mouse.move(point.x,point.y);await page.mouse.down();}
    for(const step of [1,2]) {
      const x=point.x+step*3*point.scale, y=point.y+step*4*point.scale;
      const prior=await readings.textContent();
      if(touch) await gesture("touchMove",x,y);
      else await page.mouse.move(x,y);
      await page.waitForFunction(([old,role])=>document.querySelector(`[data-stay-reading="${role}"]`).textContent!==old,[prior,drive]);
      if (touch) {
        // Drawing overlays position themselves on the next animation frame.
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        const tip = await page.locator("#drawing-handle-values").boundingBox();
        assert.ok(tip && tip.x >= 0 && tip.y >= 0 && tip.x + tip.width <= width && tip.y + tip.height <= height,
          JSON.stringify({tip,width,height}));
        await clearance(page, memberSelector, {x,y}, "drawing-handle-values");
      }
      await shot("trascina-"+step);
    }
    await change(()=>touch ? gesture("touchEnd") : page.mouse.up());
    const moved=await preview();
    assert.equal(moved[matchedKey],true);
    assert.notDeepEqual(config(moved),config(baseline));
    assert.notEqual(await readings.textContent(),summary);
    await shot("rilascio");
    await change(()=>page.locator("#undo-edit").press("Enter"));
    assert.deepEqual(config(await preview()),config(baseline));
    await shot("annulla");
    await change(()=>page.locator("#redo-edit").press("Enter"));
    await shot("ripeti");
    // Different stays per side (#136/#137) is a document edit, kept on save.
    await change(()=>page.locator("#plane-stays-per-side").check());
    await shot("sganciati");
    await change(()=>bend.press("ArrowUp"));
    const solo=await preview();
    assert.equal(solo[matchedKey],false);
    assert.deepEqual(config(solo).stays[left],config(moved).stays[left]);
    assert.notDeepEqual(config(solo).stays[drive],config(moved).stays[drive]);
    await shot("tastiera");
    const [download]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
    const saved=JSON.parse(await fs.readFile(await download.path(),"utf8"));
    assert.deepEqual(saved,solo.document);
    await fs.writeFile(path.join(folder,"carro.json"),JSON.stringify(saved,null,2));
    await open(saved);
    await shot("riaperto");
    assert.deepEqual(config(await preview()),config(solo));
    assert.equal(await page.locator("#plane-stays-per-side").isChecked(),true);
    await member.press("Enter");
    await shot("rimozione");
    await change(()=>card.locator('[data-bend-remove="0"]').click());
    assert.equal(config(await preview()).stays[drive].bends.length,1);
    await shot("rimossa");
    const panel=page.locator("#panel-"+family+"-stays");
    if (!(await panel.evaluate(el=>el.open))) await panel.locator(":scope > summary").press("Enter");
    await shot("scheda-fodero");
    await page.locator("#"+family+"-stay-bends > summary").press("Enter");
    const radius=page.locator('#'+family+'-stay-bends [data-rear-value="radius_mm"]').first();
    assert.equal(Number(await radius.inputValue()),80);
    await radius.fill("2");
    await page.locator("#"+family+"-stay-bends button").press("Enter");
    await page.locator("#"+family+"-stay-bends [role=alert]").filter({hasText:/.+/}).waitFor();
    await shot("raggio-non-valido");
    await radius.fill("90");
    await change(()=>page.locator("#"+family+"-stay-bends button").press("Enter"));
    assert.equal(config(await preview()).stays[drive].bends[0].radius_mm,90);
    await shot("raggio-corretto");
    await panel.locator(":scope > summary").press("Escape");
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    assert.deepEqual(errors,[]);
    const result=({rear_triangle:r,seat_brake_clearance})=>({brake:seat_brake_clearance?.[drive],length:r.stays[drive].length_mm,
      gaps:r.clearance.rows.filter(v=>v.stay_id===drive && ["rear_tire","chainring_0_outer"].includes(v.target_id))
        .map(v=>[v.target_id,v.lower_mm,v.upper_mm])});
    await fs.writeFile(path.join(folder,"misure.json"),JSON.stringify({initial:result(initial),saved:result(solo)},null,2));
    for (const preset of ["gravel","blank"]) {
      const document=await makePreset(preset);
      if (preset === "blank" && !vertical) {
        (document.frame ?? document).geometry.bb_width=91.54949682202187;
        await open(document);
        await selectView("top");
        const bb = await page.locator("#drawing [data-view-part=dimensions] text").filter({hasText:/^BB /}).textContent();
        assert.equal(bb,"BB 91.5 mm");
      }
      for (const role of ["chain_drive","chain_left","seat_drive","seat_left"]) {
        await addFromCard(document,view,role,"y",preset+"-"+view+"-"+role);
        if (!vertical) await addFromCard(document,"side",role,"z",preset+"-side-"+role);
      }
    }
    const longtail = require("../examples/longtail-wizard-project.json");
    await addFromCard(longtail,view,drive,"y","longtail-"+view+"-"+drive);
    assert.deepEqual(errors,[]);
    console.log(width+" × "+height+" passed");
  } finally {await context.close();}
}

(async()=>{
  const browser=await chromium.launch();
  try {
    for(const [w,h] of [[1366,768],[844,390]])
      if(!process.env.BIKECRAFT_WIDTH || Number(process.env.BIKECRAFT_WIDTH)===w) await exercise(browser,w,h);
  }
  finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
