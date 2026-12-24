// Port Studio's six-language message tables (src/bikecraft/studio_assets/messages*.js)
// to one flat JSON file per language for the egui app: app/assets/i18n/studio.<lang>.json.
// Keys and {placeholders} stay as in Studio. Run from the repository root or anywhere:
//   node apps/bikecraft-egui/tools/port-messages.mjs
// Re-run after Studio's tables change; `cargo test` checks that every language has the
// same keys as Italian. The web build embeds the Italian table, so the tables hold only the
// messages the app uses: only keys already in studio.it.json are written. Add a new one there first.
import {mkdirSync, readFileSync, writeFileSync} from "node:fs";
import {dirname, join} from "node:path";
import {fileURLToPath, pathToFileURL} from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const assets = join(here, "../../../src/bikecraft/studio_assets");
const out = join(here, "../app/assets/i18n");
const load = async (file) => import(pathToFileURL(join(assets, file)).href);

const {messages} = await load("messages.js");
const extra = {
  de: (await load("messages-de.js")).german,
  es: (await load("messages-es.js")).spanish,
  fr: (await load("messages-fr.js")).french,
  pt: (await load("messages-pt.js")).portuguese,
};

const used = JSON.parse(readFileSync(join(out, "studio.it.json"), "utf8"));
const keys = Object.keys(messages).filter((key) => key in used).sort();
const tables = {it: {}, en: {}, de: {}, es: {}, fr: {}, pt: {}};
for (const key of keys) {
  const entry = messages[key];
  for (const lang of Object.keys(tables)) {
    // Same lookup order as Studio's text(): the language catalog, then the entry itself.
    const value = extra[lang]?.[key] ?? entry[lang];
    if (typeof value === "string") tables[lang][key] = value;
  }
}

mkdirSync(out, {recursive: true});
for (const [lang, table] of Object.entries(tables)) {
  // One key per line keeps diffs readable.
  const body = Object.entries(table).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(",\n");
  writeFileSync(join(out, `studio.${lang}.json`), `{\n${body}\n}\n`);
  console.log(`${lang}: ${Object.keys(table).length} messages`);
}
