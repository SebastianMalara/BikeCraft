#!/usr/bin/env python3
"""Desktop host launcher for BikeCraft.

The native desktop application runs this file with the bundled Python. It
starts the same loopback service as ``bikecraft studio`` and adds only what an
application needs to use it as a background service for CAD export: a
machine-readable handshake, a port chosen at start, a per-launch session
secret, per-user storage and a lifetime bound to the application. The same
file runs the MCP server and the command line with the same storage.

Domain logic, HTTP routes, MCP tools and CAD integrations stay in the
``bikecraft`` package. This file does not change any self-hosted default: the
environment is configured only for the process started here.
"""
import argparse
import hmac
import importlib
import importlib.metadata
import importlib.util
import json
import os
from pathlib import Path
import secrets
import shutil
import signal
import subprocess
import sys
import threading
from urllib.parse import urlsplit

PROTOCOL = 1
MARKER = "bikecraft_desktop_host"
SESSION_HEADER = "X-BikeCraft-Desktop-Session"
SETTINGS_FILE = "settings.json"
SETTINGS_KEYS = ("output_dir", "solidcraft_cli", "freecad_python", "freecad_lib_dir", "shared_archive_relay")
PROBE_TIMEOUT_SECONDS = 30


class LauncherError(RuntimeError):
    """A start-up failure the shell can show to the user."""

    def __init__(self, code, message):
        self.code = code
        super().__init__(message)


# --------------------------------------------------------------- settings, state


def load_settings(config_dir):
    """Return (settings, warning). A damaged file never blocks start-up."""
    path = Path(config_dir) / SETTINGS_FILE
    try:
        raw = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return {}, None
    except OSError as exc:
        return {}, f"Cannot read {path}: {exc}"
    try:
        data = json.loads(raw)
    except ValueError as exc:
        return {}, f"Ignoring {path}: invalid JSON ({exc})"
    if not isinstance(data, dict):
        return {}, f"Ignoring {path}: expected a JSON object"
    settings, unknown = {}, sorted(set(data) - set(SETTINGS_KEYS))
    for key in SETTINGS_KEYS:
        value = data.get(key)
        if isinstance(value, str) and value.strip():
            settings[key] = value.strip()
        elif value is not None:
            return {}, f"Ignoring {path}: {key} must be a non-empty string"
    warning = f"Unknown keys in {path}: {', '.join(unknown)}" if unknown else None
    return settings, warning


# ------------------------------------------------------------- CAD runtime paths


def _solidcraft_candidates(platform=sys.platform, home=None):
    home = Path(home) if home is not None else Path.home()
    if platform == "win32":
        return []  # No verified install location: use PATH, the environment or settings.
    candidates = []
    if platform == "darwin":
        candidates += [Path("/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli"),
                       home / "Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli",
                       Path("/opt/homebrew/bin/solidcraft-cli")]
    candidates += [Path("/usr/local/bin/solidcraft-cli"), home / ".local/bin/solidcraft-cli"]
    return candidates


def _freecad_candidates(platform=sys.platform, environ=None):
    """(python, library) pairs for systems the host does not detect itself.

    macOS application bundles are found by ``bikecraft.freecad_runtime``. The
    Linux and Windows locations below are common package layouts. They are
    candidates only: ``probe`` reports whether FreeCAD really imports.
    """
    environ = os.environ if environ is None else environ
    if platform.startswith("linux"):
        libraries = [Path("/usr/lib/freecad-python3/lib"), Path("/usr/lib/freecad/lib"),
                     Path("/usr/lib64/freecad/lib"), Path("/usr/local/lib/freecad/lib")]
        return [(Path("/usr/bin/python3"), library) for library in libraries]
    if platform == "win32":
        pairs = []
        for variable in ("ProgramFiles", "LOCALAPPDATA"):
            root = environ.get(variable)
            if not root:
                continue
            base = Path(root) if variable == "ProgramFiles" else Path(root) / "Programs"
            try:
                installs = sorted(base.glob("FreeCAD*"), reverse=True)
            except OSError:
                installs = []
            pairs += [(install / "bin/python.exe", install / "bin") for install in installs]
        return pairs
    return []


