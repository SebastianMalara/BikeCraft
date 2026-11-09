import {number, text} from "./i18n.js";

const groups = ["frame", "wheels", "fit"];
const october = "uci-road-mass-2026-10-19";
const octoberSource = "https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5d3842a851946a9d416273b67bd50ae5/1-GEN-20261019-E.pdf#page=75";
const octoberFields = new Set(["front_spoke_count", "rear_spoke_count", "front_spoke_section_max", "rear_spoke_section_max"]);
const units = {mm:" mm", deg:"°", count:""};

export function bindUci({entry, dialog, current, request, download}) {
  const get = id => dialog.querySelector("#uci-" + id);
  const form = dialog.querySelector("form");
  let ready = false;
  let pending = false;
  let report;
  let reportDocument;
  let sequence = 0;
  const fields = new Map();
  const sections = new Map();
  const profile = get("profile");
  const activeProfile = () => profile.querySelector(":checked").value;
  const source = get("source");
  const februarySource = source.href;

  function activeField(id) {
    return !octoberFields.has(id) || activeProfile() === october;
  }

  function clearReport() {
    report = undefined;
    reportDocument = undefined;
    get("results").replaceChildren();
    get("missing").replaceChildren();
    get("missing-details").hidden = true;
  }

  function syncProfile() {
    const isOctober = activeProfile() === october;
    source.href = isOctober ? octoberSource : februarySource;
    get("spokes-help").hidden = !isOctober;
    for (const [id, input] of fields) input.parentElement.hidden = input.disabled = !activeField(id);
  }

  function sync() {
    if (report && reportDocument !== current()) {
      clearReport();
      get("status").textContent = "";
    }
    entry.disabled = !ready;
    get("solve").disabled = !ready || pending;
    get("fields").disabled = pending;
    get("download").disabled = !ready || !report;
  }

  function setupFields(rows) {
    for (const group of groups) {
      if (sections.has(group)) continue;
      const details = document.createElement("details");
      details.className = "advanced-controls";
      const summary = document.createElement("summary");
      summary.textContent = text("uci.group." + group);
      details.append(summary);
      sections.set(group, details);
      get("fields").append(details);
    }
    for (const row of rows) {
      if (fields.has(row.id)) continue;
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "number";
      input.step = row.unit === "count" ? "1" : "any";
      input.inputMode = row.unit === "count" ? "numeric" : "decimal";
      const unit = row.unit === "count" ? "" : " (" + units[row.unit].trim() + ")";
      label.append(text("uci.field." + row.id) + unit, input);
      fields.set(row.id, input);
      sections.get(row.group).append(label);
    }
    syncProfile();
  }

  function rowElement(row) {
    const item = document.createElement("li");
    item.className = "uci-row";
    item.dataset.rule = row.id;
    item.dataset.status = row.status;
    const name = document.createElement("strong");
    name.textContent = text("uci.field." + row.id);
    const amount = value => number(value) + units[row.unit];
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
    if (!ready) return;
    const study = ++sequence;
    const bike = current();
    const selectedProfile = activeProfile();
    const isCurrent = () => dialog.open && study === sequence;
    pending = true;
    clearReport();
    get("error").hidden = true;
    get("status").textContent = text("uci.loading");
    sync();
    let invalid;
    try {
      const measurements = Object.fromEntries([...fields]
        .filter(([id,input]) => activeField(id) && (input.value !== "" || input.validity.badInput))
        .map(([id,input]) => [id, input.valueAsNumber]));
      const result = await request({document:bike, profile:selectedProfile, measurements});
      if (!isCurrent() || bike !== current()) return;
      setupFields(result.checks);
      get("results").replaceChildren(...result.checks.filter(row => row.basis !== "missing").map(rowElement));
      get("missing").replaceChildren(...result.checks.filter(row => row.basis === "missing").map(rowElement));
      get("missing-details").hidden = !get("missing").children.length;
      const {within_limits:within,outside_limits:outside,needs_measurement:missing} = result.counts;
      get("status").textContent = text("uci.totals", {
        within:number(within, 0), outside:number(outside, 0), missing:number(missing, 0),
      });
      report = result;
      reportDocument = bike;
    } catch (failure) {
      if (!isCurrent() || bike !== current()) return;
      get("status").textContent = "";
      invalid = /^Misura UCI non valida: (\w+)\.$/.exec(failure.message)?.[1];
      get("error").textContent = fields.has(invalid)
        ? text("uci.invalid", {label:text("uci.field." + invalid)}) : failure.message;
      get("error").hidden = false;
    } finally {
      if (isCurrent()) {
        pending = false;
        if (bike !== current()) get("status").textContent = "";
        sync();
        if (!get("error").hidden) {
          const input = fields.get(invalid);
          if (input) {
            get("inputs").open = true;
            input.closest("details").open = true;
            input.focus();
          } else {
            get("error").focus();
          }
        } else if (trigger && document.activeElement === document.body) {
          trigger.focus();
        }
      }
    }
  }

  entry.addEventListener("click", () => {
    fields.clear();
    sections.clear();
    get("fields").replaceChildren();
    get("missing-details").open = false;
    get("inputs").open = false;
    profile.querySelector("input").checked = true;
    syncProfile();
    dialog.showModal();
    solve();
  });
  profile.addEventListener("change", () => {
    syncProfile();
    if (ready) {
      solve();
    } else {
      clearReport();
      sync();
    }
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    if (!pending) solve(get("solve"));
  });
  form.addEventListener("input", () => {
    clearReport();
    get("status").textContent = text("uci.changed");
    get("error").hidden = true;
    sync();
  });
  get("download").addEventListener("click", () => {
    if (ready && report && reportDocument === current()) {
      download(JSON.stringify(report,null,2) + "\n","application/json","bikecraft-uci.json");
    }
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    ++sequence;
    pending = false;
    clearReport();
    get("status").textContent = "";
    sync();
    const focused = document.activeElement;
    if (!entry.disabled && (focused === document.body || dialog.contains(focused))) entry.focus();
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
