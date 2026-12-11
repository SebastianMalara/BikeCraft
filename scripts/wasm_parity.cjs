#!/usr/bin/env node
/* Compare WASM results in the browser and record measurements. Start the studio first. */
const { chromium } = require('playwright');
const { execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const os = require('os');
const root = path.resolve(__dirname, '..');
const base = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8774';
const python = process.env.BIKECRAFT_PYTHON || 'python3';
function loadCases() {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'bikecraft-wasm-cases-'));
  const file = path.join(directory, 'cases.json');
  try {
    const output = fs.openSync(file, 'w');
    try {
      execFileSync(python, [path.join(__dirname, 'wasm_cases.py')], {cwd:root, stdio:['ignore',output,'inherit']});
    } finally {
      fs.closeSync(output);
    }
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } finally {
    fs.rmSync(directory, {recursive:true,force:true});
  }
}
const cases = loadCases();
const angle = new Set(['head_angle','seat_angle','top_tube_angle','ground_pitch_deg','declared_seat_chord_angle_deg','upper_seat_tangent_angle_deg']);
function compare(a, b, p = []) {
  const where = p.join('.') || '<root>';
  if (typeof b === 'number') {
    const key = [...p].reverse().find(x => typeof x === 'string') || '';
    const tolerance = key.includes('volume') ? 1e-3 : angle.has(key) || key.endsWith('_deg') ? 1e-8 : p.some(k => ['rotation','x_axis','z_axis','steering_axis'].includes(k)) ? 1e-9 : 1e-6;
    if (typeof a !== 'number' || !Number.isFinite(a) || Math.abs(a-b) > tolerance) throw Error(`${where}: ${a} != ${b} (tolerance ${tolerance})`);
  } else if (Array.isArray(b)) {
    if (!Array.isArray(a) || a.length !== b.length) throw Error(`${where}: array mismatch`);
    b.forEach((v,i) => compare(a[i],v,[...p,i]));
  } else if (b !== null && typeof b === 'object') {
    if (!a || typeof a !== 'object' || Array.isArray(a) || Object.keys(a).sort().join('\0') !== Object.keys(b).sort().join('\0')) throw Error(`${where}: object keys mismatch`);
    Object.entries(b).forEach(([k,v]) => compare(a[k],v,[...p,k]));
  } else if (a !== b) throw Error(`${where}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
}
function readBatch(base64) {
  const program = [
    'import hashlib, io, json, sys, zipfile',
    'with zipfile.ZipFile(io.BytesIO(sys.stdin.buffer.read())) as archive:',
    '    if archive.testzip() is not None:',
    '        raise ValueError("Invalid ZIP member checksum")',
    '    files = archive.namelist()',
    '    assert files[-1] == "manifest.json"',
    '    manifest = json.loads(archive.read(files[-1]))',
    '    assert files[:-1] == [row["file"] for row in manifest["files"]]',
    '    hashes = {name: hashlib.sha256(archive.read(name)).hexdigest() for name in files[:-1]}',
    '    print(json.dumps(dict(manifest=manifest, files=files, hashes=hashes)))',
  ].join('\n');
  return JSON.parse(execFileSync(python, ['-c', program], {input:Buffer.from(base64,'base64'), encoding:'utf8'}));
}
function compareResponse(actual, reference, label) {
  if (actual.contract_version !== 1 || actual.engine?.id !== 'rust-wasm' || actual.engine?.version !== reference.engine?.version) throw Error(`${label}: wrong WASM identity`);
  if (actual.ok !== reference.ok || actual.request_id !== reference.request_id) throw Error(`${label}: envelope mismatch`);
  if (reference.ok) { if (actual.errors.length) throw Error(`${label}: unexpected errors`); compare(actual.result, reference.result, [label]); }
  else { if ('result' in actual || !actual.errors.length) throw Error(`${label}: missing error`); compare(actual.errors[0].code, reference.errors[0].code, [label,'error','code']); compare(actual.errors[0].path,reference.errors[0].path,[label,'error','path']); }
}
function comparePythonResponse(actual, fixture) {
  const expected = fixture.python;
  const label = fixture.label + ' Python';
  if (!actual.ok || !expected.ok || fixture.request.operation !== 'assembly.solve') {
    compareResponse(actual, expected, label);
    return;
  }

  // The independent Python reference still uses the legacy feature placement.
  // Compare its shared fields here. The native comparison checks the full WASM result.
  const result = structuredClone(actual.result);
  const omit = (row, keys) => { for (const key of keys) delete row[key]; };
  for (const guide of result.cables?.guides ?? []) {
    omit(guide, ['fitting', 'migrated_placement', 'placement', 'preset', 'tool']);
    if (guide.port_status === 'cad_cut') guide.port_status = 'straight_round_host';
  }
  for (const drilling of result.cables?.drillings ?? []) {
    omit(drilling, ['angle_deg', 'fitting', 'preset', 'tool']);
    if (drilling.port_status === 'cad_cut') drilling.port_status = 'straight_round_host';
  }
  for (const mount of result.accessories?.mounts ?? []) {
    omit(mount, ['bore_mm', 'migrated_placement', 'placement', 'preset', 'tube_hole_mm']);
    for (const boss of mount.bosses) delete boss.placement;
  }
  if (result.drivetrain) delete result.drivetrain.drive_loop;
  const reference = {...expected.result};
  // The sampled surface of a shaped host now comes from the native placement model.
  if (fixture.label === 'accessory-shaped-resolve') {
    delete result.accessories;
    delete reference.accessories;
  }
  compareResponse({...actual, result}, {...expected, result: reference}, label);
}

// Called only after the comparisons have all succeeded. A fixture label is
// evidence for its exercised path, not every input accepted by the operation.
function verifiedCoverage(inventory, cases, result) {
  const core = new Map();
  const legacyNormalization = [];
  cases.cases.forEach((fixture, index) => {
    const {label, request, native, python} = fixture;
    const response = result.responses[index];
    const witness = {
      label, outcome: response.ok ? 'success' : 'rejection',
      compared_with: python ? [native.engine.id, python.engine.id] : [native.engine.id],
    };
    if (!response.ok) {
      const {code, path} = response.errors[0];
      witness.first_error = {code, path};
    }
    if (!core.has(request.operation)) core.set(request.operation, []);
    core.get(request.operation).push(witness);
    const document = request.payload.document;
    if (request.operation === 'document.normalize' && response.ok && document &&
        !('schema_version' in document) && !('assembly_version' in document)) {
      legacyNormalization.push(label);
    }
  });
  const presentation = [
    {operation:'studio.preview', comparison:'SVG structure/text and preview result',
      witnesses:cases.previews.map(({label, view, reference_engine}) => ({label, view, reference_engine}))},
    {operation:'studio.sheet', comparison:'SVG structure/text and result, or first error code/path',
      witnesses:cases.sheets.map(({label}, index) => ({
        label, outcome:result.sheets[index].response.ok ? 'success' : 'rejection',
      }))},
    {operation:'studio.dxf', comparison:'exact export bytes from independently rendered WASM SVG',
      witnesses:cases.dxf.map(({payload}) => ({view:payload.view, language:payload.language ?? null}))},
    {operation:'studio.pdf', comparison:'exact encoder bytes from native SVG sheets', pages:cases.pdf.sheets.length,
      standalone:{comparison:'exact PDF bytes and MediaBox dimensions from independently rendered WASM sheets',
        pages:cases.pdf.standalone.labels.map((label,index) => ({label, page_mm:result.standalonePdf[index]}))}},
    {operation:'studio.raster', comparison:'exact encoder bytes from native SVG input',
      formats:cases.images.map(({settings}) => settings.format),
      standalone:{comparison:'exact image bytes and decoded pixel dimensions from independently rendered WASM drawings',
        witnesses:cases.images.map(({label,settings},index) => ({
          label, format:settings.format, source:settings.size.kind, dimensions_px:result.standaloneImages[index],
        }))}},
    ...['construction', 'construction_fields', 'calibrate_photo'].map(operation => ({
      operation:`studio.${operation}`, comparison:'result values', cases:1,
    })),
    {operation:'studio.compare', comparison:'SVG structure/text and result values', cases:1},
    ...[['morph', 'animation'], ['steering_animation', 'steering_animation'], ['rider_animation', 'rider_animation']]
      .map(([operation, fixture]) => ({
        operation:`studio.${operation}`, comparison:'all SVG frames and result values',
        frames:cases[fixture].native.result.frames.length,
      })),
    ...['morph', 'steering', 'rider'].map(operation => ({
      operation:`studio.${operation}_gif`, comparison:'exact encoder bytes from WASM frames', cases:1,
    })),
    {operation:'studio.batch', comparison:'ZIP member order and bytes; manifest values from independently rendered WASM sheets',
      witnesses:cases.batches.map(({format, pages}) => ({format, pages:pages.length, outcome:'success'})),
      rejection:'empty archive rejected by native batch and WASM encoder'},
  ];
  return {
    core: [...core].sort(([left], [right]) => left.localeCompare(right)).map(([operation, witnesses]) => ({
      operation, witnesses,
    })),
    presentation,
    host_compatibility: inventory.operations.filter(row => row.boundary === 'host-compatibility').map(row => ({
      operation:row.id, status:'not_compared', proof_suite:row.proof_suite ?? inventory.proof_suite,
    })),
    project_compatibility: {
      legacy_normalize_witnesses:legacyNormalization,
      legacy_road_workflows:cases.cases.filter(({label}) => ['legacy-road-solve','legacy-road-edit','legacy-road-miter-pdf'].includes(label))
        .map(({label,request,python}) => ({label, operation:request.operation,
          compared_with:python ? ['rust-native','python-reference'] : ['rust-native']})),
      host_imported_project_workflows:cases.cases.filter(({label}) =>
        /^(bcad|csv)-(frame|normalize|edit|miter-pdf)$/.test(label))
        .map(({label,request,python}) => ({label, operation:request.operation,
          compared_with:python ? ['rust-native','python-reference'] : ['rust-native']})),
      browser_reopen:'not_exercised',
    },
  };
}

async function main() {
  const browser = await chromium.launch({headless:true, ...(process.env.BIKECRAFT_BROWSER_CHANNEL ? {channel:process.env.BIKECRAFT_BROWSER_CHANNEL} : {})});
  try {
    const page = await browser.newPage({locale: 'it-IT'});
    const transfers = {};
    const assetSha256 = {};
    const pendingTransfers = [];
    page.on('response', response => {
      const url = new URL(response.url());
      if (url.pathname === '/wasm/bikecraft_wasm.js' || url.pathname === '/wasm/bikecraft_wasm_bg.wasm') {
        pendingTransfers.push(response.body().then(body => { transfers[url.pathname] = body.length; assetSha256[url.pathname] = crypto.createHash('sha256').update(body).digest('hex'); }));
      }
    });
    // Keep the page on the studio origin without allowing its UI worker to prewarm the module.
    await page.route('**/studio.js', route => route.abort());
    await page.goto(base, {waitUntil:'domcontentloaded'});
    // Domain responses are compared in Node. Sending their native and Python
    // copies to Chromium only inflates the DevTools payload.
    const browserCases = {
      ...cases,
      cases: cases.cases.map(({label, request}) => ({label, request})),
      previews: cases.previews.map(({label, document, view, reference}) =>
        ({label, document, view, reference: {svg:reference.svg, native_svg:reference.native_svg}})),
      sheets: cases.sheets.map(({payload, native}) =>
        ({payload, native: native.ok ? {ok:true, result:{svg:native.result.svg}} : {ok:false}})),
      entry_errors: cases.entry_errors.map(({label, entry, payload}) => ({label, entry, payload})),
    };
    const result = await page.evaluate(async ({cases}) => {
      const start = performance.now();
      const module = await import('/wasm/bikecraft_wasm.js');
      const exports = await module.default();
      if (!(exports.memory instanceof WebAssembly.Memory)) throw Error('Module did not expose WebAssembly linear memory');
      const engine = new module.Engine(JSON.stringify(cases.resources));
      const startup_ms = performance.now() - start;
      const capabilities = JSON.parse(engine.capabilities());
      if (capabilities.engine?.id !== 'rust-wasm' || capabilities.contract_version !== 1 || capabilities.preview?.version !== 1 || capabilities.preview?.sheet !== 1 || capabilities.preview?.construction !== 1 || capabilities.preview?.comparison !== 1 || capabilities.preview?.morph !== 1 || capabilities.preview?.steering_animation !== 1 || capabilities.preview?.rider_animation !== 1) throw Error('Invalid WASM capabilities');
      const responses = cases.cases.map(c => JSON.parse(engine.execute(JSON.stringify(c.request))));
      const entryErrors = cases.entry_errors.map(c => {
        if (c.entry === 'preview') return JSON.parse(engine.preview(JSON.stringify(c.payload.document), c.payload.view));
        if (c.entry === 'sheet') return JSON.parse(engine.sheet(JSON.stringify(c.payload)));
        if (c.entry === 'dxf') return JSON.parse(engine.dxf_source(JSON.stringify(c.payload)));
        throw Error(`Unknown entry point ${c.entry}`);
      });
      const previews = cases.previews.map(c => JSON.parse(engine.preview(JSON.stringify(c.document), c.view)));
      function svgEqual(actual, expected) {
        const parser = new DOMParser();
        const a = parser.parseFromString(actual, 'image/svg+xml');
        const b = parser.parseFromString(expected, 'image/svg+xml');
        if (a.querySelector('parsererror') || b.querySelector('parsererror')) throw Error('Invalid SVG XML');
        const number = /[-+]?(?:\d*\.\d+|\d+\.?\d*)(?:[eE][-+]?\d+)?/g;
        function attr(x,y,label) {
          if (x === y) return;
          const xn=x.match(number) || [], yn=y.match(number) || [];
          if (!xn.length || xn.length !== yn.length || x.replace(number,'#') !== y.replace(number,'#')) throw Error(`${label}: ${x} != ${y}`);
          for (let i=0;i<xn.length;i++) if (Math.abs(Number(xn[i])-Number(yn[i])) > 0.0011) throw Error(`${label}: ${x} != ${y}`);
        }
        function walk(x,y) {
          if (x.nodeType !== y.nodeType || x.nodeName !== y.nodeName) throw Error(`SVG node mismatch ${x.nodeName} ${y.nodeName}`);
          if (x.nodeType === Node.TEXT_NODE) { if (x.nodeValue !== y.nodeValue) throw Error(`SVG text mismatch ${x.nodeValue} ${y.nodeValue}`); return; }
          if (x.nodeType !== Node.ELEMENT_NODE) return;
          const names=[...x.attributes].map(z=>z.name).sort(), other=[...y.attributes].map(z=>z.name).sort();
          if (names.join('\0') !== other.join('\0')) throw Error(`SVG attributes differ on ${x.nodeName}`);
          for (const name of names) attr(x.getAttribute(name),y.getAttribute(name),`${x.nodeName}@${name}`);
          if (x.childNodes.length !== y.childNodes.length) throw Error(`SVG children differ on ${x.nodeName}`);
          for (let i=0;i<x.childNodes.length;i++) walk(x.childNodes[i],y.childNodes[i]);
        }
        walk(a.documentElement,b.documentElement);
      }
      const svgErrors = previews.map((preview, index) => {
        if (!preview.ok) return JSON.stringify(preview.errors);
        try {
          const reference = cases.previews[index].reference;
          if (reference.native_svg) svgEqual(preview.result.svg, reference.native_svg);
          const projection = reference.native_svg
            ? preview.result.svg.replace(/<polyline data-tube-centerline=""[^>]*\/>/g, '')
            : preview.result.svg;
          svgEqual(projection, reference.svg);
          return null;
        } catch (error) {
          return String(error);
        } finally {
          // The browser has compared SVG structure. Node needs only the metadata.
          delete preview.result.svg;
        }
      });
      const sheets = cases.sheets.map(c => {
        const response = JSON.parse(engine.sheet(JSON.stringify(c.payload)));
        let svgError;
        if (response.ok && c.native.ok) {
          try { svgEqual(response.result.svg, c.native.result.svg); }
          catch (e) { svgError = String(e); }
          delete response.result.svg;
        }
        return {response,svgError};
      });
      const pdfModule = await import('/wasm/bikecraft_sheet_pdf.js');
      await pdfModule.default();
      for (const fixture of cases.dxf) {
        const source = JSON.parse(engine.dxf_source(JSON.stringify(fixture.payload)));
        if (!source.ok) throw Error(JSON.stringify(source.errors));
        const {svg,view,revision} = source.result;
        const dxf = new TextDecoder().decode(pdfModule.encode_dxf(svg,view,revision));
        if (dxf !== fixture.native.dxf) throw Error('Native/WASM DXF bytes differ for ' + view);
      }
      function exactExport(bytes, base64, label) {
        const reference = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
        if (bytes.length !== reference.length || !bytes.every((byte,i) => byte === reference[i])) {
          throw Error('Native/WASM export bytes differ for ' + label);
        }
      }
      function renderSheet(payload) {
        const rendered = JSON.parse(engine.sheet(JSON.stringify(payload)));
        if (!rendered.ok) throw Error(JSON.stringify(rendered.errors));
        return rendered.result;
      }
      exactExport(pdfModule.encode_pdf(JSON.stringify(cases.pdf.sheets)), cases.pdf.base64, 'PDF encoder');
      const standalonePages = cases.pdf.standalone.pages.map(payload => {
        const {svg, sheet} = renderSheet(payload);
        return {svg, page_mm:sheet.page_mm};
      });
      const standaloneBytes = pdfModule.encode_pdf(JSON.stringify(standalonePages));
      exactExport(standaloneBytes, cases.pdf.standalone.base64, 'standalone PDF');
      const pdfText = new TextDecoder('latin1').decode(standaloneBytes);
      const standalonePdf = [...pdfText.matchAll(/\/MediaBox\s*\[\s*0\s+0\s+([\d.]+)\s+([\d.]+)\s*\]/g)]
        .map(([, width, height]) => [width, height].map(points => Number(points) * 25.4 / 72));
      if (standalonePdf.length !== cases.pdf.standalone.page_mm.length ||
          standalonePdf.some((page,index) => page.some((mm,axis) =>
            Math.abs(mm - cases.pdf.standalone.page_mm[index][axis]) > 0.001))) {
        throw Error('Standalone PDF page count or physical dimensions differ');
      }
      const batches = cases.batches.map(fixture => {
        const entries = fixture.pages.map(({label, ...payload}) => {
          const {svg, sheet} = renderSheet(payload);
          return {label, svg, sheet};
        });
        const bytes = pdfModule.encode_batch(JSON.stringify(entries), fixture.format);
        return btoa(Array.from(bytes, byte => String.fromCharCode(byte)).join(''));
      });
      let emptyBatchRejected = false;
      try { pdfModule.encode_batch('[]', 'svg'); } catch { emptyBatchRejected = true; }
      if (!emptyBatchRejected) throw Error('WASM accepted an empty batch');
      const standaloneImages = [];
      for (const {label, drawing, svg, settings, base64, content_type, dimensions_px} of cases.images) {
        exactExport(pdfModule.encode_raster(svg, JSON.stringify(settings)), base64, label + ' encoder');
        let rendered, size;
        if (settings.size.kind === 'paper') {
          rendered = renderSheet(drawing);
          size = {...settings.size, page_mm:rendered.sheet.page_mm};
        } else {
          const preview = JSON.parse(engine.preview(JSON.stringify(drawing.document), drawing.view));
          if (!preview.ok) throw Error(JSON.stringify(preview.errors));
          rendered = preview.result;
          size = settings.size;
        }
        const bytes = pdfModule.encode_raster(rendered.svg, JSON.stringify({format:settings.format,size}));
        exactExport(bytes, base64, label + ' standalone raster');
        const image = await createImageBitmap(new Blob([bytes], {type:content_type}));
        const pixels = [image.width, image.height];
        image.close();
        if (pixels.some((value,index) => value !== dimensions_px[index])) {
          throw Error('Native/WASM decoded image dimensions differ for ' + label);
        }
        standaloneImages.push(pixels);
      }
      const construction = JSON.parse(engine.construction(JSON.stringify(cases.construction.payload)));
      const constructionFields = JSON.parse(engine.construction_fields());
      const comparison = JSON.parse(engine.compare(JSON.stringify(cases.comparison.payload)));
      const calibration = JSON.parse(engine.calibrate_photo(JSON.stringify(cases.calibration.payload)));
      for (const key of ['', 'current', 'reference']) {
        const actual = key ? comparison.result[key] : comparison.result;
        const expected = key ? cases.comparison.native.result[key] : cases.comparison.native.result;
        svgEqual(actual.svg,expected.svg);
        delete actual.svg;
      }
      const morph = JSON.parse(engine.morph(JSON.stringify(cases.animation.payload)));
      if (!morph.ok) throw Error(JSON.stringify(morph.errors));
      const compareFrames = (actual, expected, label) => {
        if (!Array.isArray(actual) || actual.length !== expected.length) {
          throw Error(`Native/WASM frame count differs for ${label}`);
        }
        actual.forEach((frame, index) => svgEqual(frame, expected[index]));
      };
      compareFrames(morph.result.frames, cases.animation.native.result.frames, 'morph');
      const gif = pdfModule.encode_gif(JSON.stringify(morph.result.frames),JSON.stringify(cases.animation.settings));
      const nativeGif = Uint8Array.from(atob(cases.animation.base64),c=>c.charCodeAt(0));
      if (gif.length !== nativeGif.length || !gif.every((byte,index)=>byte===nativeGif[index])) {
        throw Error('Native/WASM GIF bytes differ');
      }
      delete morph.result.frames;
      const checkAnimation = name => {
        const fixture = cases[name];
        const rendered = JSON.parse(engine[name](JSON.stringify(fixture.payload)));
        if (!rendered.ok) throw Error(JSON.stringify(rendered.errors));
        compareFrames(rendered.result.frames, fixture.native.result.frames, name);
        const gif = pdfModule.encode_gif(JSON.stringify(rendered.result.frames),JSON.stringify(fixture.settings));
        const nativeGif = Uint8Array.from(atob(fixture.base64),c=>c.charCodeAt(0));
        if (gif.length !== nativeGif.length || !gif.every((byte,index)=>byte===nativeGif[index])) {
          throw Error(`Native/WASM GIF bytes differ for ${name}`);
        }
        delete rendered.result.frames;
        return rendered;
      };
      const steeringAnimation = checkAnimation("steering_animation");
      const riderAnimation = checkAnimation("rider_animation");
      const fixture = cases.cases.find(c => c.label === 'road');
      const previewCase = cases.previews.find(c => c.label === 'road-side');
      const req = fixture.request, doc = previewCase.document;
      const solve = () => { const r=JSON.parse(engine.execute(JSON.stringify(req))); if (!r.ok) throw Error(JSON.stringify(r.errors)); };
      const render = () => { const r=JSON.parse(engine.preview(JSON.stringify(doc),'side')); if (!r.ok) throw Error(JSON.stringify(r.errors)); };
      for (let i=0;i<10;i++) { solve(); render(); }
      const samples = {solve:[], preview:[]};
      for (let i=0;i<100;i++) for (const [name,fn] of [['solve',solve],['preview',render]]) { const t=performance.now(); fn(); samples[name].push(performance.now()-t); }
      return {startup_ms, capabilities, responses, entryErrors, previews, svgErrors, sheets, batches, standalonePdf, standaloneImages, construction, constructionFields, comparison, calibration, morph, steeringAnimation, riderAnimation, samples, linear_memory_bytes:exports.memory.buffer.byteLength};
    }, {cases:browserCases});
    for (let i=0;i<cases.cases.length;i++) {
      const c=cases.cases[i];
      if (c.python) {
        if (c.python.engine?.id !== 'python-reference') throw Error(`${c.label}: wrong Python reference identity`);
        comparePythonResponse(result.responses[i], c);
      }
      if (c.native.engine?.id !== 'rust-native') throw Error(`${c.label}: wrong native reference identity`);
      compareResponse(result.responses[i],c.native,c.label+' native');
    }
    for (let i=0;i<cases.entry_errors.length;i++) {
      const c=cases.entry_errors[i], actual=result.entryErrors[i], expected=c.native;
      if (actual.ok || expected.ok) throw Error(`${c.label}: expected a validation rejection`);
      const a=actual.errors[0], e=expected.errors[0];
      if (a.code !== e.code || a.path !== e.path || a.message !== e.message) {
        throw Error(`${c.label}: native/WASM error differs: ${JSON.stringify(a)} != ${JSON.stringify(e)}`);
      }
    }
    for (let i=0;i<cases.previews.length;i++) {
      const c=cases.previews[i], r=result.previews[i]; if (result.svgErrors[i]) throw Error(`${c.label}: ${result.svgErrors[i]}`);
      if (!r.ok || r.engine?.id !== 'rust-wasm' || r.contract_version !== 1) throw Error(`${c.label}: invalid preview envelope`);
      const actual={...r.result}, expected={...c.reference}; delete expected.svg; delete expected.native_svg;
      compare(actual,expected,[c.label]);
    }
    for (let i=0;i<cases.sheets.length;i++) {
      const c=cases.sheets[i], actual=result.sheets[i], expected=structuredClone(c.native);
      if (expected.ok) delete expected.result.svg;
      if (actual.svgError) throw Error(`${c.label}: ${actual.svgError}`);
      compareResponse({...actual.response, request_id:actual.response.request_id ?? null},expected,c.label);
    }
    cases.batches.forEach((fixture, index) => {
      compare(readBatch(result.batches[index]), readBatch(fixture.base64), ['studio.batch',fixture.format]);
    });
    compareResponse({...result.construction, request_id:null},cases.construction.native,'construction');
    compare(result.constructionFields.result,cases.construction.catalog,['construction-catalog']);
    const expectedComparison = structuredClone(cases.comparison.native);
    delete expectedComparison.result.svg;
    delete expectedComparison.result.current.svg;
    delete expectedComparison.result.reference.svg;
    compareResponse({...result.comparison, request_id:null},expectedComparison,'comparison');
    compareResponse({...result.calibration, request_id:null},cases.calibration.native,'calibration');
    const expectedMorph = structuredClone(cases.animation.native);
    delete expectedMorph.result.frames;
    compareResponse({...result.morph, request_id:null},expectedMorph,'morph');
    const expectedSteering = structuredClone(cases.steering_animation.native);
    delete expectedSteering.result.frames;
    compareResponse({...result.steeringAnimation, request_id:null},expectedSteering,'steering-animation');
    const expectedRider = structuredClone(cases.rider_animation.native);
    delete expectedRider.result.frames;
    compareResponse({...result.riderAnimation, request_id:null},expectedRider,'rider-animation');
    await Promise.all(pendingTransfers);
    if (!transfers['/wasm/bikecraft_wasm.js'] || !transfers['/wasm/bikecraft_wasm_bg.wasm']) throw Error('WASM module and glue downloads were not observed');
    const p95 = samples => [...samples].sort((a,b)=>a-b)[Math.ceil(samples.length*.95)-1];
    const inventory = JSON.parse(fs.readFileSync(path.join(root, 'docs/specs/core-operations-v1.json'), 'utf8'));
    const expectedOperations = inventory.operations.filter((row) => row.boundary === 'core-target').map((row) => row.id).sort();
    const operations = [...new Set(cases.cases.map(c=>c.request.operation))].sort();
    if (operations.join('\0') !== expectedOperations.join('\0')) throw Error('Domain operation coverage is incomplete');
    const git = (...args) => execFileSync('git', args, {cwd:root, encoding:'utf8'}).trim();
    const report = {version:1, browser:browser.version(), url:base, cases:cases.cases.length, previews:cases.previews.length,sheets:cases.sheets.length,pdf_pages:cases.pdf.sheets.length,raster_images:cases.images.length,construction_rows:result.construction.result.rows.length,
      revision:{head:git('rev-parse','HEAD'), dirty:!!git('status','--porcelain')},
      environment:{platform:os.platform(), os_release:os.release(), architecture:os.arch(), logical_cpus:os.cpus().length, node:process.version, playwright:require('playwright/package.json').version},
      asset_sha256:assetSha256,
      case_labels:cases.cases.map(c=>c.label), preview_labels:cases.previews.map(c=>c.label),
      cases_sha256:crypto.createHash('sha256').update(JSON.stringify(cases.cases.map(c=>c.request))).digest('hex'),
      operations, coverage:verifiedCoverage(inventory, cases, result), startup_ms:result.startup_ms,
      warm_solve_p95_ms:p95(result.samples.solve), warm_preview_p95_ms:p95(result.samples.preview),
      linear_memory_bytes:result.linear_memory_bytes, downloaded_response_body_bytes:transfers, warm_samples_ms:result.samples,
      methodology:'Fresh browser context; timed module import, WASM initialization and Engine construction; 10 warmups and 100 calls each including JSON serialization/parsing; decoded response body bytes; linear memory only; no browser layout, paint or total process memory.'};
    const output=path.join(root,'build/wasm/parity-report.json'); fs.mkdirSync(path.dirname(output),{recursive:true}); fs.writeFileSync(output,JSON.stringify(report,null,2)+'\n'); console.log(`WASM parity passed: ${report.cases} cases, ${report.previews} previews; report: ${output}`);
  } finally { await browser.close(); }
}
main().catch(error=>{console.error(error); process.exitCode=1;});
