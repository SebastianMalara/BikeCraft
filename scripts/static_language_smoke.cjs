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

async function checkPanelOverNotice(page) {
  await page.setViewportSize({width:390,height:844});
  const panel = page.locator("#panel-geometry");
  await panel.locator(":scope > summary").click();
  await page.locator("#panel-geometry.palette-front[open]").waitFor();
  const reach = panel.locator("#field-reach");
  await reach.scrollIntoViewIfNeeded();
  await reach.focus();
  if (!await reach.evaluate(field => {
    const {x,y,width,height} = field.getBoundingClientRect();
    return document.activeElement === field && field === document.elementFromPoint(x + width / 2, y + height / 2);
  })) throw new Error("The reach field is not reachable with the edition notice visible");
  const accessible = await panel.evaluate(card => {
    const banner = document.querySelector("#static-demo-banner");
    const a = card.getBoundingClientRect();
    const b = banner.getBoundingClientRect();
    const left = Math.max(a.left,b.left), right = Math.min(a.right,b.right);
    const top = Math.max(a.top,b.top), bottom = Math.min(a.bottom,b.bottom);
    if (left >= right || top >= bottom) return true;
    return card.contains(document.elementFromPoint((left + right) / 2, (top + bottom) / 2));
  });
  if (!accessible) throw new Error("The edition notice covers the open component panel");
  await page.keyboard.press("Escape");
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

    const editions = [
      ["it-IT", "it", "Per il 3D e il CAD, apri il JSON nell’edizione self-hosted. Genera il telaio e scegli «Apri in SolidCraft web»."],
      ["en-US", "en", "For 3D and CAD, open the JSON in the self-hosted edition. Generate the frame and choose “Open in SolidCraft web”."],
      ["fr-FR", "fr", "Pour la 3D et la CAO, ouvrez le JSON dans l’édition auto-hébergée. Générez le cadre et choisissez « Ouvrir dans SolidCraft web »."],
      ["de-DE", "de", "Für 3D und CAD öffnen Sie die JSON-Datei in der selbst gehosteten Edition. Erzeugen Sie den Rahmen und wählen Sie „In SolidCraft web öffnen“."],
      ["es-ES", "es", "Para 3D y CAD, abre el JSON en la edición autoalojada. Genera el cuadro y elige «Abrir en SolidCraft web»."],
      ["pt-PT", "pt-PT", "Para 3D e CAD, abra o JSON na edição auto-hospedada. Gere o quadro e escolha «Abrir no SolidCraft web»."],
    ];
    for (const [locale, expected, cadNote] of editions) {
      const context = await browser.newContext({ locale });
      const page = await context.newPage();
      await page.goto(base, { waitUntil: "domcontentloaded" });
      await waitForStudio(page);
      const language = await htmlLanguage(page);
      if (language !== expected) throw new Error(`${locale}: expected html lang ${expected}, got ${language}`);
      const note = await page.locator("#static-demo-banner span").innerText();
      if (!note.endsWith(cadNote)) throw new Error(`${locale}: unexpected CAD edition note: ${note}`);
      const saved = await page.evaluate(() => localStorage.getItem("bikecraft:preferences:v1"));
      if (saved !== null) throw new Error(`${locale}: first visit wrote preferences without a manual save`);
      if (locale === "it-IT") await checkPanelOverNotice(page);
      const [guide] = await Promise.all([page.waitForEvent("popup"), page.locator("#project-guide").click()]);
      const guideLang = expected.split("-")[0];
      if (await htmlLanguage(guide) !== expected || !(await guide.locator("main").innerText()).includes("SolidCraft web")) {
        throw new Error(`${locale}: local guide does not describe the SolidCraft handoff in ${guideLang}`);
      }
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
    console.log("Verified the CAD notice in all six languages and the saved Italian override after reload and on privacy.html");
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
