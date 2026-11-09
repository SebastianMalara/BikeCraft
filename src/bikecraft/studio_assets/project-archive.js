import {bindAriaLabel, bindMessage, dateTime, plural, text} from "./i18n.js";

export function bindProjectArchive({entry, dialog, current, request, openRevision, compareRevision, shareRevision, saved, download}) {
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

  function error(message = "") {
    get("error").textContent = message;
    get("error").hidden = !message;
    if (message) get("error").focus();
  }

  function reportFailure(failure) {
    const message = failure?.status === 404 ? text("archive.missing")
      : failure?.status === 503 ? text("archive.unavailable") : failure?.message;
    error(message);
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
      reportFailure(failure);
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
    details.textContent = text("archive." + entry.kind) + " · " + dateTime(entry.archived_at) +
      " · " + entry.revision.slice(0,12);
    const actions = document.createElement("div");
    actions.className = "actions";
    for (const [label, action] of [
      ["archive.open", () => openRevision(entry.revision, error)],
      ["archive.compare", async button => {
        const {document} = await request("get", {revision:entry.revision});
        dialog.close();
        compareRevision(document, entry.revision, () => {
          dialog.showModal();
          button.focus();
        });
      }],
      ["archive.share", async button => {
        const {document} = await request("get", {revision:entry.revision});
        if (!dialog.open) return;
        dialog.close();
        const restore = () => {
          dialog.showModal();
          if (button.isConnected) button.focus();
        };
        try { shareRevision(document, entry, restore); }
        catch (failure) { restore(); throw failure; }
      }],
      ["archive.download", async () => {
        const {document} = await request("get", {revision:entry.revision});
        download(JSON.stringify(document) + "\n", "application/json", "bikecraft-" + entry.revision.slice(0,12) + ".json");
        get("status").textContent = text("archive.downloadReady");
      }],
    ]) {
      const button = document.createElement("button");
      button.type = "button";
      bindMessage(button, label);
      bindAriaLabel(button, "archive.action", () => ({action:text(label), name:entry.name, revision:entry.revision.slice(0,12)}));
      button.addEventListener("click", async () => {
        await perform(() => action(button));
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
      ? plural("archive.count", list.children.length)
      : text(query ? "archive.noMatch" : "archive.empty"));
  }

  entry.addEventListener("click", () => {
    query = "";
    before = null;
    get("query").value = "";
    list.replaceChildren();
    get("status").textContent = text("archive.loading");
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
      const message = text(result.created ? "archive.saved" : "archive.alreadySaved");
      get("status").textContent = message;
      await load({message, requestedQuery:""});
      get("query").value = "";
    }).then(() => {
      if (archived && !get("error").hidden) {
        error(text("archive.saved") + " " + get("error").textContent);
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
