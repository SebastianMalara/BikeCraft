// Compact floating inspector shared by selections in the drawing.
import { number } from "./i18n.js";
import { directText } from "./direct-edit-messages.js";

export function createPartCard(id) {
  const card = document.createElement("aside"),
    title = document.createElement("strong");
  card.id = id;
  card.className = "drawing-part-card";
  card.hidden = true;
  title.id = id + "-title";
  card.setAttribute("aria-labelledby", title.id);
  const header = document.createElement("div"),
    actions = document.createElement("div");
  header.className = "tube-heading";
  actions.className = "tube-actions";
  header.append(title, actions);
  card.append(header);
  return { card, title, actions };
}

// Click or Enter to type. A pointer drag previews the proposed value and
// commits once on release. The caller owns geometry, history and validity.
export function dimensionField({ key, label, value, unit, disabled, apply, preview, step = 1, precision = unit === "°" ? 1 : 2 }) {
  const root = document.createElement("span");
  root.className = "part-dimension";
  root.dataset.dimension = key;
  const button = document.createElement("button");
  button.type = "button";
  button.disabled = disabled;
  const format = (v) => number(v, precision) + (unit === "°" ? "°" : " " + unit);
  const describe = (v) => {
    button.textContent = format(v);
    button.setAttribute("aria-label", label + " " + format(v));
  };
  describe(value);
  button.title = label;
  let gesture,
    dragged = false,
    pending = false;
  const reset = () => {
    gesture = null;
    delete root.dataset.dimensionGesture;
    preview?.(null);
    describe(value);
  };
  const save = async (v) => {
    if (pending || !Number.isFinite(v)) return;
    if (v === value) {
      root.replaceChildren(button);
      button.focus();
      return;
    }
    pending = true;
    root.setAttribute("aria-busy", "true");
    const ok = await apply(v);
    pending = false;
    root.removeAttribute("aria-busy");
    if (!ok && root.isConnected) {
      const input = root.querySelector("input");
      if (input) {
        input.setAttribute("aria-invalid", "true");
        const hint = root.querySelector("small") ?? document.createElement("small");
        hint.className = "dimension-error";
        hint.setAttribute("role", "alert");
        hint.textContent = document.getElementById("status")?.textContent || directText("groundLimit");
        root.append(hint);
        input.focus();
        input.select();
      } else reset();
    }
  };
  button.addEventListener("click", (event) => {
    if (dragged && event.detail) {
      dragged = false;
      return;
    }
    if (pending) return;
    const input = document.createElement("input");
    input.type = "number";
    input.step = "any";
    input.inputMode = "decimal";
    input.value = String(Number(value.toFixed(4)));
    input.setAttribute("aria-label", label + " (" + unit + ")");
    const accept = document.createElement("button");
    accept.type = "button";
    accept.textContent = "✓";
    accept.setAttribute("aria-label", directText("applyValue"));
    const submit = () => {
      if (input.value !== "" && input.reportValidity()) save(input.valueAsNumber);
    };
    accept.addEventListener("click", submit);
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        submit();
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        root.replaceChildren(button);
        button.focus();
      }
    });
    root.replaceChildren(input, accept);
    input.focus({ preventScroll: true });
    input.select();
  });
  button.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || pending) return;
    dragged = false;
    gesture = { id: e.pointerId, x: e.clientX, v: value };
    root.dataset.dimensionGesture = "";
    button.setPointerCapture(e.pointerId);
  });
  button.addEventListener("pointermove", (e) => {
    if (gesture?.id !== e.pointerId) return;
    const dx = e.clientX - gesture.x;
    if (!dragged && Math.abs(dx) < 4) return;
    dragged = true;
    gesture.v = Number((value + dx * step * (e.shiftKey ? 0.1 : 1)).toFixed(2));
    describe(gesture.v);
    preview?.(gesture.v);
  });
  button.addEventListener("pointerup", (e) => {
    if (gesture?.id !== e.pointerId) return;
    const v = gesture.v;
    gesture = null;
    delete root.dataset.dimensionGesture;
    if (dragged) {
      preview?.(null);
      save(v);
    }
  });
  button.addEventListener("pointercancel", reset);
  button.addEventListener("lostpointercapture", () => {
    if (gesture) reset();
  });
  button.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && gesture) {
      e.stopPropagation();
      e.preventDefault();
      reset();
    }
  });
  root.append(button);
  return root;
}
