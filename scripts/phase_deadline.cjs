// One deadline for a whole phase: the phase function races a single timer on a
// monotonic clock (performance.now()). Inside the phase function there are
// plain awaits; the current step's name lives in a variable updated through
// mark() before each command, and mark() also refuses to start a command after
// the deadline. When the deadline wins, the page close is started at once but
// waited for at most CLOSE_MS — a browser that no longer answers cannot hold
// the error back — and a rejected close is noted in the error, never hidden.
// The error names the phase, the budget, the elapsed time and the last step,
// plus any status or refusal already read (cached through cache(), never a new
// browser call). The losing promise's rejection is caught and kept as the
// error's cause — never a timeout as its own cause. A phase that finishes
// after the deadline fails too. Errors that arrive before the deadline keep
// their own message. Elapsed time is compared unrounded and rounded only in
// text. The script ends with process.exit(), and Playwright kills the launched
// browser's process group in its own process 'exit' handler
// (playwright-core/lib/coreBundle.js:8710-8712, 8809, 8848), so no cleanup
// code is needed here.
'use strict';

// Measured on the busy build Mac (1-minute load average): a browser close
// takes more than 1 s once the load is above 47 and completes below 37, so
// the old 1 s bound failed 20 of 20 otherwise green smoke runs at load
// 82-176. 5 s covers the observed range with margin; a close that never
// ends still fails after it.
const CLOSE_MS = 5000;

// Start the close, wait at most ms for it, then report in any case. The result
// tells closed, rejected and expired apart; a rejection keeps its error.
const closeWithLimit = async (closer, ms = CLOSE_MS) => {
    let timer;
    const limit = new Promise(resolve => { timer = setTimeout(() => resolve({ status: 'expired' }), ms); });
    const result = await Promise.race([
        Promise.resolve().then(closer).then(
            () => ({ status: 'closed' }),
            error => ({ status: 'rejected', error })),
        limit,
    ]);
    clearTimeout(timer);
    return result;
};

function phase(page, name, budgetMs, run) {
    const t0 = performance.now();
    const state = { step: 'start', read: '' };
    const elapsedMs = () => performance.now() - t0;     // unrounded, for comparisons
    const elapsedText = () => Math.round(elapsedMs());  // rounded only in text
    const timeout = where => {
        const error = new Error(
            `the ${name} phase exceeded its ${budgetMs} ms budget ${where} ` +
            `(${elapsedText()} ms elapsed, last step "${state.step}"${state.read ? `, last read: ${state.read}` : ''})`);
        error.phaseTimeout = true;
        return error;
    };
    const mark = label => {
        state.step = label;
        if (elapsedMs() > budgetMs) throw timeout(`at step "${label}"`);
    };
    const cache = text => {
        if (text) state.read = text;
        return text;
    };
    const noteClose = (error, close) => {
        if (close.status === 'rejected') error.message += ` (page close rejected: ${close.error && close.error.message})`;
        else if (close.status === 'expired') error.message += ` (page close did not finish within ${CLOSE_MS} ms)`;
        return error;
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
            noteClose(error, await closeWithLimit(() => page.close()));
            // Capture window: rejections are attached until this flush after the
            // bounded close; later ones are still observed by work.catch above.
            await new Promise(resolve => setImmediate(resolve));
            if (cause && cause !== error && !cause.phaseTimeout && !error.cause) error.cause = cause;
            throw error;
        }
        clearTimeout(timer);
        const ms = elapsedMs();
        if (ms > budgetMs) {
            throw noteClose(timeout('after the phase finished'), await closeWithLimit(() => page.close()));
        }
        return { value, ms: Math.round(ms) };
    })();
}

module.exports = { phase, closeWithLimit, CLOSE_MS };
