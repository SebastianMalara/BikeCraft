#!/usr/bin/env node
/*
 * Fresh-browser privacy proof for the static bundle.
 *
 * Starts only the included Node static host (no Python/API), checks that the
 * real Studio workflow makes no third-party requests, sets no cookies, sends
 * no POST/upload, writes only the documented BikeCraft storage keys, and that
 * the always-reachable privacy page reports the actual local data and config.
 *
 * Usage:
 *   NODE_PATH=/path/to/playwright/node_modules node scripts/static_privacy_smoke.cjs
 */
"use strict";

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { createServer } = require("node:net");
const { existsSync, mkdirSync, readFileSync } = require("node:fs");
const { join, resolve } = require("node:path");

const root = resolve(__dirname, "..");
const bundle = resolve(process.argv.includes("--bundle") ? process.argv[process.argv.indexOf("--bundle") + 1] : join(root, "dist", "bikecraft-static"));
const screenshot = resolve(process.argv.includes("--screenshot") ? process.argv[process.argv.indexOf("--screenshot") + 1] : join(root, "build", "privacy-page-browser.png"));

const RECOVERY_KEY = "bikecraft:studio-recovery:v1";
const KNOWN = new Set([
  "bikecraft:preferences:v1",
  "bikecraft:component-library:v1",
  "bikecraft.construction.columns.v1",
  "bikecraft:visibility-defaults:v1",
  "bikecraft:studio-builds:v1",
  "bikecraft.paletteLayout",
  "bikecraft.palettes",
  "bikecraft-static-demo-archive-v1",
  RECOVERY_KEY,
  "bikecraft:studio-recovery-reload:v1",
]);

