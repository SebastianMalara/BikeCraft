const defaults = {length_mm: 60, wall_mm: 1.5, setback_mm: 0, radial_gap_mm: 0};
const errors = new Map([
  ["Seat sleeve dimensions are out of bounds", "Controlla gli intervalli di lunghezza, parete, distanza e gioco."],
  ["Seat sleeve requires a circular seat tube section", "Il manicotto richiede un profilo tondo del piantone."],
  ["Seat sleeve must stay on the upper straight segment", "Riduci lunghezza o distanza dalla sommità. Il manicotto deve restare sopra la piega."],
  ["Seat sleeve must stay on the lower straight segment", "Riduci lunghezza o distanza dal centro del movimento. Il manicotto deve restare sotto la piega."],
  ["Seat sleeves overlap on the straight seat tube", "Riduci lunghezza o distanza. I due manicotti si sovrappongono sul piantone."],
]);
const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindSeatSleeve({commit}) {
  const get = id => document.getElementById("seat-sleeve-" + id);
  const details = get("entry");
  const dialog = get("dialog");
  const form = get("form");
  const fields = get("fields");
  const error = get("error");
  const remove = get("remove");
  const advanced = dialog.querySelector("details");
  const entries = [
    {key: "seat_sleeve", label: "superiore", datum: "dalla sommità", edit: get("edit"), summary: get("summary")},
    {key: "seat_sleeve_lower", label: "inferiore", datum: "dal centro del movimento centrale",
      edit: get("edit-lower"), summary: get("summary-lower")},
  ];
  let active, busy = false;

  function setError(message = "") {
    error.textContent = message;
    error.hidden = !message;
    if (message) error.focus();
  }

  function setBusy(value) {
    busy = value;
    fields.disabled = get("apply").disabled = get("cancel").disabled = remove.disabled = value;
  }

  async function apply(value) {
    if (busy) return;
    setError();
    setBusy(true);
    try {
      await commit(active.key, value, () => {
        dialog.close();
      }, failure => {
        if (errors.has(failure.message)) advanced.open = true;
        setError(errors.get(failure.message) ?? failure.message);
      });
    } finally {
      setBusy(false);
    }
  }

  for (const entry of entries) {
    entry.edit.addEventListener("click", () => {
      active = entry;
      for (const [name, value] of Object.entries({...defaults, ...entry.settings})) form.elements[name].value = value;
      get("title").textContent = `Manicotto ${entry.label} del piantone`;
      get("help").textContent = `Rinforzo esterno sul tratto diritto ${entry.label}. Il foro segue il diametro del piantone tondo.`;
      get("datum").textContent = `Distanza ${entry.datum} (mm)`;
      remove.hidden = !entry.settings;
      advanced.open = false;
      setError();
      dialog.showModal();
    });
  }
  form.addEventListener("invalid", event => {
    if (advanced.contains(event.target)) advanced.open = true;
  }, true);
  form.addEventListener("submit", event => {
    event.preventDefault();
    const values = Object.fromEntries(Object.keys(defaults).map(name => [name, form.elements[name].valueAsNumber]));
    apply(values);
  });
  remove.addEventListener("click", () => apply(null));
  get("cancel").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (busy) event.preventDefault(); });
  dialog.addEventListener("close", () => active.edit.focus());
  return {
    sync(selected, result, reset) {
      details.hidden = !selected;
      if (reset) details.open = false;
      for (const entry of entries) {
        entry.settings = result?.effective_geometry[entry.key];
        entry.edit.textContent = `${entry.settings ? "Modifica" : "Aggiungi"} manicotto ${entry.label}`;
        const resolved = result?.[entry.key];
        entry.summary.hidden = !resolved;
        if (!resolved) continue;
        const radii = resolved.bore_profile_mm.map(([, radius]) => radius);
        const diameters = [Math.min(...radii), Math.max(...radii)].map(radius =>
          mm.format(2 * (radius + resolved.wall_mm)));
        const diameter = diameters[0] === diameters[1] ? diameters[0] : diameters.join("–");
        entry.summary.textContent = `Lunghezza ${mm.format(resolved.length_mm)} mm · Ø esterno ${diameter} mm · Margine gomma in laterale ${mm.format(resolved.rear_disk_gap_mm)} mm`;
      }
    },
    setReady(canEdit) {
      for (const entry of entries) entry.edit.disabled = !canEdit(entry.key);
    },
  };
}
