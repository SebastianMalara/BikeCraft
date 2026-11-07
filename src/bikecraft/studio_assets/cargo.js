const pannierDefaults = {length_mm: 260, width_mm: 110, height_mm: 300, offset_mm: -15, drop_mm: 25, rail_gap_mm: 12};
const pannierLabels = {pannier_left: "Borsa laterale sinistra", pannier_right: "Borsa laterale destra"};
const mirror = {pannier_left: "pannier_right", pannier_right: "pannier_left"};
const defaults = {
  frame_bag: {width_mm: 64, gap_mm: 12, offset_x_mm: 0, offset_z_mm: 0},
  rack_load: {length_mm: 240, width_mm: 100, height_mm: 120, offset_mm: 0, lateral_mm: 0},
  pannier_left: pannierDefaults,
  pannier_right: pannierDefaults,
};
const labels = {down_tube: "Obliquo", head_tube: "Sterzo", top_tube: "Orizzontale", seat_tube: "Piantone",
  rear_tire: "Gomma posteriore", rear_fender: "Parafango posteriore", rack_load: "Carico sulla piattaforma"};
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
    pannier_left: panel.querySelector("#pannier-left-open"),
    pannier_right: panel.querySelector("#pannier-right-open"),
  };
  const summary = panel.querySelector("#cargo-summary");
  const panniersPanel = panel.querySelector("#panniers-panel");
  const panniersSummary = panel.querySelector("#panniers-summary");
  const template = document.querySelector("#pannier-dialog-template");
  for (const [kind, title] of Object.entries(pannierLabels)) {
    const dialog = template.content.firstElementChild.cloneNode(true);
    dialog.id = kind.replace("_", "-") + "-dialog";
    const heading = dialog.querySelector("h2");
    heading.id = dialog.id + "-title";
    heading.textContent = title;
    dialog.setAttribute("aria-labelledby", heading.id);
    template.before(dialog);
    dialogs[kind] = dialog;
  }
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
      const enabled = ready && (kind === "frame_bag" || rack);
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
      }
      save(kind, values);
    });
  }
  custom.addEventListener("change", toggleCustom);
  add.addEventListener("click", () => addVertex([0, 0]).focus());

  function renderPart(container, title, status, clearance) {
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
    container.append(heading, note, list);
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
      entry.frame_bag.textContent = saved.frame_bag ? "Modifica borsa" : "Configura borsa";
      entry.rack_load.textContent = saved.rack_load ? "Modifica carico" : "Configura carico";
      summary.hidden = !report;
      summary.replaceChildren();
      if (report?.frame_bag) renderPart(summary, "Borsa nel triangolo",
        report.frame_bag.placement === "inside_reference" ? "Sagoma all’interno del riferimento telaio." : "Sagoma oltre il riferimento telaio.",
        report.frame_bag.clearance);
      if (report?.rack_load) renderPart(summary, "Carico sul portapacchi",
        {contained: "Base interamente sulla piattaforma.", no_contact: "Base fuori dalla piattaforma.",
          overhang: "Sbalzo. Base sulla piattaforma " + percent.format(report.rack_load.deck_coverage_fraction) + "."}[report.rack_load.support],
        report.rack_load.clearance);
      panniersSummary.replaceChildren();
      panniersSummary.hidden = !report?.pannier_left && !report?.pannier_right;
      for (const [kind, title] of Object.entries(pannierLabels)) {
        const bag = report?.[kind];
        if (!bag) continue;
        const sweep = bag.shoe_sweep;
        const foot = {
          not_evaluated: "Scarpa non valutata. Configura la scarpa di questo lato in Trasmissione.",
          separated: "Scarpa · Almeno " + mm.format(Math.floor((sweep.lower_mm ?? 0) * 100) / 100) + " mm di luce sul giro.",
          overlap: "Scarpa · Sovrapposizione con pedivella destra a " + mm.format(sweep.witness_angle_deg ?? 0) + "°.",
          indeterminate: "Scarpa · Luce indeterminata sul giro di pedale.",
        }[sweep.status];
        renderPart(panniersSummary, title, foot, bag.clearance);
      }
      updateButtons();
    },
  };
}
