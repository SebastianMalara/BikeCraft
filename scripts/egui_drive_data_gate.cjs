// Gate for the late drivetrain data, run by release_online.py --no-deploy against the local
// server only: one cold configurator open, one wrong-body-then-Retry case (the wrong body is
// the real file plus one newline: valid schema, other bytes, so only integrity refuses it),
// one old-index case (same-schema other bytes behind the old address are refused, Retry
// recovers when the right ones are back). Proxy pattern of app/tests/deferred-panels-web.cjs.
const assert = require('node:assert/strict'), http = require('node:http');
const { chromium } = require('playwright');
const base = process.argv[2];
const dataPath = /\/parts\/drive_config_v1\.[0-9a-f]{12}\.json$/, oldPath = /\/parts\/drive_config_v1\.json$/;
const snippetPath = /\/snippets\/[^/]+\/[^/]+\.js$/;
async function main() {
    const asked = { hashed: 0, alternate: 0 };
    let wrong = false, oldIndex = false, hashed = '';
    const server = http.createServer(async (req, res) => {
        const path = new URL(req.url, base).pathname;
        let url = req.url.slice(1);
        if (oldIndex && oldPath.test(path) && hashed) url = hashed;
        const upstream = await fetch(new URL(url, base));
        let body = Buffer.from(await upstream.arrayBuffer());
        if (oldIndex && snippetPath.test(path)) {
            // An old index asks the old, unhashed address; its digest is the real file's.
            const text = body.toString(), m = text.match(/parts\/drive_config_v1\.[0-9a-f]{12}\.json/);
            if (m) { hashed = path.slice(0, path.indexOf('/snippets/') + 1) + m[0]; body = Buffer.from(text.replace(m[0], 'parts/drive_config_v1.json')); }
        }
        if (req.method === 'GET' && (dataPath.test(path) || oldPath.test(path))) {
            if (wrong) { wrong = false; body = Buffer.concat([body, Buffer.from('\n')]); }
            asked[oldPath.test(path) ? 'alternate' : 'hashed']++;
        }
        res.writeHead(upstream.status, { 'content-type': upstream.headers.get('content-type') || 'application/octet-stream' });
        res.end(body);
    });
    await new Promise(r => server.listen(0, '127.0.0.1', r));
    const url = `http://127.0.0.1:${server.address().port}/`, browser = await chromium.launch();
    try {
        const open = async () => {
            const page = await browser.newPage({ viewport: { width: 1650, height: 962 } });
            await page.goto(`${url}?screen=work&lang=en&panel=drive_wizard`);
            await page.waitForFunction(() => window.bikecraftFirstFrame, null, { timeout: 120000 });
            return page;
        };
        const chain = p => p.locator('#studio-tree [aria-label="Chain"]').first().waitFor({ state: 'attached', timeout: 60000 });
        const failed = p => p.waitForFunction(() => /could not be loaded/i.test(document.querySelector('[role=alert]')?.textContent || ''), null, { timeout: 60000 });
        const retry = p => p.locator('#studio-tree [aria-label="Try again"]').first().evaluate(e => e.click());
        await chain(await open()); // cold open: module and data load, the configurator opens
        assert.deepEqual(asked, { hashed: 1, alternate: 0 }, 'cold open one fetch');
        wrong = true; // wrong body: the real file plus one newline, then Retry
        const page = await open();
        await failed(page);
        await retry(page);
        await chain(page);
        assert.deepEqual(asked, { hashed: 3, alternate: 0 }, 'cold open one fetch, wrong body and Retry two');
        oldIndex = true; wrong = true; // old index: other bytes of the same schema at the old address, then the right ones
        const old = await open();
        await failed(old);
        await retry(old);
        await chain(old);
        assert.deepEqual(asked, { hashed: 3, alternate: 2 }, 'alternate address refused once, Retry recovered');
        console.log('drive data gate: cold open, wrong-body Retry and alternate-path Retry passed');
    } finally {
        await browser.close();
        server.closeAllConnections(); server.close();
    }
}
main().catch(e => { console.error(e); process.exit(1); });
