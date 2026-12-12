import {bindMessage, text} from "./i18n.js";

const descriptions = {
  project: "template.description.project",
  geometry: "template.description.geometry",
  components: "template.description.components",
  dimensions: "template.description.dimensions",
  notes: "template.description.notes",
  appearance: "template.description.appearance",
  visibility: "template.description.visibility",
  sheet: "template.description.sheet",
  rider: "template.description.rider",
};

export function bindProjectTemplates({entry, dialog, extract, apply, download, isAssembly, browseArchive, saveArchive}) {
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

  function showKind() {
    get("description").textContent = text(descriptions[kind.value]);
    get("save-archive").hidden = kind.value !== "project";
  }

  entry.addEventListener("click", () => {
    if (!ready) return;
    candidate = undefined;
    reading = false;
    importRevision++;
    get("export-details").open = false;
    get("archive-status").hidden = true;
    get("summary").textContent = "";
    get("file").value = "";
    for (const value of ["components", "rider"]) {
      kind.querySelector('option[value="' + value + '"]').disabled = !isAssembly();
    }
    if (kind.selectedOptions[0]?.disabled) kind.value = "project";
    showKind();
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
    get("summary").textContent = file ? text("template.reading") : "";
    error();
    sync();
    if (!file) return;
    try {
      if (file.size > 1_000_000) throw new Error(text("template.tooLarge"));
      const parsed = JSON.parse(await file.text());
      if (ticket !== importRevision || !dialog.open) return;
      if (!parsed || parsed.template_version !== 1 || !Object.hasOwn(descriptions, parsed.kind) ||
          !Object.hasOwn(parsed, "data") || (parsed.kind === "sheet" && Object.keys(parsed).length !== 3)) {
        throw new Error(text("template.invalid"));
      }
      const label = [...kind.options].find(option => option.value === parsed.kind).textContent;
      candidate = parsed;
      const description = parsed.kind === "rider" && parsed.data === null
        ? text("template.removeRider")
        : text(descriptions[parsed.kind]);
      get("summary").textContent = label + ". " + description;
    } catch (failure) {
      if (ticket !== importRevision || !dialog.open) return;
      event.target.value = "";
      get("summary").textContent = "";
      error(failure instanceof SyntaxError ? text("template.invalidJson") : failure.message);
    } finally {
      if (ticket === importRevision) {
        reading = false;
        sync();
      }
    }
  });

  kind.addEventListener("change", showKind);

  get("browse-archive").addEventListener("click", () => {
    close();
    browseArchive();
  });

  async function save(button, work) {
    if (!ready || busy) return;
    busy = true;
    error();
    sync();
    try {
      await work();
    } catch (failure) {
      if (dialog.open) error(failure.message);
    } finally {
      busy = false;
      sync();
      if (dialog.open && get("error").hidden) button.focus();
    }
  }

  get("save").addEventListener("click", event => save(event.currentTarget, async () => {
    const {template} = await extract(kind.value);
    download(JSON.stringify(template, null, 2) + "\n", "application/json", "bikecraft-" + template.kind + ".template.json");
  }));
  get("save-archive").addEventListener("click", event => save(event.currentTarget, async () => {
    const status = get("archive-status");
    status.hidden = true;
    const {created} = await saveArchive();
    bindMessage(status, created ? "archive.saved" : "archive.alreadySaved");
    status.hidden = false;
  }));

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
