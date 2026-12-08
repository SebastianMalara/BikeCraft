#!/usr/bin/env node
// Run against local Studio with Playwright and an explicit axe-core script.
const assert = require('node:assert/strict');
const {chromium} = require('playwright');
const path = require('node:path');
const fs = require('node:fs/promises');

const online = process.argv.includes('--online');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const out = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const axePath = process.env.BIKECRAFT_AXE_PATH;
const {cards, fixture} = require('./studio_mounted_panels_smoke.cjs');

async function audit(page, surface, browser) {
  const report = await page.evaluate(() => axe.run(document, {
    runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']},
    resultTypes:['violations','incomplete','passes'],
  }));
  const violations = report.violations.map(({id,impact,nodes}) => ({
    id, impact, nodes:nodes.map(({target,failureSummary})=>({target,failureSummary})),
  }));
  return {surface,...page.viewportSize(),browser:browser.version(),tool:report.testEngine,violations,
    manual:report.incomplete.map(({id,nodes})=>({id,targets:nodes.map(({target})=>target)})),
    passedRules:report.passes.map(({id})=>id)};
}

async function main() {
  if (!axePath) throw Error('Set BIKECRAFT_AXE_PATH to a local axe.min.js file.');
  await fs.access(axePath);
  await fs.mkdir(out,{recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const reports = [];
  const fixtureName = JSON.parse(await fs.readFile(fixture,"utf8")).frame.geometry.name;
  try {
    const portrait = await browser.newPage({locale:'it-IT', viewport:{width:390,height:844},
      deviceScaleFactor:5, isMobile:true, hasTouch:true, bypassCSP:true});
    await portrait.goto(base);
    const rotate = portrait.getByRole('dialog', {name:'Ruota il dispositivo'});
    await rotate.waitFor();
    assert.ok(await rotate.evaluate(dialog => dialog.matches(':modal') && dialog.contains(document.activeElement)));
    await portrait.addScriptTag({path:axePath});
    reports.push(await audit(portrait,'rotate-device',browser));
    await portrait.screenshot({path:path.join(out,'a11y-390-rotate-device.png')});
    await portrait.close();

    for (const [width,height,hasTouch] of [[390,844,false],[1366,768,false],[844,390,true]]) {
      // The local audit injects axe only into this disposable browser context.
      const deviceScaleFactor = Math.ceil(Math.max(1650 / width, 962 / height));
      const page = await browser.newPage({locale:'it-IT', viewport:{width,height},deviceScaleFactor,hasTouch,bypassCSP:true});
      await page.goto(base);
      await page.waitForFunction(()=>!document.querySelector('#save').disabled);
      await page.addScriptTag({path:axePath});
      const record = async surface => {
        reports.push(await audit(page,surface,browser));
        await page.screenshot({path:path.join(out,`a11y-${width}-${surface}.png`)});
      };
      const open = async (entry, dialog) => {
        await page.locator(entry).press('Enter');
        await page.locator(dialog + '[open]').waitFor();
      };
      const close = async dialog => {
        await page.keyboard.press('Escape');
        await page.locator(dialog).waitFor({state:'hidden'});
      };
      const recordDialog = async (entry, dialog, surface) => {
        await open(entry, dialog);
        await record(surface);
        await close(dialog);
      };
      await record('editor');
      await page.locator('#panel-drivetrain > summary').press('Enter');
      await page.locator('#drive-grid > summary').press('Space');
      await record('empty-drivetrain-editor');
      await page.locator('#drive-grid > summary').press('Space');
      await page.keyboard.press('Escape');
      for (const name of ['accessories','mass','rider','project']) {
        const summary = page.locator('#panel-' + name + ' > summary');
        await summary.press('Enter');
        await page.locator('#panel-' + name + '.palette-front[open]').waitFor();
        await record(name + '-card');
        await summary.press('Enter');
      }
      for (const name of ['topology','tubes','seat-stays','chain-stays']) {
        const header = page.locator('#panel-' + name + ' > summary');
        await header.press('Enter');
        await page.locator('#panel-' + name + ' .component-diagram:visible').first().waitFor();
        await record(name);
        await header.press('Escape');
      }
      const tube=page.locator('#drawing [data-tube="seat_tube"]').first();
      await tube.press('Enter');
      const card=page.locator('#drawing-tube-card');
      await card.locator("dl").getByText("Sezione",{exact:true}).waitFor();
      if (!(await card.ariaSnapshot()).includes("Sezione")) {
        throw Error('Available tube dimensions must remain readable by assistive technology');
      }
      await record('tube-card');
      const field=card.locator('[data-dimension="length"]');
      await field.getByRole('button').press('Enter');
      const value=field.getByRole('spinbutton');
      await record('side-dimension-input');
      await value.fill('-1');
      await value.press('Enter');
      await field.locator('input[aria-invalid="true"]').waitFor();
      await record('side-dimension-invalid');
      await value.press('Escape');
      await card.locator('.tube-actions > button[data-open-part]').first().press('Escape');
      await card.waitFor({state:'hidden'});
      if (!await tube.evaluate(el=>document.activeElement===el)) throw Error('Tube focus was lost');
      await page.locator('#panel-geometry > summary').press('Enter');
      await page.locator('[data-for="field-reach"]').focus();
      await record('primary-dimensions');
      await page.keyboard.press('Escape');
      await open('#open-preferences','#preferences-dialog');
      await record('preferences');
      await page.locator('#preferences-sheet > summary').press('Enter');
      await record('preferences-sheet');
      await close('#preferences-dialog');
      await recordDialog('#open-drawing-export','#drawing-export-dialog','drawing-export');
      await recordDialog('#open-sheet','#sheet-dialog','sheet');

      await page.locator('#file').setInputFiles(fixture);
      await page.waitForFunction(name=>document.querySelector('#field-name').value===name
        && !document.querySelector('#save').disabled,fixtureName);
      await page.getByRole('status').filter({hasText:'Progetto aperto.'}).first().waitFor();
      await page.waitForFunction(() => !document.querySelector('#seating-post_kind').disabled);
      for (const id of ['drawing-view-tools', 'drawing-parts']) {
        const summary = page.locator('#' + id + ' > summary');
        await summary.press('Enter');
        await record(id);
        await summary.press('Escape');
      }
      await page.locator('#drawing [data-drawing-component="stem"][tabindex="0"]').press("Enter");
      await record("component-card");
      await page.keyboard.press("Escape");
      for (const [id, field] of cards) {
        await page.locator('#panel-' + id + ' > summary').press('Enter');
        await page.locator(`[data-for="${field}"]:visible`).focus();
        await record(id === 'cockpit' ? 'handlebar-dimensions' : 'mounted-' + id);
        if (id === 'drivetrain') {
          await page.locator('#drive-grid > summary').press('Enter');
          await record('chainring-and-cassette-editor');
          await page.locator('#drive-grid .drive-dimensions > summary').press('Enter');
          await record('drivetrain-part-dimensions');
        }
        await page.keyboard.press('Escape');
      }
      const review = page.locator('#review-project-checks');
      await review.waitFor();
      await review.press('Enter');
      await page.locator('#project-checks[open]').waitFor();
      await record('review');
      await open('#open-component-library','#component-library');
      await page.locator('#library-fields:not([disabled])').waitFor();
      await record('component-library');
      await page.locator('#catalog-attribution > summary').press('Enter');
      await record('catalog-attribution');
      await close('#component-library');
      await page.route('**/api/archive/list', route => route.fulfill({json:{
        entries:[{name:'Studio audit',kind:'frame',archived_at:'2026-11-01T12:00:00Z',revision:'a'.repeat(64)}],
        next_before:null,
      }}));
      await open('#open-project-archive','#project-archive-dialog');
      if (online) await page.locator('#archive-save').press('Enter');
      await page.locator('#archive-list .archive-row').waitFor();
      await record('archive');
      await close('#project-archive-dialog');
      await page.locator('#panel-tubes > summary').press('Enter');
      await open('#open-workshop','#workshop-dialog');
      await page.locator('#workshop-fixture-results').waitFor();
      await record('workshop');
      await close('#workshop-dialog');

      if (online) {
        if (await page.locator('#build').isVisible() || await page.locator('#native-solidcraft-web').isVisible()) {
          throw Error('Online must hand off CAD generation to Self-hosted');
        }
        await page.locator('#static-demo-banner').waitFor();
        await record('online-edition-note');
        await page.close();
        continue;
      }

      // Exercise the actual viewer using a deterministic preview response.
      await page.route('**/api/build/start', route => route.fulfill({json:{
        job_id:'a11y-mesh',status:'complete',input_sha256:'a'.repeat(64),attempt:1,body_count:1,
        download:{mesh:'/download/a11y-mesh/mesh'},
      }}));
      const mesh = 'o top_tube\nv -40 -10 -10\nv 40 -10 -10\nv 0 10 40\nvn 0 -1 0\nf 1//1 2//1 3//1\n';
      await page.route('**/download/a11y-mesh/mesh', route => route.fulfill({body:mesh,contentType:'text/plain'}));
      await page.locator('#build').press('Enter');
      await page.locator('#build-solidcraft').press('Enter');
      await page.locator('#open-cad-preview').waitFor();
      await open('#open-cad-preview','#cad-preview-dialog');
      await page.locator('#cad-preview-measure').waitFor();
      await record('cad');
      await page.locator('#cad-preview-section > summary').press('Enter');
      await page.locator('#cad-preview-section-enabled').press('Space');
      await page.locator('#cad-preview-measure > summary').press('Enter');
      await record('cad-tools');
      await close('#cad-preview-dialog');
      await page.close();
    }
  } finally {
    await browser.close();
    await fs.writeFile(path.join(out,'studio-accessibility.json'),JSON.stringify(reports,null,2)+'\n');
  }
  const violations = reports.reduce((count, report) => count + report.violations.length, 0);
  console.log(`Accessibility scan: ${reports.length} states, ${violations} violated rule occurrences. Manual checks are listed separately.`);
  if (violations) process.exitCode = 1;
}

main().catch(error=>{console.error(error);process.exitCode=1;});
