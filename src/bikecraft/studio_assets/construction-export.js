import {bindAriaLabel, bindMessage, number, plural, text} from "./i18n.js";

const groupKeys = new Map([
  ["Telaio", "construction.group.frame"],
  ["Quote a terra", "construction.group.ground"],
  ["Forcella e ruote", "construction.group.wheels"],
]);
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
    bindMessage($("#construction-fields-title"), definitions ? "construction.columnCount" : "export.columns",
      () => ({count:number(columns, 0)}));
    bindMessage(selection, selected.length === 0 ? "export.noOtherProjects" : null);
    if (selected.length === 1) selection.textContent = selected[0].name;
    if (selected.length > 1) {
      bindMessage(selection, "construction.selection", () => ({projects:plural("construction.selected", selected.length)}));
    }
    const count = selected.length + Number(includeCurrent.checked);
    bindMessage($("#construction-plan"), definitions ? "construction.plan" : null, () => ({
      projects:plural("construction.projects", count), columns:plural("construction.columns", columns),
    }));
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
        const groupKey = groupKeys.get(field.group);
        bindMessage(summary, groupKey);
        disclosure.open = sections.size === 0;
        const section = document.createElement("div");
        section.setAttribute("role", "group");
        bindAriaLabel(section, groupKey);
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
      bindMessage(label, "construction.field." + field.id);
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
    status.textContent = text("construction.loading");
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
      status.textContent = text("construction.empty");
    } else if (count > maxDocuments || incoming.reduce((sum,file) => sum + file.size, 0) > totalLimit) {
      status.textContent = text("construction.fileLimits", {count:number(maxDocuments, 0)});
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
      ? text("construction.countLimit", {count:number(maxDocuments, 0)}) : "";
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
    const labels = includeCurrent.checked ? [text("construction.openProject")] : [];
    const active = () => dialog.open && opening === ticket;
    pending = true;
    sync();
    status.textContent = text("construction.preparing");
    try {
      for (const file of selected) {
        if (!active()) return;
        if (file.size > fileLimit) throw new Error(text("construction.tooLarge", {file:file.name}));
        try {
          documents.push(JSON.parse(await file.text()));
          labels.push(file.name);
        } catch {
          throw new Error(text("construction.invalidJson", {file:file.name}));
        }
      }
      if (!active()) return;
      const result = await request("studio.construction", {documents, fields:columns});
      if (!active()) return;
      download(result.csv, "text/csv;charset=utf-8", result.filename);
      status.textContent = text("construction.ready", {projects:plural("construction.projects", result.rows.length)});
    } catch (error) {
      if (!active()) return;
      const problem = error.details?.[0];
      const row = /^\/payload\/documents\/(\d+)(\/.*)?$/.exec(problem?.path);
      const label = row ? labels[Number(row[1])] : undefined;
      const path = row?.[2];
      status.textContent = error.message;
      if (label) {
        status.textContent = document.documentElement.lang === "it" ? label + " · " + error.message
          : text(path ? "construction.invalidProjectField" : "construction.invalidProject", {file:label, path});
      }
      onCoreError(error);
    } finally {
      pending = false;
      sync();
      if (active() && document.activeElement === document.body) save.focus();
    }
  });
}
