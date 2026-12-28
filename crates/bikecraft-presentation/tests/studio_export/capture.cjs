#!/usr/bin/env node
// Captures Studio's exported drawing SVGs, the document copies its DXF and sheet
// requests carry, and the screen measurements the Rust port needs (the SVG
// element's size and matrix, label text widths and text boxes), for
// `tests/export_variant.rs`.
//
// Usage (Playwright in NODE_PATH, a static bundle of the retired web Studio, the
// last one being release v1.6.1):
//   node capture.cjs <bundle-dir | served-url> [out-dir]
//
// A bundle is served with its own serve-static.mjs on a free port; a URL is used
// as it is. The example documents are read from this checkout: record its
// revision with the fixtures. Every case opens a fresh page at 1650 × 962 CSS px,
// loads one example, applies one settings set and saves the SVG the export
// dialog downloads.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const net = require("node:net");
const {spawn} = require("node:child_process");
const {createHash} = require("node:crypto");
const {chromium} = require("playwright");

const root = path.resolve(__dirname, "../../../..");
const source = process.argv[2];
assert.ok(source, "give the old bundle's folder or the URL that serves it");
const out = path.resolve(process.argv[3] ?? path.join(__dirname, "fixtures"));
const examples = {
  gravel: "tests/fixtures/core_contract/v1/gravel.json",
  albarda: "examples/albarda-custom-m.json",
  mixte: "examples/mixte-mounted-assembly-study.json",
};
const preferences = language => ({preferences_version:1, start_view:"side", ui_language:language, canvas_grid:true,
  large_text:false, paper:"a4", orientation:"landscape", units:"mm", sheet_grid:false, font:"sans", language, dpi:150});
// "default": Studio's first start (Italian, every reading, every part, centerlines, grid).
// "all-on": the same switched on explicitly, in English. "all-off": no readings,
// no centerlines, no grid preference, every part hidden.
const settings = {
  default: {language:"it", grid:true, readings:true, centerlines:true, hideParts:false},
  "all-on": {language:"en", grid:true, readings:true, centerlines:true, hideParts:false},
  "all-off": {language:"en", grid:false, readings:false, centerlines:false, hideParts:true},
};
// One more case: lanes moved through the document's dimension layout, two
// readings switched off, German; then "Reset layout".
const extra = {
  "gravel-layout": {example:"gravel", language:"de", grid:true, readings:true, centerlines:false, hideParts:false,
    hiddenReadings:["trail", "top_tube"], layout:{stack:3, wheelbase:-2, seat_angle:1, head_angle:-1, fork_length:20, reach:-20}},
};

function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.listen(0, "127.0.0.1", () => {
      const {port} = server.address();
      server.close(() => resolve(port));
    });
    server.on("error", reject);
  });
}

async function serve() {
  if (/^https?:\/\//.test(source)) return {url:new URL("./", source).href};
  const bundle = path.resolve(source);
  const port = await freePort();
  const child = spawn(process.execPath, [path.join(bundle, "serve-static.mjs"), "--root", bundle, "--port", String(port)],
    {stdio:["ignore", "pipe", "inherit"]});
  await new Promise((resolve, reject) => {
    child.stdout.on("data", data => { if (String(data).includes(String(port))) resolve(); });
    child.on("exit", code => reject(new Error("static host exited " + code)));
    setTimeout(resolve, 3000);
  });
  return {url:`http://127.0.0.1:${port}/`, child};
}

// Long attribute values are untouched core geometry (tessellated stays): the
// fixture keeps their SHA-256 instead, and the test digests its own the same way.
const digestLong = svg => svg.replace(/="([^"]{1024,})"/g,
  (_, value) => `="#sha256:${createHash("sha256").update(value).digest("hex")}"`);

async function downloaded(page, locator) {
  const [file] = await Promise.all([page.waitForEvent("download"), locator.click()]);
  return fs.readFile(await file.path());
}

