import {number, text} from "./i18n.js";

const groups = ["frame", "wheels", "fit"];

export function bindUci({entry, dialog, current, request, download}) {
  const get = id => dialog.querySelector("#uci-" + id);
  const form = dialog.querySelector("form");
  let ready = false;
  let pending = false;
  let report;
  let stale;
  const fields = new Map();

  function sync() {
    entry.disabled = !ready;
    get("solve").disabled = !ready || pending;
    get("close").disabled = pending;
    get("fields").disabled = pending;
    get("download").disabled = pending || stale || !report;
  }

  function setupFields(rows) {
    for (const group of groups) {
      const details = document.createElement("details");
      details.className = "advanced-controls";
      const summary = document.createElement("summary");
      summary.textContent = text("uci.group." + group);
      details.append(summary);
      for (const row of rows.filter(row => row.group === group)) {
        const label = document.createElement("label");
        const input = document.createElement("input");
        input.type = "number";
        input.step = "any";
        input.inputMode = "decimal";
        label.append(text("uci.field." + row.id) + (row.unit === "mm" ? " (mm)" : " (°)"), input);
        fields.set(row.id,input);
        details.append(label);
      }
      get("fields").append(details);
    }
  }

  function rowElement(row) {
    const item = document.createElement("li");
    item.className = "uci-row";
    item.dataset.rule = row.id;
    item.dataset.status = row.status;
    const name = document.createElement("strong");
    name.textContent = text("uci.field." + row.id);
    const unit = row.unit === "mm" ? " mm" : "°";
    const amount = value => number(value) + unit;
    const limit = row.min === null ? "≤ " + amount(row.max) :
      row.max === null ? "≥ " + amount(row.min) : amount(row.min) + " – " + amount(row.max);
    const result = document.createElement("span");
    result.textContent = text("uci.state." + row.status) + (row.value === null ? "" : " · " + amount(row.value));
    const detail = document.createElement("small");
    detail.textContent = text("uci.basis." + row.basis) + " · " + limit + " · Art. " + row.article;
    item.append(name,result,detail);
    return item;
  }

  async function solve(trigger) {
    if (!ready || pending) return;
    pending = true;
    get("error").hidden = true;
    get("status").textContent = text("uci.loading");
    sync();
    try {
      const measurements = Object.fromEntries([...fields].filter(([,input])=>input.value !== "")
        .map(([key,input])=>[key,input.valueAsNumber]));
      report = await request({document:current(),measurements});
      stale = false;
      if (!fields.size) setupFields(report.checks);
      const checked = report.checks.filter(row=>row.basis !== "missing");
      get("results").replaceChildren(...checked.map(rowElement));
      get("missing").replaceChildren(...report.checks.filter(row=>row.basis === "missing").map(rowElement));
      get("missing-details").hidden = !get("missing").children.length;
      const {within_limits:within,outside_limits:outside,needs_measurement:missing} = report.counts;
      get("status").textContent = text("uci.totals", {
        within:number(within, 0), outside:number(outside, 0), missing:number(missing, 0),
      });
    } catch (failure) {
      get("status").textContent = report ? text("uci.stale") : "";
      const invalid = /^Misura UCI non valida: (\w+)\.$/.exec(failure.message)?.[1];
      get("error").textContent = fields.has(invalid)
        ? text("uci.invalid", {label:text("uci.field." + invalid)}) : failure.message;
      get("error").hidden = false;
      get("error").focus();
    } finally {
      pending = false;
      sync();
      if (dialog.open && get("error").hidden) trigger.focus();
    }
  }

  entry.addEventListener("click", () => {
    report = undefined;
    stale = true;
    fields.clear();
    get("fields").replaceChildren();
    get("results").replaceChildren();
    get("missing").replaceChildren();
    get("missing-details").hidden = true;
    get("missing-details").open = false;
    get("inputs").open = false;
    dialog.showModal();
    solve(get("close"));
  });
  form.addEventListener("submit", event => { event.preventDefault(); solve(get("solve")); });
  form.addEventListener("input", () => {
    stale = true;
    get("status").textContent = text("uci.changed");
    get("error").hidden = true;
    sync();
  });
  get("download").addEventListener("click", () => {
    if (report && !stale) download(JSON.stringify(report,null,2) + "\n","application/json","bikecraft-uci.json");
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (pending) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    const focused = document.activeElement;
    if (!entry.disabled && (focused === document.body || dialog.contains(focused))) entry.focus();
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
