/*
 * BikeCraft online: the in-browser host of Studio.
 *
 * The self-hosted edition runs Studio against a loopback Python
 * service. The online edition is a folder of static files, so this script
 * answers the same host contract inside the page and nothing under /api/ ever
 * reaches the network:
 *
 *   - /api/project            -> static-demo-config.json (generated at build),
 *                                including the edition capabilities
 *   - /api/project-wizard     -> WebAssembly core, same draft/action contract
 *   - /api/archive/*          -> this browser's localStorage
 *   - /api/preview, /api/new, /api/front-end -> WebAssembly core
 *   - /api/import-csv, /api/import-bcad      -> host-imports.js + core
 *   - /api/tandem-document, /api/bakfiets-document, /api/power-unit-document,
 *     /api/beam-document                     -> host-studies.js + core
 *
 * 3D/CAD generation (including the CAD build of a study) and the relay
 * archives, which need a cloud service, are not part of this edition. Studio
 * hides those controls from the capabilities in the bootstrap; the routes
 * still answer 501 so a stale caller fails explicitly.
 *
 * It patches fetch and the Worker URL only. index.html and studio.js remain
 * the source files; the build inserts this script before studio.js.
 */
(() => {
  "use strict";

  const CONTRACT_VERSION = 1;
  const CONFIG_PATH = "static-demo-config.json";
  const ARCHIVE_KEY = "bikecraft-static-demo-archive-v1";
  const MAX_DOCUMENT_BYTES = 512_000;
  const ARCHIVE_MAX_BYTES = 4_000_000;
  const ARCHIVE_MAX_ENTRIES = 24;
  const TOKEN_HEADER = "X-BikeCraft-Token";

  const nativeFetch = window.fetch.bind(window);
  const NativeWorker = window.Worker;

  class DemoError extends Error {
    constructor(status, message, code) {
      super(message);
      this.status = status;
      this.code = code;
    }
  }

  function jsonResponse(status, body) {
    return new Response(JSON.stringify(body), {
      status,
      headers: {
        "Content-Type": "application/json; charset=utf-8",
        "Cache-Control": "no-store",
      },
    });
  }

  function failure(status, message, code) {
    return jsonResponse(status, { error: message, ...(code ? { code } : {}) });
  }

  function requestPath(input) {
    try {
      return new URL(typeof input === "string" ? input : input.url, document.baseURI).pathname;
    } catch {
      return "";
    }
  }

  async function requestBody(input, init) {
    if (init.body !== undefined && init.body !== null) {
      if (typeof init.body !== "string") throw new DemoError(422, "Corpo della richiesta non valido.");
      try {
        return JSON.parse(init.body);
      } catch {
        throw new DemoError(422, "Corpo della richiesta non valido.");
      }
    }
    if (input instanceof Request) {
      try {
        return await input.json();
      } catch {
        throw new DemoError(422, "Corpo della richiesta non valido.");
      }
    }
    return {};
  }

  // The build writes the bootstrap exactly once. Reuse it for /api/project and
  // for the adapter's own WebAssembly engine.
  let configPromise;
  function config() {
    if (!configPromise) {
      configPromise = nativeFetch(new URL(CONFIG_PATH, document.baseURI), { cache: "no-store" })
        .then(async (response) => {
          if (!response.ok) throw new DemoError(503, "Configurazione di BikeCraft online non disponibile.");
          const data = await response.json();
          if (!data || data.format !== "bikecraft-static-demo-v1" || !data.bootstrap) {
            throw new DemoError(503, "Configurazione di BikeCraft online non valida.");
          }
          return data.bootstrap;
        })
        .catch((error) => {
          configPromise = undefined;
          throw error instanceof DemoError ? error : new DemoError(503, "Configurazione di BikeCraft online non disponibile.");
        });
    }
    return configPromise;
  }

  let enginePromise;
  function engine() {
    if (!enginePromise) {
      enginePromise = (async () => {
        const bootstrap = await config();
        const module = await import(new URL("wasm/bikecraft_wasm.js", document.baseURI).href);
        await module.default();
        return new module.Engine(bootstrap.core_resources_json);
      })().catch((error) => {
        enginePromise = undefined;
        throw error instanceof DemoError
          ? error
          : new DemoError(503, "Motore WebAssembly non disponibile. Ricarica la pagina.");
      });
    }
    return enginePromise;
  }

  // The import and study ports are ES modules next to this script. They load on
  // first use and receive `execute`, so every decision stays in the core.
  const hostModules = new Map();
  function hostModule(name) {
    if (!hostModules.has(name)) {
      const loading = import(new URL(name, document.baseURI).href).catch((error) => {
        hostModules.delete(name);
        throw error instanceof DemoError ? error : new DemoError(503, "Modulo di BikeCraft online non disponibile. Ricarica la pagina.");
      });
      hostModules.set(name, loading);
    }
    return hostModules.get(name);
  }

  let requestSequence = 0;
  async function execute(operation, payload) {
    const core = await engine();
    let raw;
    try {
      raw = core.execute(JSON.stringify({
        contract_version: CONTRACT_VERSION,
        operation,
        payload,
        request_id: `static-${++requestSequence}`,
      }));
    } catch (error) {
      throw new DemoError(422, error?.message || "Operazione del motore non riuscita.", "static_core");
    }
    let envelope;
    try {
      envelope = JSON.parse(raw);
    } catch {
      throw new DemoError(503, "Risposta del motore WebAssembly non leggibile.", "static_core");
    }
    if (envelope.contract_version !== CONTRACT_VERSION || envelope.ok !== true) {
      const message = (envelope.errors || []).map((item) => item?.message).filter(Boolean).join("\n");
      throw new DemoError(422, message || "Operazione rifiutata dal motore.", "static_core");
    }
    return envelope.result;
  }

  // Same presentation call as the reference host (studio.preview without a
  // language): Studio localizes the drawings it shows from these answers.
  async function preview(document, view = "side") {
    const core = await engine();
    let envelope;
    try {
      envelope = JSON.parse(core.preview(JSON.stringify(document), view, undefined));
    } catch {
      throw new DemoError(503, "Anteprima WebAssembly non disponibile.", "static_preview");
    }
    if (envelope.contract_version !== CONTRACT_VERSION || envelope.ok !== true) {
      const message = (envelope.errors || []).map((item) => item?.message).filter(Boolean).join("\n");
      throw new DemoError(422, message || "Anteprima rifiutata dal motore.", "static_preview");
    }
    return envelope.result;
  }

  // --- Portable wizard contract (project_wizard.py, versions 1 and 2) ---------

  const V1_STEPS = ["preset", "wheels", "geometry", "review"];
  const V1_PRESETS = ["blank", "road", "gravel", "rigid_mtb", "minivelo_406", "minivelo_451"];
  const V1_WHEELS = { "700c": 622, "650b": 584, "26": 559 };
  const V1_WHEEL_FORMATS = ["preset", "700c", "650b", "26"];

  const BIKE_STEPS = ["use", "topology", "rider", "posture", "review"];
  let USES = ["road", "gravel", "mtb", "city", "minivelo"];
  const UNAVAILABLE_USES = ["folding"];
  let TOPOLOGIES = [];
  const POSTURES = ["aero", "sport", "endurance", "upright"];
  const PROVENANCES = ["self_measured", "assisted", "fitter"];
  const BODY_PROTOCOL = "bikecraft-body-v1";
  const BODY_FIELDS = ["height_mm", "inseam_mm", "torso_mm", "arm_mm", "foot_mm"];
  const BODY_ANSWERS = BODY_FIELDS.map((key) => "body_" + key);
  const BODY_LIMITS = {
    height_mm: [900, 2300, "Altezza"],
    inseam_mm: [450, 1100, "Cavallo"],
    torso_mm: [350, 850, "Busto"],
    arm_mm: [450, 950, "Braccio"],
    foot_mm: [150, 350, "Piede"],
  };
  const AVATAR_FIELDS = ["thigh_mm", "shank_mm", "torso_mm", "upper_arm_mm", "forearm_mm"];
  const RIDER_ANSWERS = [...BODY_ANSWERS, "body_provenance", ...AVATAR_FIELDS, "posture"];
  // Starting preset and proposed topology; posture is a declared preference, not a default.
  const USE_DEFAULTS = {
    road: ["road", "diamond", null],
    gravel: ["gravel", "diamond", null],
    mtb: ["rigid_mtb", "diamond", null],
    city: ["gravel", "step-through", null],
    minivelo: ["minivelo_406", "diamond", null],
  };
  const BIKE_ANSWER_KEYS = ["use", "name", "wheel_format", "topology", "longtail", "front_cargo", "tandem", ...RIDER_ANSWERS];

  function invalid(message) {
    throw new DemoError(422, message, "wizard_invalid");
  }

  function plainObject(value, label) {
    if (!value || typeof value !== "object" || Array.isArray(value)) invalid(`${label} non valido.`);
    return value;
  }

  function checkKeys(value, allowed, label) {
    for (const key of Object.keys(value)) {
      if (!allowed.includes(key)) invalid(`${label}: campo non riconosciuto (${key}).`);
    }
  }

  function readName(value) {
    if (value === undefined || value === null) return null;
    if (typeof value !== "string" || value.length > 120) invalid("Il nome del progetto non è valido.");
    return value.trim() || null;
  }

  function readNumber(value, minimum, maximum, label) {
    if (typeof value !== "number" || !Number.isFinite(value) || value < minimum || value > maximum) {
      invalid(`${label} non valido.`);
    }
    return value;
  }

  function stripNulls(value) {
    const result = {};
    for (const [key, item] of Object.entries(value)) {
      if (item !== null && item !== undefined) result[key] = item;
    }
    return result;
  }

  function validateV1Answers(raw) {
    const value = plainObject(raw || {}, "Risposte della procedura guidata");
    checkKeys(value, ["preset", "name", "wheel_format", "reach_mm", "stack_mm"], "Risposte");
    const answers = {
      preset: value.preset ?? null,
      name: readName(value.name),
      wheel_format: value.wheel_format ?? null,
      reach_mm: value.reach_mm ?? null,
      stack_mm: value.stack_mm ?? null,
    };
    if (answers.preset !== null && !V1_PRESETS.includes(answers.preset)) invalid("Geometria iniziale non valida.");
    if (answers.wheel_format !== null && !V1_WHEEL_FORMATS.includes(answers.wheel_format)) invalid("Formato ruote non valido.");
    if (answers.reach_mm !== null) readNumber(answers.reach_mm, 100, 700, "Reach");
    if (answers.stack_mm !== null) readNumber(answers.stack_mm, 200, 1000, "Stack");
    return answers;
  }

  function validateV1Draft(raw) {
    const draft = plainObject(raw, "Bozza della procedura guidata");
    checkKeys(draft, ["wizard_version", "step", "answers"], "Bozza");
    if (draft.wizard_version !== 1 || !V1_STEPS.includes(draft.step)) invalid("Bozza della procedura non valida.");
    return { wizard_version: 1, step: draft.step, answers: validateV1Answers(draft.answers) };
  }

  async function resolveV1(values) {
    const preset = values.preset || "blank";
    let document = (await execute("project.new", { preset, name: values.name })).document;
    const changes = {};
    for (const key of ["reach", "stack"]) {
      const value = values[`${key}_mm`];
      if (value !== null) changes[key] = value;
    }
    if (values.wheel_format in V1_WHEELS) {
      const bsd = V1_WHEELS[values.wheel_format];
      changes.front_bsd = bsd;
      changes.rear_bsd = bsd;
    }
    if (Object.keys(changes).length) {
      document = (await execute("project.geometry", { document, changes })).document;
    }
    if (preset.startsWith("minivelo_") && !(await execute("project.crank_sweep", {document})).passes_minimum)
      invalid("Minivelo default fails crank and pedal ground clearance");
    const geometry = document.geometry;
    return {
      document,
      summary: {
        preset,
        name: geometry.name,
        front_bsd_mm: geometry.front_bsd,
        rear_bsd_mm: geometry.rear_bsd,
        reach_mm: geometry.reach,
        stack_mm: geometry.stack,
      },
    };
  }

  async function wizardActionV1(action, draft, answers, move) {
    let state;
    if (action === "start") {
      if (draft !== undefined && draft !== null) invalid("Avvia una nuova bozza senza una bozza esistente.");
      state = { wizard_version: 1, step: "preset", answers: validateV1Answers({}) };
    } else {
      state = validateV1Draft(draft);
    }
    let values = state.answers;
    let step = V1_STEPS.indexOf(state.step);
    if (action === "update") {
      if (answers !== undefined && answers !== null) {
        values = validateV1Answers({ ...values, ...plainObject(answers, "Risposte") });
      }
      const delta = { stay: 0, next: 1, back: -1 }[move];
      step = Math.min(V1_STEPS.length - 1, Math.max(0, step + delta));
    }
    if (action === "confirm" && step !== V1_STEPS.length - 1) {
      invalid("Rivedi il riepilogo della procedura prima di confermare.");
    }
    const { document, summary } = await resolveV1(values);
    const result = {
      draft: { wizard_version: 1, step: V1_STEPS[step], answers: stripNulls(values) },
      summary,
      next_step: step + 1 < V1_STEPS.length ? V1_STEPS[step + 1] : null,
      previous_step: step ? V1_STEPS[step - 1] : null,
    };
    if (action === "confirm") result.document = document;
    return result;
  }

  function validateBikeAnswers(raw) {
    const value = plainObject(raw || {}, "Risposte della procedura guidata");
    checkKeys(value, BIKE_ANSWER_KEYS, "Risposte");
    const answers = {
      use: value.use ?? null,
      name: readName(value.name),
      wheel_format: value.wheel_format ?? null,
      topology: value.topology ?? null,
      tandem: value.tandem ?? null,
      front_cargo: value.front_cargo ?? null,
      longtail: value.longtail ?? null,
      posture: value.posture ?? null,
      body_provenance: value.body_provenance ?? null,
    };
    for (const key of BODY_FIELDS) answers["body_" + key] = value["body_" + key] ?? null;
    for (const key of AVATAR_FIELDS) answers[key] = value[key] ?? null;

    if (answers.use !== null && !USES.includes(answers.use)) invalid("Uso della bici non valido.");
    if (answers.topology !== null && !TOPOLOGIES.includes(answers.topology)) invalid("Topologia non valida.");
    if (answers.posture !== null && !POSTURES.includes(answers.posture)) invalid("Postura non valida.");
    if (answers.body_provenance !== null && !PROVENANCES.includes(answers.body_provenance)) {
      invalid("Origine delle misure del corpo non valida.");
    }
    const bodyGiven = BODY_FIELDS.map((key) => answers["body_" + key] !== null);
    if (bodyGiven.some(Boolean) && answers.body_provenance === null) {
      invalid("Indica chi ha preso le misure del corpo.");
    }
    for (const [key, [minimum, maximum, label]] of Object.entries(BODY_LIMITS)) {
      if (answers["body_" + key] !== null) readNumber(answers["body_" + key], minimum, maximum, label);
    }
    const avatarGiven = AVATAR_FIELDS.map((key) => answers[key] !== null);
    if (avatarGiven.some(Boolean) && !avatarGiven.every(Boolean)) {
      invalid("Inserisci tutte e cinque le lunghezze dell'avatar oppure lasciale tutte vuote.");
    }
    const avatarLimits = {
      thigh_mm: [100, 800, "Anca-ginocchio"],
      shank_mm: [100, 800, "Ginocchio-caviglia"],
      torso_mm: [120, 950, "Anca-spalla"],
      upper_arm_mm: [80, 650, "Spalla-gomito"],
      forearm_mm: [80, 650, "Gomito-presa"],
    };
    for (const [key, [minimum, maximum, label]] of Object.entries(avatarLimits)) {
      if (answers[key] !== null) readNumber(answers[key], minimum, maximum, label);
    }
    if (answers.wheel_format !== null) {
      if (answers.use !== "minivelo") invalid("Le ruote da 406 e 451 mm sono disponibili solo per il minivelo.");
      if (!["406", "451"].includes(answers.wheel_format)) invalid("Formato ruote del minivelo non valido.");
    }
    if (answers.tandem !== null) {
      if (answers.use !== "tandem") invalid("Invalid tandem dimensions.");
      plainObject(answers.tandem,"Tandem");
      for (const [key,n] of Object.entries(answers.tandem))
        if (!["boom_x_mm","stoker_seat_length_mm","stoker_seat_angle_deg","stoker_bb_z_mm"].includes(key)||!Number.isFinite(n)) invalid("Invalid tandem dimensions.");
    }
    if (answers.front_cargo !== null) {
      if (!["long_john","wheel_deck"].includes(answers.use)) invalid("Cargo inputs require a front cargo frame.");
      plainObject(answers.front_cargo,"Cargo");
    }
    if (answers.longtail !== null) {
      if (answers.use !== "longtail") invalid("Longtail inputs are offered only for a longtail.");
      plainObject(answers.longtail, "Longtail");
      for (const value of Object.values(answers.longtail)) {
        if (typeof value !== "number" || !Number.isFinite(value)) invalid("Invalid longtail input.");
      }
    }
    const special = USE_DEFAULTS[answers.use || "gravel"][2];
    if (special && RIDER_ANSWERS.some((key) => answers[key] !== null)) {
      invalid("Gli studi tandem e long-john partono da un telaio senza impostazioni del ciclista.");
    }
    return answers;
  }

  function bodyProfile(values) {
    const measurements = {};
    for (const key of BODY_FIELDS) {
      if (values["body_" + key] !== null) measurements[key] = values["body_" + key];
    }
    if (!Object.keys(measurements).length) return null;
    return { protocol: BODY_PROTOCOL, provenance: values.body_provenance, ...measurements };
  }

  function validateBikeDraft(raw) {
    const draft = plainObject(raw, "Bozza della procedura guidata");
    checkKeys(draft, ["wizard_version", "step", "answers"], "Bozza");
    if (draft.wizard_version !== 2 || !BIKE_STEPS.includes(draft.step)) invalid("Bozza della procedura non valida.");
    return { wizard_version: 2, step: draft.step, answers: validateBikeAnswers(draft.answers) };
  }

  function bikeSteps(values) {
    return USE_DEFAULTS[values.use || "gravel"][2] ? ["use", "topology", "review"] : BIKE_STEPS;
  }

  let variantDefinitions=[];
  function topologyChanges(choice) {
    const row=variantDefinitions.find(v=>v.id===choice);
    if(!row) invalid("Scelta della topologia non valida.");
    return structuredClone(row.topology);
  }

  async function resolveBike(values) {
    const use = values.use || "gravel";
    let [preset, topologyDefault, special] = USE_DEFAULTS[use];
    const familyCatalog = await execute("project.special_frame.catalog", {});
    const selectedFamily = familyCatalog.families.find(f=>f.id===use && f.apply);
    if (selectedFamily) {preset=selectedFamily.base_preset; topologyDefault=selectedFamily.default_variant;}
    const topology = values.topology || topologyDefault;
    const wheel = use === "minivelo" ? values.wheel_format || "406" : null;
    if (wheel) preset = "minivelo_" + wheel;
    const specialCatalog = await execute("project.special_frame.catalog", {});
    const family = specialCatalog.families.find(family => family.id === use && family.apply);
    let document, tandem=null, frontCargo=null, longtail = null;
    if (family) {
      const payload = {family:use, variant:topology};
      if (values.name) payload.name = values.name;
      if (use==="tandem") payload.configuration=values.tandem || {};
      if (family.cargo_presets) payload.configuration=values.front_cargo || {};
      if (use === "longtail") {
        const inputs = values.longtail || {};
        const configKeys = ["deck_front_from_axle_mm", "deck_length_mm", "deck_width_mm", "deck_thickness_mm", "deck_top_from_axle_mm", "min_tire_clearance_mm", "load_height_mm", "load_width_mm"];
        payload.configuration = Object.fromEntries(Object.entries(inputs).filter(([key]) => configKeys.includes(key)));
        payload.geometry = Object.fromEntries(Object.entries(inputs).filter(([key]) => !configKeys.includes(key)));
      }
      const result = await execute("project.special_frame.apply", payload);
      tandem=result.tandem;
      frontCargo=result.front_cargo;
      document=result.document; longtail=result.longtail || null;
    } else {
      document = (await execute("project.new", {preset, name:values.name})).document;
      // City shares the base dimensions of Gravel and keeps its own stay geometry.
      if (use === "city") {
        delete document.geometry.seat_stay_drop;
        delete document.evidence.seat_stay_drop;
      }
      const changes = topologyChanges(topology);
      if (changes !== null) document=(await execute("project.geometry", {document, changes:{topology:changes}})).document;
    }
    const avatar = values.thigh_mm !== null;
    const body = bodyProfile(values);
    const savesRider = avatar || body !== null || values.posture !== null;
    if (avatar) {
      const measurements = {};
      for (const key of AVATAR_FIELDS) measurements[key.slice(0, -3)] = values[key];
      document = (await execute("project.fit.apply", {
        document,
        scheme: "rider-direct",
        measurements,
        target: "rider_anatomy",
      })).document;
    }
    if (savesRider) {
      const configuration = { ...(document.rider || { avatar_basis: "example" }) };
      delete configuration.body_measurements;
      delete configuration.posture_preference;
      if (body !== null) configuration.body_measurements = body;
      if (values.posture !== null) configuration.posture_preference = values.posture;
      document = (await execute("assembly.rider", { document, configuration })).document;
    }
    const frame = "assembly_version" in document ? document.frame : document;
    const geometry = frame.geometry;
    const rider = savesRider ? document.rider : null;
    const minivelo = wheel ? await execute("project.crank_sweep", {document}) : null;
    if (minivelo && !minivelo.passes_minimum) invalid("Minivelo default fails crank and pedal ground clearance");
    const summary = {
      use,
      preset,
      wheel_format: wheel,
      name: geometry.name,
      topology,
      topology_default: topologyDefault,
      body_measurements: body,
      body_protocol: BODY_PROTOCOL,
      posture_preference: values.posture,
      avatar_basis: rider ? (rider.avatar_basis ?? null) : null,
      avatar: rider ? Object.fromEntries(AVATAR_FIELDS.map((key) => [key, rider[key] ?? null])) : null,
      rider_saved: savesRider,
      document_kind: "assembly_version" in document ? "assembly" : "frame",
      special_study: frontCargo || tandem ? null : special,
      ...(tandem ? {tandem:{inputs:tandem.inputs,wheelbase_mm:tandem.wheelbase_mm}} : {}),
      ...(frontCargo ? {front_cargo:{inputs:frontCargo.inputs,wheelbase_mm:frontCargo.wheelbase_mm}} : {}),
      ...(longtail === null ? {} : {longtail}),
      ...(minivelo === null ? {} : {minivelo}),
      reach_mm: geometry.reach,
      stack_mm: geometry.stack,
      front_bsd_mm: geometry.front_bsd,
      rear_bsd_mm: geometry.rear_bsd,
    };
    return { document, summary };
  }

  async function wizardActionV2(action, draft, answers, move) {
    const catalog=await execute("project.special_frame.catalog", {});
    variantDefinitions=catalog.variants;
    TOPOLOGIES=catalog.variants.map(v=>v.id);
    USES=["road","gravel","mtb","city","minivelo",...catalog.families.filter(f=>f.apply).map(f=>f.id)];
    for(const f of catalog.families.filter(f=>f.apply)) USE_DEFAULTS[f.id]=[f.base_preset,f.default_variant,f.capabilities.supports_rider?null:(f.study_operation?.split('.')[1] ?? f.id)];
    let state;
    if (action === "start") {
      if (draft !== undefined && draft !== null) invalid("Avvia una nuova bozza senza una bozza esistente.");
      state = { wizard_version: 2, step: "use", answers: validateBikeAnswers({}) };
    } else {
      state = validateBikeDraft(draft);
    }
    let values = state.answers;
    let steps = bikeSteps(values);
    let current = steps.includes(state.step) ? state.step : steps[steps.length - 1];
    if (action === "update") {
      if (answers !== undefined && answers !== null) {
        const patch = plainObject(answers, "Risposte");
        checkKeys(patch, BIKE_ANSWER_KEYS, "Risposte");
        // Validate the patch through the merged values below; merge first so
        // null is an explicit clear, just like the Python contract.
        const merged = { ...values, ...patch };
        if (Object.prototype.hasOwnProperty.call(patch, "use") && merged.use !== "minivelo") merged.wheel_format = null;
        if ("use" in patch && merged.use!=="tandem") merged.tandem=null;
        if ("use" in patch && !("front_cargo" in patch)) merged.front_cargo=null;
        if (Object.prototype.hasOwnProperty.call(patch, "use") && merged.use !== "longtail") merged.longtail = null;
        if (Object.prototype.hasOwnProperty.call(patch, "use") && USE_DEFAULTS[merged.use || "gravel"]?.[2]) {
          for (const key of RIDER_ANSWERS) merged[key] = null;
        }
        values = validateBikeAnswers(merged);
      }
      steps = bikeSteps(values);
      const index = steps.includes(current) ? steps.indexOf(current) : steps.length - 1;
      const delta = { stay: 0, next: 1, back: -1 }[move];
      current = steps[Math.min(steps.length - 1, Math.max(0, index + delta))];
    }
    if (action === "confirm" && current !== "review") {
      invalid("Rivedi il riepilogo della procedura prima di confermare.");
    }
    const { document, summary } = await resolveBike(values);
    const index = steps.indexOf(current);
    const result = {
      draft: { wizard_version: 2, step: current, answers: stripNulls(values) },
      summary,
      steps: [...steps],
      uses: [...USES],
      unavailable_uses: [...UNAVAILABLE_USES, ...(await execute("project.special_frame.catalog", {})).families.filter(f=>!f.apply).map(f=>f.id)],
      special_frames: await execute("project.special_frame.catalog", {}),
      next_step: index + 1 < steps.length ? steps[index + 1] : null,
      previous_step: index ? steps[index - 1] : null,
    };
    if (action === "confirm") result.document = document;
    return result;
  }

  async function projectWizard(payload) {
    if (!payload || typeof payload !== "object" || Array.isArray(payload)) invalid("Richiesta della procedura guidata non valida.");
    const allowed = ["action", "draft", "answers", "move", "version"];
    for (const key of Object.keys(payload)) if (!allowed.includes(key)) invalid("Richiesta della procedura guidata non valida.");
    const action = payload.action;
    const move = payload.move ?? "stay";
    const version = payload.version ?? 1;
    if (!["start", "resume", "update", "confirm"].includes(action) || !["stay", "next", "back"].includes(move)) {
      invalid("Azione o direzione della procedura non valida.");
    }
    if (action !== "update" && (payload.answers !== undefined && payload.answers !== null || move !== "stay")) {
      invalid("Solo un aggiornamento può cambiare le risposte o spostarsi tra i passaggi.");
    }
    if (![1, 2].includes(version) || !Number.isInteger(version)) invalid("Versione della procedura non valida.");
    const bike = (action === "start" && version === 2)
      || (action !== "start" && payload.draft && payload.draft.wizard_version === 2);
    return bike
      ? wizardActionV2(action, payload.draft, payload.answers, move)
      : wizardActionV1(action, payload.draft, payload.answers, move);
  }

  // --- Project archive in this browser ---------------------------------------

  function canonicalJson(value) {
    if (value === null || typeof value !== "object") return JSON.stringify(value);
    if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
    return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
  }

  async function sha256Hex(text) {
    const bytes = new TextEncoder().encode(text);
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  function archiveRead() {
    let raw;
    try {
      raw = localStorage.getItem(ARCHIVE_KEY);
    } catch {
      throw new DemoError(503, "Archivio locale non disponibile nel browser.", "archive_unavailable");
    }
    if (!raw) return { next_sequence: 1, entries: [] };
    let state;
    try {
      state = JSON.parse(raw);
    } catch {
      throw new DemoError(503, "Archivio locale illeggibile. Cancella i dati del sito e riprova.", "archive_unavailable");
    }
    if (!state || !Number.isInteger(state.next_sequence) || !Array.isArray(state.entries)) {
      throw new DemoError(503, "Archivio locale illeggibile. Cancella i dati del sito e riprova.", "archive_unavailable");
    }
    return state;
  }

  function archiveWrite(state) {
    try {
      localStorage.setItem(ARCHIVE_KEY, JSON.stringify(state));
    } catch {
      throw new DemoError(507, "Archivio del browser pieno o non disponibile. Esporta i progetti JSON e cancella i dati del sito.", "archive_full");
    }
  }

  function archiveEntry(row) {
    return {
      revision: row.revision,
      name: row.name,
      archived_at: row.archived_at,
      kind: row.kind,
    };
  }

  async function archiveSave(payload) {
    if (!payload || Object.keys(payload).length !== 1 || !Object.prototype.hasOwnProperty.call(payload, "document")) {
      throw new DemoError(422, "Richiesta archivio non valida.", "archive_invalid");
    }
    if (!payload.document || typeof payload.document !== "object" || Array.isArray(payload.document)) {
      throw new DemoError(422, "Il progetto da archiviare deve essere un oggetto JSON.", "archive_invalid");
    }
    const normalized = (await preview(payload.document, "side")).document;
    const raw = new TextEncoder().encode(canonicalJson(normalized));
    if (raw.length > MAX_DOCUMENT_BYTES) {
      throw new DemoError(422, "Il progetto supera il limite di 512 kB dell'archivio.", "archive_invalid");
    }
    const revision = await sha256Hex(canonicalJson(normalized));
    const state = archiveRead();
    const existing = state.entries.find((row) => row.revision === revision);
    if (existing) return { entry: archiveEntry(existing), created: false };
    const frame = normalized.frame && typeof normalized.frame === "object" ? normalized.frame : normalized;
    const name = frame?.geometry?.name;
    if (typeof name !== "string" || !name) throw new DemoError(422, "Il progetto non ha un nome valido.", "archive_invalid");
    const kind = "assembly_version" in normalized ? "assembly" : "frame";
    const stored = new TextDecoder().decode(raw);
    const bytes = state.entries.reduce((total, row) => total + new TextEncoder().encode(row.document).length, 0);
    if (state.entries.length >= ARCHIVE_MAX_ENTRIES || bytes + raw.length > ARCHIVE_MAX_BYTES) {
      throw new DemoError(507, "Archivio del browser pieno (24 revisioni o 4 MB). Esporta i progetti JSON e cancella i dati del sito.", "archive_full");
    }
    const row = {
      sequence: state.next_sequence,
      revision,
      name,
      name_search: name.toLocaleLowerCase(),
      kind,
      archived_at: new Date().toISOString(),
      document: stored,
    };
    state.next_sequence += 1;
    state.entries.push(row);
    archiveWrite(state);
    return { entry: archiveEntry(row), created: true };
  }

  function archiveList(payload) {
    for (const key of Object.keys(payload)) {
      if (!["query", "limit", "before"].includes(key)) throw new DemoError(422, "Richiesta archivio non valida.", "archive_invalid");
    }
    const query = payload.query ?? "";
    const before = payload.before ?? null;
    const limit = payload.limit ?? 20;
    if (typeof query !== "string" || query.length > 120) throw new DemoError(422, "La ricerca può contenere fino a 120 caratteri.", "archive_invalid");
    if (!Number.isInteger(limit) || limit < 1 || limit > 50) throw new DemoError(422, "La pagina deve contenere da 1 a 50 revisioni.", "archive_invalid");
    if (before !== null && (!Number.isInteger(before) || before < 1)) throw new DemoError(422, "Pagina dell'archivio non valida.", "archive_invalid");
    const needle = query.trim().toLocaleLowerCase();
    const rows = archiveRead().entries
      .filter((row) => (before === null || row.sequence < before) && row.name_search.includes(needle))
      .sort((left, right) => right.sequence - left.sequence);
    return {
      entries: rows.slice(0, limit).map(archiveEntry),
      next_before: rows.length > limit ? rows[limit - 1].sequence : null,
    };
  }

  function archiveGet(payload) {
    if (Object.keys(payload).length !== 1 || !Object.prototype.hasOwnProperty.call(payload, "revision")) {
      throw new DemoError(422, "Richiesta archivio non valida.", "archive_invalid");
    }
    const revision = payload.revision;
    if (typeof revision !== "string" || !/^[0-9a-f]{64}$/.test(revision)) {
      throw new DemoError(422, "Identificatore di revisione non valido.", "archive_invalid");
    }
    const row = archiveRead().entries.find((entry) => entry.revision === revision);
    if (!row) throw new DemoError(404, "Revisione non trovata nell'archivio.", "archive_missing");
    let document;
    try {
      document = JSON.parse(row.document);
    } catch {
      throw new DemoError(503, "La revisione archiviata non è leggibile.", "archive_unavailable");
    }
    return { entry: archiveEntry(row), document };
  }

  // --- Not part of the online edition ----------------------------------------
  // Studio hides these controls (bootstrap capabilities); the answers below
  // are the explicit failure for any caller that still reaches a route.
  const CAD_MESSAGE = "Generazione 3D e CAD non disponibile in BikeCraft online. Usa l'edizione self-hosted.";
  const SHARE_MESSAGE = "Archivio condiviso e pubblico non disponibile in BikeCraft online: richiede un servizio relay. L'archivio locale del browser resta disponibile.";

  const DISABLED = {
    "/api/build": CAD_MESSAGE,
    "/api/build/start": CAD_MESSAGE,
    "/api/build/status": CAD_MESSAGE,
    "/api/build/cancel": CAD_MESSAGE,
    "/api/build/retry": CAD_MESSAGE,
    "/api/freecad-build": CAD_MESSAGE,
    "/api/step-build": CAD_MESSAGE,
    "/api/beam-build": CAD_MESSAGE,
    "/api/shared-archive/search": SHARE_MESSAGE,
    "/api/shared-archive/fetch": SHARE_MESSAGE,
    "/api/public-archive/search": SHARE_MESSAGE,
    "/api/public-archive/fetch": SHARE_MESSAGE,
    "/api/public-archive/publish": SHARE_MESSAGE,
    "/api/public-archive/unpublish": SHARE_MESSAGE,
  };

  async function handleApi(path, method, headers, input, init) {
    const bootstrap = await config();
    if (path === "/api/project") {
      if (method !== "GET") return failure(404, "Risorsa non trovata.", "not_found");
      return jsonResponse(200, bootstrap);
    }
    if (new Headers(headers || {}).get(TOKEN_HEADER) !== bootstrap.token) {
      return failure(403, "Sessione locale non valida. Ricarica l'editor.", "invalid_session");
    }
    if (DISABLED[path]) {
      if (method !== "POST" && path !== "/api/build/status") return failure(404, "Risorsa non trovata.", "not_found");
      return failure(501, DISABLED[path], "static_unavailable");
    }
    if (method !== "POST") return failure(404, "Risorsa non trovata.", "not_found");
    const payload = await requestBody(input, init);
    if (path === "/api/project-wizard") return jsonResponse(200, await projectWizard(payload));
    if (path === "/api/archive/save") return jsonResponse(200, await archiveSave(payload));
    if (path === "/api/archive/list") return jsonResponse(200, archiveList(payload));
    if (path === "/api/archive/get") return jsonResponse(200, archiveGet(payload));
    if (path === "/api/import-csv" || path === "/api/import-bcad") {
      const imports = await hostModule("host-imports.js");
      const imported = path === "/api/import-csv"
        ? await imports.importCsv(payload, execute)
        : await imports.importBcad(payload, execute);
      return jsonResponse(200, { ...(await preview(imported.document, payload.view || "side")), import_report: imported.report });
    }
    if (["/api/tandem-document", "/api/bakfiets-document", "/api/power-unit-document", "/api/beam-document"].includes(path)) {
      const studies = await hostModule("host-studies.js");
      const handler = {
        "/api/tandem-document": studies.tandemDocument,
        "/api/bakfiets-document": studies.bakfietsDocument,
        "/api/power-unit-document": studies.powerUnitDocument,
        "/api/beam-document": studies.beamDocument,
      }[path];
      return jsonResponse(200, await handler(payload, execute));
    }
    if (path === "/api/special-frame-catalog") return jsonResponse(200,await execute("project.special_frame.catalog",payload));
    if (path === "/api/special-frame") {
      const {document}=await execute("project.special_frame.apply",payload);
      return jsonResponse(200,await preview(document,"side"));
    }
    if (path === "/api/new") {
      const preset = payload.preset ?? "blank";
      const name = payload.name ?? null;
      const created = await execute("project.new", { preset, name });
      return jsonResponse(200, await preview(created.document, payload.view || "side"));
    }
    if (path === "/api/preview") {
      const result = await execute("project.geometry", {
        document: payload.document,
        changes: payload.changes ?? {},
        wheel_changes: payload.wheel_changes ?? {},
        mode: payload.control_mode,
        values: payload.controls,
        constraints: payload.constraints,
        front_end_changes: payload.front_end_changes ?? {},
        brake_changes: payload.brake_changes ?? {},
      });
      return jsonResponse(200, await preview(result.document, payload.view || "side"));
    }
    if (path === "/api/front-end") {
      const result = await execute("assembly.front_end", { document: payload.document });
      return jsonResponse(200, await preview(result.document, payload.view || "side"));
    }
    return failure(404, "Risorsa non trovata.", "not_found");
  }

  window.fetch = async (input, init = {}) => {
    const path = requestPath(input);
    if (!path.startsWith("/api/")) return nativeFetch(input, init);
    try {
      return await handleApi(path, (init.method || "GET").toUpperCase(), init.headers, input, init);
    } catch (error) {
      // DemoError and the errors of the host modules carry an HTTP-like status.
      if (Number.isInteger(error?.status)) return failure(error.status, error.message, error.code);
      return failure(500, "Errore di BikeCraft online. Ricarica la pagina.", "static_error");
    }
  };

  // Studio's core client asks for the absolute /core-worker.js. Resolve the
  // same file next to the generated index so the bundle can live in a folder.
  function StaticDemoWorker(url, options) {
    const text = String(url);
    if (text === "/core-worker.js" || text.endsWith("/core-worker.js")) {
      url = new URL("core-worker.js", document.baseURI).href;
    }
    return new NativeWorker(url, options);
  }
  StaticDemoWorker.prototype = NativeWorker.prototype;
  Object.setPrototypeOf(StaticDemoWorker, NativeWorker);
  window.Worker = StaticDemoWorker;

  // One compact, dismissible note states what this edition keeps local and
  // what it leaves to the self-hosted edition. It follows Studio's
  // language and stores nothing: closing it lasts for this page view.
  const NOTE = {
    it: ["Calcolo e progetti restano in questo browser: salva il JSON per conservarli. Per il 3D e il CAD, apri il JSON nell’edizione self-hosted. Genera il telaio e scegli «Apri in SolidCraft web».", "Privacy e dati locali", "Chiudi questa nota"],
    en: ["Calculation and projects stay in this browser: save the JSON to keep them. For 3D and CAD, open the JSON in the self-hosted edition. Generate the frame and choose “Open in SolidCraft web”.", "Privacy and local data", "Close this note"],
    fr: ["Le calcul et les projets restent dans ce navigateur : enregistrez le JSON pour les conserver. Pour la 3D et la CAO, ouvrez le JSON dans l’édition auto-hébergée. Générez le cadre et choisissez « Ouvrir dans SolidCraft web ».", "Confidentialité et données locales", "Fermer cette note"],
    de: ["Berechnung und Projekte bleiben in diesem Browser: Speichern Sie die JSON-Datei, um sie zu behalten. Für 3D und CAD öffnen Sie die JSON-Datei in der selbst gehosteten Edition. Erzeugen Sie den Rahmen und wählen Sie „In SolidCraft web öffnen“.", "Datenschutz und lokale Daten", "Diesen Hinweis schließen"],
    es: ["El cálculo y los proyectos permanecen en este navegador: guarda el JSON para conservarlos. Para 3D y CAD, abre el JSON en la edición autoalojada. Genera el cuadro y elige «Abrir en SolidCraft web».", "Privacidad y datos locales", "Cerrar esta nota"],
    pt: ["O cálculo e os projetos ficam neste navegador: guarde o JSON para os conservar. Para 3D e CAD, abra o JSON na edição auto-hospedada. Gere o quadro e escolha «Abrir no SolidCraft web».", "Privacidade e dados locais", "Fechar esta nota"],
  };

  function installHeaderLinks() {
    const link = document.querySelector(".static-demo-help-link");
    const privacy = document.querySelector(".static-demo-privacy-link");
    const labels = {it: "Aiuto", en: "Help", de: "Hilfe", es: "Ayuda", fr: "Aide", pt: "Ajuda"};
    function update() {
      const code = document.documentElement.lang.split("-")[0];
      const lang = Object.hasOwn(labels, code) ? code : "en";
      privacy.textContent = NOTE[lang][1];
      link.textContent = labels[lang];
      link.setAttribute("href", lang === "it" ? "guide.html" : `guide-${lang}.html`);
    }
    update();
    new MutationObserver(update).observe(document.documentElement, {attributes: true, attributeFilter: ["lang"]});
  }

  function installBanner() {
    installHeaderLinks();
    const catalogContact = document.getElementById("catalog-privacy-contact");
    catalogContact.href = new URL("privacy.html#controller", document.baseURI).href;
    catalogContact.parentElement.hidden = false;
    if (document.getElementById("static-demo-banner")) return;
    const banner = document.createElement("aside");
    banner.id = "static-demo-banner";
    banner.className = "static-demo-banner";
    banner.setAttribute("role", "note");
    const title = document.createElement("strong");
    title.textContent = "BikeCraft online";
    const detail = document.createElement("span");
    const privacy = document.createElement("a");
    privacy.href = new URL("privacy.html", document.baseURI).href;
    const close = document.createElement("button");
    close.type = "button";
    close.className = "static-demo-banner-close";
    close.textContent = "\u00d7";
    close.addEventListener("click", () => {
      observer.disconnect();
      banner.remove();
    });
    const translate = () => {
      const language = (document.documentElement.lang || "it").slice(0, 2).toLowerCase();
      const [text, privacyLabel, closeLabel] = NOTE[language] ?? NOTE.en;
      banner.lang = NOTE[language] ? language : "en";
      detail.textContent = text;
      privacy.textContent = privacyLabel;
      close.setAttribute("aria-label", closeLabel);
      close.title = closeLabel;
    };
    const observer = new MutationObserver(translate);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
    translate();
    banner.append(close, title, detail, document.createElement("br"), privacy);
    document.querySelector(".board-caption").after(banner);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", installBanner, { once: true });
  } else {
    installBanner();
  }
})();
