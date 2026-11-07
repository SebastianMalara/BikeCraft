const defaults = {
  tube: "down_tube", equipment: "bottle", count: 2, reference: "start",
  distance_mm: 130, clock_deg: 90, spacing_mm: 64, boss_diameter_mm: 10,
  boss_height_mm: 6, bottle_diameter_mm: 74, bottle_height_mm: 190, bottle_offset_mm: -20,
};
const datum = {
  down_tube: "Dal movimento centrale allo sterzo.",
  seat_tube: "Dal movimento centrale alla sommità del piantone.",
  top_tube: "Dal piantone allo sterzo.",
  head_tube: "Dall’estremità inferiore a quella superiore dello sterzo.",
  fork_left: "Dalla corona al perno ruota.",
  fork_right: "Dalla corona al perno ruota.",
};
const orientation = {down_tube: 90, seat_tube: -90, top_tube: -90, head_tube: 0, fork_left: 0, fork_right: 180};
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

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
    get("datum").textContent = datum[tube.value] + " A 0° il boss punta a sinistra. A 180° punta a destra.";
    field("spacing_mm").disabled = count.value === "1";
    for (const name of ["bottle_diameter_mm", "bottle_height_mm", "bottle_offset_mm"]) {
      field(name).disabled = equipment.value === "bosses";
    }
    if (isFork && tube.selectedOptions[0].disabled) {
      get("datum").textContent += " Aggiungi prima la forcella nel pannello Forcella e cockpit.";
    }
    save.disabled = busy || !ready || (isFork && tube.selectedOptions[0].disabled);
    remove.disabled = busy || !ready;
  }

  function showError(error) {
    const message = error?.message ?? "";
    get("error").textContent = message.includes("exceeds the usable tube length")
      ? "Il gruppo supera la lunghezza utile del tubo. Riduci la distanza, il numero di boss o l’interasse."
      : message;
    get("error").hidden = !message;
  }

  function focusEntry(id) {
    (Array.from(list.querySelectorAll("button")).find((button) => button.dataset.mount === id) || add).focus();
  }

  function open(id) {
    if (!ready || dialog.open) return;
    editing = id;
    const mount = mounts.find((value) => value.id === id);
    editorTitle.textContent = mount ? `Modifica attacco · ${mount.id}` : "Aggiungi attacco sul tubo";
    for (const [name, fallback] of Object.entries(defaults)) field(name).value = mount?.[name] ?? fallback;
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
        if (option.value.startsWith("fork_")) option.disabled = !project.front_end;
      }
      list.replaceChildren(...mounts.map((mount) => {
        const row = document.createElement("li");
        const button = document.createElement("button");
        const name = Array.from(tube.options).find((option) => option.value === mount.tube).textContent;
        button.type = "button";
        button.textContent = `${mount.id} · ${name}`;
        button.dataset.mount = mount.id;
        button.addEventListener("click", () => open(mount.id));
        row.append(button);
        const result = report?.mounts.find((item) => item.id === mount.id);
        if (result) {
          const hint = document.createElement("p");
          hint.textContent = result.equipment_status === "incompatible"
            ? mount.count < 2 ? "Per montare una gabbia servono almeno due boss."
              : `Gabbia non posata. Scarto massimo di ${format.format(result.max_center_error_mm)} mm e ${format.format(result.max_axis_error_deg)}°.`
            : result.equipment_status === "aligned" ? "Fori allineati alla gabbia di studio." : "Solo boss M5.";
          row.append(hint);
        }
        return row;
      }));
    },
  };
}
