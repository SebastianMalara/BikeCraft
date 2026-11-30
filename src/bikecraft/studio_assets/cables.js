import {bindAriaLabel, bindMessage, localizedOption, number, text} from "./i18n.js";
import {isTubeOmitted} from "./frame-topology.js";

const tubes = ["down_tube", "top_tube", "seat_tube", "head_tube", "chain_left", "chain_drive", "seat_left", "seat_drive"];
const purposes = ["other", "front_shift", "rear_shift", "dropper", "rear_brake", "front_brake", "motor"];
const guideDefaults = {kind: "guide", tube: "down_tube", reference: "start", distance_mm: 130,
  clock_deg: 0, length_mm: 12, width_mm: 5, channels: 1, stand_off_mm: 1};
const routeDefaults = {purpose: "other", diameter_mm: 4, bend_radius_mm: 30};
const errors = new Map([
  ["Cable guides require unique IDs and at most 32 entries.", "cables.error.guideLimit"],
  ["Cable routes require unique IDs and at most 12 entries.", "cables.error.routeLimit"],
  ["Invalid cable guide parameters.", "cables.error.guideParameters"],
  ["Invalid cable route parameters.", "cables.error.routeParameters"],
  ["A cable port needs one channel and a length at least its width.", "cables.error.portLength"],
]);
for (const message of ["Only mixed routing requires internal spans.", "Each transition must reference one unique port waypoint.",
  "Internal spans must be ordered, separate and nonempty.", "Mixed routing needs an external section."]) {
  errors.set(message, "cables.routing.spanError");
}
errors.set("A clip needs an opening smaller than its bore; only clips have openings.", "cables.clip.error");
errors.set("A clip-on line can reference only clips.", "cables.routing.clipError");
const routingModes = ["unspecified", "external", "internal", "clip_on", "mixed"];
const itemErrors = [
  [/^Cable guide (\S+) exceeds the usable tube length\.$/, "cables.error.guideTubeLength"],
  [/^Cable guide (\S+) requires a modeled rear triangle\.$/, "cables.error.guideRear"],
  [/^Cable route (\S+) references a missing guide or channel\.$/, "cables.error.missingChannel"],
  [/^Cable route (\S+) is wider than its guide channel\.$/, "cables.error.channelWidth"],
  [/^Cable route (\S+) has coincident consecutive waypoints\.$/, "cables.error.coincidentPoints"],
];

export function cableError(message) {
  if (errors.has(message)) return {key:errors.get(message)};
  for (const [pattern, key] of itemErrors) {
    const match = pattern.exec(message);
    if (match) return {key, values:{id:match[1]}};
  }
  return {message};
}

function options(select, entries, value) {
  select.replaceChildren(...Object.entries(entries).map(([key, label]) => new Option(label, key)));
  select.value = value;
}

function addButton(key, action, values) {
  const button = document.createElement("button");
  button.type = "button";
  bindMessage(button, key, values);
  button.addEventListener("click", action);
  return button;
}