def _resolve_solidcraft(environ, settings):
    if environ.get("BIKECRAFT_SOLIDCRAFT_CLI"):
        return "environment"
    if settings.get("solidcraft_cli"):
        environ["BIKECRAFT_SOLIDCRAFT_CLI"] = str(Path(settings["solidcraft_cli"]).expanduser())
        return "settings"
    if shutil.which("solidcraft-cli", path=environ.get("PATH")):
        return "path"
    # Applications started from a desktop launcher do not inherit the shell PATH.
    for candidate in _solidcraft_candidates():
        if candidate.is_file() and os.access(candidate, os.X_OK):
            environ["BIKECRAFT_SOLIDCRAFT_CLI"] = str(candidate)
            return "well-known"
    return None


def _resolve_freecad(environ, settings):
    if environ.get("BIKECRAFT_FREECAD_PYTHON"):
        return "environment"
    if settings.get("freecad_python"):
        environ["BIKECRAFT_FREECAD_PYTHON"] = str(Path(settings["freecad_python"]).expanduser())
        if settings.get("freecad_lib_dir") and not environ.get("BIKECRAFT_FREECAD_LIB_DIR"):
            environ["BIKECRAFT_FREECAD_LIB_DIR"] = str(Path(settings["freecad_lib_dir"]).expanduser())
        return "settings"
    if sys.platform == "darwin":
        return "host"  # Application bundles are detected by bikecraft.freecad_runtime.
    for python, library in _freecad_candidates(environ=environ):
        names = ("FreeCAD.so", "FreeCAD.pyd")
        if python.is_file() and any((library / name).is_file() for name in names):
            environ["BIKECRAFT_FREECAD_PYTHON"] = str(python)
            environ.setdefault("BIKECRAFT_FREECAD_LIB_DIR", str(library))
            return "well-known"
    return None


def configure_environment(data_dir, config_dir, environ=None, *, change_directory=True):
    """Apply desktop storage and CAD paths to this process only.

    Values already present in the environment win, then ``settings.json``,
    then detection. The result records where each value came from.
    """
    environ = os.environ if environ is None else environ
    data_dir = Path(data_dir).expanduser().resolve()
    config_dir = Path(config_dir).expanduser().resolve()
    data_dir.mkdir(parents=True, exist_ok=True)
    settings, warning = load_settings(config_dir)
    # Area 5: the same explicit startup relay used by self-hosted Studio.
    relay = environ.get("BIKECRAFT_SHARED_ARCHIVE_RELAY") or settings.get("shared_archive_relay")
    if relay:
        try:
            from bikecraft.share_relay_client import _url
            _url(relay, resource=False)
        except ValueError as exc:
            raise LauncherError("relay_invalid", str(exc)) from exc

    if environ.get("BIKECRAFT_OUTPUT_DIR"):
        output_source = "environment"
    elif settings.get("output_dir"):
        environ["BIKECRAFT_OUTPUT_DIR"] = str(Path(settings["output_dir"]).expanduser())
        output_source = "settings"
    else:
        environ["BIKECRAFT_OUTPUT_DIR"] = str(data_dir / "output")
        output_source = "default"
    output_dir = Path(environ["BIKECRAFT_OUTPUT_DIR"]).expanduser().resolve()
    output_dir.mkdir(parents=True, exist_ok=True)
    if change_directory:
        # A desktop launcher starts in "/" or the install folder. No relative
        # host default may resolve there.
        os.chdir(data_dir)
    return {
        "data_dir": str(data_dir),
        "config_dir": str(config_dir),
        "settings_file": str(config_dir / SETTINGS_FILE),
        "settings_warning": warning,
        "output_dir": str(output_dir),
        "output_source": output_source,
        "solidcraft_source": _resolve_solidcraft(environ, settings),
        "freecad_source": _resolve_freecad(environ, settings),
        "shared_archive_relay": relay,
    }


