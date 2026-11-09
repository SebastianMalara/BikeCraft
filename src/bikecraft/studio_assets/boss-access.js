import {bindMessage, number, text} from "./i18n.js";

export function bindBossAccess({panel, current, request, onCoreError}) {
  const get = name => panel.querySelector("#boss-access-" + name);
  const fields = get("fields"), mount = get("mount");
  const run = get("run"), status = get("status"), error = get("error"), results = get("results");
  const input = name => fields.querySelector(`[name="${name}"]`);
  const radius = input("tool_radius_mm"), length = input("approach_length_mm");
  let ready = false, snapshot, generation = 0;

  function availability() {
    fields.disabled = !ready || !mount.options.length;
    get("unavailable").hidden = Boolean(mount.options.length);
  }

  function clear(message) {
    generation++;
    snapshot = undefined;
    run.removeAttribute("aria-disabled");
    error.hidden = true;
    bindMessage(error, null);
    results.hidden = true;
    results.replaceChildren();
    bindMessage(status, message);
  }

  function targetName(pair) {
    if (pair.part_id) return text("bossAccess.rackPart." + pair.part_id);
    if (pair.tube_id) return text("attachment.tube." + pair.tube_id);
    return text("bossAccess.bottle", {id:pair.bottle_id});
  }

  function render(report, selected) {
    const rows = report.rows.filter(row => row.mount_id === selected);
    results.replaceChildren(...rows.map(row => {
      const item = document.createElement("li");
      const direction = document.createElement("p");
      bindMessage(direction, "bossAccess.direction", () => ({
        index:number(row.boss_index, 0),
        xyz:row.insertion_direction.map((value, axis) => ["X", "Y", "Z"][axis] + " " + number(value, 2)).join(" · "),
      }));
      const list = document.createElement("ul");
      for (const pair of [...row.bottle_pairs, ...(row.frame_tube_pairs ?? []), ...(row.rear_rack_pairs ?? [])]) {
        const entry = document.createElement("li");
        bindMessage(entry, "bossAccess.pair", () => ({
          target:targetName(pair),
          state:text("bossAccess." + pair.status),
          bounds:Number.isFinite(pair.lower_mm) && Number.isFinite(pair.upper_mm)
            ? text("bossAccess.bounds", {lower:number(pair.lower_mm, 2), upper:number(pair.upper_mm, 2)}) : "",
        }));
        list.append(entry);
      }
      if (row.rear_rack_status === "not_evaluated") {
        const missing = document.createElement("li");
        bindMessage(missing, "bossAccess.rackMissing");
        list.append(missing);
      }
      if (!list.children.length) {
        const empty = document.createElement("li");
        bindMessage(empty, "bossAccess.noPairs");
        list.append(empty);
      }
      item.append(direction, list);
      return item;
    }));
    results.hidden = !rows.length;
    bindMessage(status, "bossAccess.done", () => ({count:number(rows.length, 0)}));
  }

  fields.addEventListener("input", () => {
    if (snapshot !== undefined) clear("bossAccess.stale");
    else if (!error.hidden) clear();
  });
  run.addEventListener("click", async () => {
    if (fields.disabled || run.hasAttribute("aria-disabled")) return;
    const invalid = [radius, length].find(control => !control.validity.valid);
    if (invalid) {
      invalid.focus();
      invalid.reportValidity();
      return;
    }
    clear("bossAccess.running");
    const ticket = generation;
    const document = current();
    snapshot = JSON.stringify(document);
    const selected = mount.value;
    const configuration = {
      tool_radius_mm:radius.valueAsNumber,
      approach_length_mm:length.valueAsNumber,
      include_frame_tubes:input("include_frame_tubes").checked,
      include_seat_tube:input("include_seat_tube").checked,
      include_rear_rack:input("include_rear_rack").checked,
    };
    run.setAttribute("aria-disabled", "true");
    try {
      const report = await request({document, configuration});
      if (ticket === generation) render(report, selected);
    } catch (failure) {
      if (ticket === generation) {
        clear();
        bindMessage(error, "bossAccess.failed");
        error.hidden = false;
        onCoreError(failure);
      }
    } finally {
      if (ticket === generation) run.removeAttribute("aria-disabled");
    }
  });

  return {
    setReady(value) {
      ready = value;
      availability();
    },
    sync(document) {
      const ids = (document.accessories ?? []).map(item => item.id);
      if (JSON.stringify(ids) !== JSON.stringify(Array.from(mount.options, option => option.value))) {
        const previous = mount.value;
        mount.replaceChildren(...ids.map(id => new Option(id, id)));
        if (ids.includes(previous)) mount.value = previous;
      }
      if (snapshot !== undefined && snapshot !== JSON.stringify(document)) clear("bossAccess.stale");
      availability();
    },
  };
}
