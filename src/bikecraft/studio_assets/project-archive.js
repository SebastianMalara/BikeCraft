const dateFormat = new Intl.DateTimeFormat("it-IT", {dateStyle:"short", timeStyle:"short"});
const kinds = {frame:"Telaio", assembly:"Assieme"};

export function bindProjectArchive({entry, dialog, current, request, openRevision, saved, download}) {
  const get = id => dialog.querySelector("#archive-" + id);
  const list = get("list");
  let ready = false;
  let busy = false;
  let query = "";
  let before = null;

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = busy || !ready;
    get("close").disabled = busy;
    get("more").hidden = before === null;
    dialog.setAttribute("aria-busy", String(busy));
  }

  function error(text = "") {
    get("error").textContent = text;
    get("error").hidden = !text;
    if (text) get("error").focus();
  }

  async function perform(work) {
    if (!ready || busy) return;
    busy = true;
    error();
    sync();
    try {
      await work();
    } catch (failure) {
      get("status").textContent = "";
      error(failure.message);
    } finally {
      busy = false;
      sync();
    }
  }

  function add(entry) {
    const row = document.createElement("li");
    row.className = "archive-row";
    const title = document.createElement("strong");
    title.textContent = entry.name;
    const details = document.createElement("small");
    details.textContent = kinds[entry.kind] + " · " + dateFormat.format(new Date(entry.archived_at)) +
      " · " + entry.revision.slice(0,12);
    const actions = document.createElement("div");
    actions.className = "actions";
    for (const [label, action] of [
      ["Apri", () => openRevision(entry.revision, error)],
      ["Scarica JSON", async () => {
        const {document} = await request("get", {revision:entry.revision});
        download(JSON.stringify(document) + "\n", "application/json", "bikecraft-" + entry.revision.slice(0,12) + ".json");
        get("status").textContent = "Revisione pronta per il download.";
      }],
    ]) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = label;
      button.setAttribute("aria-label", label + " · " + entry.name + " · " + entry.revision.slice(0,12));
      button.addEventListener("click", async () => {
        await perform(action);
        if (dialog.open && get("error").hidden) button.focus();
      });
      actions.append(button);
    }
    row.append(title, details, actions);
    list.append(row);
  }

  async function load({append = false, message = "", requestedQuery = query} = {}) {
    const page = await request("list", {query:requestedQuery, before:append ? before : null});
    query = requestedQuery;
    before = page.next_before;
    if (!append) list.replaceChildren();
    for (const entry of page.entries) add(entry);
    get("status").textContent = message || (list.children.length
      ? `${list.children.length} revisioni visualizzate.`
      : query ? "Nessuna revisione corrisponde alla ricerca." : "L’archivio è vuoto.");
  }

  entry.addEventListener("click", () => {
    query = "";
    before = null;
    get("query").value = "";
    list.replaceChildren();
    get("status").textContent = "Caricamento dell’archivio…";
    dialog.showModal();
    perform(async () => {
      await load();
    }).then(() => {
      if (dialog.open && get("error").hidden) get("query").focus();
    });
  });
  get("search").addEventListener("submit", event => {
    event.preventDefault();
    perform(() => load({requestedQuery:get("query").value.trim()})).then(() => {
      if (get("error").hidden) get("query").focus();
    });
  });
  get("more").addEventListener("click", () => {
    const firstNew = list.children.length;
    perform(() => load({append:true})).then(() => {
      if (get("error").hidden) list.children[firstNew]?.querySelector("button")?.focus();
    });
  });
  get("save").addEventListener("click", () => {
    const document = current();
    if (!document) return;
    let archived = false;
    perform(async () => {
      const result = await request("save", {document});
      archived = true;
      saved(document);
      const message = result.created ? "Revisione archiviata." : "Questa revisione è già archiviata.";
      get("status").textContent = message;
      await load({message, requestedQuery:""});
      get("query").value = "";
    }).then(() => {
      if (archived && !get("error").hidden) {
        error("Revisione archiviata. " + get("error").textContent);
      } else if (get("error").hidden) {
        get("save").focus();
      }
    });
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (busy) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
