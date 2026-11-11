#!/usr/bin/env node
// Pure checks of the first-visit language choice from navigator.languages.
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');

(async () => {
  const {browserLanguage} = await import(pathToFileURL(path.join(__dirname, '../src/bikecraft/studio_assets/preferences.js')));
  assert.equal(browserLanguage(['it-IT', 'en-US']), 'it');
  assert.equal(browserLanguage(['en-GB', 'it']), 'en');
  assert.equal(browserLanguage(['fr-CA']), 'fr');
  assert.equal(browserLanguage(['ja-JP', 'pt-BR', 'en']), 'pt', 'unsupported languages are skipped in order');
  assert.equal(browserLanguage(['DE_ch']), 'de');
  assert.equal(browserLanguage(['es-419']), 'es');
  assert.equal(browserLanguage(['ja-JP', 'zh-CN']), 'en', 'English when nothing matches');
  assert.equal(browserLanguage([]), 'en');
  assert.equal(browserLanguage(undefined), 'en');
  console.log('browser language tests passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
