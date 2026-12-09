import {bindAriaLabel, bindMessage, decimal, localizedOption, text} from "./i18n.js";

const key = (name) => "drivetrainLab." + name;
const mm = (value) => value == null ? "—" : decimal(Math.abs(value) < 0.005 ? 0 : value, 2);
const editColumns = ["target_mm", "take_up_mm", "release_mm", "engagement_min_mm", "engagement_max_mm", "detent_deg"];
const fields = [
  ["fixing_mm", 0.1, 1000], ["alignment_gear", 1, 11, 1], ["datum_gear", 1, 11, 1],
  ["diameter_mm", 0.1, 250], ["effective_radius_mm", 0.1, 125], ["travel_mm", 0.1, 500], ["reserve_mm", 0, 250],
  ["offset_mm", -250, 250], ["adjustment_max_mm", -250, 250], ["uncertainty_mm", 0, 250],
];
const tableFields = ["gear", "target_mm", "signed_step_mm", "take_up_mm", "release_mm", "take_up_error_mm", "release_error_mm", "detent_mm", "detent_error_mm"];
const tableLabels = ["gear", "target", "step", "take_up_mm", "release_mm", "pullError", "releaseError", "detent_mm", "detentError"];

function node(parent, tag, copy, attrs = {}) {
  const element = document.createElement(tag);
  parent.append(element);
  for (const [name, value] of Object.entries(attrs)) element.setAttribute(name, value);
  if (copy) bindMessage(element, copy);
  return element;
}

function table(parent, headings) {
  const scroll = node(parent, "div", null, {class:"lab-table-wrap", tabindex:"0", role:"region"});
  const table = node(scroll, "table");
  const heading = node(node(table, "thead"), "tr");
  for (const label of headings) node(heading, "th", key(label), {scope:"col"});
  return {scroll, body:node(table, "tbody")};
}

function plot(parent, rows, offset) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 490 170");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("lab-plot");
  parent.append(svg);
  function mark(tag, attributes) {
    const child = document.createElementNS(svg.namespaceURI, tag);
    for (const [name, value] of Object.entries(attributes)) child.setAttribute(name, value);
    svg.append(child);
    return child;
  }
  const values = rows.flatMap(row => [row.target_mm, row.take_up_mm, row.release_mm, row.detent_mm].filter(v => v != null));
  const min = Math.min(0, ...values, ...values.map(value => value + offset));
  const max = Math.max(1, ...values, ...values.map(value => value + offset));
  const x = index => 40 + index * 43;
  const y = value => 139 - 119 * (value - min) / (max - min);
  for (const value of [min, (min + max) / 2, max]) {
    const lineY = y(value);
    mark("line", {x1:40,x2:470,y1:lineY,y2:lineY,class:"lab-grid-line"});
    mark("text", {x:34,y:lineY+4,"text-anchor":"end"}).textContent = Math.round(value);
  }
  rows.forEach(({gear}, i) => { mark("text", {x:x(i),y:158,"text-anchor":"middle"}).textContent = gear; });
  for (const [field, css] of [["target_mm","target"],["take_up_mm","pull"],["release_mm","release"],["detent_mm","detent"]]) {
    let path = "", connected = false;
    rows.forEach((row, i) => {
      if (row[field] == null) { connected = false; return; }
      const cy = y(row[field] + (field === "target_mm" ? 0 : offset));
      path += (connected ? " L" : " M") + x(i) + " " + cy;
      mark("circle", {cx:x(i), cy, r:3, class:css});
      connected = true;
    });
    if (path) mark("path", {d:path, class:css});
  }
}

