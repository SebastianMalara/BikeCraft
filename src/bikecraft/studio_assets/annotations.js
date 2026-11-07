const datumLabels = {
  bb: "Centro movimento", head_top: "Sommità sterzo", head_bottom: "Base sterzo",
  seat_top: "Sommità piantone", seat_bend: "Piega piantone", rear_axle: "Asse posteriore",
  front_axle: "Asse anteriore", fork_crown: "Testa forcella", top_head_joint: "Giunto alto sullo sterzo",
  down_head_joint: "Giunto basso sullo sterzo", top_seat_joint: "Giunto sul piantone",
  handlebar_center: "Centro manubrio", saddle_reference: "Riferimento sella",
};

const kindLabels = {
  aligned: "Distanza diretta", horizontal: "Distanza orizzontale", vertical: "Distanza verticale",
  angle: "Angolo fra due raggi", inclination: "Inclinazione dall’orizzontale", note: "Nota",
};

const number = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindAnnotations({entry, dialog, board, getResult, commit}) {
  const $ = (selector) => dialog.querySelector(selector);
  const list = $("#annotation-list");
  const form = $("#annotation-form");
  const kind = $("#annotation-kind");
  const title = $("#annotation-label");
  const offset = $("#annotation-offset");
  const offsetLabel = $("#annotation-offset-label");
  const error = $("#annotation-error");
  const result = $("#annotation-value");
  const save = $("#annotation-save");
  const remove = $("#annotation-remove");
  const picker = $("#annotation-picker");
  const pickIndex = $("#annotation-pick-index");
  const pickView = $("#annotation-pick-view");
  const pickHint = $("#annotation-pick-hint");
  const rows = [...$("#annotation-anchors").querySelectorAll("fieldset")].map(node => ({
    node, legend:node.querySelector("legend"), source:node.querySelector("select"),
    x:node.querySelector("[data-x]"), z:node.querySelector("[data-z]"),
    coords:node.querySelector(".annotation-coordinates"),
  }));
  let ready = false;
  let busy = false;
  const items = () => {
    const doc = getResult()?.document;
    return (doc?.frame ?? doc)?.drawing_annotations ?? [];
  };
  const datums = () => getResult()?.drawing?.datums ?? {};

  function message(text = "") {
    error.textContent = text;
    error.hidden = !text;
  }

  function syncButtons() {
    entry.disabled = !ready;
    save.disabled = busy || (!list.value && items().length >= 40);
    remove.disabled = busy || !list.value;
    list.disabled = busy;
  }

  function syncRow(row) {
    const fixed = row.source.value === "point";
    row.coords.hidden = !fixed;
    row.x.disabled = row.z.disabled = !fixed || row.node.hidden;
  }

  function syncKind() {
    const count = kind.value === "note" ? 1 : kind.value === "angle" ? 3 : 2;
    const labels = kind.value === "angle" ? ["Primo raggio", "Vertice", "Secondo raggio"] : ["Punto iniziale", "Punto finale"];
    const previous = pickIndex.value;
    pickIndex.replaceChildren();
    rows.forEach((row, i) => {
      row.node.hidden = i >= count;
      row.source.disabled = row.node.hidden;
      row.legend.textContent = labels[i] ?? "Secondo raggio";
      syncRow(row);
      if (i < count) pickIndex.add(new Option(row.legend.textContent, String(i)));
    });
    if (Number(previous) < count) pickIndex.value = previous || "0";
    const angle = ["angle", "inclination"].includes(kind.value);
    offset.min = angle ? "15" : "-2000";
    offset.max = angle ? "500" : "2000";
    offsetLabel.textContent = angle ? "Raggio arco (mm)" : "Scostamento (mm)";
    title.required = kind.value === "note";
  }

  function setAnchor(row, anchor) {
    row.source.value = anchor.kind === "point" ? "point" : anchor.datum;
    if (anchor.kind === "point") {
      row.x.value = anchor.x_mm;
      row.z.value = anchor.z_mm;
    }
    syncRow(row);
  }

  function draft(id = "") {
    const item = items().find(row => row.id === id);
    list.replaceChildren(new Option("Nuova annotazione", ""));
    for (const row of items()) list.add(new Option(row.label.trim() || kindLabels[row.kind], row.id));
    list.value = item?.id ?? "";
    for (const row of rows) {
      row.source.replaceChildren();
      for (const [key, label] of Object.entries(datumLabels)) {
        if (datums()[key] || item?.anchors.some(a => a.kind === "datum" && a.datum === key)) {
          row.source.add(new Option(label + (datums()[key] ? "" : " (non disponibile)"), key));
        }
      }
      row.source.add(new Option("Punto fisso X/Z", "point"));
      row.x.value = row.z.value = "0";
    }
    const defaults = ["bb", "head_top", "seat_top"];
    rows.forEach((row, i) => setAnchor(row, item?.anchors[i] ?? {kind:"datum", datum:defaults[i]}));
    kind.value = item?.kind ?? "aligned";
    title.value = item?.label ?? "";
    offset.value = item?.offset_mm ?? 55;
    syncKind();
    syncButtons();
    message();
    const measurement = getResult()?.drawing?.annotations.find(row => row.id === item?.id);
    result.textContent = measurement?.status === "missing_datum" ? "Riferimento non disponibile. Scegli un altro punto."
      : measurement?.status === "degenerate" ? "I punti coincidono nella misura scelta."
      : measurement?.value != null ? `${number.format(measurement.value)} ${measurement.unit}` : "";
  }

  function refreshPicker() {
    if (!picker.open) return;
    const svg = board.querySelector("svg").cloneNode(true);
    const grid = svg.querySelector('[id="bike-grid"]');
    if (grid) {
      grid.id = "annotation-picker-grid";
      svg.querySelector('[fill="url(#bike-grid)"]')?.setAttribute("fill", "url(#annotation-picker-grid)");
    }
    pickView.replaceChildren(svg);
  }

  function write(next, successId) {
    if (busy) return;
    busy = true;
    message();
    syncButtons();
    commit(next, () => {
      busy = false;
      draft(successId);
      refreshPicker();
      list.focus();
    }, failure => {
      busy = false;
      syncButtons();
      message(failure.message);
      error.focus();
    }).then(() => {
      if (!busy) return;
      busy = false;
      syncButtons();
      message("Calcolo interrotto. Chiudi la finestra per riprovare.");
    });
  }

  function open(id = "") {
    if (!ready || dialog.open) return;
    draft(id);
    picker.open = false;
    pickHint.textContent = "";
    dialog.showModal();
  }
  entry.addEventListener("click", () => open());
  board.addEventListener("click", event => {
    const annotation = event.target.closest("[data-annotation]");
    if (annotation) open(annotation.dataset.annotation);
  });
  $("#annotation-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => entry.focus());
  list.addEventListener("change", () => draft(list.value));
  kind.addEventListener("change", () => {
    if (["angle", "inclination"].includes(kind.value) && !(offset.valueAsNumber >= 15 && offset.valueAsNumber <= 500)) {
      offset.value = "55";
    }
    syncKind();
  });
  for (const row of rows) row.source.addEventListener("change", () => syncRow(row));
  picker.addEventListener("toggle", refreshPicker);
  pickView.addEventListener("click", event => {
    const svg = pickView.querySelector("svg");
    const matrix = svg?.getScreenCTM();
    if (!matrix || busy) return;
    const row = rows[Number(pickIndex.value)];
    if (row.source.value === "point") {
      const local = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
      setAnchor(row, {kind:"point", x_mm:+local.x.toFixed(2), z_mm:+(-local.y).toFixed(2)});
      pickHint.textContent = "Coordinate del punto fisso aggiornate.";
      return;
    }
    let closest;
    let distance = 16;
    for (const [id, [x, z]] of Object.entries(datums())) {
      const screen = new DOMPoint(x, -z).matrixTransform(matrix);
      const d = Math.hypot(screen.x - event.clientX, screen.y - event.clientY);
      if (d < distance) {
        closest = id;
        distance = d;
      }
    }
    if (closest) setAnchor(row, {kind:"datum", datum:closest});
    pickHint.textContent = closest ? "Riferimento scelto: " + datumLabels[closest] : "Avvicinati a un punto noto o scegli dall’elenco.";
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    const current = items();
    const id = list.value || ("a-" + crypto.randomUUID());
    const anchors = rows.filter(row => !row.node.hidden).map(row => row.source.value === "point"
      ? {kind:"point", x_mm:row.x.valueAsNumber, z_mm:row.z.valueAsNumber}
      : {kind:"datum", datum:row.source.value});
    const item = {id, kind:kind.value, label:title.value.trim(), anchors, offset_mm:offset.valueAsNumber};
    write(list.value ? current.map(row => row.id === id ? item : row) : [...current, item], id);
  });
  remove.addEventListener("click", () => write(items().filter(row => row.id !== list.value), ""));

  return {setReady(value) { ready = value; syncButtons(); }};
}
