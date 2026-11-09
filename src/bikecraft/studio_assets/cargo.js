import {bindMessage, number, text} from "./i18n.js";

const pannierDefaults = {length_mm: 260, width_mm: 110, height_mm: 300, offset_mm: -15, drop_mm: 25, rail_gap_mm: 12};
const pannierLabels = {pannier_left: "cargo.pannier.left", pannier_right: "cargo.pannier.right"};
const mirror = {pannier_left: "pannier_right", pannier_right: "pannier_left"};
const defaults = {
  frame_bag: {width_mm: 64, gap_mm: 12, offset_x_mm: 0, offset_z_mm: 0},
  rack_load: {length_mm: 240, width_mm: 100, height_mm: 120, offset_mm: 0, lateral_mm: 0},
  pannier_left: pannierDefaults,
  pannier_right: pannierDefaults,
};
const clearanceTargets = new Set(["down_tube", "head_tube", "top_tube", "seat_tube",
  "rear_tire", "rear_fender", "rack_load"]);
const errors = {
  "The requested inset leaves no frame bag outline.": "cargo.error.inset",
  "Frame bag outline must be a strictly convex polygon.": "cargo.error.convex",
  "Rack cargo requires a configured rear rack.": "cargo.error.rack",
  "An open frame requires a custom frame bag outline.": "cargo.error.openFrame",
  "Invalid frame bag dimensions.": "cargo.error.bagDimensions",
  "Invalid rack load dimensions.": "cargo.error.loadDimensions",
  "Invalid pannier dimensions.": "cargo.error.pannierDimensions",
};
const lowerBound = value => number(Math.floor(value * 100) / 100);

