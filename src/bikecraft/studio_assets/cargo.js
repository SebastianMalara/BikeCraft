const defaults = {
  frame_bag: {width_mm: 64, gap_mm: 12, offset_x_mm: 0, offset_z_mm: 0},
  rack_load: {length_mm: 240, width_mm: 100, height_mm: 120, offset_mm: 0, lateral_mm: 0},
};
const labels = {down_tube: "Obliquo", head_tube: "Sterzo", top_tube: "Orizzontale", seat_tube: "Piantone",
  rear_tire: "Gomma posteriore", rear_fender: "Parafango posteriore"};
const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});
const percent = new Intl.NumberFormat("it-IT", {style: "percent", maximumFractionDigits: 1});
const messages = {
  "The requested inset leaves no frame bag outline.": "Il margine richiesto non lascia spazio per una sagoma. Riduci il margine.",
  "Frame bag outline must be a strictly convex polygon.": "I vertici devono formare un contorno convesso, senza incroci o punti duplicati.",
  "Rack cargo requires a configured rear rack.": "Il carico richiede un portapacchi posteriore.",
};

export function bindCargo({panel, dialogs, apply}) {
  const entry = {
    frame_bag: panel.querySelector("#frame-bag-open"),
    rack_load: panel.querySelector("#rack-load-open"),
  };
  const summary = panel.querySelector("#cargo-summary");
  const hint = panel.querySelector("#rack-load-hint");
  const bagDialog = dialogs.frame_bag;
  const points = bagDialog.querySelector("#bag-points");
  const custom = bagDialog.querySelector("#bag-custom");
  const pointPanel = bagDialog.querySelector("#bag-points-panel");
  const customHint = bagDialog.querySelector("#bag-custom-hint");
  const add = bagDialog.querySelector("#bag-add-point");
  let saved = {};
  let solved;
  let rack = false;
  let ready = false;
  let busy = false;

  function updateButtons() {
    for (const [kind, dialog] of Object.entries(dialogs)) {
      const enabled = ready && (kind !== "rack_load" || rack);
      entry[kind].disabled = !enabled;
      for (const action of dialog.querySelectorAll('button[type="submit"], [data-cargo-remove]')) {
        action.disabled = !enabled || busy;
      }
    }
  }

  function updatePoints() {
    [...points.children].forEach((row, index) => {
      row.querySelector("strong").textContent = "Vertice " + (index + 1);
      row.querySelector("button").disabled = points.children.length <= 3;
    });
    add.disabled = points.children.length >= 12;
  }

  function addVertex([x, z]) {
    const row = document.createElement("li");
    row.innerHTML = `<strong></strong>
      <div class="input-grid">
        <label>X avanti (mm)<input type="number" min="-1200" max="1200" step="any" required></label>
        <label>Z in alto (mm)<input type="number" min="-1200" max="1200" step="any" required></label>
      </div><div class="actions"><button type="button">Rimuovi vertice</button></div>`;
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
    for (const input of points.querySelectorAll("input")) input.disabled = !custom.checked;
  }

  function showError(dialog, error) {
    const alert = dialog.querySelector('[role="alert"]');
    const message = error?.message || "";
    alert.textContent = messages[message] || message;
    alert.hidden = !message;
    if (message) {
      alert.tabIndex = -1;
      alert.focus();
    }
  }

  function open(kind) {
    if (!entry[kind] || entry[kind].disabled) return;
    const dialog = dialogs[kind];
    panel.closest("#accessories-panel").open = true;
    panel.open = true;
    const form = dialog.querySelector("form");
    for (const [name, fallback] of Object.entries(defaults[kind])) form.elements[name].value = saved[kind]?.[name] ?? fallback;
    if (kind === "frame_bag") {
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
    await apply({[kind]: value}, () => close(kind), error => showError(dialogs[kind], error));
    busy = false;
    updateButtons();
  }

  for (const [kind, dialog] of Object.entries(dialogs)) {
    const form = dialog.querySelector("form");
    entry[kind].addEventListener("click", () => open(kind));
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
      }
      save(kind, values);
    });
  }
  custom.addEventListener("change", toggleCustom);
  add.addEventListener("click", () => addVertex([0, 0]).focus());

  function renderPart(title, status, clearance) {
    const heading = document.createElement("h4");
    heading.textContent = title;
    const note = document.createElement("p");
    note.textContent = status;
    const list = document.createElement("ul");
    for (const [key, report] of Object.entries(clearance)) {
      const item = document.createElement("li");
      const value = {separated: "Almeno " + mm.format(Math.floor(report.lower_mm * 100) / 100) + " mm di luce",
        overlap: "Sovrapposizione", indeterminate: "Luce indeterminata"}[report.status];
      item.textContent = (labels[key] ?? "Borraccia " + key.replace(/_bottle$/, "")) + " · " + value;
      list.append(item);
    }
    summary.append(heading, note, list);
  }

  return {
    open,
    setReady(value) { ready = value; updateButtons(); },
    sync(project, report) {
      saved = project.cargo ?? {};
      solved = report;
      rack = Boolean(project.rack);
      hint.hidden = rack;
      if (rack) entry.rack_load.removeAttribute("aria-describedby");
      else entry.rack_load.setAttribute("aria-describedby", hint.id);
      entry.frame_bag.textContent = saved.frame_bag ? "Modifica borsa" : "Configura borsa";
      entry.rack_load.textContent = saved.rack_load ? "Modifica carico" : "Configura carico";
      summary.hidden = !report;
      summary.replaceChildren();
      if (report?.frame_bag) renderPart("Borsa nel triangolo",
        report.frame_bag.placement === "inside_reference" ? "Sagoma all’interno del riferimento telaio." : "Sagoma oltre il riferimento telaio.",
        report.frame_bag.clearance);
      if (report?.rack_load) renderPart("Carico sul portapacchi",
        {contained: "Base interamente sulla piattaforma.", no_contact: "Base fuori dalla piattaforma.",
          overhang: "Sbalzo. Base sulla piattaforma " + percent.format(report.rack_load.deck_coverage_fraction) + "."}[report.rack_load.support],
        report.rack_load.clearance);
      updateButtons();
    },
  };
}
