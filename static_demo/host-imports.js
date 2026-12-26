/*
 * BikeCraft online: CSV and .bcad import without a host service.
 *
 * These are browser ports of the two "host operations" of the core contract
 * (bikecraft.presets.import_with_preset and bikecraft.bcad.import_bcad). File
 * decoding happens here; every geometric decision still goes through the
 * WebAssembly core (document.normalize, project.new, project.geometry), so the
 * resulting document is the one the self-hosted service would produce.
 *
 * Messages stay identical to the Python host because Studio maps them to its
 * translated import errors and warnings. scripts/online_host_parity.cjs
 * compares both hosts on the same inputs.
 */

export class ImportError extends Error {
  constructor(message) {
    super(message);
    this.status = 422;
  }
}

function fail(message) {
  throw new ImportError(message);
}

const REQUIRED_GEOMETRY = ["reach", "stack", "head_angle", "head_length", "seat_angle", "seat_length", "chainstay", "bb_drop"];
const ANGLE_FIELDS = new Set(["head_angle", "seat_angle"]);
const LENGTH_FIELDS = new Set(("reach stack head_length seat_length chainstay bb_drop rear_old bb_width bb_od bb_bore "
  + "head_od head_upper_od head_id seat_od seat_wall seat_bend_height seat_bend_offset seat_joint_inset top_joint_inset "
  + "down_joint_inset fork_length fork_offset lower_headset_stack front_bsd front_tire_height rear_bsd rear_tire_height "
  + "rear_tire_width").split(" "));
const UNIT_FACTORS = { mm: 1, cm: 10, m: 1000, in: 25.4, deg: 1, rad: 180 / Math.PI };
const MAX_CSV_BYTES = 1_000_000;
const MAX_BCAD_BYTES = 500_000;
const CSV_FIELD_LIMIT = 131072;

// --- Python-compatible text helpers ------------------------------------------

// str.strip() whitespace; JavaScript trim() differs (U+FEFF, U+001C..U+001F).
const PY_SPACE = "\\t\\n\\v\\f\\r \\x1c-\\x1f\\x85\\xa0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000";
const PY_STRIP = new RegExp(`^[${PY_SPACE}]+|[${PY_SPACE}]+$`, "g");
function strip(text) {
  return text.replace(PY_STRIP, "");
}

const NOT_PRINTABLE = /[\p{Cc}\p{Cf}\p{Cs}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]/u;
function repr(text) {
  const quote = text.includes("'") && !text.includes('"') ? '"' : "'";
  let out = quote;
  for (const character of text) {
    const code = character.codePointAt(0);
    if (character === quote || character === "\\") out += "\\" + character;
    else if (character === "\n") out += "\\n";
    else if (character === "\r") out += "\\r";
    else if (character === "\t") out += "\\t";
    else if (character === " " || (code > 0x20 && code < 0x7f)) out += character;
    else if (code < 0x100 && (code < 0xa1 || NOT_PRINTABLE.test(character))) out += "\\x" + code.toString(16).padStart(2, "0");
    else if (!NOT_PRINTABLE.test(character)) out += character;
    else if (code < 0x10000) out += "\\u" + code.toString(16).padStart(4, "0");
    else out += "\\U" + code.toString(16).padStart(8, "0");
  }
  return out + quote;
}

function compareCodePoints(left, right) {
  const a = Array.from(left);
  const b = Array.from(right);
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
    const delta = a[index].codePointAt(0) - b[index].codePointAt(0);
    if (delta) return delta;
  }
  return a.length - b.length;
}

function sortedList(values) {
  return [...values].sort(compareCodePoints);
}

function listRepr(values) {
  return `[${values.map((value) => (typeof value === "string" ? repr(value) : String(value))).join(", ")}]`;
}

