import {bindAriaLabel, bindMessage, localizedOption, text} from "./i18n.js";

// Category panels are independent palettes. Each one stays open until its header, its dock entry or Esc
// closes it; opening another changes nothing about the rest (state, position, scroll). On wide screens a
// palette comes to the front when it is opened, focused, clicked or dragged, new ones cascade from the default
// place, and the header is a drag handle (Pointer Events) with keyboard equivalents. On narrow screens the
// palettes keep their open state but one is shown at a time as a bottom sheet, with a selector to switch.
const margin = 8;
const cascadeStep = 28;
const cascadeSlots = 6;
const keyStep = 16;
const keyStepLarge = 64;
const dragThreshold = 4;
const closeZone = 52;
const gripZone = 24;
const baseZ = 40;
const storageKey = "bikecraft.palettes";
const wide = window.matchMedia("(min-width: 761px)");
const horizontal = window.matchMedia("(min-width: 900px)");

function readStored() {
  try {
    const stored = JSON.parse(sessionStorage.getItem(storageKey) ?? "{}");
    const positions = new Map(Object.entries(stored.positions ?? {})
      .filter(([, p]) => Number.isFinite(p?.x) && Number.isFinite(p?.y)));
    const placed = new Map(Object.entries(stored.placed ?? {})
      .filter(([, p]) => Number.isFinite(p?.x) && Number.isFinite(p?.y)));
    return {positions, placed, open: Array.isArray(stored.open) ? stored.open.filter(id => typeof id === "string") : []};
  } catch {
    return {positions: new Map(), placed: new Map(), open: []};
  }
}

