// eframe keeps physical keyboard, IME and pointer input on the canvas and its
// text agent. Mirror semantics only, with real bounds for touch exploration.
const canvas = document.getElementById("bikecraft_canvas");
const tree = document.createElement("div");
tree.id = "studio-tree";
tree.style.cssText = "position:fixed;inset:0;pointer-events:none;opacity:0;overflow:hidden";
document.body.append(tree);

function region(role, priority) {
  const el = document.createElement("div");
  el.setAttribute("role", role);
  el.setAttribute("aria-live", priority);
  el.setAttribute("aria-atomic", "true");
  el.style.cssText = "position:fixed;width:1px;height:1px;clip-path:inset(50%);overflow:hidden";
  document.body.append(el);
  return el;
}
const status = region("status", "polite");
const alert = region("alert", "assertive");
const nodes = new Map();
const elements = new Map();
// Ms a spoken line stays in its region; what is true stands in the mirrored tree (react-aria: 7 s).
const said = new Map(), timers = new Map(), EXPIRY = 10000;
const domId = id => "studio-" + id;

function attr(el, key, value) {
  if (value == null || value === "") el.removeAttribute(key);
  else if (el.getAttribute(key) !== String(value)) el.setAttribute(key, value);
}

function text(el, value) {
  if (el.textContent !== value) el.textContent = value;
}

export function connect(action) {
  canvas.setAttribute("role", "group");
  canvas.setAttribute("aria-label", "BikeCraft Studio");
  canvas.setAttribute("aria-owns", tree.id);
  // Only virtual/AT interactions reach this overlay. Native mouse/touch goes
  // through it to egui, so an activation never reaches the app twice.
  for (const event of ["focusin", "click", "input", "change"]) {
    tree.addEventListener(event, ({ target }) => {
      const id = target.dataset.node;
      const n = nodes.get(id);
      if (!n || n.disabled || !tree.contains(target)) return;
      if (event === "focusin") {
        action(BigInt(id), "focus", "");
        // eframe tracks keyboard focus only on its canvas and IME. Leave
        // editable proxies alone so AT can set their value directly.
        if (!target.matches("input:not([type=checkbox]),textarea")) canvas.focus({ preventScroll: true });
      } else if (n.role === "checkbox") {
        if (event === "change") action(BigInt(id), "click", "");
      } else if (event === "click") action(BigInt(id), "click", "");
      else if (event === "input") action(BigInt(id), "input", target.value);
    });
  }
  // eframe listens on the canvas. Moving focus cannot retarget the original
  // keydown. Keep text editing and IME composition on the proxy.
  tree.addEventListener("keydown", event => {
    if (event.defaultPrevented || event.isComposing) return;
    const { key, code, ctrlKey, metaKey, altKey, shiftKey, repeat } = event;
    const history = (ctrlKey || metaKey) && !altKey && key.toLowerCase() === "z";
    const tabs = event.target.matches('[role="tab"][aria-controls]') && ["ArrowLeft", "ArrowRight", "Home", "End"].includes(key);
    if (!["Enter", "Tab", "Escape"].includes(key) && !history && !tabs) return;
    event.preventDefault();
    canvas.focus({ preventScroll: true });
    canvas.dispatchEvent(new KeyboardEvent("keydown", {
      key, code, ctrlKey, metaKey, altKey, shiftKey, repeat, bubbles: true, cancelable: true,
    }));
  }, true);
}

