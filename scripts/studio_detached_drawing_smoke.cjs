#!/usr/bin/env node
/* Two independent Studio windows and their read-only live drawing windows. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {chromium} = require('playwright');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const fixture = name => JSON.parse(fs.readFileSync(
  path.join(__dirname, '../tests/fixtures/core_contract/v1', name),
));

async function startStudio(page) {
  await page.addInitScript(() => document.addEventListener('bikecraft:preview', event => {
    window.__viewPreview = event.detail;
    window.__viewCount = (window.__viewCount || 0) + 1;
  }));
  await page.goto(base);
  await page.waitForFunction(() => window.__viewPreview && !document.querySelector('#save').disabled);
}

async function loadProject(page, project) {
  await page.bringToFront();
  const count = await page.evaluate(() => window.__viewCount);
  await page.locator('#file').setInputFiles({
    name: 'project.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(project)),
  });
  await page.waitForFunction(previous => window.__viewCount > previous, count);
  await page.locator('#save:enabled').waitFor();
}

async function openView(page) {
  await page.bringToFront();
  await page.locator('#view-more').press('Enter');
  const [child] = await Promise.all([
    page.waitForEvent('popup'), page.locator('#open-detached-drawing').press('Enter'),
  ]);
  await child.locator('#drawing svg').waitFor();
  assert.equal(await child.evaluate(() => window.opener), null);
  await child.keyboard.press('Tab');
  assert.equal(await child.evaluate(() => document.activeElement.id), 'detached-close');
  return child;
}

async function closeView(child) {
  await child.bringToFront();
  await child.locator('#detached-close').focus();
  await Promise.all([child.waitForEvent('close'), child.keyboard.press('Enter').catch(() => {})]);
}

async function checkSvgSanitization(page) {
  const sanitized = await page.evaluate(async () => {
    const studio = document.querySelector('script[src$="/studio.js"]').src;
    const {cloneSafeSvg} = await import(new URL('detached-drawing.js', studio));
    const svg = new DOMParser().parseFromString(
      `<svg xmlns="http://www.w3.org/2000/svg" xml:base="https://invalid.example/base">
        <defs><pattern id="grid"/></defs>
        <rect id="safe" fill="url(#grid)"/>
        <rect id="unsafe" fill="url(https://invalid.example/leak)"
          style="filter:url(https://invalid.example/x)" onclick="alert(1)"/>
        <image href="https://invalid.example/image"/>
        <style>@import url(https://invalid.example/css)</style>
        <script>alert(1)</script><foreignObject/>
        <a href="https://invalid.example/link"><text>link</text></a>
        <use id="external" href="https://invalid.example/asset"/><use id="local" href="#grid"/>
      </svg>`, 'image/svg+xml',
    ).documentElement;
    const result = cloneSafeSvg(svg);
    return {
      svg: result.outerHTML,
      safe: result.querySelector('#safe').getAttribute('fill'),
      external: result.querySelector('#external').getAttribute('href'),
      local: result.querySelector('#local').getAttribute('href'),
    };
  });
  assert.equal(sanitized.safe, 'url(#grid)');
  assert.equal(sanitized.local, '#grid');
  assert.equal(sanitized.external, null);
  assert.doesNotMatch(sanitized.svg, /invalid\.example|<image|<style|<script|foreignObject|onclick/i);
}

async function checkLiveIsolation(first, a, b) {
  await first.bringToFront();
  assert.equal(await a.locator('#detached-heading').textContent(), 'Vista disegno separata');
  assert.equal(await a.locator('#drawing [data-drag]').count(), 0);
  assert.ok(await a.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  assert.ok(await first.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  const beforeA = await a.locator('#drawing svg').getAttribute('viewBox');
  const beforeB = await b.locator('#drawing svg').evaluate(element => element.outerHTML);

  await first.locator('#drawing-view-tools > summary').press('Enter');
  await first.locator('#drawing-zoom-in').press('Enter');
  await a.waitForFunction(previous => document.querySelector('#drawing svg')?.getAttribute('viewBox') !== previous, beforeA);
  assert.equal(await a.locator('#drawing svg').getAttribute('viewBox'),
    await first.locator('#drawing svg').getAttribute('viewBox'));
  assert.equal(await b.locator('#drawing svg').evaluate(element => element.outerHTML), beforeB);

  await first.locator('[data-view="top"]').press('Enter');
  await first.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'top');
  await a.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'top');
  assert.equal(await b.locator('#drawing svg').evaluate(element => element.outerHTML), beforeB);
  await first.locator('[data-view="side"]').press('Enter');
  await a.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'side');

  const changed = fixture('road.json');
  changed.geometry.head_angle = 71;
  const previous = await a.locator('#drawing svg').evaluate(element => element.outerHTML);
  await loadProject(first, changed);
  await a.waitForFunction(old => document.querySelector('#drawing svg')?.outerHTML !== old, previous);
  assert.equal(await b.locator('#drawing svg').evaluate(element => element.outerHTML), beforeB);
  assert.notEqual(beforeA, null);
}

async function checkNavigationAndBlockedPopup(first) {
  const navigated = await openView(first);
  await navigated.goto('data:text/html,<title>Other</title><p>other page</p>');
  await first.locator('#detached-status').filter({hasText: 'Vista separata chiusa'}).waitFor();
  await first.locator('[data-view="top"]').press('Enter');
  await first.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'top');
  assert.equal(await navigated.locator('svg').count(), 0);
  await navigated.close();

  await first.evaluate(() => { window.__openSaved = window.open; window.open = () => null; });
  await first.locator('#view-more').press('Enter');
  await first.locator('#open-detached-drawing').press('Enter');
  await first.locator('#detached-status').filter({hasText: 'Consenti le finestre'}).waitFor();
  await first.evaluate(() => { window.open = () => { throw new Error('denied'); }; });
  await first.locator('#view-more').press('Enter');
  await first.locator('#open-detached-drawing').press('Enter');
  await first.locator('#detached-status').filter({hasText: 'Consenti le finestre'}).waitFor();
  await first.evaluate(() => { window.open = window.__openSaved; });
}

async function checkPageRestoration(first, otherView) {
  const suspended = await openView(first);
  await Promise.all([
    suspended.waitForEvent('close'),
    first.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pagehide', {persisted: true}))),
  ]);
  await first.evaluate(() => window.dispatchEvent(new PageTransitionEvent('pageshow', {persisted: true})));
  const attached = await openView(first);
  await first.locator('[data-view="side"]').press('Enter');
  await attached.waitForFunction(() => document.querySelector('#drawing').dataset.projection === 'side');
  await Promise.all([attached.waitForEvent('close'), first.close()]);
  assert.equal(otherView.isClosed(), false);
}

async function main() {
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    const context = await browser.newContext({locale: 'it-IT', viewport: {
      width: process.env.BIKECRAFT_DETACHED_MOBILE === '1' ? 390 : 1100, height: 850,
    }});
    const first = await context.newPage();
    await startStudio(first);
    await loadProject(first, fixture('road.json'));
    const second = await context.newPage();
    await startStudio(second);
    await loadProject(second, fixture('gravel.json'));
    const a = await openView(first);
    const b = await openView(second);
    await first.bringToFront();
    await checkSvgSanitization(first);
    await checkLiveIsolation(first, a, b);
    await closeView(a);
    await first.locator('#detached-status').filter({hasText: 'Vista separata chiusa'}).waitFor();
    await checkNavigationAndBlockedPopup(first);
    await checkPageRestoration(first, b);
    await closeView(b);
    await second.close();
    await context.close();
    console.log('Detached drawing isolation and live updates passed.');
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
