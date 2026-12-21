// Run with Playwright on NODE_PATH and a served web-dist URL as argument.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');

async function check(browser, width, height, theme) {
    const context = await browser.newContext({ viewport: { width, height }, permissions: ['clipboard-read', 'clipboard-write'] });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    page.on('filechooser', () => {});
    const tree = page.locator('#studio-tree');
    const button = name => tree.getByRole('button', { name, exact: true });
    const shot = async name => {
        if (process.argv[3]) await page.screenshot({ path: process.argv[3] + '/' + width + theme + name + '.png' });
    };
    async function start(screen = 'work') {
        await page.goto(process.argv[2] + '?lang=it&screen=' + screen + '&theme=' + theme);
        await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 60000 });
    }
    async function click(control) {
        const r = await control.boundingBox();
        assert(r && r.x >= 0 && r.y >= 0 && r.x + r.width <= width + 1 && r.y + r.height <= height + 1);
        await page.mouse.click(r.x + r.width / 2, r.y + r.height / 2, { delay: 100 });
    }
    const menu = button('Menu progetto');
    const open = async () => {
        await start();
        await click(menu);
        await button('Salva con nome…').waitFor();
    };
    if (width > 400) {
        await open();
        for (const name of ['Salva con nome…', 'Importa…', 'Salva come template…', 'Revisioni', 'Condivisione cifrata', 'Chiudi progetto']) {
            const box = await button(name).boundingBox();
            assert(box.height >= 24 && box.width >= 200);
        }
        await shot('menu');
        const event = async (type, name) => (await Promise.all([page.waitForEvent(type), click(button(name))]))[0];
        assert.equal(await (await event('download', 'Salva con nome…')).failure(), null);
        for (const label of ['Importa geometria: file esportato…', 'File .bcad…', 'Tabella CSV…', 'Importa geometria: link di condivisione…']) {
            await open();
            await click(button('Importa…'));
            await button(label).waitFor();
            assert.equal(await button('Importa…').getAttribute('aria-expanded'), 'true');
            assert((await button(label).boundingBox()).height >= 24);
            await page.waitForTimeout(300);
            await shot('imports');
            if (label.includes('link')) {
                await click(button(label));
                await tree.getByRole('dialog').waitFor({ state: 'attached' });
            } else await (await event('filechooser', label)).setFiles([]);
        }
        for (const label of ['Salva come template…', 'Revisioni', 'Condivisione cifrata']) {
            await open();
            await click(button(label));
            await tree.getByRole('dialog').waitFor({ state: 'attached' });
            await shot(label);
        }
        await event('download', 'Scarica copia cifrata');
        const key = await tree.getByRole('textbox', { name: 'Chiave da inviare separatamente' }).inputValue();
        assert.match(key, /^[\w-]{43}$/);
        await click(button('Copia la chiave'));
        await page.waitForFunction(value => navigator.clipboard.readText().then(s => s === value), key);
        await open();
        await click(button('Chiudi progetto'));
        await button('Apri').waitFor();

        await start('work&panel=primary');
        await click(tree.locator('input').nth(1));
        await page.keyboard.press('ControlOrMeta+a');
        await page.keyboard.type('390');
        await click(button('Fatto'));
        await button('Fatto').waitFor({ state: 'detached' });
        await click(menu);
        await click(button('Chiudi progetto'));
        await button('Annulla').waitFor();
        await shot('dirty');
        await click(button('Annulla'));
        await menu.waitFor();
        await page.waitForFunction(id => document.getElementById('bikecraft_canvas').getAttribute('aria-activedescendant') === id,
            await menu.getAttribute('id'));
    }
    await start();
    const name = 'Cerca comandi (S)';
    const search = tree.locator('input[aria-label="Cerca comandi (S)"]');
    await click(width < 400 ? button(name) : search);
    await search.waitFor();
    await page.keyboard.type('Esporta', { delay: 60 });
    const hits = button('Esporta');
    await hits.nth(1).waitFor();
    assert.equal(await search.getAttribute('aria-expanded'), 'true');
    const boxes = await hits.evaluateAll(nodes => nodes.map(n => [n.getBoundingClientRect(), n.getAttribute('aria-description')]));
    assert.equal(boxes.length, 2);
    assert(boxes[0][1] && boxes[1][1] && boxes[0][1] !== boxes[1][1]);
    for (const [r] of boxes) assert(Math.abs(r.height - 28) <= 2 && r.width >= 200);
    await shot('search');
    if (width < 700) {
        await page.mouse.click(width / 2, height / 2, { delay: 100 });
        await button(name).waitFor();
        assert.equal(await hits.count(), 0);
        await click(button(name));
        await search.waitFor();
        assert.equal(await search.inputValue(), '');
        await page.keyboard.type('Esporta', { delay: 60 });
        await hits.nth(1).waitFor();
    }
    await page.keyboard.press('ArrowDown');
    await hits.nth(1).and(tree.locator('[aria-selected=true]')).waitFor();
    await page.keyboard.type('zzzz');
    await tree.getByText('Nessun comando trovato').waitFor();
    assert.equal(await hits.count(), 0);
    await page.keyboard.press('Escape');
    await (width < 400 ? button(name) : tree.locator('input[aria-expanded=false]')).first().waitFor();
    for (const mode of ['pointer', 'accesskit', 'keyboard']) {
        await start();
        await page.locator('#bikecraft_canvas').focus();
        await page.keyboard.press('s');
        await search.waitFor();
        await page.keyboard.type('dimensioni princ', { delay: 40 });
        const hit = tree.locator('button[aria-description][aria-selected=true]').first();
        await hit.waitFor();
        if (mode === 'pointer') await click(hit);
        if (mode === 'accesskit') await hit.evaluate(n => { n.focus(); n.click(); });
        if (mode === 'keyboard') await page.keyboard.press('Enter');
        await button('Applica').first().waitFor();
        await shot(mode);
    }
    await start('home');
    await page.locator('#bikecraft_canvas').focus();
    await page.keyboard.press('s');
    await search.waitFor();
    await page.keyboard.type('Salva con nome', { delay: 40 });
    const disabled = tree.locator('button[aria-selected=true]:disabled');
    await disabled.waitFor();
    await page.keyboard.press('Enter');
    await page.waitForTimeout(300);
    assert(await disabled.isVisible());
    assert.deepEqual(errors, []);
    await context.close();
    console.log('PASS', width, height, theme);
}

(async () => {
    const browser = await chromium.launch({ headless: true, args: ['--disable-features=MacAppCodeSignClone'] });
    try {
        for (const [w, h] of [[1440, 900], [1280, 800], [390, 844]]) {
            for (const theme of ['light', 'dark']) await check(browser, w, h, theme);
        }
    } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
