import {bindMessage, number, text} from "./i18n.js";

const defaults = {
  deck_height_mm: 380, deck_offset_mm: -55, deck_length_mm: 300, deck_width_mm: 125,
  lower_reference: "dropout", lower_radius_mm: 16, lower_angle_deg: 135, lower_outboard_mm: 4,
  upper_fraction: .32, upper_outboard_mm: 5, rod_diameter_mm: 10, deck_thickness_mm: 6, deck_pitch_deg: 0,
};
export function bindRack({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const details = dialog.querySelector("details");
  const field = (name) => form.elements.namedItem(name);
  const get = (name) => dialog.querySelector("#rack-" + name);
  const entry = panel.querySelector("#rack-open");
  const summary = panel.querySelector("#rack-summary");
  let saved;
  let ready = false;
  let busy = false;

  function updateFields() {
    get("save").disabled = busy || !ready;
    get("remove").disabled = busy || !ready;
  }

  function showError(error) {
    const message = error?.message ?? "";
    const key = message.includes("nonzero length") ? "rack.zeroLength"
      : message.includes("Rack cargo requires") ? "rack.needsUnload" : null;
    bindMessage(get("error"), key);
    if (!key) get("error").textContent = message;
    get("error").hidden = !message;
    if (message) field("deck_height_mm").focus();
  }

  function open() {
    if (!ready || dialog.open) return;
    for (const [key, fallback] of Object.entries(defaults)) field(key).value = saved?.[key] ?? fallback;
    field("upper_fraction").value = (saved?.upper_fraction ?? defaults.upper_fraction) * 100;
    details.open = false;
    get("remove").hidden = !saved;
    showError();
    updateFields();
    panel.open = true;
    dialog.showModal();
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  async function update(changes) {
    busy = true;
    showError();
    updateFields();
    await apply(changes, close, showError);
    busy = false;
    updateFields();
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const changes = Object.fromEntries(Object.entries(defaults).map(([key, value]) => [
      key, typeof value === "number" ? field(key).valueAsNumber : field(key).value,
    ]));
    changes.upper_fraction /= 100;
    update(changes);
  });
  form.addEventListener("invalid", (event) => {
    if (details.contains(event.target)) details.open = true;
  }, true);
  entry.addEventListener("click", open);
  get("remove").addEventListener("click", () => update(null));
  get("close").addEventListener("click", () => { if (!busy) close(); });
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    if (!busy) close();
  });

  return {
    open,
    setReady(value) {
      ready = value;
      entry.disabled = !ready;
      updateFields();
    },
    sync(project, report) {
      saved = project.rack;
      bindMessage(entry, saved ? "rack.edit" : "rack.configure");
      summary.hidden = !report;
      if (!report) return;
      const mounts = document.createElement("p");
      bindMessage(mounts, report.lower_plate_site ? "rack.mount." + report.lower_plate_site.status : "rack.axleNominal");
      const rows = document.createElement("ul");
      for (const [key, value] of Object.entries(report.clearance)) {
        const row = document.createElement("li");
        bindMessage(row, "attachment.row", () => ({
          label:text("rack.target." + key),
          result:text("attachment.clearance." + value.status, {mm:number(Math.floor(value.lower_mm * 100) / 100)}),
        }));
        rows.append(row);
      }
      summary.replaceChildren(mounts, rows);
    },
  };
}
