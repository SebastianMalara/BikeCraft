// Run against a self-hosted Studio with a working SolidCraft installation.
// BIKECRAFT_STUDIO_URL selects Studio; BIKECRAFT_SOLIDCRAFT_CLI reopens its download.
const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const {createHash} = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {chromium} = require("playwright");
const {setStudioLanguage} = require("./studio_smoke_input.cjs");

const studio = process.env.BIKECRAFT_STUDIO_URL || "http://127.0.0.1:8773";
const editor = "https://app.solidcraft.io/";
const names = ["BB_shell_PROXY", "Bent_seat_tube_PROXY", "Drive_chainstay_PROXY", "Drive_seatstay_PROXY",
  "Head_tube_PROXY", "Left_chainstay_PROXY", "Left_seatstay_PROXY", "down_tube", "top_tube"];
const artifactDir = process.env.BIKECRAFT_UX_ARTIFACTS || fs.mkdtempSync(path.join(os.tmpdir(), "bikecraft-solidcraft-"));
const screenshots = process.env.BIKECRAFT_UX_ARTIFACTS;
fs.mkdirSync(artifactDir, {recursive:true});

async function run() {
  const size = process.argv.find(arg => arg.startsWith("--viewport="))?.split("=")[1] || "1680x1000";
  assert.match(size, /^[1-9]\d*x[1-9]\d*$/);
  const [width, height] = size.split("x").map(Number);
  const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
  const browser = await chromium.launch();
  try {
    const context = await browser.newContext({acceptDownloads:true, locale:"it-IT", viewport:{width,height}, deviceScaleFactor});
    context.setDefaultTimeout(20000);
    const external = [];
    // Exercise the browser navigation, including its headers. Only its document
    // response is local to the smoke; the downloaded CAD is reopened by the real CLI.
    await context.route("**/*", route => {
      const req = route.request();
      if (new URL(req.url()).origin === new URL(studio).origin) return route.continue();
      external.push([req.url(), req.method(), req.postData(), req.headers().referer]);
      return req.url() === editor ? route.fulfill({contentType:"text/html", body:"<title>SolidCraft web</title>"}) : route.abort();
    });
    const page = await context.newPage();
    const shot = async (name, tab = page) => {
      if (screenshots) await tab.screenshot({path:path.join(screenshots, name + ".png")});
    };
    await shot("00-prima");
    await page.goto(studio);
    await page.locator("#save:enabled").waitFor();
    await shot("01-studio");
    if (await page.locator('html[data-host-cad="unavailable"]').count()) {
      assert.equal(await page.locator("#build").isVisible(), false);
      assert.equal(await page.locator("#native-solidcraft-web").count(), 0);
      assert.deepEqual(external, []);
      console.log(`PASS Online hides the SolidCraft launcher at ${size}`);
      return;
    }
    for (const [group, native] of [["downloads","native"], ["beam-study-downloads","beam-study-native"]]) {
      const button = page.locator(`#${group} #${native} + #${native}-solidcraft-web`);
      await button.waitFor({state:"attached"});
      assert.equal(await button.isVisible(), false);
      assert.equal(await button.getAttribute("aria-describedby"), native + "-solidcraft-web-help");
    }
    // Studio can also render entirely via the worker. Its DOM event covers both hosts.
    const rendered = page.evaluate(() => new Promise(resolve => document.addEventListener("bikecraft:preview", () => resolve(true), {once:true})));
    await page.locator("#file").setInputFiles(path.join(__dirname, "../examples/albarda-custom-m.json"));
    await rendered;
    await shot("02-albarda");
    await page.locator("#build:enabled").press("Enter");
    await shot("03-generazione");
    await page.locator("#build-solidcraft").press("Enter");
    await shot("04-lavoro");
    const action = page.locator("#native-solidcraft-web");
    await page.locator("#review-build").click({timeout:180000});
    await action.waitFor();
    assert.match(await page.locator("#build-revision").innerText(), /9/);
    assert.match(await page.locator("#native-solidcraft-web-help").innerText(), /File → Open from computer.*non invia/);
    await page.locator("#native").focus();
    await page.keyboard.press("Tab");
    assert.equal(await action.evaluate(node => node === document.activeElement), true);
    await shot("05-risultati");
    const labels = {it:"Apri in SolidCraft web", en:"Open in SolidCraft web", de:"In SolidCraft web öffnen",
      fr:"Ouvrir dans SolidCraft web", es:"Abrir en SolidCraft web", pt:"Abrir no SolidCraft web"};
    for (const [language, label] of Object.entries(labels)) {
      await setStudioLanguage(page, language);
      assert.equal(await action.textContent(), label);
      assert.match(await page.locator("#native-solidcraft-web-help").textContent(), /File → Open from computer/);
    }
    await setStudioLanguage(page, "it");
    assert.deepEqual(external, []);
    let downloads = 0;
    context.on("page", next => next.on("download", () => downloads++));
    page.on("download", () => downloads++);

    async function openInEditor(tab) {
      const [popup] = await Promise.all([context.waitForEvent("page"), tab.locator("#native-solidcraft-web").press("Enter")]);
      await popup.waitForURL(editor);
      assert.equal(await popup.evaluate(() => window.opener === null), true);
      await shot("06-editor-" + external.length, popup);
      await popup.close();
    }
    const [file] = await Promise.all([page.waitForEvent("download"), openInEditor(page)]);
    assert.equal(file.suggestedFilename(), "frame.solidcraft");
    const native = path.join(artifactDir, file.suggestedFilename());
    await file.saveAs(native);
    const manifestUrl = await page.locator("#build-manifest").evaluate(link => link.href);
    const manifest = await (await context.request.get(manifestUrl)).json();
    assert.equal(createHash("sha256").update(fs.readFileSync(native)).digest("hex"), manifest.artifacts["frame.solidcraft"].sha256);
    const measured = JSON.parse(execFileSync(process.env.BIKECRAFT_SOLIDCRAFT_CLI || "solidcraft-cli", ["eval", "--in", native], {encoding:"utf8"}));
    assert.deepEqual(measured.bodies.map(body => body.name).sort(), names);
    assert.ok(measured.bodies.every(body => body.closed && body.volume_mm3 > 0));
    await page.reload();
    await page.locator("#review-build").click();
    await action.waitFor();
    await openInEditor(page);
    assert.equal(downloads, 1);

    // A separate tab restores the same build. Downloading via the existing
    // native link first should also suppress a duplicate on the web action.
    const manual = await context.newPage();
    await manual.goto(studio);
    await manual.locator("#review-build").click({timeout:60000});
    await manual.locator("#native[href]").waitFor({timeout:60000});
    const [direct] = await Promise.all([manual.waitForEvent("download"), manual.locator("#native").click()]);
    assert.equal(await direct.failure(), null);
    await openInEditor(manual);
    assert.equal(downloads, 2);
    assert.deepEqual(external, Array(3).fill([editor, "GET", null, undefined]));
    console.log("OK: generated Albarda Custom M, verified the native SHA-256, reopened nine closed bodies, three user-initiated editor tabs, two requested downloads, no project transfer");
  } finally {
    await browser.close();
  }
}
run().catch(error => { console.error(error); process.exitCode = 1; });
