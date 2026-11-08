const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright');

const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8799';
const selected = JSON.parse(process.env.BIKECRAFT_COMPARISON_INPUTS ||
  '{"reach":392,"stack":566,"head_angle":73,"head_length":145,"seat_angle":74,"seat_length":515,"chainstay":405,"bb_drop":70,"fork_length":378,"fork_offset":45}');
const editedField = process.env.BIKECRAFT_COMPARISON_EDITED_FIELD || 'reach';
const edited = Number(process.env.BIKECRAFT_COMPARISON_EDITED_VALUE ||
  process.env.BIKECRAFT_COMPARISON_EDITED_REACH || selected[editedField] + 10);
const targetName = process.env.BIKECRAFT_COMPARISON_NAME || 'Confronto sintetico Pro 20.1';
const view = {width:1440,height:1000};
const output = path.resolve(process.env.BIKECRAFT_CAPTURE_DIR ||
  path.join(__dirname, '../../../../build/pro20-comparison-capture/bikecraft'));
const local = (name) => path.join(output,name);
const hash = (value) => crypto.createHash('sha256').update(value).digest('hex');

async function observe(page) {
  await page.addInitScript(() => {
    window.captureSequence = 0;
    document.addEventListener('bikecraft:preview', ({detail}) => {
      window.capturePreview = detail;
      window.captureSequence += 1;
    });
  });
}

async function ready(page) {
  await page.locator('#save:enabled').waitFor();
  return page.evaluate(() => window.capturePreview);
}

async function update(page, action) {
  const before = await page.evaluate(() => window.captureSequence);
  await action();
  await page.waitForFunction((before) => window.captureSequence > before, before);
  return ready(page);
}

async function download(page, control, name) {
  const [file] = await Promise.all([page.waitForEvent('download'), page.locator(control).press('Enter')]);
  await file.saveAs(local(name));
  return fs.readFile(local(name));
}

function geometryWitness(result) {
  return {
    head_angle_deg: result.effective_geometry.head_angle,
    reach_mm: result.effective_geometry.reach,
    stack_mm: result.effective_geometry.stack,
    chainstay_mm: result.effective_geometry.chainstay,
    bb_drop_mm: result.effective_geometry.bb_drop,
    interasse_mm: result.metrics.wheelbase,
  };
}

async function screenshot(page, name) {
  await page.evaluate(() => {
    document.activeElement.blur();
    window.scrollTo(0,0);
    return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  });
  await page.screenshot({path:local(name)});
}

