const hosts = [
  ["seat_tube", "Piantone"],
  ["down_tube", "Tubo obliquo"],
  ["head_tube", "Tubo sterzo"],
  ["top_tube", "Tubo orizzontale"],
];

export function bindFrameTopology({entry, dialog, current, apply, reveal}) {
  const form = dialog.querySelector("form");
  const omit = form.elements.omit;
  const rows = dialog.querySelector("#topology-members");
  const add = dialog.querySelector("#add-extra-tube");
  const save = dialog.querySelector("#apply-topology");
  const cancel = dialog.querySelector("#cancel-topology");
  const error = dialog.querySelector("#topology-error");
  let ready = false;
  let busy = false;

  function showError(message = "") {
    error.textContent = message;
    error.hidden = !message;
  }

  function label(text, input) {
    const field = document.createElement("label");
    field.append(text, input);
    return field;
  }

  function number(name, value, minimum, maximum) {
    const input = document.createElement("input");
    Object.assign(input, {name, type: "number", step: "any", min: minimum, max: maximum, value, required: true});
    return input;
  }

  function endpoint(row, key, anchor, title) {
    const field = document.createElement("select");
    field.name = key + "_tube";
    for (const [value, text] of hosts) field.add(new Option(text, value));
    field.value = anchor.tube;
    const position = number(key + "_fraction", Number((anchor.fraction * 100).toFixed(10)), 0, 100);
    position.dataset.originalFraction = anchor.fraction;
    position.defaultValue = position.value;
    row.append(label(title, field), label("Posizione " + (key === "start" ? "iniziale" : "finale") + " (%)", position));
  }

  function update() {
    entry.disabled = !ready;
    form.querySelector("fieldset").disabled = busy || !ready;
    save.disabled = busy || !ready;
    cancel.disabled = busy;
    add.disabled = rows.childElementCount >= 8;
    for (const option of rows.querySelectorAll('option[value="top_tube"]')) {
      option.disabled = omit.checked;
    }
  }

  function append(tube) {
    const row = document.createElement("fieldset");
    row.className = "tube-row";
    row.dataset.extraTubeId = tube.id;
    const title = document.createElement("legend");
    title.textContent = "Tubo " + tube.id;
    const fields = document.createElement("div");
    fields.className = "input-grid tube-edit-grid";
    endpoint(fields, "start", tube.start, "Attacco iniziale");
    endpoint(fields, "end", tube.end, "Attacco finale");
    fields.append(label("Diametro (mm)", number("diameter_mm", tube.diameter_mm, 6, 90)),
      label("Parete (mm)", number("wall_mm", tube.wall_mm, 0.2, 5)));
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Rimuovi " + tube.id;
    remove.addEventListener("click", () => {
      row.remove();
      showError();
      update();
      add.focus();
    });
    row.append(title, fields, remove);
    rows.append(row);
    return row;
  }

  function open(id) {
    if (!ready || dialog.open) return;
    const topology = current();
    omit.checked = Boolean(topology?.omit_top_tube);
    rows.replaceChildren();
    for (const tube of topology?.extra_tubes ?? []) append(tube);
    showError();
    update();
    reveal();
    dialog.showModal();
    const selected = [...rows.children].find(row => row.dataset.extraTubeId === id);
    (selected?.querySelector("select") ?? omit).focus();
  }

  function close() {
    dialog.close();
    entry.focus();
  }

  function read(row) {
    const get = name => row.querySelector(`[name="${name}"]`);
    const anchor = key => {
      const position = get(key + "_fraction");
      const fraction = position.value === position.defaultValue
        ? Number(position.dataset.originalFraction) : position.valueAsNumber / 100;
      return {tube: get(key + "_tube").value, fraction};
    };
    return {
      id: row.dataset.extraTubeId, start: anchor("start"), end: anchor("end"),
      diameter_mm: get("diameter_mm").valueAsNumber, wall_mm: get("wall_mm").valueAsNumber,
    };
  }

  add.addEventListener("click", () => {
    const used = new Set([...rows.children].map(row => row.dataset.extraTubeId));
    const id = Array.from({length: 8}, (_, i) => "aggiuntivo-" + (i + 1)).find(id => !used.has(id));
    const row = append({id, start: {tube: "seat_tube", fraction: 0.48},
      end: {tube: "down_tube", fraction: 0.72}, diameter_mm: 28.6, wall_mm: 1});
    update();
    row.querySelector("select").focus();
  });
  form.addEventListener("input", () => showError());
  omit.addEventListener("change", update);
  entry.addEventListener("click", () => open());
  cancel.addEventListener("click", close);
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    if (!busy) close();
  });

  form.addEventListener("submit", async event => {
    event.preventDefault();
    const extra_tubes = [...rows.children].map(read);
    for (const [index, tube] of extra_tubes.entries()) {
      if (tube.start.tube === tube.end.tube || (omit.checked && [tube.start.tube, tube.end.tube].includes("top_tube"))) {
        showError("Ogni tubo deve collegare due tubi presenti e diversi.");
        rows.children[index].querySelector("select").focus();
        return;
      }
      if (2 * tube.wall_mm >= tube.diameter_mm) {
        showError("La parete deve essere inferiore a metà del diametro.");
        rows.children[index].querySelector('[name="wall_mm"]').focus();
        return;
      }
    }
    busy = true;
    showError();
    update();
    await apply(omit.checked || extra_tubes.length ? {omit_top_tube: omit.checked, extra_tubes} : null,
      close, failure => { showError(failure.message); error.focus(); });
    busy = false;
    update();
  });

  return {
    open,
    setReady(value) { ready = value; update(); },
    sync(topology) {
      const summary = entry.parentElement.querySelector("p");
      const count = topology?.extra_tubes?.length ?? 0;
      summary.textContent = [topology?.omit_top_tube ? "Orizzontale rimosso" : "Orizzontale presente",
        count === 1 ? "1 tubo aggiuntivo" : count + " tubi aggiuntivi"].join(" · ");
    },
  };
}