export function bindDrivetrainLab({entry, task, current, request, commit, download}) {
  const dialog = node(document.body, "dialog", null, {id:"drivetrain-lab", "aria-labelledby":"drivetrain-lab-title"});
  const header = node(dialog, "header", null, {class:"lab-header"});
  const title = node(header, "h2", key("title"), {id:"drivetrain-lab-title", tabindex:"-1"});
  const close = node(header, "button", "common.close", {type:"button"});
  const status = node(dialog, "p", null, {class:"lab-status", role:"status"});
  const error = node(dialog, "p", null, {class:"dialog-error", role:"alert", hidden:""});
  const nav = node(dialog, "div", null, {class:"lab-nav", role:"group"});
  bindAriaLabel(nav, key("title"));
  const body = node(dialog, "div", null, {class:"lab-body"});
  const inputPanel = node(body, "section", null, {class:"lab-inputs","aria-labelledby":"lab-input-title"});
  node(inputPanel, "h3", key("inputs"), {id:"lab-input-title"});
  const mainFields = node(inputPanel, "div", null, {class:"lab-fields"});
  const footer = node(dialog, "footer", null, {class:"lab-footer"});
  const save = node(footer, "button", key("save"), {type:"button",class:"primary"});
  const files = node(footer, "details", null, {class:"lab-files"});
  node(files, "summary", key("more"));
  const fileActions = node(files, "div", null, {class:"lab-file-actions"});
  const importButton = node(fileActions, "button", key("open"), {type:"button"});
  const importInput = node(fileActions, "input", null, {type:"file",accept:".json,application/json",hidden:""});
  const projectCopy = node(fileActions,"button",key("projectCopy"),{type:"button",hidden:""});
  projectCopy.addEventListener("click", () => {
    const {drivetrain_lab: _study, ...document} = source;
    download(JSON.stringify(document, null, 2) + "\n", "application/json", "bikecraft-project-without-lab.json");
  });
  const exports = [["study",key("portable")], ["json",null], ["csv",null]].map(([format, copy]) => {
    const button = node(fileActions, "button", copy, {type:"button"});
    if (!copy) button.textContent = format.toUpperCase();
    button.addEventListener("click", () => void exportStudy(format));
    return button;
  });
  const diagramPanel = node(body, "section", null, {class:"lab-diagram","aria-labelledby":"lab-diagram-title"});
  node(diagramPanel, "h3", key("plot"), {id:"lab-diagram-title"});
  const chart = node(diagramPanel, "div");
  const legend = node(diagramPanel, "div", null, {class:"lab-legend"});
  for (const [css, label] of [["target","target"],["pull","take_up_mm"],["release","release_mm"]]) {
    node(legend, "span", key(label), {class:css});
  }
  const detentLegend = node(legend, "span", key("detent_mm"), {class:"detent", hidden:""});
  const summary = node(diagramPanel, "div", null, {class:"lab-summary"});
  const referenceNote = node(diagramPanel, "p", key("referenceHelp"), {class:"lab-note"});
  const resultsPanel = node(body, "section", null, {class:"lab-results","aria-labelledby":"lab-results-title"});
  node(resultsPanel, "h3", key("results"), {id:"lab-results-title"});
  const results = table(resultsPanel, tableLabels);
  bindAriaLabel(results.scroll, key("positionTable"));
  for (const cell of [...results.scroll.querySelectorAll("th")].slice(-2)) cell.dataset.equalOnly = "";
  const drumTable = table(resultsPanel, ["drum","pulleyLimit","currentGap","shortfallPercent","travelResult"]);
  bindAriaLabel(drumTable.scroll, key("drum"));
  const plateInfo = node(resultsPanel, "details");
  node(plateInfo, "summary", key("plateList"));
  const plateText = node(plateInfo, "ul", null, {class:"lab-plate-list"});
  const sourceDetails = node(resultsPanel, "details");
  node(sourceDetails, "summary", key("sources"));
  const sourceList = node(sourceDetails, "ul", null, {class:"lab-sources"});
  const advanced = node(inputPanel, "details");
  node(advanced, "summary", key("overrides"));
  node(advanced, "p", key("positionHelp"), {class:"lab-note"});
  node(advanced, "p", key("detentHelp"), {class:"lab-note", "data-equal-only":""});
  const measurements = node(advanced, "div", null, {class:"lab-fields"});
  const positions = table(advanced, ["gear","target",...editColumns.slice(1)]);
  bindAriaLabel(positions.scroll, key("overrides"));
  positions.scroll.querySelector("th:last-child").dataset.equalOnly = "";
  const noteLabel = node(advanced, "label", key("note"));
  const note = node(noteLabel, "textarea", null, {rows:"2",maxlength:"500"});

  const scroll = new Map();
  const views = ["inputs","diagram","results"].map((name) => {
    const button = node(nav, "button", key(name), {type:"button","aria-pressed":"false"});
    button.addEventListener("click", () => setView(name));
    return [name,button];
  });
  const focusView = () => (nav.getClientRects().length ? views.find(([name]) => name === body.dataset.labView)?.[1] : title);
  function setView(name) {
    scroll.set(body.dataset.labView, body.scrollTop);
    body.dataset.labView = name;
    for (const [view, button] of views) button.setAttribute("aria-pressed", String(view === name));
    body.scrollTop = scroll.get(name) ?? 0;
  }
  let source, draft, report, trigger, onClose, ticket = 0, pending, saving = false;
  let previousSource, previousDraft;
  const variants = new Map();
  const variantKey = (study) => [study.hub, study.shifter, study.drum].join("/");
  function showError(copy, detail) {
    error.hidden = !copy;
    if (!copy) { error.replaceChildren(); return; }
    error.replaceChildren();
    node(error, "span", key(copy));
    if (detail) node(error,"small").textContent = detail;
  }
  function showStatus(check) {
    status.dataset.status = check?.status ?? "";
    bindMessage(status, check ? key(check.reason) : null);
  }
  function stateButtons(available) {
    save.disabled = !available || saving;
    for (const button of exports) button.disabled = !available;
  }

  const selects = {};
  for (const name of ["hub","shifter","drum","plate"]) {
    const label = node(mainFields, "label", key(name));
    selects[name] = node(label, "select", null, {"data-lab-field":name});
    selects[name].addEventListener("change", () => {
      variants.set(variantKey(draft), structuredClone(draft.overrides));
      draft[name] = selects[name].value || null;
      if (["hub","shifter","drum"].includes(name)) {
        const saved = variants.get(variantKey(draft));
        // A shifter change preserves hub data. Traces and drum calibration
        // stay attached to the combination that supplied them.
        const old = draft.overrides;
        const configOnly = new Set(["target_mm","engagement_min_mm","engagement_max_mm","fixing_mm","alignment_gear","datum_gear"]);
        const drumOnly = new Set(["diameter_mm","effective_radius_mm","travel_mm"]);
        draft.overrides = structuredClone(saved ?? Object.fromEntries(Object.entries(old).map(([field,value]) => [
          field, (name === "drum" && !drumOnly.has(field) && !["take_up_mm","release_mm"].includes(field)) || (name !== "hub" && configOnly.has(field)) || (name !== "drum" && drumOnly.has(field))
            ? value : Array.isArray(value) ? value.map(() => null) : field === "note" ? "" : null,
        ])));
        fillMeasurements();
      }
      payloadChanged();
      if (name === "shifter") syncEquipment();
    });
  }
  const revisionLabel = node(mainFields, "label", key("revision"));
  const leverRevision = node(revisionLabel, "input", null, {maxlength:"4",pattern:"[0-9]{4}",inputmode:"numeric","data-lab-field":"lever_revision"});
  leverRevision.addEventListener("input", () => { draft.lever_revision = leverRevision.value || null; payloadChanged(); });
  const revisionHelp = node(inputPanel, "p", key("revisionHelp"), {class:"lab-note",hidden:""});
  node(inputPanel, "p", key("marginHelp"), {class:"lab-note"});
  node(inputPanel, "p", key("frictionHelp"), {class:"lab-note", "data-equal-only":""});
  note.addEventListener("input", () => { draft.overrides.note = note.value; payloadChanged(); });

  function numeric(parent, name, minimum, maximum, step = "any", index) {
    const input = node(parent, "input", null, {type:"number",min:minimum,max:maximum,step,
      "data-lab-field":name + (index === undefined ? "" : "/" + index)});
    const mark = node(parent, "small", key("override"), {hidden:"",class:"lab-override"});
    input.addEventListener("input", () => {
      const value = input.value === "" ? null : input.valueAsNumber;
      if (index === undefined) draft.overrides[name] = value;
      else draft.overrides[name][index] = value;
      mark.hidden = value == null;
      payloadChanged();
    });
    return {input, mark, name, index};
  }
  const numericFields = fields.map(([name, min, max, step]) => {
    const label = node(measurements, "label", key(name));
    return numeric(label, name, min, max, step);
  });
  for (let i = 0; i < 11; i++) {
    const row = node(positions.body, "tr");
    node(row, "th", null, {scope:"row"}).textContent = i + 1;
    for (const column of editColumns) {
      const cell = node(row, "td");
      const angle = column === "detent_deg";
      if (angle) cell.dataset.equalOnly = "";
      const item = numeric(cell, column, angle ? 0 : -250, angle ? 720 : 250, "any", i);
      bindAriaLabel(item.input, key(column === "target_mm" ? "target" : column));
      item.input.setAttribute("aria-describedby", "lab-gear-" + i);
      if (column === "target_mm") {
        const gear = node(row.firstChild, "span", key("gear"), {class:"visually-hidden",id:"lab-gear-" + i});
        gear.append(document.createTextNode(" " + (i+1)));
      }
      numericFields.push(item);
    }
  }

  function syncEquipment() {
    const equal = draft?.shifter === "equal";
    for (const element of [selects.plate.parentElement, revisionLabel, ...dialog.querySelectorAll("[data-equal-only]")]) {
      element.hidden = !equal;
    }
    for (const item of numericFields.filter(({name}) => ["diameter_mm","effective_radius_mm","travel_mm","reserve_mm"].includes(name))) {
      item.input.parentElement.hidden = !equal;
    }
    revisionHelp.hidden = !equal || draft.lever_revision !== "0101";
  }
  function fillInputs() {
    const data = report.source_data;
    for (const [name, sourceName] of [["hub","hubs"],["shifter","shifters"],["drum","drums"],["plate","plates"]]) {
      const options = data[sourceName].map(row => row.label ? new Option(row.label,row.id)
        : name === "drum" ? new Option(mm(row.diameter_mm) + " mm",row.id)
        : name === "plate" ? new Option(row.id + " · " + row.series,row.id)
        : localizedOption(key("custom"),row.id));
      if (name === "plate") options.unshift(localizedOption(key("noPlate"),""));
      selects[name].replaceChildren(...options);
      selects[name].value = draft[name] ?? "";
    }
    leverRevision.value = draft.lever_revision ?? "";
    fillMeasurements();
    syncEquipment();
  }
  function fillMeasurements() {
    note.value = draft.overrides.note;
    for (const {input, mark, name, index} of numericFields) {
      const override = index === undefined ? draft.overrides[name] : draft.overrides[name][index];
      input.value = override ?? "";
      mark.hidden = override == null;
    }
  }
  function badge(parent, check) {
    const badge = node(parent, "span", key(check.reason), {class:"lab-verdict","data-status":check.status});
    return badge;
  }
  function provenance(ids) {
    sourceList.replaceChildren();
    for (const id of new Set(ids)) {
      const item = report.source_data.sources[id];
      const li = node(sourceList, "li");
      node(li, "a", null, {href:item.url, target:"_blank", rel:"noopener noreferrer"}).textContent = item.document;
      const details = node(li, "small");
      details.append(document.createTextNode(item.publisher + " · "));
      if (item.year) details.append(document.createTextNode(item.year));
      else node(details, "span", key("sourceYearUnknown"));
      details.append(document.createTextNode(" · " + item.section + " · " + item.reviewed_on));
      if (!item.official) node(details, "span", "catalogEvidence.unofficial", {class:"lab-override"});
    }
  }
  function draw() {
    showStatus(report.verdict);
    chart.replaceChildren();
    plot(chart, report.rows, report.offset_mm);
    detentLegend.hidden = !report.rows.some(row => row.detent_mm != null);
    summary.replaceChildren();
    if (report.baseline_changed) node(summary, "p", key("baselineChanged"));
    bindMessage(node(summary, "strong"), key("total"), () => ({value:mm(report.required_mm)}));
    if (draft.shifter === "equal") {
      badge(summary, report.selected_travel);
      if (report.requested_reserve_met === false) node(summary, "span", key("reserveShortfall"));
    } else {
      badge(summary, report.support);
    }
    badge(summary, report.engagement);
    if (report.plate_check) badge(summary, report.plate_check);
    if (report.plate) {
      const row = node(summary, "span");
      node(row, "span", key("plate"));
      row.append(document.createTextNode(" · " + report.plate.id + " · " + mm(report.plate.diameter_mm) + " mm · " + report.plate.cassette_speeds + "s"));
    }
    bindMessage(node(summary, "span"), key("altOffset"), () => ({value:mm(report.offset_mm)}));
    const setup = [report.fixing_mm, report.alignment_gear, report.datum_gear];
    ["fixing_mm","alignment_gear","datum_gear"].forEach((name, i) => {
      const line = node(summary, "span");
      node(line, "span", key(name));
      line.append(document.createTextNode(" · " + mm(setup[i])));
      if (draft.overrides[name] != null) node(line, "small", key("override"), {class:"lab-override"});
    });
    results.body.replaceChildren();
    for (const row of report.rows) {
      const tr = node(results.body, "tr");
      node(tr, "th", null, {scope:"row"}).textContent = row.gear;
      for (const field of tableFields.slice(1)) {
        const cell = node(tr,"td");
        if (field.startsWith("detent_")) cell.dataset.equalOnly = "";
        cell.textContent = mm(row[field]);
        if (draft.overrides[field]?.[row.gear-1] != null) node(cell,"small",key("override"),{class:"lab-override"});
      }
    }
    const firstTable = draft.shifter === "equal" ? drumTable.scroll : results.scroll;
    const secondTable = draft.shifter === "equal" ? results.scroll : drumTable.scroll;
    if (firstTable.nextElementSibling !== secondTable) resultsPanel.insertBefore(firstTable, secondTable);
    drumTable.body.replaceChildren();
    for (const row of report.drums) {
      const tr = node(drumTable.body, "tr");
      if (row.selected) tr.setAttribute("aria-current", "true");
      const drumCell = node(tr,"th",null,{scope:"row"});
      drumCell.textContent = mm(row.diameter_mm) + " mm";
      if (row.selected && draft.overrides.diameter_mm != null) node(drumCell,"small",key("override"),{class:"lab-override"});
      const limitCell = node(tr,"td");
      limitCell.textContent = mm(row.check.available_mm);
      if (row.selected && draft.overrides.travel_mm != null) node(limitCell,"small",key("override"),{class:"lab-override"});
      node(tr,"td").textContent = mm(row.check.headroom_mm);
      node(tr,"td").textContent = mm(row.check.overshoot_percent) + "%";
      badge(node(tr,"td"),row.check);
    }
    const selected = report.drums.find(row => row.selected);
    const defaults = {...report.hub, diameter_mm:selected.drum.diameter_mm, travel_mm:selected.drum.travel_mm,
      effective_radius_mm:selected.diameter_mm / 2};
    for (const {input, mark, name, index} of numericFields) {
      const base = index === undefined ? defaults[name] :
        name === "target_mm" ? report.source_data.reference.positions_mm[index] : null;
      input.placeholder = mm(base);
      if (!mark.hidden && base != null) bindMessage(mark, key(name === "effective_radius_mm" ? "nominalRadius" : "original"), {value:mm(base)});
      else bindMessage(mark, key("override"));
    }
    syncEquipment();
    plateText.replaceChildren();
    for (const plate of report.source_data.plates) {
      const item = node(plateText,"li");
      node(item,"strong").textContent = plate.id + " · " + plate.series;
      item.append(document.createTextNode(" · " + mm(plate.diameter_mm) + " mm · " + plate.cassette_speeds + "s"));
      if (plate.listed_for_2026) node(item,"small",key("listed2026"));
      node(item,"small").textContent = plate.models.join(", ");
    }
    provenance([...report.hub.source_ids, ...report.shifter.source_ids,
      ...report.source_data.reference.source_ids, "growtac_manual", "growtac_lineup"]);
    referenceNote.hidden = false;
  }
  function payloadChanged() {
    clearTimeout(pending);
    const generation = ++ticket;
    stateButtons(false);
    error.querySelector("[data-lab-error-focus]")?.remove();
    const invalid = dialog.querySelector("input:invalid");
    if (invalid) {
      showError("stale");
      linkInputError(invalid);
      return;
    }
    pending = setTimeout(() => void update(generation), 160);
  }
  function linkInputError(input) {
    const go = node(error, "button", key("inputs"), {type:"button","data-lab-error-focus":""});
    go.addEventListener("click", () => {
      setView("inputs");
      const group = input.closest("details");
      if (group) group.open = true;
      input.focus();
    });
  }
  async function update(generation, payload = {study:draft, document:source}, replaceInputs = false) {
    try {
      const result = await request("analyze", payload);
      if (generation !== ticket || !dialog.open) return;
      report = result;
      if (replaceInputs) {
        draft = structuredClone(result.study);
        fillInputs();
      }
      showError();
      stateButtons(true);
      draw();
    } catch (failure) {
      if (generation !== ticket || !dialog.open) return;
      showError(replaceInputs && payload.study ? "fileError" : "failed", failure.message);
      const field = failure.path?.split("/study/")[1]?.replace(/^overrides\//,"");
      const input = Array.from(dialog.querySelectorAll("[data-lab-field]")).find(item =>
        item.dataset.labField === field || item.dataset.labField.startsWith(field + "/"));
      if (input) linkInputError(input);
      if (replaceInputs && report) stateButtons(true);
    }
  }
  async function exportStudy(format) {
    if (!draft || save.disabled) return;
    try {
      const result = await request("export", {study:draft, format});
      download(result.content, result.media_type, result.filename);
    } catch (failure) { showError("failed",failure.message); }
  }
  save.addEventListener("click", async () => {
    if (!source?.assembly_version || onClose) { await exportStudy("study"); return; }
    if (source !== current()) { showError("changed"); return; }
    saving = true;
    stateButtons(false);
    try {
      const changed = await commit(source, draft, failure => showError("failed",failure.message));
      if (changed) {
        source = previousSource = current();
        previousDraft = structuredClone(draft);
        bindMessage(status,key("saved"));
      }
    } finally { saving = false; stateButtons(true); }
  });
  importButton.addEventListener("click", () => importInput.click());
  importInput.addEventListener("change", async () => {
    const file = importInput.files[0];
    importInput.value = "";
    if (!file) return;
    try {
      if (file.size > 480000) throw Error();
      const contents = JSON.parse(await file.text());
      const study = contents?.study ?? contents;
      if (study?.format !== "bikecraft-drivetrain-lab-v1") throw Error();
      variants.clear();
      stateButtons(false);
      files.open = false;
      await update(++ticket, {study, document:source}, true);
      focusView()?.focus();
    } catch { showError("fileError"); }
  });
  function open(document, returnTo, resume, seed = document) {
    if (dialog.open) return;
    source = document;
    projectCopy.hidden = !document?.assembly_version || Boolean(resume);
    trigger = returnTo;
    onClose = resume;
    const retained = !resume && source === previousSource ? previousDraft : undefined;
    variants.clear();
    draft = report = undefined;
    scroll.clear();
    body.scrollTop = 0;
    files.open = advanced.open = sourceDetails.open = plateInfo.open = false;
    inputPanel.hidden = diagramPanel.hidden = resultsPanel.hidden = false;
    setView("inputs");
    bindMessage(save, key(source?.assembly_version && !resume ? "save" : "portable"));
    showError();
    showStatus();
    stateButtons(false);
    dialog.showModal();
    title.focus();
    if (resume) {
      const {drivetrain_lab: _study, ...candidate} = seed;
      seed = candidate;
    }
    void update(++ticket, retained ? {study:retained, document:source} : {document:seed}, true);
  }
  entry.addEventListener("click", () => open(current(), entry));
  task.addEventListener("click", () => {
    task.closest("dialog").close();
    open(current(), document.querySelector("#open-studio-tasks"));
  });
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    clearTimeout(pending);
    ticket++;
    if (!onClose && report) {
      previousSource = source;
      previousDraft = structuredClone(report.study);
    }
    if (onClose) onClose();
    else trigger?.focus();
    onClose = undefined;
  });
  return {open, setReady(ready) { entry.disabled = task.disabled = !ready; }};
}
