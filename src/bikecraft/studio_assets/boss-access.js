import {bindMessage, number, text} from "./i18n.js";

export function bindBossAccess({panel, current, request, onCoreError}) {
  const get = name => panel.querySelector("#boss-access-" + name);
  const fields = get("fields"), mount = get("mount");
  const run = get("run"), status = get("status"), error = get("error"), results = get("results");
  const input = name => fields.querySelector(`[name="${name}"]`);
  const radius = input("tool_radius_mm"), length = input("approach_length_mm");
  const tool = get("tool"), toolEnabled = get("tool-enabled"), toolFields = get("tool-fields");
  const toolBoss = get("tool-boss"), axes = ["x","y","z"];
  const directionFields = axes.map(axis => get("tool-" + axis));
  const selectedBosses = new Map();
  let mounts = [], ready = false, snapshot, generation = 0;

  function syncToolBoss() {
    const selected = mounts.find(item => item.id === mount.value);
    const count = selected ? (selected.count ?? 2) : 0;
    if (toolBoss.options.length !== count) {
      toolBoss.replaceChildren(...Array.from({length:count}, (_, index) => new Option(index+1, index+1)));
    }
    const previous = selectedBosses.get(mount.value);
    if (count) toolBoss.value = previous <= count ? previous : 1;
  }

  function showToolError(message) {
    tool.open = true;
    bindMessage(error, message);
    error.hidden = false;
    directionFields[0].focus();
  }

  const xyz = direction => direction.map((value, axis) =>
    axes[axis].toUpperCase() + " " + number(value, 2)).join(" · ");

  function availability() {
    fields.disabled = !ready || !mount.options.length;
    get("unavailable").hidden = Boolean(mount.options.length);
    if (mount.options.length) run.removeAttribute("aria-describedby");
    else run.setAttribute("aria-describedby", get("unavailable").id);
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
        xyz:xyz(row.insertion_direction),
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
      item.append(direction);
      if (row.tool_approach) {
        const approach = document.createElement("p");
        bindMessage(approach, "bossAccess.toolDirection", () => ({
          xyz:xyz(row.tool_approach.outward_direction),
          angle:number(row.tool_approach.angle_from_boss_axis_deg, 2),
        }));
        item.append(approach);
      }
      item.append(list);
      return item;
    }));
    results.hidden = !rows.length;
    bindMessage(status, "bossAccess.done", () => ({count:number(rows.length, 0)}));
  }

  mount.addEventListener("change", syncToolBoss);
  toolBoss.addEventListener("change", () => selectedBosses.set(mount.value, Number(toolBoss.value)));
  toolEnabled.addEventListener("change", () => {
    toolFields.hidden = toolFields.disabled = !toolEnabled.checked;
  });
  fields.addEventListener("input", () => {
    if (snapshot !== undefined) clear("bossAccess.stale");
    else if (!error.hidden) clear();
  });
  run.addEventListener("click", async () => {
    if (fields.disabled || run.hasAttribute("aria-disabled")) return;
    const toolInputs = toolEnabled.checked ? directionFields : [];
    const invalid = [radius, length, ...toolInputs].find(control => !control.validity.valid);
    if (invalid) {
      if (toolInputs.includes(invalid)) tool.open = true;
      invalid.focus();
      invalid.reportValidity();
      return;
    }
    const outward = toolInputs.map(control => control.valueAsNumber);
    if (toolEnabled.checked && Math.abs(Math.hypot(...outward) - 1) > 1e-6) {
      showToolError("bossAccess.toolUnit");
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
    if (toolEnabled.checked) configuration.tool_approach = {
      mount_id:selected, boss_index:Number(toolBoss.value), outward_direction:outward,
    };
    run.setAttribute("aria-disabled", "true");
    try {
      const report = await request({document, configuration});
      if (ticket === generation) render(report, selected);
    } catch (failure) {
      if (ticket === generation) {
        clear();
        if (failure.details?.some(item => item.path === "/payload/configuration/tool_approach")) {
          showToolError("bossAccess.toolOutward");
        } else {
          bindMessage(error, "bossAccess.failed");
          error.hidden = false;
        }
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
      mounts = document.accessories ?? [];
      const ids = mounts.map(item => item.id);
      if (JSON.stringify(ids) !== JSON.stringify(Array.from(mount.options, option => option.value))) {
        const previous = mount.value;
        mount.replaceChildren(...ids.map(id => new Option(id, id)));
        if (ids.includes(previous)) mount.value = previous;
      }
      syncToolBoss();
      if (snapshot !== undefined && snapshot !== JSON.stringify(document)) clear("bossAccess.stale");
      availability();
    },
  };
}
