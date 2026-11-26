from collections import Counter
from contextlib import contextmanager
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import subprocess
from threading import Thread
from urllib.parse import unquote, urljoin, urlsplit
from urllib.request import urlopen
from zipfile import ZipFile

import pytest

from bikecraft.studio import ASSETS, make_server

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "src/bikecraft/studio_assets"
BUNDLE = Path(os.environ.get("BIKECRAFT_STATIC_BUNDLE", ROOT / "dist/bikecraft-static"))
LANGUAGES = ("it", "en", "de", "es", "fr", "pt")
PAGES = ("guide.html", *(f"guide-{lang}.html" for lang in LANGUAGES[1:]))
SECTIONS = dict(zip(
    ("wizard", "interfaccia", "geometria", "disegno", "viste", "foderi-ribassati", "ruote-a-terra",
     "telai-speciali", "profilo-avatar", "cavi", "json-archivio", "elaborati", "edizioni",
     "privacy", "problemi", "glossario"),
    (4, 4, 3, 5, 3, 3, 3, 3, 4, 3, 4, 3, 3, 3, 4, 12),
))
FIGURES = [f"guide-figures/{name}.webp" for name in ("workspace", "dimensions", "tube", "node", "bend", "results")]


class Page(HTMLParser):
    def __init__(self, html):
        super().__init__(convert_charrefs=True)
        self.tags = []
        self.labels = []
        self.section = None
        self.steps = Counter()
        self._label = None
        self.feed(html)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.tags.append((tag, attrs))
        if tag == "section":
            self.section = attrs.get("id")
        if tag == "li" and self.section:
            self.steps[self.section] += 1
        if "data-ui" in attrs:
            assert tag == "strong"
            self._label = (attrs["data-ui"], [])

    def handle_endtag(self, tag):
        if tag == "section":
            self.section = None
        if tag == "strong" and self._label:
            key, label = self._label
            self.labels.append((key, "".join(label)))
            self._label = None

    def handle_data(self, data):
        if self._label:
            self._label[1].append(data)

    def get(self, tag):
        return [attrs for name, attrs in self.tags if name == tag]

    def ids(self):
        ids = [attrs["id"] for _, attrs in self.tags if "id" in attrs]
        assert len(ids) == len(set(ids))
        return set(ids)


def read(directory, name):
    return (directory / name).read_text(encoding="utf-8")


def check_pages(directory):
    pages = {name: Page(read(directory, name)) for name in (*PAGES, "privacy.html", "index.html")}
    for language, name in zip(LANGUAGES, PAGES):
        page = pages[name]
        assert page.get("html") == [{"lang": "pt-PT" if language == "pt" else language}]
        assert len(page.get("h1")) == 1
        assert [section["id"] for section in page.get("section")] == list(SECTIONS)
        assert page.steps == SECTIONS
        assert [image["src"] for image in page.get("img")] == FIGURES
        for image in page.get("img"):
            assert image["alt"] and image["loading"] == "lazy"
            assert int(image["width"]) > 0 and int(image["height"]) > 0
        assert [link["href"] for link in page.get("a") if "hreflang" in link] == list(PAGES)
        in_page = [link["href"] for link in page.get("a") if link["href"].startswith("#")]
        for anchor in SECTIONS:
            assert in_page.count("#" + anchor) >= 2
        for tag, attributes in page.tags:
            for attribute in ("href", "src"):
                if attribute not in attributes:
                    continue
                path = urlsplit(urljoin(f"/{name}", attributes[attribute]))
                assert not path.scheme and not path.netloc, (name, tag, path)
                target = path.path.lstrip("/") or "index.html"
                assert (directory / target).is_file(), (name, target)
                if path.fragment:
                    assert unquote(path.fragment) in pages[target].ids(), (name, attributes[attribute])
        assert len(page.labels) > 60
        assert Counter(key for key, _ in page.labels) == Counter(key for key, _ in pages[PAGES[0]].labels)


def check_project_link(html):
    page = Page(html)
    (link,) = [link for link in page.get("a") if link.get("id") == "project-guide"]
    assert link["href"] == "guide.html"
    assert link["target"] == "_blank"
    assert link["rel"] == "noopener"
    assert link["aria-label"] == link["title"] == "Guida"
    assert link["data-l10n-aria-label"] == link["data-l10n-title"] == "project.guide"


def test_guide_structure_links_and_shared_figures():
    check_pages(SOURCE)
    css = read(SOURCE, "guide.css")
    assert "http:" not in css and "https:" not in css
    script = read(SOURCE, "guide.js")
    for api in ("localStorage", "sessionStorage", "document.cookie", "fetch(", "XMLHttpRequest"):
        assert api not in script


def test_guide_copies_labels_from_studio_catalogs():
    labels = {
        language: Page(read(SOURCE, name)).labels
        for language, name in zip(LANGUAGES, PAGES)
    }
    # Use the same resolver as Studio, including the fragments spread into messages.js.
    script = """
      import {setLanguage, text} from './i18n.js';
      import {directText} from './direct-edit-messages.js';
      globalThis.document = {
        documentElement: {}, getElementById: () => null, querySelectorAll: () => [],
      };
      const ids = JSON.parse(process.argv[1]);
      const result = {};
      for (const [lang, keys] of Object.entries(ids)) {
        setLanguage(lang);
        result[lang] = keys.map(id => id.startsWith('direct.') ? directText(id.slice(7)) : text(id));
      }
      console.log(JSON.stringify(result));
    """
    keys = {language: [key for key, _ in items] for language, items in labels.items()}
    actual = subprocess.check_output(
        ["node", "--input-type=module", "-e", script, json.dumps(keys)], cwd=SOURCE, text=True,
    )
    for language, resolved in json.loads(actual).items():
        for (key, quoted), expected in zip(labels[language], resolved, strict=True):
            assert quoted == expected, (language, key)


@contextmanager
def local_studio():
    # Static assets are independent of the geometry engine and work before project loading.
    with make_server({}, 0) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/"
        finally:
            server.shutdown()
            thread.join()


def test_selfhost_serves_the_whole_guide():
    with local_studio() as url:
        with urlopen(url, timeout=5) as response:
            check_project_link(response.read().decode())
        for name in (*PAGES, *FIGURES, "guide.css", "guide.js", "favicon.svg", "privacy.html",
                     "privacy.css", "privacy.js", "privacy-config.json"):
            with urlopen(url + name, timeout=5) as response:
                assert response.headers["Content-Type"] == ASSETS["/" + name][1]
                assert response.read() == (SOURCE / name).read_bytes()


def test_online_bundle_has_the_same_guide():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    check_pages(BUNDLE)
    check_project_link(read(BUNDLE, "index.html"))
    manifest = json.loads(read(BUNDLE, "manifest.json"))
    assert manifest["guide"] == {
        "page": "guide.html", "language": "it", "languages": list(LANGUAGES), "privacy_page": "privacy.html",
    }
    for name in (*PAGES, *FIGURES, "guide.css", "guide.js"):
        assert (SOURCE / name).read_bytes() == (BUNDLE / name).read_bytes()


def test_selfhost_wheel_has_the_same_guide():
    path = os.environ.get("BIKECRAFT_GUIDE_WHEEL")
    if not path:
        pytest.skip("Set BIKECRAFT_GUIDE_WHEEL to check an assembled Self-hosted wheel.")
    with ZipFile(path) as wheel:
        for name in (*PAGES, *FIGURES, "guide.css", "guide.js", "privacy.html", "privacy-config.json"):
            assert wheel.read(f"bikecraft/studio_assets/{name}") == (SOURCE / name).read_bytes()