# ------------------------------------------------------------------ session guard


def guard_server(server, secret):
    """Require the per-launch session secret in front of every route.

    The Studio token alone is readable by any local process that reaches the
    port. The application instead receives a secret over the launcher pipe
    and sends it with every request, so other local clients get 403.
    """
    base = server.RequestHandlerClass
    expected = secret.encode()

    class DesktopHandler(base):
        def _desktop_session(self):
            return hmac.compare_digest(self.headers.get(SESSION_HEADER, "").encode("utf-8", "replace"), expected)

        def _desktop_refuse(self):
            self.reply(403, {"code": "desktop_session_required",
                             "error": "Sessione desktop non valida. Riapri BikeCraft."})

        def log_request(self, code="-", size="-"):
            # One line per request in the host log. Queries and download
            # links are left out: download links are one-time capabilities.
            path = urlsplit(getattr(self, "path", "") or "").path
            if path.startswith("/download/"):
                path = "/download/..."
            print(f"{self.command or '-'} {path or '-'} {getattr(code, 'value', code)}", file=sys.stderr, flush=True)

        def do_GET(self):
            if not self._desktop_session():
                self._desktop_refuse()
                return
            super().do_GET()

        def do_POST(self):
            if not self._desktop_session():
                self._desktop_refuse()
                return
            super().do_POST()

    server.RequestHandlerClass = DesktopHandler
    return server


# ------------------------------------------------------------------------- serve


class Protocol:
    """One JSON object per line on a private copy of standard output."""

    def __init__(self):
        self._lock = threading.Lock()
        try:
            self._stream = os.fdopen(os.dup(sys.stdout.fileno()), "w", encoding="utf-8", buffering=1)
            # Anything else written to descriptor 1 (native code, stray prints)
            # goes to the log instead of corrupting the handshake.
            os.dup2(sys.stderr.fileno(), sys.stdout.fileno())
        except (OSError, ValueError, AttributeError):
            self._stream = sys.stdout

    def emit(self, event, **fields):
        line = json.dumps({MARKER: PROTOCOL, "event": event, **fields}, allow_nan=False)
        with self._lock:
            try:
                self._stream.write(line + "\n")
                self._stream.flush()
            except (OSError, ValueError):
                pass  # The shell is gone; the lifetime watcher stops the host.


def _watch_stdin(stop):
    """Stop when the shell closes our standard input, including when it dies."""
    try:
        # Read the descriptor itself: a thread blocked inside the buffered
        # reader would make the interpreter abort when another path stops us.
        descriptor = sys.stdin.fileno()
        while os.read(descriptor, 4096):
            pass
    except (OSError, ValueError, AttributeError):
        pass
    stop.set()


def _load_host():
    try:
        studio = importlib.import_module("bikecraft.studio")
        assembly = importlib.import_module("bikecraft.assembly")
        native_runtime = importlib.import_module("bikecraft.native_runtime")
    except ImportError as exc:
        raise LauncherError("host_import_failed", f"The BikeCraft host cannot be loaded: {exc}") from exc
    return studio, assembly, native_runtime


def _initial_document(project, assembly, native_runtime):
    try:
        if project is not None:
            source = json.loads(Path(project).read_text(encoding="utf-8"))
        else:
            source = native_runtime.run("project.new", {})["document"]
        return assembly.load_project(source)
    except native_runtime.NativeCoreUnavailable as exc:
        raise LauncherError("native_core_unavailable", str(exc)) from exc
    except (OSError, ValueError, KeyError, TypeError) as exc:
        code = "project_unreadable" if project is not None else "native_core_unavailable"
        raise LauncherError(code, f"Cannot open the initial project: {exc}") from exc


