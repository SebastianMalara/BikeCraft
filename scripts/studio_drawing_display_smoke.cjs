#!/usr/bin/env node
// Run against either edition using BIKECRAFT_STUDIO_URL and the local axe path.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const output = process.env.BIKECRAFT_UX_ARTIFACTS || "build/studio-drawing-display";
const axe = process.env.BIKECRAFT_AXE_PATH;
const root = path.join(__dirname, "..");
const gravel = path.join(root, "tests/fixtures/core_contract/v1/gravel.json");
const albarda = path.join(root, "examples/albarda-custom-m.json");
const mixte = path.join(root, "examples/mixte-mounted-assembly-study.json");
const codes = {effective_top_tube:"ETT", top_tube:"TT", stack:"Stack", reach:"Reach", seat_length:"ST",
  head_length:"HT", lower_headset_stack:"LHS", fork_length:"A-C", fork_offset:"Rake", bb_drop:"BBD",
  chainstay:"CS", wheelbase:"WB", front_center:"FC", trail:"Trail", seat_angle:"SA", head_angle:"HA"};
const keys = Object.keys(codes);
const settings = page => page.locator("#drawing-settings");
const settingsEntry = page => page.locator("#open-drawing-settings");

async function readyToDraw(page) {
  await page.locator("#save:enabled").waitFor();
  const notice = page.locator("#static-demo-banner button");
  if (await notice.isVisible()) await notice.press("Enter");
}

async function checkSettings(page, title, groups) {
  const panel = page.getByRole("dialog", {name: title});
  await panel.waitFor();
  assert.deepEqual(await panel.locator("legend").allTextContents(), groups);
  const names = new Set();
  for (const [id, code] of Object.entries(codes)) {
    const input = panel.locator(`[data-standard-dimension-option="${id}"]`);
    const label = input.locator("..");
    await label.scrollIntoViewIfNeeded();
    const name = await label.innerText();
    assert.ok(name.includes(code) && name.trim().length > code.length + 2, id);
    const accessibleName = name.replace(/\s+/g, " ").trim();
    assert.equal(await panel.getByRole("checkbox", {name: accessibleName, exact: true}).count(), 1);
    names.add(accessibleName);
    const check = await input.boundingBox();
    const abbreviation = await label.locator("[data-standard-dimension-code]").boundingBox();
    const description = await label.locator("span").last().boundingBox();
    const container = await panel.locator("#drawing-standard-list").boundingBox();
    assert.ok(check.width >= 12 && check.width <= 24, id);
    assert.ok(check.x + check.width < abbreviation.x, id);
    assert.ok(abbreviation.x + abbreviation.width < description.x && description.width > 0, id);
    assert.ok(description.x + description.width <= container.x + container.width, id);
  }
  assert.equal(names.size, keys.length);
}

