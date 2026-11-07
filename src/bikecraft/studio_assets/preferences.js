const storageKey = "bikecraft:preferences:v1";
const defaults = Object.freeze({
  preferences_version: 1,
  start_view: "side",
  canvas_grid: true,
  large_text: false,
  paper: "a4",
  orientation: "landscape",
  units: "mm",
  sheet_grid: false,
  font: "sans",
  language: "it",
  dpi: 150,
});
const choices = {
  start_view: ["side", "top"],
  paper: ["a4", "a3", "letter"],
  orientation: ["landscape", "portrait"],
  units: ["mm", "in"],
  font: ["sans", "mono"],
  language: ["it", "en"],
};
const fields = Object.keys(defaults).filter(key => key !== "preferences_version");

function validate(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw) ||
      raw.preferences_version !== 1 || Object.keys(raw).some(key => !Object.hasOwn(defaults, key))) {
    throw new Error("File preferenze BikeCraft non valido o di versione non supportata.");
  }
  const value = {...defaults, ...raw};
  if (Object.entries(choices).some(([key, options]) => !options.includes(value[key])) ||
      ["canvas_grid", "sheet_grid", "large_text"].some(key => typeof value[key] !== "boolean") ||
      !Number.isInteger(value.dpi) || value.dpi < 72 || value.dpi > 300) {
    throw new Error("Una o più preferenze sono fuori dai valori supportati.");
  }
  return Object.freeze(value);
}

export function bindPreferences({entry, dialog, drawing, download, onChange}) {
  const get = id => dialog.querySelector("#preferences-" + id);
  const form = dialog.querySelector("form");
  const controls = Object.fromEntries(fields.map(key => [key, get(key.replace("_", "-"))]));
  let current = defaults;
  let storageWarning = "";
  let importTicket = 0;
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved !== null) current = validate(JSON.parse(saved));
  } catch {
    storageWarning = "Non è stato possibile leggere le preferenze salvate. Sono attivi i valori iniziali.";
  }

  function message(text = "", problem = false) {
    get("status").textContent = problem ? "" : text;
    get("error").textContent = problem ? text : "";
    get("error").hidden = !problem;
    if (problem) get("error").focus();
  }

  function refresh() {
    drawing.dataset.grid = current.canvas_grid ? "show" : "hide";
    document.documentElement.dataset.largeText = String(current.large_text);
  }

  function fill(values) {
    for (const [key, control] of Object.entries(controls)) {
      if (control.type === "checkbox") control.checked = values[key];
      else control.value = values[key];
    }
  }

  function draft() {
    return {preferences_version: 1, ...Object.fromEntries(Object.entries(controls).map(([key, control]) =>
      [key, control.type === "checkbox" ? control.checked :
        control.type === "number" ? control.valueAsNumber : control.value]))};
  }

  entry.addEventListener("click", () => {
    fill(current);
    get("sheet").open = false;
    get("transfer").open = false;
    get("file").value = "";
    dialog.showModal();
    controls.start_view.focus();
    message(storageWarning);
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    try {
      const values = validate(draft());
      try {
        localStorage.setItem(storageKey, JSON.stringify(values));
      } catch {
        throw new Error("Il browser non ha salvato le preferenze. Puoi scaricarle come file.");
      }
      current = values;
      storageWarning = "";
      refresh();
      onChange(current);
      dialog.close();
    } catch (failure) {
      message(failure.message, true);
    }
  });
  form.addEventListener("input", event => {
    if (event.target.type !== "file") {
      importTicket++;
      message();
    }
  });
  form.addEventListener("invalid", event => {
    const group = event.target.closest("details");
    if (group) group.open = true;
  }, true);
  get("reset").addEventListener("click", () => {
    importTicket++;
    fill(defaults);
    message("Valori iniziali ripristinati nella bozza. Salva per applicarli.");
  });
  get("export").addEventListener("click", () => {
    if (!form.reportValidity()) return;
    try {
      const data = validate(draft());
      download(JSON.stringify(data, null, 2) + "\n", "application/json", "bikecraft-preferenze.json");
    } catch (failure) {
      message(failure.message, true);
    }
  });
  get("file").addEventListener("change", async event => {
    const ticket = ++importTicket;
    const file = event.target.files[0];
    event.target.value = "";
    if (!file) return;
    try {
      if (file.size > 32_000) throw new Error("Il file preferenze supera 32 kB.");
      const imported = validate(JSON.parse(await file.text()));
      if (!dialog.open || ticket !== importTicket) return;
      fill(imported);
      message("Preferenze caricate nella bozza. Salva per applicarle.");
    } catch (failure) {
      if (!dialog.open || ticket !== importTicket) return;
      message(failure instanceof SyntaxError ? "Il file non è un JSON valido." : failure.message, true);
    }
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => { importTicket++; entry.focus(); });
  refresh();
  return {current: () => current};
}
