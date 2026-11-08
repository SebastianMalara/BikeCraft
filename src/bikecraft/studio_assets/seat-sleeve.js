const defaults = {length_mm: 60, wall_mm: 1.5, setback_mm: 0, radial_gap_mm: 0};
const errors = new Map([
  ["Seat sleeve dimensions are out of bounds", "Controlla gli intervalli di lunghezza, parete, distanza e gioco."],
  ["Seat sleeve requires a circular seat tube section", "Il manicotto richiede un profilo tondo del piantone."],
  ["Seat sleeve must stay on the upper straight segment", "Riduci lunghezza o distanza dalla sommità. Il manicotto deve restare sopra la piega."],
]);
const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindSeatSleeve({commit}) {
  const get = id => document.getElementById("seat-sleeve-" + id);
  const details = get("entry");
  const edit = get("edit");
  const dialog = get("dialog");
  const form = get("form");
  const fields = get("fields");
  const error = get("error");
  const remove = get("remove");
  let current, busy = false;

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
      await commit(value, () => {
        dialog.close();
        edit.focus();
      }, failure => setError(errors.get(failure.message) ?? failure.message));
    } finally {
      setBusy(false);
    }
  }

  edit.addEventListener("click", () => {
    for (const [name, value] of Object.entries({...defaults, ...current})) form.elements[name].value = value;
    remove.hidden = !current;
    dialog.querySelector("details").open = false;
    setError();
    dialog.showModal();
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    const values = Object.fromEntries(Object.keys(defaults).map(name => [name, form.elements[name].valueAsNumber]));
    apply(values);
  });
  remove.addEventListener("click", () => apply(null));
  get("cancel").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (busy) event.preventDefault(); });
  return {
    sync(selected, settings, resolved, reset) {
      current = settings;
      details.hidden = !selected;
      if (reset) details.open = false;
      edit.textContent = current ? "Modifica manicotto" : "Aggiungi manicotto";
      if (!resolved) {
        get("summary").textContent = "Puoi rinforzare il tratto diritto superiore di un piantone tondo.";
        return;
      }
      const radii = resolved.bore_profile_mm.map(([, radius]) => radius);
      const diameters = [Math.min(...radii), Math.max(...radii)].map(radius =>
        mm.format(2 * (radius + resolved.wall_mm)));
      const diameter = diameters[0] === diameters[1] ? diameters[0] : diameters.join("–");
      get("summary").textContent = `Lunghezza ${mm.format(resolved.length_mm)} mm · Ø esterno ${diameter} mm · Margine gomma in laterale ${mm.format(resolved.rear_disk_gap_mm)} mm`;
    },
    setReady(ready) { edit.disabled = !ready; },
  };
}
