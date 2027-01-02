#!/usr/bin/env python3
"""Verify and release BikeCraft online from this machine.

This is the project's CI/CD for the online edition. GitHub Actions is not
used (the repository is private, Actions minutes are paid and there is no
budget), so every check a CI run would do happens here, in order, and a
failure stops the release:

  1. Verify the clean candidate commit, compile egui and stage the production assets.
  2. Verify the file inventory, build identity and staged Studio in Chromium.
  3. Run Wrangler's dry run.
  4. Snapshot the rollback version, deploy and repeat the HTTP and browser checks
     against the live address (skipped with --no-deploy).

The Cloudflare token comes from CLOUDFLARE_API_TOKEN or from a file given with
--token-file. It is passed to wrangler through the environment of that one
process and is never printed or saved in the repository; wrangler's output is checked
for it before being shown.

Usage:
  python3 scripts/release_online.py --no-deploy
  python3 scripts/release_online.py --token-file /private/file --account-id <id>
  python3 scripts/release_online.py --live-only   # step 9 against the live site

Tools: Python with pytest, Node with Playwright, and the pinned Rust and
wasm-bindgen toolchain from apps/bikecraft-egui/build-web.sh.
"""
from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import shlex
import signal
import socket
import tempfile
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from datetime import date, datetime, timezone
from pathlib import Path

from stage_egui_online import GUIDES, MOVED, RETIRED_STUDIO

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = ROOT / "dist" / "bikecraft-online"
WRANGLER = "4.168.0"
DEFAULT_URL = "https://bikecraft-online.jebysblog.workers.dev/"
VERSION_ID = r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"


class ReleaseError(RuntimeError):
    pass


