// One deadline for a whole phase: the phase function races a single timer on a
// monotonic clock (performance.now()). Inside the phase function there are
// plain awaits; the current step's name lives in a variable updated through
// mark(), which also refuses to start another step after the deadline. When
// the deadline wins, the page close is started at once but waited for at most
// CLOSE_MS — a browser that no longer answers cannot hold the error back — and
// if the close does not finish in time the browser process is killed so
// nothing stays behind. The error names the phase, the budget, the elapsed
// time and the last step, plus any status or refusal already read (cached
// through cache(), never a new browser call). The losing promise's rejection
// is caught and kept as the error's cause. A phase that finishes after the
// deadline fails too. Errors that arrive before the deadline keep their own
// message.
'use strict';

const { execSync } = require('node:child_process');

const CLOSE_MS = 1000;

// The browser's own process id. Playwright used to expose browser.process();
// current versions do not, so fall back to this process's own children (the
// browser is launched as a direct child of the script).
const browserPid = browser => {
    try {
        const proc = browser && browser.process && browser.process();
        if (proc && proc.pid) return proc.pid;
    } catch {}
    try {
        const out = execSync('ps -eo pid=,ppid=,command=', { encoding: 'utf8' });
        for (const line of out.split('\n')) {
            const m = line.trim().match(/^(\d+)\s+(\d+)\s+(.*)$/);
            if (m && Number(m[2]) === process.pid && /chrome|chromium|headless_shell/i.test(m[3])) {
                return Number(m[1]);
            }
        }
    } catch {}
    return null;
};

const killProcess = browser => {
    const pid = browserPid(browser);
    if (pid) {
        try { process.kill(pid, 'SIGKILL'); } catch {}
    }
};

// Start the close, wait at most ms for it, then report in any case. When the
// close does not finish in time the browser process is killed so nothing stays
// behind. Returns true when the close finished (or failed) within the limit.
const closeWithLimit = async (closer, browser, ms = CLOSE_MS) => {
    let timer;
    const limit = new Promise(resolve => { timer = setTimeout(() => resolve(false), ms); });
    const result = await Promise.race([
        Promise.resolve().then(closer).then(() => true, () => true),
        limit,
    ]);
    clearTimeout(timer);
    if (!result) killProcess(browser);
    return result;
};

function phase(page, name, budgetMs, run) {
    const t0 = performance.now();
    const state = {step: 'start', read: ''};
    const elapsed = () => Math.round(performance.now() - t0);
    const timeout = where => {
        const error = new Error(
            `the ${name} phase exceeded its ${budgetMs} ms budget ${where} ` +
            `(${elapsed()} ms elapsed, last step "${state.step}"${state.read ? `, last read: ${state.read}` : ''})`);
        error.phaseTimeout = true;
        return error;
    };
    const mark = label => {
        state.step = label;
        if (elapsed() > budgetMs) throw timeout(`at step "${label}"`);
    };
    const cache = text => {
        if (text) state.read = text;
        return text;
    };
    const browserOf = () => {
        try { return page.browser(); } catch { return null; }
    };
    let timer;
    const deadline = new Promise((_, reject) => {
        timer = setTimeout(() => reject(timeout('before the phase finished')), budgetMs);
    });
    let cause;
    const work = Promise.resolve().then(() => run(mark, cache));
    work.catch(error => { cause = error; }); // the losing rejection is observed and kept
    return (async () => {
        let value;
        try {
            value = await Promise.race([work, deadline]);
        } catch (error) {
            clearTimeout(timer);
            if (!error.phaseTimeout) throw error; // its own message, before the deadline
            await closeWithLimit(() => page.close(), browserOf()); // bounded: the error is never held back
            await new Promise(resolve => setImmediate(resolve)); // flush the losers' rejections
            if (cause && !error.cause) error.cause = cause;
            throw error;
        }
        clearTimeout(timer);
        const ms = elapsed();
        if (ms > budgetMs) {
            await closeWithLimit(() => page.close(), browserOf());
            throw timeout('after the phase finished');
        }
        return {value, ms};
    })();
}

module.exports = { phase, closeWithLimit, browserPid, CLOSE_MS };
