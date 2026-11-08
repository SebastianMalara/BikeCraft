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

const caliperDimensions = [
  ["stud_diameter_mm", "Diametro perno (mm)", 30],
  ["stud_length_mm", "Perno dalla faccia del freno (mm)", 100],
  ["stud_threaded_length_mm", "Filetto dal capo del perno (mm)", 100],
  ["nut_head_diameter_mm", "Diametro testa del dado (mm)", 60],
  ["nut_barrel_diameter_mm", "Diametro corpo del dado (mm)", 60],
  ["nut_barrel_length_mm", "Corpo del dado dal piano di appoggio (mm)", 100],
  ["nut_thread_depth_mm", "Filetto utile dall’imbocco del dado (mm)", 100],
  ["min_engagement_mm", "Presa minima richiesta (mm)", 100],
];
const attachmentLabels = {
  missing_bridge: "Aggiungi il ponticello selezionato. L’anteprima usa ancora la posizione libera.",
  missing_hole: "Aggiungi il foro passante al ponticello. L’anteprima usa ancora la posizione libera.",
  undefined_orientation: "L’orientamento sul foro è indeterminato. L’anteprima usa la posizione libera.",
};
const fitLabels = {
  missing_nut_seat: "Dichiara la sede del dado per misurare l’accoppiamento.",
  nut_seat_on_brake_face: "Il dado e il freno sono sulla stessa faccia. Cambia la faccia del freno o della sede.",
  hardware_unknown: "Inserisci le quote misurate del perno e del dado per verificare i giochi.",
  interference: "Le quote dichiarate indicano un’interferenza o una battuta.",
  no_bearing_overlap: "La testa del dado non appoggia oltre il bordo del foro.",
  no_radial_thread_overlap: "Il diametro interno dichiarato del dado è pari o superiore al diametro del perno.",
  insufficient_engagement: "La presa calcolata è inferiore al minimo dichiarato.",
  within_declared_dimensions: "Giochi e presa rientrano nelle quote dichiarate.",
};

