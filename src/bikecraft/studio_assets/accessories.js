import {bindMessage, number, text} from "./i18n.js";
import {isTubeOmitted} from "./frame-topology.js";

const defaults = {
  tube: "down_tube", equipment: "bottle", count: 2, reference: "start",
  distance_mm: 130, clock_deg: 90, spacing_mm: 64, boss_diameter_mm: 10,
  boss_height_mm: 6, bottle_diameter_mm: 74, bottle_height_mm: 190, bottle_offset_mm: -20,
};
const orientation = {down_tube: 90, seat_tube: -90, top_tube: -90, head_tube: 0, fork_left: 0, fork_right: 180};

export function bindAccessories({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const add = panel.querySelector("#accessory-new");
  const list = panel.querySelector("#accessory-list");
  const get = (name) => dialog.querySelector("#accessory-" + name);
  const field = (name) => form.elements.namedItem(name);
  const tube = field("tube");
  const equipment = field("equipment");
  const count = field("count");
  const editorTitle = get("title");
  const save = get("save");
  const remove = get("remove");
  let mounts = [];
  let editing;
  let previousTube;
  let ready = false;
  let busy = false;

  function syncFields() {
    const isFork = tube.value.startsWith("fork_");
    const unavailable = tube.selectedOptions[0]?.disabled;
    bindMessage(get("datum"), "attachment.datumSummary", () => ({
      datum:text("attachment.datum." + (isFork ? "fork" : tube.value)),
      orientation:text("attachment.orientation"),
      extra:isFork && unavailable ? " " + text("attachment.needsFork") : "",
    }));
    field("spacing_mm").disabled = count.value === "1";
    for (const name of ["bottle_diameter_mm", "bottle_height_mm", "bottle_offset_mm"]) {
      field(name).disabled = equipment.value === "bosses";
    }
    save.disabled = busy || !ready || unavailable;
    remove.disabled = busy || !ready;
  }

  function showError(error) {
    const message = error?.message ?? "";
    const key = message.includes("exceeds the usable tube length") ? "attachment.lengthError" : null;
    bindMessage(get("error"), key);
    if (!key) get("error").textContent = message;
    get("error").hidden = !message;
  }

  function focusEntry(id) {
    (Array.from(list.querySelectorAll("button")).find((button) => button.dataset.mount === id) || add).focus();
  }

  function open(id) {
    if (!ready || dialog.open) return;
    editing = id;
    const mount = mounts.find((value) => value.id === id);
    bindMessage(editorTitle, mount ? "attachment.edit" : "attachment.new", {id:mount?.id});
    for (const [name, fallback] of Object.entries(defaults)) field(name).value = mount?.[name] ?? fallback;
    if (!mount && tube.selectedOptions[0]?.disabled) {
      tube.value = "seat_tube";
      field("clock_deg").value = orientation[tube.value];
    }
    previousTube = tube.value;
    remove.hidden = !mount;
    dialog.querySelector("details").open = false;
    showError();
    syncFields();
    panel.open = true;
    dialog.showModal();
  }

  async function update(next, id) {
    busy = true;
    syncFields();
    showError();
    await apply(next, () => {
      if (dialog.open) dialog.close();
      focusEntry(id);
    }, showError);
    busy = false;
    syncFields();
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    let id = editing;
    if (!id) {
      let next = 1;
      while (mounts.some((mount) => mount.id === `attacco-${next}`)) next++;
      id = `attacco-${next}`;
    }
    const mount = {id};
    for (const [name, value] of Object.entries(defaults)) {
      mount[name] = typeof value === "number" ? Number(field(name).value) : field(name).value;
    }
    update(editing ? mounts.map((item) => item.id === editing ? mount : item) : [...mounts, mount], id);
  });
  remove.addEventListener("click", () => update(mounts.filter((mount) => mount.id !== editing)));
  get("close").addEventListener("click", () => {
    if (!busy) {
      dialog.close();
      focusEntry(editing);
    }
  });
  dialog.addEventListener("cancel", (event) => {
    if (busy) event.preventDefault();
    else requestAnimationFrame(() => focusEntry(editing));
  });
  form.addEventListener("invalid", (event) => {
    const detail = event.target.closest("details");
    if (detail) detail.open = true;
  }, true);
  tube.addEventListener("change", () => {
    if (Number(field("clock_deg").value) === orientation[previousTube]) {
      field("clock_deg").value = orientation[tube.value];
    }
    previousTube = tube.value;
    syncFields();
  });
  equipment.addEventListener("change", syncFields);
  count.addEventListener("change", syncFields);
  add.addEventListener("click", () => open());

  return {
    open,
    setReady(value) {
      ready = value;
      add.disabled = !ready || mounts.length >= 24;
      for (const button of list.querySelectorAll("button")) button.disabled = !ready;
      syncFields();
    },
    sync(project, report) {
      mounts = project.accessories ?? [];
      for (const option of tube.options) {
        option.disabled = isTubeOmitted(project, option.value) ||
          (option.value.startsWith("fork_") && !project.front_end);
      }
      list.replaceChildren(...mounts.map((mount) => {
        const row = document.createElement("li");
        const button = document.createElement("button");
        button.type = "button";
        bindMessage(button, "attachment.row", () => ({label:mount.id, result:text("attachment.tube." + mount.tube)}));
        button.dataset.mount = mount.id;
        button.addEventListener("click", () => open(mount.id));
        row.append(button);
        const result = report?.mounts.find((item) => item.id === mount.id);
        if (result) {
          const hint = document.createElement("p");
          const key = result.equipment_status === "incompatible"
            ? mount.count < 2 ? "needsBosses" : "misaligned"
            : result.equipment_status === "aligned" ? "aligned" : "m5";
          bindMessage(hint, "attachment." + key, () => ({
            mm:number(result.max_center_error_mm), degrees:number(result.max_axis_error_deg),
          }));
          row.append(hint);
        }
        return row;
      }));
    },
  };
}
