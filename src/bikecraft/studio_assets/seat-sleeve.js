import {bindMessage, number, text} from "./i18n.js";

const defaults = {length_mm: 60, wall_mm: 1.5, setback_mm: 0, radial_gap_mm: 0};
const errors = new Map([
  ["Seat sleeve dimensions are out of bounds", "sleeve.dimensions"],
  ["Seat sleeve requires a circular seat tube section", "sleeve.roundOnly"],
  ["Seat sleeve must stay on the upper straight segment", "sleeve.upperFit"],
  ["Seat sleeve must stay on the lower straight segment", "sleeve.lowerFit"],
  ["Seat sleeves overlap on the straight seat tube", "sleeve.overlap"],
]);

export function bindSeatSleeve({commit}) {
  const get = id => document.getElementById("seat-sleeve-" + id);
  const details = get("entry");
  const dialog = get("dialog");
  const form = get("form");
  const fields = get("fields");
  const error = get("error");
  const remove = get("remove");
  const advanced = dialog.querySelector("details");
  const entries = [
    {key: "seat_sleeve", side: "Upper", edit: get("edit"), summary: get("summary")},
    {key: "seat_sleeve_lower", side: "Lower",
      edit: get("edit-lower"), summary: get("summary-lower")},
  ];
  let active, busy = false;

  function setError(message = "") {
    error.textContent = message;
    error.hidden = !message;
    if (message) error.focus();
  }

  function setBusy(value) {
    busy = value;
    fields.disabled = get("apply").disabled = get("cancel").disabled = remove.disabled = value;
  }

  async function apply(value) {
    if (busy) return;
    setError();
    setBusy(true);
    try {
      await commit(active.key, value, () => {
        dialog.close();
      }, failure => {
        const id = errors.get(failure.message);
        if (id) advanced.open = true;
        setError(id ? text(id) : failure.message);
      });
    } finally {
      setBusy(false);
    }
  }

  for (const entry of entries) {
    entry.edit.addEventListener("click", () => {
      active = entry;
      for (const [name, value] of Object.entries({...defaults, ...entry.settings})) form.elements[name].value = value;
      bindMessage(get("title"), "sleeve.title" + entry.side);
      bindMessage(get("help"), "sleeve.help" + entry.side);
      bindMessage(get("datum"), "sleeve.datum" + entry.side);
      remove.hidden = !entry.settings;
      advanced.open = false;
      setError();
      dialog.showModal();
    });
  }
  form.addEventListener("invalid", event => {
    if (advanced.contains(event.target)) advanced.open = true;
  }, true);
  form.addEventListener("submit", event => {
    event.preventDefault();
    const values = Object.fromEntries(Object.keys(defaults).map(name => [name, form.elements[name].valueAsNumber]));
    apply(values);
  });
  remove.addEventListener("click", () => apply(null));
  get("cancel").addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", event => { if (busy) event.preventDefault(); });
  dialog.addEventListener("close", () => active.edit.focus());
  return {
    sync(selected, result, reset) {
      details.hidden = !selected;
      if (reset) details.open = false;
      for (const entry of entries) {
        entry.settings = result?.effective_geometry[entry.key];
        bindMessage(entry.edit, "sleeve." + (entry.settings ? "edit" : "add") + entry.side);
        const resolved = result?.[entry.key];
        entry.summary.hidden = !resolved;
        if (!resolved) continue;
        const radii = resolved.bore_profile_mm.map(([, radius]) => radius);
        const bounds = [Math.min(...radii), Math.max(...radii)].map(radius => 2 * (radius + resolved.wall_mm));
        bindMessage(entry.summary, "sleeve.summary", () => ({
          length:number(resolved.length_mm), diameter:[...new Set(bounds.map(value => number(value)))].join("–"),
          gap:number(resolved.rear_disk_gap_mm),
        }));
      }
    },
    setReady(canEdit) {
      for (const entry of entries) entry.edit.disabled = !canEdit(entry.key);
    },
  };
}
