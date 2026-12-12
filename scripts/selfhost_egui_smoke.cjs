// Installed egui Studio proof. Use a disposable server and password file.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const {chromium} = require('playwright');
const {entry, exercise, ready, shot, download, viewport} = require('./egui_release_smoke.cjs');

const output = process.env.BIKECRAFT_UX_ARTIFACTS;
const passwordFile = process.env.BIKECRAFT_SMOKE_PASSWORD_FILE;
const username = process.env.BIKECRAFT_SMOKE_ACCOUNT;
const secondUser = process.env.BIKECRAFT_SMOKE_OTHER_ACCOUNT;

async function world(browser, password) {
    return browser.newContext({
        viewport, acceptDownloads: true, locale: 'en-US',
        httpCredentials: password && !username ? {username: 'bikecraft', password} : undefined,
    });
}

async function openStudio(page, name, password) {
    await page.goto(entry.href);
    if (!name) return ready(page);
    const form = page.locator('[data-action="login"]');
    await form.locator('[name=username]').fill(name);
    await form.locator('[name=password]').fill(password);
    await form.getByRole('button').click();
    await page.waitForURL(url => url.pathname === '/');
    await page.goto(entry.href);
    await ready(page);
    await shot(page, 'account-signed-in');
}

async function openArchive(page) {
    const [list] = await Promise.all([
        page.waitForResponse(response => response.url().endsWith('/api/archive/list')),
        page.locator('#server-tools summary').click(),
    ]);
    assert.equal(list.status(), 200);
    await page.locator('#server-tools[open]:not([aria-busy])').waitFor();
}

async function main() {
    assert.ok(output, 'Set BIKECRAFT_UX_ARTIFACTS');
    await fs.mkdir(output, {recursive: true});
    const password = passwordFile && (await fs.readFile(passwordFile, 'utf8')).trim();
    if (password) {
        const denied = await fetch(new URL('/bikecraft_bg.wasm', entry));
        assert.equal(denied.status, 401, 'Anonymous users must not receive the packaged WASM');
    }
    const browser = await chromium.launch({executablePath: process.env.BIKECRAFT_BROWSER_EXECUTABLE || undefined});
    try {
        const context = await world(browser, password);
        const page = await context.newPage();
        if (username) await openStudio(page, username, password);
        const {saved, pdf} = await exercise(page);
        await fs.writeFile(path.join(output, 'edited.json'), JSON.stringify(saved));
        await fs.writeFile(path.join(output, 'drawing.pdf'), pdf);

        await openArchive(page);
        const note = page.locator('#server-tools input').first();
        await note.fill('Reach 391');
        const [archived] = await Promise.all([
            page.waitForResponse(response => response.url().endsWith('/api/archive/save')),
            page.locator('#server-archive-save').click(),
        ]);
        assert.equal(archived.status(), 200);
        const archive = await archived.json();
        assert.equal(archive.entry.note, 'Reach 391');
        await page.getByRole('button', {name: 'Open · Road'}).first().waitFor();
        await shot(page, '09-server-archive-saved');
        await context.close();

        const fresh = await world(browser, password);
        const reopened = await fresh.newPage();
        await openStudio(reopened, username, password);
        await openArchive(reopened);
        const [revision] = await Promise.all([
            reopened.waitForResponse(response => response.url().endsWith('/api/archive/get')),
            reopened.getByRole('button', {name: 'Open · Road'}).first().click(),
        ]);
        assert.equal(revision.status(), 200);
        assert.equal((await revision.json()).entry.revision, archive.entry.revision);
        await reopened.locator('#server-tools:not([open])').waitFor();
        const roundtrip = JSON.parse(await download(reopened, 156, 17));
        assert.equal(roundtrip.geometry.name, saved.geometry.name);
        assert.equal(roundtrip.geometry.reach, saved.geometry.reach);
        await shot(reopened, '10-server-archive-reopened');

        // A slow refresh must not offer clickable actions for the previous list.
        let staleActions;
        await reopened.route('**/api/archive/list', async route => {
            staleActions = await reopened.locator('#server-tools li button:enabled').count();
            await shot(reopened, '10-server-archive-refresh');
            await route.continue();
        }, {times: 1});
        await openArchive(reopened);
        assert.equal(staleActions, 0, 'Stale archive actions available during refresh');
        await reopened.getByRole('button', {name: 'Start from template · Road'}).first().click();
        await reopened.locator('#server-tools:not([open])').waitFor();
        const copy = JSON.parse(await download(reopened, 156, 17));
        assert.deepEqual(copy, roundtrip);
        await shot(reopened, '10-server-template-copy');

        await openArchive(reopened);
        const [result, step] = await Promise.all([
            reopened.waitForResponse(response => response.url().endsWith('/api/step-build'), {timeout: 180000}),
            reopened.waitForEvent('download', {timeout: 180000}),
            reopened.locator('#server-step').click(),
        ]);
        assert.equal(result.status(), 200);
        const model = await result.json();
        assert.equal(model.backend, 'ocp');
        assert.ok(model.solid_count > 0);
        const bytes = await fs.readFile(await step.path());
        assert.match(bytes.toString('utf8', 0, 60), /^ISO-10303-21;/);
        await step.saveAs(path.join(output, 'model.step'));
        await shot(reopened, '11-server-cad-exported');

        if (secondUser) {
            assert.equal(await reopened.evaluate(() => localStorage.getItem('bikecraft.recent-projects.v1')), null);
            const staleTab = await fresh.newPage();
            await staleTab.goto(entry.href);
            await ready(staleTab);
            await reopened.getByRole('link', {name: `Account · ${username}`}).click();
            await reopened.locator('[data-action="logout"] button').click();
            await reopened.locator('[data-action="login"]').waitFor();
            await staleTab.waitForURL(url => url.pathname === '/account');
            await staleTab.close();
            await openStudio(reopened, secondUser, password);
            await openArchive(reopened);
            await reopened.getByText('The archive is empty.').waitFor();
            assert.equal(await reopened.getByRole('button', {name: 'Open · Road'}).count(), 0);
            await shot(reopened, '12-account-isolation');
        }

        const proof = {reopened: true, templateCopy: true, reach: saved.geometry.reach, pdfBytes: pdf.length,
            stepSolids: model.solid_count, stepBytes: bytes.length, authenticated: !!password,
            namedAccount: !!username, isolatedArchive: !!secondUser};
        await fs.writeFile(path.join(output, 'result.json'), JSON.stringify(proof, null, 2));
        console.log(JSON.stringify(proof));
    } finally {
        await browser.close();
    }
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
