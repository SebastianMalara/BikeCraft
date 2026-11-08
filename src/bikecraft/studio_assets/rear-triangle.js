import {CoreUnavailableError} from "./core-client.js";

const stayNames = {
  chain_left: "Fodero basso sinistro", chain_drive: "Fodero basso lato trasmissione",
  seat_left: "Fodero alto sinistro", seat_drive: "Fodero alto lato trasmissione",
};
const bridgeNames = {chain_bridge: "Ponticello foderi bassi", seat_bridge: "Ponticello foderi alti"};
const partNames = {...stayNames, dropout_left: "Forcellino sinistro", dropout_drive: "Forcellino lato trasmissione", ...bridgeNames};
const bridgeDefaults = {from_dropout_mm: 340, axle_to_center_xz_mm: 340, axle_to_hole_face_xz_mm: 340,
  diameter_mm: 14, normal_diameter_mm: 12, brake_hole_diameter_mm: 6, wall_mm: 1, drive_offset_mm: 0, rise_mm: 0};
const dropoutFields = [
  ["left_reference_y_mm", "Riferimento sinistro Y (mm)", 0, 200],
  ["drive_reference_y_mm", "Riferimento trasmissione Y (mm)", -200, 0],
  ["plate_length_mm", "Lunghezza piastra (mm)", 5, 200],
  ["plate_height_mm", "Altezza piastra (mm)", 5, 200],
  ["plate_thickness_mm", "Spessore piastra (mm)", 0, 40],
  ["axle_diameter_mm", "Diametro foro asse (mm)", 1, 40],
  ["hub_seat_diameter_mm", "Diametro sede mozzo (mm, se noto)", 1, 100, false],
];
const limitFields = [["slider_min_mm", "Limite anteriore (mm)", -100, 100],
  ["slider_max_mm", "Limite posteriore (mm)", -100, 100]];
const hoodFields = [
  ["diameter_mm", "Diametro d’innesto (mm)", 2, 160, false],
  ["center_x_mm", "Centro X (mm)", -100, 100],
  ["center_z_mm", "Centro Z (mm)", -100, 100],
  ["inward_limit_mm", "Limite verso l’interno (mm)", -100, 100],
  ["outward_limit_mm", "Limite verso l’esterno (mm)", -100, 100],
];
const clearanceStates = {
  clear: "Separati nel modello", overlap: "Sovrapposizione dell’inviluppo",
  inconclusive: "Intervallo non conclusivo", unknown: "Non valutabile",
};
const errors = new Map([
  ["Slider position must lie within its travel", "La posizione dello slider deve rientrare nella corsa impostata."],
  ["Axle slot must remain inside the plate", "Il foro o l’asola deve rimanere all’interno della piastra."],
  ["Invalid dropout hood cylinder", "Controlla il diametro d’innesto e l’ordine dei limiti. Il limite esterno deve superare quello interno di oltre 0,1 mm."],
  ["Invalid dropout flange dimensions or sector", "Controlla il diametro, i limiti e l’angolo della flangia. Il limite esterno deve superare quello interno di oltre 0,1 mm."],
  ["Dropout flange wall must be below its radius", "Lo spessore radiale deve essere maggiore di zero e minore del raggio della flangia."],
  ["Stay endpoint must lie within the dropout plate or declared hood", "Sposta l’attacco del fodero dentro la piastra o la superficie d’innesto dichiarata."],
  ["Hub seat recess exceeds dropout thickness", "La profondità della sede supera lo spessore del forcellino."],
  ["Hub seat diameter must exceed axle diameter", "Il diametro della sede mozzo deve superare quello del foro asse."],
  ["Stay endpoint falls within the declared hub seat recess", "Sposta l’attacco del fodero fuori dall’incavo della sede mozzo."],
  ["Stay bend radius is too small for its section", "Aumenta il raggio della piega per contenere la sezione del fodero."],
  ["Stay bends overlap or leave no tangent length", "Le pieghe si sovrappongono o lasciano troppo poco tratto diritto."],
  ["Stay bend has no definable angle", "Imposta uno scostamento Y o Z per creare la piega."],
  ["Stay bends must be ordered", "Ordina le pieghe dalla partenza verso il forcellino."],
  ["Stay wall must be below its radius", "Lo spessore della parete deve essere minore del raggio del fodero."],
  ["Invalid bridge dimensions", "La parete deve essere minore di metà del diametro più piccolo. Per un ponticello curvo, la freccia minima è 0,01 mm."],
  ["Bridge attachment lies outside the stay", "La distanza dall’attacco al forcellino deve collocare entrambe le estremità all’interno dei foderi."],
  ["Bridge needs separated left and drive attachment points", "Scegli due posizioni con spazio sufficiente tra i foderi."],
  ["Bridge rise must be less than half its span", "Riduci la freccia a meno di metà della distanza tra gli attacchi."],
  ["Bridge axle distance is unreachable on these stays", "La distanza dall’asse non è raggiungibile con questi foderi. Modifica la distanza, la freccia o l’asimmetria."],
  ["Bridge brake hole is too large for the radial bore", "Riduci il diametro del foro. Deve attraversare entrambe le pareti senza raggiungere i bordi del ponticello."],
  ["Bridge nut recess requires a through hole", "Attiva il foro passante prima di aggiungere la sede per il dado."],
  ["Bridge nut recess diameter must exceed the hole and fit the bridge", "Scegli un diametro della sede maggiore del foro e minore del diametro radiale del ponticello."],
  ["Bridge nut recess needs a complete seat within one wall", "La profondità deve creare un anello completo senza sfondare la parete. Controlla diametro della sede e spessore."],
]);