function configure(el, n) {
  const { role, toggled, value } = n;
  const native = el.matches("input,textarea,button");
  if (native) {
    el.disabled = n.disabled;
    el.tabIndex = -1;
  } else {
    attr(el, "role", role === "text" ? null : role);
    attr(el, "aria-disabled", n.disabled || null);
    if (["radio", "tab", "option", "link", "menuitem", "slider", "combobox", "region"].includes(role)) el.tabIndex = -1;
  }
  attr(el, "aria-label", n.label || (!n.labels.length && role === "combobox" ? value : null));
  attr(el, "aria-labelledby", n.labels.map(domId).join(" "));
  // A browser takes aria-describedby over aria-description: an invalid field's own reason
  // has to win over the hint it shares.
  attr(el, "aria-describedby", n.invalid && n.description ? null : n.descriptions.map(domId).join(" "));
  attr(el, "aria-description", n.description);
  attr(el, "aria-invalid", n.invalid || null);
  attr(el, "aria-readonly", n.readonly || null);
  attr(el, "aria-busy", n.busy || null);
  attr(el, "aria-level", n.level);
  attr(el, "aria-expanded", n.expanded ?? (role === "combobox" ? false : null));
  attr(el, "aria-selected", n.selected ?? (role === "tab" ? toggled : null));
  if (role === "slider") {
    attr(el, "aria-valuemin", n.min);
    attr(el, "aria-valuemax", n.max);
    attr(el, "aria-valuenow", n.numeric);
    attr(el, "aria-valuetext", value);
  }
  if (role === "button") attr(el, "aria-pressed", toggled);
  if (role === "radio") attr(el, "aria-checked", toggled);
  if (role === "checkbox") {
    el.type = "checkbox";
    el.checked = toggled === "true";
    el.indeterminate = toggled === "mixed";
  } else if (el.matches("input,textarea")) {
    if (role === "password") el.type = "password";
    if (el.value !== (value ?? "")) el.value = value ?? "";
  } else if (role === "combobox") {
    attr(el, "aria-haspopup", "listbox");
    text(el, value || "");
  } else if (["text", "heading", "columnheader", "cell"].includes(role)) {
    text(el, n.label || value || "");
  }
}

const tags = { button: "button", checkbox: "input", textbox: "input", password: "input", textarea: "textarea" };

export function update(delta) {
  const [root, focus, lang, zoom, changes] = JSON.parse(delta);
  if (document.documentElement.lang !== lang) document.documentElement.lang = lang;
  for (const n of changes) {
    nodes.set(n.id, n);
    if (n.role !== "status" && n.role !== "alert") continue;
    const el = n.role === "status" ? status : alert, label = n.label || "";
    // Key is node, role and label: a resent node stays silent, a node promoted
    // from status to alert still speaks, and a qualifying line really changes the
    // region (add or drop one U+200B) even when it already holds the same words.
    const last = said.get(n.id);
    if (last && last.role === n.role && last.label === label) continue;
    said.set(n.id, { role: n.role, label });
    if (!label.replace(/\u200b/g, "")) continue;
    text(el, el.textContent === label ? (label.endsWith("\u200b") ? label.slice(0, -1) : label + "\u200b") : label);
    clearTimeout(timers.get(el));
    timers.set(el, setTimeout(() => text(el, ""), EXPIRY));
  }

  // egui sends a complete root with child lists. Keep background data for
  // when a dialog closes, but remove it from the browse tree while modal.
  const alive = new Set();
  let modal, popup;
  function visit(id) {
    const n = nodes.get(id);
    if (!n || alive.has(id)) return;
    alive.add(id);
    if (n.modal) modal = id;
    if (n.role === "listbox") popup = id;
    n.children.forEach(visit);
  }
  visit(root);
  for (const id of nodes.keys()) if (!alive.has(id)) { nodes.delete(id); said.delete(id); }

  const shown = new Set();
  const bounds = canvas.getBoundingClientRect();
  const positions = new Map();
  function render(id, parent) {
    const n = nodes.get(id);
    if (!n || shown.has(id)) return;
    // A visible note (a place on screen) is mirrored as ordinary text while it
    // exists; the app's announcer nodes have no place and stay out of the tree.
    if ((n.role === "status" || n.role === "alert") && !n.rect) return;
    const role = n.role === "status" || n.role === "alert" ? "text" : n.role;
    if (!role) {
      for (const child of n.children) render(child, parent);
      return;
    }
    shown.add(id);
    let el = elements.get(id);
    if (!el || el.dataset.role !== role) {
      el?.remove();
      el = document.createElement(tags[role] || "div");
      el.id = domId(id);
      el.dataset.node = id;
      el.dataset.role = role;
      elements.set(id, el);
    }
    if (el.widget !== n) {
      configure(el, { ...n, role });
      el.widget = n;
    }
    if (n.rect) {
      const [x, y, w, h] = n.rect;
      const box = [bounds.left + x * zoom, bounds.top + y * zoom, w * zoom, h * zoom];
      const css = "position:fixed;box-sizing:border-box;margin:0;padding:0;left:" + box[0] +
        "px;top:" + box[1] + "px;width:" + box[2] + "px;height:" + box[3] + "px";
      if (el.box !== css) {
        el.style.cssText = css;
        el.box = css;
      }
    }
    const at = positions.get(parent) || 0;
    if (parent.children[at] !== el) parent.insertBefore(el, parent.children[at] || null);
    positions.set(parent, at + 1);
    if (n.role === "combobox") {
      attr(el, "aria-controls", n.expanded && popup ? domId(popup) : null);
    } else if (n.controls.length || el.hasAttribute("aria-controls")) {
      attr(el, "aria-controls", n.controls.filter(id => nodes.has(id)).map(domId).join(" "));
    }
    // The listbox is a logical child of the combo. Put it outside so its
    // selected option is not counted twice in the value.
    for (const child of n.children) render(child, n.role === "combobox" ? tree : el);
  }
  render(modal || root, tree);
  // Keep an open popup reachable even inside a modal.
  if (modal && popup) render(popup, tree);
  for (const [id, el] of elements) {
    if (!shown.has(id)) {
      el.remove();
      elements.delete(id);
    }
  }

  const current = elements.get(focus);
  attr(canvas, "aria-activedescendant", current?.id);
  // eframe may clear its IME buffer just after this output hook.
  queueMicrotask(syncAgent);
}

