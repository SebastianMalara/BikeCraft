#!/usr/bin/env node
/*
 * Browser proof for BikeCraft online (the static bundle). It starts the
 * bundled Node static host with request logging (no Python, no API server),
 * loads the generated index and uses the real UI to:
 *
 *   - create a rider bike with the wizard, save and reopen the project JSON,
 *     archive a revision in the browser and reuse the rider profile;
 *   - export the drawing (SVG, DXF through the second WASM module);
 *   - import a BCAD file and a CSV table with a mapping preset;
 *   - edit a dimension, save, change it again and reopen the saved file;
 *   - run the tandem study, save its study document and reopen it;
 *   - open and inspect a beam study document;
 *
 * It then proves the edition boundary: 3D/CAD controls are not rendered (the
 * studies are, without their CAD commands), a stale CAD request is refused, the
 * build id is the same in every stamped file, and the static host only ever
 * received GET requests for files - nothing under /api/.
 *
 * With --url the same browser proof runs against an address where the bundle
 * is already published (the live site after a release). There is no request
 * log of that host, so the network proof then rests on what the browser sent:
 * nothing under /api/ and nothing to another origin. --expect-build makes the
 * proof fail unless that address serves exactly this build.
 *
 * Usage:
 *   NODE_PATH=/path/to/playwright/node_modules node scripts/static_bundle_smoke.cjs
 *   node scripts/static_bundle_smoke.cjs --bundle dist/bikecraft-static --headed
 *   node scripts/static_bundle_smoke.cjs --url https://example.workers.dev/ --expect-build <id>
 */
"use strict";

const { spawn } = require("node:child_process");
const { createServer } = require("node:net");
const { existsSync, mkdirSync, readFileSync } = require("node:fs");
const { dirname, join, resolve } = require("node:path");

const root = resolve(__dirname, "..");
function argument(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index === -1 ? fallback : process.argv[index + 1];
}
const bundle = resolve(argument("bundle", join(root, "dist", "bikecraft-static")));
const headed = process.argv.includes("--headed");
const remote = argument("url", null);
const expectedBuild = argument("expect-build", null);
const screenshot = resolve(argument("screenshot", join(root, "build", "static-bundle-browser.png")));
const BCAD_FIXTURE = join(root, "tests", "fixtures", "core_contract", "v1", "bcad_geometry.bcad");
const CSV_FIXTURE = join(root, "examples", "geometry-table.csv");
const CSV_PRESET = join(root, "examples", "import-presets", "geometry-table-v1.json");
// Entry points that exist only with a CAD toolchain behind the host.
const CAD_ONLY = ["#build", "#build-feedback", "#downloads", "#open-cad-preview", "#miter-build-options",
  "#tandem-build", "#tandem-freecad", "#bakfiets-build", "#bakfiets-freecad", "#beam-study-build", "#beam-study-downloads"];
const BEAM_FIXTURE = join(root, "examples", "beam-rear-support-study.json");
const PROFILE = {
  body: { height_mm: 1780, inseam_mm: 830, torso_mm: 610, arm_mm: 620, foot_mm: 265 },
  provenance: "self_measured",
  posture: "endurance",
};

function assertProfile(document) {
  const rider = document.rider;
  const body = rider?.body_measurements;
  if (!body || body.protocol !== "bikecraft-body-v1" || body.provenance !== PROFILE.provenance) {
    throw new Error(`Rider body profile missing: ${JSON.stringify(body)}`);
  }
  for (const [key, value] of Object.entries(PROFILE.body)) {
    if (body[key] !== value) throw new Error(`Rider ${key} not preserved: ${body[key]} != ${value}`);
  }
  if (rider.posture_preference !== PROFILE.posture) {
    throw new Error(`Rider posture not preserved: ${rider.posture_preference}`);
  }
  if (rider.avatar_basis !== "profile_estimated") {
    throw new Error(`Expected profile_estimated avatar basis, got ${rider.avatar_basis}`);
  }
}

function playwright() {
  const candidates = [process.env.PLAYWRIGHT_MODULE, "playwright"].filter(Boolean);
  for (const candidate of candidates) {
    try {
      return require(candidate);
    } catch {
      // Try the next candidate.
    }
  }
  console.error("Playwright is required. Run with NODE_PATH pointing at a node_modules containing playwright.");
  process.exit(2);
}