const mm = (value) => value.toLocaleString("it-IT", {maximumFractionDigits: 2}) + " mm";

function numericField(key, title, min, max, required = true) {
  const label = document.createElement("label");
  label.textContent = title;
  const input = document.createElement("input");
  input.type = "number";
  input.step = "any";
  input.min = min;
  input.max = max;
  input.required = required;
  input.dataset.rearValue = key;
  label.append(input);
  return {label, input};
}

function fieldsFor(scope, definitions) {
  const fields = new Map();
  for (const definition of definitions) {
    const {label, input} = numericField(...definition);
    fields.set(definition[0], input);
    scope.append(label);
  }
  return fields;
}

function bridgeEditor(container, role, title) {
  const fieldset = document.createElement("fieldset");
  fieldset.id = "rear-editor-" + role;
  fieldset.className = "tube-row";
  const label = document.createElement("label");
  label.className = "rear-bridge-toggle";
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  enabled.id = "rear-" + role;
  label.append(enabled, title);
  const grid = document.createElement("div");
  grid.className = "input-grid rear-grid";
  const referenceLabel = document.createElement("label");
  referenceLabel.textContent = "Riferimento della distanza";
  const reference = document.createElement("select");
  reference.add(new Option("Lungo il fodero sinistro", "from_dropout_mm"));
  reference.add(new Option("Dall’asse posteriore", "axle_to_center_xz_mm"));
  const faceReference = new Option("Asse–faccia foro", "axle_to_hole_face_xz_mm");
  reference.add(faceReference);
  referenceLabel.append(reference);
  grid.append(referenceLabel);
  const fields = fieldsFor(grid, [
    ["from_dropout_mm", "Distanza lungo il fodero sinistro (mm)", .01, 1000],
    ["axle_to_center_xz_mm", "Asse–centro in laterale (mm)", .01, 1000],
    ["axle_to_hole_face_xz_mm", "Asse–faccia del foro in laterale (mm)", .01, 1000],
    ["diameter_mm", "Diametro del ponticello (mm)", 4, 60],
    ["wall_mm", "Parete del ponticello (mm)", .01, 30],
  ]);
  const profile = document.createElement("details");
  profile.className = "advanced-controls";
  const profileSummary = document.createElement("summary");
  const ovalLabel = document.createElement("label");
  ovalLabel.className = "rear-bridge-toggle";
  const oval = document.createElement("input");
  oval.type = "checkbox";
  ovalLabel.append(oval, "Usa sezione ovale");
  const {label: normalLabel, input: normal} = numericField("normal_diameter_mm", "Diametro perpendicolare (mm)", 4, 60);
  const normalRow = document.createElement("div");
  normalRow.className = "input-grid rear-grid";
  normalRow.append(normalLabel);
  const profileHelp = document.createElement("p");
  profileHelp.textContent = "Il diametro principale è radiale rispetto alla curva. Il secondo diametro è perpendicolare al suo piano.";
  profile.append(profileSummary, ovalLabel, normalRow, profileHelp);
  const drilling = document.createElement("details");
  drilling.className = "advanced-controls";
  const drillingSummary = document.createElement("summary");
  drillingSummary.textContent = "Foro del ponticello";
  const drillLabel = document.createElement("label");
  drillLabel.className = "rear-bridge-toggle";
  const drill = document.createElement("input");
  drill.type = "checkbox";
  drillLabel.append(drill, "Aggiungi foro passante");
  const drillRow = document.createElement("div");
  drillRow.className = "input-grid rear-grid";
  const drillFields = fieldsFor(drillRow, [["brake_hole_diameter_mm", "Diametro del foro (mm)", 1, 30]]);
  const nutSeat = document.createElement("details");
  nutSeat.className = "advanced-controls";
  const nutSummary = document.createElement("summary");
  nutSummary.textContent = "Sede per il dado";
  const nutLabel = document.createElement("label");
  nutLabel.className = "rear-bridge-toggle";
  const nut = document.createElement("input");
  nut.type = "checkbox";
  nutLabel.append(nut, "Aggiungi sede per il dado");
  const nutRow = document.createElement("div");
  nutRow.className = "input-grid rear-grid";
  const sideLabel = document.createElement("label");
  sideLabel.textContent = "Faccia della sede";
  const nutSide = document.createElement("select");
  nutSide.add(new Option("Opposta al riferimento asse–foro", "negative"));
  nutSide.add(new Option("Del riferimento asse–foro", "positive"));
  sideLabel.append(nutSide);
  nutRow.append(sideLabel);
  const nutFields = fieldsFor(nutRow, [
    ["diameter_mm", "Diametro sede (mm)", .01, 60],
    ["depth_mm", "Profondità sede (mm)", .01, 30],
  ]);
  const nutHelp = document.createElement("p");
  nutHelp.textContent = "La profondità parte dalla superficie del grezzo lungo l’asse del foro. Il fondo della sede deve rimanere nella parete.";
  nutSeat.append(nutSummary, nutLabel, nutRow, nutHelp);
  drilling.append(drillingSummary, drillLabel, drillRow, nutSeat);
  const options = document.createElement("details");
  options.className = "advanced-controls";
  const summary = document.createElement("summary");
  summary.textContent = "Curvatura e asimmetria";
  const help = document.createElement("p");
  help.textContent = "Una freccia positiva allontana il centro dal riferimento dei forcellini. Una correzione positiva sposta l’attacco lato trasmissione più avanti sul fodero.";
  const advanced = document.createElement("div");
  advanced.className = "input-grid rear-grid";
  const other = fieldsFor(advanced, [
    ["rise_mm", "Freccia al centro (mm)", -100, 100],
    ["drive_offset_mm", "Correzione lato trasmissione (mm)", -500, 500],
  ]);
  options.append(summary, help, advanced);
  const inputs = new Map([...fields, ["normal_diameter_mm", normal], ...drillFields, ...other]);
  const sync = () => {
    grid.hidden = profile.hidden = drilling.hidden = options.hidden = !enabled.checked;
    reference.disabled = !enabled.checked;
    for (const input of inputs.values()) input.disabled = !enabled.checked;
    oval.disabled = !enabled.checked;
    normalRow.hidden = profileHelp.hidden = !oval.checked;
    normal.disabled ||= !oval.checked;
    drill.disabled = !enabled.checked;
    faceReference.disabled = faceReference.hidden = !drill.checked;
    drillRow.hidden = !drill.checked;
    drillFields.get("brake_hole_diameter_mm").disabled ||= !drill.checked;
    nutSeat.hidden = !drill.checked;
    nut.disabled = !enabled.checked || !drill.checked;
    nutRow.hidden = nutHelp.hidden = nut.disabled || !nut.checked;
    nutSide.disabled = nutRow.hidden;
    for (const input of nutFields.values()) input.disabled = nutRow.hidden;
    drillingSummary.textContent = drill.checked ? "Foro passante" : "Foro del ponticello";
    if (!drill.checked && reference.value === faceReference.value) reference.value = "axle_to_center_xz_mm";
    profileSummary.textContent = oval.checked ? "Sezione ovale" : "Sezione tonda";
    for (const key of ["from_dropout_mm", "axle_to_center_xz_mm", "axle_to_hole_face_xz_mm"]) {
      const input = inputs.get(key);
      input.parentElement.hidden = key !== reference.value;
      input.disabled ||= input.parentElement.hidden;
    }
  };
  enabled.addEventListener("change", sync);
  oval.addEventListener("change", sync);
  drill.addEventListener("change", sync);
  nut.addEventListener("change", sync);
  reference.addEventListener("change", sync);
  fieldset.append(label, grid, profile, drilling, options);
  container.append(fieldset);
  return {enabled, inputs, oval, drill, drilling, nut, nutSeat, nutSide, nutFields, reference, sync};
}

