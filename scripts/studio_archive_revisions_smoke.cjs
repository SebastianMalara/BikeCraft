// #162: two same-name revisions archived within a minute are told apart by a
// revision note and by the changed-dimension summary, before Open. Stable IDs,
// Open/Compare/Share/Download stay; snapshotting stays one keystroke.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");
const base = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;
const sizes = (process.env.BIKECRAFT_SMOKE_SIZES || "1366x768,844x390,390x844").split(",").map(size => size.split("x").map(Number));
const road = require("../tests/fixtures/core_contract/v1/road.json");

async function exercise(browser, width, height) {
  const page = await browser.newPage({viewport:{width, height}, deviceScaleFactor:Math.ceil(Math.max(1, 1650/width, 962/height)), bypassCSP:true});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.setDefaultTimeout(30000);
  const dir = artifacts && path.join(artifacts, width + "x" + height);
  if (dir) await fs.mkdir(dir, {recursive:true});
  let count = 0;
  const shot = async state => {
    if (dir) await page.screenshot({timeout:60000, animations:"disabled", path:path.join(dir, String(++count).padStart(2, "0") + "-" + state + ".png")});
  };
  const el = selector => page.locator(selector);
  const noOverflow = async () => assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), "no horizontal page scroll");
  async function audit(selector) {
    const violations = await page.evaluate(async target => (await window.axe.run(target, {runOnly:{
      type:"tag", values:["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]}})).violations.map(v => [v.id, v.nodes.map(n => n.target)]), selector);
    assert.deepEqual(violations, []);
  }

  await page.goto(base);
  await el("#save:enabled").waitFor();
  await page.addScriptTag({path:process.env.BIKECRAFT_AXE_PATH || require.resolve("axe-core/axe.min.js")});
  await setStudioLanguage(page, "it");
  const name = "Studio UX test " + Date.now().toString(36);
  const seed = structuredClone(road);
  seed.geometry.name = name;
  await el("#file").setInputFiles({name:"revisions.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify(seed))});
  await page.waitForFunction(label => document.querySelector("#project-name")?.textContent === label, name);

  const dialog = el("#project-archive-dialog");
  const rows = dialog.locator("#archive-list > li").filter({hasText:name});
  const status = el("#archive-status");
  const openArchive = async () => {
    if (await el("#panel-project").getAttribute("open") === null) await el("#panel-project > summary").press("Enter");
    await el("#open-project-archive:enabled").waitFor();
    await el("#open-project-archive").press("Enter");
    await dialog.waitFor();
    await el("#archive-save:enabled").waitFor();
  };
  const closeArchive = async () => {
    await page.keyboard.press("Escape");
    await dialog.waitFor({state:"hidden"});
  };

  // Snapshot with a note: type it and press Enter, no extra dialog.
  await openArchive();
  await el("#archive-note").focus();
  await page.keyboard.type("Prima prova in sella");
  await shot("note-typed");
  await page.keyboard.press("Enter");
  await status.filter({hasText:"Revisione archiviata."}).waitFor();
  assert.equal(await el("#archive-note").inputValue(), "");
  assert.equal(await rows.count(), 1);
  const first = rows.first();
  assert.match(await first.innerText(), /«Prima prova in sella»/);
  assert.match(await first.innerText(), /Prima revisione con questo nome\./);
  const firstId = (await first.locator("small").innerText()).split(" · ").at(-1);
  assert.match(firstId, /^[0-9a-f]{12}$/);
  await shot("first-revision");
  await closeArchive();

  // Within the same minute: Reach +7 and a plain snapshot (no note).
  await el("#panel-geometry > summary").press("Enter");
  const reach = el("#field-reach");
  const before = Number(await reach.inputValue());
  await reach.fill(String(before + 7));
  await reach.press("Tab");
  await page.waitForFunction(() => document.querySelector("#project-state") && !document.querySelector("#project-state").hidden);
  await el("#panel-geometry > summary").press("Enter").catch(() => {});
  await openArchive();
  await el("#archive-save").press("Enter");
  await status.filter({hasText:"Revisione archiviata."}).waitFor();
  assert.equal(await rows.count(), 2);
  const second = rows.first();
  const summary = await second.locator(".archive-changes").innerText();
  assert.match(summary, new RegExp("^Rispetto a " + firstId + ": Reach \\d+(,\\d)? → \\d+(,\\d)? mm\\.$"));
  assert.equal(await second.locator(".archive-note").count(), 0);
  // Same name, same minute: the rows differ visibly before Open.
  const [newer, older] = [await rows.nth(0).innerText(), await rows.nth(1).innerText()];
  assert.notEqual(newer.replace(/[0-9a-f]{12}/, ""), older.replace(/[0-9a-f]{12}/, ""));
  for (const action of ["Apri", "Confronta", "Condividi cifrato", "Scarica JSON"]) {
    assert.equal(await second.getByRole("button", {name:new RegExp("^" + action + " · " + name)}).count(), 1, action);
  }
  await noOverflow();
  await audit("#project-archive-dialog");
  await shot("two-revisions");

  // A note on an already archived revision does not rewrite it.
  await el("#archive-note").fill("Nota tardiva");
  await el("#archive-save").press("Enter");
  await status.filter({hasText:"la nota salvata non cambia"}).waitFor();
  assert.equal(await rows.count(), 2);
  assert.equal(await rows.first().locator(".archive-note").count(), 0);
  await el("#archive-note").fill("");

  // Compare the older revision: its dimension differences are already open.
  await rows.nth(1).getByRole("button", {name:/^Confronta/}).press("Enter");
  await el("#comparison-dialog").waitFor();
  await el("#comparison-differences[open]:not([hidden])").waitFor();
  assert.match(await el("#comparison-delta-list").innerText(), /Reach/);
  await shot("compare-older");
  await page.keyboard.press("Escape");
  await dialog.waitFor();
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), "Confronta");

  // Six languages: the summary follows the interface language.
  const expected = {en:/^Since [0-9a-f]{12}: Reach .* mm\.$/, de:/^Seit [0-9a-f]{12}: Reach/, fr:/^Depuis [0-9a-f]{12} : Reach/,
    es:/^Desde [0-9a-f]{12}: Reach/, pt:/^Desde [0-9a-f]{12}: Reach/};
  await closeArchive();
  for (const [language, pattern] of Object.entries(expected)) {
    await setStudioLanguage(page, language);
    await openArchive();
    await rows.first().waitFor();
    assert.match(await rows.first().locator(".archive-changes").innerText(), pattern);
    assert.doesNotMatch(await dialog.innerText(), /archive\./);
    await noOverflow();
    await shot("two-revisions-" + language);
    await closeArchive();
  }
  await setStudioLanguage(page, "it");
  assert.deepEqual(errors, []);
  await page.close();
}

(async () => {
  const browser = await chromium.launch();
  try {
    for (const [width, height] of sizes) await exercise(browser, width, height);
  } finally {
    await browser.close();
  }
  console.log("studio archive revisions smoke passed");
})().catch(error => { console.error(error); process.exit(1); });
