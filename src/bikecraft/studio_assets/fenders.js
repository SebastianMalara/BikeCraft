import {bindMessage, number, signedDecimal, text} from "./i18n.js";

const defaults = {gap_mm: 10, inner_width_mm: 60, start_deg: 35, sweep_deg: 150, lip_depth_mm: 12, thickness_mm: 1.5};
const stayDefaults = {angle_deg: 140, diameter_mm: 4, eyelet_x_mm: 0, eyelet_z_mm: 0, eyelet_outboard_mm: 5};

export function bindFenders({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const field = (name) => form.elements.namedItem(name);
  const get = (name) => dialog.querySelector("#fender-" + name);
  const buttons = Object.fromEntries(["front", "rear"].map((side) => [side, panel.querySelector("#fender-" + side)]));
  const summary = panel.querySelector("#fender-summary");
  const check = field("with_stays");
  const radius = field("fixed_inner_radius_mm");
  let ready = false;
  let busy = false;
  let active = "front";
  let fenders, sides = {};
  const review = get("review");
  const fieldName = key => text(key).replace(/\s*\([^)]*\)\s*$/, "");

  // Which control an overlap points to: the gap (or the fixed radius that replaces it)
  // when the crown sits inside the tyre, otherwise the inner width and edge depth.
  function overlap(side) {
    const row = sides[side];
    if (row?.shell_clearance?.status !== "overlap") return null;
    const crown = row.crown_clearance_mm;
    const fixed = fenders?.[side]?.fixed_inner_radius_mm != null;
    if (!(crown >= 0)) {
      return fixed
        ? {input:"fixed_inner_radius_mm", message:"fender.review.radius", values:() => ({mm:signedDecimal(crown, 1),
          field:fieldName("fender.radius"), min:number(Math.ceil(row.tire_radius_mm * 10) / 10, 1)})}
        : {input:"gap_mm", message:"fender.review.gap", values:() => ({mm:signedDecimal(crown, 1), field:fieldName("fender.gap")})};
    }
    return {input:"inner_width_mm", message:"fender.review.sides",
      values:() => ({mm:number(crown, 1), field:fieldName("fender.width"), other:fieldName("fender.edgeDepth")})};
  }

  function updateFields() {
    get("save").disabled = busy || !ready;
    get("remove").disabled = busy || !ready;
    get("stay-fields").disabled = !check.checked;
    get("stay-fields").hidden = !check.checked;
    const fixed = radius.value !== "";
    field("gap_mm").disabled = fixed;
    get("fixed-note").hidden = !fixed;
  }

  function error(error) {
    const message = error?.message ?? "";
    const key = message.includes("within its angular span") ? "fender.arcError" : null;
    bindMessage(get("error"), key);
    if (!key) get("error").textContent = message;
    get("error").hidden = !message;
    if (message.includes("within its angular span")) {
      dialog.querySelector("details").open = true;
      field("angle_deg").focus();
    }
  }

  function open(side, {toOverlap = false} = {}) {
    if (!ready || dialog.open) return;
    active = side;
    const saved = fenders?.[side];
    bindMessage(get("title"), "fender." + side);
    for (const [key, value] of Object.entries(defaults)) field(key).value = saved?.[key] ?? value;
    for (const [key, value] of Object.entries(stayDefaults)) field(key).value = saved?.stay?.[key] ?? value;
    check.checked = Boolean(saved?.stay);
    radius.value = saved?.fixed_inner_radius_mm ?? "";
    get("remove").hidden = !saved;
    dialog.querySelector("details").open = false;
    error();
    for (const input of form.querySelectorAll("[aria-describedby='fender-review']")) input.removeAttribute("aria-describedby");
    const issue = overlap(side);
    review.hidden = !issue;
    bindMessage(review, issue?.message, issue?.values);
    const target = issue && field(issue.input);
    if (target) {
      target.setAttribute("aria-describedby", "fender-review");
      if (toOverlap && target.closest("details")) target.closest("details").open = true;
    }
    updateFields();
    panel.open = true;
    dialog.showModal();
    if (toOverlap && target && !target.disabled) {
      target.focus();
      target.select?.();
    }
  }

  function close() {
    dialog.close();
    buttons[active].focus();
  }

  async function update(value) {
    busy = true;
    error();
    updateFields();
    await apply({[active]: value}, close, error);
    busy = false;
    updateFields();
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const fields = (schema) => Object.fromEntries(Object.keys(schema).map((key) => [key, field(key).valueAsNumber]));
    const shell = fields(defaults);
    if (radius.value && !(shell.gap_mm >= -12 && shell.gap_mm <= 75)) delete shell.gap_mm;
    update({...shell, fixed_inner_radius_mm: radius.value ? radius.valueAsNumber : null,
      stay: check.checked ? fields(stayDefaults) : null});
  });
  form.addEventListener("invalid", (event) => {
    const details = event.target.closest("details");
    if (details) details.open = true;
  }, true);
  for (const [side, button] of Object.entries(buttons)) button.addEventListener("click", () => open(side));
  check.addEventListener("change", updateFields);
  radius.addEventListener("input", updateFields);
  get("close").addEventListener("click", () => { if (!busy) close(); });
  get("remove").addEventListener("click", () => update(null));
  dialog.addEventListener("cancel", (event) => {
    if (busy) event.preventDefault();
    else requestAnimationFrame(() => buttons[active].focus());
  });

  return {
    open,
    setReady(value) {
      ready = value;
      for (const button of Object.values(buttons)) button.disabled = !ready;
      updateFields();
    },
    sync(project, report) {
      fenders = project.fenders;
      sides = report?.sides ?? {};
      summary.replaceChildren(...Object.entries(sides).map(([side, row]) => {
        const item = document.createElement("li");
        const clearance = row.shell_clearance;
        // An overlap states the signed clearance above the tread.
        const crown = row.crown_clearance_mm;
        const state = clearance.status === "overlap" && crown >= 0 ? "overlapSides" : clearance.status;
        bindMessage(item, "attachment.row", () => ({
          label:text("fender." + side),
          result:text("fender.state." + state, {mm:clearance.status === "overlap" ? signedDecimal(crown, 1) : number(clearance.minimum_mm)}),
        }));
        return item;
      }));
      if (report && Object.keys(report.sides).length) {
        const item = document.createElement("li");
        bindMessage(item, "fender.scope");
        summary.append(item);
      }
    },
  };
}
