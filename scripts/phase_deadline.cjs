// One deadline for a whole phase: the phase function races a single timer on a
// monotonic clock (performance.now()). Inside the phase function there are
// plain awaits; the current step's name lives in a variable updated through
// mark(), which also refuses to start another step after the deadline. When
// the deadline wins, the page is closed at once so nothing keeps working, and
// the error names the phase, the budget, the elapsed time and the last step,
// plus any status or refusal already read (cached through cache(), never a new
// browser call). The losing promise's rejection is caught and kept as the
// error's cause. A phase that finishes after the deadline fails too. Errors
// that arrive before the deadline keep their own message.
'use strict';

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
            try { await page.close(); } catch {} // nothing keeps working
            await new Promise(resolve => setImmediate(resolve)); // flush the losers' rejections
            if (cause && !error.cause) error.cause = cause;
            throw error;
        }
        clearTimeout(timer);
        const ms = elapsed();
        if (ms > budgetMs) {
            try { await page.close(); } catch {}
            throw timeout('after the phase finished');
        }
        return {value, ms};
    })();
}

module.exports = {phase};
