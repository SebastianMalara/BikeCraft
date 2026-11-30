// Decimal input for every numeric field in Studio.
//
// Studio shows numbers with the decimal separator of the interface language.
// Native number inputs accept only a point, and Chromium silently drops a typed
// comma (69,5 became 695). Where the language writes a decimal comma (it, de,
// fr, es, pt) a typed or pasted comma is entered as the point the field needs;
// in English, which writes a point, the comma is refused and flagged instead of
// being dropped.
export const decimalCommaLanguages = Object.freeze(["it", "de", "fr", "es", "pt"]);

const pastedNumber = /^\s*[-+−]?\d+(?:[.,]\d+)?\s*$/;

const isNumberInput = target => target instanceof HTMLInputElement && target.type === "number" && !target.readOnly && !target.disabled;

export function acceptDecimalComma(root, {language, reject}) {
  const usesComma = () => decimalCommaLanguages.includes(language());
  const insert = (input, value) => {
    // insertText keeps the caret, the selection and the browser's own input event.
    if (!input.ownerDocument.execCommand("insertText", false, value)) {
      input.value = value;
      input.dispatchEvent(new Event("input", {bubbles: true}));
    }
  };
  const comma = (event, input) => {
    event.preventDefault();
    if (usesComma()) insert(input, ".");
    else reject(input);
  };
  root.addEventListener("keydown", event => {
    if (event.key !== "," || event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    if (isNumberInput(event.target)) comma(event, event.target);
  }, true);
  // Touch keyboards report the character only in beforeinput.
  root.addEventListener("beforeinput", event => {
    if (event.inputType === "insertText" && event.data === "," && isNumberInput(event.target)) comma(event, event.target);
  }, true);
  root.addEventListener("paste", event => {
    const input = event.target;
    if (!isNumberInput(input)) return;
    const pasted = event.clipboardData?.getData("text") ?? "";
    if (!pastedNumber.test(pasted) || !pasted.includes(",")) return;
    event.preventDefault();
    if (usesComma()) insert(input, pasted.trim().replace(",", ".").replace("−", "-"));
    else reject(input);
  }, true);
}
