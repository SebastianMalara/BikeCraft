// Keyboard editing, undo, real JSON download/reopen, localized controls and a11y.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {addDefaultDrivetrain, studioEntryUrl} = require("./studio_smoke_input.cjs");
const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const old = require("../tests/fixtures/core_contract/v1/assembly_flat.json");

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width,height}, hasTouch:width === 844, deviceScaleFactor:Math.ceil(Math.max(1,1650/width,962/height)), bypassCSP:true});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", e => {window.cableProject = e.detail.document;}));
  page.setDefaultTimeout(20000);
  const dir = artifacts && path.join(artifacts, width+"x"+height);
  if (dir) await fs.mkdir(dir,{recursive:true});
  let count = 0;
  async function shot(state) {
    if (dir) await page.screenshot({timeout:60000, animations:"disabled", path:path.join(dir,String(++count).padStart(2,"0")+"-"+state+".png")});
  }
  const el = selector => page.locator(selector);
  async function press(selector, name) {await el(selector).press("Enter"); await shot(name);}
  async function select(selector, value) {await el(selector).selectOption(value); await shot(value);}
  async function load(document, name) {
    await el("#file").setInputFiles({name, mimeType:"application/json", buffer:Buffer.from(JSON.stringify(document))});
    await page.waitForFunction(label => window.cableProject?.frame?.geometry?.name === label,document.frame.geometry.name);
    await shot("import");
  }
  async function audit(selector) {
    const results = await page.evaluate(async target => (await window.axe.run(target,{runOnly:{
      type:"tag", values:["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]}})).violations.map(v => [v.id,v.nodes.map(n=>n.target)]),selector);
    assert.deepEqual(results,[]);
  }
  const route = "#cable-route-dialog";
  const guide = "#cable-guide-dialog";
  try {
    await page.goto(base);
    await el("#save:enabled").waitFor();
    await shot("start");
    await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js")});
    const seed = structuredClone(old);
    seed.frame.geometry.name = "Cable routing";
    seed.cables = {guides:[{id:"entry",kind:"port",distance_mm:90},{id:"exit",kind:"port",distance_mm:230}],
      routes:[{id:"line",waypoints:[[0,0,0],{guide:"entry"},{guide:"exit"}]}]};
    await load(seed,"older.json");
    const original = await page.evaluate(()=>window.cableProject.cables);
    assert.equal(original.routes[0].routing,undefined);
    for (const source of ["tubes","brakes","drivetrain"]) {
      await press("#panel-"+source+" > summary","card-"+source);
      if (source === "drivetrain") {
        await addDefaultDrivetrain(page);
        await page.waitForFunction(() => window.cableProject?.drivetrain);
        await press("#drivetrain-advanced > summary", "drivetrain-advanced");
      }
      const link = "#panel-"+source+" button[data-l10n='cables.routing.title']";
      assert.equal(await el(link).isVisible(),true);
      await press(link,"routing-from-"+source);
      await el("#panel-accessories.palette-front[open] #cable-panel[open] > summary:focus").waitFor();
      assert.deepEqual(await page.evaluate(()=>window.cableProject.cables),original);
      if (source !== "drivetrain") {
        await press("#cable-routing-heading","collapse-routing");
        await press("#panel-accessories > summary","close-accessories");
        await press("#panel-"+source+" > summary","close-"+source);
      }
    }
    await press("#cable-guide-new","guide");
    await select(guide+" [name=kind]","clip");
    await press(guide+" details > summary","dimensions");
    await el(guide+" [name=opening_mm]").fill("2.5");
    await shot("clip-opening");
    await audit(guide);
    await press(guide+" [type=submit]","save-clip");
    await page.waitForFunction(()=>window.cableProject.cables.guides.at(-1).opening_mm===2.5);
    const withClip = await page.evaluate(()=>window.cableProject.cables);
    const line = '#cable-list button';
    await el(line).filter({hasText:/\bline\b/}).press("Enter"); await shot("edit-route");
    await select(route+" [name=purpose]","motor");
    await select(route+" [name=routing]","mixed");
    await press(route+" button[data-l10n='cables.routing.addSpan']","span");
    await select(route+" [name=entry]","entry");
    await select(route+" [name=exit]","exit");
    await select(route+" [name=exit]","entry");
    await press(route+" [type=submit]","invalid-span");
    await el(route+' [role="alert"]:visible').waitFor();
    await shot("span-error");
    assert.deepEqual(await page.evaluate(()=>window.cableProject.cables),withClip);
    await select(route+" [name=exit]","exit");
    await audit(route);
    await press(route+" [type=submit]","save-route");
    await page.waitForFunction(()=>window.cableProject.cables.routes[0].routing==="mixed");
    const updated = await page.evaluate(()=>window.cableProject.cables);
    assert.deepEqual(updated.routes[0].internal_spans,[{entry:"entry",exit:"exit"}]);
    await press("#undo-edit","undo");
    await page.waitForFunction(()=>!window.cableProject.cables.routes[0].routing);
    assert.deepEqual(await page.evaluate(()=>window.cableProject.cables),withClip);
    await press("#redo-edit","redo");
    await page.waitForFunction(()=>window.cableProject.cables.routes[0].routing==="mixed");
    if (width === 1650) {
      await press("#panel-project > summary","project");
      await press("#open-component-library","library");
      await el("#library-fields:enabled").waitFor();
      await select("#library-family","cable_clip");
      await select("#library-slot","cable_clip:guida-1");
      await select("#library-preset",JSON.stringify(["generic-cable-clip",1]));
      await press("#library-preview","preset-preview");
      await el("#library-confirm:enabled").waitFor();
      await press("#library-confirm","preset-apply");
      await page.waitForFunction(()=>window.cableProject.component_presets?.["cable_clip:guida-1"]?.revision===1);
      await el("#component-library").waitFor({state:"hidden"});
      await shot("library-closed");
      updated.guides.at(-1).opening_mm = 2;
    }
    const [download] = await Promise.all([page.waitForEvent("download"),press("#save","download")]);
    const saved = JSON.parse(await fs.readFile(await download.path(),"utf8"));
    assert.deepEqual(saved.cables,updated);
    await load(old,"reset.json");
    await load(saved,"saved.json");
    assert.deepEqual(await page.evaluate(()=>window.cableProject.cables),updated);
    const labels = {it:"Passaggio cavi e tubi",en:"Cable and hose routing",de:"Zug- und Leitungsführung",
      es:"Guiado de cables y latiguillos",fr:"Passage des câbles et durites",pt:"Passagem de cabos e mangueiras"};
    for (const [lang,name] of Object.entries(labels)) {
      await press("#open-preferences","preferences");
      await select("#preferences-ui-language",lang);
      await press("#preferences-save","language-"+lang);
      assert.equal(await el("#cable-routing-heading").textContent(),name);
      for (const source of ["tubes","brakes","drivetrain"]) {
        assert.equal(await el("#panel-"+source+" button[data-l10n='cables.routing.title']").textContent(),name);
      }
      // The Studio modules live under the entry point's (fingerprinted) folder.
      const translated = await page.evaluate(async moduleUrl => {
        const {text} = await import(moduleUrl);
        return ["cables.kind.clip","cables.routing.mixed","cables.purpose.motor"].map(key=>text(key));
      }, new URL("i18n.js", await studioEntryUrl(page)).href);
      const summary = await el("#cable-list").textContent();
      for (const term of translated) assert.ok(summary.includes(term),lang+" "+term);
    }
    assert.deepEqual(errors,[]);
    console.log("PASS cable routing",width,height);
  } catch(error) {
    console.error("Cable editor state", errors, await page.locator("dialog[open] [role=alert]").allTextContents());
    throw error;
  } finally {await page.close();}
}

(async()=>{
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || "chromium"});
  try {
    const widths = process.argv.slice(2).map(Number);
    for (const [w,h] of [[1650,962],[1366,768],[844,390]]) {
      if (!widths.length || widths.includes(w)) await exercise(browser,w,h);
    }
  } finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
