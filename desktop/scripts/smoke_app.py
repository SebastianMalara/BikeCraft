#!/usr/bin/env python3
"""Launch the assembled desktop application and verify the host and its lifetime.

The application runs for real, with its window, against temporary data,
settings and log folders. Through the application's test folder
(BIKECRAFT_DESKTOP_SMOKE_DIR) the test checks that

- the application starts its bundled host on a loopback port, with output in
  the application data folder, and that other local clients are refused;
- an edited project is exported by the application through the host, with the
  same code as the "Esporta 3D" menu: direct STEP always, FreeCAD and
  SolidCraft when asked for with --cad;
- a normal quit stops the host, and so does killing the application.

Standard library only. On Linux run it under a display (for example xvfb-run).
"""
import argparse
import http.client
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import zipfile


class SmokeFailure(AssertionError):
    pass


def check(condition, message):
    if not condition:
        raise SmokeFailure(message)
    print(f"  ok  {message}", flush=True)


def executable(app):
    app = Path(app).resolve()
    if app.suffix == ".app":
        binaries = [path for path in (app / "Contents" / "MacOS").iterdir() if path.is_file()]
        if len(binaries) != 1:
            raise SystemExit(f"Expected one executable in {app}/Contents/MacOS")
        return binaries[0]
    return app


def process_alive(pid):
    if sys.platform == "win32":
        output = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/NH"], capture_output=True, text=True).stdout
        return str(pid) in output
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    # A terminated child that nobody waited for still has a table entry.
    state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(state) and not state.startswith("Z")


def port_open(port):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.5):
            return True
    except OSError:
        return False


def wait_until(predicate, seconds, step=0.1):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(step)
    return predicate()


