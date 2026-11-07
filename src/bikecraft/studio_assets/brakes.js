const options = [
  ["flat_mount", "Flat mount"], ["flat_thru", "Flat thru-bolt"],
  ["post_mount", "Post mount"], ["is_mount", "International Standard"],
];
const primary = [
  ["rotor_diameter_mm", "Diametro disco (mm)", 120, 240],
  ["caliper_angle_deg", "Angolo pinza (°)", -180, 180],
];
const advanced = [
  ["rotor_thickness_mm", "Spessore disco (mm)", 1, 4],
  ["track_width_mm", "Larghezza pista (mm)", 5, 30],
  ["rotor_inset_mm", "Disco dal lato sinistro mozzo (mm)", 2, 40],
  ["mount_inset_mm", "Attacco dal lato sinistro mozzo (mm)", 0, 40],
  ["mount_radius_mm", "Distanza asse–attacco (mm)", 25, 180],
];

function disclosure(title) {
  const details = document.createElement("details");
  details.className = "advanced-controls";
  const summary = document.createElement("summary");
  summary.textContent = title;
  details.append(summary);
  return details;
}

export function bindBrakes(parent, editSide) {
  const panel = disclosure("Freni a disco");
  panel.id = "brake-panel";
  const introduction = document.createElement("p");
  introduction.textContent = "Rotori e pinze di studio. Gli attacchi indicano l’interasse nominale dei fori.";
  panel.append(introduction);
  const sides = {};
  for (const [side, name] of [["front", "Anteriore"], ["rear", "Posteriore"]]) {
    const details = disclosure(name);
    details.id = "brake-" + side;
    details.name = "brake-sides";
    const button = document.createElement("button");
    button.type = "button";
    button.id = "brake-toggle-" + side;
    const editor = document.createElement("div");
    const grid = document.createElement("div");
    grid.className = "input-grid";
    const dimensions = disclosure("Quote disco e attacco");
    const dimensionGrid = document.createElement("div");
    dimensionGrid.className = "input-grid";
    const inputs = new Map();
    function field(container, key, title, input) {
      input.id = `brake-${side}-${key}`;
      const label = document.createElement("label");
      label.htmlFor = input.id;
      const text = document.createElement("span");
      text.id = input.id + "-label";
      text.textContent = title;
      input.setAttribute("aria-labelledby", text.id);
      label.append(text, input);
      container.append(label);
      inputs.set(key, input);
    }
    for (const [container, definitions] of [[grid, primary], [dimensionGrid, advanced]]) {
      for (const [key, title, min, max] of definitions) {
        const input = document.createElement("input");
        input.type = "number";
        input.min = min;
        input.max = max;
        input.step = "any";
        input.required = true;
        field(container, key, title, input);
      }
    }
    const mount = document.createElement("select");
    for (const [value, text] of options) {
      if (value !== "flat_thru" || side === "front") mount.add(new Option(text, value));
    }
    field(grid, "mount_family", "Tipo attacco", mount);
    const adapter = document.createElement("select");
    adapter.add(new Option("Assente", "false"));
    adapter.add(new Option("Ingombro generico", "true"));
    field(grid, "adapter", "Adattatore", adapter);

    const metric = document.createElement("p");
    metric.id = "brake-metric-" + side;
    const help = document.createElement("p");
    help.textContent = "Angolo verso l’alto a partire dall’anteriore. Le quote laterali crescono verso l’interno del mozzo.";
    dimensions.append(dimensionGrid, help);
    editor.append(grid, metric, dimensions);
    details.append(button, editor);
    panel.append(details);
    const record = {details, dimensions, editor, button, inputs, metric, current: null};
    sides[side] = record;
    button.addEventListener("click", () => editSide(side, record.current ? null : {}));
  }
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.hidden = true;
  panel.append(error);
  parent.append(panel);
  return {
    panel,
    sync(settings, resolved, resetInputs) {
      for (const [side, record] of Object.entries(sides)) {
        const current = settings?.[side] ?? null;
        record.current = current;
        record.editor.hidden = !current;
        record.button.textContent = current ? "Rimuovi freno" : "Aggiungi freno";
        record.button.setAttribute("aria-label", record.button.textContent + (side === "front" ? " anteriore" : " posteriore"));
        if (resetInputs || !current) record.dimensions.open = false;
        for (const [key, input] of record.inputs) {
          input.disabled = !current;
          const value = String(current?.[key] ?? "");
          if (input.value !== value || input.validity.badInput) input.value = value;
        }
        const pitch = resolved?.sides[side]?.bolt_spacing_mm;
        record.metric.textContent = Number.isFinite(pitch) ? `Interasse nominale ${pitch} mm · compatibilità da verificare` : "";
      }
      if (resetInputs) panel.open = false;
    },
    changes() {
      const changes = {};
      for (const [side, record] of Object.entries(sides)) {
        if (!record.current) continue;
        for (const [key, input] of record.inputs) {
          const value = key === "adapter" ? input.value === "true"
            : input.type === "number" ? input.valueAsNumber : input.value;
          if (value !== record.current[key]) (changes[side] ??= {})[key] = value;
        }
      }
      return changes;
    },
    setReady(ready) {
      for (const record of Object.values(sides)) record.button.disabled = !ready;
    },
    setError(message = "") {
      error.textContent = message;
      error.hidden = !message;
    },
    select(side) {
      panel.open = true;
      sides[side].details.open = true;
    },
  };
}