async function capture() {
  await fs.mkdir(output, {recursive:true});
  const browser = await chromium.launch({channel: 'chrome'});
  const pageErrors = [];
  const watch = (page) => page.on('pageerror', (error) => pageErrors.push(error.message));
  try {
    const page = await browser.newPage({viewport:view});
    watch(page);
    await observe(page);
    await page.goto(url);
    await ready(page);
    await page.locator('#new').press('Enter');
    await page.locator('#new-name').fill(targetName);
    await page.locator('#new-preset').selectOption('road');
    await update(page, () => page.locator('#create-project').press('Enter'));

    const panelFor = (key) => ['fork_length','fork_offset','lower_headset_stack'].includes(key) ? 'panel-cockpit'
      : ['rear_old','seat_od','seat_wall'].includes(key) ? 'panel-tubes'
      : ['front_bsd','rear_bsd','front_tire_height','rear_tire_height','rear_tire_width'].includes(key) ? 'panel-wheels'
      : 'panel-geometry';
    async function reveal(panel) {
      if (await page.locator('#' + panel).getAttribute('open') === null) {
        await page.locator('#' + panel + ' > summary').press('Enter');
      }
    }
    for (const [key,value] of Object.entries(selected)) {
      await reveal(panelFor(key));
      const field = page.locator('#field-' + key);
      if (Number(await field.inputValue()) !== value) await update(page, () => field.fill(String(value)));
    }
    await reveal('panel-geometry');

    const before = await ready(page);
    for (const [key,value] of Object.entries(selected)) assert.equal(before.effective_geometry[key], value);
    const baseline = await download(page,'#save','bikecraft-before.json');
    await screenshot(page, 'bikecraft-before.png');
    const second = await browser.newPage({viewport:view});
    watch(second);
    await observe(second);
    await second.goto(url);
    await ready(second);
    const reopened = await update(second, () => second.locator('#file').setInputFiles(local('bikecraft-before.json')));
    assert.deepEqual(reopened.document,before.document);
    assert.deepEqual(geometryWitness(reopened),geometryWitness(before));
    assert.equal(await second.locator('#undo-edit').isDisabled(),true);
    await screenshot(second, 'bikecraft-reopened.png');
    const resaved = await download(second,'#save','bikecraft-reopened.json');
    assert.deepEqual(resaved,baseline);

    const geometryPanel = second.locator('#panel-geometry');
    if (await geometryPanel.getAttribute('open') === null) await geometryPanel.locator(':scope > summary').press('Enter');
    const changed = await update(second, () => second.locator('#field-' + editedField).fill(String(edited)));
    assert.equal(changed.effective_geometry[editedField],edited);
    assert.equal(changed.effective_geometry.stack,reopened.effective_geometry.stack);
    assert.notEqual(changed.metrics.wheelbase,reopened.metrics.wheelbase);
    await screenshot(second, 'bikecraft-edited.png');
    const undone = await update(second, () => second.locator('#undo-edit').press('Enter'));
    assert.deepEqual(undone.document,reopened.document);
    assert.deepEqual(geometryWitness(undone),geometryWitness(reopened));
    await screenshot(second, 'bikecraft-undo.png');
    const redone = await update(second, () => second.locator('#redo-edit').press('Enter'));
    assert.deepEqual(redone.document,changed.document);
    assert.deepEqual(geometryWitness(redone),geometryWitness(changed));
    await screenshot(second, 'bikecraft-redo.png');

    const visibleSVG = await second.locator('#drawing svg').evaluate((node) => node.outerHTML);
    await second.getByRole('button', {name:'Esporta disegno', exact:true}).press('Enter');
    const svg = await download(second,'#export-svg','bikecraft-side.svg');
    assert.equal(svg.toString('utf8'),visibleSVG);
    const fileViewer = await browser.newPage({viewport:{width:1200,height:860}});
    watch(fileViewer);
    await fileViewer.goto(pathToFileURL(local('bikecraft-side.svg')).href);
    const landmarks = await fileViewer.evaluate(({frontRadius,rearRadius,bbRadius}) => {
      const svg = document.documentElement;
      const circles = [...svg.querySelectorAll('circle')];
      const xy = (shape) => [Number(shape.getAttribute('cx')),Number(shape.getAttribute('cy'))];
      const tires = circles.filter((circle) => [frontRadius,rearRadius].some((radius) => Math.abs(circle.r.baseVal.value - radius) <= .001)).map(xy).sort((a,b) => a[0]-b[0]);
      const bb = circles.find((circle) => circle.cx.baseVal.value === 0 && circle.cy.baseVal.value === 0 && Math.abs(circle.r.baseVal.value - bbRadius) <= .001);
      const {x,y,width,height} = svg.viewBox.baseVal;
      return {
        namespace: svg.namespaceURI, parserErrors: document.querySelectorAll('parsererror').length,
        viewBox: [x,y,width,height], tireCentersXY_mm: tires, bottomBracketXY_mm: bb && xy(bb),
        headTopXY_mm: xy(svg.querySelector('[data-drag="head"]')),
      };
    }, {
      frontRadius: redone.effective_geometry.front_bsd / 2 + redone.effective_geometry.front_tire_height,
      rearRadius: redone.effective_geometry.rear_bsd / 2 + redone.effective_geometry.rear_tire_height,
      bbRadius: redone.effective_geometry.bb_od / 2,
    });
    assert.equal(landmarks.namespace,'http://www.w3.org/2000/svg');
    assert.equal(landmarks.parserErrors,0);
    assert.ok(landmarks.viewBox[2] > 0 && landmarks.viewBox[3] > 0);
    assert.deepEqual(landmarks.bottomBracketXY_mm,[0,0]);
    assert.deepEqual(landmarks.headTopXY_mm,[redone.effective_geometry.reach,-redone.effective_geometry.stack]);
    assert.equal(landmarks.tireCentersXY_mm.length,2);
    assert.ok(Math.abs((landmarks.tireCentersXY_mm[1][0]-landmarks.tireCentersXY_mm[0][0]) - redone.metrics.wheelbase) <= .001);
    const [rear,front] = landmarks.tireCentersXY_mm;
    const [dx,dy] = front.map((value,index) => value - rear[index]);
    const squareSpan = dx*dx + dy*dy;
    const normalize = ([x,y]) => {
      const rx = x - rear[0], ry = y - rear[1];
      return [(rx*dx + ry*dy) / squareSpan, (rx*dy - ry*dx) / squareSpan || 0];
    };
    const normalized = {
      convention: 'Unit axle span with rear hub at origin, forward on X, up on Z. SVG Y points down.',
      rearHub: normalize(rear),
      frontHub: normalize(front),
      bottomBracket: normalize(landmarks.bottomBracketXY_mm),
      headTop: normalize(landmarks.headTopXY_mm),
    };
    assert.deepEqual(normalized.rearHub,[0,0]);
    assert.deepEqual(normalized.frontHub,[1,0]);
    assert.deepEqual(pageErrors,[]);
    await fileViewer.screenshot({path:local('bikecraft-svg-open.png')});

    const report = {
      product: 'BikeCraft Studio', browser: browser.version(), renderer: 'WASM',
      scope: 'BikeCraft operational witness. Compare independently captured BikeCAD Pro evidence before assigning parity.',
      sequence: ['P76 save/reopen', 'P77 edit/undo/redo', 'P69 SVG export'],
      fixture: {preset:'road',name:targetName,overrides:selected,beforeSha256:hash(baseline)},
      P76: {criterion:'Fresh page opens saved JSON; decoded document and geometry match, and resaved bytes are identical',
        saved:geometryWitness(before),reopened:geometryWitness(reopened),byteIdentical:true,
        sha256:hash(baseline),file:'bikecraft-before.json'},
      P77: {criterion:'Commit an edit and invoke project Undo then Redo; full document and derived geometry restored exactly',
        field:editedField,
        baseline:geometryWitness(reopened),edited:geometryWitness(changed),undo:geometryWitness(undone),redo:geometryWitness(redone)},
      P69: {criterion:'Side SVG export is identical to the visible drawing, opens independently and preserves landmarks. SVG coordinate tolerance 0.001 mm.',
        projection:'side',svgSha256:hash(svg),...landmarks,normalized,
        file:'bikecraft-side.svg'},
    };
    await fs.writeFile(local('bikecraft-capture.json'),JSON.stringify(report,null,2)+'\n');
    console.log(JSON.stringify(report));
  } finally {
    await browser.close();
  }
}

capture().catch((error) => { console.error(error); process.exitCode=1; });
