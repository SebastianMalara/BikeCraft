from collections import Counter
from html.parser import HTMLParser
import os
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit

import pytest


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "deploy/online/assets"
BUNDLE = Path(os.environ.get("BIKECRAFT_ONLINE_BUNDLE", ROOT / "dist/bikecraft-online"))
LANGUAGES = ("it", "en", "de", "es", "fr", "pt")
PAGES = ("guide.html", *(f"guide-{lang}.html" for lang in LANGUAGES[1:]))
SECTIONS = dict(zip(
    ("wizard", "interfaccia", "geometria", "disegno", "viste", "foderi-ribassati", "ruote-a-terra",
     "telai-speciali", "profilo-avatar", "cavi", "json-archivio", "elaborati", "edizioni",
     "privacy", "problemi", "glossario"),
    (4, 4, 3, 8, 3, 3, 3, 3, 4, 3, 4, 2, 3, 3, 4, 12),
))
FIGURES = [f"guide-figures/{name}.webp" for name in ("workspace", "dimensions", "tube", "node", "bend")]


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
    pages = {name: Page(read(directory, name)) for name in (*PAGES, "privacy.html")}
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
                if directory == SOURCE and target == "index.html" and not path.fragment:
                    # Production supplies the application entry after the web build.
                    continue
                assert (directory / target).is_file(), (name, target)
                if path.fragment:
                    assert unquote(path.fragment) in pages[target].ids(), (name, attributes[attribute])
        assert len(page.labels) > 50
        assert Counter(key for key, _ in page.labels) == Counter(key for key, _ in pages[PAGES[0]].labels)


def test_guide_structure_links_and_shared_figures():
    check_pages(SOURCE)
    css = read(SOURCE, "guide.css")
    assert "http:" not in css and "https:" not in css
    script = read(SOURCE, "guide.js")
    for api in ("localStorage", "sessionStorage", "document.cookie", "fetch(", "XMLHttpRequest"):
        assert api not in script



def test_online_bundle_has_the_same_guide():
    if not BUNDLE.is_dir():
        pytest.skip(f"Bundle not built: {BUNDLE}")
    check_pages(BUNDLE)
    for name in (*PAGES, *FIGURES, "guide.css", "guide.js"):
        assert (SOURCE / name).read_bytes() == (BUNDLE / name).read_bytes()
