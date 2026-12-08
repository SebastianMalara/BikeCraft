#!/usr/bin/env node
// First-visit language from navigator.languages (it, en, fr, ordered list, fallback), html lang,
// no storage write before an explicit choice, the manual choice persisting, and no external requests.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const {cards, fixture} = require('./studio_mounted_panels_smoke.cjs');
const url = process.env.BIKECRAFT_STUDIO_URL || 'http://127.0.0.1:8773/';
const artifacts = process.env.BIKECRAFT_UX_ARTIFACTS || '/tmp';
const origin = new URL(url).origin;
const NEW = {it: 'Nuovo', en: 'New', fr: 'Nouveau', pt: 'Novo', de: 'Neu', es: 'Nuevo'};

const TUBE_COMMANDS = {
  it: ['Aggiungi tubo', 'Elimina tubo'], en: ['Add tube', 'Delete tube'],
  de: ['Rohr hinzufügen', 'Rohr entfernen'], es: ['Añadir tubo', 'Eliminar tubo'],
  fr: ['Ajouter un tube', 'Supprimer le tube'], pt: ['Adicionar tubo', 'Eliminar tubo'],
};

const GUIDE = {it:'Guida', en:'Guide', de:'Anleitung', es:'Guía', fr:'Guide', pt:'Guia'};
const SOURCE_CODE = {
  it: 'Codice sorgente su GitHub', en: 'Source code on GitHub', de: 'Quellcode auf GitHub',
  es: 'Código fuente en GitHub', fr: 'Code source sur GitHub', pt: 'Código-fonte no GitHub',
};
const SOURCE_URL = 'https://github.com/SebastianMalara/BikeCraft';

const header = {
  it: ['Progetto locale', 'Vai a un’attività', 'Preferenze', 'Privacy e dati locali'],
  en: ['Local project', 'Go to a task', 'Preferences', 'Privacy and local data'],
  de: ['Lokales Projekt', 'Zu einer Aufgabe', 'Einstellungen', 'Datenschutz und lokale Daten'],
  es: ['Proyecto local', 'Ir a una tarea', 'Preferencias', 'Privacidad y datos locales'],
  fr: ['Projet local', 'Aller à une tâche', 'Préférences', 'Confidentialité et données locales'],
  pt: ['Projeto local', 'Ir para uma tarefa', 'Preferências', 'Privacidade e dados locais'],
};

async function checkSourceLink(page, selector, previous, code) {
  const link = page.locator(selector);
  assert.equal(await link.innerText(), SOURCE_CODE[code]);
  assert.equal(await link.getAttribute('href'), SOURCE_URL);
  assert.equal(await link.getAttribute('target'), '_blank');
  assert.equal(await link.getAttribute('rel'), 'noopener noreferrer');
  assert.ok(await link.evaluate(anchor => {
    const box = anchor.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && box.left >= 0 && box.top >= 0 &&
      box.right <= innerWidth && box.bottom <= innerHeight &&
      document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2) === anchor;
  }), `${code}: ${selector} is visible in the viewport`);
  await page.locator(previous).focus();
  await page.keyboard.press('Tab');
  assert.ok(await link.evaluate(anchor => anchor === document.activeElement && anchor.matches(':focus-visible')));
}