export function bindCargo({panel, dialogs, apply, exportBag, reportFailure}) {
  const entry = {
    frame_bag: panel.querySelector("#frame-bag-open"),
    rack_load: panel.querySelector("#rack-load-open"),
    pannier_left: panel.querySelector("#pannier-left-open"),
    pannier_right: panel.querySelector("#pannier-right-open"),
  };
  const summary = panel.querySelector("#cargo-summary");
  const bagTemplate = panel.querySelector("#frame-bag-template");
  const exportButton = bagTemplate.querySelector("#frame-bag-template-export");
  const pdfPaper = bagTemplate.querySelector("#frame-bag-pdf-paper");
  const pdfButton = bagTemplate.querySelector("#frame-bag-pdf-export");
  const exportError = bagTemplate.querySelector('[role="alert"]');
  const panniersPanel = panel.querySelector("#panniers-panel");
  const panniersSummary = panel.querySelector("#panniers-summary");
  const template = document.querySelector("#pannier-dialog-template");
  for (const [kind, title] of Object.entries(pannierLabels)) {
    const dialog = template.content.firstElementChild.cloneNode(true);
    dialog.id = kind.replace("_", "-") + "-dialog";
    const heading = dialog.querySelector("h2");
    heading.id = dialog.id + "-title";
    bindMessage(heading, title);
    for (const node of dialog.querySelectorAll("[data-l10n]")) bindMessage(node, node.dataset.l10n);
    dialog.setAttribute("aria-labelledby", heading.id);
    template.before(dialog);
    dialogs[kind] = dialog;
  }
  const hint = panel.querySelector("#rack-load-hint");
  const bagDialog = dialogs.frame_bag;
  const points = bagDialog.querySelector("#bag-points");
  const area = bagDialog.querySelector('[name="area_percent"]');
  const custom = bagDialog.querySelector("#bag-custom");
  const pointPanel = bagDialog.querySelector("#bag-points-panel");
  const customHint = bagDialog.querySelector("#bag-custom-hint");
  const add = bagDialog.querySelector("#bag-add-point");
  let saved = {};
  let solved;
  let rack = false;
  let ready = false;
  let busy = false;
  let exporting = false;

  function updateButtons() {
    bagTemplate.hidden = !solved?.frame_bag;
    exportButton.disabled = !ready || busy || exporting;
    pdfButton.disabled = !ready || busy || exporting;
    pdfPaper.disabled = pdfButton.disabled;
    for (const [kind, dialog] of Object.entries(dialogs)) {
      const enabled = ready && (kind === "frame_bag" || rack);
      entry[kind].disabled = !enabled;
      for (const action of dialog.querySelectorAll('button[type="submit"], [data-cargo-remove]')) {
        action.disabled = !enabled || busy;
      }
    }
  }

  function updatePoints() {
    [...points.children].forEach((row, index) => {
      bindMessage(row.querySelector("strong"), "cargo.bag.vertex", {index:index + 1});
      row.querySelector("button").disabled = points.children.length <= 3;
    });
    add.disabled = points.children.length >= 12;
  }

  function addVertex([x, z]) {
    const row = document.createElement("li");
    row.innerHTML = `<strong></strong>
      <div class="input-grid">
        <label>${text("cargo.bag.vertexX")}<input type="number" min="-1200" max="1200" step="any" required></label>
        <label>${text("cargo.bag.vertexZ")}<input type="number" min="-1200" max="1200" step="any" required></label>
      </div><div class="actions"><button type="button">${text("cargo.bag.removeVertex")}</button></div>`;
    const coordinates = row.querySelectorAll("input");
    coordinates[0].value = x;
    coordinates[1].value = z;
    row.querySelector("button").addEventListener("click", () => {
      const next = row.nextElementSibling || row.previousElementSibling;
      row.remove();
      updatePoints();
      (next?.querySelector("input") || add).focus();
    });
    points.append(row);
    updatePoints();
    return coordinates[0];
  }

  function toggleCustom() {
    pointPanel.hidden = !custom.checked;
    bagDialog.querySelector('[name="gap_mm"]').disabled = custom.checked;
    area.disabled = custom.checked;
    for (const input of points.querySelectorAll("input")) input.disabled = !custom.checked;
  }

  function showError(dialog, error) {
    const alert = dialog.querySelector('[role="alert"]');
    const message = error?.message ?? "";
    const key = errors[message];
    bindMessage(alert, key);
    if (!key) alert.textContent = message;
    alert.hidden = !message;
    if (message) {
      if (key === "cargo.error.convex") dialog.querySelector("details").open = true;
      alert.tabIndex = -1;
      alert.focus();
    }
    return alert.textContent;
  }

  function fill(kind, record) {
    const form = dialogs[kind].querySelector("form");
    for (const [name, fallback] of Object.entries(defaults[kind])) form.elements[name].value = record?.[name] ?? fallback;
  }

  function open(kind) {
    if (!entry[kind] || entry[kind].disabled) return;
    const dialog = dialogs[kind];
    panel.closest("#accessories-panel").open = true;
    panel.open = true;
    fill(kind, saved[kind]);
    if (mirror[kind]) {
      panniersPanel.open = true;
      dialog.querySelector("[data-cargo-copy]").hidden = !saved[mirror[kind]];
    }
    if (kind === "frame_bag") {
      area.value = saved.frame_bag?.area_percent ?? "";
      const original = saved.frame_bag?.outline_mm;
      const resolved = solved?.frame_bag?.primitives[0].outline_mm;
      const outline = original ?? resolved?.map(([x, z]) => [
        Number((x - saved.frame_bag.offset_x_mm).toFixed(3)),
        Number((z - saved.frame_bag.offset_z_mm).toFixed(3)),
      ]);
      points.replaceChildren();
      for (const vertex of outline ?? []) addVertex(vertex);
      custom.checked = Boolean(original);
      custom.disabled = !outline;
      customHint.hidden = Boolean(outline);
      toggleCustom();
    }
    dialog.querySelector("details").open = false;
    dialog.querySelector("[data-cargo-remove]").hidden = !saved[kind];
    showError(dialog);
    updateButtons();
    dialog.showModal();
  }

  function close(kind) {
    dialogs[kind].close();
    entry[kind].focus();
  }

  async function save(kind, value) {
    busy = true;
    updateButtons();
    showError(dialogs[kind]);
    await apply({[kind]: value}, () => close(kind), error => reportFailure(showError(dialogs[kind], error)));
    busy = false;
    updateButtons();
  }

  for (const [kind, dialog] of Object.entries(dialogs)) {
    const form = dialog.querySelector("form");
    entry[kind].addEventListener("click", () => open(kind));
    dialog.querySelector("[data-cargo-copy]")?.addEventListener("click", () => {
      fill(kind, saved[mirror[kind]]);
      form.elements.length_mm.focus();
    });
    dialog.querySelector("[data-cargo-close]").addEventListener("click", () => { if (!busy) close(kind); });
    dialog.querySelector("[data-cargo-remove]").addEventListener("click", () => save(kind, null));
    dialog.addEventListener("cancel", event => {
      event.preventDefault();
      if (!busy) close(kind);
    });
    form.addEventListener("invalid", event => {
      const details = event.target.closest("details");
      if (details) details.open = true;
    }, true);
    form.addEventListener("submit", event => {
      event.preventDefault();
      const values = Object.fromEntries(Object.keys(defaults[kind]).map(key => [key, form.elements[key].valueAsNumber]));
      if (kind === "frame_bag") {
        values.outline_mm = custom.checked ? [...points.children].map(row =>
          [...row.querySelectorAll("input")].map(input => input.valueAsNumber)) : null;
        values.area_percent = custom.checked || area.value === "" ? null : area.valueAsNumber;
      }
      save(kind, values);
    });
  }
  for (const [button, format] of [[exportButton, "svg"], [pdfButton, "pdf"]]) {
    button.addEventListener("click", async () => {
      exporting = true;
      exportError.hidden = true;
      updateButtons();
      try { await exportBag(format, format === "pdf" && pdfPaper.value === "a4"); }
      catch (error) { exportError.textContent = error.message; exportError.hidden = false; }
      finally {
        exporting = false;
        updateButtons();
        if (document.activeElement === document.body && !bagTemplate.hidden && !button.disabled) button.focus();
      }
    });
  }
  custom.addEventListener("change", toggleCustom);
  add.addEventListener("click", () => addVertex([0, 0]).focus());

  function renderPart(container, title, status, clearance, values) {
    const heading = document.createElement("h4");
    bindMessage(heading, title);
    const note = document.createElement("p");
    bindMessage(note, status, values);
    const list = document.createElement("ul");
    for (const [key, report] of Object.entries(clearance)) {
      const item = document.createElement("li");
      bindMessage(item, "cargo.clearance.row", () => ({
        part:clearanceTargets.has(key) ? text("cargo.target." + key)
          : text("cargo.target.bottle", {id:key.replace(/_bottle$/, "")}),
        result:text("cargo.clearance." + report.status, {distance:lowerBound(report.lower_mm)}),
      }));
      list.append(item);
    }
    container.append(heading, note, list);
    return note;
  }

  return {
    open,
    setReady(value) { ready = value; updateButtons(); },
    sync(project, report) {
      saved = project.cargo ?? {};
      solved = report;
      rack = Boolean(project.rack);
      hint.hidden = rack;
      for (const kind of ["rack_load", ...Object.keys(mirror)]) {
        if (rack) entry[kind].removeAttribute("aria-describedby");
        else entry[kind].setAttribute("aria-describedby", hint.id);
      }
      bindMessage(entry.frame_bag, saved.frame_bag ? "cargo.bag.edit" : "cargo.bag.configure");
      bindMessage(entry.rack_load, saved.rack_load ? "cargo.load.edit" : "cargo.load.configure");
      summary.hidden = !report;
      summary.replaceChildren();
      if (report?.frame_bag) {
        const bag = report.frame_bag;
        const status = renderPart(summary, "cargo.bag.title",
          bag.placement === "inside_reference" ? "cargo.bag.inside" : "cargo.bag.outside", bag.clearance);
        const coverage = document.createElement("p");
        bindMessage(coverage, Number.isFinite(bag.generated_side_area_percent) ? "cargo.bag.generatedArea" : "cargo.bag.customArea", () => ({
          area:number(bag.side_area_mm2 / 100, 1), percent:number(bag.generated_side_area_percent, 2),
        }));
        status.after(coverage);
      }
      if (report?.rack_load) renderPart(summary, "cargo.load.title",
        {contained:"cargo.load.contained", no_contact:"cargo.load.noContact", overhang:"cargo.load.overhang"}[report.rack_load.support],
        report.rack_load.clearance, () => ({coverage:number(report.rack_load.deck_coverage_fraction * 100, 1) + "%"}));
      panniersSummary.replaceChildren();
      panniersSummary.hidden = !report?.pannier_left && !report?.pannier_right;
      for (const [kind, title] of Object.entries(pannierLabels)) {
        const bag = report?.[kind];
        if (!bag) continue;
        const sweep = bag.shoe_sweep;
        const status = {
          not_evaluated:"cargo.pannier.shoeUnknown", separated:"cargo.pannier.shoeSeparated",
          overlap:"cargo.pannier.shoeOverlap", indeterminate:"cargo.pannier.shoeIndeterminate",
        }[sweep.status];
        renderPart(panniersSummary, title, status, bag.clearance, () => ({
          distance:lowerBound(sweep.lower_mm ?? 0),
          side:text(kind === "pannier_left" ? "cargo.pannier.sideLeft" : "cargo.pannier.sideRight"),
          angle:number(sweep.witness_angle_deg ?? 0),
        }));
      }
      updateButtons();
    },
  };
}
