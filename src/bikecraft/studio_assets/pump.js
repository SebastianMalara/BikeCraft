const defaults = {
  tube: "top_tube", reference: "start", distance_mm: 40, offset_mm: 6,
  extended_length_mm: 390, compression_mm: 10, travel_mm: 30,
  barrel_diameter_mm: 26, clock_deg: -90, tilt_deg: 0, head_roll_deg: 0, head_at_anchor: true,
};
const datum = {
  top_tube: "Dall’attacco al piantone verso lo sterzo.",
  down_tube: "Dal movimento centrale verso lo sterzo.",
  seat_tube: "Dal movimento centrale verso la sommità del piantone.",
};
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const clearanceLabels = {installed: "Montata", extended: "Estesa", travel: "Intera corsa"};

export function bindPump({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const field = (name) => form.elements.namedItem(name);
  const get = (name) => dialog.querySelector("#pump-" + name);
  const entry = panel.querySelector("#pump-open");
  const summary = panel.querySelector("#pump-summary");
  const details = dialog.querySelector("details");
  let saved;
  let ready = false;
  let busy = false;

  function updateFields() {
    get("save").disabled = busy || !ready;
    get("remove").disabled = busy || !ready;
    get("datum").textContent = `${datum[field("tube").value]} A 0° la pompa è sul lato sinistro.`;
  }

  function showError(error) {
    const message = error?.message ?? "";
    const stroke = message.includes("Pump compression must fit");
    const anchor = message.includes("Pump anchor lies beyond");
    get("error").textContent = stroke
      ? "La compressione deve rientrare nella corsa. Alla massima compressione devono restare almeno 80 mm."
      : anchor ? "L’ancoraggio supera l’estremità del tubo. Riduci la distanza." : message;
    get("error").hidden = !message;
    if (stroke) {
      details.open = true;
      field("compression_mm").focus();
    } else if (anchor) {
      field("distance_mm").focus();
    }
  }

  function open() {
    if (!ready || dialog.open) return;
    for (const [key, fallback] of Object.entries(defaults)) {
      const value = saved?.[key] ?? fallback;
      if (typeof fallback === "boolean") field(key).checked = value;
      else field(key).value = value;
    }
    details.open = false;
    get("remove").hidden = !saved;
    showError();
    updateFields();
    panel.open = true;
    dialog.showModal();
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  async function update(changes) {
    busy = true;
    showError();
    updateFields();
    await apply(changes, close, showError);
    busy = false;
    updateFields();
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    update(Object.fromEntries(Object.entries(defaults).map(([key, type]) => {
      const input = field(key);
      const value = typeof type === "number" ? input.valueAsNumber
        : typeof type === "boolean" ? input.checked : input.value;
      return [key, value];
    })));
  });
  form.addEventListener("invalid", (event) => {
    if (details.contains(event.target)) details.open = true;
  }, true);
  entry.addEventListener("click", open);
  field("tube").addEventListener("change", updateFields);
  get("close").addEventListener("click", () => { if (!busy) close(); });
  get("remove").addEventListener("click", () => update(null));
  dialog.addEventListener("cancel", (event) => {
    if (busy) event.preventDefault();
    else requestAnimationFrame(() => entry.focus());
  });

  return {
    open,
    setReady(value) {
      ready = value;
      entry.disabled = !ready;
      updateFields();
    },
    sync(project, report) {
      saved = project.pump;
      entry.textContent = saved ? "Modifica pompa" : "Configura pompa";
      summary.hidden = !report;
      if (!report) return;
      const lengths = document.createElement("p");
      lengths.textContent = `Lunghezza montata ${format.format(report.installed_length_mm)} mm.`;
      const rows = document.createElement("ul");
      for (const [key, label] of Object.entries(clearanceLabels)) {
        const value = report.clearance[key];
        const row = document.createElement("li");
        const text = {separated: `Almeno ${format.format(Math.floor(value.lower_mm * 100) / 100)} mm di luce.`,
          overlap: "Sovrapposizione con il tubo.", indeterminate: "Luce indeterminata."}[value.status];
        row.textContent = `${label} · ${text}`;
        rows.append(row);
      }
      summary.replaceChildren(lengths, rows);
    },
  };
}
