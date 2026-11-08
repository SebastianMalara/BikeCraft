const axisNames = {x:"X", z:"Z", distance:"Distanza", length:"Lunghezza"};
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits:2});
const formulaNumber = value => String(value).replace(".", ",");
const signed = new Intl.NumberFormat("it-IT", {maximumFractionDigits:2, signDisplay:"exceptZero"});
const adjustments = {
  saddle_height:"L’altezza pilota l’estensione del reggisella.",
  saddle_xy:"La posizione può modificare l’angolo del piantone e l’estensione del reggisella.",
  handlebar_xy:"Il centro manubrio diventa una quota pilotante della geometria anteriore.",
  hands_xy:"La posizione delle mani diventa una quota pilotante della geometria anteriore.",
  crank_length:"La lunghezza aggiorna la trasmissione e le quote che dipendono dall’asse del pedale.",
  rider_anatomy:"Salva queste misure nel manichino. Le altre impostazioni del ciclista restano disponibili in Studia la postura.",
};

function explain(message) {
  if (message?.startsWith("Locked geometry fields cannot change:")) {
    return "La modifica richiede quote bloccate. Cambia obiettivo o rivedi i blocchi nella Geometria telaio.";
  }
  return message;
}

export function bindFit({entry, dialog, current, request, apply, download}) {
  const get = id => dialog.querySelector("#fit-" + id);
  const select = get("target");
  let ready = false;
  let pending = false;
  let scheme;
  let measurements = new Map();
  let result;

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = pending || !scheme;
    get("close").disabled = pending;
    get("apply").disabled = pending || !ready || !result?.can_apply;
    get("apply").textContent = select.value === "rider_anatomy" ? "Salva misure del manichino" : "Applica quota";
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

  function showFields() {
    const used = new Set(Object.values(scheme.targets[select.value])
      .flatMap(formula => Object.keys(formula.terms)));
    const sources = scheme.inputs.filter(input => used.has(input.id) && input.estimate)
      .map(input => input.estimate.from);
    for (const id of sources) used.add(id);
    const fields = scheme.inputs.filter(input => used.has(input.id)).map(input => {
      const field = document.createElement("label");
      field.textContent = input.label + " (mm)";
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
        const source = scheme.inputs.find(other => other.id === input.estimate.from);
        detail.textContent = "Se vuota, stima da «" + source.label + "».";
        field.append(detail);
      }
      return field;
    });
    get("measurements").replaceChildren(...fields);
  }

  async function loadScheme(replacement) {
    pending = true;
    sync();
    get("status").textContent = "Verifica dello schema…";
    try {
      const response = await request({document:current(), ...(replacement !== undefined && {scheme:replacement})});
      scheme = response.scheme;
      measurements.clear();
      select.replaceChildren(...response.targets.map(row => new Option(row.label, row.id)));
      get("scheme-name").textContent = scheme.name;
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
      name.textContent = row.axis_labels?.[axis] ?? axisNames[axis];
      const value = document.createElement("dd");
      const mm = (numbers, formatter = format) =>
        numbers?.[index] != null ? formatter.format(numbers[index]) + " mm" : "—";
      value.textContent = "Attuale " + mm(row.current_mm) + " · Obiettivo " + mm(row.target_mm)
        + " · Scarto " + mm(row.delta_mm, signed);
      entries.push(name, value);
    }
    get("comparison").replaceChildren(...entries);
    const inputLabel = id => scheme.inputs.find(input => input.id === id).label;
    const notes = [
      row.current_basis === "example_rider" ? "I valori attuali sono misure di esempio." : "",
      row.id === "rider_anatomy" && row.can_apply && !current().assembly_version
        ? "Il salvataggio crea un assieme con le ruote generiche del progetto." : "",
      explain(row.reason),
      row.missing.length ? "Misure mancanti: " + row.missing.map(inputLabel).join(", ") + "." : "",
      ...row.estimated.map(id => "Stima: " + inputLabel(id) + " · " + format.format(readings[id].value_mm)
        + " mm da «" + inputLabel(readings[id].from) + "»."),
      row.can_apply ? adjustments[row.id] : "",
    ];
    get("result-note").textContent = notes.filter(Boolean).join(" ");
    get("origins").hidden = row.id !== "rider_anatomy";
    if (row.id === "rider_anatomy") {
      const items = row.axes.map(axis => {
        const formula = scheme.targets[row.id][axis];
        const terms = Object.entries(formula.terms).map(([id, coefficient]) => {
          const reading = readings[id];
          const origin = !reading ? "mancante" : formulaNumber(reading.value_mm) + " mm, "
            + (reading.basis === "estimated" ? "stimata" : "inserita");
          return formulaNumber(coefficient) + " × " + inputLabel(id) + " (" + origin + ")";
        });
        if (formula.offset_mm || !terms.length) terms.unshift(formulaNumber(formula.offset_mm) + " mm");
        const item = document.createElement("li");
        item.textContent = row.axis_labels[axis] + " = " + terms.join(" + ");
        return item;
      });
      get("origin-list").replaceChildren(...items);
    }
    get("result-title").textContent = row.label;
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
      get("status").textContent = message ?? "Confronto pronto.";
      if (message) result = undefined;
      if (dialog.open) get("result-title").focus();
    } catch (failure) {
      showError(failure.message);
    } finally {
      pending = false;
      sync();
    }
  }

  entry.addEventListener("click", async () => {
    scheme = undefined;
    get("scheme-name").textContent = "";
    get("scheme-details").open = false;
    get("file").value = "";
    select.replaceChildren();
    get("measurements").replaceChildren();
    invalidate();
    dialog.showModal();
    await loadScheme();
    if (scheme && dialog.open) select.focus();
  });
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
      if (file.size > 64_000) throw new Error("Lo schema supera 64 kB.");
      await loadScheme(JSON.parse(await file.text()));
      if (scheme && get("error").hidden && dialog.open) select.focus();
    } catch (failure) {
      showError(failure instanceof SyntaxError ? "Lo schema non è un JSON valido." : failure.message);
    } finally {
      pending = false;
      event.target.value = "";
      sync();
    }
  });
  async function usePreset(preset) {
    await loadScheme(preset);
    if (scheme && get("error").hidden && dialog.open) select.focus();
  }
  get("reset").addEventListener("click", () => void usePreset());
  get("rider-direct").addEventListener("click", () => void usePreset("rider-direct"));
  get("export").addEventListener("click", () =>
    download(JSON.stringify(scheme, null, 2) + "\n", "application/json", "schema-fit.json"));
  get("apply").addEventListener("click", async () => {
    if (!result?.can_apply || pending) return;
    pending = true;
    sync();
    try {
      const applied = await apply({...payload(), target:result.id}, failure => showError(failure.message));
      if (applied && dialog.open) {
        await compare(select.value === "rider_anatomy"
          ? "Misure salvate nel manichino. Puoi annullare dalla cronologia del progetto."
          : "Quota applicata. Puoi annullarla dalla cronologia del progetto.");
      }
    } finally {
      pending = false;
      sync();
    }
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (pending) event.preventDefault(); });
  dialog.addEventListener("close", () => { if (!entry.disabled) entry.focus(); });
  return {dialog, setReady(value) { ready = value; sync(); }};
}
