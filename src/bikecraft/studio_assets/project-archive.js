import {bindAriaLabel, bindMessage, dateTime, plural, text} from "./i18n.js";

export function bindProjectArchive({entry, dialog, current, request, publicRequest, openPublic, openRevision, compareRevision, shareRevision, saved, download, workspace}) {
  const get = id => dialog.querySelector("#archive-" + id);
  const list = get("list");
  let ready = false;
  let busy = false;
  let query = "";
  let before = null;
  const copy = document.createElement("button");
  if (workspace) {
    copy.type = "button";
    copy.id = "archive-private-copy";
    get("save").after(copy);
    dialog.querySelector("[data-l10n='archive.help']").hidden = true;
  }

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = busy || !ready;
    get("close").disabled = busy;
    get("more").hidden = before === null;
    if (workspace) {
      const active = workspace.active();
      get("save").disabled = active?.role === "read";
      copy.hidden = !active;
      copy.textContent = workspace.local("saveCopy") ?? "";
    }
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
      " · " + entry.revision.slice(0,12) + (workspace ? " · " + workspace.local(entry.role) : "");
    const actions = document.createElement("div");
    actions.className = "actions";
    for (const [label, action] of [
      ["archive.open", () => openRevision(entry.revision, error)],
      ["archive.compare", async button => {
        const {document} = await request("get", {revision:entry.revision});
        clearOwner(); dialog.close();
        compareRevision(document, entry.revision, () => {
          dialog.showModal();
          button.focus();
        });
      }],
      ["archive.share", async button => {
        const {document} = await request("get", {revision:entry.revision});
        if (!dialog.open) return;
        clearOwner(); dialog.close();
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
      if (workspace && label === "archive.share") continue;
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
    if (workspace && entry.role === "owner") {
      const sharing = document.createElement("button");
      sharing.type = "button";
      sharing.textContent = workspace.local("share");
      sharing.setAttribute("aria-label", sharing.textContent + " · " + entry.name);
      sharing.addEventListener("click", () => perform(() => workspace.sharing(entry, sharing)));
      actions.append(sharing);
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
    clearOwner();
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
  function save(privateCopy, control) {
    const document = current();
    if (!document) return;
    let archived = false;
    perform(async () => {
      const revision = !privateCopy && workspace?.active()?.revision;
      const result = await request("save", revision ? {document, revision} : {document});
      archived = true;
      saved(document, result.entry);
      const message = text(result.created ? "archive.saved" : "archive.alreadySaved");
      get("status").textContent = message;
      await load({message, requestedQuery:""});
      get("query").value = "";
    }).then(() => {
      if (archived && !get("error").hidden) {
        error(text("archive.saved") + " " + get("error").textContent);
      } else if (get("error").hidden) {
        (control.hidden ? get("save") : control).focus();
      }
    });
  }
  get("save").addEventListener("click", () => save(false, get("save")));
  copy.addEventListener("click", () => save(true, copy));
  const publicQuery = get("public-query");
  const publicResults = get("public-results");
  const publicOpen = get("public-open");
  const publicStatus = get("public-status");
  const ownerToken = get("public-owner");
  const publicTitle = get("public-title");
  const reviewDocument = get("public-document");
  const reviewed = get("public-reviewed");
  const confirmation = get("public-confirm");
  const publish = get("public-publish");
  const unpublish = get("public-unpublish");
  const manageStatus = get("public-manage-status");
  const publicUrl = get("public-url");
  let prepared = null;
  function syncManagement() {
    publish.disabled = !prepared || !ownerToken.value || !publicTitle.value.trim() || !reviewed.checked || confirmation.value !== "PUBLIC";
    unpublish.disabled = !publicResults.value || !ownerToken.value;
  }
  for (const input of [ownerToken, publicTitle, reviewed, confirmation]) input.addEventListener("input", syncManagement);
  function clearPublicResults() {
    publicResults.replaceChildren(); publicResults.disabled = true; publicOpen.disabled = true;
    publicStatus.textContent = ""; syncManagement();
  }
  publicQuery.addEventListener("input", clearPublicResults);
  publicResults.addEventListener("change", () => { publicOpen.disabled = !publicResults.value; syncManagement(); });
  get("public-search").addEventListener("click", () => perform(async () => {
    clearPublicResults();
    try {
      const result = await publicRequest("search", {query:publicQuery.value});
      if (result.snapshots.length) publicResults.add(new Option(text("publicArchive.choose"), ""));
      for (const item of result.snapshots) publicResults.add(new Option(item.title + " · " + dateTime(item.created_at * 1000), item.id));
      publicResults.disabled = !result.snapshots.length;
      publicStatus.textContent = text(result.snapshots.length ? "publicArchive.found" : "publicArchive.empty", {count:result.snapshots.length});
    } catch { error(text("publicArchive.error")); }
  }).then(() => { if (!publicResults.disabled && dialog.open && get("error").hidden) publicResults.focus(); }));
  publicOpen.addEventListener("click", () => perform(async () => {
    if (!publicResults.value) return;
    try {
      const {documentJson} = await publicRequest("fetch", {id:publicResults.value});
      await openPublic(documentJson, error);
    } catch { error(text("publicArchive.openError")); }
  }));
  get("public-review").addEventListener("click", () => {
    const document = current();
    if (!document) return;
    prepared = JSON.stringify(document);
    reviewDocument.value = JSON.stringify(document, null, 2);
    reviewed.checked = false; confirmation.value = ""; publicUrl.value = ""; manageStatus.textContent = text("publicManage.reviewReady");
    syncManagement(); reviewDocument.focus();
  });
  publish.addEventListener("click", () => perform(async () => {
    if (!prepared || !ownerToken.value || !publicTitle.value.trim() || !reviewed.checked || confirmation.value !== "PUBLIC") return;
    if (JSON.stringify(current()) !== prepared) {
      prepared = null; reviewed.checked = false; confirmation.value = ""; syncManagement();
      error(text("publicManage.changed")); return;
    }
    try {
      const result = await publicRequest("publish", {document:JSON.parse(prepared), token:ownerToken.value,
        title:publicTitle.value, confirmation:confirmation.value});
      prepared = null; reviewDocument.value = ""; reviewed.checked = false; confirmation.value = ""; publicUrl.value = result.url;
      syncManagement(); manageStatus.textContent = text("publicManage.published");
    } catch { error(text("publicManage.publishError")); }
  }));
  unpublish.addEventListener("click", () => perform(async () => {
    const id = publicResults.value;
    if (!id || !ownerToken.value || !window.confirm(text("publicManage.removeConfirm"))) return;
    try {
      await publicRequest("unpublish", {id, token:ownerToken.value});
      if (publicUrl.value.endsWith("/" + id)) publicUrl.value = "";
      clearPublicResults(); manageStatus.textContent = text("publicManage.removed");
    } catch { error(text("publicManage.removeError")); }
  }));
  function clearOwner() {
    ownerToken.value = ""; publicTitle.value = ""; confirmation.value = "";
    reviewDocument.value = ""; publicUrl.value = ""; reviewed.checked = false; prepared = null; manageStatus.textContent = "";
    get("public-manage").open = false; syncManagement();
  }
  get("close").addEventListener("click", () => { clearOwner(); dialog.close(); });
  dialog.addEventListener("cancel", event => { if (busy) event.preventDefault(); else clearOwner(); });
  dialog.addEventListener("close", () => {
    // A close event can be queued after the dialog has already reopened.
    if (dialog.open) return;
    clearOwner();
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      entry.focus();
    }
  });
  return {dialog, setPublicAvailable(value) { get("public").hidden = !value; }, setReady(value) { ready = value; sync(); }};
}
