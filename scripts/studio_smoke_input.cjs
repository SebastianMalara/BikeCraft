const assert = require('node:assert/strict');

async function clickDrawingPart(page, selector) {
  const {point, blockers} = await page.locator('#drawing ' + selector).evaluateAll(parts => {
    const blockers = new Set();
    for (const part of parts) {
      const box = part.getBoundingClientRect();
      // SVG geometry bounds exclude stroke. A short axle or headset can
      // have visible paint beside its centreline even when that line is covered.
      const shapes = 'path,polygon,polyline,rect,circle,line,ellipse';
      const padding = Math.max(0, ...[part, ...part.querySelectorAll(shapes)].map(shape => {
        const style = getComputedStyle(shape);
        if (style.stroke === 'none') return 0;
        const matrix = shape.getScreenCTM();
        if (!matrix) return 0;
        const scale = style.vectorEffect === 'non-scaling-stroke' ? 1 :
          Math.max(Math.hypot(matrix.a, matrix.b), Math.hypot(matrix.c, matrix.d));
        return (parseFloat(style.strokeWidth) || 0) * scale / 2;
      }));
      const left = Math.max(0, Math.ceil(box.left - padding));
      const top = Math.max(0, Math.ceil(box.top - padding));
      const right = Math.min(innerWidth - 1, Math.floor(box.right + padding));
      const bottom = Math.min(innerHeight - 1, Math.floor(box.bottom + padding));
      const sample = (x, y) => {
        const hit = document.elementFromPoint(x, y);
        if (part.contains(hit)) return {x, y};
        if (hit && blockers.size < 8) {
          blockers.add(hit.closest('[data-drag]')?.dataset.drag ||
            hit.closest('[data-drawing-component]')?.dataset.drawingComponent ||
            (hit.id ? '#' + hit.id : hit.localName));
        }
      };
      if (left > right || top > bottom) continue;
      const center = sample(Math.round((left + right) / 2), Math.round((top + bottom) / 2));
      if (center) return {point: center};
      for (let y = top; y <= bottom; y++) {
        for (let x = left; x <= right; x++) {
          const point = sample(x, y);
          if (point) return {point};
        }
      }
    }
    return {blockers: [...blockers]};
  });
  assert.ok(point, `No topmost painted hit point for ${selector} (hits: ${blockers?.join(', ') || 'none'})`);
  await page.mouse.click(point.x, point.y);
}

async function tabTo(page, id, maxTabs) {
  for (let tabs = 0; tabs <= maxTabs; tabs++) {
    const focused = await page.evaluate(() => {
      const element = document.activeElement;
      return element?.id ? '#' + element.id : element?.localName || '(none)';
    });
    if (focused === '#' + id) return;
    if (tabs === maxTabs) assert.fail(`#${id} unreachable after ${tabs} Tabs (focus: ${focused})`);
    await page.keyboard.press('Tab');
  }
}

async function studioEntryUrl(page) {
  return page.locator('script[type="module"][src$="/studio.js"]').evaluate(script => script.src);
}

async function setStudioLanguage(page, language) {
  const moduleUrl = new URL('i18n.js', await studioEntryUrl(page)).href;
  await page.evaluate(async ({moduleUrl, language}) => (await import(moduleUrl)).setLanguage(language),
    {moduleUrl, language});
}

async function addDefaultDrivetrain(page) {
  const wizard = page.locator('#drivetrain-wizard');
  await page.locator('#attach-drivetrain').press('Enter');
  for (let step = 0; step < 4; step++) {
    await wizard.locator('button[data-l10n="wizard.next"]:enabled').press('Enter');
  }
  const apply = wizard.locator('button[data-l10n="special.catalog.apply"]');
  await page.waitForFunction(() => document.querySelector('#drivetrain-wizard button[data-l10n="special.catalog.apply"]:enabled'));
  await apply.press('Enter');
  await wizard.waitFor({state:'hidden'});
}

module.exports = {addDefaultDrivetrain, clickDrawingPart, tabTo, studioEntryUrl, setStudioLanguage};
