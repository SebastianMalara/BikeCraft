import {bindMessage, decimal} from "./i18n.js";

const reasons = new Set([
  "missing_axles", "possible_nonpositive_radius", "possible_reversed_axles", "possible_invalid_tangent",
]);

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

  function setError(id = "") {
    bindMessage(error, id);
    error.hidden = !id;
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
    }, () => {
      setPending(false);
      if (!dialog.open) dialog.showModal();
      setError("massSupport.failure");
      error.focus();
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
      setError("massSupport.invalid");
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
        bindMessage(status, "massSupport.bounded", () => ({lo:decimal(lo, 1), hi:decimal(hi, 1), source:support.uncertainty.source}));
      } else if (support?.status === "indeterminate") {
        bindMessage(status, reasons.has(support.reason) ? "massSupport." + support.reason : "massSupport.indeterminate");
      } else {
        bindMessage(status, "massSupport.default");
      }
    },
    setReady(ready) {
      entry.disabled = !ready;
    },
  };
}