async function checkHeader(page, code) {
  const labels = await page.locator('.topbar-tools > *').evaluateAll(nodes =>
    nodes.map(node => node.innerText.replace('●','').trim()));
  const online = await page.locator('.static-demo-privacy-link').count();
  const [project, tasks, preferences, privacy] = header[code];
  assert.deepEqual(labels, [project, tasks, preferences, SOURCE_CODE[code], ...(online ? [privacy] : [])]);
  await checkSourceLink(page, '#studio-source-code', '#open-preferences', code);
  if (online) {
    assert.equal(await page.locator('.static-demo-privacy-link').getAttribute('href'), 'privacy.html');
    assert.equal(await page.locator('#static-demo-banner a').textContent(), header[code][3]);
  }
  const guide = page.getByRole('link', {name: GUIDE[code], exact: true});
  assert.equal(await guide.innerText(), '?');
  assert.equal(await guide.getAttribute('title'), GUIDE[code]);
  assert.equal(await guide.getAttribute('href'), code === 'it' ? 'guide.html' : `guide-${code}.html`);
  assert.equal(await guide.getAttribute('rel'), 'noopener');
  assert.ok(await guide.isVisible());
  const layout = await page.locator('.project').evaluate(project => {
    const guide = project.querySelector('#project-guide');
    const hit = guide.getBoundingClientRect();
    const boxes = [...project.querySelectorAll('.actions > button, #project-name, #status, #project-state')]
      .filter(control => control.getClientRects().length).map(control => control.getBoundingClientRect());
    const fits = boxes.every(box => box.right <= innerWidth && box.left >= 0);
    const clear = boxes.every(box => box.right <= hit.left || hit.right <= box.left
      || box.bottom <= hit.top || hit.bottom <= box.top);
    return {fits, clear, width: hit.width, height: hit.height};
  });
  assert.ok(layout.fits && layout.clear, code + ' guide clears the project controls');
  if (page.viewportSize().width === 390) {
    assert.ok(layout.width >= 44 && layout.height >= 44, code + ' guide touch target');
  }
  return guide;
}

async function openGuide(page, code, guide) {
  const readProject = () => page.evaluate(() => ({
    name: document.querySelector('#project-name').textContent,
    unsaved: document.querySelector('#project-state').hidden,
    reach: document.querySelector('#field-reach').value,
  }));
  const before = await readProject();
  await page.locator('.project > .actions > button:visible:enabled').last().focus();
  await page.keyboard.press('Tab');
  assert.ok(await guide.evaluate(link => link.matches(':focus-visible') &&
    getComputedStyle(link).outlineStyle !== 'none'));
  const opening = page.waitForEvent('popup');
  const activation = guide.press('Enter');
  // Chromium can defer completing the key press until the new tab is closed.
  const tab = await Promise.race([opening, activation.then(() => opening)]);
  try {
    const tag = code === 'pt' ? 'pt-PT' : code;
    await tab.locator('h1').waitFor();
    assert.equal(await tab.locator('html').getAttribute('lang'), tag);
    assert.equal(await tab.locator('main > section').count(), 16);
    assert.equal(await tab.evaluate(() => window.opener), null);
  } finally {
    await tab.close();
  }
  await activation;
  assert.equal(page.url(), url);
  assert.deepEqual(await readProject(), before);
}

async function visit(browser, {locale, languages}) {
  const context = await browser.newContext({locale, viewport: {width: 1366, height: 768}, deviceScaleFactor: 2});
  const external = [];
  context.on('request', request => { if (!request.url().startsWith(origin)) external.push(request.url()); });
  if (languages) {
    await context.addInitScript(list => {
      Object.defineProperty(Navigator.prototype, 'languages', {get: () => list});
      Object.defineProperty(Navigator.prototype, 'language', {get: () => list[0]});
    }, languages);
  }
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto(url);
  await page.waitForFunction(() => !document.querySelector('#new').disabled);
  return {context, page, external, errors};
}
const state = page => page.evaluate(() => ({lang: document.documentElement.lang,
  label: document.querySelector('#new').textContent.trim(), stored: localStorage.getItem('bikecraft:preferences:v1')}));

// A label's box can fit while its centered text spills into the neighbouring slot.
async function checkCaptions(page, code) {
  const clipped = await page.locator('.launcher-slot').evaluateAll(slots => slots.flatMap(slot => {
    const panel = slot.querySelector('details');
    const tile = panel.open ? slot.querySelector('.slot-label') : panel.querySelector('summary');
    const caption = tile.querySelector('.strip-caption') ?? tile.querySelector('span');
    const box = slot.getBoundingClientRect();
    const icon = tile.querySelector('svg').getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(caption);
    const text = range.getBoundingClientRect();
    const fits = text.width > 0 && text.left >= box.left - 1 && text.right <= box.right + 1 &&
      text.top >= icon.bottom - 1 && text.bottom <= box.bottom + 1;
    return fits ? [] : [panel.id];
  }));
  assert.deepEqual(clipped, [], code + ' component captions fit');
}

