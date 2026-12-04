import {bindAriaLabel, bindMessage, localizedOption, text} from "./i18n.js";

// Desktop palettes float over Studio. Narrow screens keep one bottom sheet visible.
const margin = 8;
const cascadeX = 26;
const cascadeY = 36;
const keyStep = 16;
const keyStepLarge = 64;
const dragThreshold = 4;
const gripZone = 24;
const headerReach = 96;
const baseZ = 40;
const sessionKey = "bikecraft.palettes";
const layoutKey = "bikecraft.paletteLayout";
const desktop = window.matchMedia("(min-width: 761px)");
const horizontal = window.matchMedia("(min-width: 900px)");
const clamp = (value, min, max) => Math.min(Math.max(value, min), Math.max(min, max));
const arrows = {ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1]};
const edges = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
const edgePanels = new Set(["panel-geometry", "panel-headset", "panel-fork"]);
const current = (panel) => {
  const {x, y, width, height} = panel.getBoundingClientRect();
  return {x, y, width, height};
};
const sizeIsValid = (value) => Number.isFinite(value) && value > 0;
const positionIsValid = (entry) => Number.isFinite(entry?.x) && Number.isFinite(entry?.y);

function readStorage(storage, key) {
  try {
    const value = JSON.parse(window[storage].getItem(key) ?? "{}");
    return value && typeof value === "object" ? value : {};
  } catch {
    return {};
  }
}

function writeStorage(storage, key, value) {
  try {
    window[storage].setItem(key, JSON.stringify(value));
  } catch {
    // The in-memory layout works when browser storage is unavailable.
  }
}