export function bindCables({panel, guideDialog, routeDialog, apply, reportFailure}) {
  const list = panel.querySelector("#cable-list");
  const rows = routeDialog.querySelector("#cable-waypoints");
  const addPoint = routeDialog.querySelector("#cable-point-add");
  const dialogs = {guides: guideDialog, routes: routeDialog};
  const entries = {guides: panel.querySelector("#cable-guide-new"), routes: panel.querySelector("#cable-route-new")};
  let layout = {guides: [], routes: []};
  let availableTubes = tubes.filter(name => name.endsWith("_tube"));
  let ready = false;
  let busy = false;
  let activeId;
  let draftChannels;
  let items = new Map();

  function field(key, control) {
    const label = document.createElement("label");
    bindMessage(label, key);
    label.append(control);
    return label;
  }

  const guideForm = guideDialog.querySelector("form");
  guideForm.elements.kind.append(localizedOption("cables.kind.clip", "clip"));
  const opening = document.createElement("input");
  Object.assign(opening, {type:"number", name:"opening_mm", step:"any", required:true});
  const openingField = field("cables.clip.opening", opening);
  guideForm.elements.width_mm.closest("label").after(openingField);
  const preview = document.createElement("p");
  preview.setAttribute("aria-live", "polite");
  const svgNS = "http://www.w3.org/2000/svg";
  const fitting = document.createElementNS(svgNS, "svg");
  fitting.setAttribute("role", "img");
  fitting.setAttribute("width", "100%");
  fitting.setAttribute("height", "72");
  const profile = document.createElementNS(svgNS, "path");
  profile.setAttribute("fill", "#526667");
  profile.setAttribute("fill-rule", "evenodd");
  fitting.append(profile);
  guideForm.querySelector('[role="alert"]').before(fitting, preview);
  let shaped = {};
  const routeForm = routeDialog.querySelector("form");
  const routing = document.createElement("select");
  routing.name = "routing";
  for (const mode of routingModes) routing.append(localizedOption("cables.routing." + mode, mode));
  const intervals = document.createElement("div");
  const pairs = document.createElement("div");
  function addSpan(span) {
    const row = document.createElement("div");
    row.className = "input-grid";
    for (const end of ["entry", "exit"]) {
      const select = document.createElement("select");
      select.name = end;
      select.required = true;
      select.add(new Option("—", ""));
      for (const port of layout.guides.filter(g => g.kind === "port")) select.add(new Option(port.id, port.id));
      select.value = span?.[end] ?? "";
      row.append(field("cables.routing." + end, select));
    }
    row.append(addButton("cables.routing.removeSpan", () => { row.remove(); spanButton.focus(); }));
    pairs.append(row);
    return row;
  }
  const spanButton = addButton("cables.routing.addSpan", () => addSpan().querySelector("select").focus());
  intervals.append(pairs, spanButton);
  routeForm.elements.purpose.closest("label").after(field("cables.routing.label", routing), intervals);
  function showIntervals() {
    intervals.hidden = routing.value !== "mixed";
    for (const select of pairs.querySelectorAll("select")) select.disabled = intervals.hidden;
  }
  routing.addEventListener("change", showIntervals);

  function updateButtons() {
    for (const button of [...Object.values(entries), ...items.values()]) button.disabled = !ready;
    for (const select of list.querySelectorAll("select[data-cable-routing]")) select.disabled = !ready || busy;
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

  function showError(dialog, {key, values, message} = {}) {
    const alert = dialog.querySelector('[role="alert"]');
    bindMessage(alert, key, values);
    if (message) alert.textContent = message;
    alert.hidden = !key && !message;
    if (!alert.hidden) {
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
    const clip = form.elements.kind.value === "clip";
    openingField.hidden = opening.disabled = !clip;
    const widthControl = form.elements.width_mm;
    const widthLabel = clip ? "cables.clip.bore" : "cables.guide.width";
    bindAriaLabel(widthControl, widthLabel);
    const label = widthControl.closest("label");
    if (label.querySelector(".measure-unit")) {
      bindMessage(label, "diagram.label", () => ({label:text(widthLabel).replace(/\s*\(mm\)$/, "")}));
    } else bindMessage(label, widthLabel);
    const width = widthControl.valueAsNumber;
    const length = form.elements.length_mm.valueAsNumber;
    const r = width / 2;
    const R = r + 1;
    const gap = opening.valueAsNumber / 2;
    const valid = r > 0 && length > 0 && (!clip || (gap > 0 && gap < r));
    fitting.style.display = valid ? "" : "none";
    if (valid) {
      bindAriaLabel(fitting, "cables.kind." + form.elements.kind.value);
      const half = port ? Math.max(r, length / 2) : R;
      fitting.setAttribute("viewBox", [-half-2,-R-2,2*half+4,2*R+4].join(" "));
      let d;
      if (port) {
        const a = half-r;
        d = `M ${-a} ${-r} H ${a} A ${r} ${r} 0 0 1 ${a} ${r} H ${-a} A ${r} ${r} 0 0 1 ${-a} ${-r} Z`;
      } else if (clip) {
        const y = -Math.sqrt(r*r-gap*gap);
        const ratio = R/r;
        d = `M ${gap*ratio} ${y*ratio} A ${R} ${R} 0 1 1 ${-gap*ratio} ${y*ratio}
          L ${-gap} ${y} A ${r} ${r} 0 1 0 ${gap} ${y} Z`;
      } else {
        const hole = form.elements.kind.value === "stop" ? 0.8 : r;
        d = [R,hole].map(rad => `M ${rad} 0 A ${rad} ${rad} 0 1 1 ${-rad} 0 A ${rad} ${rad} 0 1 1 ${rad} 0 Z`).join(" ");
      }
      profile.setAttribute("d", d);
    }
    const tube = form.elements.tube.value;
    const cut = ["top_tube", "down_tube"].includes(tube) && !shaped[tube];
    bindMessage(preview, port ? (cut ? "cables.port.cut" : "cables.port.marker") : null);
    for (const key of ["channels", "stand_off_mm"]) {
      const control = form.elements[key];
      control.disabled = port;
      control.closest("label").hidden = port;
    }
  }

  function renameRows() {
    [...rows.children].forEach((row, index) => {
      bindMessage(row.querySelector("strong"), "cables.point.number", {index:index + 1});
      row.querySelector("[data-move-up]").disabled = index === 0;
      row.querySelector("[data-move-down]").disabled = index === rows.children.length - 1;
    });
    addPoint.disabled = rows.children.length >= 32;
  }

  function appendPoint(value) {
    const row = document.createElement("li");
    row.innerHTML = `<strong></strong><label>${text("cables.point.reference")}<select data-type aria-label="${text("cables.point.reference")}">
      <option value="free">${text("cables.point.free")}</option><option value="guide">${text("cables.point.guideChannel")}</option>
      </select></label>
      <div class="input-grid" data-free>
        <label>${text("cables.point.x")}<input type="number" min="-2000" max="2000" step="any" required></label>
        <label>${text("cables.point.y")}<input type="number" min="-2000" max="2000" step="any" required></label>
        <label>${text("cables.point.z")}<input type="number" min="-2000" max="2000" step="any" required></label>
      </div><div class="input-grid" data-guide><label>${text("cables.point.guide")}<select data-host aria-label="${text("cables.point.guide")}"></select></label>
      <label>${text("cables.point.channel")}<select data-channel aria-label="${text("cables.point.channel")}"></select></label></div><div class="actions" data-actions></div>`;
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
    const moveUp = addButton("cables.point.moveUp", () => {
      row.previousElementSibling?.before(row);
      renameRows();
      type.focus();
    });
    moveUp.dataset.moveUp = "";
    const moveDown = addButton("cables.point.moveDown", () => {
      row.nextElementSibling?.after(row);
      renameRows();
      type.focus();
    });
    moveDown.dataset.moveDown = "";
    row.querySelector("[data-actions]").append(moveUp, moveDown, addButton("cables.point.remove", () => {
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
    const defaultGuideTube = availableTubes.includes(guideDefaults.tube) ? guideDefaults.tube : "seat_tube";
    const defaults = kind === "guides" ? {...guideDefaults, tube:defaultGuideTube} : routeDefaults;
    if (kind === "guides") {
      options(form.elements.tube, Object.fromEntries(availableTubes.map(name => [name, text("cables.tube." + name)])),
        item?.tube ?? defaultGuideTube);
    } else {
      options(form.elements.purpose, Object.fromEntries(purposes.map(name => [name, text("cables.purpose." + name)])),
        item?.purpose ?? routeDefaults.purpose);
      draftChannels = new Map(layout.guides.map(g => [g.id, {
        label:text("cables.item", {kind:text("cables.kind." + g.kind), id:g.id}), count:g.channels,
      }]));
      routing.value = item?.routing ?? "unspecified";
      pairs.replaceChildren();
      for (const span of item?.internal_spans ?? []) addSpan(span);
      showIntervals();
      rows.replaceChildren();
      for (const point of item?.waypoints ?? [[0, 0, 0], [100, 0, 0]]) appendPoint(point);
    }
    for (const [key, fallback] of Object.entries(defaults)) form.elements[key].value = item?.[key] ?? fallback;
    if (kind === "guides") {
      opening.value = item?.opening_mm ?? 2;
      updateGuideType();
    }
    showError(dialog);
    dialog.showModal();
  }

  async function update(kind, values, removed) {
    const dialog = dialogs[kind];
    busy = true;
    showError(dialog);
    updateButtons();
    await apply({[kind]: values}, () => close(kind, removed), error => {
      const localized = cableError(error.message);
      if (localized.key === "cables.error.channelWidth") dialog.querySelector("details").open = true;
      showError(dialog, localized);
      reportFailure(localized.message ?? text(localized.key, localized.values));
    });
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
        showError(dialog, {key:"cables.error.inUse"});
        return;
      }
      update(kind, layout[kind].filter(row => row.id !== activeId), true);
    });
    form.addEventListener("submit", event => {
      event.preventDefault();
      const data = readFields(dialog, kind === "guides" ? guideDefaults : routeDefaults);
      if (kind === "routes") {
        if (routing.value !== "unspecified") data.routing = routing.value;
        if (routing.value === "mixed") {
          data.internal_spans = [...pairs.children].map(pair => ({
            entry:pair.querySelector('[name="entry"]').value, exit:pair.querySelector('[name="exit"]').value,
          }));
        }
        data.waypoints = [...rows.children].map(row => row.readPoint());
        if (data.waypoints.length < 2) {
          showError(dialog, {key:"cables.error.needPoints"});
          return;
        }
      } else if (data.kind === "clip") {
        data.opening_mm = opening.valueAsNumber;
        if (!(data.opening_mm > 0 && data.opening_mm < data.width_mm)) {
          dialog.querySelector("details").open = true;
          showError(dialog, {key:"cables.clip.error"});
          return;
        }
      } else if (data.kind === "port") {
        data.channels = 1;
        data.stand_off_mm = 0;
        if (data.length_mm < data.width_mm) {
          dialog.querySelector("details").open = true;
          showError(dialog, {key:"cables.error.portLength"});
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
  guideForm.addEventListener("input", updateGuideType);
  addPoint.addEventListener("click", () => appendPoint([0, 0, 0]).focus());

  function nextId(kind) {
    const prefix = kind === "guides" ? "guida" : "percorso";
    for (let i = 1; ; i++) {
      const id = prefix + "-" + i;
      if (!layout[kind].some(row => row.id === id)) return id;
    }
  }

  async function changeRouting(route, select) {
    const value = select.value;
    if (value === "mixed") {
      // Mixed routing needs its internal sections: choose them in the line's editor.
      select.value = route.routing ?? "unspecified";
      open("routes", route.id);
      routing.value = "mixed";
      showIntervals();
      if (!pairs.children.length) addSpan();
      routing.focus();
      return;
    }
    const {routing: _previous, internal_spans: _spans, ...rest} = route;
    const updated = value === "unspecified" ? rest : {...rest, routing:value};
    busy = true;
    refocus = route.id;
    updateButtons();
    let failed = false;
    await apply({routes: layout.routes.map(row => row.id === route.id ? updated : row)}, () => {}, error => {
      failed = true;
      select.value = route.routing ?? "unspecified";
      const localized = cableError(error.message);
      reportFailure(localized.message ?? text(localized.key, localized.values));
    });
    busy = false;
    updateButtons();
    // The rows are rebuilt when the solved project arrives (see sync): focus then
    // returns to the same line's choice. A refusal leaves the rows as they were.
    restoreFocus();
  }
  const routingChoice = id => list.querySelector(`select[data-cable-routing="${CSS.escape(id)}"]`);
  let refocus;
  // The choice is disabled while the project updates and rebuilt with the
  // solved project; focus goes back to it once it can take focus again,
  // unless the person has moved elsewhere meanwhile.
  function restoreFocus(deadline = performance.now() + 4000) {
    if (!refocus) return;
    const active = document.activeElement;
    if (active && active !== document.body && active.isConnected && !list.contains(active)) {
      refocus = undefined;
      return;
    }
    const choice = routingChoice(refocus);
    if (choice && !choice.disabled && choice.isConnected) {
      choice.focus();
      refocus = undefined;
    } else if (performance.now() < deadline) {
      setTimeout(() => restoreFocus(deadline), 50);
    } else {
      refocus = undefined;
    }
  }

  function renderRow(kind, value, titleKey, description, values) {
    const row = document.createElement("li");
    const button = addButton("cables.item", () => open(kind, value.id), () => ({kind:text(titleKey), id:value.id}));
    items.set(kind + value.id, button);
    row.append(button);
    const detail = document.createElement("p");
    bindMessage(detail, description, values);
    row.append(detail);
    list.append(row);
    return row;
  }

  return {
    open,
    setReady(value) {
      ready = value;
      updateButtons();
    },
    sync(project, report) {
      shaped = project.frame?.geometry?.tube_overrides ?? {};
      layout = project.cables ?? {guides: [], routes: []};
      const rear = Boolean(project.frame?.geometry?.rear_triangle);
      availableTubes = tubes.filter(name => (rear || name.endsWith("_tube")) && !isTubeOmitted(project, name));
      list.replaceChildren();
      items = new Map();
      for (const guide of layout.guides) {
        const solved = report?.guides.find(g => g.id === guide.id);
        renderRow("guides", guide, "cables.kind." + guide.kind, "cables.guide.row", () => ({
          tube:text("cables.tube." + guide.tube),
          distance:number(guide.distance_mm, 1),
          marker:solved?.port_status === "marker_only" ? text("cables.guide.marker") : "",
        }));
      }
      for (const route of layout.routes) {
        const solved = report?.routes.find(r => r.id === route.id);
        const status = solved?.status;
        const description = {
          feasible:"cables.route.length",
          sharp_waypoint:"cables.route.sharp",
          insufficient_length:"cables.route.availableRadius",
        }[status];
        const row = renderRow("routes", route, "cables.purpose." + route.purpose, description, () => ({
          length:number(solved?.length_mm, 1), radius:number(solved?.available_radius_mm, 1),
          points:solved?.sharp_waypoints?.join(", "),
        }));
        const summary = document.createElement("p");
        // The routing of a line is one choice in its row: one undoable change, no dialog.
        const mode = document.createElement("select");
        mode.dataset.cableRouting = route.id;
        mode.className = "cable-routing-choice";
        for (const value of routingModes) mode.append(localizedOption("cables.routing." + value, value));
        mode.value = route.routing ?? "unspecified";
        bindAriaLabel(mode, "cables.routing.lineLabel", {id:route.id});
        // The panel sits inside the geometry form: keep its input and change events
        // from reaching the form, which would treat them as a frame dimension edit.
        mode.addEventListener("input", event => event.stopPropagation());
        mode.addEventListener("change", event => {
          event.stopPropagation();
          changeRouting(route, mode);
        });
        const supports = document.createElement("span");
        bindMessage(supports, "cables.routing.supports");
        const fittings = new Set(route.waypoints.map(w => w.guide).filter(Boolean));
        summary.append(mode, " · ", supports, " ");
        if (!fittings.size) summary.append("—");
        for (const id of fittings) {
          const g = layout.guides.find(guide => guide.id === id);
          const label = document.createElement("span");
          bindMessage(label, "cables.item", () => ({kind:text("cables.kind." + g.kind), id}));
          summary.append(label, " ");
        }
        row.querySelector("button").after(summary);
      }
      updateButtons();
    },
  };
}
