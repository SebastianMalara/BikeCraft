#!/usr/bin/env node
// Run against a disposable multi-user server with accounts alice and bob.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright");

const selfhost = process.env.BIKECRAFT_STUDIO_URL;
const online = process.env.BIKECRAFT_ONLINE_URL;
const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const password = fs.readFileSync(process.env.BIKECRAFT_SMOKE_PASSWORD_FILE, "utf8").trim();

async function press(locator) {
  await locator.focus();
  await locator.press("Enter");
}

async function visible(locator) {
  await locator.waitFor({state:"visible", timeout:60_000});
}

async function layout(page) {
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}

async function archive(page) {
  if (!await page.locator("#open-project-archive").isVisible()) {
    await press(page.locator("#panel-project > summary"));
  }
  await visible(page.locator("#open-project-archive"));
  await press(page.locator("#open-project-archive"));
  await visible(page.locator("#project-archive-dialog"));
}

async function run(browser, size) {
  const name = size.width === 390 ? "phone" : "desktop";
  // Exercise the required CSS viewport and retain evidence wider than 1650 pixels.
  const options = {viewport:size, deviceScaleFactor:size.width === 390 ? 5 : 2, locale:"en-US"};
  const context = await browser.newContext(options);
  const page = await context.newPage();
  const failures = [];
  page.on("pageerror", error => failures.push(error.message));
  let index = 0;
  const shot = label => page.screenshot({
    path:path.join(output, name + "-" + String(++index).padStart(2, "0") + "-" + label + ".png"),
    animations:"disabled",
  });
  async function signIn(user) {
    await page.goto(selfhost);
    const form = page.locator('[data-action="login"]');
    await visible(form);
    await layout(page);
    await shot(user + "-signin");
    await form.locator('[name="username"]').fill(user);
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.name), "password");
    await page.keyboard.type(password);
    await page.keyboard.press("Enter");
    await visible(page.locator("#studio-account"));
    await page.locator("#save:enabled").waitFor({timeout:60_000});
    await layout(page);
    await shot(user + "-studio");
  }
  async function signOut() {
    await press(page.locator("#studio-account"));
    const form = page.locator('[data-action="logout"]');
    await visible(form);
    await shot("account");
    await press(form.locator("button"));
    await visible(page.locator('[data-action="login"]'));
    await shot("signed-out");
  }
  try {
    await signIn("alice");
    const document = JSON.parse(fs.readFileSync(path.join(__dirname, "../tests/fixtures/core_contract/v1/road.json")));
    const title = "Workshop road " + name;
    document.geometry.name = title;
    await page.locator("#file").setInputFiles({name:"road.json", mimeType:"application/json", buffer:Buffer.from(JSON.stringify(document))});
    await visible(page.getByRole("heading", {name:title, exact:true}));
    await shot("project-opened");
    await archive(page);
    await shot("archive-before-save");
    await press(page.locator("#archive-save"));
    const row = page.locator("#archive-list li").filter({hasText:title}).first();
    await visible(row);
    await shot("private-revision");
    const sharing = row.getByRole("button", {name:"Manage sharing · " + title});
    await press(sharing);
    const dialog = page.locator("#account-sharing-dialog");
    await visible(dialog);
    await shot("sharing-before-grant");
    assert.equal(await page.evaluate(() => document.activeElement.tagName), "INPUT");
    await page.keyboard.type("bob");
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.tagName), "SELECT");
    await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => document.activeElement.textContent), "Update access");
    await page.keyboard.press("Enter");
    await visible(dialog.getByRole("button", {name:"bob · Read only"}));
    await layout(page);
    await shot("sharing-read-only");
    await page.keyboard.press("Escape");
    assert.equal(await sharing.evaluate(element => element === document.activeElement), true);
    await shot("sharing-closed");
    await press(page.locator("#archive-close"));
    await signOut();

    for (const [locale, heading] of [["it","Privacy e dati Self-hosted"], ["de","Datenschutz und Daten im Eigenbetrieb"],
      ["es","Privacidad y datos del servidor propio"], ["fr","Confidentialité et données de l’instance auto-hébergée"],
      ["pt","Privacidade e dados da instalação alojada localmente"], ["en","Self-hosted privacy and data"]]) {
      await page.locator("#account-language").selectOption(locale);
      if (!await page.locator("#account-privacy").evaluate(element => element.open)) {
        await press(page.locator("#account-privacy summary"));
      }
      assert.equal(await page.locator("#account-privacy summary").textContent(), heading);
      assert.equal(await page.locator("html").getAttribute("lang"), locale);
      await layout(page);
      await shot("privacy-" + locale);
    }
    if (name === "desktop") {
      await page.evaluate(() => { document.documentElement.style.zoom = "2"; });
      await layout(page);
      await visible(page.locator('[data-action="login"] button'));
      await shot("privacy-200-percent");
      await page.evaluate(() => { document.documentElement.style.zoom = ""; });
    }
    await signIn("bob");
    await archive(page);
    const shared = page.locator("#archive-list li").filter({hasText:title}).first();
    await visible(shared);
    assert.match(await shared.textContent(), /Read only/);
    assert.equal(await shared.getByRole("button", {name:/Manage sharing/}).count(), 0);
    await shot("recipient-archive");
    await press(shared.getByRole("button", {name:/^Open/}));
    await visible(page.getByRole("heading", {name:title, exact:true}));
    await shot("recipient-project");
    await archive(page);
    assert.ok(await page.locator("#archive-save").isDisabled());
    await visible(page.getByRole("button", {name:"Save as private copy"}));
    await shot("recipient-private-copy");
    assert.deepEqual(failures, []);

    const offline = await context.newPage();
    await offline.goto(online);
    await offline.locator("#save:enabled").waitFor({timeout:60_000});
    assert.equal(await offline.locator("#studio-account").count(), 0);
    assert.equal(await offline.locator('meta[name="bikecraft-mode"]').count(), 0);
    await layout(offline);
    await offline.screenshot({path:path.join(output, name + "-online-studio.png"), animations:"disabled"});
    await archive(offline);
    await visible(offline.locator("#archive-save"));
    assert.equal(await offline.locator("#archive-private-copy").count(), 0);
    await offline.screenshot({path:path.join(output, name + "-online-archive.png"), animations:"disabled"});
    console.log(`${name}: six languages, account, keyboard grant, read-only view and Online archive passed`);
  } finally { await context.close(); }
}

async function main() {
  const browser = await chromium.launch();
  try {
    for (const size of [{width:1366,height:768}, {width:390,height:844}]) await run(browser, size);
  } finally { await browser.close(); }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
