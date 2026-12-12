// #201: save a project as a template on the Self-hosted server and reuse it
// from a fresh browser context with no local project data.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {chromium} = require("playwright");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");

const url = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS;

async function session(browser) {
  const page = await browser.newPage({viewport: {width: 1650, height: 962}});
  page.setDefaultTimeout(15000);
  await page.goto(url);
  await page.locator("#save:enabled").waitFor();
  await setStudioLanguage(page, "en");
  return page;
}

async function openProjectPanel(page) {
  const panel = page.locator("#panel-project");
  if (await panel.getAttribute("open") === null) await panel.locator(":scope > summary").press("Enter");
  return panel;
}

async function renameProject(page, name) {
  const panel = await openProjectPanel(page);
  const field = panel.locator("#field-name");
  await field.fill(name);
  await field.press("Tab");
  await page.waitForFunction(value => document.querySelector("#project-name")?.textContent === value, name);
}

async function openTemplates(page) {
  const panel = await openProjectPanel(page);
  const entry = panel.locator("#open-project-templates");
  if (!(await entry.isVisible())) await panel.locator(".advanced-controls:has(#open-project-templates) > summary").press("Enter");
  await entry.press("Enter");
  const dialog = page.locator("#project-templates-dialog");
  await dialog.waitFor();
  return dialog;
}

async function shot(page, name) {
  if (artifacts) await page.screenshot({path: path.join(artifacts, "w4-201-selfhost-" + name + ".png")});
}

(async () => {
  const browser = await chromium.launch();
  try {
    const source = await session(browser);
    const name = "Workshop road template " + Date.now();
    await renameProject(source, name);
    await source.locator("#project-state:visible").waitFor();
    const templates = await openTemplates(source);
    await shot(source, "before-save");
    await templates.locator("#template-export-details > summary").press("Enter");
    await templates.locator("#template-kind").selectOption("geometry");
    assert.equal(await templates.locator("#template-save-archive").isVisible(), false);
    await templates.locator("#template-kind").selectOption("project");
    const save = templates.getByRole("button", {name: "Save as template in archive"});
    await save.waitFor();
    await shot(source, "save-action");
    const [saved] = await Promise.all([
      source.waitForResponse(response => response.url().endsWith("/api/archive/save") && response.ok()),
      save.press("Enter"),
    ]);
    const {entry, created} = await saved.json();
    assert.equal(created, true);
    assert.equal(entry.name, name);
    await templates.getByRole("status").filter({hasText: "Revision archived."}).waitFor();
    await source.locator("#project-state:visible").waitFor();
    await shot(source, "saved");
    await save.press("Enter");
    await templates.getByRole("status").filter({hasText: /already archived/i}).waitFor();
    await source.context().close();

    const fresh = await session(browser);
    const reopened = await openTemplates(fresh);
    await shot(fresh, "fresh-templates");
    await reopened.getByRole("button", {name: "Browse archive"}).press("Enter");
    const archive = fresh.locator("#project-archive-dialog");
    const row = archive.locator("#archive-list > li").filter({hasText: name});
    const reuse = row.getByRole("button", {name: /^Start from template/});
    await reuse.waitFor();
    await shot(fresh, "reuse");
    await reuse.press("Enter");
    await archive.waitFor({state: "hidden"});
    await fresh.waitForFunction(value => document.querySelector("#project-name")?.textContent === value, name);
    await fresh.locator("#project-state:visible").waitFor();
    await shot(fresh, "new-project");

    await renameProject(fresh, "Independent copy");
    await shot(fresh, "edited-copy");

    await (await openTemplates(fresh)).getByRole("button", {name: "Browse archive"}).press("Enter");
    const [download] = await Promise.all([
      fresh.waitForEvent("download"),
      row.getByRole("button", {name: /^Download JSON/}).press("Enter"),
    ]);
    assert.equal(download.suggestedFilename(), "bikecraft-" + entry.revision.slice(0, 12) + ".json");
    assert.equal(JSON.parse(await fs.readFile(await download.path(), "utf8")).geometry.name, name);
    await shot(fresh, "verified-archive");
  } finally {
    await browser.close();
  }
  console.log("Self-hosted project template smoke passed");
})().catch(error => { console.error(error); process.exitCode = 1; });
