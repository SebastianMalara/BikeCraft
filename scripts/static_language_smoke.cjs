#!/usr/bin/env node
/*
 * Browser-language and persistent-override proof for the static bundle.
 * Uses only the bundled Node static host and fresh browser contexts.
 */
"use strict";

const { spawn } = require("node:child_process");
const { createServer } = require("node:net");
const { existsSync } = require("node:fs");
const { join, resolve } = require("node:path");

const root = resolve(__dirname, "..");
const bundle = resolve(process.argv.includes("--bundle") ? process.argv[process.argv.indexOf("--bundle") + 1] : join(root, "dist", "bikecraft-static"));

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

async function waitForStudio(page) {
  await page.waitForSelector("#open-bike-wizard:not([disabled])", { timeout: 120000 });
}

async function htmlLanguage(page) {
  return page.getAttribute("html", "lang");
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

    for (const [locale, expected] of [["en-US", "en"], ["fr-FR", "fr"], ["de-DE", "de"], ["es-ES", "es"], ["pt-PT", "pt-PT"]]) {
      const context = await browser.newContext({ locale });
      const page = await context.newPage();
      await page.goto(base, { waitUntil: "domcontentloaded" });
      await waitForStudio(page);
      const language = await htmlLanguage(page);
      if (language !== expected) throw new Error(`${locale}: expected html lang ${expected}, got ${language}`);
      const saved = await page.evaluate(() => localStorage.getItem("bikecraft:preferences:v1"));
      if (saved !== null) throw new Error(`${locale}: first visit wrote preferences without a manual save`);
      await context.close();
    }

    const context = await browser.newContext({ locale: "fr-FR" });
    const page = await context.newPage();
    const failures = [];
    const external = [];
    page.on("pageerror", (error) => failures.push(error.message));
    page.on("request", (request) => {
      const target = new URL(request.url());
      if (["http:", "https:"].includes(target.protocol) && target.origin !== new URL(base).origin) {
        external.push(request.url());
      }
    });
    await page.goto(base, { waitUntil: "domcontentloaded" });
    await waitForStudio(page);
    if (await htmlLanguage(page) !== "fr") throw new Error("fr first visit did not start in French");

    await page.click("#open-preferences");
    await page.waitForSelector("#preferences-dialog[open]");
    await page.selectOption("#preferences-ui-language", "it");
    await page.click("#preferences-save");
    await page.waitForFunction(() => !document.querySelector("#preferences-dialog")?.open, null, { timeout: 30000 });
    if (await htmlLanguage(page) !== "it") throw new Error("Manual Italian choice did not update html lang");
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("bikecraft:preferences:v1") || "null"));
    if (saved?.ui_language !== "it") throw new Error(`Saved UI language is not it: ${JSON.stringify(saved)}`);
    const keys = await page.evaluate(() => {
      const result = [];
      for (let index = 0; index < localStorage.length; index += 1) result.push(localStorage.key(index));
      return result;
    });
    if (keys.some((key) => key !== "bikecraft:preferences:v1")) {
      throw new Error(`Language override wrote an unexpected key: ${keys.join(", ")}`);
    }

    await page.reload({ waitUntil: "domcontentloaded" });
    await waitForStudio(page);
    if (await htmlLanguage(page) !== "it") throw new Error("Saved Italian choice did not survive reload");

    await page.goto(`${base}privacy.html`, { waitUntil: "domcontentloaded" });
    if (await htmlLanguage(page) !== "it") throw new Error("Privacy page did not use the saved Studio language");

    if (external.length) throw new Error(`Unexpected third-party requests: ${external.join(", ")}`);
    if (failures.length) throw new Error(`Browser errors: ${failures.join("; ")}`);
    console.log(`OK language smoke: ${base}`);
    console.log("First-visit en/fr/de/es/pt; saved it override survives reload and reaches privacy.html");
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