export function bindPalettes({dock, drawing}) {
  const strip = dock.closest(".inspector");
  const session = readStorage("sessionStorage", sessionKey);
  const saved = readStorage("localStorage", layoutKey);
  const placements = new Map();
  for (const [id, entry] of Object.entries(saved.panels ?? session.positions ?? {})) {
    if (!positionIsValid(entry)) continue;
    const sized = sizeIsValid(entry.width) && sizeIsValid(entry.height);
    placements.set(id, sized
      ? {x: entry.x, y: entry.y, width: entry.width, height: entry.height, pinned: entry.pinned === true,
        manual: entry.manual === true}
      : {x: entry.x, y: entry.y, manual: true});
  }
  const palettes = new Map();
  let stack = [];
  let restoring = false;
  function updateFloor() {
    if (!desktop.matches) {
      dock.style.setProperty("--palette-floor", Math.max(margin, strip.getBoundingClientRect().bottom + margin) + "px");
    }
  }
  const headerResize = new ResizeObserver(updateFloor);
  for (const element of [document.body, ...document.querySelectorAll("main > *, .topbar"), strip]) {
    headerResize.observe(element);
  }
  window.addEventListener("scroll", updateFloor, {passive: true});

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
    if (header && !desktop.matches) return;

    bindMessage(tip, header ? "panel.shortcutsTip" : copy);
    const box = trigger.getBoundingClientRect();
    tip.hidden = false;
    tip.style.left = Math.max(margin, Math.min(box.left + (header ? 24 : 0), window.innerWidth - tip.offsetWidth - margin)) + "px";
    tip.style.top = Math.min(box.bottom + 6, window.innerHeight - tip.offsetHeight - margin) + "px";
  };

  const openPanels = () => stack.map(id => palettes.get(id));
  const isPinned = (panel) => placements.get(panel.id)?.pinned === true;
  const panelIsWide = (panel, width) => horizontal.matches && (width === undefined
    ? panel.dataset.panelFormat === "wide" && !edgePanels.has(panel.id) : width >= 780);

  function persist() {
    if (restoring) return;
    writeStorage("sessionStorage", sessionKey, {open: stack, offsets: Object.fromEntries(openPanels()
      .filter(panel => panel.paletteState.offset !== undefined)
      .map(panel => [panel.id, panel.paletteState.offset]))});
  }

  function persistPlacement(id) {
    const panels = {...readStorage("localStorage", layoutKey).panels};
    if (placements.has(id)) panels[id] = placements.get(id);
    else delete panels[id];
    writeStorage("localStorage", layoutKey, {panels});
  }

  function setPosition(panel, x, y, allowClipping = false) {
    const {width, height} = current(panel);
    const header = panel.firstElementChild.offsetHeight + 2;
    const reach = Math.min(headerReach, width);
    x = clamp(x, allowClipping ? margin + reach - width : margin,
      innerWidth - margin - (allowClipping ? reach : width));
    y = clamp(y, margin, innerHeight - margin - (allowClipping ? header : height));
    panel.style.left = x + "px";
    panel.style.top = y + "px";
    panel.style.setProperty("--palette-clipped-right", Math.max(0, x + width + margin - innerWidth) + "px");
  }

  function setSize(panel, width, height) {
    const set = (property, value) => panel.style.setProperty(property, value === undefined ? "" : value + "px");
    if (width !== undefined) width = clamp(width, 340, innerWidth - 2 * margin);
    panel.dataset.panelLayout = desktop.matches && panelIsWide(panel, width) ? "wide" : "tall";
    panel.toggleAttribute("data-compact-default", edgePanels.has(panel.id) && height === undefined);
    set("--palette-width", width);
    if (height !== undefined) height = clamp(height, panel.firstElementChild.offsetHeight + 2, innerHeight - 2 * margin);
    set("--palette-height", height);
  }

  function minimumHeight(panel) {
    return panel.firstElementChild.offsetHeight + (panel.dataset.panelLayout === "wide" ? 168 : 194);
  }

  function automaticPosition(panel, offset) {
    const {width, height} = current(panel);
    const atEdge = edgePanels.has(panel.id);
    return {
      x: clamp(atEdge ? margin + Math.min(offset, 3) * cascadeX
        : (innerWidth - width) / 2 - offset * cascadeX, margin, innerWidth - width - margin),
      y: clamp((innerHeight - height) / 2 + offset * cascadeY, margin, innerHeight - height - margin),
    };
  }

  function cascade(panel) {
    const {width, height} = current(panel);
    const peers = openPanels().filter(other => other !== panel && other.open);
    const boxes = peers.map(current);
    const initial = automaticPosition(panel, 0);
    if (!boxes.some(box => initial.x < box.x + box.width && initial.x + width > box.x
      && initial.y < box.y + box.height && initial.y + height > box.y)) return 0;

    // Keep earlier headers exposed when several palettes share the same area.
    let best = 1;
    let leastCovered = Infinity;
    const headers = peers.map(peer => current(peer.firstElementChild));
    for (let offset = 1; offset < palettes.size; offset++) {
      const {x, y} = automaticPosition(panel, offset);
      const covered = headers.reduce((sum, header) => {
        const w = Math.max(0, Math.min(header.x + header.width, x + width) - Math.max(header.x, x));
        const h = Math.max(0, Math.min(header.y + header.height, y + height) - Math.max(header.y, y));
        return sum + w * h;
      }, 0);
      if (!covered) return offset;
      if (covered < leastCovered) {
        best = offset;
        leastCovered = covered;
      }
    }
    return best;
  }

  function applyPlacement(panel) {
    const placement = placements.get(panel.id);
    const {pin, handles} = panel.paletteState;
    const pinned = isPinned(panel);
    pin.setAttribute("aria-pressed", String(pinned));
    pin.dataset.l10nTitle = pinned ? "panel.unlockTip" : "panel.lockTip";
    pin.title = text(pin.dataset.l10nTitle);
    for (const handle of handles) handle.disabled = pinned;
    setSize(panel, desktop.matches ? placement?.width : undefined, desktop.matches ? placement?.height : undefined);
    if (!panel.open || !desktop.matches) {
      panel.style.left = panel.style.top = "";
      panel.style.removeProperty("--palette-clipped-right");
      return;
    }
    if (placement) {
      const fits = placement.width <= innerWidth - 2 * margin && placement.height <= innerHeight - 2 * margin;
      setPosition(panel, placement.x, placement.y, fits);
      return;
    }
    panel.paletteState.offset ??= cascade(panel);
    const {x, y} = automaticPosition(panel, panel.paletteState.offset);
    setPosition(panel, x, y);
  }

  const panelResize = new ResizeObserver(entries => {
    for (const {target} of entries) {
      // Legacy placements have coordinates but no fixed size. Refit them
      // after opening a project or revealing controls that grow the card.
      if (target.open && desktop.matches && placements.get(target.id)?.width === undefined
        && !target.classList.contains("panel-dragging")) applyPlacement(target);
    }
  });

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
    persist();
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
      setSheetCollapsed(panel, false);
      panel.paletteState.offset = undefined;
      applyPlacement(panel);
    }
    layout();
  }

  function announce(panel, id) {
    const status = panel.paletteState.status;
    status.textContent = "";
    requestAnimationFrame(() => { status.textContent = text(id); });
  }

  function setSheetCollapsed(panel, collapsed) {
    const {peek} = panel.paletteState;
    panel.toggleAttribute("data-sheet-collapsed", collapsed);
    peek.setAttribute("aria-expanded", String(!collapsed));
    bindMessage(peek, collapsed ? "panel.resumeEditing" : "panel.showDrawing");
  }

  function resumeSheet(panel, {restoreFocus = false, restorePage = true} = {}) {
    if (!panel.hasAttribute("data-sheet-collapsed")) return;
    const {content, peek, editFocus, scroll, pageScroll} = panel.paletteState;
    setSheetCollapsed(panel, false);
    if (restorePage) window.scrollTo({top: pageScroll, behavior: "instant"});
    updateFloor();
    content.scrollTop = scroll;
    if (restoreFocus) {
      (editFocus?.getClientRects().length && !editFocus.disabled ? editFocus : peek).focus({preventScroll: true});
    }
  }

  function remember(panel) {
    placements.set(panel.id, {...current(panel), manual: true, pinned: false});
    applyPlacement(panel);
    persistPlacement(panel.id);
  }

  function restorePosition(panel) {
    placements.delete(panel.id);
    panel.paletteState.offset = undefined;
    applyPlacement(panel);
    persistPlacement(panel.id);
    persist();
    announce(panel, "panel.restored");
  }

  function move(panel, dx, dy) {
    const {x, y} = current(panel);
    setPosition(panel, x + dx, y + dy, true);
  }

  function resize(panel, origin, edge, dx, dy) {
    const width = clamp(origin.width, 340, innerWidth - 2 * margin);
    const height = Math.min(origin.height, innerHeight - 2 * margin);
    const left = clamp(origin.x, margin, innerWidth - width - margin);
    const top = clamp(origin.y, margin, innerHeight - height - margin);
    const right = left + width;
    const bottom = top + height;
    const west = edge.includes("w"), east = edge.includes("e");
    const north = edge.includes("n"), south = edge.includes("s");
    const nextWidth = west ? clamp(width - dx, 340, right - margin)
      : east ? clamp(width + dx, 340, innerWidth - left - margin) : width;
    setSize(panel, nextWidth, height);
    const minHeight = minimumHeight(panel);
    const nextHeight = north ? clamp(height - dy, minHeight, bottom - margin)
      : south ? clamp(height + dy, minHeight, innerHeight - top - margin) : height;
    setSize(panel, nextWidth, nextHeight);
    const actual = current(panel);
    setPosition(panel, west ? right - actual.width : left, north ? bottom - actual.height : top);
  }

  function stepFor(event) {
    return (event.shiftKey ? keyStepLarge : keyStep);
  }

  function addHandles(panel) {
    return edges.map(edge => {
      const handle = document.createElement("button");
      handle.type = "button";
      handle.className = "palette-resize";
      handle.dataset.edge = edge;
      const horizontalEdge = /[ew]/.test(edge);
      const verticalEdge = /[ns]/.test(edge);
      handle.setAttribute("aria-keyshortcuts", [
        ...(horizontalEdge ? ["ArrowLeft", "ArrowRight"] : []),
        ...(verticalEdge ? ["ArrowUp", "ArrowDown"] : []),
      ].join(" "));
      bindAriaLabel(handle, "panel.resize." + edge);
      handle.dataset.l10nTitle = "panel.resizeTip";
      handle.title = text("panel.resizeTip");
      panel.append(handle);
      handle.addEventListener("keydown", event => {
        const direction = arrows[event.key];
        if (!direction || handle.disabled || event.altKey || event.metaKey || event.ctrlKey) return;
        if ((direction[0] && !horizontalEdge) || (direction[1] && !verticalEdge)) return;
        event.preventDefault();
        resize(panel, current(panel), edge, ...direction.map(value => value * stepFor(event)));
        remember(panel);
        announce(panel, "panel.resized");
      });
      bindDrag(panel, handle, (origin, dx, dy) => resize(panel, origin, edge, dx, dy));
      return handle;
    });
  }

  function bindDrag(panel, handle, update, canStart = () => true) {
    let drag, suppressClick = false;
    handle.addEventListener("click", event => {
      if (!suppressClick || !event.detail) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    }, true);
    handle.addEventListener("pointerdown", event => {
      suppressClick = false;
      if (drag || !panel.open || !desktop.matches || event.button !== 0 || !canStart(event)) return;
      drag = {id: event.pointerId, x: event.clientX, y: event.clientY, origin: current(panel), started: false};
      handle.setPointerCapture(event.pointerId);
    });
    handle.addEventListener("pointermove", event => {
      if (drag?.id !== event.pointerId) return;
      const dx = event.clientX - drag.x, dy = event.clientY - drag.y;
      if (!drag.started && Math.hypot(dx, dy) < dragThreshold) return;
      drag.started = true;
      // An attempted drag of a locked header should not become a close click.
      if (isPinned(panel)) return;
      panel.classList.add("panel-dragging");
      update(drag.origin, dx, dy);
    });
    function finish(event, cancelled) {
      if (!drag || (event.type !== "keydown" && drag.id !== event.pointerId)) return;
      const {started} = drag;
      drag = undefined;
      panel.classList.remove("panel-dragging");
      if (!started) return;
      suppressClick = true;
      if (isPinned(panel)) return;
      if (cancelled) applyPlacement(panel);
      else remember(panel);
    }
    handle.addEventListener("pointerup", event => finish(event, false));
    handle.addEventListener("pointercancel", event => finish(event, true));
    handle.addEventListener("lostpointercapture", event => finish(event, true));
    handle.addEventListener("keydown", event => {
      if (event.key !== "Escape" || !drag?.started) return;
      event.preventDefault();
      finish(event, true);
    });
  }

  function register(panel, copy, caption = copy) {
    const summary = panel.querySelector(":scope > summary");
    const content = panel.querySelector(":scope > .section-content");
    const tools = document.createElement("div");
    tools.className = "panel-tools";
    const peek = document.createElement("button");
    peek.type = "button";
    peek.className = "palette-peek";
    content.id = panel.id + "-content";
    peek.setAttribute("aria-controls", content.id);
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
    tools.append(switcher, peek);
    // The switcher belongs to the palette chrome, not its scrollable content: opening a second
    // palette must not insert a row above the user's scroll anchor.
    content.before(tools);
    content.append(status);
    const pin = document.createElement("button");
    pin.type = "button";
    pin.className = "palette-pin";
    bindAriaLabel(pin, "panel.pin");
    summary.after(pin);
    const handles = addHandles(panel);
    panel.paletteState = {status, switcher, select, copy, pin, handles, peek, content, scroll: 0};
    setSheetCollapsed(panel, false);
    peek.addEventListener("click", () => {
      if (panel.hasAttribute("data-sheet-collapsed")) {
        resumeSheet(panel, {restoreFocus: true});
        return;
      }
      panel.paletteState.scroll = content.scrollTop;
      panel.paletteState.pageScroll = window.scrollY;
      setSheetCollapsed(panel, true);
      peek.focus({preventScroll: true});
      drawing.scrollIntoView({block: "start", behavior: "instant"});
      updateFloor();
    });
    pin.addEventListener("click", () => {
      const placement = placements.get(panel.id);
      if (placement?.pinned) {
        if (placement.manual) placement.pinned = false;
        else placements.delete(panel.id);
      } else {
        placements.set(panel.id, {...current(panel), pinned: true, manual: placement?.manual === true});
      }
      applyPlacement(panel);
      persistPlacement(panel.id);
      if (pin.matches(":focus-visible") || !tip.hidden) showTip(pin, pin.dataset.l10nTitle);
    });
    content.addEventListener("scroll", () => {
      // Native details may reset its hidden content's scrollTop before the open observer runs.
      if (panel.open && !panel.hasAttribute("data-sheet-collapsed")) panel.paletteState.scroll = content.scrollTop;
    });
    content.addEventListener("focusin", event => { panel.paletteState.editFocus = event.target; });
    summary.setAttribute("aria-keyshortcuts", "Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Alt+Home");
    bindAriaLabel(summary, copy);
    applyPlacement(panel);
    panelResize.observe(panel);
    palettes.set(panel.id, panel);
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
      if (panel.hasAttribute("data-sheet-collapsed")) resumeSheet(panel, {restoreFocus: true});
      else summary.focus();
    });
    slot.append(slotButton);

    // Alt+arrows on the header move the palette; Alt+Home restores it.
    summary.addEventListener("keydown", (event) => {
      if (!event.altKey || !panel.open || !desktop.matches) return;
      if (event.key === "Home") {
        event.preventDefault();
        restorePosition(panel);
      } else if (arrows[event.key]) {
        event.preventDefault();
        if (isPinned(panel)) return;
        move(panel, ...arrows[event.key].map(value => value * stepFor(event)));
        remember(panel);
        announce(panel, "panel.moved");
      }
    });

    panel.addEventListener("pointerdown", () => front(panel), true);
    panel.addEventListener("focusin", () => front(panel));

    const inGrip = (event) => panel.open && desktop.matches && event.detail > 0
      && event.clientX < summary.getBoundingClientRect().left + gripZone;
    summary.addEventListener("click", (event) => {
      if (inGrip(event)) event.preventDefault();
    });
    summary.addEventListener("dblclick", (event) => { if (inGrip(event)) restorePosition(panel); });
    bindDrag(panel, summary, ({x, y}, dx, dy) => setPosition(panel, x + dx, y + dy, true), (event) => {
      const right = Math.min(summary.getBoundingClientRect().right, innerWidth - margin);
      return event.clientX <= right - 48;
    });

    for (const trigger of [summary, slotButton, pin]) {
      const show = () => showTip(trigger, trigger === pin ? pin.dataset.l10nTitle : copy);
      trigger.addEventListener("focus", () => { if (trigger.matches(":focus-visible")) show(); });
      trigger.addEventListener("blur", hideTip);
      trigger.addEventListener("pointerenter", () => {
        clearTimeout(tipTimer);
        tipTimer = setTimeout(show, 500);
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
    back.focus({preventScroll: true});
  }

  function show(id) {
    const panel = palettes.get(id);
    if (!panel) return;
    if (!panel.open) panel.open = true;
    front(panel);
    resumeSheet(panel);
  }

  const refit = () => {
    updateFloor();
    for (const panel of palettes.values()) {
      if (desktop.matches) resumeSheet(panel, {restorePage: false});
      applyPlacement(panel);
    }
  };
  window.addEventListener("resize", refit);
  function resetLayout() {
    placements.clear();
    for (const panel of palettes.values()) {
      panel.paletteState.offset = undefined;
      if (panel.open) continue;
      applyPlacement(panel);
    }
    // Rebuild the open positions in their original stacking order.
    const open = openPanels();
    stack = [];
    for (const panel of open) {
      stack.push(panel.id);
      applyPlacement(panel);
    }
    writeStorage("localStorage", layoutKey, {panels: {}});
    persist();
    if (open.length) announce(open.at(-1), "panel.layoutRestored");
  }

  // Restore the tab's open set separately from the browser's saved manual layouts.
  function restore() {
    restoring = true;
    const open = Array.isArray(session.open) ? session.open : [];
    for (const id of new Set(open)) {
      const panel = palettes.get(id);
      if (!panel) continue;
      const offset = Object.hasOwn(session.offsets ?? {}, id) ? session.offsets[id] : undefined;
      if (Number.isInteger(offset) && offset >= 0 && offset < palettes.size) panel.paletteState.offset = offset;
      panel.open = true;
      onOpenChange(panel);
    }
    restoring = false;
    if (!saved.panels && placements.size) {
      writeStorage("localStorage", layoutKey, {panels: Object.fromEntries(placements)});
    }
    persist();
    updateFloor();
  }

  return {register, show, close, restore, resetLayout};
}