def read_json(path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


class App:
    def __init__(self, binary, work, runtime=None, name="run"):
        self.work = Path(work)
        self.smoke = self.work / f"smoke-{name}"
        self.smoke.mkdir(parents=True)
        environment = {key: value for key, value in os.environ.items() if not key.startswith("BIKECRAFT_")}
        environment.update(
            BIKECRAFT_DESKTOP_DATA_DIR=str(self.work / "data"),
            BIKECRAFT_DESKTOP_CONFIG_DIR=str(self.work / "config"),
            BIKECRAFT_DESKTOP_LOG_DIR=str(self.work / "logs"),
            BIKECRAFT_DESKTOP_SMOKE_DIR=str(self.smoke),
        )
        if runtime:
            environment["BIKECRAFT_DESKTOP_RUNTIME"] = str(Path(runtime).resolve())
        self.process = subprocess.Popen([str(binary)], env=environment, stdin=subprocess.DEVNULL)

    def wait_ready(self, seconds=150):
        def settled():
            state = read_json(self.smoke / "state.json")
            if self.process.poll() is not None:
                raise SmokeFailure(f"the application exited with status {self.process.returncode} before it was ready")
            return state if state and state["state"] in ("ready", "failed") else None

        state = wait_until(settled, seconds)
        if not state or state["state"] != "ready":
            raise SmokeFailure(f"the host did not become ready: {state}\n{self.log()}")
        return state

    def export(self, kind, destination, changes=None, seconds=900):
        result = self.smoke / "export-result.json"
        result.unlink(missing_ok=True)
        order = {"kind": kind, "path": str(destination)}
        if changes:
            order["changes"] = changes
        pending = self.smoke / "export.json.tmp"
        pending.write_text(json.dumps(order), encoding="utf-8")
        pending.rename(self.smoke / "export.json")
        outcome = wait_until(lambda: read_json(result), seconds, step=0.25)
        if not outcome:
            raise SmokeFailure(f"the {kind} export did not finish\n{self.log()[-3000:]}")
        return outcome

    def log(self):
        try:
            return (self.work / "logs" / "host.log").read_text(encoding="utf-8", errors="replace")
        except OSError:
            return ""

    def stop(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(30)


def refused(port):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    try:
        connection.request("GET", "/api/project")
        response = connection.getresponse()
        return response.status == 403 and json.loads(response.read()).get("code") == "desktop_session_required"
    finally:
        connection.close()


def verify_host(app, state):
    port = state["port"]
    check(port_open(port) and process_alive(state["host_pid"]), f"host process {state['host_pid']} listens on 127.0.0.1:{port}")
    check(state["details"]["output_dir"].startswith(str(app.work.resolve() / "data")),
          "host output is inside the application data folder")
    check(refused(port), "a local client without the launch session is refused")


def verify_exports(app, kinds):
    out = app.work / "exports"
    out.mkdir()
    step = out / "telaio.step"
    outcome = app.export("step", step, changes={"reach": 400, "stack": 570})
    check(outcome.get("ok"), f"the application exported an edited project to STEP: {outcome.get('summary') or outcome.get('error')}")
    check(step.read_bytes().startswith(b"ISO-10303-21"), f"the STEP file is written where asked ({step.stat().st_size} bytes)")
    check(sorted(path.name for path in out.iterdir()) == ["telaio.step"], "no partial file is left beside it")
    check("POST /api/step-build 200" in app.log(), "the export went through the bundled host")
    if "freecad" in kinds:
        document = out / "telaio.FCStd"
        outcome = app.export("freecad", document)
        check(outcome.get("ok"), f"FreeCAD export: {outcome.get('summary') or outcome.get('error')}")
        check(zipfile.is_zipfile(document), f"the FreeCAD document is a valid archive ({document.stat().st_size} bytes)")
    if "solidcraft" in kinds:
        native = out / "telaio.solidcraft"
        outcome = app.export("solidcraft", native, seconds=1500)
        check(outcome.get("ok"), f"SolidCraft export: {outcome.get('summary') or outcome.get('error')}")
        check(native.stat().st_size > 0 and (out / "telaio.step").read_bytes().startswith(b"ISO-10303-21"),
              "the SolidCraft model and its STEP are written")


def verify_gone(state, what):
    gone = wait_until(lambda: not process_alive(state["host_pid"]) and not port_open(state["port"]), 20)
    check(gone, f"after {what} the host process is gone and its port is closed")


def run(binary, runtime, kinds, keep):
    work = Path(tempfile.mkdtemp(prefix="bikecraft-desktop-smoke-"))
    apps = []
    try:
        print("First launch", flush=True)
        first = App(binary, work, runtime, "first")
        apps.append(first)
        state = first.wait_ready()
        verify_host(first, state)
        verify_exports(first, kinds)
        (first.smoke / "quit").touch()
        check(wait_until(lambda: first.process.poll() is not None, 30), "the application quits on request")
        check(first.process.returncode == 0, "the application exits with status 0")
        verify_gone(state, "a normal quit")
        check("--- stopped" in first.log(), "the host reported an orderly stop")

        print("Second launch", flush=True)
        second = App(binary, work, runtime, "second")
        apps.append(second)
        again = second.wait_ready()
        check(again["host_pid"] != state["host_pid"], "a new host process serves the second launch")
        check((work / "data" / "output" / "step-studio").is_dir(), "application data persisted between launches")
        if sys.platform == "win32":
            second.process.kill()
        else:
            os.kill(second.process.pid, signal.SIGKILL)
        second.process.wait(30)
        verify_gone(again, "the application was killed")
        print("PASSED", flush=True)
        return 0
    except SmokeFailure as failure:
        print(f"FAILED: {failure}", file=sys.stderr, flush=True)
        keep = True
        return 1
    finally:
        for app in apps:
            app.stop()
        if keep:
            print(f"Evidence kept in {work}", flush=True)
        else:
            shutil.rmtree(work, ignore_errors=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("app", type=Path, help="Application bundle (.app) or executable")
    parser.add_argument("--runtime", type=Path, help="Staged runtime folder, for an executable outside a bundle")
    parser.add_argument("--cad", default="", help="Also export with these installed programs: freecad,solidcraft")
    parser.add_argument("--keep", action="store_true", help="Keep the temporary folders and logs")
    args = parser.parse_args()
    kinds = {kind for kind in args.cad.split(",") if kind}
    if kinds - {"freecad", "solidcraft"}:
        parser.error("--cad accepts freecad and solidcraft")
    raise SystemExit(run(executable(args.app), args.runtime, kinds, args.keep))


if __name__ == "__main__":
    main()