function bridgeEditor(parent, edit) {
  const details = disclosure("Montaggio sul ponticello");
  const grid = document.createElement("div");
  grid.className = "input-grid";
  function label(container, title, input) {
    const element = document.createElement("label");
    element.append(title, input);
    if (input instanceof HTMLSelectElement) input.setAttribute("aria-label", title);
    container.append(element);
    return element;
  }
  const bridge = document.createElement("select");
  for (const [value, text] of [["", "Posizione libera"], ["seat_bridge", "Ponticello foderi alti"], ["chain_bridge", "Ponticello foderi bassi"]]) {
    bridge.add(new Option(text, value));
  }
  label(grid, "Riferimento del freno posteriore", bridge);
  const side = document.createElement("select");
  side.add(new Option("Positiva", "positive"));
  side.add(new Option("Negativa", "negative"));
  const sideField = label(grid, "Faccia del freno", side);
  const faceHelp = document.createElement("p");
  faceHelp.textContent = "La faccia positiva è il riferimento della quota asse–foro.";
  const metric = document.createElement("p");
  metric.setAttribute("role", "status");
  const hardware = disclosure("Quote misurate di perno e dado");
  const hardwareGrid = document.createElement("div");
  hardwareGrid.className = "input-grid";
  const inputs = new Map();
  for (const [key, title, max] of caliperDimensions) {
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.min = .01;
    input.max = max;
    label(hardwareGrid, title, input);
    inputs.set(key, input);
  }
  const boreDepth = document.createElement("input");
  boreDepth.type = "number";
  boreDepth.step = "any";
  boreDepth.min = .01;
  boreDepth.max = 100;
  const boreDepthField = label(hardwareGrid, "Profondità fino al fondo cieco (mm, se noto)", boreDepth);
  const shape = disclosure("Forma 3D del dado");
  const shapeGrid = document.createElement("div");
  shapeGrid.className = "input-grid";
  const shapeKind = document.createElement("select");
  for (const [value,text] of [["","Senza forma 3D"],["through","Passante"],["blind","Cieco"]]) {
    shapeKind.add(new Option(text,value));
  }
  label(shapeGrid, "Tipo di foro nel dado", shapeKind);
  const shapeFields = new Map();
  for (const [key,title] of [["head_height_mm","Altezza testa (mm)"],["bore_diameter_mm","Diametro interno del dado (mm)"]]) {
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.min = .01;
    input.max = 60;
    label(shapeGrid,title,input);
    shapeFields.set(key,input);
  }
  const shapeHelp = document.createElement("p");
  shapeHelp.textContent = "La forma 3D usa cilindri lisci per perno e dado. Nella zona filettata i due solidi possono sovrapporsi.";
  shape.append(shapeGrid,shapeHelp);
  const help = document.createElement("p");
  help.textContent = "Misura perno e dado reali. La presa minima va dichiarata per il componente scelto. Lo studio confronta gli ingombri e le lunghezze del filetto.";
  const values = document.createElement("p");
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  const actions = document.createElement("div");
  actions.className = "actions";
  const apply = document.createElement("button");
  apply.type = "button";
  apply.textContent = "Applica quote perno e dado";
  const clear = document.createElement("button");
  clear.type = "button";
  clear.textContent = "Rimuovi quote";
  actions.append(apply, clear);
  hardware.append(help, hardwareGrid, shape, values, error, actions);
  details.append(grid, faceHelp, metric, hardware);
  parent.append(details);

  let saved;
  let hardwareKey;
  let available = false;
  let ready = false;
  function syncControls() {
    bridge.disabled = !available || !ready;
    side.disabled = bridge.disabled || !saved;
    for (const input of [...inputs.values(), shapeKind, apply]) input.disabled = side.disabled;
    boreDepthField.hidden = shapeKind.value === "through";
    boreDepth.disabled = side.disabled || boreDepthField.hidden;
    for (const input of shapeFields.values()) {
      input.parentElement.hidden = !shapeKind.value;
      input.disabled = side.disabled || !shapeKind.value;
    }
    clear.disabled = side.disabled || !saved?.hardware;
  }
  const config = () => ({bridge:bridge.value, body_side:side.value});
  for (const input of [bridge, side]) {
    input.addEventListener("input", (event) => {
      event.stopPropagation();
      edit({bridge_mount:bridge.value ? {...config(), ...(saved?.hardware && {hardware:saved.hardware})} : null});
    });
  }
  for (const input of [...inputs.values(), boreDepth, ...shapeFields.values()]) {
    input.addEventListener("input", (event) => event.stopPropagation());
  }
  shapeKind.addEventListener("input", (event) => {
    event.stopPropagation();
    syncControls();
  });
  apply.addEventListener("click", () => {
    const checked = [...inputs.values()];
    if (!boreDepth.disabled && (boreDepth.value || boreDepth.validity.badInput || shapeKind.value === "blind")) {
      checked.push(boreDepth);
    }
    if (shapeKind.value) checked.push(...shapeFields.values());
    const invalid = checked.find(input => !Number.isFinite(input.valueAsNumber) || !input.validity.valid);
    if (invalid) {
      error.textContent = "Completa tutte le quote con valori positivi.";
      error.hidden = false;
      invalid.focus();
      return;
    }
    const measured = Object.fromEntries([...inputs].map(([key,input]) => [key,input.valueAsNumber]));
    if (measured.stud_threaded_length_mm > measured.stud_length_mm
        || measured.nut_barrel_diameter_mm > measured.nut_head_diameter_mm
        || !boreDepth.disabled && boreDepth.valueAsNumber < measured.nut_thread_depth_mm) {
      error.textContent = "Controlla che i filetti rientrino nelle lunghezze dichiarate e il corpo del dado nel diametro della testa.";
      error.hidden = false;
      return;
    }
    error.hidden = true;
    if (!boreDepth.disabled && boreDepth.value) measured.nut_bore_depth_mm = boreDepth.valueAsNumber;
    if (shapeKind.value) {
      const dimensions = Object.fromEntries([...shapeFields].map(([key,input]) => [key,input.valueAsNumber]));
      const length = dimensions.head_height_mm + measured.nut_barrel_length_mm;
      if (dimensions.bore_diameter_mm >= measured.nut_barrel_diameter_mm - .02
          || measured.nut_head_diameter_mm <= measured.nut_barrel_diameter_mm + .02
          || (shapeKind.value === "blind" ? measured.nut_bore_depth_mm >= length - .01
            : measured.nut_thread_depth_mm > length)) {
        error.textContent = "Controlla che il foro stia nel corpo del dado e che la sua profondità rientri nella lunghezza totale.";
        error.hidden = false;
        return;
      }
      measured.nut_shape = {...dimensions, bore_kind:shapeKind.value};
    }
    edit({bridge_mount:{...config(), hardware:measured}});
  });
  clear.addEventListener("click", () => {
    error.hidden = true;
    edit({bridge_mount:config()});
  });

  return {
    sync(current, report, visible, reset) {
      saved = current;
      available = visible;
      details.hidden = !available;
      if (!available || reset) details.open = hardware.open = shape.open = false;
      bridge.value = current?.bridge ?? "";
      side.value = current?.body_side ?? "positive";
      sideField.hidden = faceHelp.hidden = hardware.hidden = !current;
      syncControls();
      const key = JSON.stringify(current?.hardware);
      if (reset || key !== hardwareKey) {
        hardwareKey = key;
        for (const [name,input] of inputs) input.value = current?.hardware?.[name] ?? "";
        boreDepth.value = current?.hardware?.nut_bore_depth_mm ?? "";
        shapeKind.value = current?.hardware?.nut_shape?.bore_kind ?? "";
        for (const [name,input] of shapeFields) input.value = current?.hardware?.nut_shape?.[name] ?? "";
        syncControls();
        error.hidden = true;
      }
      const fit = report?.hardware_fit;
      const mm = (value) => format.format(value) + " mm";
      metric.textContent = report?.status === "attached"
        ? [`Asse–faccia freno ${mm(report.axle_to_body_face_xz_mm)}.`,
            fitLabels[fit?.status]].filter(Boolean).join(" ")
        : attachmentLabels[report?.status] ?? "";
      values.textContent = Number.isFinite(fit?.engagement_mm)
        ? [`Presa ${mm(fit.engagement_mm)} su ${mm(fit.min_engagement_mm)} richiesti`,
            `gioco radiale perno ${mm(fit.stud_radial_clearance_mm)}`,
            `corpo dado ${mm(fit.nut_barrel_radial_clearance_mm)}`,
            `testa dado ${mm(fit.nut_head_radial_clearance_mm)}`,
            Number.isFinite(fit.blind_bottom_clearance_mm) ? `fondo ${mm(fit.blind_bottom_clearance_mm)}` : null].filter(Boolean).join(" · ")
        : "";
    },
    setReady(value) {
      ready = value;
      syncControls();
    },
  };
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
    const bridgeMount = side === "rear" ? bridgeEditor(rimEditor, changes => editSide(side,changes)) : null;

    const actions = document.createElement("div");
    actions.className = "actions brake-actions";
    actions.append(button);
    details.append(editor, rimEditor, actions);
    panel.append(details);
    const record = {details, dimensions, rimDimensions, button, kind, inputs, rimInputs, metric, rimMetric, bridgeMount, current: null};
    const spacing = rimInputs.get("boss_spacing_mm");
    function availability() {
      const active = record.current && (record.current.kind ?? "disc") === kind.value;
      editor.hidden = !active || kind.value !== "disc";
      rimEditor.hidden = !active || kind.value !== "rim";
      for (const input of inputs.values()) input.disabled = editor.hidden;
      for (const input of rimInputs.values()) input.disabled = rimEditor.hidden;
      spacing.parentElement.hidden = rimMount.value !== "cantilever";
      spacing.disabled ||= spacing.parentElement.hidden;
      for (const key of ["mount_radius_mm","mount_setback_mm","angle_deg"]) {
        const input = rimInputs.get(key);
        input.parentElement.hidden = Boolean(record.current?.bridge_mount);
        input.disabled ||= input.parentElement.hidden;
      }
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
        record.bridgeMount?.sync(current?.bridge_mount, solved?.bridge_mount,
          current?.kind === "rim" && current.mount_family === "central", resetInputs);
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
      for (const record of Object.values(sides)) {
        record.button.disabled = !ready;
        record.bridgeMount?.setReady(ready);
      }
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
