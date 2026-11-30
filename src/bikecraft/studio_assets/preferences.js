import {setLanguage, supportedLanguages, text} from "./i18n.js";

const storageKey = "bikecraft:preferences:v1";
const defaults = Object.freeze({
  preferences_version: 1,
  start_view: "side",
  ui_language: "it",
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
  start_view: ["side", "top", "seat_plan"],
  ui_language: supportedLanguages,
  paper: ["a4", "a3", "letter"],
  orientation: ["landscape", "portrait"],
  units: ["mm", "in"],
  font: ["sans", "mono"],
  language: supportedLanguages,
};
const fields = Object.keys(defaults).filter(key => key !== "preferences_version");

/**
 * First supported language among the browser's preferred ones, in order ("it-IT" counts as "it").
 * Used only while no preferences are saved; English when nothing matches. No network, no location.
 */
export function browserLanguage(languages) {
  for (const tag of languages ?? []) {
    const code = String(tag).trim().toLowerCase().split(/[-_]/)[0];
    if (supportedLanguages.includes(code)) return code;
  }
  return "en";
}

function browserLanguages() {
  try {
    return navigator.languages?.length ? navigator.languages : [navigator.language];
  } catch {
    return [];
  }
}

function validate(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw) ||
      raw.preferences_version !== 1 || Object.keys(raw).some(key => !Object.hasOwn(defaults, key))) {
    throw new Error(text("preferences.invalidFile"));
  }
  const value = {...defaults, ...raw};
  if (Object.entries(choices).some(([key, options]) => !options.includes(value[key])) ||
      ["canvas_grid", "sheet_grid", "large_text"].some(key => typeof value[key] !== "boolean") ||
      !Number.isInteger(value.dpi) || value.dpi < 72 || value.dpi > 300) {
    throw new Error(text("preferences.invalidValue"));
  }
  return Object.freeze(value);
}

export function bindPreferences({entry, dialog, drawing, download, resetPaletteLayout, onChange}) {
  const get = id => dialog.querySelector("#preferences-" + id);
  const form = dialog.querySelector("form");
  const resetLayout = dialog.querySelector("#reset-palette-layout");
  const controls = Object.fromEntries(fields.map(key => [key, get(key.replace("_", "-"))]));
  // Without saved preferences, interface and drawing text follow the browser languages; a saved choice wins.
  const detected = browserLanguage(browserLanguages());
  const initial = Object.freeze({...defaults, ui_language: detected, language: detected});
  let current = initial;
  let storageWarning = false;
  let importTicket = 0;
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved !== null) current = validate(JSON.parse(saved));
  } catch {
    storageWarning = true;
  }

  function message(text = "", problem = false) {
    get("status").textContent = problem ? "" : text;
    get("error").textContent = problem ? text : "";
    get("error").hidden = !problem;
    if (problem) get("error").focus();
  }

  function refresh() {
    setLanguage(current.ui_language);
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
    resetLayout.checked = false;
    get("sheet").open = false;
    get("transfer").open = false;
    get("file").value = "";
    dialog.showModal();
    controls.start_view.focus();
    message(storageWarning ? text("preferences.readFailed") : "");
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    try {
      const values = validate(draft());
      try {
        localStorage.setItem(storageKey, JSON.stringify(values));
      } catch {
        throw new Error(text("preferences.saveFailed"));
      }
      current = values;
      storageWarning = false;
      refresh();
      onChange(current);
      if (resetLayout.checked) resetPaletteLayout();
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
    fill(initial);
    message(text("preferences.resetDraft"));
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
      if (file.size > 32_000) throw new Error(text("preferences.tooLarge"));
      const imported = validate(JSON.parse(await file.text()));
      if (!dialog.open || ticket !== importTicket) return;
      fill(imported);
      message(text("preferences.imported"));
    } catch (failure) {
      if (!dialog.open || ticket !== importTicket) return;
      message(failure instanceof SyntaxError ? text("project.badJson") : failure.message, true);
    }
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    importTicket++;
    const focused = document.activeElement;
    if (!entry.disabled && (focused === document.body || dialog.contains(focused))) entry.focus();
  });
  refresh();
  return {current: () => current};
}
