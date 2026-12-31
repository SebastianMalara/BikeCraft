// Gate for the late drivetrain data, run by release_online.py --no-deploy against the local
// server only: one cold configurator open, one wrong-body-then-Retry case (proxy pattern of
// app/tests/deferred-panels-web.cjs).
const assert = require('node:assert/strict'), http = require('node:http');
const { chromium } = require('playwright');
const base = process.argv[2], dataPath = /\/parts\/drive_config_v1\.[0-9a-f]{12}\.json$/;
async function main() {
    let asked = 0, wrong = false;
    const server = http.createServer(async (req, res) => {
        const upstream = await fetch(new URL(req.url.slice(1), base));
        let body = Buffer.from(await upstream.arrayBuffer());
        if (req.method === 'GET' && dataPath.test(new URL(req.url, base).pathname)) {
            if (wrong) { wrong = false; body = Buffer.from('{}'); }
            asked++;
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
        await chain(await open()); // cold open: module and data load, the configurator opens
        wrong = true; // wrong body, then Retry
        const page = await open();
        await page.waitForFunction(() => /could not be loaded/i.test(document.querySelector('[role=alert]')?.textContent || ''), null, { timeout: 60000 });
        await page.locator('#studio-tree [aria-label="Try again"]').first().evaluate(e => e.click());
        await chain(page);
        assert.equal(asked, 3, 'cold open one fetch, wrong body and Retry two');
        console.log('drive data gate: cold configurator open and wrong-body Retry passed');
    } finally {
        await browser.close();
        server.closeAllConnections(); server.close();
    }
}
main().catch(e => { console.error(e); process.exit(1); });