function targetName(row) {
  if (row.target_kind === "tire") return "Pneumatico posteriore";
  if (row.target_kind === "chainring_pitch_proxy") {
    const index = /_(\d+)$/.exec(row.target_id)?.[1];
    return index === undefined ? "Corone · circonferenza primitiva" : "Corona " + (Number(index) + 1) + " · circonferenza primitiva";
  }
  if (row.target_kind === "sprocket_outer_envelope") {
    const match = /^(chainring|cog)_(\d+)_outer$/.exec(row.target_id);
    if (!match) return "Diametro esterno";
    const [, type, index] = match;
    return (type === "chainring" ? "Corona " : "Pignone ") + (Number(index) + 1) + " · diametro esterno";
  }
  if (row.target_kind === "chainring_bolt_sweep") {
    const index = /^chainring_(\d+)_bolt_sweep$/.exec(row.target_id)?.[1];
    return index === undefined ? "Teste dei bulloni · giro completo"
      : "Corona " + (Number(index) + 1) + " · teste dei bulloni, giro completo";
  }
  if (row.target_kind === "crank_proxy" || row.target_kind === "crank_sweep") {
    const scope = row.target_kind === "crank_sweep" ? "giro completo" : "posizione attuale";
    const name = row.target_id.startsWith("cranks") ? "Pedivelle"
      : row.target_id.startsWith("crank_left") ? "Pedivella sinistra" : "Pedivella lato trasmissione";
    return name + " · " + scope;
  }
  return row.target_id;
}