(async () => {
  await fs.mkdir(artifacts, {recursive: true});
  const browser = await chromium.launch({channel: process.env.BIKECRAFT_BROWSER_CHANNEL || 'chromium'});
  try {
    for (const [locale, languages, code, tag] of [
      ['it-IT', null, 'it', 'it'], ['en-GB', null, 'en', 'en'], ['fr-CA', null, 'fr', 'fr'], ['es-ES', null, 'es', 'es'], ['de-DE', null, 'de', 'de'],
      ['ja-JP', ['ja-JP', 'pt-BR', 'en-US'], 'pt', 'pt-PT'], ['ja-JP', ['ja-JP', 'zh-CN'], 'en', 'en'],
    ]) {
      const {context, page, external, errors} = await visit(browser, {locale, languages});
      const first = await state(page);
      const checkViewCommands = async () => {
        await checkHeader(page, code);
        await page.locator('#view-more').press('Enter');
        await page.locator('#drawing-add-tube:visible').waitFor();
        assert.deepEqual(await Promise.all(['#drawing-add-tube', '#drawing-remove-tube']
          .map(selector => page.locator(selector).textContent())), TUBE_COMMANDS[code]);
        await page.keyboard.press('Escape');
      };
      await checkViewCommands();
      await page.setViewportSize({width:390,height:844});
      await checkViewCommands();
      await page.setViewportSize({width:1366,height:768});
      assert.equal(first.lang, tag, `${locale} ${languages}: html lang`);
      assert.equal(first.label, NEW[code], `${locale}: interface language`);
      const dimensions = {it:'Lunghezza piantone', en:'Seat tube length', de:'Sitzrohrlänge',
        es:'Longitud del tubo del sillín', fr:'Longueur du tube de selle', pt:'Comprimento do tubo do selim'};
      const reading = page.locator('[data-standard-dimension="seat_length"]');
      await reading.waitFor();
      const number = new Intl.NumberFormat(tag, {useGrouping:false, maximumFractionDigits:1}).format(Number(await reading.getAttribute('data-value')));
      assert.equal(await reading.locator('text').textContent(), 'ST ' + number);
      assert.equal(await reading.getAttribute('aria-label'), dimensions[code] + ' ' + number + ' mm');
      assert.equal(await reading.locator('title').textContent(), dimensions[code] + ' ' + number + ' mm');
      const legend = page.locator('#standard-geometry-metrics dt:has([data-standard-dimension-code="seat_length"])');
      assert.ok((await legend.textContent()).startsWith(dimensions[code]));
      assert.equal(await legend.locator('span').textContent(), 'ST');
      const choice = page.locator('[data-standard-dimension-option="seat_length"]').locator('..');
      assert.equal(await choice.locator('[data-l10n]').textContent(), dimensions[code]);
      assert.equal(await choice.locator('[data-standard-dimension-code]').textContent(), 'ST');
      await page.locator('#drawing [data-tube="seat_tube"]').first().press('Enter');
      const chord=page.locator('#drawing-tube-card [data-dimension="length"]');
      assert.ok((await chord.getByRole('button').getAttribute('aria-label')).startsWith(dimensions[code]));
      await chord.getByRole('button').press('Enter');
      const chordEditor=chord.getByRole('spinbutton',{name:dimensions[code]+' (mm)'});
      await chordEditor.waitFor();
      await page.screenshot({path:path.join(artifacts,'side-dimension-'+code+'.png')});
      await chordEditor.press('Escape');
      await page.locator('#drawing-tube-card .tube-actions > button[data-open-part]').first().press('Escape');
      const attribution = {it:'Fonti e attribuzione', en:'Sources and attribution', fr:'Sources et attribution',
        de:'Quellen und Herkunft', es:'Fuentes y atribución', pt:'Fontes e atribuição'};
      assert.equal(await page.locator('#catalog-attribution > summary').textContent(), attribution[code]);
      const primary = {it:'Dimensioni primarie',en:'Primary dimensions',de:'Hauptmaße',es:'Dimensiones principales',fr:'Dimensions principales',pt:'Dimensões principais'};
      assert.equal(await page.locator('#panel-geometry > summary').getAttribute('title'), primary[code]);
      const names = {it:'Foderi verticali',en:'Seatstays',de:'Sitzstreben',es:'Tirantes',fr:'Haubans',pt:'Escoras superiores'};
      assert.equal(await page.locator('#panel-seat-stays > summary').getAttribute('aria-label'), names[code]);
      const dock = await page.locator('.inspector').boundingBox();
      assert.ok(dock.height <= 70, code + ' fits the original desktop dock');
      await checkCaptions(page, code);
      for (const tile of await page.locator('.launcher-slot > details > summary').all()) {
        await tile.press('Enter');
        await page.locator('.palette-front[open]').waitFor();
        await checkCaptions(page, code);
        await tile.press('Escape');
        await page.locator('.palette-front[open]').waitFor({state:'detached'});
      }
      await page.setViewportSize({width:1180,height:768});
      assert.equal(await page.locator('.inspector').evaluate(el => {
        const actions = el.querySelector(':scope > .actions').getBoundingClientRect();
        return [...el.querySelectorAll('.launcher-group')].every(group =>
          group.getBoundingClientRect().right <= actions.left);
      }), true, code + ' toolbar clears the commands at intermediate widths');
      await page.setViewportSize({width:1366,height:768});
      for (const name of ['accessories','mass','rider','project']) {
        const summary = page.locator('#panel-' + name + ' > summary');
        await summary.press('Enter');
        const panel = page.locator('#panel-' + name + '.palette-front[open]');
        await panel.waitFor();
        assert.ok(await summary.getAttribute('title'));
        for (const title of await panel.locator('.component-diagram title').allTextContents()) assert.ok(title.trim());
        await summary.press('Enter');
      }
      for (const id of ['topology','tubes','seat-stays','chain-stays']) {
        const header = page.locator('#panel-' + id + ' > summary');
        await header.press('Enter');
        const title = await page.locator('#panel-' + id + ' .component-diagram:visible title').first().textContent();
        assert.ok(title.trim() && !title.includes('frame.'), code + ' diagram ' + id);
        await header.press('Escape');
      }
      await page.locator('#panel-drivetrain > summary').press('Enter');
      const editor = page.locator('#drive-grid > summary');
      assert.equal(await editor.textContent(), {it:'Corone e pacco pignoni', en:'Chainrings and cassette',
        fr:'Plateaux et cassette', de:'Kettenblätter und Kassette', es:'Platos y cassette', pt:'Pratos e cassete'}[code]);
      assert.ok(await editor.isHidden());
      const attach = page.locator('#attach-drivetrain');
      assert.ok(await attach.isVisible());
      await attach.press('Enter');
      const wizard = page.locator('#drivetrain-wizard');
      assert.equal(await wizard.locator('h2').textContent(), {it:'Configura trasmissione',
        en:'Drivetrain setup', de:'Antrieb einrichten', es:'Configurar la transmisión',
        fr:'Configurer la transmission', pt:'Configurar a transmissão'}[code]);
      await page.keyboard.press('Escape');
      await wizard.waitFor({state:'hidden'});
      await attach.press('Escape');
      assert.equal(first.stored, null, 'first visit writes no preference');
      await page.locator('#file').setInputFiles(fixture);
      await page.waitForFunction(() => !document.querySelector('#seating-post_kind').disabled);
      await page.locator('#drawing [data-drawing-component="stem"][tabindex="0"]').press("Enter");
      const compact=page.locator('#drawing-tube-card[data-component="stem"]');
      assert.equal(await compact.locator(".tube-actions > button[data-open-part]").innerText(), {
        it:"Apri la scheda…",en:"Open panel…",de:"Bedienfeld öffnen…",es:"Abrir panel…",fr:"Ouvrir le panneau…",pt:"Abrir painel…"
      }[code]);
      const labels=await compact.locator("dt label").allTextContents();
      assert.ok(labels.length>=2 && labels.every(label=>label.trim() && !label.includes("_")));
      await page.screenshot({path:path.join(artifacts,"component-card-"+code+".png")});
      await page.keyboard.press("Escape");
      for (const [id, field] of cards) {
        await page.locator('#panel-' + id + ' > summary').press('Enter');
        const mark = page.locator(`[data-for="${field}"]:visible`);
        await mark.focus();
        assert.ok((await mark.getAttribute('aria-label')).includes(await mark.locator('text').textContent()));
        assert.ok((await page.locator('#panel-' + id + ' > summary').getAttribute('title')).trim());
        await page.keyboard.press('Escape');
      }
      await page.locator('#open-preferences').click();
      assert.equal(await page.locator('#preferences-ui-language').inputValue(), code, 'selector shows the detected language');
      await page.locator('#preferences-close').click();
      assert.deepEqual(external, [], 'no external request');
      assert.deepEqual(errors, []);
      console.log(`PASS first visit ${locale}${languages ? ' ' + languages.join(',') : ''} → ${code}`);
      await context.close();
    }
    // An explicit choice is saved and wins over the browser languages on the next visit.
    const {context, page, external, errors} = await visit(browser, {locale: 'en-GB'});
    const online = await page.locator('.static-demo-privacy-link').count() > 0;
    const diagnostics = new Map();
    for (const [width,height] of [[1366,768], [844,390], [390,844]]) {
      await page.setViewportSize({width,height});
      for (const code of ['it', 'en', 'fr', 'es', 'pt', 'de']) {
        await page.locator('#open-preferences').click();
        await page.locator('#preferences-ui-language').selectOption(code);
        await page.locator('#preferences-save').click();
        await page.locator('#preferences-dialog').waitFor({state: 'hidden'});
        assert.equal((await state(page)).lang, code === 'pt' ? 'pt-PT' : code);
        assert.equal(JSON.parse((await state(page)).stored).ui_language, code);
        const guide = await checkHeader(page, code);
        await openGuide(page, code, guide);
        const notice = await context.newPage();
        try {
          await notice.setViewportSize({width, height});
          await notice.goto(new URL(`privacy.html?lang=${code}`, url).href);
          await checkSourceLink(notice, '#privacy-source-code', '[data-lang-link="pt"]', code);
        } finally {
          await notice.close();
        }
        if (online) {
          const [status, result] = await page.evaluate(async () => {
            const {token} = await (await fetch('/api/project')).json();
            const response = await fetch('/api/archive/list', {
              method:'POST', headers:{'X-BikeCraft-Token':token}, body:JSON.stringify({limit:0}),
            });
            return [response.status, await response.json()];
          });
          assert.equal(status, 422);
          assert.equal(result.code, 'archive_invalid');
          assert.ok(result.error.includes('50'));
          if (diagnostics.has(code)) assert.equal(result.error, diagnostics.get(code));
          diagnostics.set(code, result.error);
        }
        if (code === 'en' && width === 1366) {
          await page.screenshot({path:path.join(artifacts,'barra-inglese.png')});
        }
        console.log(`PASS live language change ${code} at ${width} × ${height}`);
      }
    }
    if (online) {
      assert.equal(new Set(diagnostics.values()).size, 6);
      assert.equal(diagnostics.get('en'), 'Each page must contain between 1 and 50 revisions.');
    }
    await page.setViewportSize({width:1366,height:768});
    await page.reload();
    await page.waitForFunction(() => !document.querySelector('#new').disabled);
    const reopened = await state(page);
    await checkHeader(page, 'de');
    assert.equal(reopened.lang, 'de'); assert.equal(reopened.label, NEW.de);
    await page.screenshot({path: path.join(artifacts, 'language-manual-de.png')});
    assert.deepEqual(external, []); assert.deepEqual(errors, []);
    console.log('PASS manual choice persists over en-GB browser');
    await context.close();
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
