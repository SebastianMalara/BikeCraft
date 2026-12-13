(() => {
    const account = document.querySelector('meta[name=bikecraft-account]')?.content;
    const named = account !== undefined;
    const sessionHeaders = named ? {'X-BikeCraft-Intent': 'studio', 'X-BikeCraft-Account': account} : {};
    if (named) {
        const channel = typeof BroadcastChannel === 'function' ? new BroadcastChannel('bikecraft-account') : null;
        channel?.addEventListener('message', () => location.replace('/account'));
        window.addEventListener('pageshow', event => { if (event.persisted) location.reload(); });
    }
    const panel = document.createElement('details');
    panel.id = 'server-tools';
    panel.hidden = true;
    const summary = panel.appendChild(document.createElement('summary'));
    const controls = panel.appendChild(document.createElement('fieldset'));
    const status = panel.appendChild(document.createElement('p'));
    status.role = 'status';
    const list = panel.appendChild(document.createElement('ul'));
    document.body.append(panel);

    const words = {
        it: ['Archivio e CAD', 'Account', 'Apri un progetto e applica le modifiche.', 'Operazione in corso…', 'Ricarica Studio e riprova.'],
        en: ['Archive and CAD', 'Account', 'Open a project and apply any pending edits.', 'Working…', 'Reload Studio and try again.'],
        de: ['Archiv und CAD', 'Konto', 'Öffnen Sie ein Projekt und übernehmen Sie offene Änderungen.', 'Bitte warten…', 'Laden Sie Studio neu und versuchen Sie es erneut.'],
        es: ['Archivo y CAD', 'Cuenta', 'Abre un proyecto y aplica los cambios pendientes.', 'En curso…', 'Recarga Studio e inténtalo de nuevo.'],
        fr: ['Archives et CAO', 'Compte', 'Ouvrez un projet et appliquez les modifications en cours.', 'En cours…', 'Rechargez Studio et réessayez.'],
        pt: ['Arquivo e CAD', 'Conta', 'Abra um projeto e aplique as alterações pendentes.', 'A processar…', 'Recarregue o Studio e tente novamente.'],
    };
    let copy;
    let labels;
    let wake;
    let pending;
    let next;
    let query = '';

    function exchange(input) {
        return new Promise((resolve, reject) => {
            if (!wake || pending) return reject(new Error(copy[4]));
            const timer = setTimeout(() => {
                pending = undefined;
                reject(new Error(copy[4]));
            }, 10000);
            pending = {input, finish: value => {
                clearTimeout(timer);
                resolve(value);
            }};
            wake();
        });
    }

    async function documentToSend(request = '') {
        const raw = await exchange(request);
        if (!raw) throw new Error(copy[2]);
        return JSON.parse(raw);
    }

    async function request(url, payload, headers = sessionHeaders) {
        const options = {headers, mode: 'same-origin', cache: 'no-store'};
        if (payload !== undefined) {
            options.method = 'POST';
            options.headers = {...headers, 'Content-Type': 'application/json'};
            options.body = JSON.stringify(payload);
        }
        try {
            const response = await fetch(url, options);
            const json = await response.json();
            if (!response.ok) throw new Error(json.error || copy[4]);
            return json;
        } catch (error) {
            if (error instanceof SyntaxError) throw new Error(copy[4]);
            throw error;
        }
    }

    async function withSession(url, payload) {
        // The named account is pinned to the identity that received this page.
        // Basic and loopback launches use the existing Studio request token.
        const host = named && url.startsWith('/api/archive/') ? null : await request('/api/project');
        const headers = named ? sessionHeaders : {'X-BikeCraft-Token': host.token};
        return request(url, typeof payload === 'function' ? payload(host) : payload, headers);
    }

    async function run(action) {
        if (controls.disabled) return;
        controls.disabled = true;
        panel.setAttribute('aria-busy', 'true');
        status.textContent = copy[3];
        try {
            status.textContent = await action() || '';
        } catch (error) {
            status.textContent = error.message;
        } finally {
            controls.disabled = false;
            panel.removeAttribute('aria-busy');
        }
    }

    function button(parent, text, action, id) {
        const control = parent.appendChild(document.createElement('button'));
        control.type = 'button';
        control.textContent = text;
        if (id) control.id = id;
        control.addEventListener('click', () => run(action));
        return control;
    }

    async function refresh(before) {
        if (!before) list.replaceChildren();
        const result = await withSession('/api/archive/list', {query, ...(before ? {before} : {})});
        for (const entry of result.entries) {
            const row = list.appendChild(document.createElement('li'));
            const revision = row.appendChild(document.createElement('span'));
            revision.textContent = [entry.name, entry.archived_at, entry.note].filter(Boolean).join(' · ');
            for (const [label, prefix] of [['archive.open', ''], ['template_use_archive', 'template:']]) {
                button(row, labels[label], async () => {
                    const {document} = await withSession('/api/archive/get', {revision: entry.revision});
                    if (!await exchange(prefix + JSON.stringify(document))) throw new Error(copy[4]);
                    panel.open = false;
                }).setAttribute('aria-label', labels[label] + ' · ' + entry.name);
            }
        }
        next = result.next_before;
        document.getElementById('server-archive-more').hidden = !next;
        return list.children.length ? '' : labels['archive.empty'];
    }

    async function saveRevision(note) {
        const {created} = await withSession('/api/archive/save', {document: await documentToSend(), note});
        await refresh();
        return labels[created ? 'archive.saved' : 'archive.alreadySaved'];
    }

    async function cad(route) {
        const payload = route === '/api/step-build' ? await documentToSend('step') : {document: await documentToSend()};
        const result = await withSession(route, host => ({...payload, core: host.core}));
        if (!/^\/download\/[A-Za-z0-9_-]+\/(?:step-ocp|freecad)$/.test(result.download)) throw new Error(copy[4]);
        const download = window.document.createElement('a');
        download.href = result.download;
        download.click();
    }

    const language = new URLSearchParams(location.search).get('lang')?.toLowerCase();
    copy = words[language] || words.it;
    const textReady = fetch('./selfhost-tools-text.json').then(response => response.json());
    const render = async () => {
        const text = await textReady;
        const code = window.bikecraftLangCode || language || 'it';
        labels = text[code] || text.it;
        copy = words[code] || words.it;
        summary.textContent = copy[0];
        if (named) {
            const link = controls.appendChild(document.createElement('a'));
            link.href = '/account';
            link.textContent = copy[1] + ' · ' + account;
        }
        const note = controls.appendChild(document.createElement('input'));
        note.maxLength = 120;
        note.placeholder = labels['archive.note'];
        note.setAttribute('aria-label', labels['archive.note']);
        button(controls, labels['archive.save'], async () => {
            const message = await saveRevision(note.value);
            note.value = '';
            return message;
        }, 'server-archive-save');
        const search = controls.appendChild(document.createElement('input'));
        search.type = 'search';
        search.maxLength = 120;
        search.placeholder = labels['archive.search'];
        search.setAttribute('aria-label', labels['archive.search']);
        button(controls, labels['archive.search'], () => {
            query = search.value;
            return refresh();
        });
        button(controls, labels['archive.more'], () => refresh(next), 'server-archive-more').hidden = true;
        button(controls, labels['build.step'], () => cad('/api/step-build'), 'server-step');
        button(controls, labels['freecad.download'], () => cad('/api/freecad-build'), 'server-freecad');
        panel.hidden = false;
        panel.addEventListener('toggle', () => {
            if (panel.open) run(() => refresh());
        });
    };
    // Cache the private rack for synchronous inspector reads. Serialize writes
    // and keep a failed draft exportable without overwriting a newer tab.
    const stockUrl = '/api/tenant/stock';
    let stock, version, saving = false, failed = false;
    if (named) {
        request(stockUrl, {}).then(data => {
            version = data.version;
            stock = JSON.stringify(data['bikecraft.stock.v1']);
            wake?.();
        }).catch(() => { failed = true; wake?.(); });
        window.addEventListener('beforeunload', event => {
            if (saving || (failed && stock !== undefined)) {
                event.preventDefault();
                event.returnValue = true;
            }
        });
    }
    async function flushStock() {
        saving = true;
        try {
            let sent;
            do {
                sent = stock;
                const result = await request(stockUrl, {version, update: JSON.parse(sent)});
                version = result.version;
            } while (sent !== stock);
        } catch {
            failed = true;
        } finally {
            saving = false;
            wake?.();
        }
    }
    window.bikecraftServerTools = {
        named,
        toastInset() { return panel.hidden ? 0 : window.innerHeight - panel.getBoundingClientRect().top + 8; },
        getStock() { return stock; },
        stockFailed() { return failed; },
        setStock(value) {
            if (stock === undefined || failed) return false;
            stock = value;
            if (!saving) flushStock();
            return true;
        },
        connect(repaint) {
            wake = repaint;
            render().catch(() => {
                panel.hidden = false;
                summary.textContent = copy[0];
                status.textContent = copy[4];
            });
        },
        open(saveTemplate) {
            panel.open = true;
            summary.focus();
            if (saveTemplate) run(() => saveRevision(''));
        },
        take() { return pending?.input; },
        finish(value) {
            const request = pending;
            pending = undefined;
            request?.finish(value);
        },
    };
})();
