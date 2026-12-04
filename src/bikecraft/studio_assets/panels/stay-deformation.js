import {bindMessage, localizedOption} from "../i18n.js";
import {measureField} from "./diagram.js";

// Local crimps and dimples on a stay (#167). Each deformation presses one
// face of the section in over a stretch of the tube: its centre is measured
// along the tube from the uncut tip, like a section station; face 0° presses
// towards the wheel. Up to four per stay, applied together.

const LIMIT = 4;
const mm = value => String(Number(Number(value).toFixed(2)));

function draftItem(item) {
  return {shape:item?.shape ?? "dimple", values:{
    position:item?.from_tip_mm ?? 150, length:item?.length_mm ?? 60, depth:item?.depth_mm ?? 2,
    radius:item?.radius_mm ?? 20, face:item?.face_deg ?? 0,
    transition:item?.transition_mm ?? (item ? item.length_mm / 4 : 15)}};
}

export function stayDeformationControls(context, side, family) {
  const {content, rearTriangle, applyBends} = context;
  const id = family + "-stay-deform-";
  const details = document.createElement("details");
  details.className = "advanced-controls";
  details.id = family + "-stay-deformations";
  const title = document.createElement("summary");
  bindMessage(title, "rear.deform.title");
  const summary = document.createElement("p");
  summary.className = "field-help";
  summary.id = id + "summary";
  const list = document.createElement("div");
  const add = document.createElement("button");
  add.type = "button";
  add.id = id + "add";
  bindMessage(add, "rear.deform.add");
  const help = document.createElement("p");
  help.className = "field-help";
  help.id = id + "help";
  bindMessage(help, "rear.deform.help");
  const apply = document.createElement("button");
  apply.type = "button";
  apply.id = id + "apply";
  bindMessage(apply, "rear.apply");
  const error = document.createElement("p");
  error.className = "dialog-error";
  error.setAttribute("role", "alert");
  error.hidden = true;
  details.append(title, summary, list, add, help, apply, error);
  content.append(details);
  // Unfinished edits survive side switches until the stored list changes.
  const drafts = new Map();
  let current, shown, ready = false, rows = [];

  function config() { return current?.effective_geometry.rear_triangle?.stays?.[side.value]; }
  function locked() {
    return current.constraints.frame_locked || current.constraints.locked_fields.includes("rear_triangle");
  }
  function editable() { return ready && !locked(); }

  function describe(stay, resolved) {
    const items = resolved?.section_profile?.deformations ?? [];
    if (!items.length) bindMessage(summary, "rear.deform.none");
    else bindMessage(summary, "rear.deform.current", {count:items.length,
      list:items.map(item => `${mm(item.depth_mm)} mm @ ${mm(item.from_tip_mm)} mm`).join(", ")});
  }

  function render(draft) {
    rows = draft.items.map((item, index) => {
      const fieldset = document.createElement("fieldset");
      fieldset.className = "stay-deformation";
      fieldset.dataset.index = String(index);
      const legend = document.createElement("legend");
      bindMessage(legend, "rear.deform.item", {n:index + 1});
      const grid = document.createElement("div");
      grid.className = "input-grid";
      const shapeLabel = document.createElement("label");
      bindMessage(shapeLabel, "rear.deform.shape");
      const shape = document.createElement("select");
      shape.id = `${id}${index}-shape`;
      shape.setAttribute("aria-describedby", help.id);
      shape.replaceChildren(...["dimple", "flat"].map(kind => localizedOption("rear.deform.shape." + kind, kind)));
      shape.value = item.shape;
      shapeLabel.append(shape);
      grid.append(shapeLabel);
      const fields = {
        position: measureField(grid, `${id}${index}-position`, "rear.deform.position", false),
        length: measureField(grid, `${id}${index}-length`, "rear.deform.length", false),
        depth: measureField(grid, `${id}${index}-depth`, "rear.deform.depth", false),
        radius: measureField(grid, `${id}${index}-radius`, "rear.deform.radius", false),
        face: measureField(grid, `${id}${index}-face`, "rear.deform.face", false),
        transition: measureField(grid, `${id}${index}-transition`, "rear.deform.transition", false),
      };
      Object.assign(fields.position, {min:"0", max:"2000", required:true});
      Object.assign(fields.length, {min:"4", max:"600", required:true});
      Object.assign(fields.depth, {min:"0.05", max:"30", required:true});
      Object.assign(fields.radius, {min:"1", max:"500", required:true});
      Object.assign(fields.face, {min:"-180", max:"180", required:true});
      Object.assign(fields.transition, {min:"0.5", max:"300", required:true});
      for (const [key, field] of Object.entries(fields)) {
        field.value = item.values[key];
        field.readOnly = !editable();
      }
      shape.disabled = !editable();
      const remove = document.createElement("button");
      remove.type = "button";
      remove.id = `${id}${index}-remove`;
      remove.disabled = !editable();
      bindMessage(remove, "rear.deform.remove", {n:index + 1});
      fieldset.append(legend, grid, remove);
      const showRadius = () => { fields.radius.parentElement.hidden = shape.value !== "dimple"; };
      showRadius();
      for (const event of ["input", "change"]) grid.addEventListener(event, e => {
        e.stopPropagation();
        if (e.target === shape) { item.shape = shape.value; showRadius(); }
        for (const [key, field] of Object.entries(fields)) if (e.target === field) item.values[key] = field.value;
        error.hidden = true;
      });
      remove.addEventListener("click", () => {
        draft.items.splice(index, 1);
        error.hidden = true;
        render(draft);
        add.focus();
      });
      return {fieldset, shape, fields};
    });
    list.replaceChildren(...rows.map(row => row.fieldset));
    add.disabled = !editable() || draft.items.length >= LIMIT;
    apply.disabled = !editable();
  }

  function sync() {
    if (!current) return;
    const stay = config();
    details.hidden = !stay;
    if (!stay) return;
    describe(stay, current.rear_triangle?.stays?.[side.value]);
    const basis = JSON.stringify(stay.deformations ?? []);
    let draft = drafts.get(side.value);
    if (!draft || draft.basis !== basis) {
      draft = {basis, items:(stay.deformations ?? []).map(draftItem)};
      drafts.set(side.value, draft);
    }
    // Keep a focused field in place while the same draft is still edited.
    if (draft !== shown || !list.contains(document.activeElement)) { shown = draft; render(draft); }
    else {
      add.disabled = !editable() || draft.items.length >= LIMIT;
      apply.disabled = !editable();
    }
  }

  add.addEventListener("click", () => {
    const draft = drafts.get(side.value);
    if (!draft || draft.items.length >= LIMIT) return;
    draft.items.push(draftItem(null));
    error.hidden = true;
    render(draft);
    rows.at(-1).shape.focus();
  });

  apply.addEventListener("click", async () => {
    const draft = drafts.get(side.value);
    if (!draft || !config()) return;
    for (const row of rows)
      for (const field of Object.values(row.fields))
        if (!field.parentElement.hidden && !field.reportValidity()) return;
    const deformations = rows.map(({shape, fields}) => {
      const v = key => fields[key].valueAsNumber;
      const item = {from_tip_mm:v("position"), length_mm:v("length"), depth_mm:v("depth"),
        shape:shape.value, transition_mm:v("transition")};
      if (shape.value === "dimple") item.radius_mm = v("radius");
      if (v("face")) item.face_deg = v("face");
      return item;
    });
    error.hidden = true;
    // A successful edit changes the stored list, so sync() starts a new draft.
    await applyBends(side.value.replace("_", "stay_"), {set_deformations:deformations}, failure => {
      error.hidden = false;
      error.textContent = rearTriangle.errorMessage(failure);
      (rows[0]?.shape ?? add).focus();
    }, current.document);
  });
  side.addEventListener("change", () => { error.hidden = true; sync(); });
  return {
    update(value, reset) { current = value; if (reset) { drafts.clear(); error.hidden = true; } sync(); },
    setReady(value) { ready = value; sync(); },
    sync,
  };
}
