import {localizedOption, text} from "./i18n.js";

const requiredReference = new Set(["measured", "imported", "catalog"]);

export function bindFrameEvidence({entry, dialog, current, fieldLabel, apply}) {
  const get = key => dialog.querySelector("#frame-evidence-" + key);
  const form = dialog.querySelector("form");
  const field = get("field");
  const basis = get("basis");
  const reference = get("reference");
  const note = get("note");
  const error = get("error");
  const save = get("save");
  const cancel = get("cancel");
  const drafts = new Map();
  let base;
  let evidence;
  let ready = false;
  let pending = false;

  function showError(message = "") {
    error.textContent = message;
    error.hidden = !message;
    reference.removeAttribute("aria-invalid");
  }

  function sync() {
    entry.disabled = !ready;
    get("controls").disabled = pending;
    cancel.disabled = pending;
    save.disabled = !ready || pending || drafts.size === 0;
    reference.required = requiredReference.has(basis.value);
    dialog.setAttribute("aria-busy", String(pending));
  }

  function loadField() {
    const value = drafts.get(field.value) ?? evidence[field.value];
    basis.value = value.basis;
    reference.value = value.reference ?? "";
    note.value = value.note ?? "";
    showError();
    sync();
  }

  entry.addEventListener("click", () => {
    base = current();
    const frame = base.frame ?? base;
    evidence = frame.evidence;
    drafts.clear();
    const keys = Object.keys(frame.geometry).filter(key =>
      Number.isFinite(frame.geometry[key]) && evidence[key] && fieldLabel(key));
    field.replaceChildren(...keys.map(key => localizedOption("geometry.field." + key, key)));
    if (!keys.length) return;
    loadField();
    dialog.showModal();
    field.focus();
  });
  field.addEventListener("change", loadField);

  form.addEventListener("input", event => {
    if (event.target === field) return;
    const key = field.value;
    const value = {basis:basis.value, reference:reference.value.trim() ? reference.value : null, note:note.value};
    const saved = evidence[key];
    if (value.basis === saved.basis && value.reference === saved.reference && value.note === saved.note) {
      drafts.delete(key);
    } else {
      drafts.set(key, value);
    }
    showError();
    sync();
  });

  function close() {
    dialog.close();
    entry.focus();
  }

  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (save.disabled) return;
    const incomplete = [...drafts].find(([, value]) => requiredReference.has(value.basis) && !value.reference);
    if (incomplete) {
      field.value = incomplete[0];
      loadField();
      showError(text("frameEvidence.referenceRequired"));
      reference.setAttribute("aria-invalid", "true");
      reference.focus();
      return;
    }
    pending = true;
    sync();
    await apply(base, Object.fromEntries(drafts), () => {
      if (dialog.open) close();
    }, failure => {
      if (!dialog.open) return;
      showError(failure.message);
      error.focus();
    });
    pending = false;
    sync();
  });

  cancel.addEventListener("click", close);
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    if (!pending) close();
  });
  return {setReady(value) { ready = value; sync(); }};
}
