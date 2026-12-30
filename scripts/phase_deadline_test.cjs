// Test of the phase deadline helper on its own, no browser. Run with node:
//   node scripts/phase_deadline_test.cjs
// Covers: a step that never returns, a step that ends late, a step that
// rejects before and after the deadline, and a file read that stays pending.
// Checks prompt failure (within 200 ms of the budget), that the page is closed
// when the deadline wins, that no later step runs, and that no rejection is
// left unhandled.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { execSync, spawn } = require('node:child_process');
const { phase } = require('./phase_deadline.cjs');

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));

async function main() {
    const unhandled = [];
    process.on('unhandledRejection', error => unhandled.push(error && error.message));
    const fakePage = () => ({ closed: 0, close: async function () { this.closed += 1; } });

    // 1. A step that never returns: the deadline wins promptly, names the phase
    // and the last step, and closes the page at once.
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
        assert.equal(page.closed, 1, 'the page is closed at once');
        console.log(`ok 1 never-returning step fails in ${Math.round(took)} ms, page closed`);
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
    // page is not closed by the helper.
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

    // 4. A step that rejects after the deadline: the deadline error wins, the
    // late rejection is caught (kept as cause when it has arrived) and never
    // left unhandled.
    {
        const page = fakePage();
        const t0 = performance.now();
        let caught;
        await assert.rejects(
            phase(page, 'late-reject', 100, async mark => {
                mark('the slow failing step');
                await sleep(150);
                throw new Error('late rejection');
            }),
            error => {
                caught = error;
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the late-reject phase exceeded its 100 ms budget/);
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 300, `prompt failure, took ${Math.round(took)} ms`);
        await sleep(250); // let the late rejection arrive and be observed
        assert.deepEqual(unhandled, [], 'no unhandled rejection');
        console.log(`ok 4 a rejection after the deadline is caught, failure in ${Math.round(took)} ms`);
    }

    // 5. A file read that stays pending (a FIFO with no writer): the deadline
    // wins promptly, the page is closed, and the step after the read never runs.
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

    await sleep(100);
    assert.deepEqual(unhandled, [], 'no unhandled rejection anywhere');

    // 6. A page whose close never resolves: the close is waited for at most
    // 1 s, then the phase error arrives with its own message — within budget
    // + 1.2 s — and nothing is left unhandled.
    {
        const page = { close: () => new Promise(() => {}), browser: () => ({ process: () => null }) };
        const t0 = performance.now();
        await assert.rejects(
            phase(page, 'stubborn-close', 100, async mark => {
                mark('the step that never returns');
                await new Promise(() => {});
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the stubborn-close phase exceeded its 100 ms budget/);
                assert.match(error.message, /last step "the step that never returns"/);
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 100 + 1200, `error within budget + 1.2 s, took ${Math.round(took)} ms`);
        assert.ok(took >= 1000, 'the close was given its full 1 s limit first');
        console.log(`ok 6 a close that never resolves still fails in ${Math.round(took)} ms`);
    }

    // 7. When the close does not finish in time the browser process is killed:
    // a real child of ours, stopped with SIGSTOP like a browser that no longer
    // answers, must be dead after the phase error.
    {
        const child = spawn('sleep', ['30']);
        process.kill(child.pid, 'SIGSTOP');
        const exited = new Promise(resolve => child.once('exit', resolve));
        const page = { close: () => new Promise(() => {}), browser: () => ({ process: () => child }) };
        const t0 = performance.now();
        await assert.rejects(
            phase(page, 'kill', 100, async mark => {
                mark('the step that never returns');
                await new Promise(() => {});
            }),
            error => {
                assert.equal(error.phaseTimeout, true);
                assert.match(error.message, /the kill phase exceeded its 100 ms budget/);
                return true;
            });
        const took = performance.now() - t0;
        assert.ok(took < 100 + 1200, `took ${Math.round(took)} ms`);
        await Promise.race([exited, sleep(2000)]);
        assert.throws(() => process.kill(child.pid, 0), /ESRCH/, 'the browser process is killed');
        console.log(`ok 7 an uncloseable browser process is killed (error in ${Math.round(took)} ms)`);
    }

    await sleep(100);
    assert.deepEqual(unhandled, [], 'no unhandled rejection anywhere');
    console.log('phase_deadline_test: all 7 cases passed');
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
