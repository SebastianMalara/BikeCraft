#!/usr/bin/env node
// Run against local Studio with Playwright and an explicit axe-core script.
const {chromium} = require('playwright');
const path = require('node:path');
const fs = require('node:fs/promises');

const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773';
const out = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const axePath = process.env.BIKECRAFT_AXE_PATH;
const fixture = path.resolve(__dirname, '../tests/fixtures/core_contract/v1/assembly_flat.json');

async function audit(page, surface, width, browser) {
  const report = await page.evaluate(() => axe.run(document, {
    runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']},
    resultTypes:['violations','incomplete','passes'],
  }));
  const violations = report.violations.map(({id,impact,nodes}) => ({
    id, impact, nodes:nodes.map(({target,failureSummary})=>({target,failureSummary})),
  }));
  return {surface,width,browser:browser.version(),tool:report.testEngine,violations,
    manual:report.incomplete.map(({id,nodes})=>({id,targets:nodes.map(({target})=>target)})),
    passedRules:report.passes.map(({id})=>id)};
}

async function main() {
  if (!axePath) throw Error('Set BIKECRAFT_AXE_PATH to a local axe.min.js file.');
  await fs.access(axePath);
  await fs.mkdir(out,{recursive:true});
  const browser = await chromium.launch({channel:process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  const reports = [];
  try {
    for (const [width,height] of [[390,844],[1366,900]]) {
      // The local audit injects axe only into this disposable browser context.
      const page = await browser.newPage({viewport:{width,height},bypassCSP:true});
      await page.goto(base);
      await page.waitForFunction(()=>!document.querySelector('#save').disabled);
      await page.addScriptTag({path:axePath});
      const record = async surface => reports.push(await audit(page,surface,width,browser));
      await record('editor');
      await page.locator('#open-preferences').press('Enter');
      const preferences = page.locator('#preferences-dialog');
      await preferences.waitFor();
      await record('preferences');
      await preferences.locator('#preferences-sheet > summary').press('Enter');
      await record('preferences-sheet');
      await page.keyboard.press('Escape');
      await preferences.waitFor({state:'hidden'});
      await page.locator('#open-drawing-export').press('Enter');
      const drawing = page.locator('#drawing-export-dialog');
      await drawing.waitFor();
      await record('drawing-export');
      await page.keyboard.press('Escape');
      await drawing.waitFor({state:'hidden'});
      await page.locator('#file').setInputFiles(fixture);
      const review = page.locator('#review-project-checks');
      await review.waitFor();
      await review.press('Enter');
      await page.locator('#project-checks[open]').waitFor();
      await record('review');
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
