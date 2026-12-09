const libraryOperations = ["component.library", "component.validate", "component.validate_library", "component.extract", "component.apply", "component.inspect"];
const readOnlyOperations = [...libraryOperations, "drivetrain.picker", "drivetrain.lab.analyze", "drivetrain.lab.export", "import.bikegeocalc", "project.use_variant", "project.steering", "project.cable_steering", "project.boss_access", "project.frame_bag_template", "project.fork_travel", "project.fork_steering_envelope", "project.lean", "project.crank_sweep", "project.special_frame.catalog", "project.special_frame.resolve", "project.uci", "project.fit", "project.rider", "project.bakfiets", "project.longtail", "project.tandem", "project.power_unit", "project.template.extract", "frame.miter", "frame.miter_cnc", "frame.workshop", "frame.connectivity"];
const operations = ["project.drivetrain_lab.save", "component.catalog_apply", "project.special_frame.apply", "project.longtail.apply", "project.new", "project.geometry", "project.annotations", "project.appearance", "project.evidence", "project.template.apply", "project.rear_triangle", "assembly.front_end", "assembly.seating", "assembly.drivetrain", "assembly.brakes", "assembly.accessories", "assembly.fenders", "assembly.pump", "assembly.rack", "assembly.cables", "assembly.cargo", "assembly.mass_properties", ...readOnlyOperations];
const generators = ["geometry", "tubes", "wheels", "front_end", "seating", "drivetrain", "brakes", "accessories", "fenders", "pump", "rack", "cables", "cargo", "mass_properties", "component_library"];
const views = ["side", "top", "seat_plan", "cockpit"];
const contractVersion = 1;
const engineId = "rust-wasm";
let engine;
let expected;
let exportModule;
let exportLoadAttempt = 0;

class InputError extends Error {
  constructor(message, details, messageId) {
    super(message);
    this.details = details;
    this.messageId = messageId;
  }
}
class StartupError extends Error {
  constructor(message, messageId) { super(message); this.messageId = messageId; }
}

function matchesEngine(envelope) {
  return envelope.contract_version === contractVersion &&
    envelope.engine?.id === engineId && envelope.engine?.version === expected.engine_version;
}

async function initialize({core, core_resources_json, core_resources_sha256}) {
  expected = core;
  if (expected?.contract_version !== contractVersion) {
    throw new StartupError("La versione del motore di calcolo è incompatibile.", "core.incompatible");
  }
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(core_resources_json));
  const sha256 = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  if (sha256 !== core_resources_sha256) throw new StartupError("Il catalogo dei tubi non corrisponde alla sua impronta.", "core.catalogMismatch");
  const {default: init, Engine} = await import("/wasm/bikecraft_wasm.js");
  await init();
  const candidate = new Engine(core_resources_json);
  const capabilities = JSON.parse(candidate.capabilities());
  if (!matchesEngine(capabilities) ||
      !generators.every((key) => expected.generator_versions?.[key] &&
        capabilities.generator_versions?.[key] === expected.generator_versions[key]) ||
      !operations.every((operation) => capabilities.operations?.includes(operation)) ||
      capabilities.preview?.version !== 1 || capabilities.preview?.sheet !== 1 || capabilities.preview?.construction !== 1 || capabilities.preview?.comparison !== 1 || capabilities.preview?.morph !== 1 || capabilities.preview?.steering_animation !== 1 || capabilities.preview?.rider_animation !== 1 ||
      typeof candidate.preview_switchable !== "function" ||
      !views.every((view) => capabilities.preview.views?.includes(view))) {
    candidate.free();
    throw new StartupError("La versione del motore di calcolo è incompatibile.", "core.incompatible");
  }
  engine = candidate;
}

function unwrap(json, requestId) {
  const envelope = JSON.parse(json);
  if (!matchesEngine(envelope) || (requestId !== undefined && envelope.request_id !== requestId)) {
    throw new Error("Unexpected response identity");
  }
  if (envelope.ok === false && envelope.errors?.[0]?.message) {
    throw new InputError(envelope.errors.map(({message}) => message).join("\n"), envelope.errors);
  }
  if (envelope.ok !== true || !envelope.result) throw new Error("Invalid response envelope");
  return envelope.result;
}

async function fileEncoder() {
  if (!exportModule) {
    try {
      const path = "/wasm/bikecraft_sheet_pdf.js";
      const url = exportLoadAttempt ? path + "?retry=" + exportLoadAttempt : path;
      const module = await import(url);
      await module.default();
      exportModule = module;
    } catch {
      // A failed dynamic import is cached for its URL within this worker.
      exportLoadAttempt++;
      throw new InputError("Modulo di esportazione non disponibile. Riprova con Studio collegato al server locale.", undefined, "core.exportModule");
    }
  }
  return exportModule;
}