# Nothing read from the privacy proposal, the staged notice or the manifest's privacy
# entry is printed unless it was first checked against a closed set; never a key or text.
def read_private(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise ReleaseError(f"{path.name} is unreadable ({type(error).__name__}).") from None


def step(title: str) -> None:
    print(f"\n== {title}", flush=True)


def run(command: list[str], *, env: dict | None = None, capture: bool = False, timeout: int = 1800) -> str:
    """Run a command from the repository root; stop the release if it fails."""
    shown = shlex.join(command)
    print(f"$ {shown}", flush=True)
    completed = subprocess.run(command, cwd=ROOT, env=env, text=True, timeout=timeout,
                               stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE if capture else None,
                               stderr=subprocess.STDOUT if capture else None)
    if completed.returncode:
        if capture and completed.stdout:
            print(completed.stdout)
        raise ReleaseError(f"Command failed ({completed.returncode}): {shown}")
    return completed.stdout or ""


def git(*args: str) -> str:
    return subprocess.check_output(["git", "-C", str(ROOT), *args], text=True).strip()


def check_clean_tree(expect_commit: str | None) -> str:
    changes = git("status", "--porcelain", "--untracked-files=all")
    if changes:
        raise ReleaseError("The tree has uncommitted or untracked files; commit or remove them first:\n" + changes)
    head = git("rev-parse", "HEAD")
    if expect_commit and (not re.fullmatch(r"[0-9a-f]{7,40}", expect_commit)
                          or git("rev-parse", "--verify", expect_commit + "^{commit}") != head):
        raise ReleaseError(f"HEAD is {head}, expected {expect_commit}")
    print(f"Clean tree at {head}")
    return head


def publication_check(head: str) -> dict:
    """Check provenance, complete inventory, bytes and all build stamps."""
    check_clean_tree(head)
    manifest = read_private(BUNDLE / "manifest.json")
    if manifest["source"]["commit"] != head:
        raise ReleaseError("The bundle was not built from this commit.")
    if manifest["source"]["tracked_worktree_clean"] is not True:
        raise ReleaseError("The bundle was built from a tree with uncommitted changes.")
    listed = {row["path"]: row["sha256"] for row in manifest["files"]}
    if len(listed) != len(manifest["files"]):
        raise ReleaseError("Duplicate paths in the manifest.")
    for path in listed:
        relative = Path(path)
        if relative.is_absolute() or ".." in relative.parts or relative.as_posix() != path:
            raise ReleaseError(f"Unsafe manifest path: {path}")
    if any(path.is_symlink() for path in BUNDLE.rglob("*")):
        raise ReleaseError("Symlinks are not allowed in the bundle.")
    actual = {p.relative_to(BUNDLE).as_posix() for p in BUNDLE.rglob("*") if p.is_file()} - {"manifest.json"}
    if set(listed) != actual:
        raise ReleaseError(f"Bundle files differ from the manifest: {sorted(set(listed) ^ actual)}")
    for path, digest in listed.items():
        if hashlib.sha256((BUNDLE / path).read_bytes()).hexdigest() != digest:
            raise ReleaseError(f"{path} does not match the manifest.")
    for row in manifest["files"]:
        if (BUNDLE / row["path"]).stat().st_size != row["bytes"]:
            raise ReleaseError(f"{row['path']} has the wrong size.")
    build = manifest["build_id"]
    if not re.fullmatch(r"[0-9a-f]{20}", build):
        raise ReleaseError("Invalid build id.")
    version = json.loads((BUNDLE / "version.json").read_text(encoding="utf-8"))
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    stamped = re.search(r'<meta name="bikecraft-build" content="([0-9a-f]+)">', index)
    ids = {build, version["build_id"], stamped.group(1) if stamped else None}
    if len(ids) != 1:
        raise ReleaseError(f"Build ids differ: {sorted(map(str, ids))}")
    if version["studio"] != "egui" or 'id="bikecraft_canvas"' not in index or "Anteprima / Preview" in index:
        raise ReleaseError("The bundle is not the production egui Studio.")
    if version["commit"] != head:
        raise ReleaseError("version.json has the wrong commit.")
    for workspace in (ROOT, ROOT / "apps/bikecraft-egui"):
        expected = tomllib.loads((workspace / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        if version.get("version") != expected or manifest.get("version") != expected:
            raise ReleaseError(f"Online version does not match {workspace / 'Cargo.toml'} ({expected}).")
    privacy = manifest["privacy"]
    if not privacy["complete"]:
        # Not a gate: the published page says it is provisional (docs/deploy/privacy.md).
        status, missing = privacy["policy_status"], privacy["missing_fields"]
        if status not in ("draft", "final"):
            raise ReleaseError("The manifest's privacy policy_status is neither draft nor final.")
        if type(missing) is not int:
            raise ReleaseError("The manifest's privacy missing_fields is not a whole number.")
        print(f"Note: privacy notice is {status} with {missing} "
              "required fields missing; the page shows it as provisional.")
    print(f"Bundle {build} of {head}: {len(listed) + 1} files, hashes match, one build id")
    return manifest


def bundle_fingerprint() -> str:
    digest = hashlib.sha256()
    for path in sorted(BUNDLE.rglob("*")):
        if path.is_file():
            digest.update(path.relative_to(BUNDLE).as_posix().encode() + b"\0" + path.read_bytes())
    return digest.hexdigest()


def read_token(token_file: str | None) -> str:
    if token_file:
        path = Path(token_file).expanduser()
        try:
            token = path.read_text(encoding="utf-8").strip()
        except (OSError, UnicodeError) as error:
            raise ReleaseError(f"Cannot read the token file {path}: {type(error).__name__}") from error
    else:
        token = os.environ.get("CLOUDFLARE_API_TOKEN", "").strip()
    if not token:
        raise ReleaseError("No Cloudflare token: set CLOUDFLARE_API_TOKEN or pass --token-file.")
    return token


def tool_env() -> dict[str, str]:
    # Build/test processes must never inherit the release credentials.
    return {key: value for key, value in os.environ.items()
            if not key.startswith(("CLOUDFLARE_", "CF_"))}


def wrangler(args: list[str], *, token: str | None = None, account: str | None = None) -> str:
    env = tool_env()
    env.update(WRANGLER_SEND_METRICS="false", CI="true", NO_COLOR="1")
    if token:
        env["CLOUDFLARE_API_TOKEN"] = token
    if account:
        env["CLOUDFLARE_ACCOUNT_ID"] = account
    # Keep diagnostics private and short lived. Preserve caller .wrangler state
    # and do not load credentials from ignored .env files.
    with tempfile.TemporaryDirectory(prefix="bikecraft-wrangler-") as directory:
        empty_env = Path(directory) / "empty.env"
        empty_env.touch(mode=0o600)
        env["WRANGLER_LOG_PATH"] = str(Path(directory) / "wrangler.log")
        command = ["npx", "--yes", f"wrangler@{WRANGLER}", *args,
                   "--config", "wrangler.jsonc", "--env-file", str(empty_env)]
        print("$ " + shlex.join(command), flush=True)
        try:
            completed = subprocess.run(command, cwd=ROOT, env=env, text=True, timeout=900,
                                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                       stderr=subprocess.STDOUT)
        except subprocess.TimeoutExpired:
            raise ReleaseError("wrangler timed out; its output was not shown.") from None
        output = completed.stdout or ""
        if token and token in output:
            raise ReleaseError("wrangler output contained the token; it was not shown.")
        if completed.returncode:
            print(output.rstrip())
            raise ReleaseError(f"wrangler {' '.join(args)} failed ({completed.returncode})")
        if "--json" not in args:
            print(output.rstrip())
        return output


def fetch(url: str, *, follow: bool = True, accept: str | None = None) -> tuple[int, dict[str, str], bytes]:
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, *args, **kwargs):
            return None
    opener = urllib.request.build_opener() if follow else urllib.request.build_opener(NoRedirect)
    headers = {"User-Agent": "bikecraft-release-check", **({"Accept-Encoding": accept} if accept else {})}
    request = urllib.request.Request(url, headers=headers)
    try:
        with opener.open(request, timeout=30) as response:
            return response.status, {k.lower(): v for k, v in response.headers.items()}, response.read()
    except urllib.error.HTTPError as error:
        return error.code, {k.lower(): v for k, v in error.headers.items()}, error.read()


def check_live(url: str, build: str, node_env: dict, *, attempts: int = 12) -> None:
    """Prove the published site: same build, headers, MIME, redirect, browser."""
    base = url if url.endswith("/") else url + "/"
    expected = read_private(BUNDLE / "manifest.json")
    for attempt in range(attempts):
        try:
            status, _, body = fetch(base + "version.json")
            if status == 200 and json.loads(body).get("build_id") == build:
                break
        except (OSError, ValueError) as error:
            status = type(error).__name__
        if attempt + 1 < attempts:
            time.sleep(5)
    else:
        raise ReleaseError(f"{base}version.json does not show build {build} (last status {status})")
    print(f"version.json: build {build}")

    status, headers, body = fetch(base)
    if status != 200 or b"<html" not in body or f'content="{build}"'.encode() not in body:
        raise ReleaseError(f"Studio page: status {status} or wrong build")
    declared = expected["headers"]["values"]
    for name, value in declared.items():
        if headers.get(name.lower()) != value:
            raise ReleaseError(f"Header {name} is {headers.get(name.lower())!r}, expected {value!r}")
    print(f"Studio page: 200, all {len(declared)} headers of _headers present")

    for asset in expected["compiled_assets"]:
        path = asset["path"]
        # A newly deployed version can be visible before its fingerprinted assets.
        for attempt in range(attempts):
            status, headers, body = fetch(base + path)
            if status != 404 or attempt + 1 == attempts:
                break
            time.sleep(5)
        kind = "application/json" if path.endswith(".json") else "application/wasm"
        if status != 200 or headers.get("content-type", "").split(";")[0] != kind:
            raise ReleaseError(f"{path}: status {status}, content-type {headers.get('content-type')}")
        if hashlib.sha256(body).hexdigest() != asset["sha256"]:
            raise ReleaseError(f"{path} served differs from the bundle")
        cache = expected["headers"]["runtime_cache"]
        if headers.get("cache-control") != cache:
            raise ReleaseError(f"{path}: Cache-Control is {headers.get('cache-control')!r}, expected {cache!r}")
        if kind == "application/json":
            # gzip, which this Python can read back.
            status, headers, body = fetch(base + path, accept="gzip")
            if status != 200 or headers.get("content-encoding") != "gzip":
                raise ReleaseError(f"{path}: not served compressed (Content-Encoding {headers.get('content-encoding')!r})")
            if hashlib.sha256(gzip.decompress(body)).hexdigest() != asset["sha256"]:
                raise ReleaseError(f"{path}: compressed body differs from the bundle")
        print(f"{path}: {kind}, bytes identical to the bundle")

    for path in ("_headers", "api/project"):
        status, _, _ = fetch(base + path)
        if status != 404:
            raise ReleaseError(f"/{path} answers {status}, expected 404")
    status, headers, _ = fetch(base + "privacy.html?lang=de", follow=False)
    location = headers.get("location", "")
    if status not in (200, 301, 302, 307, 308) or (status != 200 and "lang=de" not in location):
        raise ReleaseError(f"privacy.html?lang=de: status {status}, location {location!r}")
    final_status, _, body = fetch(base + "privacy.html?lang=de")
    if final_status != 200 or b"<html" not in body:
        raise ReleaseError("Privacy redirect does not reach an HTML page.")
    if fetch(base + "privacy?lang=de")[0] != 200:
        raise ReleaseError("The stable /privacy address did not reach the notice.")
    print(f"privacy.html?lang=de: {status} {location or ''} (language parameter kept)".rstrip())

    for page in GUIDES:
        status, _, body = fetch(base + page)
        language = {"guide": "it", "guide-pt": "pt-PT"}.get(page, page[-2:])
        if status != 200 or b'id="elaborati"' not in body or f'<html lang="{language}"'.encode() not in body:
            raise ReleaseError(f"/{page}: status {status} or not the {language} guide")
    for path, target in MOVED.items():
        status, headers, _ = fetch(base + path.lstrip("/"), follow=False)
        location = urllib.parse.urljoin(base, headers.get("location", ""))
        if status != 301 or location != base + target.lstrip("/"):
            raise ReleaseError(f"{path} answers {status} to {location!r}, expected 301 to {target}")
    status, _, body = fetch(base + "selfhost-sources.tsv")
    if status != 200 or body != (BUNDLE / "third-party-sources.tsv").read_bytes():
        raise ReleaseError(f"/selfhost-sources.tsv does not reach the staged source inventory (status {status})")
    print(f"Guides: {len(GUIDES)} pages in their languages; {len(MOVED)} moved addresses answer 301")

    # The retired web Studio's paths answer 301 to the start page, which answers 200 above.
    for path in RETIRED_STUDIO:
        sample = path.lstrip("/").replace("*", "0000/studio.js")
        status, headers, _ = fetch(base + sample, follow=False)
        location = urllib.parse.urljoin(base + sample, headers.get("location", ""))
        if status != 301 or location != base:
            raise ReleaseError(f"/{sample} answers {status} to {location!r}, expected 301 to {base}")
    print(f"Retired Studio: {len(RETIRED_STUDIO)} paths answer 301 to the start page")

    run(["node", "scripts/egui_release_smoke.cjs", base, build], env=node_env)


def check_staged(build: str, env: dict) -> None:
    """Serve the exact deploy directory with the production Wrangler config."""
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"http://127.0.0.1:{port}/"
    with tempfile.TemporaryDirectory(prefix="bikecraft-wrangler-dev-") as directory:
        empty_env = Path(directory) / "empty.env"
        empty_env.touch(mode=0o600)
        command = ["npx", "--yes", f"wrangler@{WRANGLER}", "dev", "--local",
                   "--config", "wrangler.jsonc", "--env-file", str(empty_env),
                   "--ip", "127.0.0.1", "--port", str(port)]
        local_env = {**env, "WRANGLER_SEND_METRICS": "false", "CI": "true"}
        with tempfile.TemporaryFile() as log, subprocess.Popen(
            command, cwd=ROOT, env=local_env, stdin=subprocess.DEVNULL,
            stdout=log, stderr=subprocess.STDOUT, start_new_session=True,
        ) as process:
            try:
                for _ in range(120):
                    if process.poll() is not None:
                        break
                    try:
                        status, _, _ = fetch(url + "version.json")
                    except (ConnectionError, urllib.error.URLError):
                        status = None
                    if status == 200:
                        check_live(url, build, env, attempts=1)
                        # The late drivetrain data's own browser gate, against this
                        # local server only: a cold configurator open and a wrong
                        # body answered by Retry.
                        run(["node", "scripts/egui_drive_data_gate.cjs", url], env=env)
                        # The stale live-region regression, against this local server only;
                        # no inherited filter: the gate always runs the whole suite.
                        run(["node", "apps/bikecraft-egui/app/tests/stale-status-web.cjs", url], env={**env, "ONLY": ""})
                        return
                    time.sleep(1)
                log.seek(0)
                raise ReleaseError("Local Wrangler did not start:\n" + log.read().decode(errors="replace"))
            finally:
                try:
                    os.killpg(process.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                process.wait(timeout=15)


def previous_version(token: str, account: str) -> str | None:
    """Snapshot the active version BEFORE publication, independent of CLI order."""
    deployments = json.loads(wrangler(["deployments", "list", "--json"], token=token, account=account))
    if not deployments:
        return None
    latest = max(deployments, key=lambda row: row["created_on"])
    versions = latest["versions"]
    if len(versions) != 1 or versions[0]["percentage"] != 100:
        raise ReleaseError("The active deployment splits traffic; cannot give a single-version rollback.")
    version = versions[0]["version_id"]
    if not re.fullmatch(VERSION_ID, version):
        raise ReleaseError("Invalid active version id.")
    return version


def rollback_hint(previous: str | None) -> None:
    if previous:
        print(f"Rollback: npx --yes wrangler@{WRANGLER} rollback {previous} --config wrangler.jsonc "
              "-m 'Restore the previous BikeCraft online' --yes", flush=True)
        print("Use the same CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID environment variables.", flush=True)
    else:
        print("Rollback: no previous deployed version was found.", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify and release BikeCraft online from this machine")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--no-deploy", action="store_true", help="all local checks, no publication or live requests")
    mode.add_argument("--live-only", action="store_true", help="only check the live address")
    today_utc = datetime.now(timezone.utc).date()
    parser.add_argument("--privacy-final", action="store_true",
                        help="build the final 1.0 notice from the proposal (release day defaults to today UTC)")
    parser.add_argument("--privacy-release-date", nargs="?", type=date.fromisoformat,
                        const=today_utc, metavar="YYYY-MM-DD",
                        help="use the privacy proposal with both policy dates set to this day (default: today UTC)")
    parser.add_argument("--expect-commit", help="refuse unless HEAD starts with this commit")
    parser.add_argument("--token-file", help="file holding the Cloudflare API token")
    parser.add_argument("--account-id", default=os.environ.get("CLOUDFLARE_ACCOUNT_ID"))
    parser.add_argument("--url", default=DEFAULT_URL, help="live address of the Worker")
    parser.add_argument("--python", default=sys.executable, help="Python that can import bikecraft")
    args = parser.parse_args()

    if args.privacy_final and args.privacy_release_date is None:
        args.privacy_release_date = today_utc
    if args.live_only and args.privacy_release_date is not None:
        parser.error("privacy build options cannot be used with --live-only")

    # Bind Python, imports and the native reference to this checkout.
    python = shutil.which(args.python)
    if python is None:
        parser.error(f"Python executable not found: {args.python}")
    args.python = os.path.abspath(python)
    python_env = tool_env()
    for key in list(python_env):
        if key.startswith("BIKECRAFT_") and key != "BIKECRAFT_WASM_BINDGEN":
            del python_env[key]
    target = Path(python_env.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    python_env.pop("BIKECRAFT_NO_WASM_OPT", None)
    python_env.update(PYTHONPATH=str(ROOT / "src"),
                      PATH=str(Path(args.python).parent) + os.pathsep + os.environ.get("PATH", ""),
                      CARGO_TARGET_DIR=str(target),
                      BIKECRAFT_REQUIRE_WASM_OPT="1")
    if os.environ.get("BIKECRAFT_UX_ARTIFACTS"):
        python_env["BIKECRAFT_UX_ARTIFACTS"] = os.environ["BIKECRAFT_UX_ARTIFACTS"]
    try:
        if args.live_only:
            manifest = read_private(BUNDLE / "manifest.json")
            step(f"Live address {args.url}")
            check_live(args.url, manifest["build_id"], python_env)
            return 0

        step("1. Clean committed tree")
        head = check_clean_tree(args.expect_commit)

        token = None
        if not args.no_deploy:
            token = read_token(args.token_file)
            if not args.account_id:
                raise ReleaseError("No Cloudflare account: set CLOUDFLARE_ACCOUNT_ID or pass --account-id.")

        step("2. Build from the committed tree")
        run(["sh", "apps/bikecraft-egui/build-web.sh"], env=python_env)
        run(["sh", "apps/bikecraft-egui/tools/check-startup-size.sh", str(target / "web-dist")], env=python_env)
        build_command = [args.python, "scripts/stage_egui_online.py", "--web-dist", str(target / "web-dist"),
                         "--expect-commit", head]
        with tempfile.TemporaryDirectory(prefix="bikecraft-release-privacy-") as directory:
            gate_env = dict(python_env)
            if args.privacy_release_date is not None:
                proposal = ROOT / "docs" / "deploy" / "privacy-config.proposta.json"
                privacy = read_private(proposal)
                if not isinstance(privacy, dict) or not isinstance(privacy.get("policy"), dict):
                    raise ReleaseError("The privacy proposal has no policy object.")
                if args.privacy_final:
                    privacy["policy"]["status"] = "final"
                day = args.privacy_release_date.isoformat()
                privacy["policy"].update(updated_at=day, effective_at=day)
                config_path = Path(directory) / "privacy-config.json"
                config_path.write_text(json.dumps(privacy, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                build_command.extend(["--privacy-config", str(config_path)])
                # The privacy gate compares the bundle with the configuration it was staged from.
                gate_env["BIKECRAFT_EXPECT_PRIVACY_CONFIG"] = str(config_path)
                print(f"Privacy proposal: updated and effective {day}", flush=True)

            run(build_command, env=python_env)
            check_clean_tree(head)
            manifest = publication_check(head)
            fingerprint = bundle_fingerprint()
            logs_enabled = read_private(BUNDLE / "privacy-config.json")["hosting"]["logs_enabled"]
            if logs_enabled is not None and not isinstance(logs_enabled, bool):
                raise ReleaseError("The staged notice's hosting.logs_enabled is not true, false or null.")
            declared = "null (unconfirmed)" if logs_enabled is None else json.dumps(logs_enabled)
            print(f"Bundled privacy notice declares hosting.logs_enabled = {declared}", flush=True)

            step("3. Release gate tests")
            run([args.python, "-m", "pytest", "tests/test_egui_release_gate.py", "tests/test_release_online.py",
                 "tests/test_egui_stage_headers.py", "tests/test_guide_bundle.py", "tests/test_privacy_bundle.py",
                 "-q", "-p", "no:cacheprovider"], env=gate_env)
        step("4. Browser and HTTP proof from the production stage")
        check_staged(manifest["build_id"], python_env)
        step("5. Publication check")
        if bundle_fingerprint() != fingerprint:
            raise ReleaseError("The bundle changed while it was being checked.")
        manifest = publication_check(head)
        build = manifest["build_id"]

        step("6. wrangler deploy --dry-run")
        wrangler(["deploy", "--dry-run"])

        check_clean_tree(head)
        if bundle_fingerprint() != fingerprint:
            raise ReleaseError("The bundle changed during the Wrangler dry run.")
        if args.no_deploy:
            print(f"\nVerified build {build} of {head}. Not deployed (--no-deploy).")
            return 0

        step("7. Snapshot rollback target and deploy")
        previous = previous_version(token, args.account_id)
        check_clean_tree(head)
        if bundle_fingerprint() != fingerprint:
            raise ReleaseError("The bundle changed after the checks.")
        output = wrangler(["deploy"], token=token, account=args.account_id)
        match = re.search(rf"Current Version ID: ({VERSION_ID})", output)
        if not match:
            raise ReleaseError("wrangler did not report a version id")
        version_id = match.group(1)
        print(f"Published Worker version {version_id}; build {build}; commit {head}", flush=True)
        rollback_hint(previous)

        step(f"8. Live address {args.url}")
        check_live(args.url, build, python_env)

        step("9. Result")
        print(f"Released build {build} of {head} as Worker version {version_id}")
        return 0
    except (ReleaseError, subprocess.SubprocessError, OSError, KeyError, ValueError, TypeError) as error:
        print(f"\nRELEASE STOPPED: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