function canonicalJson(value) {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  return `{${Object.keys(value).sort(compareCodePoints).map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
}

function utf8(text) {
  return new TextEncoder().encode(text);
}

async function sha256Hex(bytes) {
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function has(record, key) {
  return Object.prototype.hasOwnProperty.call(record, key);
}

function plain(value) {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

// --- CSV: strict reader with the semantics of Python's csv module -------------

// End of a physical line. It is a value no input character can equal, so a NUL
// in the file stays an ordinary character, as in Python's csv module (3.11+).
const END_OF_LINE = Symbol("end of line");

// Yields one record (array of cells) at a time, lazily: like the reference
// host, a malformed line after the selected row is never reached.
function* csvRecords(text, delimiter) {
  const lines = text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
  let state = "start_record";
  let record = [];
  let field = "";
  const save = () => {
    record.push(field);
    field = "";
  };
  const add = (character) => {
    if (field.length >= CSV_FIELD_LIMIT) throw new SyntaxError("field larger than field limit (131072)");
    field += character;
  };
  for (const line of lines) {
    for (const character of [...line, END_OF_LINE]) {
      const newline = character === "\n" || character === "\r";
      const end = character === END_OF_LINE;
      if (state === "start_record") {
        if (end) break;
        if (newline) {
          state = "eat_crnl";
          continue;
        }
        state = "start_field";
      }
      if (state === "start_field") {
        if (newline || end) {
          save();
          state = end ? "start_record" : "eat_crnl";
        } else if (character === '"') state = "in_quoted_field";
        else if (character === delimiter) save();
        else {
          add(character);
          state = "in_field";
        }
      } else if (state === "in_field") {
        if (newline || end) {
          save();
          state = end ? "start_record" : "eat_crnl";
        } else if (character === delimiter) {
          save();
          state = "start_field";
        } else add(character);
      } else if (state === "in_quoted_field") {
        if (end) continue;
        if (character === '"') state = "quote_in_quoted_field";
        else add(character);
      } else if (state === "quote_in_quoted_field") {
        if (character === '"') {
          add(character);
          state = "in_quoted_field";
        } else if (character === delimiter) {
          save();
          state = "start_field";
        } else if (newline || end) {
          save();
          state = end ? "start_record" : "eat_crnl";
        } else throw new SyntaxError(`'${delimiter}' expected after '"'`);
      } else if (state === "eat_crnl") {
        if (end) state = "start_record";
        else if (!newline) {
          throw new SyntaxError("new-line character seen in unquoted field - do you need to open the file with newline=''?");
        }
      }
    }
    if (state === "start_record") {
      yield record;
      record = [];
    }
  }
  if (field.length || state === "in_quoted_field") throw new SyntaxError("unexpected end of data");
}

function malformed(error) {
  if (error instanceof SyntaxError) fail(`Malformed CSV: ${error.message}`);
  throw error;
}

function parseNumber(raw, decimalMark) {
  const text = strip(raw);
  const mark = decimalMark === "." ? "\\." : ",";
  if (!new RegExp(`^[+-]?(?:[0-9]+(?:${mark}[0-9]*)?|${mark}[0-9]+)(?:[eE][+-]?[0-9]+)?$`).test(text)) {
    throw new RangeError("Expected a bare decimal number; unit suffixes and thousands separators are unsupported");
  }
  const number = Number(text.replace(decimalMark, "."));
  if (!Number.isFinite(number)) throw new RangeError("Value must be finite");
  return number;
}

const PRESET_KEYS = ["schema_version", "name", "delimiter", "decimal_mark", "seat_angle_reference", "columns",
  "name_column", "layout", "label_column", "value_column", "unit_column", "category_column"];
const VERTICAL_KEYS = ["layout", "label_column", "value_column", "unit_column", "category_column"];

function optionalText(value, label) {
  if (value === undefined || value === null) return null;
  if (typeof value !== "string") fail(`Invalid CSV preset: ${label} must be a string`);
  return value;
}

function validatePreset(raw) {
  if (!plain(raw)) fail("Invalid CSV preset: expected a JSON object");
  for (const key of Object.keys(raw)) {
    if (!PRESET_KEYS.includes(key)) fail(`Invalid CSV preset: unexpected field ${key}`);
  }
  if (!Number.isInteger(raw.schema_version) || raw.schema_version !== 1) fail("Preset schema_version must be integer 1");
  if (typeof raw.name !== "string" || !raw.name.length || Array.from(raw.name).length > 120) {
    fail("Invalid CSV preset: name must contain 1 to 120 characters");
  }
  const delimiter = has(raw, "delimiter") ? raw.delimiter : ",";
  if (![",", ";", "\t"].includes(delimiter)) fail("Invalid CSV preset: delimiter must be comma, semicolon or tab");
  const decimalMark = has(raw, "decimal_mark") ? raw.decimal_mark : ".";
  if (![".", ","].includes(decimalMark)) fail("Invalid CSV preset: decimal_mark must be . or ,");
  if (raw.seat_angle_reference !== "bb_to_seat_top_chord") {
    fail("Invalid CSV preset: seat_angle_reference must be bb_to_seat_top_chord");
  }
  if (!plain(raw.columns)) fail("Invalid CSV preset: columns must be an object");
  const columns = {};
  for (const [column, binding] of Object.entries(raw.columns)) {
    if (!plain(binding)) fail(`Invalid CSV preset: binding for ${column} must be an object`);
    for (const key of Object.keys(binding)) {
      if (!["field", "unit", "category"].includes(key)) fail(`Invalid CSV preset: unexpected binding field ${key}`);
    }
    if (typeof binding.field !== "string") fail(`Invalid CSV preset: binding for ${column} needs a field`);
    if (!Object.prototype.hasOwnProperty.call(UNIT_FACTORS, binding.unit)) {
      fail(`Invalid CSV preset: binding for ${column} needs a supported unit`);
    }
    const category = optionalText(binding.category, "category");
    const allowed = ANGLE_FIELDS.has(binding.field) ? ["deg", "rad"]
      : LENGTH_FIELDS.has(binding.field) ? ["mm", "cm", "m", "in"]
        : fail(`Unsupported numeric geometry field: ${binding.field}`);
    if (!allowed.includes(binding.unit)) fail(`Unit ${binding.unit} is not valid for ${binding.field}`);
    columns[column] = { field: binding.field, unit: binding.unit, category };
  }
  const preset = {
    schema_version: 1,
    name: raw.name,
    delimiter,
    decimal_mark: decimalMark,
    seat_angle_reference: "bb_to_seat_top_chord",
    columns,
    name_column: optionalText(raw.name_column, "name_column"),
    layout: has(raw, "layout") ? raw.layout : "tabular",
    label_column: optionalText(raw.label_column, "label_column"),
    value_column: optionalText(raw.value_column, "value_column"),
    unit_column: optionalText(raw.unit_column, "unit_column"),
    category_column: optionalText(raw.category_column, "category_column"),
  };
  if (!["tabular", "vertical"].includes(preset.layout)) fail("Invalid CSV preset: layout must be tabular or vertical");
  if (!strip(preset.name)) fail("Preset name must not be blank");
  if (preset.layout === "vertical") {
    const used = [preset.label_column, preset.value_column];
    if (preset.unit_column !== null) used.push(preset.unit_column);
    if (preset.category_column !== null) used.push(preset.category_column);
    if (used.some((column) => !column || !strip(column)) || new Set(used).size !== used.length) {
      fail("Vertical layout requires distinct label and value columns; unit column is optional");
    }
    if (preset.name_column !== null) fail("Vertical layout does not support a name column");
  } else if (VERTICAL_KEYS.slice(1).some((key) => preset[key] !== null)) {
    fail("Vertical columns require vertical layout");
  }
  const bindings = Object.values(columns);
  if (bindings.some((binding) => binding.category !== null) && (preset.layout !== "vertical" || !preset.category_column)) {
    fail("Binding categories require a vertical category column");
  }
  if (Object.keys(columns).some((column) => !strip(column))) fail("Column names must not be blank");
  const targets = bindings.map((binding) => binding.field);
  if (new Set(targets).size !== targets.length) fail("Multiple input columns target the same field");
  const missing = REQUIRED_GEOMETRY.filter((field) => !targets.includes(field));
  if (missing.length) fail(`Missing core geometry mappings: ${listRepr(sortedList(missing))}`);
  if (preset.name_column !== null
      && (!strip(preset.name_column) || Object.prototype.hasOwnProperty.call(columns, preset.name_column))) {
    fail("name_column must name a separate, nonblank text column");
  }
  return preset;
}

// The preset identity is the SHA-256 of the same canonical JSON the Python
// host writes, so evidence references agree between editions.
async function presetId(preset) {
  const data = { ...preset, columns: {} };
  for (const [column, binding] of Object.entries(preset.columns)) {
    data.columns[column] = binding.category === null
      ? { field: binding.field, unit: binding.unit }
      : { ...binding };
  }
  if (preset.layout === "tabular") for (const key of VERTICAL_KEYS) delete data[key];
  return sha256Hex(utf8(canonicalJson(data)));
}

function evidenceFor(reference, note = "") {
  return { basis: "imported", reference, note };
}

async function csvDocument(run, row, values, evidence) {
  let normalized;
  try {
    normalized = await run("document.normalize", {
      document: {
        schema_version: 1,
        units: { length: "mm", angle: "deg" },
        conventions: { coordinates: "bb_origin_x_forward_y_left_z_up", seat_angle_reference: "bb_to_seat_top_chord" },
        geometry: values,
        evidence,
        origin_format: "tabular_csv",
      },
    });
  } catch (error) {
    // Only a rejected document is an import error; an unavailable engine is not.
    if (error?.status !== 422) throw error;
    fail(`Row ${row}: invalid frame geometry: ${error.message || "rejected by the engine"}`);
  }
  return { document: normalized.document, assumed_fields: normalized.assumed_fields };
}

async function importTabular(csvText, preset, row, run) {
  const reader = csvRecords(csvText.startsWith("﻿") ? csvText.slice(1) : csvText, preset.delimiter);
  const mapped = Object.keys(preset.columns);
  const required = new Set(mapped);
  if (preset.name_column) required.add(preset.name_column);
  let headers;
  let record;
  try {
    const first = reader.next();
    headers = first.done ? [] : first.value;
    if (new Set(headers).size !== headers.length) fail("Duplicate CSV column names");
    const missing = [...required].filter((column) => !headers.includes(column));
    if (missing.length) fail(`Mapped columns absent from CSV: ${listRepr(sortedList(missing))}`);
    let index = 0;
    for (const cells of reader) {
      if (!cells.length) continue;
      if (index === row) {
        if (cells.length !== headers.length) fail(`Row ${row}: cell count does not match header`);
        record = Object.fromEntries(headers.map((header, position) => [header, cells[position]]));
        break;
      }
      index += 1;
    }
  } catch (error) {
    malformed(error);
  }
  if (!record) fail(`Selected rows do not exist: ${listRepr([row])}`);
  const digest = await sha256Hex(utf8(csvText));
  const identifier = await presetId(preset);
  const values = {};
  const evidence = {};
  for (const [column, binding] of Object.entries(preset.columns)) {
    let number;
    try {
      number = parseNumber(record[column], preset.decimal_mark) * UNIT_FACTORS[binding.unit];
    } catch (error) {
      if (!(error instanceof RangeError)) throw error;
      fail(`Row ${row}, column ${column}: ${error.message}`);
    }
    values[binding.field] = number;
    evidence[binding.field] = evidenceFor(
      `csv-sha256:${digest};row=${row};column=${column};preset-sha256:${identifier}`,
      `Input ${repr(record[column])} in ${binding.unit}; normalized to ${ANGLE_FIELDS.has(binding.field) ? "deg" : "mm"}.`,
    );
  }
  values.source_id = "user-csv";
  values.name = preset.name_column ? strip(record[preset.name_column]) : `Imported CSV geometry — row ${row}`;
  if (!values.name) fail(`Row ${row}: name is empty`);
  if (preset.name_column) {
    evidence.name = evidenceFor(`csv-sha256:${digest};row=${row};column=${preset.name_column};preset-sha256:${identifier}`);
  }
  const result = await csvDocument(run, row, values, evidence);
  return {
    document: result.document,
    report: {
      preset_id: identifier,
      csv_sha256: digest,
      ignored_columns: sortedList(new Set(headers.filter((header) => !required.has(header)))),
      units: { length: "mm", angle: "deg" },
      warnings: [
        "Tabular import only; this is not a .bcad parser.",
        "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.",
        "Assumed fields remain demonstration defaults and require review.",
      ],
      row,
      assumed_fields: result.assumed_fields,
    },
  };
}

async function importVertical(csvText, preset, row, run) {
  if (row !== 0) fail("Vertical CSV contains only model row 0");
  const reader = csvRecords(csvText.startsWith("﻿") ? csvText.slice(1) : csvText, preset.delimiter);
  const required = new Set([preset.label_column, preset.value_column]);
  if (preset.unit_column) required.add(preset.unit_column);
  if (preset.category_column) required.add(preset.category_column);
  const found = new Map();
  let headers;
  try {
    const first = reader.next();
    headers = (first.done ? [] : first.value).map(strip);
    if (new Set(headers).size !== headers.length) fail("Duplicate CSV column names");
    const missing = [...required].filter((column) => !headers.includes(column));
    if (missing.length) fail(`Mapped columns absent from CSV: ${listRepr(sortedList(missing))}`);
    const labelIndex = headers.indexOf(preset.label_column);
    const valueIndex = headers.indexOf(preset.value_column);
    const unitIndex = preset.unit_column ? headers.indexOf(preset.unit_column) : null;
    const categoryIndex = preset.category_column ? headers.indexOf(preset.category_column) : null;
    let index = -1;
    for (const cells of reader) {
      index += 1;
      if (!cells.length || cells.length <= labelIndex) continue;
      const label = strip(cells[labelIndex]);
      if (!has(preset.columns, label)) continue;
      const category = preset.columns[label].category;
      if (category !== null && (cells.length <= categoryIndex || strip(cells[categoryIndex]) !== category)) continue;
      if (cells.length !== headers.length) fail(`Row ${index}: cell count does not match header`);
      const value = strip(cells[valueIndex]);
      const unit = unitIndex === null ? null : strip(cells[unitIndex]);
      const expected = preset.columns[label].unit;
      if (unit !== null && unit !== (expected === "deg" ? "°" : expected)) {
        fail(`Row ${index}, label ${label}: unit does not match preset ${expected}`);
      }
      const earlier = found.get(label);
      if (earlier) {
        let same;
        try {
          same = parseNumber(value, preset.decimal_mark) === parseNumber(earlier.value, preset.decimal_mark);
        } catch (error) {
          if (!(error instanceof RangeError)) throw error;
          fail(`Row ${index}, label ${label}: ${error.message}`);
        }
        if (!same || unit !== earlier.unit) fail(`Conflicting duplicate label: ${label}`);
        earlier.rows.push(index);
        continue;
      }
      found.set(label, { value, unit, rows: [index] });
    }
  } catch (error) {
    malformed(error);
  }
  const absent = Object.keys(preset.columns).filter((label) => !found.has(label));
  if (absent.length) fail(`Mapped labels absent from CSV: ${listRepr(sortedList(absent))}`);
  const digest = await sha256Hex(utf8(csvText));
  const identifier = await presetId(preset);
  const values = {};
  const evidence = {};
  for (const [label, binding] of Object.entries(preset.columns)) {
    const source = found.get(label);
    let number;
    try {
      number = parseNumber(source.value, preset.decimal_mark) * UNIT_FACTORS[binding.unit];
    } catch (error) {
      if (!(error instanceof RangeError)) throw error;
      fail(`Row ${source.rows[0]}, label ${label}: ${error.message}`);
    }
    values[binding.field] = number;
    evidence[binding.field] = evidenceFor(
      `csv-sha256:${digest};rows=${source.rows.join(",")};label=${label};preset-sha256:${identifier}`,
      `Input ${repr(source.value)} in ${binding.unit}; normalized to ${ANGLE_FIELDS.has(binding.field) ? "deg" : "mm"}.`,
    );
  }
  values.source_id = "user-csv";
  values.name = "Imported CSV geometry — row 0";
  const result = await csvDocument(run, 0, values, evidence);
  const duplicates = [...found].filter(([, source]) => source.rows.length > 1).map(([label]) => label);
  return {
    document: result.document,
    report: {
      preset_id: identifier,
      csv_sha256: digest,
      ignored_columns: sortedList(new Set(headers.filter((header) => !required.has(header)))),
      units: { length: "mm", angle: "deg" },
      warnings: [
        ...(duplicates.length ? [`Identical duplicate labels retained: ${listRepr(sortedList(duplicates))}`] : []),
        "Vertical CSV import only; this is not a .bcad parser.",
        "Seat angle mapping must represent the BB-to-seat-top chord, not the upper tangent.",
        "Assumed fields remain demonstration defaults and require review.",
      ],
      row: 0,
      assumed_fields: result.assumed_fields,
    },
  };
}

/** POST /api/import-csv: returns the imported document and its report. */
export async function importCsv(payload, run) {
  if (typeof payload.csv_text !== "string") fail("Seleziona un file CSV di testo.");
  const preset = validatePreset(payload.preset);
  const row = payload.row ?? 0;
  if (utf8(payload.csv_text).length > MAX_CSV_BYTES) fail("CSV exceeds 1 MB limit");
  if (!Number.isInteger(row) || row < 0) fail("Row indices must be nonnegative integers");
  const imported = preset.layout === "vertical"
    ? await importVertical(payload.csv_text, preset, row, run)
    : await importTabular(payload.csv_text, preset, row, run);
  imported.report.imported_fields = sortedList(Object.values(preset.columns).map((binding) => binding.field));
  return imported;
}

// --- .bcad: Java properties XML ----------------------------------------

const JAVA_DTD = /<!DOCTYPE\s+properties\s+SYSTEM\s+(?:"http:\/\/java\.sun\.com\/dtd\/properties\.dtd"|'http:\/\/java\.sun\.com\/dtd\/properties\.dtd')\s*>/;
const FORBIDDEN_XML = /<!\s*(?:DOCTYPE|ENTITY)\b/i;
const XML_ENCODING = /^<\?xml\b[^?]*\bencoding\s*=\s*["']([^"']+)["']/i;
const BCAD_NUMBER = /^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?$/;
const FRONT_STYLE = "Top tube front center measure style";
const HEAD_TUBE = "Head tube length textfield";
const FRONT_PAIR_WARNING = "La coppia di quote anteriori è incompleta o non supportata. Si usano reach e stack del preset.";
const FRONT_MODES = {
  0: ["effective_top_tube_angle", [["FCD textfield", "effective_top_tube", "mm"], ["Top tube angle textfield", "top_tube_angle", "deg"]]],
  1: ["front_center_head_length", [["FCD textfield", "front_center", "mm"], ["Head tube length textfield", "head_length", "mm"]]],
  3: ["reach_stack", [["FCD textfield", "reach", "mm"], ["Stack", "stack", "mm"]]],
};

function attributeNames(element) {
  // Namespace declarations are not attributes for the reference parser.
  return Array.from(element.attributes, (attribute) => attribute.name)
    .filter((name) => name !== "xmlns" && !name.startsWith("xmlns:"));
}

function plainTag(element, name) {
  return element.namespaceURI === null && element.tagName === name;
}

function isText(node) {
  return node.nodeType === 3 || node.nodeType === 4;
}

async function readProperties(text) {
  if (typeof text !== "string") fail("Seleziona un file .bcad di testo.");
  const encoded = utf8(text);
  if (!(encoded.length > 0 && encoded.length <= MAX_BCAD_BYTES)) {
    fail("Il file .bcad deve avere una dimensione fra 1 byte e 500 kB.");
  }
  const source = text.startsWith("﻿") ? text.slice(1) : text;
  const encoding = XML_ENCODING.exec(source);
  if (encoding && !["utf-8", "utf8"].includes(encoding[1].toLowerCase())) {
    fail("Il file .bcad deve essere codificato in UTF-8.");
  }
  const withoutDtd = source.replace(JAVA_DTD, "");
  if (FORBIDDEN_XML.test(withoutDtd) || source.includes("\0")) fail("Dichiarazione XML .bcad non supportata.");
  let root;
  try {
    const parsed = new DOMParser().parseFromString(withoutDtd, "application/xml");
    if (parsed.getElementsByTagName("parsererror").length) throw new SyntaxError("not well formed");
    root = parsed.documentElement;
  } catch {
    fail("File .bcad XML non valido.");
  }
  const nodes = Array.from(root.childNodes);
  const firstElement = nodes.findIndex((node) => node.nodeType === 1);
  const leading = nodes.slice(0, firstElement === -1 ? nodes.length : firstElement)
    .filter(isText).map((node) => node.data).join("");
  if (!plainTag(root, "properties") || attributeNames(root).some((name) => name !== "version") || strip(leading)) {
    fail("Il file .bcad deve contenere proprietà Java XML.");
  }
  const properties = new Map();
  let comment = false;
  for (let index = firstElement; index !== -1 && index < nodes.length; index += 1) {
    const child = nodes[index];
    if (child.nodeType !== 1) continue;
    let tail = "";
    for (let next = index + 1; next < nodes.length && nodes[next].nodeType !== 1; next += 1) {
      if (isText(nodes[next])) tail += nodes[next].data;
    }
    if (child.children.length || strip(tail)) fail("Proprietà XML .bcad non valida.");
    const names = attributeNames(child);
    if (plainTag(child, "comment") && !names.length && !comment && !properties.size) {
      comment = true;
      continue;
    }
    if (!plainTag(child, "entry") || names.length !== 1 || names[0] !== "key") fail("Proprietà XML .bcad non valida.");
    const key = child.getAttribute("key");
    if (!key || properties.has(key)) fail("Il file .bcad contiene proprietà vuote o duplicate.");
    properties.set(key, strip(child.textContent ?? ""));
  }
  return { properties, digest: await sha256Hex(encoded) };
}

function bcadNumber(properties, key) {
  const text = properties.get(key);
  const value = Number(text);
  if (Array.from(text).length > 50 || !BCAD_NUMBER.test(text) || !Number.isFinite(value)) {
    fail(`Valore numerico .bcad non valido per «${key}».`);
  }
  return value;
}

/** POST /api/import-bcad: returns the reconstructed document and its report. */
export async function importBcad(payload, run) {
  for (const key of Object.keys(payload)) {
    if (!["bcad_text", "preset", "view"].includes(key)) fail("Seleziona un preset BikeCraft per importare il file .bcad.");
  }
  if (typeof payload.preset !== "string") fail("Seleziona un preset BikeCraft per importare il file .bcad.");
  const { properties, digest } = await readProperties(payload.bcad_text);
  const base = (await run("project.new", { preset: payload.preset, name: "Progetto .bcad" })).document;
  const geometry = base.geometry;
  const changes = {};
  const values = {};
  const mapped = [];
  const warnings = [];
  const evidence = { ...base.evidence };
  const reference = `bcad-sha256:${digest}`;

  const take = (key, field, unit = "mm", { destination = changes, selector, transform, label, computed } = {}) => {
    if (!properties.has(key)) return;
    const sourceValue = computed ?? bcadNumber(properties, key);
    mapped.push({ key, field: label || field, value: sourceValue, unit });
    destination[field] = transform ? transform(sourceValue) : sourceValue;
    if (!has(geometry, field)) return;
    let source = `${reference};property=${key}`;
    if (selector) source += `;selector=${selector}`;
    evidence[field] = {
      basis: transform ? "assumed" : "imported",
      reference: source,
      note: transform ? "Calculated from source outer diameter and assumed preset bead-seat diameter." : "",
    };
  };

  take("Head angle", "head_angle", "deg");
  if (properties.get("CS measure style") === "0") {
    take("CS textfield", "chainstay", "mm", { selector: "CS measure style=0" });
  } else if (properties.has("CS textfield")) {
    warnings.push("La modalità del carro nel file non è convertita. Si usa la lunghezza del preset.");
  }
  if (properties.get("ST measure style") === "1") {
    take("Seat tube length", "seat_length", "mm", { selector: "ST measure style=1" });
    if (properties.has("Seat tube length")) {
      warnings.push("La quota del piantone indica la sommità fisica. Il risalto sopra il giunto viene dal preset BikeCraft.");
    }
  } else if (properties.has("Seat tube length")) {
    warnings.push("La quota del piantone nel file non è centro–sommità. Si usa la lunghezza del preset.");
  }
  if (properties.has("Seat angle")) {
    warnings.push("L’angolo del piantone resta quello del preset. Il file può riferirlo al reggisella anziché alla corda.");
  }

  for (const side of ["front", "rear"]) {
    const bsd = geometry[`${side}_bsd`];
    take(`Wheel diameter ${side}`, `${side}_tire_height`, "mm", {
      transform: (diameter) => (diameter - bsd) / 2,
      label: `${side}_outer_diameter`,
    });
  }
  take("Wheel width rear", "rear_tire_width");
  if (properties.has("Wheel diameter front") || properties.has("Wheel diameter rear")) {
    warnings.push("Il diametro esterno delle ruote viene dal file. Il diametro del cerchio viene dal preset.");
  }

  // The parts that set the front axle. What the file does not give, or gives outside
  // the solver's limits, stays the preset's.
  const optional = (key) => {
    if (!properties.has(key)) return null;
    try {
      return bcadNumber(properties, key);
    } catch {
      return null;
    }
  };

  const modeValue = properties.get(FRONT_STYLE) ?? "";
  let front = ["0", "1", "3"].includes(modeValue) ? FRONT_MODES[modeValue] : null;
  if (front && !front[1].every(([key]) => properties.has(key))) front = null;
  const frontCentre = front !== null && modeValue === "1";
  // Front centre mode already reads the head tube, and refuses one that is no number.
  let head = frontCentre ? bcadNumber(properties, HEAD_TUBE) : optional(HEAD_TUBE);
  if (head !== null && !(head > 30 && head < 400 && head > geometry.top_joint_inset + geometry.down_joint_inset)) head = null;
  if (head !== null && !frontCentre) take(HEAD_TUBE, "head_length");
  let lower = optional("Lower stack height");
  if (lower !== null && !(lower >= 0 && lower < 50)) lower = null;
  if (lower !== null) take("Lower stack height", "lower_headset_stack");
  // BikeCAD keeps one pair per fork type: L along the steerer, R the rake.
  const forkType = properties.get("Fork type") ?? "";
  let fork = null;
  if (["0", "1", "2"].includes(forkType) && properties.get(`ForkLengthMeasurement${forkType}`) === "1") {
    const along = optional(`FORK${forkType}L`);
    const rake = optional(`FORK${forkType}R`);
    if (along !== null && rake !== null && along > 0) {
      const length = Math.sqrt(along * along + rake * rake);
      if (length > 200 && length < 700 && rake >= 0 && rake < 100 && rake < length) {
        fork = [along, rake];
        const selector = `Fork type=${forkType}`;
        take(`FORK${forkType}L`, "fork_length", "mm", { selector, computed: length });
        take(`FORK${forkType}R`, "fork_offset", "mm", { selector });
      }
    }
  }

  let mode = "reach_stack";
  if (front) {
    mode = front[0];
    for (const [key, field, unit] of front[1]) {
      if (key === HEAD_TUBE && head === null) {
        values[field] = geometry[field];
        continue;
      }
      take(key, field, unit, { destination: values, selector: `${FRONT_STYLE}=${modeValue}` });
    }
  } else {
    values.reach = geometry.reach;
    values.stack = geometry.stack;
    if (properties.has(FRONT_STYLE) || properties.has("FCD textfield")) {
      warnings.push(FRONT_PAIR_WARNING);
    }
  }

  const bbStyle = properties.get("BB measure style");
  if (bbStyle === "0") take("BB textfield", "bb_drop", "mm", { destination: values, selector: "BB measure style=0" });
  else if (bbStyle === "1") take("BB textfield", "bb_height", "mm", { destination: values, selector: "BB measure style=1" });
  else if (properties.has("BB textfield")) {
    warnings.push("La modalità del movimento centrale nel file non è convertita. Si usa il BB drop del preset.");
  }

  if (!mapped.length) fail("Il file .bcad non contiene quote telaio riconosciute.");

  // Front centre mode names no stack: with the file's own parts, equal wheels and a
  // known drop, the stack that keeps the bike level follows from them.
  const partsRead = head !== null && lower !== null && fork !== null;
  let stackComputed = false;
  if (mode === "front_center_head_length") {
    const radius = (side) => geometry[`${side}_bsd`] / 2 + (changes[`${side}_tire_height`] ?? geometry[`${side}_tire_height`]);
    let drop = values.bb_drop ?? (has(values, "bb_height") ? radius("rear") - values.bb_height : null);
    if (!(Math.abs(radius("front") - radius("rear")) < 1e-6)) drop = null;
    // BikeCAD's front centre is the straight line to the front hub (it names the
    // horizontal one apart); BikeCraft holds the horizontal one.
    const straight = values.front_center;
    if (drop !== null && straight > Math.abs(drop)) {
      values.front_center = Math.sqrt(straight * straight - drop * drop);
      mapped.find((row) => row.field === "front_center").value = values.front_center;
    } else {
      drop = null; // nothing further is derived from a front centre that was not converted
      warnings.push("L’avancentro del file è misurato in linea retta e qui non si può convertire in orizzontale: controlla Reach e avancentro.");
      mapped.find((row) => row.field === "front_center").field = "front_center_straight";
    }
    if (drop !== null && partsRead) {
      const angle = (changes.head_angle ?? geometry.head_angle) * (Math.PI / 180);
      const stack = drop + (head + lower + fork[0]) * Math.sin(angle) - fork[1] * Math.cos(angle);
      if (stack > 200 && stack < 1000) {
        changes.stack = stack;
        stackComputed = true;
      }
    }
  }
  if (fork !== null && forkType === "1") warnings.push("Forcella ammortizzata: lunghezza presa dal file, senza togliere il sag.");
  if (!partsRead) {
    warnings.push("Forcella, serie sterzo o tubo sterzo del file non sono stati letti del tutto. Si usano i valori del preset: controllali.");
  }
  if (mode === "front_center_head_length" && !stackComputed) {
    warnings.push("Lo stack non si può ricavare da questo file: si usa quello del preset, controllalo.");
  }
  const document = (await run("project.geometry", { document: base, changes, mode, values })).document;
  document.origin_format = "bikecad_bcad";
  document.geometry.source_id = "user-bcad";
  Object.assign(document.evidence, evidence);
  document.evidence.source_id = { basis: "imported", reference, note: "" };
  const version = /^[0-9]{1,3}(?:\.[0-9]{1,4}){0,2}$/.test(properties.get("Version") ?? "")
    ? properties.get("Version") : null;
  const derived = { effective_top_tube_angle: ["reach", "stack"], front_center_head_length: ["reach"] }[mode] ?? [];
  if (stackComputed) derived.push("stack");
  if (has(values, "bb_height")) derived.push("bb_drop");
  for (const field of derived) {
    document.evidence[field] = {
      basis: "assumed", reference, note: "Solved from source controls and preset assumptions.",
    };
  }
  warnings.push("Tubi sagomati, componenti e dettagli grafici del file restano fuori da questa importazione.");
  if (derived.length) warnings.push("Alcune quote vengono ricalcolate dalle modalità importate usando il preset.");
  return {
    document,
    report: {
      source_version: version,
      bcad_sha256: digest,
      preset: payload.preset,
      mapped_fields: mapped,
      assumed_fields: sortedList(Object.keys(document.evidence).filter((key) => document.evidence[key].basis === "assumed")),
      ignored_count: properties.size - new Set(mapped.map((item) => item.key)).size,
      warnings,
    },
  };
}
