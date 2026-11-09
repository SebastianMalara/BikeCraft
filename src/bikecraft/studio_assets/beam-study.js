import {bindMessage, number, text} from "./i18n.js";

// The opened document belongs to this dialog, never to the active project.
export function bindBeamStudy({entry, dialog, currentDocument, solve, build}) {
  const get = name => dialog.querySelector("#beam-study-" + name);
  let ready = false, pending = false, generation = 0, project, study, solved;
  function sync() {
    entry.disabled = !ready;
    const changed = project && project !== currentDocument();
    get("file").disabled = !ready || pending;
    get("build").disabled = !ready || pending || !study || Boolean(changed);
    if (changed && dialog.open) { get("downloads").hidden = true; showError("beam.changed"); }
  }
  function showError(id = "") {
    const node = get("error");
    node.hidden = !id;
    bindMessage(node, id);
  }
  function busy(value, label = "") {
    pending = value;
    dialog.setAttribute("aria-busy", String(value));
    get("progress").hidden = !value;
    bindMessage(get("progress"), label);
    sync();
  }
  function valid(ticket, snapshot) {
    return ticket === generation && dialog.open && snapshot === currentDocument();
  }
  function render(result) {
    const rows = [];
    for (const id of result.modeled_bodies) {
      const row = document.createElement("li");
      if (id === "Head_tube_PROXY") bindMessage(row, "beam.head");
      else if (id === "BB_shell_PROXY") bindMessage(row, "beam.bb");
      else if (id === "rear_dropout_left") bindMessage(row, "beam.rearPlateLeft");
      else if (id === "rear_dropout_drive") bindMessage(row, "beam.rearPlateDrive");
      else if (id === "beam_rear_axle") bindMessage(row, "beam.rearAxleBody", () => ({diameter:number(result.rear_support.axle.diameter_mm,2), length:number(result.rear_support.axle.length_mm,2)}));
      else {
        const member = result.members.find(item => "extra_tube_" + item.id.replaceAll("-", "_") === id);
        if (member) bindMessage(row, "beam.member", () => ({id:member.id, diameter:number(member.diameter_mm, 2), wall:number(member.wall_mm, 2)}));
        else row.textContent = id;
      }
      rows.push(row);
    }
    get("bodies").replaceChildren(...rows);
    const [x,y,z] = result.rear_axle_datum_mm;
    const rear = result.rear_support;
    bindMessage(get("scope"), rear ? "beam.rearScope" : "beam.scope");
    bindMessage(get("axle-title"), rear ? "beam.rearAxle" : "beam.axle");
    bindMessage(get("axle-help"), rear ? "beam.rearAxleHelp" : "beam.axleHelp");
    bindMessage(get("axle"), "beam.coordinates", () => ({x:number(x, 2), y:number(y, 2), z:number(z, 2)}));
    get("rear-connections").hidden = !rear;
    get("connection-list").replaceChildren(...(rear?.connections ?? []).map(connection => {
      const row=document.createElement("li");
      bindMessage(row,"beam.rearConnection",()=>({id:connection.member, endpoint:text("beam.endpoint."+connection.endpoint), side:text("beam.side."+connection.side)}));
      return row;
    }));
    get("result").hidden = false;
  }
  entry.addEventListener("click", () => {
    if (!ready) return;
    generation++; pending = false; project = currentDocument(); study = solved = undefined;
    get("result").hidden = true; get("downloads").hidden = true;
    bindMessage(get("scope"), "beam.scope");
    bindMessage(get("status"), ""); showError(); busy(false);
    dialog.showModal(); get("file").focus();
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    generation++; pending = false;
    if (document.activeElement === document.body || dialog.contains(document.activeElement)) entry.focus();
  });
  get("file").addEventListener("change", async event => {
    const file = event.target.files?.[0]; event.target.value = "";
    if (!file || pending || !ready) return;
    const ticket = ++generation, snapshot = currentDocument();
    study = solved = undefined; get("result").hidden = true; get("downloads").hidden = true;
    showError(); bindMessage(get("status"), ""); busy(true, "beam.loading");
    try {
      if (file.size > 512000) throw new Error("invalid");
      const payload = JSON.parse(await file.text());
      if (!valid(ticket, snapshot)) return;
      const result = await solve({study:payload});
      if (!valid(ticket, snapshot)) return;
      study = result.study; solved = result.beam; project = snapshot;
      render(solved);
      bindMessage(get("status"), "beam.loaded", {name:study.reference_assembly.frame.geometry.name});
    } catch (error) {
      if (valid(ticket, snapshot)) showError(error.status >= 500 || error instanceof TypeError || error.name === "TimeoutError" ? "beam.unavailable" : "beam.invalid");
    } finally {
      if (ticket === generation) {
        const restoreFocus = document.activeElement === document.body || document.activeElement === dialog;
        busy(false);
        if (restoreFocus && valid(ticket, snapshot) && !get("file").disabled) get("file").focus();
      }
    }
  });
  get("build").addEventListener("click", async () => {
    if (!study || pending || project !== currentDocument()) return;
    const ticket = ++generation, snapshot = currentDocument(), input = study;
    showError(); get("downloads").hidden = true; bindMessage(get("status"), ""); busy(true, "beam.building");
    try {
      const result = await build(input);
      if (!valid(ticket, snapshot) || input !== study) return;
      if (result.body_count !== solved.modeled_bodies.length || !["native","step"].every(kind => new RegExp(`^/download/[A-Za-z0-9_-]+/${kind}$`).test(result.download?.[kind] ?? ""))) throw new Error("invalid result");
      for (const kind of ["native","step"]) get(kind).href = result.download[kind];
      get("downloads").hidden = false;
      bindMessage(get("status"), "beam.complete", {count:number(result.body_count, 0)});
    } catch (error) {
      if (valid(ticket, snapshot)) showError(error.code === "core_mismatch" ? "beam.version" : error.status === 409 ? "beam.busy" : "beam.buildFailed");
    } finally {
      if (ticket === generation) {
        const restoreFocus = document.activeElement === document.body || document.activeElement === dialog;
        busy(false);
        if (restoreFocus && valid(ticket, snapshot) && !get("build").disabled) get("build").focus();
      }
    }
  });
  return {setReady(value) { ready = value; sync(); }};
}
