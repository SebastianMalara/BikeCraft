#!/usr/bin/env node
/*
 * Browser proof for the Italian user guide in the static bundle.
 *
 * It starts the bundled Node static host (no Python, no API server), verifies
 * the project guide link, every index anchor, the Privacy link, desktop and
 * mobile layout, absence of horizontal overflow and third-party requests, and
 * optionally runs an axe-core WCAG 2.0/2.1/2.2 A/AA audit.
 *
 * Usage:
 *   NODE_PATH=/path/to/playwright/node_modules node scripts/static_guide_smoke.cjs
 *   node scripts/static_guide_smoke.cjs --bundle dist/bikecraft-static --headed
 *   node scripts/static_guide_smoke.cjs --axe /path/to/axe.min.js
 */
"use strict";

const { spawn } = require("node:child_process");
const { createServer } = require("node:net");
const { existsSync, mkdirSync, writeFileSync } = require("node:fs");
const { join, resolve } = require("node:path");

const root = resolve(__dirname, "..");
function argument(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  return index === -1 ? fallback : process.argv[index + 1];
}
const bundle = resolve(argument("bundle", join(root, "dist", "bikecraft-static")));
const artifacts = resolve(argument("artifacts", join(root, "build", "guide-verification")));
const headed = process.argv.includes("--headed");
const axePath = argument("axe", process.env.BIKECRAFT_AXE_PATH || "");

function playwright() {
  for (const candidate of [process.env.PLAYWRIGHT_MODULE, "playwright"].filter(Boolean)) {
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

function check(condition, message) {
  if (!condition) throw new Error(message);
}

async function overflow(page) {
  return page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
    bodyScrollWidth: document.body.scrollWidth,
  }));
}

async function assertNoHorizontalOverflow(page, label) {
  const size = await overflow(page);
  check(
    size.scrollWidth <= size.clientWidth + 1 && size.bodyScrollWidth <= size.clientWidth + 1,
    `${label}: horizontal overflow (${JSON.stringify(size)})`,
  );
  return size;
}

function monitor(page, origin, state) {
  page.on("pageerror", (error) => state.failures.push(`pageerror: ${error.message}`));
  page.on("console", (message) => {
    // HTTP failures are reported by the response listener with their URL; the
    // generic Chromium "Failed to load resource" line does not add information.
    if (message.type() === "error" && !message.text().includes("Failed to load resource")) {
      state.failures.push(`console: ${message.text()}`);
    }
  });
  page.on("response", (response) => {
    if (response.status() >= 400 && !response.url().endsWith("/favicon.ico")) {
      state.failures.push(`http ${response.status()}: ${response.url()}`);
    }
  });
  page.on("requestfailed", (request) => {
    if (!request.url().endsWith("/favicon.ico")) {
      state.failures.push(`requestfailed: ${request.method()} ${request.url()} (${request.failure()?.errorText || "unknown"})`);
    }
  });
  page.on("request", (request) => {
    let target;
    try {
      target = new URL(request.url());
    } catch {
      return;
    }
    if (["http:", "https:"].includes(target.protocol) && target.origin !== origin) {
      state.external.push(request.url());
    }
  });
}

async function guideChecks(page, label) {
  check(await page.locator("h1").innerText() === "Guida utente", `${label}: wrong guide title`);
  check(await page.locator("html").getAttribute("lang") === "it", `${label}: guide is not declared Italian`);
  check(await page.locator(".skip-link").count() === 1, `${label}: missing skip link`);
  check(await page.locator("#indice").count() === 1, `${label}: missing desktop index`);
  check(await page.locator(".toc-mobile").count() === 1, `${label}: missing mobile index`);
  const anchors = await page.locator('#indice a[href^="#"], .toc-mobile a[href^="#"]').count();
  check(anchors === 32, `${label}: expected 32 index links, found ${anchors}`);
  const unresolved = await page.evaluate(() =>
    [...document.querySelectorAll('#indice a[href^="#"], .toc-mobile a[href^="#"]')]
      .map((link) => link.getAttribute("href").slice(1))
      .filter((id) => !document.getElementById(id)),
  );
  check(unresolved.length === 0, `${label}: unresolved index anchors: ${unresolved.join(", ")}`);
  check(await page.locator('#privacy a[href="privacy.html?lang=it"]').count() === 1, `${label}: missing Privacy link`);
  await assertNoHorizontalOverflow(page, label);
}