// eframe focuses the text agent after the output hook, without necessarily
// producing a new tree. Keep just one accessible copy of the active editor.
let activeEditor, mirrored, buffer;
let composing = false;
// eframe diffs a short IME buffer against its previous contents. Restore it
// before the browser inserts text so a supplied value isn't typed twice.
function restoreBuffer({ target }) {
  if (target !== canvas.nextElementSibling || mirrored == null) return;
  if (target.value === mirrored) target.value = buffer;
  mirrored = null;
}
document.addEventListener("beforeinput", restoreBuffer, true);
document.addEventListener("keydown", event => {
  if (event.target === canvas.nextElementSibling && !event.isComposing &&
      (event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === "z") {
    event.preventDefault();
  }
}, true);
document.addEventListener("compositionstart", event => {
  if (event.target !== canvas.nextElementSibling) return;
  restoreBuffer(event);
  composing = true;
}, true);
document.addEventListener("compositionend", () => { composing = false; });
document.addEventListener("keyup", () => { if (activeEditor) syncAgent(); });
function syncAgent() {
  const agent = canvas.nextElementSibling;
  if (agent?.matches('input[type="text"]')) {
    const current = document.getElementById(canvas.getAttribute("aria-activedescendant"));
    const editor = document.activeElement === agent && current?.matches("input:not([type=checkbox]),textarea") ? current : null;
    if (activeEditor && activeEditor !== editor) activeEditor.removeAttribute("aria-hidden");
    activeEditor = editor;
    if (editor) attr(editor, "aria-hidden", true);
    if (!editor) {
      buffer = mirrored = null;
      composing = false;
    } else if (!composing && editor.type !== "password") {
      // The single-line agent strips newlines. Preserve word boundaries
      // and compare the same value that the browser will return.
      const value = editor.value.replace(/[\r\n]/g, " ");
      if (agent.value !== value) {
        if (agent.value !== mirrored) buffer = agent.value;
        agent.value = mirrored = value;
      }
    }
    attr(agent, "aria-hidden", editor ? null : true);
    for (const key of ["aria-label", "aria-labelledby", "aria-describedby", "aria-invalid", "aria-description"]) {
      attr(agent, key, editor?.getAttribute(key));
    }
  }
}
document.addEventListener("focusin", syncAgent);