function playwright() {
  try {
    return require("playwright");
  } catch {
    console.error("Playwright is required. Set NODE_PATH to a node_modules containing playwright.");
    process.exit(2);
  }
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
    const timer = setTimeout(() => reject(new Error(`Static host did not start.\n${output}`)), timeout);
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

async function installAudit(context) {
  await context.addInitScript(() => {
    window.__privacyAudit = { uploads: [], beacons: 0, geolocation: 0, fetchBodies: 0 };
    const nativeFetch = window.fetch.bind(window);
    window.fetch = (input, init = {}) => {
      const body = init.body;
      const size = typeof body === "string" ? body.length : body ? 1 : 0;
      if (size) {
        window.__privacyAudit.fetchBodies += 1;
        window.__privacyAudit.uploads.push({ url: String(input), method: init.method || "GET", size });
      }
      return nativeFetch(input, init);
    };
    try {
      const beacon = navigator.sendBeacon.bind(navigator);
      navigator.sendBeacon = (url, data) => {
        window.__privacyAudit.beacons += 1;
        window.__privacyAudit.uploads.push({ url: String(url), method: "BEACON", size: data ? 1 : 0 });
        return beacon(url, data);
      };
    } catch {
      // Some browsers make sendBeacon non-writable.
    }
    try {
      const send = XMLHttpRequest.prototype.send;
      XMLHttpRequest.prototype.send = function sendWithAudit(body) {
        if (body) window.__privacyAudit.uploads.push({ url: "XHR", method: "XHR", size: 1 });
        return send.call(this, body);
      };
    } catch {
      // Ignore.
    }
    if (navigator.geolocation) {
      for (const method of ["getCurrentPosition", "watchPosition"]) {
        try {
          navigator.geolocation[method] = () => {
            window.__privacyAudit.geolocation += 1;
          };
        } catch {
          // Ignore.
        }
      }
    }
  });
}

async function createStudioPage(browser) {
  const context = await browser.newContext({
    locale: "it-IT",
    acceptDownloads: true,
    viewport: { width: 1440, height: 1000 },
  });
  await installAudit(context);
  const page = await context.newPage();
  return { context, page };
}

async function createBikeWithRider(page) {
  await page.waitForSelector("#open-bike-wizard:not([disabled])", { timeout: 120000 });
  await page.click("#open-bike-wizard");
  await page.waitForSelector("#bike-wizard[open]");
  await page.waitForSelector('input[name="bike-use"][value="road"]', { timeout: 30000 });
  await page.check('input[name="bike-use"][value="road"]');
  await page.fill("#bike-wizard-name", "Privacy smoke bike");
  await page.click("#bike-wizard-next");
  await page.waitForSelector("#bike-wizard-topology:not([hidden])", { timeout: 30000 });
  await page.click("#bike-wizard-next");
  await page.waitForSelector("#bike-wizard-rider:not([hidden])", { timeout: 30000 });
  for (const [key, value] of Object.entries({
    height_mm: 1765, inseam_mm: 820, torso_mm: 600, arm_mm: 610, foot_mm: 260,
  })) {
    await page.fill(`#bike-wizard-body-${key}`, String(value));
  }
  await page.selectOption("#bike-wizard-provenance", "self_measured");
  await page.click("#bike-wizard-next");
  await page.waitForSelector("#bike-wizard-posture:not([hidden])", { timeout: 30000 });
  await page.click("#bike-wizard-next");
  await page.waitForSelector("#bike-wizard-review:not([hidden])", { timeout: 30000 });
  await page.click("#bike-wizard-confirm");
  await page.waitForFunction(() => !document.querySelector("#bike-wizard")?.open, null, { timeout: 60000 });
  await page.waitForFunction(() => document.querySelector("#field-name")?.value === "Privacy smoke bike", null, { timeout: 60000 });
}

async function archiveCurrent(page) {
  await page.locator("#panel-project > summary").click();
  await page.waitForSelector("#open-project-archive", { state: "visible", timeout: 10000 });
  await page.click("#open-project-archive");
  await page.waitForSelector("#project-archive-dialog[open]");
  await page.click("#archive-save");
  await page.waitForFunction(() => document.querySelectorAll("#archive-list li").length > 0, null, { timeout: 60000 });
  await page.click("#archive-close");
}

async function storageSnapshot(page) {
  return page.evaluate(async () => {
    const local = {};
    for (let index = 0; index < localStorage.length; index += 1) {
      const key = localStorage.key(index);
      local[key] = (localStorage.getItem(key) || "").length;
    }
    const session = {};
    for (let index = 0; index < sessionStorage.length; index += 1) {
      const key = sessionStorage.key(index);
      session[key] = (sessionStorage.getItem(key) || "").length;
    }
    const workers = "serviceWorker" in navigator ? (await navigator.serviceWorker.getRegistrations()).length : 0;
    const cacheNames = "caches" in window ? (await caches.keys()).length : 0;
    const databases = "indexedDB" in window && typeof indexedDB.databases === "function"
      ? (await indexedDB.databases()).length : 0;
    return { local, session, workers, cacheNames, databases, cookie: document.cookie };
  });
}

async function checkPreparationNotes(page, draft) {
  const visibleText = await page.locator("body").innerText();
  assert.equal(visibleText.includes("privacy-config.json"), draft);
  assert.equal(/(?:verifica|revisione) legale|legal review|revue juridique|rechtliche Prüfung|revisión legal|revisão jurídica/i.test(visibleText), draft);
  for (const key of ["controllerConfigNote", "rightsFuture", "statusNote", "missingIntro"]) {
    assert.equal(await page.locator(`[data-i18n="${key}"]`).isVisible(), draft, key);
  }
}

async function main() {
  if (!existsSync(bundle)) throw new Error(`Bundle not found: ${bundle}`);
  const port = await freePort();
  const base = `http://127.0.0.1:${port}/`;
  const server = spawn(process.execPath, [join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(port)], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  let browser;
  try {
    await waitForServer(server, base);
    const { chromium } = playwright();
    browser = await chromium.launch({ headless: true });
    const { context, page } = await createStudioPage(browser);
    const requests = [];
    const setCookies = [];
    const failures = [];
    const external = [];
    page.on("request", (request) => {
      const target = new URL(request.url());
      requests.push({ url: request.url(), method: request.method(), postData: request.postData() });
      if (["http:", "https:"].includes(target.protocol) && target.origin !== new URL(base).origin) {
        external.push(request.url());
      }
    });
    page.on("response", (response) => {
      const value = response.headers()["set-cookie"];
      if (value) setCookies.push({ url: response.url(), value });
    });
    page.on("pageerror", (error) => failures.push(`pageerror: ${error.message}`));
    page.on("console", (message) => {
      if (message.type() === "error" && !message.text().includes("favicon.ico")) failures.push(`console: ${message.text()}`);
    });

    await page.goto(base, { waitUntil: "domcontentloaded" });
    await createBikeWithRider(page);
    await archiveCurrent(page);
    const [exported] = await Promise.all([page.waitForEvent("download"), page.locator("#save").click()]);
    assert.equal(await exported.failure(), null);

    const audit = await page.evaluate(() => window.__privacyAudit);
    if (audit.uploads.length || audit.fetchBodies || audit.beacons || audit.geolocation) {
      throw new Error(`Upload/geolocation audit failed: ${JSON.stringify(audit)}`);
    }
    if (external.length) throw new Error(`Third-party requests: ${external.join(", ")}`);
    if (setCookies.length) throw new Error(`Set-Cookie received: ${JSON.stringify(setCookies)}`);
    const nonGet = requests.filter((item) => !["GET", "HEAD"].includes(item.method));
    if (nonGet.length) throw new Error(`Non-GET network requests: ${JSON.stringify(nonGet)}`);
    const apiRequests = requests.filter((item) => new URL(item.url).pathname.startsWith("/api/"));
    if (apiRequests.length) throw new Error(`API requests escaped the adapter: ${JSON.stringify(apiRequests)}`);
    if (requests.some((item) => item.postData)) throw new Error("A network request carried a body");
    const leaked = requests.filter(({url}) => {
      const {pathname, search} = new URL(url);
      return /1765|Privacy smoke bike/i.test(decodeURIComponent(pathname + search).replaceAll("+", " "));
    });
    if (leaked.length) throw new Error(`Project or rider measurements appeared in a request: ${JSON.stringify(leaked)}`);
    const cookies = await context.cookies();
    if (cookies.length) throw new Error(`Cookies present: ${JSON.stringify(cookies)}`);

    const before = await storageSnapshot(page);
    if (before.cookie) throw new Error(`document.cookie is not empty: ${before.cookie}`);
    if (before.workers || before.cacheNames || before.databases) {
      throw new Error(`Unexpected browser storage APIs in use: ${JSON.stringify(before)}`);
    }
    const localKeys = Object.keys(before.local);
    const sessionKeys = Object.keys(before.session);
    if (!localKeys.includes("bikecraft-static-demo-archive-v1")) {
      throw new Error(`Archive key missing from storage: ${localKeys}`);
    }
    assert.ok(localKeys.includes(RECOVERY_KEY), "Save JSON creates a documented local safety copy");
    if (localKeys.includes("bikecraft:studio-builds:v1")) throw new Error("The disabled 3D build key was written");
    for (const key of [...localKeys, ...sessionKeys]) {
      if (!KNOWN.has(key)) throw new Error(`Unknown BikeCraft storage key: ${key}`);
    }

    // The privacy page is linked from the persistent header, not only from JS.
    await page.click("a.static-demo-privacy-link");
    await page.waitForLoadState("domcontentloaded");
    if (!page.url().endsWith("/privacy.html")) throw new Error(`Privacy link went to ${page.url()}`);
    const config = JSON.parse(readFileSync(join(bundle, "privacy-config.json"), "utf8"));
    const finalNotice = config.policy.status === "final";
    if (finalNotice) {
      await page.locator("#policy-state.notice-complete").waitFor();
      assert.equal(await page.locator("#missing-fields li").count(), 0);
      assert.equal(await page.locator("#policy-version").innerText(), config.policy.version);
    } else {
      await page.locator("#missing-fields li").first().waitFor();
      assert.equal(await page.locator("#policy-state.notice-draft").count(), 1);
    }
    for (const field of ["name", "email"]) {
      const displayed = await page.locator(`[data-config="controller.${field}"]`).innerText();
      assert.equal(displayed, config.controller[field] || "Da definire");
    }
    const logs = config.hosting.logs_enabled;
    assert.equal(await page.locator('[data-config="hosting.logs_enabled"]').innerText(),
      logs == null ? "Da definire" : logs ? "Sì" : "No");
    const actualText = await page.locator("#actual-list").innerText();
    if (!actualText.includes("bikecraft-static-demo-archive-v1")) throw new Error(`Actual archive key not listed: ${actualText}`);
    assert.ok(actualText.includes(RECOVERY_KEY), "The actual inventory lists the safety copy");
    if (actualText.includes("Privacy smoke bike")) throw new Error("Privacy page displayed project content");
    if (actualText.includes("1765")) throw new Error("Privacy page displayed rider measurements");
    const otherText = await page.locator("#other-storage").innerText();
    if (!otherText.toLowerCase().includes("nessun cookie")) throw new Error(`Cookie inventory unexpected: ${otherText}`);

    mkdirSync(join(root, "build"), { recursive: true });
    await page.screenshot({ path: screenshot, fullPage: true });
    page.on("dialog", (dialog) => dialog.accept());
    await page.locator(`[data-storage-row][data-key="${RECOVERY_KEY}"] .clear-key`).press("Enter");
    assert.equal(await page.evaluate(key => localStorage.getItem(key), RECOVERY_KEY), null);
    assert.ok(await page.evaluate(() => localStorage.getItem("bikecraft-static-demo-archive-v1")));
    await page.click("#clear-all");
    await page.waitForFunction(() => {
      const keys = [];
      for (let index = 0; index < localStorage.length; index += 1) keys.push(localStorage.key(index));
      for (let index = 0; index < sessionStorage.length; index += 1) keys.push(sessionStorage.key(index));
      return keys.filter((key) => /^bikecraft/i.test(key || "")).length === 0;
    }, null, { timeout: 15000 });
    const after = await storageSnapshot(page);
    if (Object.keys(after.local).length || Object.keys(after.session).length) throw new Error("Clear-all left local data");

    // Locale: browser languages first; a saved Studio preference wins.
    for (const [locale, language, titlePart] of [
      ["en-US", "en", "Privacy and local data"],
      ["de-DE", "de", "Datenschutz und lokale Daten"],
      ["es-ES", "es", "Privacidad y datos locales"],
      ["fr-FR", "fr", "Confidentialité"],
      ["pt-PT", "pt-PT", "Privacidade e dados locais"],
    ]) {
      const localContext = await browser.newContext({ locale });
      const localPage = await localContext.newPage();
      await localPage.goto(`${base}privacy.html`, { waitUntil: "domcontentloaded" });
      const lang = await localPage.getAttribute("html", "lang");
      const title = await localPage.title();
      if (lang !== language || !title.includes(titlePart)) {
        throw new Error(`Locale ${locale} rendered ${lang}/${title}`);
      }
      const translatedHosting = config.translations?.[language]?.hosting;
      if (translatedHosting) {
        for (const field of ["role", "server_location"]) {
          await localPage.waitForFunction(([field, value]) =>
            document.querySelector(`[data-config="hosting.${field}"]`).textContent === value,
          [field, translatedHosting[field] || config.hosting[field]]);
        }
      }
      await localContext.close();
    }
    const noJsContext = await browser.newContext({ locale: "it-IT", javaScriptEnabled: false });
    const noJsPage = await noJsContext.newPage();
    await noJsPage.goto(base, { waitUntil: "domcontentloaded" });
    if (await noJsPage.locator("a.static-demo-privacy-link").count() !== 1) {
      throw new Error("Privacy link is not present without JavaScript");
    }
    await noJsPage.click("a.static-demo-privacy-link");
    await noJsPage.waitForLoadState("domcontentloaded");
    if (!noJsPage.url().endsWith("/privacy.html")) throw new Error("No-JS privacy link failed");
    if (!(await noJsPage.locator("h1").innerText()).includes("Privacy")) throw new Error("No-JS privacy page did not render");
    await checkPreparationNotes(noJsPage, false);
    await noJsContext.close();

    const completeContext = await browser.newContext({ locale: "it-IT" });
    const completePage = await completeContext.newPage();
    let policyStatus = "final";
    let logsEnabled = false;
    const controller = { name: "Test controller", email: "privacy@test.invalid", pec: null, privacy_contact: "  " };
    await completePage.route("**/privacy-config.json", (route) => route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        format: "bikecraft-privacy-config-v1",
        policy: { status: policyStatus, version: "test-1", updated_at: "2026-01-01", effective_at: "2026-01-01" },
        controller,
        hosting: { provider: "Test hosting", role: "Processor", server_location: "Test region", logs_enabled: logsEnabled, logs_fields: null, logs_retention: null, privacy_url: "https://hosting.test.invalid/privacy", dpa: true },
        notes: null,
      }),
    }));
    for (const lang of ["it", "en", "de", "es", "fr", "pt"]) {
      policyStatus = "final";
      await completePage.goto(`${base}privacy.html?lang=${lang}`);
      await completePage.locator("#policy-state.notice-complete").waitFor();
      assert.equal(await completePage.locator("#missing-fields li").count(), 0);
      assert.equal(await completePage.locator("html").getAttribute("lang"), lang === "pt" ? "pt-PT" : lang);
      assert.deepEqual(await completePage.locator("#controller dd:visible").allInnerTexts(), [controller.name, controller.email]);
      assert.equal(await completePage.locator("#controller dt:visible").count(), 2);
      assert.equal(await completePage.locator('#controller a').getAttribute('href'), "mailto:" + controller.email);
      assert.equal(await completePage.locator("#hosting dd:visible").count(), 6);
      assert.equal(await completePage.locator("#hosting dt:visible").count(), 6);
      await checkPreparationNotes(completePage, false);

      policyStatus = "draft";
      await completePage.reload();
      await completePage.locator("#missing-fields li:only-child").waitFor();
      await checkPreparationNotes(completePage, true);
    }
    policyStatus = "final";


    Object.assign(controller, { address: "Test address", pec: "pec@test.invalid", privacy_contact: "Test contact" });
    await completePage.reload();
    await completePage.locator("#policy-state.notice-complete").waitFor();
    assert.deepEqual(await completePage.locator("#controller dd:visible").allInnerTexts(),
      [controller.name, controller.address, controller.email, controller.pec, controller.privacy_contact]);
    assert.equal(await completePage.locator("#controller dt:visible").count(), 5);

    for (const field of ["name", "email"]) {
      const previous = controller[field];
      controller[field] = "";
      await completePage.reload();
      await completePage.locator("#policy-state.notice-draft").waitFor();
      await checkPreparationNotes(completePage, false);
      controller[field] = previous;
    }
    logsEnabled = true;
    await completePage.reload();
    await completePage.locator("#policy-state.notice-draft").waitFor();
    await checkPreparationNotes(completePage, false);
    assert.equal(await completePage.locator("#hosting dd:visible").count(), 8);
    logsEnabled = 1;
    await completePage.reload();
    await completePage.locator("#policy-state.notice-draft").waitFor();
    if (await completePage.locator("#policy-state.notice-complete").count()) throw new Error("Numeric log setting accepted as final");
    await completeContext.close();

    const preferenceContext = await browser.newContext({ locale: "fr-FR" });
    const preferencePage = await preferenceContext.newPage();
    await preferencePage.goto(`${base}privacy.html`, { waitUntil: "domcontentloaded" });
    await preferencePage.evaluate(() => localStorage.setItem("bikecraft:preferences:v1", JSON.stringify({ preferences_version: 1, ui_language: "it" })));
    await preferencePage.reload({ waitUntil: "domcontentloaded" });
    if (await preferencePage.getAttribute("html", "lang") !== "it") throw new Error("Saved Studio language did not win");
    await preferenceContext.close();

    if (failures.length) throw new Error(`Browser failures:\n${failures.join("\n")}`);
    console.log(`OK privacy smoke: ${base}`);
    console.log(`Storage keys observed: ${[...localKeys, ...sessionKeys].join(", ") || "none"}`);
    console.log(`Screenshot: ${screenshot}`);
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
