import {CoreUnavailableError} from "./core-client.js";

const storageKey = "bikecraft:component-library:v1";
const libraryVersion = 1;

const families = {
  wheel: "Ruota", fork: "Forcella", headset: "Serie sterzo", stem: "Attacco",
  handlebar: "Manubrio", seatpost: "Reggisella", saddle: "Sella",
  crankset: "Guarnitura", cassette: "Cassetta", pedals: "Pedali",
};
const destinations = {
  ...families, wheel_front: "Ruota anteriore", wheel_rear: "Ruota posteriore",
};
const changeLabels = {
  assembly: "Assieme", geometry: "Telaio", wheels: "Ruote", front: "Anteriore", rear: "Posteriore",
  front_end: "Avantreno", seating: "Seduta", drivetrain: "Trasmissione",
  component_presets: "Revisione della parte", tire_label: "Nome pneumatico",
  tire_bsd_mm: "Diametro di calettamento pneumatico", rim_bsd_mm: "Diametro di calettamento cerchio",
  tire_width_mm: "Larghezza pneumatico", tire_height_mm: "Altezza pneumatico",
  hub_old_mm: "Battuta mozzo", axle_diameter_mm: "Diametro asse",
  tire_basis: "Base delle quote pneumatico", measurement_reference: "Riferimento misura",
  rim_internal_width_mm: "Larghezza interna cerchio", rim_width_mm: "Larghezza cerchio",
  rim_depth_mm: "Altezza profilo cerchio", hub_diameter_mm: "Diametro mozzo",
  fork_length: "Asse-corona", fork_offset: "Offset forcella", steerer_diameter_mm: "Diametro cannotto",
  fork_blade_diameter_mm: "Diametro steli", fork_hub_old_mm: "Battuta forcella",
  fork_axle_diameter_mm: "Diametro asse forcella",
  lower_headset_stack: "Altezza serie sterzo inferiore", upper_headset_stack_mm: "Altezza serie sterzo superiore",
  stem_steerer_clamp_diameter_mm: "Diametro morsetto cannotto", stem_clamp_height_mm: "Altezza morsetto",
  stem_length_mm: "Lunghezza attacco", stem_angle_deg: "Angolo attacco",
  stem_bar_clamp_diameter_mm: "Diametro morsetto manubrio",
  handlebar_clamp_diameter_mm: "Diametro manubrio al morsetto", handlebar_kind: "Tipo di manubrio",
  drop_width_mm: "Larghezza sulle pieghe", drop_reach_mm: "Avanzamento piega", drop_depth_mm: "Profondità piega",
  drop_flare_deg: "Svasatura piega", drop_tail_mm: "Coda piega", handlebar_width_mm: "Larghezza manubrio",
  handlebar_sweep_deg: "Inclinazione manubrio", handlebar_rise_mm: "Rialzo manubrio",
  post_kind: "Tipo di reggisella", post_diameter_mm: "Diametro reggisella",
  minimum_insertion_mm: "Inserimento minimo", dropper_travel_mm: "Corsa telescopica", post_setback_mm: "Arretramento reggisella",
  saddle_length_mm: "Lunghezza sella", saddle_width_mm: "Larghezza sella", saddle_thickness_mm: "Spessore sella",
  rail_to_top_mm: "Altezza sella dalle guide", crank_length_mm: "Lunghezza pedivelle", q_factor_mm: "Fattore Q",
  crank_arm_width_mm: "Larghezza pedivella", crank_arm_thickness_mm: "Spessore pedivella",
  spindle_diameter_mm: "Diametro perno pedivelle", chain_pitch_mm: "Passo catena",
  chainrings: "Corone", cassette: "Pignoni", teeth: "Denti", chainline_mm: "Linea catena", thickness_mm: "Spessore", outer_diameter_mm: "Diametro esterno",
  bolt_heads: "Teste dei bulloni", bolt_circle_mm: "Ø giro bulloni", head_diameter_mm: "Ø testa",
  inward_projection_mm: "Sporgenza verso il telaio", phase_offset_deg: "Angolo dalla pedivella destra",
  pedal_length_mm: "Lunghezza pedale", pedal_width_mm: "Larghezza pedale", pedal_thickness_mm: "Spessore pedale",
  front_bsd: "BSD anteriore", rear_bsd: "BSD posteriore", front_tire_height: "Altezza gomma anteriore",
  rear_tire_height: "Altezza gomma posteriore", rear_tire_width: "Larghezza gomma posteriore",
  reach: "Reach", stack: "Stack", head_angle: "Angolo sterzo", head_length: "Tubo sterzo",
  seat_angle: "Angolo sella", seat_length: "Lunghezza piantone", chainstay: "Carro diretto",
  rear_old: "Battuta posteriore", bb_drop: "BB drop",
  revision: "Revisione",
};
const evidenceBasis = new Map([
  ["assumed", "Indicativa"], ["declared", "Dichiarata"], ["measured", "Misurata"], ["imported", "Importata"],
]);
const warningsByMessage = new Map([
  ["Promoted frame to assembly with generic wheel assumptions.", "Il telaio diventa un assieme. Le ruote aggiunte partono da quote generiche."],
  ["Added generic front_end assumptions.", "L’avantreno viene aggiunto con quote generiche per le parti rimanenti."],
  ["Added generic seating assumptions.", "La seduta viene aggiunta con quote generiche per la parte rimanente."],
  ["Added generic drivetrain assumptions.", "La trasmissione viene aggiunta con quote generiche per le parti rimanenti."],
  ["Chain pitch is shared by chainrings and cassette; chain compatibility is not verified.", "Corone e cassetta condividono il passo della catena. La compatibilità con la catena resta da verificare."],
  ["Front hub fit is not evaluated without a fork.", "La compatibilità del mozzo anteriore resta da valutare quando monti una forcella."],
  ["Front hub fit checks OLD only; fork axle diameter is unknown.", "La verifica del mozzo anteriore riguarda solo la battuta. Il diametro dell’asse della forcella è sconosciuto."],
  ["Rear hub fit checks OLD only; dropout and axle standards are not evaluated.", "La verifica del mozzo posteriore riguarda solo la battuta. Standard di forcellini e asse da verificare."],
]);
const errorMessages = new Map([
  ["Component slot is not present", "La parte selezionata non è montata nel progetto."],
  ["Component id cannot change family across revisions", "Lo stesso codice parte deve appartenere alla stessa famiglia in tutte le revisioni."],
  ["Measured tire dimensions require matching measured evidence and reference", "Le misure dello pneumatico devono indicare lo stesso riferimento dichiarato per la ruota."],
  ["Component chain pitch differs from the existing drivetrain.", "Il passo della catena della parte è diverso da quello della trasmissione montata."],
]);
const projectMetadata = new Set(["/assembly_version", "/constraints", "/conventions", "/evidence", "/frame",
  "/geometry", "/origin_format", "/schema_version", "/units"]);