export function bindRearTriangle({drawing, currentDocument, currentConstraints, seed, apply, reveal, cancel, active, activate, refresh, formatError}) {
  const byId = (id) => document.getElementById(id);
  const dialog = byId("rear-triangle-editor");
  const form = byId("rear-triangle-form");
  const edit = byId("configure-rear-triangle");
  const mode = byId("rear-dropout-mode");
  const position = byId("rear-slider-position");
  const overlays = byId("rear-plan-overlay");
  const member = byId("rear-member");
  const stayMember = byId("rear-stay-member");
  const bendRows = byId("rear-bend-rows");
  const applyButton = byId("rear-apply");
  const cancelButton = byId("rear-cancel");
  const dropouts = fieldsFor(byId("rear-dropout-dimensions"), dropoutFields);
  const limits = fieldsFor(byId("rear-slider-limits"), limitFields);
  const bridgeFields = byId("rear-bridge-fields");
  const bridges = Object.entries(bridgeNames).map(([role, name]) => [role, bridgeEditor(bridgeFields, role, name)]);
  const hoods = ["left", "drive"].map(side => [side, fieldsFor(byId("rear-hood-" + side), hoodFields)]);
  const flange = fieldsFor(byId("rear-flange-fields"), [...hoodFields,
    ["center_angle_deg", "Angolo centrale (°)", -180, 180],
    ["sweep_deg", "Ampiezza totale (°)", 0, 360],
    ["wall_mm", "Spessore radiale 3D (mm)", 0, 80, false],
  ]);
  const size = fieldsFor(byId("rear-stay-dimensions"), [
    ["diameter_mm", "Diametro (mm)", 2, 80], ["wall_mm", "Parete (mm)", 0, 20],
  ]);
  const offsetFields = new Map();
  for (const [key, label] of [["start_offset_mm", "Attacco anteriore"], ["end_offset_mm", "Attacco al forcellino"]]) {
    const group = document.createElement("fieldset");
    group.className = "tube-row";
    const legend = document.createElement("legend");
    legend.textContent = label;
    const grid = document.createElement("div");
    grid.className = "input-grid rear-grid";
    offsetFields.set(key, fieldsFor(grid, ["X", "Y", "Z"].map((axis) =>
      [axis, label + " " + axis + " (mm)", -500, 500])));
    group.append(legend, grid);
    byId("rear-stay-offset-fields").append(group);
  }
  for (const [role, label] of Object.entries(partNames)) member.add(new Option(label, role));
  for (const [role, label] of Object.entries(stayNames)) stayMember.add(new Option(label, role));
  member.value = "chain_drive";
  let result;
  let plan = false;
  let ready = false;
  let busy = false;
  let base;
  let draft;
  let existing = false;
  let draftStay;
  let positionOnly = false;

  function syncEnvelopeInputs(fields) {
    const enabled = fields.get("diameter_mm").value !== "" && !positionOnly;
    for (const [key, input] of fields) input.disabled = key === "diameter_mm" ? positionOnly : !enabled;
  }
  for (const fields of [...hoods.map(([, fields]) => fields), flange]) {
    fields.get("diameter_mm").addEventListener("input", () => syncEnvelopeInputs(fields));
  }

  function currentResolved() {
    return result?.rear_triangle;
  }

  function storedConfiguration(document) {
    return (document?.frame ?? document)?.geometry?.rear_triangle;
  }

  function sliderAllowed() {
    const {frame_locked, locked_fields} = currentConstraints();
    if (locked_fields.includes("rear_triangle")) return false;
    if (!frame_locked) return true;
    return currentResolved()?.dropouts.mode === "slider" && !locked_fields.includes("chainstay");
  }

  function syncAvailability() {
    edit.disabled = !ready || !sliderAllowed();
    byId("rear-editor-controls").disabled = busy || !draft;
    applyButton.disabled = busy || !draft;
    cancelButton.disabled = busy;
    dialog.setAttribute("aria-busy", String(busy));
  }

  function message(text = "") {
    byId("rear-editor-status").textContent = text;
  }

  function showError(text = "") {
    const element = byId("rear-editor-error");
    element.hidden = !text;
    const match = /^(chain_left|chain_drive|seat_left|seat_drive|chain_bridge|seat_bridge): (.+)$/.exec(text);
    element.textContent = match ? partNames[match[1]] + " · " + (errors.get(match[2]) ?? match[2]) : errors.get(text) ?? text;
  }

  function syncSelection() {
    const rear = currentResolved();
    const role = member.value;
    const bridge = rear?.bridges?.[role];
    const stay = rear?.stays[role] ?? bridge;
    const nut = bridge?.brake_hole?.nut_recess;
    const spacing = rear?.dropouts;
    const showSelection = Boolean(rear && active() && byId("panel-tubes").open);
    for (const element of drawing.querySelectorAll("[data-rear-part]")) {
      element.classList.toggle("selected-rear", showSelection && role === element.dataset.rearPart);
    }
    byId("rear-member-summary").textContent = stay
      ? ["Sviluppo " + mm(stay.length_mm),
          stay.normal_diameter_mm ? `Ovale ${mm(stay.diameter_mm)} × ${mm(stay.normal_diameter_mm)}` : "Diametro " + mm(stay.diameter_mm),
          "Parete " + mm(stay.wall_mm),
          ...(bridge ? ["Asse–centro in laterale " + mm(bridge.axle_to_center_xz_mm)] : []),
          ...(bridge?.brake_hole ? ["Foro Ø " + mm(bridge.brake_hole.diameter_mm),
            "Asse–faccia in laterale " + mm(bridge.brake_hole.axle_to_face_xz_mm)] : []),
          ...(nut ? ["Sede dado Ø " + mm(nut.diameter_mm), "Profondità " + mm(nut.depth_mm)] : [])].join(" · ")
      : spacing ? "Piano di riferimento Y " + mm(role === "dropout_left" ? spacing.left_reference_y_mm : spacing.drive_reference_y_mm) : "";
    const envelope = stay?.continuous_envelope;
    const envelopeStatus = byId("rear-envelope-status");
    envelopeStatus.hidden = !envelope;
    envelopeStatus.textContent = envelope?.status === "separated"
      ? "Modello analitico senza auto-intersezioni."
      : "Controllo delle auto-intersezioni inconcludente.";
    if (envelope?.intervals_mm) {
      envelopeStatus.textContent += " Tratti da controllare dall’inizio del fodero · " +
        envelope.intervals_mm.map(([from, to]) => mm(from) + "–" + mm(to)).join(" e ") + ".";
    }
    const report = rear?.clearance ?? result?.rear_clearance;
    const rows = stay ? report?.rows?.filter((row) => row.stay_id === role) ?? [] : [];
    byId("rear-clearance-details").hidden = !rows.length;
    byId("rear-clearance-rows").replaceChildren(...rows.map((row) => {
      const group = document.createElement("div");
      group.dataset.status = row.status;
      const target = document.createElement("dt");
      target.textContent = targetName(row);
      const value = document.createElement("dd");
      const interval = Number.isFinite(row.lower_mm) && Number.isFinite(row.upper_mm)
        ? " · da " + mm(row.lower_mm) + " a " + mm(row.upper_mm) : "";
      value.textContent = (clearanceStates[row.status] ?? clearanceStates.unknown) + interval;
      if (row.witness_center_mm?.every(Number.isFinite)) {
        const witness = document.createElement("small");
        witness.textContent = "Campione sul fodero · " + row.witness_center_mm.map((coordinate, index) =>
          ["X", "Y", "Z"][index] + " " + mm(coordinate)).join(" · ");
        value.append(witness);
      }
      group.append(target, value);
      return group;
    }));
  }

  function syncPlanLayers() {
    const visible = Boolean(currentResolved() && plan && drawing.querySelector("[data-seating], [data-drivetrain]"));
    byId("rear-plan-overlay-row").hidden = !visible;
    drawing.dataset.rearClearPlan = String(visible && !overlays.checked);
  }

  function sync(next, reset, view) {
    result = next;
    plan = view === "top";
    if (reset) {
      member.value = "chain_drive";
      byId("rear-clearance-details").open = false;
      overlays.checked = false;
    }
    const rear = currentResolved();
    for (const option of member.options) {
      if (bridgeNames[option.value]) option.hidden = !rear?.bridges?.[option.value];
    }
    if (bridgeNames[member.value] && !rear?.bridges?.[member.value]) member.value = "chain_drive";
    const hubWarning = byId("rear-hub-warning");
    hubWarning.hidden = true;
    byId("rear-triangle-selection").hidden = !rear;
    byId("rear-ds-field").hidden = !rear;
    if (!rear) {
      byId("rear-triangle-summary").textContent = "Carro standard del progetto.";
      edit.textContent = "Configura carro";
    } else {
      const d = rear.dropouts;
      byId("rear-ds").textContent = mm(d.reference_spacing_mm);
      const slider = d.mode === "slider";
      const {frame_locked, locked_fields} = currentConstraints();
      const interfaceCheck = {
        unknown: "Diametro asse mozzo sconosciuto",
        diameter_mismatch: "Diametro asse incompatibile con il foro",
        diameter_only: "Confronto limitato al diametro asse",
      }[d.interface_check?.axle_status];
      const gaps = d.hub_seat_plane_gap_mm;
      const gapNotes = [
        gaps?.left > 0 ? "Distacco sinistro dal piano " + mm(gaps.left) : null,
        gaps?.drive > 0 ? "Distacco lato trasmissione dal piano " + mm(gaps.drive) : null,
      ].filter(Boolean);
      const needsRecess = d.old_mm / 2 > Math.min(d.left_reference_y_mm, -d.drive_reference_y_mm);
      if (d.hub_seat_status === "unknown" && needsRecess) gapNotes.push("Profondità della sede mozzo da verificare");
      if (gapNotes.length || (d.hub_seat_diameter_mm && d.interface_check?.hub_seat_fit === "unknown")) {
        gapNotes.push("Accoppiamento del mozzo da verificare");
        hubWarning.textContent = gapNotes.join(" · ");
        hubWarning.hidden = false;
      }
      byId("rear-triangle-summary").textContent = [
        slider ? "Slider " + mm(d.slider_position_mm) : "Forcellini fissi",
        d.hub_seat_status === "unknown" ? "Sede mozzo sconosciuta" : "Sede mozzo dichiarata " + mm(d.hub_seat_diameter_mm),
        interfaceCheck,
        slider && frame_locked && locked_fields.includes("chainstay") ? "Regolazione bloccata dal carro diretto" : null,
      ].filter(Boolean).join(" · ");
      edit.textContent = frame_locked && slider ? "Regola slider" : "Modifica carro";
    }
    syncPlanLayers();
    syncSelection();
    syncAvailability();
  }

  function updateMode(seedLimits = false) {
    const slider = mode.value === "slider";
    byId("rear-slider-row").hidden = !slider;
    byId("rear-slider-limits").hidden = !slider;
    position.disabled = !slider;
    for (const input of limits.values()) input.disabled = !slider;
    if (slider && seedLimits && [...limits.values()].every((input) => input.valueAsNumber === 0)) {
      limits.get("slider_min_mm").value = -10;
      limits.get("slider_max_mm").value = 10;
    }
    const motion = positionOnly
      ? "Telaio bloccato. I foderi restano fermi e si spostano asse e ruota."
      : "Telaio libero. Si spostano forcellini e foderi. L’asse resta fermo.";
    const minimum = limits.get("slider_min_mm").valueAsNumber;
    const maximum = limits.get("slider_max_mm").valueAsNumber;
    const travel = Number.isFinite(minimum) && Number.isFinite(maximum) ? " Corsa da " + mm(minimum) + " a " + mm(maximum) + "." : "";
    byId("rear-slider-help").textContent = motion + " Un valore positivo arretra l’asse rispetto al forcellino." + travel;
  }

  function syncBends() {
    [...bendRows.children].forEach((row, index) => {
      row.querySelector("legend").textContent = "Piega " + (index + 1);
      row.querySelector("button").setAttribute("aria-label", "Rimuovi piega " + (index + 1));
    });
    byId("rear-add-bend").disabled = bendRows.children.length >= 3;
  }

  function bendRow(bend) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    row.dataset.fraction = bend.fraction;
    const legend = document.createElement("legend");
    const grid = document.createElement("div");
    grid.className = "input-grid rear-grid";
    const fields = fieldsFor(grid, [
      ["fraction", "Posizione sulla corda (%)", 0, 100], ["offset_y_mm", "Scostamento Y (mm)", -200, 200],
      ["offset_z_mm", "Scostamento Z (mm)", -200, 200], ["radius_mm", "Raggio (mm)", 0, 2000],
    ]);
    for (const [key, input] of fields) input.value = key === "fraction" ? bend.fraction * 100 : bend[key];
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Rimuovi";
    remove.addEventListener("click", () => {
      const neighbour = row.nextElementSibling ?? row.previousElementSibling;
      row.remove();
      syncBends();
      (neighbour?.querySelector("input") ?? byId("rear-add-bend")).focus();
    });
    row.append(legend, grid, remove);
    return row;
  }

  function setStay(role) {
    draftStay = role;
    stayMember.value = role;
    const stay = draft.stays[role];
    for (const [key, input] of size) input.value = stay[key];
    const dimensions = {...stay.dropout_flange?.cylinder, ...stay.dropout_flange};
    for (const [key, input] of flange) input.value = dimensions[key] ?? "";
    syncEnvelopeInputs(flange);
    for (const [key, fields] of offsetFields) [...fields.values()].forEach((input, index) => { input.value = stay[key][index]; });
    bendRows.replaceChildren(...stay.bends.map(bendRow));
    syncBends();
    byId("rear-attachment-help").textContent =
      (role.startsWith("chain") ? "L’attacco anteriore parte dal centro del movimento centrale."
        : "L’attacco anteriore parte dalla sommità del piantone.") +
      " L’attacco posteriore parte dal piano del forcellino sul lato scelto. X avanti, Y a sinistra, Z in alto.";
  }

  function draftFields() {
    draft.dropouts.mode = mode.value;
    const slider = mode.value === "slider";
    draft.dropouts.slider_position_mm = slider ? position.valueAsNumber : 0;
    if (positionOnly) return;
    for (const [key, input] of dropouts) draft.dropouts[key] = input.value === "" ? null : input.valueAsNumber;
    for (const [key, input] of limits) draft.dropouts[key] = slider ? input.valueAsNumber : 0;
    const enabledHoods = hoods.filter(([, fields]) => fields.get("diameter_mm").value !== "");
    if (enabledHoods.length) {
      draft.dropouts.hoods = Object.fromEntries(enabledHoods.map(([side, fields]) =>
        [side, Object.fromEntries([...fields].map(([key, input]) => [key, input.valueAsNumber]))]));
    } else delete draft.dropouts.hoods;
    const configuredBridges = Object.fromEntries(bridges.filter(([, editor]) => editor.enabled.checked)
      .map(([role, editor]) => {
        const values = Object.fromEntries([...editor.inputs].filter(([, input]) => !input.disabled)
          .map(([key, input]) => [key, input.valueAsNumber]));
        if (!editor.nut.disabled && editor.nut.checked) {
          values.brake_nut_recess = {side:editor.nutSide.value, ...Object.fromEntries(
            [...editor.nutFields].map(([key, input]) => [key, input.valueAsNumber]))};
        }
        return [role, values];
      }));
    if (Object.keys(configuredBridges).length) draft.bridges = configuredBridges;
    else delete draft.bridges;
    stashStay();
  }

  function stashStay() {
    const stay = draft.stays[draftStay];
    for (const [key, input] of size) stay[key] = input.valueAsNumber;
    if (flange.get("diameter_mm").value !== "") {
      const {center_angle_deg, sweep_deg, wall_mm, ...cylinder} = Object.fromEntries(
        [...flange].map(([key, input]) => [key, input.valueAsNumber]));
      stay.dropout_flange = {cylinder, center_angle_deg, sweep_deg,
        ...(Number.isFinite(wall_mm) && {wall_mm})};
    } else delete stay.dropout_flange;
    for (const [key, fields] of offsetFields) stay[key] = [...fields.values()].map((input) => input.valueAsNumber);
    stay.bends = [...bendRows.children].map((row) => {
      const values = Object.fromEntries([...row.querySelectorAll("input")].map((input) =>
        [input.dataset.rearValue, input.valueAsNumber]));
      const originalFraction = Number(row.dataset.fraction);
      values.fraction = values.fraction === originalFraction * 100 ? originalFraction : values.fraction / 100;
      return values;
    });
  }

  async function loadDraft() {
    if (!dialog.open) dialog.showModal();
    busy = true;
    showError();
    message("Preparazione della configurazione…");
    syncAvailability();
    try {
      const prior = storedConfiguration(base);
      draft = structuredClone(prior ?? storedConfiguration((await seed(base, loadDraft)).document));
      existing = Boolean(prior);
      positionOnly = currentConstraints().frame_locked;
      mode.value = draft.dropouts.mode;
      position.value = draft.dropouts.slider_position_mm;
      for (const [key, input] of [...dropouts, ...limits]) input.value = draft.dropouts[key] ?? "";
      for (const [side, fields] of hoods) {
        for (const [key, input] of fields) input.value = draft.dropouts.hoods?.[side]?.[key] ?? "";
        syncEnvelopeInputs(fields);
      }
      for (const [role, editor] of bridges) {
        const prior = draft.bridges?.[role];
        const resolved = currentResolved()?.bridges?.[role];
        editor.enabled.checked = Boolean(prior);
        editor.oval.checked = prior?.normal_diameter_mm != null;
        editor.drill.checked = prior?.brake_hole_diameter_mm != null;
        editor.nut.checked = prior?.brake_nut_recess != null;
        editor.nutSide.value = prior?.brake_nut_recess?.side ?? "negative";
        for (const [key, input] of editor.nutFields) input.value = prior?.brake_nut_recess?.[key] ?? "";
        editor.reference.value = prior?.axle_to_hole_face_xz_mm != null ? "axle_to_hole_face_xz_mm"
          : prior?.axle_to_center_xz_mm != null ? "axle_to_center_xz_mm" : "from_dropout_mm";
        for (const [key, input] of editor.inputs) input.value = prior?.[key] ?? resolved?.[key] ?? bridgeDefaults[key];
        if (prior?.axle_to_hole_face_xz_mm == null) {
          editor.inputs.get("axle_to_hole_face_xz_mm").value =
            resolved?.brake_hole?.axle_to_face_xz_mm ?? resolved?.axle_to_center_xz_mm ?? bridgeDefaults.axle_to_hole_face_xz_mm;
        }
        editor.sync();
      }
      byId("rear-mode-row").hidden = positionOnly;
      byId("rear-construction-fields").hidden = positionOnly;
      updateMode();
      setStay(stayNames[member.value] ? member.value : "chain_drive");
      for (const details of dialog.querySelectorAll("details")) details.open = false;
      if (existing && !positionOnly) {
        const group = bridgeNames[member.value] ? "rear-bridge-details"
          : stayNames[member.value] ? "rear-stay-details" : "rear-dropout-details";
        byId(group).open = true;
      }
      message();
    } catch (failure) {
      message();
      if (!(failure instanceof CoreUnavailableError)) showError(failure.message);
    } finally {
      busy = false;
      syncAvailability();
    }
    if (dialog.open && draft) (positionOnly ? position : mode).focus();
  }

  edit.addEventListener("click", () => {
    if (!ready || !sliderAllowed()) return;
    activate();
    syncSelection();
    base = currentDocument();
    draft = undefined;
    loadDraft();
  });
  member.addEventListener("change", () => {
    activate();
    syncSelection();
  });
  overlays.addEventListener("change", () => {
    syncPlanLayers();
    refresh();
  });
  mode.addEventListener("change", () => updateMode(true));
  for (const input of limits.values()) input.addEventListener("input", () => updateMode());
  stayMember.addEventListener("change", () => {
    const invalid = [...byId("rear-stay-details").querySelectorAll("input")].find((input) => input.willValidate && !input.validity.valid);
    if (invalid) {
      stayMember.value = draftStay;
      reveal(invalid, true);
      invalid.reportValidity();
      return;
    }
    stashStay();
    setStay(stayMember.value);
  });
  byId("rear-add-bend").addEventListener("click", () => {
    const positions = [0, ...[...bendRows.children].map((row) => row.querySelector("input").valueAsNumber), 100];
    let best = {index: 0, gap: 0, middle: 0};
    positions.slice(1).forEach((value, index) => {
      const gap = value - positions[index];
      if (gap > best.gap) best = {index, gap, middle: (value + positions[index]) / 2};
    });
    if (!best.gap) return;
    const row = bendRow({fraction: best.middle / 100, offset_y_mm: draftStay.endsWith("_left") ? 12 : -12,
      offset_z_mm: 0, radius_mm: 60});
    bendRows.insertBefore(row, bendRows.children[best.index] ?? null);
    syncBends();
    row.querySelector("input").focus();
  });
  cancelButton.addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", (event) => { if (busy) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    if (ready && !byId("rear-editor-error").hidden) cancel();
  });
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (busy || !draft) return;
    if (!ready || base !== currentDocument()) {
      showError("Il progetto è cambiato. Chiudi e riapri la configurazione del carro.");
      byId("rear-editor-error").focus();
      return;
    }
    const invalid = [...form.elements].find((input) => input.willValidate && !input.validity.valid);
    if (invalid) {
      reveal(invalid, true);
      invalid.reportValidity();
      return;
    }
    draftFields();
    busy = true;
    showError();
    message("Verifica del carro…");
    syncAvailability();
    try {
      await apply(draft, existing, () => {
        dialog.close();
        edit.focus();
      }, (failure) => {
        if (!dialog.open) dialog.showModal();
        const affectedStay = Object.keys(stayNames).find((role) => failure.message.includes(role));
        const bridgeError = /bridge/i.test(failure.message);
        if (affectedStay) setStay(affectedStay);
        if (bridgeError) {
          byId("rear-bridge-details").open = true;
          if (/nut recess/i.test(failure.message)) {
            for (const [role, editor] of bridges) {
              if (!editor.nut.disabled && editor.nut.checked
                  && (failure.message.includes(role) || !failure.message.includes("_bridge:"))) {
                editor.drilling.open = editor.nutSeat.open = true;
              }
            }
          }
        } else if (/bend|stay.*radius/i.test(failure.message)) {
          byId("rear-stay-details").open = true;
          byId("rear-stay-bends").open = true;
        } else if (/flange/i.test(failure.message) || (affectedStay && draft.stays[affectedStay].dropout_flange && /hood/i.test(failure.message))) {
          byId("rear-stay-details").open = true;
          byId("rear-stay-flange").open = true;
        } else if (/recess|seat.*contain|plate|slot|hood/i.test(failure.message)) {
          byId("rear-dropout-details").open = true;
          if (/hood/i.test(failure.message)) byId("rear-hood-details").open = true;
        }
        message();
        showError(bridgeError ? failure.message : formatError(failure));
        byId("rear-editor-error").focus();
      });
    } finally {
      busy = false;
      syncAvailability();
    }
  });

  return {
    dialog, sync, syncSelection,
    setReady(value) { ready = value; syncAvailability(); },
    select(role) {
      if (!partNames[role]) return;
      activate();
      member.value = role;
      syncSelection();
    },
  };
}
