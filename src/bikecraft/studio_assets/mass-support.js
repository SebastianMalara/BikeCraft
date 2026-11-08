const reasons = {
  missing_axles: "Mancano le coordinate degli assi.",
  possible_nonpositive_radius: "La tolleranza può portare un raggio a zero.",
  possible_reversed_axles: "I limiti degli assi possono invertire l’ordine degli appoggi.",
  possible_invalid_tangent: "I limiti includono una configurazione senza tangente comune verificabile.",
};

export function bindMassSupport({entry, status, dialog, apply}) {
  const form = dialog.querySelector("form");
  const error = dialog.querySelector("[role=alert]");
  const controls = dialog.querySelector("fieldset");
  const cancel = dialog.querySelector("[data-cancel]");
  const remove = dialog.querySelector("[data-remove]");
  const save = dialog.querySelector("button[type=submit]");
  const source = form.elements.source;
  let current;
  let pending = false;

  function setError(message = "") {
    error.textContent = message;
    error.hidden = !message;
  }

  function setPending(value) {
    pending = value;
    for (const control of [controls, cancel, remove, save]) control.disabled = value;
  }

  entry.addEventListener("click", () => {
    const uncertainty = current?.uncertainty;
    for (const side of ["front", "rear"]) {
      for (const [index, axis] of ["x", "z"].entries()) {
        form.elements[side + "_" + axis].value = uncertainty?.[side + "_axle_xz_mm"][index] ?? "";
      }
      form.elements[side + "_radius"].value = uncertainty?.[side + "_radius_mm"] ?? "";
    }
    source.value = uncertainty?.source ?? "";
    remove.hidden = !uncertainty;
    for (const input of controls.querySelectorAll("input")) input.removeAttribute("aria-invalid");
    setError();
    dialog.showModal();
  });
  cancel.addEventListener("click", () => dialog.close());
  dialog.addEventListener("cancel", (event) => {
    if (pending) event.preventDefault();
  });
  dialog.addEventListener("close", () => {
    if (!entry.disabled) entry.focus();
  });
  form.addEventListener("input", (event) => {
    event.target.removeAttribute("aria-invalid");
    setError();
  });

  function submit(uncertainty) {
    setPending(true);
    setError();
    apply(uncertainty, () => {
      setPending(false);
      if (dialog.open) dialog.close();
    }, (reason) => {
      setPending(false);
      if (!dialog.open) dialog.showModal();
      setError(reason.message);
    }).finally(() => setPending(false));
  }

  remove.addEventListener("click", () => submit(null));
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (pending) return;
    const invalid = [...controls.querySelectorAll("input")].find(input => !input.validity.valid || !input.value.trim());
    if (invalid) {
      invalid.setAttribute("aria-invalid", "true");
      invalid.focus();
      setError("Inserisci una fonte e tutte le tolleranze da 0 a 500 mm. Usa zero per una quota che consideri fissa.");
      return;
    }
    const number = name => form.elements[name].valueAsNumber;
    submit({
      front_axle_xz_mm: [number("front_x"), number("front_z")],
      rear_axle_xz_mm: [number("rear_x"), number("rear_z")],
      front_radius_mm: number("front_radius"),
      rear_radius_mm: number("rear_radius"),
      source: source.value.trim(),
    });
  });

  return {
    dialog,
    sync(support) {
      current = support;
      if (support?.status === "bounded") {
        const [lo, hi] = support.wheelbase_interval_mm;
        status.textContent = `Interasse a terra da ${lo.toFixed(1)} a ${hi.toFixed(1)} mm. Fonte ${support.uncertainty.source}`;
      } else if (support?.status === "indeterminate") {
        status.textContent = reasons[support.reason] ?? "Intervallo degli appoggi indeterminato.";
      } else {
        status.textContent = "Gli intervalli usano gli appoggi nominali. Puoi aggiungere le tolleranze degli assi e dei raggi.";
      }
    },
    setReady(ready) {
      entry.disabled = !ready;
    },
  };
}