const collection = (presets) => ({library_version: libraryVersion, presets});
const keyOf = ({id, revision}) => JSON.stringify([id, revision]);

function canonical(value) {
  if (Array.isArray(value)) return "[" + value.map(canonical).join(",") + "]";
  if (value && typeof value === "object") {
    return "{" + Object.keys(value).sort().map((key) => JSON.stringify(key) + ":" + canonical(value[key])).join(",") + "}";
  }
  return JSON.stringify(value);
}

function shortCode(name) {
  return name.normalize("NFKD").replace(/\p{Mark}/gu, "").toLowerCase().replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "").slice(0, 64).replace(/-$/g, "") || "parte";
}

function describeChange(path) {
  const names = path.split("/").filter(Boolean).map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
  const index = names.findIndex((part) => /^\d+$/.test(part));
  if (index > 0 && ["chainrings", "cassette"].includes(names[index - 1])) {
    return [names[index - 1] === "chainrings" ? "Corona " : "Pignone ", Number(names[index]) + 1,
      " · ", changeLabels[names.at(-1)]].join("");
  }
  if (names[0] === "parameters") names.shift();
  return names.slice(-2).map((part) => changeLabels[part] ?? part.replace(/_(mm|deg|rpm)$/, "").replaceAll("_", " ")).join(" · ");
}

