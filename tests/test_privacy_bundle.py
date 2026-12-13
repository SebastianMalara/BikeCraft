from __future__ import annotations

import importlib.util
import json
import os
import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = Path(os.environ.get("BIKECRAFT_STATIC_BUNDLE", ROOT / "dist" / "bikecraft-static"))
SOURCE_CONFIG = ROOT / "src/bikecraft/studio_assets" / "privacy-config.json"


def load_build_module():
    path = ROOT / "scripts" / "build_static_bundle.py"
    spec = importlib.util.spec_from_file_location("bikecraft_build_static_bundle", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def collect_source_storage_keys() -> set[str]:
    return {
        "bikecraft:preferences:v1",
        "bikecraft:component-library:v1",
        "bikecraft:parts:v1",
        "bikecraft.construction.columns.v1",
        "bikecraft:visibility-defaults:v1",
        "bikecraft:studio-builds:v1",
        "bikecraft.paletteLayout",
        "bikecraft.palettes",
        "bikecraft-static-demo-archive-v1",
        "bikecraft:studio-recovery:v1",
        "bikecraft:studio-recovery-reload:v1",
    }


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


def test_privacy_sources_cover_real_storage_keys():
    assets = ROOT / "src/bikecraft/studio_assets"
    privacy = (assets / "privacy.js").read_text(encoding="utf-8")
    inventory = (assets / "privacy.html").read_text(encoding="utf-8")
    source = "\n".join(path.read_text(encoding="utf-8") for path in assets.glob("*.js") if path.name != "privacy.js")
    source += (ROOT / "static_demo" / "adapter.js").read_text(encoding="utf-8")
    # The egui Online app writes its own records (My parts) from Rust.
    source += "\n".join(path.read_text(encoding="utf-8") for path in (ROOT / "apps/bikecraft-egui/app/src").rglob("*.rs"))
    keys = collect_source_storage_keys()
    for key in keys:
        assert key in source, f"storage key disappeared from the source: {key}"
        assert key in privacy, f"privacy inventory misses {key}"
        assert f'data-storage-row data-key="{key}"' in inventory, f"privacy page has no row for {key}"


def test_privacy_translations_cover_all_page_keys():
    privacy = (ROOT / "src/bikecraft/studio_assets" / "privacy.js").read_text(encoding="utf-8")
    html = (ROOT / "src/bikecraft/studio_assets" / "privacy.html").read_text(encoding="utf-8")
    html_keys = set(re.findall(r'data-i18n="([^"]+)"', html))
    for language in ("it", "en", "de", "es", "fr", "pt"):
        block = privacy.split(f"    {language}: {{", 1)[1].split("\n    },", 1)[0]
        keys = set(re.findall(r"^      ([A-Za-z][A-Za-z0-9]*):", block, re.M))
        assert html_keys <= keys, f"{language} misses {sorted(html_keys - keys)}"


def test_privacy_assets_have_no_remote_scripts_or_styles():
    for name in ("privacy.html", "index.html"):
        path = ROOT / "src/bikecraft/studio_assets" / name if name == "privacy.html" else None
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


def test_bundle_contains_privacy_page_and_selected_notice():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    for name in ("privacy.html", "privacy.css", "privacy.js", "privacy-config.json"):
        assert (BUNDLE / name).is_file(), name
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    assert 'href="privacy.html"' in index
    assert "static-demo-privacy-link" in index
    privacy = (BUNDLE / "privacy.html").read_text(encoding="utf-8")
    assert "https://www.garanteprivacy.it/faq/Cookie" in privacy
    assert "https://www.garanteprivacy.it/home/docweb/-/docweb-display/docweb/9677876" in privacy
    config = json.loads((BUNDLE / "privacy-config.json").read_text(encoding="utf-8"))
    expected = Path(os.environ.get("BIKECRAFT_EXPECT_PRIVACY_CONFIG", SOURCE_CONFIG))
    expected_config, expected_meta = load_build_module().load_privacy_config(ROOT, str(expected))
    assert config == expected_config
    manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
    assert manifest["privacy"] == expected_meta
    assert "setItem" not in (BUNDLE / "privacy.js").read_text(encoding="utf-8")
