from __future__ import annotations

import importlib.util
import json
import os
import re
from html.parser import HTMLParser
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = Path(os.environ.get("BIKECRAFT_STATIC_BUNDLE", ROOT / "dist" / "bikecraft-static"))
GUIDE_FILES = ("guide.html", "guide.css", "guide.js")
SECTION_IDS = (
    "panoramica",
    "interfaccia",
    "wizard",
    "profilo-avatar",
    "topologia-palette",
    "geometria",
    "json-archivio",
    "trasmissione",
    "limiti-web",
    "privacy",
    "problemi",
    "glossario",
)


class Structure(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.ids: set[str] = set()
        self.headings: list[tuple[int, str]] = []
        self._heading: tuple[int, list[str]] | None = None
        self.tables: list[dict] = []
        self._table: dict | None = None
        self.nav_labels: list[str] = []
        self._nav: str | None = None
        self._nav_depth = 0

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = dict(attrs)
        if values.get("id"):
            self.ids.add(values["id"])
        if tag in {"h1", "h2", "h3", "h4", "h5", "h6"}:
            self._heading = (int(tag[1]), [])
        if tag == "table":
            self._table = {"caption": False, "headers": 0}
        if tag == "caption" and self._table is not None:
            self._table["caption"] = True
        if tag == "th" and self._table is not None:
            self._table["headers"] += 1
        if tag == "nav":
            self._nav = values.get("aria-label", "")
            self._nav_depth = 1
            self.nav_labels.append(self._nav)
        elif self._nav is not None:
            self._nav_depth += 1

    def handle_endtag(self, tag: str) -> None:
        if self._heading is not None and tag == f"h{self._heading[0]}":
            self.headings.append((self._heading[0], "".join(self._heading[1]).strip()))
            self._heading = None
        if tag == "table" and self._table is not None:
            self.tables.append(self._table)
            self._table = None
        if tag == "nav" and self._nav is not None:
            self._nav = None
            self._nav_depth = 0

    def handle_data(self, data: str) -> None:
        if self._heading is not None:
            self._heading[1].append(data)


def guide_text(name: str = "guide.html") -> str:
    return (ROOT / "static_demo" / name).read_text(encoding="utf-8")


def structure(text: str) -> Structure:
    parser = Structure()
    parser.feed(text)
    return parser


def load_build_module():
    path = ROOT / "scripts" / "build_static_bundle.py"
    spec = importlib.util.spec_from_file_location("bikecraft_build_static_bundle_guide", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_guide_is_italian_indexed_and_semantically_structured():
    text = guide_text()
    parsed = structure(text)
    assert '<html lang="it">' in text
    assert re.search(r"<title>[^<]*Guida utente[^<]*</title>", text)
    assert 'class="skip-link" href="#contenuto"' in text
    assert '<link rel="icon" type="image/svg+xml" href="favicon.svg">' in text
    assert '<main id="contenuto" tabindex="-1">' in text
    assert 'id="indice"' in text
    assert 'aria-labelledby="toc-title"' in text
    assert "Indice della guida" in text
    assert "Indice della guida su mobile" in parsed.nav_labels
    assert "Collegamenti principali" in parsed.nav_labels
    assert SECTION_IDS == tuple(re.findall(r'<section id="([^"]+)"', text))
    assert parsed.ids >= set(SECTION_IDS) | {"contenuto", "indice"}
    h1 = [heading for heading in parsed.headings if heading[0] == 1]
    assert len(h1) == 1 and h1[0][1] == "Guida utente"
    # The index itself is not a heading, so every visible section starts below the h1.
    assert parsed.headings[0] == (1, "Guida utente")
    assert all(table["caption"] for table in parsed.tables)
    assert parsed.tables and all(table["headers"] > 0 for table in parsed.tables)
    # Mobile layout turns each row into a card, so every data cell carries the
    # label of its column.
    assert text.count("<td") == text.count('data-label="')


def test_every_guide_index_link_resolves_to_a_unique_target():
    text = guide_text()
    targets = re.findall(r'href="#([^"]+)"', text)
    parsed = structure(text)
    assert len(targets) >= len(SECTION_IDS) * 2  # desktop and mobile indexes
    assert set(targets) <= parsed.ids
    for section in SECTION_IDS:
        assert targets.count(section) >= 2, section
    # Unique ids: duplicate anchors would make the index ambiguous.
    for match in re.finditer(r'\sid="([^"]+)"', text):
        assert text.count(f'id="{match.group(1)}"') == 1, match.group(1)


def test_guide_links_to_privacy_and_has_no_remote_assets():
    text = guide_text()
    assert 'href="privacy.html"' in text
    assert "Privacy e dati locali" in text
    assert 'href="index.html"' in text
    for match in re.finditer(r'<(?:script|link|img)\b[^>]*(?:src|href)="(https?://[^"]+)"', text):
        pytest.fail(f"guide.html loads a remote asset: {match.group(1)}")
    assert "http://" not in guide_text("guide.css")
    assert "https://" not in guide_text("guide.css")


def test_guide_script_uses_no_storage_network_or_tracking():
    script = guide_text("guide.js")
    for marker in (
        "localStorage",
        "sessionStorage",
        "indexedDB",
        "document.cookie",
        "fetch(",
        "XMLHttpRequest",
        "sendBeacon",
        "navigator.geolocation",
        "import(",
    ):
        assert marker not in script, marker


def test_build_injects_help_link_without_touching_shared_sources():
    source_index = (ROOT / "src" / "bikecraft" / "studio_assets" / "index.html").read_text(encoding="utf-8")
    source_studio = (ROOT / "src" / "bikecraft" / "studio_assets" / "studio.js").read_text(encoding="utf-8")
    assert "static-demo-help-link" not in source_index
    assert "static-demo-privacy-link" not in source_index
    assert "guide.html" not in source_index
    assert "guide.html" not in source_studio

    module = load_build_module()
    generated = module.rewrite_index(source_index)
    assert generated.count('class="static-demo-help-link" href="guide.html" data-l10n="online.help">Aiuto</a>') == 1
    assert generated.count(
        'class="static-demo-privacy-link" href="privacy.html" data-l10n="online.privacy">Privacy e dati locali</a>'
    ) == 1
    assert generated.index("static-demo-help-link") < generated.index("static-demo-privacy-link")
    assert generated.index("static-demo-adapter.js") < generated.index("studio.js")
    assert generated.count('href="guide.html"') == 1


def test_bundle_contains_guide_manifest_metadata_and_links():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    for name in GUIDE_FILES:
        assert (BUNDLE / name).is_file(), name
    index = (BUNDLE / "index.html").read_text(encoding="utf-8")
    assert index.count('href="guide.html"') == 1
    assert index.index("static-demo-help-link") < index.index("static-demo-privacy-link")
    guide = (BUNDLE / "guide.html").read_text(encoding="utf-8")
    assert 'href="privacy.html"' in guide
    assert 'href="index.html"' in guide
    assert 'href="guide.css"' in guide
    assert 'src="guide.js"' in guide
    manifest = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))
    assert manifest["guide"] == {"page": "guide.html", "language": "it", "languages": ["it", "en", "de", "es", "fr", "pt"], "privacy_page": "privacy.html"}
    listed = {row["path"] for row in manifest["files"]}
    assert set(GUIDE_FILES) <= listed
    assert "index.html" in listed
