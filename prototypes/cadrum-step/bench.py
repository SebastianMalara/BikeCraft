"""Export timing, plan JSON -> STEP, N runs each: cadrum binary vs `python -m bikecraft.step_ocp`.

Reports min / median wall time and median CPU time (user+sys, less sensitive to a loaded machine).
Usage: python bench.py [-n 5] case [case ...]   (cases are in <archive>/cadrum/plans/<case>.json)
"""
import argparse
import os
import statistics
import subprocess
import time
from pathlib import Path

ARCHIVE = Path(os.environ.get("ARCHIVE", "/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes"))
REPO = Path(__file__).resolve().parents[2]
PY = ARCHIVE / "cadrum/venv/bin/python"
BIN = Path(os.environ.get("CARGO_TARGET_DIR", ARCHIVE / "target-cadrum")) / "release/cadrum-step"
OUT = ARCHIVE / "cadrum/bench"


def timed(cmd, env):
    t = time.perf_counter()
    proc = subprocess.Popen(cmd, cwd=REPO, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    _, status, usage = os.wait4(proc.pid, 0)
    return time.perf_counter() - t, usage.ru_utime + usage.ru_stime, os.waitstatus_to_exitcode(status)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("-n", type=int, default=5)
    ap.add_argument("cases", nargs="+")
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, PYTHONPATH="src",
               BIKECRAFT_CORE_BINARY=str(ARCHIVE / "target-core/release/bikecraft-core-cli"))
    print(f"load average {os.getloadavg()[0]:.1f} ({os.cpu_count()} cores)")
    for case in args.cases:
        plan = ARCHIVE / "cadrum/plans" / f"{case}.json"
        rows = {"step_ocp": [], "cadrum": []}
        for _ in range(args.n):
            for name, cmd in (("step_ocp", [str(PY), "-m", "bikecraft.step_ocp", str(plan), str(OUT / "o.step")]),
                              ("cadrum", [str(BIN), str(plan), str(OUT / "o.cadrum.step")])):
                (OUT / "o.step").unlink(missing_ok=True)
                wall, cpu, code = timed(cmd, env)
                assert code == 0, (name, code)
                rows[name].append((wall, cpu))
        for name, data in rows.items():
            walls, cpus = [w for w, _ in data], [c for _, c in data]
            print(f"{case:<22} {name:<9} wall min {min(walls):6.2f} s  median {statistics.median(walls):6.2f} s   "
                  f"cpu median {statistics.median(cpus):6.2f} s")


if __name__ == "__main__":
    main()
