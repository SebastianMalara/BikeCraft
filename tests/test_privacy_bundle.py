from __future__ import annotations

import importlib.util
import json
import os
import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = Path(os.environ.get("BIKECRAFT_ONLINE_BUNDLE", ROOT / "dist" / "bikecraft-online"))
SOURCE_CONFIG = ROOT / "deploy/online/assets" / "privacy-config.json"


def load_build_module():
    path = ROOT / "scripts" / "online_bundle.py"
    spec = importlib.util.spec_from_file_location("bikecraft_online_bundle", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module



def test_privacy_config_is_an_incomplete_template():
    config = json.loads(SOURCE_CONFIG.read_text(encoding="utf-8"))
    assert config["format"] == "bikecraft-privacy-config-v1"
    assert config["policy"]["status"] == "draft"
    for section in ("controller", "hosting"):
        for key, value in config[section].items():
            assert value is None, f"{section}.{key} must stay undefined in the template"
    module = load_build_module()
    _config, meta = module.load_privacy_config(ROOT)
    assert meta["complete"] is False
    assert meta["policy_status"] == "draft"
    assert meta["missing_fields"] >= 10


def test_final_privacy_config_cannot_hide_missing_fields(tmp_path):
    module = load_build_module()
    config = json.loads(SOURCE_CONFIG.read_text(encoding="utf-8"))
    config["policy"]["status"] = "final"
    path = tmp_path / "privacy-config.json"
    path.write_text(json.dumps(config), encoding="utf-8")
    with pytest.raises(module.BuildError):
        module.load_privacy_config(ROOT, str(path))

    config["controller"] = {
        "name": "Test controller", "email": "privacy@test.invalid",
        "pec": None, "privacy_contact": None,
    }
    config["hosting"] = {
        "provider": "Test hosting", "role": "Processor", "server_location": "Test region",
        "logs_enabled": False, "logs_fields": None, "logs_retention": None,
        "privacy_url": "https://hosting.test.invalid/privacy", "dpa": True,
    }
    config["policy"].update({
        "version": "1.0", "updated_at": "2026-01-01", "effective_at": "2026-01-01",
    })
    path.write_text(json.dumps(config), encoding="utf-8")
    _config, meta = module.load_privacy_config(ROOT, str(path))
    assert meta["complete"] is True

    for field, label in (("name", "nome del titolare"), ("email", "email o contatto privacy")):
        incomplete = {**config, "controller": {**config["controller"], field: None}}
        path.write_text(json.dumps(incomplete), encoding="utf-8")
        with pytest.raises(module.BuildError, match=label):
            module.load_privacy_config(ROOT, str(path))

    for field, value in (("logs_enabled", 1), ("logs_enabled", 0), ("dpa", "true")):
        invalid = {**config, "hosting": {**config["hosting"], field: value}}
        path.write_text(json.dumps(invalid), encoding="utf-8")
        with pytest.raises(module.BuildError, match=f"hosting.{field}"):
            module.load_privacy_config(ROOT, str(path))

    config["hosting"]["logs_enabled"] = True
    path.write_text(json.dumps(config), encoding="utf-8")
    with pytest.raises(module.BuildError, match="campi dei log, conservazione dei log"):
        module.load_privacy_config(ROOT, str(path))



def written_storage_keys():
    """Every key the app writes to browser storage, read from the writing calls."""
    app = ROOT / "apps/bikecraft-egui/app/src"
    sources = {path: path.read_text(encoding="utf-8") for path in app.rglob("*.rs")
               if not path.name.endswith("tests.rs")}
    # localStorage itself, the app's `Store`, and eframe's storage.
    write = re.compile(r"(?:\bset_item\(|\bstore\.set\(|\beframe::set_value\(\s*storage,)\s*&?([\w:]+)")
    keys = {}
    for path, source in sources.items():
        if path.name == "store.rs":  # the `Store` itself passes its caller's key on
            continue
        for name in write.findall(source):
            constant = name.rsplit("::", 1)[-1]
            owner = sources[app / f"{name.split('::')[0]}.rs"] if "::" in name and not name.startswith("Self::") else source
            value = re.search(rf'const {constant}: &str = "([^"]+)";', owner)
            assert value, f"{path.name}: write the storage key {name} as a string constant"
            keys[value[1]] = path.name
    return keys


def test_privacy_inventory_covers_every_key_the_app_writes():
    keys = written_storage_keys()
    assert len(keys) >= 7, keys
    privacy = SOURCE_CONFIG.with_name("privacy.js").read_text(encoding="utf-8")
    inventory = SOURCE_CONFIG.with_name("privacy.html").read_text(encoding="utf-8")
    for key, writer in keys.items():
        assert f'data-storage-row data-key="{key}"' in inventory, f"{key} ({writer}) has no line in the notice"
        assert f'"{key}"' in privacy, f"{key} ({writer}) is not known to the privacy page"


def test_privacy_translations_cover_all_page_keys():
    privacy = (ROOT / "deploy/online/assets" / "privacy.js").read_text(encoding="utf-8")
    html = (ROOT / "deploy/online/assets" / "privacy.html").read_text(encoding="utf-8")
    html_keys = set(re.findall(r'data-i18n="([^"]+)"', html))
    for language in ("it", "en", "de", "es", "fr", "pt"):
        block = privacy.split(f"    {language}: {{", 1)[1].split("\n    },", 1)[0]
        keys = set(re.findall(r"^      ([A-Za-z][A-Za-z0-9]*):", block, re.M))
        assert html_keys <= keys, f"{language} misses {sorted(html_keys - keys)}"


def test_privacy_assets_have_no_remote_scripts_or_styles():
    for name in ("privacy.html", "index.html"):
        path = ROOT / "deploy/online/assets" / name if name == "privacy.html" else None
        if path is None:
            continue
        text = path.read_text(encoding="utf-8")
        for match in re.finditer(r'<(?:script|link)\b[^>]*(?:src|href)="(https?://[^"]+)"', text):
            pytest.fail(f"{name} loads a remote script/style: {match.group(1)}")


def test_bundle_has_no_tracker_or_geolocation_api():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    markers = (
        "google-analytics.com", "googletagmanager.com", "doubleclick.net",
        "facebook.net", "hotjar", "mixpanel", "segment.io", "fingerprintjs",
        "navigator.geolocation", "sendBeacon",
    )
    for path in BUNDLE.rglob("*"):
        if path.suffix not in {".js", ".html", ".mjs"}:
            continue
        text = path.read_text(encoding="utf-8")
        for marker in markers:
            assert marker not in text, f"{path.relative_to(BUNDLE)} contains {marker}"


ASSETS = ROOT / "deploy/online/assets"


def test_retired_session_keys_do_not_claim_to_outlive_the_tab():
    page = (ASSETS / "privacy.html").read_text(encoding="utf-8")
    rows = re.findall(r'data-key="([^"]+)" data-area="(local|session)">(.*?)</tr>', page, re.S)
    retired = {(key, area): re.search(r'data-i18n="(retired\w*Duration)"', row) for key, area, row in rows}
    durations = {(area, found.group(1)) for (_, area), found in retired.items() if found}
    assert durations == {("local", "retiredDuration"), ("session", "retiredSessionDuration")}
    script = (ASSETS / "privacy.js").read_text(encoding="utf-8")
    assert len(re.findall(r'^\s+retiredSessionDuration: ".+",$', script, re.M)) == 6


def changed_fields(expected, staged, name):
    """The dotted names of the fields that differ, never their values."""
    if isinstance(expected, dict) and isinstance(staged, dict):
        return [field for key in sorted(expected.keys() | staged.keys())
                for field in changed_fields(expected.get(key, ...), staged.get(key, ...), f"{name}.{key}")]
    return [] if expected == staged else [name.removeprefix(".")]


def privacy_mismatches():
    expected = Path(os.environ.get("BIKECRAFT_EXPECT_PRIVACY_CONFIG", SOURCE_CONFIG))
    try:
        expected_config, expected_meta = load_build_module().load_privacy_config(ROOT, str(expected))
        config = json.loads((BUNDLE / "privacy-config.json").read_text(encoding="utf-8"))
        manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
        return (changed_fields(expected_config, config, "")
                + changed_fields(expected_meta, manifest["privacy"], "manifest.privacy"))
    except Exception as error:  # noqa: BLE001 - its text and frames may hold the notice
        return [f"privacy-config.json or manifest.json unreadable ({type(error).__name__})"]


def test_bundle_contains_privacy_page_and_selected_notice():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    for name in ("privacy.html", "privacy.css", "privacy.js", "privacy-config.json"):
        assert (BUNDLE / name).is_file(), name
    redirects = (BUNDLE / "_redirects").read_text(encoding="utf-8")
    assert "/privacy /privacy.html 200" in redirects
    privacy = (BUNDLE / "privacy.html").read_text(encoding="utf-8")
    assert "https://www.garanteprivacy.it/faq/Cookie" in privacy
    assert "https://www.garanteprivacy.it/home/docweb/-/docweb-display/docweb/9677876" in privacy
    # pytest.fail without a traceback: an assertion or a traceback would print the operator's values.
    changed = privacy_mismatches()
    if changed:
        pytest.fail("Staged privacy notice differs in: " + ", ".join(changed), pytrace=False)
    assert "setItem" not in (BUNDLE / "privacy.js").read_text(encoding="utf-8")