export function bindPalettes({dock}) {
  const strip = dock.closest(".inspector");
  const workspace = dock.closest(".workspace");
  const toolbar = document.querySelector(".board-header");
  const isWide = (panel) => panel?.dataset.panelFormat === "wide" && horizontal.matches;
  const syncLayout = (panel) => { panel.dataset.panelLayout = isWide(panel) ? "wide" : "tall"; };
  let updateCanvasDock = () => {};
  function updateFloor() {
    const edge = (wide.matches ? toolbar : strip).getBoundingClientRect().bottom;
    dock.style.setProperty("--palette-floor", Math.max(margin, edge + margin) + "px");
    updateCanvasDock();
  }
  // A project message, a translated label or the Online banner can move the strip without resizing it.
  const headerResize = new ResizeObserver(updateFloor);
  for (const element of [document.body, ...document.querySelectorAll("main > *, .topbar"), strip, toolbar]) {
    headerResize.observe(element);
  }
  const panelResize = new ResizeObserver(() => updateCanvasDock());
  window.addEventListener("scroll", updateFloor, {passive: true});
  window.addEventListener("resize", updateFloor);
  updateFloor();
  const stored = readStored();
  const positions = stored.positions; // moved by the user; the rest follow the cascade
  const palettes = new Map(); // id -> panel
  let stack = []; // open palette ids, back to front
  let restoring = false;

  // One shared, localized tooltip explains the move shortcuts. It shows for keyboard focus and for a short hover
  // on a palette header, and every open header points to it with aria-describedby.
  const tip = document.createElement("div");
  tip.id = "palette-tip";
  tip.className = "palette-tip";
  tip.setAttribute("role", "tooltip");
  tip.hidden = true;
  bindMessage(tip, "panel.shortcutsTip");
  document.body.append(tip);
  let tipTimer;
  const hideTip = () => { clearTimeout(tipTimer); tip.hidden = true; };
  const showTip = (trigger, copy) => {
    const header = trigger.matches("details[open] > summary");
    if (header && !wide.matches) return;

    bindMessage(tip, header ? "panel.shortcutsTip" : copy);
    const box = trigger.getBoundingClientRect();
    tip.hidden = false;
    tip.style.left = Math.max(margin, Math.min(box.left + (header ? 24 : 0), window.innerWidth - tip.offsetWidth - margin)) + "px";
    tip.style.top = Math.min(box.bottom + 6, window.innerHeight - tip.offsetHeight - margin) + "px";
  };

  const openPanels = () => stack.map(id => palettes.get(id)).filter(Boolean);
  const label = (panel) => panel.querySelector(":scope > summary > span")?.firstChild?.textContent?.trim() ?? panel.id;

  function persist() {
    if (restoring) return;
    try {
      // `placed` records where every open palette currently sits, so a reload gives the same layout even for
      // palettes that were never moved by hand (their cascade slot depends on the opening order).
      const placed = Object.fromEntries(stored.placed);
      if (wide.matches) {
        for (const id of stack) {
          const panel = palettes.get(id);
          placed[id] = {
            ...current(panel), layout: panel.dataset.panelLayout,
            anchored: isWide(panel) && panel.dataset.panelPlaced !== "true",
          };
        }
      }
      sessionStorage.setItem(storageKey, JSON.stringify({positions: Object.fromEntries(positions), placed, open: stack}));
    } catch {
      // The layout is a session convenience; memory alone is enough.
    }
  }

  function clamp(panel, x, y) {
    const width = panel.offsetWidth;
    const minVisible = isWide(panel) ? Math.min(panel.offsetHeight || 160, 140) : 160;
    return {
      x: Math.min(Math.max(x, margin), Math.max(margin, window.innerWidth - width - margin)),
      y: Math.min(Math.max(y, margin), Math.max(margin, window.innerHeight - minVisible - margin)),
    };
  }

  function place(panel, position) {
    panel.dataset.panelPlaced = "true";
    const {x, y} = clamp(panel, position.x, position.y);
    panel.style.left = x + "px";
    panel.style.setProperty("--palette-y", y + "px");
    panel.style.right = "auto";
    stored.placed.set(panel.id, {x, y});
    return {x, y};
  }

  function clearPlacement(panel) {
    delete panel.dataset.panelPlaced;
    panel.style.removeProperty("--palette-y");
    for (const property of ["left", "right"]) panel.style[property] = "";
  }

  // The default place is the CSS anchor (beside the dock for tall panels, below the drawing for wide ones);
  // later palettes step away from it so headers stay reachable.
  function cascadePosition(panel) {
    clearPlacement(panel);
    const box = panel.getBoundingClientRect();
    if (isWide(panel)) {
      const others = openPanels().filter(other => other !== panel && isWide(other)).length % cascadeSlots;
      return {x: box.left - others * 16, y: box.top - others * cascadeStep};
    }
    const others = openPanels().filter(other => other !== panel && !isWide(other)).length % cascadeSlots;
    return {x: box.left - others * cascadeStep, y: box.top + others * cascadeStep};
  }

  updateCanvasDock = function syncCanvasDock() {
    if (!workspace) return;
    if (!wide.matches || !stack.length) {
      workspace.removeAttribute("data-panel-dock");
      workspace.style.removeProperty("--drawing-wide-height");
      return;
    }
    workspace.dataset.panelDock = isWide(palettes.get(stack.at(-1))) ? "bottom" : "right";
    const docked = openPanels().filter(panel => isWide(panel) && !positions.has(panel.id)
      && !panel.classList.contains("panel-dragging"));
    if (docked.length) {
      const edge = Math.min(...docked.map(panel => panel.getBoundingClientRect().top));
      const drawingTop = toolbar.getBoundingClientRect().bottom;
      workspace.style.setProperty("--drawing-wide-height", Math.floor(edge - drawingTop - 4) + "px");
    } else {
      workspace.style.removeProperty("--drawing-wide-height");
    }
  };

  function layout() {
    const front = stack.at(-1);
    stack.forEach((id, index) => {
      const panel = palettes.get(id);
      panel.style.zIndex = String(baseZ + index);
      panel.classList.toggle("palette-front", id === front);
    });
    for (const [id, panel] of palettes) {
      if (!stack.includes(id)) {
        panel.style.zIndex = "";
        panel.classList.remove("palette-front");
      }
    }
    // The selector lists the open palettes; it only appears when there is a choice to make.
    const multiple = stack.length > 1;
    for (const panel of palettes.values()) {
      const {switcher, select} = panel.paletteState;
      switcher.hidden = !multiple || !panel.open;
      if (!multiple) continue;
      select.replaceChildren(...stack.map(id => {
        const option = localizedOption(palettes.get(id).paletteState.copy, id);
        return option;
      }));
      select.value = panel.id;
    }
    dock.dataset.openCount = String(stack.length);
    updateCanvasDock();
    persist();
  }

  function applyPlacement(panel) {
    syncLayout(panel);
    if (!panel.open || !wide.matches) {
      clearPlacement(panel);
      return;
    }
    if (isWide(panel)) {
      const manual = positions.get(panel.id);
      const restored = restoring ? stored.placed.get(panel.id) : undefined;
      const otherWide = openPanels().filter(other => other !== panel && isWide(other)).length;
      if (manual) place(panel, manual);
      else if (restored?.layout === "wide" && restored.anchored) clearPlacement(panel);
      else if (restored?.layout === "wide") place(panel, restored);
      else if (otherWide > 0) place(panel, cascadePosition(panel));
      else clearPlacement(panel);
      return;
    }
    const restored = stored.placed.get(panel.id);
    place(panel, positions.get(panel.id) ?? restored ?? cascadePosition(panel));
  }

  function front(panel) {
    if (!panel.open) return;
    // An open attribute set a moment ago may not have reached the observer yet.
    if (!stack.includes(panel.id)) onOpenChange(panel);
    if (stack.at(-1) === panel.id) return;
    stack = [...stack.filter(id => id !== panel.id), panel.id];
    layout();
  }

  function onOpenChange(panel) {
    const id = panel.id;
    if (panel.open) {
      if (!stack.includes(id)) {
        stack.push(id);
        applyPlacement(panel);
        const content = panel.querySelector(":scope > .section-content");
        if (content && panel.paletteState.scroll) content.scrollTop = panel.paletteState.scroll;
      }
    } else if (stack.includes(id)) {
      stack = stack.filter(other => other !== id);
      clearPlacement(panel);
    }
    layout();
  }

  function announce(panel, id) {
    const status = panel.paletteState.status;
    status.textContent = "";
    requestAnimationFrame(() => { status.textContent = text(id); });
  }

  function save(panel, position) {
    positions.set(panel.id, position);
    layout();
  }

  function restorePosition(panel) {
    positions.delete(panel.id);
    stored.placed.delete(panel.id);
    applyPlacement(panel);
    layout();
    announce(panel, "panel.restored");
  }

  const current = (panel) => {
    const box = panel.getBoundingClientRect();
    return {x: box.left, y: box.top};
  };

  function move(panel, dx, dy) {
    const from = current(panel);
    save(panel, place(panel, {x: from.x + dx, y: from.y + dy}));
    announce(panel, "panel.moved");
  }

  function register(panel, copy, caption = copy) {
    const summary = panel.querySelector(":scope > summary");
    const content = panel.querySelector(":scope > .section-content");
    // The only persistent control is the narrow-screen selector. Move/reset shortcuts are explained once, in the
    // shared tooltip below, so no instruction row or repeated buttons appear in the palettes.
    const tools = document.createElement("div");
    tools.className = "panel-tools";
    const status = document.createElement("span");
    status.className = "visually-hidden";
    status.setAttribute("role", "status");
    // Narrow screens show one palette at a time; this chooses which of the open ones is in view.
    const switcher = document.createElement("label");
    switcher.className = "panel-switcher";
    switcher.hidden = true;
    const switcherCaption = document.createElement("span");
    bindMessage(switcherCaption, "panel.openPalettes");
    const select = document.createElement("select");
    // This is palette navigation, not an input to the surrounding geometry form.
    select.addEventListener("input", event => event.stopPropagation());
    switcher.append(switcherCaption, select);
    select.addEventListener("change", () => {
      const target = palettes.get(select.value);
      if (!target) return;
      front(target);
      target.querySelector(":scope > summary").focus();
    });
    tools.append(switcher);
    // The switcher belongs to the palette chrome, not its scrollable content: opening a second
    // palette must not insert a row above the user's scroll anchor.
    content.before(tools);
    content.append(status);
    panel.paletteState = {status, switcher, select, copy, scroll: 0};
    content.addEventListener("scroll", () => {
      // Native details may reset its hidden content's scrollTop before the open observer runs.
      if (panel.open) panel.paletteState.scroll = content.scrollTop;
    });
    summary.setAttribute("aria-keyshortcuts", "Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Alt+Home");
    bindAriaLabel(summary, copy);
    syncLayout(panel);
    panelResize.observe(panel);
    palettes.set(panel.id, panel);
    summary.addEventListener("click", () => {
      if (panel.open || wide.matches) return;
      requestAnimationFrame(() => {
        if (panel.open) document.getElementById("drawing").scrollIntoView({block: "start"});
      });
    });

    // A name in the dock marks an open palette; pressing it brings the palette forward (it may be buried).
    const slot = panel.parentElement;
    const slotButton = document.createElement("button");
    slotButton.type = "button";
    slotButton.className = "slot-label";
    slotButton.dataset.copy = copy;
    const slotName = document.createElement("span");
    slotName.className = "visually-hidden";
    bindMessage(slotName, caption);
    slotButton.append(summary.querySelector(".icon").cloneNode(true), slotName);
    slotButton.dataset.l10nTitle = copy;
    slotButton.title = text(copy);
    // The visible text is the category name; the accessible name says what pressing it does.
    bindAriaLabel(slotButton, "panel.bringFrontNamed", () => ({name: text(copy)}));
    slotButton.addEventListener("click", () => {
      front(panel);
      summary.focus();
    });
    slot.append(slotButton);

    // Alt+arrows on the header move the palette; Alt+Home restores it.
    summary.addEventListener("keydown", (event) => {
      if (!event.altKey || !panel.open || !wide.matches) return;
      const step = event.shiftKey ? keyStepLarge : keyStep;
      const delta = {ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step]}[event.key];
      if (delta) {
        event.preventDefault();
        move(panel, ...delta);
      } else if (event.key === "Home") {
        event.preventDefault();
        restorePosition(panel);
      }
    });

    // Any press, focus or drag inside a palette brings it to the front.
    panel.addEventListener("pointerdown", () => front(panel), true);
    panel.addEventListener("focusin", () => front(panel));

    let drag;
    let suppressClick = false;
    const inGrip = (event) => panel.open && wide.matches && event.detail > 0
      && event.clientX < summary.getBoundingClientRect().left + gripZone;
    summary.addEventListener("click", (event) => {
      // The press was a drag, or it landed on the grip, which is a handle and not a toggle.
      if (!(suppressClick && event.detail > 0) && !inGrip(event)) return;
      suppressClick = false;
      event.preventDefault();
      event.stopImmediatePropagation();
    }, true);
    // Double-clicking the grip puts the palette back at its default place.
    summary.addEventListener("dblclick", (event) => { if (inGrip(event)) restorePosition(panel); });
    summary.addEventListener("pointerdown", (event) => {
      suppressClick = false; // A new press is independent of a previous cancelled drag.
      if (!panel.open || !wide.matches || event.button !== 0 || event.target.closest("button, input, select, textarea, a")) return;
      const box = summary.getBoundingClientRect();
      if (event.clientX > box.right - closeZone) return;
      drag = {id: event.pointerId, startX: event.clientX, startY: event.clientY, origin: current(panel), started: false,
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
      if (cancelled) {
        if (!active.before && isWide(panel) && openPanels().filter(other => other !== panel && isWide(other)).length === 0) {
          clearPlacement(panel);
        } else {
          place(panel, active.origin);
        }
        updateCanvasDock();
        return;
      }
      save(panel, current(panel));
    };
    summary.addEventListener("pointerup", (event) => finish(event, false));
    summary.addEventListener("pointercancel", (event) => finish(event, true));
    summary.addEventListener("lostpointercapture", (event) => finish(event, true));
    // Escape during a drag puts the palette back where it was; it does not close it.
    summary.addEventListener("keydown", (event) => {
      if (event.key !== "Escape" || !drag?.started) return;
      event.preventDefault();
      finish(undefined, true);
    });

    for (const trigger of [summary, slotButton]) {
      trigger.addEventListener("focus", () => { if (trigger.matches(":focus-visible")) showTip(trigger, copy); });
      trigger.addEventListener("blur", hideTip);
      trigger.addEventListener("pointerenter", () => {
        clearTimeout(tipTimer);
        tipTimer = setTimeout(() => showTip(trigger, copy), 500);
      });
      trigger.addEventListener("pointerleave", hideTip);
      trigger.addEventListener("pointerdown", hideTip);
      trigger.addEventListener("keydown", event => { if (!["Tab", "Shift"].includes(event.key)) hideTip(); });
    }
    new MutationObserver(() => {
      hideTip();
      if (panel.open) summary.setAttribute("aria-describedby", "palette-tip");
      else summary.removeAttribute("aria-describedby");
      onOpenChange(panel);
    }).observe(panel, {attributeFilter: ["open"]});
    if (panel.open) onOpenChange(panel);
  }

  // Esc closes only the palette that holds focus. Modal dialogs, an unfinished drag and busy
  // palettes (a save in progress) keep their own Escape behaviour.
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
    const panel = document.activeElement?.closest?.(".inspector-section[open]");
    if (!panel || panel.hasAttribute("data-busy") || document.querySelector("dialog:modal")) return;
    event.preventDefault();
    close(panel);
  });

  function close(panel) {
    // A palette opened from another control (the Ciclista view tab) hands focus back to it.
    const back = panel.returnFocusTo?.isConnected && !panel.returnFocusTo.disabled
      ? panel.returnFocusTo : panel.querySelector(":scope > summary");
    panel.returnFocusTo = undefined;
    panel.open = false;
    back.focus();
  }

  function show(id) {
    const panel = palettes.get(id);
    if (!panel) return;
    if (!panel.open) panel.open = true;
    front(panel);
  }

  const refit = () => {
    for (const panel of palettes.values()) syncLayout(panel);
    for (const panel of openPanels()) applyPlacement(panel);
    layout();
  };
  window.addEventListener("resize", refit);
  wide.addEventListener("change", refit);
  horizontal.addEventListener("change", () => {
    stored.placed.clear();
    refit();
  });

  // Reopen what the session had open, in its stacking order.
  function restore() {
    restoring = true;
    for (const id of stored.open) {
      const panel = palettes.get(id);
      if (panel && !panel.open) panel.open = true;
    }
    // Reapply session positions during the open observers, then persist the restored stack.
    queueMicrotask(() => queueMicrotask(() => {
      restoring = false;
      layout();
    }));
  }

  return {register, show, front, close, restore, snapshot: () => ({open: [...stack], positions: Object.fromEntries(positions)}),
    apply(layoutState) {
      // Hook for saved layouts: positions first, then the open set; stacking follows the saved order.
      positions.clear();
      stored.placed.clear();
      for (const [id, p] of Object.entries(layoutState.positions ?? {})) positions.set(id, p);
      const wanted = (layoutState.open ?? []).filter(id => palettes.has(id));
      for (const [id, panel] of palettes) panel.open = wanted.includes(id);
      queueMicrotask(() => queueMicrotask(() => {
        stack = wanted.filter(id => palettes.get(id).open);
        refit();
      }));
    }};
}
