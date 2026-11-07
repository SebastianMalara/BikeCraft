const labels = {front: "Parafango anteriore", rear: "Parafango posteriore"};
const defaults = {gap_mm: 10, inner_width_mm: 60, start_deg: 35, sweep_deg: 150, lip_depth_mm: 12, thickness_mm: 1.5};
const stayDefaults = {angle_deg: 140, diameter_mm: 4, eyelet_x_mm: 0, eyelet_z_mm: 0, eyelet_outboard_mm: 5};
const format = new Intl.NumberFormat("it-IT", {maximumFractionDigits: 2});

export function bindFenders({panel, dialog, apply}) {
  const form = dialog.querySelector("form");
  const field = (name) => form.elements.namedItem(name);
  const get = (name) => dialog.querySelector("#fender-" + name);
  const buttons = Object.fromEntries(Object.keys(labels).map((side) => [side, panel.querySelector("#fender-" + side)]));
  const summary = panel.querySelector("#fender-summary");
  const check = field("with_stays");
  const radius = field("fixed_inner_radius_mm");
  let ready = false;
  let busy = false;
  let active = "front";
  let fenders;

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
    get("error").textContent = message.includes("within its angular span")
      ? "L’asta deve incontrare il parafango dentro l’arco. Correggi l’angolo di contatto o amplia l’arco." : message;
    get("error").hidden = !message;
    if (message.includes("within its angular span")) {
      dialog.querySelector("details").open = true;
      field("angle_deg").focus();
    }
  }

  function open(side) {
    if (!ready || dialog.open) return;
    active = side;
    const saved = fenders?.[side];
    get("title").textContent = labels[side];
    for (const [key, value] of Object.entries(defaults)) field(key).value = saved?.[key] ?? value;
    for (const [key, value] of Object.entries(stayDefaults)) field(key).value = saved?.stay?.[key] ?? value;
    check.checked = Boolean(saved?.stay);
    radius.value = saved?.fixed_inner_radius_mm ?? "";
    get("remove").hidden = !saved;
    dialog.querySelector("details").open = false;
    error();
    updateFields();
    panel.open = true;
    dialog.showModal();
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
      summary.replaceChildren(...Object.entries(report?.sides ?? {}).map(([side, row]) => {
        const item = document.createElement("li");
        const clearance = row.shell_clearance;
        const text = {overlap: "Gomma e parafango si sovrappongono.", touching: "La gomma tocca il parafango.",
          separated: `Luce minima dalla gomma ${format.format(clearance.minimum_mm)} mm.`}[clearance.status];
        item.textContent = `${labels[side]} · ${text}`;
        return item;
      }));
      if (report && Object.keys(report.sides).length) {
        const item = document.createElement("li");
        item.textContent = "Il controllo riguarda la gomma e il guscio. Il montaggio sul telaio resta da verificare.";
        summary.append(item);
      }
    },
  };
}
