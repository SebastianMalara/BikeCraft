import {bindMessage, text} from "./i18n.js";

// Floating category panels can be moved on wide screens. The header is the handle (Pointer Events), a
// Sposta/Ripristina toolbar and Alt+arrows give keyboard access, and each category remembers its position for
// the session. On narrow screens the panel stays anchored as a bottom sheet, so no position is applied.
const margin = 8;
const keyStep = 16;
const keyStepLarge = 64;
const dragThreshold = 4;
const closeZone = 52;
const storageKey = "bikecraft.panelPositions";
const wide = window.matchMedia("(min-width: 761px)");

function readStored() {
  try {
    const stored = JSON.parse(sessionStorage.getItem(storageKey) ?? "{}");
    return new Map(Object.entries(stored).filter(([, p]) => Number.isFinite(p?.x) && Number.isFinite(p?.y)));
  } catch {
    return new Map();
  }
}

export function bindPanelDrag() {
  const positions = readStored();
  const panels = new Set();

  function persist() {
    try {
      sessionStorage.setItem(storageKey, JSON.stringify(Object.fromEntries(positions)));
    } catch {
      // The session position is a convenience; memory alone is enough.
    }
  }

  function clamp(panel, x, y) {
    const width = panel.offsetWidth;
    return {
      x: Math.min(Math.max(x, margin), Math.max(margin, window.innerWidth - width - margin)),
      y: Math.min(Math.max(y, margin), Math.max(margin, window.innerHeight - 160 - margin)),
    };
  }

  function place(panel, position) {
    const {x, y} = clamp(panel, position.x, position.y);
    panel.style.left = x + "px";
    panel.style.top = y + "px";
    panel.style.right = "auto";
    // The panel never extends past the viewport, so the body scrolls instead of leaving the screen.
    panel.style.maxHeight = Math.max(160, window.innerHeight - y - margin) + "px";
    return {x, y};
  }

  function clear(panel) {
    for (const property of ["left", "top", "right", "maxHeight"]) panel.style[property] = "";
  }

  function apply(panel) {
    const state = panels.has(panel) ? panel.panelDrag : undefined;
    if (!state) return;
    const saved = positions.get(panel.id);
    if (panel.open && wide.matches && saved) place(panel, saved);
    else clear(panel);
    state.reset.disabled = !saved;
  }

  function announce(panel, id) {
    const status = panel.panelDrag.status;
    status.textContent = "";
    requestAnimationFrame(() => { status.textContent = text(id); });
  }

  function save(panel, position) {
    positions.set(panel.id, position);
    persist();
    panel.panelDrag.reset.disabled = false;
  }

  function restore(panel) {
    positions.delete(panel.id);
    persist();
    clear(panel);
    panel.panelDrag.reset.disabled = true;
    announce(panel, "panel.restored");
  }

  function current(panel) {
    const box = panel.getBoundingClientRect();
    return {x: box.left, y: box.top};
  }

  function move(panel, dx, dy) {
    const from = positions.get(panel.id) ?? current(panel);
    const position = place(panel, {x: from.x + dx, y: from.y + dy});
    save(panel, position);
    announce(panel, "panel.moved");
  }

  function register(panel) {
    const summary = panel.querySelector(":scope > summary");
    const content = panel.querySelector(":scope > .section-content");
    const tools = document.createElement("div");
    tools.className = "panel-tools";
    tools.setAttribute("role", "group");
    const moveButton = document.createElement("button");
    moveButton.type = "button";
    moveButton.setAttribute("aria-pressed", "false");
    bindMessage(moveButton, "panel.move");
    const reset = document.createElement("button");
    reset.type = "button";
    reset.disabled = true;
    bindMessage(reset, "panel.restore");
    const status = document.createElement("span");
    status.className = "visually-hidden";
    status.setAttribute("role", "status");
    const hint = document.createElement("span");
    hint.className = "panel-tools-hint";
    bindMessage(hint, "panel.dragHint");
    tools.append(moveButton, reset, hint, status);
    tools.setAttribute("aria-label", text("panel.position"));
    content.prepend(tools);
    panel.panelDrag = {moveButton, reset, status};
    panels.add(panel);

    let moving = false;
    const setMoving = (value) => {
      moving = value;
      moveButton.setAttribute("aria-pressed", String(value));
      panel.classList.toggle("panel-moving", value);
    };
    reset.addEventListener("click", () => restore(panel));
    moveButton.addEventListener("click", () => setMoving(!moving));
    moveButton.addEventListener("blur", () => setMoving(false));
    moveButton.addEventListener("keydown", (event) => {
      if (!moving) return;
      const step = event.shiftKey ? keyStepLarge : keyStep;
      const delta = {ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step]}[event.key];
      if (delta) {
        event.preventDefault();
        move(panel, ...delta);
      } else if (event.key === "Escape" || event.key === "Enter") {
        event.preventDefault();
        setMoving(false);
      }
    });
    // Alt+arrows on the header move the panel; Alt+Home restores it.
    summary.addEventListener("keydown", (event) => {
      if (!event.altKey || !panel.open || !wide.matches) return;
      const step = event.shiftKey ? keyStepLarge : keyStep;
      const delta = {ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step]}[event.key];
      if (delta) {
        event.preventDefault();
        move(panel, ...delta);
      } else if (event.key === "Home") {
        event.preventDefault();
        restore(panel);
      }
    });

    let drag;
    let suppressClick = false;
    summary.addEventListener("click", (event) => {
      if (!suppressClick) return;
      suppressClick = false;
      // The press was a drag, not a request to toggle the panel.
      event.preventDefault();
      event.stopImmediatePropagation();
    }, true);
    summary.addEventListener("pointerdown", (event) => {
      if (!panel.open || !wide.matches || event.button !== 0 || event.target.closest("button, input, select, textarea, a")) return;
      const box = summary.getBoundingClientRect();
      if (event.clientX > box.right - closeZone) return;
      const origin = current(panel);
      drag = {id: event.pointerId, startX: event.clientX, startY: event.clientY, origin, started: false,
        before: positions.get(panel.id)};
      // Capture from the press so a fast move that leaves the header is still followed.
      try { summary.setPointerCapture(event.pointerId); } catch { /* the drag then ends with the pointer */ }
    });
    summary.addEventListener("pointermove", (event) => {
      if (!drag || drag.id !== event.pointerId) return;
      const dx = event.clientX - drag.startX;
      const dy = event.clientY - drag.startY;
      if (!drag.started) {
        if (Math.hypot(dx, dy) < dragThreshold) return;
        drag.started = true;
        panel.classList.add("panel-dragging");
      }
      place(panel, {x: drag.origin.x + dx, y: drag.origin.y + dy});
    });
    const finish = (event, cancelled) => {
      if (!drag || (event && drag.id !== event.pointerId)) return;
      const active = drag;
      drag = undefined;
      panel.classList.remove("panel-dragging");
      if (!active.started) return;
      suppressClick = true;
      setTimeout(() => { suppressClick = false; }, 0);
      if (cancelled) {
        if (active.before) place(panel, active.before); else clear(panel);
        return;
      }
      save(panel, current(panel));
    };
    summary.addEventListener("pointerup", (event) => finish(event, false));
    summary.addEventListener("pointercancel", (event) => finish(event, true));
    summary.addEventListener("lostpointercapture", (event) => finish(event, true));
    // Escape during a drag puts the panel back where it was; it does not close the panel.
    summary.addEventListener("keydown", (event) => {
      if (event.key !== "Escape" || !drag?.started) return;
      event.preventDefault();
      finish(undefined, true);
    });

    new MutationObserver(() => apply(panel)).observe(panel, {attributeFilter: ["open"]});
    apply(panel);
  }

  const refit = () => { for (const panel of panels) apply(panel); };
  window.addEventListener("resize", refit);
  wide.addEventListener("change", refit);
  return {register};
}
