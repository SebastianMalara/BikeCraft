const descriptions = {
  project: "Sostituisce il progetto intero, compresi nome, geometria e componenti.",
  geometry: "Sostituisce forma e quote del telaio. Conserva nome, blocchi e componenti.",
  components: "Sostituisce ruote, componenti e accessori. Conserva telaio e dati di massa.",
  dimensions: "Sostituisce le quote del disegno. Conserva geometria, componenti e note.",
  notes: "Sostituisce le note del disegno. Conserva geometria, componenti e quote.",
  appearance: "Sostituisce colori e decal. Conserva quote e componenti.",
  visibility: "Sostituisce i filtri di Parti visibili nelle tre proiezioni. Il progetto resta intatto.",
  sheet: "Sostituisce i campi di Tavola in scala. Il progetto resta intatto.",
  rider: "Sostituisce le impostazioni salvate del manichino in un assieme. Conserva telaio e componenti.",
};

export function bindProjectTemplates({entry, dialog, extract, apply, download, isAssembly}) {
  const get = id => dialog.querySelector("#template-" + id);
  const form = dialog.querySelector("form");
  const kind = get("kind");
  let ready = false;
  let busy = false;
  let reading = false;
  let candidate;
  let importRevision = 0;

  function error(message = "") {
    get("error").textContent = message;
    get("error").hidden = !message;
    if (message) get("error").focus();
  }

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = busy;
    get("cancel").disabled = busy;
    get("save").disabled = !ready;
    get("apply").disabled = !ready || !candidate || reading;
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  entry.addEventListener("click", () => {
    if (!ready) return;
    candidate = undefined;
    reading = false;
    importRevision++;
    get("export-details").open = false;
    get("summary").textContent = "";
    get("file").value = "";
    for (const value of ["components", "rider"]) {
      kind.querySelector('option[value="' + value + '"]').disabled = !isAssembly();
    }
    if (kind.selectedOptions[0]?.disabled) kind.value = "project";
    get("description").textContent = descriptions[kind.value];
    error();
    sync();
    dialog.showModal();
    get("file").focus();
  });

  get("file").addEventListener("change", async event => {
    const ticket = ++importRevision;
    const file = event.target.files[0];
    candidate = undefined;
    reading = Boolean(file);
    get("summary").textContent = file ? "Lettura del template…" : "";
    error();
    sync();
    if (!file) return;
    try {
      if (file.size > 1_000_000) throw new Error("Il file supera 1 MB.");
      const parsed = JSON.parse(await file.text());
      if (ticket !== importRevision || !dialog.open) return;
      if (!parsed || parsed.template_version !== 1 || !Object.hasOwn(descriptions, parsed.kind) ||
          !Object.hasOwn(parsed, "data") || (parsed.kind === "sheet" && Object.keys(parsed).length !== 3)) {
        throw new Error("File template BikeCraft non valido.");
      }
      const label = [...kind.options].find(option => option.value === parsed.kind).textContent;
      candidate = parsed;
      const description = parsed.kind === "rider" && parsed.data === null
        ? "Rimuove le impostazioni salvate del manichino. Conserva telaio e componenti."
        : descriptions[parsed.kind];
      get("summary").textContent = label + ". " + description;
    } catch (failure) {
      if (ticket !== importRevision || !dialog.open) return;
      event.target.value = "";
      get("summary").textContent = "";
      error(failure instanceof SyntaxError ? "Il file non è un JSON valido." : failure.message);
    } finally {
      if (ticket === importRevision) {
        reading = false;
        sync();
      }
    }
  });

  kind.addEventListener("change", () => {
    get("description").textContent = descriptions[kind.value];
  });

  get("save").addEventListener("click", async () => {
    busy = true;
    error();
    sync();
    try {
      const {template} = await extract(kind.value);
      download(JSON.stringify(template, null, 2) + "\n", "application/json", "bikecraft-" + template.kind + ".template.json");
    } catch (failure) {
      if (dialog.open) error(failure.message);
    } finally {
      busy = false;
      sync();
      if (dialog.open && get("error").hidden) get("save").focus();
    }
  });

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!ready || busy || reading || !candidate) return;
    busy = true;
    error();
    sync();
    try {
      await apply(candidate, close, failure => {
        if (!dialog.open) dialog.showModal();
        candidate = undefined;
        get("file").value = "";
        get("summary").textContent = "";
        error(failure.message);
      });
    } finally {
      busy = false;
      sync();
    }
  });
  get("cancel").addEventListener("click", close);
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    if (!busy) close();
  });
  dialog.addEventListener("close", () => { importRevision++; });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