function showValue(value, path) {
  if (value === null || value === undefined) return "—";
  if (typeof value === "boolean") return value ? "Sì" : "No";
  if (typeof value === "number") {
    const frameGeometry = path.startsWith("/frame/geometry/");
    const unit = path.endsWith("_deg") || (frameGeometry && path.endsWith("_angle")) ? "°"
      : path.endsWith("_rpm") ? " rpm"
      : path.endsWith("_mm") || frameGeometry || /\/(fork_length|fork_offset|lower_headset_stack)$/.test(path) ? " mm" : "";
    return value.toLocaleString("it-IT", {maximumFractionDigits: 3}) + unit;
  }
  if (Array.isArray(value)) {
    if (value.every((item) => typeof item !== "object" || Number.isFinite(item?.teeth))) {
      return value.map((item) => typeof item === "object" ? showValue(item.teeth, "") + " denti" : showValue(item, path)).join(", ");
    }
    return value.length + " elementi";
  }
  if (typeof value === "object") return value.name && value.revision ? value.name + " · rev. " + value.revision : "Presente";
  if (path.endsWith("/tire_basis")) return evidenceBasis.get(value) ?? String(value);
  if (path.endsWith("/handlebar_kind")) return ({flat: "Dritto", drop: "A piega"})[value] ?? String(value);
  if (path.endsWith("/post_kind")) return ({rigid: "Rigido", dropper: "Telescopico"})[value] ?? String(value);
  return String(value);
}

function reviewRow(path, text, evidence) {
  const row = document.createElement("div");
  const label = document.createElement("dt");
  label.textContent = describeChange(path);
  const value = document.createElement("dd");
  value.textContent = text;
  if (evidence) {
    const source = document.createElement("small");
    const note = evidence.note === "Extracted from project; not independently verified."
      ? "Dal progetto. Verifica indipendente assente." : evidence.note;
    source.textContent = [evidenceBasis.get(evidence.basis), evidence.reference, note].filter(Boolean).join(" · ");
    value.append(source);
  }
  row.append(label, value);
  return row;
}

function parameterRows(value, evidence, path = "/parameters") {
  if (value !== null && typeof value === "object") {
    return Object.entries(value).flatMap(([key, item]) =>
      parameterRows(item, evidence, path + "/" + key.replaceAll("~", "~0").replaceAll("/", "~1")));
  }
  return [reviewRow(path, showValue(value, path), evidence[path])];
}

function promotedGeometryChanges(before, after) {
  if (before.frame || !after.frame) return [];
  const original = before.geometry;
  const updated = after.frame.geometry;
  return Object.entries(original).filter(([key, value]) =>
    typeof value === "number" && Number.isFinite(updated[key]) && value !== updated[key]
  ).map(([key, value]) => ({path: "/frame/geometry/" + key, before: value, after: updated[key]}));
}

