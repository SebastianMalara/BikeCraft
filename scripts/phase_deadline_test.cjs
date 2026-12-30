// Test of the phase deadline helper on its own, no browser. Run with node:
//   node scripts/phase_deadline_test.cjs
// Covers: a step that never returns, a step that ends late, a rejection before
// and after the deadline (with the cause kept), a file read that stays
// pending, a close that never resolves, a close that rejects (noted in the
// error), and that no timeout becomes its own cause. Checks prompt failure
// (within 200 ms of the budget, or budget + close limit + 200 ms when the
// close is bounded), that the page close is attempted when the deadline wins,
// that no later step runs, and that no rejection is left unhandled.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { execSync } = require('node:child_process');
const { phase, CLOSE_MS } = require('./phase_deadline.cjs');

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));

async function main() {
    const unhandled = [];
    process.on('unhandledRejection', error => unhandled.push(error && error.message));
    const fakePage = (close = async () => {}) => ({ closed: 0, close: async function () { this.closed += 1; return close(); } });

    // 1. A step that never returns: the deadline wins promptly, names the phase
    // and the last step, and the page close is attempted at once.
    {
        const page = fakePage();
        const t0 = performance.now();
        await assert.rejects(
            phase(page, 'never', 100, async mark => {
                mark('the step that never returns');
                await new Promise(() => {});
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the never phase exceeded its 100 ms budget/);
                assert.match(error.message, /last step "the step that never returns"/);
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 300, `prompt failure within 200 ms of the budget, took ${Math.round(took)} ms`);
        assert.equal(page.closed, 1, 'the page close is attempted at once');
        console.log(`ok 1 never-returning step fails in ${Math.round(took)} ms, close attempted`);
    }

    // 2. A step that ends late: the work finishes after the budget (the event
    // loop is blocked past it, so the resolution beats the timer callback) and
    // the phase still fails, naming the phase and the last step.
    {
        const page = fakePage();
        await assert.rejects(
            phase(page, 'late', 100, async mark => {
                mark('the busy step');
                const end = performance.now() + 150;
                while (performance.now() < end) {} // block the loop past the deadline
                return 42;
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the late phase exceeded its 100 ms budget after the phase finished/);
                assert.match(error.message, /last step "the busy step"/);
                return true;
            });
        assert.equal(page.closed, 1);
        console.log('ok 2 a phase that finishes after the deadline fails too');
    }

    // 3. A step that rejects before the deadline keeps its own message and the
    // helper does not close the page.
    {
        const page = fakePage();
        await assert.rejects(
            phase(page, 'own', 1000, async mark => {
                mark('the failing step');
                await sleep(10);
                throw new Error('own message');
            }),
            error => {
                assert.equal(error.message, 'own message');
                assert.equal(error.phaseTimeout, undefined);
                return true;
            });
        assert.equal(page.closed, 0, 'no deadline, no forced close');
        console.log('ok 3 an error before the deadline keeps its own message');
    }

    // 4. A rejection that arrives while the bounded close runs is kept as the
    // error's cause.
    {
        const page = fakePage(async () => { await sleep(50); }); // close finishes at ~budget+50
        let caught;
        await assert.rejects(
            phase(page, 'cause', 100, async mark => {
                mark('the slow failing step');
                await sleep(120); // rejects while the close is still running
                throw new Error('late rejection');
            }),
            error => {
                caught = error;
                assert.equal(error.phaseTimeout, true);
                return true;
            });
        assert.ok(caught.cause, 'the losing rejection is kept as cause');
        assert.equal(caught.cause.message, 'late rejection');
        console.log('ok 4 the losing rejection is kept as cause');
    }

    // 5. A file read that stays pending (a FIFO with no writer): the deadline
    // wins promptly, the close is attempted, and the step after the read never
    // runs.
    {
        const fifo = `/tmp/phase-deadline-test-${process.pid}.fifo`;
        execSync(`rm -f ${fifo} && mkfifo ${fifo}`);
        const page = fakePage();
        let laterStepRan = false;
        const t0 = performance.now();
        await assert.rejects(
            phase(page, 'pending-read', 100, async mark => {
                mark('reading the pending file');
                await fs.readFile(fifo, 'utf8'); // stays pending: no writer
                mark('the step after the read');
                laterStepRan = true;
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the pending-read phase exceeded its 100 ms budget/);
                assert.match(error.message, /last step "reading the pending file"/);
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 300, `prompt failure, took ${Math.round(took)} ms`);
        assert.equal(page.closed, 1);
        // Release the pending read so the process can exit; the step after it
        // must still not run (mark refuses past the deadline).
        execSync(`cat /dev/null > ${fifo}`);
        await sleep(50);
        assert.equal(laterStepRan, false, 'no later step runs after the deadline');
        execSync(`rm -f ${fifo}`);
        await sleep(50);
        assert.deepEqual(unhandled, [], 'no unhandled rejection');
        console.log(`ok 5 a pending file read fails in ${Math.round(took)} ms, no later step runs`);
    }

    // 6. A close that never resolves: the close is waited for at most CLOSE_MS,
    // then the phase error arrives with its own message — within budget +
    // CLOSE_MS + 200 ms — and the expiry is noted in the error.
    {
        const page = { closed: 0, close: function () { this.closed += 1; return new Promise(() => {}); } };
        const t0 = performance.now();
        await assert.rejects(
            phase(page, 'stubborn-close', 100, async mark => {
                mark('the step that never returns');
                await new Promise(() => {});
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the stubborn-close phase exceeded its 100 ms budget/);
                assert.match(error.message, new RegExp(`page close did not finish within ${CLOSE_MS} ms`));
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 100 + CLOSE_MS + 200, `error within budget + close limit + 200 ms, took ${Math.round(took)} ms`);
        assert.ok(took >= CLOSE_MS, 'the close was given its full limit first');
        assert.equal(page.closed, 1);
        console.log(`ok 6 a close that never resolves still fails in ${Math.round(took)} ms, expiry noted`);
    }

    // 7. A close that rejects: the rejection is noted in the phase error,
    // never hidden, and kept as the close error.
    {
        const page = { closed: 0, close: function () { this.closed += 1; return Promise.reject(new Error('close says no')); } };
        await assert.rejects(
            phase(page, 'rejecting-close', 100, async mark => {
                mark('the step that never returns');
                await new Promise(() => {});
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /page close rejected: close says no/);
                return true;
            });
        assert.equal(page.closed, 1);
        console.log('ok 7 a rejected close is noted in the error, never hidden');
    }

    // 8. No timeout becomes its own cause: a phase-timeout error thrown by the
    // work itself is not attached as its own cause.
    {
        const page = fakePage();
        let caught;
        await assert.rejects(
            phase(page, 'self-cause', 1000, async () => {
                const error = new Error('timeout thrown by the work itself');
                error.phaseTimeout = true;
                throw error;
            }),
            error => { caught = error; return true; });
        assert.equal(caught.phaseTimeout, true);
        assert.equal(caught.cause, undefined, 'a timeout is never its own cause');
        console.log('ok 8 no timeout becomes its own cause');
    }

    await sleep(100);
    assert.deepEqual(unhandled, [], 'no unhandled rejection anywhere');
    console.log('phase_deadline_test: all 8 cases passed');
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
