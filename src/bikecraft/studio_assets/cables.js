const guideTypes = {guide: "Guida esterna", stop: "Fermaguaina", port: "Asola interna"};
const tubes = {down_tube: "Obliquo", top_tube: "Orizzontale", seat_tube: "Piantone",
  head_tube: "Sterzo", chain_left: "Fodero basso sinistro", chain_drive: "Fodero basso destro",
  seat_left: "Fodero alto sinistro", seat_drive: "Fodero alto destro"};
const purposes = {other: "Altro", front_shift: "Cambio anteriore", rear_shift: "Cambio posteriore",
  dropper: "Reggisella telescopico", rear_brake: "Freno posteriore", front_brake: "Freno anteriore"};
const guideDefaults = {kind: "guide", tube: "down_tube", reference: "start", distance_mm: 130,
  clock_deg: 0, length_mm: 12, width_mm: 5, channels: 1, stand_off_mm: 1};
const routeDefaults = {purpose: "other", diameter_mm: 4, bend_radius_mm: 30};
const mm = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 1});

function options(select, entries, value) {
  select.replaceChildren(...Object.entries(entries).map(([key, label]) => new Option(label, key)));
  select.value = value;
}

function addButton(label, action) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  button.addEventListener("click", action);
  return button;
}

export function bindCables({panel, guideDialog, routeDialog, apply}) {
  const list = panel.querySelector("#cable-list");
  const rows = routeDialog.querySelector("#cable-waypoints");
  const addPoint = routeDialog.querySelector("#cable-point-add");
  const dialogs = {guides: guideDialog, routes: routeDialog};
  const entries = {guides: panel.querySelector("#cable-guide-new"), routes: panel.querySelector("#cable-route-new")};
  let layout = {guides: [], routes: []};
  let rear = false;
  let ready = false;
  let busy = false;
  let activeId;
  let draftChannels;
  let items = new Map();

  function updateButtons() {
    for (const button of [...Object.values(entries), ...items.values()]) button.disabled = !ready;
    for (const dialog of Object.values(dialogs)) {
      for (const button of dialog.querySelectorAll('button[type="submit"], [data-cable-remove]')) {
        button.disabled = !ready || busy;
      }
    }
  }

  function readFields(dialog, defaults) {
    return Object.fromEntries(Object.entries(defaults).map(([key, fallback]) => {
      const el = dialog.querySelector("form").elements.namedItem(key);
      return [key, typeof fallback === "number" ? el.valueAsNumber : el.value];
    }));
  }

  function showError(dialog, message) {
    const alert = dialog.querySelector('[role="alert"]');
    alert.textContent = message;
    alert.hidden = !message;
    if (message) {
      alert.tabIndex = -1;
      alert.focus();
    }
  }

  function close(kind, removed = false) {
    dialogs[kind].close();
    ((!removed && items.get(kind + activeId)) || entries[kind]).focus();
  }

  function updateGuideType() {
    const form = guideDialog.querySelector("form");
    const port = form.elements.kind.value === "port";
    for (const key of ["channels", "stand_off_mm"]) {
      const control = form.elements[key];
      control.disabled = port;
      control.closest("label").hidden = port;
    }
  }

  function renameRows() {
    [...rows.children].forEach((row, index) => {
      row.querySelector("strong").textContent = "Punto " + (index + 1);
      row.querySelector("[data-move-up]").disabled = index === 0;
      row.querySelector("[data-move-down]").disabled = index === rows.children.length - 1;
    });
    addPoint.disabled = rows.children.length >= 32;
  }

  function appendPoint(value) {
    const row = document.createElement("li");
    row.innerHTML = `<strong></strong><label>Riferimento<select data-type aria-label="Riferimento">
      <option value="free">Punto libero</option><option value="guide">Canale di una guida</option>
      </select></label>
      <div class="input-grid" data-free>
        <label>X avanti (mm)<input type="number" min="-2000" max="2000" step="any" required></label>
        <label>Y a sinistra (mm)<input type="number" min="-2000" max="2000" step="any" required></label>
        <label>Z in alto (mm)<input type="number" min="-2000" max="2000" step="any" required></label>
      </div><div class="input-grid" data-guide><label>Guida<select data-host aria-label="Guida"></select></label>
      <label>Canale<select data-channel aria-label="Canale"></select></label></div><div class="actions" data-actions></div>`;
    const type = row.querySelector("[data-type]");
    const host = row.querySelector("[data-host]");
    const channel = row.querySelector("[data-channel]");
    const fields = [...row.querySelectorAll("input")];
    const free = Array.isArray(value);
    type.value = free ? "free" : "guide";
    type.options[1].disabled = !draftChannels.size;
    fields.forEach((input, i) => input.value = free ? value[i] : 0);
    options(host, Object.fromEntries([...draftChannels].map(([id, guide]) => [id, guide.label])),
      free ? draftChannels.keys().next().value : value.guide);
    function setChannels(selected = 1) {
      const count = draftChannels.get(host.value)?.count ?? 0;
      options(channel, Object.fromEntries(Array.from({length: count}, (_, i) => [i + 1, String(i + 1)])), selected);
    }
    setChannels(free ? 1 : value.channel);
    function syncType() {
      const isFree = type.value === "free";
      row.querySelector("[data-free]").hidden = !isFree;
      row.querySelector("[data-guide]").hidden = isFree;
      fields.forEach(input => input.disabled = !isFree);
      host.disabled = channel.disabled = isFree;
    }
    type.addEventListener("change", syncType);
    host.addEventListener("change", () => setChannels());
    syncType();
    const moveUp = addButton("Sposta su", () => {
      row.previousElementSibling?.before(row);
      renameRows();
      type.focus();
    });
    moveUp.dataset.moveUp = "";
    const moveDown = addButton("Sposta giù", () => {
      row.nextElementSibling?.after(row);
      renameRows();
      type.focus();
    });
    moveDown.dataset.moveDown = "";
    row.querySelector("[data-actions]").append(moveUp, moveDown, addButton("Rimuovi punto", () => {
      const next = row.nextElementSibling || row.previousElementSibling;
      row.remove();
      renameRows();
      (next?.querySelector("[data-type]") || addPoint).focus();
    }));
    row.readPoint = () => type.value === "free"
      ? fields.map(input => input.valueAsNumber)
      : {guide: host.value, channel: Number(channel.value)};
    rows.append(row);
    renameRows();
    return type;
  }

  function open(kind, id) {
    if (!ready) return;
    const dialog = dialogs[kind];
    const item = layout[kind].find(row => row.id === id);
    if (id && !item) return;
    activeId = id;
    panel.open = true;
    panel.closest("#accessories-panel").open = true;
    dialog.querySelector("details").open = false;
    dialog.querySelector("[data-cable-remove]").hidden = !item;
    const form = dialog.querySelector("form");
    const defaults = kind === "guides" ? guideDefaults : routeDefaults;
    if (kind === "guides") {
      options(form.elements.tube, Object.fromEntries(Object.entries(tubes).filter(([name]) =>
        rear || name.endsWith("_tube"))), item?.tube ?? guideDefaults.tube);
    } else {
      options(form.elements.purpose, purposes, item?.purpose ?? routeDefaults.purpose);
      draftChannels = new Map(layout.guides.map(g => [g.id, {label: guideTypes[g.kind] + " · " + g.id, count: g.channels}]));
      rows.replaceChildren();
      for (const point of item?.waypoints ?? [[0, 0, 0], [100, 0, 0]]) appendPoint(point);
    }
    for (const [key, fallback] of Object.entries(defaults)) form.elements[key].value = item?.[key] ?? fallback;
    if (kind === "guides") updateGuideType();
    showError(dialog, "");
    dialog.showModal();
  }

  async function update(kind, values, removed) {
    const dialog = dialogs[kind];
    busy = true;
    showError(dialog, "");
    updateButtons();
    await apply({[kind]: values}, () => close(kind, removed), error => showError(dialog, error.message));
    busy = false;
    updateButtons();
  }

  for (const [kind, dialog] of Object.entries(dialogs)) {
    const form = dialog.querySelector("form");
    entries[kind].addEventListener("click", () => open(kind));
    dialog.querySelector("[data-cable-close]").addEventListener("click", () => { if (!busy) close(kind); });
    dialog.addEventListener("cancel", event => {
      event.preventDefault();
      if (!busy) close(kind);
    });
    form.addEventListener("invalid", event => {
      const details = event.target.closest("details");
      if (details) details.open = true;
    }, true);
    dialog.querySelector("[data-cable-remove]").addEventListener("click", () => {
      if (kind === "guides" && layout.routes.some(route => route.waypoints.some(point => point.guide === activeId))) {
        showError(dialog, "Questa guida è usata da un percorso. Cambia prima il suo riferimento nel percorso.");
        return;
      }
      update(kind, layout[kind].filter(row => row.id !== activeId), true);
    });
    form.addEventListener("submit", event => {
      event.preventDefault();
      const data = readFields(dialog, kind === "guides" ? guideDefaults : routeDefaults);
      if (kind === "routes") {
        data.waypoints = [...rows.children].map(row => row.readPoint());
        if (data.waypoints.length < 2) {
          showError(dialog, "Aggiungi almeno due punti.");
          return;
        }
      } else if (data.kind === "port") {
        data.channels = 1;
        data.stand_off_mm = 0;
        if (data.length_mm < data.width_mm) {
          dialog.querySelector("details").open = true;
          showError(dialog, "La lunghezza dell’asola deve essere almeno pari alla larghezza.");
          return;
        }
      }
      const id = activeId ?? nextId(kind);
      const updated = {...data, id};
      const values = layout[kind].some(row => row.id === id) ? layout[kind].map(row => row.id === id ? updated : row) : [...layout[kind], updated];
      activeId = id;
      update(kind, values, false);
    });
  }
  guideDialog.querySelector('[name="kind"]').addEventListener("change", updateGuideType);
  addPoint.addEventListener("click", () => appendPoint([0, 0, 0]).focus());

  function nextId(kind) {
    const prefix = kind === "guides" ? "guida" : "percorso";
    for (let i = 1; ; i++) {
      const id = prefix + "-" + i;
      if (!layout[kind].some(row => row.id === id)) return id;
    }
  }

  function renderRow(kind, value, title, description) {
    const row = document.createElement("li");
    const button = addButton(title, () => open(kind, value.id));
    items.set(kind + value.id, button);
    row.append(button);
    const text = document.createElement("p");
    text.textContent = description;
    row.append(text);
    list.append(row);
  }

  return {
    open,
    setReady(value) {
      ready = value;
      updateButtons();
    },
    sync(project, report) {
      layout = project.cables ?? {guides: [], routes: []};
      rear = !!project.frame?.geometry?.rear_triangle;
      list.replaceChildren();
      items = new Map();
      for (const guide of layout.guides) {
        const solved = report?.guides.find(g => g.id === guide.id);
        const location = solved?.port_status === "marker_only" ? " · Posizione di studio" : "";
        renderRow("guides", guide, guideTypes[guide.kind] + " · " + guide.id,
          tubes[guide.tube] + " · " + mm.format(guide.distance_mm) + " mm" + location);
      }
      for (const route of layout.routes) {
        const solved = report?.routes.find(r => r.id === route.id);
        const status = solved?.status;
        const description = status === "feasible" ? "Lunghezza " + mm.format(solved.length_mm) + " mm"
          : status === "sharp_waypoint" ? "Spigolo nei punti " + solved.sharp_waypoints.join(", ")
          : status === "insufficient_length" ? "Raggio disponibile " + mm.format(solved.available_radius_mm) + " mm"
          : "";
        renderRow("routes", route, purposes[route.purpose] + " · " + route.id, description);
      }
      updateButtons();
    },
  };
}