export function bindComponentLibrary({currentDocument, request, applyDocument, download}) {
  const byId = (id) => document.getElementById(id);
  const dialog = byId("component-library");
  const open = byId("open-component-library");
  const controls = byId("library-fields");
  const close = byId("close-component-library");
  const load = byId("library-load");
  const family = byId("library-family");
  const slot = byId("library-slot");
  const search = byId("library-search");
  const presetSelect = byId("library-preset");
  const preview = byId("library-preview");
  const confirm = byId("library-confirm");
  const review = byId("library-review");
  const saveName = byId("library-save-name");
  const saveId = byId("library-save-id");
  const saveRevision = byId("library-save-revision");
  const file = byId("library-file");
  const exportButton = byId("library-export");
  const exportOriginal = byId("library-export-original");
  const choices = new Map();
  const rememberedSlots = new Map();
  let catalog;
  let personal = [];
  let bindings = new Map();
  let proposal;
  let projectReady = false;
  let busy = false;
  let needsLoad = true;
  let savedLibraryLoaded = false;
  let storageReadable = true;
  let savedText;
  let automaticCode = "";

  function status(message = "") {
    byId("library-status").textContent = message;
  }

  function error(message = "") {
    const box = byId("library-error");
    box.textContent = message;
    box.hidden = !message;
  }

  function storageNotice(message) {
    const note = byId("library-storage-note");
    note.textContent = message;
    note.hidden = !message;
  }

  function syncActions() {
    controls.disabled = busy || needsLoad;
    close.disabled = busy;
    load.hidden = busy || !needsLoad;
    preview.disabled = !choices.has(presetSelect.value);
    confirm.disabled = !proposal;
    exportButton.disabled = !personal.length;
    dialog.setAttribute("aria-busy", String(busy));
  }

  function invalidateReview() {
    proposal = undefined;
    review.hidden = true;
    syncActions();
  }

  async function run(action) {
    if (busy) return;
    busy = true;
    error();
    syncActions();
    let focus;
    try {
      focus = await action();
    } catch (failure) {
      status();
      error(errorMessages.get(failure.message) ?? failure.message);
      focus = byId("library-error");
    } finally {
      busy = false;
      syncActions();
    }
    if (dialog.open) focus?.focus();
  }

  function selectedPreset() {
    return choices.get(presetSelect.value);
  }

  function syncSelection() {
    const choice = selectedPreset();
    const note = byId("library-selection");
    note.textContent = choice
      ? [choice.preset.name, "Revisione " + choice.preset.revision, choice.personal ? "Personale" : "Inclusa", "Modello di ingombro"].join(" · ")
      : "Nessuna parte corrispondente.";
    const binding = bindings.get(slot.value);
    byId("library-save-target").textContent = "Destinazione da salvare · " + (destinations[slot.value] ?? slot.value);
    const bound = byId("library-binding");
    bound.hidden = !binding;
    if (binding) {
      const state = {
        matching: "Corrisponde alla revisione applicata",
        modified: "Modificata nel progetto",
        unsupported_generator: "Versione della geometria non disponibile",
      }[binding.status];
      bound.textContent = ["Nel progetto", binding.preset.name, "Revisione " + binding.preset.revision, state].filter(Boolean).join(" · ");
    }
    syncActions();
  }

  function updateChoices(preferred = presetSelect.value) {
    choices.clear();
    presetSelect.replaceChildren();
    const term = search.value.trim().toLocaleLowerCase("it-IT");
    for (const [items, isPersonal, label] of [[catalog.presets, false, "Incluse"], [personal, true, "Personali"]]) {
      const group = document.createElement("optgroup");
      group.label = label;
      for (const preset of items.filter((item) => item.family === family.value &&
        item.name.toLocaleLowerCase("it-IT").includes(term)).sort((a, b) => a.name.localeCompare(b.name, "it-IT") || b.revision - a.revision)) {
        const key = keyOf(preset);
        group.append(new Option(preset.name + " · rev. " + preset.revision, key));
        choices.set(key, {preset, personal: isPersonal});
      }
      if (group.children.length) presetSelect.append(group);
    }
    if (choices.has(preferred)) presetSelect.value = preferred;
    syncSelection();
  }

  function updateFamily() {
    const current = catalog.families.find((item) => item.family === family.value);
    slot.replaceChildren(...current.slots.map((id) => new Option(destinations[id] ?? id, id)));
    if (current.slots.includes(rememberedSlots.get(current.family))) slot.value = rememberedSlots.get(current.family);
    byId("library-slot-label").hidden = current.slots.length === 1;
    family.parentElement.classList.toggle("wide", current.slots.length === 1);
    updateChoices();
  }

  function mergePresets(additions) {
    const known = new Map(catalog.presets.map((preset) => [keyOf(preset), preset]));
    const next = [...personal];
    for (const preset of personal) known.set(keyOf(preset), preset);
    for (const preset of additions) {
      const key = keyOf(preset);
      if (known.has(key)) {
        if (canonical(known.get(key)) !== canonical(preset)) {
          throw new Error("La parte “" + preset.id + "” ha già una revisione " + preset.revision +
            " con dati diversi. Scegli una nuova revisione o correggi il file prima di importarlo.");
        }
        continue;
      }
      known.set(key, preset);
      next.push(preset);
    }
    return next;
  }

  async function validateLibrary(library) {
    return (await request("component.validate_library", {library})).library;
  }

  async function validateMerged(presets) {
    await validateLibrary(collection([...catalog.presets, ...presets]));
  }

  async function readSavedLibrary() {
    try {
      savedText = localStorage.getItem(storageKey);
      if (savedText !== null) {
        const saved = await validateLibrary(JSON.parse(savedText));
        const next = mergePresets(saved.presets);
        await validateMerged(next);
        personal = next;
      }
    } catch (failure) {
      if (failure instanceof CoreUnavailableError) throw failure;
      storageReadable = false;
      exportOriginal.hidden = typeof savedText !== "string";
      storageNotice("Impossibile leggere la libreria salvata. Le nuove parti restano in questa scheda. Esportale in JSON prima di chiuderla.");
    }
  }

  async function saveCollection(next) {
    await validateMerged(next);
    personal = next;
    const text = JSON.stringify(collection(next));
    try {
      const persist = () => {
        if (!storageReadable || localStorage.getItem(storageKey) !== savedText) throw new Error();
        localStorage.setItem(storageKey, text);
        savedText = text;
      };
      if (navigator.locks) await navigator.locks.request(storageKey, persist);
      else persist();
      storageNotice("");
      return true;
    } catch {
      storageNotice("Salvataggio nel browser non riuscito. Le parti restano in questa scheda. Esportale in JSON prima di chiuderla.");
      return false;
    }
  }

  function loadForProject() {
    return run(async () => {
      status("Caricamento della libreria…");
      if (!catalog) {
        catalog = await request("component.library", {});
        family.replaceChildren(...catalog.families.map(({family: id, label}) => new Option(families[id] ?? label ?? id, id)));
      }
      if (!savedLibraryLoaded) {
        await readSavedLibrary();
        savedLibraryLoaded = true;
      }
      const inspection = await request("component.inspect", {document: currentDocument()});
      bindings = new Map(inspection.bindings.map((binding) => [binding.slot, binding]));
      needsLoad = false;
      updateFamily();
      status();
      return family;
    });
  }

  open.addEventListener("click", () => {
    invalidateReview();
    needsLoad = true;
    dialog.showModal();
    loadForProject();
  });
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
  load.addEventListener("click", loadForProject);
  family.addEventListener("change", () => {
    invalidateReview();
    updateFamily();
  });
  slot.addEventListener("change", () => {
    rememberedSlots.set(family.value, slot.value);
    invalidateReview();
    syncSelection();
  });
  search.addEventListener("input", () => {
    invalidateReview();
    updateChoices();
  });
  presetSelect.addEventListener("change", () => {
    invalidateReview();
    syncSelection();
  });

  preview.addEventListener("click", () => run(async () => {
    invalidateReview();
    status("Verifica della parte in corso…");
    const choice = selectedPreset();
    const base = currentDocument();
    const destination = slot.value;
    const result = await request("component.apply", {document: base, slot: destination, preset: choice.preset});
    proposal = result.changes.length ? {base, document: result.document} : undefined;
    byId("library-review-target").textContent =
      destinations[destination] + " · " + choice.preset.name + " · Revisione " + choice.preset.revision;
    const warnings = byId("library-warnings");
    warnings.replaceChildren(...result.warnings.map((warning) => {
      const item = document.createElement("li");
      const message = typeof warning === "string" ? warning : warning.message;
      item.textContent = warningsByMessage.get(message) ?? message;
      return item;
    }));
    warnings.hidden = !warnings.children.length;
    const visibleChanges = [
      ...promotedGeometryChanges(base, result.document),
      ...result.changes.filter(({path}) => !projectMetadata.has(path) &&
        !path.startsWith("/component_presets") && !path.startsWith("/frame/evidence/")),
    ];
    const rows = visibleChanges.map(({path, before, after}) => {
      const text = before === null && after && typeof after === "object" && !Array.isArray(after)
        ? "Aggiunta all’assieme" : "Da " + showValue(before, path) + " a " + showValue(after, path);
      return reviewRow(path, text);
    });
    if (result.changes.some(({path}) => path.startsWith("/component_presets"))) {
      rows.push(reviewRow("/component_presets", "Da " + showValue(base.component_presets?.[destination], "") +
        " a " + showValue(choice.preset, "")));
    }
    byId("library-changes").replaceChildren(...rows);
    byId("library-parameters-details").open = false;
    byId("library-parameters").replaceChildren(...parameterRows(choice.preset.parameters, choice.preset.evidence));
    status(proposal ? "" : "La parte corrisponde già alla revisione selezionata.");
    review.hidden = false;
    return byId("library-review-title");
  }));

  confirm.addEventListener("click", async () => {
    if (busy || !proposal) return;
    if (!projectReady || proposal.base !== currentDocument()) {
      invalidateReview();
      error("Il progetto è cambiato. Ripeti la verifica prima di applicare la parte.");
      byId("library-error").focus();
      return;
    }
    busy = true;
    error();
    status("Applicazione della parte…");
    syncActions();
    try {
      await applyDocument(proposal.document, () => {
        invalidateReview();
        dialog.close();
        open.focus();
      }, (failure) => {
        if (!dialog.open) dialog.showModal();
        status();
        error(failure.message);
        byId("library-error").focus();
      });
    } finally {
      busy = false;
      syncActions();
    }
  });

  saveName.addEventListener("input", () => {
    if (!saveId.value || saveId.value === automaticCode) {
      automaticCode = shortCode(saveName.value);
      saveId.value = saveName.value.trim() ? automaticCode : "";
    }
  });
  byId("library-save-form").addEventListener("submit", (event) => {
    event.preventDefault();
    run(async () => {
      status("Salvataggio della parte…");
      const {preset} = await request("component.extract", {
        document: currentDocument(), slot: slot.value, id: saveId.value.trim(), name: saveName.value.trim(),
        revision: saveRevision.valueAsNumber,
      });
      const next = mergePresets([preset]);
      const persisted = await saveCollection(next);
      invalidateReview();
      search.value = "";
      updateChoices(keyOf(preset));
      status(persisted ? "Parte salvata nella libreria personale." : "Parte disponibile in questa scheda.");
      return byId("library-status");
    });
  });
  byId("library-import").addEventListener("click", () => file.click());
  file.addEventListener("change", () => {
    const selected = file.files[0];
    file.value = "";
    if (!selected) return;
    run(async () => {
      let parsed;
      try {
        parsed = JSON.parse(await selected.text());
      } catch {
        throw new Error("Seleziona un file di libreria JSON valido.");
      }
      status("Verifica del file di libreria…");
      const incoming = await validateLibrary(parsed);
      const next = mergePresets(incoming.presets);
      const count = next.length - personal.length;
      const persisted = await saveCollection(next);
      invalidateReview();
      updateChoices();
      status(count === 0 ? "La libreria contiene già queste revisioni."
        : (count === 1 ? "Una parte aggiunta." : count + " parti aggiunte.") +
          (persisted ? "" : " Le aggiunte restano in questa scheda."));
      return byId("library-status");
    });
  });
  exportButton.addEventListener("click", () => {
    download(JSON.stringify(collection(personal), null, 2) + "\n", "application/json", "bikecraft-libreria.json");
    status("File della libreria pronto per il download.");
  });
  exportOriginal.addEventListener("click", () => {
    download(savedText, "application/json", "bikecraft-libreria-originale.json");
    status("Copia originale pronta per il download.");
  });

  return {
    dialog,
    setReady(ready) {
      projectReady = ready;
      open.disabled = !ready;
    },
  };
}