function freePort() {
  return new Promise((resolvePort, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const port = server.address().port;
      server.close(() => resolvePort(port));
    });
  });
}

function waitForServer(child, url, requests, timeout = 15000) {
  return new Promise((resolveReady, reject) => {
    let output = "";
    let pending = "";
    const timer = setTimeout(() => reject(new Error(`Static host did not start in time.\n${output}`)), timeout);
    const onData = (chunk) => {
      output += chunk.toString();
      // --log-requests prints "REQUEST <method> <url> <status>" per request.
      pending += chunk.toString();
      const lines = pending.split("\n");
      pending = lines.pop();
      for (const line of lines) {
        const match = /^REQUEST (\S+) (\S+) (\d+)$/.exec(line.trim());
        if (match) requests.push({ method: match[1], path: match[2], status: Number(match[3]) });
      }
      if (output.includes(url)) {
        clearTimeout(timer);
        resolveReady();
      }
    };
    child.stdout.on("data", onData);
    child.stderr.on("data", onData);
    child.once("exit", (code) => {
      clearTimeout(timer);
      reject(new Error(`Static host exited with ${code}.\n${output}`));
    });
  });
}

async function main() {
  let url;
  let server;
  const served = [];
  if (remote) {
    url = new URL("./", remote).href;
  } else {
    if (!existsSync(join(bundle, "index.html"))) throw new Error(`Bundle not found: ${bundle}`);
    if (!existsSync(join(bundle, "serve-static.mjs"))) throw new Error("serve-static.mjs missing from bundle");
    const port = await freePort();
    url = `http://127.0.0.1:${port}/`;
    server = spawn(process.execPath, [join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(port), "--log-requests"], {
      stdio: ["ignore", "pipe", "pipe"],
    });
  }
  let browser;
  try {
    if (server) await waitForServer(server, url, served);
    const { chromium } = playwright();
    let launchError;
    try {
      browser = await chromium.launch({ headless: !headed });
    } catch (error) {
      launchError = error;
      browser = await chromium.launch({ headless: !headed, channel: "chrome" });
    }
    const context = await browser.newContext({ acceptDownloads: true, locale: "it-IT", viewport: { width: 1440, height: 1000 } });
    // Every preview Studio renders is recorded, so an edit can be awaited and
    // the document it produced inspected.
    await context.addInitScript(() => {
      window.__online = { sequence: 0, document: null };
      document.addEventListener("bikecraft:preview", ({ detail }) => {
        window.__online.sequence += 1;
        window.__online.document = detail.document;
      });
    });
    const page = await context.newPage();
    // A local release may share CPU with native/WASM builds. Keep all checks,
    // but give UI actions the same allowance as the engine startup.
    page.setDefaultTimeout(120000);
    const failures = [];
    const external = [];
    const hostApi = [];
    // Opening a file over unsaved work asks for confirmation; accept it.
    page.on("dialog", (dialog) => dialog.accept());
    const frameOf = (document) => document?.frame ?? document;
    const afterPreview = async (action) => {
      const before = await page.evaluate(() => window.__online.sequence);
      await action();
      await page.waitForFunction((sequence) => window.__online.sequence > sequence, before, { timeout: 60000 });
      await page.waitForSelector("#save:not([disabled])", { timeout: 60000 });
      return page.evaluate(() => window.__online.document);
    };
    page.on("pageerror", (error) => failures.push(`pageerror: ${error.message}`));
    page.on("console", (message) => {
      if (message.type() === "error" && !message.text().includes("favicon.ico")) {
        failures.push(`console: ${message.text()}`);
      }
    });
    page.on("requestfailed", (request) => {
      if (!request.url().endsWith("/favicon.ico")) {
        failures.push(`requestfailed: ${request.method()} ${request.url()} (${request.failure()?.errorText || "unknown"})`);
      }
    });
    context.on("request", (request) => {
      const target = new URL(request.url());
      if (["http:", "https:"].includes(target.protocol) && target.origin !== new URL(url).origin) {
        external.push(request.url());
      }
      if (target.pathname.endsWith("/solidcraft-web.js")) failures.push("Self-hosted CAD module requested online");
      if (target.pathname.startsWith("/api/")) hostApi.push(`${request.method()} ${request.url()}`);
    });

    await page.goto(url, { waitUntil: "domcontentloaded" });
    await page.waitForSelector("#open-bike-wizard:not([disabled])", { timeout: 120000 });
    if (await page.locator("#dock-bike-wizard").count() !== 0) throw new Error("Wizard must not be in the dock");
    if (await page.locator("#open-bike-wizard").count() !== 1) throw new Error("Wizard must be in the project toolbar");
    // The edition: one note that says what stays local, the declared
    // capabilities, and the same build id in every stamped file.
    const banner = page.locator("#static-demo-banner");
    await banner.waitFor({ state: "visible" });
    const note = (await banner.innerText()).toLowerCase();
    if (!note.includes("bikecraft online") || !note.includes("self-hosted") || !note.includes("salva il json") || !note.includes("apri in solidcraft web")) {
      throw new Error(`Edition note missing: ${note}`);
    }
    await banner.locator("button").click();
    if (await banner.count() !== 0) throw new Error("The edition note must close");
    const edition = await page.evaluate(async () => ({
      meta: document.querySelector('meta[name="bikecraft-edition"]')?.content,
      build: document.querySelector('meta[name="bikecraft-build"]')?.content,
      version: await (await fetch("version.json")).json(),
      config: await (await fetch("static-demo-config.json")).json(),
      manifest: await (await fetch("manifest.json")).json(),
      cad: document.documentElement.dataset.hostCad,
      studies: document.documentElement.dataset.hostStudyDocuments,
    }));
    if (edition.meta !== "online" || edition.version.edition !== "online" || edition.config.bootstrap.edition !== "online") {
      throw new Error(`Edition is not online: ${edition.meta}`);
    }
    const builds = [edition.build, edition.version.build_id, edition.config.build_id, edition.manifest.build_id];
    if (!/^[0-9a-f]{20}$/.test(edition.build) || new Set(builds).size !== 1) throw new Error(`Build ids differ: ${builds.join(", ")}`);
    if (expectedBuild && edition.build !== expectedBuild) throw new Error(`${url} serves build ${edition.build}, expected ${expectedBuild}`);
    if (edition.cad !== "unavailable" || edition.studies !== undefined) {
      throw new Error(`Capability attributes are wrong: ${JSON.stringify([edition.cad, edition.studies])}`);
    }
    const capabilities = JSON.stringify(edition.config.bootstrap.capabilities);
    if (capabilities !== JSON.stringify({ cad: false, study_documents: true })) {
      throw new Error(`Unexpected capabilities: ${capabilities}`);
    }
    // No dead controls: with every palette open, nothing that needs a CAD
    // toolchain is rendered, while its neighbours are.
    await page.evaluate(() => { for (const panel of document.querySelectorAll(".inspector-section")) panel.open = true; });
    await page.locator("#frame-topology-advanced > summary").press("Enter");
    if (await page.locator("#native-solidcraft-web, #beam-study-native-solidcraft-web").count()) {
      throw new Error("The self-hosted SolidCraft web action must be absent online");
    }
    for (const selector of CAD_ONLY) {
      if (await page.locator(selector).count() !== 1) throw new Error(`${selector} is not in the page`);
      const display = await page.locator(selector).evaluate((element) => getComputedStyle(element).display);
      if (display !== "none") throw new Error(`${selector} must not be rendered in the online edition`);
    }
    for (const selector of ["#open-topology", "#topology-study-tandem", "#topology-study-longjohn", "#open-beam-study", "#open-csv"]) {
      if (!(await page.locator(selector).isVisible())) throw new Error(`${selector} should be available`);
    }
    await page.evaluate(() => { for (const panel of document.querySelectorAll(".inspector-section")) panel.open = false; });

    // The real bike wizard: use, topology, measured rider, posture, review.
    await page.click("#open-bike-wizard");
    await page.waitForSelector("#bike-wizard[open]");
    await page.waitForSelector('input[name="bike-use"][value="road"]', { timeout: 30000 });
    await page.check('input[name="bike-use"][value="road"]');
    await page.fill("#bike-wizard-name", "Demo statica smoke");
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-topology:not([hidden])", { timeout: 30000 });
    await page.check('input[name="bike-topology"][value="step-through"]');
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-rider:not([hidden])", { timeout: 30000 });
    for (const [key, value] of Object.entries(PROFILE.body)) {
      await page.fill(`#bike-wizard-body-${key}`, String(value));
    }
    await page.selectOption("#bike-wizard-provenance", PROFILE.provenance);
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-posture:not([hidden])", { timeout: 30000 });
    await page.check(`input[name="bike-posture"][value="${PROFILE.posture}"]`);
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-review:not([hidden])", { timeout: 30000 });
    const summary = await page.locator("#bike-wizard-summary").innerText();
    if (!summary.includes("Demo statica smoke")) throw new Error(`Wizard summary missing name: ${summary}`);
    await page.click("#bike-wizard-confirm");
    await page.waitForFunction(() => !document.querySelector("#bike-wizard")?.open, null, { timeout: 60000 });
    await page.waitForFunction(() => document.querySelector("#field-name")?.value === "Demo statica smoke", null, { timeout: 60000 });
    await page.waitForSelector("#drawing svg", { timeout: 60000 });
    await page.waitForSelector("#save:not([disabled])", { timeout: 30000 });

    // Project JSON export and reopen, both browser-only.
    const downloadPromise = page.waitForEvent("download", { timeout: 30000 });
    await page.click("#save");
    const download = await downloadPromise;
    const jsonPath = join("/tmp", `bikecraft-static-smoke-${process.pid}.json`);
    await download.saveAs(jsonPath);
    const exported = JSON.parse(readFileSync(jsonPath, "utf8"));
    const exportedName = exported.geometry?.name ?? exported.frame?.geometry?.name;
    if (exportedName !== "Demo statica smoke") throw new Error(`Exported project has the wrong name: ${exportedName}`);
    assertProfile(exported);
    await page.setInputFiles("#file", jsonPath);
    await page.waitForFunction(() => document.querySelector("#field-name")?.value === "Demo statica smoke", null, { timeout: 60000 });
    await page.waitForFunction((height) => document.querySelector("#rider-profile-height_mm")?.value === String(height), PROFILE.body.height_mm, { timeout: 60000 });
    await page.waitForFunction((posture) => document.querySelector("#rider-profile-posture")?.value === posture, PROFILE.posture, { timeout: 60000 });

    // Browser-local archive: save current revision and list it.
    await page.locator("#panel-project > summary").click();
    await page.waitForSelector("#open-project-archive", { state: "visible", timeout: 10000 });
    await page.click("#open-project-archive");
    await page.waitForSelector("#project-archive-dialog[open]");
    await page.click("#archive-save");
    await page.waitForFunction(() => document.querySelectorAll("#archive-list li").length > 0, null, { timeout: 60000 });
    const archiveText = await page.locator("#archive-list").innerText();
    if (!archiveText.includes("Demo statica smoke")) throw new Error(`Archive entry missing: ${archiveText}`);
    // Reopen the archived revision: this exercises /api/archive/get and the Worker.
    await page.locator("#archive-list li button").first().click();
    await page.waitForFunction(() => !document.querySelector("#project-archive-dialog")?.open, null, { timeout: 60000 });
    await page.waitForFunction(() => document.querySelector("#field-name")?.value === "Demo statica smoke", null, { timeout: 60000 });
    await page.waitForFunction((height) => document.querySelector("#rider-profile-height_mm")?.value === String(height), PROFILE.body.height_mm, { timeout: 60000 });
    await page.waitForFunction((posture) => document.querySelector("#rider-profile-posture")?.value === posture, PROFILE.posture, { timeout: 60000 });

    // Reuse the saved profile in a new project: the wizard must offer it, copy it,
    // and preserve it through confirmation and the JSON export.
    await page.locator("#panel-project[open] > summary").press("Escape");
    await page.locator("#panel-project[open]").waitFor({ state: "hidden" });
    await page.click("#open-bike-wizard");
    await page.waitForSelector("#bike-wizard[open]");
    await page.waitForSelector('input[name="bike-use"][value="road"]', { timeout: 30000 });
    await page.check('input[name="bike-use"][value="road"]');
    await page.fill("#bike-wizard-name", "Profilo riusato");
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-topology:not([hidden])", { timeout: 30000 });
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-rider:not([hidden])", { timeout: 30000 });
    await page.waitForSelector("#bike-wizard-copy-profile", { state: "visible", timeout: 10000 });
    await page.click("#bike-wizard-copy-profile");
    const copiedHeight = await page.inputValue("#bike-wizard-body-height_mm");
    if (copiedHeight !== String(PROFILE.body.height_mm)) throw new Error(`Copied body height is ${copiedHeight}`);
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-posture:not([hidden])", { timeout: 30000 });
    if (!(await page.locator(`input[name="bike-posture"][value="${PROFILE.posture}"]`).isChecked())) {
      throw new Error("Copied posture preference was not selected");
    }
    await page.click("#bike-wizard-next");
    await page.waitForSelector("#bike-wizard-review:not([hidden])", { timeout: 30000 });
    await page.click("#bike-wizard-confirm");
    await page.waitForFunction(() => !document.querySelector("#bike-wizard")?.open, null, { timeout: 60000 });
    await page.waitForFunction(() => document.querySelector("#field-name")?.value === "Profilo riusato", null, { timeout: 60000 });
    const reusedDownload = await Promise.all([
      page.waitForEvent("download", { timeout: 30000 }),
      page.click("#save"),
    ]);
    const reusedPath = join("/tmp", `bikecraft-static-reused-${process.pid}.json`);
    await reusedDownload[0].saveAs(reusedPath);
    assertProfile(JSON.parse(readFileSync(reusedPath, "utf8")));
    console.log("OK profile: body measurements and posture persisted through JSON, archive and wizard reuse");

    // Drawing exports: SVG is client-side; DXF exercises the second WASM module
    // through the real Worker, including its relative URL and MIME.
    await page.click("#open-drawing-export");
    await page.waitForSelector("#drawing-export-dialog[open]");
    const [svgDownload] = await Promise.all([
      page.waitForEvent("download", { timeout: 30000 }),
      page.click("#export-svg"),
    ]);
    const svgPath = join("/tmp", `bikecraft-static-smoke-${process.pid}.svg`);
    await svgDownload.saveAs(svgPath);
    const svg = readFileSync(svgPath, "utf8");
    if (!svg.startsWith("<svg")) throw new Error("SVG export is not an SVG document");
    await page.locator("#drawing-export-dxf > summary").click();
    const [dxfDownload] = await Promise.all([
      page.waitForEvent("download", { timeout: 60000 }),
      page.click("#export-dxf"),
    ]);
    const dxfPath = join("/tmp", `bikecraft-static-smoke-${process.pid}.dxf`);
    await dxfDownload.saveAs(dxfPath);
    const dxf = readFileSync(dxfPath, "utf8");
    if (!dxf.includes("SECTION") || !dxf.includes("ENTITIES")) throw new Error("DXF export is not a DXF document");
    await page.click("#drawing-export-close");

    // BCAD import through the real dialog: decoded in the page, solved by the
    // WebAssembly core, reviewed, then accepted as the open project.
    await page.click("#open-csv");
    await page.waitForSelector("#csv-dialog[open]");
    await page.selectOption("#import-format", "bcad");
    await page.setInputFiles("#csv-file", { name: "broken.bcad", mimeType: "application/xml", buffer: Buffer.from("<properties>") });
    await page.click("#preview-csv");
    await page.waitForSelector("#csv-error:not([hidden])", { timeout: 30000 });
    if (!(await page.locator("#csv-error").innerText()).includes("XML")) throw new Error("Invalid BCAD must be reported in the dialog");
    await page.setInputFiles("#csv-file", BCAD_FIXTURE);
    await page.click("#preview-csv");
    await page.waitForSelector("#csv-review:not([hidden])", { timeout: 60000 });
    const review = await page.locator("#csv-review").innerText();
    if (!review.includes("392,3") || !review.includes("15.0")) throw new Error(`BCAD review is incomplete: ${review.slice(0, 300)}`);
    await page.waitForSelector("#bcad-preview svg");
    const importedBcad = await afterPreview(() => page.click("#accept-csv"));
    await page.waitForFunction(() => !document.querySelector("#csv-dialog")?.open, null, { timeout: 60000 });
    if (importedBcad.origin_format !== "bikecad_bcad" || importedBcad.geometry.reach !== 392.3
        || importedBcad.evidence.reach.basis !== "imported") {
      throw new Error(`BCAD import produced the wrong document: ${JSON.stringify(importedBcad.geometry).slice(0, 200)}`);
    }
    console.log("OK import: BCAD decoded in the browser and applied through the WebAssembly core");

    // Edit a dimension, save, change it again and reopen the saved file.
    await page.locator("#panel-geometry > summary").click();
    await page.waitForSelector("#field-reach", { state: "visible", timeout: 10000 });
    const edited = await afterPreview(async () => {
      await page.fill("#field-reach", "401");
      await page.press("#field-reach", "Enter");
    });
    if (Number(await page.inputValue("#field-reach")) !== 401) throw new Error(`Edit not applied: reach ${frameOf(edited).geometry.reach}`);
    const [editedDownload] = await Promise.all([
      page.waitForEvent("download", { timeout: 30000 }),
      page.click("#save"),
    ]);
    const editedPath = join("/tmp", `bikecraft-static-edited-${process.pid}.json`);
    await editedDownload.saveAs(editedPath);
    const saved = JSON.parse(readFileSync(editedPath, "utf8"));
    if (saved.geometry.reach !== frameOf(edited).geometry.reach || saved.origin_format !== "bikecad_bcad") throw new Error("The saved JSON does not hold the edit");
    const changed = await afterPreview(async () => {
      await page.fill("#field-reach", "415");
      await page.press("#field-reach", "Enter");
    });
    if (frameOf(changed).geometry.reach === saved.geometry.reach || Number(await page.inputValue("#field-reach")) !== 415) throw new Error("Second edit not applied");
    const reopened = await afterPreview(() => page.setInputFiles("#file", editedPath));
    if (reopened.geometry.reach !== saved.geometry.reach) throw new Error(`Reopened project has reach ${reopened.geometry.reach}`);
    await page.waitForFunction(() => document.querySelector("#field-reach")?.value === "401", null, { timeout: 30000 });
    if (JSON.stringify(reopened) !== JSON.stringify(saved)) throw new Error("Reopened document differs from the saved file");
    console.log("OK edit: dimension edited, saved, changed and restored by reopening the saved JSON");
    await page.locator("#panel-geometry > summary").click();

    // Tandem study on the open frame: solved by the core, saved as a study
    // document and reopened, all without a host service.
    await page.locator("#panel-topology > summary").click();
    if (!await page.locator("#frame-topology-advanced").evaluate(el => el.open)) {
      await page.locator("#frame-topology-advanced > summary").press("Enter");
    }
    await page.waitForSelector("#topology-study-tandem:not([disabled])", { timeout: 30000 });
    if (await page.locator("#topology-study-tandem-local").isVisible()) throw new Error("Tandem must not be marked unavailable");
    await page.click("#topology-study-tandem");
    await page.waitForSelector("#tandem-dialog[open]");
    await page.waitForSelector("#tandem-result:not([hidden])", { timeout: 60000 });
    for (const selector of ["#tandem-build", "#tandem-freecad"]) {
      if (await page.locator(selector).isVisible()) throw new Error(`${selector} must not be offered online`);
    }
    await page.locator("#tandem-study-details > summary").click();
    await page.waitForSelector("#tandem-study-save:not([disabled])", { timeout: 30000 });
    const [studyDownload] = await Promise.all([
      page.waitForEvent("download", { timeout: 30000 }),
      page.click("#tandem-study-save"),
    ]);
    const studyPath = join("/tmp", `bikecraft-static-tandem-${process.pid}.json`);
    await studyDownload.saveAs(studyPath);
    const study = JSON.parse(readFileSync(studyPath, "utf8"));
    if (study.kind !== "tandem" || study.study_document_version !== 1 || study.cad_profile !== "nominal-planar-v1"
        || study.document.geometry.reach !== saved.geometry.reach || Object.keys(study.configuration).length < 10) {
      throw new Error(`Tandem study document is wrong: ${JSON.stringify(study).slice(0, 300)}`);
    }
    await page.setInputFiles("#tandem-study-file", studyPath);
    await page.waitForFunction(() => document.querySelector("#tandem-study-source")?.textContent.includes("Progetto .bcad"), null, { timeout: 60000 });
    if ((await page.locator("#tandem-error").innerText()).trim()) throw new Error("Reopening the tandem study reported an error");
    await page.setInputFiles("#tandem-study-file", { name: "bad.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify({ ...study, study_document_version: 2 })) });
    await page.waitForFunction(() => document.querySelector("#tandem-error")?.textContent.trim(), null, { timeout: 60000 });
    await page.click("#tandem-close");
    await page.waitForFunction(() => !document.querySelector("#tandem-dialog")?.open);
    await page.locator("#panel-topology > summary").click();
    console.log("OK study: tandem solved, study document saved, reopened and an invalid one refused");

    // Beam study: the document is validated and inspected in the page; only
    // the CAD build of the study is absent.
    await page.locator("#panel-topology > summary").click();
    await page.waitForSelector("#open-beam-study:not([disabled])", { timeout: 30000 });
    await page.click("#open-beam-study");
    await page.waitForSelector("#beam-study-dialog[open]");
    await page.setInputFiles("#beam-study-file", BEAM_FIXTURE);
    await page.waitForSelector("#beam-study-result:not([hidden])", { timeout: 60000 });
    const beamBodies = await page.locator("#beam-study-bodies li").count();
    const beamLinks = await page.locator("#beam-study-connection-list li").count();
    if (beamBodies < 5 || beamLinks !== 4) throw new Error(`Beam inventory is incomplete: ${beamBodies} bodies, ${beamLinks} connections`);
    for (const selector of ["#beam-study-build", "#beam-study-downloads"]) {
      if (await page.locator(selector).isVisible()) throw new Error(`${selector} must not be offered online`);
    }
    if (await page.locator("#beam-study-result p").filter({ hasText: "generazione locale" }).isVisible()) {
      throw new Error("The beam build help must not be shown online");
    }
    await page.setInputFiles("#beam-study-file", { name: "bad.json", mimeType: "application/json", buffer: Buffer.from("{\"kind\":\"beam\"}") });
    await page.waitForSelector("#beam-study-error:not([hidden])", { timeout: 60000 });
    await page.click("#beam-study-close");
    await page.waitForFunction(() => !document.querySelector("#beam-study-dialog")?.open);
    await page.locator("#panel-topology > summary").click();
    console.log("OK study: beam document validated and inspected, CAD build not offered");

    // CSV import: table and mapping preset reviewed in the dialog, then left
    // without applying; the open project must not change.
    const beforeCsv = await page.evaluate(() => JSON.stringify(window.__online.document));
    await page.click("#open-csv");
    await page.waitForSelector("#csv-dialog[open]");
    await page.setInputFiles("#csv-file", CSV_FIXTURE);
    await page.setInputFiles("#csv-preset", CSV_PRESET);
    await page.click("#preview-csv");
    await page.waitForSelector("#csv-review:not([hidden])", { timeout: 60000 });
    const csvReview = await page.locator("#csv-review").innerText();
    if (!csvReview.includes("382") || !csvReview.includes("Reach")) throw new Error(`CSV review is incomplete: ${csvReview.slice(0, 300)}`);
    await page.click("#cancel-csv");
    await page.waitForFunction(() => !document.querySelector("#csv-dialog")?.open);
    if (await page.evaluate(() => JSON.stringify(window.__online.document)) !== beforeCsv) throw new Error("Cancelling a CSV import changed the project");
    console.log("OK import: CSV table mapped with its preset and reviewed");

    // WASM MIME from the bundled host and explicit refusal of CAD for a stale caller.
    const wasmType = await page.evaluate(async path => {
      const response = await fetch(path);
      const type = response.headers.get("content-type");
      await response.arrayBuffer();
      return type;
    }, `${edition.manifest.runtime_path}/wasm/bikecraft_wasm_bg.wasm`);
    if (wasmType !== "application/wasm") throw new Error(`Unexpected WASM MIME: ${wasmType}`);
    const unsupported = await page.evaluate(async () => {
      const bootstrap = await (await fetch("/api/project")).json();
      const headers = { "Content-Type": "application/json", "X-BikeCraft-Token": bootstrap.token };
      const build = await fetch("/api/build/start", { method: "POST", headers, body: "{}" });
      const step = await fetch("/api/step-build", { method: "POST", headers, body: "{}" });
      const beam = await fetch("/api/beam-build", { method: "POST", headers, body: "{}" });
      const shared = await fetch("/api/shared-archive/search", { method: "POST", headers, body: "{}" });
      const unknown = await fetch("/api/nope", { method: "POST", headers, body: "{}" });
      const classic = await fetch("/api/project-wizard", { method: "POST", headers, body: JSON.stringify({ action: "start" }) });
      const preview = await fetch("/api/preview", { method: "POST", headers, body: JSON.stringify({ document: bootstrap.document, changes: { reach: 410 }, view: "side" }) });
      return {
        build: [build.status, await build.json()],
        step: [step.status, await step.json()],
        beam: [beam.status, await beam.json()],
        shared: [shared.status, await shared.json()],
        unknown: [unknown.status, await unknown.json()],
        classic: [classic.status, await classic.json()],
        preview: [preview.status, await preview.json()],
      };
    });
    if (unsupported.build[0] !== 501 || !unsupported.build[1].error.includes("3D")) {
      throw new Error(`3D must fail explicitly: ${JSON.stringify(unsupported.build)}`);
    }
    if (unsupported.step[0] !== 501 || !unsupported.step[1].error.includes("3D")) {
      throw new Error(`STEP must fail explicitly: ${JSON.stringify(unsupported.step)}`);
    }
    for (const key of ["build", "step", "beam", "shared"]) {
      if (unsupported[key][0] !== 501 || unsupported[key][1].code !== "static_unavailable") {
        throw new Error(`${key} must be refused as not part of this edition: ${JSON.stringify(unsupported[key])}`);
      }
    }
    if (unsupported.unknown[0] !== 404) throw new Error(`Unknown host route: ${JSON.stringify(unsupported.unknown)}`);
    if (unsupported.classic[0] !== 200 || unsupported.classic[1].draft?.wizard_version !== 1) {
      throw new Error(`Classic wizard failed: ${JSON.stringify(unsupported.classic)}`);
    }
    if (unsupported.preview[0] !== 200 || Math.abs(unsupported.preview[1].document.geometry.reach - 410) > 0.01) {
      throw new Error(`WASM preview edit failed: ${JSON.stringify(unsupported.preview)}`);
    }

    mkdirSync(dirname(screenshot), { recursive: true });
    await page.screenshot({ path: screenshot, fullPage: false });
    if (external.length) throw new Error(`External requests are not allowed: ${external.join(", ")}`);
    // No host API: neither the browser nor the static host saw a request
    // under /api/, and the host only served files to GET requests.
    if (hostApi.length) throw new Error(`Host API requests left the page: ${hostApi.join(", ")}`);
    if (server) {
      await new Promise((settle) => setTimeout(settle, 300));
      const refused = served.filter((entry) => entry.method !== "GET" || entry.path.startsWith("/api/")
        || ![200, 304].includes(entry.status));
      if (refused.length) throw new Error(`Unexpected requests reached the static host: ${JSON.stringify(refused)}`);
      if (served.length < 60) throw new Error(`Request log is incomplete: ${served.length} requests`);
      console.log(`OK network: ${served.length} GET requests for static files, none under /api/, none external`);
    } else {
      console.log("OK network: the browser sent nothing under /api/ and nothing to another origin (remote host, no request log)");
    }
    if (failures.length) throw new Error(`Browser failures:\n${failures.join("\n")}`);
    console.log(`OK static bundle browser smoke: ${url}`);
    console.log(`Screenshot: ${screenshot}`);
    if (launchError) console.log(`Chromium fallback: ${launchError.message.split("\n")[0]}`);
    await context.close();
  } finally {
    if (browser) await browser.close().catch(() => {});
    if (server) server.kill("SIGTERM");
  }
}

main().catch((error) => {
  console.error(`FAIL: ${error.stack || error}`);
  process.exit(1);
});
