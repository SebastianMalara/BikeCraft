import {bindMessage, number, text} from "./i18n.js";
import {isTubeOmitted} from "./frame-topology.js";

const defaults = {
  tube: "top_tube", reference: "start", distance_mm: 40, offset_mm: 6,
  extended_length_mm: 390, compression_mm: 10, travel_mm: 30,
  barrel_diameter_mm: 26, clock_deg: -90, tilt_deg: 0, head_roll_deg: 0, head_at_anchor: true,
};
const stages = ["installed", "extended", "travel"];

export function bindPump({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const field = (name) => form.elements.namedItem(name);
  const tube = field("tube");
  const get = (name) => dialog.querySelector("#pump-" + name);
  const entry = panel.querySelector("#pump-open");
  const summary = panel.querySelector("#pump-summary");
  const details = dialog.querySelector("details");
  let saved;
  let ready = false;
  let busy = false;

  function updateFields() {
    get("save").disabled = busy || !ready;
    get("remove").disabled = busy || !ready;
    bindMessage(get("datum"), "pump.datum", () => ({
      datum:text("pump.datum." + field("tube").value), orientation:text("pump.orientation"),
    }));
  }

  function showError(error) {
    const message = error?.message ?? "";
    const stroke = message.includes("Pump compression must fit");
    const anchor = message.includes("Pump anchor lies beyond");
    const key = stroke ? "pump.strokeError" : anchor ? "pump.anchorError" : null;
    bindMessage(get("error"), key);
    if (!key) get("error").textContent = message;
    get("error").hidden = !message;
    if (stroke) {
      details.open = true;
      field("compression_mm").focus();
    } else if (anchor) {
      field("distance_mm").focus();
    }
  }

  function open() {
    if (!ready || dialog.open) return;
    for (const [key, fallback] of Object.entries(defaults)) {
      const value = saved?.[key] ?? fallback;
      if (typeof fallback === "boolean") field(key).checked = value;
      else field(key).value = value;
    }
    if (!saved && tube.selectedOptions[0]?.disabled) tube.value = "seat_tube";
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
    update(Object.fromEntries(Object.entries(defaults).map(([key, type]) => {
      const input = field(key);
      const value = typeof type === "number" ? input.valueAsNumber
        : typeof type === "boolean" ? input.checked : input.value;
      return [key, value];
    })));
  });
  form.addEventListener("invalid", (event) => {
    if (details.contains(event.target)) details.open = true;
  }, true);
  entry.addEventListener("click", open);
  field("tube").addEventListener("change", updateFields);
  get("close").addEventListener("click", () => { if (!busy) close(); });
  get("remove").addEventListener("click", () => update(null));
  dialog.addEventListener("cancel", (event) => {
    if (busy) event.preventDefault();
    else requestAnimationFrame(() => entry.focus());
  });

  return {
    open,
    setReady(value) {
      ready = value;
      entry.disabled = !ready;
      updateFields();
    },
    sync(project, report) {
      saved = project.pump;
      for (const option of tube.options) option.disabled = isTubeOmitted(project, option.value);
      bindMessage(entry, saved ? "pump.edit" : "pump.configure");
      summary.hidden = !report;
      if (!report) return;
      const lengths = document.createElement("p");
      bindMessage(lengths, "pump.installedLength", () => ({mm:number(report.installed_length_mm)}));
      const rows = document.createElement("ul");
      for (const key of stages) {
        const value = report.clearance[key];
        const row = document.createElement("li");
        bindMessage(row, "attachment.row", () => ({
          label:text("pump.stage." + key),
          result:text(value.status === "overlap" ? "pump.overlap" : "attachment.clearance." + value.status,
            {mm:number(Math.floor(value.lower_mm * 100) / 100)}),
        }));
        rows.append(row);
      }
      summary.replaceChildren(lengths, rows);
    },
  };
}
