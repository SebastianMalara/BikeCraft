"""Serve web-dist and run with Playwright and BikeCraft's native test runtime.

Usage: python tools/size-recovery-check.py http://localhost:8000/ [output directory]
Set CHROMIUM to override the Playwright browser executable.
"""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from playwright.sync_api import TimeoutError as PlaywrightTimeout, sync_playwright

from bikecraft.native_runtime import run


def fixture(count):
    preset = "metal_city_diamond_m" if count == 5 else "metal_aluminium_gravel_m"
    doc = run("project.new", {"preset": preset})["document"]
    if count == 5:
        for field in doc["evidence"].values():
            field["note"] = "Bench measurement record. " * 140
        return doc
    body = {"protocol": "bikecraft-body-v2", "provenance": "self_measured",
            "height_mm": 1756, "inseam_mm": 840, "shoulder_width_mm": 390,
            "thigh_mm": 426, "shank_mm": 402, "leg_provenance": "assisted"}
    rider = {"avatar_basis": "example", "body_measurements": body}
    doc = run("assembly.rider", {"document": doc, "configuration": rider})["document"]
    # Reopen a small project with the 12+12 rules already entered, then
    # regenerate all sizes through the UI.
    rules = {"base": "54", "smaller": 12, "larger": 12, "down": [1, 1, 1], "up": [1, 1, 1]}
    request = {"document": doc, "rules": rules, "selected": [-1]}
    preview = run("project.size_run", dict(request, action="preview"))
    return run("project.size_run", dict(request, action="apply", expected=preview["expected"]))["document"]


def check(browser, url, output, lang, doc, count):
    page = browser.new_page(viewport={"width": 1650, "height": 962}, locale=lang)
    # Observe the real preview and apply replies. Native and WASM solutions
    # can differ by one ULP, so compare with the exact document Studio graded.
    page.add_init_script("""
        window.Worker = class extends Worker {
            constructor(...args) {
                super(...args);
                this.addEventListener("message", ({data}) => {
                    if (!data.ok || new Uint8Array(data.bytes)[0] !== 123) return;
                    const result = JSON.parse(new TextDecoder().decode(data.bytes));
                    if (result.rows) window.previewReady = true;
                    if (result.document?.size_family || result.document?.frame?.size_family) window.graded = result.document;
                });
            }
        };
    """)

    def capture(step, delay=800):
        page.wait_for_timeout(delay)
        page.screenshot(path=output / f"recovery-{lang}-{count}-{step}.png")

    def open_project(name, data):
        # On busy software renderers a canvas gesture can miss the frame
        # that opens the chooser. Only retry before submitting any file.
        try:
            with page.expect_file_chooser(timeout=5000) as picker:
                page.mouse.click(124, 17, delay=250)
        except PlaywrightTimeout:
            with page.expect_file_chooser(timeout=45000) as picker:
                page.keyboard.press("ControlOrMeta+o")
        picker.value.set_files({"name": name, "mimeType": "application/json", "buffer": data})
        capture(name, 1200)

    page.goto(f"{url}?lang={lang}&panel=primary")
    page.wait_for_function("window.bikecraftFirstFrame", timeout=90000)
    capture("start")
    open_project("base.json", json.dumps(doc).encode())
    page.mouse.click(245, 99, delay=150)
    page.wait_for_function("window.previewReady", timeout=60000)
    capture("preview")
    page.mouse.click(1050, 865, delay=150)
    page.wait_for_function("window.graded", timeout=60000)
    capture("capacity")
    expected = page.evaluate("window.graded")
    assert len(json.dumps(expected, indent=2)) > 512_000
    with page.expect_download(timeout=30000) as download:
        page.mouse.click(530, 295, delay=150)
    assert download.value.suggested_filename == "family.zip"
    capture("download")
    page.keyboard.press("Escape")
    capture("unchanged")
    with ZipFile(download.value.path()) as archive:
        manifest = json.loads(archive.read("manifest.json"))
        family = expected.get("frame", expected).pop("size_family")
        assert manifest["rules"] == family["rules"]
        assert manifest["active"] == manifest["base"] == 0
        assert len(archive.namelist()) == len(manifest["members"]) + 1 == count + 1
        for member, original in zip(manifest["members"], family["members"], strict=True):
            assert (member["id"], member["label"]) == (original["id"], original["label"])
            data = archive.read(member["file"])
            assert len(data) <= 512_000
            project = original.get("document", expected)
            assert json.loads(data) == project
            open_project(member["file"], data)
            with page.expect_download(timeout=15000) as saved:
                page.keyboard.press("ControlOrMeta+Shift+s")
            assert json.loads(saved.value.path().read_bytes()) == project, member["label"]
            capture(f"reopened-{member['label']}")
    print(f"{lang}: reopened and compared all {count} sizes", flush=True)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw, TemporaryDirectory() as tmp:
        directory = Path(sys.argv[2] if len(sys.argv) > 2 else tmp)
        directory.mkdir(parents=True, exist_ok=True)
        chromium = pw.chromium.launch(executable_path=os.getenv("CHROMIUM"), args=["--disable-dev-shm-usage"])
        for size_count in (5, 25):
            base = fixture(size_count)
            for language in ("it", "en"):
                check(chromium, sys.argv[1], directory, language, base, size_count)
        chromium.close()
