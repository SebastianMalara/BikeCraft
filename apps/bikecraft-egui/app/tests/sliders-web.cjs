// Serve a split build outside the build lock. Pass the base URL and optional screenshot directory.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs/promises');
const [base, shots] = process.argv.slice(2);
const strings = require('../assets/i18n/shell-diagram-slide-fields.json');
const shard = '/sliding-dropouts-v1.json';
const picker = '&panel=from_catalog&view=rear_dropout';

async function exercise(browser, lang, theme, phone, scenario) {
    const size = phone ? {width:390,height:844} : {width:1650,height:962};
    const context = await browser.newContext({viewport:size, hasTouch:phone, isMobile:phone, colorScheme:theme});
    const page = await context.newPage();
    const seen = [], errors = [];
    const key = [phone ? 'phone' : 'desktop', theme, lang].join('-');
    const words = require('../assets/i18n/studio.' + lang + '.json');
    const pause = () => page.waitForTimeout(260);
    const shot = async name => {
        await pause();
        if (shots) await page.screenshot({path:path.join(shots, 'slider-' + key + '-' + name + '.png')});
    };
    const byName = name => page.locator('#studio-tree [aria-label=' + JSON.stringify(name) + ']').last();
    const click = async el => {
        await el.waitFor({state:'attached',timeout:8000});
        const r = await el.boundingBox();
        if (r && r.y > 0 && r.y + r.height < size.height && !phone) {
            await page.mouse.click(r.x + r.width / 2, r.y + r.height / 2, {delay:80});
        } else {
            // Operate off-screen controls through the same AccessKit action as a screen reader.
            await el.evaluate(n => n.click());
        }
        await pause();
    };
    const badges = async letters => {
        const rects = [];
        for (const letter of letters) {
            const badge = page.locator('#studio-tree button[aria-label^="' + letter + ' — "]').first();
            await badge.waitFor({state:'attached',timeout:8000});
            const b = await badge.boundingBox();
            assert(b && b.width >= (phone ? 28 : 24) && b.height >= (phone ? 28 : 24), key + letter);
            assert(b.x >= 0 && b.y >= 0 && b.x+b.width <= size.width && b.y+b.height <= size.height);
            for (const r of rects) assert(b.x+b.width <= r.x || r.x+r.width <= b.x || b.y+b.height <= r.y || r.y+r.height <= b.y, key + letter);
            rects.push(b);
        }
    };
    page.on('pageerror', e => errors.push(e.message));
    page.on('request', r => seen.push(new URL(r.url()).pathname));
    if (scenario === 'retry') {
        let tries = 0;
        await page.route('**' + shard, route => ++tries === 1 ? route.abort() :
            tries === 2 ? route.fulfill({body:'{}',contentType:'application/json'}) : route.continue());
    }
    try {
        await page.goto(base + '?screen=work&lang=' + lang + '&theme=' + theme + (scenario === 'startup' ? '' : picker));
        await page.waitForFunction(() => window.bikecraftFirstFrame);
        await page.waitForTimeout(850);
        if (scenario === 'startup') {
            assert(!seen.some(p => p === shard || p.includes('/parts/') || p.includes('/i18n/parts.')));
            console.log('Startup',JSON.stringify(seen.sort()));
            return;
        }
        if (scenario === 'retry') {
            for (const step of ['network','malformed']) {
                const retry = byName(require('../assets/i18n/shell-componenti.json')['parts.retry'][lang]);
                await retry.waitFor({state:'attached',timeout:8000});
                await shot(step);
                await click(retry);
            }
        }
        await badges('ABCDEF');
        await shot('picker');
        if (phone) {
            const variant = page.locator('#studio-tree [data-role="combobox"]').last();
            const r = await variant.boundingBox();
            await page.touchscreen.tap(r.x + r.width / 2, r.y + r.height / 2);
            const options = page.locator('#studio-tree [data-role="option"]');
            await options.first().waitFor({state:'attached',timeout:8000});
            await shot('variants');
            assert.equal(await options.count(), 19);
            const bounds = await options.evaluateAll(items => items.map(el => el.getBoundingClientRect()));
            assert(bounds.every(b => b.x >= 0 && b.right <= size.width && b.height >= 28), key + ' wrapped choices');
            await page.touchscreen.tap(bounds[0].x + 25, bounds[0].y + bounds[0].height / 2);
            await options.first().waitFor({state:'detached',timeout:8000});
            await shot('selected');
        }
        assert.equal(seen.filter(p => p === shard).length, scenario === 'retry' ? 3 : 1);
        await click(byName(words['rear.configure']));
        await shot('configured');
        await click(byName(strings['slide.wheel'][lang]));
        await shot('consent');
        const apply = byName(words['catalogPreset.apply']);
        assert(await apply.isEnabled(), key + ' consent');
        await click(apply);
        await shot('applied');
        await context.setOffline(true);
        await click(byName(strings['slide.open'][lang]));
        const slider = page.locator('#studio-tree [data-role="slider"][aria-label=' + JSON.stringify(words['rear.slider.position']) + ']');
        await slider.waitFor({state:'attached',timeout:8000});
        await badges('ABCDEF');
        await shot('panel');
        const position = page.locator('#studio-tree [data-role="textbox"][aria-label=' + JSON.stringify(words['rear.slider.position'].replace(/ \(mm\)$/, '')) + ']');
        assert.equal(await position.count(), 1, key + ' position name');
        assert.equal(await byName(words['rear.kickstand.on']).count(), 1, key + ' kickstand name');
        if (phone) {
            const targets = await page.locator('#studio-tree button[aria-label*=" — "][aria-label*=":"]').evaluateAll(nodes =>
                nodes.map(n => n.getBoundingClientRect()).filter(r => r.width > 100));
            assert(targets.length >= 5 && targets.every(r => r.height >= 28), key + ' result rows');
        }
        const value = () => slider.getAttribute('aria-valuenow',{timeout:5000});
        const expectPosition = async n => {
            await page.waitForFunction(([name, expected]) => [...document.querySelectorAll('#studio-tree [data-role="slider"]')]
                .some(el=>el.getAttribute('aria-label')===name && Number(el.getAttribute('aria-valuenow'))===expected),
                [words['rear.slider.position'], n],{timeout:8000});
        };
        if (lang === 'en' && theme === 'light') {
            const badge = page.locator('#studio-tree button[aria-label^="A — "]').first();
            await click(badge);
            await shot('linked');
            await page.keyboard.press('Escape');
            await page.waitForFunction(id => document.querySelector('canvas').getAttribute('aria-activedescendant') === id,
                await badge.getAttribute('id'), {timeout:5000});
            await shot('returned');
            await position.evaluate(el=>{el.focus(); el.value='25'; el.dispatchEvent(new Event('input',{bubbles:true}));});
            await pause();
            await page.keyboard.press('Enter');
            await shot('outside');
            assert.equal(await position.getAttribute('aria-invalid'), 'true');
            const recovery = page.locator('#studio-tree button[aria-label=' + JSON.stringify(strings['slide.rearward'][lang]) + ']').first();
            const r = await recovery.boundingBox();
            assert(r && r.y >= 0 && r.y+r.height <= size.height, key + ' visible endpoint recovery');
            await click(recovery);
            await expectPosition(7.5);
            await shot('recovered');
        }
        for (const [label, expected] of [['forward',-7.5],['mid',0],['rearward',7.5]]) {
            await click(byName(strings['slide.' + label][lang]));
            await expectPosition(expected);
            await badges('ABCDEF');
            await shot(label);
        }
        if (!phone && lang === 'it' && theme === 'light') {
            const box = await slider.boundingBox();
            const x = box.x + box.width/2, y = box.y + box.height/2;
            await page.mouse.move(x, y);
            await page.mouse.down();
            await page.mouse.move(x + 55, y, {steps:7});
            await page.mouse.up();
            await shot('drag');
            assert(Number(await value()) < 0);
            await slider.evaluate(el=>el.focus());
            await pause();
            await page.keyboard.press('End');
            await shot('end');
            await expectPosition(7.5);
            await page.keyboard.press('Home');
            await shot('home');
            await expectPosition(-7.5);
            const editor = position;
            await editor.evaluate(el=>{el.focus(); el.value='3,4'; el.dispatchEvent(new Event('input',{bubbles:true}));});
            await shot('numeric');
            await click(byName(words.apply || 'Applica'));
            await shot('confirmed');
            await expectPosition(3.4);
            await page.mouse.click(188,18,{delay:80}); // Undo
            await shot('undo');
            await expectPosition(0);
            await page.mouse.click(220,18,{delay:80}); // Redo
            await shot('redo');
            await expectPosition(3.4);
        }
        await click(byName(strings['slide.shell'][lang]));
        await badges('GHIJKLM');
        await shot('shell');
        if (!phone) {
            const badge = letter => page.locator('#studio-tree button[aria-label^="' + letter + ' — "]').first();
            const described = async letter => page.waitForFunction(l =>
                [...document.querySelectorAll('#studio-tree button[aria-describedby]')].some(el=>
                    el.getAttribute('aria-label')?.startsWith(l + ' — ') && el.getBoundingClientRect().width <= 32),
                letter,{timeout:8000});
            await badge('L').evaluate(el=>el.focus());
            await described('L');
            await page.keyboard.press('Tab');
            await described('M');
            const description = await badge('M').getAttribute('aria-describedby');
            assert(description, 'M reachable via Tab');
            const b = await badge('G').boundingBox();
            await page.mouse.move(b.x+12,b.y+12);
            await shot('focus');
            assert.equal(await badge('M').getAttribute('aria-describedby'),description);
        }
        if (lang === 'it' && scenario === 'retry') {
            const requests = seen.length;
            const [file] = await Promise.all([
                page.waitForEvent('download',{timeout:8000}), page.mouse.click(156,18,{delay:100}),
            ]);
            const data = await fs.readFile(await file.path());
            const saved = JSON.parse(data);
            assert.equal(saved.component_presets.rear_dropout.interfaces.motion,'horizontal');
            assert.equal(saved.frame.geometry.rear_triangle.dropouts.slider_position_mm,7.5);
            await shot('saved');
            await page.mouse.click(1618,173,{delay:80});
            await shot('closed');
            const [chooser] = await Promise.all([
                page.waitForEvent('filechooser',{timeout:8000}), page.mouse.click(124,18,{delay:100}),
            ]);
            await chooser.setFiles({name:'slider.json', mimeType:'application/json',buffer:data});
            await shot('offline');
            await page.mouse.click(227,52,{delay:75}); // Tubi
            await shot('tubes');
            await click(byName('Triangolo posteriore'));
            await shot('reopened');
            await expectPosition(7.5);
            await click(byName(strings['slide.mid'][lang]));
            await shot('resumed');
            await expectPosition(0);
            assert(!seen.slice(requests).includes(shard));
        }
        assert.deepEqual(errors,[]);
        console.log('OK', key, scenario);
    } finally {
        if (errors.length) console.error(errors);
        await context.close();
    }
}

(async () => {
    if (shots) await fs.mkdir(shots,{recursive:true});
    const browser = await chromium.launch({executablePath:process.env.CHROMIUM, args:process.platform === 'darwin' ? ['--use-angle=metal','--enable-gpu','--ignore-gpu-blocklist'] : ['--enable-unsafe-swiftshader']});
    try {
        await exercise(browser,'it','light',false,'startup');
        for (const lang of (process.env.LANGS || 'it en de es fr pt').split(' ')) {
            for (const phone of [false,true]) for (const theme of ['light','dark']) {
                await exercise(browser,lang,theme,phone,lang==='it' && theme==='dark' && !phone ? 'retry' : 'picker');
            }
        }
    } finally { await browser.close(); }
})().catch(e=>{ console.error(e); process.exitCode=1; });
