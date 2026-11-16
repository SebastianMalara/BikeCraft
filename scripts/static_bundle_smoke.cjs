#!/usr/bin/env node
/*
 * Browser proof for the static bundle. It starts the bundled Node static host
 * (no Python, no API server), loads the generated index, creates a rider bike
 * through the real wizard UI, exports/imports the project JSON, writes and
 * lists a local archive revision, and checks the explicit unsupported
 * responses for 3D/CAD and BCAD/CSV imports.
 *
 * Usage:
 *   NODE_PATH=/path/to/playwright/node_modules node scripts/static_bundle_smoke.cjs
 *   node scripts/static_bundle_smoke.cjs --bundle dist/bikecraft-static --headed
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
const screenshot = resolve(argument("screenshot", join(root, "build", "static-bundle-browser.png")));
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
  if (rider.avatar_basis !== "example") {
    throw new Error(`Expected example avatar basis, got ${rider.avatar_basis}`);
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

function waitForServer(child, url, timeout = 15000) {
  return new Promise((resolveReady, reject) => {
    let output = "";
    const timer = setTimeout(() => reject(new Error(`Static host did not start in time.\n${output}`)), timeout);
    const onData = (chunk) => {
      output += chunk.toString();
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
  if (!existsSync(join(bundle, "index.html"))) throw new Error(`Bundle not found: ${bundle}`);
  if (!existsSync(join(bundle, "serve-static.mjs"))) throw new Error("serve-static.mjs missing from bundle");
  const port = await freePort();
  const url = `http://127.0.0.1:${port}/`;
  const server = spawn(process.execPath, [join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(port)], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  let browser;
  try {
    await waitForServer(server, url);
    const { chromium } = playwright();
    let launchError;
    try {
      browser = await chromium.launch({ headless: !headed });
    } catch (error) {
      launchError = error;
      browser = await chromium.launch({ headless: !headed, channel: "chrome" });
    }
    const context = await browser.newContext({ acceptDownloads: true, viewport: { width: 1440, height: 1000 } });
    const page = await context.newPage();
    const failures = [];
    const external = [];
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
    page.on("request", (request) => {
      const target = new URL(request.url());
      if (["http:", "https:"].includes(target.protocol) && target.origin !== new URL(url).origin) {
        external.push(request.url());
      }
    });

    await page.goto(url, { waitUntil: "domcontentloaded" });
    await page.waitForSelector("#open-bike-wizard:not([disabled])", { timeout: 120000 });
    if (await page.locator("#dock-bike-wizard").count() !== 0) throw new Error("Wizard must not be in the dock");
    if (await page.locator("#open-bike-wizard").count() !== 1) throw new Error("Wizard must be in the project toolbar");
    const banner = page.locator("#static-demo-banner");
    await banner.waitFor({ state: "visible" });
    if (!(await banner.innerText()).toLowerCase().includes("demo statica")) throw new Error("Static demo banner missing");
    if (await page.locator("#build").isVisible()) throw new Error("3D build button should be hidden");
    if (await page.locator("#open-cad-preview").isVisible()) throw new Error("CAD preview should be hidden");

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

    // WASM MIME from the bundled host and explicit failures for host-only features.
    const wasmType = await page.evaluate(async () => {
      const response = await fetch("/wasm/bikecraft_wasm_bg.wasm");
      const type = response.headers.get("content-type");
      await response.arrayBuffer();
      return type;
    });
    if (wasmType !== "application/wasm") throw new Error(`Unexpected WASM MIME: ${wasmType}`);
    const unsupported = await page.evaluate(async () => {
      const bootstrap = await (await fetch("/api/project")).json();
      const headers = { "Content-Type": "application/json", "X-BikeCraft-Token": bootstrap.token };
      const build = await fetch("/api/build/start", { method: "POST", headers, body: "{}" });
      const step = await fetch("/api/step-build", { method: "POST", headers, body: "{}" });
      const imported = await fetch("/api/import-bcad", { method: "POST", headers, body: "{}" });
      const classic = await fetch("/api/project-wizard", { method: "POST", headers, body: JSON.stringify({ action: "start" }) });
      const preview = await fetch("/api/preview", { method: "POST", headers, body: JSON.stringify({ document: bootstrap.document, changes: { reach: 410 }, view: "side" }) });
      return {
        build: [build.status, await build.json()],
        step: [step.status, await step.json()],
        imported: [imported.status, await imported.json()],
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
    if (unsupported.imported[0] !== 501 || !unsupported.imported[1].error.includes("BCAD/CSV")) {
      throw new Error(`BCAD import must fail explicitly: ${JSON.stringify(unsupported.imported)}`);
    }
    if (unsupported.classic[0] !== 200 || unsupported.classic[1].draft?.wizard_version !== 1) {
      throw new Error(`Classic wizard failed: ${JSON.stringify(unsupported.classic)}`);
    }
    if (unsupported.preview[0] !== 200 || Math.abs(unsupported.preview[1].document.geometry.reach - 410) > 0.01) {
      throw new Error(`WASM preview edit failed: ${JSON.stringify(unsupported.preview)}`);
    }

    mkdirSync(dirname(screenshot), { recursive: true });
    await page.screenshot({ path: screenshot, fullPage: false });
    if (external.length) throw new Error(`External requests are not allowed: ${external.join(", ")}`);
    if (failures.length) throw new Error(`Browser failures:\n${failures.join("\n")}`);
    console.log(`OK static bundle browser smoke: ${url}`);
    console.log(`Screenshot: ${screenshot}`);
    if (launchError) console.log(`Chromium fallback: ${launchError.message.split("\n")[0]}`);
    await context.close();
  } finally {
    if (browser) await browser.close().catch(() => {});
    server.kill("SIGTERM");
  }
}

main().catch((error) => {
  console.error(`FAIL: ${error.stack || error}`);
  process.exit(1);
});
