#!/usr/bin/env node
// Point selection and real document history across the four ordinary frame topologies.
const assert=require("node:assert/strict");
const fs=require("node:fs/promises");
const path=require("node:path");
const {chromium}=require("playwright");
const url=process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8769";
const output=process.env.BIKECRAFT_UX_ARTIFACTS || "/tmp/bikecraft-drawing-tubes";
const families=[
  ["diamond","braced-diamond-study.json","top_tube","down_tube"],
  ["mixte","mixte-study.json","seat_tube","down_tube"],
  ["branched","open-branched-frame-study.json","seat_tube","trave-principale"],
  ["longtail","longtail-wizard-project.json","top_tube","down_tube"],
];

async function run(browser,width,height,existingContext) {
  const touch=width===844;
  const context=existingContext || await browser.newContext({viewport:{width,height},deviceScaleFactor:Math.max(1650/width,962/height)+.01,locale:"it-IT",hasTouch:touch,bypassCSP:Boolean(process.env.BIKECRAFT_AXE_PATH)});
  const page=context.pages()[0] ?? await context.newPage();
  page.setDefaultTimeout(90000);
  const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  page.on("dialog",d=>d.accept());
  await page.addInitScript(()=>document.addEventListener("bikecraft:preview",e=>{window.preview=e.detail;window.revision=(window.revision||0)+1;}));
  try {
    await page.goto(url);
    const ready=()=>page.waitForFunction(()=>window.preview && !document.querySelector("#save").disabled);
    await ready();
    if(process.env.BIKECRAFT_AXE_PATH) await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH});
    async function audit() {
      if(!process.env.BIKECRAFT_AXE_PATH) return;
      const violations=await page.evaluate(async()=>(await axe.run(document,{runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]}})).violations.map(v=>[v.id,v.nodes.map(n=>n.target)]));
      assert.deepEqual(violations,[]);
    }
    for(const [name,fixture,firstHost,lastHost] of families) {
      const dir=path.join(output,String(width),name);
      await fs.mkdir(dir,{recursive:true});
      let n=0;
      const shot=label=>page.screenshot({path:path.join(dir,String(++n).padStart(2,"0")+"-"+label+".png")});
      async function rendered(fn) {
        const before=await page.evaluate(()=>window.revision);
        await fn();
        await page.waitForFunction(old=>window.revision>old,before);
        await ready();
      }
      const open=buffer=>rendered(()=>page.locator("#file").setInputFiles({name:"project.json",mimeType:"application/json",buffer}));
      const doc=()=>page.evaluate(()=>window.preview.document);
      const source=JSON.parse(await fs.readFile(path.join(__dirname,"../examples",fixture)));
      if(name==="diamond") delete source.topology;
      await open(Buffer.from(JSON.stringify(source)));
      const original=await doc();
      const originalIds=new Set(((original.frame??original).geometry.topology?.extra_tubes??[]).map(t=>t.id));
      const add=page.locator("#drawing-add-tube");
      const more=page.locator("#view-more");
      const openAdd=async () => {
        await more.press("Enter");
        await add.press("Enter");
      };
      await shot("project");
      if (name==="diamond") {
        await page.locator('#drawing [data-tube="top_tube"]').first().press("Enter");
        const card = page.locator("#drawing-tube-card:visible");
        await card.locator("#drawing-add-tube-from-card:enabled").waitFor();
        await card.locator("#drawing-remove-tube").waitFor();
        await shot("tube-card-actions");
        await card.locator("#drawing-add-tube-from-card").press("Enter");
      } else {
        await more.click();
        await shot("more");
        await add.click();
      }
      await shot("choose-start");
      if(name==="diamond") await audit();
      async function pick(host,fraction,step) {
        await page.locator("#drawing svg").scrollIntoViewIfNeeded();
        const pt=await page.evaluate(({host,fraction})=>{
          const guide=window.preview.tube_editor.hosts[host];
          if(!guide) throw Error("No CAD host "+host+" in "+Object.keys(window.preview.tube_editor.hosts));
          const [a,b]=guide, m=document.querySelector("#drawing svg").getScreenCTM();
          return new DOMPoint(a[0]+(b[0]-a[0])*fraction,a[1]+(b[1]-a[1])*fraction).matrixTransform(m).toJSON();
        },{host,fraction});
        if(!touch) {await page.mouse.move(pt.x,pt.y); await shot(step+"-snap");}
        if(touch) await page.touchscreen.tap(pt.x,pt.y); else await page.mouse.click(pt.x,pt.y);
      }
      await pick(firstHost,.45,"start");
      await page.waitForFunction(()=>document.querySelector("#drawing-tube-hint").textContent.includes("secondo"));
      await shot("start");
      await pick(lastHost,.55,"end");
      await page.waitForFunction(()=>document.querySelector("#drawing-tube-controls").hidden ||
        document.querySelector("#drawing-tube-hint").textContent.includes("impossibile"));
      assert.equal(await page.locator("#drawing-tube-controls").isHidden(),true,await page.locator("#drawing-tube-hint").textContent());
      await ready();
      await shot("new-tube");
      const edited=await doc();
      const tube=(edited.frame??edited).geometry.topology.extra_tubes.find(t=>!originalIds.has(t.id));
      assert.ok(tube && tube.material==="steel");
      const id="extra_tube_"+tube.id;
      const details=await page.evaluate(id=>window.preview.tube_details[id],id);
      await fs.writeFile(path.join(dir,"drawing-tube.json"),JSON.stringify(details,null,2));
      assert.equal(details.fabrication.cuts.length,2);
      assert.ok(details.fabrication.finished.axial_envelope_mm>0 && details.fabrication.estimated_mass_g>0);
      const [download]=await Promise.all([page.waitForEvent("download"),page.locator("#save").press("Enter")]);
      const bytes=await fs.readFile(await download.path());
      await fs.writeFile(path.join(dir,"project.json"),bytes);
      assert.deepEqual(JSON.parse(bytes),edited);
      await open(bytes);
      await shot("reopened");
      await page.locator('[data-extra-tube="'+tube.id+'"]').first().focus();
      await page.keyboard.press("Enter");
      await shot("selected");
      await rendered(()=>touch ? page.locator("#drawing-remove-tube").tap() : page.keyboard.press("Delete"));
      assert.equal(((await doc()).frame??await doc()).geometry.topology.extra_tubes.some(t=>t.id===tube.id),false);
      await shot("removed");
      await rendered(()=>page.locator("#undo-edit").press("Enter"));
      assert.deepEqual(await doc(),edited);
      await shot("undo");
      await rendered(()=>page.locator("#redo-edit").press("Enter"));
      await shot("redo");
      if(name==="diamond") {
        await openAdd();
        const target=page.locator("#drawing-tube-target"),choose=page.locator("#drawing-tube-choose");
        await target.selectOption("host/top_tube");
        await choose.press("Enter");
        await choose.press("Enter"); // Same host must be rejected without committing.
        await page.waitForFunction(()=>document.querySelector("#drawing-tube-hint").textContent.includes("impossibile"));
        await shot("invalid");
        await target.selectOption("host/down_tube");
        await rendered(()=>choose.press("Enter"));
        await shot("keyboard");
        await page.locator("#drawing-tube-card button").first().press("Enter");
        const row=page.locator('[data-extra-tube-id="tube-1"]');
        await row.locator('[name="material"]').selectOption("titanium");
        await row.locator('[name="diameter_mm"]').fill("14");
        await shot("stock");
        await rendered(()=>page.locator("#apply-topology").press("Enter"));
        const modified=await doc();
        assert.equal((modified.frame??modified).geometry.topology.extra_tubes.at(-1).material,"titanium");
        for(const panel of await page.locator(".inspector-section[open] > summary").all()) await panel.press("Enter");
        await rendered(()=>page.locator("#lock-frame").press("Enter"));
        assert.ok(await add.isDisabled());
        await shot("locked");
        await rendered(()=>page.locator("#lock-frame").press("Enter"));
        await openAdd();
        await page.keyboard.press("Escape");
        assert.ok(await page.locator("#drawing-tube-controls").isHidden());
      }
      console.log("PASS",width,name,tube.start,tube.end,details.fabrication.finished.axial_envelope_mm);
    }
    assert.deepEqual(errors,[]);
  } catch(e) {
    await fs.mkdir(output,{recursive:true});
    await page.screenshot({path:path.join(output,"failure-"+width+".png"),timeout:15000}).catch(()=>{});
    console.error(errors,await page.locator("#status").textContent());
    throw e;
  } finally {if(!existingContext) await context.close();}
}
(async()=>{
  if(process.argv.includes("--zoom")) {
    const context=await chromium.launchPersistentContext("",{headless:true,viewport:null,locale:"it-IT",
      channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium",args:["--window-size=1800,1120"]});
    try {
      const settings=context.pages()[0];
      await settings.goto("chrome://settings/");
      await settings.waitForFunction(()=>typeof chrome.settingsPrivate?.setDefaultZoom==="function");
      const initial=await settings.evaluate(()=>innerWidth);
      await settings.evaluate(()=>new Promise(done=>chrome.settingsPrivate.setDefaultZoom(2,done)));
      await settings.goto(url);
      const [width,height]=await settings.evaluate(()=>[innerWidth,innerHeight]);
      assert.ok(Math.abs(width-initial/2)<=1);
      await run(null,width,height,context);
    } finally {await context.close();}
    return;
  }
  const browser=await chromium.launch();
  try{for(const [w,h] of [[1366,768],[844,390]]) if(!process.env.BIKECRAFT_TEST_WIDTH || Number(process.env.BIKECRAFT_TEST_WIDTH)===w) await run(browser,w,h);}
  finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
