import {bindMessage, localizedOption} from "../i18n.js";
import {measureField} from "./diagram.js";

// Non-round and tapered stay sections (#166). The form covers the shapes a
// catalogue prints: round, a constant oval, and a round tip that widens
// linearly into an oval. A profile with other stations stays as it is until
// another shape replaces it. Dimensions follow the catalogue drawing: depth
// in the side view and width across it, in plan.

const mm = value => String(Number(value.toFixed(2)));

function template(section) {
  const stations = section?.stations ?? [];
  if (!stations.length) return {shape:"round"};
  const [first, last] = [stations[0], stations.at(-1)];
  if (stations.length === 1) return {shape:"oval", side:first.side_mm, plan:first.plan_mm};
  if (stations.length === 2 && first.from_tip_mm === 0 && first.side_mm === first.plan_mm)
    return {shape:"taper", tip:first.side_mm, taper:last.from_tip_mm, side:last.side_mm, plan:last.plan_mm};
  return {shape:"custom", count:stations.length};
}

export function stayProfileControls(context, side, family) {
  const {content, rearTriangle, applyBends} = context;
  const id = family + "-stay-profile-";
  const details = document.createElement("details");
  details.className = "advanced-controls";
  details.id = family + "-stay-profile";
  const title = document.createElement("summary");
  bindMessage(title, "rear.profile.title");
  const summary = document.createElement("p");
  summary.className = "field-help";
  summary.id = id + "summary";
  const grid = document.createElement("div");
  grid.className = "input-grid";
  const shapeLabel = document.createElement("label");
  bindMessage(shapeLabel, "rear.profile.shape");
  const shape = document.createElement("select");
  shape.id = id + "shape";
  shape.setAttribute("aria-describedby", summary.id);
  shapeLabel.append(shape);
  grid.append(shapeLabel);
  const fields = {
    side: measureField(grid, id + "side", "rear.profile.side", false),
    plan: measureField(grid, id + "plan", "rear.profile.plan", false),
    tip: measureField(grid, id + "tip", "rear.profile.tip", false),
    taper: measureField(grid, id + "taper", "rear.profile.taper", false),
    clock: measureField(grid, id + "clock", "rear.profile.clock", false),
  };
  for (const field of Object.values(fields)) field.setAttribute("form", "stay-section-fields");
  for (const key of ["side", "plan", "tip"]) Object.assign(fields[key], {min:"2.01", max:"79.99", required:true});
  Object.assign(fields.taper, {min:"1", max:"2000", required:true});
  Object.assign(fields.clock, {min:"-90", max:"90", required:true});
  // Required profile fields are inactive until a stay and a shape use them.
  for (const field of Object.values(fields)) field.disabled = true;
  const help = document.createElement("p");
  help.className = "field-help";
  bindMessage(help, "rear.profile.help");
  const apply = document.createElement("button");
  apply.type = "button";
  apply.id = id + "apply";
  bindMessage(apply, "rear.apply");
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  const source = document.createElement("p");
  source.className = "field-help";
  const assumed = document.createElement("div");
  assumed.className = "field-help";
  const assumedTitle = document.createElement("p"), assumedList = document.createElement("ul");
  assumed.append(assumedTitle, assumedList);
  details.append(title, summary, source, assumed, grid, help, apply, error);
  content.append(details);
  // Unfinished edits survive side switches until the stored section changes.
  const drafts = new Map();
  let current, ready = false;

  function config() { return current?.effective_geometry.rear_triangle?.stays?.[side.value]; }

  function showFields() {
    const kind = shape.value;
    const visible = {side:kind === "oval" || kind === "taper", plan:kind === "oval" || kind === "taper",
      tip:kind === "taper", taper:kind === "taper", clock:kind === "oval" || kind === "taper"};
    for (const [key, field] of Object.entries(fields)) {
      field.parentElement.hidden = !visible[key];
      field.disabled = !visible[key];
    }
    apply.disabled = !ready || locked() || kind === "custom";
  }

  function locked() {
    return current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
  }

  function describe(stay, resolved) {
    const profile = resolved?.section_profile;
    if (!profile) bindMessage(summary, "rear.profile.current.round", {od:mm(stay.diameter_mm), wall:mm(stay.wall_mm)});
    else {
      // start_section_mm is at the joint (s = 0), end_section_mm at the dropout tip.
      const [joint, tip] = [profile.start_section_mm, profile.end_section_mm];
      bindMessage(summary, "rear.profile.current.profile", {
        tip:`${mm(tip[0])} × ${mm(tip[1])}`, joint:`${mm(joint[0])} × ${mm(joint[1])}`, wall:mm(profile.wall_mm)});
    }
    source.hidden = !profile?.source;
    if (profile?.source) bindMessage(source, "rear.profile.source", {source:profile.source});
    const assumptions = profile?.assumed ?? [];
    assumed.hidden = !assumptions.length;
    bindMessage(assumedTitle, "rear.profile.assumed");
    assumedList.replaceChildren(...assumptions.map(key => {
      const item = document.createElement("li");
      bindMessage(item, "rear.profile.assumed." + key);
      return item;
    }));
  }

  function sync() {
    if (!current) return;
    const stay = config();
    details.hidden = !stay;
    if (!stay) {
      for (const field of Object.values(fields)) field.disabled = true;
      return;
    }
    describe(stay, current.rear_triangle?.stays?.[side.value]);
    const basis = JSON.stringify(stay.section ?? null) + stay.diameter_mm;
    let draft = drafts.get(side.value);
    if (!draft || draft.basis !== basis) {
      const base = template(stay.section);
      const d = stay.diameter_mm;
      draft = {basis, shape:base.shape, count:base.count, values:{
        side:base.side ?? d, plan:base.plan ?? d, tip:base.tip ?? d,
        taper:base.taper ?? 200, clock:stay.section?.clock_deg ?? 0}};
      drafts.set(side.value, draft);
    }
    const options = ["round", "oval", "taper"].map(kind => localizedOption("rear.profile.shape." + kind, kind));
    if (draft.shape === "custom" || template(stay.section).shape === "custom")
      options.push(localizedOption("rear.profile.shape.custom", "custom", {count:draft.count ?? template(stay.section).count}));
    shape.replaceChildren(...options);
    shape.value = draft.shape;
    for (const [key, field] of Object.entries(fields)) {
      if (document.activeElement !== field) field.value = draft.values[key];
      field.readOnly = !ready || locked();
    }
    shape.disabled = !ready || locked();
    showFields();
  }

  for (const event of ["input", "change"]) grid.addEventListener(event, e => {
    e.stopPropagation();
    const draft = drafts.get(side.value);
    if (!draft) return;
    if (e.target === shape) { draft.shape = shape.value; showFields(); }
    for (const [key, field] of Object.entries(fields)) if (e.target === field) draft.values[key] = field.value;
    error.hidden = true;
  });

  apply.addEventListener("click", async () => {
    const stay = config();
    if (!stay) return;
    const kind = shape.value;
    const visible = Object.values(fields).filter(field => !field.parentElement.hidden);
    for (const field of visible) if (!field.reportValidity()) return;
    const v = key => fields[key].valueAsNumber;
    let profile = null;
    if (kind === "oval") profile = {stations:[{from_tip_mm:0, side_mm:v("side"), plan_mm:v("plan")}]};
    else if (kind === "taper") profile = {stations:[
      {from_tip_mm:0, side_mm:v("tip"), plan_mm:v("tip")},
      {from_tip_mm:v("taper"), side_mm:v("side"), plan_mm:v("plan")}]};
    if (profile && v("clock")) profile.clock_deg = v("clock");
    error.hidden = true;
    // A successful edit changes the stored section, so sync() starts a new draft.
    await applyBends(side.value.replace("_", "stay_"),
      {set_section:{diameter_mm:stay.diameter_mm, wall_mm:stay.wall_mm, profile}}, failure => {
        error.hidden = false;
        error.textContent = rearTriangle.errorMessage(failure);
        (visible[0] ?? shape).focus();
      }, current.document);
  });
  side.addEventListener("change", () => { error.hidden = true; sync(); });
  return {
    update(value, reset) { current = value; if (reset) { drafts.clear(); error.hidden = true; } sync(); },
    setReady(value) { ready = value; sync(); },
    sync,
  };
}