async function run(browser, width, height) {
  const phone = width === 844;
  const page = await browser.newPage({viewport:{width,height}, locale:"it-IT",
    deviceScaleFactor:Math.max(1650/width,962/height)+.02, hasTouch:phone, isMobile:phone, bypassCSP:Boolean(axe)});
  const dir = path.join(output, String(width));
  await fs.mkdir(dir,{recursive:true});
  let count = 0;
  const capture = name => page.screenshot({path:path.join(dir,String(++count).padStart(2,"0")+"-"+name+".png")});
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("dialog", d => d.accept());
  page.setDefaultTimeout(30000);
  await page.addInitScript(() => document.addEventListener("bikecraft:preview", e => {
    window.drawingDisplay = e.detail;
    window.drawingRevision = (window.drawingRevision ?? 0) + 1;
  }));
  const parts = page.locator("#drawing-parts > summary");
  const centerlines = page.locator("#drawing-centerlines");
  const standards = page.locator("#drawing-standard-dimensions");
  const layer = page.locator("#drawing [data-standard-dimension]");
  const axis = page.locator("#drawing [data-tube-centerline]");
  const dropdown = settingsEntry(page);
  const closeSettings = async () => {
    await page.keyboard.press("Escape");
    await settings(page).waitFor({state:"hidden"});
    assert.equal(await page.locator(":focus").getAttribute("id"), "open-drawing-settings");
  };
  const reading = id => page.locator(`#drawing [data-standard-dimension="${id}"]`);
  const line = id => page.locator(`#drawing [data-standard-dimension-line="${id}"]`);
  const option = id => page.locator(`[data-standard-dimension-option="${id}"]`);
  const expected = phone ? ["stack","reach","bb_drop","wheelbase","seat_angle","head_angle"] : keys;
  const ready = () => readyToDraw(page);
  const revision = () => page.evaluate(() => window.drawingRevision);
  async function render(action) {
    const before = await revision();
    await action();
    await page.waitForFunction(n => window.drawingRevision > n, before);
    await ready();
  }
  const open = file => render(() => page.locator("#file").setInputFiles(file));
  const drawingView = id => render(() => page.locator(`[data-view="${id}"]`).press("Enter"));
  async function checkReadings(ids) {
    await page.waitForFunction(n => document.querySelectorAll("#drawing [data-standard-dimension]").length === n, ids.length);
    const result = await layer.evaluateAll(els => {
      const boxes = els.map(el => el.querySelector("rect").getBoundingClientRect());
      const overlap = (a,b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
      const collision = boxes.some((a,i) => boxes.slice(i+1).some(b => overlap(a,b)));
      const tubes = [...document.querySelectorAll("#drawing [data-studio-shade]")].map(el => el.getBoundingClientRect());
      const bounds = document.querySelector("#drawing svg").getBoundingClientRect();
      return {ids:els.map(el => el.dataset.standardDimension), collision,
        clipped:boxes.some(box => box.left < bounds.left || box.right > bounds.right ||
          box.top < bounds.top || box.bottom > bounds.bottom),
        tubeCollision:boxes.some(a => tubes.some(b => overlap(a,b)))};
    });
    assert.deepEqual(result.ids.sort(), [...ids].sort());
    assert.equal(result.collision, false);
    assert.equal(result.clipped, false);
    assert.equal(result.tubeCollision, false);
  }
  async function checkLabels() {
    const labels = await layer.evaluateAll(els => els.map(el => [
      el.dataset.standardDimension, Number(el.dataset.value), el.querySelector("text").textContent,
      el.getAttribute("aria-label"), el.querySelector("title").textContent,
    ]));
    const locale = new Intl.NumberFormat("it-IT",{useGrouping:false, maximumFractionDigits:1});
    for (const [id,value,visible,accessible,title] of labels) {
      const angle = id.endsWith("_angle");
      const formatted = locale.format(value) + (angle ? "°" : "");
      assert.equal(visible, codes[id] + " " + formatted);
      assert.ok(accessible.endsWith(" " + formatted + (angle ? "" : " mm")));
      assert.equal(title,accessible);
    }
    for (const [id, code] of Object.entries(codes)) {
      const selector = `[data-standard-dimension-code="${id}"]`;
      assert.equal(await page.locator(`.metrics ${selector}`).textContent(), code);
      assert.equal(await option(id).locator("..").locator(selector).textContent(), code);
    }
  }
  async function checkEmphasis(id, opacity) {
    await page.waitForFunction(({id,opacity}) => {
      const label = document.querySelector(`[data-standard-dimension="${id}"] text`);
      const line = document.querySelector(`[data-standard-dimension-line="${id}"]`);
      return label && line && [label,line].every(el => Number(getComputedStyle(el).opacity) === opacity);
    }, {id, opacity});
  }
  async function checkPhoneAngle(name) {
    const before = Number(await reading("seat_angle").getAttribute("data-value"));
    const seat = page.locator('#drawing [data-tube="seat_tube"]').first();
    await seat.press("Enter");
    const edit = page.locator("#drawing-tube-card [data-dimension=angle]");
    await edit.locator("button").press("Enter");
    const input = edit.locator("input");
    await checkEmphasis("seat_angle",1);
    const target = Number(await input.inputValue()) + .5;
    await input.fill(String(target));
    await render(() => input.press("Enter"));
    const result = await page.evaluate(() => ({
      chord:window.drawingDisplay.editable_parts.seat_tube.side.angle,
      ground:window.drawingDisplay.ground_controls.seat_angle,
    }));
    assert.ok(Math.abs(result.chord - target) < .01);
    assert.notEqual(result.ground, before);
    await page.waitForFunction(angle =>
      Number(document.querySelector('[data-standard-dimension="seat_angle"]')?.dataset.value) === angle, result.ground);
    await capture(name + "-angolo-sella-modificato");
    await edit.locator("button").press("Escape");
  }
  const shades = () => page.locator("#drawing [data-studio-shade]").evaluateAll(els => els.map(el => [
    Object.values(el.closest("[data-shaded-member]").dataset).join("|"),
    getComputedStyle(el)[el.dataset.studioShade],
  ]));
  async function audit() {
    if (!axe) return;
    await page.addScriptTag({path:axe});
    const violations = await page.evaluate(async () => (await window.axe.run(document, {
      runOnly:{type:"tag", values:["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]},
    })).violations.map(v => [v.id,v.nodes.map(n => n.target)]));
    assert.deepEqual(violations, []);
  }
  async function svgExport(hasAxes, excludesStack = false) {
    await page.locator("#open-drawing-export").press("Enter");
    await capture(hasAxes ? "export-con-mezzerie" : "export-senza-mezzerie");
    // The chosen standard dimensions travel with the file by default (#139).
    assert.equal(await page.locator("#export-standard").isChecked(), true);
    assert.match(await page.locator("#export-standard-summary").innerText(),
      excludesStack ? /Nel file: WB, Reach/ : /Nel file: WB, Stack, Reach/);
    const [file] = await Promise.all([page.waitForEvent("download"),page.locator("#export-svg").press("Enter")]);
    const xml = await fs.readFile(await file.path(),"utf8");
    assert.equal(xml.includes("data-tube-centerline"),hasAxes);
    assert.doesNotMatch(xml, /data-studio-shade|role="button"|tabindex=|data-drag=/);
    if (!phone) assert.equal((xml.match(/data-standard-dimension="/g) ?? []).length, (await layer.count()));
    assert.ok(xml.includes('data-standard-dimension="reach"'));
    assert.equal(xml.includes('data-standard-dimension="stack"'), !excludesStack);
    assert.doesNotMatch(xml, />BB \d/, "the standard set owns the BB reading, as on screen");
    await page.locator("#export-standard").press("Space");
    const [plain] = await Promise.all([page.waitForEvent("download"),page.locator("#export-svg").press("Enter")]);
    assert.doesNotMatch(await fs.readFile(await plain.path(),"utf8"), /data-standard-dimension/);
    await page.keyboard.press("Escape");
  }
  async function pdfExport(hasAxes) {
    await page.locator("#open-sheet").press("Enter");
    await page.locator("#sheet-calculate").press("Enter");
    await page.locator("#sheet-preview > svg").waitFor();
    assert.equal(await page.locator("#sheet-preview [data-tube-centerline]").count() > 0,hasAxes);
    await capture(hasAxes ? "tavola-con-mezzerie" : "tavola-senza-mezzerie");
    const [file] = await Promise.all([page.waitForEvent("download"),page.locator("#sheet-download-pdf").press("Enter")]);
    const bytes = await fs.readFile(await file.path());
    assert.equal(bytes.subarray(0,5).toString(),"%PDF-");
    await page.keyboard.press("Escape");
  }
  try {
    await page.goto(url);
    await ready();
    await checkReadings(expected);
    assert.equal(await standards.isChecked(), true);
    assert.equal(await centerlines.isChecked(), true);
    assert.equal(await axis.first().isVisible(), true);
    assert.equal(await axis.first().evaluate(el => getComputedStyle(el).pointerEvents), "none");
    await capture("avvio");
    await open(gravel);
    await checkReadings(expected);
    await checkLabels();
    await capture("gravel");
    await checkEmphasis("reach",.8);
    assert.equal(await line("reach").evaluate(el => getComputedStyle(el).pointerEvents),"none");
    const contrast = await reading("reach").evaluate(el => {
      const rgb = value => value.match(/[\d.]+/g).map(Number);
      const fg = getComputedStyle(el.querySelector("text")), bg = rgb(getComputedStyle(el.querySelector("rect")).fill);
      const alpha = Number(fg.opacity);
      const blended = rgb(fg.fill).map((value,i) => value * alpha + bg[i] * (1 - alpha));
      const luminance = color => color.map(value => value / 255)
        .map(value => value <= .04045 ? value / 12.92 : ((value + .055) / 1.055) ** 2.4)
        .reduce((sum,value,i) => sum + value * [.2126,.7152,.0722][i],0);
      return (luminance(bg) + .05) / (luminance(blended) + .05);
    });
    console.log(`Label contrast at 80%: ${contrast.toFixed(2)}:1`);
    await reading("reach").hover();
    await checkEmphasis("reach",1);
    await capture("quota-hover");
    await page.mouse.move(0,0);
    await checkEmphasis("reach",.8);
    await reading("reach").focus();
    await checkEmphasis("reach",1);
    await capture("quota-focus");
    await page.locator("#drawing").focus();
    await checkEmphasis("reach",.8);
    await page.locator("#drawing-details-toggle").click();
    const legend = page.locator("details:has(#standard-geometry-metrics)");
    await legend.locator("summary").click();
    assert.match(await legend.locator('[data-l10n="drawing.standardDimensions.units"]').innerText(), /mm.*°.*LHS/);
    assert.match(await legend.locator("#standard-geometry-reference").innerText(), /riferimento suolo/);
    assert.match(await legend.locator('dt:has([data-standard-dimension-code="lower_headset_stack"])').innerText(),
      /Stack serie sterzo inferiore\s*LHS/);
    await capture("legenda");
    await legend.locator("summary").click();
    await page.locator("#drawing-details-toggle").click();
    if (phone) {
      await checkPhoneAngle("gravel");
      await open(gravel);
      await checkReadings(expected);
    }
    await page.evaluate(() => window.scrollTo(0,0));
    const canvas = () => page.locator("#drawing svg").evaluate(svg => ({
      rect:svg.getBoundingClientRect().toJSON(), viewBox:svg.getAttribute("viewBox"),
    }));
    const beforePalette = await canvas();
    const drivetrain = page.locator("#panel-drivetrain > summary");
    await drivetrain.press("Enter");
    await page.locator("#panel-drivetrain[open]").waitFor();
    assert.deepEqual(await canvas(),beforePalette);
    await checkReadings(expected);
    await capture("scheda-galleggiante");
    if (phone) await parts.press("Enter");
    else await parts.click();
    await centerlines.click();
    await axis.first().waitFor({state:"hidden"});
    await centerlines.click();
    await standards.click();
    await layer.first().waitFor({state:"hidden"});
    await standards.click();
    await dropdown.click();
    await capture("impostazioni-disegno");
    await checkSettings(page, "Impostazioni disegno", ["Posizione", "Telaio", "Avantreno"]);
    const stackLabel = option("stack").locator("..").locator("span").last();
    if (phone) await stackLabel.tap();
    else await stackLabel.click();
    await checkReadings(expected.filter(id => id !== "stack"));
    await capture("scheda-e-opzioni-quote");
    await option("stack").press("Space");
    await closeSettings();
    if (phone) await parts.press("Enter");
    else await parts.click();
    await drivetrain.press("Escape");
    await page.locator("#panel-drivetrain[open]").waitFor({state:"hidden"});
    await checkReadings(expected);
    if (!phone) { await svgExport(true); await pdfExport(true); }
    await parts.press("Enter");
    await capture("parti-visibili");
    await centerlines.press("Space");
    await axis.first().waitFor({state:"hidden"});
    await capture("mezzerie-spente");
    await parts.press("Enter");
    await capture("laterale-senza-mezzerie");
    if (!phone) { await svgExport(false); await pdfExport(false); }
    await page.reload();
    await ready();
    assert.equal(await centerlines.isChecked(), false);
    await axis.first().waitFor({state:"hidden"});
    await capture("mezzerie-ricordate");
    await parts.press("Enter");
    await centerlines.press("Space");
    await standards.press("Space");
    await layer.first().waitFor({state:"hidden"});
    await capture("preset-spento");
    await page.reload();
    await ready();
    assert.equal(await standards.isChecked(), false);
    assert.equal(await centerlines.isChecked(), true);
    await capture("preset-spento-ricordato");
    await parts.press("Enter");
    await standards.press("Space");
    await dropdown.press("Enter");
    await option("stack").press("Space");
    await checkReadings(expected.filter(id => id !== "stack"));
    await capture("stack-nascosto");
    await audit();
    await page.reload();
    await ready();
    assert.equal(await option("stack").isChecked(), false);
    await checkReadings(expected.filter(id => id !== "stack"));
    await capture("stack-nascosto-ricordato");
    await svgExport(true, true);
    await parts.press("Enter");
    await dropdown.press("Enter");
    await option("stack").press("Space");
    await capture("stack-ripristinato");
    await closeSettings();
    await parts.press("Enter");

    await open(mixte);
    await checkReadings(expected.filter(id => id !== "top_tube"));
    await checkLabels();
    await capture("mixte");
    if (phone) await checkPhoneAngle("mixte");
    await open(albarda);
    await checkReadings(expected);
    await checkLabels();
    await capture("albarda");
    if (phone) await checkPhoneAngle("albarda");
    const project = JSON.parse(await fs.readFile(albarda,"utf8"));
    project.drawing_annotations = [
      {id:"measured-reach", kind:"horizontal", label:"Riferimento reach", offset_mm:45,
        anchors:[{kind:"datum",datum:"bb"}, {kind:"datum",datum:"head_top"}]},
      {id:"own-note", kind:"note", label:"Controllare", offset_mm:130, anchors:[{kind:"datum",datum:"rear_axle"}]},
    ];
    await open({name:"annotated.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(project))});
    await checkReadings(expected.filter(id => id !== "reach"));
    assert.equal(await page.locator("#drawing [data-annotation]").count(),2);
    await capture("quote-personali");
    await open(albarda);
    await checkReadings(expected);
    const before = await shades();
    const pick = async host => {
      const target = page.locator("#drawing-tube-target");
      await target.selectOption("host/"+host);
      await page.locator("#drawing-tube-choose").press("Enter");
    };
    await page.locator("#view-more").press("Enter");
    await page.locator("#drawing-add-tube").press("Enter");
    await capture("aggiungi-tubo");
    await pick("top_tube");
    await capture("primo-aggancio");
    await render(() => pick("down_tube"));
    const extra = page.locator('#drawing [data-extra-tube="tube-1"]').first();
    await extra.waitFor();
    const added = await shades();
    assert.equal(added.length, before.length+1);
    assert.deepEqual(added.filter(([id])=>!id.includes("tube-1")),before);
    assert.ok(!before.some(([,shade])=>shade===added.find(([id])=>id.includes("tube-1"))[1]));
    await capture("tubo-aggiunto");
    await extra.press("Enter");
    assert.ok(await extra.evaluate(el => el.hasAttribute("data-selected-part") && getComputedStyle(el).filter !== "none"));
    await capture("tubo-selezionato");
    await render(() => page.locator("#drawing-remove-tube").press("Enter"));
    assert.deepEqual(await shades(),before);
    await capture("tubo-rimosso");
    await page.locator('#drawing [data-drawing-component="wheel.front"][tabindex="0"]').press("Enter");
    await page.locator('#drawing-tube-card[data-component="wheel.front"]:visible').waitFor();
    await capture("ruota-selezionata");
    await page.keyboard.press("Escape");

    const seat = page.locator('#drawing [data-tube="seat_tube"]').first();
    const headset = page.locator("#panel-headset > summary");
    await headset.press("Enter");
    await page.locator("#panel-headset[open]").waitFor();
    await capture("serie-sterzo-aperta");
    const point = await seat.locator("[data-tube-centerline]").evaluate(el => {
      const {x,y} = el.getPointAtLength(el.getTotalLength() * .6);
      const p = new DOMPoint(x,y).matrixTransform(el.getScreenCTM());
      return {x:p.x,y:p.y,reachable:el.parentElement.contains(document.elementFromPoint(p.x,p.y))};
    });
    if (!phone && point.reachable) await page.mouse.click(point.x,point.y);
    else await seat.press("Enter");
    const edit = page.locator("#drawing-tube-card [data-dimension=length]");
    assert.equal(await edit.locator("button").getAttribute("title"),"Lunghezza piantone");
    await edit.locator("button").click();
    const length = await page.evaluate(() => window.drawingDisplay.editable_parts.seat_tube.side.length);
    const input = edit.locator("input");
    assert.equal(await input.getAttribute("aria-label"),"Lunghezza piantone (mm)");
    if (!phone) await checkEmphasis("seat_length",1);
    await input.fill("-1");
    await input.press("Enter");
    await input.locator('xpath=self::*[@aria-invalid="true"]').waitFor();
    await capture("quota-rifiutata");
    await input.fill(String(Math.round(length)+5));
    await render(() => input.press("Enter"));
    assert.ok(Math.abs(await page.evaluate(() => window.drawingDisplay.editable_parts.seat_tube.side.length) - Math.round(length)-5)<.01);
    assert.equal(await page.locator("#panel-headset[open]").count(),1);
    await capture("quota-modificata");
    await page.keyboard.press("Escape");
    await headset.press("Escape");
    await page.locator("#panel-headset[open]").waitFor({state:"hidden"});

    const handle = page.locator('#drawing [data-drag="head"]');
    await handle.scrollIntoViewIfNeeded();
    const bb = await handle.boundingBox();
    const x=bb.x+bb.width/2,y=bb.y+bb.height/2;
    const reach = Number(await reading("reach").getAttribute("data-value"));
    await page.mouse.move(x,y);
    await page.mouse.down();
    const scale = await handle.evaluate(el => el.getScreenCTM().a);
    await page.mouse.move(x + 12 * scale,y - 6 * scale,{steps:3});
    await capture("trascinamento");
    await render(() => page.mouse.up());
    await page.waitForFunction(value => Number(document.querySelector('[data-standard-dimension=reach]')?.dataset.value) !== value &&
      document.querySelector('[data-standard-dimension=reach]'),reach);
    await capture("nodo-spostato");
    await drawingView("top");
    assert.equal(await layer.count(),0);
    assert.ok(await axis.count() >= 4);
    await capture("piano-foderi-orizzontali");
    await drawingView("seat_plan");
    assert.equal(await layer.count(),0);
    assert.ok(await axis.count() >= 4);
    await capture("piano-foderi-verticali");

    assert.deepEqual(errors,[]);
    console.log(`PASS ${width} × ${height} ${url}`);
  } catch (error) {
    await capture("errore").catch(()=>{});
    throw error;
  } finally { await page.close(); }
}

async function main() {
  const browser = await chromium.launch();
  try {
    for (const [width,height] of [[1366,768],[844,390]]) await run(browser,width,height);
  } finally { await browser.close(); }

  const context = await chromium.launchPersistentContext("", {
    channel: "chrome", viewport: null, locale: "en", args: ["--window-size=1280,1400", "--force-device-scale-factor=2"],
  });
  const page = context.pages()[0];
  const metrics = () => page.evaluate(() => ({width: innerWidth, height: innerHeight, dpr: devicePixelRatio}));
  const outputZoom = path.join(output, "zoom");
  await fs.mkdir(outputZoom, {recursive:true});
  const capture = name => page.screenshot({path: path.join(outputZoom, name + ".png")});
  try {
    await page.goto(url);
    const initial = await metrics();
    await page.goto("chrome://settings");
    await page.evaluate(() => new Promise(resolve => chrome.settingsPrivate.setDefaultZoom(2, resolve)));
    await page.goto(url);
    const zoom = await metrics();
    assert.equal(zoom.dpr, initial.dpr * 2);
    assert.ok(Math.abs(initial.width / 2 - zoom.width) < 2);
    await readyToDraw(page);
    assert.equal(await page.locator("#studio-rotate-device").isVisible(), false);
    await capture("studio");
    await page.locator("#drawing-parts > summary").press("Enter");
    await capture("visible-parts");
    await settingsEntry(page).press("Enter");
    await capture("drawing-settings");
    await checkSettings(page, "Drawing settings", ["Fit", "Frame", "Front end"]);
    await page.getByRole("checkbox", {name: /LHS /}).press("Space");
    assert.equal(await page.getByRole("checkbox", {name: /LHS /}).isChecked(), false);
    await capture("dimension-unchecked");
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(":focus").getAttribute("id"), "open-drawing-settings");
    await capture("settings-closed");
    console.log(`PASS English Drawing settings at real 200% zoom (${zoom.width} × ${zoom.height}) ${url}`);
  } finally { await context.close(); }
}
main().catch(error => { console.error(error); process.exitCode=1; });
