"""Run against a served web-dist with Python Playwright and Chromium.

Usage: python tools/pdf-check.py http://localhost:8000/ [output directory]
Set CHROMIUM to override the Playwright browser executable.
"""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright


def check(browser, url, directory, lang, width):
    page = browser.new_page(viewport={"width": 1650, "height": 962}, locale=lang)
    prefix = directory / f"sheet-{lang}-{width}"

    def capture(step):
        page.screenshot(path=f"{prefix}-{step}.png", clip={"x": 0, "y": 0, "width": width, "height": 962})

    # Keep the outer browser full size and constrain the canvas to the reviewed widths.
    wrapper = url + "pdf-check.html"
    html = (f'<body style="margin:0"><iframe width="{width}" height="962" style="border:0" '
            f'src="{url}?lang={lang}&panel=primary"></iframe>')
    page.route(wrapper, lambda route: route.fulfill(content_type="text/html", body=html))
    page.goto(wrapper)
    frame = page.frames[-1]
    frame.wait_for_function("window.bikecraftFirstFrame", timeout=90000)
    page.wait_for_timeout(900)
    capture("open")
    fixture = Path(__file__).resolve().parents[3] / "tests/fixtures/core_contract/v1/dropout_miters.json"
    road = json.loads(fixture.read_text())
    road["geometry"]["seat_od"] = 38
    road["geometry"]["joining"] = {"default": {"method": "tig", "gap_mm": 0.2}}
    with page.expect_file_chooser(timeout=45000) as picker:
        page.mouse.click(48 if width == 900 else 124, 17, delay=250)
    picker.value.set_files({"name": "road.json", "mimeType": "application/json", "buffer": json.dumps(road).encode()})
    page.wait_for_timeout(1500)
    capture("road")
    page.keyboard.press("s")
    page.wait_for_timeout(400)
    capture("search-open")
    page.keyboard.type("pdf", delay=80)
    page.wait_for_timeout(400)
    capture("search")
    page.keyboard.press("Enter")
    page.wait_for_timeout(900)
    capture("preview")
    files = []
    for state in ("plain", "dimensioned"):
        page.mouse.click(width - 36, 501, delay=200)
        page.wait_for_timeout(650)  # let the new preview settle
        capture(state)
        with page.expect_download(timeout=30000) as download:
            # The English dimensions label wraps onto a second line.
            page.mouse.click(width - 120, 562 if lang == "en" else 546, delay=200)
        path = Path(f"{prefix}-{state}.pdf")
        download.value.save_as(path)
        files.append(path.read_bytes())
        assert files[-1].startswith(b"%PDF-")
        capture(f"{state}-saved")
    assert len(files[0]) < len(files[1]), "the dimensions control did not change the PDF"
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw, TemporaryDirectory() as tmp:
        output = Path(sys.argv[2] if len(sys.argv) > 2 else tmp)
        output.mkdir(parents=True, exist_ok=True)
        browser = pw.chromium.launch(executable_path=os.getenv("CHROMIUM"), args=["--disable-dev-shm-usage"])
        for language in ("it", "en"):
            for size in (900, 1280):
                check(browser, sys.argv[1], output, language, size)
        browser.close()
