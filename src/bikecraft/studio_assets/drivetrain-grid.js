import {bindAriaLabel, bindMessage, decimal, text} from "./i18n.js";
import {
  MAX_TEETH, MIN_TEETH, PARTS, addElement, applyPreset, moveElement, nearestFree, removeElement, selectElement,
} from "./drivetrain-grid-model.js";

// Two fixed rulers, one cell per whole tooth count. The scale is a constant, so
// it never depends on which parts are placed; the track scrolls when the
// viewport is narrower than the ruler.
export const CELL = 24;
const PAD = 12;
const DRAG_START = 5;
const REMOVE_DISTANCE = 56;
const EDGE = 40;

const kinds = {
  chainrings: {name: "ring", placeholder: 50, home: 38},
  cassette: {name: "cog", placeholder: 11, home: 9},
};

function element(tag, className, attributes = {}) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  return node;
}

function message(node, id, values) {
  bindMessage(node, id, values);
  return node;
}

const cellLeft = (teeth) => PAD + (teeth - MIN_TEETH) * CELL;

export function bindDrivetrainGrid({root, commit, advanced}) {
  const $ = (selector) => root.querySelector(selector);
  const body = $("[data-drive-body]");
  const status = $("[data-drive-status]");
  const ratio = $("[data-drive-ratio]");
  const ghost = element("div", "drive-ghost", {"aria-hidden": "true"});
  ghost.hidden = true;
  root.append(ghost);
  root.style.setProperty("--drive-cell", CELL + "px");
  root.style.setProperty("--drive-pad", PAD + "px");

  let current;
  let selectedGear;
  let currentDocument;
  let ready = false;
  let busy = false;
  let gesture;
  let suppressClick = false;
  let placing;
  let pendingFocus;
  const cleared = {chainrings: false, cassette: false};
  const bars = {};

  function announce(id, values, alert = false) {
    status.setAttribute("role", alert ? "alert" : "status");
    bindMessage(status, id, values);
  }

  function rowsOf(key) {
    return cleared[key] ? [] : current?.[key] ?? [];
  }

  function selectedOf(key) {
    return cleared[key] ? -1 : current?.[PARTS[key].selection] ?? -1;
  }

  function teethAt(track, clientX) {
    const box = track.getBoundingClientRect();
    const cell = Math.floor((clientX - box.left + track.scrollLeft - PAD) / CELL);
    return Math.min(MAX_TEETH, Math.max(MIN_TEETH, MIN_TEETH + cell));
  }

  function reveal(bar, teeth) {
    const left = cellLeft(teeth);
    const view = bar.track;
    if (left - CELL < view.scrollLeft) view.scrollLeft = Math.max(0, left - CELL * 2);
    else if (left + 2 * CELL > view.scrollLeft + view.clientWidth) view.scrollLeft = left + 3 * CELL - view.clientWidth;
  }

  function showCursor(bar, teeth, state) {
    if (teeth === null) { bar.cursor.hidden = true; return; }
    bar.cursor.hidden = false;
    bar.cursor.style.left = cellLeft(teeth) + "px";
    bar.cursor.dataset.state = state;
    bar.cursorValue.textContent = String(teeth);
  }

  function refuse(error, key) {
    const info = kinds[key];
    if (error.code === "occupied") announce("driveGrid.occupied", {count: error.teeth}, true);
    else if (error.code === "limit") announce(`driveGrid.${info.name}.limit`, {max: error.limit}, true);
    else if (error.code === "minimum") announce(`driveGrid.${info.name}.minimum`, {}, true);
    else if (error.code === "noSpace") announce("quickDrive.noSpace", {}, true);
    else if (error.code === "range") announce("driveGrid.range", {min: MIN_TEETH, max: MAX_TEETH}, true);
    else throw error;
  }

  // One gesture produces one `assembly.drivetrain` edit, so undo and redo move
  // exactly one gesture at a time and a refusal leaves the document untouched.
  async function run(key, build, {focusTeeth, success} = {}) {
    if (!ready || busy || !current) return false;
    let changes;
    try {
      changes = build();
    } catch (error) {
      refuse(error, key);
      return false;
    }
    if (!changes) { success?.(); return false; }
    const origin = document.activeElement;
    const bar = bars[key];
    const fromChip = bar.chips.contains(origin) || bar.installed.contains(origin);
    const installed = bar.installed.contains(origin) || !bar.track.clientWidth;
    busy = true;
    sync();
    if (origin === bar.edit) {
      pendingFocus = {key, node:origin};
    } else if (focusTeeth !== undefined) {
      pendingFocus = {key, teeth: focusTeeth, installed};
    } else if (fromChip) {
      const rows = changes[key] ?? current[key];
      pendingFocus = {key, teeth: rows[changes[PARTS[key].selection] ?? current[PARTS[key].selection]]?.teeth, installed};
    } else if (origin && origin !== document.body && root.contains(origin)) {
      pendingFocus = {key, node: origin};
    } else {
      pendingFocus = undefined;
    }
    const done = await commit(changes);
    busy = false;
    if (done) {
      cleared[key] = false;
      success?.();
    } else {
      announce("quickDrive.failed", {}, true);
    }
    sync();
    return done;
  }

  const add = (key, teeth) => run(key, () => addElement(current, key, teeth, {cleared: cleared[key]}), {
    focusTeeth: teeth,
    success: () => announce(`driveGrid.${kinds[key].name}.added`, {count: teeth}),
  });

  function move(key, index, teeth) {
    const row = current[key][index];
    return run(key, () => moveElement(current, key, index, teeth), {
      focusTeeth: teeth,
      success: () => announce(`driveGrid.${kinds[key].name}.moved`, {from: row.teeth, count: teeth}),
    });
  }

  function remove(key, index) {
    const row = current[key][index];
    const neighbours = current[key].filter((_, other) => other !== index);
    return run(key, () => removeElement(current, key, index), {
      focusTeeth: neighbours.length ? undefined : row.teeth,
      success: () => announce(`driveGrid.${kinds[key].name}.removed`, {count: row.teeth}),
    });
  }

  function choose(key, index) {
    return run(key, () => selectElement(current, key, index), {
      success: () => announce(`driveGrid.${kinds[key].name}.selected`, {count: current[key][index].teeth}),
    });
  }

  function preset(key, definition) {
    return run(key, () => applyPreset(current, key, definition.teeth, {cleared: cleared[key]}), {
      success: () => announce("driveGrid.presetApplied", {preset: text(`driveGrid.${kinds[key].name}.preset.${definition.id}`)}),
    });
  }

  function targetFor(bar, event, mode) {
    const box = bar.track.getBoundingClientRect();
    const outside = event.clientY < box.top - REMOVE_DISTANCE || event.clientY > box.bottom + REMOVE_DISTANCE;
    const near = event.clientY >= box.top - REMOVE_DISTANCE && event.clientY <= box.bottom + REMOVE_DISTANCE &&
      event.clientX >= box.left - CELL && event.clientX <= box.right + CELL;
    if (mode === "move" && outside) return {remove: true};
    if (!near) return {teeth: null};
    return {teeth: teethAt(bar.track, Math.min(box.right - 1, Math.max(box.left + 1, event.clientX)))};
  }

  function paintGesture(event) {
    const {key, mode, bar} = gesture;
    const rows = current[key];
    const target = targetFor(bar, event, mode);
    gesture.remove = Boolean(target.remove);
    gesture.teeth = target.teeth ?? null;
    ghost.style.transform = `translate(${event.clientX}px, ${event.clientY - 44}px)`;
    ghost.dataset.state = gesture.remove ? "remove" : "move";
    ghost.textContent = gesture.remove ? text("driveGrid.dropRemove") : String(gesture.teeth ?? gesture.label);
    if (gesture.remove || gesture.teeth === null) {
      showCursor(bar, null);
    } else {
      const taken = rows.some((row, index) => row.teeth === gesture.teeth && !(mode === "move" && index === gesture.index));
      showCursor(bar, gesture.teeth, taken ? "occupied" : "free");
      gesture.state = taken ? "occupied" : "free";
    }
  }

  function autoscroll() {
    if (!gesture?.active) return;
    const box = gesture.bar.track.getBoundingClientRect();
    let speed = 0;
    if (gesture.x < box.left + EDGE) speed = -Math.ceil((box.left + EDGE - gesture.x) / 4);
    else if (gesture.x > box.right - EDGE) speed = Math.ceil((gesture.x - (box.right - EDGE)) / 4);
    if (speed) {
      gesture.bar.track.scrollLeft += speed;
      paintGesture({clientX: gesture.x, clientY: gesture.y});
    }
    gesture.frame = requestAnimationFrame(autoscroll);
  }

  function endGesture() {
    if (!gesture) return;
    cancelAnimationFrame(gesture.frame);
    try { gesture.node.releasePointerCapture?.(gesture.pointerId); } catch { /* Capture already released. */ }
    showCursor(gesture.bar, null);
    ghost.hidden = true;
    root.classList.remove("dragging");
    gesture = undefined;
  }

  function beginGesture(event, key, mode, index, node, label) {
    if (!ready || busy || !current || gesture || (event.pointerType === "mouse" && event.button !== 0)) return;
    gesture = {key, mode, index, node, label, bar: bars[key], pointerId: event.pointerId, startX: event.clientX,
      startY: event.clientY, x: event.clientX, y: event.clientY, active: false, teeth: null, remove: false};
    node.setPointerCapture?.(event.pointerId);
  }

  function moveGesture(event) {
    if (!gesture || event.pointerId !== gesture.pointerId) return;
    gesture.x = event.clientX;
    gesture.y = event.clientY;
    if (!gesture.active) {
      if (Math.hypot(event.clientX - gesture.startX, event.clientY - gesture.startY) < DRAG_START) return;
      gesture.active = true;
      ghost.hidden = false;
      root.classList.add("dragging");
      gesture.frame = requestAnimationFrame(autoscroll);
    }
    event.preventDefault();
    paintGesture(event);
  }

  function releaseGesture(event) {
    if (!gesture || event.pointerId !== gesture.pointerId) return;
    const done = gesture;
    const dragged = done.active;
    endGesture();
    if (!dragged) return;
    suppressClick = true;
    setTimeout(() => { suppressClick = false; }, 0);
    if (done.remove) remove(done.key, done.index);
    else if (done.teeth === null) announce("driveGrid.cancelled");
    else if (done.mode === "add") add(done.key, done.teeth);
    else move(done.key, done.index, done.teeth);
  }

  function cancelGesture(event) {
    if (gesture && event.pointerId === gesture.pointerId) endGesture();
  }

  function chipKey(key, index, event) {
    const row = current[key][index];
    const step = event.shiftKey ? 5 : 1;
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") move(key, index, Math.max(MIN_TEETH, row.teeth - step));
    else if (event.key === "ArrowRight" || event.key === "ArrowUp") move(key, index, Math.min(MAX_TEETH, row.teeth + step));
    else if (event.key === "Delete" || event.key === "Backspace") remove(key, index);
    else return;
    event.preventDefault();
  }

  function renderChips(key) {
    const bar = bars[key];
    const info = kinds[key];
    const rows = rowsOf(key);
    const selected = selectedOf(key);
    const signature = JSON.stringify([rows.map((row) => row.teeth), selected]);
    if (bar.signature === signature) return;
    bar.signature = signature;
    const lanes = new Map();
    const items = rows.map((row, index) => ({row, index})).sort((a, b) => a.row.teeth - b.row.teeth);
    const makeChip = (row, index, className) => {
      const chip = element("button", className, {type:"button", "data-teeth":row.teeth, "data-index":index});
      chip.setAttribute("aria-pressed", String(index === selected));
      chip.textContent = String(row.teeth);
      bindAriaLabel(chip, `driveGrid.${info.name}.chip`, {count:row.teeth});
      chip.addEventListener("click", () => { if (!suppressClick) choose(key, index); });
      chip.addEventListener("keydown", (event) => chipKey(key, index, event));
      return chip;
    };
    const chips = items.map(({row, index}) => {
      const lane = lanes.get(row.teeth) ?? 0;
      lanes.set(row.teeth, lane + 1);
      const chip = makeChip(row, index, "drive-chip");
      chip.style.left = cellLeft(row.teeth) + "px";
      chip.style.setProperty("--lane", lane);
      chip.setAttribute("aria-describedby", bar.hintId);
      chip.addEventListener("pointerdown", (event) => beginGesture(event, key, "move", index, chip, row.teeth));
      chip.addEventListener("pointermove", moveGesture);
      chip.addEventListener("pointerup", releaseGesture);
      chip.addEventListener("pointercancel", cancelGesture);
      return chip;
    });
    bar.chips.replaceChildren(...chips);
    const max = items.at(-1)?.row.teeth ?? 1;
    bar.installed.replaceChildren(...items.map(({row, index}) => {
      const chip = makeChip(row, index, "drive-installed-part");
      const outline = element("span", "drive-installed-outline", {"aria-hidden":"true"});
      outline.style.setProperty("--drive-diameter", (16 + 18 * row.teeth / max) + "px");
      chip.prepend(outline);
      return chip;
    }));
    bar.section.style.setProperty("--drive-part-count", Math.max(rows.length, 1));
  }

  function describe(key) {
    const bar = bars[key];
    const rows = rowsOf(key);
    const sorted = [...rows].sort((a, b) => PARTS[key].order(a, b));
    if (key === "chainrings") {
      bindMessage(bar.count, rows.length ? "driveGrid.ring.count" : "driveGrid.ring.empty",
        {count: rows.length, teeth: sorted.map((row) => row.teeth).join("/")});
    } else {
      const teeth = sorted.map((row) => row.teeth);
      bindMessage(bar.count, rows.length ? "driveGrid.cog.count" : "driveGrid.cog.empty",
        {count: rows.length, first: teeth[0], last: teeth.at(-1)});
    }
  }

  // Parts outside the visible stretch stay reachable: indicators name the nearest one on each side.
  function updateNav(key) {
    const bar = bars[key];
    const view = bar.track;
    if (!view.clientWidth) return;
    const left = [];
    const right = [];
    for (const row of rowsOf(key)) {
      const x = cellLeft(row.teeth);
      if (x + CELL <= view.scrollLeft + 1) left.push(row.teeth);
      else if (x >= view.scrollLeft + view.clientWidth - 1) right.push(row.teeth);
    }
    left.sort((a, b) => b - a);
    right.sort((a, b) => a - b);
    for (const [node, teeth, side] of [[bar.jumpLeft, left[0], "Left"], [bar.jumpRight, right[0], "Right"]]) {
      node.hidden = teeth === undefined;
      if (teeth === undefined) continue;
      node.dataset.teeth = teeth;
      node.textContent = side === "Left" ? `◀ ${teeth}` : `${teeth} ▶`;
      bindAriaLabel(node, `driveGrid.off${side}`, {count: teeth});
    }
    for (const [button, atEnd, reason] of [
      [bar.scrollLeftButton, view.scrollLeft <= 0, "mounted.gridStart"],
      [bar.scrollRightButton, view.scrollLeft + view.clientWidth >= view.scrollWidth - 1, "mounted.gridEnd"],
    ]) {
      button.disabled = atEnd;
      if (atEnd) {
        button.dataset.l10nTitle = reason;
        button.title = text(reason);
      } else {
        delete button.dataset.l10nTitle;
        button.removeAttribute("title");
      }
    }
  }

  // A newly mounted or reopened drivetrain starts with its own parts in view.
  // The scale itself never changes; only the scroll position does.
  function ensureSomeVisible(bar, rows) {
    const view = bar.track;
    if (!rows.length || !view.clientWidth) return;
    const seen = rows.some((row) => cellLeft(row.teeth) + CELL > view.scrollLeft && cellLeft(row.teeth) < view.scrollLeft + view.clientWidth);
    if (!seen) view.scrollLeft = Math.max(0, cellLeft(Math.min(...rows.map((row) => row.teeth))) - CELL * 2);
  }

  function rememberFocus(node) {
    for (const [key, bar] of Object.entries(bars)) {
      const installed = bar.installed.contains(node);
      if (installed || bar.chips.contains(node)) pendingFocus = {key, teeth:Number(node.dataset.teeth), installed};
    }
  }

  function restoreFocus() {
    if (!pendingFocus || !ready || busy) return;
    const {key, teeth, node, installed} = pendingFocus;
    const bar = bars[key];
    pendingFocus = undefined;
    let target = node && node.isConnected && !node.disabled ? node : undefined;
    if (!target && teeth !== undefined) {
      // The part may be gone (an undone move): fall back to the nearest remaining one on the same bar.
      const all = [...(installed ? bar.installed : bar.chips).children];
      target = all.find((chip) => Number(chip.dataset.teeth) === teeth) ??
        all.sort((a, b) => Math.abs(a.dataset.teeth - teeth) - Math.abs(b.dataset.teeth - teeth))[0];
    }
    target ??= bar.chips.querySelector("[aria-pressed='true']") ?? bar.source;
    if (!installed && target.dataset?.teeth) reveal(bar, Number(target.dataset.teeth));
    target.focus({preventScroll: true});
  }

  function sync() {
    const present = Boolean(current);
    body.hidden = !present;
    $("[data-drive-more]").disabled = !ready;
    if (!present) {
      if (ready) pendingFocus = undefined;
      return;
    }
    const locked = !ready || busy;
    for (const [key, bar] of Object.entries(bars)) {
      const info = kinds[key];
      const rows = rowsOf(key);
      const index = selectedOf(key);
      renderChips(key);
      ensureSomeVisible(bar, rows);
      updateNav(key);
      describe(key);
      bar.source.disabled = locked || rows.length >= PARTS[key].limit;
      bar.less.disabled = bar.more.disabled = bar.remove.disabled = locked || index < 0;
      bar.remove.disabled ||= rows.length <= 1;
      bar.edit.disabled = locked || index < 0;
      if (document.activeElement !== bar.edit) bar.edit.value = rows[index]?.teeth ?? "";
      bar.limit.hidden = rows.length !== PARTS[key].limit;
      bar.minimum.hidden = rows.length !== 1;
      bar.source.setAttribute("aria-describedby", bar.limit.hidden ? bar.sourceHelp.id : bar.limit.id);
      bar.remove.setAttribute("aria-describedby", bar.minimum.hidden ? bar.hintId : bar.minimum.id);
      bar.reset.hidden = cleared[key];
      bar.reset.disabled = locked;
      bar.undoReset.hidden = !cleared[key];
      bar.undoReset.disabled = locked;
      bar.clearedNote.hidden = !cleared[key];
      for (const button of bar.presets) button.disabled = locked;
      if (index >= 0) {
        const selectedRow = rows[index];
        const labels = {count: selectedRow.teeth};
        bindAriaLabel(bar.less, `driveGrid.${info.name}.less`, labels);
        bindAriaLabel(bar.more, `driveGrid.${info.name}.more`, labels);
        bindAriaLabel(bar.remove, `driveGrid.${info.name}.removeSelected`, labels);
      }
    }
    restoreFocus();
    const ring = current.chainrings[current.selected_chainring];
    const cog = current.cassette[current.selected_cog];
    ratio.hidden = cleared.chainrings || cleared.cassette || !ring || !cog;
    if (!ratio.hidden) {
      if (current.catalog?.internal_drive || current.hub_drive || current.crank_drive) {
        bindMessage(ratio, null);
        ratio.textContent = text("drive.ratio") + " · " + (selectedGear ? decimal(selectedGear.ratio, 2) : "—");
      } else {
        bindMessage(ratio, "quickDrive.ratio", () => ({
          front: ring.teeth, rear: cog.teeth, ratio: decimal(selectedGear?.ratio ?? ring.teeth / cog.teeth, 2),
        }));
      }
    }
    root.toggleAttribute("aria-busy", busy);
  }

  function openPlacing(key) {
    if (!ready || busy || !current) return;
    closePlacing(false);
    const bar = bars[key];
    placing = key;
    bar.form.hidden = false;
    bar.input.value = String(nearestFree(rowsOf(key), kinds[key].placeholder));
    paintPlacing();
    reveal(bar, Number(bar.input.value));
    bar.input.focus();
    bar.input.select();
  }

  function closePlacing(focusSource) {
    if (!placing) return;
    const bar = bars[placing];
    bar.form.hidden = true;
    showCursor(bar, null);
    placing = undefined;
    if (focusSource) bar.source.focus();
  }

  function paintPlacing() {
    if (!placing) return;
    const bar = bars[placing];
    const teeth = Number(bar.input.value);
    const valid = Number.isInteger(teeth) && teeth >= MIN_TEETH && teeth <= MAX_TEETH;
    const taken = valid && rowsOf(placing).some((row) => row.teeth === teeth);
    showCursor(bar, valid ? teeth : null, taken ? "occupied" : "free");
    bar.input.setAttribute("aria-invalid", String(!valid || taken));
    if (!valid) bindMessage(bar.formState, "driveGrid.range", {min: MIN_TEETH, max: MAX_TEETH});
    else bindMessage(bar.formState, taken ? "driveGrid.occupied" : "driveGrid.free", {count: teeth});
    if (valid) reveal(bar, teeth);
  }

  async function placeAt(teeth) {
    const key = placing;
    if (!key) return;
    const done = await add(key, teeth);
    if (done) closePlacing(false);
  }

  function createBar(key) {
    const info = kinds[key];
    const id = `drive-${info.name}`;
    const section = element("section", "drive-bar", {"data-drive-bar": key, "aria-labelledby": `${id}-title`});
    const heading = element("div", "drive-bar-heading");
    const title = message(element("h3", "", {id: `${id}-title`}), `driveGrid.${info.name}.title`);
    const count = element("p", "drive-count");
    heading.append(title, count);
    const edit = element("input", "drive-edit-teeth", {type:"number", min:MIN_TEETH, max:MAX_TEETH, step:1,
      inputmode:"numeric", form:"drive-placement"});
    bindAriaLabel(edit, `driveWizard.edit.${info.name}`);
    edit.addEventListener("input", event => event.stopPropagation());
    const editLabel = element("label", "drive-edit-label");
    editLabel.append(message(element("span"), "drive.teeth"), edit);
    const installed = element("div", "drive-installed", {role:"group", "aria-labelledby":title.id});

    const tools = element("div", "drive-tools");
    const source = element("button", "drive-source", {type: "button", "aria-describedby": `${id}-source-help`});
    source.append(element("span", "drive-grip", {"aria-hidden": "true"}), message(element("span"), `driveGrid.${info.name}.source`));
    const sourceHelp = message(element("span", "visually-hidden", {id: `${id}-source-help`}), `driveGrid.${info.name}.sourceHelp`);
    const selected = element("div", "drive-selected", {role: "group"});
    bindAriaLabel(selected, `driveGrid.${info.name}.selectedGroup`);
    selected.append(message(element("span", "drive-selected-title", {"aria-hidden": "true"}), `driveGrid.${info.name}.selectedGroup`));
    const less = element("button", "drive-step", {type: "button"});
    less.textContent = "−";
    const more = element("button", "drive-step", {type: "button"});
    more.textContent = "+";
    const removeButton = message(element("button", "", {type: "button"}), "driveGrid.remove");
    selected.append(less, more, removeButton);
    for (const button of [less, more]) button.setAttribute("aria-describedby", `${id}-hint`);
    const reset = message(element("button", "", {type: "button"}), `driveGrid.${info.name}.reset`);
    const undoReset = message(element("button", "", {type: "button", hidden: ""}), "driveGrid.undoReset");
    const limit = bindHint("limit", {max:PARTS[key].limit});
    const minimum = bindHint("minimum");

    tools.append(selected, minimum, reset, undoReset);

    function bindHint(suffix, values) {
      const hint = element("small", "drive-hint", {id:id + "-" + suffix, hidden:""});
      bindMessage(hint, "driveGrid." + info.name + "." + suffix, values);
      return hint;
    }

    const track = element("div", "drive-track", {tabindex: "0", role: "group"});
    bindAriaLabel(track, `driveGrid.${info.name}.grid`, {min: MIN_TEETH, max: MAX_TEETH});
    const ruler = element("div", "drive-ruler");
    ruler.style.width = PAD * 2 + (MAX_TEETH - MIN_TEETH + 1) * CELL + "px";
    const chips = element("div", "drive-chips");
    const labels = element("div", "drive-labels", {"aria-hidden": "true"});
    for (let teeth = MIN_TEETH; teeth <= MAX_TEETH; teeth++) {
      if (teeth % 5 && teeth !== MIN_TEETH) continue;
      const label = element("span");
      label.style.left = cellLeft(teeth) + "px";
      label.textContent = String(teeth);
      labels.append(label);
    }
    const cursor = element("div", "drive-cursor", {"aria-hidden": "true", hidden: ""});
    const cursorValue = element("span");
    cursor.append(cursorValue);
    ruler.append(labels, chips, cursor);
    track.append(ruler);

    const nav = element("div", "drive-nav");
    const scrollLeftButton = element("button", "drive-scroll", {type: "button"});
    scrollLeftButton.textContent = "‹";
    bindAriaLabel(scrollLeftButton, "driveGrid.scrollLeft");
    const scrollRightButton = element("button", "drive-scroll", {type: "button"});
    scrollRightButton.textContent = "›";
    bindAriaLabel(scrollRightButton, "driveGrid.scrollRight");
    const jumpLeft = element("button", "drive-jump", {type: "button", hidden: ""});
    const jumpRight = element("button", "drive-jump", {type: "button", hidden: ""});
    const near = element("div", "drive-nav-side");
    near.append(scrollLeftButton, jumpLeft);
    const far = element("div", "drive-nav-side");
    far.append(jumpRight, scrollRightButton);
    nav.append(near, far);
    const scrollHelp = message(element("p", "drive-hint"), "driveGrid.scrollHelp");

    const hintId = `${id}-hint`;
    const hint = message(element("p", "drive-hint", {id: hintId}), `driveGrid.${info.name}.hint`);
    const clearedNote = message(element("p", "drive-cleared", {hidden: ""}), `driveGrid.${info.name}.clearedNote`);

    const form = element("div", "drive-place", {hidden: ""});
    const label = element("label");
    label.append(message(element("span"), `driveGrid.${info.name}.placeLabel`));
    const input = element("input", "", {type: "number", min: MIN_TEETH, max: MAX_TEETH, step: 1, inputmode: "numeric", form: "drive-placement", required: ""});
    label.append(input);
    const place = message(element("button", "", {type: "button"}), "driveGrid.place");
    const cancel = message(element("button", "", {type: "button"}), "driveGrid.cancel");
    const formState = element("p", "drive-form-state", {role: "status"});
    form.append(label, place, cancel, formState);

    const presetGroup = element("div", "drive-presets", {role: "group"});
    bindAriaLabel(presetGroup, `driveGrid.${info.name}.presets`);
    const presets = PARTS[key].presets.map((definition) => {
      const button = message(element("button", "", {type: "button", "data-preset": definition.id}),
        `driveGrid.${info.name}.preset.${definition.id}`);
      button.addEventListener("click", () => preset(key, definition));
      return button;
    });
    presetGroup.append(message(element("span", "drive-presets-title"), `driveGrid.${info.name}.presetsTitle`), ...presets);

    const options = element("details", "advanced-controls");
    options.append(message(element("summary"), "driveWizard.ruler"), source, sourceHelp, limit, track, nav,
      form, clearedNote, tools, presetGroup, hint, scrollHelp);
    section.append(heading, installed, editLabel, options);
    options.addEventListener("toggle", () => {
      if (!options.open && gesture?.bar === bars[key]) endGesture();
      if (options.open && current) {
        ensureSomeVisible(bars[key], rowsOf(key));
        updateNav(key);
      }
    });
    const editSelected = async () => {
      const index = selectedOf(key);
      if (index >= 0) await move(key, index, edit.valueAsNumber);
      edit.value = rowsOf(key)[selectedOf(key)]?.teeth ?? "";
      if (document.activeElement === document.body) edit.focus();
    };
    edit.addEventListener("change", editSelected);
    edit.addEventListener("keydown", event => {
      if (event.key === "Enter") {
        event.preventDefault();
        editSelected();
      }
    });

    source.addEventListener("pointerdown", (event) => beginGesture(event, key, "add", -1, source, text(`driveGrid.${info.name}.source`)));
    source.addEventListener("pointermove", moveGesture);
    source.addEventListener("pointerup", releaseGesture);
    source.addEventListener("pointercancel", cancelGesture);
    source.addEventListener("click", () => { if (!suppressClick) openPlacing(key); });
    for (const [button, delta] of [[less, -1], [more, 1]]) {
      button.addEventListener("click", () => {
        const index = selectedOf(key);
        const row = current?.[key][index];
        if (row) move(key, index, Math.min(MAX_TEETH, Math.max(MIN_TEETH, row.teeth + delta)));
      });
    }
    removeButton.addEventListener("click", () => { if (selectedOf(key) >= 0) remove(key, selectedOf(key)); });
    reset.addEventListener("click", () => {
      cleared[key] = true;
      closePlacing(false);
      track.scrollLeft = cellLeft(info.home) - CELL;
      announce(`driveGrid.${info.name}.cleared`);
      sync();
      source.focus();
    });
    undoReset.addEventListener("click", () => {
      cleared[key] = false;
      announce("driveGrid.clearedUndone");
      sync();
      reset.focus();
    });
    input.addEventListener("input", paintPlacing);
    cancel.addEventListener("click", () => closePlacing(true));
    form.addEventListener("keydown", (event) => { if (event.key === "Escape") { event.stopPropagation(); closePlacing(true); } });
    input.addEventListener("keydown", event => {
      if (event.key === "Enter") {
        event.preventDefault();
        place.click();
      }
    });
    place.addEventListener("click", () => {
      const teeth = Number(input.value);
      if (!Number.isInteger(teeth) || teeth < MIN_TEETH || teeth > MAX_TEETH) {
        announce("driveGrid.range", {min: MIN_TEETH, max: MAX_TEETH}, true);
        input.focus();
        return;
      }
      placeAt(teeth);
    });
    ruler.addEventListener("click", (event) => {
      if (placing !== key || event.target.closest(".drive-chip") || suppressClick) return;
      const teeth = teethAt(track, event.clientX);
      input.value = String(teeth);
      paintPlacing();
      placeAt(teeth);
    });
    track.scrollLeft = cellLeft(info.home) - CELL;
    let navFrame;
    track.addEventListener("scroll", () => {
      cancelAnimationFrame(navFrame);
      navFrame = requestAnimationFrame(() => current && updateNav(key));
    });
    scrollLeftButton.addEventListener("click", () => track.scrollBy({left: -track.clientWidth * 0.7}));
    scrollRightButton.addEventListener("click", () => track.scrollBy({left: track.clientWidth * 0.7}));
    for (const jump of [jumpLeft, jumpRight]) {
      jump.addEventListener("click", () => track.scrollTo({left: Math.max(0, cellLeft(Number(jump.dataset.teeth)) - track.clientWidth / 2)}));
    }
    bars[key] = {jumpLeft, jumpRight, scrollLeftButton, scrollRightButton, section, track, chips, installed, cursor, cursorValue, count, edit, source, sourceHelp, limit, minimum, less, more, remove: removeButton, reset, undoReset,
      clearedNote, form, input, formState, presets, hintId};
    return section;
  }

  $("[data-drive-bars]").replaceChildren(createBar("chainrings"), createBar("cassette"));
  $("[data-drive-more]").addEventListener("click", advanced);
  const resize = new ResizeObserver(() => {
    if (current) for (const [key, bar] of Object.entries(bars)) {
      ensureSomeVisible(bar, rowsOf(key));
      updateNav(key);
    }
  });
  for (const bar of Object.values(bars)) resize.observe(bar.track);

  return {
    rememberFocus,
    render(next, gear) {
      selectedGear = gear;
      if (next !== currentDocument) {
        if (!busy) {
          // Undo/redo from the keyboard replaces the chips: keep the focus on the same part.
          rememberFocus(document.activeElement);
        }
        currentDocument = next;
        bindMessage(status); // A new document supersedes the last refusal or confirmation.
        current = next?.drivetrain;
        cleared.chainrings = cleared.cassette = false;
        closePlacing(false);
      }
      sync();
    },
    setReady(value) {
      ready = value;
      sync();
    },
    focusBar(key,index) {
      const bar = bars[key];
      const chip = index == null ? null : bar.installed.querySelector('[data-index="'+CSS.escape(String(index))+'"]');
      (chip ?? bar.installed.querySelector("[aria-pressed='true']") ?? bar.edit).focus();
    },
    // Used by acceptance tests: the fixed scale and the cells it exposes.
    scale: {cell: CELL, min: MIN_TEETH, max: MAX_TEETH},
  };
}
