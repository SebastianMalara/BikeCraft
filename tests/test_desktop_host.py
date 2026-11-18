"""Lifecycle, session and storage of the desktop host launcher.

The launcher is run as the desktop application runs it: a separate process
that reports on standard output and lives as long as its standard input.
"""
import asyncio
import http.client
import importlib.util
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import textwrap
import time

import pytest

ROOT = Path(__file__).resolve().parents[1]
LAUNCHER = ROOT / "desktop" / "host" / "bikecraft_desktop_host.py"
MARKER = "bikecraft_desktop_host"
posix_only = pytest.mark.skipif(sys.platform == "win32", reason="POSIX signals and process tables")


def load_launcher():
    spec = importlib.util.spec_from_file_location("bikecraft_desktop_host", LAUNCHER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


launcher = load_launcher()


def environment(**extra):
    env = {key: value for key, value in os.environ.items() if not key.startswith("BIKECRAFT_")}
    # The checkout under test, whatever is installed in the interpreter.
    env["PYTHONPATH"] = os.pathsep.join(filter(None, (str(ROOT / "src"), env.get("PYTHONPATH"))))
    env.update(extra)
    return env


def command(name, tmp_path, *arguments):
    return [sys.executable, str(LAUNCHER), name, "--data-dir", str(tmp_path / "data"),
            "--config-dir", str(tmp_path / "config"), *arguments]


class Host:
    def __init__(self, tmp_path, *arguments, **env):
        self.process = subprocess.Popen(
            command("serve", tmp_path, *arguments), env=environment(**env), stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8")
        self.first = json.loads(self.process.stdout.readline())

    def request(self, method, path, body=None, *, session=True, headers=None):
        headers = dict(headers or {})
        if session is True:
            headers[self.first["session_header"]] = self.first["session_key"]
        elif session:
            headers[self.first["session_header"]] = session
        data = None if body is None else json.dumps(body).encode()
        connection = http.client.HTTPConnection("127.0.0.1", self.first["port"], timeout=60)
        try:
            connection.request(method, path, body=data, headers=headers)
            response = connection.getresponse()
            return response.status, response.read()
        finally:
            connection.close()

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(10)
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            if stream and not stream.closed:
                stream.close()


@pytest.fixture
def host(tmp_path):
    hosts = []

    def start(*arguments, **env):
        hosts.append(Host(tmp_path, *arguments, **env))
        return hosts[-1]

    yield start
    for running in hosts:
        running.close()


def port_open(port):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.5):
            return True
    except OSError:
        return False


def wait_until(predicate, seconds=10):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return True
        time.sleep(0.05)
    return predicate()


def test_handshake_reports_a_loopback_port_and_per_user_storage(host, tmp_path):
    running = host()
    first = running.first
    assert first[MARKER] == 1 and first["event"] == "ready"
    assert first["pid"] == running.process.pid
    assert first["url"] == f"http://127.0.0.1:{first['port']}/" and port_open(first["port"])
    assert first["output_dir"] == str((tmp_path / "data" / "output").resolve())
    assert first["output_source"] == "default" and (tmp_path / "data" / "output").is_dir()
    assert first["core"]["contract_version"] == 1 and first["package_version"]
    assert len(first["session_key"]) >= 32


def test_every_route_requires_the_launch_session(host):
    running = host()
    for session in (False, "wrong", running.first["session_key"][:-1]):
        status, body = running.request("GET", "/api/project", session=session)
        assert status == 403 and json.loads(body)["code"] == "desktop_session_required"
        status, _ = running.request("POST", "/api/preview", {"document": {}}, session=session)
        assert status == 403
    status, body = running.request("GET", "/api/project")
    assert status == 200
    project = json.loads(body)
    # The session does not replace the host's own token: both are required.
    status, _ = running.request("POST", "/api/preview", {"document": project["document"]})
    assert status == 403
    status, body = running.request("POST", "/api/preview", {"document": project["document"]},
                                   headers={"X-BikeCraft-Token": project["token"]})
    assert status == 200 and "<svg" in json.loads(body)["svg"]


def test_two_launches_use_different_secrets_and_ports(host):
    first, second = host().first, host().first
    assert first["session_key"] != second["session_key"]
    assert first["port"] != second["port"]


def test_closing_standard_input_stops_the_host_in_order(host):
    running = host()
    port = running.first["port"]
    running.process.stdin.close()
    assert running.process.wait(10) == 0
    assert json.loads(running.process.stdout.readline()) == {MARKER: 1, "event": "stopped"}
    assert not port_open(port)


@posix_only
def test_a_termination_signal_stops_the_host_in_order(host):
    running = host()
    running.process.send_signal(signal.SIGTERM)
    assert running.process.wait(10) == 0
    assert json.loads(running.process.stdout.readline())["event"] == "stopped"
    assert not port_open(running.first["port"])


@posix_only
def test_the_host_does_not_outlive_an_application_that_is_killed(tmp_path):
    # A stand-in application starts the host as the real one does, then dies
    # without any clean-up, as after a crash or a forced quit.
    application = textwrap.dedent("""
        import subprocess, sys
        host = subprocess.Popen(sys.argv[1:], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        print(host.stdout.readline(), end="", flush=True)
        sys.stdin.read()
    """)
    process = subprocess.Popen([sys.executable, "-c", application, *command("serve", tmp_path)],
                               env=environment(), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        first = json.loads(process.stdout.readline())
        assert port_open(first["port"])
        process.kill()
        process.wait(10)

        def gone():
            try:
                os.kill(first["pid"], 0)
            except ProcessLookupError:
                return not port_open(first["port"])
            return False

        assert wait_until(gone), "the host kept running after its application died"
    finally:
        process.kill()
        process.wait(10)
        for stream in (process.stdin, process.stdout):
            stream.close()
        try:
            os.kill(first["pid"], signal.SIGKILL)
        except (ProcessLookupError, NameError):
            pass


def test_requests_are_logged_without_the_session_key(host):
    running = host()
    running.request("GET", "/api/project")
    running.request("GET", "/download/abcdefghij/step", session=True)
    running.process.stdin.close()
    running.process.wait(10)
    log = running.process.stderr.read()
    assert "GET /api/project 200" in log and "GET /download/... 404" in log
    assert running.first["session_key"] not in log and "abcdefghij" not in log


def test_a_missing_native_core_is_reported_instead_of_hanging(tmp_path):
    result = subprocess.run(command("serve", tmp_path), env=environment(BIKECRAFT_CORE_BINARY=str(tmp_path / "absent")),
                            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=120)
    report = json.loads(result.stdout.splitlines()[0])
    assert result.returncode == 1
    assert report["event"] == "error" and report["code"] == "native_core_unavailable" and report["message"]


def test_a_project_file_is_opened_relative_to_the_caller(host, tmp_path):
    from bikecraft import native_runtime
    document = native_runtime.run("project.new", {"preset": "gravel", "name": "Ghiaia di prova"})["document"]
    (tmp_path / "bike.json").write_text(json.dumps(document), encoding="utf-8")
    running = Host.__new__(Host)
    running.process = subprocess.Popen(
        command("serve", tmp_path, "--project", "bike.json"), env=environment(), cwd=tmp_path,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8")
    try:
        running.first = json.loads(running.process.stdout.readline())
        status, body = running.request("GET", "/api/project")
        assert status == 200 and json.loads(body)["document"]["geometry"]["name"] == "Ghiaia di prova"
    finally:
        running.close()
    broken = subprocess.run(command("serve", tmp_path, "--project", str(tmp_path / "absent.json")), env=environment(),
                            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=120)
    assert json.loads(broken.stdout.splitlines()[0])["code"] == "project_unreadable"


# ----------------------------------------------------------- storage and settings


def configure(tmp_path, environ, settings=None):
    if settings is not None:
        (tmp_path / "config").mkdir(exist_ok=True)
        text = settings if isinstance(settings, str) else json.dumps(settings)
        (tmp_path / "config" / "settings.json").write_text(text, encoding="utf-8")
    return launcher.configure_environment(tmp_path / "data", tmp_path / "config", environ, change_directory=False)


def test_output_folder_precedence_is_environment_then_settings_then_default(tmp_path):
    chosen, configured = str(tmp_path / "chosen"), str(tmp_path / "configured")
    environ = {"BIKECRAFT_OUTPUT_DIR": chosen}
    report = configure(tmp_path, environ, {"output_dir": configured})
    assert (report["output_source"], environ["BIKECRAFT_OUTPUT_DIR"]) == ("environment", chosen)
    environ = {}
    report = configure(tmp_path, environ)
    assert (report["output_source"], environ["BIKECRAFT_OUTPUT_DIR"]) == ("settings", configured)
    (tmp_path / "config" / "settings.json").unlink()
    environ = {}
    report = configure(tmp_path, environ)
    assert report["output_source"] == "default"
    assert Path(environ["BIKECRAFT_OUTPUT_DIR"]) == (tmp_path / "data").resolve() / "output"


def test_cad_programs_come_from_environment_settings_or_detection(tmp_path, monkeypatch):
    monkeypatch.setattr(launcher, "_solidcraft_candidates", lambda *_: [])
    monkeypatch.setattr(launcher, "_freecad_candidates", lambda **_: [])
    monkeypatch.setattr(launcher.sys, "platform", "linux")
    environ = {"PATH": str(tmp_path / "empty")}
    report = configure(tmp_path, environ)
    assert report["solidcraft_source"] is None and report["freecad_source"] is None
    assert "BIKECRAFT_SOLIDCRAFT_CLI" not in environ and "BIKECRAFT_FREECAD_PYTHON" not in environ

    settings = {"solidcraft_cli": "/opt/cad/solidcraft-cli", "freecad_python": "/opt/freecad/bin/python",
                "freecad_lib_dir": "/opt/freecad/lib"}
    environ = {"PATH": ""}
    report = configure(tmp_path, environ, settings)
    assert (report["solidcraft_source"], report["freecad_source"]) == ("settings", "settings")
    assert environ["BIKECRAFT_SOLIDCRAFT_CLI"] == "/opt/cad/solidcraft-cli"
    assert environ["BIKECRAFT_FREECAD_PYTHON"] == "/opt/freecad/bin/python"
    assert environ["BIKECRAFT_FREECAD_LIB_DIR"] == "/opt/freecad/lib"

    environ = {"PATH": "", "BIKECRAFT_SOLIDCRAFT_CLI": "/mine/solidcraft-cli", "BIKECRAFT_FREECAD_PYTHON": "/mine/python"}
    report = configure(tmp_path, environ, settings)
    assert (report["solidcraft_source"], report["freecad_source"]) == ("environment", "environment")
    assert environ["BIKECRAFT_SOLIDCRAFT_CLI"] == "/mine/solidcraft-cli"

    # A program installed where a desktop launcher's PATH does not reach.
    executable = tmp_path / "solidcraft-cli"
    executable.write_text("#!/bin/sh\n", encoding="utf-8")
    executable.chmod(0o755)
    (tmp_path / "config" / "settings.json").unlink()
    monkeypatch.setattr(launcher, "_solidcraft_candidates", lambda *_: [tmp_path / "absent", executable])
    environ = {"PATH": ""}
    assert configure(tmp_path, environ)["solidcraft_source"] == "well-known"
    assert environ["BIKECRAFT_SOLIDCRAFT_CLI"] == str(executable)


@pytest.mark.parametrize("settings, expected", [
    ("{not json", "invalid JSON"),
    ("[1, 2]", "expected a JSON object"),
    ({"output_dir": 5}, "output_dir must be a non-empty string"),
])
def test_damaged_settings_are_ignored_with_a_warning(tmp_path, settings, expected):
    environ = {}
    report = configure(tmp_path, environ, settings)
    assert expected in report["settings_warning"]
    assert report["output_source"] == "default"


def test_unknown_settings_are_reported_but_known_ones_apply(tmp_path):
    environ = {}
    report = configure(tmp_path, environ, {"output_dir": str(tmp_path / "out"), "colour": "blue"})
    assert "colour" in report["settings_warning"] and report["output_source"] == "settings"


# ------------------------------------------------------------- probe, CLI and MCP


def run_launcher(name, tmp_path, *arguments, **env):
    return subprocess.run(command(name, tmp_path, *arguments), env=environment(**env), cwd=tmp_path,
                          stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", timeout=180)


@posix_only
def test_probe_reports_what_the_host_would_really_use(tmp_path):
    fake = tmp_path / "solidcraft-cli"
    fake.write_text("#!/bin/sh\necho 'solidcraft-cli 9.9.9'\n", encoding="utf-8")
    fake.chmod(0o755)
    result = run_launcher("probe", tmp_path, BIKECRAFT_SOLIDCRAFT_CLI=str(fake),
                          BIKECRAFT_FREECAD_PYTHON=str(tmp_path / "no-freecad-python"))
    report = json.loads(result.stdout)
    assert report["event"] == "probe" and report["native_core"]["status"] == "available"
    assert report["solidcraft"] == {"status": "available", "source": "environment", "path": str(fake),
                                    "version": "solidcraft-cli 9.9.9"}
    assert report["freecad"]["status"] == "missing" and "BIKECRAFT_FREECAD_PYTHON" in report["freecad"]["detail"]
    assert report["step_ocp"]["status"] in {"available", "missing"}
    assert report["paths"]["output_dir"].endswith("output")

    broken = run_launcher("probe", tmp_path, BIKECRAFT_SOLIDCRAFT_CLI=str(tmp_path / "absent"))
    assert json.loads(broken.stdout)["solidcraft"]["status"] == "error"


def test_command_line_mode_keeps_the_callers_folder_and_uses_desktop_storage(tmp_path):
    presets = run_launcher("cli", tmp_path, "--", "project-presets")
    assert presets.returncode == 0 and "gravel" in presets.stdout
    created = run_launcher("cli", tmp_path, "--", "new", "--preset", "road", "--name", "Da riga di comando")
    (tmp_path / "bike.json").write_text(created.stdout, encoding="utf-8")
    saved = run_launcher("cli", tmp_path, "--", "archive", "save", "bike.json")
    assert saved.returncode == 0, saved.stderr
    assert (tmp_path / "data" / "output" / "project-archive-v1.sqlite").is_file()


def test_mcp_mode_serves_the_bikecraft_tools_over_standard_streams(tmp_path):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client

    async def session():
        arguments = command("mcp", tmp_path)
        parameters = StdioServerParameters(command=arguments[0], args=arguments[1:], env=environment())
        async with stdio_client(parameters) as (reader, writer):
            async with ClientSession(reader, writer) as client:
                await client.initialize()
                return [tool.name for tool in (await client.list_tools()).tools]

    tools = asyncio.run(session())
    assert {"project_new", "project_geometry", "core_execute"} <= set(tools)


def test_shared_archive_relay_uses_explicit_environment_then_settings_and_rejects_unsafe_urls(tmp_path):
    settings = {"shared_archive_relay": "https://relay.example"}
    assert configure(tmp_path, {}, settings)["shared_archive_relay"] == settings["shared_archive_relay"]
    assert configure(tmp_path, {"BIKECRAFT_SHARED_ARCHIVE_RELAY": "http://127.0.0.1:9211"}, settings)["shared_archive_relay"] == "http://127.0.0.1:9211"
    for value in ("http://remote.example", "https://user:secret@relay.example", "https://relay.example/path"):
        with pytest.raises(launcher.LauncherError) as error:
            configure(tmp_path, {"BIKECRAFT_SHARED_ARCHIVE_RELAY": value}, settings)
        assert error.value.code == "relay_invalid"


def test_configured_relay_is_passed_to_studio_bootstrap(tmp_path, host):
    configure(tmp_path, {}, {"shared_archive_relay": "http://127.0.0.1:9211"})
    running = host()
    assert running.first["shared_archive_relay"] == "http://127.0.0.1:9211"
    status, raw = running.request("GET", "/api/project")
    assert status == 200
    assert json.loads(raw)["shared_archive_enabled"] is True
