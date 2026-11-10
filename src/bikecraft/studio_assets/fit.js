import {bindMessage, decimal, localizedOption, number, signedDecimal, text} from "./i18n.js";

const formulaNumber = value => String(value).replace(".", decimal(1.1).slice(1, 2));
const reasonKeys = new Map([
  ["Mancano le misure richieste.", "fit.required"],
  ["La formula produce una quota fuori intervallo.", "fit.outOfRange"],
  ["Aggiungi Sella e reggisella al progetto.", "fit.needsSeat"],
  ["Aggiungi Forcella e cockpit al progetto.", "fit.needsCockpit"],
  ["Aggiungi Trasmissione al progetto.", "fit.needsDrive"],
  ["Il progetto non raggiunge la quota indicata.", "fit.unreached"],
]);

function explain(message) {
  if (message?.startsWith("Locked geometry fields cannot change:")) return text("fit.locked");
  const id = reasonKeys.get(message);
  return id ? text(id) : message;
}

// Two entries share this dialog. "Fit assistito" compares bike quotes with measurements; the rider survey
// (opened from the Ciclista panel) is the only editor of the rider's anatomy, so there is one saved state.
export function bindFit({entry, riderEntry, dialog, current, request, apply, download, riderSaved}) {
  const get = id => dialog.querySelector("#fit-" + id);
  const select = get("target");
  let ready = false;
  let mode = "bike";
  let opener = entry;
  let pending = false;
  let scheme;
  let preset;
  let measurements = new Map();
  let result;

  function sync() {
    entry.disabled = riderEntry.disabled = !ready;
    get("controls").disabled = pending || !scheme;
    get("close").disabled = pending;
    get("apply").disabled = pending || !ready || !result?.can_apply;
    bindMessage(get("apply"), select.value === "rider_anatomy" ? "fit.saveRider" : "fit.apply");
  }

  function showError(message = "") {
    get("error").hidden = !message;
    get("error").textContent = explain(message);
    if (message && dialog.open) get("error").focus();
  }

  function invalidate() {
    result = undefined;
    get("result").hidden = true;
    get("origins").open = false;
    get("status").textContent = "";
    showError();
    sync();
  }

  function inputLabel(id) {
    if (preset === "rider") return text("fit.axis." + id + "_mm");
    if (preset === "reference") return text("fit.input." + id);
    return scheme.inputs.find(input => input.id === id).label;
  }

  function showFields() {
    const used = new Set(Object.values(scheme.targets[select.value])
      .flatMap(formula => Object.keys(formula.terms)));
    const sources = scheme.inputs.filter(input => used.has(input.id) && input.estimate)
      .map(input => input.estimate.from);
    for (const id of sources) used.add(id);
    const fields = scheme.inputs.filter(input => used.has(input.id)).map(input => {
      const field = document.createElement("label");
      field.textContent = text("fit.inputLabel", {label:inputLabel(input.id)});
      const value = document.createElement("input");
      value.type = "number";
      value.step = "any";
      value.min = "-10000";
      value.max = "10000";
      value.value = measurements.get(input.id) ?? "";
      value.addEventListener("input", () => {
        measurements.set(input.id, value.valueAsNumber);
        invalidate();
      });
      field.append(value);
      if (input.estimate) {
        const detail = document.createElement("small");
        detail.textContent = text("fit.estimateHelp", {label:inputLabel(input.estimate.from)});
        field.append(detail);
      }
      return field;
    });
    get("measurements").replaceChildren(...fields);
  }

  async function loadScheme(replacement) {
    pending = true;
    sync();
    get("status").textContent = text("fit.checking");
    try {
      const response = await request({document:current(), ...(replacement !== undefined && {scheme:replacement})});
      const wanted = response.targets.filter(row => (row.id === "rider_anatomy") === (mode === "rider"));
      if (!wanted.length) throw new Error(text(mode === "rider" ? "fit.noRiderTarget" : "fit.noBikeTarget"));
      scheme = response.scheme;
      preset = replacement === undefined ? "reference" : replacement === "rider-direct" ? "rider" : undefined;
      measurements.clear();
      select.replaceChildren(...wanted.map(row => localizedOption("fit.target." + row.id, row.id)));
      get("scheme-name").textContent = preset ? text("fit." + preset + "Name") : scheme.name;
      showFields();
      invalidate();
    } catch (failure) {
      get("status").textContent = "";
      showError(failure.message);
    } finally {
      pending = false;
      sync();
    }
  }

  function payload() {
    return {scheme, measurements:Object.fromEntries([...measurements]
      .filter(([, value]) => Number.isFinite(value)))};
  }

  function render(row, readings) {
    const entries = [];
    for (const [index, axis] of row.axes.entries()) {
      const name = document.createElement("dt");
      name.textContent = text("fit.axis." + axis);
      const value = document.createElement("dd");
      const mm = (numbers, formatter = number) =>
        numbers?.[index] != null ? formatter(numbers[index]) + " mm" : "—";
      const signed = value => value === 0 ? "0" : signedDecimal(value, 2);
      value.textContent = text("fit.comparison", {current:mm(row.current_mm), target:mm(row.target_mm), delta:mm(row.delta_mm, signed)});
      entries.push(name, value);
    }
    get("comparison").replaceChildren(...entries);
    const notes = [
      row.current_basis === "example_rider" ? text("fit.example") : "",
      row.id === "rider_anatomy" && row.can_apply && !current().assembly_version
        ? text("fit.createsAssembly") : "",
      explain(row.reason),
      row.missing.length ? text("fit.missing", {labels:row.missing.map(inputLabel).join(", ")}) : "",
      ...row.estimated.map(id => text("fit.estimate", {
        label:inputLabel(id), value:number(readings[id].value_mm), source:inputLabel(readings[id].from),
      })),
      row.can_apply ? text("fit.adjust." + row.id) : "",
    ];
    get("result-note").textContent = notes.filter(Boolean).join(" ");
    get("origins").hidden = row.id !== "rider_anatomy";
    if (row.id === "rider_anatomy") {
      const items = row.axes.map(axis => {
        const formula = scheme.targets[row.id][axis];
        const terms = Object.entries(formula.terms).map(([id, coefficient]) => {
          const reading = readings[id];
          const origin = !reading ? text("fit.readingMissing") : formulaNumber(reading.value_mm) + " mm, "
            + text(reading.basis === "estimated" ? "fit.readingEstimated" : "fit.readingEntered");
          return formulaNumber(coefficient) + " × " + inputLabel(id) + " (" + origin + ")";
        });
        if (formula.offset_mm || !terms.length) terms.unshift(formulaNumber(formula.offset_mm) + " mm");
        const item = document.createElement("li");
        item.textContent = text("fit.axis." + axis) + " = " + terms.join(" + ");
        return item;
      });
      get("origin-list").replaceChildren(...items);
    }
    get("result-title").textContent = text("fit.target." + row.id);
    get("result").hidden = false;
  }

  async function compare(message) {
    invalidate();
    pending = true;
    sync();
    try {
      const response = await request({document:current(), ...payload()});
      result = response.targets.find(row => row.id === select.value);
      render(result, response.readings);
      get("status").textContent = message ?? text("fit.ready");
      if (message) result = undefined;
      if (dialog.open) get("result-title").focus();
    } catch (failure) {
      showError(failure.message);
    } finally {
      pending = false;
      sync();
    }
  }

  // In the rider survey the single target is implicit, so focus goes to the first measurement.
  function focusFirst() {
    (mode === "rider" ? get("measurements").querySelector("input") : select)?.focus();
  }
  async function open(opening, replacement) {
    mode = opening;
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : (opening === "rider" ? riderEntry : entry);
    dialog.dataset.mode = mode;
    bindMessage(dialog.querySelector("#fit-heading"), mode === "rider" ? "fit.riderTitle" : "equipment.fit");
    bindMessage(dialog.querySelector("#fit-help"), mode === "rider" ? "fit.riderHelp" : "fit.help");
    scheme = undefined;
    get("scheme-name").textContent = "";
    get("scheme-details").open = false;
    get("file").value = "";
    select.replaceChildren();
    get("measurements").replaceChildren();
    invalidate();
    dialog.showModal();
    await loadScheme(replacement);
    if (scheme && dialog.open) focusFirst();
  }
  entry.addEventListener("click", () => void open("bike"));
  riderEntry.addEventListener("click", () => void open("rider", "rider-direct"));
  select.addEventListener("change", () => { showFields(); invalidate(); });
  dialog.querySelector("form").addEventListener("submit", event => {
    event.preventDefault();
    if (!pending && ready && scheme) void compare();
  });
  get("file").addEventListener("change", async event => {
    const file = event.target.files[0];
    if (!file) return;
    try {
      pending = true;
      sync();
      showError();
      if (file.size > 64_000) throw new Error(text("fit.size"));
      await loadScheme(JSON.parse(await file.text()));
      if (scheme && get("error").hidden && dialog.open) focusFirst();
    } catch (failure) {
      showError(failure instanceof SyntaxError ? text("fit.badJson") : failure.message);
    } finally {
      pending = false;
      event.target.value = "";
      sync();
    }
  });
  async function usePreset(preset) {
    await loadScheme(preset);
    if (scheme && get("error").hidden && dialog.open) focusFirst();
  }
  get("reset").addEventListener("click", () => void usePreset(mode === "rider" ? "rider-direct" : undefined));
  get("export").addEventListener("click", () =>
    download(JSON.stringify(scheme, null, 2) + "\n", "application/json", "schema-fit.json"));
  get("apply").addEventListener("click", async () => {
    if (!result?.can_apply || pending) return;
    pending = true;
    sync();
    try {
      const applied = await apply({...payload(), target:result.id}, failure => showError(failure.message));
      if (applied && dialog.open) {
        await compare(text(select.value === "rider_anatomy" ? "fit.riderSaved" : "fit.applied"));
        if (select.value === "rider_anatomy") riderSaved?.();
      }
    } finally {
      pending = false;
      sync();
    }
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (pending) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    if (opener?.isConnected && !opener.disabled) opener.focus();
    else if (!entry.disabled) entry.focus();
  });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