// The label strings Studio may draw, measured as drawStandards measures them.
function measure() {
  const scene = window.__lastPreview;
  const g = scene.ground_controls, spec = scene.effective_geometry, metrics = scene.metrics;
  const values = {
    wheelbase:metrics.wheelbase, stack:g.stack, reach:g.reach, bb_drop:g.bb_drop, front_center:g.front_center,
    chainstay:spec.chainstay, effective_top_tube:g.effective_top_tube,
    top_tube:scene.editable_parts?.top_tube?.side?.length, seat_length:spec.seat_length,
    head_length:spec.head_length, lower_headset_stack:spec.lower_headset_stack, fork_length:spec.fork_length,
    fork_offset:spec.fork_offset, trail:metrics.trail_mm, seat_angle:g.seat_angle, head_angle:g.head_angle,
  };
  const codes = {effective_top_tube:"ETT", top_tube:"TT", stack:"Stack", reach:"Reach", seat_length:"ST",
    head_length:"HT", lower_headset_stack:"LHS", fork_length:"A-C", fork_offset:"Rake", bb_drop:"BBD",
    chainstay:"CS", wheelbase:"WB", front_center:"FC", trail:"Trail", seat_angle:"SA", head_angle:"HA"};
  const language = document.documentElement.lang;
  const format = new Intl.NumberFormat(language, {useGrouping:false, minimumFractionDigits:0, maximumFractionDigits:1});
  const large = document.documentElement.dataset.largeText === "true";
  const context = document.createElement("canvas").getContext("2d");
  context.font = `600 ${large ? 15 : 12}px system-ui`;
  const widths = {};
  for (const [id, value] of Object.entries(values)) {
    if (!Number.isFinite(value)) continue;
    const label = codes[id] + " " + format.format(value) + (id.endsWith("_angle") ? "°" : "");
    widths[label] = context.measureText(label).width;
  }
  const svg = document.querySelector("#drawing svg");
  const matrix = svg.getScreenCTM();
  const canvas = svg.getBoundingClientRect();
  const local = r => ({left:r.left - canvas.left, top:r.top - canvas.top, right:r.right - canvas.left, bottom:r.bottom - canvas.top});
  const texts = [...svg.querySelectorAll("[data-annotation] text, [data-view-part=dimensions] text")]
    .filter(el => el.getClientRects().length)
    .map(el => ({text:el.textContent, x:el.getAttribute("x"), y:el.getAttribute("y"), ...local(el.getBoundingClientRect())}));
  const blockers = [...svg.querySelectorAll("[data-studio-shade], [data-drag], [data-annotation] text, [data-view-part=dimensions] text, [data-special-part=load-envelope]")]
    .filter(el => el.getClientRects().length)
    .map(el => ({tag:el.tagName, ...local(el.getBoundingClientRect())}));
  return {
    language, large_text:large, narrow:matchMedia("(max-width: 600px), (pointer: coarse) and (max-height: 600px)").matches,
    width:canvas.width, height:canvas.height, matrix:[matrix.a, matrix.e - canvas.left, matrix.f - canvas.top],
    view_box:svg.getAttribute("viewBox"), widths, texts, blockers,
    grid:document.querySelector("#drawing").dataset.grid,
  };
}