def serve(args, protocol=None):
    protocol = protocol or Protocol()
    stop = threading.Event()
    try:
        # Resolve the project before the working directory moves to the data folder.
        project = Path(args.project).expanduser().resolve() if args.project is not None else None
        report = configure_environment(args.data_dir, args.config_dir)
        studio, assembly, native_runtime = _load_host()
        document = _initial_document(project, assembly, native_runtime)
        try:
            # Port 0: the system picks a free loopback port for this launch.
            server = studio.make_server(document, 0, shared_archive_relay=report["shared_archive_relay"])
        except OSError as exc:
            raise LauncherError("bind_failed", f"Cannot open a loopback port: {exc}") from exc
    except LauncherError as exc:
        protocol.emit("error", code=exc.code, message=str(exc))
        return 1

    secret = secrets.token_urlsafe(32)
    guard_server(server, secret)
    port = server.server_port
    for name in ("SIGTERM", "SIGINT", "SIGHUP"):
        if hasattr(signal, name):
            try:
                signal.signal(getattr(signal, name), lambda *_: stop.set())
            except (ValueError, OSError):
                pass
    worker = threading.Thread(target=server.serve_forever, name="bikecraft-studio", daemon=True)
    worker.start()
    if not args.no_stdin_watch:
        threading.Thread(target=_watch_stdin, args=(stop,), name="bikecraft-lifetime", daemon=True).start()
    protocol.emit(
        "ready", pid=os.getpid(), port=port, url=f"http://127.0.0.1:{port}/",
        session_header=SESSION_HEADER, session_key=secret,
        package_version=importlib.metadata.version("bikecraft"),
        core={"contract_version": native_runtime.CONTRACT_VERSION,
              "engine_version": native_runtime.ENGINE_VERSION},
        **report)
    try:
        while not stop.wait(0.5):
            if not worker.is_alive():
                protocol.emit("error", code="server_stopped", message="The Studio service stopped unexpectedly.")
                return 1
    finally:
        server.shutdown()
        server.server_close()
    protocol.emit("stopped")
    return 0


# ------------------------------------------------------------------------- probe


def _probe_native_core():
    try:
        native_runtime = importlib.import_module("bikecraft.native_runtime")
        path = native_runtime.binary_path()
        native_runtime.run("project.presets", {})
    except Exception as exc:  # A probe reports every failure instead of raising.
        return {"status": "error", "detail": str(exc)}
    return {"status": "available", "path": str(path), "engine_version": native_runtime.ENGINE_VERSION,
            "contract_version": native_runtime.CONTRACT_VERSION}


def _probe_solidcraft(source):
    executable = os.environ.get("BIKECRAFT_SOLIDCRAFT_CLI") or shutil.which("solidcraft-cli")
    if not executable:
        return {"status": "missing", "source": None,
                "detail": "solidcraft-cli was not found. Install SolidCraft or set solidcraft_cli in settings.json."}
    path = Path(executable).expanduser()
    try:
        version = subprocess.check_output([str(path), "--version"], text=True, stderr=subprocess.DEVNULL,
                                          stdin=subprocess.DEVNULL, timeout=10).strip()
    except (OSError, subprocess.SubprocessError) as exc:
        return {"status": "error", "source": source, "path": str(path), "detail": f"Cannot run solidcraft-cli: {exc}"}
    return {"status": "available", "source": source, "path": str(path), "version": version}


_FREECAD_VERSION = r"""
import sys
if sys.argv[1]:
    sys.path.insert(0, sys.argv[1])
import FreeCAD
print(".".join(str(part) for part in FreeCAD.Version()[:3]))
"""