async function exportFile(operation, payload) {
  const module = await fileEncoder();
  try {
    if (operation === "studio.frame_bag_pdf") return module.encode_bag_pdf(JSON.stringify(payload.page), payload.a4 === true);
    if (operation === "studio.gif") return module.encode_gif(JSON.stringify(payload.frames), JSON.stringify(payload.settings));
    if (operation === "studio.raster") return module.encode_raster(payload.svg, JSON.stringify(payload.settings));
    if (operation === "studio.dxf") {
      const {svg, view, revision} = unwrap(engine.dxf_source(JSON.stringify(payload)));
      return module.encode_dxf(svg, view, revision);
    }
    if (operation === "studio.batch") return module.encode_batch(JSON.stringify(payload.entries), payload.format);
    return module.encode_pdf(JSON.stringify(payload.pages));
  } catch (error) {
    throw new InputError(typeof error === "string" ? error : "Non è stato possibile completare l’esportazione.", undefined, typeof error === "string" ? undefined : "core.exportFailed");
  }
}

async function preview({operation, payload, documentJson, view, resultOnly}, id) {
  if (documentJson !== undefined) return unwrap(engine.preview_switchable(documentJson, view));
  if (["studio.pdf", "studio.frame_bag_pdf", "studio.raster", "studio.dxf", "studio.batch", "studio.gif"].includes(operation)) return exportFile(operation, payload);
  if (operation === "studio.construction_fields") return unwrap(engine.construction_fields());
  if (operation === "studio.construction") return unwrap(engine.construction(JSON.stringify(payload)));
  if (operation === "studio.rider_animation") return unwrap(engine.rider_animation(JSON.stringify(payload)));
  if (operation === "studio.steering_animation") return unwrap(engine.steering_animation(JSON.stringify(payload)));
  if (operation === "studio.morph") return unwrap(engine.morph(JSON.stringify(payload)));
  if (operation === "studio.compare") return unwrap(engine.compare(JSON.stringify(payload)));
  if (operation === "studio.calibrate_photo") return unwrap(engine.calibrate_photo(JSON.stringify(payload)));
  let {document} = payload;
  if (operation === "studio.tube_bend") return unwrap(engine.tube_bend(JSON.stringify({...payload, view})));
  if (operation === "studio.component_edit") return unwrap(engine.component_edit(JSON.stringify({...payload, view})));
  if (operation === "studio.tube_editor") return unwrap(engine.tube_editor(JSON.stringify({...payload, view})));
  if (operation === "studio.side_dimension") return unwrap(engine.set_side_dimension(JSON.stringify({...payload, view})));
  if (operation === "studio.move_node") return unwrap(engine.move_node(JSON.stringify({...payload, view})));
  if (operation === "studio.component_export") {
    const selection = JSON.stringify(payload.components);
    const report = unwrap(engine.component_inventory(JSON.stringify(payload.report), selection));
    let svg;
    try {
      svg = unwrap(engine.component_drawing(payload.svg, selection));
    } catch (error) {
      if (!(error instanceof InputError)) throw error;
    }
    return {svg, report};
  }
  if (operation === "studio.sheet") return unwrap(engine.sheet(JSON.stringify({...payload, view})));
  if (operation) {
    const requestId = String(id);
    const result = unwrap(engine.execute(JSON.stringify({
      contract_version: contractVersion, operation, payload, request_id: requestId,
    })), requestId);
    if (resultOnly && (readOnlyOperations.includes(operation) || operation === "project.special_frame.apply")) return result;
    document = result.document;
    if (operation === "project.special_frame.apply") view = "side";
    if (operation === "project.template.apply" && view === "cockpit" && !document.front_end) view = "side";
  }
  return unwrap(engine.preview_switchable(JSON.stringify(document), view));
}

self.addEventListener("message", async ({data: {id, revision, type, payload}}) => {
  let reply;
  try {
    if (type === "init") {
      await initialize(payload);
      reply = {type: "success"};
    } else {
      reply = {type: "success", result: await preview(payload, id)};
    }
  } catch (error) {
    if (error instanceof InputError) {
      reply = {type: "input-error", message: error.message, details: error.details, messageId: error.messageId};
    } else {
      const message = type === "init" ? "Caricamento del motore di calcolo non riuscito." : "Calcolo dell’anteprima interrotto.";
      reply = {type: "unavailable", message: error instanceof StartupError ? error.message : message,
        messageId: error instanceof StartupError ? error.messageId : type === "init" ? "core.startFailed" : "core.previewFailed"};
    }
  }
  const transfer = reply.result instanceof Uint8Array ? [reply.result.buffer] : [];
  self.postMessage({id, revision, ...reply}, transfer);
});