async function capture(browser, url, example, name, setup) {
  const page = await browser.newPage({viewport:{width:1650, height:962}, locale:setup.language === "it" ? "it-IT" : "en-GB"});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.on("dialog", dialog => dialog.accept());
  page.setDefaultTimeout(60000);
  await page.addInitScript(([prefs, centerlines]) => {
    localStorage.setItem("bikecraft:preferences:v1", JSON.stringify(prefs));
    localStorage.setItem("bikecraft.drawing.centerlines", centerlines ? "on" : "off");
    window.__previewSequence = 0;
    document.addEventListener("bikecraft:preview", ({detail}) => {
      window.__lastPreview = detail;
      window.__previewSequence++;
    });
    window.__requests = [];
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      postMessage(packet, ...options) {
        const operation = packet.payload?.operation;
        if (operation === "studio.dxf" || operation === "studio.sheet") {
          window.__requests.push({operation, payload:structuredClone(packet.payload.payload)});
        }
        super.postMessage(packet, ...options);
      }
    };
  }, [{...preferences(setup.language), canvas_grid:setup.grid}, setup.centerlines]);
  await page.goto(url);
  await page.locator("#save:enabled").waitFor();
  const notice = page.locator("#static-demo-banner button");
  if (await notice.isVisible()) await notice.click();
  const before = await page.evaluate(() => window.__previewSequence);
  let source = path.join(root, examples[example]);
  if (setup.layout) {
    const project = JSON.parse(await fs.readFile(source, "utf8"));
    (project.frame ?? project).dimension_layout = setup.layout;
    source = path.join(require("node:os").tmpdir(), `c4-${example}-layout.json`);
    await fs.writeFile(source, JSON.stringify(project));
  }
  await page.locator("#file").setInputFiles(source);
  await page.waitForFunction(count => window.__previewSequence > count, before);
  await page.locator("#save:enabled").waitFor();
  await page.waitForTimeout(300);

  const parts = [];
  await page.locator("#drawing-parts > summary").click();
  if (!setup.readings) await page.locator("#drawing-standard-dimensions").setChecked(false);
  if (setup.hideParts) {
    for (const label of await page.locator("#drawing-parts label[data-l10n]:not([hidden])").all()) {
      const key = await label.getAttribute("data-l10n");
      const input = label.locator("input");
      if (!await input.count() || await input.isDisabled()) continue;
      await input.setChecked(false);
      parts.push(key === "rider.title" ? "rider" : key.replace("drawingLayers.part.", ""));
    }
  }
  if (setup.hiddenReadings) {
    await page.locator("#open-drawing-settings").click();
    for (const id of setup.hiddenReadings) await page.locator(`[data-standard-dimension-option="${id}"]`).setChecked(false);
    await page.locator("#drawing-settings button[type=submit]").click();
  }
  await page.locator("#drawing-parts > summary").click();
  await page.waitForTimeout(300);
  const document = await page.evaluate(() => window.__lastPreview.document);
  // The tube shades as the browser paints them (sRGB of the computed colour).
  const shades = await page.evaluate(() => {
    const context = document.createElement("canvas").getContext("2d", {willReadFrequently:true});
    return [...document.querySelectorAll("#drawing svg [data-studio-shade]")].map(shape => {
      const mode = shape.dataset.studioShade;
      context.clearRect(0, 0, 1, 1);
      context.fillStyle = getComputedStyle(shape)[mode];
      context.fillRect(0, 0, 1, 1);
      const [r, g, b] = context.getImageData(0, 0, 1, 1).data;
      return {mode, css:shape.style.getPropertyValue("--tube-shade"), rgb:[r, g, b]};
    });
  });
  const screen = await page.evaluate(measure);
  const live = await page.evaluate(() => document.querySelector("#drawing svg").outerHTML);

  const dialog = page.locator("#drawing-export-dialog");
  await page.locator("#open-drawing-export").click();
  await dialog.waitFor();
  const standard = await dialog.locator("#export-standard").isChecked();
  const svg = (await downloaded(page, dialog.locator("#export-svg"))).toString();
  await dialog.locator("#drawing-export-dxf > summary").click();
  const dxf = await downloaded(page, dialog.locator("#export-dxf"));
  await dialog.locator("#drawing-export-close").click();
  await page.locator("#open-sheet").click();
  await page.locator("#sheet-calculate").click();
  await page.waitForFunction(() => window.__requests.some(r => r.operation === "studio.sheet"));
  const requests = await page.evaluate(() => window.__requests);
  let reset;
  if (setup.layout) {
    await page.locator("#sheet-dialog").evaluate(dialog => dialog.close());
    await page.locator("#drawing-parts > summary").click();
    await page.locator("#open-drawing-settings").click();
    const count = await page.evaluate(() => window.__previewSequence);
    await page.locator("#reset-dimension-layout").click();
    await page.waitForFunction(before => window.__previewSequence > before, count);
    reset = await page.evaluate(() => window.__lastPreview.document);
  }
  assert.deepEqual(errors, []);

  const dir = path.join(out, `${example}-${name}`);
  await fs.mkdir(dir, {recursive:true});
  const json = value => JSON.stringify(value, null, 1) + "\n";
  await fs.writeFile(path.join(dir, "document.json"), json(document));
  await fs.writeFile(path.join(dir, "studio.svg"), digestLong(svg));
  if (process.env.CAPTURE_LIVE) await fs.writeFile(path.join(dir, "live.svg"), live);
  const dxfRequest = requests.find(r => r.operation === "studio.dxf");
  const sheetRequest = requests.find(r => r.operation === "studio.sheet");
  await fs.writeFile(path.join(dir, "case.json"), json({
    example:examples[example], settings:name, ...setup, hidden_parts:parts, standard_export:standard, screen,
    dxf_sha256:createHash("sha256").update(dxf).digest("hex"), dxf_bytes:dxf.length, dxf_view:dxfRequest.payload.view, dxf_language:dxfRequest.payload.language,
    dxf_document:dxfRequest.payload.document, sheet_document:sheetRequest.payload.document,
    sheet_centerlines:sheetRequest.payload.centerlines, shades, reset_document:reset,
  }));
  console.log(`captured ${example}-${name}: ${svg.length} bytes (${digestLong(svg).length} stored), standard ${standard}`);
  await page.close();
}

(async () => {
  const {url, child} = await serve();
  const browser = await chromium.launch();
  try {
    const only = process.env.CAPTURE_ONLY;
    for (const example of Object.keys(examples)) {
      for (const [name, setup] of Object.entries(settings)) {
        if (only && only !== `${example}-${name}`) continue;
        await capture(browser, url, example, name, setup);
      }
    }
    for (const [name, setup] of Object.entries(extra)) {
      if (only && only !== name) continue;
      await capture(browser, url, setup.example, name.slice(setup.example.length + 1), setup);
    }
  } finally {
    await browser.close();
    child?.kill();
  }
})().catch(error => {
  console.error(error);
  process.exit(1);
});
