import {bindMessage, localizedOption, number, text} from "./i18n.js";

const datumIds = ["bb", "head_top", "head_bottom", "seat_top", "seat_bend", "rear_axle",
  "front_axle", "fork_crown", "top_head_joint", "down_head_joint", "top_seat_joint",
  "handlebar_center", "saddle_reference"];

export function annotationErrorId(error) {
  const message = error?.message ?? "";
  if (message.includes("Choose distinct annotation anchors")) return "annotation.errorDistinct";
  if (message.includes("Invalid anchor count or annotation offset")) return "annotation.errorCount";
  if (message.includes("Annotation labels must")) return "annotation.errorText";
  if (message.includes("Drawing coordinates must")) return "annotation.errorCoordinates";
  if (message.includes("at most 40 annotations")) return "annotation.errorLimit";
  return "annotation.errorGeneric";
}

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

  function message(id = "") {
    bindMessage(error, id);
    error.hidden = !id;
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
    const labels = kind.value === "angle" ? ["annotation.ray1", "annotation.vertex", "annotation.ray2"] : ["annotation.start", "annotation.end"];
    const previous = pickIndex.value;
    pickIndex.replaceChildren();
    rows.forEach((row, i) => {
      row.node.hidden = i >= count;
      row.source.disabled = row.node.hidden;
      const label = labels[i] ?? "annotation.ray2";
      bindMessage(row.legend, label);
      syncRow(row);
      if (i < count) pickIndex.add(localizedOption(label, String(i)));
    });
    if (Number(previous) < count) pickIndex.value = previous || "0";
    const angle = ["angle", "inclination"].includes(kind.value);
    offset.min = angle ? "15" : "-2000";
    offset.max = angle ? "500" : "2000";
    bindMessage(offsetLabel, angle ? "annotation.arcRadius" : "annotation.offset");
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
    list.replaceChildren(localizedOption("annotation.new", ""));
    for (const row of items()) list.add(row.label.trim() ? new Option(row.label, row.id) : localizedOption("annotation.kind." + row.kind, row.id));
    list.value = item?.id ?? "";
    for (const row of rows) {
      row.source.replaceChildren();
      for (const key of datumIds) {
        if (datums()[key] || item?.anchors.some(a => a.kind === "datum" && a.datum === key)) {
          row.source.add(datums()[key] ? localizedOption("annotation.datum." + key, key)
            : localizedOption("annotation.unavailable", key, () => ({datum:text("annotation.datum." + key)})));
        }
      }
      row.source.add(localizedOption("annotation.fixed", "point"));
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
    const messageId = measurement?.status === "missing_datum" ? "annotation.missing"
      : measurement?.status === "degenerate" ? "annotation.degenerate"
      : measurement?.value != null ? "annotation.measurement" : "";
    bindMessage(result, messageId, () => ({value:number(measurement.value, 2), unit:measurement.unit}));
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
      message(annotationErrorId(failure));
      error.focus();
    }).then(() => {
      if (!busy) return;
      busy = false;
      syncButtons();
      message("annotation.interrupted");
    });
  }

  function open(id = "") {
    if (!ready || dialog.open) return;
    draft(id);
    picker.open = false;
    bindMessage(pickHint, "");
    dialog.showModal();
  }
  entry.addEventListener("click", () => open());
  board.addEventListener("click", event => {
    const annotation = event.target.closest("[data-annotation]");
    if (annotation) open(annotation.dataset.annotation);
  });
  $("#annotation-close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    const focused = document.activeElement;
    if (!dialog.open && (focused === document.body || dialog.contains(focused))) entry.focus();
  });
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
      bindMessage(pickHint, "annotation.fixedUpdated");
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
    bindMessage(pickHint, closest ? "annotation.chosen" : "annotation.nearPoint",
      () => ({datum:closest ? text("annotation.datum." + closest) : ""}));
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
