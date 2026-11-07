const states = {
  within_limits:"Entro i limiti", outside_limits:"Fuori limite", needs_measurement:"Da misurare",
};
const sources = {
  model:"Modello", declared:"Misura dichiarata", model_lower_bound:"Minimo dato dalle ruote", missing:"Misura mancante",
};
const groups = {frame:"Telaio e ingombri", wheels:"Ruote", fit:"Sella e cockpit"};
const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits:2});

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
    for (const [group, title] of Object.entries(groups)) {
      const details = document.createElement("details");
      details.className = "advanced-controls";
      const summary = document.createElement("summary");
      summary.textContent = title;
      details.append(summary);
      for (const row of rows.filter(row => row.group === group)) {
        const label = document.createElement("label");
        const input = document.createElement("input");
        input.type = "number";
        input.step = "any";
        input.inputMode = "decimal";
        label.append(row.label + (row.unit === "mm" ? " (mm)" : " (°)"), input);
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
    name.textContent = row.label;
    const unit = row.unit === "mm" ? " mm" : "°";
    const amount = value => number.format(value) + unit;
    const limit = row.min === null ? "≤ " + amount(row.max) :
      row.max === null ? "≥ " + amount(row.min) : amount(row.min) + " – " + amount(row.max);
    const result = document.createElement("span");
    result.textContent = states[row.status] + (row.value === null ? "" : " · " + amount(row.value));
    const detail = document.createElement("small");
    detail.textContent = sources[row.basis] + " · " + limit + " · Art. " + row.article;
    item.append(name,result,detail);
    return item;
  }

  async function solve(trigger) {
    if (!ready || pending) return;
    pending = true;
    get("error").hidden = true;
    get("status").textContent = "Calcolo dei limiti…";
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
      get("status").textContent = `${within} entro i limiti · ${outside} fuori limite · ${missing} da misurare`;
    } catch (failure) {
      get("status").textContent = report ? "Risultato precedente. Correggi le misure e ricalcola." : "";
      get("error").textContent = failure.message;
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
    get("status").textContent = "Misure cambiate. Ricalcola i controlli.";
    get("error").hidden = true;
    sync();
  });
  get("download").addEventListener("click", () => {
    if (report && !stale) download(JSON.stringify(report,null,2) + "\n","application/json","bikecraft-uci.json");
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (pending) event.preventDefault(); });
  dialog.addEventListener("close", () => { if (!entry.disabled) entry.focus(); });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
