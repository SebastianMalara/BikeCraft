import {messages} from "./messages.js";

let language = "it";
const boundValues = new WeakMap();
const formats = new Map();
const attributes = [
  ["data-l10n-aria-label", "aria-label"],
  ["data-l10n-title", "title"],
];

export function text(id, values = {}) {
  const pattern = messages[id]?.[language];
  if (pattern === undefined) throw new Error("Unknown Studio message: " + id);
  return pattern.replace(/\{([a-zA-Z]+)\}/g, (_, name) => String(values[name] ?? ""));
}

function translateNode(node) {
  if (node.hasAttribute("data-l10n")) {
    const values = boundValues.get(node);
    const label = text(node.getAttribute("data-l10n"), typeof values === "function" ? values() : values);
    const content = [...node.childNodes].find(child => child.nodeType === Node.TEXT_NODE && child.data.trim());
    if (content) content.data = content.data.replace(/\S[\s\S]*\S|\S/, () => label);
    else if (!node.childNodes.length) node.textContent = label;
  }
  for (const [binding, attribute] of attributes) {
    if (node.hasAttribute(binding)) node.setAttribute(attribute, text(node.getAttribute(binding)));
  }
}

export function bindMessage(node, id, values) {
  boundValues.set(node, values);
  node.setAttribute("data-l10n", id);
  translateNode(node);
}

export function setLanguage(next) {
  language = next === "en" ? "en" : "it";
  document.documentElement.lang = language;
  for (const node of document.querySelectorAll("[data-l10n], [data-l10n-aria-label], [data-l10n-title]")) {
    translateNode(node);
  }
}

function formatNumber(value, min, max, signDisplay) {
  const key = [language, min, max, signDisplay].join("/");
  if (!formats.has(key)) {
    formats.set(key, new Intl.NumberFormat(language, {
      useGrouping: false, minimumFractionDigits: min, maximumFractionDigits: max, signDisplay,
    }));
  }
  return formats.get(key).format(value);
}

export function decimal(value, digits = 1) {
  return formatNumber(value, digits, digits, "auto");
}

export function signedDecimal(value, digits = 3) {
  return formatNumber(value, 0, digits, "always");
}
