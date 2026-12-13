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
  // An AT can focus a proxy directly. Return navigation and shortcuts to
  // eframe before its document key handler runs. Keep normal input editing.
  tree.addEventListener("keydown", event => {
    if (event.key === "Tab" || event.key === "Escape" || event.key === "Enter" ||
        event.ctrlKey || event.metaKey || !event.target.matches("input,textarea")) {
      canvas.focus({ preventScroll: true });
    }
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
    if (["radio", "tab", "option", "link", "menuitem", "slider", "combobox"].includes(role)) el.tabIndex = -1;
  }
  attr(el, "aria-label", n.label || (!n.labels.length && role === "combobox" ? value : null));
  attr(el, "aria-labelledby", n.labels.map(domId).join(" "));
  attr(el, "aria-describedby", n.descriptions.map(domId).join(" "));
  attr(el, "aria-description", n.description);
  attr(el, "aria-invalid", n.invalid || null);
  attr(el, "aria-readonly", n.readonly || null);
  attr(el, "aria-modal", n.modal || null);
  attr(el, "aria-busy", n.busy || null);
  attr(el, "aria-level", n.level);
  attr(el, "aria-expanded", n.expanded ?? (role === "combobox" ? false : null));
  attr(el, "aria-selected", n.selected ?? (role === "tab" ? toggled : null));
  if (role === "slider") {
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
    if (n.role === "status") text(status, n.label || "");
    if (n.role === "alert") text(alert, n.label || "");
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
  for (const id of nodes.keys()) if (!alive.has(id)) nodes.delete(id);

  const shown = new Set();
  const bounds = canvas.getBoundingClientRect();
  // Self-hosted places a separate HTML control over the canvas. Its default
  // position covers the toast's Undo and Close buttons. Use the same bounds
  // as the mirror, including zoom, to keep those buttons reachable.
  const tools = document.getElementById("server-tools");
  const avoid = tools && !tools.hidden && !tools.open ? [] : null;
  const positions = new Map();
  function render(id, parent) {
    const n = nodes.get(id);
    if (!n || shown.has(id) || n.role === "status" || n.role === "alert") return;
    if (!n.role) {
      for (const child of n.children) render(child, parent);
      return;
    }
    shown.add(id);
    let el = elements.get(id);
    if (!el || el.dataset.role !== n.role) {
      el?.remove();
      el = document.createElement(tags[n.role] || "div");
      el.id = domId(id);
      el.dataset.node = id;
      el.dataset.role = n.role;
      elements.set(id, el);
    }
    if (el.widget !== n) {
      configure(el, n);
      el.widget = n;
    }
    if (n.rect) {
      const [x, y, w, h] = n.rect;
      const box = [bounds.left + x * zoom, bounds.top + y * zoom, w * zoom, h * zoom];
      if (avoid && n.role === "button") avoid.push(box);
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
    if (n.role === "combobox") attr(el, "aria-controls", n.expanded && popup ? domId(popup) : null);
    for (const child of n.children) render(child, el);
  }
  render(modal || root, tree);
  // A ComboBox popup is a separate egui layer, outside its modal.
  if (modal && popup) render(popup, tree);
  for (const [id, el] of elements) {
    if (!shown.has(id)) {
      el.remove();
      elements.delete(id);
    }
  }

  if (tools) {
    // Offsets do not include the previous translation.
    let shift = 0;
    if (avoid) {
      const { offsetLeft: left, offsetTop: top, offsetHeight: height } = tools;
      for (const [x, y, w, h] of avoid.sort((a, b) => b[1] - a[1])) {
        if (x + w > left && y < top + shift + height && y + h > top + shift) {
          shift = Math.max(-top, y - 10 - height - top);
        }
      }
    }
    tools.style.translate = shift ? "0 " + shift + "px" : "";
  }
  const current = elements.get(focus);
  attr(canvas, "aria-activedescendant", current?.id);
  syncAgent();
}

// eframe focuses the text agent after the output hook, without necessarily
// producing a new tree. Keep just one accessible copy of the active editor.
let activeEditor;
function syncAgent() {
  const agent = canvas.nextElementSibling;
  if (agent?.matches('input[type="text"]')) {
    const current = document.getElementById(canvas.getAttribute("aria-activedescendant"));
    const editor = document.activeElement === agent && current?.matches("input:not([type=checkbox]),textarea") ? current : null;
    if (activeEditor && activeEditor !== editor) activeEditor.removeAttribute("aria-hidden");
    activeEditor = editor;
    if (editor) attr(editor, "aria-hidden", true);
    attr(agent, "aria-hidden", editor ? null : true);
    for (const key of ["aria-label", "aria-labelledby", "aria-describedby", "aria-invalid", "aria-description"]) {
      attr(agent, key, editor?.getAttribute(key));
    }
  }
}
document.addEventListener("focusin", syncAgent);
