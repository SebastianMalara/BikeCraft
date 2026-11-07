const preferenceKey = "bikecraft.construction.columns.v1";
const fileLimit = 512_000;
const totalLimit = 32_000_000;

export function bindConstructionExport({dialog, current, download, request, onCoreError}) {
  const $ = selector => dialog.querySelector(selector);
  const panel = $("#construction-export");
  const fields = $("#construction-fields");
  const groups = $("#construction-field-groups");
  const includeCurrent = $("#construction-current");
  const files = $("#construction-files");
  const folder = $("#construction-folder");
  const selection = $("#construction-selection");
  const reset = $("#construction-reset");
  const clear = $("#construction-clear");
  const save = $("#construction-download");
  const status = $("#construction-status");
  let definitions;
  let selected = [];
  let pending = false;
  let opening = 0;
  let maxDocuments = 1000;

  function checkedFields() {
    return Array.from(groups.querySelectorAll("input:checked"), input => input.value);
  }

  function sync() {
    const columns = checkedFields().length;
    $("#construction-fields-title").textContent = definitions ? "Scegli colonne · " + columns : "Scegli colonne";
    selection.textContent = selected.length === 0 ? "Nessun altro progetto selezionato."
      : selected.length === 1 ? selected[0].name : selected.length + " progetti selezionati.";
    const count = selected.length + Number(includeCurrent.checked);
    $("#construction-plan").textContent = definitions
      ? count + (count === 1 ? " progetto" : " progetti") + " · " + columns + (columns === 1 ? " quota" : " quote")
      : "";
    for (const control of [files, folder, includeCurrent, ...groups.querySelectorAll("input")]) control.disabled = pending;
    reset.disabled = pending || !definitions;
    clear.disabled = pending || selected.length === 0;
    save.disabled = pending || !columns || count === 0 || count > maxDocuments;
  }

  function storedFields() {
    try {
      const ids = JSON.parse(localStorage.getItem(preferenceKey));
      return Array.isArray(ids) && ids.every(id => typeof id === "string") ? new Set(ids) : null;
    } catch {
      return null;
    }
  }

  function storeFields() {
    try {
      const columns = checkedFields();
      if (columns.length) localStorage.setItem(preferenceKey, JSON.stringify(columns));
    } catch {
      // Export is available when local storage is unavailable.
    }
  }

  function renderFields() {
    const stored = storedFields();
    const sections = new Map();
    for (const field of definitions) {
      if (!sections.has(field.group)) {
        const disclosure = document.createElement("details");
        const summary = document.createElement("summary");
        summary.textContent = field.group;
        disclosure.open = sections.size === 0;
        const section = document.createElement("div");
        section.setAttribute("role", "group");
        section.setAttribute("aria-label", field.group);
        disclosure.append(summary, section);
        groups.append(disclosure);
        sections.set(field.group, section);
      }
      const label = document.createElement("label");
      label.className = "choice";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.value = field.id;
      input.checked = stored ? stored.has(field.id) : field.default;
      label.append(input, " " + field.label + " (" + field.unit + ")");
      sections.get(field.group).append(label);
    }
    if (!checkedFields().length) setDefaults();
  }

  function setDefaults() {
    const defaults = new Set(definitions.filter(field => field.default).map(field => field.id));
    for (const input of groups.querySelectorAll("input")) input.checked = defaults.has(input.value);
  }

  async function loadCatalog() {
    if (!panel.open || pending || definitions) return;
    const ticket = opening;
    pending = true;
    sync();
    status.textContent = "Caricamento delle quote…";
    try {
      const data = await request("studio.construction_fields", {});
      definitions = data.fields;
      maxDocuments = data.max_documents;
      renderFields();
      if (dialog.open && opening === ticket) status.textContent = "";
    } catch (error) {
      if (dialog.open && opening === ticket) status.textContent = error.message;
      onCoreError(error);
    } finally {
      pending = false;
      sync();
    }
  }

  function choose(input, fromFolder) {
    let incoming = Array.from(input.files);
    if (fromFolder) {
      incoming = incoming.filter(file => /\.json$/i.test(file.name) && file.webkitRelativePath.split("/").length === 2);
      incoming.sort((a,b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase(), "en")
        || a.name.localeCompare(b.name, "en"));
    }
    input.value = "";
    const count = incoming.length + Number(includeCurrent.checked);
    if (!incoming.length) {
      status.textContent = "La selezione non contiene progetti JSON.";
    } else if (count > maxDocuments || incoming.reduce((sum,file) => sum + file.size, 0) > totalLimit) {
      status.textContent = "Scegli fino a " + maxDocuments + " progetti e 32 MB complessivi.";
    } else {
      selected = incoming;
      status.textContent = "";
    }
    sync();
  }

  panel.addEventListener("toggle", loadCatalog);
  dialog.addEventListener("close", () => {
    opening++;
    panel.open = false;
    fields.open = false;
    $("#construction-projects").open = false;
    includeCurrent.checked = true;
    selected = [];
    status.textContent = "";
    sync();
  });
  groups.addEventListener("change", () => {
    storeFields();
    status.textContent = "";
    sync();
  });
  reset.addEventListener("click", () => {
    setDefaults();
    status.textContent = "";
    storeFields();
    sync();
  });
  files.addEventListener("change", () => choose(files, false));
  folder.addEventListener("change", () => choose(folder, true));
  includeCurrent.addEventListener("change", () => {
    status.textContent = selected.length + Number(includeCurrent.checked) > maxDocuments
      ? "Scegli fino a " + maxDocuments + " progetti." : "";
    sync();
  });
  clear.addEventListener("click", () => {
    selected = [];
    status.textContent = "";
    sync();
    files.focus();
  });

  save.addEventListener("click", async () => {
    if (save.disabled) return;
    const ticket = opening;
    const columns = checkedFields();
    const documents = includeCurrent.checked ? [current()] : [];
    const labels = includeCurrent.checked ? ["Progetto aperto"] : [];
    const active = () => dialog.open && opening === ticket;
    pending = true;
    sync();
    status.textContent = "Preparazione della tabella…";
    try {
      for (const file of selected) {
        if (!active()) return;
        if (file.size > fileLimit) throw new Error(file.name + " · Il file supera 512 kB.");
        try {
          documents.push(JSON.parse(await file.text()));
          labels.push(file.name);
        } catch {
          throw new Error(file.name + " · Il file JSON non è leggibile.");
        }
      }
      if (!active()) return;
      const result = await request("studio.construction", {documents, fields:columns});
      if (!active()) return;
      download(result.csv, "text/csv;charset=utf-8", result.filename);
      status.textContent = result.rows.length + (result.rows.length === 1 ? " progetto" : " progetti") + " · CSV pronto.";
    } catch (error) {
      if (!active()) return;
      const index = /^Progetto (\d+)\./.exec(error.message)?.[1];
      const label = index ? labels[Number(index) - 1] : undefined;
      status.textContent = label ? label + " · " + error.message : error.message;
      onCoreError(error);
    } finally {
      pending = false;
      sync();
      if (active() && document.activeElement === document.body) save.focus();
    }
  });
}