def _probe_freecad(source):
    try:
        runtime = importlib.import_module("bikecraft.freecad_runtime")
        python, library = runtime._freecad_python()
    except Exception as exc:
        return {"status": "missing", "source": None, "detail": str(exc)}
    result = {"source": source, "python": str(python), "library": str(library) if library else None}
    try:
        completed = subprocess.run(
            [str(python), "-I", "-X", "utf8", "-c", _FREECAD_VERSION, str(library) if library else ""],
            env={**os.environ, "QT_QPA_PLATFORM": "offscreen"}, capture_output=True, encoding="utf-8",
            errors="replace", stdin=subprocess.DEVNULL, timeout=PROBE_TIMEOUT_SECONDS, check=False)
    except (OSError, subprocess.SubprocessError) as exc:
        return {**result, "status": "error", "detail": f"Cannot run FreeCAD Python: {exc}"}
    lines = completed.stdout.strip().splitlines()
    if completed.returncode or not lines:
        detail = (completed.stderr.strip().splitlines() or ["FreeCAD did not report a version"])[-1]
        return {**result, "status": "error", "detail": detail}
    return {**result, "status": "available", "version": lines[-1]}


def _probe_step_ocp():
    if importlib.util.find_spec("OCP") is None:
        return {"status": "missing",
                "detail": "The direct STEP backend (cadquery-ocp-novtk) is not part of this runtime."}
    try:
        step_ocp = importlib.import_module("bikecraft.step_ocp")
        available = step_ocp.backend_available()
    except Exception as exc:
        return {"status": "error", "detail": str(exc)}
    if not available:
        return {"status": "error", "detail": "OCP is installed but cannot be loaded."}
    try:
        version = importlib.metadata.version("cadquery-ocp-novtk")
    except importlib.metadata.PackageNotFoundError:
        version = None
    return {"status": "available", "version": version}


def probe_report(data_dir, config_dir):
    report = configure_environment(data_dir, config_dir, change_directory=False)
    try:
        package_version = importlib.metadata.version("bikecraft")
    except importlib.metadata.PackageNotFoundError:
        package_version = None
    return {
        MARKER: PROTOCOL, "event": "probe", "platform": sys.platform, "python": sys.version.split()[0],
        "package_version": package_version, "paths": report,
        "native_core": _probe_native_core(),
        "solidcraft": _probe_solidcraft(report["solidcraft_source"]),
        "freecad": _probe_freecad(report["freecad_source"]),
        "step_ocp": _probe_step_ocp(),
    }


# -------------------------------------------------------------------------- main


def _parser():
    parser = argparse.ArgumentParser(prog="bikecraft-desktop-host", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)

    def common(command):
        command.add_argument("--data-dir", required=True, type=Path, help="Per-user application data folder")
        command.add_argument("--config-dir", required=True, type=Path, help="Folder holding settings.json")
        return command

    command = common(commands.add_parser("serve", help="Run the local service for the desktop application"))
    command.add_argument("--project", type=Path, help="Project JSON to open instead of a new project")
    command.add_argument("--no-stdin-watch", action="store_true",
                         help="Keep running after standard input closes (manual runs only)")
    common(commands.add_parser("probe", help="Report storage paths and external CAD runtimes as JSON"))
    common(commands.add_parser("mcp", help="Run the BikeCraft MCP server on standard input and output"))
    command = common(commands.add_parser("cli", help="Run the bikecraft command line"))
    command.add_argument("arguments", nargs=argparse.REMAINDER)
    return parser


def main(argv=None):
    args = _parser().parse_args(argv)
    if args.command == "serve":
        return serve(args)
    if args.command == "probe":
        print(json.dumps(probe_report(args.data_dir, args.config_dir), allow_nan=False))
        return 0
    # Command-line and MCP callers keep their working directory: relative
    # project paths must resolve where the caller is.
    configure_environment(args.data_dir, args.config_dir, change_directory=False)
    if args.command == "mcp":
        importlib.import_module("bikecraft.server").main()
        return 0
    arguments = args.arguments[1:] if args.arguments[:1] == ["--"] else args.arguments
    sys.argv = ["bikecraft", *arguments]
    importlib.import_module("bikecraft.cli").main()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
