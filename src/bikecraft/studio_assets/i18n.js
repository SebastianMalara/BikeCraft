import {drivetrainLabMessages} from "./drivetrain-lab-messages.js";
import {messages} from "./messages.js";
import {german} from "./messages-de.js";
import {spanish} from "./messages-es.js";
import {french} from "./messages-fr.js";
import {portuguese} from "./messages-pt.js";

const additionalCatalogs = {de: german, es: spanish, fr: french, pt: portuguese};
export const supportedLanguages = Object.freeze(["it", "en", ...Object.keys(additionalCatalogs)]);

let language = "it";
const localeTag = (code) => code === "pt" ? "pt-PT" : code;
const boundValues = new WeakMap();
const boundAriaValues = new WeakMap();
const formats = new Map();
const attributes = [
  ["data-l10n-aria-label", "aria-label"],
  ["data-l10n-title", "title"],
  ["data-l10n-placeholder", "placeholder"],
];

export function text(id, values = {}) {
  const pattern = drivetrainLabMessages[id]?.[language] ?? additionalCatalogs[language]?.[id] ?? messages[id]?.[language];
  if (pattern === undefined) throw new Error("Unknown Studio message: " + id);
  return pattern.replace(/\{([a-zA-Z]+)\}/g, (_, name) => String(values[name] ?? ""));
}

export function serverErrorCopy(code) {
  if (code === "studio_invalid_input") return {id: "request.invalid"};
  const operation = /^studio_(\w+)_failed$/.exec(code)?.[1];
  const label = "request.operation." + operation;
  if (operation && Object.hasOwn(messages, label)) {
    return {id: "request.failed", values: () => ({operation: text(label)})};
  }
}

function translateNode(node) {
  if (node.hasAttribute("data-l10n")) {
    const values = boundValues.get(node);
    const message = text(node.getAttribute("data-l10n"), typeof values === "function" ? values() : values);
    const label = node.classList.contains("measure-caption") ? message.replace(/\s*\((mm|°|%)\)\s*$/, "") : message;
    const content = [...node.childNodes].find(child => child.nodeType === Node.TEXT_NODE && child.data.trim());
    if (content) content.data = content.data.replace(/\S[\s\S]*\S|\S/, () => label);
    else if (!node.childNodes.length) node.textContent = label;
  }
  for (const [binding, attribute] of attributes) {
    if (node.hasAttribute(binding)) {
      const values = attribute === "aria-label" ? boundAriaValues.get(node) : undefined;
      node.setAttribute(attribute, text(node.getAttribute(binding), typeof values === "function" ? values() : values));
    }
  }
}

const fileWord = value => String(value).replace(/ß/g, "ss").normalize("NFD").replace(/[\u0300-\u036f]/g, "")
  .toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");

// Download names follow the interface language, as ASCII words joined by hyphens.
export function fileName(id, values = {}, extension) {
  const words = Object.fromEntries(Object.entries(values).map(([key, value]) => [key, fileWord(value)]));
  return fileWord(text(id, words)) + "." + extension;
}

export function bindMessage(node, id, values) {
  if (!id) {
    boundValues.delete(node);
    node.removeAttribute("data-l10n");
    node.textContent = "";
    return;
  }
  boundValues.set(node, values);
  node.setAttribute("data-l10n", id);
  translateNode(node);
}

export function bindAriaLabel(node, id, values) {
  boundAriaValues.set(node, values);
  node.setAttribute("data-l10n-aria-label", id);
  translateNode(node);
}

export function localizedOption(id, value, values) {
  const option = new Option(text(id, values), value);
  bindMessage(option, id, values);
  return option;
}

export function setLanguage(next) {
  language = supportedLanguages.includes(next) ? next : "it";
  document.documentElement.lang = localeTag(language);
  const guide = document.getElementById("project-guide");
  if (guide) guide.setAttribute("href", language === "it" ? "guide.html" : `guide-${language}.html`);
  for (const node of document.querySelectorAll("[data-l10n], " + attributes.map(([binding]) => "[" + binding + "]").join(", "))) {
    translateNode(node);
  }
}

export function translateDrawing(svg, {forExport = false} = {}) {
  if (!svg?.hasAttribute("data-drawing-aria-it")) return;
  // An SVG title shows a browser tooltip over the live inspector. Keep the
  // localized description for assistive technology and restore the export title.
  const metadata = svg.querySelector(forExport ? ":scope > desc[data-view-title]" : ":scope > title");
  if (metadata) {
    const replacement = document.createElementNS(svg.namespaceURI, forExport ? "title" : "desc");
    for (const {name, value} of metadata.attributes) replacement.setAttribute(name, value);
    replacement.toggleAttribute("data-view-title", !forExport);
    replacement.textContent = metadata.textContent;
    metadata.replaceWith(replacement);
  }
  const drawingLanguage = svg.hasAttribute("data-drawing-aria-" + language) ? language : "en";
  svg.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:lang", localeTag(drawingLanguage));
  const copy = (node, kind) => {
    const prefix = "data-drawing-" + kind + "-";
    const label = node.getAttribute(prefix + drawingLanguage) ?? node.getAttribute(prefix + "en");
    if (forExport) for (const locale of supportedLanguages) node.removeAttribute(prefix + locale);
    return label;
  };
  for (const node of [svg, ...svg.querySelectorAll("[data-drawing-aria-it]")]) {
    node.setAttribute("aria-label", copy(node, "aria"));
  }
  for (const node of svg.querySelectorAll("[data-drawing-text-it]")) {
    node.textContent = copy(node, "text");
  }
}

function formatNumber(value, min, max, signDisplay) {
  const key = [language, min, max, signDisplay].join("/");
  if (!formats.has(key)) {
    formats.set(key, new Intl.NumberFormat(localeTag(language), {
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

export function number(value, digits = 2) {
  return formatNumber(value, 0, digits, "auto");
}

export function dateTime(value) {
  return new Intl.DateTimeFormat(localeTag(language), {dateStyle:"short", timeStyle:"short"}).format(new Date(value));
}

export function plural(id, count) {
  const category = new Intl.PluralRules(localeTag(language)).select(count);
  const variant = messages[id + "." + category] ? category : "other";
  return text(id + "." + variant, {count:number(count, 0)});
}
