// Pre-bent catalogue stays (#135). The shape is locked: the card chooses a
// tube, slides it along the stay (the tip cut) and picks the bend plane. Both
// stays of the family keep the same tube unless the family has different
// stays per side (#136/#137); the core fits and reports the cuts.
import {bindMessage, localizedOption, number} from "../i18n.js";

const planes = [0, 180, 90, -90];
const mm = value => number(value, 1);

function labelled(parent, id, key, control) {
  const label = document.createElement("label");
  label.htmlFor = id;
  bindMessage(label, key);
  control.id = id;
  const wrap = document.createElement("div");
  wrap.className = "geometry-field";
  wrap.append(label, control);
  parent.append(wrap);
  return control;
}

function readout(list, key) {
  const term = document.createElement("dt"), value = document.createElement("dd");
  bindMessage(term, key);
  list.append(term, value);
  return value;
}

export function catalogStayControls(context, side, family) {
  const {content, rearTriangle, applyBends, bentStays, catalogSources} = context;
  const id = family + "-stay-catalog-";
  const stayKind = family === "chain" ? "chain_stay" : "seat_stay";
  const box = document.createElement("fieldset");
  box.className = "catalog-stay";
  box.id = family + "-stay-catalog";
  const legend = document.createElement("legend");
  bindMessage(legend, "rear.catalog.title");
  const filters = document.createElement("div");
  filters.className = "input-grid";
  const familySelect = labelled(filters, id + "family", "rear.catalog.family", document.createElement("select"));
  const sizeSelect = labelled(filters, id + "size", "rear.catalog.size", document.createElement("select"));
  const codeSelect = labelled(filters, id + "code", "rear.catalog.tube", document.createElement("select"));
  const preview = document.createElement("p");
  preview.className = "field-help";
  preview.id = id + "preview";
  const source = document.createElement("p");
  source.className = "field-help";
  const apply = document.createElement("button");
  apply.type = "button";
  apply.id = id + "apply";
  bindMessage(apply, "rear.catalog.apply");

  // Controls shown once the selected stay carries a catalogue tube.
  const active = document.createElement("div");
  active.id = id + "active";
  const fitted = document.createElement("p");
  fitted.className = "catalog-stay-code";
  const locked = document.createElement("p");
  locked.className = "field-help";
  bindMessage(locked, "rear.catalog.locked");
  const controls = document.createElement("div");
  controls.className = "input-grid";
  const cut = labelled(controls, id + "cut", "rear.catalog.cut", document.createElement("input"));
  Object.assign(cut, {type:"number", step:"any", inputMode:"decimal"});
  const plane = labelled(controls, id + "plane", "rear.catalog.plane", document.createElement("select"));
  const planeLabel = plane.parentElement.querySelector("label");
  const range = document.createElement("p");
  range.className = "field-help";
  range.id = id + "range";
  cut.setAttribute("aria-describedby", range.id);
  const update = document.createElement("button");
  update.type = "button";
  update.id = id + "update";
  bindMessage(update, "rear.catalog.update");
  const list = document.createElement("dl");
  list.className = "catalog-stay-readouts";
  const stock = readout(list, "rear.catalog.readout.stock");
  const tip = readout(list, "rear.catalog.readout.tipCut");
  const far = readout(list, "rear.catalog.readout.farCut");
  const used = readout(list, "rear.catalog.readout.used");
  const issues = document.createElement("ul");
  issues.className = "catalog-stay-issues";
  issues.setAttribute("role", "status");
  const section = document.createElement("p");
  section.className = "field-help";
  const unlock = document.createElement("button");
  unlock.type = "button";
  unlock.id = id + "unlock";
  bindMessage(unlock, "rear.catalog.unlock");
  const unlockHelp = document.createElement("p");
  unlockHelp.className = "field-help";
  unlockHelp.id = id + "unlock-help";
  bindMessage(unlockHelp, "rear.catalog.unlockHelp");
  unlock.setAttribute("aria-describedby", unlockHelp.id);
  active.append(fitted, locked, controls, range, update, list, issues, section, unlock, unlockHelp);
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  box.append(legend, filters, preview, source, apply, error, active);
  content.append(box);

  let current, ready = false, filled = false;
  const records = () => (bentStays() ?? []).filter(row => row.stay === stayKind);
  const record = code => records().find(row => row.code === code);
  const sizeKey = row => row.od_mm == null ? row.oval_mm.join("×") : String(row.od_mm);
  const sizeLabel = row => row.od_mm == null ? row.oval_mm.map(mm).join(" × ") : "Ø" + mm(row.od_mm);
  const bendText = row => row.bends.map(b => `${mm(b.from_tip_mm)} mm R${mm(b.radius_mm)} ${mm(b.angle_deg)}° (${b.angle_label})`).join(" · ");

  function fillFilters() {
    const rows = records();
    if (filled || !rows.length) return;
    filled = true;
    familySelect.replaceChildren(localizedOption("rear.catalog.all", ""));
    sizeSelect.replaceChildren(localizedOption("rear.catalog.all", ""));
    for (const name of [...new Set(rows.map(row => row.family))].sort()) familySelect.add(new Option(name, name));
    const sizes = new Map(rows.map(row => [sizeKey(row), sizeLabel(row)]));
    for (const key of [...sizes.keys()].sort((a, b) => a.localeCompare(b, undefined, {numeric:true}))) {
      sizeSelect.add(new Option(sizes.get(key), key));
    }
    fillCodes();
  }
  function fillCodes() {
    const keep = codeSelect.value;
    const rows = records().filter(row => (!familySelect.value || row.family === familySelect.value)
      && (!sizeSelect.value || sizeKey(row) === sizeSelect.value));
    codeSelect.replaceChildren(...rows.map(row => {
      const option = localizedOption("rear.catalog.bendCount", row.code, {count:(row.pair_axis?.bends ?? row.bends).length});
      option.textContent = `${row.code} · ${row.family} · ${sizeLabel(row)} · ${option.textContent}`;
      option.removeAttribute("data-l10n");
      return option;
    }));
    if (!rows.length) codeSelect.add(localizedOption("rear.catalog.none", ""));
    if (rows.some(row => row.code === keep)) codeSelect.value = keep;
    describe();
  }
  function describe() {
    const row = record(codeSelect.value);
    preview.hidden = source.hidden = !row;
    if (!row) return;
    if (row.length_mm == null) bindMessage(preview, "rear.catalog.partial");
    else if (row.pair_axis) bindMessage(preview, "rear.catalog.previewStock", {stock:mm(row.length_mm)});
    else bindMessage(preview, "rear.catalog.preview", {bends:bendText(row), stock:mm(row.length_mm), od:mm(row.od_mm), wall:mm(row.wall_mm)});
    const doc = catalogSources().get(row.source_id);
    source.replaceChildren();
    if (doc) {
      const link = document.createElement("a");
      bindMessage(link, "rear.catalog.source", {title:doc.title, page:row.bend_page});
      if (doc.url?.startsWith("https://")) {
        link.href = doc.url + "#page=" + row.bend_page;
        link.target = "_blank";
        link.rel = "noopener";
      }
      source.append(link);
    }
  }

  function sync() {
    if (!current) return;
    fillFilters();
    const stay = current.rear_triangle?.stays?.[side.value];
    const report = stay?.catalog_tube;
    const lockedFrame = !ready || current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
    box.hidden = !records().length;
    apply.disabled = lockedFrame || !record(codeSelect.value);
    const linked = !current.stay_sides?.[family]?.per_side;
    bindMessage(apply, linked ? "rear.catalog.apply" : "rear.catalog.applySide");
    active.hidden = !report;
    update.disabled = unlock.disabled = cut.disabled = plane.disabled = lockedFrame;
    if (!report) return;
    // The snapshot names "<source id> p. <page>"; show the document title when known.
    const [, sourceId, page] = /^(\S+) p\. (\d+)$/.exec(report.source) ?? [];
    const title = catalogSources().get(sourceId)?.title;
    bindMessage(fitted, "rear.catalog.active", {code:report.code, source:title ? title + ", p. " + page : report.source});
    const partial = report.stock_length_mm == null;
    const sourceAxes = report.angle_reference === "pair_axis";
    cut.parentElement.hidden = range.hidden = partial;
    cut.disabled = lockedFrame || partial;
    bindMessage(locked, partial ? "rear.catalog.partial" : "rear.catalog.locked");
    bindMessage(planeLabel, sourceAxes ? "rear.catalog.rotation" : "rear.catalog.plane");
    bindMessage(update, "rear.catalog." + (partial ? "updateRotation" : "update") + (linked ? "" : "Side"));
    for (const cell of [stock, tip, far]) cell.hidden = cell.previousElementSibling.hidden = partial;
    if (!partial) {
      if (document.activeElement !== cut) cut.value = Number(report.tip_cut_mm.toFixed(2));
      const [lo, hi] = report.tip_cut_range_mm ?? [NaN, NaN];
      cut.min = Number.isFinite(lo) ? String(Math.ceil(lo * 10) / 10) : "";
      cut.max = Number.isFinite(hi) ? String(Math.floor(hi * 10) / 10) : "";
      const stockRange = report.stock_range_mm;
      if (stockRange) bindMessage(range, "rear.catalog.range", {min:mm(lo), max:mm(hi), smin:mm(stockRange[0]), smax:mm(stockRange[1])});
      else bindMessage(range, "rear.catalog.rangeNoStock", {min:mm(lo), max:mm(hi)});
      stock.textContent = mm(report.stock_length_mm) + " mm";
      tip.textContent = mm(report.tip_cut_mm) + " mm";
      far.textContent = mm(report.far_cut_mm) + " mm";
    }
    const rolls = planes.includes(report.plane_deg) ? planes : [...planes, report.plane_deg];
    plane.replaceChildren(...rolls.map(value => {
      if (sourceAxes) return new Option(`${mm(value)}°`, String(value));
      const key = planes.includes(value) ? "rear.catalog.plane." + value : "rear.catalog.plane.custom";
      return localizedOption(key, String(value), {value:mm(value)});
    }));
    plane.value = String(report.plane_deg);
    used.textContent = mm(report.used_length_mm) + " mm";
    issues.replaceChildren(...report.issues.map(issue => {
      const item = document.createElement("li");
      bindMessage(item, "rear.catalog.issue." + issue.code,
        {amount:mm(issue.amount_mm ?? 0), straight:mm(Math.max(issue.straight_mm ?? 0, 0)), zone:mm(issue.zone_mm ?? 0)});
      return item;
    }));
    // A published oval or taper is modelled (#166); its summary sits with the section shape controls.
    bindMessage(section, stay.section_profile ? "rear.catalog.sectionProfile"
      : sourceAxes ? "rear.catalog.sectionNominal" : "rear.catalog.section",
      {od:mm(stay.diameter_mm), wall:mm(stay.wall_mm)});
  }

  function fail(failure) {
    error.hidden = false;
    error.textContent = rearTriangle.errorMessage(failure);
  }
  const member = () => side.value.replace("_", "stay_");
  apply.addEventListener("click", async () => {
    const row = record(codeSelect.value);
    if (!row) return;
    error.hidden = true;
    const tube = {code:row.code, source:`${row.source_id} p. ${row.bend_page}`, stock_length_mm:row.length_mm ?? null};
    if (row.pair_axis) tube.pair_axis = row.pair_axis;
    else tube.bends = row.bends.map(({from_tip_mm, radius_mm, angle_deg, turn, angle_label}) => ({from_tip_mm, radius_mm, angle_deg, turn, angle_label}));
    await applyBends(member(), {set_catalog:{tube, diameter_mm:row.od_mm, wall_mm:row.wall_mm, published:row}}, fail, current.document);
  });
  update.addEventListener("click", async () => {
    const value = cut.valueAsNumber;
    if (!cut.disabled && (!Number.isFinite(value) || !cut.checkValidity())) {
      error.hidden = false;
      bindMessage(error, "rear.catalog.invalidCut");
      cut.focus();
      return;
    }
    error.hidden = true;
    // Linked sides receive the same slide and plane, mirrored by the core; with
    // different stays per side only this stay changes. A partial row (#165) has
    // no published blank length, so only its rotation is sent.
    const fit = {plane_deg:Number(plane.value)};
    if (!cut.disabled) fit.tip_cut_mm = value;
    await applyBends(member(), {set_catalog_fit:fit},
      failure => { fail(failure); (cut.disabled ? plane : cut).focus(); }, current.document);
  });
  unlock.addEventListener("click", async () => {
    error.hidden = true;
    await applyBends(member(), {unlock_catalog:true}, fail, current.document);
  });
  for (const control of [familySelect, sizeSelect]) control.addEventListener("change", () => { fillCodes(); sync(); });
  codeSelect.addEventListener("change", () => { describe(); sync(); });
  for (const event of ["input", "change"]) box.addEventListener(event, e => e.stopPropagation());
  side.addEventListener("change", () => { error.hidden = true; sync(); });
  return {
    update(value, reset) { current = value; if (reset) error.hidden = true; sync(); },
    setReady(value) { ready = value; sync(); },
    sync,
  };
}