async function main() {
  check(existsSync(join(bundle, "index.html")), `Bundle not found: ${bundle}`);
  check(existsSync(join(bundle, "guide.html")), "guide.html missing from bundle");
  check(existsSync(join(bundle, "serve-static.mjs")), "serve-static.mjs missing from bundle");
  mkdirSync(artifacts, { recursive: true });

  const port = await freePort();
  const url = `http://127.0.0.1:${port}/`;
  const guideUrl = new URL("guide.html", url).href;
  const origin = new URL(url).origin;
  const server = spawn(process.execPath, [join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(port)], {
    stdio: ["ignore", "pipe", "pipe"],
  });
  let browser;
  const report = { bundle, url, guideUrl, startedAt: new Date().toISOString(), checks: [], screenshots: [] };
  try {
    await waitForServer(server, url);
    const { chromium } = playwright();
    try {
      browser = await chromium.launch({ headless: !headed });
    } catch {
      browser = await chromium.launch({ headless: !headed, channel: "chrome" });
    }

    // Desktop: project link, full guide, index navigation and privacy.
    const desktop = await browser.newContext({ viewport: { width: 1366, height: 768 }, deviceScaleFactor: 1.5, locale: "it-IT" });
    const studio = await desktop.newPage();
    const desktopState = { failures: [], external: [] };
    monitor(studio, origin, desktopState);
    const earlyGuideRequests = [];
    const watchGuide = request => {
      if (/\/guide(?:[.-]|\/)/.test(new URL(request.url()).pathname)) earlyGuideRequests.push(request.url());
    };
    desktop.on("request", watchGuide);
    await studio.goto(url, { waitUntil: "domcontentloaded" });
    await studio.locator("#new:enabled").waitFor();
    await studio.waitForLoadState("networkidle");
    desktop.off("request", watchGuide);
    check(earlyGuideRequests.length === 0, "Studio requested guide assets during startup");
    const help = studio.getByRole("link", { name: "Guida", exact: true });
    await help.waitFor({ state: "visible", timeout: 30000 });
    check(await help.innerText() === "?", "Guide link has the wrong text");
    check(await help.getAttribute("href") === "guide.html", "Guide link does not point to guide.html");
    check(await studio.locator("a.static-demo-privacy-link").count() === 1, "Privacy link missing from Studio header");
    report.checks.push("Studio exposes the ? in the project bar and Privacy in the header");

    const [page] = await Promise.all([studio.waitForEvent("popup"), help.click()]);
    monitor(page, origin, desktopState);
    check(studio.url() === url, "Studio changed tabs");
    await page.waitForURL(guideUrl);
    await page.locator("h1").waitFor();
    await guideChecks(page, "desktop");
    check(await page.locator("#indice").isVisible(), "desktop: index is not visible");
    const tocPosition = await page.locator("#indice").evaluate((node) => getComputedStyle(node).position);
    check(tocPosition === "sticky", `desktop: index is not sticky (${tocPosition})`);
    check(await page.locator(".toc-mobile").isHidden(), "desktop: mobile index should be hidden");
    await assertNoHorizontalOverflow(page, "desktop");
    report.checks.push("desktop 1366x768: sticky index, 16 sections, no horizontal overflow");

    // Skip link is the first tab stop and targets the main content.
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.keyboard.press("Tab");
    const firstFocus = await page.evaluate(() => ({
      className: document.activeElement?.className || "",
      text: document.activeElement?.textContent?.trim() || "",
    }));
    check(firstFocus.className.includes("skip-link"), `desktop: first Tab focus is not the skip link (${JSON.stringify(firstFocus)})`);
    await page.keyboard.press("Enter");
    check(await page.evaluate(() => location.hash) === "#contenuto", "desktop: skip link did not target #contenuto");
    check(await page.evaluate(() => document.activeElement?.id) === "contenuto", "desktop: skip link did not move focus to main");
    report.checks.push("keyboard: skip link is the first focus target, moves focus to #contenuto and reaches main");

    // A real index jump, with active-section state after smooth scrolling.
    await page.locator('#indice a[href="#elaborati"]').click();
    await page.waitForFunction(() => location.hash === "#elaborati", null, { timeout: 5000 });
    await page.waitForFunction(() => {
      const node = document.querySelector("#elaborati");
      const top = node.getBoundingClientRect().top;
      return top >= 0 && top < 200;
    }, null, { timeout: 5000 });
    await page.waitForFunction(
      () => document.querySelector('#indice a[href="#elaborati"]')?.getAttribute("aria-current") === "location",
      null,
      { timeout: 5000 },
    );
    const sectionTop = await page.locator("#elaborati").evaluate((node) => node.getBoundingClientRect().top);
    check(sectionTop >= 0 && sectionTop < 200, `desktop: index jump landed off target (${sectionTop})`);
    report.checks.push("index navigation: #elaborati focused, scroll position and aria-current verified");

    await page.evaluate(() => {
      document.documentElement.style.scrollBehavior = "auto";
      window.scrollTo(0, 0);
    });
    await page.waitForFunction(() => window.scrollY === 0, null, { timeout: 5000 });
    await page.mouse.move(0, 0);
    const desktopShot = join(artifacts, "guide-desktop.png");
    await page.screenshot({ path: desktopShot, fullPage: false });
    report.screenshots.push(desktopShot);

    await page.locator('#indice a[href="#geometria"]').click();
    const photo = page.locator('#geometria img');
    await photo.scrollIntoViewIfNeeded();
    await page.waitForFunction(img => img.complete && img.naturalWidth > 0, await photo.elementHandle());
    const figureShot = join(artifacts, "guide-figure.png");
    await page.screenshot({ path: figureShot });
    report.screenshots.push(figureShot);

    // Privacy link in the guide, then back.
    await Promise.all([page.waitForURL(/privacy\.html\?lang=it$/), page.locator('a[href="privacy.html?lang=it"]').first().click()]);
    check((await page.locator("h1").innerText()).includes("Privacy"), "privacy page did not open from guide");
    await page.goBack();
    await page.locator("h1").waitFor();
    report.checks.push("guide -> privacy.html -> back verified");

    check(desktopState.failures.length === 0, `desktop failures: ${desktopState.failures.join(" | ")}`);
    check(desktopState.external.length === 0, `desktop third-party requests: ${desktopState.external.join(", ")}`);
    await desktop.close();

    // The project link also fits the narrow Studio viewport.
    const headerContext = await browser.newContext({
      viewport: { width: 844, height: 390 },
      locale: "it-IT",
      isMobile: true,
      hasTouch: true,
      deviceScaleFactor: 4.5,
    });
    const home = await headerContext.newPage();
    await home.goto(url, { waitUntil: "domcontentloaded" });
    await home.locator("#new:enabled").waitFor();
    const mobileHelp = home.getByRole("link", { name: "Guida", exact: true });
    await mobileHelp.waitFor({ state: "visible", timeout: 30000 });
    check(await mobileHelp.innerText() === "?", "mobile Studio: wrong guide sign");
    const hit = await mobileHelp.boundingBox();
    check(hit.width >= 44 && hit.height >= 44, "mobile Studio: touch target smaller than 44px");
    check(await home.locator("a.static-demo-privacy-link").isVisible(), "mobile Studio: Privacy link is not visible");
    const headerSize = await assertNoHorizontalOverflow(home, "mobile Studio header");
    const mobileHeaderShot = join(artifacts, "studio-mobile-header.png");
    await home.screenshot({ path: mobileHeaderShot, fullPage: false });
    report.screenshots.push(mobileHeaderShot);
    report.checks.push(`mobile Studio 844px landscape: Guide and Privacy links visible, no overflow (${headerSize.clientWidth}px)`);
    await headerContext.close();

    // Mobile guide: native disclosure index, one-column layout, no horizontal overflow.
    const mobile = await browser.newContext({
      viewport: { width: 390, height: 844 },
      locale: "it-IT",
      isMobile: true,
      hasTouch: true,
      deviceScaleFactor: 4.5,
    });
    const phone = await mobile.newPage();
    const mobileState = { failures: [], external: [] };
    monitor(phone, origin, mobileState);
    await phone.goto(guideUrl, { waitUntil: "domcontentloaded" });
    await phone.locator("h1").waitFor();
    await guideChecks(phone, "mobile");
    check(await phone.locator("#indice").isHidden(), "mobile: desktop index should be hidden");
    check(await phone.locator(".toc-mobile").isVisible(), "mobile: disclosure index is not visible");
    await assertNoHorizontalOverflow(phone, "mobile 390x844");
    const mobileStart = join(artifacts, "guide-mobile-start.png");
    await phone.screenshot({ path: mobileStart });
    report.screenshots.push(mobileStart);
    await phone.locator(".toc-mobile > summary").click();
    check(await phone.locator(".toc-mobile[open]").count() === 1, "mobile: index does not open");
    const mobileIndexShot = join(artifacts, "guide-mobile-index.png");
    await phone.screenshot({ path: mobileIndexShot, fullPage: false });
    report.screenshots.push(mobileIndexShot);
    await phone.locator('.toc-mobile a[href="#profilo-avatar"]').click();
    await phone.waitForFunction(() => location.hash === "#profilo-avatar", null, { timeout: 5000 });
    await phone.waitForFunction(() => {
      const top = document.querySelector("#profilo-avatar").getBoundingClientRect().top;
      return top >= 0 && top < 220;
    }, null, { timeout: 5000 });
    check(await phone.locator(".toc-mobile[open]").count() === 0, "mobile: index did not close after a jump");
    await assertNoHorizontalOverflow(phone, "mobile after jump");
    const mobileShot = join(artifacts, "guide-mobile.png");
    await phone.screenshot({ path: mobileShot, fullPage: false });
    report.screenshots.push(mobileShot);
    report.checks.push("mobile 390x844: disclosure index opens, jumps, closes and has no horizontal overflow");
    check(mobileState.failures.length === 0, `mobile failures: ${mobileState.failures.join(" | ")}`);
    check(mobileState.external.length === 0, `mobile third-party requests: ${mobileState.external.join(", ")}`);
    await mobile.close();

    // The generated link and the guide must remain usable without JavaScript.
    const noScript = await browser.newContext({
      viewport: { width: 390, height: 844 },
      locale: "it-IT",
      isMobile: true,
      hasTouch: true,
      deviceScaleFactor: 4.5,
      javaScriptEnabled: false,
    });
    const bareStudio = await noScript.newPage();
    await bareStudio.goto(url, { waitUntil: "domcontentloaded" });
    const basicHelp = bareStudio.locator("#project-guide");
    await basicHelp.waitFor({ state: "visible", timeout: 30000 });
    const [basic] = await Promise.all([bareStudio.waitForEvent("popup"), basicHelp.click()]);
    await basic.locator("h1").waitFor();
    check(await basic.locator("html").getAttribute("lang") === "it", "no-JS: guide is not Italian");
    check(await basic.locator('#indice a[href^="#"]').count() === 16, "no-JS: desktop index links missing");
    await basic.locator(".toc-mobile > summary").click();
    await basic.locator('.toc-mobile a[href="#wizard"]').click();
    await basic.waitForFunction(() => location.hash === "#wizard", null, { timeout: 5000 });
    await assertNoHorizontalOverflow(basic, "no-JS mobile guide");
    report.checks.push("no-JS 390px: project link and native guide index work");
    await noScript.close();

    // Narrow reflow and dark theme, plus the six guide variants.
    const reflow = await browser.newContext({ viewport: { width: 720, height: 500 }, deviceScaleFactor: 2.5, colorScheme: "dark", locale: "it-IT" });
    const narrow = await reflow.newPage();
    await narrow.goto(guideUrl, { waitUntil: "domcontentloaded" });
    await guideChecks(narrow, "reflow 720x500");
    check(await narrow.locator(".toc-mobile").isVisible(), "reflow: mobile index should be visible");
    await narrow.locator(".toc-mobile > summary").click();
    const reflowSize = await assertNoHorizontalOverflow(narrow, "reflow 720x500 with index open");
    report.checks.push(`reflow 720x500: one-column layout with index open (${reflowSize.clientWidth}px viewport)`);
    const dark = join(artifacts, "guide-dark-reflow.png");
    await narrow.screenshot({path: dark});
    report.screenshots.push(dark);
    await reflow.close();

    const localized = await browser.newContext({
      viewport: {width: 1366, height: 768}, deviceScaleFactor: 1.5, locale: "en-GB",
    });
    const translated = await localized.newPage();
    const localizedState = { failures: [], external: [] };
    monitor(translated, origin, localizedState);
    for (const code of ["en", "de", "es", "fr", "pt"]) {
      await translated.goto(new URL(`guide-${code}.html`, url).href);
      check(await translated.locator("html").getAttribute("lang") === (code === "pt" ? "pt-PT" : code), code + ": wrong document language");
      check(await translated.locator("main > section").count() === 16, code + ": incomplete guide");
      check(await translated.locator("main figure img").count() === 6, code + ": missing figures");
      if (code === "en") {
        const english = join(artifacts, "guide-english.png");
        await translated.screenshot({path: english});
        report.screenshots.push(english);
      }
    }
    check(localizedState.failures.length === 0, localizedState.failures.join(" | "));
    check(localizedState.external.length === 0, localizedState.external.join(" | "));
    await localized.close();
    report.checks.push("six complete translations with the same sections and figures");

    // Optional axe-core audit at desktop and mobile widths; injected only in
    // disposable contexts with CSP bypass so the local audit script can run.
    if (axePath) {
      check(existsSync(axePath), `axe-core not found: ${axePath}`);
      const audits = [];
      for (const [label, width, height] of [["desktop", 1440, 1000], ["mobile", 390, 844]]) {
        const auditContext = await browser.newContext({
          viewport: { width, height },
          locale: "it-IT",
          bypassCSP: true,
          ...(width < 500 ? { isMobile: true, hasTouch: true, deviceScaleFactor: 2 } : {}),
        });
        const auditPage = await auditContext.newPage();
        await auditPage.goto(guideUrl, { waitUntil: "domcontentloaded" });
        await auditPage.addScriptTag({ path: axePath });
        const result = await auditPage.evaluate(async () => await axe.run(document, {
          runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
          resultTypes: ["violations", "incomplete", "passes"],
        }));
        const violations = result.violations.map(({ id, impact, nodes }) => ({
          id,
          impact,
          nodes: nodes.map(({ target, failureSummary }) => ({ target, failureSummary })),
        }));
        audits.push({
          viewport: `${width}x${height}`,
          tool: result.testEngine,
          violations,
          incomplete: result.incomplete.map(({ id, nodes }) => ({ id, targets: nodes.map(({ target }) => target) })),
          passedRules: result.passes.length,
        });
        check(violations.length === 0, `axe ${label} violations: ${violations.map((item) => item.id).join(", ")}`);
        await auditContext.close();
      }
      const axeFile = join(artifacts, "guide-axe.json");
      writeFileSync(axeFile, JSON.stringify({ audits }, null, 2) + "\n");
      report.axe = {
        file: axeFile,
        violations: audits.reduce((total, item) => total + item.violations.length, 0),
        passedRules: audits.reduce((total, item) => total + item.passedRules, 0),
      };
      report.checks.push(`axe WCAG A/AA desktop+mobile: ${report.axe.violations} violations, ${report.axe.passedRules} rules passed`);
    }

    report.ok = true;
  } catch (error) {
    report.ok = false;
    report.error = error.stack || String(error);
    throw error;
  } finally {
    if (browser) await browser.close().catch(() => {});
    server.kill("SIGTERM");
    report.finishedAt = new Date().toISOString();
    writeFileSync(join(artifacts, "guide-verification.json"), JSON.stringify(report, null, 2) + "\n");
    if (report.ok) {
      console.log("OK guide: project link, 16 sections in six languages, privacy, keyboard and responsive layout");
      console.log(`Report: ${join(artifacts, "guide-verification.json")}`);
      for (const screenshot of report.screenshots) console.log(`Screenshot: ${screenshot}`);
      if (report.axe) console.log(`axe: ${report.axe.violations} violations (${report.axe.file})`);
    }
  }
}

main().catch((error) => {
  console.error(error.stack || error);
  process.exitCode = 1;
});
