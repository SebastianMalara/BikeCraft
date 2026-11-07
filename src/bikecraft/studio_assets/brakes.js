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

const rimPrimary = [
  ["mount_radius_mm", "Distanza radiale asse–attacco (mm)", 120, 450],
  ["pad_drop_mm", "Pattino sotto la sede tallone (mm)", 0, 35],
];
const rimAdvanced = [
  ["angle_deg", "Angolo sul cerchio (°)", -180, 180],
  ["mount_setback_mm", "Offset tangenziale attacco (mm)", -60, 60],
  ["pad_gap_mm", "Distanza laterale pattino–cerchio (mm)", 0, 12],
  ["pad_height_mm", "Altezza pattino (mm)", 3, 16],
  ["pad_length_mm", "Lunghezza pattino (mm)", 20, 70],
];
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

function disclosure(title) {
  const details = document.createElement("details");
  details.className = "advanced-controls";
  const summary = document.createElement("summary");
  summary.textContent = title;
  details.append(summary);
  return details;
}

export function bindBrakes(parent, editSide) {
  const panel = disclosure("Freni");
  panel.id = "brake-panel";
  const introduction = document.createElement("p");
  introduction.textContent = "Scegli il tipo di freno per ogni ruota. Quote e ingombri sono di studio.";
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
    const rimInputs = new Map();
    function field(container, key, title, input, target = inputs) {
      input.id = `brake-${side}-${target === rimInputs ? "rim-" : ""}${key}`;
      const label = document.createElement("label");
      label.htmlFor = input.id;
      const text = document.createElement("span");
      text.id = input.id + "-label";
      text.textContent = title;
      input.setAttribute("aria-labelledby", text.id);
      label.append(text, input);
      container.append(label);
      target?.set(key, input);
    }
    function numbers(container, definitions, target) {
      for (const [key, title, min, max] of definitions) {
        const input = document.createElement("input");
        input.type = "number";
        input.min = min;
        input.max = max;
        input.step = "any";
        input.required = true;
        field(container, key, title, input, target);
      }
    }
    numbers(grid, primary, inputs);
    numbers(dimensionGrid, advanced, inputs);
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
    const kind = document.createElement("select");
    kind.add(new Option("Disco", "disc"));
    kind.add(new Option("Pattino", "rim"));
    field(details, "kind", "Tipo freno", kind, null);
    const rimEditor = document.createElement("div");
    const rimGrid = document.createElement("div");
    rimGrid.className = "input-grid";
    const rimMount = document.createElement("select");
    rimMount.add(new Option("Foro centrale", "central"));
    rimMount.add(new Option("Due perni (cantilever)", "cantilever"));
    field(rimGrid, "mount_family", "Fissaggio del freno a pattino", rimMount, rimInputs);
    numbers(rimGrid, rimPrimary, rimInputs);
    numbers(rimGrid, [["boss_spacing_mm", "Interasse perni (mm)", 40, 130]], rimInputs);
    const rimMetric = document.createElement("p");
    rimMetric.setAttribute("role", "status");
    const rimDimensions = disclosure("Quote pattini e orientamento");
    const rimDimensionGrid = document.createElement("div");
    rimDimensionGrid.className = "input-grid";
    numbers(rimDimensionGrid, rimAdvanced, rimInputs);
    const rimHelp = document.createElement("p");
    rimHelp.textContent = "Il cambio di fissaggio carica la sua distanza radiale iniziale. La posizione dei pattini segue il cerchio.";
    rimDimensions.append(rimDimensionGrid);
    rimEditor.append(rimGrid, rimMetric, rimHelp, rimDimensions);

    const actions = document.createElement("div");
    actions.className = "actions brake-actions";
    actions.append(button);
    details.append(editor, rimEditor, actions);
    panel.append(details);
    const record = {details, dimensions, rimDimensions, button, kind, inputs, rimInputs, metric, rimMetric, current: null};
    const spacing = rimInputs.get("boss_spacing_mm");
    function availability() {
      const active = record.current && (record.current.kind ?? "disc") === kind.value;
      editor.hidden = !active || kind.value !== "disc";
      rimEditor.hidden = !active || kind.value !== "rim";
      for (const input of inputs.values()) input.disabled = editor.hidden;
      for (const input of rimInputs.values()) input.disabled = rimEditor.hidden;
      spacing.parentElement.hidden = rimMount.value !== "cantilever";
      spacing.disabled ||= spacing.parentElement.hidden;
    }
    record.availability = availability;
    kind.addEventListener("input", (event) => {
      availability();
      if (!record.current) event.stopPropagation();
    });
    rimMount.addEventListener("input", availability);
    sides[side] = record;
    button.addEventListener("click", () => editSide(side, record.current ? null : kind.value === "rim" ? {kind: "rim"} : {}));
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
        if (current || resetInputs) record.kind.value = current?.kind ?? "disc";
        record.button.textContent = current ? "Rimuovi freno" : "Aggiungi freno";
        record.button.setAttribute("aria-label", record.button.textContent + (side === "front" ? " anteriore" : " posteriore"));
        if (resetInputs || !current || current.kind === "rim") record.dimensions.open = false;
        if (resetInputs || current?.kind !== "rim") record.rimDimensions.open = false;
        for (const [key, input] of [...record.inputs, ...record.rimInputs]) {
          const value = String(current?.[key] ?? "");
          if (input.value !== value || input.validity.badInput) input.value = value;
        }
        record.availability();
        const solved = resolved?.sides[side];
        const pitch = solved?.bolt_spacing_mm;
        record.metric.textContent = solved?.kind !== "rim" && Number.isFinite(pitch) ? `Interasse nominale ${pitch} mm · compatibilità da verificare` : "";
        if (solved?.kind === "rim") {
          const alignment = solved.pad_rim_alignment === "overhang" ? "I pattini sporgono dal profilo del cerchio." : "Pattini entro il profilo del cerchio.";
          record.rimMetric.textContent = `Portata radiale ${format.format(solved.signed_radial_reach_mm)} mm. ${alignment}`;
        } else {
          record.rimMetric.textContent = "";
        }
      }
      if (resetInputs) panel.open = false;
    },
    changes() {
      const changes = {};
      for (const [side, record] of Object.entries(sides)) {
        if (!record.current) continue;
        const currentKind = record.current.kind ?? "disc";
        if (record.kind.value !== currentKind) {
          changes[side] = {kind: record.kind.value};
          continue;
        }
        const active = currentKind === "rim" ? record.rimInputs : record.inputs;
        for (const [key, input] of active) {
          if (input.disabled) continue;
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
